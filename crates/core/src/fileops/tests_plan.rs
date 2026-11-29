use super::atomic::{Collision, Fs, Io, RealFs};
use super::plan::*;
use super::task::FileOpTask;
use super::transfer::*;
use crate::cancel::CancelToken;
use crate::delete::DeleteTarget;
use crate::error::ErrorKind;
use crate::testutil::TempDir;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn dirs() -> (TempDir, TempDir) {
    (TempDir::new(), TempDir::new())
}

fn run_plan(p: &Plan) -> Report {
    p.run(&CancelToken::default(), &mut |_| {})
}

/// 다른 볼륨으로 옮기는 상황: 링크·이름 바꾸기가 모두 `CrossesDevices`로 실패한다.
struct CrossFs;
impl Fs for CrossFs {
    fn hard_link(&self, _: &Path, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::CrossesDevices))
    }
    fn rename(&self, _: &Path, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::CrossesDevices))
    }
}

// ---- 계획(dry-run) ----

#[test]
fn building_a_transfer_plan_changes_nothing_and_resolves_collisions() {
    let (src, dst) = dirs();
    let a = src.write("a.png", b"1");
    let b = src.write("b.png", b"2");
    dst.write("a.png", b"existing");
    let before = names(dst.path());
    let plan = Plan::transfer(TransferOp::Copy, &[a, b], dst.path()).unwrap();
    assert_eq!(
        names(dst.path()),
        before,
        "계획만으로는 아무것도 바뀌지 않는다"
    );
    assert_eq!(names(src.path()), ["a.png", "b.png"]);
    let tos: Vec<_> = plan
        .steps()
        .iter()
        .map(|s| {
            s.to()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(tos, ["a (2).png", "b.png"]);
    assert_eq!(plan.total_bytes(), 2);
}

#[test]
fn two_sources_with_the_same_name_get_different_targets_in_one_plan() {
    let (s1, s2) = dirs();
    let dst = TempDir::new();
    let a = s1.write("same.png", b"1");
    let b = s2.write("same.png", b"22");
    let plan = Plan::transfer(TransferOp::Copy, &[a, b], dst.path()).unwrap();
    let r = run_plan(&plan);
    assert!(r.failed.is_empty() && r.done.len() == 2, "{r:?}");
    assert_eq!(names(dst.path()), ["same (2).png", "same.png"]);
}

#[test]
fn a_plan_is_refused_for_the_same_folder_a_bad_destination_or_a_non_regular_source() {
    let (src, dst) = dirs();
    let a = src.write("a.png", b"1");
    let kind = |r: Result<Plan, crate::ViewerError>| r.unwrap_err().kind;
    assert_eq!(
        kind(Plan::transfer(
            TransferOp::Copy,
            std::slice::from_ref(&a),
            src.path()
        )),
        ErrorKind::SameFile
    );
    assert_eq!(
        kind(Plan::transfer(
            TransferOp::Move,
            std::slice::from_ref(&a),
            src.path()
        )),
        ErrorKind::SameFile
    );
    assert_eq!(
        kind(Plan::transfer(
            TransferOp::Copy,
            std::slice::from_ref(&a),
            &dst.path().join("missing")
        )),
        ErrorKind::NotFound
    );
    let file_as_dir = dst.write("file", b"x");
    assert!(Plan::transfer(TransferOp::Copy, std::slice::from_ref(&a), &file_as_dir).is_err());
    assert_eq!(
        kind(Plan::transfer(
            TransferOp::Copy,
            &[src.path().to_path_buf()],
            dst.path()
        )),
        ErrorKind::NotRegularFile
    );
    assert_eq!(
        kind(Plan::transfer(
            TransferOp::Copy,
            &[src.path().join("gone.png")],
            dst.path()
        )),
        ErrorKind::NotFound
    );
    assert!(
        Plan::transfer(TransferOp::Copy, &[], dst.path())
            .unwrap()
            .steps()
            .is_empty()
    );
    #[cfg(unix)]
    {
        let link = src.path().join("link.png");
        std::os::unix::fs::symlink(&a, &link).unwrap();
        assert_eq!(
            kind(Plan::transfer(TransferOp::Copy, &[link], dst.path())),
            ErrorKind::NotRegularFile
        );
    }
    assert!(names(dst.path()).iter().all(|n| n == "file"));
}

// ---- 복사·이동 ----

#[test]
fn copy_keeps_the_source_and_reports_progress_up_to_the_total() {
    let (src, dst) = dirs();
    let data = vec![5u8; 600_000];
    let a = src.write("big.bin", &data);
    let plan = Plan::transfer(TransferOp::Copy, std::slice::from_ref(&a), dst.path()).unwrap();
    let mut last = Progress::default();
    let mut calls = 0;
    let r = plan.run(&CancelToken::default(), &mut |p| {
        assert!(p.bytes_done >= last.bytes_done, "진행은 줄지 않는다");
        last = p;
        calls += 1;
    });
    assert_eq!(r.done.len(), 1);
    assert_eq!((last.bytes_done, last.bytes_total), (600_000, 600_000));
    assert!(calls >= 2);
    assert_eq!(std::fs::read(dst.path().join("big.bin")).unwrap(), data);
    assert!(a.exists());
}

#[test]
fn move_on_the_same_volume_renames_without_copying() {
    let (src, dst) = dirs();
    let a = src.write("a.png", b"content");
    #[cfg(unix)]
    let ino = std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&a).unwrap());
    let plan = Plan::transfer(TransferOp::Move, std::slice::from_ref(&a), dst.path()).unwrap();
    let r = run_plan(&plan);
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert!(!a.exists());
    assert_eq!(std::fs::read(dst.path().join("a.png")).unwrap(), b"content");
    #[cfg(unix)]
    assert_eq!(
        std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(dst.path().join("a.png")).unwrap()),
        ino
    );
    assert_eq!(names(dst.path()), ["a.png"]);
}

