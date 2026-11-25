//! ZIP·CBZ. `zip` 크레이트의 `ZipIterable`(불안정 API, 버전을 고정한다)로 목차를 한 항목씩 훑는다:
//! 항목 수를 먼저 알 수 있어 상한 초과를 목차를 만들기 전에 거부하고, 이름이 같은 항목도 보존된다.

use super::guard::{CountRead, Guard, from_io, read_declared};
use super::names::is_unsafe_name;
use super::{
    ArchiveEntryInfo, ArchiveKind, Backend, Listing, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_RATIO,
    RATIO_FREE_BYTES, ReadCtx, ReadSeek, charge_names, keep_kind,
};
use crate::error::{ErrorKind, ViewerError};
use std::io::BufReader;
use zip::ZipReadOptions;
use zip::read::{Config, OwnedZipFileEntry};
use zip::result::ZipError;
use zip::unstable::read::ZipIterable;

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
        let file = entry
            .as_ref()
            .with_reader(&mut reader, ZipReadOptions::new())
            .map_err(map_zip)?;
        packed.store(0, std::sync::atomic::Ordering::Relaxed);
        let mut guarded = Guard::new(file, ctx).with_ratio(packed);
        read_declared(&mut guarded, size, prefix)
    }
}
