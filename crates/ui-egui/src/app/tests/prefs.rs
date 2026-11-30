//! 설정 연결: 시작 때 읽은 설정이 앱에 반영되고, 보기 상태가 바뀌면 파일로 저장되며, 최근 폴더·마지막으로 본
//! 이미지(#A8)가 기록·복원된다.

use super::*;
use tailview_core::{Notice, Settings, Sort, SortKey, ZoomMode, load_settings};

fn app_with(settings: Settings, dir: Option<&Path>, args: Args) -> Harness {
    let ctx = egui::Context::default();
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        args,
        Instant::now(),
        settings,
        dir.map(Path::to_path_buf),
    );
    app.save_delay = Duration::ZERO;
    Harness::from_app(ctx, app)
}

fn open_args(path: &Path) -> Args {
    Args {
        open: Some(path.to_path_buf()),
        ..Args::default()
    }
}

#[test]
fn opening_an_image_records_the_folder_and_the_file_and_saves_them() {
    let data = Dir::new("prefs-rec-data");
    let store = Dir::new("prefs-rec-store");
    let a = data.png("a.png", 20, 20);
    data.png("b.png", 20, 20);
    let mut h = app_with(Settings::default(), Some(&store.0), open_args(&a));
    h.until("열림", |h| h.app.viewer().image().is_some());
    h.frame();
    h.frame();
    let s = load_settings(&store.0);
    assert_eq!(s.recent, vec![data.0.clone()], "최근 폴더");
    assert_eq!(
        s.last_seen_in(&data.0),
        Some("a.png"),
        "폴더별 마지막으로 본 이미지"
    );
    // 다음 사진으로 가면 그 이름으로 바뀐다.
    h.frame_events(tap(egui::Key::PageDown, egui::Modifiers::NONE));
    h.until("다음", |h| {
        h.app.viewer().display_name().as_deref() == Some("b.png")
            && h.app.viewer().image().is_some()
    });
    h.frame();
    h.frame();
    assert_eq!(load_settings(&store.0).last_seen_in(&data.0), Some("b.png"));
    let saves = h.app.settings_saves();
    for _ in 0..5 {
        h.frame();
    }
    assert_eq!(
        h.app.settings_saves(),
        saves,
        "바뀐 게 없으면 다시 쓰지 않는다"
    );
}

#[test]
fn changes_are_saved_after_the_delay_not_on_every_frame() {
    let data = Dir::new("prefs-delay-data");
    let store = Dir::new("prefs-delay-store");
    let a = data.png("a.png", 20, 20);
    let mut h = app_with(Settings::default(), Some(&store.0), open_args(&a));
    h.app.save_delay = Duration::from_secs(3600);
    h.until("열림", |h| h.app.viewer().image().is_some());
    h.frame();
    assert_eq!(h.app.settings_saves(), 0);
    assert!(!store.0.join("settings.txt").exists());
    assert!(
        h.repaint_after <= Duration::from_secs(3600),
        "저장 때를 위해 다시 그리기를 예약한다"
    );
    // 종료하면 기다리지 않고 저장한다.
    eframe::App::on_exit(&mut h.app);
    assert_eq!(h.app.settings_saves(), 1);
    assert_eq!(load_settings(&store.0).last_seen_in(&data.0), Some("a.png"));
}

#[test]
fn the_sort_choice_is_saved_and_applied_on_the_next_start() {
    let data = Dir::new("prefs-sort-data");
    let store = Dir::new("prefs-sort-store");
    let a = data.png("a.png", 20, 20);
    let mut h = app_with(Settings::default(), Some(&store.0), open_args(&a));
    h.until("열림", |h| h.app.viewer().image().is_some());
    h.frame_events(tap(egui::Key::Num3, egui::Modifiers::ALT));
    h.frame();
    h.frame();
    assert_eq!(load_settings(&store.0).sort.key, SortKey::Size);
    let next = app_with(load_settings(&store.0), Some(&store.0), Args::default());
    assert_eq!(next.app.viewer().list().sort().key, SortKey::Size);
}

