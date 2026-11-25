use super::*;
use crate::collection::SortKey;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

fn e(name: &str, len: u64, secs: u64) -> Entry {
    Entry::file(
        PathBuf::from("/d").join(name),
        FileStamp {
            len,
            mtime: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
        },
    )
}

fn id(name: &str) -> SourceId {
    SourceId::File {
        path: PathBuf::from("/d").join(name),
    }
}

fn names(l: &FileList) -> Vec<&str> {
    l.entries()
        .iter()
        .map(|e| e.display_name.as_str())
        .collect()
}

fn cur(l: &FileList) -> Option<&str> {
    l.current().map(|e| e.display_name.as_str())
}

/// img1.png … imgN.png를 섞어 넣고 `keep`을 현재로 하는 목록.
fn numbered(n: usize, keep: &str) -> FileList {
    let mut entries: Vec<_> = (1..=n)
        .rev()
        .map(|i| e(&format!("img{i}.png"), 1, 1))
        .collect();
    entries.rotate_left(n / 3);
    let mut l = FileList::new(Sort::default());
    l.replace(entries, Some(e(keep, 1, 1)));
    l
}

#[test]
fn an_empty_list_has_no_current_and_every_operation_is_a_no_op() {
    let mut l = FileList::new(Sort::default());
    assert!(l.is_empty() && l.current().is_none() && l.position().is_none());
    assert!(!l.step(1) && !l.step(-1) && !l.first() && !l.last());
    assert!(l.remove_current().is_none());
    assert!(!l.select(&id("a.png")));
    assert!(l.entry_at_offset(0).is_none() && l.entry_at_offset(1).is_none());
    l.set_sort(Sort {
        key: SortKey::Size,
        descending: true,
    });
    l.merge(vec![]);
    l.update_stamp(
        &id("a.png"),
        FileStamp {
            len: 1,
            mtime: None,
        },
    );
    assert!(l.is_empty());
}

#[test]
fn replace_sorts_naturally_and_selects_the_kept_entry() {
    let l = numbered(12, "img2.png");
    assert_eq!(
        names(&l)[..4],
        ["img1.png", "img2.png", "img3.png", "img4.png"]
    );
    assert_eq!(names(&l).last(), Some(&"img12.png"));
    assert_eq!(cur(&l), Some("img2.png"));
    assert_eq!(l.position(), Some((2, 12)));
}

#[test]
fn a_kept_entry_that_is_missing_from_the_scan_is_added() {
    let mut l = FileList::new(Sort::default());
    l.replace(
        vec![e("b.png", 1, 1), e("c.png", 1, 1)],
        Some(e("a.txt.png", 9, 9)),
    );
    assert_eq!(names(&l), ["a.txt.png", "b.png", "c.png"]);
    assert_eq!(cur(&l), Some("a.txt.png"));
    // 스캔에 있으면 스캔 쪽 항목(지문)을 쓴다.
    l.replace(vec![e("b.png", 5, 5)], Some(e("b.png", 1, 1)));
    assert_eq!(l.current().map(|c| c.stamp.len), Some(5));
    assert_eq!(l.len(), 1);
    // 현재 없이 바꾸면 선택은 없다.
    l.replace(vec![e("x.png", 1, 1)], None);
    assert!(l.current().is_none() && l.len() == 1);
}

#[test]
fn next_and_prev_stop_at_the_ends_and_never_wrap() {
    let mut l = numbered(3, "img2.png");
    assert!(l.step(1) && cur(&l) == Some("img3.png"));
    assert!(!l.step(1), "끝에서 멈춤");
    assert_eq!(cur(&l), Some("img3.png"));
    assert!(l.step(-1) && l.step(-1) && cur(&l) == Some("img1.png"));
    assert!(!l.step(-1), "처음에서 멈춤");
    assert_eq!(cur(&l), Some("img1.png"));
}

