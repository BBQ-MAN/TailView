use super::*;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use tailview_core::convert::ConvertEnv;
use tailview_core::fileops::{Fs, RealFs};
use tailview_core::{ErrorKind, ViewerError};

// ---------- 도우미 ----------

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// `target/eval-tmp/` 아래의 임시 폴더(드롭하면 지운다).
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/eval-tmp");
        let p = base.join(format!(
            "cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join(name);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&p, bytes).unwrap();
        p
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([(x * 7) as u8, (y * 5) as u8, 90, 255])
    });
    let mut out = io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn no_env(_: &str) -> Option<OsString> {
    None
}

fn go(args: &[&str]) -> Out {
    go_with(args, &CancelToken::default(), None)
}

fn go_with(args: &[&str], cancel: &CancelToken, trasher: Option<Arc<dyn Trasher>>) -> Out {
    let v: Vec<OsString> = args.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_with_env(&v, &no_env, cancel, test_env(trasher), &mut out, &mut err);
    Out {
        code,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
    }
}

/// 제품 환경에서 화면 보호기 막기(`caffeinate`)만 끈 시험 환경.
fn test_env(trasher: Option<Arc<dyn Trasher>>) -> ConvertEnv {
    product_env(trasher).with_keep_awake(false)
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn json(o: &Out) -> serde_json::Value {
    serde_json::from_str(&o.stdout)
        .unwrap_or_else(|e| panic!("올바른 JSON이 아니다: {e}\n{}", o.stdout))
}

#[derive(Debug, Default)]
struct FakeTrash {
    trashed: Mutex<Vec<PathBuf>>,
    fail: bool,
}

impl Trasher for FakeTrash {
    fn trash(&self, path: &Path) -> Result<(), ViewerError> {
        if self.fail {
            return Err(ViewerError::new(ErrorKind::NoTrash, "fake"));
        }
        self.trashed.lock().unwrap().push(path.to_path_buf());
        std::fs::remove_file(path).unwrap();
        Ok(())
    }
}

struct FullDisk;
impl Fs for FullDisk {
    fn hard_link(&self, _: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::StorageFull))
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        RealFs.rename(from, to)
    }
}

// ---------- 종료 코드 ----------

#[test]
fn success_exits_zero_and_writes_the_outputs() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(16, 8));
    let out = t.path().join("out");
    let r = go(&[
        "convert",
        s(&a),
        "--to",
        "webp",
        "--out",
        s(&out),
        "--lang",
        "en",
    ]);
    assert_eq!(r.code, EXIT_OK, "{}{}", r.stdout, r.stderr);
    assert_eq!(files(&out), ["a.webp"]);
    assert!(r.stdout.contains("a.webp"), "{}", r.stdout);
    assert!(r.stdout.contains("Converted 1"), "{}", r.stdout);
    assert!(r.stderr.is_empty(), "{}", r.stderr);
}

#[test]
fn korean_is_the_default_language() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let r = go(&[
        "convert",
        s(&a),
        "--to",
        "bmp",
        "--out",
        s(&t.path().join("o")),
    ]);
    assert_eq!(r.code, EXIT_OK);
    assert!(r.stdout.contains("변환"), "{}", r.stdout);
}

#[test]
fn skipping_an_existing_output_is_not_a_failure() {
    let t = Tmp::new();
    let a = t.write("a.jpg", &png(8, 8));
    t.write("a.png", b"existing");
    let r = go(&["convert", s(&a), "--to", "png", "--lang", "en"]);
    assert_eq!(r.code, EXIT_OK, "{}{}", r.stdout, r.stderr);
    assert!(r.stdout.contains("Skipped 1"), "{}", r.stdout);
    assert_eq!(std::fs::read(t.path().join("a.png")).unwrap(), b"existing");
}

