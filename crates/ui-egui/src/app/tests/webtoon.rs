//! M5b 헤드리스 시험: 웹툰이 키 → 코어 명령 → 장 N개 → 슬롯 풀·그리기 콜백·GPU 예약·휠 스크롤·크기 조회·변경 감지까지
//! 이어지는지 본다.

use super::*;
use crate::app::pages::assign_slots;
use tailview_core::{Kind, ViewMode};

const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// `n`장(`p01.png`…, 30×40)의 폴더를 첫 쪽에서 열고 웹툰(`M`)으로 바꾼다. 창은 800×600이라 한 장 높이는 1067.
fn toon(tag: &str, n: u32) -> (Dir, Harness) {
    let dir = Dir::new(&format!("toon-{tag}"));
    for i in 1..=n {
        dir.png(&format!("p{i:02}.png"), 30, 40);
    }
    let mut h = Harness::open(Lang::En, &dir.0.join("p01.png"));
    h.until("목록", |h| h.app.viewer().list().len() == n as usize);
    h.frame_events(tap(egui::Key::M, NONE));
    assert_eq!(h.app.viewer().state().mode, ViewMode::Webtoon);
    (dir, h)
}

fn loaded_pages(h: &Harness) -> usize {
    h.app
        .viewer()
        .webtoon_pages()
        .iter()
        .filter(|p| p.loaded)
        .count()
}

/// 보이는 장이 모두 와서 그려질 때까지 돌린다.
fn settle(h: &mut Harness) {
    h.until("웹툰 장 도착", |h| {
        let pages = h.app.viewer().webtoon_pages();
        !pages.is_empty() && pages.iter().all(|p| p.loaded)
    });
    h.frame();
}

fn wheel(h: &mut Harness, dy: f32) {
    h.frame_events(vec![
        egui::Event::PointerMoved(egui::pos2(300.0, 300.0)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: NONE,
        },
    ]);
    // egui가 휠을 여러 프레임에 걸쳐 부드럽게 풀어 준다.
    for _ in 0..6 {
        h.frame();
    }
}

fn used_slots(h: &Harness) -> usize {
    h.app.slots.iter().filter(|s| s.shown.is_some()).count()
}

// ---- 슬롯 배정(순수) ----

fn ids(n: usize) -> Vec<SourceId> {
    (0..n)
        .map(|i| SourceId::File {
            path: PathBuf::from(format!("/t/{i}.png")),
        })
        .collect()
}

#[test]
fn fixed_roles_put_the_lead_in_slot_zero_and_the_partner_in_slot_one() {
    let s = ids(3);
    let held = vec![None; 4];
    assert_eq!(assign_slots(&held, &s[..1], s.first(), false), [Some(0)]);
    // 두 쪽: 짝이 왼쪽(RTL)이어도 리드는 슬롯 0.
    assert_eq!(
        assign_slots(&held, &[s[1].clone(), s[0].clone()], s.first(), false),
        [Some(1), Some(0)]
    );
    assert_eq!(assign_slots(&held, &[], None, false), []);
    // 슬롯이 하나뿐이면 짝은 자리가 없다.
    assert_eq!(
        assign_slots(&[None], &[s[0].clone(), s[1].clone()], s.first(), false),
        [Some(0), None]
    );
}

#[test]
fn sticky_assignment_keeps_a_page_in_its_slot_and_gives_new_pages_the_lowest_free_slot() {
    let s = ids(6);
    let mut held: Vec<Option<SourceId>> = vec![None; 4];
    // 처음: 순서대로 0, 1, 2.
    let first = assign_slots(&held, &s[0..3], None, true);
    assert_eq!(first, [Some(0), Some(1), Some(2)]);
    held = vec![
        Some(s[0].clone()),
        Some(s[1].clone()),
        Some(s[2].clone()),
        None,
    ];
    // 한 장 스크롤: 0번 장이 나가고 3번 장이 들어온다. 1·2번 장은 제자리, 새 장은 비는 가장 낮은 슬롯(0).
    let next = assign_slots(&held, &s[1..4], None, true);
    assert_eq!(next, [Some(1), Some(2), Some(0)]);
    // 슬롯보다 장이 많으면 남는 장은 None.
    let over = assign_slots(&held[..2], &s[0..4], None, true);
    assert_eq!(over.iter().filter(|o| o.is_some()).count(), 2);
    assert_eq!(over.iter().filter(|o| o.is_none()).count(), 2);
    // 같은 슬롯을 두 장이 받지 않는다.
    let mut seen = std::collections::HashSet::new();
    assert!(next.iter().flatten().all(|i| seen.insert(*i)));
}

// ---- 화면 ----

