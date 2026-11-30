//! 헤드리스 앱 시험: GPU·창 없이 egui 프레임을 직접 돌려 입력→명령→상태→화면 문구를 확인한다.

use super::*;
use crate::cli::Args;
use crate::renderer::UploadError;
use image::{ImageFormat, RgbaImage};
use std::io::Cursor;
use std::path::Path;
use std::time::Duration;
use tailview_core::{ErrorKind, Orientation, ZoomMode, tr};

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!("tailview-ui-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }
    fn png(&self, name: &str, w: u32, h: u32) -> PathBuf {
        let mut out = Vec::new();
        RgbaImage::from_pixel(w, h, image::Rgba([10, 200, 30, 255]))
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        self.write(name, &out)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const SIZE: egui::Vec2 = egui::vec2(800.0, 600.0);

struct Harness {
    ctx: egui::Context,
    app: ViewerApp,
    texts: Vec<String>,
    /// 마지막 프레임에 그려진 글자의 왼쪽 위 위치(버튼 누르기 시험용).
    text_pos: Vec<(String, egui::Pos2)>,
    closed: bool,
    /// 마지막 프레임에 요청된 창 제목 변경.
    title: Option<String>,
    /// 마지막 프레임의 그리기 콜백 수.
    callbacks: usize,
    /// 지금까지 요청된 마지막 창 제목(바뀐 프레임에만 요청된다).
    last_title: Option<String>,
    /// 마지막 프레임이 요청한 전체 화면 변경(없으면 `None`).
    fullscreen_cmd: Option<bool>,
    /// 마지막 프레임이 요청한 마우스 커서 모양.
    cursor: egui::CursorIcon,
    /// 마지막 프레임이 요청한 다시 그리기 지연(없으면 아주 큼).
    repaint_after: Duration,
    /// 창 크기(기본 `SIZE`).
    size: egui::Vec2,
    /// 마지막 프레임이 요청한 창 명령 전부(크기·테두리 시험용).
    commands: Vec<egui::ViewportCommand>,
    /// 지금까지 GPU로 올라간 섬네일 텍스처의 픽셀(M11b: 화면용 픽셀이 어느 색공간인지 본다).
    thumb_uploads: Vec<Arc<egui::ColorImage>>,
}

fn key_event(k: egui::Key, modifiers: egui::Modifiers, pressed: bool) -> egui::Event {
    // egui가 `repeat`를 스스로 다시 정한다(이미 눌린 키의 눌림 = 반복).
    egui::Event::Key {
        key: k,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

/// 눌렀다 뗌.
fn tap(k: egui::Key, modifiers: egui::Modifiers) -> Vec<egui::Event> {
    vec![
        key_event(k, modifiers, true),
        key_event(k, modifiers, false),
    ]
}

fn collect_text(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
    match shape {
        egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.pos)),
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect_text(s, out)),
        _ => {}
    }
}

fn count_callbacks(shape: &egui::Shape, n: &mut usize) {
    match shape {
        egui::Shape::Callback(_) => *n += 1,
        egui::Shape::Vec(v) => v.iter().for_each(|s| count_callbacks(s, n)),
        _ => {}
    }
}

/// 휴지통을 가짜로 바꾸지 않고 부른 시험은 실패한다(진짜 사용자 휴지통을 건드릴 뻔한 것이다).
impl Drop for Harness {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(
                self.app.forbidden_trash.calls(),
                0,
                "이 시험이 진짜 휴지통을 부를 뻔했다: set_trasher로 가짜를 꽂아라"
            );
        }
    }
}

impl Harness {
    fn new(lang: Lang, args: Args) -> Self {
        let ctx = egui::Context::default();
        let app = ViewerApp::new(&ctx, lang, 4096, args, Instant::now());
        Self::from_app(ctx, app)
    }

