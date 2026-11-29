//! 삭제 모델(K1, threat-model S4). 확인 대화는 코어 상태(`ConfirmDelete`)이고, 대상은 확인창을 띄운 시점의
//! 경로+크기+mtime으로 고정한다. 실행 직전에 같은 파일인지 다시 확인하고 다르면 취소한다. 지우는 일은 `Trasher`가 하며
//! (구현은 UI·플랫폼 쪽), 실패해도 영구 삭제로 대체하지 않는다(이 모듈에는 영구 삭제 코드가 없다).

use crate::error::{ErrorKind, ViewerError};
use crate::source::is_rejected_path;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 휴지통으로 보낼 파일. 확인창 시점의 모습이다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeleteTarget {
    pub path: PathBuf,
    pub len: u64,
    pub mtime: Option<SystemTime>,
    /// 파일 신원. 같은 경로·크기·mtime으로 바꿔치기한 다른 파일을 가려낸다. Unix만 잡는다(`None` = 모름).
    /// shortcut: Windows 파일 ID(`GetFileInformationByHandle`)는 std 안정판에 없다. M10 `tailview-platform`에서 채운다.
    pub identity: Option<FileIdentity>,
}

/// Unix 파일 신원: 장치·inode와 상태 변경 시각(ctime).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    pub dev: u64,
    pub ino: u64,
    pub ctime: i64,
    pub ctime_nsec: i64,
}

#[cfg(unix)]
fn identity_of(meta: &std::fs::Metadata) -> Option<FileIdentity> {
    use std::os::unix::fs::MetadataExt;
    Some(FileIdentity {
        dev: meta.dev(),
        ino: meta.ino(),
        ctime: meta.ctime(),
        ctime_nsec: meta.ctime_nsec(),
    })
}

#[cfg(not(unix))]
fn identity_of(_meta: &std::fs::Metadata) -> Option<FileIdentity> {
    None
}

/// 확인 대화가 열려 있다는 상태. `permanent`면 휴지통 없이 완전히 지우는 확인이다(K1): 기본 선택은 취소이고(Enter = 취소,
/// 확정은 별도 명령) `no_trash`면 휴지통이 없는 위치라 그 이유를 안내한다. `extras`는 RAW+JPG 묶음의 숨은 짝들이다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmDelete {
    pub target: DeleteTarget,
    pub extras: Vec<DeleteTarget>,
    pub permanent: bool,
    pub no_trash: bool,
}

impl ConfirmDelete {
    /// 휴지통 확인.
    pub fn trash(target: DeleteTarget, extras: Vec<DeleteTarget>) -> Self {
        Self {
            target,
            extras,
            permanent: false,
            no_trash: false,
        }
    }

    /// 눈에 보이는 기본 선택이 "취소"인가(완전 삭제는 그렇다).
    pub fn default_is_cancel(&self) -> bool {
        self.permanent
    }

    /// 지울 파일 수(대표 + 짝).
    pub fn count(&self) -> usize {
        1 + self.extras.len()
    }
}

/// 파일을 휴지통으로 옮기는 OS 호출의 추상. 실패는 `ViewerError`로 돌려주고, 영구 삭제로 대신하지 않는다.
pub trait Trasher: std::fmt::Debug + Send + Sync {
    fn trash(&self, path: &Path) -> Result<(), ViewerError>;
}

impl DeleteTarget {
    /// 지금의 파일 모습을 잡는다. 일반 파일만 된다(링크·폴더·장치는 거부).
    pub fn capture(path: &Path) -> Result<Self, ViewerError> {
        if is_rejected_path(path) {
            return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
        }
        let meta = std::fs::symlink_metadata(crate::fileops::long_path(path))?;
        if !meta.file_type().is_file() {
            return Err(ViewerError::new(
                ErrorKind::NotRegularFile,
                "not a regular file",
            ));
        }
        Ok(Self {
            path: path.to_path_buf(),
            len: meta.len(),
            mtime: meta.modified().ok(),
            identity: identity_of(&meta),
        })
    }

