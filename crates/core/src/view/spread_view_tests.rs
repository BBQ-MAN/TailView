//! 두 쪽 보기 × `Viewer`: 배치(Placement 2개)·묶음 확대·이동·넘기기·한 장씩 밀기·프리페치 요구·상태 줄·크기 도착.
//! 목록은 코드로 만든 항목, 디코드 결과는 서비스가 낸 것처럼 먹인다(디스크·스레드·시간 없음).

use super::*;
use crate::collection::{Entry, SortKey};
use crate::i18n::Lang;
use crate::pixels::{ColorInfo, Frames, PixelBuffer, PixelFormat};
use crate::service::{Outcome, Priority};

const STAMP: FileStamp = FileStamp {
    len: 100,
    mtime: None,
};

fn id(i: usize) -> SourceId {
    SourceId::File {
        path: PathBuf::from(format!("/book/p{i:02}.png")),
    }
}

fn pic(w: u32, h: u32) -> Arc<DecodedImage> {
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

/// `n`장짜리 책을 놓고 첫 쪽을 연 뷰어(창 1200×900). 두 쪽 보기는 꺼져 있다.
fn book(n: usize) -> Viewer {
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(1200.0, 900.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: (0..n)
            .map(|i| Entry::file(PathBuf::from(format!("/book/p{i:02}.png")), STAMP))
            .collect(),
        append: false,
    });
    v
}

fn spread_book(n: usize) -> Viewer {
    let mut v = book(n);
    v.execute(Command::ToggleSpread);
    v
}

/// 쪽 `i`의 디코드 결과(`w`×`h`)를 먹인다.
fn feed(v: &mut Viewer, i: usize, w: u32, h: u32) {
    v.on_outcome(Outcome {
        source: id(i),
        level: Level::Screen,
        stamp: Some(STAMP),
        result: Ok(pic(w, h)),
        hold: None,
    });
}

/// 세로로 긴 쪽(600×900)들을 먹인다.
fn feed_portrait(v: &mut Viewer, pages: &[usize]) {
    for &i in pages {
        feed(v, i, 600, 900);
    }
}

fn lead(v: &Viewer) -> usize {
    v.list().current_index().expect("현재 쪽")
}

