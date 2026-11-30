use super::*;
use crate::args::{Invocation, parse};
use std::ffi::OsString;
use std::path::Path;

fn parse_os(list: &[&str]) -> Result<OsArgs, crate::args::UsageError> {
    let a: Vec<OsString> = std::iter::once("os-integration")
        .chain(list.iter().copied())
        .map(OsString::from)
        .collect();
    match parse(&a)? {
        Invocation::OsIntegration(o) => Ok(o),
        other => panic!("{other:?}"),
    }
}

fn base(tag: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/eval-tmp")
        .join(format!("os-{tag}"));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("폴더");
    p
}

fn go(list: &[&str]) -> (i32, String, String) {
    let o = parse_os(list).expect("해석");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&o, Lang::En, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).expect("UTF-8"),
        String::from_utf8(err).expect("UTF-8"),
    )
}

#[test]
fn parsing_requires_the_needed_values_and_rejects_unknown_things() {
    use crate::args::UsageError as U;
    assert!(
        matches!(parse_os(&["print", "--out", "x"]), Err(U::MissingValue(f)) if f == "--platform")
    );
    assert!(
        matches!(parse_os(&["print", "--platform", "windows", "--out", "x"]), Err(U::MissingValue(f)) if f == "--exe")
    );
    assert!(
        matches!(parse_os(&["print", "--platform", "macos"]), Err(U::MissingValue(f)) if f == "--out")
    );
    assert!(matches!(
        parse_os(&["print", "--platform", "linux", "--out", "x"]),
        Err(U::BadValue(_))
    ));
    assert!(matches!(
        parse_os(&["print", "--nope"]),
        Err(U::UnknownOption(_))
    ));
    assert!(matches!(parse_os(&["install"]), Err(U::UnknownCommand(_))));
    assert!(parse_os(&["plist", "--bundle-id", "kr.x.y", "--version", "1.2"]).is_ok());
    assert!(parse_os(&["print", "--platform", "macos", "--out", "x"]).is_ok());
}

