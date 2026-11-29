use super::*;
use crate::archive::testgen::{Z, zip};
use crate::archive::{ArchiveCollection, NameEncoding};
use crate::cancel::CancelToken;
use crate::error::ErrorKind;
use crate::testutil::TempDir;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

fn entry(name: &str, exe: &Path, args: &str) -> EditorEntry {
    EditorEntry {
        name: name.into(),
        exe: exe.to_path_buf(),
        args: args.into(),
    }
}

#[cfg(unix)]
fn make_exe(d: &TempDir, name: &str, mode: u32) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let p = d.write(name, b"#!/bin/sh\n");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
    p
}

fn os(v: &[&str]) -> Vec<OsString> {
    v.iter().map(OsString::from).collect()
}

// ---- 인자 ----

#[test]
fn the_file_becomes_exactly_one_argument_whatever_it_contains() {
    let e = entry("x", Path::new("/bin/ed"), "{file}");
    for name in [
        "/p/a b.png",
        "/p/a; rm -rf ~ #.png",
        "/p/$(touch pwned).png",
        "/p/`id`.png",
        "/p/a\"b'c.png",
        "/p/a && b | c > d.png",
        "/p/한글 😀.png",
    ] {
        let args = build_args(&e, Some(Path::new(name)));
        assert_eq!(args, vec![OsString::from(name)], "{name}");
    }
}

#[test]
fn a_path_starting_with_a_dash_gets_a_dot_slash_prefix() {
    let e = entry("x", Path::new("/bin/ed"), "{file}");
    assert_eq!(
        build_args(&e, Some(Path::new("-rf.png"))),
        os(&["./-rf.png"])
    );
    assert_eq!(build_args(&e, Some(Path::new("--help"))), os(&["./--help"]));
    let e = entry("x", Path::new("/bin/ed"), "--open={file}");
    assert_eq!(
        build_args(&e, Some(Path::new("/p/a.png"))),
        os(&["--open=/p/a.png"])
    );
}

#[test]
fn templates_split_on_whitespace_and_drop_the_file_tokens_when_there_is_no_file() {
    let e = entry(
        "x",
        Path::new("/bin/ed"),
        "--new-window  --file {file} --quiet",
    );
    assert_eq!(
        build_args(&e, Some(Path::new("/p/a.png"))),
        os(&["--new-window", "--file", "/p/a.png", "--quiet"])
    );
    // 이미지 없이 실행: 파일 자리 토큰만 빠진다("--file"은 남는다: 템플릿이 정한 인자).
    assert_eq!(
        build_args(&e, None),
        os(&["--new-window", "--file", "--quiet"])
    );
    let none = entry("x", Path::new("/bin/ed"), "");
    assert!(build_args(&none, Some(Path::new("/p/a.png"))).is_empty());
}

// ---- 등록 검증 ----

#[cfg(unix)]
#[test]
fn a_registered_editor_must_exist_be_an_executable_regular_file() {
    let d = TempDir::new();
    let good = make_exe(&d, "ed", 0o755);
    assert_eq!(validate_editor(&entry("에디터", &good, "{file}")), Ok(()));
    let plain = make_exe(&d, "plain", 0o644);
    let kind = |e: EditorEntry| validate_editor(&e).unwrap_err().kind;
    assert_eq!(
        kind(entry("x", &plain, "{file}")),
        ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(entry("x", &d.path().join("none"), "{file}")),
        ErrorKind::NotFound
    );
    assert_eq!(
        kind(entry("x", d.path(), "{file}")),
        ErrorKind::NotRegularFile
    );
    assert_eq!(
        kind(entry("x", Path::new("relative/ed"), "{file}")),
        ErrorKind::BadPath
    );
    assert_eq!(
        kind(entry("x", Path::new("ed"), "{file}")),
        ErrorKind::BadPath
    );
    let link = d.path().join("link");
    std::os::unix::fs::symlink(&good, &link).unwrap();
    assert_eq!(
        validate_editor(&entry("x", &link, "{file}")),
        Ok(()),
        "링크가 가리키는 실행 파일은 쓴다"
    );
}

