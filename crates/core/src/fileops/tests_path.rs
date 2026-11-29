use super::path::*;
use crate::testutil::TempDir;
use std::path::Path;

fn long_dir() -> String {
    format!("C:\\{}", "folder\\".repeat(40)) // 약 280자
}

#[test]
fn short_and_non_drive_paths_are_left_alone() {
    for p in [
        "C:\\pics\\a.png",
        "relative\\a.png",
        "C:a.png",
        "\\\\?\\C:\\already\\verbatim.png",
        "\\\\.\\COM1",
        "/unix/path/a.png",
        "",
    ] {
        assert_eq!(extended_path_text(p), None, "{p}");
    }
}

#[test]
fn long_drive_paths_get_the_verbatim_prefix_with_backslashes_and_no_dot_segments() {
    let p = format!("{}a.png", long_dir());
    let got = extended_path_text(&p).expect("긴 경로는 접두를 붙인다");
    assert_eq!(got, format!("\\\\?\\{p}"));
    // 슬래시·`.`·`..`·겹친 구분자는 접두 경로가 해석해 주지 않으므로 미리 정리한다.
    let messy = format!("C:/{}x/.././y//a.png", "folder/".repeat(40));
    let got = extended_path_text(&messy).expect("접두");
    assert!(got.starts_with("\\\\?\\C:\\folder\\"));
    assert!(
        !got.contains(['/'])
            && !got.contains("\\.\\")
            && !got.contains("..")
            && !got.contains("\\\\x")
    );
    assert!(got.ends_with("\\y\\a.png"), "{got}");
}

#[test]
fn a_path_that_climbs_above_the_root_is_not_converted() {
    let p = format!("C:\\..\\..\\{}a.png", "folder\\".repeat(40));
    assert_eq!(extended_path_text(&p), None);
}

#[test]
fn long_unc_paths_use_the_unc_form() {
    let p = format!("\\\\server\\share\\{}a.png", "folder\\".repeat(40));
    let got = extended_path_text(&p).expect("UNC 접두");
    assert!(
        got.starts_with("\\\\?\\UNC\\server\\share\\folder\\"),
        "{got}"
    );
}

#[test]
fn the_threshold_is_about_max_path() {
    let at = |n: usize| format!("C:\\{}", "a".repeat(n.saturating_sub(3)));
    assert_eq!(extended_path_text(&at(200)), None);
    assert!(extended_path_text(&at(270)).is_some());
}

#[test]
fn long_path_is_the_identity_off_windows_and_never_panics() {
    let p = Path::new("/tmp/a.png");
    let got = long_path(p);
    if cfg!(windows) {
        let _ = got;
    } else {
        assert_eq!(got.as_ref(), p);
    }
    let _ = long_path(Path::new(""));
}

#[test]
fn same_file_follows_links_and_compares_identity_not_names() {
    let d = TempDir::new();
    let a = d.write("a.png", b"x");
    let b = d.write("b.png", b"x");
    assert!(same_file(&a, &a));
    assert!(!same_file(&a, &b));
    assert!(!same_file(&a, &d.path().join("missing.png")));
    assert!(same_file(&a, &d.path().join(".").join("a.png")));
    #[cfg(unix)]
    {
        let link = d.path().join("link.png");
        std::os::unix::fs::symlink(&a, &link).unwrap();
        assert!(same_file(&a, &link));
    }
}

#[test]
fn usable_dir_needs_an_existing_writable_directory() {
    let d = TempDir::new();
    assert!(usable_dir(d.path()));
    assert!(!usable_dir(&d.path().join("missing")));
    let f = d.write("f", b"x");
    assert!(!usable_dir(&f));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ro = d.path().join("ro");
        std::fs::create_dir(&ro).unwrap();
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
        let usable = usable_dir(&ro);
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!usable);
    }
}
