//! TAR(압축 없음은 오프셋으로 바로 읽고), TAR+gzip·xz·zstd(처음부터 순차로 풀며 솔리드처럼 다룬다), 단일 zstd.
//! 목록을 만드는 동안에도 항목 수·풀림량·압축률·시간 상한을 강제한다(`Guard`).

use super::guard::{CountRead, Guard, from_io, read_declared};
use super::names::is_unsafe_name;
use super::tarwalk::Walker;
use super::{
    ArchiveEntryInfo, ArchiveKind, Backend, Listing, MAX_ENTRIES, MAX_ENTRY_BYTES, Magic, Origin,
    ReadCtx, ReadSeek, SEVENZ_MAX_DICT, SolidPlan, ZSTD_MAX_WINDOW, charge_names, keep_kind,
    read_up_to, solid::Sink,
};
use crate::error::{ErrorKind, ViewerError};
use std::io::{BufReader, Read, Seek, SeekFrom, sink};
use tar::EntryType;

/// 앞 512바이트가 tar 머리글인가: `ustar` 표지, 아니면 검사합이 맞는 옛 형식.
pub(super) fn looks_like_tar(head: &[u8]) -> bool {
    let Some(block) = head.get(..512) else {
        return false;
    };
    if block.get(257..262) == Some(b"ustar") {
        return true;
    }
    if block.first().is_none_or(|b| *b == 0) {
        return false;
    }
    // 검사합 칸: 앞의 공백·NUL을 건너뛰고 8진수 자리를 읽는다.
    let digits: Vec<u8> = block
        .get(148..156)
        .unwrap_or(&[])
        .iter()
        .copied()
        .skip_while(|b| *b == b' ' || *b == 0)
        .take_while(|b| matches!(b, b'0'..=b'7'))
        .collect();
    let stored = (!digits.is_empty()).then(|| {
        digits
            .iter()
            .fold(0u32, |acc, b| acc.saturating_mul(8) + u32::from(b - b'0'))
    });
    let sum: u32 = block
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if (148..156).contains(&i) {
                32
            } else {
                u32::from(*b)
            }
        })
        .sum();
    stored == Some(sum)
}