#[test]
fn some_failures_exit_one_and_the_good_files_still_convert() {
    let t = Tmp::new();
    let good = t.write("good.png", &png(8, 8));
    let bad = t.write("bad.png", b"this is not an image");
    let gone = t.path().join("gone.png");
    let out = t.path().join("out");
    let r = go(&[
        "convert",
        s(&bad),
        s(&gone),
        s(&good),
        "--to",
        "bmp",
        "--out",
        s(&out),
        "--lang",
        "en",
    ]);
    assert_eq!(r.code, EXIT_PARTIAL);
    assert_eq!(files(&out), ["good.bmp"]);
    assert!(r.stderr.contains("bad.png"), "{}", r.stderr);
    assert!(r.stderr.contains("gone.png"), "{}", r.stderr);
    assert!(r.stdout.contains("Failed 2"), "{}", r.stdout);
}

#[test]
fn usage_errors_exit_two_with_a_hint_on_stderr() {
    for (args, needle) in [
        (vec!["convert", "a.png"], "--to"),
        (vec!["convert", "--to", "png"], "input"),
        (
            vec!["convert", "a.png", "--to", "png", "--bogus"],
            "--bogus",
        ),
        (
            vec!["convert", "a.png", "--to", "png", "--quality", "500"],
            "--quality",
        ),
        (vec!["frobnicate"], "frobnicate"),
        (vec![], "convert"),
    ] {
        let mut a = args.clone();
        a.extend(["--lang", "en"]);
        if args.is_empty() {
            a = vec![];
        }
        let r = go(&a);
        assert_eq!(r.code, EXIT_USAGE, "{args:?}");
        assert!(r.stdout.is_empty(), "{args:?}: {}", r.stdout);
        assert!(r.stderr.contains(needle), "{args:?}: {}", r.stderr);
        assert!(r.stderr.contains("--help"), "{args:?}: {}", r.stderr);
    }
}

#[test]
fn usage_errors_are_korean_by_default_and_follow_the_environment() {
    let v: Vec<OsString> = ["convert", "a.png"].iter().map(OsString::from).collect();
    let (mut o, mut e) = (Vec::new(), Vec::new());
    assert_eq!(
        run(&v, &no_env, &CancelToken::default(), None, &mut o, &mut e),
        EXIT_USAGE
    );
    assert!(String::from_utf8(e).unwrap().contains("오류"));
    let en_env = |k: &str| (k == "LANG").then(|| OsString::from("en_US.UTF-8"));
    let (mut o, mut e) = (Vec::new(), Vec::new());
    run(&v, &en_env, &CancelToken::default(), None, &mut o, &mut e);
    assert!(String::from_utf8(e).unwrap().contains("Error"));
    let ko_env = |k: &str| (k == "TAILVIEW_LANG").then(|| OsString::from("ko"));
    let (mut o, mut e) = (Vec::new(), Vec::new());
    run(&v, &ko_env, &CancelToken::default(), None, &mut o, &mut e);
    assert!(String::from_utf8(e).unwrap().contains("오류"));
}

#[test]
fn a_cancelled_run_exits_three_and_writes_nothing() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let out = t.path().join("out");
    let token = CancelToken::default();
    token.cancel();
    let r = go_with(
        &[
            "convert",
            s(&a),
            "--to",
            "bmp",
            "--out",
            s(&out),
            "--lang",
            "en",
        ],
        &token,
        None,
    );
    assert_eq!(r.code, EXIT_STOPPED);
    assert!(
        !out.exists(),
        "계획 단계에서 멈춰 출력 폴더도 만들지 않는다"
    );
    assert!(r.stdout.contains("Cancelled"), "{}{}", r.stdout, r.stderr);
}

