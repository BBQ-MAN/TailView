use super::*;
use crate::command::{COMMANDS, Key, KeyChord, Keymap, Mods, find_command};
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat};
use crate::source::SourceId;
use std::sync::Arc;

fn img(w: u32, h: u32) -> Arc<DecodedImage> {
    Arc::new(DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: w,
            height: h,
            bytes: vec![],
        }),
        width: w,
        height: h,
        source_width: w,
        source_height: h,
        color: ColorInfo::default(),
        orientation: Orientation::Normal,
        level: Level::Screen,
    })
}

fn loaded(w: u32, h: u32, viewport: (f32, f32)) -> Viewer {
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(viewport.0, viewport.1),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open("/x/a.png".into()));
    v.on_decoded(
        &SourceId::File {
            path: "/x/a.png".into(),
        },
        img(w, h),
    );
    v
}

fn rect(v: &Viewer) -> Rect {
    v.layout().first().map(|p| p.rect).unwrap_or_default()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

fn alt(c: char) -> KeyChord {
    KeyChord {
        key: Key::Char(c),
        mods: Mods {
            primary: false,
            shift: false,
            alt: true,
        },
    }
}

// ---- #C2 늘리기 ----

#[test]
fn small_images_stay_100_percent_until_stretch_is_on() {
    let mut v = loaded(200, 100, (1000.0, 1000.0));
    assert!(close(v.zoom_percent(), 100.0));
    v.execute(Command::ToggleStretch);
    let r = rect(&v);
    assert!(close(r.size.x, 1000.0) && close(r.size.y, 500.0), "{r:?}");
    assert!(close(v.zoom_percent(), 500.0));
    v.execute(Command::ToggleStretch);
    assert!(close(v.zoom_percent(), 100.0));
}

#[test]
fn stretch_does_not_change_images_that_are_already_larger_than_the_window() {
    let mut v = loaded(2000, 1000, (1000.0, 1000.0));
    let before = v.zoom_percent();
    v.execute(Command::ToggleStretch);
    assert!(close(v.zoom_percent(), before));
}

#[test]
fn stretch_follows_the_window_size_so_the_fixed_scale_is_the_fit_scale() {
    let mut v = loaded(200, 100, (1000.0, 1000.0));
    v.execute(Command::ToggleStretch);
    v.set_viewport(Viewport {
        size: Vec2::new(400.0, 400.0),
        pixels_per_point: 1.0,
    });
    assert!(close(v.zoom_percent(), 200.0));
}

// ---- #C3 단계·미세 확대, 꽉 차게에서 멈춤 ----

#[test]
fn step_zoom_walks_the_preset_table_in_both_directions() {
    let mut v = loaded(4000, 3000, (800.0, 600.0)); // 맞춤 = 20%
    v.execute(Command::ZoomInStep);
    assert!(close(v.zoom_percent(), 25.0), "{}", v.zoom_percent());
    v.execute(Command::ZoomInStep);
    assert!(close(v.zoom_percent(), 33.0));
    v.execute(Command::ZoomInStep);
    assert!(close(v.zoom_percent(), 50.0));
    v.execute(Command::ZoomOutStep);
    assert!(close(v.zoom_percent(), 33.0));
    // 맨 끝에서 더 가면 그대로(패닉·0 없음).
    for _ in 0..40 {
        v.execute(Command::ZoomInStep);
    }
    assert!(close(v.zoom_percent(), 3200.0));
    for _ in 0..40 {
        v.execute(Command::ZoomOutStep);
    }
    assert!(close(v.zoom_percent(), 2.0));
}

#[test]
fn fine_zoom_moves_exactly_one_percent_and_respects_the_limits() {
    let mut v = loaded(4000, 3000, (800.0, 600.0));
    v.execute(Command::Actual);
    v.execute(Command::ZoomInFine);
    assert!(close(v.zoom_percent(), 101.0), "{}", v.zoom_percent());
    v.execute(Command::ZoomOutFine);
    v.execute(Command::ZoomOutFine);
    assert!(close(v.zoom_percent(), 99.0));
    for _ in 0..200 {
        v.execute(Command::ZoomOutFine);
    }
    assert!(close(v.zoom_percent(), 2.0));
}

#[test]
fn zooming_in_past_the_fit_scale_stops_there_once() {
    // 4000×3000을 800×600에 맞추면 20%. 10%에서 4배 확대는 40%가 아니라 20%에서 멈춘다.
    let mut v = loaded(4000, 3000, (800.0, 600.0));
    v.execute(Command::ZoomAt {
        factor: 0.5,
        cursor: Vec2::new(400.0, 300.0),
    });
    assert!(close(v.zoom_percent(), 10.0));
    v.execute(Command::ZoomAt {
        factor: 4.0,
        cursor: Vec2::new(400.0, 300.0),
    });
    assert!(close(v.zoom_percent(), 20.0), "{}", v.zoom_percent());
    // 한 번 더 굴리면 지나간다.
    v.execute(Command::ZoomIn);
    assert!(close(v.zoom_percent(), 25.0), "{}", v.zoom_percent());
}

#[test]
fn zooming_out_past_the_fit_scale_also_stops_there() {
    let mut v = loaded(4000, 3000, (800.0, 600.0));
    v.execute(Command::Actual); // 100%
    v.execute(Command::ZoomAt {
        factor: 0.01,
        cursor: Vec2::new(400.0, 300.0),
    });
    assert!(close(v.zoom_percent(), 20.0), "{}", v.zoom_percent());
}

#[test]
fn small_wheel_ticks_accumulate_before_passing_the_fit_scale() {
    let mut v = loaded(4000, 3000, (800.0, 600.0));
    v.execute(Command::ZoomAt {
        factor: 0.5,
        cursor: Vec2::new(400.0, 300.0),
    });
    v.execute(Command::ZoomAt {
        factor: 4.0,
        cursor: Vec2::new(400.0, 300.0),
    }); // 20%에서 멈춤
    let tick = Command::ZoomAt {
        factor: 1.05,
        cursor: Vec2::new(400.0, 300.0),
    };
    v.execute(tick.clone());
    assert!(close(v.zoom_percent(), 20.0), "첫 눈금은 붙잡힌다");
    for _ in 0..4 {
        v.execute(tick.clone());
    }
    assert!(
        v.zoom_percent() > 20.5,
        "충분히 굴리면 지나간다: {}",
        v.zoom_percent()
    );
}

#[test]
fn turning_the_pause_off_lets_zoom_pass_the_fit_scale_directly() {
    let mut v = loaded(4000, 3000, (800.0, 600.0));
    let mut o = *v.options();
    o.pause_at_fit = false;
    v.set_options(o);
    v.execute(Command::ZoomAt {
        factor: 0.5,
        cursor: Vec2::new(400.0, 300.0),
    });
    v.execute(Command::ZoomAt {
        factor: 4.0,
        cursor: Vec2::new(400.0, 300.0),
    });
    assert!(close(v.zoom_percent(), 40.0), "{}", v.zoom_percent());
}

#[test]
fn step_zoom_ignores_the_pause_because_the_user_picked_the_step() {
    let mut v = loaded(4000, 3000, (800.0, 600.0));
    v.execute(Command::ZoomInStep); // 20 → 25 (맞춤을 지나지 않음)
    v.execute(Command::ZoomOutStep); // 25 → 10? 아니다: 25보다 작은 가장 큰 단계는 10
    assert!(close(v.zoom_percent(), 10.0), "{}", v.zoom_percent());
}

// ---- #C4 중앙 기준 ----

#[test]
fn large_images_start_centered_or_at_the_top_left_by_option() {
    let mut v = loaded(4000, 3000, (800.0, 600.0));
    v.execute(Command::Actual);
    let r = rect(&v);
    assert!(close(r.min.x, (800.0 - 4000.0) / 2.0), "중앙 기준: {r:?}");
    v.execute(Command::ToggleCenterLarge);
    v.execute(Command::Actual);
    let r = rect(&v);
    assert!(
        close(r.min.x, 0.0) && close(r.min.y, 0.0),
        "왼쪽 위 기준: {r:?}"
    );
}

#[test]
fn top_left_anchor_keeps_small_axes_centered() {
    let mut v = loaded(4000, 300, (800.0, 600.0));
    v.execute(Command::ToggleCenterLarge);
    v.execute(Command::Actual);
    let r = rect(&v);
    assert!(close(r.min.x, 0.0), "넓은 축은 왼쪽 끝: {r:?}");
    assert!(
        close(r.min.y, (600.0 - 300.0) / 2.0),
        "작은 축은 가운데: {r:?}"
    );
}

#[test]
fn a_newly_opened_image_uses_the_anchor_option() {
    let mut v = loaded(100, 100, (800.0, 600.0));
    let mut o = *v.options();
    o.center_large = false;
    v.set_options(o);
    v.set_default_zoom(ZoomMode::Actual);
    v.execute(Command::Open("/x/b.png".into()));
    v.on_decoded(
        &SourceId::File {
            path: "/x/b.png".into(),
        },
        img(3000, 2000),
    );
    let r = rect(&v);
    assert!(close(r.min.x, 0.0) && close(r.min.y, 0.0), "{r:?}");
}

// ---- #C7 위치 이동·페이지 스크롤 ----

#[test]
fn nine_anchors_put_a_large_image_against_the_matching_edges() {
    let mut v = loaded(4000, 3000, (800.0, 600.0));
    v.execute(Command::Actual);
    let (w, h) = (4000.0, 3000.0);
    for (a, x, y) in [
        (Anchor::TopLeft, 0.0, 0.0),
        (Anchor::Top, (800.0 - w) / 2.0, 0.0),
        (Anchor::TopRight, 800.0 - w, 0.0),
        (Anchor::Left, 0.0, (600.0 - h) / 2.0),
        (Anchor::Center, (800.0 - w) / 2.0, (600.0 - h) / 2.0),
        (Anchor::Right, 800.0 - w, (600.0 - h) / 2.0),
        (Anchor::BottomLeft, 0.0, 600.0 - h),
        (Anchor::Bottom, (800.0 - w) / 2.0, 600.0 - h),
        (Anchor::BottomRight, 800.0 - w, 600.0 - h),
    ] {
        v.execute(Command::MoveTo(a));
        let r = rect(&v);
        assert!(close(r.min.x, x) && close(r.min.y, y), "{a:?}: {r:?}");
    }
}

#[test]
fn anchors_also_place_images_smaller_than_the_window() {
    let mut v = loaded(200, 100, (800.0, 600.0));
    v.execute(Command::MoveTo(Anchor::TopLeft));
    let r = rect(&v);
    assert!(close(r.min.x, 0.0) && close(r.min.y, 0.0), "{r:?}");
    v.execute(Command::MoveTo(Anchor::BottomRight));
    let r = rect(&v);
    assert!(close(r.min.x, 600.0) && close(r.min.y, 500.0), "{r:?}");
    // 끌어서 움직이면 경계 안으로 풀린다(표지가 남지 않는다).
    v.execute(Command::Pan {
        delta: Vec2::new(5.0, 5.0),
    });
    assert!(rect(&v).min.x.is_finite());
}

#[test]
fn a_page_scroll_moves_90_percent_of_the_window_and_stops_at_the_end() {
    let mut v = loaded(800, 3000, (800.0, 600.0));
    v.execute(Command::Actual);
    v.execute(Command::MoveTo(Anchor::Top));
    assert!(v.can_scroll_down() && !v.can_scroll_up());
    v.execute(Command::PageDown);
    assert!(close(rect(&v).min.y, -540.0), "{:?}", rect(&v));
    assert!(v.can_scroll_up());
    for _ in 0..10 {
        v.execute(Command::PageDown);
    }
    assert!(!v.can_scroll_down(), "끝: {:?}", rect(&v));
    assert!(close(rect(&v).min.y, 600.0 - 3000.0));
    v.execute(Command::PageUp);
    assert!(close(rect(&v).min.y, 600.0 - 3000.0 + 540.0));
}

#[test]
fn space_scrolls_a_tall_image_then_goes_to_the_next_image_at_the_end() {
    let mut v = loaded(800, 1500, (800.0, 600.0));
    v.execute(Command::Actual);
    v.execute(Command::MoveTo(Anchor::Top));
    let keymap = Keymap::default_keymap();
    let space = KeyChord {
        key: Key::Space,
        mods: Mods::default(),
    };
    let first = keymap
        .resolve(ViewMode::Single, space, &v)
        .map(|d| d.id.as_str());
    assert_eq!(first, Some("view.page_down"));
    for _ in 0..4 {
        v.execute(Command::PageDown);
    }
    assert!(!v.can_scroll_down());
    // 끝이면 페이지 스크롤은 꺼지고(다음 사진이 있으면 다음 사진, 없으면 아무 명령도 없다).
    let at_end = keymap
        .resolve(ViewMode::Single, space, &v)
        .map(|d| d.id.as_str());
    assert_ne!(at_end, Some("view.page_down"));
}

#[test]
fn shift_space_scrolls_up() {
    let v = loaded(800, 1500, (800.0, 600.0));
    let mut v = v;
    v.execute(Command::Actual);
    v.execute(Command::MoveTo(Anchor::Bottom));
    let chord = KeyChord {
        key: Key::Space,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    };
    let id = Keymap::default_keymap()
        .resolve(ViewMode::Single, chord, &v)
        .map(|d| d.id.as_str());
    assert_eq!(id, Some("view.page_up"));
}

// ---- #C8 휠 속도 ----

#[test]
fn wheel_speed_steps_through_the_table_and_saturates() {
    let mut v = Viewer::new();
    assert_eq!(v.options().wheel_percent, 100);
    v.execute(Command::WheelFaster);
    assert_eq!(v.options().wheel_percent, 150);
    for _ in 0..20 {
        v.execute(Command::WheelFaster);
    }
    assert_eq!(v.options().wheel_percent, 400);
    for _ in 0..20 {
        v.execute(Command::WheelSlower);
    }
    assert_eq!(v.options().wheel_percent, 25);
}

#[test]
fn an_invalid_wheel_speed_from_settings_becomes_the_default() {
    let mut v = Viewer::new();
    let o = ViewOptions {
        wheel_percent: 7,
        ..ViewOptions::default()
    };
    v.set_options(o);
    assert_eq!(v.options().wheel_percent, 100);
}

// ---- #D2 테두리, #D3 창 맞추기 ----

#[test]
fn borderless_toggles_and_reports_the_decoration_effect_but_is_not_kept_from_settings() {
    let mut v = Viewer::new();
    assert_eq!(
        v.execute(Command::ToggleBorderless),
        vec![Effect::SetDecorations(false)]
    );
    assert!(v.options().borderless);
    assert_eq!(
        v.execute(Command::ToggleBorderless),
        vec![Effect::SetDecorations(true)]
    );
    let o = ViewOptions {
        borderless: true,
        ..ViewOptions::default()
    };
    v.set_options(o);
    assert!(!v.options().borderless, "세션 값은 저장·복원하지 않는다");
}

#[test]
fn fit_window_asks_for_the_image_size_at_the_current_zoom() {
    let mut v = loaded(640, 480, (800.0, 600.0));
    assert_eq!(
        v.execute(Command::FitWindow),
        vec![Effect::ResizeWindow {
            width: 640,
            height: 480
        }]
    );
    v.execute(Command::ZoomInStep); // 100 → 150%
    v.execute(Command::ZoomInFine);
    let pct = v.zoom_percent();
    let effects = v.execute(Command::FitWindow);
    let want = (640.0 * pct / 100.0).round() as u32;
    assert_eq!(
        effects,
        vec![Effect::ResizeWindow {
            width: want,
            height: (480.0 * pct / 100.0).round() as u32
        }]
    );
}

#[test]
fn fit_window_is_clamped_and_needs_an_image() {
    let mut v = Viewer::new();
    assert!(v.execute(Command::FitWindow).is_empty());
    let mut v = loaded(20, 10, (800.0, 600.0));
    assert_eq!(
        v.execute(Command::FitWindow),
        vec![Effect::ResizeWindow {
            width: 160,
            height: 160
        }]
    );
}

// ---- #D4·#D5·#D6 표시 옵션 ----

#[test]
fn display_toggles_flip_and_flip_back() {
    let mut v = Viewer::new();
    let d = ViewOptions::default();
    v.execute(Command::ToggleZoomControls);
    v.execute(Command::ToggleScrollbars);
    v.execute(Command::ToggleChecker);
    v.execute(Command::ToggleDark);
    v.execute(Command::ToggleTitleInfo);
    let o = *v.options();
    assert_eq!(o.zoom_controls, !d.zoom_controls);
    assert_eq!(o.scrollbars, !d.scrollbars);
    assert_ne!(o.alpha, d.alpha);
    assert_eq!(o.dark_mode, !d.dark_mode);
    assert_eq!(o.title_details, !d.title_details);
    for c in [
        Command::ToggleZoomControls,
        Command::ToggleScrollbars,
        Command::ToggleChecker,
        Command::ToggleDark,
        Command::ToggleTitleInfo,
    ] {
        v.execute(c);
    }
    assert_eq!(*v.options(), d);
}

#[test]
fn background_cycles_through_the_presets_and_back_to_the_theme_default() {
    let mut v = Viewer::new();
    let mut seen = Vec::new();
    for _ in 0..BACKGROUNDS.len() {
        v.execute(Command::CycleBackground);
        seen.push(v.options().background);
    }
    assert_eq!(seen, [BACKGROUNDS[1], BACKGROUNDS[2], BACKGROUNDS[3], None]);
}

#[test]
fn a_custom_background_from_settings_joins_the_cycle_at_the_start() {
    let mut v = Viewer::new();
    let o = ViewOptions {
        background: Some([10, 20, 30]),
        ..ViewOptions::default()
    };
    v.set_options(o);
    v.execute(Command::CycleBackground);
    assert_eq!(v.options().background, None);
}

#[test]
fn title_info_reports_size_and_file_length_only_when_enabled() {
    assert_eq!(Viewer::new().title_info(), None);
    let mut v = loaded(640, 480, (800.0, 600.0));
    // 파일 크기를 모르는(0) 지문은 크기를 내지 않는다.
    assert_eq!(v.title_info(), Some((640, 480, None)));
    v.execute(Command::ToggleTitleInfo);
    assert_eq!(v.title_info(), None);
}

#[test]
fn title_info_applies_the_exif_orientation_to_the_dimensions() {
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 600.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open("/x/a.png".into()));
    let mut image = (*img(640, 480)).clone();
    image.orientation = Orientation::from_exif(6);
    v.on_decoded(
        &SourceId::File {
            path: "/x/a.png".into(),
        },
        Arc::new(image),
    );
    assert_eq!(v.title_info(), Some((480, 640, None)));
}

