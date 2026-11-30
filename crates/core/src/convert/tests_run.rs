use super::*;
use crate::convert::MAX_JPEG_EXIF;
use crate::convert::encode::{MetaWhy, encode};
use crate::convert::exif::{SourceExif, extract_exif};
use crate::convert::options::{ConvertOptions, OnExists, OutFormat, Padding, ResizeSpec};
use crate::convert::plan::SkipReason;
use crate::convert::report::{Converted, ItemOutcome, Note, SourceFate, StopReason};
use crate::convert::task::ConvertTask;
use crate::decode::{DecodeOptions, Format, decode};
use crate::error::{ErrorKind, ViewerError};
use crate::fileops::{Fs, RealFs};
use crate::testutil::{TempDir, gradient, jpeg_with_orientation, png};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

// ---------- 가짜 바깥 세계 ----------

/// 쓰기 확정(`hard_link`·`rename`) 호출을 세고, 정해진 호출을 실패시키거나 끼어든다.
#[derive(Default)]
struct FakeFs {
    calls: AtomicUsize,
    /// 이 번호(0부터) 이상의 호출은 실패한다.
    fail_from: Option<usize>,
    /// 이 번호의 호출만 실패한다.
    fail_only: Option<usize>,
    kind: Option<io::ErrorKind>,
    /// 성공한 호출 뒤에 부른다(호출 번호).
    after_ok: Option<Box<dyn Fn(usize) + Send + Sync>>,
    /// 진짜 호출 전에 목적지를 몰래 만들어 둔다(다른 프로세스가 같은 이름을 만든 경주).
    race_create: bool,
    /// 확정 뒤 목적지 내용을 망가뜨린다(검증이 잡아야 한다).
    corrupt_dest: bool,
}

impl FakeFs {
    fn step(&self, to: &Path, real: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let n = self.calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_from.is_some_and(|f| n >= f) || self.fail_only == Some(n) {
            return Err(io::Error::from(
                self.kind.unwrap_or(io::ErrorKind::StorageFull),
            ));
        }
        if self.race_create && n == 0 {
            std::fs::write(to, b"made by someone else").unwrap();
        }
        let r = real();
        if r.is_ok() {
            if self.corrupt_dest {
                std::fs::write(to, b"garbage").unwrap();
            }
            if let Some(f) = &self.after_ok {
                f(n);
            }
        }
        r
    }
}

impl Fs for FakeFs {
    fn hard_link(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.step(to, || RealFs.hard_link(from, to))
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.step(to, || RealFs.rename(from, to))
    }
}

#[derive(Debug, Default)]
struct FakeTrash {
    trashed: Mutex<Vec<PathBuf>>,
    fail: Option<ErrorKind>,
}

impl crate::delete::Trasher for FakeTrash {
    fn trash(&self, path: &Path) -> Result<(), ViewerError> {
        if let Some(k) = self.fail {
            return Err(ViewerError::new(k, "fake"));
        }
        self.trashed.lock().unwrap().push(path.to_path_buf());
        // 진짜처럼 원본이 사라진다.
        std::fs::remove_file(path).unwrap();
        Ok(())
    }
}

impl FakeTrash {
    fn paths(&self) -> Vec<PathBuf> {
        self.trashed.lock().unwrap().clone()
    }
}

// ---------- 도우미 ----------

fn opts(format: OutFormat) -> ConvertOptions {
    ConvertOptions {
        jobs: 1,
        ..ConvertOptions::new(format)
    }
}

fn job(inputs: &[&Path], out: Option<&Path>, o: ConvertOptions) -> ConvertJob {
    ConvertJob {
        inputs: inputs.iter().map(|p| p.to_path_buf()).collect(),
        out_dir: out.map(Path::to_path_buf),
        options: o,
    }
}

fn run(j: &ConvertJob, env: &ConvertEnv) -> BatchReport {
    run_batch(j, env, &CancelToken::default(), None).unwrap()
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn conv(r: &BatchReport, i: usize) -> &Converted {
    match &r.items[i].outcome {
        ItemOutcome::Converted(c) => c,
        other => panic!("항목 {i}: 변환됨이 아니다: {other:?}"),
    }
}

fn failed_kind(r: &BatchReport, i: usize) -> ErrorKind {
    match &r.items[i].outcome {
        ItemOutcome::Failed(e) => e.kind,
        other => panic!("항목 {i}: 실패가 아니다: {other:?}"),
    }
}

fn decoded(path: &Path) -> (u32, u32, Vec<u8>) {
    let img = decode(&std::fs::read(path).unwrap(), &DecodeOptions::default()).unwrap();
    let p = img.still().unwrap().clone();
    (p.width, p.height, p.bytes)
}

/// 압축이 안 되는 무작위 무늬(출력이 한 덩어리 256 KiB를 넘게).
fn noise_png(w: u32, h: u32) -> Vec<u8> {
    let mut s = 0x1234_5678_9abc_def0u64;
    let img = image::RgbaImage::from_fn(w, h, |_, _| {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let b = s.to_le_bytes();
        image::Rgba([b[4], b[5], b[6], 255])
    });
    crate::testutil::encode(
        &image::DynamicImage::ImageRgba8(img),
        image::ImageFormat::Png,
    )
}

// ---------- 기본 변환 ----------

#[test]
fn converts_into_the_output_folder_and_leaves_the_source_alone() {
    let d = TempDir::new();
    let src = d.write("pic.png", &png(20, 10));
    let before = std::fs::read(&src).unwrap();
    let out = d.path().join("out");
    let r = run(
        &job(&[&src], Some(&out), opts(OutFormat::WebP)),
        &ConvertEnv::new(),
    );
    let c = conv(&r, 0);
    assert_eq!(c.output, out.join("pic.webp"));
    assert_eq!((c.width, c.height), (20, 10));
    assert_eq!(c.bytes, std::fs::metadata(&c.output).unwrap().len());
    assert_eq!(c.source, SourceFate::Kept);
    assert!(c.notes.is_empty());
    assert_eq!(files(&out), ["pic.webp"], "임시 파일도 남지 않는다");
    assert_eq!(std::fs::read(&src).unwrap(), before);
    // 무손실이라 픽셀이 같다.
    assert_eq!(decoded(&c.output), decoded(&src));
    assert!(r.all_ok());
}

#[test]
fn the_output_folder_is_created_one_level_deep_but_not_a_whole_tree() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(4, 4));
    let one = d.path().join("fresh");
    assert!(
        run(
            &job(&[&src], Some(&one), opts(OutFormat::Bmp)),
            &ConvertEnv::new()
        )
        .all_ok()
    );
    assert_eq!(files(&one), ["a.bmp"]);
    let deep = d.path().join("x").join("y");
    let e = run_batch(
        &job(&[&src], Some(&deep), opts(OutFormat::Bmp)),
        &ConvertEnv::new(),
        &CancelToken::default(),
        None,
    )
    .unwrap_err();
    assert!(matches!(e, BatchError::OutDir(_)));
    assert!(!d.path().join("x").exists());
}

#[test]
fn an_output_folder_that_is_a_file_fails_the_whole_batch_before_anything_is_written() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(4, 4));
    let file = d.write("afile", b"data");
    let e = run_batch(
        &job(&[&src], Some(&file), opts(OutFormat::Bmp)),
        &ConvertEnv::new(),
        &CancelToken::default(),
        None,
    )
    .unwrap_err();
    assert!(matches!(e, BatchError::OutDir(_)));
    assert_eq!(std::fs::read(&file).unwrap(), b"data");
    assert_eq!(files(d.path()), ["a.png", "afile"]);
}

