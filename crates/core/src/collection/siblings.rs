//! 형제 폴더·형제 압축 파일 찾기(#B2, D-83). "다음/이전 폴더"는 같은 부모의 형제 폴더를 폴더 이름 자연순으로 훑어 이미지가
//! 있는 첫 폴더를 고른다(비었거나 이미지 없는·못 여는 폴더는 건너뛰고, 끝에서 멈춘다). 압축 안에 있을 때는 같은 폴더의
//! 다음/이전 압축 파일이다. 작업자 스레드에서 부른다(느린 폴더에서 UI를 막지 않게 `CancelToken`을 확인한다). 링크는 따라가지
//! 않고(`file_type`), 점으로 시작하는 폴더(숨김)는 건너뛴다.

use super::NaturalKey;
use crate::archive::{ArchiveHint, archive_hint};
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use crate::source::{find_first_image_cancellable, is_rejected_path};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// 무엇의 형제를 찾는가.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiblingKind {
    /// 이미지가 있는 형제 폴더.
    Folder,
    /// 같은 폴더의 형제 압축 파일.
    Archive,
}

/// 한 번에 살펴보는 형제 수(폴더 안 항목 수) 상한.
const MAX_SIBLINGS: usize = 100_000;
/// 이미지 유무를 확인해 보는 후보 폴더 수 상한(전부 비어 있는 거대한 부모에서 끝없이 읽지 않는다).
const MAX_PROBES: usize = 2_000;

fn order_key(name: &OsString) -> (NaturalKey, OsString) {
    (NaturalKey::new(&name.to_string_lossy()), name.clone())
}