#[test]
fn settings_shape_the_app_cache_limit_default_zoom_and_background() {
    let s = Settings {
        cache_bytes: 256 * 1024 * 1024,
        zoom: ZoomMode::Actual,
        dark_mode: false,
        background: Some([1, 2, 3]),
        sort: Sort {
            key: SortKey::Date,
            descending: true,
        },
        ..Settings::default()
    };
    let h = app_with(s, None, Args::default());
    assert_eq!(h.app.budget().cache_limit(), 256 * 1024 * 1024);
    assert_eq!(h.app.viewer().default_zoom(), ZoomMode::Actual);
    assert_eq!(h.app.background_color(), Color32::from_rgb(1, 2, 3));
    assert!(h.app.viewer().list().sort().descending);
    let light = app_with(
        Settings {
            dark_mode: false,
            ..Settings::default()
        },
        None,
        Args::default(),
    );
    assert_eq!(light.app.background_color(), Color32::from_gray(238));
    assert_eq!(
        app_with(Settings::default(), None, Args::default())
            .app
            .background_color(),
        Color32::from_gray(28)
    );
}

#[test]
fn with_history_off_nothing_is_recorded_or_written() {
    let data = Dir::new("prefs-off-data");
    let store = Dir::new("prefs-off-store");
    let a = data.png("a.png", 20, 20);
    let s = Settings {
        recent_enabled: false,
        ..Settings::default()
    };
    let mut h = app_with(s, Some(&store.0), open_args(&a));
    h.until("열림", |h| h.app.viewer().image().is_some());
    h.frame();
    h.frame();
    assert!(h.app.settings().recent.is_empty() && h.app.settings().last_seen.is_empty());
    let text = std::fs::read_to_string(store.0.join("settings.txt")).unwrap_or_default();
    assert!(!text.contains(data.0.to_string_lossy().as_ref()), "{text}");
}

#[test]
fn opening_a_folder_restores_the_last_seen_image_when_it_still_exists() {
    let data = Dir::new("prefs-restore-data");
    data.png("a.png", 20, 20);
    data.png("b.png", 20, 20);
    data.png("c.png", 20, 20);
    let mut s = Settings::default();
    s.remember_seen(&data.0, "b.png");
    let mut h = app_with(s.clone(), None, open_args(&data.0));
    h.until("열림", |h| h.app.viewer().image().is_some());
    assert_eq!(
        h.app.viewer().display_name().as_deref(),
        Some("b.png"),
        "마지막으로 본 b.png로 복원"
    );
    // 그 파일이 사라졌으면 첫 이미지.
    std::fs::remove_file(data.0.join("b.png")).unwrap();
    let mut h = app_with(s, None, open_args(&data.0));
    h.until("열림", |h| h.app.viewer().image().is_some());
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("a.png"));
    // 기록이 이미지가 아닌 파일이나 경로 구분자를 가리켜도 첫 이미지.
    let mut hostile = Settings::default();
    hostile.last_seen.push((data.0.clone(), "../x.png".into()));
    let mut h = app_with(hostile, None, open_args(&data.0));
    h.until("열림", |h| h.app.viewer().image().is_some());
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("a.png"));
}

#[test]
fn the_empty_screen_lists_recent_folders_and_clicking_one_opens_it() {
    let data = Dir::new("prefs-recent-ui");
    data.png("only.png", 20, 20);
    let mut s = Settings::default();
    s.remember_folder(&data.0);
    let mut h = app_with(s, None, Args::default());
    h.frame();
    h.frame();
    assert!(h.has_text("최근 폴더"), "{:?}", h.texts);
    let label = data.0.display().to_string();
    h.click_text(&label);
    h.until("열림", |h| h.app.viewer().image().is_some());
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("only.png"));
    // 기록을 끄면 목록이 없다.
    let mut off = Settings::default();
    off.remember_folder(&data.0);
    off.set_recent_enabled(false);
    let mut h = app_with(off, None, Args::default());
    h.frame();
    assert!(!h.has_text("최근 폴더"));
}

