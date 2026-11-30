//! M3 2차 보기 옵션의 화면 연결: 키 → 코어 명령 → 설정·창 명령·화면 글자. 옵션 계산 자체는 코어 시험이 증명한다.

use super::*;

const NONE: egui::Modifiers = egui::Modifiers::NONE;
const ALT: egui::Modifiers = egui::Modifiers { alt: true, ..NONE };

fn opened(tag: &str, w: u32, h: u32) -> (Dir, Harness) {
    let d = Dir::new(tag);
    let p = d.png("a.png", w, h);
    let mut harness = Harness::open(Lang::Ko, &p);
    harness.until("이미지", |h| h.app.viewer().image().is_some());
    harness.frame();
    (d, harness)
}

fn press(h: &mut Harness, key: egui::Key, mods: egui::Modifiers) {
    h.frame_events(tap(key, mods));
    h.frame();
}

#[test]
fn the_title_shows_size_and_file_size_and_the_i_key_hides_it() {
    let (d, mut h) = opened("m3-title", 300, 200);
    let len = std::fs::metadata(d.0.join("a.png")).unwrap().len();
    let version = tailview_core::version();
    let want = format!(
        "a.png (300×200, {}) - 꼬리보기 {version}",
        dialog::format_size(len)
    );
    assert_eq!(h.last_title.as_deref(), Some(want.as_str()));
    press(&mut h, egui::Key::I, NONE);
    assert_eq!(
        h.last_title.as_deref(),
        Some(format!("a.png - 꼬리보기 {version}").as_str())
    );
    assert!(
        !h.app.settings().view.title_details,
        "설정으로 옮겨져 저장된다"
    );
}

#[test]
fn the_d_key_switches_dark_mode_in_egui_and_in_the_settings() {
    let (_d, mut h) = opened("m3-dark", 100, 100);
    assert!(h.ctx.global_style().visuals.dark_mode);
    press(&mut h, egui::Key::D, NONE);
    assert!(!h.ctx.global_style().visuals.dark_mode);
    assert!(!h.app.settings().dark_mode);
    assert_eq!(h.app.background_color(), egui::Color32::from_gray(238));
    press(&mut h, egui::Key::D, NONE);
    assert!(h.ctx.global_style().visuals.dark_mode && h.app.settings().dark_mode);
}

#[test]
fn the_b_key_cycles_the_canvas_background_and_saves_it_to_the_settings() {
    let (_d, mut h) = opened("m3-bg", 100, 100);
    assert_eq!(h.app.background_color(), egui::Color32::from_gray(28));
    press(&mut h, egui::Key::B, NONE);
    assert_eq!(h.app.background_color(), egui::Color32::from_rgb(0, 0, 0));
    assert_eq!(h.app.settings().background, Some([0, 0, 0]));
    for _ in 0..3 {
        press(&mut h, egui::Key::B, NONE);
    }
    assert_eq!(h.app.settings().background, None, "한 바퀴 돌아 테마 기본");
}

#[test]
fn the_checkerboard_and_scrollbars_draw_without_disturbing_the_image() {
    let (_d, mut h) = opened("m3-checker", 3000, 2000);
    h.app.run(Command::Actual);
    h.frame();
    let base = h.callbacks;
    press(&mut h, egui::Key::G, NONE);
    press(&mut h, egui::Key::B, ALT);
    assert!(
        h.app.viewer().options().alpha == tailview_core::AlphaMode::Checker
            && h.app.viewer().options().scrollbars
    );
    assert_eq!(h.callbacks, base, "그림 그리기 콜백은 그대로 한 번");
    assert!(
        h.app.settings().view.alpha == tailview_core::AlphaMode::Checker
            && h.app.settings().view.scrollbars
    );
}

