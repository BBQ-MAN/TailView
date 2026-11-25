//! 웹툰 모드 × `Viewer`(1/2): 모드·배치·스크롤·폭·간격·위치 고정·파일 단위 이동·위치 표시. 가상화·크기 조회·변경 감지·
//! 애니메이션·명령 표·설정은 `webtoon_load_tests.rs`. 목록은 코드로 만든 항목, 디코드 결과는 서비스가 낸 것처럼 먹인다.

use super::*;
use crate::collection::Entry;
use crate::i18n::Lang;
use crate::pixels::{ColorInfo, Frames, PixelBuffer, PixelFormat};
use crate::service::{Outcome, Priority};

pub(super) const STAMP: FileStamp = FileStamp {
    len: 100,
    mtime: None,
};

pub(super) fn id(i: usize) -> SourceId {
    SourceId::File {
        path: PathBuf::from(format!("/toon/p{i:04}.png")),
    }
}

pub(super) fn index_of(source: &SourceId) -> usize {
    (0..2000).find(|&i| id(i) == *source).expect("웹툰의 쪽")
}

/// 바이트 없는 가짜 `w`×`h` 이미지(배치 시험용).
pub(super) fn pic(w: u32, h: u32) -> Arc<DecodedImage> {
    pic_with(w, h, vec![])
}

