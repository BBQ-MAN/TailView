//! M11 보기 처리의 화면 연결: 단축키 → 코어 명령 → 옵션·설정·상태 표식, 창 열기·그리기. 계산은 코어·렌더러 시험이 증명한다.

use super::*;

const NONE: egui::Modifiers = egui::Modifiers::NONE;
const SHIFT: egui::Modifiers = egui::Modifiers {
    shift: true,
    ..NONE
};

fn opened(tag: &str) -> (Dir, Harness) {
    let d = Dir::new(tag);
    let p = d.png("a.png", 40, 30);
    let mut h = Harness::open(Lang::Ko, &p);
    h.until("이미지", |h| h.app.viewer().image().is_some());
    h.frame();
    (d, h)
}

fn press(h: &mut Harness, key: egui::Key, mods: egui::Modifiers) {
    h.frame_events(tap(key, mods));
    h.frame();
}

#[test]
fn shortcuts_change_the_view_adjust_and_the_status_line_says_so_in_words() {
    let (_d, mut h) = opened("m11-keys");
    assert!(!h.app.viewer().options().adjust_active());
    assert!(!h.app.status_text().unwrap().contains("보기 처리"));
    press(&mut h, egui::Key::A, SHIFT);
    assert!(h.app.viewer().options().adjust.invert);
    assert!(
        h.app.status_text().unwrap().contains("보기 처리 중"),
        "{:?}",
        h.app.status_text()
    );
    press(&mut h, egui::Key::Num2, NONE);
    assert_eq!(h.app.viewer().options().adjust.brightness, 10);
    press(&mut h, egui::Key::Num7, NONE);
    assert_eq!(
        h.app.viewer().options().adjust.channel,
        tailview_core::Channel::R
    );
    // 초기화(Ctrl+Shift+A: 테스트 하네스의 주 보조키).
    h.frame_events(tap(
        egui::Key::A,
        egui::Modifiers {
            command: true,
            ctrl: true,
            shift: true,
            ..NONE
        },
    ));
    h.frame();
    assert!(h.app.viewer().options().adjust.is_identity());
    assert!(!h.app.status_text().unwrap().contains("보기 처리"));
    // 영어 표지.
    h.app.lang = Lang::En;
    press(&mut h, egui::Key::U, SHIFT);
    assert!(h.app.status_text().unwrap().contains("View adjusted"));
}

#[test]
fn the_adjust_window_opens_and_closes_by_key_and_draws_every_section() {
    let (_d, mut h) = opened("m11-window");
    press(&mut h, egui::Key::A, NONE);
    assert!(h.app.viewer().adjust_open());
    // 창의 모든 갈래(단색·선명도·모니터 프로파일)가 그려지는지 옵션을 바꿔 가며 프레임을 돈다.
    for c in [
        tailview_core::Command::CycleUpscale, // → 선명하게
        tailview_core::Command::CycleAlpha,   // 격자
        tailview_core::Command::CycleAlpha,   // 단색
    ] {
        h.app.run(c);
        h.frame();
    }
    let mut o = *h.app.viewer().options();
    o.color_mode = tailview_core::ColorMode::Display;
    h.app.viewer.set_options(o);
    h.frame();
    assert!(h.app.viewer().adjust_open());
    press(&mut h, egui::Key::A, NONE);
    assert!(!h.app.viewer().adjust_open());
}

#[test]
fn the_adjustment_is_a_session_value_and_only_saved_when_remembered() {
    let (_d, mut h) = opened("m11-save");
    press(&mut h, egui::Key::A, SHIFT);
    press(&mut h, egui::Key::Num4, NONE);
    assert!(h.app.viewer().options().adjust_active());
    assert!(
        h.app.settings().view.adjust.is_identity(),
        "기본은 저장하지 않는다"
    );
    assert!(!h.app.settings().to_text().contains("adjust_"));
    // 확대 필터·알파 선택은 보기 설정이라 저장된다.
    assert_eq!(
        h.app.settings().view.upscale,
        tailview_core::UpscaleFilter::Linear
    );
    let mut o = *h.app.viewer().options();
    o.remember_adjust = true;
    h.app.viewer.set_options(o);
    h.frame();
    assert!(h.app.settings().view.adjust.invert);
    assert_eq!(h.app.settings().view.adjust.contrast, 10);
    assert!(h.app.settings().to_text().contains("adjust_invert = true"));
}

#[test]
fn the_checker_key_still_works_and_the_old_checker_setting_maps_to_the_alpha_mode() {
    let (_d, mut h) = opened("m11-checker");
    press(&mut h, egui::Key::G, NONE);
    assert_eq!(
        h.app.viewer().options().alpha,
        tailview_core::AlphaMode::Checker
    );
    assert_eq!(
        h.app.settings().view.alpha,
        tailview_core::AlphaMode::Checker
    );
}
