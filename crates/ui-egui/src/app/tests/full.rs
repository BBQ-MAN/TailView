//! 100% 이상 확대: 원본 크기(Full) 디코드와 타일 업로드가 앱 흐름에 이어지는지 본다.

use super::*;
use tailview_core::{Kind, Level};

fn big_png(dir: &Dir) -> PathBuf {
    // 3000×2000: 이 창(800×600)의 축소본 한 변(2048)보다 커서 Screen이 줄어든다.
    dir.png("big.png", 3000, 2000)
}

fn level(h: &Harness) -> Option<Level> {
    h.app.viewer().image().map(|i| i.level)
}

#[test]
fn zooming_to_100_percent_decodes_the_full_size_and_zooming_out_returns_to_the_screen_copy() {
    let dir = Dir::new("full-flow");
    let path = big_png(&dir);
    let mut h = Harness::open(Lang::Ko, &path);
    h.frame();
    assert_eq!(level(&h), Some(Level::Screen));
    let image = h.app.viewer().image().unwrap();
    assert!(
        image.width < image.source_width,
        "{}x{}",
        image.width,
        image.height
    );
    let screen_gpu = h.app.budget().used(Kind::Gpu);
    assert_eq!(
        screen_gpu,
        u64::from(image.width) * u64::from(image.height) * 4
    );
    // 원본이 필요 없는 동안(맞춤: 창보다 큰 이미지라 100% 밑) Full을 만들지 않는다.
    assert!(!h.app.viewer().needs_full_detail());
    // 100%로 키우면 원본이 필요하다.
    h.frame_events(tap(egui::Key::Num1, egui::Modifiers::COMMAND));
    h.until("원본 크기 디코드", |h| level(h) == Some(Level::Full));
    h.frame();
    h.frame();
    let full = h.app.viewer().image().unwrap();
    assert_eq!((full.width, full.height), (3000, 2000));
    assert!(h.callbacks >= 1);
    assert_eq!(
        h.app.budget().used(Kind::Gpu),
        3000 * 2000 * 4,
        "GPU 예약은 타일 상한(8장)과 이미지 크기 중 작은 쪽"
    );
    assert_eq!(
        h.app.budget().used(Kind::Cache),
        3000 * 2000 * 4,
        "축소본은 놓았다"
    );
    // 100% 밑으로 줄이면 축소본으로 돌아가고 원본을 놓는다.
    h.frame_events(tap(egui::Key::Num0, egui::Modifiers::COMMAND));
    h.until("축소본 복귀", |h| level(h) == Some(Level::Screen));
    h.frame();
    h.frame();
    assert_eq!(h.app.budget().used(Kind::Cache), screen_gpu);
    assert_eq!(h.app.budget().used(Kind::Gpu), screen_gpu);
}

#[test]
fn a_small_image_never_asks_for_full() {
    let (_d, mut h) = loaded(300, 200);
    h.frame_events(tap(egui::Key::Num1, egui::Modifiers::COMMAND));
    h.frame();
    assert_eq!(
        level(&h),
        Some(Level::Screen),
        "작은 이미지는 축소본이 곧 원본 크기다"
    );
    assert!(!h.app.viewer().needs_full_detail());
    assert!(!h.app.is_busy());
}

#[test]
fn the_texture_reservation_for_a_huge_full_image_is_capped_at_eight_tiles() {
    use crate::renderer::{MAX_RESIDENT_TILES, TILE_SIDE};
    let cap = (u64::from(TILE_SIDE) + 2).pow(2) * 4 * MAX_RESIDENT_TILES as u64;
    assert_eq!(MAX_RESIDENT_TILES, 8);
    assert!(cap < 140 * 1024 * 1024, "{cap}");
    // 100 MP(381 MiB) 원본 + 이 몫 = 약 510 MiB: 캐시 512 MiB 안에 간신히 든다(D-40).
    assert!(400_000_000 + cap <= 512 * 1024 * 1024);
}