#[test]
fn move_across_volumes_copies_verifies_then_removes_the_source() {
    let (src, dst) = dirs();
    let data = vec![8u8; 400_000];
    let a = src.write("a.bin", &data);
    let t = CancelToken::default();
    let mut sum = 0u64;
    let mut on = |n: u64| sum += n;
    let mut io = Io {
        cancel: &t,
        on_bytes: &mut on,
        fs: &CrossFs,
    };
    let w = move_file(&a, dst.path(), "a.bin", Collision::Suffix, &mut io).unwrap();
    assert_eq!(std::fs::read(&w.path).unwrap(), data);
    assert!(!a.exists(), "복사가 검증된 뒤에만 원본을 지운다");
    assert!(sum >= 400_000);
}

#[test]
fn a_failed_or_cancelled_cross_volume_move_keeps_the_source_and_leaves_no_partial() {
    let (src, dst) = dirs();
    let a = src.write("a.bin", &vec![1u8; 400_000]);
    let t = CancelToken::default();
    t.cancel();
    let mut on = |_: u64| {};
    let mut io = Io {
        cancel: &t,
        on_bytes: &mut on,
        fs: &CrossFs,
    };
    let e = move_file(&a, dst.path(), "a.bin", Collision::Suffix, &mut io).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Cancelled);
    assert!(a.exists());
    assert!(names(dst.path()).is_empty());
}