#[cfg(unix)]
#[test]
fn a_read_only_output_folder_fails_each_item_without_leaving_temp_files() {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new();
    let src = d.write("a.png", &png(4, 4));
    let src2 = d.write("b.png", &png(4, 4));
    let out = d.path().join("ro");
    std::fs::create_dir(&out).unwrap();
    std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o555)).unwrap();
    // 루트로 돌면 권한이 막지 못한다.
    let can_write = std::fs::write(out.join(".probe"), b"x").is_ok();
    let r = run(
        &job(&[&src, &src2], Some(&out), opts(OutFormat::Bmp)),
        &ConvertEnv::new(),
    );
    std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755)).unwrap();
    if can_write {
        return;
    }
    assert_eq!(failed_kind(&r, 0), ErrorKind::WriteDenied);
    assert_eq!(failed_kind(&r, 1), ErrorKind::WriteDenied);
    assert!(files(&out).is_empty());
    assert_eq!(std::fs::read(&src).unwrap(), png(4, 4));
}

// ---------- 덮어쓰기 안전 ----------

#[test]
fn a_run_whose_output_would_be_the_input_never_touches_the_input() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(6, 6));
    let before = std::fs::read(&src).unwrap();
    for on in [OnExists::Skip, OnExists::Rename, OnExists::Overwrite] {
        let mut o = opts(OutFormat::Png);
        o.on_exists = on;
        let r = run(&job(&[&src], None, o), &ConvertEnv::new());
        assert_eq!(failed_kind(&r, 0), ErrorKind::SameFile, "{on:?}");
        assert_eq!(std::fs::read(&src).unwrap(), before, "{on:?}");
        assert_eq!(files(d.path()), ["a.png"], "{on:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_symlinked_output_name_pointing_at_the_input_is_refused_and_the_input_survives() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(6, 6));
    let before = std::fs::read(&src).unwrap();
    let out = d.path().join("out");
    std::fs::create_dir(&out).unwrap();
    std::os::unix::fs::symlink(&src, out.join("a.png")).unwrap();
    let mut o = opts(OutFormat::Png);
    o.on_exists = OnExists::Overwrite;
    let r = run(&job(&[&src], Some(&out), o), &ConvertEnv::new());
    assert_eq!(failed_kind(&r, 0), ErrorKind::SameFile);
    assert_eq!(std::fs::read(&src).unwrap(), before);
    assert!(
        std::fs::symlink_metadata(out.join("a.png"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[cfg(unix)]
#[test]
fn an_output_name_that_becomes_a_link_to_the_input_after_planning_is_refused() {
    let d = TempDir::new();
    let src = d.write("a.jpg", &png(6, 6));
    let before = std::fs::read(&src).unwrap();
    let out = d.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let (s2, dest) = (src.clone(), out.join("a.png"));
    let mut env = ConvertEnv::new();
    // 계획이 끝난 뒤(인코드 단계)에 같은 이름이 원본의 하드 링크가 된다.
    env.on_stage = Some(Arc::new(move |_, st| {
        if st == Stage::Encode {
            std::fs::hard_link(&s2, &dest).unwrap();
        }
    }));
    let mut o = opts(OutFormat::Png);
    o.on_exists = OnExists::Overwrite;
    let r = run(&job(&[&src], Some(&out), o), &env);
    assert_eq!(failed_kind(&r, 0), ErrorKind::SameFile);
    assert_eq!(std::fs::read(&src).unwrap(), before);
    assert_eq!(files(&out), ["a.png"], "임시 파일 없음");
}

#[test]
fn skip_leaves_an_existing_output_byte_for_byte() {
    let d = TempDir::new();
    let src = d.write("a.jpg", &png(6, 6));
    d.write("a.png", b"existing output");
    let r = run(
        &job(&[&src], None, opts(OutFormat::Png)),
        &ConvertEnv::new(),
    );
    assert!(matches!(
        r.items[0].outcome,
        ItemOutcome::Skipped {
            reason: SkipReason::Exists,
            ..
        }
    ));
    assert_eq!(
        std::fs::read(d.path().join("a.png")).unwrap(),
        b"existing output"
    );
    assert_eq!(files(d.path()), ["a.jpg", "a.png"]);
    assert!(r.all_ok(), "건너뜀은 실패가 아니다");
}

#[test]
fn rename_avoids_the_collision_and_keeps_the_existing_file() {
    let d = TempDir::new();
    let src = d.write("a.jpg", &png(6, 6));
    d.write("a.png", b"existing output");
    let mut o = opts(OutFormat::Png);
    o.on_exists = OnExists::Rename;
    let r = run(&job(&[&src], None, o), &ConvertEnv::new());
    assert_eq!(conv(&r, 0).output, d.path().join("a (2).png"));
    assert_eq!(
        std::fs::read(d.path().join("a.png")).unwrap(),
        b"existing output"
    );
    assert_eq!(decoded(&d.path().join("a (2).png")).0, 6);
}

#[test]
fn overwrite_replaces_an_unrelated_existing_file_atomically() {
    let d = TempDir::new();
    let src = d.write("a.jpg", &png(6, 6));
    d.write("a.png", b"old");
    let mut o = opts(OutFormat::Png);
    o.on_exists = OnExists::Overwrite;
    let r = run(&job(&[&src], None, o), &ConvertEnv::new());
    assert_eq!(conv(&r, 0).output, d.path().join("a.png"));
    assert_eq!(decoded(&d.path().join("a.png")).0, 6);
    assert_eq!(files(d.path()), ["a.jpg", "a.png"]);
}

#[test]
fn overwrite_never_destroys_another_input_of_the_same_run() {
    let d = TempDir::new();
    let jpg = d.write("x.jpg", &png(5, 5));
    let other = png(7, 7);
    let png_in = d.write("x.png", &other);
    let mut o = opts(OutFormat::Png);
    o.on_exists = OnExists::Overwrite;
    let r = run(&job(&[&jpg, &png_in], None, o), &ConvertEnv::new());
    assert_eq!(failed_kind(&r, 0), ErrorKind::SameFile);
    assert_eq!(failed_kind(&r, 1), ErrorKind::SameFile);
    assert_eq!(std::fs::read(&png_in).unwrap(), other, "다른 입력도 그대로");
}

#[test]
fn a_file_that_appears_after_planning_is_not_clobbered_under_skip() {
    let d = TempDir::new();
    let src = d.write("a.jpg", &png(6, 6));
    let fs = FakeFs {
        race_create: true,
        ..FakeFs::default()
    };
    let r = run(
        &job(&[&src], None, opts(OutFormat::Png)),
        &ConvertEnv::new().with_fs(Arc::new(fs)),
    );
    assert!(
        matches!(
            r.items[0].outcome,
            ItemOutcome::Skipped {
                reason: SkipReason::Exists,
                ..
            }
        ),
        "{:?}",
        r.items[0].outcome
    );
    assert_eq!(
        std::fs::read(d.path().join("a.png")).unwrap(),
        b"made by someone else"
    );
    assert_eq!(files(d.path()), ["a.jpg", "a.png"], "임시 파일 없음");
}

#[test]
fn a_file_that_appears_after_planning_is_not_clobbered_under_rename_either() {
    let d = TempDir::new();
    let src = d.write("a.jpg", &png(6, 6));
    // 첫 확정에서 a.png를 몰래 만든다: 쓰기는 ` (2)`로 비켜 간다.
    let fs = FakeFs {
        race_create: true,
        ..FakeFs::default()
    };
    let mut o = opts(OutFormat::Png);
    o.on_exists = OnExists::Rename;
    let r = run(
        &job(&[&src], None, o),
        &ConvertEnv::new().with_fs(Arc::new(fs)),
    );
    assert_eq!(
        std::fs::read(d.path().join("a.png")).unwrap(),
        b"made by someone else"
    );
    assert!(
        conv(&r, 0).output.to_string_lossy().contains("(2)"),
        "{:?}",
        conv(&r, 0).output
    );
}

#[test]
fn same_output_name_from_two_inputs_never_overwrites_even_in_parallel() {
    let d = TempDir::new();
    let a_png = d.write("a.png", &png(10, 10));
    let a_jpg = d.write("a.jpg", &crate::testutil::jpeg(30, 20));
    let out = d.path().join("out");
    for on in [OnExists::Rename, OnExists::Overwrite] {
        let _ = std::fs::remove_dir_all(&out);
        let mut o = opts(OutFormat::WebP);
        o.jobs = 4;
        o.on_exists = on;
        let r = run(&job(&[&a_png, &a_jpg], Some(&out), o), &ConvertEnv::new());
        assert_eq!(files(&out), ["a (2).webp", "a.webp"], "{on:?}");
        assert_eq!(
            decoded(&conv(&r, 0).output).0,
            10,
            "{on:?}: 첫 입력 = a.webp"
        );
        assert_eq!(
            decoded(&conv(&r, 1).output).0,
            30,
            "{on:?}: 둘째 입력 = a (2).webp"
        );
    }
    let _ = std::fs::remove_dir_all(&out);
    let mut o = opts(OutFormat::WebP);
    o.jobs = 4;
    let r = run(&job(&[&a_png, &a_jpg], Some(&out), o), &ConvertEnv::new());
    assert!(matches!(
        r.items[1].outcome,
        ItemOutcome::Skipped {
            reason: SkipReason::DuplicateTarget,
            ..
        }
    ));
    assert_eq!(files(&out), ["a.webp"]);
}

// ---------- 디스크 부족·쓰기 실패 ----------

#[test]
fn a_write_failure_fails_only_that_item_and_leaves_no_temp_file() {
    let d = TempDir::new();
    let ins: Vec<PathBuf> = (0..4)
        .map(|i| d.write(&format!("p{i}.png"), &png(8, 8)))
        .collect();
    let refs: Vec<&Path> = ins.iter().map(PathBuf::as_path).collect();
    let out = d.path().join("out");
    let fs = FakeFs {
        fail_only: Some(1),
        ..FakeFs::default()
    };
    let r = run(
        &job(&refs, Some(&out), opts(OutFormat::Bmp)),
        &ConvertEnv::new().with_fs(Arc::new(fs)),
    );
    assert_eq!(failed_kind(&r, 1), ErrorKind::DiskFull);
    for i in [0, 2, 3] {
        conv(&r, i);
    }
    assert_eq!(
        files(&out),
        ["p0.bmp", "p2.bmp", "p3.bmp"],
        "임시 파일 0, 실패한 항목의 출력 없음"
    );
    assert_eq!(r.stopped, None, "한 번의 실패로는 멈추지 않는다");
}

#[test]
fn repeated_disk_full_stops_the_batch_after_the_limit() {
    let d = TempDir::new();
    let ins: Vec<PathBuf> = (0..9)
        .map(|i| d.write(&format!("p{i}.png"), &png(8, 8)))
        .collect();
    let refs: Vec<&Path> = ins.iter().map(PathBuf::as_path).collect();
    let out = d.path().join("out");
    let fs = Arc::new(FakeFs {
        fail_from: Some(0),
        ..FakeFs::default()
    });
    let r = run(
        &job(&refs, Some(&out), opts(OutFormat::Bmp)),
        &ConvertEnv::new().with_fs(fs.clone()),
    );
    for i in 0..5 {
        assert_eq!(failed_kind(&r, i), ErrorKind::DiskFull);
    }
    for i in 5..9 {
        assert_eq!(r.items[i].outcome, ItemOutcome::Aborted, "항목 {i}");
    }
    assert_eq!(
        r.stopped,
        Some(StopReason::RepeatedFailure(ErrorKind::DiskFull))
    );
    assert_eq!(
        fs.calls.load(Ordering::SeqCst),
        5,
        "멈춘 뒤에는 쓰기를 시도하지 않는다"
    );
    assert!(files(&out).is_empty(), "임시 파일 0");
    assert!(!r.all_ok());
    for p in &ins {
        assert!(p.exists(), "원본은 모두 그대로");
    }
}

#[test]
fn a_success_in_between_resets_the_failure_streak() {
    let d = TempDir::new();
    let ins: Vec<PathBuf> = (0..10)
        .map(|i| d.write(&format!("p{i}.png"), &png(8, 8)))
        .collect();
    let refs: Vec<&Path> = ins.iter().map(PathBuf::as_path).collect();
    // 호출 번호 0~3 실패, 4 성공, 5~8 실패, 9 성공: 4연속이 두 번이라 멈추지 않는다.
    struct Pattern(AtomicUsize);
    impl Fs for Pattern {
        fn hard_link(&self, from: &Path, to: &Path) -> io::Result<()> {
            let n = self.0.fetch_add(1, Ordering::SeqCst);
            if n == 4 || n == 9 {
                RealFs.hard_link(from, to)
            } else {
                Err(io::Error::from(io::ErrorKind::StorageFull))
            }
        }
        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            RealFs.rename(from, to)
        }
    }
    let out = d.path().join("out");
    let r = run(
        &job(&refs, Some(&out), opts(OutFormat::Bmp)),
        &ConvertEnv::new().with_fs(Arc::new(Pattern(AtomicUsize::new(0)))),
    );
    assert_eq!(r.stopped, None);
    assert_eq!(r.summary().converted, 2);
    assert_eq!(r.summary().failed, 8);
}

#[test]
fn decode_failures_do_not_count_toward_the_write_failure_limit() {
    let d = TempDir::new();
    let ins: Vec<PathBuf> = (0..8)
        .map(|i| d.write(&format!("bad{i}.png"), b"not an image"))
        .collect();
    let refs: Vec<&Path> = ins.iter().map(PathBuf::as_path).collect();
    let r = run(&job(&refs, None, opts(OutFormat::Bmp)), &ConvertEnv::new());
    assert_eq!(r.stopped, None);
    assert_eq!(r.summary().failed, 8);
}

// ---------- 취소 ----------

#[test]
fn cancelling_before_the_start_writes_nothing() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(8, 8));
    let out = d.path().join("out");
    let token = CancelToken::default();
    token.cancel();
    let r = run_batch(
        &job(&[&src], Some(&out), opts(OutFormat::Bmp)),
        &ConvertEnv::new(),
        &token,
        None,
    )
    .unwrap();
    assert_eq!(r.items[0].outcome, ItemOutcome::Cancelled);
    assert_eq!(r.stopped, Some(StopReason::Cancelled));
    assert!(
        !out.exists(),
        "계획 단계에서 멈춰 출력 폴더도 만들지 않는다"
    );
    assert!(!r.all_ok());
}

#[test]
fn cancelling_between_items_keeps_finished_outputs_whole_and_skips_the_rest() {
    let d = TempDir::new();
    let ins: Vec<PathBuf> = (0..5)
        .map(|i| d.write(&format!("p{i}.png"), &png(8, 8)))
        .collect();
    let refs: Vec<&Path> = ins.iter().map(PathBuf::as_path).collect();
    let out = d.path().join("out");
    let token = CancelToken::default();
    let t2 = token.clone();
    // 첫 항목이 확정되는 순간 취소를 건다.
    let fs = FakeFs {
        after_ok: Some(Box::new(move |_| t2.cancel())),
        ..FakeFs::default()
    };
    let r = run_batch(
        &job(&refs, Some(&out), opts(OutFormat::Bmp)),
        &ConvertEnv::new().with_fs(Arc::new(fs)),
        &token,
        None,
    )
    .unwrap();
    conv(&r, 0);
    for i in 1..5 {
        assert_eq!(r.items[i].outcome, ItemOutcome::Cancelled, "항목 {i}");
    }
    assert_eq!(r.stopped, Some(StopReason::Cancelled));
    assert_eq!(files(&out), ["p0.bmp"]);
    assert_eq!(decoded(&out.join("p0.bmp")).0, 8, "끝난 항목은 온전");
    for p in &ins {
        assert!(p.exists());
    }
}

#[test]
fn cancelling_in_the_middle_of_writing_removes_the_temp_file() {
    let d = TempDir::new();
    let big = noise_png(400, 400);
    assert!(
        big.len() > 2 * 256 * 1024,
        "한 덩어리보다 커야 도중에 멈춘다: {}",
        big.len()
    );
    let src = d.write("big.png", &big);
    let out = d.path().join("out");
    let token = CancelToken::default();
    let t2 = token.clone();
    let mut env = ConvertEnv::new();
    env.on_stage = Some(Arc::new(move |_, st| {
        if st == Stage::Write {
            t2.cancel();
        }
    }));
    let r = run_batch(
        &job(&[&src], Some(&out), opts(OutFormat::Png)),
        &env,
        &token,
        None,
    )
    .unwrap();
    assert_eq!(r.items[0].outcome, ItemOutcome::Cancelled);
    assert!(
        files(&out).is_empty(),
        "반쯤 쓴 파일도 임시 파일도 없다: {:?}",
        files(&out)
    );
    assert_eq!(std::fs::read(&src).unwrap(), big);
}

#[test]
fn cancelling_while_decoding_stops_before_any_output() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(40, 40));
    let out = d.path().join("out");
    let token = CancelToken::default();
    let t2 = token.clone();
    let mut env = ConvertEnv::new();
    env.on_stage = Some(Arc::new(move |_, st| {
        if st == Stage::Decode {
            t2.cancel();
        }
    }));
    let r = run_batch(
        &job(&[&src], Some(&out), opts(OutFormat::Png)),
        &env,
        &token,
        None,
    )
    .unwrap();
    assert_eq!(r.items[0].outcome, ItemOutcome::Cancelled);
    assert!(files(&out).is_empty());
}

