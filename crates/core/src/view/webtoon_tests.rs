//! 웹툰 순수 배치·앵커·가상화 함수의 표 시험(상태·디코드·시간 없음).

use super::webtoon::*;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// 높이/너비 비율 표로 만든 줄. `None`은 크기를 아직 모르는 쪽.
fn strip(aspects: &[Option<f64>], width: f64, gap: f64) -> Strip {
    Strip::build(
        aspects.len(),
        |i| aspects.get(i).copied().flatten(),
        width,
        gap,
    )
}

fn known(n: usize, aspect: f64) -> Vec<Option<f64>> {
    vec![Some(aspect); n]
}

#[test]
fn pages_stack_with_the_gap_between_them_and_none_after_the_last() {
    let s = strip(&[Some(2.0), Some(1.0), Some(3.0)], 100.0, 10.0);
    assert_eq!(s.len(), 3);
    assert_eq!(
        (s.top(0), s.top(1), s.top(2)),
        (Some(0.0), Some(210.0), Some(320.0))
    );
    assert_eq!(
        (s.height(0), s.height(1), s.height(2)),
        (200.0, 100.0, 300.0)
    );
    assert!(
        close(s.total(), 620.0),
        "마지막 뒤에는 간격이 없다: {}",
        s.total()
    );
    assert_eq!(s.top(3), None);
    assert_eq!(s.height(3), 0.0);
}

#[test]
fn gap_zero_and_a_large_gap_only_move_the_tops() {
    let a = known(4, 1.0);
    let flush = strip(&a, 100.0, 0.0);
    assert!(close(flush.total(), 400.0));
    assert_eq!(flush.top(3), Some(300.0));
    let wide = strip(&a, 100.0, 400.0);
    assert!(close(wide.total(), 400.0 + 3.0 * 400.0));
    assert_eq!(wide.top(3), Some(1500.0));
    assert_eq!(wide.height(3), 100.0, "간격은 높이에 섞이지 않는다");
}

#[test]
fn unknown_pages_take_the_median_aspect_of_the_known_ones_or_the_default() {
    let s = strip(&[Some(2.0), None, Some(4.0), None, Some(6.0)], 100.0, 0.0);
    assert_eq!(s.height(1), 400.0, "알려진 비율 2·4·6의 중앙값 4");
    assert_eq!(s.height(3), 400.0);
    assert_eq!(s.height(2), 400.0);
    let none = strip(&[None, None], 100.0, 0.0);
    assert_eq!(none.height(0), DEFAULT_ASPECT * 100.0);
    // 쓸 수 없는 값(0·음수·NaN·무한)은 모르는 것으로 본다.
    let bad = strip(
        &[
            Some(0.0),
            Some(-1.0),
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some(3.0),
        ],
        100.0,
        0.0,
    );
    assert_eq!(bad.height(0), 300.0);
    assert_eq!(bad.height(4), 300.0);
}

#[test]
fn empty_and_single_page_strips_are_well_defined() {
    let e = strip(&[], 100.0, 10.0);
    assert_eq!((e.len(), e.total()), (0, 0.0));
    assert_eq!(e.index_at(50.0), None);
    assert_eq!(e.range_in(0.0, 100.0), 0..0);
    assert_eq!(ScrollAnchor::default().y(&e), 0.0);
    assert_eq!(max_scroll(&e, 500.0), 0.0);
    let one = strip(&[Some(2.0)], 100.0, 10.0);
    assert_eq!(one.index_at(-3.0), Some(0));
    assert_eq!(one.index_at(1e9), Some(0));
    assert_eq!(one.range_in(0.0, 50.0), 0..1);
    assert_eq!(
        one.range_in(200.0, 300.0),
        0..0,
        "끝 선에 닿기만 한 쪽은 안 보인다"
    );
    assert_eq!(max_scroll(&one, 500.0), 0.0, "창보다 짧으면 스크롤 없음");
    assert_eq!(max_scroll(&one, 50.0), 150.0);
}

#[test]
fn degenerate_width_and_gap_never_produce_nan_or_negative_layout() {
    for (w, g) in [
        (0.0, 0.0),
        (f64::NAN, -5.0),
        (-10.0, f64::INFINITY),
        (f64::INFINITY, 1.0),
    ] {
        let s = strip(&known(3, 2.0), w, g);
        assert!(s.total().is_finite() && s.total() >= 0.0, "{w} {g}");
        assert!((0..3).all(|i| s.height(i) >= MIN_PAGE_HEIGHT), "{w} {g}");
        assert!(s.index_at(1.0).is_some());
    }
}

