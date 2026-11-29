//! 도움말 화면: F1·?로 열고 Esc로 닫으며, 줄은 `COMMANDS` 표와 정확히 같다(개수·문구·단축키).

use super::*;
use tailview_core::{COMMANDS, help_rows};

const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// egui 창은 크기를 잡는 데 여러 프레임이 걸린다: 그려진 글자 수가 안정될 때까지 돌린다.
fn settle(h: &mut Harness) {
    let mut last = usize::MAX;
    let mut same = 0;
    // 표가 길어질수록(M8: 145행) 줄이 프레임마다 조금씩 늘어난다: 글자 수가 여러 프레임 그대로일 때까지 돈다.
    for _ in 0..200 {
        h.frame();
        if h.texts.len() == last {
            same += 1;
            if same >= 12 {
                return;
            }
        } else {
            same = 0;
            last = h.texts.len();
        }
    }
}

fn primary() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    }
}

#[test]
fn f1_opens_the_help_and_it_lists_every_command_of_the_table_in_korean() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    // 표 전체가 한 화면에 그려지도록 창을 크게 한다(작은 창에서는 스크롤).
    h.size = egui::vec2(1400.0, 8000.0);
    h.frame();
    assert!(!h.has_text("도움말 — 단축키"));
    h.frame_events(tap(egui::Key::F1, NONE));
    settle(&mut h);
    assert!(h.app.viewer().help_open());
    assert!(h.has_text("도움말 — 단축키"), "{:?}", h.texts);
    let rows = help_rows(Lang::Ko, primary());
    assert_eq!(rows.len(), COMMANDS.len(), "도움말 항목 수 = 명령 표 행 수");
    for row in &rows {
        assert!(
            h.has_text(row.label),
            "표의 문구가 화면에 없다: {}",
            row.label
        );
        let keys = if row.keys.is_empty() {
            "마우스·끌어 놓기".to_owned()
        } else {
            row.keys.join("  /  ")
        };
        assert!(h.has_text(&keys), "표의 단축키가 화면에 없다: {keys}");
    }
    assert!(h.has_text("F1 또는 Esc로 닫습니다") && h.has_text("닫기 (Esc)"));
    assert!(
        h.texts.iter().all(|t| !t.contains('\u{fffd}')),
        "대체 글자 없음: 한글이 깨지지 않고 문구 그대로 그려진다"
    );
    // 한글 문구의 모든 글자가 그려진 글자 줄에 그대로 들어 있다(글자 수 보존).
    let shown: String = h.texts.concat();
    for row in rows
        .iter()
        .filter(|r| r.label.chars().any(|c| ('가'..='힣').contains(&c)))
    {
        assert!(shown.contains(row.label), "{}", row.label);
    }
}

#[test]
fn the_english_help_is_built_from_the_same_table() {
    let mut h = Harness::new(Lang::En, Args::default());
    h.size = egui::vec2(1400.0, 8000.0);
    h.frame_events(tap(egui::Key::F1, NONE));
    settle(&mut h);
    assert!(h.has_text("Help — shortcuts"), "{:?}", h.texts);
    let missing: Vec<_> = help_rows(Lang::En, primary())
        .into_iter()
        .filter(|r| !h.has_text(r.label))
        .map(|r| r.label)
        .collect();
    assert!(missing.is_empty(), "{} missing: {missing:?}", missing.len());
    assert!(h.has_text(&format!("{}+O", primary())), "{:?}", h.texts);
}

#[test]
fn escape_f1_the_question_mark_and_the_button_all_close_it() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    for closer in [egui::Key::Escape, egui::Key::F1, egui::Key::Questionmark] {
        h.frame_events(tap(egui::Key::F1, NONE));
        h.frame();
        assert!(h.app.viewer().help_open());
        let mods = if closer == egui::Key::Questionmark {
            egui::Modifiers::SHIFT
        } else {
            NONE
        };
        h.frame_events(tap(closer, mods));
        h.frame();
        assert!(!h.app.viewer().help_open(), "{closer:?}");
        assert!(!h.has_text("도움말 — 단축키"));
    }
    // 열려 있을 때 Shift+/(?)로 열린다.
    h.frame_events(tap(egui::Key::Questionmark, egui::Modifiers::SHIFT));
    h.frame();
    assert!(h.app.viewer().help_open());
    h.click_text("닫기 (Esc)");
    h.frame();
    assert!(!h.app.viewer().help_open(), "닫기 버튼");
}

#[test]
fn while_the_help_is_open_the_image_keys_are_frozen() {
    let (_d, mut h) = loaded(300, 200);
    let before = h.app.viewer().state().clone();
    h.frame_events(tap(egui::Key::F1, NONE));
    h.frame_events(tap(egui::Key::R, NONE));
    h.frame_events(tap(egui::Key::Plus, NONE));
    assert_eq!(
        h.app.viewer().state(),
        &before,
        "도움말 뒤의 이미지는 움직이지 않는다"
    );
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame_events(tap(egui::Key::R, NONE));
    assert_ne!(h.app.viewer().state(), &before, "닫으면 다시 받는다");
}
