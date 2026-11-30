//! 접근성 점검(M3 2차, docs/design/accessibility.md): AccessKit 이름, 키보드 초점, 색 대비.

use super::*;
use eframe::egui::Color32;
use tailview_core::COMMANDS;

const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// WCAG 상대 휘도·대비. 투명도는 `over` 위에 합성한 뒤 잰다.
fn luminance(c: Color32) -> f64 {
    let lin = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn over(top: Color32, below: Color32) -> Color32 {
    let a = f32::from(top.a()) / 255.0;
    let mix = |t: u8, b: u8| (f32::from(t) * a + f32::from(b) * (1.0 - a)).round() as u8;
    Color32::from_rgb(
        mix(top.r(), below.r()),
        mix(top.g(), below.g()),
        mix(top.b(), below.b()),
    )
}

#[test]
fn text_colors_meet_wcag_aa_on_the_banners_and_the_status_strip() {
    // 오류·알림 띠: 흰 글씨.
    for (name, fill) in [
        ("오류", Color32::from_rgb(120, 28, 28)),
        ("알림", Color32::from_rgb(110, 80, 20)),
    ] {
        let c = contrast(Color32::WHITE, fill);
        assert!(c >= 4.5, "{name} 띠 {c:.2}");
    }
    // 상태 줄: 검정 70% 위 흰 글씨. 가장 나쁜 바탕은 흰 그림이다.
    for backdrop in [Color32::WHITE, Color32::from_gray(128), Color32::BLACK] {
        let strip = over(Color32::from_black_alpha(170), backdrop);
        let c = contrast(Color32::WHITE, strip);
        assert!(c >= 4.5, "상태 줄이 {backdrop:?} 위에서 {c:.2}");
    }
}

#[test]
fn the_focus_ring_is_visible_against_every_canvas_background() {
    // 비문자 UI는 3:1 이상. 캔버스 배경은 테마 기본(다크·라이트)과 B 키가 고르는 모든 색, 그리고 egui 선택 색 하나로는
    // 안 보이던 조합(다크 테마의 연한 링 + 흰 배경)이다.
    let (inner, outer) = chrome::FOCUS_RING;
    let mut backgrounds = vec![Color32::from_gray(28), Color32::from_gray(238)];
    backgrounds.extend(
        tailview_core::BACKGROUNDS
            .iter()
            .flatten()
            .map(|c| Color32::from_rgb(c[0], c[1], c[2])),
    );
    for bg in backgrounds {
        let best = contrast(inner, bg).max(contrast(outer, bg));
        assert!(best >= 3.0, "{bg:?} 위에서 초점 링 대비 {best:.2}");
    }
    // 이전 방식(egui 선택 색)이 실제로 모자랐음을 기록한다: 다크 테마 링 × 흰 배경.
    let old = egui::Visuals::dark().selection.stroke.color;
    assert!(contrast(old, Color32::WHITE) < 3.0);
}

#[test]
fn the_canvas_has_keyboard_focus_from_the_first_frame() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.frame();
    h.frame();
    assert!(
        h.ctx.memory(|m| m.focused()).is_some(),
        "키보드 초점이 어디에도 없다"
    );
}

/// 접근성 트리의 (역할, 이름) 목록을 한 프레임 돌려 얻는다.
pub(super) fn tree(h: &mut Harness) -> Vec<(egui::Role, String)> {
    let ctx = h.ctx.clone();
    ctx.enable_accesskit();
    let mut last = Vec::new();
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| h.app.draw(ui));
        out.textures_delta.clear();
        if let Some(update) = out.platform_output.accesskit_update {
            last = update
                .nodes
                .iter()
                .filter_map(|(_, n)| {
                    n.label()
                        .or_else(|| n.value())
                        .map(|l| (n.role(), l.to_owned()))
                })
                .collect();
        }
    }
    last
}

#[test]
fn the_start_screen_exposes_named_buttons_to_screen_readers() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    let nodes = tree(&mut h);
    assert!(
        nodes
            .iter()
            .any(|(r, l)| *r == egui::Role::Button && l == text(Lang::Ko, MsgKey::CmdOpenDialog)),
        "{nodes:?}"
    );
    assert!(
        nodes
            .iter()
            .any(|(_, l)| l == text(Lang::Ko, MsgKey::EmptyHint)),
        "안내 문구도 읽힌다: {nodes:?}"
    );
}