#[test]
fn script_and_shortcut_extensions_are_refused_on_every_os_in_any_case() {
    for ext in [
        "bat", "cmd", "lnk", "BAT", "Cmd", "LnK", "com", "vbs", "ps1", "scr", "pif", "msi", "js",
    ] {
        let e = entry("x", Path::new(&format!("/tools/ed.{ext}")), "{file}");
        assert_eq!(
            validate_editor(&e).unwrap_err().kind,
            ErrorKind::BadPath,
            "{ext}"
        );
    }
    let e = entry("x", Path::new("C:\\tools\\ed.bat"), "{file}");
    assert_eq!(validate_editor(&e).unwrap_err().kind, ErrorKind::BadPath);
}

#[test]
fn names_and_templates_are_checked() {
    let p = Path::new("/bin/sh");
    let kind = |e: EditorEntry| validate_editor(&e).unwrap_err().kind;
    assert_eq!(kind(entry("", p, "{file}")), ErrorKind::BadName);
    assert_eq!(kind(entry("a\nb", p, "{file}")), ErrorKind::BadName);
    assert_eq!(
        kind(entry(&"x".repeat(65), p, "{file}")),
        ErrorKind::BadName
    );
    assert_eq!(kind(entry("x", p, "a\0b")), ErrorKind::BadName);
    assert_eq!(kind(entry("x", p, "a\nb")), ErrorKind::BadName);
    assert_eq!(
        kind(entry("x", p, &"a ".repeat(MAX_ARG_TOKENS + 1))),
        ErrorKind::BadName
    );
    assert_eq!(
        kind(entry("x", p, &"a".repeat(MAX_ARG_BYTES + 1))),
        ErrorKind::BadName
    );
}

// ---- 임시 영역 ----