    fn from_app(ctx: egui::Context, mut app: ViewerApp) -> Self {
        app.dialogs = false;
        Self {
            ctx,
            app,
            texts: Vec::new(),
            text_pos: Vec::new(),
            closed: false,
            title: None,
            callbacks: 0,
            last_title: None,
            fullscreen_cmd: None,
            cursor: egui::CursorIcon::Default,
            repaint_after: Duration::MAX,
            size: SIZE,
            commands: Vec::new(),
            thumb_uploads: Vec::new(),
        }
    }

    fn frame_with(&mut self, mut input: egui::RawInput) {
        input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size));
        let mut out = self.ctx.run_ui(input, |ui| self.app.draw(ui));
        for (id, deltas) in &out.textures_delta.set {
            let is_thumb = self
                .ctx
                .tex_manager()
                .read()
                .meta(*id)
                .is_some_and(|m| m.name == "tailview_thumb");
            for delta in deltas.iter().filter(|_| is_thumb) {
                let egui::ImageData::Color(image) = &delta.image;
                self.thumb_uploads.push(Arc::clone(image));
            }
        }
        out.textures_delta.clear();
        self.text_pos.clear();
        self.callbacks = 0;
        for s in &out.shapes {
            collect_text(&s.shape, &mut self.text_pos);
            count_callbacks(&s.shape, &mut self.callbacks);
        }
        self.texts = self.text_pos.iter().map(|(t, _)| t.clone()).collect();
        self.title = out.viewport_output.values().find_map(|v| {
            v.commands.iter().find_map(|c| match c {
                egui::ViewportCommand::Title(t) => Some(t.clone()),
                _ => None,
            })
        });
        if self.title.is_some() {
            self.last_title.clone_from(&self.title);
        }
        self.fullscreen_cmd = out.viewport_output.values().find_map(|v| {
            v.commands.iter().find_map(|c| match c {
                egui::ViewportCommand::Fullscreen(on) => Some(*on),
                _ => None,
            })
        });
        self.commands = out
            .viewport_output
            .values()
            .flat_map(|v| v.commands.clone())
            .collect();
        self.cursor = out.platform_output.cursor_icon;
        self.repaint_after = out
            .viewport_output
            .values()
            .map(|v| v.repaint_delay)
            .min()
            .unwrap_or(Duration::MAX);
        self.closed = out.viewport_output.values().any(|v| {
            v.commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::Close))
        });
    }

    fn frame(&mut self) {
        self.frame_with(egui::RawInput::default());
    }

    fn frame_events(&mut self, events: Vec<egui::Event>) {
        self.frame_with(egui::RawInput {
            events,
            ..Default::default()
        });
    }

    /// 조건이 참이 될 때까지(최대 10초) 프레임을 돌린다.
    fn until(&mut self, what: &str, done: impl Fn(&Harness) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            self.frame();
            if done(self) {
                return;
            }
            assert!(Instant::now() < deadline, "시간 초과: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn open(lang: Lang, path: &Path) -> Self {
        let mut h = Self::new(
            lang,
            Args {
                open: Some(path.to_path_buf()),
                ..Args::default()
            },
        );
        h.until("디코드 끝", |h| !h.app.is_busy());
        h
    }

    /// 글자 `label`이 그려진 자리를 눌렀다 뗀다(버튼 클릭).
    fn click_text(&mut self, label: &str) {
        // 비동기로 도착한 내용(사진 정보 읽기 등)이 창을 다시 키우면 글자 자리가 옮겨 가 누름이 빗나간다(부하가 큰 실행에서
        // 가끔 `clicking_a_tab_selects_it`이 그랬다). 글자 자리가 두 프레임 연속 같을 때까지(최대 12프레임) 돌린 뒤 누른다.
        let find = |h: &Self| h.text_pos.iter().find(|(t, _)| t == label).map(|(_, p)| *p);
        let mut last = find(self);
        for _ in 0..12 {
            self.frame();
            let now = find(self);
            if now.is_some() && now == last {
                break;
            }
            last = now;
        }
        let at = find(self)
            .map(|p| p + egui::vec2(3.0, 3.0))
            .unwrap_or_else(|| panic!("화면에 없는 글자: {label} / {:?}", self.texts));
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame_events(vec![egui::Event::PointerMoved(at)]);
        self.frame_events(vec![button(true)]);
        self.frame_events(vec![button(false)]);
    }

    fn has_text(&self, t: &str) -> bool {
        self.texts.iter().any(|s| s == t)
    }
}