#[test]
fn a_full_disk_stops_the_run_with_exit_three_and_no_temp_files() {
    let t = Tmp::new();
    let ins: Vec<PathBuf> = (0..8)
        .map(|i| t.write(&format!("p{i}.png"), &png(8, 8)))
        .collect();
    let out = t.path().join("out");
    let mut v = vec!["convert".to_owned()];
    v.extend(ins.iter().map(|p| s(p).to_owned()));
    v.extend(
        [
            "--to",
            "bmp",
            "--out",
            s(&out),
            "--jobs",
            "1",
            "--lang",
            "en",
        ]
        .map(String::from),
    );
    let parsed = match args::parse(&v.iter().map(OsString::from).collect::<Vec<_>>()).unwrap() {
        args::Invocation::Convert(c) => *c,
        _ => panic!(),
    };
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let env = ConvertEnv::new().with_fs(Arc::new(FullDisk));
    let code = execute(
        parsed,
        Lang::En,
        env,
        &CancelToken::default(),
        &mut o,
        &mut e,
    );
    assert_eq!(code, EXIT_STOPPED);
    assert!(files(&out).is_empty(), "임시 파일 0");
    let text = String::from_utf8(e).unwrap() + &String::from_utf8(o).unwrap();
    assert!(text.contains("disk"), "{text}");
    assert!(text.contains("Stopped"), "{text}");
    for p in &ins {
        assert!(p.exists());
    }
}

// ---------- --dry-run ----------

fn snapshot(dir: &Path) -> Vec<(String, u64)> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, u64)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let p = e.path();
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().into_owned();
            let m = std::fs::symlink_metadata(&p).unwrap();
            out.push((rel, m.len()));
            if m.is_dir() {
                walk(&p, base, out);
            }
        }
    }
    let mut v = Vec::new();
    walk(dir, dir, &mut v);
    v.sort();
    v
}

#[test]
fn dry_run_writes_nothing_not_even_the_output_folder() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let b = t.write("b.jpg", &png(8, 8));
    t.write("b.webp", b"already there");
    let out = t.path().join("newout");
    let before = snapshot(t.path());
    let r = go(&[
        "convert",
        s(&a),
        s(&b),
        "--to",
        "webp",
        "--out",
        s(&out),
        "--dry-run",
        "--lang",
        "en",
    ]);
    assert_eq!(r.code, EXIT_OK, "{}{}", r.stdout, r.stderr);
    assert_eq!(snapshot(t.path()), before);
    assert!(!out.exists());
    assert!(r.stdout.contains("a.webp"), "{}", r.stdout);
    assert!(r.stdout.contains("dry run"), "{}", r.stdout);
}

#[test]
fn dry_run_shows_skips_and_rejections_and_exits_one_for_rejections() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let r = go(&["convert", s(&a), "--to", "png", "--dry-run", "--lang", "en"]);
    assert_eq!(r.code, EXIT_PARTIAL);
    assert!(r.stderr.contains("Rejected"), "{}{}", r.stdout, r.stderr);
    assert_eq!(files(t.path()), ["a.png"]);
}

#[test]
fn dry_run_with_a_bad_output_folder_fails_without_creating_anything() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let file = t.write("afile", b"x");
    let r = go(&[
        "convert",
        s(&a),
        "--to",
        "bmp",
        "--out",
        s(&file),
        "--dry-run",
        "--lang",
        "en",
    ]);
    assert_eq!(r.code, EXIT_PARTIAL);
    assert!(r.stderr.contains("output folder"), "{}", r.stderr);
    assert_eq!(files(t.path()), ["a.png", "afile"]);
}

// ---------- --json ----------