/// `from`(지금 폴더, 또는 지금 압축 파일)의 다음(`forward`)·이전 형제. 더 없으면 `Ok(None)`.
pub fn find_sibling(
    from: &Path,
    forward: bool,
    kind: SiblingKind,
    cancel: &CancelToken,
) -> Result<Option<PathBuf>, ViewerError> {
    let (Some(parent), Some(name)) = (from.parent(), from.file_name()) else {
        return Ok(None); // 루트에는 형제가 없다
    };
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    if is_rejected_path(parent) {
        return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
    }
    cancel.check()?;
    let mut siblings: Vec<((NaturalKey, OsString), PathBuf)> = Vec::new();
    for item in std::fs::read_dir(parent)?.take(MAX_SIBLINGS) {
        cancel.check()?;
        let Ok(item) = item else { continue };
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        let file_name = item.file_name();
        let wanted = match kind {
            SiblingKind::Folder => {
                file_type.is_dir() && !file_name.to_string_lossy().starts_with('.')
            }
            // 지원하지 않는 압축(RAR…)은 건너뛴다: 거기서 멈추면 그 뒤 압축으로 갈 수 없다.
            SiblingKind::Archive => {
                file_type.is_file()
                    && archive_hint(&item.path()) == Some(ArchiveHint::Supported)
                    && !is_rejected_path(&item.path())
            }
        };
        if wanted {
            siblings.push((order_key(&file_name), item.path()));
        }
    }
    siblings.sort_by(|a, b| a.0.cmp(&b.0));
    // 지금 것(이미 사라졌을 수도 있다)의 자리: 키가 더 큰(작은) 첫 후보부터.
    let me = order_key(&name.to_os_string());
    let candidates: Vec<&PathBuf> = if forward {
        siblings
            .iter()
            .filter(|(k, _)| *k > me)
            .map(|(_, p)| p)
            .collect()
    } else {
        siblings
            .iter()
            .rev()
            .filter(|(k, _)| *k < me)
            .map(|(_, p)| p)
            .collect()
    };
    for (probed, cand) in candidates.into_iter().enumerate() {
        cancel.check()?;
        match kind {
            SiblingKind::Archive => return Ok(Some(cand.clone())),
            SiblingKind::Folder => {
                if probed >= MAX_PROBES {
                    return Ok(None);
                }
                if find_first_image_cancellable(cand, cancel).is_ok() {
                    return Ok(Some(cand.clone()));
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::testgen::{Z, zip};
    use crate::testutil::{TempDir, png};

    fn make_dir(d: &TempDir, name: &str, images: &[&str]) -> PathBuf {
        let p = d.path().join(name);
        std::fs::create_dir_all(&p).unwrap();
        for i in images {
            std::fs::write(p.join(i), png(2, 2)).unwrap();
        }
        p
    }

    fn next(from: &Path, fwd: bool) -> Option<String> {
        find_sibling(from, fwd, SiblingKind::Folder, &CancelToken::default())
            .unwrap()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
    }

    #[test]
    fn folders_are_visited_in_natural_name_order_and_stop_at_the_ends() {
        let d = TempDir::new();
        for n in ["ch1", "ch2", "ch10"] {
            make_dir(&d, n, &["a.png"]);
        }
        let ch2 = d.path().join("ch2");
        assert_eq!(
            next(&ch2, true).as_deref(),
            Some("ch10"),
            "자연순: 2 다음은 10"
        );
        assert_eq!(next(&ch2, false).as_deref(), Some("ch1"));
        assert_eq!(
            next(&d.path().join("ch10"), true),
            None,
            "끝에서 멈춘다(순환 없음)"
        );
        assert_eq!(next(&d.path().join("ch1"), false), None);
    }

    #[test]
    fn going_back_picks_the_folder_right_before_not_the_first_one() {
        let d = TempDir::new();
        for n in ["ch1", "ch2", "ch3", "ch4"] {
            make_dir(&d, n, &["a.png"]);
        }
        assert_eq!(next(&d.path().join("ch3"), false).as_deref(), Some("ch2"));
        assert_eq!(next(&d.path().join("ch4"), false).as_deref(), Some("ch3"));
        assert_eq!(next(&d.path().join("ch1"), true).as_deref(), Some("ch2"));
    }

    #[test]
    fn a_hidden_folder_is_never_the_answer_even_when_it_is_the_only_candidate() {
        let d = TempDir::new();
        make_dir(&d, ".a", &["x.png"]);
        make_dir(&d, "b", &["x.png"]);
        make_dir(&d, "c", &["x.png"]);
        make_dir(&d, ".d", &["x.png"]);
        assert_eq!(next(&d.path().join("b"), false), None, "앞쪽은 숨김뿐이다");
        assert_eq!(next(&d.path().join("c"), true), None, "뒤쪽은 숨김뿐이다");
    }

    #[test]
    fn an_unsupported_archive_is_skipped_so_the_user_is_not_stuck_before_it() {
        let d = TempDir::new();
        let z = zip(&[Z::new("a.png", &png(2, 2)).stored()]);
        d.write("v1.zip", &z);
        d.write("v2.rar", b"Rar!");
        d.write("v3.zip", &z);
        let go = |from: &str, fwd| {
            find_sibling(
                &d.path().join(from),
                fwd,
                SiblingKind::Archive,
                &CancelToken::default(),
            )
            .unwrap()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        };
        assert_eq!(go("v1.zip", true).as_deref(), Some("v3.zip"));
        assert_eq!(go("v3.zip", false).as_deref(), Some("v1.zip"));
    }

    #[test]
    fn a_cancelled_search_stops_inside_the_image_probe_too() {
        let d = TempDir::new();
        let a = make_dir(&d, "a", &["x.png"]);
        let c = CancelToken::default();
        c.cancel();
        assert_eq!(
            crate::source::find_first_image_cancellable(&a, &c)
                .unwrap_err()
                .kind,
            ErrorKind::Cancelled
        );
    }

    #[test]
    fn empty_imageless_hidden_and_file_siblings_are_skipped() {
        let d = TempDir::new();
        make_dir(&d, "a", &["x.png"]);
        make_dir(&d, "b_empty", &[]);
        std::fs::write(d.path().join("b_empty").join("note.txt"), b"hi").unwrap();
        make_dir(&d, ".hidden", &["x.png"]);
        std::fs::write(d.path().join("c.png"), png(2, 2)).unwrap(); // 폴더가 아니다
        make_dir(&d, "d", &["x.png"]);
        assert_eq!(next(&d.path().join("a"), true).as_deref(), Some("d"));
        assert_eq!(next(&d.path().join("d"), false).as_deref(), Some("a"));
        // 뒤쪽이 전부 이미지 없는 폴더면 끝이다.
        make_dir(&d, "e_empty", &[]);
        assert_eq!(next(&d.path().join("d"), true), None);
    }

    #[test]
    fn a_current_folder_that_no_longer_exists_still_finds_its_neighbours() {
        let d = TempDir::new();
        make_dir(&d, "a", &["x.png"]);
        make_dir(&d, "c", &["x.png"]);
        let gone = d.path().join("b");
        assert_eq!(next(&gone, true).as_deref(), Some("c"));
        assert_eq!(next(&gone, false).as_deref(), Some("a"));
    }

    #[test]
    fn a_root_a_missing_parent_and_cancellation_are_handled() {
        assert_eq!(
            find_sibling(
                Path::new("/"),
                true,
                SiblingKind::Folder,
                &CancelToken::default()
            )
            .unwrap(),
            None
        );
        let d = TempDir::new();
        let err = find_sibling(
            &d.path().join("nope").join("x"),
            true,
            SiblingKind::Folder,
            &CancelToken::default(),
        )
        .unwrap_err();
        assert_eq!(err.kind, ErrorKind::NotFound);
        make_dir(&d, "a", &["x.png"]);
        let c = CancelToken::default();
        c.cancel();
        assert_eq!(
            find_sibling(&d.path().join("a"), true, SiblingKind::Folder, &c)
                .unwrap_err()
                .kind,
            ErrorKind::Cancelled
        );
    }

    #[test]
    fn archives_move_to_the_next_and_previous_archive_file_of_the_same_folder() {
        let d = TempDir::new();
        let z = zip(&[Z::new("a.png", &png(2, 2)).stored()]);
        for n in ["vol1.zip", "vol2.cbz", "vol10.zip"] {
            d.write(n, &z);
        }
        d.write("notes.txt", b"x");
        make_dir(&d, "dir.zip", &[]); // 폴더는 압축 파일이 아니다
        let name =
            |p: Option<PathBuf>| p.map(|p| p.file_name().unwrap().to_string_lossy().into_owned());
        let go = |from: &str, fwd| {
            name(
                find_sibling(
                    &d.path().join(from),
                    fwd,
                    SiblingKind::Archive,
                    &CancelToken::default(),
                )
                .unwrap(),
            )
        };
        assert_eq!(go("vol1.zip", true).as_deref(), Some("vol2.cbz"));
        assert_eq!(go("vol2.cbz", true).as_deref(), Some("vol10.zip"));
        assert_eq!(go("vol10.zip", true), None);
        assert_eq!(go("vol2.cbz", false).as_deref(), Some("vol1.zip"));
        assert_eq!(go("vol1.zip", false), None);
    }

    #[test]
    fn thousands_of_empty_siblings_end_the_search_instead_of_reading_forever() {
        let d = TempDir::new();
        make_dir(&d, "a", &["x.png"]);
        for i in 0..50 {
            make_dir(&d, &format!("z{i:03}"), &[]);
        }
        assert_eq!(next(&d.path().join("a"), true), None);
    }
}