// ---------- 원본 삭제 ----------

fn delete_opts(f: OutFormat) -> ConvertOptions {
    ConvertOptions {
        delete_source: true,
        ..opts(f)
    }
}

#[test]
fn the_source_goes_to_the_trash_only_after_the_output_is_verified() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(9, 9));
    let trash = Arc::new(FakeTrash::default());
    let r = run(
        &job(&[&src], None, delete_opts(OutFormat::WebP)),
        &ConvertEnv::new().with_trasher(trash.clone()),
    );
    assert_eq!(conv(&r, 0).source, SourceFate::Trashed);
    assert_eq!(trash.paths(), std::slice::from_ref(&src));
    assert!(!src.exists());
    assert_eq!(decoded(&d.path().join("a.webp")).0, 9, "출력은 온전");
}

#[test]
fn a_failed_write_keeps_the_source_and_never_calls_the_trash() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(9, 9));
    let trash = Arc::new(FakeTrash::default());
    let fs = FakeFs {
        fail_from: Some(0),
        ..FakeFs::default()
    };
    let r = run(
        &job(&[&src], None, delete_opts(OutFormat::WebP)),
        &ConvertEnv::new()
            .with_fs(Arc::new(fs))
            .with_trasher(trash.clone()),
    );
    assert_eq!(failed_kind(&r, 0), ErrorKind::DiskFull);
    assert!(trash.paths().is_empty());
    assert!(src.exists());
    assert_eq!(files(d.path()), ["a.png"]);
}

