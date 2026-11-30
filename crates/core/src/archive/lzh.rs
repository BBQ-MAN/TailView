//! LZH/LHA(M16, D-249). `delharc`는 무압축(lh0)·lh1·lh4~lh7·lz4·pm0만 켠다(lzs·lz5·pm1·pm2·lhx는 "지원하지 않는 압축 방식").
//! 목차는 헤더만 훑어 만들고(`seek_next_file`만 쓴다: `next_file`은 미초기화 버퍼를 읽기에 넘긴다), 항목은 그 머리 위치로 가서
//! 다시 헤더를 읽고 푼다. 이름은 바이트 그대로 두고(Shift_JIS·CP949 해석은 사용자 선택) 경로 구분자 0xFF만 `/`로 바꾼다.
//! 의존 크레이트의 패닉(헤더 파서의 단언 등)은 `contained`로 그 호출 하나의 `Corrupt`가 된다.

use super::guard::{CountRead, Guard, from_io, read_declared, to_io};
use super::names::is_unsafe_name;
use super::{
    ArchiveEntryInfo, ArchiveKind, Backend, Listing, MAX_ENTRIES, MAX_ENTRY_BYTES, ReadCtx,
    ReadSeek, charge_names, contained, keep_kind,
};
use crate::error::{ErrorKind, ViewerError};
use delharc::LhaDecodeReader;
use delharc::header::ext::{EXT_HEADER_FILENAME, EXT_HEADER_PATH};
use delharc::header::{LhaHeader, MsDosAttrs, Permissions};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// 머리 하나를 읽는 동안 입력에서 가져올 수 있는 바이트(확장 헤더 사슬이 메모리를 끌어내리지 못하게 한다).
pub(super) const LZH_HEADER_MAX: u64 = 1024 * 1024;

/// 목록에 남은 항목의 위치.
struct Item {
    /// 이 항목의 머리가 시작하는 파일 위치.
    header_start: u64,
    /// 목록에 적은 풀린 크기(읽을 때 머리와 대조한다).
    size: u64,
}

pub(super) struct LzhBackend {
    /// `Listing.entries`와 같은 순서.
    items: Vec<Item>,
}

/// 머리 읽기 예산: 남은 바이트와 넘었는지.
#[derive(Clone)]
struct Meter {
    left: Arc<AtomicU64>,
    tripped: Arc<AtomicBool>,
}

impl Meter {
    /// 다음 머리를 읽기 전에 예산을 채운다.
    fn arm(&self) {
        self.left.store(LZH_HEADER_MAX, Ordering::Relaxed);
    }
    /// 본문을 읽는 동안은 제한하지 않는다(`Guard`가 풀린 양·압축률을 본다).
    fn disarm(&self) {
        self.left.store(u64::MAX, Ordering::Relaxed);
    }
    fn tripped(&self) -> bool {
        self.tripped.load(Ordering::Relaxed)
    }
}

/// 입력을 감싸 예산과 취소·마감을 읽을 때마다 본다.
struct Metered<R> {
    inner: R,
    ctx: ReadCtx,
    meter: Meter,
}

impl<R> Metered<R> {
    fn new(inner: R, ctx: &ReadCtx) -> (Self, Meter) {
        let meter = Meter {
            left: Arc::new(AtomicU64::new(LZH_HEADER_MAX)),
            tripped: Arc::new(AtomicBool::new(false)),
        };
        (
            Self {
                inner,
                ctx: ctx.clone(),
                meter: meter.clone(),
            },
            meter,
        )
    }
}

impl<R: Read> Read for Metered<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(to_io)?;
        let left = self.meter.left.load(Ordering::Relaxed);
        if left == 0 && !buf.is_empty() {
            self.meter.tripped.store(true, Ordering::Relaxed);
            return Err(io::Error::other("lzh header exceeds the read budget"));
        }
        let cap = usize::try_from(left).map_or(buf.len(), |l| l.min(buf.len()));
        let n = self.inner.read(buf.get_mut(..cap).unwrap_or(&mut []))?;
        if left != u64::MAX {
            self.meter
                .left
                .store(left.saturating_sub(n as u64), Ordering::Relaxed);
        }
        Ok(n)
    }
}

impl<R: Seek> Seek for Metered<R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.inner.seek(pos)
    }
}

/// delharc가 올린 오류를 우리 오류로: 취소·마감이 먼저, 머리 예산 초과는 폭탄, 나머지는 입출력 종류로 분류한다.
fn map_lha(e: impl Into<io::Error>, ctx: &ReadCtx, meter: &Meter) -> ViewerError {
    if let Err(c) = ctx.check() {
        return c;
    }
    if meter.tripped() {
        return ViewerError::new(ErrorKind::ArchiveBomb, "lzh header exceeds the size limit");
    }
    from_io(e.into())
}

/// 보통 파일이 아닌 항목인가(디렉터리·볼륨 이름·심볼릭 링크·유닉스 특수 파일).
fn is_special(h: &LhaHeader) -> bool {
    if h.is_directory()
        || h.msdos_attrs
            .intersects(MsDosAttrs::SUBDIR | MsDosAttrs::VOLUME | MsDosAttrs::SYMLINK)
    {
        return true;
    }
    h.parse_unix_permissions().is_some_and(|p| {
        let kind = p & Permissions::TYPE_MASK;
        !kind.is_empty() && kind != Permissions::TYPE_FILE
    })
}

