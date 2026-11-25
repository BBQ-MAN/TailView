//! 두 쪽 보기의 애니메이션(#F4): 두 장 모두 재생하되 프레임 링·메모리는 합산 상한을 지키고, 쌍이 넘어가면 멈춘다.
//! 가짜 시계로 재생을 진행한다(스레드가 풀어 둔 프레임은 잠깐 기다려 본다).

use super::*;
use crate::animation::testgen::{GifFrame, gif};
use crate::cache::Kind;
use crate::collection::Entry;
use crate::decode::{DecodeOptions, decode};
use crate::i18n::Lang;
use crate::service::Outcome;
use std::time::{Duration, Instant};

const PALETTE: [[u8; 3]; 4] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
const STAMP: FileStamp = FileStamp {
    len: 1,
    mtime: None,
};

fn anim_bytes(frames: usize) -> Vec<u8> {
    let f: Vec<GifFrame> = (0..frames)
        .map(|i| GifFrame {
            delay_cs: 10, // 100 ms
            ..GifFrame::solid(0, 0, 4, 4, (i % 4) as u8, 1)
        })
        .collect();
    gif(4, 4, PALETTE, Some(0), &f)
}

fn id(i: usize) -> SourceId {
    SourceId::File {
        path: PathBuf::from(format!("/book/p{i:02}.gif")),
    }
}

struct Clock(Instant);
impl Clock {
    fn at(&self, ms: u64) -> Instant {
        self.0 + Duration::from_millis(ms)
    }
}

fn clock() -> Clock {
    Clock(Instant::now())
}

/// `n`쪽 책(창 800×300, 쪽은 4×4 애니메이션/정지)을 두 쪽 보기로 연다.
fn book(budget: Arc<MemoryBudget>, n: usize) -> Viewer {
    let mut v = Viewer::with_budget(budget);
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 300.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: (0..n)
            .map(|i| Entry::file(PathBuf::from(format!("/book/p{i:02}.gif")), STAMP))
            .collect(),
        append: false,
    });
    v.execute(Command::ToggleSpread);
    v
}

fn feed_anim(v: &mut Viewer, i: usize, frames: usize) -> Arc<DecodedImage> {
    let img = Arc::new(decode(&anim_bytes(frames), &DecodeOptions::default()).unwrap());
    v.on_outcome(Outcome {
        source: id(i),
        level: Level::Screen,
        stamp: Some(STAMP),
        result: Ok(Arc::clone(&img)),
        hold: None,
    });
    img
}

fn feed_still(v: &mut Viewer, i: usize) {
    let img = Arc::new(decode(&crate::testutil::png(4, 4), &DecodeOptions::default()).unwrap());
    v.on_outcome(Outcome {
        source: id(i),
        level: Level::Screen,
        stamp: Some(STAMP),
        result: Ok(img),
        hold: None,
    });
}

fn partner_frame(v: &Viewer) -> u32 {
    v.partner_animation_status().expect("짝도 애니메이션").frame
}

fn lead_frame(v: &Viewer) -> u32 {
    v.animation_status().expect("리드도 애니메이션").frame
}

