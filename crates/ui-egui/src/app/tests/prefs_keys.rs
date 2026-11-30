//! 환경 설정 창의 단축키 탭(M15 #N1): 열기·키 지정·충돌·예약 키·끔·초기화·저장·도움말 일치·키오스크.

use super::*;
use tailview_core::{
    COMMANDS, Key, KeyChord, Mods, Settings, find_command, help_rows_with, load_settings,
};

const NONE: egui::Modifiers = egui::Modifiers::NONE;

fn id(s: &str) -> tailview_core::CommandId {
    find_command(s).map(|d| d.id).expect("표에 있는 명령")
}

fn f(n: u8) -> KeyChord {
    KeyChord {
        key: Key::F(n),
        mods: Mods::default(),
    }
}

fn open_prefs(h: &mut Harness) {
    h.frame_events(tap(egui::Key::Comma, egui::Modifiers::COMMAND));
    assert!(h.app.prefs.open, "Cmd/Ctrl+, 로 열린다");
}

/// 창이 떠 있는 동안 `command`의 키 지정을 시작한 뒤 `key`를 누른다.
fn capture(h: &mut Harness, command: &str, key: egui::Key, mods: egui::Modifiers) {
    h.app.prefs.capture = Some((id(command), false));
    h.frame_events(tap(key, mods));
}

#[test]
fn the_shortcut_opens_the_window_esc_closes_it_and_view_keys_are_off_meanwhile() {
    let (_d, mut h) = loaded(400, 300);
    open_prefs(&mut h);
    let before = h.app.viewer().state().rotation;
    h.frame_events(tap(egui::Key::R, NONE));
    assert_eq!(
        h.app.viewer().state().rotation,
        before,
        "창이 떠 있으면 일반 단축키는 꺼진다"
    );
    h.frame_events(tap(egui::Key::Escape, NONE));
    assert!(!h.app.prefs.open);
    h.frame_events(tap(egui::Key::R, NONE));
    assert_ne!(h.app.viewer().state().rotation, before, "닫으면 다시 동작");
}

#[test]
fn a_key_pressed_while_capturing_becomes_the_new_shortcut_and_the_old_one_is_free() {
    let (_d, mut h) = loaded(400, 300);
    open_prefs(&mut h);
    capture(&mut h, "view.rotate_cw", egui::Key::F6, NONE);
    assert_eq!(
        h.app.settings().keys.keys_for(id("view.rotate_cw")),
        vec![f(6)]
    );
    assert!(h.app.prefs.capture.is_none() && h.app.prefs.status.is_none());
    h.frame_events(tap(egui::Key::Escape, NONE)); // 창 닫기
    let before = h.app.viewer().state().rotation;
    h.frame_events(tap(egui::Key::R, NONE));
    assert_eq!(h.app.viewer().state().rotation, before, "기본 키는 풀렸다");
    h.frame_events(tap(egui::Key::F6, NONE));
    assert_ne!(h.app.viewer().state().rotation, before, "새 키가 동작");
}

#[test]
fn conflicts_and_reserved_keys_are_refused_with_a_message_and_change_nothing() {
    let (_d, mut h) = loaded(400, 300);
    open_prefs(&mut h);
    capture(&mut h, "view.flip_h", egui::Key::R, NONE);
    let msg = h.app.prefs.status.clone().expect("충돌 경고");
    assert!(
        msg.contains(text(
            Lang::Ko,
            find_command("view.rotate_cw").map(|d| d.label).expect("행")
        )),
        "{msg}"
    );
    assert!(h.app.settings().keys.is_empty());
    // 키오스크 종료 키는 예약.
    capture(
        &mut h,
        "view.flip_h",
        egui::Key::Q,
        egui::Modifiers {
            command: true,
            shift: true,
            ..NONE
        },
    );
    assert!(h.app.prefs.status.is_some() && h.app.settings().keys.is_empty());
    // 지정 중 Esc는 취소(창은 열려 있다, 아무것도 안 바뀐다).
    capture(&mut h, "view.flip_h", egui::Key::Escape, NONE);
    assert!(h.app.prefs.open && h.app.prefs.capture.is_none() && h.app.prefs.status.is_none());
    assert!(h.app.settings().keys.is_empty());
}