mod a11y;
mod adjust;
mod anim;
mod archive;
#[cfg(feature = "control")]
mod bench;
mod convert;
mod export;
mod files;
mod full;
mod help;
mod meta;
mod nav;
mod options;
mod prefs;
mod prefs_keys;
mod prefs_transfer;
mod show;
mod spread;
mod thumbs;
mod watch;
mod webtoon;

#[test]
fn empty_app_shows_hint_and_open_button_from_message_table() {
    for lang in [Lang::Ko, Lang::En] {
        let mut h = Harness::new(lang, Args::default());
        h.frame();
        h.frame();
        assert!(h.has_text(text(lang, MsgKey::EmptyHint)), "{:?}", h.texts);
        assert!(
            h.has_text(text(lang, MsgKey::CmdOpenDialog)),
            "{:?}",
            h.texts
        );
        // 화면의 모든 글자는 문구 표에서 온다.
        for t in &h.texts {
            assert!(
                MsgKey::ALL.iter().any(|&k| text(lang, k) == t),
                "표에 없는 글자: {t}"
            );
        }
    }
}

#[test]
fn window_title_uses_message_table() {
    assert_eq!(
        crate::window_title(Lang::Ko),
        format!("꼬리보기 {}", tailview_core::version())
    );
    assert_eq!(
        crate::window_title(Lang::En),
        format!("TailView {}", tailview_core::version())
    );
}

#[test]
fn command_line_file_opens_and_lays_out_centered() {
    let dir = Dir::new("open");
    let png = dir.png("a.png", 40, 20);
    let h = Harness::open(Lang::Ko, &png);
    let v = h.app.viewer();
    let img = v.image().expect("이미지");
    assert_eq!((img.source_width, img.source_height), (40, 20));
    let p = &v.layout()[0];
    // 작은 이미지는 100%로 창 한가운데.
    assert!((v.zoom_percent() - 100.0).abs() < 0.01);
    assert!((p.rect.min.x + p.rect.size.x / 2.0 - SIZE.x / 2.0).abs() < 1.0);
}

#[test]
fn decoding_state_is_shown_while_waiting() {
    let dir = Dir::new("loading");
    let png = dir.png("a.png", 8, 8);
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.open_path(png);
    h.frame();
    // 같은 프레임에서 디코드가 이미 끝났을 수도 있으니 "여는 중"이거나 이미지가 있어야 한다.
    assert!(h.has_text(text(Lang::Ko, MsgKey::Loading)) || h.app.viewer().image().is_some());
}

#[test]
fn corrupt_file_shows_cannot_open_banner_in_both_languages() {
    let dir = Dir::new("corrupt");
    let bad = dir.write("bad.png", b"\x89PNG\r\n\x1a\nnot really");
    for lang in [Lang::Ko, Lang::En] {
        let h = Harness::open(lang, &bad);
        let err = h.app.viewer().error().expect("오류");
        assert_eq!(err.kind, ErrorKind::Corrupt);
        let want = tr(
            lang,
            MsgKey::OpenFailed,
            &[("reason", text(lang, MsgKey::ReasonCorrupt))],
        );
        assert!(h.has_text(&want), "{want} / {:?}", h.texts);
    }
    assert_eq!(
        tr(
            Lang::Ko,
            MsgKey::OpenFailed,
            &[("reason", text(Lang::Ko, MsgKey::ReasonCorrupt))]
        ),
        "열 수 없음: 손상된 파일"
    );
}

#[test]
fn missing_file_shows_not_found_banner() {
    let h = Harness::open(Lang::Ko, Path::new("/no/such/tailview-file.png"));
    assert!(
        h.has_text("열 수 없음: 파일을 찾을 수 없음"),
        "{:?}",
        h.texts
    );
}