#[test]
fn the_window_size_is_noted_and_saved() {
    let store = Dir::new("prefs-window");
    let mut h = app_with(Settings::default(), Some(&store.0), Args::default());
    let info = egui::ViewportInfo {
        inner_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1111.0, 777.0),
        )),
        ..egui::ViewportInfo::default()
    };
    let mut input = egui::RawInput::default();
    input.viewports.insert(egui::ViewportId::ROOT, info);
    h.frame_with(input);
    assert_eq!(h.app.settings().window, Some((1111, 777)));
    h.frame();
    h.frame();
    assert_eq!(load_settings(&store.0).window, Some((1111, 777)));
}

#[test]
fn without_a_settings_folder_nothing_is_written_and_no_repaint_is_scheduled_forever() {
    let data = Dir::new("prefs-none");
    let a = data.png("a.png", 20, 20);
    let mut h = app_with(Settings::default(), None, open_args(&a));
    h.until("열림", |h| h.app.viewer().image().is_some());
    for _ in 0..5 {
        h.frame();
    }
    assert_eq!(h.app.settings_saves(), 0);
    assert!(
        h.repaint_after > Duration::from_secs(5),
        "{:?}",
        h.repaint_after
    );
}

// ---- 저장 실패: 간격을 두고 다시 시도하고, 알림은 한 번(M3 수정 2회차 #1) --------------------------------------

/// 폴더를 만들 수 없는 저장 위치(부모 자리에 일반 파일이 있다). 파일을 치우면 저장이 된다.
fn blocked_store(dir: &Dir) -> (PathBuf, PathBuf) {
    let blocker = dir.write("blocker", b"x");
    let store = blocker.join("sub");
    (blocker, store)
}

#[test]
fn a_failing_save_waits_save_delay_then_backs_off_up_to_60_seconds() {
    let root = Dir::new("prefs-fail-backoff");
    let (_blocker, store) = blocked_store(&root);
    let mut h = app_with(Settings::default(), Some(&store), Args::default());
    h.app.save_delay = Duration::from_secs(1);
    let t0 = Instant::now();
    let ctx = h.ctx.clone();
    h.app.mark_dirty(t0);
    // 주입 시계로 1초씩 흘리며 시도가 일어난 때(초)를 잰다. 같은 시각에 여러 프레임이 와도 한 번이다.
    let mut at = Vec::new();
    let mut seen = 0;
    for sec in 0..=400u64 {
        let now = t0 + Duration::from_secs(sec);
        h.app.note_settings_at(&ctx, now);
        h.app.note_settings_at(&ctx, now);
        if h.app.settings_save_attempts() > seen {
            seen = h.app.settings_save_attempts();
            at.push(sec);
        }
    }
    let gaps: Vec<u64> = at.windows(2).map(|w| w[1] - w[0]).collect();
    assert_eq!(at.first(), Some(&1), "처음엔 save_delay 뒤");
    assert_eq!(
        &gaps[..8],
        &[1, 2, 4, 8, 16, 32, 60, 60],
        "지수 백오프, 상한 60초: {at:?}"
    );
    assert_eq!(h.app.settings_saves(), 0);
}

#[test]
fn a_failed_save_asks_for_a_repaint_at_the_retry_time_not_every_frame() {
    let root = Dir::new("prefs-fail-repaint");
    let (_blocker, store) = blocked_store(&root);
    let mut h = app_with(Settings::default(), Some(&store), Args::default());
    h.app.save_delay = Duration::from_secs(5);
    let t0 = Instant::now();
    let ctx = h.ctx.clone();
    h.app.mark_dirty(t0);
    h.app.note_settings_at(&ctx, t0 + Duration::from_secs(5));
    assert_eq!(h.app.settings_save_attempts(), 1);
    h.app.note_settings_at(&ctx, t0 + Duration::from_secs(6));
    assert_eq!(
        h.app.settings_save_attempts(),
        1,
        "프레임마다 다시 쓰지 않는다"
    );
}

