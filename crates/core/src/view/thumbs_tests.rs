//! M6b 뷰어 시험: 썸네일 띠·파일 선택창(커서 이동·열기·닫기)·목록 위치 이동(`GoTo`)·감시·디스크 캐시 옵션 명령.

use super::webtoon_view_tests::{current, feed_all, toon};
use super::*;
use crate::collection::Entry;
use crate::command::{COMMANDS, find_command};
use crate::source::FileStamp;

const STAMP: FileStamp = FileStamp {
    len: 100,
    mtime: None,
};

/// `n`장짜리 목록을 놓은 뷰어(창 1200×900, 한 장 보기).
fn listed(n: usize) -> Viewer {
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(1200.0, 900.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: (0..n)
            .map(|i| Entry::file(PathBuf::from(format!("/lib/p{i:02}.png")), STAMP))
            .collect(),
        append: false,
    });
    v
}

fn step(v: &mut Viewer, s: PickerStep) {
    v.execute(Command::PickerMove(s));
}

#[test]
fn the_strip_is_off_by_default_and_toggles_as_an_option() {
    let mut v = Viewer::new();
    assert!(!v.thumb_strip_on());
    assert!(v.execute(Command::ToggleThumbs).is_empty());
    assert!(v.thumb_strip_on() && v.options().thumb_strip);
    v.execute(Command::ToggleThumbs);
    assert!(!v.thumb_strip_on());
}

#[test]
fn the_picker_opens_on_the_current_file_and_needs_a_list() {
    let mut v = Viewer::new();
    v.execute(Command::TogglePicker);
    assert!(!v.picker_open() && v.picker_cursor().is_none(), "빈 목록");
    let mut v = listed(10);
    v.execute(Command::Next);
    v.execute(Command::Next);
    v.execute(Command::TogglePicker);
    assert!(v.picker_open());
    assert_eq!(v.picker_cursor(), Some(2));
    v.execute(Command::TogglePicker);
    assert!(!v.picker_open());
}

#[test]
fn the_cursor_moves_by_cells_and_rows_and_stops_at_the_edges() {
    let mut v = listed(10);
    v.execute(Command::TogglePicker);
    v.set_picker_columns(4); // 4+4+2
    step(&mut v, PickerStep::Left);
    assert_eq!(v.picker_cursor(), Some(0), "왼쪽 끝에서 멈춤");
    step(&mut v, PickerStep::Up);
    assert_eq!(v.picker_cursor(), Some(0), "첫 줄에서 위는 제자리");
    step(&mut v, PickerStep::Right);
    step(&mut v, PickerStep::Right);
    step(&mut v, PickerStep::Down);
    assert_eq!(v.picker_cursor(), Some(6));
    step(&mut v, PickerStep::Down);
    assert_eq!(v.picker_cursor(), Some(9), "짧은 마지막 줄은 끝 칸");
    step(&mut v, PickerStep::Down);
    assert_eq!(v.picker_cursor(), Some(9), "마지막 줄에서 아래는 제자리");
    step(&mut v, PickerStep::Up);
    assert_eq!(v.picker_cursor(), Some(5));
    step(&mut v, PickerStep::Home);
    assert_eq!(v.picker_cursor(), Some(0));
    step(&mut v, PickerStep::End);
    assert_eq!(v.picker_cursor(), Some(9));
    step(&mut v, PickerStep::Right);
    assert_eq!(v.picker_cursor(), Some(9), "오른쪽 끝에서 멈춤");
    // 이상한 칸 수(0·거대)도 안전하다.
    v.set_picker_columns(0);
    step(&mut v, PickerStep::Up);
    assert_eq!(v.picker_cursor(), Some(8));
    v.set_picker_columns(usize::MAX);
    step(&mut v, PickerStep::Down);
    step(&mut v, PickerStep::Up);
    assert!(v.picker_cursor().is_some());
}

#[test]
fn moving_the_cursor_does_not_change_the_viewed_file_until_enter() {
    let mut v = listed(10);
    v.execute(Command::TogglePicker);
    v.set_picker_columns(5);
    step(&mut v, PickerStep::Down);
    step(&mut v, PickerStep::Right);
    assert_eq!(v.list().current_index(), Some(0));
    let effects = v.execute(Command::PickerOpen);
    assert_eq!(v.list().current_index(), Some(6));
    assert!(effects.contains(&Effect::DemandChanged));
    assert!(!v.picker_open(), "열면 선택창이 닫힌다");
}