#[test]
fn the_z_key_shows_zoom_controls_with_the_percentage() {
    let (_d, mut h) = opened("m3-zoom-ui", 300, 200);
    assert!(!h.has_text("100%"));
    press(&mut h, egui::Key::Z, NONE);
    h.frame();
    assert!(h.has_text("100%"), "{:?}", h.texts);
    // [+] 버튼은 확대 명령과 같다.
    let before = h.app.viewer().zoom_percent();
    h.click_text("+");
    assert!(h.app.viewer().zoom_percent() > before);
}

#[test]
fn w_asks_the_window_to_fit_the_image_and_cmd_b_toggles_the_border() {
    let (_d, mut h) = opened("m3-window", 300, 200);
    h.frame_events(tap(egui::Key::W, NONE));
    assert!(
        h.commands.iter().any(
            |c| matches!(c, egui::ViewportCommand::InnerSize(s) if *s == egui::vec2(300.0, 200.0))
        ),
        "{:?}",
        h.commands
    );
    h.frame_events(tap(egui::Key::B, egui::Modifiers::COMMAND));
    assert!(
        h.commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::Decorations(false)))
    );
    h.frame_events(tap(egui::Key::B, egui::Modifiers::COMMAND));
    assert!(
        h.commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::Decorations(true)))
    );
}

#[test]
fn the_e_key_stretches_a_small_image_to_fill_the_window() {
    let (_d, mut h) = opened("m3-stretch", 100, 50);
    assert!((h.app.viewer().zoom_percent() - 100.0).abs() < 0.5);
    press(&mut h, egui::Key::E, NONE);
    assert!(
        h.app.viewer().zoom_percent() > 300.0,
        "{}",
        h.app.viewer().zoom_percent()
    );
}

/// 키를 누르고 있는 상태: egui는 이미 눌린 키의 `pressed`를 반복(`repeat`)으로 바꿔 준다.
fn hold(key: egui::Key) -> Vec<egui::Event> {
    vec![key_event(key, NONE, true)]
}

#[test]
fn holding_space_does_not_run_through_the_folder_but_a_fresh_press_goes_next() {
    let d = Dir::new("m3-space");
    for n in ["a.png", "b.png", "c.png"] {
        d.png(n, 20, 10);
    }
    let mut h = Harness::open(Lang::Ko, &d.0.join("a.png"));
    h.until("폴더 목록", |h| h.app.viewer().list().len() == 3);
    let at = |h: &Harness| h.app.viewer().display_name();
    h.frame_events(hold(egui::Key::Space));
    assert_eq!(at(&h).as_deref(), Some("b.png"), "처음 누르면 다음 사진");
    h.frame_events(hold(egui::Key::Space));
    h.frame_events(hold(egui::Key::Space));
    assert_eq!(
        at(&h).as_deref(),
        Some("b.png"),
        "길게 눌러도 넘어가지 않는다"
    );
    h.frame_events(vec![key_event(egui::Key::Space, NONE, false)]);
    // 방향키는 길게 누르면 계속 넘어간다(M2 규칙 그대로).
    let mut h = Harness::open(Lang::Ko, &d.0.join("a.png"));
    h.until("폴더 목록", |h| h.app.viewer().list().len() == 3);
    h.frame_events(hold(egui::Key::ArrowRight));
    h.frame_events(hold(egui::Key::ArrowRight));
    assert_eq!(at(&h).as_deref(), Some("c.png"));
}

#[test]
fn holding_space_keeps_scrolling_a_tall_image() {
    let (_d, mut h) = opened("m3-page", 400, 3000);
    h.app.run(Command::Actual);
    h.app.run(Command::MoveTo(tailview_core::Anchor::Top));
    h.frame();
    let top = |h: &Harness| h.app.viewer().layout().first().map(|p| p.rect.min.y);
    let start = top(&h);
    h.frame_events(hold(egui::Key::Space));
    let first = top(&h);
    h.frame_events(hold(egui::Key::Space));
    h.frame_events(hold(egui::Key::Space));
    assert!(
        first < start && top(&h) < first,
        "{start:?} → {first:?} → {:?}",
        top(&h)
    );
}