#[test]
fn folder_argument_opens_first_image_and_empty_folder_reports() {
    let dir = Dir::new("folder");
    dir.write("notes.txt", b"x");
    dir.png("b.png", 4, 4);
    dir.png("a.png", 6, 3);
    let h = Harness::open(Lang::Ko, &dir.0);
    let img = h.app.viewer().image().expect("이미지");
    assert_eq!(
        (img.source_width, img.source_height),
        (6, 3),
        "이름이 가장 앞선 a.png"
    );

    let empty = Dir::new("empty-folder");
    let h = Harness::open(Lang::Ko, &empty.0);
    assert!(h.app.viewer().image().is_none());
    assert_eq!(
        h.app.viewer().error().map(|e| e.kind),
        Some(ErrorKind::NotFound)
    );
    assert!(h.has_text("열 수 없음: 파일을 찾을 수 없음"));
}

#[test]
fn opening_the_same_file_again_decodes_again() {
    let dir = Dir::new("reopen");
    let png = dir.png("a.png", 8, 8);
    let mut h = Harness::open(Lang::Ko, &png);
    h.app.run(Command::Open(png));
    assert!(h.app.viewer().is_loading());
    h.until("다시 디코드", |h| !h.app.viewer().is_loading());
    assert!(h.app.viewer().image().is_some());
}

#[test]
fn dropped_file_opens() {
    #[derive(Debug)]
    struct Dropped(PathBuf);
    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            Err("unused".into())
        }
    }
    let dir = Dir::new("drop");
    let png = dir.png("a.png", 12, 12);
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.frame_with(egui::RawInput {
        dropped_files: vec![Arc::new(Dropped(png))],
        ..Default::default()
    });
    // 경로 해석(is_dir·폴더 탐색)은 워커 스레드가 하므로 이 프레임에는 아직 "여는 중"이다.
    assert!(h.app.is_busy());
    h.until("디코드 끝", |h| h.app.viewer().image().is_some());
}

fn loaded(w: u32, h: u32) -> (Dir, Harness) {
    // 병렬로 도는 시험끼리 폴더를 공유하지 않게 번호를 붙인다.
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = Dir::new(&format!("keys-{w}x{h}-{n}"));
    let png = dir.png("a.png", w, h);
    let harness = Harness::open(Lang::Ko, &png);
    (dir, harness)
}

#[test]
fn keyboard_rotates_flips_and_fits() {
    let (_d, mut h) = loaded(1600, 1200);
    let none = egui::Modifiers::NONE;
    h.frame_events(tap(egui::Key::R, none));
    assert_eq!(h.app.viewer().state().rotation, Orientation::Rotate90);
    h.frame_events(tap(egui::Key::R, egui::Modifiers::SHIFT));
    assert_eq!(h.app.viewer().state().rotation, Orientation::Normal);
    h.frame_events(tap(egui::Key::H, none));
    assert_eq!(h.app.viewer().state().rotation, Orientation::FlipH);
    h.frame_events(tap(egui::Key::V, none));
    assert_eq!(h.app.viewer().state().rotation, Orientation::Rotate180);

    let cmd = egui::Modifiers::COMMAND;
    h.frame_events(tap(egui::Key::Num1, cmd));
    assert_eq!(h.app.viewer().state().zoom, ZoomMode::Actual);
    h.frame_events(tap(egui::Key::Plus, none));
    assert_eq!(h.app.viewer().state().zoom, ZoomMode::Custom);
    let zoomed = h.app.viewer().zoom_percent();
    assert!(zoomed > 100.0, "{zoomed}");
    h.frame_events(tap(egui::Key::Minus, none));
    assert!(h.app.viewer().zoom_percent() < zoomed);
    h.frame_events(tap(egui::Key::Num0, cmd));
    assert_eq!(h.app.viewer().state().zoom, ZoomMode::Fit);
    h.frame_events(tap(egui::Key::Num2, cmd));
    assert_eq!(h.app.viewer().state().zoom, ZoomMode::FitWidth);
    h.frame_events(tap(egui::Key::Num3, cmd));
    assert_eq!(h.app.viewer().state().zoom, ZoomMode::FitHeight);
}