#[test]
fn an_output_that_fails_verification_keeps_the_source() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(9, 9));
    let trash = Arc::new(FakeTrash::default());
    let fs = FakeFs {
        corrupt_dest: true,
        ..FakeFs::default()
    };
    let r = run(
        &job(&[&src], None, delete_opts(OutFormat::WebP)),
        &ConvertEnv::new()
            .with_fs(Arc::new(fs))
            .with_trasher(trash.clone()),
    );
    let c = conv(&r, 0);
    assert!(
        matches!(c.source, SourceFate::TrashFailed(ref e) if e.kind == ErrorKind::Corrupt),
        "{:?}",
        c.source
    );
    assert!(trash.paths().is_empty());
    assert!(src.exists(), "검증에 실패하면 원본은 남는다");
    assert_eq!(r.summary().trash_failed, 1);
    assert!(!r.all_ok());
}

#[test]
fn a_skipped_or_rejected_item_never_deletes_its_source() {
    let d = TempDir::new();
    let skipped = d.write("a.jpg", &png(9, 9));
    d.write("a.png", b"existing");
    let same = d.write("b.png", &png(9, 9));
    let trash = Arc::new(FakeTrash::default());
    let r = run(
        &job(&[&skipped, &same], None, delete_opts(OutFormat::Png)),
        &ConvertEnv::new().with_trasher(trash.clone()),
    );
    assert!(matches!(r.items[0].outcome, ItemOutcome::Skipped { .. }));
    assert_eq!(failed_kind(&r, 1), ErrorKind::SameFile);
    assert!(trash.paths().is_empty());
    assert!(skipped.exists() && same.exists());
}

#[test]
fn a_trash_error_or_missing_trash_keeps_the_source_and_reports_it() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(9, 9));
    let failing = Arc::new(FakeTrash {
        fail: Some(ErrorKind::NoTrash),
        ..FakeTrash::default()
    });
    let r = run(
        &job(&[&src], None, delete_opts(OutFormat::WebP)),
        &ConvertEnv::new().with_trasher(failing),
    );
    assert!(
        matches!(conv(&r, 0).source, SourceFate::TrashFailed(ref e) if e.kind == ErrorKind::NoTrash)
    );
    assert!(src.exists());
    // 휴지통이 아예 없는 환경.
    let d2 = TempDir::new();
    let src2 = d2.write("a.png", &png(9, 9));
    let r = run(
        &job(&[&src2], None, delete_opts(OutFormat::WebP)),
        &ConvertEnv::new(),
    );
    assert!(matches!(conv(&r, 0).source, SourceFate::TrashFailed(_)));
    assert!(src2.exists());
}

#[test]
fn a_source_changed_during_conversion_is_not_trashed() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(9, 9));
    let trash = Arc::new(FakeTrash::default());
    let src2 = src.clone();
    // 출력이 확정되는 순간 원본이 (다른 프로그램에 의해) 바뀐다.
    let fs = FakeFs {
        after_ok: Some(Box::new(move |_| {
            std::fs::write(&src2, png(11, 11)).unwrap()
        })),
        ..FakeFs::default()
    };
    let r = run(
        &job(&[&src], None, delete_opts(OutFormat::WebP)),
        &ConvertEnv::new()
            .with_fs(Arc::new(fs))
            .with_trasher(trash.clone()),
    );
    assert!(
        matches!(conv(&r, 0).source, SourceFate::TrashFailed(ref e) if e.kind == ErrorKind::SourceChanged),
        "{:?}",
        conv(&r, 0).source
    );
    assert!(trash.paths().is_empty());
    assert!(src.exists());
}

// ---------- 적대적 입력 ----------

#[test]
fn hostile_inputs_fail_only_their_own_item() {
    let d = TempDir::new();
    let good = png(12, 12);
    let truncated = good.get(..good.len() / 2).unwrap().to_vec();
    let bomb = crate::testutil::png_with_size(png(2, 2), 60_000, 60_000);
    let jpeg_bomb = crate::testutil::jpeg_with_size(crate::testutil::jpeg(8, 8), 65_535, 65_535);
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty.png", Vec::new()),
        ("one.png", vec![0x89]),
        ("garbage.jpg", vec![0xAB; 5000]),
        ("trunc.png", truncated),
        ("bomb.png", bomb),
        ("jbomb.jpg", jpeg_bomb),
        ("ok.png", good),
    ];
    let paths: Vec<PathBuf> = cases.iter().map(|(n, b)| d.write(n, b)).collect();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let out = d.path().join("out");
    let mut o = opts(OutFormat::Bmp);
    o.jobs = 3;
    let r = run(&job(&refs, Some(&out), o), &ConvertEnv::new());
    for ((name, _), item) in cases.iter().zip(&r.items).take(cases.len() - 1) {
        assert!(
            matches!(item.outcome, ItemOutcome::Failed(_)),
            "{name}: {:?}",
            item.outcome
        );
    }
    conv(&r, cases.len() - 1);
    assert_eq!(files(&out), ["ok.bmp"]);
    assert_eq!(r.stopped, None);
}

