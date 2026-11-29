//! M6b 헤드리스 시험: 썸네일 띠·파일 선택창(키 → 코어 명령 → 보이는 칸만 요구 → 텍스처 풀 ≤ 64 → 그리기)·접근성 이름·
//! 뷰포트 공존·디스크 캐시 설정·제어 채널 상태.

use super::*;
use crate::app::thumbs::layout::{self, POOL_MAX};
use tailview_core::{Command, Notice, PickerStep, Settings, ViewMode};

const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// `n`장(`p0001.png`…, 30×40 세로로 긴 쪽)의 폴더. 같은 PNG를 쓴다.
fn many(tag: &str, n: usize) -> Dir {
    let dir = Dir::new(&format!("thumbs-{tag}"));
    let one = dir.png("seed.png", 30, 40);
    let bytes = std::fs::read(&one).unwrap();
    std::fs::remove_file(one).unwrap();
    for i in 1..=n {
        dir.write(&format!("p{i:04}.png"), &bytes);
    }
    dir
}

fn opened(dir: &Dir, first: &str) -> Harness {
    let mut h = Harness::open(Lang::Ko, &dir.0.join(first));
    h.until("목록", |h| {
        h.app.viewer().scanning().is_none() && h.app.viewer().list().len() > 1
    });
    h
}

/// 보이는 칸이 모두 그려질 때까지(만드는 중인 칸 없음).
fn filled(h: &mut Harness) {
    h.until("썸네일 채움", |h| {
        let s = h.app.thumbs.shown;
        s.open && s.end > s.first && s.loading == 0
    });
    h.frame();
}

fn tree_nodes(h: &mut Harness) -> Vec<(egui::Role, String)> {
    let ctx = h.ctx.clone();
    ctx.enable_accesskit();
    let mut last = Vec::new();
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, h.size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| h.app.draw(ui));
        out.textures_delta.clear();
        if let Some(update) = out.platform_output.accesskit_update {
            last = update
                .nodes
                .iter()
                .filter_map(|(_, n)| n.label().map(|l| (n.role(), l.to_owned())))
                .collect();
        }
    }
    last
}

// ---- 배치(순수) ----

#[test]
fn visible_cells_never_exceed_the_texture_pool_at_any_window_size() {
    let sizes = [
        (1.0, 1.0),
        (100.0, 60.0),
        (320.0, 240.0),
        (800.0, 600.0),
        (1920.0, 1080.0),
        (2560.0, 1440.0),
        (3840.0, 2160.0),
        (7680.0, 4320.0),
        (16_000.0, 9_000.0),
        (f32::NAN, 500.0),
        (500.0, f32::INFINITY),
        (-5.0, 300.0),
    ];
    for (w, h) in sizes {
        let g = layout::grid_for(w, h);
        assert!(
            g.cols >= 1 && g.pitch_x > 0.0 && g.pitch_y > 0.0 && g.box_side > 0.0,
            "{w}x{h}: {g:?}"
        );
        // 아무 스크롤 위치에서도 보이는 칸 수가 상한 이하다.
        for scroll in [0.0, 0.3, 17.5, 1234.5, 99_999.0] {
            let (a, b) = layout::grid_range(&g, scroll, h.max(1.0), 100_000);
            let rows_shown = if h.is_finite() { b - a } else { 0 };
            assert!(
                rows_shown <= POOL_MAX || !h.is_finite(),
                "{w}x{h} scroll {scroll}: {rows_shown}"
            );
        }
        let pitch = layout::strip_pitch(w);
        for scroll in [0.0, 0.3, 17.5, 1234.5] {
            let (a, b) = layout::strip_range(scroll, w.max(1.0), pitch, 100_000);
            if w.is_finite() {
                assert!(b - a <= POOL_MAX, "{w}: 띠 {}", b - a);
            }
        }
    }
}