#[test]
fn index_at_picks_the_last_page_that_starts_at_or_above_the_line() {
    let s = strip(&[Some(2.0), Some(1.0), Some(3.0)], 100.0, 10.0); // 0, 210, 320
    for (y, want) in [
        (-5.0, 0),
        (0.0, 0),
        (199.9, 0),
        (205.0, 0),
        (210.0, 1),
        (319.9, 1),
        (320.0, 2),
        (5000.0, 2),
    ] {
        assert_eq!(s.index_at(y), Some(want), "y = {y}");
    }
}

#[test]
fn range_in_lists_pages_that_overlap_the_span_and_skips_the_gaps() {
    let s = strip(&[Some(2.0), Some(1.0), Some(3.0)], 100.0, 10.0); // 0..200, 210..310, 320..620
    assert_eq!(s.range_in(0.0, 1.0), 0..1);
    assert_eq!(s.range_in(150.0, 250.0), 0..2);
    assert_eq!(s.range_in(200.0, 210.0), 0..0, "간격만 걸친다");
    assert_eq!(s.range_in(199.0, 211.0), 0..2);
    assert_eq!(s.range_in(310.0, 320.0), 0..0);
    assert_eq!(s.range_in(300.0, 700.0), 1..3);
    assert_eq!(s.range_in(-100.0, 0.0), 0..0, "위쪽 밖");
    assert_eq!(s.range_in(620.0, 900.0), 0..0, "아래쪽 밖");
    assert_eq!(s.range_in(50.0, 50.0), 0..0, "빈 구간");
    assert_eq!(s.range_in(100.0, 10.0), 0..0, "뒤집힌 구간");
}

#[test]
fn the_window_keeps_the_visible_pages_plus_a_margin_and_never_more_than_the_cap() {
    // 1000장, 장당 높이 400, 간격 0. 창 높이 1000, 스크롤 y = 100_000(250번째 장 위).
    let s = strip(&known(1000, 4.0), 100.0, 0.0);
    let w = window(&s, 100_000.0, 1000.0, 1.0, 16);
    assert_eq!(w.visible, 250..253, "1000 px 창에 400 px 장: 250·251·252");
    assert!(w.keep.start <= w.visible.start && w.keep.end >= w.visible.end);
    // 위아래 여유 한 화면(= 2.5장)씩: 247번 장(아래쪽 일부가 걸침)부터 254번까지.
    assert_eq!(w.keep, 247..255);
    // 작은 상한이 보이는 장을 우선한다.
    let tight = window(&s, 100_000.0, 1000.0, 1.0, 4);
    assert_eq!(tight.keep.len(), 4);
    assert!(tight.visible.start >= tight.keep.start && tight.visible.end <= tight.keep.end);
    let tiny = window(&s, 100_000.0, 1000.0, 1.0, 2);
    assert_eq!(tiny.visible.len(), 2, "보이는 장도 상한으로 자른다");
    assert_eq!(tiny.keep, tiny.visible);
}

#[test]
fn the_window_is_clipped_at_both_ends_of_the_list() {
    let s = strip(&known(1000, 4.0), 100.0, 0.0);
    let top = window(&s, 0.0, 1000.0, 1.0, 16);
    assert_eq!(top.keep.start, 0);
    let end = max_scroll(&s, 1000.0);
    let bottom = window(&s, end, 1000.0, 1.0, 16);
    assert_eq!(bottom.keep.end, 1000);
    assert!(bottom.visible.end == 1000 && bottom.visible.len() >= 2);
    // 한 장·0장.
    assert_eq!(
        window(&strip(&known(1, 2.0), 100.0, 0.0), 0.0, 1000.0, 1.0, 16).keep,
        0..1
    );
    assert_eq!(
        window(&strip(&[], 100.0, 0.0), 0.0, 1000.0, 1.0, 16).keep,
        0..0
    );
}

#[test]
fn a_very_tall_page_fills_the_window_alone() {
    let s = strip(&[Some(65_535.0), Some(1.0)], 1000.0, 0.0);
    assert!(s.height(0) > 6.0e7);
    let w = window(&s, 3.0e7, 1000.0, 1.0, 16);
    assert_eq!(w.visible, 0..1);
    assert_eq!(w.keep, 0..1);
    assert_eq!(s.index_at(3.0e7), Some(0));
    assert_eq!(s.index_at(s.top(1).unwrap_or(0.0) + 1.0), Some(1));
}

