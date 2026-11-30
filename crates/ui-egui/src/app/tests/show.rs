//! 슬라이드쇼·키오스크 UI 시험(M14): 키·시계·진행 막대·접근성·설정 저장·화면 보호기 연결·키오스크의 모든 입구 차단.
//! 시간은 `app.skew`로 직접 흘린다(잠들지 않는다). 휴지통·`caffeinate`는 부르지 않는다(`keep_awake_start`는 기본 비어 있다).

use super::*;
use crate::cli::ShowArgs;
use tailview_core::slideshow::{Order, Run, SlideshowSettings};
use tailview_core::{Kind, Notice, Settings, load_settings};

const NONE: egui::Modifiers = egui::Modifiers::NONE;
const SHIFT: egui::Modifiers = egui::Modifiers {
    shift: true,
    ..NONE
};

fn numbered(dir: &Dir, n: usize) {
    for i in 0..n {
        dir.png(&format!("p{i:03}.png"), 8 + i as u32, 8);
    }
}

fn show_args(path: &Path, show: ShowArgs) -> Args {
    Args {
        open: Some(path.to_path_buf()),
        show,
        ..Args::default()
    }
}

fn kiosk_args(path: &Path) -> Args {
    show_args(
        path,
        ShowArgs {
            kiosk: true,
            ..ShowArgs::default()
        },
    )
}

impl Harness {
    /// 시계를 `secs`초 흘리고 한 프레임 돌린다.
    fn tick_secs(&mut self, secs: f32) {
        self.app.skew += Duration::from_secs_f32(secs);
        self.frame();
    }

    /// 지금 보는 파일 이름.
    fn name(&self) -> String {
        self.app.viewer().display_name().unwrap_or_default()
    }

    /// 새 장의 디코드가 끝날 때까지(시한 10초).
    fn settle(&mut self) {
        self.until("디코드 끝", |h| !h.app.is_busy());
        self.frame();
    }