#[test]
fn json_output_is_one_valid_document_with_the_documented_fields() {
    let t = Tmp::new();
    let good = t.write("good.png", &png(8, 8));
    let bad = t.write("bad.png", b"nope");
    let out = t.path().join("out");
    let r = go(&[
        "convert",
        s(&good),
        s(&bad),
        "--to",
        "jpg",
        "--out",
        s(&out),
        "--json",
    ]);
    assert_eq!(r.code, EXIT_PARTIAL);
    let j = json(&r);
    assert_eq!(j["version"], 1);
    assert_eq!(j["dry_run"], false);
    assert_eq!(j["exit_code"], 1);
    assert_eq!(j["stopped"], serde_json::Value::Null);
    assert_eq!(j["summary"]["converted"], 1);
    assert_eq!(j["summary"]["failed"], 1);
    let items = j["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "입력 순서");
    assert_eq!(items[0]["index"], 0);
    assert_eq!(items[0]["source"], s(&good));
    assert_eq!(items[0]["status"], "converted");
    assert_eq!(items[0]["output"], s(&out.join("good.jpg")));
    assert_eq!(items[0]["width"], 8);
    assert_eq!(items[0]["height"], 8);
    assert_eq!(
        items[0]["bytes"],
        std::fs::metadata(out.join("good.jpg")).unwrap().len()
    );
    assert_eq!(items[0]["notes"], serde_json::json!([]));
    assert_eq!(items[0]["source_fate"], "kept");
    assert_eq!(items[1]["status"], "failed");
    assert_eq!(items[1]["error"], "unsupported_format");
    assert!(items[1]["message"].is_string());
    assert!(
        r.stderr.is_empty(),
        "JSON 모드는 stderr에 아무것도 쓰지 않는다: {}",
        r.stderr
    );
}

#[test]
fn json_reports_skips_notes_and_the_stop_reason() {
    let t = Tmp::new();
    let a = t.write("a.jpg", &png(8, 8));
    t.write("a.png", b"existing");
    let r = go(&["convert", s(&a), "--to", "png", "--json"]);
    let j = json(&r);
    assert_eq!(j["items"][0]["status"], "skipped");
    assert_eq!(j["items"][0]["reason"], "exists");
    assert_eq!(j["exit_code"], 0);
    // 알파 합성 표시와 취소.
    let rgba = t.write("t.png", &{
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 100]));
        let mut c = io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut c, image::ImageFormat::Png)
            .unwrap();
        c.into_inner()
    });
    let r = go(&[
        "convert",
        s(&rgba),
        "--to",
        "bmp",
        "--out",
        s(&t.path().join("o")),
        "--json",
    ]);
    assert_eq!(
        json(&r)["items"][0]["notes"],
        serde_json::json!(["alpha_flattened"])
    );
    let token = CancelToken::default();
    token.cancel();
    let r = go_with(
        &[
            "convert",
            s(&a),
            "--to",
            "bmp",
            "--out",
            s(&t.path().join("o2")),
            "--json",
        ],
        &token,
        None,
    );
    let j = json(&r);
    assert_eq!(j["stopped"], "cancelled");
    assert_eq!(j["exit_code"], 3);
    assert_eq!(j["items"][0]["status"], "cancelled");
}

#[test]
fn json_dry_run_lists_the_plan() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let r = go(&["convert", s(&a), "--to", "webp", "--dry-run", "--json"]);
    let j = json(&r);
    assert_eq!(j["dry_run"], true);
    assert_eq!(j["items"][0]["action"], "write");
    assert_eq!(j["items"][0]["dest"], s(&t.path().join("a.webp")));
    assert_eq!(files(t.path()), ["a.png"]);
}

#[test]
fn json_escapes_awkward_file_names() {
    let t = Tmp::new();
    // 따옴표·역슬래시가 든 입력 이름은 출력 이름으로 쓸 수 없어 그 항목만 실패하지만, JSON은 그 경로를 그대로 담아야 한다.
    let odd = t.write("q\"uote \\ back.png", &png(4, 4));
    let fine = t.write("한글 🐶 tab\tname.png", &png(4, 4));
    let r = go(&[
        "convert",
        s(&odd),
        s(&fine),
        "--to",
        "bmp",
        "--out",
        s(&t.path().join("o")),
        "--json",
    ]);
    let j = json(&r);
    assert_eq!(j["items"][0]["source"], s(&odd));
    assert_eq!(j["items"][0]["status"], "failed");
    assert_eq!(j["items"][0]["error"], "bad_name");
    assert_eq!(j["items"][1]["source"], s(&fine));
    assert_eq!(
        j["items"][1]["status"], "failed",
        "탭 문자는 이름에 쓸 수 없다"
    );
}