pub(super) fn pic_with(w: u32, h: u32, bytes: Vec<u8>) -> Arc<DecodedImage> {
    Arc::new(DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: w,
            height: h,
            bytes,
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

pub(super) fn open_toon(budget: Arc<MemoryBudget>, n: usize, vp: (f32, f32)) -> Viewer {
    let mut v = Viewer::with_budget(budget);
    v.set_viewport(Viewport {
        size: Vec2::new(vp.0, vp.1),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: (0..n)
            .map(|i| Entry::file(PathBuf::from(format!("/toon/p{i:04}.png")), STAMP))
            .collect(),
        append: false,
    });
    v.execute(Command::ToggleWebtoon);
    v
}

/// 창 800×1000, `n`장. 웹툰 모드가 켜져 있다.
pub(super) fn toon(n: usize) -> Viewer {
    open_toon(
        MemoryBudget::with_cache_limit(512 * 1024 * 1024),
        n,
        (800.0, 1000.0),
    )
}

pub(super) fn feed(v: &mut Viewer, i: usize, w: u32, h: u32) {
    feed_image(v, i, pic(w, h));
}

pub(super) fn feed_image(v: &mut Viewer, i: usize, image: Arc<DecodedImage>) {
    v.on_outcome(Outcome {
        source: id(i),
        level: Level::Screen,
        stamp: Some(STAMP),
        result: Ok(image),
        hold: None,
    });
}

pub(super) fn feed_all(v: &mut Viewer, n: usize, w: u32, h: u32) {
    for i in 0..n {
        feed(v, i, w, h);
    }
}

pub(super) fn pan_down(v: &mut Viewer, px: f32) {
    v.execute(Command::Pan {
        delta: Vec2::new(0.0, -px),
    });
}

pub(super) fn current(v: &Viewer) -> usize {
    v.list().current_index().expect("현재 쪽")
}

pub(super) fn rects(v: &Viewer) -> Vec<(usize, Rect)> {
    v.layout()
        .iter()
        .map(|p| (index_of(&p.source), p.rect))
        .collect()
}

pub(super) fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

pub(super) fn demanded(v: &Viewer) -> Vec<(usize, Priority)> {
    v.demand(4096)
        .items
        .iter()
        .map(|it| (index_of(&it.source), it.priority))
        .collect()
}

// ---- 모드 ----

#[test]
fn the_webtoon_toggle_sets_the_mode_and_beats_the_spread_option_without_forgetting_it() {
    let mut v = toon(4);
    assert_eq!(v.state().mode, ViewMode::Webtoon);
    assert!(v.webtoon_active() && !v.spread_active());
    v.execute(Command::ToggleSpread);
    assert_eq!(
        v.state().mode,
        ViewMode::Webtoon,
        "웹툰이 두 쪽 보기보다 앞선다"
    );
    assert!(v.options().spread && v.spread().is_none() && v.partner_source().is_none());
    v.execute(Command::ToggleWebtoon);
    assert_eq!(v.state().mode, ViewMode::Spread, "옵션은 기억해 둔다");
    v.execute(Command::ToggleSpread);
    assert_eq!(v.state().mode, ViewMode::Single);
    assert!(!v.webtoon_active());
}

#[test]
fn single_view_is_untouched_when_webtoon_is_off() {
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open("/toon/p0000.png".into()));
    v.on_decoded(&id(0), pic(400, 400));
    assert_eq!(v.layout().len(), 1);
    assert!(v.webtoon_pages().is_empty() && v.webtoon_scroll().is_none());
}

#[test]
fn switching_modes_keeps_the_same_page_in_view() {
    let mut v = open_toon(
        MemoryBudget::with_cache_limit(512 << 20),
        30,
        (800.0, 1000.0),
    );
    v.execute(Command::ToggleWebtoon); // 한 장 보기로
    v.execute(Command::NextTen);
    assert_eq!(current(&v), 10);
    v.execute(Command::ToggleWebtoon);
    assert_eq!(current(&v), 10, "한 장 보기의 쪽이 웹툰의 첫 쪽이 된다");
    let first = v.webtoon_pages().first().map(|p| (p.index, p.rect.min.y));
    assert_eq!(first, Some((10, 0.0)));
    v.execute(Command::Next);
    v.execute(Command::Next);
    v.execute(Command::ToggleWebtoon);
    assert_eq!(current(&v), 12, "웹툰에서 보던 쪽이 한 장 보기의 쪽이 된다");
    assert_eq!(v.state().mode, ViewMode::Single);
}

// ---- 배치·스크롤 ----

#[test]
fn pages_stack_vertically_at_window_width_with_the_gap() {
    let mut v = toon(6);
    feed_all(&mut v, 6, 800, 400);
    let r = rects(&v);
    assert_eq!(
        r.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        vec![0, 1, 2],
        "1000 px 창에 400 px 장: 0~2번"
    );
    for (k, (_, rect)) in r.iter().enumerate() {
        assert!(close(rect.min.y, 400.0 * k as f32) && close(rect.min.x, 0.0));
        assert!(close(rect.size.x, 800.0) && close(rect.size.y, 400.0));
    }
    // 간격 100: 장은 0, 500, 1000(보이지 않음).
    v.set_options(ViewOptions {
        webtoon: true,
        webtoon_gap: 100,
        ..*v.options()
    });
    let r = rects(&v);
    assert_eq!(r.len(), 2);
    assert!(close(r[1].1.min.y, 500.0));
    // 큰 간격: 400이면 둘째 장은 800에서 시작해 창 안에 200 px만 걸친다.
    v.set_options(ViewOptions {
        webtoon_gap: 400,
        ..*v.options()
    });
    let r = rects(&v);
    assert_eq!(r.len(), 2);
    assert!(close(r[1].1.min.y, 800.0));
}

#[test]
fn the_gap_commands_walk_the_step_table_and_never_leave_the_range() {
    let mut v = toon(3);
    for _ in 0..20 {
        v.execute(Command::WebtoonGapUp);
    }
    assert_eq!(v.options().webtoon_gap, WEBTOON_GAP_MAX);
    v.execute(Command::WebtoonGapDown);
    assert_eq!(v.options().webtoon_gap, 256);
    for _ in 0..20 {
        v.execute(Command::WebtoonGapDown);
    }
    assert_eq!(v.options().webtoon_gap, 0);
    // 설정이 단계 밖의 값을 줘도 다음 단계로 간다.
    v.set_options(ViewOptions {
        webtoon_gap: 20,
        ..*v.options()
    });
    v.execute(Command::WebtoonGapUp);
    assert_eq!(v.options().webtoon_gap, 32);
    v.set_options(ViewOptions {
        webtoon_gap: 60_000,
        webtoon_width: 7,
        ..*v.options()
    });
    assert_eq!(
        v.options().webtoon_gap,
        WEBTOON_GAP_MAX,
        "이상한 값은 상한으로"
    );
    assert_eq!(v.options().webtoon_width, WEBTOON_WIDTH_RANGE.0);
}

#[test]
fn panning_scrolls_the_strip_and_stops_at_both_ends() {
    let mut v = toon(6);
    feed_all(&mut v, 6, 800, 400); // 총 2400, 창 1000 → 최대 1400
    assert_eq!(v.webtoon_scroll(), Some((0.0, 2400.0)));
    pan_down(&mut v, 300.0);
    let r = rects(&v);
    assert_eq!(
        r.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        vec![0, 1, 2, 3]
    );
    assert!(close(r[0].1.min.y, -300.0) && close(r[1].1.min.y, 100.0));
    v.execute(Command::Pan {
        delta: Vec2::new(0.0, 99_999.0),
    });
    assert_eq!(
        v.webtoon_scroll().map(|s| s.0),
        Some(0.0),
        "위 끝에서 더 올라가지 않는다"
    );
    assert!(!v.can_scroll_up() && v.can_scroll_down());
    v.execute(Command::Pan {
        delta: Vec2::new(0.0, -99_999.0),
    });
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(1400.0));
    assert!(v.can_scroll_up() && !v.can_scroll_down());
}