    /// 조건이 참이 될 때까지(최대 10초) 프레임마다 시계를 `step`초씩 흘린다(재시도·감시가 시계를 따른다).
    fn until_skewing(&mut self, what: &str, step: f32, done: impl Fn(&Harness) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            self.app.skew += Duration::from_secs_f32(step);
            self.frame();
            if done(self) {
                return;
            }
            assert!(Instant::now() < deadline, "시간 초과: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// 목록이 갖춰지고 슬라이드쇼가 돌 때까지(키오스크·`--slideshow` 자동 시작 포함).
    fn until_playing(&mut self) {
        self.until("슬라이드쇼 재생", |h| {
            h.app.viewer().slideshow().is_playing() && h.app.viewer().list().len() > 1
        });
    }
}

// ---- 일반 슬라이드쇼 ----

#[test]
fn f5_starts_the_show_and_the_clock_moves_it_on_after_the_interval_and_f5_stops_it() {
    let d = Dir::new("show-basic");
    numbered(&d, 3);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    assert_eq!(h.name(), "p000.png");
    h.frame_events(tap(egui::Key::F5, NONE));
    assert!(h.app.viewer().slideshow().is_playing());
    h.frame(); // 준비된 장을 처음 본 틱
    h.tick_secs(2.0);
    assert_eq!(h.name(), "p000.png", "간격(3초) 전에는 그대로");
    h.tick_secs(1.5);
    h.settle();
    assert_eq!(h.name(), "p001.png");
    h.frame();
    h.tick_secs(3.5);
    h.settle();
    assert_eq!(h.name(), "p002.png");
    h.frame();
    h.tick_secs(3.5);
    h.settle();
    assert_eq!(h.name(), "p000.png", "끝에서 처음으로 돌아가 반복한다");
    h.frame_events(tap(egui::Key::F5, NONE));
    assert_eq!(h.app.viewer().slideshow().run_state(), Run::Stopped);
    h.tick_secs(30.0);
    assert_eq!(h.name(), "p000.png", "멈추면 넘기지 않는다");
}

#[test]
fn space_pauses_and_resumes_while_playing_and_still_pages_when_not() {
    let d = Dir::new("show-space");
    numbered(&d, 3);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    // 재생이 아닐 때 스페이스는 기존대로 다음 사진(한 장 보기, 맞춤)이다.
    h.frame_events(tap(egui::Key::Space, NONE));
    h.settle();
    assert_eq!(h.name(), "p001.png");
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    h.frame_events(tap(egui::Key::Space, NONE));
    assert_eq!(h.app.viewer().slideshow().run_state(), Run::Paused);
    h.tick_secs(600.0);
    assert_eq!(
        h.name(),
        "p001.png",
        "일시정지 중에는 몇 분이 지나도 그대로"
    );
    h.frame_events(tap(egui::Key::Space, NONE));
    assert_eq!(h.app.viewer().slideshow().run_state(), Run::Playing);
}

#[test]
fn digit_keys_pick_the_interval_only_while_the_show_runs_and_keep_their_other_meaning_otherwise() {
    let d = Dir::new("show-digits");
    numbered(&d, 3);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    // 재생 전: 숫자 키는 보기 처리(밝기·대비·감마 단계) 키 그대로다.
    let before = h.app.viewer().options().adjust;
    h.frame_events(tap(egui::Key::Num2, NONE));
    assert_ne!(h.app.viewer().options().adjust, before);
    assert_eq!(h.app.viewer().slideshow().settings().interval_tenths, 30);
    let adjusted = h.app.viewer().options().adjust;
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame_events(tap(egui::Key::Num7, NONE));
    assert_eq!(h.app.viewer().slideshow().settings().interval_tenths, 70);
    assert_eq!(
        h.app.viewer().options().adjust,
        adjusted,
        "보기 처리는 그대로"
    );
    // Shift+↑↓ 간격 늘리기·줄이기.
    h.frame_events(tap(egui::Key::ArrowDown, SHIFT));
    assert_eq!(h.app.viewer().slideshow().settings().interval_tenths, 65);
    h.frame_events(tap(egui::Key::ArrowUp, SHIFT));
    h.frame_events(tap(egui::Key::ArrowUp, SHIFT));
    assert_eq!(h.app.viewer().slideshow().settings().interval_tenths, 75);
}

#[test]
fn loop_order_progress_and_animation_keys_toggle_and_say_what_changed() {
    let d = Dir::new("show-toggles");
    numbered(&d, 2);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 2);
    h.frame_events(tap(egui::Key::L, SHIFT));
    assert!(!h.app.viewer().slideshow().settings().looping);
    h.frame_events(tap(egui::Key::O, SHIFT));
    assert_eq!(h.app.viewer().slideshow().settings().order, Order::Random);
    h.frame_events(tap(egui::Key::B, SHIFT));
    assert!(!h.app.viewer().slideshow().settings().show_progress);
    h.frame_events(tap(egui::Key::W, SHIFT));
    assert!(!h.app.viewer().slideshow().settings().wait_anim);
    h.frame();
    let msg = h.app.viewer().notice().unwrap().message(Lang::Ko);
    assert!(h.has_text(&msg), "{msg} / {:?}", h.texts);
    assert!(
        msg.contains("무작위") && msg.contains("한 번만") && msg.contains("꺼짐"),
        "{msg}"
    );
}

#[test]
fn the_progress_bar_fills_with_the_clock_and_shows_only_while_playing_with_the_setting_on() {
    let d = Dir::new("show-bar");
    numbered(&d, 3);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
    assert!(
        h.app.progress_bar_rects(canvas).is_none(),
        "멈춘 동안은 없다"
    );
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    h.tick_secs(1.5);
    let (bar, fill) = h.app.progress_bar_rects(canvas).expect("재생 중 진행 막대");
    assert!(
        (bar.height() - 3.0).abs() < 0.01 && (bar.max.y - canvas.max.y).abs() < 0.01,
        "화면 아래 얇은 줄"
    );
    assert!((bar.width() - SIZE.x).abs() < 0.01);
    let ratio = fill.width() / bar.width();
    assert!((0.45..=0.6).contains(&ratio), "1.5/3초쯤 찼다: {ratio}");
    // 일시정지: 막대는 사라지고 일시정지 표시가 나온다.
    h.frame_events(tap(egui::Key::Space, NONE));
    assert!(h.app.progress_bar_rects(canvas).is_none());
    let icon = h.app.pause_icon_rect(canvas).expect("일시정지 표시");
    assert!(icon.max.x < canvas.max.x && icon.min.y > canvas.min.y);
    h.frame_events(tap(egui::Key::Space, NONE));
    assert!(h.app.pause_icon_rect(canvas).is_none());
    // 설정으로 끈다.
    h.frame_events(tap(egui::Key::B, SHIFT));
    assert!(h.app.progress_bar_rects(canvas).is_none());
    h.frame();
}

#[test]
fn the_status_line_and_the_screen_reader_label_say_what_the_show_is_doing() {
    let d = Dir::new("show-a11y");
    numbered(&d, 3);
    for lang in [Lang::Ko, Lang::En] {
        let mut h = Harness::open(lang, &d.0);
        h.until("목록", |h| h.app.viewer().list().len() == 3);
        h.frame_events(tap(egui::Key::F5, NONE));
        h.frame();
        let want = tr(lang, MsgKey::ShowPlaying, &[("interval", "3")]);
        assert!(
            h.texts.iter().any(|t| t.contains(&want)),
            "상태 줄: {want} / {:?}",
            h.texts
        );
        let nodes = a11y::tree(&mut h);
        assert!(
            nodes
                .iter()
                .any(|(r, l)| *r == egui::Role::Image && l.contains(&want)),
            "{want} / {nodes:?}"
        );
        h.frame_events(tap(egui::Key::Space, NONE));
        let paused = tr(lang, MsgKey::ShowPaused, &[("interval", "3")]);
        let nodes = a11y::tree(&mut h);
        assert!(
            nodes
                .iter()
                .any(|(r, l)| *r == egui::Role::Image && l.contains(&paused)),
            "{paused} / {nodes:?}"
        );
    }
}

#[test]
fn a_minimized_window_pauses_the_show_and_coming_back_resumes_it() {
    let d = Dir::new("show-min");
    numbered(&d, 3);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    let minimized = |on: bool| {
        let mut input = egui::RawInput::default();
        let info = egui::ViewportInfo {
            minimized: Some(on),
            ..Default::default()
        };
        input.viewports.insert(egui::ViewportId::ROOT, info);
        input
    };
    h.app.skew += Duration::from_secs(1);
    h.frame_with(minimized(true));
    h.app.skew += Duration::from_secs(1000);
    h.frame_with(minimized(true));
    assert_eq!(h.name(), "p000.png", "가려진 동안은 넘기지 않는다");
    h.frame_with(minimized(false));
    h.tick_secs(1.0);
    assert_eq!(h.name(), "p000.png");
    h.tick_secs(2.5);
    h.settle();
    assert_eq!(h.name(), "p001.png", "돌아오면 이어서 잰다");
}

#[test]
fn the_screen_saver_is_held_only_while_playing_and_only_when_the_product_path_asks_for_it() {
    use std::sync::atomic::{AtomicU32, Ordering};
    static STARTS: AtomicU32 = AtomicU32::new(0);
    fn fake() -> tailview_core::convert::KeepAwake {
        STARTS.fetch_add(1, Ordering::SeqCst);
        tailview_core::convert::KeepAwake::default()
    }
    let d = Dir::new("show-awake");
    numbered(&d, 2);
    // 기본(시험)은 막지 않는다: 진짜 caffeinate를 띄우지 않는다.
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 2);
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    assert!(!h.app.keeping_awake());
    h.frame_events(tap(egui::Key::F5, NONE));
    // 제품 경로처럼 시작 함수를 꽂으면 재생 중에만 막는다.
    h.app.keep_awake_start = Some(fake);
    h.frame();
    assert!(!h.app.keeping_awake(), "멈춰 있으면 막지 않는다");
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    assert!(h.app.keeping_awake());
    assert_eq!(STARTS.load(Ordering::SeqCst), 1);
    h.frame();
    assert_eq!(
        STARTS.load(Ordering::SeqCst),
        1,
        "프레임마다 다시 시작하지 않는다"
    );
    h.frame_events(tap(egui::Key::Space, NONE));
    h.frame();
    assert!(!h.app.keeping_awake(), "일시정지하면 푼다");
    h.frame_events(tap(egui::Key::Space, NONE));
    h.frame();
    assert!(h.app.keeping_awake());
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    assert!(!h.app.keeping_awake(), "멈추면 푼다");
}