#[test]
fn ten_at_a_time_clamps_to_the_last_and_first() {
    let mut l = numbered(25, "img1.png");
    assert!(l.step(10) && l.position() == Some((11, 25)));
    assert!(l.step(10) && l.position() == Some((21, 25)));
    assert!(l.step(10), "남은 4장만 가도 움직임");
    assert_eq!(l.position(), Some((25, 25)));
    assert!(!l.step(10));
    assert!(l.step(-10) && l.position() == Some((15, 25)));
    assert!(
        l.step(isize::MIN) && l.position() == Some((1, 25)),
        "극단값도 안전"
    );
    assert!(l.step(isize::MAX) && l.position() == Some((25, 25)));
}

#[test]
fn first_and_last_jump_and_report_whether_they_moved() {
    let mut l = numbered(5, "img3.png");
    assert!(l.last() && cur(&l) == Some("img5.png") && !l.last());
    assert!(l.first() && cur(&l) == Some("img1.png") && !l.first());
}

#[test]
fn offsets_look_at_neighbours_without_moving() {
    let l = numbered(5, "img3.png");
    let at = |d| l.entry_at_offset(d).map(|e| e.display_name.as_str());
    assert_eq!(
        (at(0), at(1), at(-1), at(2)),
        (
            Some("img3.png"),
            Some("img4.png"),
            Some("img2.png"),
            Some("img5.png")
        )
    );
    assert_eq!(
        (at(3), at(-3), at(isize::MIN), at(isize::MAX)),
        (None, None, None, None)
    );
    assert_eq!(cur(&l), Some("img3.png"));
}

#[test]
fn changing_the_sort_keeps_the_current_file() {
    let mut l = FileList::new(Sort::default());
    l.replace(
        vec![e("a.png", 30, 3), e("b.png", 10, 2), e("c.png", 20, 1)],
        Some(e("b.png", 10, 2)),
    );
    l.set_sort(Sort {
        key: SortKey::Size,
        descending: false,
    });
    assert_eq!(
        (names(&l), cur(&l)),
        (vec!["b.png", "c.png", "a.png"], Some("b.png"))
    );
    l.set_sort(Sort {
        key: SortKey::Date,
        descending: true,
    });
    assert_eq!(
        (names(&l), cur(&l)),
        (vec!["a.png", "b.png", "c.png"], Some("b.png"))
    );
    l.set_sort(Sort {
        key: SortKey::Name,
        descending: true,
    });
    assert_eq!(
        (names(&l), cur(&l)),
        (vec!["c.png", "b.png", "a.png"], Some("b.png"))
    );
    assert_eq!(
        l.sort(),
        Sort {
            key: SortKey::Name,
            descending: true
        }
    );
    assert_eq!(l.position(), Some((2, 3)));
}

#[test]
fn merge_adds_without_duplicates_keeps_the_sort_and_the_current_file() {
    let mut l = FileList::new(Sort::default());
    l.replace(
        vec![e("a.png", 1, 1), e("c.png", 1, 1)],
        Some(e("c.png", 1, 1)),
    );
    l.merge(vec![
        e("b.png", 1, 1),
        e("c.png", 7, 7),
        e("b.png", 1, 1),
        e("img10.png", 1, 1),
        e("img9.png", 1, 1),
    ]);
    assert_eq!(
        names(&l),
        ["a.png", "b.png", "c.png", "img9.png", "img10.png"]
    );
    assert_eq!(cur(&l), Some("c.png"));
    assert_eq!(
        l.current().map(|c| c.stamp.len),
        Some(7),
        "같은 파일은 새 지문으로 갱신"
    );
    l.merge(vec![]);
    assert_eq!(l.len(), 5);
}