#[test]
fn keys_page_and_the_ends_scroll_by_their_own_amounts() {
    let mut v = toon(6);
    feed_all(&mut v, 6, 800, 400);
    v.execute(Command::PanDown);
    assert_eq!(
        v.webtoon_scroll().map(|s| s.0),
        Some(64.0),
        "방향키 한 번 = 64 px"
    );
    v.set_options(ViewOptions {
        wheel_percent: 200,
        ..*v.options()
    });
    v.execute(Command::PanDown);
    assert_eq!(
        v.webtoon_scroll().map(|s| s.0),
        Some(64.0 + 128.0),
        "스크롤 속도 설정을 따른다"
    );
    v.execute(Command::PanUp);
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(64.0));
    v.execute(Command::PageDown);
    assert_eq!(
        v.webtoon_scroll().map(|s| s.0),
        Some(64.0 + 900.0),
        "한 쪽 = 창 높이의 90%"
    );
    v.execute(Command::PageUp);
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(64.0));
    v.execute(Command::Last);
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(1400.0));
    v.execute(Command::First);
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(0.0));
    v.execute(Command::MoveTo(Anchor::Bottom));
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(1400.0));
    v.execute(Command::MoveTo(Anchor::Top));
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(0.0));
}

#[test]
fn page_up_down_keys_scroll_in_webtoon_and_still_turn_pages_in_single_view() {
    use crate::command::{Key, KeyChord, Keymap, Mods};
    let km = Keymap::default_keymap();
    let page_down = KeyChord {
        key: Key::PageDown,
        mods: Mods::default(),
    };
    let mut v = toon(6);
    feed_all(&mut v, 6, 800, 400);
    let id_of = |v: &Viewer| {
        km.resolve(v.state().mode, page_down, v)
            .map(|d| d.id.as_str())
    };
    assert_eq!(id_of(&v), Some("webtoon.page_down"));
    v.execute(Command::ToggleWebtoon);
    assert_eq!(
        id_of(&v),
        Some("nav.next"),
        "한 장 보기의 PageDown은 다음 사진"
    );
}

#[test]
fn width_scale_changes_the_page_width_and_pans_sideways_only_when_wider_than_the_window() {
    let mut v = toon(4);
    feed_all(&mut v, 4, 800, 400);
    v.set_options(ViewOptions {
        webtoon_width: 50,
        ..*v.options()
    });
    let r = rects(&v);
    assert!(
        close(r[0].1.size.x, 400.0) && close(r[0].1.size.y, 200.0),
        "{r:?}"
    );
    assert!(close(r[0].1.min.x, 200.0), "가운데 정렬");
    assert!(!v.pannable_x());
    v.set_options(ViewOptions {
        webtoon_width: 200,
        ..*v.options()
    });
    let r = rects(&v);
    assert!(close(r[0].1.size.x, 1600.0) && close(r[0].1.size.y, 800.0));
    assert!(close(r[0].1.min.x, -400.0));
    assert!(v.pannable_x());
    v.execute(Command::PanRight);
    assert!(close(rects(&v)[0].1.min.x, -464.0));
    v.execute(Command::Pan {
        delta: Vec2::new(-9999.0, 0.0),
    });
    assert!(close(rects(&v)[0].1.min.x, -800.0), "오른쪽 끝에서 멈춘다");
}