#[test]
fn strip_and_grid_ranges_cover_exactly_what_is_on_screen() {
    // 칸 100 px, 창 300 px: 맨 앞은 0..3, 절반 걸친 위치는 한 칸 더.
    assert_eq!(layout::strip_range(0.0, 300.0, 100.0, 50), (0, 3));
    assert_eq!(layout::strip_range(50.0, 300.0, 100.0, 50), (0, 4));
    assert_eq!(layout::strip_range(4650.0, 300.0, 100.0, 50), (46, 50));
    assert_eq!(layout::strip_range(0.0, 300.0, 100.0, 0), (0, 0));
    assert_eq!(layout::strip_range(f32::NAN, 300.0, 100.0, 5), (0, 0));
    // 가운데로 오게, 끝에서는 끝에 붙게.
    assert!((layout::strip_center(10, 100.0, 300.0, 50) - 900.0).abs() < 1e-3);
    assert_eq!(layout::strip_center(0, 100.0, 300.0, 50), 0.0);
    assert!((layout::strip_center(49, 100.0, 300.0, 50) - 4700.0).abs() < 1e-3);
    assert_eq!(layout::clamp_scroll(-5.0, 1000.0, 300.0), 0.0);
    assert_eq!(layout::clamp_scroll(f32::NAN, 1000.0, 300.0), 0.0);
    assert_eq!(layout::clamp_scroll(9999.0, 1000.0, 300.0), 700.0);
    assert_eq!(layout::clamp_scroll(10.0, 100.0, 300.0), 0.0);
    let g = layout::grid_for(800.0, 400.0);
    // 커서를 아래로 옮기면 그 줄이 맨 아래에 닿게만 밀린다. 보이는 줄이면 그대로.
    let n = 500;
    let row = 6;
    let idx = row * g.cols;
    let s = layout::grid_reveal(&g, 0.0, 400.0, n, idx, false);
    assert!(
        (s - ((row + 1) as f32 * g.pitch_y - 400.0)).abs() < 1e-3,
        "{s}"
    );
    assert_eq!(layout::grid_reveal(&g, s, 400.0, n, idx, false), s);
    assert_eq!(layout::grid_reveal(&g, 0.0, 400.0, n, 0, false), 0.0);
    assert!(layout::grid_reveal(&g, 0.0, 400.0, n, idx, true) > 0.0);
}

// ---- 띠 ----

#[test]
fn the_strip_is_hidden_by_default_and_costs_nothing() {
    let d = many("off", 5);
    let mut h = opened(&d, "p0001.png");
    for _ in 0..3 {
        h.frame();
    }
    assert!(!h.app.thumbs.shown.open && h.app.thumbs.service().is_none());
    assert!(h.app.thumbs.height == 0.0);
}

#[test]
fn l_shows_the_strip_with_a_thumbnail_per_visible_cell_and_shrinks_the_view_area() {
    let d = many("strip", 12);
    let mut h = opened(&d, "p0001.png");
    h.until("그림", |h| h.app.viewer().image().is_some());
    h.frame();
    let before = h.app.viewer().layout()[0].rect;
    h.frame_events(tap(egui::Key::L, NONE));
    assert!(h.app.viewer().thumb_strip_on());
    filled(&mut h);
    let s = h.app.thumbs.shown;
    assert!(s.open && !s.grid);
    assert_eq!(s.ready, s.end - s.first, "{s:?}");
    assert_eq!(s.textures, s.ready);
    assert!(s.end - s.first <= 12);
    // 패널이 보기 영역을 줄였다: 그림이 패널 위쪽 안에 들어가고 이전보다 작다.
    h.frame();
    let after = h.app.viewer().layout()[0].rect;
    assert!(
        after.min.y + after.size.y <= SIZE.y - layout::STRIP_H + 0.5,
        "{after:?}"
    );
    // 한가운데 놓인 작은 그림이 남은 영역의 가운데로 올라갔다.
    assert!(after.min.y < before.min.y, "{before:?} → {after:?}");
    assert!((h.app.thumbs.height - layout::STRIP_H).abs() < 0.5);
    // 다시 L: 숨고 텍스처·요구를 놓는다.
    h.frame_events(tap(egui::Key::L, NONE));
    h.frame();
    assert!(!h.app.thumbs.shown.open);
    assert_eq!(h.app.thumbs.pool_len(), 0);
}

