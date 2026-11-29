use super::*;
use crate::testutil::TempDir;

#[test]
fn image_extensions_are_the_core_formats_case_insensitively() {
    for ok in [
        "a.jpg",
        "a.JPEG",
        "a.Png",
        "a.gif",
        "a.WEBP",
        "a.bmp",
        "/x/y.z/b.PNG",
    ] {
        assert!(is_image_path(Path::new(ok)), "{ok}");
    }
    for no in [
        "a.txt",
        "a",
        "png",
        ".png",
        "a.png.bak",
        "a.tiffx",
        "a.jpg ",
        "",
    ] {
        // ".png"는 확장자가 없는 숨김 파일 이름이다.
        assert!(!is_image_path(Path::new(no)), "{no}");
    }
    // 기본 꺼짐 기능(`avif`, `svg`+`svgz`)의 확장자는 그 기능이 켜졌을 때만 든다.
    let expected =
        42 + 2 * usize::from(cfg!(feature = "svg")) + usize::from(cfg!(feature = "avif"));
    assert_eq!(IMAGE_EXTENSIONS.len(), expected);
}

#[test]
fn m9a_extensions_are_image_paths_in_any_case_and_the_list_has_no_duplicates() {
    for ext in [
        "tif", "TIFF", "tga", "Pnm", "pbm", "PGM", "ppm", "pam", "qoi", "ICO", "hdr", "EXR", "dds",
        "pcx", "psd", "PSB", "jp2", "J2K", "j2c", "jpf", "jxl", "JXR", "wdp", "hdp",
    ] {
        assert!(is_image_path(Path::new(&format!("/x/a.{ext}"))), "{ext}");
    }
    let mut v = IMAGE_EXTENSIONS.to_vec();
    v.sort_unstable();
    v.dedup();
    assert_eq!(v.len(), IMAGE_EXTENSIONS.len());
    assert!(
        IMAGE_EXTENSIONS
            .iter()
            .all(|e| *e == e.to_ascii_lowercase())
    );
}

#[test]
fn m9c_extensions_are_image_paths_but_heic_heif_and_plain_zip_are_not() {
    for ext in [
        "cr2", "NEF", "nrw", "arw", "sr2", "orf", "rw2", "pef", "DNG", "cr3", "RAF", "crw",
    ] {
        assert!(is_image_path(Path::new(&format!("/x/a.{ext}"))), "{ext}");
    }
    // 기본 꺼짐 기능의 형식: 기능이 켜졌을 때만 이미지 경로다(기능 꺼진 빌드의 동작을 고정한다).
    for (ext, on) in [
        ("avif", cfg!(feature = "avif")),
        ("AVIF", cfg!(feature = "avif")),
        ("svg", cfg!(feature = "svg")),
        ("SVGZ", cfg!(feature = "svg")),
    ] {
        assert_eq!(
            is_image_path(Path::new(&format!("/x/a.{ext}"))),
            on,
            "{ext}"
        );
    }
    for ext in ["heic", "heif", "zip"] {
        assert!(!is_image_path(Path::new(&format!("/x/a.{ext}"))), "{ext}");
    }
}

#[test]
fn the_display_name_is_nfc_but_the_id_keeps_the_original_path() {
    let nfd = PathBuf::from("/d/\u{1112}\u{1161}\u{11AB}글.png");
    let e = Entry::file(
        nfd.clone(),
        FileStamp {
            len: 1,
            mtime: None,
        },
    );
    assert_eq!(e.display_name, "한글.png");
    assert_eq!(e.id, SourceId::File { path: nfd });
    let e = Entry::file(
        PathBuf::new(),
        FileStamp {
            len: 0,
            mtime: None,
        },
    );
    assert_eq!(e.display_name, "", "이름이 없는 경로도 패닉 없이");
    let m = Entry {
        id: SourceId::Memory {
            id: 1,
            label: "x".into(),
        },
        display_name: "x".into(),
        stamp: FileStamp {
            len: 0,
            mtime: None,
        },
    };
    assert_eq!(m.path(), None);
}

#[test]
fn dropped_paths_become_entries_only_for_existing_image_files() {
    let d = TempDir::new();
    let a = d.write("a.png", b"abc");
    let txt = d.write("b.txt", b"x");
    let dir = d.path().join("c.png");
    std::fs::create_dir(&dir).unwrap();
    let gone = d.path().join("gone.png");
    let entries = entries_from_paths(&[a.clone(), txt, dir, gone]);
    assert_eq!(entries.len(), 1);
    let e = entries.first().unwrap();
    assert_eq!((e.path(), e.stamp.len), (Some(a.as_path()), 3));
    assert!(entries_from_paths(&[]).is_empty());
}

#[test]
fn dropped_paths_are_deduplicated_and_capped_at_the_list_limit() {
    let d = TempDir::new();
    let paths: Vec<_> = (1..=5)
        .map(|i| d.write(&format!("{i}.png"), b"x"))
        .collect();
    let twice = [paths[0].clone(), paths[0].clone(), paths[1].clone()];
    assert_eq!(
        entries_from_paths_limited(&twice, 10).len(),
        2,
        "같은 경로는 한 번만"
    );
    let capped = entries_from_paths_limited(&paths, 3);
    assert_eq!(capped.len(), 3, "상한까지만");
    assert_eq!(
        capped.iter().filter_map(|e| e.path()).collect::<Vec<_>>(),
        paths
            .iter()
            .take(3)
            .map(PathBuf::as_path)
            .collect::<Vec<_>>(),
        "앞에서부터"
    );
    assert_eq!(MAX_LIST_ENTRIES, 200_000, "S4 항목 상한과 같다");
}

#[cfg(unix)]
#[test]
fn a_dropped_symlink_to_an_image_is_followed_because_the_user_chose_it() {
    let d = TempDir::new();
    let real = d.write("real.png", b"abcd");
    let link = d.path().join("link.png");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let e = entries_from_paths(std::slice::from_ref(&link));
    assert_eq!(e.first().map(|e| e.stamp.len), Some(4));
}