#[test]
fn a_missing_input_a_directory_and_a_fifo_like_path_fail_cleanly() {
    let d = TempDir::new();
    let dir = d.path().join("sub.png");
    std::fs::create_dir(&dir).unwrap();
    let gone = d.path().join("gone.png");
    let ok = d.write("ok.png", &png(4, 4));
    let r = run(
        &job(&[&gone, &dir, &ok], None, opts(OutFormat::Bmp)),
        &ConvertEnv::new(),
    );
    assert_eq!(failed_kind(&r, 0), ErrorKind::NotFound);
    assert!(matches!(r.items[1].outcome, ItemOutcome::Failed(_)));
    conv(&r, 2);
}

// ---------- 픽셀 처리 ----------

#[test]
fn orientation_is_applied_to_the_pixels_and_the_exif_tag_is_reset() {
    let d = TempDir::new();
    let src = d.write("rot.jpg", &jpeg_with_orientation(8, 4, 6));
    let (sw, sh, spx) = {
        let img = decode(&std::fs::read(&src).unwrap(), &DecodeOptions::default()).unwrap();
        let p = img.still().unwrap().clone();
        (p.width, p.height, p.bytes)
    };
    assert_eq!((sw, sh), (8, 4));
    let mut o = opts(OutFormat::Png);
    o.copy_exif = true;
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    let c = conv(&r, 0);
    assert_eq!((c.width, c.height), (4, 8));
    let (w, h, px) = decoded(&c.output);
    assert_eq!((w, h), (4, 8));
    let (want, ww, hh) =
        crate::thumb::make::orient(&spx, (sw, sh), crate::Orientation::Rotate90).unwrap();
    assert_eq!((ww, hh), (4, 8));
    assert_eq!(px, want, "픽셀이 방향대로 돌아갔다");
    // PNG에 EXIF가 들어갔고 방향은 정상이다.
    let out = std::fs::read(&c.output).unwrap();
    let SourceExif::Block(b) = extract_exif(&out, Some(Format::Png)) else {
        panic!("EXIF가 없다");
    };
    assert_eq!(
        crate::convert::set_exif_orientation(&b, 1).unwrap(),
        b,
        "이미 1"
    );
    assert!(!c.notes.iter().any(|n| matches!(n, Note::MetaNotCopied(_))));
}

#[test]
fn fix_orientation_off_with_exif_copy_keeps_pixels_and_the_tag() {
    let d = TempDir::new();
    let src = d.write("rot.jpg", &jpeg_with_orientation(8, 4, 6));
    let mut o = opts(OutFormat::Jpeg);
    o.copy_exif = true;
    o.fix_orientation = false;
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    let c = conv(&r, 0);
    assert_eq!((c.width, c.height), (8, 4));
    let img = decode(
        &std::fs::read(&c.output).unwrap(),
        &DecodeOptions::default(),
    )
    .unwrap();
    assert_eq!(
        img.orientation,
        crate::Orientation::Rotate90,
        "태그가 그대로라 보는 쪽이 돌린다"
    );
}

#[test]
fn fix_orientation_off_without_exif_copy_still_applies_it_so_the_picture_is_not_lost() {
    let d = TempDir::new();
    let src = d.write("rot.jpg", &jpeg_with_orientation(8, 4, 6));
    let mut o = opts(OutFormat::Png);
    o.fix_orientation = false;
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    assert_eq!((conv(&r, 0).width, conv(&r, 0).height), (4, 8));
}

#[test]
fn exif_copy_that_cannot_be_done_is_reported_not_silent() {
    let d = TempDir::new();
    let src = d.write("rot.jpg", &jpeg_with_orientation(8, 4, 6));
    let mut o = opts(OutFormat::Bmp);
    o.copy_exif = true;
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    assert_eq!(
        conv(&r, 0).notes,
        [Note::MetaNotCopied(MetaWhy::TargetUnsupported)]
    );
    // EXIF 복사를 요청하지 않으면 표시도 없다.
    let r = run(
        &job(&[&src], Some(&d.path().join("o2")), opts(OutFormat::Bmp)),
        &ConvertEnv::new(),
    );
    assert!(conv(&r, 0).notes.is_empty());
    // 원본에 EXIF가 없으면 복사할 것이 없다.
    let plain = d.write("plain.jpg", &crate::testutil::jpeg(8, 4));
    let mut o = opts(OutFormat::Bmp);
    o.copy_exif = true;
    let r = run(
        &job(&[&plain], Some(&d.path().join("o3")), o),
        &ConvertEnv::new(),
    );
    assert!(conv(&r, 0).notes.is_empty());
}

#[test]
fn a_tiff_source_cannot_give_its_exif_and_says_so() {
    let d = TempDir::new();
    let tiff = encode(
        &gradient(8, 8, 255).into_raw(),
        (8, 8),
        OutFormat::Tiff,
        90,
        None,
    )
    .unwrap()
    .bytes;
    let src = d.write("a.tif", &tiff);
    let mut o = opts(OutFormat::Jpeg);
    o.copy_exif = true;
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    assert_eq!(
        conv(&r, 0).notes,
        [Note::MetaNotCopied(MetaWhy::SourceUnsupported)]
    );
}

/// 첫 IFD를 끝에 한 벌 더 붙이고 연결한다(쪽이 둘인 TIFF).
fn two_page_tiff(single: &[u8]) -> Vec<u8> {
    let rd16 = |o: usize| u16::from_le_bytes([single[o], single[o + 1]]) as usize;
    let ifd = u32::from_le_bytes(single[4..8].try_into().unwrap()) as usize;
    let len = 2 + 12 * rd16(ifd) + 4;
    let mut v = single.to_vec();
    if v.len() % 2 == 1 {
        v.push(0);
    }
    let new = v.len() as u32;
    v.extend_from_slice(&single[ifd..ifd + len]);
    let next_at = ifd + len - 4;
    v[next_at..next_at + 4].copy_from_slice(&new.to_le_bytes());
    v
}

#[test]
fn a_multi_page_tiff_converts_the_first_page_and_says_so() {
    let d = TempDir::new();
    let tiff = encode(
        &gradient(8, 8, 255).into_raw(),
        (8, 8),
        OutFormat::Tiff,
        90,
        None,
    )
    .unwrap()
    .bytes;
    assert_eq!(
        crate::convert::exif::tiff_page_count(&two_page_tiff(&tiff)),
        2
    );
    let src = d.write("pages.tif", &two_page_tiff(&tiff));
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), opts(OutFormat::Png)),
        &ConvertEnv::new(),
    );
    assert_eq!(conv(&r, 0).notes, [Note::FirstPageOnly(2)]);
    // 한 쪽짜리에는 표시가 없다.
    let one = d.write("one.tif", &tiff);
    let r = run(
        &job(&[&one], Some(&d.path().join("o2")), opts(OutFormat::Png)),
        &ConvertEnv::new(),
    );
    assert!(conv(&r, 0).notes.is_empty());
}

#[test]
fn an_animation_converts_its_first_frame_and_says_so() {
    use image::codecs::gif::GifEncoder;
    let d = TempDir::new();
    let mut bytes = Vec::new();
    {
        let mut enc = GifEncoder::new(&mut bytes);
        let frames = (0..3u8).map(|i| {
            image::Frame::new(image::RgbaImage::from_pixel(
                6,
                6,
                image::Rgba([i * 80, 0, 0, 255]),
            ))
        });
        enc.encode_frames(frames).unwrap();
    }
    let src = d.write("anim.gif", &bytes);
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), opts(OutFormat::Png)),
        &ConvertEnv::new(),
    );
    let c = conv(&r, 0);
    assert_eq!(c.notes, [Note::FirstFrameOnly]);
    assert_eq!(decoded(&c.output).0, 6);
}

