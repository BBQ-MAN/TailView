use super::atomic::*;
use crate::cancel::CancelToken;
use crate::error::ErrorKind;
use crate::testutil::TempDir;
use std::io::{Cursor, Read};
use std::path::Path;

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn kind(r: Result<Written, crate::ViewerError>) -> ErrorKind {
    r.unwrap_err().kind
}

/// 앞쪽을 읽다가 오류로 끊기는 읽기.
struct Failing {
    left: usize,
}
impl Read for Failing {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.left == 0 {
            return Err(std::io::Error::other("boom"));
        }
        let n = self.left.min(buf.len());
        buf.iter_mut().take(n).for_each(|b| *b = 7);
        self.left -= n;
        Ok(n)
    }
}

/// 처음 읽을 때 취소 표지를 켜는 읽기.
struct CancelsAfterFirst<'a> {
    token: &'a CancelToken,
    sent: bool,
}
impl Read for CancelsAfterFirst<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.sent {
            self.token.cancel();
        }
        self.sent = true;
        buf.iter_mut().for_each(|b| *b = 1);
        Ok(buf.len())
    }
}

#[test]
fn write_bytes_creates_exactly_the_file_and_leaves_no_temp() {
    let d = TempDir::new();
    let w = write_bytes(d.path(), "out.png", b"hello", Collision::Fail).unwrap();
    assert_eq!(w.path, d.path().join("out.png"));
    assert_eq!(w.len, 5);
    assert_eq!(std::fs::read(&w.path).unwrap(), b"hello");
    assert_eq!(names(d.path()), ["out.png"]);
}

#[test]
fn suffix_mode_never_overwrites_and_counts_up() {
    let d = TempDir::new();
    d.write("a.png", b"original");
    let w1 = write_bytes(d.path(), "a.png", b"one", Collision::Suffix).unwrap();
    let w2 = write_bytes(d.path(), "a.png", b"two", Collision::Suffix).unwrap();
    assert_eq!(w1.path.file_name().unwrap(), "a (2).png");
    assert_eq!(w2.path.file_name().unwrap(), "a (3).png");
    assert_eq!(std::fs::read(d.path().join("a.png")).unwrap(), b"original");
    assert_eq!(names(d.path()), ["a (2).png", "a (3).png", "a.png"]);
}

#[test]
fn fail_mode_reports_already_exists_and_changes_nothing() {
    let d = TempDir::new();
    d.write("a.png", b"original");
    assert_eq!(
        kind(write_bytes(d.path(), "a.png", b"new", Collision::Fail)),
        ErrorKind::AlreadyExists
    );
    assert_eq!(std::fs::read(d.path().join("a.png")).unwrap(), b"original");
    assert_eq!(names(d.path()), ["a.png"]);
}

#[test]
fn replace_mode_swaps_in_the_new_content_atomically() {
    let d = TempDir::new();
    d.write("a.png", b"original");
    write_bytes(d.path(), "a.png", b"new", Collision::Replace).unwrap();
    assert_eq!(std::fs::read(d.path().join("a.png")).unwrap(), b"new");
    assert_eq!(names(d.path()), ["a.png"]);
}

#[cfg(unix)]
#[test]
fn a_symlink_at_the_destination_is_never_written_through() {
    let d = TempDir::new();
    let outside = TempDir::new();
    let target = outside.write("victim.txt", b"keep me");
    std::os::unix::fs::symlink(&target, d.path().join("a.png")).unwrap();
    // 접미사: 링크는 건드리지 않고 다른 이름으로.
    let w = write_bytes(d.path(), "a.png", b"data", Collision::Suffix).unwrap();
    assert_eq!(w.path.file_name().unwrap(), "a (2).png");
    assert_eq!(std::fs::read(&target).unwrap(), b"keep me");
    // 실패 모드·덮어쓰기 모드: 링크를 거부한다.
    assert_eq!(
        kind(write_bytes(d.path(), "a.png", b"data", Collision::Fail)),
        ErrorKind::AlreadyExists
    );
    assert_eq!(
        kind(write_bytes(d.path(), "a.png", b"data", Collision::Replace)),
        ErrorKind::NotRegularFile
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"keep me");
}

