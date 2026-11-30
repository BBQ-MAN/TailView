//! 이진 통합 시험: 실제 `tailview-cli` 실행 파일을 띄워 종료 코드·출력·디스크를 본다. 임시 파일은 `target/eval-tmp/` 아래만 쓴다.
//! (`--delete-source`는 진짜 휴지통을 쓰므로 여기서 돌리지 않는다: 코어·라이브러리 시험이 가짜 휴지통으로 본다.)
//! 통합 시험 크레이트는 clippy.toml의 "시험 안 허용"이 닿지 않으므로 도우미도 `?`로 오류를 넘긴다.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

type R = Result<(), Box<dyn Error>>;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Result<Self, Box<dyn Error>> {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/eval-tmp");
        let p = base.join(format!(
            "bin-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&p)?;
        Ok(Self(p))
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<PathBuf, Box<dyn Error>> {
        let p = self.0.join(name);
        std::fs::write(&p, bytes)?;
        Ok(p)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn png(w: u32, h: u32) -> Result<Vec<u8>, Box<dyn Error>> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([(x * 9) as u8, (y * 4) as u8, 120, 255])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

fn cli(args: &[&str]) -> Result<Output, Box<dyn Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_tailview-cli"))
        .args(args)
        .env_remove("TAILVIEW_LANG")
        .env("TAILVIEW_KEEP_AWAKE", "0") // 시험이 진짜 caffeinate를 띄우지 않는다
        .env("LANG", "en_US.UTF-8")
        .env_remove("LC_ALL")
        .output()?)
}

fn out_s(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err_s(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn names(dir: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir)? {
        v.push(e?.file_name().to_string_lossy().into_owned());
    }
    v.sort();
    Ok(v)
}

fn p(path: &Path) -> Result<&str, Box<dyn Error>> {
    path.to_str().ok_or_else(|| "경로가 글자가 아니다".into())
}

#[test]
fn converts_a_file_and_exits_zero() -> R {
    let t = Tmp::new()?;
    let src = t.write("pic.png", &png(32, 16)?)?;
    let out = t.0.join("out");
    let o = cli(&[
        "convert",
        p(&src)?,
        "--to",
        "webp",
        "--out",
        p(&out)?,
        "--max-side",
        "16",
    ])?;
    assert_eq!(o.status.code(), Some(0), "{}{}", out_s(&o), err_s(&o));
    assert_eq!(names(&out)?, ["pic.webp"]);
    let img = image::open(out.join("pic.webp"))?;
    assert_eq!((img.width(), img.height()), (16, 8));
    assert!(out_s(&o).contains("pic.webp"));
    Ok(())
}

#[test]
fn usage_errors_exit_two() -> R {
    let o = cli(&["convert", "x.png"])?;
    assert_eq!(o.status.code(), Some(2));
    assert!(out_s(&o).is_empty());
    assert!(err_s(&o).contains("--to"), "{}", err_s(&o));
    assert_eq!(cli(&[])?.status.code(), Some(2));
    assert_eq!(
        cli(&["convert", "x.png", "--to", "png", "--quality", "999"])?
            .status
            .code(),
        Some(2)
    );
    Ok(())
}

#[test]
fn help_and_version_exit_zero() -> R {
    let o = cli(&["--help"])?;
    assert_eq!(o.status.code(), Some(0));
    assert!(out_s(&o).contains("Usage"));
    let o = Command::new(env!("CARGO_BIN_EXE_tailview-cli"))
        .args(["--help"])
        .env("TAILVIEW_LANG", "ko")
        .output()?;
    assert!(out_s(&o).contains("사용법"));
    let o = cli(&["--version"])?;
    assert_eq!(o.status.code(), Some(0));
    assert!(out_s(&o).starts_with("tailview-cli "));
    Ok(())
}

#[test]
fn a_bad_input_makes_exit_one_but_the_rest_converts() -> R {
    let t = Tmp::new()?;
    let good = t.write("good.png", &png(8, 8)?)?;
    let bad = t.write("bad.png", b"not an image")?;
    let out = t.0.join("out");
    let o = cli(&[
        "convert",
        p(&bad)?,
        p(&good)?,
        "--to",
        "bmp",
        "--out",
        p(&out)?,
    ])?;
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(names(&out)?, ["good.bmp"]);
    assert!(err_s(&o).contains("bad.png"));
    Ok(())
}

#[test]
fn an_output_that_is_the_input_is_refused_and_the_original_is_untouched() -> R {
    let t = Tmp::new()?;
    let bytes = png(8, 8)?;
    let src = t.write("a.png", &bytes)?;
    for policy in ["skip", "rename", "overwrite"] {
        let o = cli(&["convert", p(&src)?, "--to", "png", "--on-exists", policy])?;
        assert_eq!(o.status.code(), Some(1), "{policy}");
        assert_eq!(std::fs::read(&src)?, bytes, "{policy}");
        assert_eq!(names(&t.0)?, ["a.png"], "{policy}");
    }
    Ok(())
}

#[test]
fn dry_run_leaves_the_disk_alone() -> R {
    let t = Tmp::new()?;
    let src = t.write("a.png", &png(8, 8)?)?;
    let out = t.0.join("never");
    let o = cli(&[
        "convert",
        p(&src)?,
        "--to",
        "jpg",
        "--out",
        p(&out)?,
        "--dry-run",
    ])?;
    assert_eq!(o.status.code(), Some(0), "{}{}", out_s(&o), err_s(&o));
    assert!(!out.exists());
    assert_eq!(names(&t.0)?, ["a.png"]);
    assert!(out_s(&o).contains("a.jpg"));
    Ok(())
}

#[test]
fn json_mode_prints_one_document_whose_exit_code_matches_the_process() -> R {
    let t = Tmp::new()?;
    let good = t.write("g.png", &png(8, 8)?)?;
    let bad = t.write("b.png", b"junk")?;
    let out = t.0.join("out");
    let o = cli(&[
        "convert",
        p(&good)?,
        p(&bad)?,
        "--to",
        "png",
        "--out",
        p(&out)?,
        "--json",
    ])?;
    let j: serde_json::Value = serde_json::from_slice(&o.stdout)?;
    assert_eq!(
        i64::from(o.status.code().ok_or("종료 코드 없음")?),
        j["exit_code"].as_i64().ok_or("exit_code")?
    );
    assert_eq!(j["summary"]["converted"], 1);
    assert_eq!(j["summary"]["failed"], 1);
    assert_eq!(j["items"].as_array().map(Vec::len), Some(2));
    assert!(o.stderr.is_empty(), "{}", err_s(&o));
    Ok(())
}

#[test]
fn many_files_in_parallel_all_arrive() -> R {
    let t = Tmp::new()?;
    let dir = t.0.join("in");
    std::fs::create_dir(&dir)?;
    for i in 0..24 {
        std::fs::write(dir.join(format!("p{i:02}.png")), png(20 + i, 10 + i)?)?;
    }
    let out = t.0.join("out");
    let o = cli(&[
        "convert",
        p(&dir)?,
        "--to",
        "jpg",
        "--quality",
        "80",
        "--out",
        p(&out)?,
        "--jobs",
        "6",
    ])?;
    assert_eq!(o.status.code(), Some(0), "{}", err_s(&o));
    let got = names(&out)?;
    assert_eq!(got.len(), 24);
    assert!(got.iter().all(|n| n.ends_with(".jpg")));
    Ok(())
}