// ---- 설정 ----

#[test]
fn changing_the_slideshow_settings_saves_them_and_the_command_line_override_is_not_saved() {
    let data = Dir::new("show-save-data");
    let store = Dir::new("show-save-store");
    numbered(&data, 3);
    let ctx = egui::Context::default();
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        show_args(
            &data.0,
            ShowArgs {
                slideshow: true,
                interval_tenths: Some(55),
                random: true,
                ..ShowArgs::default()
            },
        ),
        Instant::now(),
        Settings::default(),
        Some(store.0.clone()),
    );
    app.save_delay = Duration::ZERO;
    let mut h = Harness::from_app(ctx, app);
    h.until_playing();
    // 명령줄 값으로 도는 중이다.
    assert_eq!(h.app.viewer().slideshow().settings().interval_tenths, 55);
    assert_eq!(h.app.viewer().slideshow().settings().order, Order::Random);
    for _ in 0..4 {
        h.frame();
    }
    let saved = load_settings(&store.0).slideshow;
    assert_eq!(
        saved,
        SlideshowSettings::default(),
        "명령줄 값은 저장하지 않는다"
    );
    // 사용자가 직접 바꾸면 저장된다.
    h.frame_events(tap(egui::Key::Num8, NONE));
    h.frame();
    h.frame();
    assert_eq!(load_settings(&store.0).slideshow.interval_tenths, 80);
}

// ---- 키오스크 ----

#[test]
fn the_kiosk_goes_fullscreen_borderless_hides_the_cursor_and_starts_the_show_by_itself() {
    let d = Dir::new("kiosk-start");
    numbered(&d, 3);
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.frame();
    assert_eq!(h.fullscreen_cmd, Some(true), "창이 뜨면 전체 화면");
    assert!(
        h.commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::Decorations(false))),
        "테두리 없음: {:?}",
        h.commands
    );
    h.until_playing();
    assert!(h.app.is_kiosk() && h.app.viewer().kiosk_active());
    assert!(h.app.viewer().fullscreen().is_active());
    h.frame();
    assert_eq!(h.cursor, egui::CursorIcon::None, "커서는 늘 숨긴다");
    // 컨트롤 바·상태 줄·진행 막대·배너 없음: 그려지는 글자가 하나도 없다.
    assert!(h.texts.is_empty(), "{:?}", h.texts);
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
    assert!(h.app.progress_bar_rects(canvas).is_none());
    assert!(!h.app.viewer().options().zoom_controls && !h.app.viewer().options().thumb_strip);
    assert!(
        h.app.viewer().options().watch_folder,
        "새 파일이 생기면 반영한다"
    );
    // 시간이 흐르면 스스로 넘어간다.
    let first = h.name();
    h.tick_secs(3.5);
    h.settle();
    assert_ne!(h.name(), first);
}