#[test]
fn bad_names_and_bad_directories_are_rejected_before_anything_is_created() {
    let d = TempDir::new();
    for bad in ["", "..", "a/b.png", "x\\y.png", "con", "a.png."] {
        assert_eq!(
            kind(write_bytes(d.path(), bad, b"x", Collision::Suffix)),
            ErrorKind::BadName,
            "{bad:?}"
        );
    }
    assert!(names(d.path()).is_empty());
    assert_eq!(
        kind(write_bytes(
            &d.path().join("nope"),
            "a.png",
            b"x",
            Collision::Fail
        )),
        ErrorKind::NotFound
    );
    let f = d.write("file", b"x");
    assert!(write_bytes(&f, "a.png", b"x", Collision::Fail).is_err());
    assert_eq!(names(d.path()), ["file"]);
}

fn run(
    d: &Path,
    src: &mut dyn Read,
    expect: Option<u64>,
    token: &CancelToken,
    sum: &mut u64,
) -> Result<Written, crate::ViewerError> {
    let mut on = |n: u64| *sum += n;
    let mut io = Io {
        cancel: token,
        on_bytes: &mut on,
        fs: &RealFs,
    };
    write_new(d, "out.bin", src, expect, true, Collision::Suffix, &mut io)
}

#[test]
fn a_read_failure_halfway_leaves_no_file_and_no_temp() {
    let d = TempDir::new();
    d.write("keep.txt", b"k");
    let mut sum = 0;
    let r = run(
        d.path(),
        &mut Failing { left: 700_000 },
        None,
        &CancelToken::default(),
        &mut sum,
    );
    assert!(r.is_err());
    assert_eq!(names(d.path()), ["keep.txt"]);
}

#[test]
fn cancelling_halfway_stops_and_cleans_up() {
    let d = TempDir::new();
    let token = CancelToken::default();
    let mut sum = 0;
    let r = run(
        d.path(),
        &mut CancelsAfterFirst {
            token: &token,
            sent: false,
        },
        None,
        &token,
        &mut sum,
    );
    assert_eq!(kind(r), ErrorKind::Cancelled);
    assert!(names(d.path()).is_empty());
    assert!(sum > 0 && sum < 10_000_000, "한 덩어리 뒤에 멈춘다: {sum}");
}

#[test]
fn a_source_whose_length_differs_from_the_expected_one_is_rejected() {
    let d = TempDir::new();
    let data = vec![3u8; 1000];
    let mut sum = 0;
    let t = CancelToken::default();
    // 짧음
    assert_eq!(
        kind(run(
            d.path(),
            &mut Cursor::new(&data),
            Some(2000),
            &t,
            &mut sum
        )),
        ErrorKind::SourceChanged
    );
    // 김(자라는 파일): 기대 길이를 넘는 순간 멈춘다.
    assert_eq!(
        kind(run(
            d.path(),
            &mut Cursor::new(&data),
            Some(10),
            &t,
            &mut sum
        )),
        ErrorKind::SourceChanged
    );
    assert!(names(d.path()).is_empty());
}

#[test]
fn progress_counts_every_byte_once_for_a_multi_chunk_write() {
    let d = TempDir::new();
    let data = vec![9u8; 700_000];
    let mut sum = 0;
    let w = run(
        d.path(),
        &mut Cursor::new(&data),
        Some(700_000),
        &CancelToken::default(),
        &mut sum,
    )
    .unwrap();
    assert_eq!((sum, w.len), (700_000, 700_000));
    assert_eq!(std::fs::read(w.path).unwrap(), data);
}