#[test]
fn symbol_buttons_of_the_zoom_controls_are_named_after_their_commands() {
    let d = Dir::new("a11y-zoom");
    let p = d.png("a.png", 300, 200);
    let mut h = Harness::open(Lang::Ko, &p);
    h.frame_events(tap(egui::Key::Z, NONE));
    let nodes = tree(&mut h);
    for key in [MsgKey::CmdZoomIn, MsgKey::CmdZoomOut] {
        let name = text(Lang::Ko, key);
        assert!(
            nodes
                .iter()
                .any(|(r, l)| *r == egui::Role::Button && l == name),
            "{name}: {nodes:?}"
        );
    }
}

#[test]
fn the_delete_dialog_buttons_are_named() {
    let d = Dir::new("a11y-del");
    let p = d.png("a.png", 20, 10);
    let mut h = Harness::open(Lang::Ko, &p);
    h.app.set_trasher(Arc::new(NoopTrash));
    h.frame_events(tap(egui::Key::Delete, NONE));
    h.frame();
    let nodes = tree(&mut h);
    for key in [MsgKey::CmdDeleteConfirm, MsgKey::CmdDeleteCancel] {
        let name = text(Lang::Ko, key);
        assert!(nodes.iter().any(|(_, l)| l == name), "{name}: {nodes:?}");
    }
}

#[derive(Debug)]
struct NoopTrash;
impl Trasher for NoopTrash {
    fn trash(&self, _: &Path) -> Result<(), ViewerError> {
        Ok(())
    }
}

#[test]
fn every_function_without_a_default_key_has_a_documented_keyboard_route() {
    // 키가 없는 명령은 마우스·인자 전용이다. 각각 같은 일을 하는 키보드 경로가 있어야 한다.
    let keyless: Vec<&str> = COMMANDS
        .iter()
        .filter(|d| d.keys.is_empty())
        .map(|d| d.id.as_str())
        .collect();
    let routes = [
        ("file.open", "file.open_dialog"), // 경로 인자: 열기 대화상자(Cmd/Ctrl+O)
        ("file.drop", "file.open_dialog"), // 끌어 놓기: 열기 대화상자
        ("view.zoom_at", "view.zoom_in"),  // 휠·핀치: + / -
        ("view.pan", "view.pan_left"),     // 끌기: 방향키
        ("nav.goto", "ui.picker"),         // 썸네일 클릭: 파일 선택창(Cmd/Ctrl+L)의 방향키 + Enter
        ("file.rename_apply", "file.rename"), // 입력창의 Enter(글을 담아 부른다): 이름 바꾸기 F2
        ("file.save_visible_to", "file.save_visible"), // 저장 대화상자에서 이름을 고른 뒤: Cmd/Ctrl+Shift+S
    ];
    for id in &keyless {
        let route = routes.iter().find(|(k, _)| k == id);
        let Some((_, alt)) = route else {
            panic!("키도 키보드 대체 경로도 없는 명령: {id}");
        };
        assert!(
            COMMANDS
                .iter()
                .any(|d| d.id.as_str() == *alt && !d.keys.is_empty()),
            "{id}의 대체 {alt}에 키가 없다"
        );
    }
    assert_eq!(keyless.len(), routes.len(), "{keyless:?}");
}

#[test]
fn the_image_area_is_named_after_the_file_for_screen_readers() {
    let d = Dir::new("a11y-canvas");
    let p = d.png("사진 10.png", 20, 10);
    let mut h = Harness::open(Lang::Ko, &p);
    h.until("목록", |h| h.app.viewer().list().len() == 1);
    let nodes = tree(&mut h);
    assert!(
        nodes
            .iter()
            .any(|(r, l)| *r == egui::Role::Image && l.starts_with("사진 10.png")),
        "{nodes:?}"
    );
    let mut empty = Harness::new(Lang::En, Args::default());
    let nodes = tree(&mut empty);
    assert!(
        nodes
            .iter()
            .any(|(r, l)| *r == egui::Role::Image && l == text(Lang::En, MsgKey::EmptyHint)),
        "{nodes:?}"
    );
}

