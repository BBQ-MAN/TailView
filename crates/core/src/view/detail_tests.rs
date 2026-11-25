use super::*;
use crate::cache::Kind;
use crate::error::ErrorKind;
use crate::pixels::{ColorInfo, Frames, PixelBuffer, PixelFormat};
use crate::service::{Outcome, Priority};
use crate::source::FileStamp;
use crate::view::ZoomMode;

const MIB: u64 = 1024 * 1024;

fn src() -> SourceId {
    SourceId::File {
        path: "/x/big.jpg".into(),
    }
}

fn stamp() -> FileStamp {
    FileStamp {
        len: 9,
        mtime: None,
    }
}

/// 버퍼 `w`×`h`, 원본 `sw`×`sh`인 정지 이미지.
fn image(w: u32, h: u32, sw: u32, sh: u32, level: Level) -> Arc<DecodedImage> {
    Arc::new(DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: w,
            height: h,
            bytes: vec![7; (w * h * 4) as usize],
        }),
        width: w,
        height: h,
        source_width: sw,
        source_height: sh,
        color: ColorInfo::default(),
        orientation: Orientation::Normal,
        level,
    })
}

fn outcome(level: Level, result: Result<Arc<DecodedImage>, ViewerError>) -> Outcome {
    Outcome {
        source: src(),
        level,
        stamp: Some(stamp()),
        result,
        hold: None,
    }
}

