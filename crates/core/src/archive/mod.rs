//! 압축 파일 읽기(M4a, threat-model M4 압축 행·S2·S3·S9). 목차만 `Read+Seek`로 읽고 항목은 요청 때 메모리로 푼다.
//! 디스크에 풀지 않고, 항목 이름은 경로로 쓰지 않는다. egui와 무관하다.
//!
//! 지원: ZIP·CBZ·ZIPX(LZMA·XZ·PPMd·Deflate64), 7Z·CB7(솔리드 포함), TAR, TAR+gzip·xz·zstd(.tgz .txz .tzst), 단일 zstd,
//! LZH/LHA·CAB(M16, D-249·D-250).
//! 지원하지 않음: RAR·bz2(D-09·D-19·D-20)·ISO·ACE·ARJ·ALZ·EGG·ZPAQ 등은 형식 이름을 넣은 `UnsupportedArchive`(D-252).
//! 형식은 확장자가 아니라 매직 바이트로 판별한다(확장자는 "압축 파일처럼 보이는가"의 힌트일 뿐).

mod cab;
mod collection;
mod guard;
mod lzh;
pub(crate) mod names;
mod sevenz;
mod solid;
mod store;
mod tarfile;
mod tarwalk;
mod zipfile;

#[cfg(test)]
pub(crate) mod testgen;
#[cfg(test)]
mod tests;

pub use collection::{ArchiveCollection, relabel_entries};
pub use guard::ReadCtx;
pub use names::{
    NameEncoding, clean_display, decode_names, detect_encoding, generated_file_name, is_unsafe_name,
};
pub(crate) use solid::SolidPlan;
pub use store::forget_all as forget_archives;
pub(crate) use store::resolve as resolve_entry;

use crate::collection::is_image_path;
use crate::error::{ErrorKind, ViewerError};
use crate::source::{FileStamp, SourceId, SourceReader};
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const MIB: u64 = 1024 * 1024;

/// 압축 항목 수 상한(목차 작성 중에도 이 수를 넘으면 즉시 중단).
pub const MAX_ENTRIES: usize = 100_000;
/// 항목 하나의 풀린 크기 상한.
pub const MAX_ENTRY_BYTES: u64 = 256 * MIB;
/// 한 번 열기(중첩 합산)의 총 풀림량 상한.
pub const MAX_TOTAL_BYTES: u64 = 2048 * MIB;
/// 이 크기 이하로 풀리는 항목은 압축률을 보지 않는다(절대 상한만).
pub const RATIO_FREE_BYTES: u64 = 16 * MIB;
/// 압축률 상한(풀린 크기 ÷ 압축 크기).
pub const MAX_RATIO: u64 = 200;
/// 항목 이름 바이트 상한.
pub const MAX_NAME_BYTES: usize = 4096;
/// 목록에 남기는 항목 이름 바이트의 합계 상한(항목마다 이름이 여러 곳에 복제되므로 총량을 막는다).
pub const MAX_NAME_TOTAL: usize = 16 * 1024 * 1024;
/// 압축 안의 압축은 이 단계까지.
pub const MAX_NEST_DEPTH: u8 = 1;
/// 한 번 열 때 풀어 보는 중첩 압축 수 상한.
pub const MAX_NESTED_ARCHIVES: usize = 256;
/// 7z 솔리드 블록(풀린 크기) 상한: 헤더 선언값으로 먼저 거부한다.
pub const SEVENZ_MAX_BLOCK: u64 = 1024 * MIB;
/// 7z·xz 사전 상한. ZIPX의 LZMA·XZ 사전에도 쓴다.
pub const SEVENZ_MAX_DICT: u64 = 256 * MIB;
/// ZIPX PPMd 메모리 상한(헤더가 1~256 MiB를 고른다. PPMd는 선언한 메모리를 데이터와 상관없이 잡는다): 넘는 선언은 거부.
pub const ZIPX_MAX_PPMD_MEM: u64 = 128 * MIB;
/// 7z 헤더(풀린 것)와 그 헤더를 푸는 사전의 상한. 라이브러리는 헤더가 선언한 파일 수만큼 항목 객체를 먼저 만든다
/// (수는 풀린 헤더 바이트 수 이하): 최악 할당 ≈ 이 값 × `ArchiveEntry` 크기(약 100바이트).
pub const SEVENZ_MAX_HEADER: u64 = 16 * MIB;
/// zstd 창 크기 상한.
pub const ZSTD_MAX_WINDOW: u64 = 128 * MIB;
/// 한 작업의 시간 상한(디코드 서비스와 같다).
pub const WORK_TIME: Duration = Duration::from_secs(10);
/// 압축 항목 프리페치의 선언 크기 합계 상한(threat-model: 현재 ±2개·합계 256 MiB).
pub const PREFETCH_MAX_BYTES: u64 = 256 * MIB;
/// 솔리드 블록에서 한 번 풀 때 이웃 항목을 함께 담아 두는 캐시 크기(압축 하나당). 기억하는 압축 `STORE_MAX`(4)개의 합계가 256 MiB.
pub const SOLID_CACHE_BYTES: u64 = 64 * MIB;

