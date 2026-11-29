use super::*;
use crate::collection::Entry;
use crate::source::{FileStamp, SourceId};
use crate::testutil::TempDir;
use std::path::PathBuf;

fn entry(p: &str) -> Entry {
    Entry::file(
        PathBuf::from(p),
        FileStamp {
            len: 1,
            mtime: None,
        },
    )
}

fn names(v: &[Entry]) -> Vec<&str> {
    v.iter().map(|e| e.display_name.as_str()).collect()
}

fn on() -> GroupConfig {
    GroupConfig::default().enabled(true)
}

#[test]
fn a_raw_and_a_jpeg_with_the_same_name_show_only_the_jpeg_ignoring_case() {
    let list = vec![
        entry("/p/IMG_1.CR2"),
        entry("/p/IMG_1.JPG"),
        entry("/p/img_2.jpg"),
        entry("/p/IMG_2.nef"),
        entry("/p/solo.cr2"),
    ];
    let got = representatives(list, &on(), None);
    assert_eq!(names(&got), ["IMG_1.JPG", "img_2.jpg", "solo.cr2"]);
}

#[test]
fn it_is_off_by_default_and_changes_nothing_when_off() {
    assert!(!GroupConfig::default().enabled);
    let list = vec![entry("/p/a.cr2"), entry("/p/a.jpg")];
    assert_eq!(
        representatives(list.clone(), &GroupConfig::default(), None),
        list
    );
}

#[test]
fn the_priority_list_decides_and_unlisted_extensions_rank_last() {
    let cfg = GroupConfig::default()
        .enabled(true)
        .with_priority(parse_priority("png, jpg"));
    let list = vec![entry("/p/a.jpg"), entry("/p/a.png"), entry("/p/a.webp")];
    assert_eq!(names(&representatives(list, &cfg, None)), ["a.png"]);
    let list = vec![entry("/p/a.webp"), entry("/p/a.gif")];
    // 둘 다 목록에 없으면 확장자 순으로 정해져 결과가 항상 같다.
    assert_eq!(names(&representatives(list.clone(), &cfg, None)), ["a.gif"]);
    let mut rev = list;
    rev.reverse();
    assert_eq!(names(&representatives(rev, &cfg, None)), ["a.gif"]);
}

#[test]
fn different_folders_and_non_file_sources_are_never_grouped() {
    let arch = |i: u32| Entry {
        id: SourceId::ArchiveEntry {
            archive: "/p/x.zip".into(),
            index: i,
            raw_name: b"a.jpg".to_vec(),
            inner: None,
        },
        display_name: "a.jpg".into(),
        stamp: FileStamp {
            len: 1,
            mtime: None,
        },
    };
    let list = vec![entry("/p/a.cr2"), entry("/q/a.jpg"), arch(0), arch(1)];
    assert_eq!(representatives(list.clone(), &on(), None), list);
}

#[test]
fn the_open_file_stays_visible_even_if_it_would_be_hidden() {
    let keep = SourceId::File {
        path: "/p/a.cr2".into(),
    };
    let list = vec![
        entry("/p/a.cr2"),
        entry("/p/a.jpg"),
        entry("/p/b.cr2"),
        entry("/p/b.jpg"),
    ];
    let got = representatives(list, &on(), Some(&keep));
    assert_eq!(names(&got), ["a.cr2", "b.jpg"]);
}

#[test]
fn fifty_thousand_entries_are_grouped_in_one_pass() {
    let mut list = Vec::new();
    for i in 0..25_000 {
        list.push(entry(&format!("/p/{i}.cr2")));
        list.push(entry(&format!("/p/{i}.jpg")));
    }
    let got = representatives(list, &on(), None);
    assert_eq!(got.len(), 25_000);
    assert!(got.iter().all(|e| e.display_name.ends_with(".jpg")));
}

#[test]
fn priorities_are_parsed_defensively() {
    assert_eq!(
        parse_priority("JPG, .jpeg ;png  png"),
        ["jpg", "jpeg", "png"]
    );
    assert_eq!(parse_priority(""), Vec::<String>::new());
    assert_eq!(parse_priority("a/b, ../x, , png tif"), ["png", "tif"]);
    // 이미지·RAW가 아닌 확장자는 묶음 구성원(= 삭제·이동 대상)이 될 수 없다(보안 M4).
    assert_eq!(parse_priority("docx exe jpg sh cr2"), ["jpg", "cr2"]);
    assert!(
        !GroupConfig::default()
            .with_priority(vec!["docx".into()])
            .is_member_ext("docx")
    );
    let long = (0..200)
        .map(|i| if i % 2 == 0 { "jpg" } else { "png" }.to_owned() + &"x".repeat(0))
        .collect::<Vec<_>>()
        .join(",");
    assert!(parse_priority(&long).len() <= MAX_PRIORITY);
    assert_eq!(parse_priority(&"x".repeat(100)), Vec::<String>::new());
    assert_eq!(GroupConfig::default().priority[0], "jpg");
    assert!(GroupConfig::default().priority.iter().any(|e| e == "cr2"));
}

#[test]
fn members_on_disk_finds_hidden_siblings_with_the_same_stem_only() {
    let d = TempDir::new();
    let jpg = d.write("IMG_1.jpg", b"j");
    d.write("img_1.CR2", b"r");
    d.write("IMG_1.xmp", b"x");
    d.write("IMG_10.jpg", b"o");
    d.write("IMG_1 (2).jpg", b"o");
    std::fs::create_dir(d.path().join("IMG_1.png")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&jpg, d.path().join("IMG_1.webp")).unwrap();
    let got = members_on_disk(&jpg, &on());
    assert_eq!(got[0], jpg, "자기 자신이 먼저");
    let mut rest: Vec<String> = got
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    rest.sort();
    assert_eq!(rest, ["IMG_1.jpg", "img_1.CR2"]);
}

#[test]
fn members_on_disk_without_grouping_or_for_a_missing_file_is_just_the_file() {
    let d = TempDir::new();
    let a = d.write("a.jpg", b"1");
    d.write("a.cr2", b"2");
    assert_eq!(
        members_on_disk(&a, &GroupConfig::default()),
        vec![a.clone()]
    );
    let gone = d.path().join("gone.jpg");
    assert_eq!(members_on_disk(&gone, &on()), vec![gone]);
}