#[test]
fn width_commands_zoom_keys_and_fit_reset_the_width_scale() {
    let mut v = toon(3);
    feed_all(&mut v, 3, 800, 400);
    v.execute(Command::WebtoonWidthUp);
    assert_eq!(v.options().webtoon_width, 125);
    v.execute(Command::ZoomIn);
    assert_eq!(v.options().webtoon_width, 150, "확대 키는 폭 배율을 올린다");
    v.execute(Command::WebtoonWidthDown);
    v.execute(Command::ZoomOut);
    v.execute(Command::ZoomOut);
    assert_eq!(v.options().webtoon_width, 75);
    v.execute(Command::ZoomAt {
        factor: 2.0,
        cursor: Vec2::new(0.0, 0.0),
    });
    assert_eq!(v.options().webtoon_width, 150);
    v.execute(Command::Fit);
    assert_eq!(
        v.options().webtoon_width,
        100,
        "맞춤류 명령은 창 폭에 맞춘다"
    );
    for _ in 0..30 {
        v.execute(Command::WebtoonWidthUp);
    }
    assert_eq!(v.options().webtoon_width, 400);
    assert!(v.zoom_percent() > 100.0 && v.zoom_percent().is_finite());
    v.execute(Command::ResetView);
    assert_eq!(v.options().webtoon_width, 100);
}

#[test]
fn rotation_and_flip_are_ignored_in_webtoon() {
    let mut v = toon(3);
    feed_all(&mut v, 3, 800, 400);
    let before = rects(&v);
    for c in [
        Command::RotateCw,
        Command::FlipH,
        Command::RotateCcw,
        Command::FlipV,
    ] {
        v.execute(c);
    }
    assert_eq!(rects(&v), before);
    assert_eq!(v.state().rotation, Orientation::Normal);
    assert!(v.execute(Command::FitWindow).is_empty());
}

// ---- 위치 고정 ----

#[test]
fn the_screen_stays_still_when_pages_above_turn_from_estimates_into_real_sizes() {
    let mut v = toon(10);
    // 모두 추정(1600 px). 5번 장으로 가서 윗선 위 30 px 지점에 선다.
    for _ in 0..5 {
        v.execute(Command::Next);
    }
    pan_down(&mut v, 30.0);
    assert_eq!(current(&v), 5);
    let top_of = |v: &Viewer, i: usize| {
        v.webtoon_pages()
            .iter()
            .find(|p| p.index == i)
            .map(|p| p.rect.min.y)
    };
    assert_eq!(top_of(&v, 5), Some(-30.0));
    let y_before = v.webtoon_scroll().map(|s| s.0).unwrap_or(0.0);
    // 앞의 장들이 실제로는 400 px로 밝혀졌다(디코드가 위쪽 장부터 도착).
    for i in 0..5 {
        feed(&mut v, i, 800, 400);
        assert_eq!(
            top_of(&v, 5),
            Some(-30.0),
            "{i}번 장이 확정돼도 5번 장은 그 자리: 튀지 않는다"
        );
        assert_eq!(current(&v), 5);
    }
    let y_after = v.webtoon_scroll().map(|s| s.0).unwrap_or(0.0);
    assert!(
        y_after < y_before,
        "내용을 붙들려고 스크롤 위치가 보정됐다: {y_before} → {y_after}"
    );
}

#[test]
fn a_window_width_change_keeps_the_same_page_and_relative_position() {
    let mut v = toon(10);
    feed_all(&mut v, 10, 800, 400);
    v.execute(Command::Next);
    v.execute(Command::Next);
    pan_down(&mut v, 100.0); // 2번 장의 25% 지점
    let rel = |v: &Viewer| {
        v.webtoon_pages()
            .iter()
            .find(|p| p.index == 2)
            .map(|p| -p.rect.min.y / p.rect.size.y)
    };
    assert!(rel(&v).is_some_and(|r| close(r, 0.25)));
    v.set_viewport(Viewport {
        size: Vec2::new(400.0, 1000.0),
        pixels_per_point: 1.0,
    });
    assert_eq!(current(&v), 2);
    assert!(
        rel(&v).is_some_and(|r| close(r, 0.25)),
        "창 폭이 반이 돼도 같은 장·같은 상대 위치"
    );
    v.set_viewport(Viewport {
        size: Vec2::new(1600.0, 700.0),
        pixels_per_point: 1.0,
    });
    assert_eq!(current(&v), 2);
    assert!(rel(&v).is_some_and(|r| close(r, 0.25)));
}

#[test]
fn a_gap_change_keeps_the_current_page_on_top() {
    let mut v = toon(10);
    feed_all(&mut v, 10, 800, 400);
    for _ in 0..4 {
        v.execute(Command::Next);
    }
    v.execute(Command::WebtoonGapUp);
    v.execute(Command::WebtoonGapUp);
    v.execute(Command::WebtoonGapUp);
    assert_eq!(current(&v), 4);
    assert_eq!(
        v.webtoon_pages().first().map(|p| (p.index, p.rect.min.y)),
        Some((4, 0.0))
    );
}