/// 압축 형식.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArchiveKind {
    Zip,
    SevenZ,
    /// LZH/LHA(M16).
    Lzh,
    /// Windows 캐비닛(M16): MSZIP·무압축·LZX.
    Cab,
    Tar,
    TarGz,
    TarXz,
    TarZst,
    /// 압축하지 않은 파일 하나를 zstd로 감싼 것.
    Zst,
}

/// 매직 바이트로 본 겉 형식(안쪽이 tar인지는 `Archive::open`이 풀어서 본다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Magic {
    Zip,
    SevenZ,
    Gzip,
    Xz,
    Zstd,
    Tar,
    Lzh,
    Cab,
}

/// 머리 바이트로 형식을 판별한다. 알 수 없거나 지원하지 않는(RAR·bz2·ISO…) 것은 `UnsupportedArchive`.
fn detect(head: &[u8]) -> Result<Magic, ViewerError> {
    let starts = |m: &[u8]| head.starts_with(m);
    if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") {
        return Ok(Magic::Zip);
    }
    if starts(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return Ok(Magic::SevenZ);
    }
    if starts(&[0x1F, 0x8B]) {
        return Ok(Magic::Gzip);
    }
    if starts(&[0xFD, b'7', b'z', b'X', b'Z', 0x00]) {
        return Ok(Magic::Xz);
    }
    if starts(&[0x28, 0xB5, 0x2F, 0xFD]) {
        return Ok(Magic::Zstd);
    }
    if starts(b"MSCF") {
        return Ok(Magic::Cab);
    }
    if is_lzh_head(head) {
        return Ok(Magic::Lzh);
    }
    if tarfile::looks_like_tar(head) {
        return Ok(Magic::Tar);
    }
    // RAR(`Rar!`)·bz2(`BZh`)·ISO 등은 여기로 온다.
    Err(ViewerError::new(
        ErrorKind::UnsupportedArchive,
        "not a supported archive",
    ))
}

/// 지원하지 않는 형식의 이름: 머리의 매직 바이트로 먼저, 없으면 확장자로(ISO·UDF는 머리 512바이트에 표지가 없다).
fn unsupported_name(head: &[u8], file_name: Option<&str>) -> Option<&'static str> {
    let starts = |m: &[u8]| head.starts_with(m);
    if starts(b"Rar!") {
        return Some("RAR");
    }
    if starts(b"BZh") && head.get(3).is_some_and(|d| (b'1'..=b'9').contains(d)) {
        return Some("bz2");
    }
    if head.get(7..14) == Some(b"**ACE**") {
        return Some("ACE");
    }
    if starts(&[0x60, 0xEA]) {
        return Some("ARJ");
    }
    if starts(b"ALZ\x01") {
        return Some("ALZ");
    }
    if starts(b"EGGA") {
        return Some("EGG");
    }
    if starts(b"7kSt") {
        return Some("ZPAQ");
    }
    let ext = file_name?.rsplit_once('.')?.1.to_ascii_lowercase();
    unsupported_name_of_ext(&ext)
}

/// 형식 이름이 있으면 그 이름을 담은 `UnsupportedArchive`, 없으면 이름 없는 기존 안내.
fn unsupported_error(name: Option<&str>) -> ViewerError {
    match name {
        Some(n) => ViewerError::new(
            ErrorKind::UnsupportedArchive,
            format!("{}{n}", crate::error::UNSUPPORTED_FORMAT_PREFIX),
        ),
        None => ViewerError::new(ErrorKind::UnsupportedArchive, "not a supported archive"),
    }
}