#[test]
fn every_blocked_command_is_refused_from_keys_run_and_drops_in_the_kiosk() {
    let data = Dir::new("kiosk-block");
    let other = Dir::new("kiosk-block-other");
    numbered(&data, 3);
    other.png("zzz.png", 30, 30);
    let mut h = Harness::new(Lang::Ko, kiosk_args(&data.0));
    h.until_playing();
    h.settle();
    let source = h.app.viewer().source().cloned();
    let list_len = h.app.viewer().list().len();
    let cmd = egui::Modifiers::COMMAND;
    let cmd_shift = egui::Modifiers { shift: true, ..cmd };
    // 키: 열기·닫기·끝내기·도움말·삭제·이름 바꾸기·복사·저장·일괄 변환·전체 화면·북마크·정보·완전 삭제·편집기.
    let keys: Vec<(egui::Key, egui::Modifiers)> = vec![
        (egui::Key::O, cmd),
        (egui::Key::W, cmd),
        (egui::Key::Q, cmd),
        (egui::Key::F1, NONE),
        (egui::Key::Delete, NONE),
        (egui::Key::Delete, SHIFT),
        (egui::Key::F2, NONE),
        (egui::Key::C, cmd),
        (egui::Key::S, cmd_shift),
        (egui::Key::E, cmd_shift),
        (egui::Key::F, NONE),
        (egui::Key::F11, NONE),
        (egui::Key::D, cmd),
        (egui::Key::I, NONE),
        (
            egui::Key::Num1,
            egui::Modifiers {
                alt: true,
                shift: true,
                ..NONE
            },
        ),
        (egui::Key::F5, NONE),
        (egui::Key::Num5, NONE),
        (egui::Key::T, NONE),
        (egui::Key::Plus, NONE),
    ];
    for (key, mods) in keys {
        h.frame_events(tap(key, mods));
        h.frame();
        assert!(!h.closed, "{key:?} {mods:?}: 키오스크가 이 키로 닫혔다");
        assert!(!h.app.viewer().help_open(), "{key:?}");
        assert!(h.app.viewer().pending_delete().is_none(), "{key:?}");
        assert!(!h.app.viewer().convert_open(), "{key:?}");
        assert!(h.app.viewer().fullscreen().is_active(), "{key:?}");
        assert!(h.app.viewer().slideshow().is_playing(), "{key:?}");
        assert_eq!(
            h.app.viewer().slideshow().settings().interval_tenths,
            30,
            "{key:?}"
        );
    }
    assert_eq!(h.app.viewer().list().len(), list_len);
    // `run`(메뉴·제어 채널이 쓰는 길)도 같은 허용 목록이다.
    for c in [
        Command::Quit,
        Command::Close,
        Command::OpenDialog,
        Command::Open(other.0.join("zzz.png")),
        Command::Delete,
        Command::DeletePermanent,
        Command::Rename,
        Command::ConvertOpen,
        Command::ExitFullscreen,
        Command::ToggleFullscreen,
        Command::HelpToggle,
        Command::ToggleSlideshow,
        Command::CopyFile,
        Command::SaveVisible,
        Command::OpenEditor(0),
        Command::LibrarySend(0),
    ] {
        h.app.run(c.clone());
        h.frame();
        assert!(!h.closed, "{c:?}");
    }
    assert_eq!(h.dialog_requests(), 0);
    assert_eq!(
        h.app.viewer().source().cloned(),
        source,
        "아무것도 바뀌지 않았다"
    );
    // 끌어다 놓기: 허용 목록이 열기 전에 막으므로 해석 작업이 시작조차 되지 않는다(비동기 일을 기다리지 않아도 결정적이다).
    for paths in [
        vec![other.0.join("zzz.png")],
        vec![other.0.join("zzz.png"), data.0.join("p000.png")],
    ] {
        let input = nav::drop_event(&paths, NONE);
        h.frame_with(input);
        assert!(!h.app.is_busy(), "해석이 시작되지 않았다");
        assert!(h.app.dropping.is_none(), "놓기 준비가 시작되지 않았다");
        for _ in 0..3 {
            h.frame();
            assert!(!h.app.is_busy() && h.app.dropping.is_none());
        }
    }
    assert!(
        h.app
            .viewer()
            .list()
            .entries()
            .iter()
            .all(|e| e.display_name != "zzz.png")
    );
    // 열기 입구도 같다: 대화상자 쪽 `open_path`는 허용 목록에서 막힌다.
    h.app.open_path(other.0.join("zzz.png"));
    assert!(!h.app.is_busy(), "open_path가 해석을 시작하지 않는다");
    assert_eq!(h.app.viewer().source().cloned(), source);
}

impl Harness {
    fn dialog_requests(&self) -> u32 {
        self.app.dialog_requests
    }
}

#[test]
fn the_exit_keys_end_the_kiosk_and_nothing_else_does() {
    let d = Dir::new("kiosk-exit");
    numbered(&d, 2);
    // Ctrl+Shift+Q (macOS는 Cmd+Shift+Q: OS 로그아웃 키라 앱에 오지 않으므로 Alt+Shift+Q도 같은 일을 한다).
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until_playing();
    h.frame_events(tap(
        egui::Key::Q,
        egui::Modifiers {
            shift: true,
            ..egui::Modifiers::COMMAND
        },
    ));
    assert!(h.closed, "Ctrl+Shift+Q로 끝난다");
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until_playing();
    h.frame_events(tap(
        egui::Key::Q,
        egui::Modifiers {
            shift: true,
            alt: true,
            ..NONE
        },
    ));
    assert!(h.closed, "Alt+Shift+Q(macOS의 보조 종료 키)로 끝난다");
    // 그냥 Q·Shift+Q·Alt+Q는 끝내지 않는다.
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until_playing();
    for mods in [NONE, SHIFT, egui::Modifiers { alt: true, ..NONE }] {
        h.frame_events(tap(egui::Key::Q, mods));
        assert!(!h.closed, "{mods:?}");
    }
    // Esc를 2초 길게: 1.9초는 아니고 2초 넘으면 끝난다. 떼면 처음부터(시계는 `skew`만 가므로 실제 시간이 새지 않는다).
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until_playing();
    h.frame_events(vec![key_event(egui::Key::Escape, NONE, true)]);
    h.tick_secs(1.9);
    assert!(!h.closed);
    h.frame_events(vec![key_event(egui::Key::Escape, NONE, false)]);
    h.tick_secs(5.0);
    assert!(!h.closed, "떼면 처음부터");
    h.frame_events(vec![key_event(egui::Key::Escape, NONE, true)]);
    h.tick_secs(1.0);
    assert!(!h.closed);
    h.tick_secs(1.2);
    assert!(h.closed, "2초 넘게 누르면 끝난다");
    // 일반 실행에서는 Ctrl+Shift+Q도 Esc 길게도 아무 일 없다.
    let mut n = Harness::open(Lang::Ko, &d.0);
    n.frame_events(tap(
        egui::Key::Q,
        egui::Modifiers {
            shift: true,
            ..egui::Modifiers::COMMAND
        },
    ));
    n.frame_events(vec![key_event(egui::Key::Escape, NONE, true)]);
    n.tick_secs(10.0);
    assert!(!n.closed);
}