/// 이름 바이트: 수준 2·3은 확장 헤더(경로 + 파일 이름), 수준 0·1은 이름 칸. 경로 구분자 0xFF는 `/`가 된다.
fn raw_name(h: &LhaHeader) -> Vec<u8> {
    let (mut dir, mut file): (&[u8], Option<&[u8]>) = (&[], None);
    for ext in h.iter_extra() {
        match ext {
            [EXT_HEADER_FILENAME, d @ ..] => file = Some(d),
            [EXT_HEADER_PATH, d @ ..] => dir = d,
            _ => {}
        }
    }
    let mut name: Vec<u8> = match file {
        Some(f) => {
            let mut n = dir.to_vec();
            if !matches!(n.last(), None | Some(0xFF | b'/' | b'\\')) {
                n.push(b'/');
            }
            n.extend_from_slice(f);
            n
        }
        None => h.filename.to_vec(),
    };
    for b in &mut name {
        if *b == 0xFF {
            *b = b'/';
        }
    }
    name
}

pub(super) fn list(
    src: Box<dyn ReadSeek>,
    ctx: &ReadCtx,
) -> Result<(Listing, LzhBackend), ViewerError> {
    contained(|| list_headers(src, ctx))
}

fn list_headers(
    src: Box<dyn ReadSeek>,
    ctx: &ReadCtx,
) -> Result<(Listing, LzhBackend), ViewerError> {
    let (metered, meter) = Metered::new(src, ctx);
    let mut lha =
        LhaDecodeReader::new(BufReader::new(metered)).map_err(|e| map_lha(e, ctx, &meter))?;
    let mut infos = Vec::new();
    let mut items = Vec::new();
    let (mut skipped_unsafe, mut name_bytes) = (0usize, 0usize);
    let mut header_start = 0u64;
    let mut i = 0usize;
    loop {
        // 헤더 수를 센다(디렉터리·건너뛰는 항목 포함): 상한을 넘는 헤더는 내용을 보지 않고 거부한다.
        if i >= MAX_ENTRIES {
            return Err(ViewerError::new(
                ErrorKind::TooManyEntries,
                "more than the entry limit",
            ));
        }
        if i.is_multiple_of(256) {
            ctx.check()?;
        }
        let data_start = lha
            .get_mut()
            .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "lzh reader"))?
            .stream_position()
            .map_err(from_io)?;
        let h = lha.header();
        let next_start = data_start
            .checked_add(h.compressed_size)
            .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "lzh packed size"))?;
        if !is_special(h) {
            let raw = raw_name(h);
            if let Some(is_archive) = keep_kind(&raw) {
                if is_unsafe_name(&raw) {
                    skipped_unsafe += 1;
                } else if !raw.ends_with(b"/") {
                    charge_names(&mut name_bytes, raw.len())?;
                    infos.push(ArchiveEntryInfo {
                        index: u32::try_from(i).unwrap_or(u32::MAX),
                        raw_name: raw,
                        size: h.original_size,
                        encrypted: false,
                        is_archive,
                    });
                    items.push(Item {
                        header_start,
                        size: h.original_size,
                    });
                }
            }
        }
        header_start = next_start;
        meter.arm();
        match lha.seek_next_file() {
            Ok(true) => i += 1,
            Ok(false) => break,
            Err(e) => return Err(map_lha(e, ctx, &meter)),
        }
    }
    // 머리 자리에서 파일이 끝나면 delharc는 정상 끝으로 본다. 마지막 본문이 파일보다 길면 잘린 파일이다.
    let len = lha
        .get_mut()
        .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "lzh reader"))?
        .seek(SeekFrom::End(0))
        .map_err(from_io)?;
    if header_start > len {
        return Err(ViewerError::new(
            ErrorKind::Corrupt,
            "lzh data is shorter than its headers say",
        ));
    }
    Ok((
        Listing {
            kind: ArchiveKind::Lzh,
            entries: infos,
            skipped_unsafe,
        },
        LzhBackend { items },
    ))
}

impl Backend for LzhBackend {
    fn read(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        let item = self
            .items
            .get(pos)
            .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))?;
        if item.size > MAX_ENTRY_BYTES {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "entry exceeds the size limit",
            ));
        }
        contained(|| read_entry(src, item, prefix, ctx))
    }
}

fn read_entry(
    src: Box<dyn ReadSeek>,
    item: &Item,
    prefix: Option<usize>,
    ctx: &ReadCtx,
) -> Result<Vec<u8>, ViewerError> {
    let (metered, meter) = Metered::new(src, ctx);
    let (mut counted, packed) = CountRead::new(BufReader::new(metered));
    counted
        .seek(SeekFrom::Start(item.header_start))
        .map_err(from_io)?;
    meter.arm();
    let mut lha = LhaDecodeReader::new(counted).map_err(|e| map_lha(e, ctx, &meter))?;
    // 목록 뒤 파일이 바뀐 경우의 중복 방어: 다른 크기의 머리여도 `read_declared`(길이)·CRC 대조가 같은 경우를 잡는다.
    if lha.header().original_size != item.size {
        return Err(ViewerError::new(
            ErrorKind::Corrupt,
            "lzh entry header changed",
        ));
    }
    if !lha.is_decoder_supported() {
        return Err(ViewerError::new(
            ErrorKind::UnsupportedArchive,
            "lzh compression method",
        ));
    }
    meter.disarm();
    // 압축률은 실제로 읽은 입력 바이트로 본다(머리 부분은 세지 않는다).
    packed.store(0, Ordering::Relaxed);
    let data = {
        let mut guarded = Guard::new(&mut lha, ctx).with_ratio(packed);
        read_declared(&mut guarded, item.size, prefix)?
    };
    // 전체를 읽었을 때만 파일 CRC-16을 대조한다(앞쪽만 읽으면 계산이 끝나지 않는다).
    if prefix.is_none() && !lha.crc_is_ok() {
        return Err(ViewerError::new(ErrorKind::Corrupt, "lzh file crc"));
    }
    Ok(data)
}