fn shown(v: &Viewer) -> Vec<usize> {
    v.layout()
        .iter()
        .map(|p| (0..40).find(|&i| id(i) == p.source).expect("책의 쪽"))
        .collect()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

fn demanded(v: &Viewer) -> Vec<(usize, Priority)> {
    v.demand(4096)
        .items
        .iter()
        .filter_map(|it| {
            (0..40)
                .find(|&i| id(i) == it.source)
                .map(|i| (i, it.priority))
        })
        .collect()
}

// ---- 옵션·모드 ----

#[test]
fn the_spread_options_are_off_by_default_and_toggle_the_view_mode() {
    let mut v = Viewer::new();
    assert_eq!(v.state().mode, ViewMode::Single);
    assert!(!v.options().spread && !v.options().rtl && !v.options().cover_alone);
    v.execute(Command::ToggleSpread);
    assert_eq!(
        v.state().mode,
        ViewMode::Spread {
            rtl: false,
            cover_alone: false
        }
    );
    v.execute(Command::ToggleSpreadRtl);
    v.execute(Command::ToggleCoverAlone);
    assert_eq!(
        v.state().mode,
        ViewMode::Spread {
            rtl: true,
            cover_alone: true
        }
    );
    v.execute(Command::ToggleSpread);
    assert_eq!(v.state().mode, ViewMode::Single, "끄면 한 장 보기");
    assert!(
        v.options().rtl && v.options().cover_alone,
        "방향·표지 따로는 기억해 둔다"
    );
    v.execute(Command::ToggleSpread);
    assert_eq!(
        v.state().mode,
        ViewMode::Spread {
            rtl: true,
            cover_alone: true
        }
    );
}

#[test]
fn options_loaded_from_settings_set_the_mode_and_a_fresh_open_keeps_it() {
    let mut v = Viewer::new();
    v.set_options(ViewOptions {
        spread: true,
        rtl: true,
        ..ViewOptions::default()
    });
    let want = ViewMode::Spread {
        rtl: true,
        cover_alone: false,
    };
    assert_eq!(v.state().mode, want);
    v.execute(Command::Open("/x/a.png".into()));
    assert_eq!(v.state().mode, want, "새 이미지를 열어도 모드는 그대로");
    v.execute(Command::ResetView);
    assert_eq!(v.state().mode, want);
}

#[test]
fn spread_commands_work_without_an_image_and_a_single_file_without_a_list_stays_single() {
    let mut v = Viewer::new();
    assert!(
        v.execute(Command::ToggleSpread).is_empty(),
        "이미지가 없으면 요구도 없다"
    );
    v.execute(Command::Open("/x/a.png".into()));
    v.on_decoded(
        &SourceId::File {
            path: "/x/a.png".into(),
        },
        pic(600, 900),
    );
    assert_eq!(v.layout().len(), 1, "목록이 없으면 짝도 없다");
    assert_eq!(v.spread(), None);
}

// ---- 배치 ----

#[test]
fn two_pages_sit_side_by_side_as_one_bundle_left_to_right() {
    let mut v = spread_book(6);
    feed_portrait(&mut v, &[0, 1]);
    assert_eq!(shown(&v), [0, 1]);
    let p = v.layout();
    let (a, b) = (p[0].rect, p[1].rect);
    assert!(close(a.min.x, 0.0) && close(a.size.x, 600.0), "{a:?}");
    assert!(close(b.min.x, 600.0) && close(b.size.x, 600.0), "{b:?}");
    assert!(close(a.size.y, 900.0) && close(b.size.y, 900.0));
    assert!(close(a.min.x + a.size.x, b.min.x), "틈 없이 붙는다");
    assert_eq!(
        v.spread(),
        Some(spread::Spread {
            lead: 0,
            trail: Some(1)
        })
    );
}

#[test]
fn right_to_left_puts_the_lead_page_on_the_right() {
    let mut v = spread_book(6);
    v.execute(Command::ToggleSpreadRtl);
    feed_portrait(&mut v, &[0, 1]);
    assert_eq!(
        shown(&v),
        [1, 0],
        "왼쪽 자리가 먼저: 짝(1)이 왼쪽, 리드(0)가 오른쪽"
    );
    let p = v.layout();
    assert!(p[0].rect.min.x < p[1].rect.min.x);
}

#[test]
fn pages_of_different_heights_are_scaled_to_the_shorter_height_and_the_bundle_is_centered() {
    let mut v = spread_book(4);
    feed(&mut v, 0, 600, 900);
    feed(&mut v, 1, 600, 600);
    let p = v.layout();
    // 공통 높이 = 600 → 리드 너비 400, 짝 너비 600, 합계 1000×600. 창 1200×900이라 100%로 가운데.
    assert!(close(p[0].rect.size.y, 600.0) && close(p[1].rect.size.y, 600.0));
    assert!(close(p[0].rect.size.x, 400.0) && close(p[1].rect.size.x, 600.0));
    assert!(
        close(p[0].rect.min.x, 100.0),
        "묶음이 가운데: {:?}",
        p[0].rect
    );
    assert!(
        close(p[0].rect.min.y, 150.0) && close(p[1].rect.min.y, 150.0),
        "위 맞춤이 아니라 같은 높이"
    );
    assert!(close(p[0].rect.min.x + p[0].rect.size.x, p[1].rect.min.x));
}

#[test]
fn a_big_bundle_is_shrunk_to_fit_the_window_as_one() {
    let mut v = spread_book(4);
    feed(&mut v, 0, 1200, 1800);
    feed(&mut v, 1, 1200, 1800);
    let p = v.layout();
    // 묶음 2400×1800 → 창 1200×900에 맞춰 0.5배.
    assert!(close(p[0].rect.size.x, 600.0) && close(p[1].rect.size.x, 600.0));
    assert!(close(p[0].rect.size.y, 900.0));
    assert!(close(v.zoom_percent(), 50.0), "{}", v.zoom_percent());
}

#[test]
fn the_layout_waits_for_the_partner_so_it_does_not_jump_when_the_partner_arrives() {
    let mut v = spread_book(6);
    feed_portrait(&mut v, &[0]);
    assert!(
        v.layout().is_empty(),
        "짝 자리를 비워 둔 채 한쪽만 그리지 않는다"
    );
    assert!(v.is_loading(), "짝을 기다리는 중");
    assert!(v.image().is_some(), "리드 이미지는 이미 있다");
    feed_portrait(&mut v, &[1]);
    assert_eq!(shown(&v), [0, 1]);
    assert!(!v.is_loading());
}

#[test]
fn a_partner_that_arrives_wide_collapses_the_spread_to_the_lead_alone_once() {
    let mut v = spread_book(6);
    feed_portrait(&mut v, &[0]);
    let _ = v.take_demand_dirty();
    feed(&mut v, 1, 1800, 900);
    assert_eq!(shown(&v), [0], "펼침면은 혼자 보인다: 리드만");
    assert_eq!(v.spread().map(|s| s.trail), Some(None));
    assert!(v.take_demand_dirty(), "짝이 사라졌으니 요구가 달라졌다");
    let r = v.layout()[0].rect;
    assert!(
        close(r.min.x, 300.0) && close(r.size.x, 600.0),
        "혼자면 가운데: {r:?}"
    );
    assert!(!v.is_loading());
    // 다음은 펼침면(1) 혼자, 그다음 (2,3).
    v.execute(Command::Next);
    assert_eq!(lead(&v), 1);
    feed(&mut v, 1, 1800, 900);
    assert_eq!(shown(&v), [1]);
    v.execute(Command::Next);
    assert_eq!(lead(&v), 2);
}

#[test]
fn a_wide_lead_page_is_shown_alone() {
    let mut v = spread_book(4);
    feed(&mut v, 0, 1800, 900);
    assert_eq!(shown(&v), [0]);
    assert!(!v.is_loading(), "혼자이므로 짝을 기다리지 않는다");
}

#[test]
fn a_partner_that_fails_to_decode_leaves_the_lead_alone_without_an_error_banner() {
    let mut v = spread_book(4);
    feed_portrait(&mut v, &[0]);
    v.on_failed(&id(1), ViewerError::new(ErrorKind::Corrupt, "bad"));
    assert_eq!(shown(&v), [0]);
    assert!(v.error().is_none(), "이웃의 실패는 배너로 올리지 않는다");
    assert!(!v.is_loading());
}

#[test]
fn toggling_the_mode_keeps_the_current_page_and_goes_back_to_one_placement() {
    let mut v = book(6);
    feed_portrait(&mut v, &[0, 1]);
    assert_eq!(shown(&v), [0]);
    v.execute(Command::Next);
    assert_eq!(lead(&v), 1);
    feed_portrait(&mut v, &[1, 2]);
    let effects = v.execute(Command::ToggleSpread);
    assert!(effects.contains(&Effect::DemandChanged));
    assert_eq!(lead(&v), 1, "현재 쪽이 리드가 된다");
    assert_eq!(shown(&v), [1, 2], "캐시에서 곧바로");
    v.execute(Command::ToggleSpread);
    assert_eq!(shown(&v), [1]);
    assert_eq!(lead(&v), 1);
}

// ---- 넘기기 ----

#[test]
fn next_and_prev_move_one_pair_at_a_time() {
    let mut v = spread_book(7);
    feed_portrait(&mut v, &[0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(shown(&v), [0, 1]);
    v.execute(Command::Next);
    assert_eq!((lead(&v), shown(&v)), (2, vec![2, 3]));
    v.execute(Command::Next);
    v.execute(Command::Next);
    assert_eq!(
        (lead(&v), shown(&v)),
        (6, vec![6]),
        "홀수 장의 마지막 쪽은 혼자"
    );
    assert!(
        !v.execute(Command::Next).contains(&Effect::DemandChanged),
        "끝에서 멈춘다"
    );
    assert_eq!(lead(&v), 6);
    v.execute(Command::Prev);
    assert_eq!(lead(&v), 4);
    v.execute(Command::Prev);
    v.execute(Command::Prev);
    assert_eq!(lead(&v), 0);
    assert!(v.execute(Command::Prev).is_empty(), "처음에서 멈춘다");
}

#[test]
fn the_cover_alone_option_shows_the_first_page_alone_then_pairs_from_the_second() {
    let mut v = spread_book(6);
    v.execute(Command::ToggleCoverAlone);
    feed_portrait(&mut v, &[0, 1, 2, 3, 4, 5]);
    assert_eq!(shown(&v), [0]);
    let r = v.layout()[0].rect;
    assert!(close(r.min.x, 300.0), "표지는 가운데");
    v.execute(Command::Next);
    assert_eq!((lead(&v), shown(&v)), (1, vec![1, 2]));
    v.execute(Command::Next);
    assert_eq!((lead(&v), shown(&v)), (3, vec![3, 4]));
    v.execute(Command::Next);
    assert_eq!((lead(&v), shown(&v)), (5, vec![5]));
    v.execute(Command::Prev);
    assert_eq!(lead(&v), 3);
    v.execute(Command::Prev);
    v.execute(Command::Prev);
    assert_eq!((lead(&v), shown(&v)), (0, vec![0]));
}

#[test]
fn first_last_and_ten_keep_the_pairing_phase() {
    let mut v = spread_book(10);
    feed_portrait(&mut v, &(0..10).collect::<Vec<_>>());
    v.execute(Command::Last);
    assert_eq!((lead(&v), shown(&v)), (8, vec![8, 9]), "끝: 마지막 쌍");
    v.execute(Command::First);
    assert_eq!(lead(&v), 0);
    v.execute(Command::NextTen);
    assert_eq!(lead(&v), 8, "10장 뒤는 끝으로 당긴 뒤 위상을 맞춘다");
    v.execute(Command::PrevTen);
    assert_eq!(lead(&v), 0);
    // 표지 따로(홀수 위상): 마지막 쪽 9는 혼자
    v.execute(Command::ToggleCoverAlone);
    v.execute(Command::Last);
    assert_eq!((lead(&v), shown(&v).len()), (9, 1));
}

#[test]
fn shifting_by_one_page_fixes_a_misaligned_pairing_and_going_back_does_not_overlap() {
    let mut v = spread_book(8);
    feed_portrait(&mut v, &(0..8).collect::<Vec<_>>());
    v.execute(Command::Next); // (2,3)
    let e = v.execute(Command::SpreadShiftForward); // → (3,4)
    assert!(e.contains(&Effect::DemandChanged));
    assert_eq!((lead(&v), shown(&v)), (3, vec![3, 4]));
    v.execute(Command::Next);
    assert_eq!(lead(&v), 5, "밀린 짝이 이어진다");
    v.execute(Command::Prev);
    assert_eq!(lead(&v), 3);
    v.execute(Command::Prev);
    assert_eq!(
        (lead(&v), shown(&v)),
        (1, vec![1, 2]),
        "앞은 현재 쪽 바로 앞에서 거꾸로 짝을 짓는다"
    );
    v.execute(Command::Prev);
    assert_eq!(
        (lead(&v), shown(&v)),
        (0, vec![0]),
        "0은 혼자 보인다: (0,1)이면 1이 겹친다"
    );
    v.execute(Command::Next);
    assert_eq!(lead(&v), 1, "되돌아오면 같은 쌍");
    let e = v.execute(Command::SpreadShiftBack);
    assert!(e.contains(&Effect::DemandChanged));
    assert_eq!(lead(&v), 0);
    assert!(
        v.execute(Command::SpreadShiftBack).is_empty(),
        "처음에서 멈춘다"
    );
    // 끝에서 앞으로 밀기는 없다.
    v.execute(Command::Last);
    v.execute(Command::SpreadShiftForward);
    v.execute(Command::SpreadShiftForward);
    assert_eq!(lead(&v), 7);
    assert!(v.execute(Command::SpreadShiftForward).is_empty());
}

#[test]
fn shift_commands_do_nothing_in_single_mode() {
    let mut v = book(6);
    feed_portrait(&mut v, &[0]);
    assert!(v.execute(Command::SpreadShiftForward).is_empty());
    assert_eq!(lead(&v), 0);
    assert!(!v.can_shift_spread(true) && !v.can_shift_spread(false));
}

#[test]
fn the_end_of_the_list_is_reported_by_has_next_and_has_prev_in_pairs() {
    let mut v = spread_book(3);
    feed_portrait(&mut v, &[0, 1, 2]);
    assert!(v.has_next() && !v.has_prev());
    v.execute(Command::Next);
    assert_eq!(lead(&v), 2);
    assert!(!v.has_next() && v.has_prev());
}

// ---- 묶음 확대·이동 ----

#[test]
fn zoom_and_pan_treat_the_two_pages_as_one_bundle() {
    let mut v = spread_book(4);
    feed_portrait(&mut v, &[0, 1]);
    let before = v.layout();
    v.execute(Command::ZoomIn);
    let after = v.layout();
    let k = after[0].rect.size.x / before[0].rect.size.x;
    assert!(k > 1.1, "확대됐다: {k}");
    assert!(
        close(after[1].rect.size.x / before[1].rect.size.x, k),
        "두 쪽이 같은 비율로"
    );
    assert!(
        close(
            after[0].rect.min.x + after[0].rect.size.x,
            after[1].rect.min.x
        ),
        "붙은 채로"
    );
    assert!(v.pannable_x(), "묶음이 창보다 넓다");
    let x0 = v.layout()[0].rect.min.x;
    v.execute(Command::PanLeft);
    let (a, b) = (v.layout()[0].rect, v.layout()[1].rect);
    assert!(a.min.x > x0, "그림이 오른쪽으로 밀렸다");
    assert!(close(a.min.x + a.size.x, b.min.x), "함께 움직인다");
    v.execute(Command::Fit);
    let p = v.layout();
    assert!(close(p[0].rect.size.x + p[1].rect.size.x, 1200.0));
    v.execute(Command::Actual);
    assert!(close(v.zoom_percent(), 100.0));
}

#[test]
fn fit_height_and_width_use_the_bundle_size() {
    let mut v = spread_book(4);
    feed(&mut v, 0, 300, 900);
    feed(&mut v, 1, 300, 900); // 묶음 600×900, 창 1200×900
    v.execute(Command::FitWidth);
    let r = v.layout()[0].rect;
    assert!(
        close(r.size.x, 600.0) && close(r.size.y, 1800.0),
        "묶음 너비가 창 너비에 맞는다: {r:?}"
    );
    v.execute(Command::FitHeight);
    let r = v.layout()[0].rect;
    assert!(close(r.size.y, 900.0) && close(r.size.x, 300.0), "{r:?}");
}

// ---- 요구(프리페치) ----

#[test]
fn the_demand_covers_the_visible_pair_then_the_next_pair_then_the_previous_pair() {
    let mut v = spread_book(12);
    v.execute(Command::Next);
    v.execute(Command::Next);
    v.execute(Command::Next); // 리드 6
    assert_eq!(lead(&v), 6);
    assert_eq!(
        demanded(&v),
        [
            (6, Priority::Visible),
            (7, Priority::Visible),
            (8, Priority::Next),
            (9, Priority::Next),
            (4, Priority::Prev),
            (5, Priority::Prev),
            (10, Priority::Other),
        ]
    );
}

/// 실제 바이트가 있는 `side`×`side` 쪽(캐시 상한 시험용: 쪽당 `side*side*4`바이트).
fn pic_with_bytes(side: u32) -> Arc<DecodedImage> {
    let mut img = pic(side, side);
    if let Some(i) = Arc::get_mut(&mut img)
        && let Frames::Still(p) = &mut i.frames
    {
        p.bytes = vec![0; (side * side * 4) as usize];
    }
    img
}

#[test]
fn in_a_small_cache_the_lead_after_the_next_pair_is_not_the_first_to_be_evicted() {
    use crate::cache::MemoryBudget;
    // 쪽 64바이트, 캐시는 5쪽: 한 장 보기에서 0~4쪽을 받아 두고 두 쪽 보기로 바꾼다(리드 0: 보이는 0-1, 다음 2-3, 그다음 쌍 리드 4).
    let mut v = Viewer::with_budget(MemoryBudget::with_cache_limit(5 * 64));
    v.set_viewport(Viewport {
        size: Vec2::new(1200.0, 900.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: (0..12)
            .map(|i| Entry::file(PathBuf::from(format!("/book/p{i:02}.png")), STAMP))
            .collect(),
        append: false,
    });
    for i in 0..=4 {
        v.on_outcome(Outcome {
            source: id(i),
            level: Level::Screen,
            stamp: Some(STAMP),
            result: Ok(pic_with_bytes(4)),
            hold: None,
        });
    }
    v.execute(Command::ToggleSpread);
    // 목록이 바뀌어 캐시 항목의 거리를 다시 매긴다(`refresh_focus`).
    v.execute(Command::Drop {
        entries: vec![Entry::file(PathBuf::from("/book/p99.png"), STAMP)],
        append: true,
    });
    assert_eq!(lead(&v), 0);
    // 창 밖의 먼 쪽이 도착해 자리를 요구해도 창 안의 쪽(4쪽 포함)은 쫓겨나지 않는다.
    v.on_outcome(Outcome {
        source: id(9),
        level: Level::Screen,
        stamp: Some(STAMP),
        result: Ok(pic_with_bytes(4)),
        hold: None,
    });
    assert_eq!(
        demanded(&v),
        [],
        "0~4쪽이 모두 캐시에 남아 있어 다시 요구할 것이 없다"
    );
}

#[test]
fn already_cached_neighbors_are_not_demanded_again() {
    let mut v = spread_book(12);
    feed_portrait(&mut v, &[0, 1, 2, 3]);
    assert_eq!(demanded(&v), [(4, Priority::Other)]);
}

#[test]
fn the_demand_at_the_edges_has_no_missing_neighbors() {
    let v = spread_book(2);
    assert_eq!(
        demanded(&v),
        [(0, Priority::Visible), (1, Priority::Visible)]
    );
    let v = spread_book(1);
    assert_eq!(demanded(&v), [(0, Priority::Visible)]);
}

#[test]
fn a_wide_neighbor_is_demanded_alone_and_the_pair_after_it_still_gets_prefetched() {
    let mut v = spread_book(8);
    feed_portrait(&mut v, &[0, 1]);
    feed(&mut v, 2, 1800, 900); // 다음 쌍의 리드가 펼침면
    assert_eq!(
        demanded(&v),
        [(3, Priority::Other)],
        "2는 캐시에 있고, 그 뒤(3)를 미리 읽는다"
    );
}

#[test]
fn archive_pages_in_a_spread_keep_the_256_mib_cap_for_neighbors_but_always_demand_the_visible_pair()
{
    let mut v = Viewer::new();
    let big = 150 * 1024 * 1024;
    v.execute(Command::Drop {
        entries: (0..10u32)
            .map(|i| Entry {
                id: SourceId::ArchiveEntry {
                    archive: PathBuf::from("/b.cbz"),
                    index: i,
                    raw_name: format!("p{i}.png").into_bytes(),
                    inner: None,
                },
                display_name: format!("p{i}.png"),
                stamp: FileStamp {
                    len: big,
                    mtime: None,
                },
            })
            .collect(),
        append: false,
    });
    v.execute(Command::ToggleSpread);
    let idx: Vec<(u32, Priority)> = v
        .demand(4096)
        .items
        .iter()
        .filter_map(|i| match &i.source {
            SourceId::ArchiveEntry { index, .. } => Some((*index, i.priority)),
            _ => None,
        })
        .collect();
    // 보이는 두 쪽은 늘 요구한다(합계 300 MiB가 상한을 넘어도). 이웃은 상한에 걸려 없다.
    assert_eq!(idx, [(0, Priority::Visible), (1, Priority::Visible)]);
}

// ---- 상태 줄·크기 도착 ----

#[test]
fn the_status_line_shows_both_pages_as_a_range() {
    let mut v = spread_book(120);
    feed_portrait(&mut v, &[0, 1]);
    let line = v.status_line(Lang::En).expect("상태 줄");
    assert!(line.contains("1-2 / 120"), "{line}");
    for _ in 0..5 {
        v.execute(Command::Next);
    }
    feed_portrait(&mut v, &[10, 11]);
    let line = v.status_line(Lang::Ko).expect("상태 줄");
    assert!(line.contains("11-12 / 120"), "{line}");
    v.execute(Command::ToggleSpread);
    assert!(
        v.status_line(Lang::En)
            .expect("상태 줄")
            .contains("11 / 120")
    );
}

#[test]
fn the_status_line_shows_one_page_when_the_partner_failed_to_decode() {
    let mut v = spread_book(4);
    feed_portrait(&mut v, &[0]);
    v.on_failed(&id(1), ViewerError::new(ErrorKind::Corrupt, "bad"));
    let line = v.status_line(Lang::En).expect("상태 줄");
    assert!(line.contains("1 / 4") && !line.contains("1-2"), "{line}");
}

#[test]
fn sorting_ends_the_lone_view_and_re_pairs_the_lead_with_its_new_neighbour() {
    let mut v = spread_book(8);
    feed_portrait(&mut v, &(0..8).collect::<Vec<_>>());
    v.execute(Command::Next);
    v.execute(Command::SpreadShiftForward);
    for _ in 0..3 {
        v.execute(Command::Prev);
    }
    assert_eq!(
        (lead(&v), shown(&v)),
        (0, vec![0]),
        "겹침을 피해 혼자 보인다"
    );
    v.execute(Command::SortBy(SortKey::Name));
    assert_eq!(
        (lead(&v), shown(&v)),
        (0, vec![0, 1]),
        "정렬 뒤에는 이웃과 다시 짝"
    );
}

#[test]
fn sizes_that_arrive_for_far_away_pages_do_not_move_the_current_pair() {
    let mut v = spread_book(20);
    for _ in 0..4 {
        v.execute(Command::Next);
    }
    assert_eq!(lead(&v), 8);
    feed_portrait(&mut v, &[8, 9]);
    let before = shown(&v);
    let rects: Vec<_> = v.layout().iter().map(|p| p.rect).collect();
    // 앞 쌍 근처(6·7), 그 앞(3)에 펼침면이 도착해도 현재 쌍은 그대로다.
    feed(&mut v, 7, 1800, 900);
    feed(&mut v, 6, 1800, 900);
    feed(&mut v, 3, 1800, 900);
    assert_eq!(shown(&v), before);
    let now: Vec<_> = v.layout().iter().map(|p| p.rect).collect();
    assert_eq!(now, rects);
    assert_eq!(lead(&v), 8);
}

#[test]
fn page_sizes_use_the_exif_orientation_when_deciding_wide() {
    let mut v = spread_book(4);
    // 센서 기준 1800×900이지만 90도 방향이면 보이는 크기는 900×1800(세로).
    let rotated = Arc::new(DecodedImage {
        orientation: Orientation::from_exif(6),
        ..(*pic(1800, 900)).clone()
    });
    feed_portrait(&mut v, &[0]);
    v.on_outcome(Outcome {
        source: id(1),
        level: Level::Screen,
        stamp: Some(STAMP),
        result: Ok(rotated),
        hold: None,
    });
    assert_eq!(shown(&v), [0, 1], "방향을 적용한 크기로 판정한다");
}

// ---- 표·키·원격·도움말 ----

#[test]
fn the_spread_commands_are_in_the_table_with_free_keys_in_both_modes_and_not_remote() {
    use crate::command::{
        COMMANDS, Key, KeyChord, Keymap, Mods, RemoteError, find_command, remote_command,
    };
    let km = Keymap::default_keymap();
    let plain = |c: char, shift: bool| KeyChord {
        key: Key::Char(c),
        mods: Mods {
            primary: false,
            shift,
            alt: false,
        },
    };
    let table = [
        ("view.spread", 't', false),
        ("view.spread_rtl", 'y', false),
        ("view.spread_cover", 'u', false),
        ("view.spread_shift", 'j', false),
        ("view.spread_shift_back", 'j', true),
    ];
    let modes = [
        ViewMode::Single,
        ViewMode::Spread {
            rtl: true,
            cover_alone: false,
        },
        ViewMode::Spread {
            rtl: false,
            cover_alone: true,
        },
    ];
    for (id, key, shift) in table {
        let def = find_command(id).unwrap_or_else(|| panic!("{id} 없음"));
        assert_eq!(def.keys, &[plain(key, shift)], "{id}");
        assert!(!def.remote_allowed, "{id}");
        assert_eq!(
            remote_command(id, None),
            Err(RemoteError::NotAllowed),
            "{id}"
        );
        assert_eq!((def.build)().id().as_str(), id);
        for mode in modes {
            assert_eq!(
                km.bound(mode, plain(key, shift)),
                &[def.id],
                "{id}: 이 키는 이 명령 하나만 쓴다({mode:?})"
            );
        }
    }
    // 새 키는 기존 어떤 명령의 키와도 겹치지 않는다(표 전체에서 키가 한 번씩만 나온다).
    for (id, key, shift) in table {
        let users = COMMANDS
            .iter()
            .filter(|d| d.keys.contains(&plain(key, shift)))
            .count();
        assert_eq!(users, 1, "{id}");
    }
}

#[test]
fn the_shift_keys_are_enabled_only_in_spread_mode_with_a_page_to_move_to() {
    use crate::command::find_command;
    let en = |id: &str, v: &Viewer| (find_command(id).expect("표에 있다").enabled)(v);
    let mut v = book(5);
    feed_portrait(&mut v, &[0]);
    assert!(!en("view.spread_shift", &v) && !en("view.spread_shift_back", &v));
    v.execute(Command::ToggleSpread);
    assert!(en("view.spread_shift", &v));
    assert!(
        !en("view.spread_shift_back", &v),
        "처음에서는 앞으로 밀 수 없다"
    );
    v.execute(Command::SpreadShiftForward);
    assert!(en("view.spread_shift_back", &v));
}

#[test]
fn the_help_lists_every_spread_command_with_its_key_in_both_languages() {
    use crate::help::help_rows;
    for lang in [Lang::Ko, Lang::En] {
        let rows = help_rows(lang, "Ctrl");
        for (id, key) in [
            ("view.spread", "T"),
            ("view.spread_rtl", "Y"),
            ("view.spread_cover", "U"),
            ("view.spread_shift", "J"),
            ("view.spread_shift_back", "Shift+J"),
        ] {
            let row = rows
                .iter()
                .find(|r| r.id.as_str() == id)
                .expect("도움말 행");
            assert_eq!(row.keys, [key], "{id}");
            assert!(!row.label.trim().is_empty());
        }
    }
}
