//! 7Z·CB7(솔리드 포함). `sevenz-rust2`는 순수 Rust 코덱(LZMA·LZMA2·BCJ·Delta)만 켠다.
//! 헤더가 선언한 블록 크기·사전·압축률은 한 바이트도 풀기 전에 검사한다. 솔리드 블록은 한 번 순차로 풀며
//! 원하는 항목과 뒤따르는 이웃을 함께 꺼내 캐시에 둔다(넘김 때 같은 블록을 되풀이해 풀지 않는다).

use super::guard::{CountRead, Guard, from_io, read_declared, to_io};
use super::names::is_unsafe_name;
use super::{
    ArchiveEntryInfo, ArchiveKind, Backend, Listing, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_RATIO,
    RATIO_FREE_BYTES, ReadCtx, ReadSeek, SEVENZ_MAX_BLOCK, SEVENZ_MAX_DICT, SEVENZ_MAX_HEADER,
    SolidPlan, charge_names, keep_kind, solid::Sink,
};
use crate::error::{ErrorKind, ViewerError};
use sevenz_rust2::{Archive, BlockDecoder, EncoderMethod, Error, Password};
use std::io::{BufReader, Read};

/// 목록에 남은 항목의 7z 쪽 위치.
struct Item {
    file_index: usize,
    block: usize,
}

pub(super) struct SevenBackend {
    archive: Archive,
    /// `Listing.entries`와 같은 순서(`file_index` 오름차순).
    items: Vec<Item>,
    solid: bool,
}

fn map_seven(e: Error) -> ViewerError {
    match e {
        Error::PasswordRequired | Error::MaybeBadPassword(_) => {
            ViewerError::new(ErrorKind::EncryptedArchive, "password required")
        }
        Error::UnsupportedCompressionMethod(m) => ViewerError::new(
            ErrorKind::UnsupportedArchive,
            format!("compression method {m}"),
        ),
        Error::Unsupported(m) => ViewerError::new(ErrorKind::UnsupportedArchive, m.into_owned()),
        Error::MaxMemLimited { .. } => {
            ViewerError::new(ErrorKind::ArchiveBomb, "decoder memory limit")
        }
        Error::Io(e, _) | Error::FileOpen(e, _) => from_io(e),
        _ => ViewerError::new(ErrorKind::Corrupt, "7z"),
    }
}

fn to_seven(e: ViewerError) -> Error {
    Error::from(to_io(e))
}

/// LZMA(`props[1..5]` = 사전 u32)·LZMA2(`props[0]` = 사전 코드)가 선언한 사전 크기.
fn declared_dict(id: &[u8], props: &[u8]) -> Option<u64> {
    if id == EncoderMethod::ID_LZMA {
        let b: [u8; 4] = props.get(1..5)?.try_into().ok()?;
        Some(u64::from(u32::from_le_bytes(b)))
    } else if id == EncoderMethod::ID_LZMA2 {
        let code = u64::from(*props.first()?);
        match code {
            0..=39 => Some((2 | (code & 1)) << (code / 2 + 11)),
            _ => Some(u64::from(u32::MAX)),
        }
    } else {
        None
    }
}

/// 풀기 전에 헤더 선언만으로 거부할 것을 찾는다: 블록 크기·사전·압축률. 암호 블록 번호도 모은다.
fn check_blocks(archive: &Archive) -> Result<Vec<bool>, ViewerError> {
    let firsts = archive.stream_map.block_first_pack_stream_index();
    let packs = archive.pack_sizes();
    let mut encrypted = Vec::new();
    for (b, block) in archive.blocks.iter().enumerate() {
        let unpacked = block.get_unpack_size();
        if unpacked > SEVENZ_MAX_BLOCK {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "7z block size declaration exceeds limit",
            ));
        }
        let mut enc = false;
        for coder in &block.coders {
            let id = coder.encoder_method_id();
            if id == EncoderMethod::ID_AES256_SHA256 {
                enc = true;
            }
            if declared_dict(id, coder.properties()).is_some_and(|d| d > SEVENZ_MAX_DICT) {
                return Err(ViewerError::new(
                    ErrorKind::ArchiveBomb,
                    "7z dictionary declaration exceeds limit",
                ));
            }
        }
        // 이 블록의 압축된 쪽 크기: 다음 블록의 첫 팩 스트림 앞까지.
        let from = firsts.get(b).copied().unwrap_or(0);
        let to = firsts.get(b + 1).copied().unwrap_or(packs.len());
        let packed: u64 = packs
            .get(from..to.max(from))
            .unwrap_or(&[])
            .iter()
            .fold(0u64, |a, p| a.saturating_add(*p));
        if unpacked > RATIO_FREE_BYTES && unpacked / MAX_RATIO > packed.max(1) {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "7z compression ratio exceeds limit",
            ));
        }
        encrypted.push(enc);
    }
    Ok(encrypted)
}