/// 확장자로만 알아본 지원하지 않는 압축(파일을 열지 않는다)의 오류.
pub(crate) fn unsupported_by_extension(path: &Path) -> ViewerError {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    unsupported_error(ext.as_deref().and_then(unsupported_name_of_ext))
}

fn unsupported_name_of_ext(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "rar" | "cbr" => "RAR",
        "bz2" | "tbz" | "tbz2" => "bz2",
        "iso" => "ISO",
        "udf" => "UDF",
        "ace" | "cba" => "ACE",
        "arj" => "ARJ",
        "egg" => "EGG",
        "alz" => "ALZ",
        "zpaq" => "ZPAQ",
        _ => return None,
    })
}

/// LZH/LHA: 오프셋 2에 방식 표지 `-lh?-`·`-lz?-`·`-pm?-`(예: `-lh5-`)가 있다.
fn is_lzh_head(head: &[u8]) -> bool {
    matches!(head.get(2..7), Some([b'-', b'l', b'h' | b'z', c, b'-']) if c.is_ascii_alphanumeric())
        || matches!(head.get(2..7), Some([b'-', b'p', b'm', c, b'-']) if c.is_ascii_alphanumeric())
}

/// 확장자로 본 "압축 파일처럼 보이는가".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveHint {
    /// 지원하는 형식이다(열어서 매직으로 확인한다).
    Supported,
    /// 알려진 지원 밖 형식(RAR·bz2·ISO…): 열면 "<이름> 형식은 아직 지원하지 않습니다".
    Unsupported,
}

/// 경로의 확장자가 압축 파일이면 힌트를 돌려준다. 이미지 확장자 등은 `None`.
pub fn archive_hint(path: &Path) -> Option<ArchiveHint> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    let ext = name.rsplit_once('.')?.1;
    match ext {
        "zip" | "zipx" | "cbz" | "7z" | "cb7" | "tar" | "tgz" | "txz" | "tzst" | "zst" | "lzh"
        | "lha" | "cab" => Some(ArchiveHint::Supported),
        "gz" | "xz"
            if name
                .strip_suffix(&format!(".{ext}"))
                .is_some_and(|s| s.ends_with(".tar")) =>
        {
            Some(ArchiveHint::Supported)
        }
        _ if unsupported_name_of_ext(ext).is_some() => Some(ArchiveHint::Unsupported),
        _ => None,
    }
}

/// 중첩 압축으로 볼 이름인가(바깥 압축 안에서 풀어 볼 후보). 단일 zstd(`.png.zst`)는 이미지 취급이라 제외.
fn is_nested_archive_name(display: &str) -> bool {
    let lower = display.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
    match ext {
        "zip" | "zipx" | "cbz" | "7z" | "cb7" | "tar" | "tgz" | "txz" | "tzst" | "lzh" | "lha"
        | "cab" => true,
        "gz" | "xz" | "zst" => lower
            .strip_suffix(&format!(".{ext}"))
            .is_some_and(|s| s.ends_with(".tar")),
        _ => false,
    }
}

/// 목록에 남는 항목 하나: 이미지이거나 중첩 압축.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveEntryInfo {
    /// 압축 전체 표에서의 위치(디렉터리 등을 포함한 순서). `SourceId`와 캐시 키에 들어간다.
    pub index: u32,
    /// 원래 이름 바이트(부호를 모른다).
    pub raw_name: Vec<u8>,
    /// 선언된 풀린 크기.
    pub size: u64,
    /// 암호가 걸렸다(읽으면 `EncryptedArchive`).
    pub encrypted: bool,
    /// 이미지가 아니라 안쪽 압축 파일이다(중첩).
    pub is_archive: bool,
}

/// 목차.
#[derive(Clone, Debug)]
pub struct Listing {
    pub kind: ArchiveKind,
    pub entries: Vec<ArchiveEntryInfo>,
    /// 위험한 이름(경로 탈출 등)이라 뺀 항목 수.
    pub skipped_unsafe: usize,
}

