//! ZIP·CBZ. `zip` 크레이트의 `ZipIterable`(불안정 API, 버전을 고정한다)로 목차를 한 항목씩 훑는다:
//! 항목 수를 먼저 알 수 있어 상한 초과를 목차를 만들기 전에 거부하고, 이름이 같은 항목도 보존된다.
//! ZIPX(M16, D-251): LZMA·XZ·PPMd·Deflate64는 zip 크레이트가 푼다. 그러나 크레이트는 헤더가 선언한 LZMA 사전(최대 4 GiB)·
//! PPMd 메모리(최대 256 MiB)를 제한 없이 디코더에 넘기므로, 압축 본문 앞부분을 먼저 읽어 상한을 넘으면 거부한다.
//! XZ(방식 95)는 모든 블록의 사전을 보려고 tar.xz와 같은 메모리 한도 디코더로 직접 푼다.

use super::guard::{CountRead, Guard, from_io, read_declared};
use super::names::is_unsafe_name;
use super::{
    ArchiveEntryInfo, ArchiveKind, Backend, Listing, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_RATIO,
    RATIO_FREE_BYTES, ReadCtx, ReadSeek, SEVENZ_MAX_DICT, ZIPX_MAX_PPMD_MEM, charge_names,
    contained, keep_kind, read_up_to,
};
use crate::error::{ErrorKind, ViewerError};
use std::io::{BufReader, Read, Seek, SeekFrom};
use zip::read::{Config, OwnedZipFileEntry};
use zip::result::ZipError;
use zip::unstable::read::ZipIterable;
use zip::{CompressionMethod, ZipReadOptions};

pub(super) struct ZipBackend {
    /// `Listing.entries`와 같은 순서.
    entries: Vec<OwnedZipFileEntry>,
}

fn map_zip(e: ZipError) -> ViewerError {
    match e {
        ZipError::Io(e) => from_io(e),
        ZipError::UnsupportedArchive(m) if m == ZipError::PASSWORD_REQUIRED => {
            ViewerError::new(ErrorKind::EncryptedArchive, "password required")
        }
        ZipError::InvalidPassword => ViewerError::new(ErrorKind::EncryptedArchive, "password"),
        ZipError::UnsupportedArchive(m) => ViewerError::new(ErrorKind::UnsupportedArchive, m),
        ZipError::CompressionMethodNotSupported(m) => ViewerError::new(
            ErrorKind::UnsupportedArchive,
            format!("compression method {m}"),
        ),
        ZipError::FileNotFound => ViewerError::new(ErrorKind::NotFound, "entry"),
        _ => ViewerError::new(ErrorKind::Corrupt, "zip"),
    }
}

/// 보통 파일이 아닌 항목(링크·장치·FIFO…)인가: 유닉스 모드의 파일 종류 비트로 본다.
fn is_special(mode: Option<u32>) -> bool {
    mode.is_some_and(|m| {
        let kind = m & 0o170_000;
        kind != 0 && kind != 0o100_000
    })
}

/// LZMA(방식 14)·PPMd(방식 98)가 압축 본문 맨 앞에 적은 디코더 메모리 선언과 그 상한. 다른 방식이거나 모자라면 `None`.
/// LZMA: 버전 2바이트 + 속성 크기 2바이트 + 속성 1바이트 + 사전 u32. PPMd: u16(차수 4비트·메모리 8비트·복원 4비트).
fn declared_memory(method: CompressionMethod, head: &[u8]) -> Option<(u64, u64)> {
    match method {
        CompressionMethod::Lzma => {
            let dict: [u8; 4] = head.get(5..9)?.try_into().ok()?;
            Some((u64::from(u32::from_le_bytes(dict)), SEVENZ_MAX_DICT))
        }
        CompressionMethod::Ppmd => {
            let p = u16::from_le_bytes(head.get(..2)?.try_into().ok()?);
            Some(((u64::from(p >> 4 & 0xFF) + 1) << 20, ZIPX_MAX_PPMD_MEM))
        }
        _ => None,
    }
}

