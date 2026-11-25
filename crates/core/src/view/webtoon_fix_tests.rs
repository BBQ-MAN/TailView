//! 웹툰 모드 수정 2회차 시험(M5 리뷰 H-1·H-2·M-1~M-4, 평가 MED 시험 구멍·MED 6): 실패한 장의 재시도 멎음, 낮은 한도로 풀린
//! 긴 장 다시 풀기, 크기 조회 결과 모아 받기·실패 건너뛰기, 거리 다시 매기기, 캐시 밖 장 내려놓기, 거절·창 밖·복구·폭·한도 범위,
//! 위로 스크롤해 추정 높이 장으로 들어갈 때 앵커. 도우미는 `webtoon_view_tests.rs`의 것을 쓴다.

use super::webtoon_view_tests::{
    STAMP, current, demanded, feed, feed_all, feed_image, id, index_of, open_toon, pan_down, pic,
    pic_with, toon,
};
use super::*;
use crate::cache::{CacheKey, Kind};
use crate::collection::Entry;
use crate::error::{ErrorKind, ViewerError};
use crate::probe::ProbeResult;

fn upload_failure() -> ViewerError {
    ViewerError::new(ErrorKind::TooLarge, "upload")
}

fn loaded(v: &Viewer, i: usize) -> bool {
    v.webtoon_image(&id(i)).is_some()
}

fn key(i: usize) -> CacheKey {
    CacheKey {
        source: id(i),
        stamp: STAMP,
        level: Level::Screen,
    }
}

/// 원본 `sw`×`sh`를 `w`×`h`로 줄여 디코드한 것처럼 보이는 이미지.
fn pic_scaled(w: u32, h: u32, sw: u32, sh: u32) -> Arc<DecodedImage> {
    let mut image = Arc::try_unwrap(pic(w, h)).expect("혼자 쥔 이미지");
    image.source_width = sw;
    image.source_height = sh;
    Arc::new(image)
}

fn page_top(v: &Viewer, i: usize) -> Option<f32> {
    v.webtoon_pages()
        .iter()
        .find(|p| p.index == i)
        .map(|p| p.rect.min.y)
}

// ---- H-1: 업로드·예약이 실패한 장 ----

#[test]
fn a_page_that_failed_to_upload_is_taken_off_the_screen_without_a_banner_and_stays_off_while_in_the_window()
 {
    let mut v = toon(10);
    feed_all(&mut v, 10, 800, 800);
    pan_down(&mut v, 300.0); // 위쪽 장 0이 현재, 장 1도 보인다
    assert!(loaded(&v, 1) && current(&v) == 0);
    v.on_failed(&id(1), upload_failure());
    assert!(
        !loaded(&v, 1),
        "실패한 장은 내려놓는다(다음 프레임에 다시 올리지 않게)"
    );
    assert!(v.error().is_none(), "현재 장이 아니면 배너를 띄우지 않는다");
    assert!(v.webtoon_pages().iter().any(|p| p.index == 1 && !p.loaded));
    // 같은 창 안에서 더 스크롤해도 캐시에서 다시 꺼내 쥐지 않는다(되풀이 방지).
    pan_down(&mut v, 400.0);
    pan_down(&mut v, 10.0);
    assert!(!loaded(&v, 1), "창 안에서는 다시 쥐지 않는다");
    // 같은 장의 디코드가 다시 와도 창 안에서는 쥐지 않는다(올렸다 실패하는 일의 되풀이 방지).
    feed(&mut v, 1, 800, 800);
    assert!(!loaded(&v, 1), "도착해도 쥐지 않는다");
}

#[test]
fn a_failed_page_gets_one_more_try_after_it_has_left_the_window_and_come_back() {
    let mut v = toon(40);
    feed_all(&mut v, 40, 800, 800);
    pan_down(&mut v, 300.0);
    v.on_failed(&id(1), upload_failure());
    assert!(!loaded(&v, 1));
    pan_down(&mut v, 20_000.0); // 멀리 간다
    assert!(!loaded(&v, 1));
    pan_down(&mut v, -20_000.0); // 돌아온다(위로)
    assert!(loaded(&v, 1), "벗어났다 돌아오면 한 번 다시 시도한다");
}