/// 읽기·탐색이 되는 바이트 원천.
pub(crate) trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}

#[derive(Debug)]
struct SharedBytes(Arc<Vec<u8>>);

impl AsRef<[u8]> for SharedBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

/// 압축 파일의 출처: 디스크의 파일(지문 확인) 또는 메모리(중첩 압축·시험).
#[derive(Clone, Debug)]
pub(crate) enum Origin {
    File { path: PathBuf, stamp: FileStamp },
    Memory(Arc<Vec<u8>>),
}

impl Origin {
    /// 새 핸들로 연다. 파일은 한 번 열고 핸들로 종류·크기·지문을 확인한다(S3).
    pub(crate) fn open(&self) -> Result<Box<dyn ReadSeek>, ViewerError> {
        match self {
            Self::File { path, stamp } => {
                let open = SourceReader.open(
                    &SourceId::File { path: path.clone() },
                    crate::limits::Limits::default().max_file_bytes(),
                )?;
                if open.stamp != *stamp {
                    return Err(ViewerError::new(
                        ErrorKind::Io,
                        "archive changed while open",
                    ));
                }
                Ok(Box::new(open.into_file()?))
            }
            Self::Memory(bytes) => Ok(Box::new(Cursor::new(SharedBytes(Arc::clone(bytes))))),
        }
    }

    /// 이 원천의 이름 힌트(단일 zstd의 안쪽 이름용).
    fn name_hint(&self) -> Option<String> {
        match self {
            Self::File { path, .. } => path.file_name().map(|n| n.to_string_lossy().into_owned()),
            Self::Memory(_) => None,
        }
    }
}

/// 형식별 구현. `pos`는 `Listing.entries`의 위치다.
pub(crate) trait Backend: Send + Sync {
    /// 항목 하나를 푼다(`prefix`면 앞쪽만).
    fn read(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError>;

    /// 솔리드(앞의 데이터를 풀어야 뒤를 읽는) 형식인가.
    fn is_solid(&self) -> bool {
        false
    }

    /// 솔리드: 대상 위치부터 순차로 풀며 항목(대상 앞 이웃, 대상, 뒤따르는 이웃)을 `sink`에 내놓는다. `sink`가 `false`를
    /// 돌려주면 멈춘다. 처음부터 풀어 가므로 대상 앞은 버려진다.
    fn read_solid(
        &self,
        _src: Box<dyn ReadSeek>,
        _pos: usize,
        _plan: &SolidPlan,
        _ctx: &ReadCtx,
        _sink: solid::Sink<'_>,
    ) -> Result<(), ViewerError> {
        Err(ViewerError::new(ErrorKind::Internal, "not a solid archive"))
    }
}

/// 열린 압축 하나: 목차와 읽기 방법. 프로세스 안에서 `store`가 몇 개를 기억한다.
pub struct Archive {
    origin: Origin,
    listing: Listing,
    backend: Arc<dyn Backend>,
    depth: u8,
    solid: Arc<solid::SolidShared>,
}

impl Drop for Archive {
    fn drop(&mut self) {
        // 기억에서 빠지면 돌고 있는 이어 풀기를 멈추고 캐시를 돌려준다.
        self.solid.shutdown();
    }
}

impl std::fmt::Debug for Archive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Archive")
            .field("kind", &self.listing.kind)
            .field("entries", &self.listing.entries.len())
            .field("depth", &self.depth)
            .finish_non_exhaustive()
    }
}

/// 목록에 남기는 이름 하나를 합계에 더한다. 합계가 `MAX_NAME_TOTAL`을 넘으면 목록을 중단한다.
fn charge_names(total: &mut usize, len: usize) -> Result<(), ViewerError> {
    *total = total.saturating_add(len);
    if *total > MAX_NAME_TOTAL {
        return Err(ViewerError::new(
            ErrorKind::ArchiveBomb,
            "entry names exceed the total size limit",
        ));
    }
    Ok(())
}

/// 이미지 이름이거나 중첩 압축 이름이면 목록에 남긴다. 이름은 부호를 모르므로 바이트 확장자로 본다(ASCII 확장자).
fn keep_kind(raw: &[u8]) -> Option<bool> {
    let name = String::from_utf8_lossy(raw);
    let tail = name.rsplit(['/', '\\']).next().unwrap_or("");
    if is_image_path(Path::new(tail)) {
        Some(false)
    } else if is_nested_archive_name(tail) {
        Some(true)
    } else {
        None
    }
}