// ---- 표·키·원격 ----

#[test]
fn every_new_option_command_is_in_the_table_with_a_key_and_is_not_remote() {
    let ids = [
        "view.stretch",
        "view.zoom_in_step",
        "view.zoom_out_step",
        "view.zoom_in_fine",
        "view.zoom_out_fine",
        "view.center_large",
        "view.move_top_left",
        "view.move_top",
        "view.move_top_right",
        "view.move_left",
        "view.move_center",
        "view.move_right",
        "view.move_bottom_left",
        "view.move_bottom",
        "view.move_bottom_right",
        "view.page_down",
        "view.page_up",
        "ui.wheel_faster",
        "ui.wheel_slower",
        "window.borderless",
        "window.fit_to_image",
        "ui.zoom_controls",
        "ui.scrollbars",
        "ui.title_info",
        "ui.dark_mode",
        "ui.background",
        "ui.checker",
    ];
    for id in ids {
        let def = find_command(id).unwrap_or_else(|| panic!("{id} 없음"));
        assert!(!def.keys.is_empty(), "{id}: 키보드로 닿아야 한다");
        assert!(!def.remote_allowed, "{id}: 새 명령은 원격 불가");
        assert_eq!((def.build)().id().as_str(), id, "표 id와 명령 id가 같다");
    }
}