#[test]
fn view_keys_do_nothing_without_an_image() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.frame();
    h.frame_events(tap(egui::Key::R, egui::Modifiers::NONE));
    assert_eq!(h.app.viewer().state().rotation, Orientation::Normal);
}

#[test]
fn held_rotate_key_does_not_repeat_but_zoom_does() {
    let (_d, mut h) = loaded(400, 300);
    let press = |k| key_event(k, egui::Modifiers::NONE, true);
    // 떼지 않고 계속 누르면 두 번째부터 egui가 반복으로 표시한다.
    h.frame_events(vec![press(egui::Key::R)]);
    h.frame_events(vec![press(egui::Key::R)]);
    h.frame_events(vec![press(egui::Key::R)]);
    assert_eq!(
        h.app.viewer().state().rotation,
        Orientation::Rotate90,
        "처음 한 번만"
    );
    h.frame_events(vec![press(egui::Key::Plus)]);
    let once = h.app.viewer().zoom_percent();
    h.frame_events(vec![press(egui::Key::Plus)]);
    assert!(h.app.viewer().zoom_percent() > once, "확대는 반복된다");
}

#[test]
fn open_shortcut_requests_dialog_and_quit_closes_window() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.frame();
    assert_eq!(h.app.dialog_requests, 0);
    h.frame_events(tap(egui::Key::O, egui::Modifiers::COMMAND));
    assert_eq!(h.app.dialog_requests, 1);
    assert!(!h.closed);
    h.frame_events(tap(egui::Key::Q, egui::Modifiers::COMMAND));
    assert!(h.closed);
}

#[test]
fn open_button_requests_dialog_via_command() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.frame();
    h.app.run(Command::OpenDialog);
    h.frame();
    assert_eq!(h.app.dialog_requests, 1);
}

fn pointer(pos: egui::Pos2) -> egui::Event {
    egui::Event::PointerMoved(pos)
}

#[test]
fn wheel_zooms_around_the_cursor() {
    let (_d, mut h) = loaded(1600, 1200);
    h.frame_events(tap(egui::Key::Num1, egui::Modifiers::COMMAND));
    let cursor = egui::pos2(500.0, 200.0);
    let before = h.app.viewer().layout()[0].rect;
    // 커서 아래의 원본 점(이미지 안 비율)을 기억한다.
    let frac = (
        (cursor.x - before.min.x) / before.size.x,
        (cursor.y - before.min.y) / before.size.y,
    );
    h.frame_events(vec![pointer(cursor)]);
    h.frame_events(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 80.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    }]);
    for _ in 0..30 {
        h.frame();
    }
    let after = h.app.viewer().layout()[0].rect;
    assert!(after.size.x > before.size.x, "휠 위로 = 확대");
    let frac2 = (
        (cursor.x - after.min.x) / after.size.x,
        (cursor.y - after.min.y) / after.size.y,
    );
    assert!(
        (frac.0 - frac2.0).abs() < 0.01 && (frac.1 - frac2.1).abs() < 0.01,
        "{frac:?} {frac2:?}"
    );
}

#[test]
fn dragging_pans_the_image() {
    let (_d, mut h) = loaded(1600, 1200);
    h.frame_events(tap(egui::Key::Num1, egui::Modifiers::COMMAND));
    let before = h.app.viewer().layout()[0].rect.min;
    let start = egui::pos2(400.0, 300.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.frame_events(vec![pointer(start), button(start, true)]);
    h.frame_events(vec![pointer(start + egui::vec2(-60.0, -40.0))]);
    h.frame_events(vec![pointer(start + egui::vec2(-80.0, -50.0))]);
    h.frame_events(vec![button(start + egui::vec2(-80.0, -50.0), false)]);
    let after = h.app.viewer().layout()[0].rect.min;
    assert!(
        after.x < before.x - 10.0 && after.y < before.y - 10.0,
        "{before:?} -> {after:?}"
    );
}

#[test]
fn keyboard_focus_starts_on_the_canvas() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.frame();
    h.frame();
    assert!(
        h.ctx.memory(|m| m.focused()).is_some(),
        "처음부터 초점이 있어야 초점 표시가 보인다"
    );
}