/// 이미지 파일 머리 표지(이름에 확장자가 없는 단일 zstd용).
fn sniff_image(head: &[u8]) -> bool {
    head.starts_with(&[0x89, b'P', b'N', b'G'])
        || head.starts_with(&[0xFF, 0xD8, 0xFF])
        || head.starts_with(b"GIF8")
        || head.starts_with(b"BM")
        || (head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP"))
}

#[derive(Clone, Copy, Debug)]
enum Codec {
    Gzip,
    Xz,
    Zstd,
}

fn open_stream(origin: &Origin, codec: Codec, ctx: &ReadCtx) -> Result<Box<dyn Read>, ViewerError> {
    let (counted, packed) = CountRead::new(BufReader::new(origin.open()?));
    let dec: Box<dyn Read> = match codec {
        Codec::Gzip => Box::new(flate2::read::MultiGzDecoder::new(counted)),
        Codec::Xz => Box::new(lzma_rust2::XzReader::new_mem_limit(
            counted,
            true,
            u32::try_from(SEVENZ_MAX_DICT / 1024).unwrap_or(u32::MAX),
        )),
        Codec::Zstd => Box::new(
            ruzstd::decoding::StreamingDecoder::new_with_max_window_size(counted, ZSTD_MAX_WINDOW)
                .map_err(|e| {
                    use ruzstd::decoding::errors::FrameDecoderError as E;
                    match e {
                        E::WindowSizeTooBig { .. } => {
                            ViewerError::new(ErrorKind::ArchiveBomb, "zstd window too large")
                        }
                        _ => ViewerError::new(ErrorKind::Corrupt, "zstd"),
                    }
                })?,
        ),
    };
    Ok(Box::new(Guard::new(dec, ctx).with_ratio(packed)))
}

fn codec_of(magic: Magic) -> Option<Codec> {
    match magic {
        Magic::Gzip => Some(Codec::Gzip),
        Magic::Xz => Some(Codec::Xz),
        Magic::Zstd => Some(Codec::Zstd),
        _ => None,
    }
}

/// 풀어서 항목으로 칠 수 있는 종류인가(보통 파일·연속 파일). 링크·장치·FIFO·희소 파일·디렉터리는 뺀다.
fn is_regular(t: EntryType) -> bool {
    matches!(t, EntryType::Regular | EntryType::Continuous)
}

struct TarItem {
    /// tar 안의 몇 번째 항목인가(압축 쪽 순차 풀기에서 찾는 키).
    seq: usize,
    /// 데이터 시작 오프셋(압축 없는 tar만 의미가 있다).
    offset: u64,
    size: u64,
}

pub(super) struct TarBackend {
    /// `None`이면 압축 없는 tar(탐색으로 바로 읽는다).
    codec: Option<Codec>,
    origin: Option<Origin>,
    items: Vec<TarItem>,
}

/// 헤더를 한 항목씩 훑어 목록을 만든다(탐색이 되는 원천이면 데이터를 탐색으로 건넌다).
fn walk<R: Read>(
    w: &mut Walker<R>,
    ctx: &ReadCtx,
) -> Result<(Vec<ArchiveEntryInfo>, Vec<TarItem>, usize), ViewerError> {
    let mut infos = Vec::new();
    let mut items = Vec::new();
    let (mut skipped_unsafe, mut name_bytes) = (0, 0);
    while let Some(entry) = w.next(ctx)? {
        // 항목 수 상한은 읽은 항목마다 센다(전부 읽은 뒤에 세지 않는다).
        if entry.seq >= MAX_ENTRIES {
            return Err(ViewerError::new(
                ErrorKind::TooManyEntries,
                "more than the entry limit",
            ));
        }
        if !is_regular(entry.kind) {
            continue;
        }
        let Some(is_archive) = keep_kind(&entry.name) else {
            continue;
        };
        if is_unsafe_name(&entry.name) {
            skipped_unsafe += 1;
            continue;
        }
        charge_names(&mut name_bytes, entry.name.len())?;
        infos.push(ArchiveEntryInfo {
            index: u32::try_from(entry.seq).unwrap_or(u32::MAX),
            raw_name: entry.name,
            size: entry.size,
            encrypted: false,
            is_archive,
        });
        items.push(TarItem {
            seq: entry.seq,
            offset: entry.data_pos,
            size: entry.size,
        });
    }
    Ok((infos, items, skipped_unsafe))
}

pub(super) fn list_plain(
    src: Box<dyn ReadSeek>,
    ctx: &ReadCtx,
) -> Result<(Listing, TarBackend), ViewerError> {
    let (entries, items, skipped_unsafe) = walk(&mut Walker::seekable(BufReader::new(src)), ctx)?;
    Ok((
        Listing {
            kind: ArchiveKind::Tar,
            entries,
            skipped_unsafe,
        },
        TarBackend {
            codec: None,
            origin: None,
            items,
        },
    ))
}

/// gzip·xz·zstd 겉껍질: 풀어 앞 512바이트가 tar이면 tar 목록, 아니고 zstd면 단일 파일, 그 밖은 지원 밖.
pub(super) fn list_compressed(
    origin: &Origin,
    magic: Magic,
    name_hint: Option<&str>,
    ctx: &ReadCtx,
) -> Result<(Listing, TarOrZst), ViewerError> {
    let codec = codec_of(magic)
        .ok_or_else(|| ViewerError::new(ErrorKind::Internal, "not a compressed container"))?;
    let mut head = vec![0u8; 512];
    let n = read_up_to(&mut open_stream(origin, codec, ctx)?, &mut head)?;
    head.truncate(n);
    if looks_like_tar(&head) {
        let (entries, items, skipped_unsafe) =
            walk(&mut Walker::stream(open_stream(origin, codec, ctx)?), ctx)?;
        let kind = match codec {
            Codec::Gzip => ArchiveKind::TarGz,
            Codec::Xz => ArchiveKind::TarXz,
            Codec::Zstd => ArchiveKind::TarZst,
        };
        return Ok((
            Listing {
                kind,
                entries,
                skipped_unsafe,
            },
            TarOrZst::Tar(TarBackend {
                codec: Some(codec),
                origin: Some(origin.clone()),
                items,
            }),
        ));
    }
    if !matches!(codec, Codec::Zstd) {
        return Err(ViewerError::new(
            ErrorKind::UnsupportedArchive,
            "compressed file is not a tar archive",
        ));
    }
    // 단일 zstd: 풀린 크기를 한 번 세어 선언 크기로 삼는다(헤더에 크기가 없을 수 있다).
    let stem = name_hint
        .and_then(|n| n.strip_suffix(".zst").or_else(|| n.strip_suffix(".ZST")))
        .filter(|s| !s.is_empty())
        .unwrap_or("data")
        .to_owned();
    let image_name = keep_kind(stem.as_bytes()) == Some(false);
    let mut entries = Vec::new();
    let mut size = 0;
    if image_name || sniff_image(&head) {
        let mut counted = open_stream(origin, codec, ctx)?;
        let mut limited = (&mut counted).take(MAX_ENTRY_BYTES + 1);
        size = std::io::copy(&mut limited, &mut sink()).map_err(from_io)?;
        if size > MAX_ENTRY_BYTES {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "entry exceeds the size limit",
            ));
        }
        entries.push(ArchiveEntryInfo {
            index: 0,
            raw_name: stem.into_bytes(),
            size,
            encrypted: false,
            is_archive: false,
        });
    }
    Ok((
        Listing {
            kind: ArchiveKind::Zst,
            entries,
            skipped_unsafe: 0,
        },
        TarOrZst::Zst(ZstBackend {
            origin: origin.clone(),
            size,
        }),
    ))
}

