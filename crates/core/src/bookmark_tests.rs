use super::*;
use crate::testutil::TempDir;
use std::path::{Path, PathBuf};

fn bm(path: &str, entry: Option<&str>, name: &str, added: u64) -> Bookmark {
    Bookmark {
        path: PathBuf::from(path),
        entry: entry.map(str::to_owned),
        name: name.to_owned(),
        added,
    }
}

#[test]
fn add_puts_the_newest_first_and_refuses_duplicates() {
    let mut b = Bookmarks::default();
    assert_eq!(b.add(bm("/a.png", None, "a", 1)), AddResult::Added);
    assert_eq!(b.add(bm("/b.png", None, "b", 2)), AddResult::Added);
    assert_eq!(
        b.add(bm("/a.png", None, "a again", 3)),
        AddResult::AlreadyThere
    );
    assert_eq!(
        b.items()
            .iter()
            .map(|x| x.name.as_str())
            .collect::<Vec<_>>(),
        ["b", "a"]
    );
    // 같은 압축 파일의 다른 항목은 다른 북마크다.
    assert_eq!(
        b.add(bm("/c.zip", Some("1.png"), "c1", 4)),
        AddResult::Added
    );
    assert_eq!(
        b.add(bm("/c.zip", Some("2.png"), "c2", 5)),
        AddResult::Added
    );
    assert!(b.contains(Path::new("/c.zip"), Some("2.png")));
    assert!(!b.contains(Path::new("/c.zip"), None));
}

#[test]
fn remove_by_index_and_by_target() {
    let mut b = Bookmarks::default();
    b.add(bm("/a.png", None, "a", 1));
    b.add(bm("/c.zip", Some("1.png"), "c", 2));
    assert!(b.remove_matching(Path::new("/c.zip"), Some("1.png")));
    assert!(!b.remove_matching(Path::new("/c.zip"), Some("1.png")));
    assert!(b.remove(5).is_none());
    assert_eq!(b.remove(0).map(|x| x.name), Some("a".into()));
    assert!(b.is_empty());
}

#[test]
fn the_list_is_capped_at_the_maximum() {
    let mut b = Bookmarks::default();
    for i in 0..MAX_BOOKMARKS {
        assert_eq!(
            b.add(bm(&format!("/{i}.png"), None, "x", 0)),
            AddResult::Added
        );
    }
    assert_eq!(b.add(bm("/one-more.png", None, "x", 0)), AddResult::Full);
    assert_eq!(b.len(), MAX_BOOKMARKS);
}

#[test]
fn text_round_trips_awkward_names_exactly() {
    let mut b = Bookmarks::default();
    b.add(bm(
        "/사진/a b\\c.png",
        None,
        "탭\t줄\n바꿈\r백슬래시\\끝",
        10,
    ));
    b.add(bm("/x.zip", Some("dir\\한글 😀.png"), "x.zip › 한글", 20));
    let text = b.to_text();
    assert!(text.lines().all(|l| !l.contains('\r')));
    let back = Bookmarks::parse(&text).unwrap();
    assert_eq!(back, b);
}

#[test]
fn bad_lines_are_skipped_but_good_ones_survive() {
    let text = "version = 1\n\
        b = 5\t/ok.png\t-\tok\n\
        b = notanumber\t/bad.png\t-\tx\n\
        b = 5\t\t-\tempty path\n\
        b = 5\t/x\t-\tbad escape \\q\n\
        b = 5\t/toofew\n\
        junk line\n\
        b = 7\t/ok2.png\t-\tok2\n\
        b = 5\t/ok.png\t-\tdup\n";
    let b = Bookmarks::parse(text).unwrap();
    assert_eq!(
        b.items()
            .iter()
            .map(|x| x.name.as_str())
            .collect::<Vec<_>>(),
        ["ok", "ok2"]
    );
}