#[test]
fn a_source_that_grows_during_a_cross_volume_move_is_kept_and_the_copy_is_discarded() {
    let (src, dst) = dirs();
    let a = src.write("a.bin", &vec![1u8; 600_000]);
    let t = CancelToken::default();
    let a2 = a.clone();
    let mut grown = false;
    let mut on = |_: u64| {
        if !grown {
            grown = true;
            let mut f = std::fs::OpenOptions::new().append(true).open(&a2).unwrap();
            std::io::Write::write_all(&mut f, &[9u8; 1000]).unwrap();
        }
    };
    let mut io = Io {
        cancel: &t,
        on_bytes: &mut on,
        fs: &CrossFs,
    };
    let e = move_file(&a, dst.path(), "a.bin", Collision::Suffix, &mut io).unwrap_err();
    assert_eq!(e.kind, ErrorKind::SourceChanged);
    assert_eq!(std::fs::metadata(&a).unwrap().len(), 601_000, "원본 그대로");
    assert!(names(dst.path()).is_empty());
}

#[test]
fn a_source_whose_mtime_changes_during_a_cross_volume_move_is_not_deleted() {
    let (src, dst) = dirs();
    let a = src.write("a.bin", &vec![1u8; 300_000]);
    let t = CancelToken::default();
    let a2 = a.clone();
    let mut touched = false;
    let mut on = |_: u64| {
        if !touched {
            touched = true;
            let f = std::fs::OpenOptions::new().write(true).open(&a2).unwrap();
            f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(12345))
                .unwrap();
        }
    };
    let mut io = Io {
        cancel: &t,
        on_bytes: &mut on,
        fs: &CrossFs,
    };
    let e = move_file(&a, dst.path(), "a.bin", Collision::Suffix, &mut io).unwrap_err();
    assert_eq!(e.kind, ErrorKind::SourceChanged);
    assert!(a.exists());
    assert!(names(dst.path()).is_empty());
}

#[test]
fn copying_a_non_regular_source_or_a_fifo_is_refused_without_blocking() {
    let (src, dst) = dirs();
    let t = CancelToken::default();
    let mut on = |_: u64| {};
    let mut io = Io {
        cancel: &t,
        on_bytes: &mut on,
        fs: &RealFs,
    };
    let e = copy_file(
        src.path(),
        dst.path(),
        "x",
        Collision::Suffix,
        false,
        &mut io,
    )
    .unwrap_err();
    assert_eq!(e.kind, ErrorKind::NotRegularFile);
    #[cfg(unix)]
    {
        let fifo = src.path().join("pipe");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        let (tx, rx) = std::sync::mpsc::channel();
        let d = dst.path().to_path_buf();
        std::thread::spawn(move || {
            let t = CancelToken::default();
            let mut on = |_: u64| {};
            let mut io = Io {
                cancel: &t,
                on_bytes: &mut on,
                fs: &RealFs,
            };
            let _ = tx.send(copy_file(&fifo, &d, "x", Collision::Suffix, false, &mut io));
        });
        let r = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("FIFO 앞에서 멈추면 안 된다");
        assert_eq!(r.unwrap_err().kind, ErrorKind::NotRegularFile);
    }
}

// ---- 이름 바꾸기 ----

#[test]
fn rename_moves_the_file_to_the_new_name_in_the_same_folder() {
    let d = TempDir::new();
    let a = d.write("a.png", b"x");
    let plan = Plan::rename(&a, "b.png").unwrap();
    assert_eq!(plan.steps().len(), 1);
    let r = run_plan(&plan);
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(names(d.path()), ["b.png"]);
}

#[test]
fn rename_never_overwrites_and_rejects_bad_names_and_unchanged_names() {
    let d = TempDir::new();
    let a = d.write("a.png", b"A");
    d.write("b.png", b"B");
    let kind = |r: Result<Plan, crate::ViewerError>| r.unwrap_err().kind;
    assert_eq!(kind(Plan::rename(&a, "b.png")), ErrorKind::AlreadyExists);
    assert_eq!(kind(Plan::rename(&a, "a.png")), ErrorKind::SameFile);
    for bad in ["", "..", "x/y.png", "a:b.png", "nul"] {
        assert_eq!(kind(Plan::rename(&a, bad)), ErrorKind::BadName, "{bad:?}");
    }
    assert_eq!(
        kind(Plan::rename(&d.path().join("gone.png"), "z.png")),
        ErrorKind::NotFound
    );
    assert_eq!(std::fs::read(d.path().join("b.png")).unwrap(), b"B");
    // 계획 뒤 실행 전에 같은 이름이 생기면 실행이 거부한다(덮어쓰기 금지).
    let plan = Plan::rename(&a, "c.png").unwrap();
    d.write("c.png", b"C");
    let r = run_plan(&plan);
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].1.kind, ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(d.path().join("c.png")).unwrap(), b"C");
    assert_eq!(std::fs::read(&a).unwrap(), b"A");
}