#[test]
fn the_current_page_failing_shows_the_banner_and_is_not_pulled_back_from_the_cache_by_scrolling() {
    let mut v = toon(10);
    feed_all(&mut v, 10, 800, 800);
    v.on_failed(&id(0), upload_failure());
    assert_eq!(v.error().map(|e| e.kind), Some(ErrorKind::TooLarge));
    assert!(!loaded(&v, 0));
    pan_down(&mut v, 800.0); // 창이 한 장 더 내려간다(장 0은 아직 창 안)
    assert!(!loaded(&v, 0), "실패한 장은 창 안에서 되돌아오지 않는다");
}

// ---- H-2: 낮은 한도로 풀린 장 ----

#[test]
fn a_long_page_decoded_under_an_estimated_limit_is_decoded_again_once_its_real_height_is_known() {
    let mut v = toon(3);
    let before = v.demand(2048);
    assert_eq!(
        before.screen_max_side, 1600,
        "크기를 모르면 추정 높이(폭 × 2)가 한도다"
    );
    // 800×15000 원본이 1600으로 줄어 왔다(85×1600).
    feed_image(&mut v, 0, pic_scaled(85, 1600, 800, 15000));
    let after = v.demand(2048);
    assert!(
        after.generation > before.generation,
        "새 세대로 다시 푼다(서비스는 끝난 것으로 안다)"
    );
    assert!(
        after
            .items
            .iter()
            .any(|i| i.source == id(0) && i.level == Level::Screen),
        "흐린 장을 다시 요구한다: {:?}",
        after.items
    );
    assert!(after.screen_max_side >= 15_000, "{}", after.screen_max_side);
    assert!(loaded(&v, 0), "선명한 것이 올 때까지 흐린 것을 보여 준다");
    // 선명한 것이 오면 바뀌고 더 다시 풀지 않는다.
    feed_image(&mut v, 0, pic(800, 15_000));
    let done = v.demand(2048);
    assert_eq!(done.generation, after.generation);
    assert!(!done.items.iter().any(|i| i.source == id(0)));
    assert_eq!(v.webtoon_image(&id(0)).map(|i| i.height), Some(15_000));
}

#[test]
fn a_page_that_stays_small_because_of_a_buffer_cap_is_not_asked_for_in_a_loop() {
    let mut v = toon(3);
    feed_image(&mut v, 0, pic_scaled(85, 1600, 800, 15000));
    let first = v.demand(2048).generation;
    // 디코더가 버퍼 상한 때문에 7500까지만 줬다(필요 15000의 80%에 못 미침): 한 번 더 묻지 않는다.
    feed_image(&mut v, 0, pic_scaled(400, 7500, 800, 15000));
    assert_eq!(v.demand(2048).generation, first);
    feed_image(&mut v, 0, pic_scaled(400, 7500, 800, 15000));
    assert_eq!(v.demand(2048).generation, first);
}

#[test]
fn a_page_decoded_in_single_view_with_a_window_sized_limit_is_decoded_again_when_webtoon_takes_over()
 {
    let mut v = Viewer::with_budget(MemoryBudget::with_cache_limit(512 * 1024 * 1024));
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: (0..3)
            .map(|i| Entry::file(PathBuf::from(format!("/toon/p{i:04}.png")), STAMP))
            .collect(),
        append: false,
    });
    // 한 장 보기: 창 크기 기준 한도로 풀렸다(원본 800×15000 → 64×1200).
    feed_image(&mut v, 0, pic_scaled(64, 1200, 800, 15000));
    let gen_single = v.demand(2048).generation;
    v.execute(Command::ToggleWebtoon);
    let d = v.demand(2048);
    assert!(d.generation > gen_single, "웹툰으로 들어올 때 다시 푼다");
    assert!(
        d.items
            .iter()
            .any(|i| i.source == id(0) && i.level == Level::Screen),
        "{:?}",
        d.items
    );
    assert!(d.screen_max_side >= 15_000);
}

#[test]
fn a_page_that_is_sharp_enough_or_not_downscaled_is_kept_as_it_is() {
    let mut v = toon(3);
    let g = v.demand(2048).generation;
    feed_image(&mut v, 0, pic(800, 3000)); // 줄지 않았다
    feed_image(&mut v, 1, pic_scaled(640, 2400, 800, 3000)); // 2400 ≥ 필요(3000)의 80%
    assert_eq!(v.demand(2048).generation, g);
    assert!(loaded(&v, 0));
}