/// 보통 파일이 아닌가: 윈도 재해석 지점, 유닉스 모드의 파일 종류(상위 16비트, 0x8000 표지).
fn is_special(attrs: u32) -> bool {
    if attrs & 0x400 != 0 {
        return true;
    }
    if attrs & 0x8000 != 0 {
        let kind = (attrs >> 16) & 0o170_000;
        return kind != 0 && kind != 0o100_000;
    }
    false
}

pub(super) fn list(
    src: Box<dyn ReadSeek>,
    ctx: &ReadCtx,
) -> Result<(Listing, SevenBackend), ViewerError> {
    let mut src = BufReader::new(src);
    // 목록 단계는 헤더만 푼다: 헤더 크기·헤더 사전 상한을 블록 풀기 사전 상한(256 MiB)과 따로 낮게 둔다.
    let kb = usize::try_from(SEVENZ_MAX_HEADER / 1024).unwrap_or(usize::MAX);
    let archive =
        Archive::read_with_memory_limit(&mut src, &Password::empty(), kb).map_err(map_seven)?;
    if archive.files.len() > MAX_ENTRIES {
        return Err(ViewerError::new(
            ErrorKind::TooManyEntries,
            format!("{} entries", archive.files.len()),
        ));
    }
    let encrypted_blocks = check_blocks(&archive)?;
    let mut infos = Vec::new();
    let mut items = Vec::new();
    let (mut skipped_unsafe, mut name_bytes) = (0, 0);
    for (i, file) in archive.files.iter().enumerate() {
        if i % 256 == 0 {
            ctx.check()?;
        }
        if file.is_directory()
            || file.is_anti_item
            || !file.has_stream()
            || (file.has_windows_attributes && is_special(file.windows_attributes()))
        {
            continue;
        }
        let raw = file.name().as_bytes();
        let Some(is_archive) = keep_kind(raw) else {
            continue;
        };
        if is_unsafe_name(raw) {
            skipped_unsafe += 1;
            continue;
        }
        let Some(Some(block)) = archive.stream_map.file_block_index.get(i).copied() else {
            continue;
        };
        charge_names(&mut name_bytes, raw.len())?;
        infos.push(ArchiveEntryInfo {
            index: u32::try_from(i).unwrap_or(u32::MAX),
            raw_name: raw.to_vec(),
            size: file.size(),
            encrypted: encrypted_blocks.get(block).copied().unwrap_or(false),
            is_archive,
        });
        items.push(Item {
            file_index: i,
            block,
        });
    }
    let solid = archive.is_solid;
    Ok((
        Listing {
            kind: ArchiveKind::SevenZ,
            entries: infos,
            skipped_unsafe,
        },
        SevenBackend {
            archive,
            items,
            solid,
        },
    ))
}

impl SevenBackend {
    fn pos_of_file(&self, file_index: usize) -> Option<usize> {
        self.items
            .binary_search_by_key(&file_index, |i| i.file_index)
            .ok()
    }

    /// 대상의 블록을 처음부터 순차로 풀며 대상 앞 이웃·대상·뒤따르는 이웃을 `sink`에 낸다(`sink`가 `false`면 멈춘다).
    fn extract(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        plan: &SolidPlan,
        ctx: &ReadCtx,
        sink: Sink<'_>,
    ) -> Result<(), ViewerError> {
        let item = self
            .items
            .get(pos)
            .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))?;
        let start = self
            .archive
            .stream_map
            .block_first_file_index
            .get(item.block)
            .copied()
            .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "7z block index"))?;
        // 압축률은 헤더가 선언한 팩 크기가 아니라 실제로 읽은 입력 바이트로 본다(헤더는 거짓일 수 있다).
        let (mut src, packed) = CountRead::new(BufReader::new(src));
        let password = Password::empty();
        let kb = usize::try_from(SEVENZ_MAX_DICT / 1024).unwrap_or(usize::MAX);
        let decoder = BlockDecoder::new_with_memory_limit(
            1,
            kb,
            item.block,
            &self.archive,
            &password,
            &mut src,
        );
        let mut seen_target = false;
        let mut cursor = start;
        let target_file = item.file_index;
        // 대상 바로 앞 이웃(목록 위치 기준)의 7z 파일 번호.
        let behind_files: Vec<usize> = self
            .items
            .get(pos.saturating_sub(plan.behind)..pos)
            .unwrap_or(&[])
            .iter()
            .map(|i| i.file_index)
            .collect();
        let mut each =
            |entry: &sevenz_rust2::ArchiveEntry, reader: &mut dyn Read| -> Result<bool, Error> {
                while self
                    .archive
                    .files
                    .get(cursor)
                    .is_some_and(|f| !f.has_stream())
                {
                    cursor += 1;
                }
                let file_index = cursor;
                cursor += 1;
                ctx.check().map_err(to_seven)?;
                let mut g = Guard::new(reader, ctx).with_ratio(packed.clone());
                let size = entry.size();
                if !seen_target && file_index == target_file {
                    seen_target = true;
                    let data = read_declared(&mut g, size, plan.prefix).map_err(to_seven)?;
                    return Ok(sink(pos, data) && plan.prefix.is_none());
                }
                // 이웃(대상 앞 몇 개, 대상 뒤 전부)은 메모리로 읽어 내놓고, 나머지는 풀어서 버린다.
                let neighbor = self.pos_of_file(file_index).filter(|_| {
                    size <= plan.max_neighbor && (seen_target || behind_files.contains(&file_index))
                });
                if let Some(p) = neighbor {
                    let data = read_declared(&mut g, size, None).map_err(to_seven)?;
                    return Ok(sink(p, data));
                }
                std::io::copy(&mut g, &mut std::io::sink())?;
                Ok(true)
            };
        decoder.for_each_entries(&mut each).map_err(map_seven)?;
        if seen_target {
            Ok(())
        } else {
            Err(ViewerError::new(
                ErrorKind::Corrupt,
                "entry not found in its 7z block",
            ))
        }
    }
}