#[test]
fn escape_closes_the_picker_and_l_closes_it_before_touching_the_strip() {
    let mut v = listed(4);
    v.execute(Command::TogglePicker);
    v.execute(Command::PickerClose);
    assert!(!v.picker_open() && v.list().current_index() == Some(0));
    v.execute(Command::TogglePicker);
    v.execute(Command::ToggleThumbs);
    assert!(
        !v.picker_open() && !v.thumb_strip_on(),
        "L은 선택창만 닫는다"
    );
    v.execute(Command::ToggleThumbs);
    assert!(v.thumb_strip_on());
}

#[test]
fn the_cursor_is_clamped_when_the_list_shrinks_and_the_picker_closes_when_it_empties() {
    let mut v = listed(10);
    v.execute(Command::TogglePicker);
    step(&mut v, PickerStep::End);
    v.on_rescan_entries(
        (0..3)
            .map(|i| Entry::file(PathBuf::from(format!("/lib/p{i:02}.png")), STAMP))
            .collect(),
        false,
    );
    assert_eq!(v.picker_cursor(), Some(2));
    v.execute(Command::Close);
    assert!(!v.picker_open());
}

#[test]
fn goto_jumps_to_a_list_position_and_ignores_the_current_and_bad_positions() {
    let mut v = listed(10);
    assert!(v.execute(Command::GoTo(0)).is_empty(), "이미 보는 파일");
    assert!(v.execute(Command::GoTo(10)).is_empty(), "범위 밖");
    assert!(v.execute(Command::GoTo(usize::MAX)).is_empty());
    let effects = v.execute(Command::GoTo(7));
    assert_eq!(v.list().current_index(), Some(7));
    assert!(effects.contains(&Effect::DemandChanged));
}

#[test]
fn goto_keeps_the_pair_phase_in_spread_view() {
    let mut v = listed(10);
    v.execute(Command::ToggleSpread);
    v.execute(Command::GoTo(5));
    assert!(v.list().current_index().is_some_and(|i| i <= 5));
    assert!(v.spread_active());
}

#[test]
fn goto_scrolls_the_webtoon_to_that_page() {
    let mut v = toon(30);
    feed_all(&mut v, 30, 800, 1000);
    v.execute(Command::GoTo(12));
    assert_eq!(current(&v), 12);
    let (y, _) = v.webtoon_scroll().expect("웹툰");
    assert!(y > 0.0, "스크롤이 그 장으로 옮겨졌다: {y}");
}

#[test]
fn watch_and_disk_cache_options_toggle_and_clear_asks_the_ui() {
    let mut v = Viewer::new();
    assert!(v.options().watch_folder && v.options().thumb_disk_cache);
    v.execute(Command::ToggleWatch);
    v.execute(Command::ToggleThumbDiskCache);
    assert!(!v.options().watch_folder && !v.options().thumb_disk_cache);
    v.execute(Command::ToggleWatch);
    assert!(v.options().watch_folder);
    assert_eq!(
        v.execute(Command::ClearThumbCache),
        vec![Effect::ClearThumbCache]
    );
}

#[test]
fn thumbnail_commands_are_never_remote_and_picker_keys_only_work_while_it_is_open() {
    for id in [
        "ui.thumbs",
        "ui.picker",
        "picker.left",
        "picker.right",
        "picker.up",
        "picker.down",
        "picker.home",
        "picker.end",
        "picker.open",
        "picker.close",
        "nav.goto",
        "list.watch",
        "ui.thumb_cache",
        "ui.thumb_cache_clear",
    ] {
        let d = find_command(id).expect(id);
        assert!(!d.remote_allowed, "{id}");
    }
    let mut v = listed(3);
    let km = crate::Keymap::default_keymap();
    let enter = crate::command::KeyChord {
        key: crate::command::Key::Enter,
        mods: crate::command::Mods::default(),
    };
    assert!(km.resolve(ViewMode::Single, enter, &v).is_none());
    v.execute(Command::TogglePicker);
    assert_eq!(
        km.resolve(ViewMode::Single, enter, &v)
            .map(|d| d.id.as_str()),
        Some("picker.open")
    );
    assert!(
        COMMANDS
            .iter()
            .filter(|d| d.id.as_str().starts_with("picker."))
            .count()
            == 8
    );
}
