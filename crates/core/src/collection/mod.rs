//! 탐색 목록(architecture.md H1): 폴더·끌어 놓은 묶음(·M4부터 압축)이 `Entry`로 내는 이미지 목록.

mod ext_rules;
mod job;
mod scan;
mod siblings;
mod sort;

pub use ext_rules::{ExtRules, extension_rules, normalize_exts, set_extension_rules};
pub use job::{ScanHook, ScanTask};
pub use scan::{FolderCollection, ScanOptions};
pub use siblings::{SiblingKind, find_sibling};
pub use sort::{NaturalKey, Sort, SortKey, sort_entries};

use crate::source::{FileStamp, SourceId};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// 코어가 읽는 이미지 확장자(소문자). 폴더 스캔·압축 목록·파일 선택창 필터·이름 바꾸기가 모두 이 한 곳을 쓴다(M9a: TIFF·TGA·PNM
/// 계열·QOI·ICO·Radiance HDR·OpenEXR·DDS·PCX, M9b: PSD·PSB·JPEG 2000(`jpx`는 지원 범위 밖이라 뺀다)·JPEG XL·JPEG XR, M9c: AVIF(`avif` 기능)·SVG(z)(`svg` 기능)·RAW 미리보기(CR2·NEF·NRW·ARW·SR2·ORF·RW2·PEF·DNG·CR3·RAF·CRW) 추가). 형식은 확장자가 아니라 내용으로 판별한다: 내용 검사는 디코드 때 한다.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg",
    "jpeg",
    "png",
    "bmp",
    "webp",
    "gif",
    "tif",
    "tiff",
    "tga",
    "pnm",
    "pbm",
    "pgm",
    "ppm",
    "pam",
    "qoi",
    "ico",
    "hdr",
    "exr",
    "dds",
    "pcx",
    "psd",
    "psb",
    "jp2",
    "j2k",
    "j2c",
    "jpf",
    "jxl",
    "jxr",
    "wdp",
    "hdp",
    // 기본 꺼짐 기능의 형식은 그 기능이 켜졌을 때만 목록에 든다(열 수 없는 파일을 목록·썸네일에 올리지 않는다, D-158).
    #[cfg(feature = "avif")]
    "avif",
    #[cfg(feature = "svg")]
    "svg",
    #[cfg(feature = "svg")]
    "svgz",
    "cr2",
    "nef",
    "nrw",
    "arw",
    "sr2",
    "orf",
    "rw2",
    "pef",
    "dng",
    "cr3",
    "raf",
    "crw",
];

/// 목록 하나가 담는 항목 수의 상한(S4 순회 상한과 같다). 놓기·병합도 이를 넘지 못한다.
pub const MAX_LIST_ENTRIES: usize = 200_000;

/// 확장자가 코어 포맷 목록(또는 사용자가 추가한 확장자)에 있고 무시 목록에 없는가(대소문자 무시, `ExtRules`).
pub fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(ext_rules::accepts_global)
}

/// 목록의 항목 하나. `display_name`은 NFC(macOS의 NFD 이름과 같은 글자로 보이게)이고 표시·정렬에만 쓴다.
/// 파일을 여는 것은 항상 `id`(원래 경로)다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: SourceId,
    pub display_name: String,
    pub stamp: FileStamp,
}

impl Entry {
    /// 파일 경로로 만든다. 표시 이름은 마지막 요소를 NFC로 바꾼 것(UTF-8이 아니면 대체 문자).
    pub fn file(path: PathBuf, stamp: FileStamp) -> Self {
        let display_name = path
            .file_name()
            .map(|n| n.to_string_lossy().nfc().collect())
            .unwrap_or_default();
        Self {
            id: SourceId::File { path },
            display_name,
            stamp,
        }
    }

    /// 파일 소스면 그 경로.
    pub fn path(&self) -> Option<&Path> {
        match &self.id {
            SourceId::File { path } => Some(path),
            _ => None,
        }
    }
}

/// 항목을 내는 것. M2는 폴더, M4에서 압축이 더해진다.
pub trait Collection {
    /// 항목들. 순서는 구현이 정한다(`FolderCollection`은 정해지지 않음: `FileList`가 정렬한다).
    fn entries(&self) -> &[Entry];
}

/// 끌어 놓은(또는 고른) 경로들에서 항목을 만든다: 일반 파일이고 이미지 확장자인 것만, 없는 것은 건너뛴다.
/// 같은 경로는 한 번만, 최대 `MAX_LIST_ENTRIES`개(앞에서부터)다. 상한에 닿았는지는 `len()`으로 안다.
/// 사용자가 직접 지정한 경로라 링크는 따라간다(폴더 순회와 다르다). 열 때의 검사는 `SourceReader`가 다시 한다.
pub fn entries_from_paths(paths: &[PathBuf]) -> Vec<Entry> {
    entries_from_paths_limited(paths, MAX_LIST_ENTRIES)
}

fn entries_from_paths_limited(paths: &[PathBuf], limit: usize) -> Vec<Entry> {
    let mut seen = HashSet::new();
    paths
        .iter()
        .filter(|p| is_image_path(p) && !crate::source::is_rejected_path(p) && seen.insert(*p))
        .filter_map(|p| {
            let meta = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
            let stamp = FileStamp {
                len: meta.len(),
                mtime: meta.modified().ok(),
            };
            Some(Entry::file(p.clone(), stamp))
        })
        .take(limit)
        .collect()
}

#[cfg(test)]
mod job_tests;
#[cfg(test)]
mod tests;