#[test]
fn a_thousand_files_request_and_hold_only_what_is_visible() {
    let d = many("big", 1000);
    let mut h = opened(&d, "p0001.png");
    h.app.run(Command::ToggleThumbs);
    filled(&mut h);
    let svc = h.app.thumbs.service().expect("서비스");
    let stats = svc.stats();
    // 요구는 보이는 칸 + 여유뿐이다(1000장이 아니다).
    assert!(stats.requested <= 256, "{stats:?}");
    assert!(h.app.thumbs.shown.textures <= POOL_MAX);
    // 끝까지 휠로 굴려도 텍스처 수는 상한 이하이고 요구도 계속 작다.
    for _ in 0..40 {
        h.frame_events(vec![
            egui::Event::PointerMoved(egui::pos2(300.0, SIZE.y - 40.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -400.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: NONE,
            },
        ]);
        h.frame();
        assert!(h.app.thumbs.shown.textures <= POOL_MAX);
    }
    assert!(h.app.thumbs.shown.first > 100, "{:?}", h.app.thumbs.shown);
    filled(&mut h);
    assert!(
        h.app.thumbs.peak_textures <= POOL_MAX,
        "{}",
        h.app.thumbs.peak_textures
    );
    // 보이는 곳이 옮겨 갔으니 처음 칸들은 더 이상 원하지 않는다.
    assert!(h.app.thumbs.service().expect("서비스").stats().pending <= 256);
}

#[test]
fn clicking_a_cell_goes_to_that_file() {
    let d = many("click", 20);
    let mut h = opened(&d, "p0001.png");
    h.app.run(Command::ToggleThumbs);
    filled(&mut h);
    let pitch = layout::strip_pitch(SIZE.x);
    let k = 3;
    let at = egui::pos2(
        layout::GAP / 2.0 + k as f32 * pitch - h.app.thumbs.scroll + (pitch - layout::GAP) / 2.0,
        SIZE.y - layout::STRIP_H + layout::GAP + 30.0,
    );
    let btn = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: NONE,
    };
    h.frame_events(vec![egui::Event::PointerMoved(at)]);
    h.frame_events(vec![btn(true)]);
    h.frame_events(vec![btn(false)]);
    assert_eq!(h.app.viewer().list().current_index(), Some(k));
    h.until("디코드", |h| h.app.viewer().image().is_some());
    // 현재 칸이 바뀌면 띠가 따라간다(가운데로): 먼 칸으로 이동하면 보이는 구간이 옮겨 간다.
    h.app.run(Command::Last);
    h.frame();
    h.frame();
    let s = h.app.thumbs.shown;
    assert!(
        s.end == 20 && s.first > 0,
        "마지막 칸이 보이게 따라갔다: {s:?}"
    );
}

// ---- 선택창 ----

#[test]
fn the_picker_moves_a_cursor_by_keys_and_enter_opens_and_escape_closes() {
    let d = many("picker", 60);
    let mut h = opened(&d, "p0001.png");
    h.frame_events(tap(egui::Key::L, egui::Modifiers::COMMAND));
    assert!(h.app.viewer().picker_open());
    filled(&mut h);
    let s = h.app.thumbs.shown;
    assert!(s.grid && s.end - s.first <= POOL_MAX, "{s:?}");
    let cols = layout::grid_for(SIZE.x, layout::grid_panel_height(SIZE.y) - layout::HEADER_H).cols;
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    h.frame_events(tap(egui::Key::ArrowDown, NONE));
    assert_eq!(h.app.viewer().picker_cursor(), Some(1 + cols));
    assert_eq!(
        h.app.viewer().list().current_index(),
        Some(0),
        "커서를 옮겨도 보던 파일은 그대로"
    );
    h.frame_events(tap(egui::Key::End, NONE));
    assert_eq!(h.app.viewer().picker_cursor(), Some(59));
    h.frame_events(tap(egui::Key::Home, NONE));
    h.frame_events(tap(egui::Key::ArrowLeft, NONE));
    assert_eq!(h.app.viewer().picker_cursor(), Some(0));
    h.frame_events(tap(egui::Key::ArrowDown, NONE));
    h.frame_events(tap(egui::Key::Enter, NONE));
    assert!(!h.app.viewer().picker_open());
    assert_eq!(h.app.viewer().list().current_index(), Some(cols));
    // Esc는 아무것도 바꾸지 않고 닫는다.
    h.frame_events(tap(egui::Key::L, egui::Modifiers::COMMAND));
    h.frame_events(tap(egui::Key::End, NONE));
    h.frame_events(tap(egui::Key::Escape, NONE));
    assert!(!h.app.viewer().picker_open());
    assert_eq!(h.app.viewer().list().current_index(), Some(cols));
    // 닫힌 뒤의 방향키는 다시 보통 이동이다.
    h.until("그림", |h| h.app.viewer().image().is_some());
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    assert_eq!(h.app.viewer().list().current_index(), Some(cols + 1));
}