#[test]
fn removing_the_current_entry_moves_to_the_next_else_the_previous() {
    let mut l = numbered(4, "img2.png");
    assert_eq!(
        l.remove_current().map(|e| e.display_name.as_str()),
        Some("img3.png")
    );
    assert_eq!(
        (names(&l), cur(&l)),
        (vec!["img1.png", "img3.png", "img4.png"], Some("img3.png"))
    );
    assert!(l.last());
    assert_eq!(
        l.remove_current().map(|e| e.display_name.as_str()),
        Some("img3.png"),
        "끝이면 이전"
    );
    assert!(l.first());
    l.remove_current();
    assert_eq!(cur(&l), Some("img3.png"));
    assert!(l.remove_current().is_some() || l.is_empty());
    assert!(l.remove_current().is_none() && l.is_empty() && l.current().is_none());
}

#[test]
fn select_by_id_and_stamp_updates() {
    let mut l = numbered(3, "img1.png");
    assert!(l.select(&id("img3.png")) && cur(&l) == Some("img3.png"));
    assert!(!l.select(&id("nope.png")) && cur(&l) == Some("img3.png"));
    let s = FileStamp {
        len: 99,
        mtime: None,
    };
    l.update_stamp(&id("img2.png"), s.clone());
    assert_eq!(
        l.entries()
            .iter()
            .find(|e| e.id == id("img2.png"))
            .map(|e| e.stamp.clone()),
        Some(s)
    );
}

#[test]
fn thousands_of_entries_merge_and_sort_quickly_enough_to_be_deterministic() {
    let mut l = FileList::new(Sort::default());
    let many: Vec<_> = (0..5000)
        .rev()
        .map(|i| e(&format!("f{i}.png"), 1, 1))
        .collect();
    l.replace(many.clone(), None);
    l.merge(many);
    assert_eq!(l.len(), 5000);
    assert_eq!(names(&l).first(), Some(&"f0.png"));
    assert_eq!(names(&l).last(), Some(&"f4999.png"));
}

#[test]
fn first_selects_the_first_entry_when_nothing_was_selected_and_offsets_are_relative() {
    let mut l = FileList::new(Sort::default());
    l.replace(
        vec![e("b.png", 1, 1), e("a.png", 1, 1), e("c.png", 1, 1)],
        None,
    );
    assert!(l.current().is_none());
    assert!(l.first() && cur(&l) == Some("a.png"));
    assert!(l.select(&id("b.png")));
    assert_eq!(
        (
            l.offset_of(&id("a.png")),
            l.offset_of(&id("b.png")),
            l.offset_of(&id("c.png"))
        ),
        (Some(-1), Some(0), Some(1))
    );
    assert_eq!(l.offset_of(&id("zz.png")), None);
    assert_eq!(l.stamp_of(&id("c.png")).map(|s| s.len), Some(1));
    assert!(l.stamp_of(&id("zz.png")).is_none());
}

#[test]
fn replace_and_merge_never_hold_more_than_the_limit_and_say_so() {
    let many: Vec<_> = (0..8).map(|i| e(&format!("i{i}.png"), 1, 1)).collect();
    let mut l = FileList::with_limit(Sort::default(), 5);
    assert!(
        l.replace(many, Some(e("keep.png", 1, 1))),
        "잘렸다고 알린다"
    );
    assert_eq!(l.len(), 5);
    assert_eq!(cur(&l), Some("keep.png"), "열린 파일은 남는다");
    // 가득 찬 목록에 새 항목은 들어가지 않는다. 이미 있는 항목의 지문 갱신은 잘림이 아니다.
    assert!(l.merge(vec![e("new.png", 1, 1)]));
    assert_eq!(l.len(), 5);
    assert!(!l.merge(vec![e("keep.png", 9, 9)]));
    assert_eq!(l.stamp_of(&id("keep.png")).map(|s| s.len), Some(9));
    // 상한 안이면 잘리지 않는다.
    let mut l = FileList::with_limit(Sort::default(), 5);
    let three: Vec<_> = (0..3).map(|i| e(&format!("i{i}.png"), 1, 1)).collect();
    assert!(!l.replace(three, None) && !l.merge(vec![e("z.png", 1, 1)]));
    assert_eq!(l.len(), 4);
    assert_eq!(
        FileList::default().limit(),
        crate::collection::MAX_LIST_ENTRIES
    );
}