#[test]
fn limits_apply_on_read_count_path_length_and_file_size() {
    let mut text = String::from("version = 1\n");
    for i in 0..(MAX_BOOKMARKS + 50) {
        text.push_str(&format!("b = 1\t/{i}.png\t-\tn\n"));
    }
    assert_eq!(Bookmarks::parse(&text).unwrap().len(), MAX_BOOKMARKS);
    let long = "x".repeat(MAX_PATH_BYTES + 1);
    let text = format!("version = 1\nb = 1\t/{long}\t-\tn\nb = 1\t/ok\t-\tn\n");
    assert_eq!(Bookmarks::parse(&text).unwrap().len(), 1);
    let huge = format!("version = 1\n{}", "# pad\n".repeat(MAX_FILE_BYTES / 6 + 10));
    assert_eq!(Bookmarks::parse(&huge), Err(LoadError::TooLarge));
    assert_eq!(
        Bookmarks::parse("b = 1\t/a\t-\tn\n"),
        Err(LoadError::Version)
    );
    assert_eq!(Bookmarks::parse("version = 99\n"), Err(LoadError::Version));
}

#[test]
fn the_written_text_never_exceeds_the_file_limit_and_drops_the_oldest() {
    let mut b = Bookmarks::default();
    for i in 0..MAX_BOOKMARKS {
        let path = format!("/{i}/{}", "p".repeat(3500));
        b.add(bm(&path, None, &"n".repeat(250), i as u64));
    }
    let text = b.to_text();
    assert!(text.len() <= MAX_FILE_BYTES, "{}", text.len());
    let back = Bookmarks::parse(&text).unwrap();
    assert!(back.len() < MAX_BOOKMARKS && !back.is_empty());
    assert_eq!(back.items().first(), b.items().first(), "새것이 남는다");
}

#[test]
fn a_renamed_file_keeps_its_bookmark() {
    let mut b = Bookmarks::default();
    b.add(bm("/d/a.png", None, "a.png", 1));
    b.add(bm(
        "/d/a.png",
        Some("x"),
        "entry of an archive named like it",
        2,
    ));
    assert!(b.rename_path(Path::new("/d/a.png"), Path::new("/d/b.png")));
    assert!(b.contains(Path::new("/d/b.png"), None));
    assert_eq!(
        b.items()
            .iter()
            .find(|x| x.entry.is_none())
            .map(|x| x.name.as_str()),
        Some("b.png")
    );
    assert!(
        b.contains(Path::new("/d/b.png"), Some("x")),
        "압축 파일 이름도 따라간다"
    );
    assert!(!b.rename_path(Path::new("/d/none.png"), Path::new("/d/z.png")));
}

#[test]
fn save_and_load_round_trip_through_a_file_atomically() {
    let d = TempDir::new();
    let mut b = Bookmarks::default();
    b.add(bm("/a.png", None, "a", 1));
    save(d.path(), &b).unwrap();
    save(d.path(), &b).unwrap();
    let names: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 1, "임시 파일이 남지 않는다: {names:?}");
    let (loaded, damaged) = load(d.path());
    assert_eq!(loaded, b);
    assert!(!damaged);
}

#[test]
fn a_missing_file_is_empty_and_a_damaged_one_is_moved_aside_and_reported() {
    let d = TempDir::new();
    assert_eq!(load(d.path()), (Bookmarks::default(), false));
    d.write(FILE_NAME, b"\xff\xfe not text at all");
    let (b, damaged) = load(d.path());
    assert!(b.is_empty() && damaged);
    assert!(
        d.path().join(format!("{FILE_NAME}.bak")).exists(),
        "원본은 .bak으로 보존"
    );
    assert!(!d.path().join(FILE_NAME).exists());
    // 큰 파일도 읽지 않고 같은 처리.
    d.write(FILE_NAME, &vec![b'#'; MAX_FILE_BYTES + 10]);
    let (b, damaged) = load(d.path());
    assert!(b.is_empty() && damaged);
}

#[cfg(unix)]
#[test]
fn non_utf8_paths_are_not_written() {
    use std::os::unix::ffi::OsStrExt;
    let mut b = Bookmarks::default();
    b.add(Bookmark {
        path: PathBuf::from(std::ffi::OsStr::from_bytes(b"/d/\xff.png")),
        entry: None,
        name: "bad".into(),
        added: 1,
    });
    b.add(bm("/ok.png", None, "ok", 2));
    let back = Bookmarks::parse(&b.to_text()).unwrap();
    assert_eq!(back.len(), 1);
}

#[test]
fn hostile_text_never_panics() {
    for t in [
        "",
        "\0\0\0",
        "version = 1\nb = \t\t\t\n",
        "version = 1\nb = 1\t\\",
        "version = 1\nb = 18446744073709551616\t/a\t-\tn",
    ] {
        let _ = Bookmarks::parse(t);
    }
}