/// 하드 링크를 못 쓰는 파일 시스템(FAT·일부 네트워크 폴더)을 흉내 낸다.
struct NoLinks;
impl Fs for NoLinks {
    fn hard_link(&self, _: &Path, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
    fn rename(&self, a: &Path, b: &Path) -> std::io::Result<()> {
        RealFs.rename(a, b)
    }
}

#[test]
fn without_hard_links_the_commit_still_refuses_to_clobber() {
    let d = TempDir::new();
    d.write("out.bin", b"original");
    let mut on = |_: u64| {};
    let t = CancelToken::default();
    let mut io = Io {
        cancel: &t,
        on_bytes: &mut on,
        fs: &NoLinks,
    };
    let w = write_new(
        d.path(),
        "out.bin",
        &mut Cursor::new(b"new"),
        None,
        false,
        Collision::Suffix,
        &mut io,
    )
    .unwrap();
    assert_eq!(w.path.file_name().unwrap(), "out (2).bin");
    assert_eq!(
        std::fs::read(d.path().join("out.bin")).unwrap(),
        b"original"
    );
    let r = write_new(
        d.path(),
        "out.bin",
        &mut Cursor::new(b"new"),
        None,
        false,
        Collision::Fail,
        &mut io,
    );
    assert_eq!(kind(r), ErrorKind::AlreadyExists);
    assert_eq!(names(d.path()), ["out (2).bin", "out.bin"]);
}

#[cfg(unix)]
#[test]
fn a_read_only_directory_is_a_permission_error_that_keeps_the_directory_clean() {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new();
    let ro = d.path().join("ro");
    std::fs::create_dir(&ro).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
    let r = write_bytes(&ro, "a.png", b"x", Collision::Suffix);
    let still_empty = names(&ro).is_empty();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
    // root로 돌 때는 막히지 않는다.
    if let Err(e) = r {
        assert_eq!(e.kind, ErrorKind::PermissionDenied);
        assert!(still_empty);
    }
}

#[test]
fn io_errors_for_a_full_disk_and_an_existing_name_have_their_own_kinds() {
    use crate::ViewerError;
    let full = ViewerError::from(std::io::Error::from(std::io::ErrorKind::StorageFull));
    assert_eq!(full.kind, ErrorKind::DiskFull);
    let dup = ViewerError::from(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
    assert_eq!(dup.kind, ErrorKind::AlreadyExists);
}

/// 링크가 안 되는 파일 시스템 + rename 직전에 목적지가 예약돼 있는지 보는 이음새.
struct Spy {
    saw_reserved: std::sync::atomic::AtomicBool,
    fail_rename: bool,
    link_error: std::io::ErrorKind,
}
impl Fs for Spy {
    fn hard_link(&self, _: &Path, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::from(self.link_error))
    }
    fn rename(&self, a: &Path, b: &Path) -> std::io::Result<()> {
        self.saw_reserved
            .store(b.exists(), std::sync::atomic::Ordering::SeqCst);
        if self.fail_rename {
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        }
        RealFs.rename(a, b)
    }
}

fn spy(fail_rename: bool, link_error: std::io::ErrorKind) -> Spy {
    Spy {
        saw_reserved: Default::default(),
        fail_rename,
        link_error,
    }
}

#[test]
fn the_fallback_reserves_the_destination_before_it_renames() {
    let d = TempDir::new();
    d.write("tmp.bin", b"data");
    let s = spy(false, std::io::ErrorKind::Unsupported);
    place_no_clobber(&s, &d.path().join("tmp.bin"), &d.path().join("out.bin")).unwrap();
    assert!(
        s.saw_reserved.load(std::sync::atomic::Ordering::SeqCst),
        "rename 때 이름이 이미 예약돼 있어야 한다"
    );
    assert_eq!(std::fs::read(d.path().join("out.bin")).unwrap(), b"data");
    assert!(!d.path().join("tmp.bin").exists());
}

#[test]
fn the_fallback_never_takes_an_existing_name_and_removes_a_failed_reservation() {
    let d = TempDir::new();
    d.write("tmp.bin", b"new");
    d.write("taken.bin", b"mine");
    let s = spy(false, std::io::ErrorKind::Unsupported);
    let e =
        place_no_clobber(&s, &d.path().join("tmp.bin"), &d.path().join("taken.bin")).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(d.path().join("taken.bin")).unwrap(), b"mine");
    // rename이 실패하면 예약한 빈 파일은 남지 않는다.
    let s = spy(true, std::io::ErrorKind::Unsupported);
    place_no_clobber(&s, &d.path().join("tmp.bin"), &d.path().join("fresh.bin")).unwrap_err();
    assert!(!d.path().join("fresh.bin").exists());
    assert!(d.path().join("tmp.bin").exists(), "원본(임시)은 그대로");
}