// ---- M-1: 크기 조회 결과 모아 받기 ----

#[test]
fn a_batch_of_512_probe_results_rebuilds_the_strip_once() {
    let mut v = toon(600);
    let before = v.web.builds;
    let batch: Vec<ProbeResult> = (0..512)
        .map(|i| ProbeResult {
            source: id(i),
            size: Some((800, 1000 + i as u32)),
        })
        .collect();
    v.on_probed_batch(&batch);
    assert_eq!(
        v.web.builds - before,
        1,
        "결과마다가 아니라 한 번만 다시 만든다"
    );
    let still: Vec<usize> = v.probe_wanted(600).iter().map(index_of).collect();
    assert!(still.iter().all(|&i| i >= 512), "512장은 크기를 안다");
    let total = v.webtoon_scroll().map_or(0.0, |s| s.1);
    let known: f64 = (0..512).map(|i| 1000.0 + f64::from(i)).sum();
    assert!(total > known, "{total} vs {known}");
}

// ---- M-2: 조회가 실패한 장 ----

#[test]
fn pages_whose_size_lookup_failed_stop_occupying_the_probe_window() {
    let mut v = toon(300);
    let failed: Vec<ProbeResult> = (0..70)
        .map(|i| ProbeResult {
            source: id(i),
            size: None,
        })
        .collect();
    v.on_probed_batch(&failed);
    let want = v.probe_wanted(64);
    assert_eq!(want.len(), 64, "실패한 70장 뒤의 먼 장이 창을 채운다");
    assert!(want.iter().all(|s| index_of(s) >= 70), "{want:?}");
    // 모드를 껐다 켜도 기억한다(조회 스레드도 그 장을 다시 조회하지 않는다).
    v.execute(Command::ToggleWebtoon);
    v.execute(Command::ToggleWebtoon);
    assert!(v.probe_wanted(64).iter().all(|s| index_of(s) >= 70));
    // 목록을 새로 놓으면 잊는다.
    v.execute(Command::Drop {
        entries: (0..300)
            .map(|i| Entry::file(PathBuf::from(format!("/toon/p{i:04}.png")), STAMP))
            .collect(),
        append: false,
    });
    assert!(v.probe_wanted(64).iter().any(|s| index_of(s) < 70));
}

#[test]
fn a_decoded_page_is_known_even_if_its_size_lookup_had_failed() {
    let mut v = toon(10);
    v.on_probed_batch(&[ProbeResult {
        source: id(2),
        size: None,
    }]);
    feed(&mut v, 2, 800, 400);
    let total = v.webtoon_scroll().map_or(0.0, |s| s.1);
    assert!(total > 0.0);
    assert!(!v.probe_wanted(10).contains(&id(2)));
}

// ---- M-3: 창이 바뀌면 거리를 다시 매긴다 ----

#[test]
fn a_cached_page_that_comes_into_the_window_while_scrolling_inside_a_tall_page_gets_a_finite_distance()
 {
    let mut v = toon(40);
    feed(&mut v, 0, 800, 6000); // 아주 긴 첫 장
    for i in 1..10 {
        feed(&mut v, i, 800, 100); // 납작한 장들(창 밖이라 캐시에만 들어간다)
    }
    // 현재가 0인 채 거리를 다시 매기게 한다: 장 5는 지금 창 밖이라 가장 먼 거리가 된다.
    v.execute(Command::Next);
    v.execute(Command::First);
    assert_eq!(current(&v), 0);
    assert_eq!(v.cache.distance_of(&key(5)), Some(u32::MAX));
    // 첫 장 안에서 아래로 스크롤하면 현재는 그대로인데 장 1~9가 창에 들어온다.
    pan_down(&mut v, 5800.0);
    assert_eq!(current(&v), 0);
    assert_eq!(
        v.cache.distance_of(&key(5)),
        Some(9),
        "새로 창에 들어온 장도 현재에서의 거리(다음 5장 = 9)를 갖는다"
    );
}

// ---- M-4: 캐시가 내보낸 장 ----