fn bomb(what: &'static str) -> ViewerError {
    ViewerError::new(ErrorKind::ArchiveBomb, what)
}

/// 항목 본문(압축된 쪽)이 시작하는 위치. zip은 디코더를 처음 읽을 때 만들므로 여기서는 아무것도 풀리지 않는다.
fn body_start(
    entry: &OwnedZipFileEntry,
    reader: &mut (impl Read + Seek),
) -> Result<u64, ViewerError> {
    let file = entry
        .as_ref()
        .with_reader(reader, ZipReadOptions::new())
        .map_err(map_zip)?;
    file.data_start()
        .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "zip entry data start"))
}

pub(super) fn list(
    src: Box<dyn ReadSeek>,
    ctx: &ReadCtx,
) -> Result<(Listing, ZipBackend), ViewerError> {
    let mut zip = ZipIterable::try_new(BufReader::new(src), Config::default()).map_err(map_zip)?;
    if zip.len() > MAX_ENTRIES {
        return Err(ViewerError::new(
            ErrorKind::TooManyEntries,
            format!("{} entries", zip.len()),
        ));
    }
    let mut infos = Vec::new();
    let mut entries = Vec::new();
    let (mut skipped_unsafe, mut name_bytes) = (0, 0);
    for (i, entry) in zip.files().map_err(map_zip)?.enumerate() {
        if i % 256 == 0 {
            ctx.check()?;
        }
        let entry = entry.map_err(map_zip)?;
        if entry.is_dir() || entry.is_symlink() || is_special(entry.unix_mode()) {
            continue;
        }
        let raw = entry.name_raw();
        let Some(is_archive) = keep_kind(raw) else {
            continue;
        };
        if is_unsafe_name(raw) {
            skipped_unsafe += 1;
            continue;
        }
        charge_names(&mut name_bytes, raw.len())?;
        infos.push(ArchiveEntryInfo {
            index: u32::try_from(i).unwrap_or(u32::MAX),
            raw_name: raw.to_vec(),
            size: entry.size(),
            encrypted: entry.encrypted(),
            is_archive,
        });
        entries.push(OwnedZipFileEntry::from(entry));
    }
    Ok((
        Listing {
            kind: ArchiveKind::Zip,
            entries: infos,
            skipped_unsafe,
        },
        ZipBackend { entries },
    ))
}

impl Backend for ZipBackend {
    fn read(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        // ZIPX 디코더(ppmd-rust·lzma-rust2·deflate64)가 깨진 본문 때문에 패닉해도 이 읽기 하나의 `Corrupt`로 끝낸다.
        contained(|| self.read_entry(src, pos, prefix, ctx))
    }
}

impl ZipBackend {
    fn read_entry(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        let entry = self
            .entries
            .get(pos)
            .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))?;
        if entry.encrypted() {
            return Err(ViewerError::new(
                ErrorKind::EncryptedArchive,
                "entry is encrypted",
            ));
        }
        let size = entry.size();
        if size > MAX_ENTRY_BYTES {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "entry exceeds the size limit",
            ));
        }
        // 압축률은 풀린 크기가 16 MiB를 넘는 항목만 본다(그 아래는 절대 상한뿐). 헤더 선언 압축 크기로 빠르게 거르고,
        // 헤더가 거짓일 수 있으니 아래에서 실제 읽은 입력 바이트로 다시 본다.
        if size > RATIO_FREE_BYTES && size / MAX_RATIO > entry.compressed_size().max(1) {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "compression ratio exceeds limit",
            ));
        }
        // 읽은 입력을 센다(헤더 부분은 세지 않으려고 열고 난 뒤 0으로 되돌린다).
        let (mut reader, packed) = CountRead::new(BufReader::new(src));
        let method = entry.compression();
        if matches!(
            method,
            CompressionMethod::Lzma | CompressionMethod::Ppmd | CompressionMethod::Xz
        ) {
            // ZIPX: 디코더가 메모리를 잡기 전에 본문 앞부분의 선언을 본다.
            let start = body_start(entry, &mut reader)?;
            reader.seek(SeekFrom::Start(start)).map_err(from_io)?;
            if method == CompressionMethod::Xz {
                return read_xz(entry, &mut reader, &packed, ctx, prefix);
            }
            let mut head = [0u8; 9];
            let n = read_up_to(&mut reader, &mut head)?;
            let head = head.get(..n).unwrap_or(&[]);
            if declared_memory(method, head).is_some_and(|(d, cap)| d > cap) {
                return Err(bomb("decoder memory declaration exceeds limit"));
            }
        }
        let file = entry
            .as_ref()
            .with_reader(&mut reader, ZipReadOptions::new())
            .map_err(map_zip)?;
        packed.store(0, std::sync::atomic::Ordering::Relaxed);
        let mut guarded = Guard::new(file, ctx).with_ratio(packed);
        read_declared(&mut guarded, size, prefix)
    }
}