#[test]
fn the_picker_keeps_the_cursor_cell_visible_while_it_moves_far() {
    let d = many("picker-far", 300);
    let mut h = opened(&d, "p0001.png");
    h.app.run(Command::TogglePicker);
    filled(&mut h);
    h.app.run(Command::PickerMove(PickerStep::End));
    h.frame();
    h.frame();
    let s = h.app.thumbs.shown;
    assert!(s.first <= 299 && s.end == 300, "끝 칸이 보인다: {s:?}");
    assert!(s.textures <= POOL_MAX);
}

#[test]
fn a_broken_file_gets_a_failed_cell_that_is_named_and_the_rest_still_load() {
    let d = many("fail", 5);
    d.write("p0003.png", b"\x89PNG\r\n\x1a\nnot really");
    let mut h = opened(&d, "p0001.png");
    h.app.run(Command::ToggleThumbs);
    filled(&mut h);
    let s = h.app.thumbs.shown;
    assert_eq!((s.ready, s.failed), (4, 1), "{s:?}");
    let nodes = tree_nodes(&mut h);
    let failed = nodes
        .iter()
        .find(|(r, l)| *r == egui::Role::ListBoxOption && l.contains("p0003.png"));
    let (_, label) = failed.expect("실패 칸의 이름");
    assert!(label.contains("썸네일 실패"), "{label}");
}

#[test]
fn cells_and_the_list_have_accessible_names_in_both_languages() {
    let d = many("a11y", 4);
    for lang in [Lang::Ko, Lang::En] {
        let mut h = Harness::open(lang, &d.0.join("p0002.png"));
        h.until("목록", |h| h.app.viewer().list().len() == 4);
        h.app.run(Command::ToggleThumbs);
        filled(&mut h);
        let nodes = tree_nodes(&mut h);
        assert!(
            nodes
                .iter()
                .any(|(r, l)| *r == egui::Role::ListBox && l == text(lang, MsgKey::ThumbListLabel)),
            "{nodes:?}"
        );
        let cur = tr(
            lang,
            MsgKey::ThumbCell,
            &[("position", "2"), ("name", "p0002.png")],
        );
        let want = format!("{cur}, {}", text(lang, MsgKey::ThumbCurrent));
        assert!(
            nodes
                .iter()
                .any(|(r, l)| *r == egui::Role::ListBoxOption && *l == want),
            "{want}: {nodes:?}"
        );
        let other = tr(
            lang,
            MsgKey::ThumbCell,
            &[("position", "3"), ("name", "p0003.png")],
        );
        assert!(nodes.iter().any(|(_, l)| *l == other), "{other}");
    }
}

#[test]
fn the_picker_draws_its_hint_from_the_message_table() {
    let d = many("hint", 6);
    let mut h = opened(&d, "p0001.png");
    h.app.run(Command::TogglePicker);
    filled(&mut h);
    let hint = text(Lang::Ko, MsgKey::ThumbPickerHint);
    assert!(h.texts.iter().any(|t| t.contains(hint)), "{:?}", h.texts);
    assert!(h.texts.iter().any(|t| t.contains("1 / 6")), "{:?}", h.texts);
}

// ---- 두 쪽·웹툰 공존 ----

#[test]
fn the_strip_coexists_with_spread_and_webtoon_without_changing_their_behaviour() {
    let d = many("modes", 8);
    let mut h = opened(&d, "p0001.png");
    h.frame_events(tap(egui::Key::L, NONE));
    h.frame_events(tap(egui::Key::T, NONE));
    h.until("두 쪽", |h| {
        !h.app.is_busy() && h.app.viewer().layout().len() == 2
    });
    filled(&mut h);
    for p in h.app.viewer().layout() {
        assert!(
            p.rect.min.y + p.rect.size.y <= SIZE.y - layout::STRIP_H + 0.5,
            "{p:?}"
        );
    }
    // 두 쪽 보기에서 칸을 눌러도 쌍 위상을 지키며 이동한다.
    h.app.run(Command::GoTo(5));
    assert!(h.app.viewer().spread_active());
    assert!(
        h.app
            .viewer()
            .list()
            .current_index()
            .is_some_and(|i| i == 4 || i == 5)
    );
    h.frame_events(tap(egui::Key::T, NONE));
    h.frame_events(tap(egui::Key::M, NONE));
    assert_eq!(h.app.viewer().state().mode, ViewMode::Webtoon);
    h.until("웹툰 장", |h| !h.app.viewer().webtoon_pages().is_empty());
    h.frame();
    // 웹툰의 보이는 장은 줄어든 뷰포트(패널 위) 안에만 그려진다.
    for p in h.app.viewer().layout() {
        assert!(p.rect.min.y < SIZE.y - layout::STRIP_H + 0.5, "{p:?}");
    }
    h.app.run(Command::GoTo(6));
    assert_eq!(h.app.viewer().list().current_index(), Some(6));
    assert!(h.app.thumbs.shown.textures <= POOL_MAX);
}