#[test]
fn pages_the_cache_gave_up_are_not_held_unless_they_are_on_screen() {
    let budget = MemoryBudget::with_cache_limit(130_000);
    let mut v = open_toon(Arc::clone(&budget), 50, (800.0, 1000.0));
    for i in 0..3 {
        feed_image(&mut v, i, pic_with(100, 100, vec![0; 40_000])); // 장 0·1은 보이고 장 2는 위아래 여유
    }
    assert!(loaded(&v, 0) && loaded(&v, 1) && loaded(&v, 2));
    let margin = v.webtoon_image(&id(2)).cloned().expect("여유 장");
    // 화면에 올리는 GPU 텍스처 예약이 캐시의 먼 항목을 내보낸다(UI가 하는 일).
    let _gpu = v.reserve_gpu(80_000).expect("예약");
    assert!(!v.cache.contains(&key(2)));
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    assert!(!loaded(&v, 2), "캐시가 내보내고 화면에도 없는 장은 놓는다");
    assert_eq!(
        Arc::strong_count(&margin),
        1,
        "예산 밖에서 쥐는 사본이 없다"
    );
    assert!(loaded(&v, 1), "화면에 보이는 장은 그대로 그린다");
    assert!(loaded(&v, 0));
    // 놓은 장은 다시 요구에 오른다.
    assert!(demanded(&v).iter().any(|(i, _)| *i == 2));
    assert!(budget.used(Kind::Cache) <= 130_000);
}

// ---- 평가 MED 시험 구멍: 거절·창 밖·복구·폭·한도 ----

#[test]
fn an_arrival_outside_the_window_is_cached_but_not_held() {
    let mut v = toon(1000);
    feed(&mut v, 500, 800, 1600); // 추정과 같은 높이라 창은 그대로
    assert!(!loaded(&v, 500));
    assert_eq!(v.webtoon_resident(), 0);
    assert!(v.cache.contains(&key(500)), "캐시에는 들어간다");
}

#[test]
fn a_page_the_cache_rejected_is_not_held_even_when_it_is_on_screen() {
    let budget = MemoryBudget::with_cache_limit(100_000);
    let mut v = open_toon(budget, 50, (800.0, 1000.0));
    feed_image(&mut v, 0, pic_with(100, 100, vec![0; 40_000]));
    // 장 1은 보이는 장인데 상한(100 KB)에 장 0과 함께 들어가지 못해 거절된다.
    feed_image(&mut v, 1, pic_with(100, 100, vec![0; 70_000]));
    feed_image(&mut v, 2, pic_with(100, 100, vec![0; 40_000]));
    assert!(!v.cache.contains(&key(1)), "장 1은 거절됐다");
    assert!(loaded(&v, 0) && loaded(&v, 2) && v.cache.contains(&key(2)));
    assert!(
        !loaded(&v, 1),
        "캐시가 거절한 장은 쥐지 않는다(예산 밖 메모리)"
    );
}

#[test]
fn the_current_page_is_held_even_when_the_cache_rejects_it() {
    let budget = MemoryBudget::with_cache_limit(100_000);
    let mut v = open_toon(budget, 50, (800.0, 1000.0));
    feed_image(&mut v, 0, pic_with(100, 100, vec![0; 200_000]));
    assert!(!v.cache.contains(&key(0)));
    assert!(loaded(&v, 0), "현재 장은 한 장 보기처럼 예외");
}

#[test]
fn a_rejected_page_that_is_still_in_the_window_is_decoded_again_with_a_new_generation_when_the_window_moves()
 {
    let budget = MemoryBudget::with_cache_limit(100_000);
    let mut v = open_toon(budget, 50, (800.0, 1000.0));
    for i in 0..3 {
        feed_image(&mut v, i, pic_with(100, 100, vec![0; 40_000]));
    }
    assert!(
        !v.cache.contains(&key(2)) && !loaded(&v, 2),
        "장 2는 거절됐다"
    );
    let g0 = v.demand(2048).generation;
    pan_down(&mut v, 800.0); // 창이 한 장 더 내려간다(장 2는 여전히 창 안)
    let d = v.demand(2048);
    assert!(
        d.generation > g0,
        "서비스는 끝난 것으로 아는데 우리에겐 없다: 새 세대로 다시 디코드시킨다"
    );
    assert!(d.items.iter().any(|i| i.source == id(2)));
}