#[test]
fn the_failure_is_announced_once_in_both_languages_and_never_shows_a_path() {
    let root = Dir::new("prefs-fail-notice");
    let (_blocker, store) = blocked_store(&root);
    let mut h = app_with(Settings::default(), Some(&store), Args::default());
    h.app.save_delay = Duration::from_secs(1);
    let t0 = Instant::now();
    let ctx = h.ctx.clone();
    h.app.mark_dirty(t0);
    h.app.note_settings_at(&ctx, t0 + Duration::from_secs(1));
    assert_eq!(h.app.viewer().notice(), Some(&Notice::SettingsSaveFailed));
    for lang in [Lang::Ko, Lang::En] {
        let m = Notice::SettingsSaveFailed.message(lang);
        assert!(
            !m.is_empty() && !m.contains('{') && !m.contains("tailview-ui-test"),
            "{m}"
        );
    }
    // 사용자가 닫은 뒤 재시도가 또 실패해도 다시 띄우지 않는다.
    h.app.viewer.execute(Command::DismissError);
    for sec in 2..40 {
        h.app.note_settings_at(&ctx, t0 + Duration::from_secs(sec));
    }
    assert!(h.app.settings_save_attempts() >= 3);
    assert_eq!(h.app.viewer().notice(), None, "연속 실패는 알림 한 번");
}

#[test]
fn the_retry_succeeds_once_the_problem_is_gone_and_resets_the_backoff() {
    let root = Dir::new("prefs-fail-recover");
    let (blocker, store) = blocked_store(&root);
    let mut h = app_with(Settings::default(), Some(&store), Args::default());
    h.app.save_delay = Duration::from_secs(1);
    let t0 = Instant::now();
    let ctx = h.ctx.clone();
    h.app.mark_dirty(t0);
    h.app.note_settings_at(&ctx, t0 + Duration::from_secs(1));
    h.app.note_settings_at(&ctx, t0 + Duration::from_secs(2));
    assert_eq!(
        (h.app.settings_save_attempts(), h.app.settings_saves()),
        (2, 0)
    );
    std::fs::remove_file(&blocker).unwrap();
    // 다음 재시도(+2초 = 4초)에 쓰인다.
    h.app.note_settings_at(&ctx, t0 + Duration::from_secs(3));
    assert_eq!(h.app.settings_saves(), 0, "백오프 중");
    h.app.note_settings_at(&ctx, t0 + Duration::from_secs(4));
    assert_eq!(h.app.settings_saves(), 1);
    assert!(store.join("settings.txt").exists());
    // 성공하면 더 시도하지 않고, 다음 실패는 다시 save_delay부터 알린다.
    for sec in 5..30 {
        h.app.note_settings_at(&ctx, t0 + Duration::from_secs(sec));
    }
    assert_eq!(h.app.settings_save_attempts(), 3);
}

#[test]
fn exiting_tries_once_even_during_the_backoff() {
    let root = Dir::new("prefs-fail-exit");
    let (_blocker, store) = blocked_store(&root);
    let mut h = app_with(Settings::default(), Some(&store), Args::default());
    h.app.save_delay = Duration::from_secs(3600);
    h.app.mark_dirty(Instant::now());
    eframe::App::on_exit(&mut h.app);
    assert_eq!(h.app.settings_save_attempts(), 1);
}

#[test]
fn an_unusable_settings_file_is_not_overwritten_by_a_session_that_could_not_back_it_up() {
    // main이 `load_session`에서 저장 폴더 없음(None)을 받는 경우: 변경은 메모리에만 있고 파일은 안 건드린다.
    let root = Dir::new("prefs-unusable");
    let bad = root.write("settings.txt", b"version = 9\nprecious = yes\n");
    let mut h = app_with(Settings::default(), None, Args::default());
    h.app.mark_dirty(Instant::now());
    let ctx = h.ctx.clone();
    h.app
        .note_settings_at(&ctx, Instant::now() + Duration::from_secs(100));
    assert_eq!(h.app.settings_save_attempts(), 0);
    assert_eq!(
        std::fs::read(&bad).unwrap(),
        b"version = 9\nprecious = yes\n"
    );
}