// ---- 디스크 캐시 설정 ----

fn app_with_store(store: &Dir, open: &Path) -> Harness {
    let ctx = egui::Context::default();
    let app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        Args {
            open: Some(open.to_path_buf()),
            ..Args::default()
        },
        Instant::now(),
        Settings::default(),
        Some(store.0.clone()),
    );
    let mut h = Harness::from_app(ctx, app);
    h.until("목록", |h| {
        h.app.viewer().scanning().is_none() && h.app.viewer().list().len() > 1
    });
    h
}

fn thumb_files(store: &Dir) -> usize {
    std::fs::read_dir(store.0.join("thumbs")).map_or(0, |d| {
        d.flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "tvt"))
            .count()
    })
}

#[test]
fn the_disk_cache_fills_can_be_turned_off_and_cleared_with_a_notice() {
    let d = many("disk", 6);
    let store = Dir::new("thumbs-disk-store");
    let mut h = app_with_store(&store, &d.0.join("p0001.png"));
    h.app.run(Command::ToggleThumbs);
    filled(&mut h);
    // 쓰기는 비동기다: 곧 파일이 생긴다.
    h.until("디스크에 씀", |_| thumb_files(&store) == 6);
    // 끄면 새 썸네일은 디스크에 안 간다(메모리에는 있다). 지우면 파일이 없어지고 알림에 수가 나온다.
    h.app.run(Command::ToggleThumbDiskCache);
    h.frame();
    h.app.run(Command::ClearThumbCache);
    h.frame();
    assert_eq!(thumb_files(&store), 0);
    let notice = h.app.viewer().notice().copied();
    assert_eq!(notice, Some(Notice::ThumbCacheCleared(6)));
    assert_eq!(
        notice.map(|n| n.message(Lang::Ko)),
        Some("썸네일 캐시를 지웠습니다 (6개 파일)".to_owned())
    );
}

#[test]
fn clearing_works_before_any_panel_was_opened_and_without_a_cache_folder() {
    let d = many("disk2", 3);
    let store = Dir::new("thumbs-disk2-store");
    let mut h = app_with_store(&store, &d.0.join("p0001.png"));
    std::fs::create_dir_all(store.0.join("thumbs")).unwrap();
    std::fs::write(store.0.join("thumbs").join("0000.tvt"), b"x").unwrap();
    h.app.run(Command::ClearThumbCache);
    assert!(matches!(
        h.app.viewer().notice(),
        Some(Notice::ThumbCacheCleared(_))
    ));
    // 설정 폴더가 없는 앱(헤드리스)은 지울 것이 없다.
    let mut none = Harness::open(Lang::Ko, &d.0.join("p0001.png"));
    none.app.run(Command::ClearThumbCache);
    assert_eq!(
        none.app.viewer().notice().copied(),
        Some(Notice::ThumbCacheCleared(0))
    );
}

#[test]
fn the_strip_setting_is_saved_and_restored() {
    let d = many("save", 3);
    let store = Dir::new("thumbs-save-store");
    let mut h = app_with_store(&store, &d.0.join("p0001.png"));
    h.app.save_delay = Duration::ZERO;
    h.app.run(Command::ToggleThumbs);
    h.frame();
    h.frame();
    h.app.save_settings_now();
    assert!(
        tailview_core::load_settings(&store.0)
            .view_options()
            .thumb_strip
    );
}

// ---- 제어 채널 상태 ----