#[test]
fn the_temp_area_uses_a_private_folder_and_random_allowed_file_names() {
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    let a = area.write("png", b"one").unwrap();
    let b = area.write("JPG", b"two").unwrap();
    assert_ne!(a, b);
    for (p, ext) in [(&a, "png"), (&b, "jpg")] {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let (stem, e) = name.rsplit_once('.').unwrap();
        assert_eq!(e, ext);
        let hex = stem.strip_prefix("tailview-").expect(&name);
        assert!(
            hex.len() >= 16 && hex.bytes().all(|c| c.is_ascii_hexdigit()),
            "{name}"
        );
        assert!(p.starts_with(root.path()));
    }
    assert_eq!(std::fs::read(&a).unwrap(), b"one");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = a.parent().unwrap();
        assert_eq!(
            std::fs::metadata(dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(&a).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}

#[test]
fn only_image_extensions_are_allowed_and_odd_ones_are_refused() {
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    for bad in [
        "exe", "bat", "", "png/../x", "p g", "png.exe", "../png", ".",
    ] {
        assert_eq!(
            area.write(bad, b"x").unwrap_err().kind,
            ErrorKind::UnsupportedFormat,
            "{bad:?}"
        );
    }
    assert!(
        std::fs::read_dir(root.path()).unwrap().next().is_none(),
        "아무것도 만들지 않았다"
    );
    for ok in ["jpg", "jpeg", "png", "bmp", "webp", "gif"] {
        assert!(area.write(ok, b"x").is_ok(), "{ok}");
    }
}

#[test]
fn cleanup_and_drop_remove_every_file_and_the_folder() {
    let root = TempDir::new();
    let (dir, mut file);
    {
        let mut area = TempArea::new(root.path().to_path_buf());
        file = area.write("png", b"x").unwrap();
        dir = file.parent().unwrap().to_path_buf();
        assert!(dir.exists());
        area.cleanup();
        assert!(!file.exists() && !dir.exists());
        // 정리한 뒤에도 쓸 수 있고(새 폴더), 버리면 또 지운다.
        file = area.write("png", b"y").unwrap();
        assert!(file.exists());
    }
    assert!(!file.exists());
    assert!(std::fs::read_dir(root.path()).unwrap().next().is_none());
}

#[test]
fn cleanup_leaves_foreign_files_in_the_folder_alone() {
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    let f = area.write("png", b"x").unwrap();
    let dir = f.parent().unwrap().to_path_buf();
    std::fs::write(dir.join("foreign.txt"), b"not ours").unwrap();
    area.cleanup();
    assert!(!f.exists());
    assert!(
        dir.join("foreign.txt").exists(),
        "우리가 만들지 않은 파일은 지우지 않는다"
    );
}

#[test]
fn an_oversized_temp_file_is_refused() {
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    let r = area.write_limited("png", &[0u8; 100], 50);
    assert_eq!(r.unwrap_err().kind, ErrorKind::FileTooLarge);
}

// ---- 실행 준비 ----

#[test]
fn a_plain_file_is_passed_by_its_own_path_with_no_temp_copy() {
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    let e = entry("x", Path::new("/bin/ed"), "{file}");
    let target = EditTarget::File(PathBuf::from("/p/a.png"));
    let p = prepare_launch(&e, Some(&target), &mut area).unwrap();
    assert_eq!(
        (p.exe.as_path(), p.args),
        (Path::new("/bin/ed"), os(&["/p/a.png"]))
    );
    assert!(std::fs::read_dir(root.path()).unwrap().next().is_none());
}

#[test]
fn an_archive_entry_is_extracted_to_the_temp_area_and_removed_at_cleanup() {
    let d = TempDir::new();
    let zip_path = d.write(
        "book.cbz",
        &zip(&[Z::new("sub/dir/page.png", &crate::testutil::png(4, 4))]),
    );
    let coll =
        ArchiveCollection::open(&zip_path, NameEncoding::Auto, &CancelToken::default()).unwrap();
    let entry0 = coll.into_entries().remove(0);
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    let e = entry("x", Path::new("/bin/ed"), "{file}");
    let t = EditTarget::Entry {
        id: entry0.id,
        name: entry0.display_name,
    };
    let p = prepare_launch(&e, Some(&t), &mut area).unwrap();
    let arg = PathBuf::from(p.args.first().unwrap());
    assert!(arg.starts_with(root.path()));
    assert_eq!(arg.extension().unwrap(), "png");
    assert!(
        !arg.to_string_lossy().contains("page"),
        "압축 안 이름은 경로에 쓰지 않는다"
    );
    assert_eq!(std::fs::read(&arg).unwrap(), crate::testutil::png(4, 4));
    area.cleanup();
    assert!(!arg.exists());
}

#[test]
fn an_archive_entry_with_a_disallowed_extension_or_a_memory_source_is_refused() {
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    let e = entry("x", Path::new("/bin/ed"), "{file}");
    let id = crate::source::SourceId::ArchiveEntry {
        archive: "/nope.zip".into(),
        index: 0,
        raw_name: b"evil.exe".to_vec(),
        inner: None,
    };
    let t = EditTarget::Entry {
        id,
        name: "evil.exe".into(),
    };
    assert_eq!(
        prepare_launch(&e, Some(&t), &mut area).unwrap_err().kind,
        ErrorKind::UnsupportedFormat
    );
    let mem = crate::source::SourceId::Memory {
        id: 1,
        label: "x".into(),
    };
    let t = EditTarget::Entry {
        id: mem,
        name: "a.png".into(),
    };
    assert!(prepare_launch(&e, Some(&t), &mut area).is_err());
    assert!(std::fs::read_dir(root.path()).unwrap().next().is_none());
}

#[test]
fn an_editor_can_be_launched_with_no_image_at_all() {
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    let e = entry("x", Path::new("/bin/ed"), "{file}");
    let p = prepare_launch(&e, None, &mut area).unwrap();
    assert!(p.args.is_empty());
}

#[cfg(target_os = "macos")]
#[test]
fn a_macos_app_bundle_is_launched_through_open_dash_a() {
    let d = TempDir::new();
    let app = d.path().join("Editor.app");
    std::fs::create_dir(&app).unwrap();
    let e = entry("x", &app, "{file}");
    assert_eq!(validate_editor(&e), Ok(()));
    let root = TempDir::new();
    let mut area = TempArea::new(root.path().to_path_buf());
    let t = EditTarget::File(PathBuf::from("-odd.png"));
    let p = prepare_launch(&e, Some(&t), &mut area).unwrap();
    assert_eq!(p.exe, Path::new("/usr/bin/open"));
    assert_eq!(
        p.args,
        vec![
            OsString::from("-a"),
            app.into_os_string(),
            OsString::from("./-odd.png")
        ]
    );
    // 폴더이지만 .app이 아니면 거부.
    let plain = d.path().join("Folder");
    std::fs::create_dir(&plain).unwrap();
    assert!(validate_editor(&entry("x", &plain, "{file}")).is_err());
}

#[cfg(unix)]
#[test]
fn shells_and_interpreters_cannot_be_editors_so_a_settings_line_cannot_run_commands() {
    let d = TempDir::new();
    for name in [
        "sh",
        "bash",
        "python3",
        "python3.11",
        "perl",
        "node",
        "osascript",
        "pwsh.exe",
        "ENV",
    ] {
        let p = make_exe(&d, name, 0o755);
        let e = validate_editor(&entry("x", &p, "-c {file}")).unwrap_err();
        assert_eq!(e.kind, ErrorKind::BadPath, "{name}");
    }
    // 평범한 편집기 이름은 된다.
    let ok = make_exe(&d, "gimp", 0o755);
    validate_editor(&entry("x", &ok, "{file}")).unwrap();
}

#[cfg(unix)]
#[test]
fn a_trailing_dot_or_space_or_a_colon_cannot_hide_a_banned_extension() {
    let d = TempDir::new();
    for name in ["run.bat.", "run.cmd ", "run.lnk. .", "run.bat:stream"] {
        let p = make_exe(&d, name, 0o755);
        assert!(
            validate_editor(&entry("x", &p, "{file}")).is_err(),
            "{name}"
        );
    }
}

/// 실행 직전 재검증(보안·평가 MED 2): 등록 뒤 실행 파일이 사라지거나 실행 비트를 잃거나 금지 확장자로 바뀐 항목은 실행되지 않고
/// 임시 영역에 아무것도 풀리지 않는다.
#[cfg(unix)]
#[test]
fn prepare_launch_revalidates_the_editor_and_extracts_nothing_when_it_fails() {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new();
    let root = TempDir::new();
    let exe = make_exe(&d, "ed1", 0o755);
    let e = entry("x", &exe, "{file}");
    let z = d.write(
        "a.zip",
        &zip(&[Z::new("p.png", &crate::testutil::png(4, 4))]),
    );
    let col = ArchiveCollection::open(&z, NameEncoding::Auto, &CancelToken::default()).unwrap();
    let item = col.into_entries().remove(0);
    let target = EditTarget::Entry {
        id: item.id,
        name: item.display_name,
    };
    let mut area = TempArea::new(root.path().to_path_buf());
    // 1) 실행 비트 제거.
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(prepare_launch(&e, Some(&target), &mut area).is_err());
    // 2) 실행 파일 삭제.
    std::fs::remove_file(&exe).unwrap();
    assert!(prepare_launch(&e, Some(&target), &mut area).is_err());
    // 3) 금지 확장자로 바뀐 항목.
    let bat = make_exe(&d, "x.cmd", 0o755);
    assert!(prepare_launch(&entry("x", &bat, "{file}"), Some(&target), &mut area).is_err());
    assert!(
        std::fs::read_dir(root.path()).unwrap().next().is_none(),
        "재검증이 실패하면 임시 영역에 아무것도 만들지 않는다"
    );
}