impl Backend for SevenBackend {
    fn read(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        let size = self.size_of(pos)?;
        if size > MAX_ENTRY_BYTES {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "entry exceeds the size limit",
            ));
        }
        let plan = SolidPlan {
            prefix,
            behind: 0,
            max_neighbor: 0,
        };
        let mut out = None;
        self.extract(src, pos, &plan, ctx, &mut |_, d| {
            out = Some(d);
            false
        })?;
        out.ok_or_else(|| ViewerError::new(ErrorKind::Internal, "no data"))
    }

    fn is_solid(&self) -> bool {
        self.solid
    }

    fn read_solid(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        plan: &SolidPlan,
        ctx: &ReadCtx,
        sink: Sink<'_>,
    ) -> Result<(), ViewerError> {
        self.extract(src, pos, plan, ctx, sink)
    }
}

impl SevenBackend {
    fn size_of(&self, pos: usize) -> Result<u64, ViewerError> {
        self.items
            .get(pos)
            .and_then(|i| self.archive.files.get(i.file_index))
            .map(sevenz_rust2::ArchiveEntry::size)
            .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_dictionary_sizes_follow_the_lzma_and_lzma2_property_encodings() {
        // LZMA2: 사전 코드 24 = 16 MiB, 18 = 2 MiB, 39 = 3 GiB 쪽, 40 = 4 GiB - 1.
        assert_eq!(
            declared_dict(EncoderMethod::ID_LZMA2, &[24]),
            Some(16 << 20)
        );
        assert_eq!(declared_dict(EncoderMethod::ID_LZMA2, &[18]), Some(2 << 20));
        assert_eq!(declared_dict(EncoderMethod::ID_LZMA2, &[39]), Some(3 << 30));
        assert_eq!(
            declared_dict(EncoderMethod::ID_LZMA2, &[40]),
            Some(u64::from(u32::MAX))
        );
        assert_eq!(declared_dict(EncoderMethod::ID_LZMA2, &[]), None);
        // LZMA: 속성 5바이트 = (lc/lp/pb) + 사전 u32 리틀엔디언.
        let mut props = vec![0x5D];
        props.extend_from_slice(&(300u32 << 20).to_le_bytes());
        assert_eq!(
            declared_dict(EncoderMethod::ID_LZMA, &props),
            Some(300 << 20)
        );
        assert_eq!(declared_dict(EncoderMethod::ID_LZMA, &[0x5D, 1]), None);
        // 다른 코더(BCJ·Delta·COPY)는 사전이 없다.
        assert_eq!(declared_dict(EncoderMethod::ID_COPY, &[]), None);
        const { assert!(300u64 << 20 > SEVENZ_MAX_DICT && 16u64 << 20 <= SEVENZ_MAX_DICT) };
    }

    #[test]
    fn special_attributes_cover_reparse_points_and_unix_file_types() {
        assert!(is_special(0x400));
        assert!(is_special(0x8000 | (0o120_777 << 16)));
        assert!(is_special(0x8000 | (0o060_660 << 16)));
        assert!(!is_special(0x8000 | (0o100_644 << 16)));
        assert!(!is_special(0x20));
        assert!(!is_special(0));
    }
}
