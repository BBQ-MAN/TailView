//! 입력 모으기(M13 #L7): 사용자가 준 경로(파일·폴더)를 변환할 파일 목록으로 편다. 폴더는 이미지 확장자 파일만(`--recursive`면 하위
//! 폴더까지, 링크 폴더는 따라가지 않는다), 항목 수·깊이 상한이 있다. 이름 순서는 자연순이라 결과가 늘 같다.

use crate::cancel::CancelToken;
use crate::collection::{NaturalKey, is_image_path};
use crate::error::{ErrorKind, ViewerError};
use crate::fileops::long_path;
use crate::source::is_rejected_path;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// 하위 폴더를 내려가는 깊이 상한(링크를 따라가지 않아도 폭탄 같은 깊은 트리를 막는다).
pub const MAX_DEPTH: usize = 32;

/// 모은 결과.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Collected {
    pub files: Vec<PathBuf>,
    /// 항목 수 상한에 닿아 뒤를 모으지 않았다.
    pub truncated: bool,
    /// 쓸 수 없는 입력(없음·일반 파일이 아님·거부 경로). 나머지는 계속 모은다.
    pub problems: Vec<(PathBuf, ViewerError)>,
}

struct Walker<'a> {
    out: Collected,
    seen: HashSet<PathBuf>,
    limit: usize,
    recursive: bool,
    cancel: &'a CancelToken,
}

impl Walker<'_> {
    fn full(&self) -> bool {
        self.out.files.len() >= self.limit
    }

    fn push(&mut self, p: PathBuf) {
        if self.full() {
            self.out.truncated = true;
        } else if self.seen.insert(p.clone()) {
            self.out.files.push(p);
        }
    }

    fn problem(&mut self, p: &Path, kind: ErrorKind, why: &str) {
        self.out
            .problems
            .push((p.to_path_buf(), ViewerError::new(kind, why)));
    }

    fn dir(&mut self, dir: &Path, depth: usize) {
        let Ok(rd) = std::fs::read_dir(long_path(dir)) else {
            self.problem(dir, ErrorKind::PermissionDenied, "cannot read folder");
            return;
        };
        let mut entries: Vec<(NaturalKey, PathBuf, std::fs::FileType)> = rd
            .filter_map(Result::ok)
            .filter_map(|e| {
                let t = e.file_type().ok()?;
                Some((
                    NaturalKey::new(&e.file_name().to_string_lossy()),
                    e.path(),
                    t,
                ))
            })
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (_, path, t) in entries {
            if self.cancel.is_cancelled() || self.out.truncated {
                return;
            }
            if t.is_file() && is_image_path(&path) {
                self.push(path);
            } else if t.is_dir() && self.recursive && depth < MAX_DEPTH {
                self.dir(&path, depth + 1);
            }
        }
    }
}

/// `paths`(파일 또는 폴더)에서 변환할 파일을 모은다. 파일은 그대로(확장자와 무관하게 — 내용은 디코드가 판별한다), 폴더는 이미지
/// 확장자 파일만. 최대 `limit`개.
pub fn collect_inputs(
    paths: &[PathBuf],
    recursive: bool,
    limit: usize,
    cancel: &CancelToken,
) -> Collected {
    let mut w = Walker {
        out: Collected::default(),
        seen: HashSet::new(),
        limit,
        recursive,
        cancel,
    };
    // 직접 지정한 파일은 취소돼도 모은다(그래야 일감이 "취소됨"으로 보고한다). 폴더를 훑는 일만 취소를 본다.
    for p in paths {
        if w.out.truncated {
            break;
        }
        if is_rejected_path(p) {
            w.problem(p, ErrorKind::BadPath, "path not allowed");
            continue;
        }
        match std::fs::metadata(long_path(p)) {
            Ok(m) if m.is_dir() => w.dir(p, 0),
            Ok(m) if m.is_file() => w.push(p.clone()),
            Ok(_) => w.problem(p, ErrorKind::NotRegularFile, "not a regular file"),
            Err(e) => w.out.problems.push((p.clone(), e.into())),
        }
    }
    w.out
}

#[cfg(test)]
#[path = "tests_collect.rs"]
mod tests;