/// 압축 겉껍질의 두 갈래.
pub(super) enum TarOrZst {
    Tar(TarBackend),
    Zst(ZstBackend),
}

pub(super) struct ZstBackend {
    origin: Origin,
    size: u64,
}

impl Backend for TarOrZst {
    fn read(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        match self {
            Self::Tar(t) => t.read(src, pos, prefix, ctx),
            Self::Zst(z) => z.read(src, pos, prefix, ctx),
        }
    }

    fn is_solid(&self) -> bool {
        matches!(self, Self::Tar(t) if t.codec.is_some())
    }

    fn read_solid(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        plan: &SolidPlan,
        ctx: &ReadCtx,
        sink: Sink<'_>,
    ) -> Result<(), ViewerError> {
        match self {
            Self::Tar(t) => t.read_solid(src, pos, plan, ctx, sink),
            Self::Zst(z) => {
                let data = z.read(src, pos, plan.prefix, ctx)?;
                sink(pos, data);
                Ok(())
            }
        }
    }
}

impl Backend for ZstBackend {
    fn read(
        &self,
        _src: Box<dyn ReadSeek>,
        _pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        let mut s = open_stream(&self.origin, Codec::Zstd, ctx)?;
        read_declared(&mut s, self.size, prefix)
    }
}

impl Backend for TarBackend {
    fn read(
        &self,
        mut src: Box<dyn ReadSeek>,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        let item = self
            .items
            .get(pos)
            .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))?;
        if self.codec.is_some() {
            let plan = SolidPlan {
                prefix,
                behind: 0,
                max_neighbor: 0,
            };
            let mut out = None;
            self.read_solid(src, pos, &plan, ctx, &mut |_, d| {
                out = Some(d);
                false
            })?;
            return out.ok_or_else(|| ViewerError::new(ErrorKind::Internal, "no data"));
        }
        src.seek(SeekFrom::Start(item.offset))?;
        let mut g = Guard::new(BufReader::new(src).take(item.size), ctx);
        read_declared(&mut g, item.size, prefix)
    }

    fn is_solid(&self) -> bool {
        self.codec.is_some()
    }

    fn read_solid(
        &self,
        _src: Box<dyn ReadSeek>,
        pos: usize,
        plan: &SolidPlan,
        ctx: &ReadCtx,
        sink: Sink<'_>,
    ) -> Result<(), ViewerError> {
        let (Some(codec), Some(origin)) = (self.codec, &self.origin) else {
            return Err(ViewerError::new(ErrorKind::Internal, "not a stream tar"));
        };
        let target = self
            .items
            .get(pos)
            .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))?;
        let mut w = Walker::stream(open_stream(origin, codec, ctx)?);
        // 대상 바로 앞 이웃(목록 위치 기준)의 tar 순번.
        let behind_seqs: Vec<usize> = self
            .items
            .get(pos.saturating_sub(plan.behind)..pos)
            .unwrap_or(&[])
            .iter()
            .map(|i| i.seq)
            .collect();
        let mut seen_target = false;
        while let Some(entry) = w.next(ctx)? {
            ctx.check()?;
            let (seq, size) = (entry.seq, entry.size);
            // 이웃은 메모리로 읽어 내놓고, 나머지는 읽지 않는다(다음 머리글로 가며 건너뛴다. Guard를 거치므로
            // 취소·시간·합계가 걸린다).
            if seq == target.seq {
                seen_target = true;
                let data = w.with_data(|r| read_declared(r, target.size, plan.prefix))?;
                if !sink(pos, data) || plan.prefix.is_some() {
                    break;
                }
                continue;
            }
            if seq > target.seq && !seen_target {
                break;
            }
            let wanted = (seen_target || behind_seqs.contains(&seq)) && size <= plan.max_neighbor;
            let neighbor = wanted
                .then(|| self.items.binary_search_by_key(&seq, |i| i.seq).ok())
                .flatten();
            if let Some(p) = neighbor {
                let data = w.with_data(|r| read_declared(r, size, None))?;
                if !sink(p, data) {
                    break;
                }
            }
        }
        if seen_target {
            Ok(())
        } else {
            Err(ViewerError::new(
                ErrorKind::Corrupt,
                "entry not found in its tar stream",
            ))
        }
    }
}