#[test]
fn a_rename_that_only_changes_the_case_works_on_any_filesystem() {
    let d = TempDir::new();
    let a = d.write("photo.png", b"x");
    let plan = Plan::rename(&a, "PHOTO.png").unwrap();
    let r = run_plan(&plan);
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(names(d.path()), ["PHOTO.png"]);
    // 다시 소문자로.
    let plan = Plan::rename(&d.path().join("PHOTO.png"), "photo.png").unwrap();
    assert_eq!(run_plan(&plan).done.len(), 1);
    assert_eq!(names(d.path()), ["photo.png"]);
}

#[test]
fn rename_works_without_hard_link_support() {
    struct NoLinks;
    impl Fs for NoLinks {
        fn hard_link(&self, _: &Path, _: &Path) -> std::io::Result<()> {
            Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
        }
        fn rename(&self, a: &Path, b: &Path) -> std::io::Result<()> {
            RealFs.rename(a, b)
        }
    }
    let d = TempDir::new();
    let a = d.write("a.png", b"x");
    d.write("taken.png", b"T");
    let plan = Plan::rename(&a, "b.png").unwrap();
    let r = plan.run_with(&NoLinks, &CancelToken::default(), &mut |_| {});
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(names(d.path()), ["b.png", "taken.png"]);
}

#[test]
fn renaming_a_unicode_name_with_spaces_and_emoji_round_trips() {
    let d = TempDir::new();
    let a = d.write("원본.png", b"x");
    let r = run_plan(&Plan::rename(&a, "새 이름 😀 (1).png").unwrap());
    assert_eq!(r.done.len(), 1);
    assert_eq!(names(d.path()), ["새 이름 😀 (1).png"]);
}

// ---- 완전 삭제 ----

#[test]
fn erase_removes_only_an_unchanged_file() {
    let d = TempDir::new();
    let a = d.write("a.png", b"x");
    let t = DeleteTarget::capture(&a).unwrap();
    let r = run_plan(&Plan::erase(vec![t]));
    assert_eq!(r.done.len(), 1);
    assert!(!a.exists());
    // 확인창 뒤 바뀐 파일은 지우지 않는다.
    let b = d.write("b.png", b"x");
    let t = DeleteTarget::capture(&b).unwrap();
    d.write("b.png", b"changed!");
    let r = run_plan(&Plan::erase(vec![t]));
    assert_eq!(r.failed[0].1.kind, ErrorKind::SourceChanged);
    assert!(b.exists());
}

// ---- 실행: 부분 실패·취소 ----

#[test]
fn one_failing_step_does_not_stop_the_others_and_is_reported() {
    let (src, dst) = dirs();
    let a = src.write("a.png", b"1");
    let b = src.write("b.png", b"2");
    let c = src.write("c.png", b"3");
    let plan = Plan::transfer(TransferOp::Move, &[a, b.clone(), c], dst.path()).unwrap();
    std::fs::remove_file(&b).unwrap();
    let r = run_plan(&plan);
    assert_eq!((r.done.len(), r.failed.len()), (2, 1));
    assert_eq!(r.failed[0].1.kind, ErrorKind::NotFound);
    assert_eq!(names(dst.path()), ["a.png", "c.png"]);
    assert_eq!(names(src.path()), Vec::<String>::new());
}