#[test]
fn many_tiny_pages_are_cut_to_the_cap_instead_of_listing_thousands() {
    let s = strip(&known(10_000, 0.001), 100.0, 0.0); // 장당 0.1 px → 최소 높이로 올림
    let w = window(&s, 0.0, 1000.0, 1.0, 16);
    assert!(w.visible.len() <= 16 && w.keep.len() <= 16);
}

#[test]
fn the_anchor_keeps_the_screen_still_when_pages_above_get_their_real_height() {
    // 처음에는 모두 추정(비율 2 → 장당 200). 5번 장의 위쪽 30 px 지점이 화면 맨 위.
    let before = strip(&[None; 10], 100.0, 0.0);
    let anchor = ScrollAnchor { index: 5, px: 30.0 };
    let y0 = anchor.y(&before);
    assert!(close(y0, 1030.0));
    let on_screen = |s: &Strip, a: ScrollAnchor| s.top(a.index).unwrap_or(0.0) - a.y(s);
    // 0~4번이 실제로는 400(비율 4)로 밝혀졌다.
    let mut after = vec![None; 10];
    for slot in after.iter_mut().take(5) {
        *slot = Some(4.0);
    }
    let s2 = strip(&after, 100.0, 0.0);
    // 알려진 것의 중앙값이 4라 모르는 5~9번도 400이 된다. 앵커 장의 윗선은 화면에서 그대로 -30.
    assert!(close(on_screen(&s2, anchor), on_screen(&before, anchor)));
    assert!(
        close(anchor.y(&s2), 5.0 * 400.0 + 30.0),
        "스크롤 위치 자체는 보정되어 움직인다"
    );
}

#[test]
fn the_anchor_page_itself_changing_height_leaves_its_top_edge_where_it_was() {
    let before = strip(&[None; 6], 100.0, 0.0);
    let anchor = ScrollAnchor { index: 3, px: 80.0 };
    let mut a = vec![None; 6];
    a[3] = Some(10.0); // 앵커 장이 200 → 1000
    let after = strip(&a, 100.0, 0.0);
    assert!(after.height(3) > before.height(3), "앵커 장이 커졌다");
    assert!(close(after.top(3).unwrap_or(0.0) - anchor.y(&after), -80.0));
}

#[test]
fn a_width_change_rescales_the_offset_inside_the_page_and_keeps_its_relative_position() {
    let a = known(6, 3.0);
    let narrow = strip(&a, 100.0, 0.0);
    let wide = strip(&a, 250.0, 0.0);
    let anchor = ScrollAnchor { index: 2, px: 60.0 };
    let moved = anchor.rescale(100.0, 250.0);
    assert!(close(moved.px, 150.0));
    // 장 안 상대 위치(px/높이)가 같다.
    assert!(close(
        moved.px / wide.height(2),
        anchor.px / narrow.height(2)
    ));
    assert_eq!(moved.index, 2);
    // 이상한 폭은 그대로 둔다.
    assert_eq!(anchor.rescale(0.0, 250.0), anchor);
    assert_eq!(anchor.rescale(100.0, f64::NAN), anchor);
}

#[test]
fn a_gap_change_keeps_the_page_and_the_offset_inside_it() {
    let a = known(8, 2.0);
    let g0 = strip(&a, 100.0, 0.0);
    let g64 = strip(&a, 100.0, 64.0);
    let anchor = ScrollAnchor { index: 4, px: 25.0 };
    assert!(close(anchor.y(&g64) - anchor.y(&g0), 4.0 * 64.0));
    assert_eq!(ScrollAnchor::at(&g64, anchor.y(&g64)), anchor);
}

#[test]
fn at_and_y_round_trip_and_the_anchor_survives_huge_totals_without_float_drift() {
    let s = strip(&known(200_000, 65_535.0), 1000.0, 400.0); // 합계 약 1.3e13 px
    assert!(s.total() > 1.0e13);
    for y in [0.0, 12_345.678, 6.0e7, 7.0e9, 1.0e13, s.total()] {
        let a = ScrollAnchor::at(&s, y);
        assert!((a.y(&s) - y).abs() < 1e-2, "y = {y}: {}", a.y(&s));
    }
    // 앵커가 목록 길이를 넘어도(목록이 줄었다) 마지막 장으로 접힌다.
    let small = strip(&known(3, 2.0), 100.0, 0.0);
    assert!(ScrollAnchor { index: 99, px: 5.0 }.y(&small) >= small.top(2).unwrap_or(0.0));
}

