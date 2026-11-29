//! 폴더 다시 훑기(M6, 감시): 증분 병합 — 삽입 위치·삭제·바뀐 지문·현재 파일 처리·잘림.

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

fn names(l: &FileList) -> Vec<String> {
    l.entries().iter().map(|e| e.display_name.clone()).collect()
}

fn list(files: &[&str], current: &str) -> FileList {
    let mut l = FileList::new(Sort::default());
    l.replace(
        files.iter().map(|n| e(n, 1, 1)).collect(),
        Some(e(current, 1, 1)),
    );
    l
}

fn all(files: &[&str]) -> Vec<Entry> {
    files.iter().map(|n| e(n, 1, 1)).collect()
}

#[test]
fn nothing_changed_is_a_no_op_that_keeps_the_order_and_current() {
    let mut l = list(&["a.png", "b.png", "c.png"], "b.png");
    let r = l.apply_rescan(all(&["c.png", "a.png", "b.png"]), false);
    assert!(r.is_noop() && !r.current_removed);
    assert_eq!(names(&l), ["a.png", "b.png", "c.png"]);
    assert_eq!(l.current().map(|c| c.display_name.as_str()), Some("b.png"));
}

#[test]
fn new_files_are_inserted_at_their_sorted_place_and_the_current_file_stays() {
    let mut l = list(&["img1.png", "img3.png", "img10.png"], "img3.png");
    let r = l.apply_rescan(
        all(&[
            "img1.png",
            "img2.png",
            "img3.png",
            "img10.png",
            "img11.png",
            "img0.png",
        ]),
        false,
    );
    assert_eq!((r.added, r.removed), (3, 0));
    assert_eq!(
        names(&l),
        [
            "img0.png",
            "img1.png",
            "img2.png",
            "img3.png",
            "img10.png",
            "img11.png"
        ]
    );
    assert_eq!(
        l.current().map(|c| c.display_name.as_str()),
        Some("img3.png")
    );
    assert_eq!(
        l.current_index(),
        Some(3),
        "현재 위치는 이름을 따라 움직인다"
    );
}

#[test]
fn vanished_files_are_removed_and_the_current_file_stays_when_it_is_still_there() {
    let mut l = list(&["a.png", "b.png", "c.png", "d.png"], "c.png");
    let r = l.apply_rescan(all(&["c.png", "d.png"]), false);
    assert_eq!((r.added, r.removed, r.current_removed), (0, 2, false));
    assert_eq!(names(&l), ["c.png", "d.png"]);
    assert_eq!(l.current_index(), Some(0));
}

#[test]
fn a_removed_current_file_moves_to_the_next_neighbour_then_the_previous() {
    let mut l = list(&["a.png", "b.png", "c.png", "d.png"], "b.png");
    let r = l.apply_rescan(all(&["a.png", "c.png", "d.png"]), false);
    assert!(r.current_removed);
    assert_eq!(
        l.current().map(|c| c.display_name.as_str()),
        Some("c.png"),
        "다음 이웃"
    );
    // 맨 끝 파일이 지워지면 이전 이웃.
    let mut l = list(&["a.png", "b.png", "c.png"], "c.png");
    let r = l.apply_rescan(all(&["a.png", "b.png"]), false);
    assert!(r.current_removed);
    assert_eq!(l.current().map(|c| c.display_name.as_str()), Some("b.png"));
    // 다음 이웃도 같이 지워졌으면 살아남은 가장 가까운 다음 → 없으면 이전.
    let mut l = list(&["a.png", "b.png", "c.png", "d.png"], "b.png");
    l.apply_rescan(all(&["a.png", "d.png"]), false);
    assert_eq!(l.current().map(|c| c.display_name.as_str()), Some("d.png"));
}

#[test]
fn removing_everything_leaves_an_empty_list_without_a_current() {
    let mut l = list(&["a.png", "b.png"], "a.png");
    let r = l.apply_rescan(Vec::new(), false);
    assert!(r.current_removed && l.is_empty() && l.current().is_none());
    assert_eq!(r.removed, 2);
}

#[test]
fn a_changed_stamp_is_reported_and_updated_without_moving_anything() {
    let mut l = list(&["a.png", "b.png"], "a.png");
    let r = l.apply_rescan(vec![e("a.png", 1, 1), e("b.png", 99, 7)], false);
    assert_eq!((r.added, r.removed), (0, 0));
    assert_eq!(r.changed, vec![id("b.png")]);
    assert!(!r.is_noop());
    assert_eq!(l.stamp_of(&id("b.png")).map(|s| s.len), Some(99));
    assert_eq!(names(&l), ["a.png", "b.png"]);
}

#[test]
fn a_truncated_scan_never_removes_files_it_may_simply_not_have_reached() {
    let mut l = list(&["a.png", "b.png", "c.png"], "a.png");
    let r = l.apply_rescan(all(&["a.png", "z.png"]), true);
    assert_eq!((r.added, r.removed), (1, 0));
    assert_eq!(names(&l), ["a.png", "b.png", "c.png", "z.png"]);
    assert!(!r.current_removed);
}

#[test]
fn the_list_limit_caps_additions_and_reports_truncation() {
    let mut l = FileList::with_limit(Sort::default(), 3);
    l.replace(all(&["a.png", "b.png"]), Some(e("a.png", 1, 1)));
    let r = l.apply_rescan(all(&["a.png", "b.png", "c.png", "d.png", "e.png"]), false);
    assert_eq!(l.len(), 3);
    assert_eq!(r.added, 1);
    assert!(r.truncated);
}

#[test]
fn duplicate_ids_in_a_scan_count_once_and_other_sort_keys_keep_their_order() {
    let mut l = FileList::new(Sort {
        key: SortKey::Size,
        descending: true,
    });
    l.replace(
        vec![e("a.png", 10, 1), e("b.png", 30, 1)],
        Some(e("a.png", 10, 1)),
    );
    let r = l.apply_rescan(
        vec![
            e("a.png", 10, 1),
            e("b.png", 30, 1),
            e("c.png", 20, 1),
            e("c.png", 20, 1),
        ],
        false,
    );
    assert_eq!(r.added, 1);
    assert_eq!(
        names(&l),
        ["b.png", "c.png", "a.png"],
        "크기 내림차순 안의 자리"
    );
}

#[test]
fn rescanning_a_list_without_a_current_file_works() {
    let mut l = FileList::new(Sort::default());
    let r = l.apply_rescan(all(&["b.png", "a.png"]), false);
    assert_eq!(r.added, 2);
    assert_eq!(names(&l), ["a.png", "b.png"]);
    assert!(l.current().is_none() && !r.current_removed);
}

#[test]
fn thousands_of_changes_are_one_pass() {
    let mut l = FileList::new(Sort::default());
    let base: Vec<Entry> = (0..2000)
        .map(|i| e(&format!("p{i:05}.png"), 1, 1))
        .collect();
    l.replace(base.clone(), Some(base[1000].clone()));
    let mut next: Vec<Entry> = base.iter().step_by(2).cloned().collect(); // 절반 삭제
    next.extend((0..3000).map(|i| e(&format!("q{i:05}.png"), 1, 1))); // 3000개 추가
    let r = l.apply_rescan(next, false);
    assert_eq!((r.added, r.removed), (3000, 1000));
    assert_eq!(l.len(), 4000);
    assert_eq!(
        l.current().map(|c| c.display_name.as_str()),
        Some("p01000.png")
    );
    let sorted = names(&l);
    let mut check = sorted.clone();
    check.sort();
    assert_eq!(sorted, check);
}
