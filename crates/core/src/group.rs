//! RAW+JPG 묶기(M8 #K4). 같은 폴더·같은 이름(확장자 제외, 대소문자 무시)의 파일을 한 그룹으로 보고, 켜면 목록에는
//! **보기용 대표 한 장**만 둔다. 대표는 확장자 우선순위(설정)가 정한다: 목록 앞쪽이 먼저, 목록에 없는 확장자는 맨 뒤이고
//! 그들끼리는 확장자 글자 순이라 결과가 항상 같다. 숨은 짝은 목록에 없으므로 삭제·이동 때는 디스크에서 찾는다(`members_on_disk`).
//! RAW 디코드는 M9다: 그때까지 RAW는 목록에 들어오지 않으므로 지금은 JPG+PNG 같은 짝에서만 효과가 보인다.

use crate::collection::{Entry, IMAGE_EXTENSIONS};
use crate::source::SourceId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// RAW 확장자(소문자). 기본 우선순위의 맨 뒤(= 숨김 쪽)이다.
pub const RAW_EXTENSIONS: [&str; 8] = ["cr2", "cr3", "nef", "arw", "dng", "rw2", "orf", "raf"];
/// 기본 우선순위: 일반 이미지 뒤에 RAW.
pub const DEFAULT_PRIORITY: [&str; 14] = [
    "jpg", "jpeg", "png", "webp", "tif", "tiff", "cr2", "cr3", "nef", "arw", "dng", "rw2", "orf",
    "raf",
];
/// 우선순위 항목 수·한 항목 길이 상한(설정 파일은 믿지 않는다).
pub const MAX_PRIORITY: usize = 32;
const MAX_EXT_LEN: usize = 8;
/// 한 그룹의 최대 구성원 수, 디스크에서 훑는 항목 수 상한.
const MAX_MEMBERS: usize = 32;
const MAX_SCAN: usize = 50_000;

/// 묶기 설정.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupConfig {
    pub enabled: bool,
    /// 소문자 확장자(점 없음), 앞쪽이 먼저 대표가 된다.
    pub priority: Vec<String>,
}

impl Default for GroupConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            priority: DEFAULT_PRIORITY.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

impl GroupConfig {
    #[must_use]
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    #[must_use]
    pub fn with_priority(mut self, priority: Vec<String>) -> Self {
        self.priority = priority;
        self
    }

    fn rank(&self, ext: &str) -> (usize, String) {
        let ext = ext.to_ascii_lowercase();
        let i = self
            .priority
            .iter()
            .position(|p| *p == ext)
            .unwrap_or(self.priority.len());
        (i, ext)
    }

    /// 이 확장자가 그룹 구성원이 될 수 있는가(우선순위 목록·RAW·코어 이미지 확장자).
    fn is_member_ext(&self, ext: &str) -> bool {
        allowed_ext(&ext.to_ascii_lowercase())
    }
}

/// 묶음 구성원(삭제·이동 대상)이 될 수 있는 확장자: 이미지·RAW·기본 우선순위 목록만. 설정에 `docx` 같은 것을 적어도 묶이지 않는다.
fn allowed_ext(e: &str) -> bool {
    RAW_EXTENSIONS.contains(&e) || IMAGE_EXTENSIONS.contains(&e) || DEFAULT_PRIORITY.contains(&e)
}

/// "jpg, .PNG;tif" 같은 글을 확장자 목록으로: 소문자, 영숫자만, 중복·빈 항목 제거, 길이·개수 상한.
pub fn parse_priority(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in text.split([',', ';', ' ', '\t']) {
        let t = t.trim().trim_start_matches('.').to_ascii_lowercase();
        let ok = !t.is_empty()
            && t.len() <= MAX_EXT_LEN
            && t.bytes().all(|b| b.is_ascii_alphanumeric())
            && allowed_ext(&t);
        if ok && !out.contains(&t) && out.len() < MAX_PRIORITY {
            out.push(t);
        }
    }
    out
}

/// (폴더, 소문자 이름 몸통, 확장자 순위).
type Key = (PathBuf, String, (usize, String));

fn split(path: &Path) -> Option<(&Path, String, String)> {
    let stem = path.file_stem()?.to_string_lossy().to_lowercase();
    let ext = path.extension()?.to_string_lossy().into_owned();
    Some((path.parent()?, stem, ext))
}

/// 그룹마다 대표만 남긴 목록(원래 순서 유지). `keep`(지금 열린 파일)은 숨겨질 짝이어도 그 그룹의 대표가 된다.
/// 한 번의 선형 훑기(해시 표 하나)다.
pub fn representatives(list: Vec<Entry>, cfg: &GroupConfig, keep: Option<&SourceId>) -> Vec<Entry> {
    if !cfg.enabled {
        return list;
    }
    let key_of = |e: &Entry| -> Option<Key> {
        let SourceId::File { path } = &e.id else {
            return None;
        };
        let (dir, stem, ext) = split(path)?;
        Some((dir.to_path_buf(), stem, cfg.rank(&ext)))
    };
    // 그룹 → 대표의 (순서 번호, 순위). `keep`이면 순위를 최고로 쳐서 항상 이긴다.
    let mut best: HashMap<(PathBuf, String), (usize, (usize, String))> = HashMap::new();
    let keys: Vec<Option<Key>> = list.iter().map(key_of).collect();
    for (i, (e, k)) in list.iter().zip(&keys).enumerate() {
        let Some((dir, stem, rank)) = k else { continue };
        let rank = if keep == Some(&e.id) {
            (0, String::new())
        } else {
            (rank.0 + 1, rank.1.clone())
        };
        let slot = best.entry((dir.clone(), stem.clone()));
        slot.and_modify(|b| {
            if rank < b.1 {
                *b = (i, rank.clone());
            }
        })
        .or_insert((i, rank));
    }
    list.into_iter()
        .zip(keys)
        .enumerate()
        .filter_map(|(i, (e, k))| match k {
            None => Some(e),
            Some((dir, stem, _)) => best
                .get(&(dir, stem))
                .is_some_and(|b| b.0 == i)
                .then_some(e),
        })
        .collect()
}

/// `path`와 같은 그룹의 파일들(자기 자신이 맨 앞). 같은 폴더에서 같은 이름·그룹 확장자인 **일반 파일**만(링크·폴더 제외).
/// 묶기가 꺼져 있거나 읽을 수 없으면 `[path]`. 폴더 항목은 5만 개까지만 본다.
pub fn members_on_disk(path: &Path, cfg: &GroupConfig) -> Vec<PathBuf> {
    let alone = || vec![path.to_path_buf()];
    if !cfg.enabled {
        return alone();
    }
    let Some((dir, stem, _)) = split(path) else {
        return alone();
    };
    let Ok(rd) = std::fs::read_dir(crate::fileops::long_path(dir)) else {
        return alone();
    };
    let mut out = alone();
    for entry in rd.take(MAX_SCAN).flatten() {
        let p = entry.path();
        let is_file = entry.file_type().is_ok_and(|t| t.is_file());
        let same = split(&p).is_some_and(|(_, s, e)| s == stem && cfg.is_member_ext(&e));
        if is_file && same && p.file_name() != path.file_name() && out.len() < MAX_MEMBERS {
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
#[path = "group_tests.rs"]
mod tests;