#[test]
fn space_pauses_in_the_kiosk_and_the_pause_mark_is_visible() {
    let d = Dir::new("kiosk-pause");
    numbered(&d, 3);
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until_playing();
    h.settle();
    let name = h.name();
    h.frame_events(tap(egui::Key::Space, NONE));
    assert_eq!(h.app.viewer().slideshow().run_state(), Run::Paused);
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
    assert!(h.app.pause_icon_rect(canvas).is_some());
    h.tick_secs(300.0);
    assert_eq!(h.name(), name);
    h.frame_events(tap(egui::Key::Space, NONE));
    assert!(h.app.viewer().slideshow().is_playing());
}

#[test]
fn an_empty_folder_shows_a_blank_screen_and_the_show_starts_when_a_picture_appears() {
    let d = Dir::new("kiosk-empty");
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until("처음 열기 실패", |h| {
        !h.app.is_busy() && h.app.viewer().source().is_some() && h.app.viewer().error().is_some()
    });
    for _ in 0..3 {
        h.frame();
    }
    // 오류 배너·안내·열기 버튼 없이 빈 화면.
    assert!(h.texts.is_empty(), "{:?}", h.texts);
    assert!(h.app.viewer().image().is_none() && !h.closed);
    assert!(!h.app.viewer().slideshow().is_playing());
    // 몇 번 다시 훑어도 계속 기다린다(대화상자·종료 없음).
    for _ in 0..3 {
        h.tick_secs(3.5);
        h.until("재시도 끝", |h| !h.app.is_busy());
    }
    assert_eq!(h.dialog_requests(), 0);
    assert!(!h.closed);
    // 새 이미지가 생기면 자동 반영되어 슬라이드쇼가 시작한다.
    d.png("new.png", 12, 9);
    h.until_skewing("이미지가 뜸", 4.0, |h| {
        h.app.viewer().image().is_some()
    });
    h.until("슬라이드쇼 시작", |h| {
        h.app.viewer().slideshow().is_playing()
    });
    assert_eq!(h.name(), "new.png");
    assert!(h.texts.is_empty(), "{:?}", h.texts);
}

#[test]
fn the_folder_being_emptied_while_running_leaves_a_blank_screen_not_a_stop() {
    let d = Dir::new("kiosk-emptied");
    let a = d.png("a.png", 10, 10);
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until("재생", |h| h.app.viewer().slideshow().is_playing());
    std::fs::remove_file(&a).unwrap();
    h.until_skewing("비워짐 반영", 4.0, |h| {
        h.app.viewer().image().is_none() && h.app.viewer().list().is_empty()
    });
    assert!(!h.closed && h.texts.is_empty(), "{:?}", h.texts);
    d.png("b.png", 11, 11);
    h.until_skewing("다시 표시", 4.0, |h| h.app.viewer().image().is_some());
    assert_eq!(h.name(), "b.png");
}

#[test]
fn damaged_files_are_skipped_without_a_banner_and_an_all_damaged_folder_just_waits() {
    let d = Dir::new("kiosk-bad");
    d.write("a_bad.png", b"\x89PNG\r\n\x1a\nnope");
    d.write("b_bad.png", b"not an image at all");
    d.png("c_good.png", 9, 9);
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until("좋은 장에 도착", |h| {
        h.app.viewer().image().is_some() && h.app.viewer().error().is_none()
    });
    assert_eq!(h.name(), "c_good.png");
    assert!(h.texts.is_empty(), "배너 없음: {:?}", h.texts);
    // 전부 손상인 폴더: 멈추거나 죽지 않고(연속 건너뜀 상한 뒤 대기) 빈 화면이다.
    let all = Dir::new("kiosk-all-bad");
    for i in 0..4 {
        all.write(&format!("bad{i}.png"), b"\x89PNG\r\n\x1a\ngarbage");
    }
    let mut h = Harness::new(Lang::Ko, kiosk_args(&all.0));
    // 처음 열기가 실패로 끝날 때까지 기다린 뒤, 프레임마다 "상태가 늘 이렇다"를 단정한다(짧은 고정 대기로 "안 일어남"을 재지 않는다).
    h.until("처음 열기가 끝남", |h| {
        !h.app.is_busy() && h.app.viewer().source().is_some() && h.app.viewer().error().is_some()
    });
    for _ in 0..60 {
        h.frame();
        assert!(!h.closed && h.app.viewer().image().is_none());
        assert!(h.texts.is_empty(), "{:?}", h.texts);
        assert!(h.app.viewer().slideshow().is_active());
    }
}

#[test]
fn the_kiosk_never_writes_the_settings_file_even_after_the_pictures_change() {
    let data = Dir::new("kiosk-nosave-data");
    let store = Dir::new("kiosk-nosave-store");
    numbered(&data, 3);
    let ctx = egui::Context::default();
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        kiosk_args(&data.0),
        Instant::now(),
        Settings::default(),
        Some(store.0.clone()),
    );
    app.save_delay = Duration::ZERO;
    let mut h = Harness::from_app(ctx, app);
    h.until_playing();
    for _ in 0..3 {
        h.tick_secs(3.5);
        h.settle();
    }
    h.frame_events(tap(egui::Key::Space, NONE));
    h.app.save_settings_now();
    assert_eq!(h.app.settings_saves(), 0);
    assert_eq!(
        std::fs::read_dir(&store.0).unwrap().count(),
        0,
        "설정 폴더에 아무것도 쓰지 않았다"
    );
}