#[test]
fn the_help_list_scrolls_with_the_keyboard_and_does_not_move_the_image_behind_it() {
    let d = Dir::new("a11y-help-scroll");
    let p = d.png("a.png", 20, 10);
    let mut h = Harness::open(Lang::Ko, &p);
    h.size = egui::vec2(800.0, 300.0); // 작은 창: 목록이 넘친다
    h.frame_events(tap(egui::Key::F1, NONE));
    h.frame();
    assert_eq!(h.app.help_scroll, 0.0);
    h.frame_events(tap(egui::Key::PageDown, NONE));
    h.frame();
    let page = h.app.help_scroll;
    assert!(page > 50.0, "PgDn이 한 화면 내려간다: {page}");
    h.frame_events(tap(egui::Key::ArrowDown, NONE));
    h.frame();
    assert!(h.app.help_scroll > page, "↓이 한 줄 더");
    h.frame_events(tap(egui::Key::Home, NONE));
    h.frame();
    assert_eq!(h.app.help_scroll, 0.0, "Home은 맨 위");
    assert!(
        h.app.viewer().help_open(),
        "스크롤 키가 도움말을 닫지 않는다"
    );
}

/// 파일 관리 창들(M8b)의 입력 칸·버튼이 화면 낭독기에 이름으로 보이고, 키보드만으로 열고 닫을 수 있다.
#[test]
fn the_file_management_windows_expose_named_controls_and_open_with_keys_only() {
    let d = Dir::new("a11y-files");
    let p = d.png("a.png", 20, 10);
    d.png("b.png", 20, 10);
    let mut h = Harness::open(Lang::Ko, &p);
    h.until("목록", |h| h.app.viewer().list().len() == 2);
    let named = |nodes: &[(egui::Role, String)], key: MsgKey| {
        let name = text(Lang::Ko, key);
        nodes.iter().any(|(_, l)| l == name)
    };
    // 이름 바꾸기(F2): 입력 칸(텍스트 입력 역할)·바꾸기·취소.
    h.frame_events(tap(egui::Key::F2, NONE));
    h.frame();
    let nodes = tree(&mut h);
    assert!(
        nodes
            .iter()
            .any(|(r, l)| *r == egui::Role::TextInput && l == text(Lang::Ko, MsgKey::RenameTitle)),
        "{nodes:?}"
    );
    for key in [MsgKey::ButtonRename, MsgKey::ButtonCancel] {
        assert!(named(&nodes, key), "{key:?}: {nodes:?}");
    }
    h.frame_events(tap(egui::Key::Escape, NONE));
    // 완전 삭제(Shift+Delete): 취소·완전 삭제 버튼.
    let shift = egui::Modifiers {
        shift: true,
        ..NONE
    };
    h.frame_events(tap(egui::Key::Delete, shift));
    h.frame();
    let nodes = tree(&mut h);
    for key in [MsgKey::CmdDeleteCancel, MsgKey::ButtonDeletePermanent] {
        assert!(named(&nodes, key), "{key:?}: {nodes:?}");
    }
    h.frame_events(tap(egui::Key::Escape, NONE));
    // 파일 관리 설정(Ctrl/Cmd+Shift+F): 보관함·편집기·닫기.
    let cmd_shift = egui::Modifiers {
        command: true,
        shift: true,
        ..NONE
    };
    h.frame_events(tap(egui::Key::F, cmd_shift));
    h.frame();
    let nodes = tree(&mut h);
    for key in [
        MsgKey::LibraryPick,
        MsgKey::EditorAdd,
        MsgKey::LibraryModeCopy,
        MsgKey::CmdGroupFiles,
        MsgKey::ButtonClose,
    ] {
        assert!(named(&nodes, key), "{key:?}: {nodes:?}");
    }
    h.frame_events(tap(egui::Key::Escape, NONE));
    // 북마크 목록(Ctrl/Cmd+Shift+B).
    h.frame_events(tap(egui::Key::B, cmd_shift));
    h.frame();
    let nodes = tree(&mut h);
    for key in [
        MsgKey::BookmarksTitle,
        MsgKey::BookmarksEmpty,
        MsgKey::ButtonClose,
    ] {
        assert!(named(&nodes, key), "{key:?}: {nodes:?}");
    }
    h.frame_events(tap(egui::Key::Escape, NONE));
    assert!(!h.app.viewer().file_settings_open() && h.app.viewer().bookmark_cursor().is_none());
}