#[test]
fn the_nine_move_keys_form_the_qwe_asd_zxc_grid() {
    let km = Keymap::default_keymap();
    let v = loaded(4000, 3000, (800.0, 600.0));
    for (k, id) in [
        ('q', "view.move_top_left"),
        ('w', "view.move_top"),
        ('e', "view.move_top_right"),
        ('a', "view.move_left"),
        ('s', "view.move_center"),
        ('d', "view.move_right"),
        ('z', "view.move_bottom_left"),
        ('x', "view.move_bottom"),
        ('c', "view.move_bottom_right"),
    ] {
        let got = km
            .resolve(ViewMode::Single, alt(k), &v)
            .map(|d| d.id.as_str());
        assert_eq!(got, Some(id), "Alt+{k}");
    }
}

#[test]
fn no_two_commands_share_a_chord_unless_they_are_the_documented_pairs() {
    // 같은 키가 둘 이상의 명령에 걸리는 경우는 의도한 짝(방향키·Esc·Space·Backspace)뿐이다.
    let allowed = [
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Escape,
        Key::Space,
        Key::Backspace,
        Key::PageUp,
        Key::PageDown,
        Key::Home,
        Key::End,
        Key::Enter,
        // 북마크 창이 열려 있을 때만 `bookmark.remove`가 켜진다(M8).
        Key::Delete,
        Key::Char('c'),
    ];
    let mut seen: Vec<(KeyChord, &str)> = Vec::new();
    for d in COMMANDS {
        for k in d.keys {
            if let Some((_, other)) = seen.iter().find(|(c, _)| c == k) {
                // M14: 숫자 키 1~9는 슬라이드쇼가 재생 중일 때만 간격(초) 선택(`show.interval_*`)이 먼저 가져간다.
                let slideshow_digit = d.id.as_str().starts_with("show.interval_")
                    || other.starts_with("show.interval_");
                assert!(
                    allowed.contains(&k.key) || slideshow_digit,
                    "{} 와 {other} 가 같은 키({:?})",
                    d.id.as_str(),
                    k
                );
            }
            seen.push((*k, d.id.as_str()));
        }
    }
}