#[test]
fn viewport_follows_window_size_and_scale() {
    let (_d, mut h) = loaded(4000, 3000);
    h.frame_events(tap(egui::Key::Num0, egui::Modifiers::COMMAND));
    let r = h.app.viewer().layout()[0].rect;
    // 창에 맞춤: 가로 800 안에 들어온다.
    assert!(
        r.size.x <= SIZE.x + 0.5 && r.size.y <= SIZE.y + 0.5,
        "{r:?}"
    );
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(400.0, 300.0),
        )),
        ..Default::default()
    };
    let mut out = h.ctx.run_ui(input, |ui| h.app.draw(ui));
    out.textures_delta.clear();
    let r2 = h.app.viewer().layout()[0].rect;
    assert!(r2.size.x < r.size.x, "창이 작아지면 이미지도 작아진다");
}

#[test]
fn screen_side_follows_device_limit_but_is_capped() {
    assert_eq!(screen_side(2048), 2048, "작은 장치 한도는 그대로");
    assert_eq!(screen_side(8192), 8192);
    assert_eq!(screen_side(16384), SCREEN_SIDE_CAP);
    assert_eq!(screen_side(u32::MAX), SCREEN_SIDE_CAP);
    assert_eq!(screen_side(0), 1, "비정상 값도 0이 되지 않는다");
}

// ---- S-H1: UNC 우회·UI 스레드 파일 시스템 접근 --------------------------------------------

#[cfg(unix)]
#[test]
fn on_unix_a_double_slash_path_is_an_ordinary_path_and_is_not_refused_at_once() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.open_path(PathBuf::from("//srv/sh/a.png"));
    assert!(h.app.viewer().error().is_none());
    assert!(h.app.is_busy(), "해석 스레드로 넘어간다");
}

#[cfg(windows)]
#[test]
fn unc_and_device_paths_are_refused_at_once_without_a_thread_or_file_system_call() {
    for bad in [
        r"\\srv\sh\a.png",
        "//srv/sh/a.png",
        r"/\srv\sh\a.png",
        r"\\.\COM1",
        r"\??\UNC\x\y",
    ] {
        let mut h = Harness::new(Lang::Ko, Args::default());
        h.app.open_path(PathBuf::from(bad));
        // 프레임을 돌리기도 전에 오류다: 해석 스레드도 `is_dir()`도 부르지 않았다.
        assert_eq!(
            h.app.viewer().error().map(|e| e.kind),
            Some(ErrorKind::BadPath),
            "{bad}"
        );
        assert!(!h.app.is_busy(), "{bad}");
        h.frame();
        assert!(
            h.has_text("열 수 없음: 허용되지 않는 경로"),
            "{:?}",
            h.texts
        );
    }
    // 정상 드라이브 경로 모양은 거부하지 않는다(없는 파일이라 나중에 NotFound가 된다).
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.open_path(PathBuf::from(r"C:\a\b.png"));
    assert!(h.app.is_busy());
}

#[test]
fn opening_a_path_is_resolved_off_the_ui_thread_and_a_newer_open_wins() {
    let dir = Dir::new("offthread");
    let a = dir.png("a.png", 6, 3);
    let sub = Dir::new("offthread-other");
    let b = sub.png("b.png", 9, 9);
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.open_path(dir.0.clone()); // 폴더: 첫 이미지를 찾아야 한다
    assert!(h.app.is_busy(), "호출이 돌아온 시점엔 아직 해석 중");
    assert!(h.app.viewer().source().is_none());
    h.app.open_path(b); // 더 새 요청이 앞선 해석을 대신한다
    h.until("열림", |h| !h.app.is_busy());
    let img = h.app.viewer().image().expect("이미지");
    assert_eq!((img.source_width, img.source_height), (9, 9));
    drop(a);
}

// ---- E-접근성: 방향키 이동·오류 닫기 ------------------------------------------------------