#[test]
fn turning_a_command_off_and_resetting_work_and_a_off_key_does_nothing() {
    let (_d, mut h) = loaded(400, 300);
    h.app.assign_keys(id("view.flip_h"), vec![]).expect("끔");
    let before = h.app.viewer().state().rotation;
    h.frame_events(tap(egui::Key::H, NONE));
    assert_eq!(h.app.viewer().state().rotation, before);
    open_prefs(&mut h);
    h.click_text(text(Lang::Ko, MsgKey::PrefsResetAll));
    assert!(h.app.settings().keys.is_empty());
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame_events(tap(egui::Key::H, NONE));
    assert_ne!(
        h.app.viewer().state().rotation,
        before,
        "초기화하면 기본 키가 돌아온다"
    );
}

#[test]
fn the_help_table_shows_the_current_keys_not_the_defaults() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app
        .assign_keys(id("view.rotate_cw"), vec![f(6)])
        .expect("바꿈");
    let rows = help_rows_with(Lang::Ko, "Ctrl", &h.app.settings().keys);
    let row = rows
        .iter()
        .find(|r| r.id.as_str() == "view.rotate_cw")
        .expect("행");
    assert_eq!(row.keys, vec!["F6".to_owned()]);
    // 그려지는 도움말도 같은 줄을 쓴다.
    h.size = egui::vec2(1400.0, 8000.0);
    h.frame_events(tap(egui::Key::F1, NONE));
    for _ in 0..40 {
        h.frame();
    }
    assert!(h.has_text("F6"), "도움말에 새 키가 보인다");
}

#[test]
fn changed_keys_are_saved_and_a_new_session_starts_with_them() {
    let store = Dir::new("prefs-keys-store");
    let ctx = egui::Context::default();
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        Args::default(),
        Instant::now(),
        Settings::default(),
        Some(store.0.clone()),
    );
    app.save_delay = Duration::ZERO;
    let mut h = Harness::from_app(ctx, app);
    h.app
        .assign_keys(id("view.rotate_cw"), vec![f(6)])
        .expect("바꿈");
    h.frame();
    h.frame();
    let saved = load_settings(&store.0);
    assert_eq!(saved.keys, h.app.settings().keys);
    assert!(!saved.keys.is_empty());
    let ctx2 = egui::Context::default();
    let app2 = ViewerApp::with_settings(
        &ctx2,
        Lang::Ko,
        4096,
        Args::default(),
        Instant::now(),
        saved,
        None,
    );
    assert_eq!(
        app2.settings().keys.keys_for(id("view.rotate_cw")),
        vec![f(6)]
    );
    assert_eq!(
        app2.keymap
            .lookup(tailview_core::ViewMode::Single, f(6))
            .map(|c| c.as_str()),
        Some("view.rotate_cw")
    );
}

#[test]
fn the_kiosk_ignores_the_preferences_command_and_a_custom_key_cannot_unlock_other_commands() {
    let d = Dir::new("prefs-keys-kiosk");
    d.png("a.png", 40, 30);
    d.png("b.png", 40, 30);
    let args = Args {
        open: Some(d.0.clone()),
        show: crate::cli::ShowArgs {
            kiosk: true,
            ..Default::default()
        },
        ..Args::default()
    };
    let mut h = Harness::new(Lang::Ko, args);
    h.app
        .assign_keys(id("view.flip_h"), vec![f(6)])
        .expect("바꿈");
    h.until("열림", |h| h.app.viewer().image().is_some());
    let before = h.app.viewer().state().clone();
    h.frame_events(tap(egui::Key::F6, NONE));
    h.frame_events(tap(egui::Key::Comma, egui::Modifiers::COMMAND));
    assert!(
        !h.app.prefs.open,
        "키오스크에서는 환경 설정이 열리지 않는다"
    );
    assert_eq!(
        h.app.viewer().state(),
        &before,
        "키오스크가 막은 명령은 사용자 키로도 안 된다(상태 전체)"
    );
    // 종료 키는 지정할 수 없다.
    assert!(h.app.assign_keys(id("kiosk.quit"), vec![f(7)]).is_err());
}