    /// 실행 직전의 재확인: 같은 경로가 여전히 같은 일반 파일(크기·mtime·신원 같음)인가. 읽을 수 없으면 `false`.
    pub fn is_unchanged(&self) -> bool {
        Self::capture(&self.path).is_ok_and(|now| &now == self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;
    use std::time::Duration;

    #[test]
    fn capture_records_path_size_and_mtime() {
        let d = TempDir::new();
        let p = d.write("a.png", b"hello");
        let t = DeleteTarget::capture(&p).unwrap();
        assert_eq!((t.path.as_path(), t.len), (p.as_path(), 5));
        assert!(t.mtime.is_some() && t.is_unchanged());
    }

    #[test]
    fn only_regular_files_can_be_captured() {
        let d = TempDir::new();
        let kind = |p: &Path| DeleteTarget::capture(p).unwrap_err().kind;
        assert_eq!(kind(d.path()), ErrorKind::NotRegularFile);
        assert_eq!(kind(&d.path().join("nope.png")), ErrorKind::NotFound);
        #[cfg(unix)]
        {
            let real = d.write("real.png", b"x");
            let link = d.path().join("link.png");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            assert_eq!(kind(&link), ErrorKind::NotRegularFile);
        }
    }

    #[test]
    fn any_change_of_size_mtime_or_existence_fails_the_recheck() {
        let d = TempDir::new();
        let p = d.write("a.png", b"hello");
        let t = DeleteTarget::capture(&p).unwrap();
        // 같은 크기, 다른 mtime.
        let f = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
        f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000))
            .unwrap();
        drop(f);
        assert!(!t.is_unchanged());
        // 크기가 다름.
        let t = DeleteTarget::capture(&p).unwrap();
        d.write("a.png", b"hello world");
        assert!(!t.is_unchanged());
        // 사라짐, 그 자리에 폴더.
        let t = DeleteTarget::capture(&p).unwrap();
        std::fs::remove_file(&p).unwrap();
        assert!(!t.is_unchanged());
        std::fs::create_dir(&p).unwrap();
        assert!(!t.is_unchanged());
    }

    #[cfg(unix)]
    #[test]
    fn a_different_file_with_the_same_name_size_and_mtime_fails_the_recheck_on_unix() {
        let d = TempDir::new();
        let p = d.write("a.png", b"hello");
        let t = DeleteTarget::capture(&p).unwrap();
        // 같은 이름·크기·mtime의 다른 파일(다른 inode)로 바꿔치기.
        let other = d.write("tmp.png", b"world");
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(&other)
            .unwrap();
        f.set_modified(t.mtime.unwrap()).unwrap();
        drop(f);
        std::fs::rename(&other, &p).unwrap();
        let now = DeleteTarget::capture(&p).unwrap();
        assert_eq!(
            (now.len, now.mtime),
            (t.len, t.mtime),
            "시험 전제: 겉모습이 같다"
        );
        assert!(!t.is_unchanged(), "inode가 달라 다른 파일이다");
    }

    #[cfg(unix)]
    #[test]
    fn the_device_inode_and_ctime_are_each_part_of_the_identity_on_unix() {
        let d = TempDir::new();
        let p = d.write("a.png", b"hello");
        let t = DeleteTarget::capture(&p).unwrap();
        let id = t.identity.expect("Unix는 신원을 잡는다");
        assert!(t.is_unchanged());
        for changed in [
            FileIdentity {
                dev: id.dev ^ 1,
                ..id
            },
            FileIdentity {
                ino: id.ino ^ 1,
                ..id
            },
            FileIdentity {
                ctime: id.ctime + 1,
                ..id
            },
            FileIdentity {
                ctime_nsec: id.ctime_nsec + 1,
                ..id
            },
        ] {
            let t = DeleteTarget {
                identity: Some(changed),
                ..t.clone()
            };
            assert!(!t.is_unchanged(), "{changed:?}");
        }
    }
}