#[test]
fn the_m_key_draws_one_callback_per_loaded_page_and_shows_the_position() {
    let (_d, mut h) = toon("basic", 6);
    settle(&mut h);
    let loaded = loaded_pages(&h);
    assert!(loaded >= 1);
    assert_eq!(
        h.callbacks, loaded,
        "한 장이 그리기 콜백 하나(정리 콜백은 없다)"
    );
    assert_eq!(used_slots(&h), loaded, "슬롯도 그 수만큼");
    assert!(h.texts.iter().any(|t| t.contains("1 / 6")), "{:?}", h.texts);
    // 장마다 GPU 예약이 따로 잡힌다.
    assert!(h.app.budget().used(Kind::Gpu) > 0);
}

#[test]
fn pages_that_have_not_arrived_are_placeholders_and_no_empty_screen_text_shows() {
    let dir = Dir::new("toon-placeholder");
    for i in 1..=4 {
        dir.png(&format!("p{i}.png"), 30, 40);
    }
    let mut h = Harness::open(Lang::En, &dir.0.join("p1.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    h.frame_events(tap(egui::Key::M, NONE));
    // 웹툰으로 바꾼 첫 프레임: 이미지 몇 장은 아직 안 왔을 수 있다. 안 온 장은 그리기 콜백이 없지만 자리는 있다.
    let pages = h.app.viewer().webtoon_pages();
    assert!(!pages.is_empty());
    assert_eq!(h.callbacks, pages.iter().filter(|p| p.loaded).count());
    let empty_hint = tailview_core::text(Lang::En, MsgKey::EmptyHint);
    assert!(
        !h.texts.iter().any(|t| t == empty_hint),
        "자리 표시가 있으면 처음 화면 안내가 뜨지 않는다"
    );
}

#[test]
fn the_wheel_scrolls_the_strip_and_a_ctrl_wheel_zooms_the_width_instead() {
    let (_d, mut h) = toon("wheel", 8);
    settle(&mut h);
    let y0 = h.app.viewer().webtoon_scroll().unwrap().0;
    assert_eq!(y0, 0.0);
    for _ in 0..30 {
        wheel(&mut h, -120.0);
    }
    let y1 = h.app.viewer().webtoon_scroll().unwrap().0;
    assert!(y1 > 200.0, "휠이 아래로 스크롤한다: {y1}");
    let width_before = h.app.viewer().options().webtoon_width;
    // 위로 되감으면 줄어든다.
    for _ in 0..30 {
        wheel(&mut h, 120.0);
    }
    assert!(h.app.viewer().webtoon_scroll().unwrap().0 < y1);
    h.frame_events(vec![
        egui::Event::PointerMoved(egui::pos2(300.0, 300.0)),
        egui::Event::Zoom(1.5),
    ]);
    assert_ne!(
        h.app.viewer().options().webtoon_width,
        width_before,
        "핀치는 폭 배율"
    );
}

#[test]
fn scrolling_through_many_pages_keeps_slots_and_gpu_bytes_bounded_and_frees_the_ones_left_behind() {
    let (_d, mut h) = toon("bounded", 30);
    settle(&mut h);
    let mut peak_slots = 0;
    let mut peak_gpu = 0;
    for _ in 0..120 {
        wheel(&mut h, -240.0);
        peak_slots = peak_slots.max(used_slots(&h));
        peak_gpu = peak_gpu.max(h.app.budget().used(Kind::Gpu));
    }
    let (y, total) = h.app.viewer().webtoon_scroll().unwrap();
    assert!(y > 8000.0, "여러 장을 지나갔다: {y} / {total}");
    assert!(
        peak_slots <= 4,
        "800×600 창에 걸치는 장은 몇 장뿐: {peak_slots}"
    );
    let one_page = 30_u64 * 40 * 4;
    assert!(
        peak_gpu <= one_page * 4,
        "GPU 예약은 걸친 장만큼: {peak_gpu}"
    );
    settle(&mut h);
    assert_eq!(
        h.app.budget().used(Kind::Gpu),
        one_page * used_slots(&h) as u64,
        "지나간 장의 예약은 돌려줬다"
    );
}

#[test]
fn leaving_webtoon_releases_every_slot_but_the_lead() {
    let (_d, mut h) = toon("leave", 6);
    settle(&mut h);
    h.app.run(Command::Pan {
        delta: tailview_core::Vec2::new(0.0, -700.0),
    });
    settle(&mut h);
    assert!(used_slots(&h) >= 2, "장 경계가 화면에 걸쳤다");
    h.frame_events(tap(egui::Key::M, NONE));
    h.until("한 장 보기", |h| h.app.viewer().layout().len() == 1);
    h.frame();
    h.frame();
    assert_eq!(used_slots(&h), 1);
    assert_eq!(h.callbacks, 1);
}

#[test]
fn the_size_probe_makes_the_strip_length_the_real_one_without_scrolling() {
    let (_d, mut h) = toon("probe", 12);
    settle(&mut h);
    // 장 12개 × 800 폭 × (40/30). 모르는 장은 처음엔 추정(기본 비율 2.0)이라 달랐다가 조회로 맞춰진다.
    let real = 12.0 * 800.0 * 40.0 / 30.0;
    h.until("크기 조회", |h| {
        h.app
            .viewer()
            .webtoon_scroll()
            .is_some_and(|(_, total)| (total - real).abs() < 1.0)
    });
}

#[test]
fn a_page_file_that_changes_while_open_is_decoded_again_without_touching_the_others() {
    let (d, mut h) = toon("changed", 3);
    settle(&mut h);
    let first = h
        .app
        .viewer()
        .webtoon_pages()
        .first()
        .map(|p| p.source.clone())
        .unwrap();
    let height_of = |h: &Harness| h.app.viewer().webtoon_image(&first).map(|i| i.height);
    assert_eq!(height_of(&h), Some(40));
    d.png("p01.png", 30, 80);
    h.until("바뀐 파일 다시 읽기", |h| height_of(h) == Some(80));
}

#[test]
fn single_view_does_not_start_the_webtoon_clock_or_probe() {
    let dir = Dir::new("toon-single");
    for i in 1..=3 {
        dir.png(&format!("p{i}.png"), 30, 40);
    }
    let mut h = Harness::open(Lang::En, &dir.0.join("p1.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    h.frame();
    assert!(h.app.viewer().webtoon_scroll().is_none());
    assert!(h.app.viewer().webtoon_pages().is_empty());
    assert_eq!(h.callbacks, 1);
}

// ---- 업로드 실패: 현재 장이 아닌 장은 프레임마다 다시 올리지 않는다(M5 리뷰 H-1) ----

/// 렌더러처럼: 지금 이 장이 슬롯에서 그려지고 있으면 그 이미지 번호로 업로드 실패를 남긴다. 남긴 횟수를 돌려준다.
fn fail_page_like_the_renderer(h: &mut Harness, target: &SourceId) -> usize {
    let id = h
        .app
        .slots
        .iter()
        .find(|s| s.shown.is_some() && s.source.as_ref() == Some(target))
        .map(|s| s.image_gen);
    match id {
        Some(id) => {
            h.app
                .upload_failure
                .lock()
                .unwrap()
                .push((id, UploadError::TooLarge));
            1
        }
        None => 0,
    }
}

#[test]
fn an_upload_failure_on_a_page_that_is_not_the_current_one_stops_after_one_report_and_leaves_a_placeholder()
 {
    let (_d, mut h) = toon("failup", 6);
    settle(&mut h);
    h.app.run(Command::Pan {
        delta: tailview_core::Vec2::new(0.0, -700.0),
    });
    settle(&mut h);
    let pages = h.app.viewer().webtoon_pages();
    assert!(pages.len() >= 2 && pages.iter().all(|p| p.loaded));
    let target = pages[1].source.clone(); // 맨 위선의 장이 아닌, 둘째로 보이는 장
    assert_ne!(Some(&target), h.app.viewer().source());
    let mut reports = 0;
    let mut repaint_requests = 0;
    for _ in 0..30 {
        // 렌더러는 이 장이 그려지는 프레임마다 실패한다(고치기 전에는 그 장이 계속 그려져 매 프레임 실패했다).
        reports += fail_page_like_the_renderer(&mut h, &target);
        h.frame();
        if h.repaint_after == Duration::ZERO {
            repaint_requests += 1;
        }
    }
    assert_eq!(reports, 1, "한 번 실패하면 그 장은 다시 올리지 않는다");
    // 고치기 전에는 30프레임 전부(30회)였다. 배경 스레드(크기 조회·디코드) waker가 release에서 몇 번 섞이므로 여유를 둔다.
    assert!(
        repaint_requests <= 10,
        "재그리기 폭주가 없다: {repaint_requests}"
    );
    assert!(
        h.app.viewer().error().is_none(),
        "현재 장이 아니라 배너가 없다"
    );
    let page = h
        .app
        .viewer()
        .webtoon_pages()
        .into_iter()
        .find(|p| p.source == target)
        .unwrap();
    assert!(!page.loaded, "자리 표시(회색 칸)로 남는다");
    assert_eq!(
        h.callbacks,
        loaded_pages(&h),
        "그린 콜백은 이미지가 온 장만"
    );
    assert!(
        h.app
            .slots
            .iter()
            .all(|s| s.source.as_ref() != Some(&target)),
        "그 장의 슬롯은 놓였다"
    );
}