#[cfg(feature = "control")]
#[test]
fn the_control_state_reports_the_thumbnail_panel_read_only() {
    let d = many("state", 9);
    let mut h = opened(&d, "p0001.png");
    let off = h.app.state_json();
    assert_eq!(off["thumbs"]["open"], false);
    assert_eq!(off["thumbs"]["pool_max"], POOL_MAX);
    h.app.run(Command::TogglePicker);
    filled(&mut h);
    let on = h.app.state_json();
    let t = &on["thumbs"];
    assert_eq!(
        (t["picker"].clone(), t["open"].clone()),
        (true.into(), true.into())
    );
    assert_eq!(t["ready"], 9);
    assert_eq!(t["failed"], 0);
    assert!(t["stats"]["requested"].as_u64().unwrap() >= 9, "{t}");
    assert!(t["textures"].as_u64().unwrap() <= POOL_MAX as u64);
    assert_eq!(t["watching"], true);
    // 켜고 끄는 명령은 원격으로 부를 수 없다.
    for id in [
        "ui.thumbs",
        "ui.picker",
        "ui.thumb_cache",
        "ui.thumb_cache_clear",
        "list.watch",
        "nav.goto",
    ] {
        assert!(tailview_core::remote_command(id, None).is_err(), "{id}");
    }
}

#[test]
fn a_real_run_keeps_the_thumbnail_cache_in_the_cache_location_and_only_when_saving_is_allowed() {
    use std::ffi::OsString;
    let env = |k: &str| match k {
        "HOME" => Some(OsString::from("/Users/me")),
        "XDG_CACHE_HOME" => Some(OsString::from("/x/cache")),
        "LOCALAPPDATA" => Some(OsString::from("C:\\Users\\me\\AppData\\Local")),
        _ => None,
    };
    assert_eq!(
        super::super::thumb_cache_dir(false, &env),
        None,
        "저장이 막힌 실행은 디스크 캐시가 없다"
    );
    let dir = super::super::thumb_cache_dir(true, &env).unwrap();
    let text = dir.to_string_lossy().replace('\\', "/");
    assert!(
        text.contains("Caches/tailview/thumbs")
            || text.contains("cache/tailview/thumbs")
            || text.contains("AppData/Local"),
        "{text}"
    );
    assert!(
        !text.contains("Application Support") && !text.contains("Roaming"),
        "{text}"
    );
    // 격리 실행(TAILVIEW_SETTINGS_DIR)은 그 폴더 아래로 모은다.
    let iso = |k: &str| match k {
        "TAILVIEW_SETTINGS_DIR" if cfg!(windows) => Some(OsString::from("C:\\iso")),
        "TAILVIEW_SETTINGS_DIR" => Some(OsString::from("/tmp/iso")),
        _ => env(k),
    };
    let dir = super::super::thumb_cache_dir(true, &iso).unwrap();
    assert!(
        dir.to_string_lossy().contains("iso") && dir.ends_with("thumbs"),
        "{dir:?}"
    );
}

/// 휴지통 시늉: 파일을 실제로 지운다.
#[derive(Debug)]
struct RemovingTrash;

impl tailview_core::Trasher for RemovingTrash {
    fn trash(&self, path: &Path) -> Result<(), tailview_core::ViewerError> {
        std::fs::remove_file(path).map_err(Into::into)
    }
}

#[test]
fn deleting_a_picture_in_the_app_also_removes_its_thumbnail_from_the_disk_cache() {
    let d = many("forget", 6);
    let store = Dir::new("thumbs-forget-store");
    let mut h = app_with_store(&store, &d.0.join("p0001.png"));
    h.app.set_trasher(Arc::new(RemovingTrash));
    h.app.run(Command::ToggleThumbs);
    filled(&mut h);
    h.until("디스크에 씀", |_| thumb_files(&store) == 6);
    h.app.run(Command::Delete);
    h.app.run(Command::DeleteConfirm);
    h.frame();
    assert!(!d.0.join("p0001.png").exists());
    assert_eq!(
        thumb_files(&store),
        5,
        "지운 사진의 썸네일 파일이 남지 않는다"
    );
    // 서비스가 아직 없을 때도(패널을 안 연 앱) 그 파일만 지운다.
    let mut cold = app_with_store(&store, &d.0.join("p0002.png"));
    cold.app.set_trasher(Arc::new(RemovingTrash));
    cold.app.run(Command::Delete);
    cold.app.run(Command::DeleteConfirm);
    assert_eq!(thumb_files(&store), 4);
}