#[test]
fn only_link_incapable_errors_fall_back_to_the_reservation() {
    let d = TempDir::new();
    d.write("tmp.bin", b"x");
    for kind in [
        std::io::ErrorKind::NotFound,
        std::io::ErrorKind::StorageFull,
        std::io::ErrorKind::ReadOnlyFilesystem,
    ] {
        let s = spy(false, kind);
        let e =
            place_no_clobber(&s, &d.path().join("tmp.bin"), &d.path().join("o.bin")).unwrap_err();
        assert_eq!(e.kind(), kind);
        assert!(
            !d.path().join("o.bin").exists(),
            "{kind:?}: 예약도 만들지 않는다"
        );
    }
}

/// 평가 LOW 5: 대소문자 이름 바꾸기의 되돌리기 경로.
struct FailSecondRename(std::sync::atomic::AtomicUsize);
impl Fs for FailSecondRename {
    fn hard_link(&self, a: &Path, b: &Path) -> std::io::Result<()> {
        RealFs.hard_link(a, b)
    }
    fn rename(&self, a: &Path, b: &Path) -> std::io::Result<()> {
        if self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 1 {
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        }
        RealFs.rename(a, b)
    }
}

#[test]
fn a_case_rename_whose_second_step_fails_puts_the_old_name_back() {
    let d = TempDir::new();
    let from = d.write("photo.png", b"x");
    let to = d.path().join("PHOTO.png");
    let fs_ = FailSecondRename(Default::default());
    // 대소문자 구분 파일 시스템에서는 두 이름이 다른 파일이라 이 경로를 타지 않는다.
    if !super::transfer::same_entry(&from, &to) {
        return;
    }
    assert!(super::transfer::rename_file(&from, &to, &fs_).is_err());
    let names: Vec<String> = std::fs::read_dir(d.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        ["photo.png"],
        "숨은 임시 이름이 남지 않는다: {names:?}"
    );
}

#[test]
fn the_names_we_write_are_exactly_the_names_the_cleaner_recognises() {
    for _ in 0..50 {
        let n = temp_name("tmp");
        assert!(is_temp_name(&n), "{n}");
    }
    // 다른 용도(이름 바꾸기 임시)·사용자 이름은 아니다.
    assert!(!is_temp_name(&temp_name("rename")));
    for n in [
        "",
        ".tailview-tmp-",
        ".tailview-tmp-notes.txt",
        ".tailview-tmp-1-2",
        ".tailview-tmp-1-2-",
        ".tailview-tmp-1-2-zz",
        ".tailview-tmp-1-2-3f-4",
        ".tailview-tmp-x-2-3f",
        ".tailview-tmp-1--3f",
        " .tailview-tmp-1-2-3f",
    ] {
        assert!(!is_temp_name(n), "{n:?}");
    }
    assert!(is_temp_name(".tailview-tmp-1-0-abc"));
    assert!(is_temp_name(".tailview-tmp-4242-7-3b9aca00"));
}
