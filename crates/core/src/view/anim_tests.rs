use super::*;
use crate::animation::testgen::{GifFrame, gif};
use crate::cache::Kind;
use crate::command::{COMMANDS, Key, KeyChord, Keymap, Mods, remote_command};
use crate::decode::{DecodeOptions, decode};
use crate::i18n::Lang;
use crate::pixels::{DecodedImage, Level};
use crate::source::SourceId;
use std::time::{Duration, Instant};

const MIB: u64 = 1024 * 1024;
const PALETTE: [[u8; 3]; 4] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];

fn anim_bytes(frames: usize, loops: Option<u16>) -> Vec<u8> {
    let f: Vec<GifFrame> = (0..frames)
        .map(|i| GifFrame {
            delay_cs: 10, // 100 ms
            ..GifFrame::solid(0, 0, 4, 4, (i % 4) as u8, 1)
        })
        .collect();
    gif(4, 4, PALETTE, loops, &f)
}

fn source() -> SourceId {
    SourceId::File {
        path: "/x/a.gif".into(),
    }
}

fn viewer_with(budget: Arc<MemoryBudget>, bytes: &[u8]) -> (Viewer, Arc<DecodedImage>) {
    let mut v = Viewer::with_budget(budget);
    v.set_viewport(Viewport {
        size: Vec2::new(400.0, 300.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open("/x/a.gif".into()));
    let img = Arc::new(decode(bytes, &DecodeOptions::default()).unwrap());
    v.on_decoded(&source(), Arc::clone(&img));
    (v, img)
}

fn viewer(bytes: &[u8]) -> (Viewer, Arc<DecodedImage>) {
    viewer_with(MemoryBudget::with_cache_limit(512 * MIB), bytes)
}

/// 가짜 시계.
struct Clock(Instant);
impl Clock {
    fn at(&self, ms: u64) -> Instant {
        self.0 + Duration::from_millis(ms)
    }
}

fn clock() -> Clock {
    Clock(Instant::now())
}

fn frame_of(v: &Viewer) -> u32 {
    v.animation_status().unwrap().frame
}

#[test]
fn an_animation_starts_playing_and_advances_with_the_fake_clock() {
    let c = clock();
    let (mut v, _) = viewer(&anim_bytes(4, Some(0)));
    assert!(!v.has_animation(), "tick 전에는 재생 상태가 없다");
    assert!(!v.tick_animation(c.at(0)));
    assert!(v.has_animation());
    assert_eq!(frame_of(&v), 0);
    assert_eq!(v.animation_due(), Some(c.at(100)));
    assert!(!v.tick_animation(c.at(99)));
    assert!(v.tick_animation(c.at(100)));
    assert_eq!(frame_of(&v), 1);
    assert!(v.tick_animation(c.at(300)));
    assert_eq!(frame_of(&v), 3);
    assert!(v.tick_animation(c.at(400)), "루프: 처음으로");
    assert_eq!(frame_of(&v), 0);
}

#[test]
fn toggle_pauses_and_resumes_and_frame_commands_pause_and_wrap() {
    let c = clock();
    let (mut v, _) = viewer(&anim_bytes(4, Some(0)));
    v.tick_animation(c.at(0));
    v.execute(Command::AnimToggle);
    assert!(!v.animation_status().unwrap().playing);
    assert_eq!(v.animation_due(), None);
    v.tick_animation(c.at(10_000));
    assert_eq!(frame_of(&v), 0, "멈춘 동안은 그대로");
    v.execute(Command::AnimToggle);
    assert!(v.animation_status().unwrap().playing);
    v.execute(Command::AnimNext);
    assert_eq!(
        (frame_of(&v), v.animation_status().unwrap().playing),
        (1, false)
    );
    v.execute(Command::AnimPrev);
    v.execute(Command::AnimPrev);
    assert_eq!(frame_of(&v), 3, "처음에서 이전은 마지막으로");
    v.execute(Command::AnimFirst);
    assert_eq!(frame_of(&v), 0);
    v.execute(Command::AnimLast);
    assert_eq!(frame_of(&v), 3);
}

#[test]
fn a_finite_loop_stops_on_the_last_frame_and_says_so() {
    let c = clock();
    let (mut v, _) = viewer(&anim_bytes(2, None)); // NETSCAPE 없음 = 한 번
    v.tick_animation(c.at(0));
    v.tick_animation(c.at(100));
    v.tick_animation(c.at(200));
    let s = v.animation_status().unwrap();
    assert!(s.finished && !s.playing && s.frame == 1, "{s:?}");
    assert!(v.animation_text(Lang::Ko).unwrap().contains("재생 끝"));
}

#[test]
fn the_info_line_shows_frame_count_total_time_and_state_in_both_languages() {
    let c = clock();
    let (mut v, _) = viewer(&anim_bytes(4, Some(0)));
    v.tick_animation(c.at(0));
    v.tick_animation(c.at(200));
    assert_eq!(
        v.animation_text(Lang::Ko).unwrap(),
        "프레임 3 / 4  ·  0.4초  ·  재생 중"
    );
    assert_eq!(
        v.animation_text(Lang::En).unwrap(),
        "Frame 3 / 4  ·  0.4 s  ·  playing"
    );
    v.execute(Command::AnimToggle);
    assert!(v.animation_text(Lang::Ko).unwrap().ends_with("일시정지"));
    // 상태 줄(파일 이름 줄)에도 같이 나온다.
    assert!(v.status_line(Lang::Ko).unwrap().contains("프레임 3 / 4"));
}

#[test]
fn the_current_frame_pixels_follow_the_playback_position() {
    let c = clock();
    let (mut v, _) = viewer(&anim_bytes(4, Some(0)));
    v.tick_animation(c.at(0));
    let (i, f) = v.animation_frame().unwrap();
    assert_eq!((i, f.unwrap().rgba8_at(0, 0)), (0, Some([255, 0, 0, 255])));
    v.execute(Command::AnimNext);
    let mut got = None;
    for _ in 0..2_000 {
        if let Some(f) = v.animation_frame().unwrap().1 {
            got = f.rgba8_at(0, 0);
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(got, Some([0, 255, 0, 255]));
}

#[test]
fn working_frames_are_counted_in_the_budget_and_returned_when_the_view_leaves() {
    let c = clock();
    let budget = MemoryBudget::with_cache_limit(512 * MIB);
    let bytes = anim_bytes(6, Some(0));
    let mut v = Viewer::with_budget(Arc::clone(&budget));
    v.execute(Command::Open("/x/a.gif".into()));
    let img = Arc::new(decode(&bytes, &DecodeOptions::default()).unwrap());
    // 지문이 있는 결과라야 캐시에 들어간다(서비스가 내는 모양 그대로).
    v.on_outcome(crate::service::Outcome {
        source: source(),
        level: Level::Screen,
        stamp: Some(crate::source::FileStamp {
            len: 1,
            mtime: None,
        }),
        result: Ok(Arc::clone(&img)),
        hold: None,
    });
    let cached = budget.used(Kind::Cache);
    assert_eq!(cached, img.byte_size(), "캐시에는 파일 + 포스터");
    v.tick_animation(c.at(0));
    let h = img.animation().unwrap();
    assert_eq!(
        budget.used(Kind::Cache) - cached,
        h.working_bytes(8),
        "링 8개 + 디코더 캔버스"
    );
    for k in 1..=5 {
        v.tick_animation(c.at(100 * k));
        assert!(h.ring_len() <= MAX_RING_FOR_TESTS);
    }
    v.execute(Command::Close);
    v.tick_animation(c.at(1_000));
    assert_eq!(h.ring_len(), 0, "떠나면 링을 비운다");
    // 작업 예약은 스레드가 디코더·링을 놓은 뒤에 돌아온다(바로가 아니라 곧).
    for _ in 0..2_000 {
        if budget.used(Kind::Cache) == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(
        budget.used(Kind::Cache),
        0,
        "캐시도 비었고 작업 예약도 돌려줬다"
    );
}

const MAX_RING_FOR_TESTS: usize = crate::animation::MAX_RING;

#[test]
fn the_ring_is_capped_by_a_quarter_of_the_cache_and_one_frame_is_the_floor() {
    let c = clock();
    // 프레임 64바이트(4×4×4), 캐시 1 KiB → 캐시/4 = 256바이트 = 4프레임.
    let (mut v, img) = viewer_with(
        MemoryBudget::with_cache_limit(1024),
        &anim_bytes(6, Some(0)),
    );
    v.tick_animation(c.at(0));
    assert!(v.has_animation());
    let h = img.animation().unwrap();
    for k in 1..=5 {
        v.tick_animation(c.at(100 * k));
        std::thread::sleep(Duration::from_millis(20));
        assert!(h.ring_len() <= 4, "ring {}", h.ring_len());
    }
}

#[test]
fn when_not_even_one_frame_fits_a_quarter_of_the_cache_the_animation_is_shown_still() {
    let c = clock();
    // 캐시/4 = 8바이트 < 프레임 64바이트: 풀지 않는다. 포스터(0번)만 보이고 재생 명령은 꺼진다.
    let (mut v, _) = viewer_with(MemoryBudget::with_cache_limit(32), &anim_bytes(6, Some(0)));
    v.tick_animation(c.at(0));
    assert!(!v.has_animation());
    let s = v.animation_status().unwrap();
    assert!(!s.playable && !s.playing && s.frame == 0);
    v.tick_animation(c.at(10_000));
    assert_eq!(frame_of(&v), 0);
    let (i, f) = v.animation_frame().unwrap();
    assert!(i == 0 && f.is_some(), "포스터는 늘 있다");
    assert!(v.animation_text(Lang::Ko).unwrap().contains("정지 화면"));
    v.execute(Command::AnimNext);
    assert_eq!(frame_of(&v), 0);
}

#[test]
fn leaving_for_another_image_drops_the_animation_state() {
    let c = clock();
    let (mut v, _) = viewer(&anim_bytes(3, Some(0)));
    v.tick_animation(c.at(0));
    assert!(v.animation_status().is_some());
    v.on_decoded(&source(), Arc::new(still()));
    v.tick_animation(c.at(10));
    assert!(v.animation_status().is_none() && !v.has_animation());
    assert!(v.animation_frame().is_none());
}

fn still() -> DecodedImage {
    decode(&crate::testutil::png(8, 8), &DecodeOptions::default()).unwrap()
}

#[test]
fn animation_commands_are_in_the_table_remote_forbidden_and_only_enabled_for_animations() {
    let c = clock();
    for id in [
        "anim.toggle",
        "anim.next",
        "anim.prev",
        "anim.first",
        "anim.last",
    ] {
        let def = COMMANDS.iter().find(|d| d.id.as_str() == id).expect(id);
        assert!(!def.remote_allowed, "{id}");
        assert!(!def.keys.is_empty(), "{id}");
        assert!(remote_command(id, None).is_err(), "{id}");
    }
    let space = KeyChord {
        key: Key::Space,
        mods: Mods::default(),
    };
    let km = Keymap::default_keymap();
    let mut v = Viewer::new();
    v.execute(Command::Open("/x/a.png".into()));
    v.on_decoded(
        &SourceId::File {
            path: "/x/a.png".into(),
        },
        Arc::new(still()),
    );
    v.tick_animation(c.at(0));
    assert_ne!(
        km.resolve(ViewMode::Single, space, &v)
            .map(|d| d.id.as_str()),
        Some("anim.toggle"),
        "정지 이미지에서는 재생 명령이 꺼짐(스페이스는 페이지 스크롤·다음 사진 몫)"
    );
    let (mut a, _) = viewer(&anim_bytes(3, Some(0)));
    a.tick_animation(c.at(0));
    assert_eq!(
        km.resolve(ViewMode::Single, space, &a)
            .map(|d| d.id.as_str()),
        Some("anim.toggle")
    );
}

#[test]
fn zero_gap_levels_do_not_matter_for_animated_images() {
    let (v, img) = viewer(&anim_bytes(3, Some(0)));
    assert_eq!(img.level, Level::Full);
    let p = v.layout();
    assert_eq!(p.len(), 1);
}