#[test]
fn both_animated_pages_play_together_on_one_clock() {
    let c = clock();
    let mut v = book(MemoryBudget::with_cache_limit(512 * 1024 * 1024), 4);
    feed_anim(&mut v, 0, 4);
    feed_anim(&mut v, 1, 4);
    assert!(!v.has_animation(), "tick 전에는 재생 상태가 없다");
    assert!(!v.tick_animation(c.at(0)));
    assert!(v.has_animation());
    assert_eq!((lead_frame(&v), partner_frame(&v)), (0, 0));
    assert_eq!(
        v.animation_due(),
        Some(c.at(100)),
        "다음 프레임 시각은 두 장 중 이른 쪽"
    );
    assert!(v.tick_animation(c.at(100)));
    assert_eq!((lead_frame(&v), partner_frame(&v)), (1, 1));
    assert!(v.tick_animation(c.at(300)));
    assert_eq!((lead_frame(&v), partner_frame(&v)), (3, 3));
    // 픽셀은 풀기 스레드가 내므로 잠깐 기다린다.
    let mut got = None;
    for _ in 0..1_000 {
        v.tick_animation(c.at(300));
        let (i, px) = v.partner_animation_frame().expect("짝 프레임");
        assert_eq!(i, 3);
        if px.is_some() {
            got = px;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(got.is_some(), "짝의 3번 프레임 픽셀");
}

#[test]
fn only_the_animated_page_of_a_pair_plays() {
    let c = clock();
    let mut v = book(MemoryBudget::with_cache_limit(512 * 1024 * 1024), 4);
    feed_still(&mut v, 0);
    feed_anim(&mut v, 1, 3);
    v.tick_animation(c.at(0));
    assert!(
        v.has_animation(),
        "짝만 애니메이션이어도 재생 명령이 켜진다"
    );
    assert!(v.animation_status().is_none(), "리드는 정지 이미지");
    assert!(v.tick_animation(c.at(100)));
    assert_eq!(partner_frame(&v), 1);
    assert!(v.animation_frame().is_none());
}

#[test]
fn toggle_and_frame_commands_act_on_both_pages() {
    let c = clock();
    let mut v = book(MemoryBudget::with_cache_limit(512 * 1024 * 1024), 4);
    feed_anim(&mut v, 0, 4);
    feed_anim(&mut v, 1, 4);
    v.tick_animation(c.at(0));
    v.execute(Command::AnimToggle);
    assert!(!v.animation_status().unwrap().playing);
    assert!(!v.partner_animation_status().unwrap().playing);
    assert_eq!(v.animation_due(), None);
    v.tick_animation(c.at(10_000));
    assert_eq!(
        (lead_frame(&v), partner_frame(&v)),
        (0, 0),
        "멈춘 동안은 그대로"
    );
    v.execute(Command::AnimNext);
    assert_eq!((lead_frame(&v), partner_frame(&v)), (1, 1));
    v.execute(Command::AnimLast);
    assert_eq!((lead_frame(&v), partner_frame(&v)), (3, 3));
}

#[test]
fn two_animations_share_a_quarter_of_the_cache_for_rings_and_stay_inside_the_budget() {
    let c = clock();
    // 프레임 64바이트, 캐시 2 KiB → 캐시/4 = 512바이트 = 8프레임. 한 장이면 링 8, 두 장이면 장당 4(합계 8).
    let budget = MemoryBudget::with_cache_limit(2048);
    let mut v = book(Arc::clone(&budget), 4);
    let a = feed_anim(&mut v, 0, 8);
    let b = feed_anim(&mut v, 1, 8);
    let cached = budget.used(Kind::Cache);
    v.tick_animation(c.at(0));
    let (ha, hb) = (a.animation().unwrap(), b.animation().unwrap());
    assert_eq!(
        budget.used(Kind::Cache) - cached,
        ha.working_bytes(4) + hb.working_bytes(4),
        "장당 링 4개 + 디코더 캔버스, 합산이 예산에 잡힌다"
    );
    for k in 1..=9u64 {
        v.tick_animation(c.at(100 * k));
        std::thread::sleep(Duration::from_millis(20));
        assert!(
            ha.ring_len() <= 4 && hb.ring_len() <= 4,
            "{} {}",
            ha.ring_len(),
            hb.ring_len()
        );
        assert!(ha.ring_len() + hb.ring_len() <= 8, "링 합계 ≤ 캐시/4");
        assert!(budget.used(Kind::Cache) <= 2048, "예산을 넘지 않는다");
    }
}

#[test]
fn when_the_budget_cannot_hold_a_second_animation_the_partner_is_shown_still_and_the_budget_holds()
{
    let c = clock();
    // 캐시 600바이트: 링 1개 + 디코더 캔버스 = 256바이트씩. 리드는 잡히지만(짝의 캐시 항목을 내보내서라도) 짝은 못 잡는다.
    let budget = MemoryBudget::with_cache_limit(600);
    let mut v = book(Arc::clone(&budget), 4);
    feed_anim(&mut v, 0, 4);
    feed_anim(&mut v, 1, 4);
    v.tick_animation(c.at(0));
    let (lead, partner) = (
        v.animation_status().unwrap(),
        v.partner_animation_status().unwrap(),
    );
    assert!(lead.playable, "리드는 재생한다");
    assert!(!partner.playable, "예산이 모자란 짝은 정지 화면(포스터)");
    assert!(v.animation_text(Lang::Ko).is_some());
    assert!(
        budget.used(Kind::Cache) <= 600,
        "{}",
        budget.used(Kind::Cache)
    );
    // 정지 화면 짝의 포스터는 늘 있다.
    let (i, px) = v.partner_animation_frame().unwrap();
    assert!(i == 0 && px.is_some());
    v.tick_animation(c.at(100));
    assert_eq!(partner_frame(&v), 0, "정지 화면은 움직이지 않는다");
    assert_eq!(lead_frame(&v), 1, "리드는 계속 재생");
}

#[test]
fn turning_the_page_stops_both_animations_and_returns_their_budget() {
    let c = clock();
    let budget = MemoryBudget::with_cache_limit(512 * 1024 * 1024);
    let mut v = book(Arc::clone(&budget), 6);
    let a = feed_anim(&mut v, 0, 4);
    let b = feed_anim(&mut v, 1, 4);
    v.tick_animation(c.at(0));
    v.tick_animation(c.at(100));
    v.execute(Command::Next);
    v.tick_animation(c.at(200));
    assert!(!v.has_animation(), "화면 밖이 된 애니메이션은 멈춘다");
    assert!(v.partner_animation_status().is_none());
    for h in [a.animation().unwrap(), b.animation().unwrap()] {
        for _ in 0..500 {
            if h.ring_len() == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(h.ring_len(), 0, "링을 비웠다");
    }
    // 작업 예약은 스레드가 디코더를 놓은 뒤 돌아온다: 캐시에는 두 쪽의 파일 + 포스터만 남는다.
    let kept = a.byte_size() + b.byte_size();
    for _ in 0..2_000 {
        if budget.used(Kind::Cache) <= kept {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(budget.used(Kind::Cache), kept);
}

#[test]
fn switching_back_to_single_view_drops_the_partner_animation() {
    let c = clock();
    let mut v = book(MemoryBudget::with_cache_limit(512 * 1024 * 1024), 4);
    feed_anim(&mut v, 0, 4);
    feed_anim(&mut v, 1, 4);
    v.tick_animation(c.at(0));
    assert!(v.partner_animation_status().is_some());
    v.execute(Command::ToggleSpread);
    v.tick_animation(c.at(10));
    assert!(v.partner_animation_status().is_none());
    assert!(v.animation_status().is_some(), "리드는 계속 재생");
}

#[test]
fn a_partner_that_arrives_after_the_lead_starts_playing_when_it_arrives() {
    let c = clock();
    let mut v = book(MemoryBudget::with_cache_limit(512 * 1024 * 1024), 4);
    feed_anim(&mut v, 0, 4);
    v.tick_animation(c.at(0));
    assert!(v.partner_animation_status().is_none(), "짝이 아직 없다");
    feed_anim(&mut v, 1, 4);
    v.tick_animation(c.at(50));
    assert!(v.partner_animation_status().is_some());
}

#[test]
fn an_animation_started_in_single_view_gives_up_its_share_when_the_spread_view_turns_on() {
    let c = clock();
    // 프레임 64바이트, 캐시 2 KiB → 캐시/4 = 8프레임. 한 장이면 링 8, 두 장이면 장당 4.
    let budget = MemoryBudget::with_cache_limit(2048);
    let mut v = book(Arc::clone(&budget), 4);
    v.execute(Command::ToggleSpread); // 한 장 보기로
    let a = feed_anim(&mut v, 0, 8);
    let cached = budget.used(Kind::Cache);
    v.tick_animation(c.at(0));
    let ha = a.animation().unwrap();
    assert_eq!(
        budget.used(Kind::Cache) - cached,
        ha.working_bytes(8),
        "한 장이면 링 8"
    );
    v.execute(Command::ToggleSpread); // 두 쪽 보기로: 몫이 절반이 된다
    let b = feed_anim(&mut v, 1, 8);
    let hb = b.animation().unwrap();
    for k in 1..=12u64 {
        v.tick_animation(c.at(100 * k));
        std::thread::sleep(Duration::from_millis(20));
        assert!(
            ha.ring_len() + hb.ring_len() <= 8,
            "링 합계 ≤ 캐시/4: {} + {}",
            ha.ring_len(),
            hb.ring_len()
        );
        assert!(budget.used(Kind::Cache) <= 2048, "예산을 넘지 않는다");
    }
    // 한 장 보기로 되돌아가면 짝은 떠나고 리드는 작은 링을 그대로 쓴다(낭비일 뿐 상한은 지킨다).
    v.execute(Command::ToggleSpread);
    for k in 13..=20u64 {
        v.tick_animation(c.at(100 * k));
        std::thread::sleep(Duration::from_millis(20));
        assert!(ha.ring_len() <= 8 && budget.used(Kind::Cache) <= 2048);
    }
    assert!(v.partner_animation_status().is_none(), "짝의 재생은 끝났다");
    assert!(
        v.animation_status().is_some_and(|s| s.playable),
        "리드는 계속 재생"
    );
}