#[test]
fn a_window_close_request_is_cancelled_in_the_kiosk_unless_the_exit_key_asked() {
    let d = Dir::new("kiosk-close");
    numbered(&d, 2);
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until_playing();
    let close = || {
        let mut input = egui::RawInput::default();
        let info = egui::ViewportInfo {
            events: vec![egui::ViewportEvent::Close],
            ..Default::default()
        };
        input.viewports.insert(egui::ViewportId::ROOT, info);
        input
    };
    h.frame_with(close());
    assert!(
        h.commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::CancelClose)),
        "{:?}",
        h.commands
    );
    // 일반 실행은 닫기 요청을 막지 않는다.
    let mut n = Harness::open(Lang::Ko, &d.0);
    n.frame_with(close());
    assert!(
        !n.commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::CancelClose))
    );
}

#[test]
fn thousands_of_slides_in_the_kiosk_keep_memory_within_the_cache_budget() {
    let d = Dir::new("kiosk-soak");
    numbered(&d, 12);
    let ctx = egui::Context::default();
    let settings = Settings {
        cache_bytes: 128 * 1024 * 1024,
        ..Settings::default()
    };
    let limit = settings.cache_bytes;
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        show_args(
            &d.0,
            ShowArgs {
                kiosk: true,
                interval_tenths: Some(1),
                random: true,
                ..ShowArgs::default()
            },
        ),
        Instant::now(),
        settings,
        None,
    );
    app.save_delay = Duration::ZERO;
    let mut h = Harness::from_app(ctx, app);
    h.until_playing();
    let mut shown = std::collections::HashSet::new();
    for _ in 0..400 {
        h.tick_secs(0.2);
        h.until("디코드 끝", |h| !h.app.is_busy());
        shown.insert(h.name());
        assert!(h.app.budget().used(Kind::Cache) <= limit);
        assert!(h.app.viewer().cache_len() <= 12);
        assert!(
            h.app.budget().used(Kind::Gpu) <= limit,
            "GPU 예약이 쌓이지 않는다"
        );
    }
    assert_eq!(shown.len(), 12, "12장을 모두 돌았다");
}

#[test]
fn the_notice_for_a_finished_show_is_shown_in_a_normal_window_but_never_in_the_kiosk() {
    let d = Dir::new("show-ended");
    numbered(&d, 2);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 2);
    h.frame_events(tap(egui::Key::L, SHIFT)); // 반복 끄기
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    h.tick_secs(3.5);
    h.settle();
    h.tick_secs(3.5);
    h.settle();
    h.frame();
    assert_eq!(h.app.viewer().slideshow().run_state(), Run::Stopped);
    assert_eq!(
        h.app.viewer().notice().copied(),
        Some(Notice::SlideshowEnded)
    );
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::ShowEnded)),
        "{:?}",
        h.texts
    );
}