#[test]
fn cancelling_between_steps_stops_the_rest_and_says_so() {
    let (src, dst) = dirs();
    let files: Vec<PathBuf> = (0..4)
        .map(|i| src.write(&format!("{i}.png"), b"x"))
        .collect();
    let plan = Plan::transfer(TransferOp::Copy, &files, dst.path()).unwrap();
    let t = CancelToken::default();
    let t2 = t.clone();
    let mut seen = 0;
    let r = plan.run(&t, &mut |p| {
        if p.steps_done >= 2 && seen == 0 {
            seen += 1;
            t2.cancel();
        }
    });
    assert!(r.cancelled);
    assert_eq!(r.done.len(), 2);
    assert_eq!(names(dst.path()).len(), 2);
    // 처음부터 취소된 표지면 아무것도 하지 않는다.
    let t = CancelToken::default();
    t.cancel();
    let r = plan.run(&t, &mut |_| {});
    assert!(r.cancelled && r.done.is_empty());
}

// ---- 작업 스레드 ----

#[test]
fn the_task_runs_on_a_thread_reports_progress_and_hands_over_the_report_once() {
    let (src, dst) = dirs();
    let a = src.write("a.bin", &vec![2u8; 500_000]);
    let plan = Plan::transfer(TransferOp::Copy, &[a], dst.path()).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let waker: crate::Waker = std::sync::Arc::new(move || {
        let _ = tx.send(());
    });
    let task = FileOpTask::spawn(plan, waker).unwrap();
    rx.recv_timeout(Duration::from_secs(10))
        .expect("끝나면 waker가 불린다");
    let r = task.take_report().expect("결과");
    assert_eq!(r.done.len(), 1);
    assert!(task.take_report().is_none(), "결과는 한 번만 나간다");
    assert_eq!(task.progress().bytes_total, 500_000);
}

#[test]
fn dropping_a_running_task_cancels_it() {
    let (src, dst) = dirs();
    let files: Vec<PathBuf> = (0..50)
        .map(|i| src.write(&format!("{i}.bin"), &vec![1u8; 200_000]))
        .collect();
    let plan = Plan::transfer(TransferOp::Copy, &files, dst.path()).unwrap();
    let waker: crate::Waker = std::sync::Arc::new(|| {});
    let task = FileOpTask::spawn(plan, waker).unwrap();
    let token = task.cancel_token();
    drop(task);
    assert!(token.is_cancelled());
}

// ---- 압축 항목 풀기 ----

fn archive_entry(name: &str, data: &[u8]) -> (TempDir, crate::collection::Entry) {
    use crate::archive::testgen::{Z, zip};
    use crate::archive::{ArchiveCollection, NameEncoding};
    let d = TempDir::new();
    let p = d.write("a.cbz", &zip(&[Z::new(name, data)]));
    let c = ArchiveCollection::open(&p, NameEncoding::Auto, &CancelToken::default()).unwrap();
    let e = c.into_entries().remove(0);
    (d, e)
}

#[test]
fn extracting_an_archive_entry_writes_a_sanitized_flat_file_next_to_nothing_else() {
    let png = crate::testutil::png(3, 3);
    let (_keep, e) = archive_entry("sub/dir/pic.png", &png);
    let dst = TempDir::new();
    dst.write("pic.png", b"already here");
    let plan = Plan::extract(e.id.clone(), &e.display_name, png.len() as u64, dst.path()).unwrap();
    let r = run_plan(&plan);
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(names(dst.path()), ["pic (2).png", "pic.png"]);
    assert_eq!(std::fs::read(dst.path().join("pic (2).png")).unwrap(), png);
    assert_eq!(
        std::fs::read(dst.path().join("pic.png")).unwrap(),
        b"already here"
    );
}