#[test]
fn zoom_at_keeps_the_width_percent_inside_its_range() {
    let mut v = toon(3);
    feed_all(&mut v, 3, 800, 400);
    let zoom = |v: &mut Viewer, factor: f32| {
        v.execute(Command::ZoomAt {
            factor,
            cursor: Vec2::new(0.0, 0.0),
        });
        v.options().webtoon_width
    };
    assert_eq!(zoom(&mut v, 1000.0), 400, "상한");
    assert_eq!(zoom(&mut v, 0.0001), 10, "하한");
    assert_eq!(zoom(&mut v, f32::NAN), 10, "NaN은 무시");
    assert_eq!(zoom(&mut v, -3.0), 10, "음수는 무시");
}

#[test]
fn the_screen_limit_stays_between_1024_and_16384() {
    let mut v = toon(3);
    assert_eq!(v.demand(2048).screen_max_side, 1600);
    feed(&mut v, 0, 800, 60_000); // 높이 60000 px
    assert_eq!(v.demand(2048).screen_max_side, 16_384, "상한");
    let mut small = toon(3);
    for i in 0..3 {
        feed(&mut small, i, 800, 100); // 높이 100 px
    }
    assert_eq!(small.demand(2048).screen_max_side, 1024, "하한");
}

#[test]
fn archive_pages_are_never_listed_for_size_lookup() {
    let archive = |i: u32| Entry {
        id: SourceId::ArchiveEntry {
            archive: PathBuf::from("/books/b.cbz"),
            index: i,
            raw_name: format!("p{i}.png").into_bytes(),
            inner: None,
        },
        display_name: format!("p{i}.png"),
        stamp: STAMP,
    };
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: vec![
            archive(0),
            Entry::file(PathBuf::from("/toon/p0001.png"), STAMP),
            archive(2),
            Entry::file(PathBuf::from("/toon/p0003.png"), STAMP),
        ],
        append: false,
    });
    v.execute(Command::ToggleWebtoon);
    let mut want = v.probe_wanted(10);
    want.sort_by_key(|s| format!("{s:?}"));
    assert_eq!(want, vec![id(1), id(3)], "일반 파일만");
}

// ---- 평가 MED 6: 위로 스크롤해 추정 높이 장으로 들어갈 때 ----

#[test]
fn scrolling_up_into_a_page_of_estimated_height_keeps_the_page_below_still_when_its_real_height_arrives()
 {
    let mut v = toon(10);
    for i in 1..10 {
        feed(&mut v, i, 800, 800); // 장 0만 크기를 모른다(추정 800)
    }
    v.execute(Command::Next); // 장 1의 맨 위
    v.execute(Command::Pan {
        delta: Vec2::new(0.0, 300.0),
    }); // 위로 300: 장 0의 아래쪽 300 px이 보인다
    assert_eq!(current(&v), 0);
    assert_eq!(page_top(&v, 1), Some(300.0));
    feed(&mut v, 0, 800, 4000); // 실제 높이가 온다
    assert_eq!(
        page_top(&v, 1),
        Some(300.0),
        "아래 장이 제자리라 장 0의 아래쪽이 이어 보인다(화면이 튀지 않는다)"
    );
}

#[test]
fn an_estimated_page_entered_from_above_or_by_a_jump_keeps_its_top_line_when_its_real_height_arrives()
 {
    let mut v = toon(10);
    for i in 1..10 {
        feed(&mut v, i, 800, 800);
    }
    // 위로 올라가 장 0 안에 들어갔다가(from below), 맨 위로 점프한다.
    v.execute(Command::Next);
    v.execute(Command::Pan {
        delta: Vec2::new(0.0, 300.0),
    });
    v.execute(Command::First);
    feed(&mut v, 0, 800, 4000);
    assert_eq!(
        page_top(&v, 0),
        Some(0.0),
        "점프한 뒤에는 장의 윗선이 그대로"
    );
    // 아래로 읽어 내려가며 들어온 장도 윗선 기준을 지킨다.
    let mut w = toon(10);
    for i in [0, 1, 2, 3, 5, 6, 7, 8, 9] {
        feed(&mut w, i, 800, 800);
    }
    pan_down(&mut w, 2500.0); // 장 3 안(2400..3200)
    pan_down(&mut w, 900.0); // y = 3400 → 장 4(3200..4000, 크기 모름) 안 200 px
    assert_eq!(current(&w), 4);
    let top = page_top(&w, 4);
    feed(&mut w, 4, 800, 5000);
    assert_eq!(
        page_top(&w, 4),
        top,
        "아래로 읽으며 들어온 장은 윗선이 그대로"
    );
}