impl Archive {
    /// 원천을 열어 목차를 만든다. `depth`는 중첩 단계(바깥 압축 0, 안쪽 1).
    pub(crate) fn open(origin: Origin, depth: u8, ctx: &ReadCtx) -> Result<Arc<Self>, ViewerError> {
        Self::open_with(origin, depth, ctx, SOLID_CACHE_BYTES)
    }

    /// `open`에 솔리드 캐시 크기를 준다(시험이 작은 캐시로 폴백을 본다).
    pub(crate) fn open_with(
        origin: Origin,
        depth: u8,
        ctx: &ReadCtx,
        cache_bytes: u64,
    ) -> Result<Arc<Self>, ViewerError> {
        Self::open_tuned(origin, depth, ctx, solid::SolidShared::new(cache_bytes))
    }

    /// `open_with`에 이어 풀기 상태(캐시 크기·쉬는 패스의 대기 시간)까지 직접 준다.
    pub(crate) fn open_tuned(
        origin: Origin,
        depth: u8,
        ctx: &ReadCtx,
        solid: Arc<solid::SolidShared>,
    ) -> Result<Arc<Self>, ViewerError> {
        ctx.check()?;
        let mut src = origin.open()?;
        let mut head = vec![0u8; 512];
        let n = read_up_to(&mut src, &mut head)?;
        head.truncate(n);
        src.rewind()?;
        let hint = origin.name_hint();
        let magic = detect(&head).map_err(|e| {
            unsupported_name(&head, hint.as_deref()).map_or(e, |n| unsupported_error(Some(n)))
        })?;
        let (listing, backend): (Listing, Arc<dyn Backend>) = match magic {
            Magic::Zip => {
                zipfile::list(src, ctx).map(|(l, b)| (l, Arc::new(b) as Arc<dyn Backend>))?
            }
            Magic::SevenZ => {
                sevenz::list(src, ctx).map(|(l, b)| (l, Arc::new(b) as Arc<dyn Backend>))?
            }
            Magic::Lzh => lzh::list(src, ctx).map(|(l, b)| (l, Arc::new(b) as Arc<dyn Backend>))?,
            Magic::Cab => cab::list(src, ctx).map(|(l, b)| (l, Arc::new(b) as Arc<dyn Backend>))?,
            Magic::Tar => {
                tarfile::list_plain(src, ctx).map(|(l, b)| (l, Arc::new(b) as Arc<dyn Backend>))?
            }
            Magic::Gzip | Magic::Xz | Magic::Zstd => {
                tarfile::list_compressed(&origin, magic, hint.as_deref(), ctx)
                    .map(|(l, b)| (l, Arc::new(b) as Arc<dyn Backend>))?
            }
        };
        Ok(Arc::new(Self {
            origin,
            listing,
            backend,
            depth,
            solid,
        }))
    }

    /// 형식.
    pub fn kind(&self) -> ArchiveKind {
        self.listing.kind
    }

    /// 목록에 남은 항목(이미지·중첩 압축). 압축 안의 순서.
    pub fn entries(&self) -> &[ArchiveEntryInfo] {
        &self.listing.entries
    }

    /// 위험한 이름이라 뺀 항목 수.
    pub fn skipped_unsafe(&self) -> usize {
        self.listing.skipped_unsafe
    }

    /// 솔리드 블록을 처음부터 푼 횟수(측정·시험용).
    pub fn solid_passes(&self) -> u64 {
        self.solid.passes()
    }

    /// 솔리드 캐시 바이트가 가장 컸던 때(측정·시험용).
    pub fn solid_cache_peak(&self) -> u64 {
        self.solid.peak()
    }

    /// 중첩 단계(바깥 0).
    pub fn depth(&self) -> u8 {
        self.depth
    }

    fn pos_of(&self, index: u32) -> Result<usize, ViewerError> {
        self.listing
            .entries
            .binary_search_by_key(&index, |e| e.index)
            .map_err(|_| ViewerError::new(ErrorKind::NotFound, "no such entry"))
    }