#[test]
fn extract_names_cannot_escape_the_destination_and_big_or_foreign_sources_are_refused() {
    let png = crate::testutil::png(2, 2);
    let (_keep, e) = archive_entry("x.png", &png);
    let dst = TempDir::new();
    let plan = Plan::extract(e.id.clone(), "../../evil.png", 10, dst.path()).unwrap();
    assert_eq!(plan.steps()[0].to().unwrap().parent().unwrap(), dst.path());
    assert_eq!(
        plan.steps()[0].to().unwrap().file_name().unwrap(),
        "evil.png"
    );
    let kind = |r: Result<Plan, crate::ViewerError>| r.unwrap_err().kind;
    assert_eq!(
        kind(Plan::extract(
            e.id.clone(),
            "x.png",
            MAX_EXTRACT_BYTES + 1,
            dst.path()
        )),
        ErrorKind::FileTooLarge
    );
    let file = crate::source::SourceId::File {
        path: "/x.png".into(),
    };
    assert_eq!(
        kind(Plan::extract(file, "x.png", 1, dst.path())),
        ErrorKind::UnsupportedFormat
    );
    assert!(Plan::extract(e.id, "x.png", 1, &dst.path().join("missing")).is_err());
    assert!(names(dst.path()).is_empty());
}

/// 보안 M4: 첫 단계(대표 파일)가 실패하면 짝(RAW 등)만 따로 지우지 않는다.
#[test]
fn when_the_representative_fails_the_paired_files_are_left_alone() {
    let d = TempDir::new();
    let jpg = d.write("a.jpg", b"jpg");
    let raw = d.write("a.cr2", b"raw");
    let t1 = DeleteTarget::capture(&jpg).unwrap();
    let t2 = DeleteTarget::capture(&raw).unwrap();
    d.write("a.jpg", b"changed after the dialog, longer");
    let r = run_plan(&Plan::erase(vec![t1, t2]));
    assert_eq!(r.failed.len(), 1);
    assert!(r.done.is_empty());
    assert!(raw.exists(), "대표가 실패했으니 짝은 지워지지 않는다");
}

/// 평가 LOW 10: 실행 중 패닉이 나도 이미 끝난 단계는 `done`에 남고 안 끝난 단계만 실패로 적힌다.
#[test]
fn a_panic_midway_keeps_the_finished_steps_in_the_report() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    struct PanicOnSecond(std::sync::atomic::AtomicUsize);
    impl Fs for PanicOnSecond {
        fn hard_link(&self, a: &Path, b: &Path) -> std::io::Result<()> {
            if self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                panic!("두 번째 단계에서 패닉");
            }
            RealFs.hard_link(a, b)
        }
        fn rename(&self, a: &Path, b: &Path) -> std::io::Result<()> {
            RealFs.rename(a, b)
        }
    }
    let (src, dst) = dirs();
    let files: Vec<PathBuf> = ["a.png", "b.png", "c.png"]
        .iter()
        .map(|n| src.write(n, b"x"))
        .collect();
    let plan = Plan::transfer(TransferOp::Copy, &files, dst.path()).unwrap();
    let mut report = Report::default();
    let r = catch_unwind(AssertUnwindSafe(|| {
        plan.run_into(
            &PanicOnSecond(Default::default()),
            &CancelToken::default(),
            &mut |_| {},
            &mut report,
        )
    }));
    assert!(r.is_err());
    assert_eq!(report.done.len(), 1, "패닉 전에 끝난 단계는 그대로");
}

/// 보안 L2: 대소문자만 다른 이름 바꾸기가 링크를 같은 파일로 착각하지 않는다.
#[cfg(unix)]
#[test]
fn same_entry_does_not_follow_symlinks() {
    let d = TempDir::new();
    let a = d.write("a.jpg", b"x");
    let link = d.path().join("b.jpg");
    std::os::unix::fs::symlink(&a, &link).unwrap();
    assert!(
        super::path::same_file(&a, &link),
        "same_file은 링크를 따라간다"
    );
    assert!(!super::transfer::same_entry(&a, &link));
    assert!(super::transfer::same_entry(&a, &a));
}