#[test]
fn scrolling_clamps_to_the_ends_and_reports_the_new_anchor() {
    let s = strip(&known(5, 2.0), 100.0, 0.0); // 총 1000, 창 300
    let start = ScrollAnchor::default();
    assert_eq!(scroll_by(start, &s, -50.0, 300.0), start, "위 끝에서 위로");
    let moved = scroll_by(start, &s, 250.0, 300.0);
    assert_eq!(moved, ScrollAnchor { index: 1, px: 50.0 });
    let end = scroll_by(start, &s, 1e9, 300.0);
    assert!(close(end.y(&s), 700.0), "총 1000 - 창 300");
    assert_eq!(
        scroll_by(end, &s, f64::NAN, 300.0),
        end,
        "NaN은 움직이지 않는다"
    );
    assert_eq!(scroll_to(&s, f64::INFINITY, 300.0).y(&s), 700.0);
    assert_eq!(
        scroll_to(&s, f64::NEG_INFINITY, 300.0),
        ScrollAnchor::default()
    );
}

#[test]
fn stepping_by_page_goes_to_page_tops_and_stops_at_the_ends() {
    let s = strip(&known(5, 2.0), 100.0, 10.0); // 장 높이 200, 최상단 0, 210, 420, 630, 840; 총 1040
    let vp = 300.0;
    let mid = ScrollAnchor { index: 1, px: 50.0 };
    assert_eq!(
        step_page(mid, &s, true, vp),
        Some(ScrollAnchor { index: 2, px: 0.0 })
    );
    assert_eq!(
        step_page(mid, &s, false, vp),
        Some(ScrollAnchor { index: 1, px: 0.0 }),
        "뒤로는 먼저 이 장의 맨 위"
    );
    let top = ScrollAnchor { index: 1, px: 0.0 };
    assert_eq!(
        step_page(top, &s, false, vp),
        Some(ScrollAnchor { index: 0, px: 0.0 })
    );
    assert_eq!(
        step_page(ScrollAnchor::default(), &s, false, vp),
        None,
        "맨 위에서 이전 없음"
    );
    // 끝: 마지막 장의 맨 위(840)가 최대 스크롤(1040-300=740)을 넘으므로 740에서 멈춘다.
    let near_end = ScrollAnchor { index: 3, px: 0.0 };
    let last = step_page(near_end, &s, true, vp).map(|a| a.y(&s));
    assert!(last.is_some_and(|y| close(y, 740.0)), "{last:?}");
    let at_end = scroll_to(&s, f64::INFINITY, vp);
    assert_eq!(step_page(at_end, &s, true, vp), None, "끝에서 다음 없음");
    assert_eq!(
        step_page(ScrollAnchor::default(), &strip(&[], 100.0, 0.0), true, vp),
        None
    );
}

#[test]
fn stepping_many_pages_moves_to_that_page_top_and_clamps_to_the_list() {
    let s = strip(&known(30, 2.0), 100.0, 0.0);
    let a = step_pages(ScrollAnchor { index: 3, px: 7.0 }, &s, 10, 300.0);
    assert_eq!(a.map(|a| (a.index, a.px)), Some((13, 0.0)));
    let b = step_pages(ScrollAnchor { index: 25, px: 0.0 }, &s, 10, 300.0).map(|a| a.y(&s));
    assert!(b.is_some_and(|y| close(y, 30.0 * 200.0 - 300.0)));
    assert_eq!(
        step_pages(ScrollAnchor { index: 3, px: 0.0 }, &s, -10, 300.0).map(|a| a.index),
        Some(0)
    );
}

#[test]
fn the_median_ignores_order_and_picks_the_upper_middle_of_an_even_count() {
    assert_eq!(median(&mut [5.0, 1.0, 3.0]), Some(3.0));
    assert_eq!(median(&mut [4.0, 1.0, 3.0, 2.0]), Some(3.0));
    assert_eq!(median(&mut []), None);
}

#[test]
fn a_line_inside_a_gap_or_a_zero_height_window_still_gives_a_sane_window() {
    let s = strip(&known(10, 2.0), 100.0, 300.0); // 장 0..200, 500..700, …
    let in_gap = window(&s, 300.0, 100.0, 1.0, 16);
    assert!(in_gap.visible.is_empty(), "간격 안: 보이는 장이 없다");
    assert!(in_gap.keep.len() <= 16);
    let zero = window(&s, 0.0, 0.0, 1.0, 16);
    assert!(zero.visible.is_empty() && zero.keep.is_empty());
    for bad in [f64::NAN, f64::INFINITY, -5.0] {
        let w = window(&s, 0.0, bad, 1.0, 16);
        assert!(w.keep.len() <= 16, "{bad}");
    }
    let nan_y = window(&s, f64::NAN, 1000.0, 1.0, 16);
    assert!(nan_y.visible.is_empty() && nan_y.keep.len() <= 16);
}