#[test]
fn arrow_keys_pan_a_zoomed_image_and_repeat_while_held() {
    let (_d, mut h) = loaded(1600, 1200);
    h.frame_events(tap(egui::Key::Num1, egui::Modifiers::COMMAND));
    let start = h.app.viewer().layout()[0].rect.min;
    h.frame_events(tap(egui::Key::ArrowRight, egui::Modifiers::NONE));
    let right = h.app.viewer().layout()[0].rect.min;
    assert!(
        right.x < start.x,
        "오른쪽 = 보는 쪽이 오른쪽, 그림은 왼쪽으로"
    );
    h.frame_events(tap(egui::Key::ArrowLeft, egui::Modifiers::NONE));
    h.frame_events(tap(egui::Key::ArrowLeft, egui::Modifiers::NONE));
    assert!(h.app.viewer().layout()[0].rect.min.x > start.x);
    h.frame_events(tap(egui::Key::ArrowDown, egui::Modifiers::NONE));
    assert!(h.app.viewer().layout()[0].rect.min.y < start.y);
    let before = h.app.viewer().layout()[0].rect.min.y;
    h.frame_events(vec![key_event(
        egui::Key::ArrowUp,
        egui::Modifiers::NONE,
        true,
    )]);
    let once = h.app.viewer().layout()[0].rect.min.y;
    h.frame_events(vec![key_event(
        egui::Key::ArrowUp,
        egui::Modifiers::NONE,
        true,
    )]);
    assert!(
        once > before && h.app.viewer().layout()[0].rect.min.y > once,
        "누르고 있으면 계속 간다"
    );
}

#[test]
fn escape_and_the_close_button_dismiss_the_error_banner() {
    let dir = Dir::new("dismiss");
    let bad = dir.write("bad.png", b"\x89PNG\r\n\x1a\nnot really");
    let close = text(Lang::Ko, MsgKey::CmdDismissError);
    // Esc
    let mut h = Harness::open(Lang::Ko, &bad);
    h.frame();
    assert!(h.app.viewer().error().is_some());
    assert!(h.has_text(close), "닫기 버튼 문구: {:?}", h.texts);
    h.frame_events(tap(egui::Key::Escape, egui::Modifiers::NONE));
    h.frame();
    assert!(h.app.viewer().error().is_none());
    assert!(!h.has_text(close));
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::EmptyHint)),
        "처음 화면으로 돌아감"
    );
    // 버튼
    let mut h = Harness::open(Lang::Ko, &bad);
    h.frame();
    h.click_text(close);
    assert!(h.app.viewer().error().is_none(), "{:?}", h.texts);
}

#[test]
fn escape_does_nothing_without_an_error() {
    let (_d, mut h) = loaded(40, 20);
    h.frame_events(tap(egui::Key::Escape, egui::Modifiers::NONE));
    assert!(h.app.viewer().image().is_some());
}

// ---- 로캘: OS 조회는 시작 뒤에 끝나고 창 제목·문구가 따라 바뀐다 ---------------------------------

#[test]
fn a_language_found_later_by_the_os_query_is_applied_and_retitles_the_window() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    let (tx, rx) = mpsc::channel();
    h.app.follow_os_lang(rx);
    h.frame();
    assert!(h.has_text(text(Lang::Ko, MsgKey::EmptyHint)));
    assert_eq!(h.title, None, "조회가 끝나기 전에는 아무것도 바꾸지 않는다");
    assert!(h.app.os_lang.is_some());
    tx.send(Lang::En).unwrap();
    h.frame();
    assert!(
        h.has_text(text(Lang::En, MsgKey::EmptyHint)),
        "{:?}",
        h.texts
    );
    assert_eq!(h.title, Some(crate::window_title(Lang::En)));
    assert!(h.app.os_lang.is_none(), "한 번만 반영한다");
}