#[test]
fn transparency_is_composited_on_the_background_for_formats_without_alpha() {
    let d = TempDir::new();
    let half = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 128]));
    let src = d.write(
        "t.png",
        &crate::testutil::encode(
            &image::DynamicImage::ImageRgba8(half),
            image::ImageFormat::Png,
        ),
    );
    let mut o = opts(OutFormat::Bmp);
    o.background = [0, 0, 255];
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    let c = conv(&r, 0);
    assert_eq!(c.notes, [Note::AlphaFlattened]);
    let (.., px) = decoded(&c.output);
    // 빨강 50% + 파랑 50% 안팎.
    assert!(
        px[0].abs_diff(128) <= 2 && px[1] == 0 && px[2].abs_diff(127) <= 2 && px[3] == 255,
        "{px:?}"
    );
    // 알파를 담는 포맷은 그대로, 표시도 없다.
    let r = run(
        &job(&[&src], Some(&d.path().join("o2")), opts(OutFormat::Png)),
        &ConvertEnv::new(),
    );
    assert!(conv(&r, 0).notes.is_empty());
    assert_eq!(decoded(&conv(&r, 0).output).2.get(3), Some(&128));
    // 불투명 입력은 표시가 없다.
    let opaque = d.write("o.png", &png(4, 4));
    let r = run(
        &job(
            &[&opaque],
            Some(&d.path().join("o3")),
            opts(OutFormat::Jpeg),
        ),
        &ConvertEnv::new(),
    );
    assert!(conv(&r, 0).notes.is_empty());
}

#[test]
fn resize_and_padding_produce_the_expected_size_and_border() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(40, 20));
    let mut o = opts(OutFormat::Png);
    o.resize = ResizeSpec::MaxSide(20);
    o.pad = Padding {
        color: [255, 0, 0, 255],
        ..Padding::uniform(3)
    };
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    let c = conv(&r, 0);
    assert_eq!((c.width, c.height), (26, 16));
    let (w, h, px) = decoded(&c.output);
    assert_eq!((w, h), (26, 16));
    assert_eq!(&px[..4], [255, 0, 0, 255], "모서리는 여백 색");
}

#[test]
fn a_result_over_the_output_limit_fails_before_writing() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(40, 20));
    let mut o = opts(OutFormat::Png);
    o.resize = ResizeSpec::MaxSide(32_768);
    o.upscale = true;
    o.pad = Padding::uniform(100);
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    assert_eq!(failed_kind(&r, 0), ErrorKind::TooLarge);
    assert!(files(&d.path().join("o")).is_empty());
    // WebP는 16383 한계.
    let mut o = opts(OutFormat::WebP);
    o.resize = ResizeSpec::MaxSide(20_000);
    o.upscale = true;
    let r = run(
        &job(&[&src], Some(&d.path().join("o2")), o),
        &ConvertEnv::new(),
    );
    assert_eq!(failed_kind(&r, 0), ErrorKind::TooLarge);
}

#[test]
fn names_with_unicode_spaces_prefix_and_suffix_are_written_as_is() {
    let d = TempDir::new();
    let src = d.write("한글 사진.png", &png(4, 4));
    let mut o = opts(OutFormat::Jpeg);
    o.prefix = "새_".into();
    o.suffix = " (작게)".into();
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    assert_eq!(files(&d.path().join("o")), ["새_한글 사진 (작게).jpg"]);
    conv(&r, 0);
}

// ---------- 병렬·결정성·메모리·이벤트 ----------

fn dir_snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    files(dir)
        .into_iter()
        .map(|n| {
            let b = std::fs::read(dir.join(&n)).unwrap();
            (n, b)
        })
        .collect()
}

