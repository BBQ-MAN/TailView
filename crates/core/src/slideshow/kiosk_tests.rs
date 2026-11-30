//! 키오스크 허용 목록·종료 키·재시도 시계 시험.

use super::kiosk::*;
use crate::command::{COMMANDS, Command};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

#[test]
fn the_exit_key_must_be_held_for_two_seconds_without_a_break() {
    let t = Instant::now();
    let mut h = HoldKey::default();
    assert!(!h.update(at(t, 0), true));
    assert!(!h.update(at(t, 1999), true));
    assert!(h.update(at(t, 2000), true));
    // 떼면 처음부터.
    let mut h = HoldKey::default();
    assert!(!h.update(at(t, 0), true));
    assert!(!h.update(at(t, 1500), false));
    assert!(!h.update(at(t, 1600), true));
    assert!(!h.update(at(t, 3500), true));
    assert!(h.update(at(t, 3600), true));
    // 안 누르고 있으면 절대 아니다. 시계가 거꾸로 가도 패닉 없음.
    let mut h = HoldKey::default();
    assert!(!h.update(at(t, 100_000), false));
    assert!(!h.update(at(t, 5), true));
    assert!(!h.update(at(t, 1), true));
}

#[test]
fn the_retry_clock_fires_only_while_waiting_and_not_before_the_period() {
    let t = Instant::now();
    let mut r = Retry::default();
    assert!(!r.due(at(t, 0), false));
    assert!(!r.due(at(t, 100), true), "기다리기 시작한 순간에는 쉰다");
    assert!(!r.due(at(t, 100 + RETRY_EVERY.as_millis() as u64 - 1), true));
    assert!(r.due(at(t, 100 + RETRY_EVERY.as_millis() as u64), true));
    // 다음 시도도 한 주기 뒤.
    assert!(!r.due(at(t, 200 + RETRY_EVERY.as_millis() as u64), true));
    // 이미지가 생기면 멈추고, 다시 비면 새로 기다린다.
    assert!(!r.due(at(t, 100_000), false));
    assert!(!r.due(at(t, 100_001), true));
}

#[test]
fn only_the_documented_commands_pass_the_kiosk_list() {
    for c in [
        Command::KioskQuit,
        Command::SlideshowPause,
        Command::Next,
        Command::Prev,
        Command::First,
        Command::Last,
    ] {
        assert!(allows(&c), "{c:?}");
    }
    for c in [
        Command::Open("/x.png".into()),
        Command::OpenDialog,
        Command::Close,
        Command::Quit,
        Command::Delete,
        Command::DeleteConfirm,
        Command::DeletePermanent,
        Command::DeletePermanentConfirm,
        Command::Rename,
        Command::RenameApply("x".into()),
        Command::Drop {
            entries: vec![],
            append: false,
        },
        Command::CopyImage,
        Command::CopyFile,
        Command::CopyPath,
        Command::SaveVisible,
        Command::SaveVisibleTo {
            path: "/x.png".into(),
            replace: true,
        },
        Command::ConvertOpen,
        Command::OpenEditor(0),
        Command::LibrarySend(0),
        Command::ToggleFullscreen,
        Command::ExitFullscreen,
        Command::HelpToggle,
        Command::NewWindow,
        Command::Reveal,
        Command::PasteOpen,
        Command::ToggleSlideshow,
        Command::SlideshowIntervalUp,
        Command::SlideshowInterval(5),
        Command::ToggleWebtoon,
        Command::ToggleThumbs,
        Command::NextFolder,
        Command::ZoomIn,
        Command::Pan {
            delta: crate::view::Vec2::new(1.0, 1.0),
        },
    ] {
        assert!(!allows(&c), "{c:?}는 키오스크에서 막혀야 한다");
    }
}

/// 키오스크에서 허용되는 명령의 전부. 새 명령이 생겨 허용 집합이 바뀌면 이 시험이 깨진다(의도한 변경이면 여기와 D-222를 함께 고친다).
const ALLOWED_IDS: [&str; 6] = [
    "kiosk.quit",
    "show.pause",
    "nav.next",
    "nav.prev",
    "nav.first",
    "nav.last",
];

#[test]
fn exactly_the_six_documented_table_commands_pass_and_every_other_table_row_is_blocked() {
    let mut passed: Vec<&str> = Vec::new();
    for d in COMMANDS {
        if allows(&(d.build)()) {
            passed.push(d.id.as_str());
        }
    }
    // 표에는 같은 명령을 다른 키로 거는 행이 있어 중복될 수 있다.
    passed.sort_unstable();
    passed.dedup();
    let mut want = ALLOWED_IDS.to_vec();
    want.sort_unstable();
    assert_eq!(passed, want, "표의 허용 집합이 바뀌었다");
    for d in COMMANDS {
        assert_eq!(
            allows(&(d.build)()),
            ALLOWED_IDS.contains(&(d.build)().id().as_str()),
            "{:?}",
            d.id
        );
    }
}

#[test]
fn exactly_the_six_command_variants_pass_across_every_argument_variant() {
    let all = crate::command::tests::every_command();
    assert!(all.len() >= 180, "변형 목록이 줄었다: {}", all.len());
    let mut passed: Vec<&str> = all
        .iter()
        .filter(|c| allows(c))
        .map(|c| c.id().as_str())
        .collect();
    passed.sort_unstable();
    passed.dedup();
    let mut want = ALLOWED_IDS.to_vec();
    want.sort_unstable();
    assert_eq!(passed, want);
    // 인자 값이 달라도 결과는 같다(`Open`·`Drop`·`SaveVisibleTo`·`MoveTo`·`Pan` …은 모두 막힌다).
    assert!(!allows(&Command::Open("/anything.png".into())));
    assert!(
        all.iter()
            .filter(|c| !ALLOWED_IDS.contains(&c.id().as_str()))
            .all(|c| !allows(c))
    );
}