    /// 항목 `index`(압축 전체 표의 위치)를 푼다. `prefix`면 앞쪽만. 풀린 크기 상한·압축률·합계·취소·시간은 `ctx`가 강제한다.
    pub fn read_entry(
        &self,
        index: u32,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        let pos = self.pos_of(index)?;
        let info = self
            .listing
            .entries
            .get(pos)
            .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))?;
        if info.encrypted {
            return Err(ViewerError::new(
                ErrorKind::EncryptedArchive,
                "entry is encrypted",
            ));
        }
        if info.size > MAX_ENTRY_BYTES {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "entry exceeds the size limit",
            ));
        }
        ctx.check()?;
        if self.backend.is_solid() {
            return self.read_solid(pos, info.size, prefix, ctx);
        }
        self.backend.read(self.origin.open()?, pos, prefix, ctx)
    }

    fn read_solid(
        &self,
        pos: usize,
        size: u64,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        let data = self
            .solid
            .fetch(&self.backend, &self.origin, pos, size, prefix, ctx)?;
        Ok(solid::cut(data, prefix))
    }

    /// 이 압축 안의 중첩 압축 항목을 바깥 압축으로 풀어 한 단계 더 연다. 이미 중첩 안이면 `NestedTooDeep`.
    pub(crate) fn open_nested(
        &self,
        index: u32,
        ctx: &ReadCtx,
    ) -> Result<Arc<Archive>, ViewerError> {
        if self.depth >= MAX_NEST_DEPTH {
            return Err(ViewerError::new(
                ErrorKind::NestedTooDeep,
                "archive inside archive inside archive",
            ));
        }
        let pos = self.pos_of(index)?;
        let is_archive = self.listing.entries.get(pos).is_some_and(|e| e.is_archive);
        if !is_archive {
            return Err(ViewerError::new(
                ErrorKind::UnsupportedArchive,
                "entry is not an archive",
            ));
        }
        let bytes = self.read_entry(index, None, ctx)?;
        Self::open(Origin::Memory(Arc::new(bytes)), self.depth + 1, ctx)
    }
}

/// 의존 크레이트가 입력 때문에 패닉하면(cab 0.6.0의 알려진 2건, delharc 헤더 파서의 단언 등) 그 호출 하나를 `Corrupt`로 끝낸다.
/// 안전망일 뿐 허가가 아니다: 패닉이 나는 입력은 시험으로 박아 고치거나 선검사로 막는다.
pub(crate) fn contained<T>(f: impl FnOnce() -> Result<T, ViewerError>) -> Result<T, ViewerError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
        #[cfg(test)]
        CONTAINED_PANICS.with(|c| c.set(c.get() + 1));
        Err(ViewerError::new(ErrorKind::Corrupt, "decoder panic"))
    })
}

// 시험용: 이 스레드에서 `contained`가 잡은 패닉 수(훑기 시험이 "잡힌 패닉 0"을 확인한다).
#[cfg(test)]
thread_local! {
    pub(crate) static CONTAINED_PANICS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 버퍼가 찰 때까지(또는 끝까지) 읽는다.
fn read_up_to(src: &mut dyn Read, buf: &mut [u8]) -> Result<usize, ViewerError> {
    let mut got = 0;
    while got < buf.len() {
        let part = buf.get_mut(got..).unwrap_or(&mut []);
        let n = src.read(part).map_err(guard::from_io)?;
        if n == 0 {
            break;
        }
        got += n;
    }
    Ok(got)
}

/// 퍼저가 부르는 동기 함수: 바이트 덩어리에서 목차를 만든다(디스크를 만지지 않는다).
pub fn archive_list(data: &[u8]) -> Result<Listing, ViewerError> {
    let ctx = ReadCtx::default();
    let a = Archive::open(Origin::Memory(Arc::new(data.to_vec())), 0, &ctx)?;
    Ok(a.listing.clone())
}

/// 퍼저가 부르는 동기 함수: 목차의 `index`번 항목을 푼다.
pub fn archive_read(data: &[u8], index: u32) -> Result<Vec<u8>, ViewerError> {
    let ctx = ReadCtx::default();
    let a = Archive::open(Origin::Memory(Arc::new(data.to_vec())), 0, &ctx)?;
    a.read_entry(index, None, &ctx)
}