#[test]
fn a_korean_answer_changes_nothing_and_a_dead_query_thread_is_dropped() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    let (tx, rx) = mpsc::channel();
    h.app.follow_os_lang(rx);
    tx.send(Lang::Ko).unwrap();
    h.frame();
    assert_eq!(h.title, None);
    assert!(h.app.os_lang.is_none());
    let (tx, rx) = mpsc::channel::<Lang>();
    h.app.follow_os_lang(rx);
    drop(tx);
    h.frame();
    assert!(h.app.os_lang.is_none());
    assert!(h.has_text(text(Lang::Ko, MsgKey::EmptyHint)));
}

// ---- 업로드 실패 → 배너, 닫기 → CPU·GPU 사본 해제 -------------------------------------------

#[test]
fn a_renderer_upload_failure_becomes_the_error_banner_and_the_image_is_not_retried() {
    let (_d, mut h) = loaded(40, 20);
    h.frame();
    assert!(h.app.slots[0].shown.is_some() && h.app.viewer().image().is_some());
    let id = h.app.slots[0].image_gen;
    // 렌더 스레드가 (낡은 이미지 번호로) 실패를 남기면 무시한다.
    *h.app.upload_failure.lock().unwrap() = vec![(id + 99, UploadError::TooLarge)];
    h.frame();
    assert!(h.app.viewer().error().is_none() && h.app.viewer().image().is_some());
    // 지금 보이는 이미지의 실패는 배너가 되고 이미지는 내려간다.
    *h.app.upload_failure.lock().unwrap() = vec![(id, UploadError::TooLarge)];
    h.frame();
    assert_eq!(
        h.app.viewer().error().map(|e| e.kind),
        Some(ErrorKind::TooLarge)
    );
    assert!(
        h.app.viewer().image().is_none(),
        "실패한 이미지를 다시 올리지 않는다"
    );
    h.frame();
    assert!(h.has_text("열 수 없음: 이미지가 너무 큼"), "{:?}", h.texts);
    assert!(h.app.slots[0].shown.is_none(), "CPU 사본도 놓는다");
    assert!(
        h.app.upload_failure.lock().unwrap().is_empty(),
        "칸은 비워진다"
    );
}

#[test]
fn closing_or_failing_to_load_drops_the_shown_copy_and_emits_one_texture_release() {
    let (d, mut h) = loaded(40, 20);
    h.frame();
    assert!(h.app.slots[0].shown.is_some());
    assert_eq!(h.callbacks, 1, "그림 콜백 하나");
    h.app.run(Command::Close);
    h.frame();
    assert!(h.app.slots[0].shown.is_none(), "닫으면 CPU 사본을 놓는다");
    assert_eq!(h.callbacks, 1, "해제 콜백(ClearCallback) 하나");
    h.frame();
    assert_eq!(h.callbacks, 0, "한 번만 낸다");
    // 불러오기에 실패해도 같다: 그림을 연 뒤 깨진 파일을 열면 낡은 그림이 남지 않는다.
    let png = d.0.join("a.png");
    h.app.open_path(png);
    h.until("열림", |h| h.app.viewer().image().is_some());
    h.frame();
    assert!(h.app.slots[0].shown.is_some());
    let bad = d.write("bad.png", b"\x89PNG\r\n\x1a\nnot really");
    h.app.open_path(bad);
    h.until("실패", |h| h.app.viewer().error().is_some());
    h.frame();
    assert!(h.app.slots[0].shown.is_none());
}

#[test]
fn opening_the_same_path_again_decodes_the_file_again_in_one_demand_call() {
    let dir = Dir::new("reopen-changed");
    let path = dir.png("a.png", 10, 10);
    let mut h = Harness::open(Lang::Ko, &path);
    let first = h
        .app
        .viewer()
        .image()
        .map(|i| (i.source_width, i.source_height));
    assert_eq!(first, Some((10, 10)));
    // 파일이 바뀐 뒤 같은 경로를 다시 열면 새 내용이 나와야 한다("강제 새로고침").
    dir.png("a.png", 20, 20);
    h.app.open_path(path);
    h.until("다시 열림", |h| !h.app.is_busy());
    let again = h
        .app
        .viewer()
        .image()
        .map(|i| (i.source_width, i.source_height));
    assert_eq!(again, Some((20, 20)));
}