/// 원본 400×400 이미지를 100×100 축소본으로 연 뷰어(창 1000×1000, 배율 1).
fn opened(budget: Arc<MemoryBudget>) -> Viewer {
    let mut v = Viewer::with_budget(budget);
    v.set_viewport(Viewport {
        size: Vec2::new(1000.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open("/x/big.jpg".into()));
    v.on_outcome(outcome(
        Level::Screen,
        Ok(image(100, 100, 400, 400, Level::Screen)),
    ));
    v
}

fn levels(v: &Viewer) -> Vec<(Level, Priority)> {
    v.demand(2048)
        .items
        .iter()
        .filter(|i| i.source == src())
        .map(|i| (i.level, i.priority))
        .collect()
}

#[test]
fn full_is_requested_only_for_the_current_image_and_only_at_or_above_100_percent() {
    let mut v = opened(MemoryBudget::with_cache_limit(512 * MIB));
    // 창 1000에 원본 400이 맞춤으로 100%다: 열린 것이 100×100 축소본이라 원본이 필요하다.
    assert_eq!(v.zoom_percent().round(), 100.0);
    assert!(v.needs_full_detail());
    // 창을 줄여 맞춤이 100% 밑이 되게 한다.
    v.set_viewport(Viewport {
        size: Vec2::new(200.0, 200.0),
        pixels_per_point: 1.0,
    });
    assert!(v.zoom_percent() < 100.0);
    assert!(!v.needs_full_detail());
    assert!(levels(&v).is_empty(), "{:?}", levels(&v));
    v.take_demand_dirty();
    v.execute(Command::Actual);
    assert!(v.needs_full_detail());
    assert_eq!(levels(&v), vec![(Level::Full, Priority::Visible)]);
    assert!(
        v.take_demand_dirty(),
        "100%를 넘으면 요구가 달라졌다고 알린다"
    );
    assert!(!v.take_demand_dirty(), "한 번 읽으면 꺼진다");
    v.execute(Command::Fit);
    assert!(levels(&v).is_empty());
    assert!(v.take_demand_dirty(), "내려갈 때도 알린다");
}

#[test]
fn an_image_that_is_not_downscaled_never_asks_for_full() {
    let mut v = Viewer::with_budget(MemoryBudget::with_cache_limit(512 * MIB));
    v.set_viewport(Viewport {
        size: Vec2::new(200.0, 200.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open("/x/big.jpg".into()));
    v.on_outcome(outcome(
        Level::Screen,
        Ok(image(400, 400, 400, 400, Level::Screen)),
    ));
    v.execute(Command::Actual);
    assert!(!v.needs_full_detail());
    assert!(levels(&v).is_empty());
}

fn zoomed_in(budget: Arc<MemoryBudget>) -> Viewer {
    let mut v = opened(budget);
    v.set_viewport(Viewport {
        size: Vec2::new(200.0, 200.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Actual);
    v
}

#[test]
fn the_full_image_replaces_the_screen_copy_and_the_budget_follows() {
    let budget = MemoryBudget::with_cache_limit(512 * MIB);
    let mut v = zoomed_in(Arc::clone(&budget));
    let screen_bytes = 100 * 100 * 4;
    assert_eq!(budget.used(Kind::Cache), screen_bytes);
    v.on_outcome(outcome(
        Level::Full,
        Ok(image(400, 400, 400, 400, Level::Full)),
    ));
    assert_eq!(v.image().map(|i| i.level), Some(Level::Full));
    assert!(v.full_in_use());
    assert_eq!(
        budget.used(Kind::Cache),
        400 * 400 * 4,
        "축소본을 놓고 원본만 예산에 잡힌다"
    );
    assert!(levels(&v).is_empty(), "원본을 받았으니 더 요구하지 않는다");
    // 배율을 100% 밑으로 낮추면 원본을 놓고 축소본을 다시 요구한다(그동안 원본을 보여 준다).
    v.execute(Command::Fit);
    assert!(!v.needs_full_detail());
    assert_eq!(v.image().map(|i| i.level), Some(Level::Full));
    assert_eq!(levels(&v), vec![(Level::Screen, Priority::Visible)]);
    v.on_outcome(outcome(
        Level::Screen,
        Ok(image(100, 100, 400, 400, Level::Screen)),
    ));
    assert_eq!(v.image().map(|i| i.level), Some(Level::Screen));
    assert_eq!(budget.used(Kind::Cache), screen_bytes, "원본을 놓았다");
    assert!(!v.full_in_use());
}

#[test]
fn a_full_failure_is_not_an_error_banner_and_is_not_retried() {
    let mut v = zoomed_in(MemoryBudget::with_cache_limit(512 * MIB));
    v.on_outcome(outcome(
        Level::Full,
        Err(ViewerError::new(ErrorKind::OutOfMemory, "full")),
    ));
    assert!(v.error().is_none() && v.image().is_some());
    assert_eq!(v.image().map(|i| i.level), Some(Level::Screen));
    assert!(
        levels(&v).is_empty(),
        "한 번 못 열었으면 다시 요구하지 않는다"
    );
    // 다른 이미지로 갔다 오면 다시 시도할 수 있다.
    v.execute(Command::Open("/x/big.jpg".into()));
    assert!(!v.full_denied);
}

#[test]
fn a_full_result_that_fell_back_to_screen_level_counts_as_denied() {
    let mut v = zoomed_in(MemoryBudget::with_cache_limit(512 * MIB));
    v.on_outcome(outcome(
        Level::Full,
        Ok(image(300, 300, 400, 400, Level::Screen)),
    ));
    assert_eq!(v.image().map(|i| i.level), Some(Level::Screen));
    assert!(levels(&v).is_empty());
}

#[test]
fn a_full_image_the_budget_cannot_hold_is_refused_without_an_error() {
    // 캐시 1 MiB: 축소본(40 KB)은 들어가지만 원본(400×400×4 = 640 KB + GPU 여유)은… 상한 3/4(786 KB) 안이라 들어간다.
    // 그래서 더 큰 원본(1000×1000 = 4 MB)으로 거절을 만든다.
    let budget = MemoryBudget::with_cache_limit(MIB);
    let mut v = Viewer::with_budget(Arc::clone(&budget));
    v.set_viewport(Viewport {
        size: Vec2::new(200.0, 200.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open("/x/big.jpg".into()));
    v.on_outcome(outcome(
        Level::Screen,
        Ok(image(100, 100, 1000, 1000, Level::Screen)),
    ));
    v.execute(Command::Actual);
    v.on_outcome(outcome(
        Level::Full,
        Ok(image(1000, 1000, 1000, 1000, Level::Full)),
    ));
    assert!(v.error().is_none());
    assert_eq!(v.image().map(|i| i.level), Some(Level::Screen));
    assert!(levels(&v).is_empty());
    assert_eq!(
        budget.used(Kind::Cache),
        100 * 100 * 4,
        "받아들이지 않은 원본은 예산에 없다"
    );
}

#[test]
fn deny_full_falls_back_to_a_screen_copy_and_asks_for_it_again_when_it_was_released() {
    let mut v = zoomed_in(MemoryBudget::with_cache_limit(512 * MIB));
    v.on_outcome(outcome(
        Level::Full,
        Ok(image(400, 400, 400, 400, Level::Full)),
    ));
    assert!(v.full_in_use());
    v.deny_full();
    assert!(!v.full_in_use());
    assert!(
        v.image().is_none(),
        "축소본을 놓았으니 다시 올 때까지 비운다"
    );
    assert!(v.is_loading());
    assert_eq!(levels(&v), vec![(Level::Screen, Priority::Visible)]);
    v.on_outcome(outcome(
        Level::Screen,
        Ok(image(100, 100, 400, 400, Level::Screen)),
    ));
    assert_eq!(v.image().map(|i| i.level), Some(Level::Screen));
    assert!(levels(&v).is_empty(), "거부된 원본은 다시 요구하지 않는다");
}

#[test]
fn closing_or_opening_another_file_forgets_both_copies() {
    let budget = MemoryBudget::with_cache_limit(512 * MIB);
    let mut v = zoomed_in(Arc::clone(&budget));
    v.on_outcome(outcome(
        Level::Full,
        Ok(image(400, 400, 400, 400, Level::Full)),
    ));
    v.execute(Command::Close);
    assert!(v.image().is_none() && !v.full_in_use());
    assert_eq!(budget.used(Kind::Cache), 0);
}

#[test]
fn the_default_zoom_from_settings_applies_to_every_new_image_and_reset_view() {
    let mut v = Viewer::with_budget(MemoryBudget::with_cache_limit(512 * MIB));
    v.set_viewport(Viewport {
        size: Vec2::new(200.0, 200.0),
        pixels_per_point: 1.0,
    });
    v.set_default_zoom(ZoomMode::FitWidth);
    assert_eq!(
        v.state().zoom,
        ZoomMode::FitWidth,
        "아직 열린 것이 없으면 바로 적용"
    );
    v.execute(Command::Open("/x/big.jpg".into()));
    assert_eq!(v.state().zoom, ZoomMode::FitWidth);
    v.on_outcome(outcome(
        Level::Screen,
        Ok(image(400, 400, 400, 400, Level::Screen)),
    ));
    v.execute(Command::Actual);
    assert_eq!(v.state().zoom, ZoomMode::Actual);
    v.execute(Command::ResetView);
    assert_eq!(
        v.state().zoom,
        ZoomMode::FitWidth,
        "보기 초기화도 설정의 방식으로"
    );
    v.execute(Command::Open("/x/b.png".into()));
    assert_eq!(
        v.state().zoom,
        ZoomMode::FitWidth,
        "다음 이미지도 설정의 방식으로 시작"
    );
    v.set_default_zoom(ZoomMode::Custom);
    assert_eq!(
        v.default_zoom(),
        ZoomMode::Fit,
        "Custom은 저장할 수 없는 값이라 맞춤으로"
    );
}

#[test]
fn the_saved_sort_is_applied_before_any_folder_is_opened() {
    let mut v = Viewer::new();
    let sort = crate::collection::Sort {
        key: crate::collection::SortKey::Size,
        descending: true,
    };
    v.set_sort(sort);
    assert_eq!(v.list().sort(), sort);
    v.execute(Command::Open("/x/a.png".into()));
    assert_eq!(v.list().sort(), sort, "열어도 정렬이 유지된다");
}