#[cfg(feature = "control")]
#[test]
fn the_control_channel_goes_through_the_same_kiosk_allow_list() {
    use crate::control::protocol::{Request, parse_request};
    let d = Dir::new("kiosk-control");
    numbered(&d, 2);
    let kiosk = Harness::new(Lang::Ko, kiosk_args(&d.0));
    let plain = Harness::new(Lang::Ko, Args::default());
    let req = |line: &str| parse_request(line.as_bytes()).unwrap();
    for line in [
        r#"{"cmd":"file.open","arg":"/x/other.png"}"#,
        r#"{"cmd":"view.zoom_in"}"#,
        r#"{"cmd":"view.fit"}"#,
    ] {
        // 이 줄들은 원격 허용 목록에는 있는 명령이다(제어 채널의 기본 규칙). 키오스크가 한 번 더 거른다.
        if let Ok(r) = parse_request(line.as_bytes()) {
            assert!(kiosk.app.kiosk_refuses(&r), "{line}");
            assert!(!plain.app.kiosk_refuses(&r), "{line}");
        }
    }
    // 허용 목록에 있는 이동은 통과, 일괄 변환 요청은 모두 거부, 상태·스크린샷은 읽기라 통과.
    assert!(!kiosk.app.kiosk_refuses(&req(r#"{"cmd":"nav.next"}"#)));
    for r in [
        Request::ConvertSet("format=png".into()),
        Request::ConvertStart,
        Request::ConvertCancel,
    ] {
        assert!(kiosk.app.kiosk_refuses(&r));
        assert!(!plain.app.kiosk_refuses(&r));
    }
    assert!(!kiosk.app.kiosk_refuses(&Request::State));
    assert!(!kiosk.app.kiosk_refuses(&Request::Screenshot));
}

// ---- 다음 깨우기·막대 주기·단일 진실·설정 저장·키오스크 입구 (M14 수정 2회차) ----

impl Harness {
    /// 모든 장이 미리 디코드돼 캐시에 들어갈 때까지(다음 장이 동기로 채워지는 경로를 만든다).
    fn until_cached(&mut self, n: usize) {
        self.until("캐시에 모두", |h| h.app.viewer().cache_len() >= n);
    }
}

#[test]
fn right_after_a_hand_off_to_a_cached_slide_the_next_frame_is_scheduled_with_or_without_the_bar() {
    for bar in [true, false] {
        let d = Dir::new("show-wake");
        numbered(&d, 3);
        let mut h = Harness::open(Lang::Ko, &d.0);
        h.until("목록", |h| h.app.viewer().list().len() == 3);
        if !bar {
            h.frame_events(tap(egui::Key::B, SHIFT));
        }
        h.frame_events(tap(egui::Key::F5, NONE));
        h.until_cached(3);
        h.frame();
        // 간격이 지나 넘긴다: 다음 장은 캐시에 있어 이 프레임 안에서 바로 채워진다(디코드가 깨울 일이 없다).
        h.tick_secs(3.5);
        assert_eq!(h.name(), "p001.png", "bar={bar}");
        assert!(!h.app.viewer().is_loading(), "캐시 적중 경로 bar={bar}");
        // 다른 요청(디코드 알림 등)이 가릴 수 있으니 타이머 자신의 다음 깨우기도 직접 본다.
        assert!(
            h.app.viewer().slideshow_due().is_some(),
            "넘긴 직후 다음 깨우기 bar={bar}"
        );
        assert!(
            h.repaint_after <= Duration::from_millis(200),
            "넘긴 직후 다음 프레임이 예약돼야 한다(bar={bar}): {:?}",
            h.repaint_after
        );
        // 그 프레임이 오면 다시 세기 시작하고, 다음 만기에 맞춰 깨운다.
        h.frame();
        assert!(
            h.repaint_after < Duration::from_secs(4),
            "{:?}",
            h.repaint_after
        );
        h.tick_secs(3.5);
        assert_eq!(h.name(), "p002.png", "bar={bar}");
        assert!(
            h.repaint_after <= Duration::from_millis(200),
            "{:?}",
            h.repaint_after
        );
    }
}

#[test]
fn the_frame_that_resumes_or_starts_the_show_schedules_the_next_one_by_itself() {
    let d = Dir::new("show-wake-resume");
    numbered(&d, 3);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    h.frame_events(tap(egui::Key::B, SHIFT)); // 막대 없이도
    h.frame_events(tap(egui::Key::F5, NONE));
    assert!(
        h.repaint_after <= Duration::from_millis(200),
        "시작 키를 누른 프레임: {:?}",
        h.repaint_after
    );
    h.frame();
    h.frame_events(tap(egui::Key::Space, NONE));
    assert_eq!(h.app.viewer().slideshow().run_state(), Run::Paused);
    h.frame_events(tap(egui::Key::Space, NONE));
    assert!(h.app.viewer().slideshow().is_playing());
    assert!(
        h.app.viewer().slideshow_due().is_some(),
        "재개 직후 다음 깨우기"
    );
    assert!(
        h.repaint_after <= Duration::from_millis(200),
        "재개 키를 누른 프레임: {:?}",
        h.repaint_after
    );
}

#[test]
fn a_single_image_loop_keeps_waking_up_without_input() {
    let d = Dir::new("show-wake-one");
    numbered(&d, 1);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 1);
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    for _ in 0..3 {
        h.tick_secs(3.5);
        assert!(
            h.repaint_after <= Duration::from_millis(200),
            "{:?}",
            h.repaint_after
        );
        h.frame();
    }
    assert!(h.app.viewer().slideshow().is_playing());
}

#[test]
fn the_progress_bar_repaints_at_most_ten_times_a_second_and_slower_for_long_intervals() {
    use crate::app::show::bar_period;
    let ms = Duration::from_millis;
    assert_eq!(bar_period(Duration::from_secs(3), 1920.0), ms(100));
    assert_eq!(bar_period(Duration::from_millis(100), 1920.0), ms(100));
    // 긴 간격: 막대가 1픽셀 자라는 시간(600초 / 1920 px = 312.5 ms)이 더 길다.
    let long = bar_period(Duration::from_secs(600), 1920.0);
    assert!((ms(312)..=ms(313)).contains(&long), "{long:?}");
    // 폭이 0·NaN이어도 패닉하지 않고 합리적인 상한 안이다.
    for w in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        let p = bar_period(Duration::from_secs(600), w);
        assert!(p >= ms(100) && p <= Duration::from_secs(60), "{w}: {p:?}");
    }
    // 실제 앱: 막대가 있어도 재생 중 깨우는 간격은 100 ms 미만으로 내려가지 않고(예약 값을 직접 본다: 디코드 알림 같은 다른
    // 요청이 프레임 출력의 지연을 0으로 덮을 수 있다), 막대를 끄면 다음 만기까지 푹 쉰다.
    let d = Dir::new("show-bar-period");
    numbered(&d, 3);
    let mut h = Harness::open(Lang::Ko, &d.0);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    h.frame_events(tap(egui::Key::F5, NONE));
    h.frame();
    h.tick_secs(0.5);
    assert_eq!(h.app.show_wake(SIZE.x), Some(ms(100)));
    h.frame_events(tap(egui::Key::B, SHIFT));
    let wake = h.app.show_wake(SIZE.x).unwrap();
    assert!(wake > ms(2000) && wake <= ms(2500), "{wake:?}");
    h.frame_events(tap(egui::Key::Space, NONE));
    assert_eq!(
        h.app.show_wake(SIZE.x),
        None,
        "일시정지 중에는 깨울 것이 없다"
    );
}

#[test]
fn the_kiosk_state_has_one_source_of_truth_in_the_core() {
    // 코어만 키오스크로 바꿔도(앱의 별도 표시 없이) UI의 잠금이 모두 따라온다: 열기 단추·최근 폴더 없음, Esc 길게로 종료.
    let d = Dir::new("kiosk-truth");
    numbered(&d, 2);
    let ctx = egui::Context::default();
    let settings = Settings {
        recent: vec![d.0.clone()],
        ..Settings::default()
    };
    let app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        Args::default(),
        Instant::now(),
        settings,
        None,
    );
    let mut h = Harness::from_app(ctx, app);
    h.frame();
    assert!(!h.app.is_kiosk());
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::CmdOpenDialog)),
        "일반 실행: 열기 단추 {:?}",
        h.texts
    );
    h.app.viewer.set_kiosk(true);
    h.frame();
    assert!(h.app.is_kiosk());
    assert!(
        h.texts.is_empty(),
        "열기 단추·최근 폴더가 그려지지 않는다: {:?}",
        h.texts
    );
    assert_eq!(h.cursor, egui::CursorIcon::None);
    h.frame_events(vec![key_event(egui::Key::Escape, NONE, true)]);
    h.tick_secs(1.0);
    assert!(!h.closed);
    h.tick_secs(1.2);
    assert!(h.closed, "코어만 키오스크여도 Esc 길게가 종료 키다");
}