fn viewport_input(outer_min: (f32, f32), monitor: Option<(f32, f32)>) -> egui::RawInput {
    let info = egui::ViewportInfo {
        outer_rect: Some(egui::Rect::from_min_size(
            egui::pos2(outer_min.0, outer_min.1),
            egui::vec2(800.0, 600.0),
        )),
        monitor_size: monitor.map(|(w, h)| egui::vec2(w, h)),
        ..egui::ViewportInfo::default()
    };
    let mut input = egui::RawInput::default();
    input.viewports.insert(egui::ViewportId::ROOT, info);
    input
}

#[test]
fn the_window_position_is_saved_only_when_remembering_is_on_and_not_for_a_command_line_position() {
    // 켜짐: 위치가 저장된다(음수 = 왼쪽 모니터).
    let store = Dir::new("prefs-pos-on");
    let mut h = app_with(Settings::default(), Some(&store.0), Args::default());
    h.frame_with(viewport_input((-1200.0, 40.0), Some((1920.0, 1080.0))));
    h.frame();
    h.frame();
    assert_eq!(load_settings(&store.0).window_pos, Some((-1200, 40)));
    // 끔: 저장하지 않는다.
    let store = Dir::new("prefs-pos-off");
    let s = Settings {
        remember_window: false,
        ..Settings::default()
    };
    let mut h = app_with(s, Some(&store.0), Args::default());
    h.frame_with(viewport_input((300.0, 40.0), Some((1920.0, 1080.0))));
    h.frame();
    h.frame();
    assert_eq!(load_settings(&store.0).window_pos, None);
    // --pos·--size로 연 실행: 그 값은 저장하지 않는다(설정의 위치·크기가 그대로).
    let store = Dir::new("prefs-pos-cli");
    let s = Settings {
        window_pos: Some((10, 20)),
        window: Some((900, 700)),
        ..Settings::default()
    };
    let args = Args {
        pos: Some((500, 500)),
        size: Some((640, 480)),
        ..Args::default()
    };
    let mut h = app_with(s, Some(&store.0), args);
    let mut input = viewport_input((500.0, 500.0), Some((1920.0, 1080.0)));
    if let Some(info) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
        info.inner_rect = Some(egui::Rect::from_min_size(
            egui::pos2(500.0, 500.0),
            egui::vec2(640.0, 480.0),
        ));
    }
    h.frame_with(input);
    h.frame();
    h.frame();
    let saved = load_settings(&store.0);
    assert_eq!(
        (saved.window_pos, saved.window),
        (None, None),
        "저장된 설정이 없거나 그대로"
    );
    assert_eq!(h.app.settings().window_pos, Some((10, 20)));
    assert_eq!(h.app.settings().window, Some((900, 700)));
}

#[test]
fn a_restored_position_far_from_the_primary_monitor_is_brought_back_once_but_a_near_one_is_kept() {
    let s = Settings {
        window_pos: Some((9000, 40)),
        ..Settings::default()
    };
    let mut h = app_with(s, None, Args::default());
    h.frame_with(viewport_input((9000.0, 40.0), Some((1920.0, 1080.0))));
    let moved = h
        .commands
        .iter()
        .find_map(|c| match c {
            egui::ViewportCommand::OuterPosition(p) => Some(*p),
            _ => None,
        })
        .expect("주 모니터 안으로 옮기는 명령");
    assert!(moved.x <= 1920.0 && moved.x >= 0.0, "{moved:?}");
    assert_eq!(
        h.app.settings().window_pos,
        Some((moved.x as i32, moved.y as i32))
    );
    // 한 번만 점검한다.
    h.frame_with(viewport_input((9000.0, 40.0), Some((1920.0, 1080.0))));
    assert!(
        !h.commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::OuterPosition(_)))
    );
    // 옆 모니터의 창은 건드리지 않는다.
    let s = Settings {
        window_pos: Some((-1500, 40)),
        ..Settings::default()
    };
    let mut h = app_with(s, None, Args::default());
    h.frame_with(viewport_input((-1500.0, 40.0), Some((1920.0, 1080.0))));
    assert!(
        !h.commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::OuterPosition(_)))
    );
    assert_eq!(h.app.settings().window_pos, Some((-1500, 40)));
}