#[test]
fn every_command_row_of_the_table_has_a_labelled_set_button_for_screen_readers() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.size = egui::vec2(1400.0, 8000.0);
    open_prefs(&mut h);
    let nodes = super::a11y::tree(&mut h);
    let some = COMMANDS
        .iter()
        .find(|d| d.id.as_str() == "view.flip_h")
        .expect("행");
    let want = format!(
        "{}: {}",
        text(Lang::Ko, some.label),
        text(Lang::Ko, MsgKey::PrefsAssign)
    );
    assert!(
        nodes
            .iter()
            .any(|(r, l)| *r == egui::Role::Button && *l == want),
        "{want}"
    );
}

#[test]
fn the_same_custom_key_does_flip_outside_the_kiosk_so_the_kiosk_check_means_something() {
    let (_d, mut h) = loaded(400, 300);
    h.app
        .assign_keys(id("view.flip_h"), vec![f(6)])
        .expect("바꿈");
    let before = h.app.viewer().state().clone();
    h.frame_events(tap(egui::Key::F6, NONE));
    assert_ne!(h.app.viewer().state(), &before, "뒤집기가 상태를 바꾼다");
}

#[test]
fn the_whole_assign_flow_works_from_the_keyboard_alone_and_the_starting_key_is_not_assigned() {
    for start in [egui::Key::Enter, egui::Key::Space] {
        let (_d, mut h) = loaded(400, 300);
        open_prefs(&mut h);
        h.app.prefs.search = "view.rotate_cw".to_owned();
        h.frame();
        let default_keys = h.app.settings().keys.keys_for(id("view.rotate_cw"));
        h.frame_events(tap(egui::Key::Tab, NONE)); // 검색 칸 -> 첫 행의 "지정"
        h.frame();
        h.frame_events(tap(start, NONE)); // "지정" 시작
        assert_eq!(
            h.app.prefs.capture,
            Some((id("view.rotate_cw"), false)),
            "{start:?}로 지정이 시작된다"
        );
        h.frame();
        assert!(
            h.app.prefs.capture.is_some(),
            "시작한 키가 곧바로 지정되지 않는다"
        );
        assert_eq!(
            h.app.settings().keys.keys_for(id("view.rotate_cw")),
            default_keys
        );
        h.frame_events(tap(egui::Key::F6, NONE));
        assert_eq!(
            h.app.settings().keys.keys_for(id("view.rotate_cw")),
            vec![f(6)]
        );
        assert!(h.app.prefs.capture.is_none());
    }
}

#[test]
fn closing_the_window_cancels_a_pending_capture() {
    let (_d, mut h) = loaded(400, 300);
    open_prefs(&mut h);
    h.app.prefs.capture = Some((id("view.rotate_cw"), false));
    h.frame();
    h.click_text(text(Lang::Ko, MsgKey::ButtonClose));
    assert!(!h.app.prefs.open && h.app.prefs.capture.is_none());
    // 다시 열어 검색 칸에 글자를 쳐도 그 글자가 단축키가 되지 않는다.
    h.app.prefs.capture = Some((id("view.rotate_cw"), false));
    h.app.prefs.open = false;
    open_prefs(&mut h);
    assert!(h.app.prefs.capture.is_none());
    h.frame_events(tap(egui::Key::F7, NONE));
    assert_eq!(
        h.app.settings().keys.keys_for(id("view.rotate_cw")),
        Settings::default().keys.keys_for(id("view.rotate_cw"))
    );
}