#[test]
fn every_open_entry_is_refused_in_the_kiosk_including_the_trusted_looking_ones() {
    let d = Dir::new("kiosk-open-entries");
    let other = Dir::new("kiosk-open-entries-other");
    numbered(&d, 2);
    let target = other.png("zzz.png", 30, 30);
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until_playing();
    let source = h.app.viewer().source().cloned();
    // 사용자 쪽 입구: 최근 폴더·제어 채널·붙여넣기 열기가 부르는 `open_path`.
    h.app.open_path(target.clone());
    h.app.open_path(other.0.clone());
    assert!(!h.app.is_busy());
    // 코어가 효과로 돌려준 `OpenPath`도 같은 입구를 지난다.
    h.app
        .apply(vec![tailview_core::Effect::OpenPath(target.clone())]);
    assert!(!h.app.is_busy());
    for _ in 0..3 {
        h.frame();
    }
    assert_eq!(h.app.viewer().source().cloned(), source);
    // 앱이 스스로 하는 일(신뢰 입구)은 된다.
    h.app.open_path_trusted(target);
    h.until("신뢰 입구로 열림", |h| {
        h.app.viewer().display_name().as_deref() == Some("zzz.png")
    });
}

#[test]
fn a_command_line_override_is_not_saved_when_the_user_changes_a_different_setting() {
    let data = Dir::new("show-save2-data");
    let store = Dir::new("show-save2-store");
    numbered(&data, 3);
    let stored = Settings {
        slideshow: SlideshowSettings {
            interval_tenths: 75,
            ..SlideshowSettings::default()
        },
        ..Settings::default()
    };
    let ctx = egui::Context::default();
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        show_args(
            &data.0,
            ShowArgs {
                slideshow: true,
                interval_tenths: Some(10),
                random: true,
                ..ShowArgs::default()
            },
        ),
        Instant::now(),
        stored,
        Some(store.0.clone()),
    );
    app.save_delay = Duration::ZERO;
    let mut h = Harness::from_app(ctx, app);
    h.until_playing();
    // 사용자가 다른 슬라이드쇼 설정(애니메이션 대기)만 바꾼다: 저장된 값은 그것뿐이어야 한다.
    h.frame_events(tap(egui::Key::W, SHIFT));
    h.frame();
    h.frame();
    h.app.save_settings_now();
    let saved = load_settings(&store.0).slideshow;
    assert!(!saved.wait_anim, "바꾼 값은 저장된다");
    assert_eq!(saved.interval_tenths, 75, "명령줄 간격이 저장되지 않았다");
    assert_eq!(
        saved.order,
        Order::Sequential,
        "명령줄 순서가 저장되지 않았다"
    );
    // 이번 실행의 화면은 명령줄 값 그대로다.
    assert_eq!(h.app.viewer().slideshow().settings().interval_tenths, 10);
    assert_eq!(h.app.viewer().slideshow().settings().order, Order::Random);
}

#[test]
fn through_the_ui_run_path_exactly_the_six_table_commands_work_in_the_kiosk_and_all_others_change_nothing()
 {
    use tailview_core::COMMANDS;
    const ALLOWED: [&str; 6] = [
        "kiosk.quit",
        "show.pause",
        "nav.next",
        "nav.prev",
        "nav.first",
        "nav.last",
    ];
    let d = Dir::new("kiosk-every-command");
    numbered(&d, 3);
    let mut h = Harness::new(Lang::Ko, kiosk_args(&d.0));
    h.until_playing();
    h.settle();
    let snapshot = |h: &Harness| {
        let v = h.app.viewer();
        (
            v.source().cloned(),
            v.list().len(),
            *v.slideshow().settings(),
            v.slideshow().run_state(),
            v.fullscreen().is_active(),
            format!("{:?}", v.options()),
            v.help_open(),
            v.pending_delete().is_some(),
            v.convert_open(),
            v.notice().is_some() || v.error().is_some(),
            h.dialog_requests(),
        )
    };
    let before = snapshot(&h);
    let (mut blocked, mut allowed) = (0, 0);
    for d in COMMANDS {
        let command = (d.build)();
        if ALLOWED.contains(&command.id().as_str()) {
            assert!(h.app.viewer().kiosk_allows(&command), "{:?}", d.id);
            allowed += 1;
            continue;
        }
        assert!(!h.app.viewer().kiosk_allows(&command), "{:?}", d.id);
        h.app.run(command);
        assert!(!h.closed, "{:?}", d.id);
        assert_eq!(
            snapshot(&h),
            before,
            "{:?}가 키오스크에서 무언가를 바꿨다",
            d.id
        );
        blocked += 1;
    }
    h.frame();
    assert!(!h.closed && snapshot(&h) == before);
    assert_eq!(allowed, ALLOWED.len(), "허용 행은 정확히 6개");
    assert_eq!(blocked + allowed, COMMANDS.len());
    // 허용된 것은 실제로 돈다: 일시정지는 상태를 바꾸고, 끝내기는 창을 닫는다.
    h.app.run(Command::SlideshowPause);
    assert_eq!(h.app.viewer().slideshow().run_state(), Run::Paused);
    h.app.run(Command::KioskQuit);
    h.frame();
    assert!(h.closed);
}