/// XZ 방식(95) 항목: 본문을 메모리 한도(사전 `SEVENZ_MAX_DICT`)가 있는 디코더로 직접 푼다. zip 크레이트의 CRC-32 검사를 대신해
/// 전체를 읽었을 때 중앙 디렉터리의 CRC-32와 대조한다.
fn read_xz<R: Read + Seek>(
    entry: &OwnedZipFileEntry,
    reader: &mut R,
    packed: &std::sync::Arc<std::sync::atomic::AtomicU64>,
    ctx: &ReadCtx,
    prefix: Option<usize>,
) -> Result<Vec<u8>, ViewerError> {
    let kb = u32::try_from(SEVENZ_MAX_DICT / 1024).unwrap_or(u32::MAX);
    let body = reader.by_ref().take(entry.compressed_size());
    let xz = lzma_rust2::XzReader::new_mem_limit(body, false, kb);
    packed.store(0, std::sync::atomic::Ordering::Relaxed);
    let mut guarded = Guard::new(xz, ctx).with_ratio(packed.clone());
    let data = read_declared(&mut guarded, entry.size(), prefix)?;
    if prefix.is_none() {
        let mut crc = flate2::Crc::new();
        crc.update(&data);
        if crc.sum() != entry.crc32() {
            return Err(ViewerError::new(ErrorKind::Corrupt, "zip entry crc32"));
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_memory_follows_the_lzma_and_ppmd_header_layouts_and_the_limits() {
        // LZMA: 버전 2 + 속성 크기 2 + 속성 1 + 사전 u32.
        let lzma = |dict: u32| {
            let mut h = vec![0x14, 0x00, 0x05, 0x00, 0x5D];
            h.extend_from_slice(&dict.to_le_bytes());
            h
        };
        let m = CompressionMethod::Lzma;
        assert_eq!(
            declared_memory(m, &lzma(300 << 20)),
            Some((300 << 20, SEVENZ_MAX_DICT))
        );
        assert_eq!(declared_memory(m, &lzma(0)), Some((0, SEVENZ_MAX_DICT)));
        assert_eq!(declared_memory(m, &lzma(1)[..8]), None, "짧은 머리");
        // PPMd: 메모리 = (위 8비트 + 1) MiB, 4비트 차수·4비트 복원 방법은 무관.
        let ppmd = |mb: u16| (((mb - 1) << 4) | 0x2007).to_le_bytes().to_vec();
        let m = CompressionMethod::Ppmd;
        assert_eq!(
            declared_memory(m, &ppmd(1)),
            Some((1 << 20, ZIPX_MAX_PPMD_MEM))
        );
        assert_eq!(
            declared_memory(m, &ppmd(256)),
            Some((256 << 20, ZIPX_MAX_PPMD_MEM))
        );
        assert_eq!(declared_memory(m, &[0x00]), None);
        // 그 밖의 방식은 선언이 없다.
        assert_eq!(declared_memory(CompressionMethod::Deflated, &lzma(1)), None);
        const { assert!(128u64 << 20 == ZIPX_MAX_PPMD_MEM && ZIPX_MAX_PPMD_MEM < 256 << 20) };
    }
}