#[test]
fn a_usage_error_with_json_still_goes_to_stderr_as_text() {
    let r = go(&["convert", "a.png", "--json"]);
    assert_eq!(r.code, EXIT_USAGE);
    assert!(r.stdout.is_empty());
}

// ---------- 폴더·재귀·원본 삭제·청소 ----------

#[test]
fn folders_are_expanded_and_recursive_goes_deeper() {
    let t = Tmp::new();
    t.write("in/a.png", &png(4, 4));
    t.write("in/sub/b.png", &png(4, 4));
    t.write("in/notes.txt", b"hi");
    let out = t.path().join("out");
    let r = go(&[
        "convert",
        s(&t.path().join("in")),
        "--to",
        "bmp",
        "--out",
        s(&out),
    ]);
    assert_eq!(r.code, EXIT_OK, "{}{}", r.stdout, r.stderr);
    assert_eq!(files(&out), ["a.bmp"]);
    let out2 = t.path().join("out2");
    let r = go(&[
        "convert",
        s(&t.path().join("in")),
        "--to",
        "bmp",
        "--out",
        s(&out2),
        "--recursive",
    ]);
    assert_eq!(r.code, EXIT_OK);
    assert_eq!(files(&out2), ["a.bmp", "b.bmp"]);
}

#[test]
fn an_empty_folder_is_not_an_error() {
    let t = Tmp::new();
    std::fs::create_dir(t.path().join("empty")).unwrap();
    let r = go(&[
        "convert",
        s(&t.path().join("empty")),
        "--to",
        "bmp",
        "--lang",
        "en",
    ]);
    assert_eq!(r.code, EXIT_OK);
    assert!(r.stdout.contains("Nothing to convert"), "{}", r.stdout);
}

#[test]
fn delete_source_trashes_only_verified_originals() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let skipped = t.write("b.jpg", &png(8, 8));
    t.write("b.webp", b"existing");
    let trash = Arc::new(FakeTrash::default());
    let r = go_with(
        &[
            "convert",
            s(&a),
            s(&skipped),
            "--to",
            "webp",
            "--delete-source",
            "--on-exists",
            "skip",
            "--lang",
            "en",
        ],
        &CancelToken::default(),
        Some(trash.clone()),
    );
    assert_eq!(r.code, EXIT_OK, "{}{}", r.stdout, r.stderr);
    assert_eq!(
        trash.trashed.lock().unwrap().as_slice(),
        std::slice::from_ref(&a)
    );
    assert!(!a.exists() && skipped.exists());
    assert!(r.stdout.contains("trash"), "{}", r.stdout);
}

#[test]
fn a_delete_source_that_cannot_trash_exits_one_and_keeps_the_original() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let trash = Arc::new(FakeTrash {
        fail: true,
        ..FakeTrash::default()
    });
    let r = go_with(
        &[
            "convert",
            s(&a),
            "--to",
            "webp",
            "--delete-source",
            "--lang",
            "en",
        ],
        &CancelToken::default(),
        Some(trash),
    );
    assert_eq!(r.code, EXIT_PARTIAL, "{}{}", r.stdout, r.stderr);
    assert!(a.exists());
    assert!(t.path().join("a.webp").exists(), "출력은 남는다");
    // 휴지통 자체가 없는 환경도 같다.
    let r = go(&["convert", s(&a), "--to", "bmp", "--delete-source"]);
    assert_eq!(r.code, EXIT_PARTIAL);
    assert!(a.exists());
}