#[test]
fn one_thread_and_many_threads_write_byte_identical_outputs_in_input_order() {
    let d = TempDir::new();
    let mut paths = Vec::new();
    for i in 0..14u32 {
        // 크기를 섞어 끝나는 순서가 입력 순서와 달라지게 한다.
        let n = if i % 3 == 0 { 300 } else { 10 + i };
        paths.push(d.write(&format!("p{i:02}.png"), &png(n, n / 2 + 1)));
    }
    paths.push(d.write("bad.png", b"nope"));
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let mut snaps = Vec::new();
    let mut reports = Vec::new();
    for jobs in [1usize, 4, 8] {
        let out = d.path().join(format!("out{jobs}"));
        let mut o = opts(OutFormat::WebP);
        o.jobs = jobs;
        o.resize = ResizeSpec::MaxSide(100);
        let r = run(&job(&refs, Some(&out), o), &ConvertEnv::new());
        snaps.push(dir_snapshot(&out));
        let order: Vec<usize> = r.items.iter().map(|i| i.index).collect();
        assert_eq!(
            order,
            (0..refs.len()).collect::<Vec<_>>(),
            "jobs={jobs}: 입력 순서"
        );
        // 출력 폴더 이름만 다르다: 비교용으로 파일 이름·크기·결과 종류만 남긴다.
        reports.push(
            r.items
                .iter()
                .map(|i| match &i.outcome {
                    ItemOutcome::Converted(c) => format!(
                        "ok:{}:{}",
                        c.output.file_name().unwrap().to_string_lossy(),
                        c.bytes
                    ),
                    ItemOutcome::Failed(e) => format!("fail:{:?}", e.kind),
                    other => format!("{other:?}"),
                })
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(snaps[0].len(), 14);
    assert_eq!(snaps[0], snaps[1], "스레드 1 = 4");
    assert_eq!(snaps[0], snaps[2], "스레드 1 = 8");
    assert_eq!(reports[0], reports[1]);
    assert_eq!(reports[0], reports[2]);
}

#[test]
fn a_tiny_memory_budget_fails_the_big_item_but_not_the_small_one() {
    let d = TempDir::new();
    let small = d.write("s.png", &png(8, 8));
    let big = d.write("b.png", &png(1000, 1000));
    let env = ConvertEnv::new().with_memory(2 * 1024 * 1024);
    let r = run(
        &job(
            &[&big, &small],
            Some(&d.path().join("o")),
            opts(OutFormat::Bmp),
        ),
        &env,
    );
    assert_eq!(failed_kind(&r, 0), ErrorKind::OutOfMemory);
    conv(&r, 1);
    assert_eq!(env.budget.total_used(), 0, "예약은 모두 돌려받는다");
}

#[test]
fn items_wait_for_memory_instead_of_exceeding_the_budget() {
    let d = TempDir::new();
    let paths: Vec<PathBuf> = (0..6)
        .map(|i| d.write(&format!("p{i}.png"), &png(600, 600)))
        .collect();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    // 한 장만 겨우 들어가는 예산: 스레드 4개여도 직렬로 돈다.
    let one = 600u64 * 600 * 4 * 3;
    let mut env = ConvertEnv::new().with_memory(one);
    // 모든 단계 시작마다 예약 합계를 본다: 어떤 순간에도 예산을 넘지 않는다.
    let peak = Arc::new(AtomicUsize::new(0));
    let (budget, seen) = (Arc::clone(&env.budget), Arc::clone(&peak));
    env.on_stage = Some(Arc::new(move |_, _| {
        let used = usize::try_from(budget.total_used()).unwrap_or(usize::MAX);
        seen.fetch_max(used, Ordering::SeqCst);
    }));
    let mut o = opts(OutFormat::Png);
    o.jobs = 4;
    let r = run(&job(&refs, Some(&d.path().join("o")), o), &env);
    assert_eq!(
        r.summary().converted,
        6,
        "{:?}",
        r.items.iter().map(|i| &i.outcome).collect::<Vec<_>>()
    );
    assert_eq!(env.budget.total_used(), 0);
    let peak = peak.load(Ordering::SeqCst) as u64;
    assert!(
        peak > 0 && peak <= one,
        "예약 합계 최댓값 {peak} > 예산 {one}"
    );
}

#[test]
fn events_report_the_total_and_every_item() {
    let d = TempDir::new();
    let a = d.write("a.png", &png(4, 4));
    let b = d.write("b.png", b"bad");
    let (tx, rx) = std::sync::mpsc::channel();
    let j = job(&[&a, &b], Some(&d.path().join("o")), opts(OutFormat::Bmp));
    let r = run_batch(&j, &ConvertEnv::new(), &CancelToken::default(), Some(&tx)).unwrap();
    drop(tx);
    let evs: Vec<Event> = rx.iter().collect();
    assert_eq!(evs.first(), Some(&Event::Started { total: 2 }));
    let items: Vec<_> = evs
        .iter()
        .filter_map(|e| match e {
            Event::Item {
                done,
                total,
                report,
            } => Some((*done, *total, report.index)),
            Event::Started { .. } => None,
        })
        .collect();
    assert_eq!(items.len(), 2);
    assert_eq!(items.iter().map(|i| i.0).collect::<Vec<_>>(), [1, 2]);
    assert!(items.iter().all(|i| i.1 == 2));
    assert_eq!(r.items.len(), 2);
}

#[test]
fn an_empty_job_is_an_empty_report() {
    let r = run(&job(&[], None, opts(OutFormat::Png)), &ConvertEnv::new());
    assert!(r.items.is_empty());
    assert!(r.all_ok());
}

#[test]
fn a_dropped_receiver_does_not_stop_the_work() {
    let d = TempDir::new();
    let a = d.write("a.png", &png(4, 4));
    let (tx, rx) = std::sync::mpsc::channel();
    drop(rx);
    let j = job(&[&a], Some(&d.path().join("o")), opts(OutFormat::Bmp));
    let r = run_batch(&j, &ConvertEnv::new(), &CancelToken::default(), Some(&tx)).unwrap();
    assert!(r.all_ok());
}

// ---------- 보안 H-1: 정보를 잃은 변환은 원본을 지우지 않는다 ----------

fn two_frame_gif(d: &TempDir) -> PathBuf {
    use image::codecs::gif::GifEncoder;
    let mut bytes = Vec::new();
    {
        let mut enc = GifEncoder::new(&mut bytes);
        let frames = (0..2u8).map(|i| {
            image::Frame::new(image::RgbaImage::from_pixel(
                6,
                6,
                image::Rgba([i * 90, 0, 0, 255]),
            ))
        });
        enc.encode_frames(frames).unwrap();
    }
    d.write("anim.gif", &bytes)
}

fn assert_kept_for_lost_information(r: &BatchReport, trash: &FakeTrash, src: &Path) {
    match &conv(r, 0).source {
        SourceFate::TrashFailed(e) => assert_eq!(e.kind, ErrorKind::InfoLost),
        other => panic!("원본이 남아야 한다: {other:?}"),
    }
    assert!(trash.paths().is_empty(), "휴지통 호출 0회");
    assert!(src.exists(), "원본 그대로");
    assert_eq!(r.summary().trash_failed, 1);
    assert!(!r.all_ok(), "남은 원본은 사용자가 알아야 한다");
}

#[test]
fn an_animation_converted_to_one_frame_keeps_its_source_even_when_deletion_is_requested() {
    let d = TempDir::new();
    let src = two_frame_gif(&d);
    let trash = Arc::new(FakeTrash::default());
    let r = run(
        &job(&[&src], None, delete_opts(OutFormat::Png)),
        &ConvertEnv::new().with_trasher(trash.clone()),
    );
    assert_eq!(conv(&r, 0).notes, [Note::FirstFrameOnly]);
    assert_kept_for_lost_information(&r, &trash, &src);
    assert!(d.path().join("anim.png").exists(), "변환 결과는 남는다");
}

#[test]
fn a_multi_page_tiff_converted_to_its_first_page_keeps_its_source() {
    let d = TempDir::new();
    let single = encode(&[200u8; 6 * 6 * 4], (6, 6), OutFormat::Tiff, 90, None)
        .unwrap()
        .bytes;
    let src = d.write("pages.tif", &two_page_tiff(&single));
    let trash = Arc::new(FakeTrash::default());
    let r = run(
        &job(&[&src], None, delete_opts(OutFormat::Png)),
        &ConvertEnv::new().with_trasher(trash.clone()),
    );
    assert!(matches!(conv(&r, 0).notes[..], [Note::FirstPageOnly(2)]));
    assert_kept_for_lost_information(&r, &trash, &src);
}

#[test]
fn a_flattened_transparency_or_lost_metadata_keeps_the_source_too() {
    let d = TempDir::new();
    let trash = Arc::new(FakeTrash::default());
    let env = ConvertEnv::new().with_trasher(trash.clone());
    // 투명한 PNG → JPEG(배경 합성).
    let clear = image::RgbaImage::from_pixel(6, 6, image::Rgba([10, 20, 30, 100]));
    let src = d.write(
        "clear.png",
        &crate::testutil::encode(
            &image::DynamicImage::ImageRgba8(clear),
            image::ImageFormat::Png,
        ),
    );
    let r = run(&job(&[&src], None, delete_opts(OutFormat::Jpeg)), &env);
    assert_eq!(conv(&r, 0).notes, [Note::AlphaFlattened]);
    assert_kept_for_lost_information(&r, &trash, &src);
    // EXIF 복사를 요청했는데 출력 형식이 담지 못한다.
    let rot = d.write("rot.jpg", &jpeg_with_orientation(8, 4, 6));
    let mut o = delete_opts(OutFormat::Bmp);
    o.copy_exif = true;
    let r = run(&job(&[&rot], Some(&d.path().join("o")), o), &env);
    assert_eq!(
        conv(&r, 0).notes,
        [Note::MetaNotCopied(MetaWhy::TargetUnsupported)]
    );
    assert!(rot.exists() && trash.paths().is_empty());
}

#[test]
fn a_lossless_conversion_still_sends_the_source_to_the_trash() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(9, 9)); // 불투명 PNG → WebP: 잃는 것이 없다
    let trash = Arc::new(FakeTrash::default());
    let r = run(
        &job(&[&src], None, delete_opts(OutFormat::WebP)),
        &ConvertEnv::new().with_trasher(trash.clone()),
    );
    assert!(conv(&r, 0).notes.is_empty());
    assert_eq!(conv(&r, 0).source, SourceFate::Trashed);
}

// ---------- 보안 M-1: 임시 파일 청소는 우리가 만든 이름만 ----------

#[test]
fn the_cleaner_only_removes_names_in_the_exact_pattern_we_write() {
    use std::time::Duration;
    let d = TempDir::new();
    let old = std::time::SystemTime::now() - Duration::from_secs(7200);
    let age = |p: &Path| {
        std::fs::File::options()
            .write(true)
            .open(p)
            .unwrap()
            .set_modified(old)
            .unwrap();
    };
    // 우리가 실제로 만드는 이름(쓰기 쪽 판정 함수와 같은 것).
    let ours = d.write(&crate::fileops::temp_name("tmp"), b"x");
    let hand = [
        ".tailview-tmp-notes.txt",
        ".tailview-tmp-",
        ".tailview-tmp-1-2",
        ".tailview-tmp-1-2-xyz",
        ".tailview-tmp-a-2-3f",
        ".tailview-tmp-1-2-3f-extra",
        ".tailview-tmp-1-2-3f.bak",
        ".tailview-tmp--2-3f",
        ".tailview-rename-1-2-3f",
        "tailview-tmp-1-2-3f",
    ];
    let mut theirs = Vec::new();
    for n in hand {
        let p = d.write(n, b"my notes");
        age(&p);
        theirs.push(p);
    }
    age(&ours);
    assert_eq!(clean_stale_temps(d.path(), Duration::from_secs(3600)), 1);
    assert!(!ours.exists(), "우리 임시 파일은 치운다");
    for p in &theirs {
        assert!(p.exists(), "사용자 파일 보존: {}", p.display());
    }
}