#[test]
fn adjust_commands_change_only_the_view_adjust_and_reset_restores_it() {
    let mut v = Viewer::new();
    for c in [
        Command::AdjustInvert,
        Command::AdjustGrayscale,
        Command::AdjustSepia,
        Command::AdjustChannel(crate::view::Channel::G),
        Command::AdjustNudge(crate::view::AdjustAxis::Brightness, 1),
        Command::AdjustNudge(crate::view::AdjustAxis::Contrast, -1),
        Command::AdjustNudge(crate::view::AdjustAxis::Gamma, 1),
    ] {
        v.execute(c);
    }
    let a = v.options().adjust;
    assert!(a.invert && a.grayscale && a.sepia);
    assert_eq!((a.brightness, a.contrast, a.gamma_step), (10, -10, 1));
    assert_eq!(a.channel, crate::view::Channel::G);
    v.execute(Command::AdjustReset);
    assert!(v.options().adjust.is_identity());
    assert_eq!(v.options().upscale, ViewOptions::default().upscale);
}

#[test]
fn alpha_and_upscale_cycle_back_to_the_start_and_the_window_toggles() {
    let mut v = Viewer::new();
    let (a0, u0) = (v.options().alpha, v.options().upscale);
    for _ in 0..4 {
        v.execute(Command::CycleAlpha);
    }
    for _ in 0..3 {
        v.execute(Command::CycleUpscale);
    }
    assert_eq!((v.options().alpha, v.options().upscale), (a0, u0));
    assert!(!v.adjust_open());
    v.execute(Command::AdjustWindowToggle);
    assert!(v.adjust_open());
    v.execute(Command::AdjustWindowToggle);
    assert!(!v.adjust_open());
}

#[test]
fn toggle_checker_goes_between_checker_and_background_from_any_mode() {
    let mut v = Viewer::new();
    v.execute(Command::ToggleChecker);
    assert_eq!(v.options().alpha, crate::view::AlphaMode::Checker);
    v.execute(Command::ToggleChecker);
    assert_eq!(v.options().alpha, crate::view::AlphaMode::Background);
}
