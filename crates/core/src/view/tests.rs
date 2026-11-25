use super::*;
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat};
use crate::source::SourceId;
use std::sync::Arc;

fn img(w: u32, h: u32, exif: u16) -> Arc<DecodedImage> {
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
        orientation: Orientation::from_exif(exif),
        level: Level::Screen,
    })
}

fn vp(w: f32, h: f32, ppp: f32) -> Viewport {
    Viewport {
        size: Vec2::new(w, h),
        pixels_per_point: ppp,
    }
}

fn loaded(w: u32, h: u32, exif: u16, viewport: Viewport) -> Viewer {
    let mut v = Viewer::new();
    v.set_viewport(viewport);
    v.execute(Command::Open("/x/a.png".into()));
    v.on_decoded(
        &SourceId::File {
            path: "/x/a.png".into(),
        },
        img(w, h, exif),
    );
    v
}

fn only_rect(v: &Viewer) -> Rect {
    let p = v.layout();
    assert_eq!(p.len(), 1);
    p[0].rect
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn fit_shrinks_large_images_and_keeps_small_ones_at_100_percent() {
    let v = loaded(2000, 1000, 1, vp(1000.0, 1000.0, 1.0));
    let r = only_rect(&v);
    assert!(close(r.size.x, 1000.0) && close(r.size.y, 500.0), "{r:?}");
    assert!(close(r.min.x, 0.0) && close(r.min.y, 250.0), "{r:?}");
    let v = loaded(200, 100, 1, vp(1000.0, 1000.0, 1.0));
    let r = only_rect(&v);
    assert!(close(r.size.x, 200.0) && close(r.size.y, 100.0));
}

#[test]
fn actual_size_is_one_image_pixel_per_physical_pixel() {
    let mut v = loaded(2000, 1000, 1, vp(800.0, 600.0, 2.0));
    v.execute(Command::Actual);
    let r = only_rect(&v);
    assert!(close(r.size.x, 1000.0) && close(r.size.y, 500.0), "{r:?}");
    assert!(close(v.zoom_percent(), 100.0));
}

#[test]
fn fit_width_and_height_match_the_window_edge() {
    let mut v = loaded(1000, 2000, 1, vp(500.0, 400.0, 1.0));
    v.execute(Command::FitWidth);
    let r = only_rect(&v);
    assert!(close(r.size.x, 500.0) && close(r.size.y, 1000.0), "{r:?}");
    v.execute(Command::FitHeight);
    let r = only_rect(&v);
    assert!(close(r.size.y, 400.0) && close(r.size.x, 200.0), "{r:?}");
    // 작은 이미지는 확대해서 맞춘다.
    let mut v = loaded(100, 50, 1, vp(500.0, 400.0, 1.0));
    v.execute(Command::FitWidth);
    assert!(close(only_rect(&v).size.x, 500.0));
}

#[test]
fn zoom_at_cursor_keeps_the_point_under_the_cursor() {
    let mut v = loaded(4000, 3000, 1, vp(800.0, 600.0, 1.0));
    v.execute(Command::Actual);
    let cursor = Vec2::new(500.0, 200.0);
    let image_point = |r: Rect| {
        (
            (cursor.x - r.min.x) / r.size.x,
            (cursor.y - r.min.y) / r.size.y,
        )
    };
    let before = image_point(only_rect(&v));
    v.execute(Command::ZoomAt {
        factor: 1.5,
        cursor,
    });
    let after = image_point(only_rect(&v));
    assert!(
        close(before.0, after.0) && close(before.1, after.1),
        "{before:?} {after:?}"
    );
    assert!(close(v.zoom_percent(), 150.0));
    v.execute(Command::ZoomAt {
        factor: 1.0 / 3.0,
        cursor,
    });
    let after = image_point(only_rect(&v));
    assert!(close(before.0, after.0) && close(before.1, after.1));
}

#[test]
fn zoom_is_clamped_to_2_percent_and_3200_percent() {
    let mut v = loaded(100, 100, 1, vp(800.0, 600.0, 1.0));
    // 한계 시험이라 "꽉 차게" 멈춤은 끈다(멈춤은 options_tests가 증명한다).
    v.set_options(ViewOptions {
        pause_at_fit: false,
        ..ViewOptions::default()
    });
    v.execute(Command::ZoomAt {
        factor: 1e9,
        cursor: Vec2::new(400.0, 300.0),
    });
    assert!(close(v.zoom_percent(), 3200.0));
    v.execute(Command::ZoomAt {
        factor: 1e-9,
        cursor: Vec2::new(400.0, 300.0),
    });
    assert!(close(v.zoom_percent(), 2.0));
    v.execute(Command::ZoomAt {
        factor: f32::NAN,
        cursor: Vec2::new(f32::NAN, 0.0),
    });
    assert!(v.zoom_percent().is_finite());
}

#[test]
fn pan_is_clamped_and_small_images_stay_centered() {
    let mut v = loaded(4000, 3000, 1, vp(800.0, 600.0, 1.0));
    v.execute(Command::Actual);
    v.execute(Command::Pan {
        delta: Vec2::new(100000.0, -100000.0),
    });
    let r = only_rect(&v);
    assert!(close(r.min.x, 0.0), "{r:?}"); // 왼쪽 끝이 창 왼쪽에 붙는다.
    assert!(close(r.min.y + r.size.y, 600.0), "{r:?}");
    let small = loaded(100, 100, 1, vp(800.0, 600.0, 1.0));
    let mut small = small;
    small.execute(Command::Pan {
        delta: Vec2::new(50.0, 50.0),
    });
    let r = only_rect(&small);
    assert!(close(r.min.x + r.size.x / 2.0, 400.0) && close(r.min.y + r.size.y / 2.0, 300.0));
}

#[test]
fn rotation_and_flip_change_orientation_and_display_size() {
    let mut v = loaded(200, 100, 1, vp(1000.0, 1000.0, 1.0));
    v.execute(Command::RotateCw);
    let p = v.layout();
    assert_eq!(p[0].orientation, Orientation::Rotate90);
    assert!(close(p[0].rect.size.x, 100.0) && close(p[0].rect.size.y, 200.0));
    v.execute(Command::RotateCcw);
    v.execute(Command::FlipH);
    assert_eq!(v.layout()[0].orientation, Orientation::FlipH);
    v.execute(Command::FlipV);
    assert_eq!(v.layout()[0].orientation, Orientation::Rotate180);
    v.execute(Command::ResetView);
    assert_eq!(v.layout()[0].orientation, Orientation::Normal);
}

#[test]
fn exif_orientation_composes_with_user_rotation() {
    // EXIF 6(시계 90도) 사진: 처음부터 세로로 보인다.
    let mut v = loaded(200, 100, 6, vp(1000.0, 1000.0, 1.0));
    let p = v.layout();
    assert_eq!(p[0].orientation, Orientation::Rotate90);
    assert!(close(p[0].rect.size.x, 100.0) && close(p[0].rect.size.y, 200.0));
    v.execute(Command::RotateCw);
    assert_eq!(v.layout()[0].orientation, Orientation::Rotate180);
    for _ in 0..3 {
        v.execute(Command::RotateCw);
    }
    assert_eq!(v.layout()[0].orientation, Orientation::Rotate90); // 사용자 회전 4번 = 제자리
    // EXIF 8 + 사용자 좌우 뒤집기(화면 기준).
    let mut v = loaded(200, 100, 8, vp(1000.0, 1000.0, 1.0));
    v.execute(Command::FlipH);
    assert_eq!(v.layout()[0].orientation, Orientation::Rotate270.flip_h());
}

#[test]
fn degenerate_viewports_never_panic_or_produce_nan() {
    for size in [
        (0.0, 0.0),
        (f32::NAN, 10.0),
        (-5.0, 10.0),
        (f32::INFINITY, 1.0),
    ] {
        let mut v = loaded(100, 100, 1, vp(size.0, size.1, 1.0));
        for c in [
            Command::Fit,
            Command::Actual,
            Command::FitWidth,
            Command::FitHeight,
            Command::ZoomIn,
        ] {
            v.execute(c);
            for p in v.layout() {
                assert!(
                    p.rect.min.x.is_finite()
                        && p.rect.size.x.is_finite()
                        && p.rect.size.y.is_finite()
                );
            }
        }
    }
    let mut v = loaded(100, 100, 1, vp(100.0, 100.0, 0.0));
    v.execute(Command::Actual);
    assert!(only_rect(&v).size.x.is_finite());
}

#[test]
fn open_sets_loading_then_decoded_or_failed_and_stale_results_are_ignored() {
    let mut v = Viewer::new();
    assert!(v.layout().is_empty());
    let a = SourceId::File {
        path: "/x/a.png".into(),
    };
    let b = SourceId::File {
        path: "/x/b.png".into(),
    };
    let eff = v.execute(Command::Open("/x/a.png".into()));
    assert_eq!(
        eff,
        vec![
            Effect::DemandChanged,
            Effect::ScanFolder {
                dir: "/x".into(),
                recursive: false
            }
        ]
    );
    assert!(v.is_loading() && v.image().is_none());
    assert_eq!(v.demand(8192).items.len(), 1);
    assert_eq!(v.demand(8192).screen_max_side, 8192);
    v.execute(Command::Open("/x/b.png".into()));
    v.on_decoded(&a, img(10, 10, 1)); // 낡은 결과
    assert!(v.is_loading() && v.image().is_none());
    v.on_failed(&a, ViewerError::new(ErrorKind::Corrupt, "x"));
    assert!(v.error().is_none());
    v.on_failed(&b, ViewerError::new(ErrorKind::Corrupt, "x"));
    assert!(!v.is_loading());
    assert_eq!(v.error().map(|e| e.kind), Some(ErrorKind::Corrupt));
    assert!(v.layout().is_empty());
    // 취소 오류는 화면에 올리지 않는다.
    v.execute(Command::Open("/x/b.png".into()));
    v.on_failed(&b, ViewerError::new(ErrorKind::Cancelled, ""));
    assert!(v.error().is_none() && v.is_loading());
    v.execute(Command::Close);
    assert!(v.source().is_none() && v.demand(8192).items.is_empty());
}

#[test]
fn view_commands_without_an_image_do_nothing() {
    let mut v = Viewer::new();
    for c in [
        Command::Fit,
        Command::ZoomIn,
        Command::RotateCw,
        Command::Pan {
            delta: Vec2::new(1.0, 1.0),
        },
    ] {
        assert!(v.execute(c).is_empty());
    }
}

#[test]
fn new_image_resets_zoom_rotation_and_pan() {
    let mut v = loaded(2000, 1000, 1, vp(500.0, 500.0, 1.0));
    v.execute(Command::Actual);
    v.execute(Command::RotateCw);
    v.execute(Command::Open("/x/b.png".into()));
    v.on_decoded(
        &SourceId::File {
            path: "/x/b.png".into(),
        },
        img(2000, 1000, 1),
    );
    assert_eq!(v.layout()[0].orientation, Orientation::Normal);
    assert!(close(only_rect(&v).size.x, 500.0));
}

#[test]
fn arrow_pan_commands_move_the_view_by_a_fixed_step_and_stop_at_the_edges() {
    let mut v = loaded(4000, 3000, 1, vp(800.0, 600.0, 1.0));
    v.execute(Command::Actual);
    let start = only_rect(&v).min;
    assert!(
        close(start.x, -1600.0) && close(start.y, -1200.0),
        "{start:?}"
    );
    // 보는 쪽(카메라)이 움직이므로 오른쪽으로 가면 그림은 왼쪽으로 밀린다.
    v.execute(Command::PanRight);
    assert!(close(only_rect(&v).min.x, start.x - KEY_PAN_STEP));
    v.execute(Command::PanLeft);
    v.execute(Command::PanLeft);
    assert!(close(only_rect(&v).min.x, start.x + KEY_PAN_STEP));
    v.execute(Command::PanDown);
    assert!(close(only_rect(&v).min.y, start.y - KEY_PAN_STEP));
    v.execute(Command::PanUp);
    v.execute(Command::PanUp);
    assert!(close(only_rect(&v).min.y, start.y + KEY_PAN_STEP));
    for _ in 0..200 {
        v.execute(Command::PanLeft);
        v.execute(Command::PanUp);
    }
    let r = only_rect(&v);
    assert!(close(r.min.x, 0.0) && close(r.min.y, 0.0), "{r:?}");
    for _ in 0..200 {
        v.execute(Command::PanRight);
        v.execute(Command::PanDown);
    }
    let r = only_rect(&v);
    assert!(close(r.min.x + r.size.x, 800.0) && close(r.min.y + r.size.y, 600.0));
    // 창에 다 들어가는 그림은 움직이지 않고, 이미지가 없으면 아무 일도 없다.
    let mut small = loaded(100, 100, 1, vp(800.0, 600.0, 1.0));
    small.execute(Command::PanRight);
    let r = only_rect(&small);
    assert!(close(r.min.x + r.size.x / 2.0, 400.0));
    let mut empty = Viewer::new();
    assert!(empty.execute(Command::PanLeft).is_empty());
}

#[test]
fn dismiss_error_clears_the_banner_and_returns_to_the_idle_screen() {
    let mut v = Viewer::new();
    v.set_viewport(vp(800.0, 600.0, 1.0));
    let src = SourceId::File {
        path: "/x/bad.png".into(),
    };
    v.execute(Command::Open("/x/bad.png".into()));
    v.on_failed(&src, ViewerError::new(ErrorKind::Corrupt, "x"));
    assert!(v.error().is_some());
    assert_eq!(
        v.execute(Command::DismissError),
        vec![Effect::DemandChanged]
    );
    assert!(v.error().is_none() && v.source().is_none() && !v.is_loading());
    // 오류가 없으면 아무것도 바뀌지 않는다(열린 그림도 그대로).
    let mut ok = loaded(10, 10, 1, vp(800.0, 600.0, 1.0));
    assert!(ok.execute(Command::DismissError).is_empty());
    assert!(ok.image().is_some() && ok.source().is_some());
}

#[test]
fn every_open_gets_a_new_demand_generation_so_reopening_the_same_file_decodes_again() {
    let mut v = Viewer::new();
    v.execute(Command::Open("/x/a.png".into()));
    let first = v.demand(4096);
    v.execute(Command::Open("/x/a.png".into()));
    let second = v.demand(4096);
    assert_eq!(first.items, second.items, "요구하는 항목은 같다");
    assert_ne!(first.generation, second.generation);
    // 열기가 아닌 명령은 세대를 바꾸지 않는다(끝난 결과를 다시 하지 않는다).
    v.execute(Command::ZoomIn);
    assert_eq!(v.demand(4096).generation, second.generation);
}