// ---- 파일 단위 이동·위치 표시 ----

#[test]
fn next_and_prev_jump_to_the_top_of_the_neighbouring_page_and_stop_at_the_ends() {
    let mut v = toon(6);
    feed_all(&mut v, 6, 800, 400); // 최대 스크롤 1400 = 3.5장
    assert!(v.has_next() && !v.has_prev());
    v.execute(Command::Next);
    assert_eq!(
        (current(&v), v.webtoon_scroll().map(|s| s.0)),
        (1, Some(400.0))
    );
    pan_down(&mut v, 150.0);
    v.execute(Command::Prev);
    assert_eq!(
        v.webtoon_scroll().map(|s| s.0),
        Some(400.0),
        "쪽 중간에서 뒤로는 먼저 이 장의 맨 위"
    );
    v.execute(Command::Prev);
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(0.0));
    assert!(v.execute(Command::Prev).is_empty() && !v.has_prev());
    v.execute(Command::Last);
    assert!(!v.has_next(), "끝(최대 스크롤)이면 다음은 없다");
    v.execute(Command::Next);
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(1400.0));
    // 열 장 단위.
    let mut w = toon(30);
    w.execute(Command::NextTen);
    assert_eq!(current(&w), 10);
    w.execute(Command::PrevTen);
    assert_eq!(current(&w), 0);
}

#[test]
fn the_status_line_shows_the_page_at_the_top_line_of_the_screen() {
    let mut v = toon(1000);
    for _ in 0..3 {
        v.execute(Command::NextTen);
    }
    for _ in 0..6 {
        v.execute(Command::Next);
    }
    assert_eq!(current(&v), 36);
    let line = v.status_line(Lang::Ko).unwrap_or_default();
    assert!(line.contains("37 / 1000"), "{line}");
    assert!(line.contains("p0036.png"), "이름도 그 장: {line}");
    assert_eq!(v.display_name().as_deref(), Some("p0036.png"));
    // 스크롤로 다음 장 윗선을 넘으면 표시가 따라간다.
    v.execute(Command::Pan {
        delta: Vec2::new(0.0, -2000.0),
    });
    assert_eq!(current(&v), 37, "추정 1600 px 장: 2000 px 내리면 다음 장");
    assert!(
        v.status_line(Lang::En)
            .unwrap_or_default()
            .contains("38 / 1000")
    );
}

#[test]
fn zero_and_one_page_lists_do_not_scroll_or_crash() {
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::ToggleWebtoon);
    for c in [
        Command::Next,
        Command::PageDown,
        Command::Last,
        Command::WebtoonGapUp,
        Command::ZoomIn,
    ] {
        v.execute(c);
    }
    assert!(v.layout().is_empty() && v.demand(2048).items.is_empty());
    let mut one = toon(1);
    feed(&mut one, 0, 800, 400);
    for c in [
        Command::Next,
        Command::PageDown,
        Command::Last,
        Command::Prev,
    ] {
        one.execute(c);
    }
    assert_eq!(
        one.webtoon_scroll(),
        Some((0.0, 400.0)),
        "창보다 짧으면 스크롤 없음"
    );
    assert_eq!(one.layout().len(), 1);
}

// ---- UI가 장마다 이미지를 얻는 길(5b) ----

#[test]
fn a_page_image_is_available_only_after_it_arrived_and_only_in_webtoon_mode() {
    let mut v = toon(5);
    let first = id(0);
    assert!(v.webtoon_image(&first).is_none(), "아직 안 왔다");
    feed(&mut v, 0, 800, 400);
    let held = v.webtoon_image(&first).expect("온 장은 쥐고 있다");
    assert_eq!((held.width, held.height), (800, 400));
    assert!(v.webtoon_image(&id(4)).is_none(), "다른 장은 아직");
    assert!(
        v.webtoon_image(&SourceId::File {
            path: PathBuf::from("/elsewhere.png")
        })
        .is_none(),
        "목록 밖 소스는 없다"
    );
    v.execute(Command::ToggleWebtoon);
    assert!(v.webtoon_image(&first).is_none(), "웹툰이 아니면 없다");
}