#[test]
fn windows_print_writes_the_two_reg_files_and_nothing_else_and_never_overwrites_by_default() {
    let out = base("win");
    let o = out.to_string_lossy().into_owned();
    let (code, stdout, stderr) = go(&[
        "print",
        "--platform",
        "windows",
        "--exe",
        r"C:\Apps\tailview.exe",
        "--out",
        &o,
    ]);
    assert_eq!((code, stderr.as_str()), (0, ""), "{stdout}");
    let mut names: Vec<_> = std::fs::read_dir(&out)
        .expect("목록")
        .map(|e| e.expect("항목").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["tailview-install.reg", "tailview-uninstall.reg"]);
    let bytes = std::fs::read(out.join("tailview-install.reg")).expect("읽기");
    assert_eq!(&bytes[..2], &[0xff, 0xfe], "UTF-16LE BOM");
    assert!(stdout.contains("Nothing was registered"), "{stdout}");
    // 두 번째 실행: 이미 있으므로 하나도 쓰지 않고 코드 1.
    std::fs::write(out.join("tailview-uninstall.reg"), "mine").expect("쓰기");
    std::fs::remove_file(out.join("tailview-install.reg")).expect("지우기");
    let (code, _, stderr) = go(&[
        "print",
        "--platform",
        "windows",
        "--exe",
        r"C:\Apps\tailview.exe",
        "--out",
        &o,
    ]);
    assert_eq!(code, 1, "{stderr}");
    assert!(
        !out.join("tailview-install.reg").exists(),
        "하나라도 있으면 아무것도 쓰지 않는다"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("tailview-uninstall.reg")).expect("읽기"),
        "mine"
    );
    let (code, _, _) = go(&[
        "print",
        "--platform",
        "windows",
        "--exe",
        r"C:\Apps\tailview.exe",
        "--out",
        &o,
        "--overwrite",
    ]);
    assert_eq!(code, 0);
    assert_ne!(
        std::fs::read(out.join("tailview-uninstall.reg")).expect("읽기"),
        b"mine"
    );
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn hostile_values_exit_2_and_write_nothing() {
    let out = base("hostile");
    let o = out.to_string_lossy().into_owned();
    for exe in [
        "C:\\a\"b\\tailview.exe",
        "C:\\a\\%PATH%\\tailview.exe",
        "relative\\tailview.exe",
        "C:\\a\nb\\tailview.exe",
    ] {
        let (code, stdout, stderr) =
            go(&["print", "--platform", "windows", "--exe", exe, "--out", &o]);
        assert_eq!(code, 2, "{exe:?}");
        assert!(stdout.is_empty() && !stderr.contains('\u{1b}'), "{stderr}");
        assert!(
            !stderr.contains("PATH"),
            "적은 값을 되풀이하지 않는다: {stderr}"
        );
    }
    let (code, _, _) = go(&[
        "print",
        "--platform",
        "macos",
        "--bundle-id",
        "bad id",
        "--out",
        &o,
    ]);
    assert_eq!(code, 2);
    let (code, _, _) = go(&["plist", "--version", "1<2"]);
    assert_eq!(code, 2);
    assert_eq!(
        std::fs::read_dir(&out).expect("목록").count(),
        0,
        "아무것도 쓰지 않았다"
    );
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn macos_print_writes_the_plist_and_the_quick_action_bundle_and_plist_goes_to_stdout() {
    let out = base("mac");
    let o = out.to_string_lossy().into_owned();
    let (code, _, err) = go(&[
        "print",
        "--platform",
        "macos",
        "--out",
        &o,
        "--extra-ext",
        "tvx",
        "--ignore-ext",
        "jpeg",
    ]);
    assert_eq!((code, err.as_str()), (0, ""));
    let plist = std::fs::read_to_string(out.join("Info.plist")).expect("읽기");
    assert!(
        plist.contains("<string>tvx</string>")
            && !plist.contains("<string>jpeg</string>")
            && plist.contains("<string>png</string>")
    );
    assert!(
        out.join("tailview-convert.workflow/Contents/document.wflow")
            .exists()
    );
    assert!(
        out.join("tailview-convert.workflow/Contents/Info.plist")
            .exists()
    );
    let (code, stdout, _) = go(&[
        "plist",
        "--bundle-id",
        "kr.tailview.app",
        "--version",
        "0.1.0",
    ]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("<?xml") && stdout.contains("<string>kr.tailview.app</string>"));
    let _ = std::fs::remove_dir_all(&out);
}

fn reg_text(path: &Path) -> String {
    let bytes = std::fs::read(path).expect("읽기");
    let units: Vec<u16> = bytes
        .get(2..)
        .unwrap_or_default()
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)]))
        .collect();
    String::from_utf16(&units).expect("UTF-16")
}

#[test]
fn unusable_extensions_are_reported_executables_stay_out_and_removal_covers_what_was_installed() {
    let out = base("ext");
    let exe = r"C:\Apps\tailview.exe";
    let (code, _, err) = go(&[
        "print",
        "--platform",
        "windows",
        "--exe",
        exe,
        "--out",
        out.to_str().expect("경로"),
        "--extra-ext",
        "exe,tvx,a-b,lnk",
        "--ignore-ext",
        "png",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("exe") && err.contains("a-b") && err.contains("lnk"),
        "{err}"
    );
    let install = reg_text(&out.join("tailview-install.reg"));
    let uninstall = reg_text(&out.join("tailview-uninstall.reg"));
    assert!(
        install.contains("\\.tvx\\OpenWithProgids")
            && !install.contains("Classes\\.exe\\")
            && !install.contains(".lnk")
    );
    assert!(
        !install.contains("Classes\\.png\\"),
        "무시한 확장자는 설치하지 않는다"
    );
    // 제거는 무시 목록과 상관없이 기본 표 전체와 추가한 확장자를 지운다.
    assert!(
        uninstall.contains("Classes\\.png\\OpenWithProgids")
            && uninstall.contains("Classes\\.tvx\\OpenWithProgids")
    );
    assert!(!uninstall.contains("Classes\\.exe\\"));
    // 깨끗한 입력은 경고가 없다.
    let again = base("ext2");
    let (code, _, err) = go(&[
        "print",
        "--platform",
        "macos",
        "--out",
        again.to_str().expect("경로"),
    ]);
    assert_eq!((code, err.as_str()), (0, ""));
    let _ = std::fs::remove_dir_all(out);
    let _ = std::fs::remove_dir_all(again);
}