#[test]
fn stale_temp_files_are_cleaned_at_start_but_not_in_a_dry_run() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(4, 4));
    let out = t.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let stale = t.write("out/.tailview-tmp-9-0-dead", b"half written");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    std::fs::File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let fresh = t.write("out/.tailview-tmp-10-0-live", b"in progress elsewhere");
    let r = go(&[
        "convert",
        s(&a),
        "--to",
        "bmp",
        "--out",
        s(&out),
        "--dry-run",
    ]);
    assert_eq!(r.code, EXIT_OK);
    assert!(stale.exists(), "dry-run은 아무것도 지우지 않는다");
    let r = go(&["convert", s(&a), "--to", "bmp", "--out", s(&out)]);
    assert_eq!(r.code, EXIT_OK);
    assert!(!stale.exists(), "낡은 임시 파일은 시작할 때 치운다");
    assert!(fresh.exists(), "방금 만든 것은 남의 진행 중일 수 있다");
}

#[test]
fn parallel_runs_give_the_same_files_as_a_single_thread() {
    let t = Tmp::new();
    let ins: Vec<PathBuf> = (0..9)
        .map(|i| t.write(&format!("p{i}.png"), &png(8 + i, 6 + i)))
        .collect();
    let mut snaps = Vec::new();
    for jobs in ["1", "4"] {
        let out = t.path().join(format!("out{jobs}"));
        let mut a = vec!["convert".to_owned()];
        a.extend(ins.iter().map(|p| s(p).to_owned()));
        a.extend(
            [
                "--to",
                "webp",
                "--max-side",
                "10",
                "--out",
                s(&out),
                "--jobs",
                jobs,
            ]
            .map(String::from),
        );
        let refs: Vec<&str> = a.iter().map(String::as_str).collect();
        assert_eq!(go(&refs).code, EXIT_OK);
        snaps.push(
            files(&out)
                .into_iter()
                .map(|n| std::fs::read(out.join(n)).unwrap())
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(snaps[0].len(), 9);
    assert_eq!(snaps[0], snaps[1]);
}

// ---------- help·version ----------

#[test]
fn help_is_bilingual_and_lists_every_option() {
    for (lang, head) in [("ko", "사용법"), ("en", "Usage")] {
        let r = go(&["--help", "--lang", lang]);
        assert_eq!(r.code, EXIT_OK);
        assert!(r.stdout.contains(head), "{lang}: {}", r.stdout);
        for opt in [
            "--to",
            "--out",
            "--quality",
            "--max-side",
            "--resize",
            "--upscale",
            "--pad",
            "--pad-color",
            "--background",
            "--prefix",
            "--suffix",
            "--on-exists",
            "--delete-source",
            "--copy-exif",
            "--no-fix-orientation",
            "--jobs",
            "--recursive",
            "--dry-run",
            "--json",
            "--lang",
        ] {
            assert!(r.stdout.contains(opt), "{lang}: {opt} 빠짐");
        }
        for code in ["0", "1", "2", "3"] {
            assert!(
                r.stdout.contains(&format!("  {code} ")),
                "{lang}: 종료 코드 {code} 설명 빠짐"
            );
        }
    }
    let r = go(&["convert", "--help"]);
    assert_eq!(r.code, EXIT_OK);
    assert!(r.stderr.is_empty());
}

#[test]
fn version_prints_the_package_version() {
    let r = go(&["--version"]);
    assert_eq!(r.code, EXIT_OK);
    assert!(r.stdout.starts_with("tailview-cli "), "{}", r.stdout);
    assert!(r.stdout.contains(tailview_core::version()));
}

// ---------- 평가 6: 사람용 출력의 제어 문자 ----------

#[test]
fn control_characters_in_names_are_shown_escaped_never_raw() {
    let t = Tmp::new();
    t.write("e\u{1b}[31mRED\u{1b}[0m.png", &png(8, 8));
    t.write("line\nbreak.png", &png(8, 8));
    t.write("bell\u{7}\u{202e}x.png", &png(8, 8));
    let out = t.path().join("out");
    for extra in [
        &["--lang", "en"][..],
        &["--lang", "ko"],
        &["--lang", "en", "--dry-run"],
    ] {
        let mut a = vec!["convert", s(t.path()), "--to", "bmp", "-o", s(&out)];
        a.extend_from_slice(extra);
        let r = go(&a);
        let all = format!("{}{}", r.stdout, r.stderr);
        for bad in ['\u{1b}', '\u{7}', '\u{202e}'] {
            assert!(!all.contains(bad), "{bad:?} 그대로 나옴: {all:?}");
        }
        assert!(all.contains("\\x1b[31mRED\\x1b[0m.png"), "{all}");
        assert!(all.contains("line\\nbreak.png"), "{all}");
        assert!(all.contains("bell\\x07"), "{all}");
        // 줄바꿈이 든 이름이 줄을 나누지 않는다: 이름 하나는 한 줄 안에 있다.
        assert!(all.lines().any(|l| l.contains("line\\nbreak.png")));
    }
}

#[test]
fn control_characters_in_a_problem_path_and_in_usage_errors_are_escaped_too() {
    let r = go(&["convert", "--ba\u{1b}[2Jd", "x.png", "--to", "png"]);
    assert_eq!(r.code, EXIT_USAGE);
    assert!(!r.stderr.contains('\u{1b}'), "{:?}", r.stderr);
    assert!(r.stderr.contains("\\x1b"), "{}", r.stderr);
    let r = go(&["bad\ncommand"]);
    assert!(!r.stderr.contains("bad\ncommand"), "{:?}", r.stderr);
    // 폴더가 없는 입력(문제 줄)에도 같다.
    let r = go(&["convert", "no\u{1b}such", "--to", "png", "--lang", "en"]);
    assert!(!format!("{}{}", r.stdout, r.stderr).contains('\u{1b}'));
}

// ---------- 보안 H-1: 정보를 잃은 변환 + 원본 삭제 ----------

fn two_frame_gif() -> Vec<u8> {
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
    bytes
}

#[test]
fn deleting_the_source_of_an_animation_is_refused_with_the_reason_shown() {
    let t = Tmp::new();
    let a = t.write("anim.gif", &two_frame_gif());
    let trash = Arc::new(FakeTrash::default());
    for lang in ["ko", "en"] {
        let r = go_with(
            &[
                "convert",
                s(&a),
                "--to",
                "png",
                "--delete-source",
                "-o",
                s(&t.path().join(format!("o-{lang}"))),
                "--lang",
                lang,
            ],
            &CancelToken::default(),
            Some(trash.clone()),
        );
        assert_eq!(r.code, EXIT_PARTIAL, "{}{}", r.stdout, r.stderr);
        let all = format!("{}{}", r.stdout, r.stderr);
        let want = if lang == "ko" {
            "변환에서 정보가 사라져 원본을 남김"
        } else {
            "Information was lost in the conversion, so the original was kept"
        };
        assert!(all.contains(want), "{all}");
    }
    assert!(trash.trashed.lock().unwrap().is_empty());
    assert!(a.exists());
    let r = go_with(
        &[
            "convert",
            s(&a),
            "--to",
            "png",
            "--delete-source",
            "--json",
            "-o",
            s(&t.path().join("oj")),
        ],
        &CancelToken::default(),
        Some(trash.clone()),
    );
    let j = json(&r);
    let item = &j["items"][0];
    assert_eq!(item["source_fate"], "trash_failed");
    assert_eq!(item["source_error"], "info_lost");
    assert_eq!(item["notes"][0], "first_frame_only");
}

// ---------- 평가 7: 쓰기 권한 문구 ----------

struct Denied;
impl Fs for Denied {
    fn hard_link(&self, _: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
    fn rename(&self, _: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
}

#[test]
fn a_write_permission_failure_says_write_permission() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let out = t.path().join("out");
    let v: Vec<OsString> = [
        "convert",
        s(&a),
        "--to",
        "bmp",
        "-o",
        s(&out),
        "--json",
        "--lang",
        "ko",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let env = test_env(None).with_fs(Arc::new(Denied));
    let code = run_with_env(&v, &no_env, &CancelToken::default(), env, &mut o, &mut e);
    assert_eq!(code, EXIT_PARTIAL);
    let j: serde_json::Value = serde_json::from_slice(&o).unwrap();
    assert_eq!(j["items"][0]["error"], "write_denied");
    assert_eq!(j["items"][0]["message"], "쓸 권한이 없음");
}

// ---------- 평가 8: --no-fix-orientation은 --copy-exif와 함께만 ----------

#[test]
fn no_fix_orientation_without_copy_exif_is_a_usage_error() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let r = go(&[
        "convert",
        s(&a),
        "--to",
        "bmp",
        "--no-fix-orientation",
        "--lang",
        "en",
    ]);
    assert_eq!(r.code, EXIT_USAGE);
    assert!(
        r.stderr.contains("--no-fix-orientation") && r.stderr.contains("--copy-exif"),
        "{}",
        r.stderr
    );
}

// ---------- Rust M-5: stdout 쓰기 오류 ----------

struct BrokenOut;
impl io::Write for BrokenOut {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_failing_stdout_makes_an_otherwise_successful_run_exit_nonzero() {
    let t = Tmp::new();
    let a = t.write("a.png", &png(8, 8));
    let out = t.path().join("out");
    for extra in [&["--json"][..], &[]] {
        let mut v: Vec<OsString> = ["convert", s(&a), "--to", "bmp", "-o", s(&out)]
            .iter()
            .map(OsString::from)
            .collect();
        v.extend(extra.iter().map(OsString::from));
        let mut e = Vec::new();
        let code = run_with_env(
            &v,
            &no_env,
            &CancelToken::default(),
            test_env(None),
            &mut BrokenOut,
            &mut e,
        );
        assert_eq!(code, EXIT_PARTIAL, "{extra:?}");
        let _ = std::fs::remove_dir_all(&out);
    }
    // 도움말도 마찬가지.
    let mut e = Vec::new();
    let v = [OsString::from("--help")];
    assert_ne!(
        run_with_env(
            &v,
            &no_env,
            &CancelToken::default(),
            test_env(None),
            &mut BrokenOut,
            &mut e
        ),
        EXIT_OK
    );
}

// ---------- 보안 M-3: 명령줄 환경 ----------

#[test]
fn the_product_environment_never_decodes_svg_or_avif_in_process_without_a_worker() {
    let env = product_env(None);
    assert!(matches!(env.isolation, tailview_core::Isolation::InProcess));
    assert!(env.keep_awake, "도는 동안 화면 보호기를 막는다");
}

// ---------- Rust H-1: 항목 밖 패닉(내부 오류)은 성공 종료 코드가 아니다 ----------

#[test]
fn an_internal_batch_error_exits_one_and_says_internal_never_nothing_to_convert() {
    for (json, lang) in [(false, Lang::En), (false, Lang::Ko), (true, Lang::En)] {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let code = batch_error(lang, json, &BatchError::Internal, &mut o, &mut e);
        assert_eq!(code, EXIT_PARTIAL);
        let all = String::from_utf8(o).unwrap() + &String::from_utf8(e).unwrap();
        assert!(!all.contains("Nothing to convert") && !all.contains("변환할 파일이 없습니다"));
        if json {
            let v: serde_json::Value = serde_json::from_str(all.trim()).unwrap();
            assert_eq!(v["exit_code"], 1);
            assert_eq!(v["error"], "internal", "{all}");
        } else {
            assert!(all.contains("internal") || all.contains("내부"), "{all}");
        }
    }
    let (mut o, mut e) = (Vec::new(), Vec::new());
    assert_eq!(
        batch_error(Lang::En, false, &BatchError::Cancelled, &mut o, &mut e),
        EXIT_STOPPED
    );
}