// ---------- 보안 M-4: 격리 ----------

#[test]
fn the_default_environment_isolates_like_the_viewer_does() {
    let env = ConvertEnv::new();
    #[cfg(any(feature = "svg", feature = "avif"))]
    assert!(matches!(env.isolation, crate::decode::Isolation::Worker(_)));
    #[cfg(not(any(feature = "svg", feature = "avif")))]
    assert!(matches!(env.isolation, crate::decode::Isolation::InProcess));
}

#[cfg(feature = "svg")]
#[test]
fn an_svg_is_refused_when_the_environment_has_no_isolation() {
    let d = TempDir::new();
    let svg = d.write(
        "a.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#,
    );
    let mut env = ConvertEnv::new();
    env.isolation = crate::decode::Isolation::InProcess;
    let r = run(&job(&[&svg], None, opts(OutFormat::Png)), &env);
    assert_eq!(failed_kind(&r, 0), ErrorKind::FeatureOff);
    assert!(!d.path().join("a.png").exists());
}

// ---------- 쓰기 권한 오류 문구 ----------

#[test]
fn a_write_permission_error_is_not_reported_as_a_read_permission_error() {
    let d = TempDir::new();
    let src = d.write("a.png", &png(8, 8));
    let fs = FakeFs {
        fail_from: Some(0),
        kind: Some(io::ErrorKind::PermissionDenied),
        ..FakeFs::default()
    };
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), opts(OutFormat::Bmp)),
        &ConvertEnv::new().with_fs(Arc::new(fs)),
    );
    assert_eq!(failed_kind(&r, 0), ErrorKind::WriteDenied);
    assert_ne!(
        crate::i18n::text(crate::i18n::Lang::Ko, ErrorKind::WriteDenied.msg_key()),
        crate::i18n::text(crate::i18n::Lang::Ko, ErrorKind::PermissionDenied.msg_key())
    );
}

#[cfg(unix)]
#[test]
fn a_source_we_cannot_read_still_says_read_permission() {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new();
    let src = d.write("a.png", &png(8, 8));
    std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o000)).unwrap();
    let can_read = std::fs::read(&src).is_ok();
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), opts(OutFormat::Bmp)),
        &ConvertEnv::new(),
    );
    std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o644)).unwrap();
    if !can_read {
        assert_eq!(failed_kind(&r, 0), ErrorKind::PermissionDenied);
    }
}

// ---------- Rust H-1: 패닉은 빈 성공이 아니다 ----------

#[test]
fn a_panic_outside_the_items_is_a_failed_batch_not_an_empty_success() {
    use crate::convert::plan::BatchError;
    let woken = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&woken);
    let task = ConvertTask::spawn_runner(
        Box::new(|_, _| panic!("planning blew up")),
        Arc::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }),
        CancelToken::default(),
    )
    .unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let report = loop {
        if let Some(r) = task.take_report() {
            break r;
        }
        assert!(
            std::time::Instant::now() < end,
            "10초 안에 보고가 와야 한다"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    };
    assert_eq!(report.unwrap_err(), BatchError::Internal);
    assert_eq!(woken.load(Ordering::SeqCst), 1, "UI를 깨운다");
}

// ---------- Rust M-1: 방향 태그가 못 실리면 그림을 돌린다 ----------

#[test]
fn an_exif_block_too_big_for_jpeg_cannot_carry_the_orientation_so_the_picture_is_rotated() {
    let d = TempDir::new();
    let mut big = crate::convert::exif::tests::exif_with_orientation(true, 6);
    big.resize(MAX_JPEG_EXIF + 100, 0);
    let webp = encode(&[120u8; 8 * 4 * 4], (8, 4), OutFormat::WebP, 90, Some(&big))
        .unwrap()
        .bytes;
    let src = d.write("big.webp", &webp);
    let mut o = opts(OutFormat::Jpeg);
    o.copy_exif = true;
    o.fix_orientation = false;
    let r = run(
        &job(&[&src], Some(&d.path().join("o")), o),
        &ConvertEnv::new(),
    );
    let c = conv(&r, 0);
    assert_eq!(
        (c.width, c.height),
        (4, 8),
        "태그를 못 실으니 픽셀을 돌렸다"
    );
    assert!(c.notes.contains(&Note::MetaNotCopied(MetaWhy::TooLarge)));
    let img = decode(
        &std::fs::read(&c.output).unwrap(),
        &DecodeOptions::default(),
    )
    .unwrap();
    assert_eq!(img.orientation, crate::Orientation::Normal);
}

#[test]
fn stale_temp_files_are_cleaned_but_young_and_foreign_files_are_not() {
    use std::time::Duration;
    let d = TempDir::new();
    let stale = d.write(".tailview-tmp-1-0-abc", b"x");
    let young = d.write(".tailview-tmp-2-0-abc", b"x");
    let other = d.write(".other-file", b"x");
    let normal = d.write("pic.png", b"x");
    let old = std::time::SystemTime::now() - Duration::from_secs(7200);
    std::fs::File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let n = clean_stale_temps(d.path(), Duration::from_secs(3600));
    assert_eq!(n, 1);
    assert!(!stale.exists());
    assert!(young.exists() && other.exists() && normal.exists());
    assert_eq!(
        clean_stale_temps(&d.path().join("missing"), Duration::ZERO),
        0
    );
}

#[test]
fn a_spawned_task_delivers_events_and_a_report() {
    let d = TempDir::new();
    let ins: Vec<PathBuf> = (0..3)
        .map(|i| d.write(&format!("p{i}.png"), &png(8, 8)))
        .collect();
    let j = ConvertJob {
        inputs: ins,
        out_dir: Some(d.path().join("o")),
        options: opts(OutFormat::Bmp),
    };
    let task = ConvertTask::spawn(j, ConvertEnv::new(), Arc::new(|| {})).unwrap();
    let report = wait_report(&task);
    assert_eq!(report.unwrap().summary().converted, 3);
    assert!(
        task.events()
            .try_iter()
            .any(|e| matches!(e, Event::Started { total: 3 }))
    );
}

#[test]
fn a_spawned_task_can_be_cancelled_and_ends_with_a_cancelled_report() {
    let d = TempDir::new();
    let ins: Vec<PathBuf> = (0..4)
        .map(|i| d.write(&format!("p{i}.png"), &png(8, 8)))
        .collect();
    let j = ConvertJob {
        inputs: ins,
        out_dir: Some(d.path().join("o")),
        options: opts(OutFormat::Bmp),
    };
    // 첫 항목이 쓰기에 들어가면 잡아 두고, 시험이 취소한 뒤에 푼다: 빠른 기계에서도 취소가 먼저다.
    let (gate_tx, gate) = crate::testutil::Gate::new();
    let (reached_tx, reached) = std::sync::mpsc::channel::<()>();
    let mut env = ConvertEnv::new();
    env.on_stage = Some(Arc::new(move |_, s| {
        if s == Stage::Write {
            let _ = reached_tx.send(());
            gate.wait();
        }
    }));
    let task = ConvertTask::spawn(j, env, Arc::new(|| {})).unwrap();
    reached
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("첫 항목이 쓰기에 닿는다");
    task.cancel();
    let _ = gate_tx.send(());
    let report = wait_report(&task).unwrap();
    assert_eq!(report.stopped, Some(StopReason::Cancelled));
    assert_eq!(report.summary().converted, 0);
    assert!(
        std::fs::read_dir(d.path().join("o"))
            .map(|rd| rd.count())
            .unwrap_or(0)
            == 0,
        "임시 파일 0"
    );
}

/// 10초 시한을 둔 결과 기다리기.
fn wait_report(task: &ConvertTask) -> Result<BatchReport, crate::convert::plan::BatchError> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        if let Some(r) = task.take_report() {
            return r;
        }
        assert!(std::time::Instant::now() < end, "시간 초과: 결과를 못 받음");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}
