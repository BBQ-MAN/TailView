//! 슬라이드쇼·키오스크 × `Viewer`(M14): 순서·끝 동작·사용자 이동·느린 디코드·목록 변경·두 쪽·웹툰·애니메이션·키오스크 허용 목록·장시간.
//! 목록은 코드로 만든 항목, 디코드 결과는 서비스가 낸 것처럼 먹이고, 시간은 시험이 직접 흘린다(스레드·잠자기 없음).

use super::*;
use crate::animation::testgen::{GifFrame, gif};
use crate::cache::MemoryBudget;
use crate::collection::Entry;
use crate::decode::{DecodeOptions, decode};
use crate::i18n::Lang;
use crate::notice::Notice;
use crate::pixels::{ColorInfo, Frames, PixelBuffer, PixelFormat};
use crate::service::Outcome;
use crate::slideshow::{Order, Run, SlideshowSettings};
use std::time::{Duration, Instant};

const STAMP: FileStamp = FileStamp {
    len: 100,
    mtime: None,
};

fn id(i: usize) -> SourceId {
    SourceId::File {
        path: PathBuf::from(format!("/show/p{i:04}.png")),
    }
}

fn entry(i: usize) -> Entry {
    Entry::file(PathBuf::from(format!("/show/p{i:04}.png")), STAMP)
}

fn pic(bytes: usize) -> Arc<DecodedImage> {
    Arc::new(DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: 10,
            height: 10,
            bytes: vec![0; bytes],
        }),
        width: 10,
        height: 10,
        source_width: 10,
        source_height: 10,
        color: ColorInfo::default(),
        orientation: Orientation::Normal,
        level: Level::Screen,
    })
}

struct Fx {
    v: Viewer,
    t0: Instant,
}

impl Fx {
    fn at(&self, ms: u64) -> Instant {
        self.t0 + Duration::from_millis(ms)
    }

    /// 이름 순 `n`장(디스크 없음)을 놓고 첫 장을 디코드한 뒤 슬라이드쇼를 시작한다(시각 0).
    fn new(n: usize) -> Self {
        let mut fx = Self::idle(n);
        fx.v.execute(Command::ToggleSlideshow);
        assert!(fx.v.slideshow().is_playing());
        fx
    }

    fn idle(n: usize) -> Self {
        let mut v = Viewer::new();
        v.set_viewport(Viewport {
            size: Vec2::new(800.0, 600.0),
            pixels_per_point: 1.0,
        });
        v.set_random_seed(7);
        v.execute(Command::Drop {
            entries: (0..n).map(entry).collect(),
            append: false,
        });
        let mut fx = Self {
            v,
            t0: Instant::now(),
        };
        fx.decode_current();
        fx
    }

    /// 현재 소스의 디코드가 끝났다(아직이면).
    fn decode_current(&mut self) {
        if let Some(source) = self.v.source().cloned()
            && self.v.is_loading()
        {
            self.v.on_outcome(Outcome {
                source,
                level: Level::Screen,
                stamp: Some(STAMP),
                result: Ok(pic(100)),
                hold: None,
            });
        }
    }

    /// 한 프레임: 시계를 `ms`에 두고 틱한다. 새 장이 로딩 중이면 곧바로 디코드가 끝난 것으로 한다.
    fn frame(&mut self, ms: u64) {
        let now = self.at(ms);
        self.v.tick_animation(now);
        self.v.slideshow_tick(now);
        self.decode_current();
    }

    /// 지금 보는 장의 번호.
    fn cur(&self) -> usize {
        self.v.list().current_index().unwrap_or(usize::MAX)
    }

    /// 슬라이드쇼가 `interval_ms`마다 넘긴다고 보고 한 장씩 따라가며 본 번호들을 모은다(처음 장 포함).
    fn walk(&mut self, steps: usize, interval_ms: u64) -> Vec<usize> {
        let mut seen = vec![self.cur()];
        let mut t = 0;
        self.frame(t);
        for _ in 0..steps {
            t += interval_ms;
            self.frame(t);
            // 넘겼다면 새 장의 타이머가 시작되도록 한 프레임 더(준비된 첫 틱).
            t += 16;
            self.frame(t);
            seen.push(self.cur());
        }
        seen
    }

    fn notice(&self) -> Option<Notice> {
        self.v.notice().copied()
    }
}

// ---- 시작·정지·문구 ----

#[test]
fn toggling_starts_and_stops_and_the_status_text_names_the_state_in_both_languages() {
    let mut fx = Fx::idle(3);
    assert_eq!(fx.v.slideshow_text(Lang::Ko), None);
    assert_eq!(fx.v.slideshow_progress(), None);
    fx.v.execute(Command::ToggleSlideshow);
    assert_eq!(
        fx.v.slideshow_text(Lang::Ko).as_deref(),
        Some("슬라이드쇼 재생 중, 간격 3초")
    );
    assert_eq!(
        fx.v.slideshow_text(Lang::En).as_deref(),
        Some("Slideshow playing, interval 3 s")
    );
    assert!(
        fx.v.status_line(Lang::Ko)
            .unwrap()
            .contains("슬라이드쇼 재생 중"),
        "상태 줄(화면 낭독기 라벨)에도 실린다"
    );
    fx.v.execute(Command::SlideshowPause);
    assert_eq!(fx.v.slideshow().run_state(), Run::Paused);
    assert_eq!(
        fx.v.slideshow_text(Lang::Ko).as_deref(),
        Some("슬라이드쇼 일시정지, 간격 3초")
    );
    fx.v.execute(Command::SlideshowPause);
    assert_eq!(fx.v.slideshow().run_state(), Run::Playing);
    fx.v.execute(Command::ToggleSlideshow);
    assert_eq!(fx.v.slideshow().run_state(), Run::Stopped);
    assert_eq!(fx.v.slideshow_text(Lang::Ko), None);
    // 멈춘 상태의 일시정지 명령은 아무 일도 하지 않는다.
    fx.v.execute(Command::SlideshowPause);
    assert_eq!(fx.v.slideshow().run_state(), Run::Stopped);
}

#[test]
fn the_status_text_mentions_random_order_and_no_repeat() {
    let mut fx = Fx::new(3);
    fx.v.execute(Command::ToggleSlideshowOrder);
    fx.v.execute(Command::ToggleSlideshowLoop);
    assert_eq!(
        fx.v.slideshow_text(Lang::Ko).as_deref(),
        Some("슬라이드쇼 재생 중, 간격 3초, 무작위 순서, 반복 안 함")
    );
    assert_eq!(
        fx.v.slideshow_text(Lang::En).as_deref(),
        Some("Slideshow playing, interval 3 s, random order, no repeat")
    );
}

#[test]
fn interval_and_setting_commands_change_the_settings_and_say_so() {
    let mut fx = Fx::new(3);
    fx.v.execute(Command::SlideshowInterval(5));
    assert_eq!(fx.v.slideshow().settings().interval_tenths, 50);
    assert!(matches!(
        fx.notice(),
        Some(Notice::SlideshowSettings(s)) if s.interval_tenths == 50
    ));
    fx.v.execute(Command::SlideshowIntervalDown);
    assert_eq!(fx.v.slideshow().settings().interval_tenths, 45);
    fx.v.execute(Command::SlideshowIntervalUp);
    fx.v.execute(Command::SlideshowIntervalUp);
    assert_eq!(fx.v.slideshow().settings().interval_tenths, 55);
    let before = *fx.v.slideshow().settings();
    for c in [
        Command::ToggleSlideshowLoop,
        Command::ToggleSlideshowOrder,
        Command::ToggleSlideshowProgress,
        Command::ToggleSlideshowAnimWait,
    ] {
        fx.v.execute(c.clone());
        assert_ne!(*fx.v.slideshow().settings(), before, "{c:?}");
        fx.v.execute(c);
        assert_eq!(*fx.v.slideshow().settings(), before);
    }
    for lang in [Lang::Ko, Lang::En] {
        let msg = fx.notice().unwrap().message(lang);
        assert!(!msg.contains('{') && msg.contains("5.5"), "{msg}");
    }
    // 설정 값은 범위 안으로 깎여 들어간다.
    fx.v.set_slideshow_settings(SlideshowSettings {
        interval_tenths: 0,
        ..SlideshowSettings::default()
    });
    assert_eq!(fx.v.slideshow().settings().interval_tenths, 1);
}

// ---- 순서·끝 동작 ----

#[test]
fn it_walks_the_list_in_order_and_repeats_from_the_start() {
    let mut fx = Fx::new(3);
    assert_eq!(fx.walk(7, 3000), [0, 1, 2, 0, 1, 2, 0, 1]);
}

#[test]
fn without_repeat_it_stops_at_the_end_and_says_so() {
    let mut fx = Fx::new(3);
    fx.v.execute(Command::ToggleSlideshowLoop);
    let seen = fx.walk(5, 3000);
    assert_eq!(seen, [0, 1, 2, 2, 2, 2]);
    assert_eq!(fx.v.slideshow().run_state(), Run::Stopped);
    assert_eq!(fx.notice(), Some(Notice::SlideshowEnded));
    assert_eq!(
        fx.notice().unwrap().message(Lang::Ko),
        "슬라이드쇼가 끝났습니다"
    );
}

#[test]
fn random_order_shows_every_image_once_per_round_and_never_the_same_one_twice_in_a_row() {
    let mut fx = Fx::new(8);
    fx.v.execute(Command::ToggleSlideshowOrder);
    let seen = fx.walk(15, 3000);
    let first_round: std::collections::HashSet<_> = seen.iter().take(8).collect();
    assert_eq!(first_round.len(), 8, "한 바퀴에 모두 한 번씩: {seen:?}");
    // 다음 바퀴는 방금 본 장을 뺀 나머지 7장이 한 번씩이다(가방을 현재 장만 빼고 다시 채운다, D-83).
    let second_round: std::collections::HashSet<_> = seen.iter().skip(8).take(7).collect();
    assert_eq!(second_round.len(), 7, "{seen:?}");
    assert!(seen.windows(2).all(|w| w[0] != w[1]), "{seen:?}");
}

#[test]
fn random_order_without_repeat_ends_after_one_round() {
    let mut fx = Fx::new(5);
    fx.v.execute(Command::ToggleSlideshowOrder);
    fx.v.execute(Command::ToggleSlideshowLoop);
    let seen = fx.walk(8, 3000);
    let distinct: std::collections::HashSet<_> = seen.iter().collect();
    assert_eq!(distinct.len(), 5, "{seen:?}");
    assert_eq!(fx.v.slideshow().run_state(), Run::Stopped);
    assert_eq!(fx.notice(), Some(Notice::SlideshowEnded));
}

// ---- 시간 규칙 ----

#[test]
fn moving_by_hand_restarts_the_timer_and_the_show_continues() {
    let mut fx = Fx::new(5);
    fx.frame(0);
    fx.frame(2900);
    assert_eq!(fx.cur(), 0);
    fx.v.execute(Command::Next);
    fx.decode_current();
    fx.frame(2950);
    fx.frame(3100);
    assert_eq!(fx.cur(), 1, "곧바로 넘기지 않는다");
    fx.frame(5949);
    assert_eq!(fx.cur(), 1);
    fx.frame(5950);
    assert_eq!(fx.cur(), 2);
    assert!(fx.v.slideshow().is_playing());
}

#[test]
fn a_slow_decode_stops_the_clock_so_nothing_is_skipped() {
    let mut fx = Fx::new(5);
    fx.frame(0);
    // 넘기는 틱에서는 새 장의 결과를 먹이지 않는다: 1번 장의 디코드가 오래 걸린다(10초).
    let now = fx.at(3000);
    fx.v.tick_animation(now);
    fx.v.slideshow_tick(now);
    assert_eq!(fx.cur(), 1);
    assert!(fx.v.is_loading());
    for ms in (3500..13_000).step_by(500) {
        let now = fx.at(ms);
        fx.v.tick_animation(now);
        fx.v.slideshow_tick(now);
        assert_eq!(fx.cur(), 1, "{ms}");
    }
    fx.decode_current();
    fx.frame(13_000);
    fx.frame(15_999);
    assert_eq!(fx.cur(), 1);
    fx.frame(16_000);
    assert_eq!(fx.cur(), 2, "끝난 때부터 3초");
    fx.frame(16_001);
    assert_eq!(fx.cur(), 2, "몰아서 넘기지 않는다");
}

#[test]
fn a_huge_time_jump_advances_exactly_one_slide() {
    let mut fx = Fx::new(6);
    fx.frame(0);
    fx.frame(1000);
    fx.frame(86_400_000);
    assert_eq!(fx.cur(), 1);
    fx.frame(86_400_016);
    assert_eq!(fx.cur(), 1);
}

#[test]
fn a_modal_window_pauses_the_clock() {
    let mut fx = Fx::new(5);
    fx.frame(0);
    fx.frame(2000);
    fx.v.execute(Command::HelpToggle);
    assert!(fx.v.help_open());
    fx.frame(60_000);
    assert_eq!(fx.cur(), 0, "도움말이 떠 있는 동안은 넘기지 않는다");
    fx.v.execute(Command::HelpClose);
    fx.frame(60_016);
    fx.frame(61_015);
    assert_eq!(fx.cur(), 0);
    fx.frame(61_016);
    assert_eq!(fx.cur(), 1);
}

#[test]
fn a_minimized_window_suspends_the_show_and_coming_back_resumes() {
    let mut fx = Fx::new(5);
    fx.frame(0);
    fx.frame(2000);
    fx.v.set_slideshow_suspended(true, fx.at(2000));
    fx.frame(500_000);
    assert_eq!(fx.cur(), 0);
    fx.v.set_slideshow_suspended(false, fx.at(500_000));
    fx.frame(500_000);
    fx.frame(500_999);
    assert_eq!(fx.cur(), 0);
    fx.frame(501_000);
    assert_eq!(fx.cur(), 1);
}

#[test]
fn progress_follows_the_clock_and_the_progress_command_hides_nothing_in_the_state() {
    let mut fx = Fx::new(5);
    fx.frame(0);
    fx.frame(1500);
    let p = fx.v.slideshow_progress().unwrap();
    assert!((p - 0.5).abs() < 0.01, "{p}");
    assert!(fx.v.slideshow_due().is_some());
}

#[test]
fn after_a_hand_off_to_a_cached_slide_the_next_wake_up_is_still_scheduled() {
    // 다음 장이 이미 캐시에 있으면 넘기는 순간 동기로 채워져 깨울 디코드 결과가 없다: 깨우기는 타이머가 예약해야 한다.
    let mut fx = Fx::new(3);
    for i in 1..3 {
        fx.v.on_outcome(Outcome {
            source: id(i),
            level: Level::Screen,
            stamp: Some(STAMP),
            result: Ok(pic(100)),
            hold: None,
        });
    }
    fx.frame(0);
    fx.v.slideshow_tick(fx.at(3000));
    assert_eq!(fx.cur(), 1);
    assert!(!fx.v.is_loading(), "캐시 적중: 바로 채워졌다");
    assert!(fx.v.slideshow_due().is_some(), "넘긴 직후 다음 깨우기");
    // 진행 막대를 꺼도 같다(막대는 그리기만 정한다).
    fx.v.execute(Command::ToggleSlideshowProgress);
    fx.v.slideshow_tick(fx.at(3100));
    fx.v.slideshow_tick(fx.at(6100));
    assert_eq!(fx.cur(), 2);
    assert!(fx.v.slideshow_due().is_some());
}

#[test]
fn a_single_image_loop_keeps_waking_up_after_each_pass() {
    let mut fx = Fx::new(1);
    fx.frame(0);
    fx.frame(3000);
    assert_eq!(fx.cur(), 0, "한 장 반복: 그대로");
    assert!(fx.v.slideshow_due().is_some(), "다음 바퀴를 위해 깨어난다");
    fx.frame(3100);
    assert_eq!(fx.v.slideshow_due(), Some(Duration::from_secs(3)));
}

// ---- 목록 변경 ----

#[test]
fn zero_images_cannot_start_and_ticking_an_empty_viewer_is_harmless() {
    let mut v = Viewer::new();
    v.execute(Command::ToggleSlideshow);
    assert_eq!(v.slideshow().run_state(), Run::Stopped);
    assert_eq!(v.notice().copied(), Some(Notice::SlideshowNoImages));
    let t0 = Instant::now();
    assert!(v.slideshow_tick(t0).is_empty());
    v.slideshow_arm();
    assert!(v.slideshow_tick(t0 + Duration::from_secs(5)).is_empty());
    assert!(
        !v.slideshow().is_playing(),
        "이미지가 없으면 시작하지 않는다"
    );
}

#[test]
fn a_single_image_stays_when_repeating_and_ends_without_repeat() {
    let mut fx = Fx::new(1);
    for t in [0, 3000, 6000, 9000] {
        fx.frame(t);
        assert_eq!(fx.cur(), 0);
    }
    assert!(fx.v.slideshow().is_playing());
    fx.v.execute(Command::ToggleSlideshowLoop);
    fx.frame(12_000);
    fx.frame(15_000);
    assert_eq!(fx.v.slideshow().run_state(), Run::Stopped);
    assert_eq!(fx.notice(), Some(Notice::SlideshowEnded));
}

#[test]
fn a_single_image_in_random_order_does_not_loop_forever_or_panic() {
    let mut fx = Fx::new(1);
    fx.v.execute(Command::ToggleSlideshowOrder);
    for t in (0..30_000).step_by(1000) {
        fx.frame(t);
    }
    assert_eq!(fx.cur(), 0);
}

#[test]
fn a_folder_still_being_read_is_waited_for_not_ended() {
    // 파일 하나를 연 직후(목록이 아직 한 장): 반복 없음이어도 읽는 중이면 끝내지 않는다.
    let mut v = Viewer::new();
    v.execute(Command::Open(PathBuf::from("/show/p0000.png")));
    assert!(v.scanning().is_some());
    v.on_outcome(Outcome {
        source: id(0),
        level: Level::Screen,
        stamp: Some(STAMP),
        result: Ok(pic(100)),
        hold: None,
    });
    v.execute(Command::ToggleSlideshow);
    v.execute(Command::ToggleSlideshowLoop);
    let t0 = Instant::now();
    v.slideshow_tick(t0);
    v.slideshow_tick(t0 + Duration::from_secs(3));
    v.slideshow_tick(t0 + Duration::from_secs(6));
    assert!(v.slideshow().is_playing(), "읽는 중에는 끝내지 않는다");
}

#[test]
fn the_current_file_removed_by_a_rescan_moves_on_and_an_emptied_list_stops_safely() {
    let mut fx = Fx::new(4);
    fx.frame(0);
    // 감시가 현재 장(0번)이 사라진 목록을 알린다.
    let entries: Vec<Entry> = (1..4).map(entry).collect();
    fx.v.on_rescan_entries(entries, false);
    fx.decode_current();
    fx.frame(16);
    assert!(fx.v.slideshow().is_playing());
    fx.frame(3016);
    assert!(fx.v.list().current().is_some());
    // 전부 사라졌다.
    fx.v.on_rescan_entries(Vec::new(), false);
    for t in [3100, 6200, 9300] {
        fx.frame(t);
    }
    assert_eq!(fx.v.slideshow().run_state(), Run::Stopped, "비면 멈춘다");
    assert!(fx.v.source().is_none());
}

#[test]
fn files_added_while_playing_join_the_rotation() {
    let mut fx = Fx::new(2);
    let entries: Vec<Entry> = (0..4).map(entry).collect();
    fx.v.on_rescan_entries(entries, false);
    assert_eq!(fx.walk(5, 3000), [0, 1, 2, 3, 0, 1]);
}

// ---- 손상 파일 ----

#[test]
fn a_damaged_file_is_skipped_without_waiting_for_the_interval() {
    let mut fx = Fx::new(4);
    fx.frame(0);
    fx.frame(3000);
    assert_eq!(fx.cur(), 1);
    // 1번 장이 손상: 오류가 도착한다.
    fx.v.on_failed(&id(1), ViewerError::new(ErrorKind::Corrupt, "bad"));
    assert!(fx.v.error().is_some());
    fx.frame(3050);
    assert_eq!(fx.cur(), 2, "간격을 기다리지 않고 건너뛴다");
    assert!(fx.v.error().is_none());
}

#[test]
fn a_folder_of_nothing_but_damaged_files_backs_off_instead_of_spinning() {
    let mut fx = Fx::new(30);
    fx.frame(0);
    let mut advanced = 0;
    let mut t = 16;
    for _ in 0..200 {
        let before = fx.cur();
        if let Some(s) = fx.v.source().cloned() {
            fx.v.on_failed(&s, ViewerError::new(ErrorKind::Corrupt, "bad"));
        }
        let now = fx.at(t);
        fx.v.tick_animation(now);
        fx.v.slideshow_tick(now);
        if fx.cur() != before {
            advanced += 1;
        }
        t += 16;
    }
    // 200틱(3.2초) 동안 연속 건너뜀 상한(10)까지만 넘기고 쉰다.
    assert_eq!(advanced, crate::slideshow::MAX_CONSECUTIVE_SKIPS as usize);
}

/// 0번만 정상이고 나머지는 모두 손상인 폴더에서, 연속 건너뜀 상한을 넘어 쉬기 시작할 때까지 돌린다(마지막 시각을 돌려준다).
fn run_into_the_backoff(fx: &mut Fx) -> u64 {
    fx.frame(0);
    fx.frame(3000); // 0번을 3초 보였다: 1번으로 넘어간다
    let mut t = 3000;
    for _ in 0..(crate::slideshow::MAX_CONSECUTIVE_SKIPS + 1) {
        t += 16;
        if let Some(s) = fx.v.source().cloned().filter(|s| *s != id(0)) {
            fx.v.on_failed(&s, ViewerError::new(ErrorKind::Corrupt, "bad"));
        }
        let now = fx.at(t);
        fx.v.tick_animation(now);
        fx.v.slideshow_tick(now);
    }
    t
}

#[test]
fn the_kiosk_keeps_showing_the_last_good_picture_while_it_rests_from_a_run_of_damaged_files() {
    let mut fx = Fx::new(14);
    fx.v.set_kiosk(true);
    let t = run_into_the_backoff(&mut fx);
    assert_eq!(fx.cur(), 0, "쉬는 동안 마지막 정상 장으로 돌아가 있다");
    assert!(fx.v.error().is_none());
    assert!(fx.v.image().is_some(), "빈 화면이 아니다");
    // 쉬는 10초 동안 그대로이고(손상 장으로 다시 가지 않는다), 끝나면 간격 뒤에 이어서 돈다.
    for dt in [1000, 5000, 9000] {
        fx.v.slideshow_tick(fx.at(t + dt));
        assert_eq!(fx.cur(), 0, "{dt} ms");
        assert!(fx.v.image().is_some());
    }
    fx.v.slideshow_tick(fx.at(t + 10_200));
    fx.v.slideshow_tick(fx.at(t + 10_300));
    assert_eq!(fx.cur(), 0, "쉼이 끝나도 간격(3초)은 정상 장을 보여 준다");
    fx.v.slideshow_tick(fx.at(t + 13_400));
    assert_eq!(fx.cur(), 1, "그다음 장으로 이어진다");
}

#[test]
fn outside_the_kiosk_and_with_no_good_picture_to_return_to_the_rest_is_unchanged() {
    // 일반 슬라이드쇼: 손상 장에서 쉬며 오류 배너가 그 장의 이유를 말한다(옛 동작).
    let mut fx = Fx::new(14);
    run_into_the_backoff(&mut fx);
    assert_ne!(fx.cur(), 0);
    assert!(fx.v.error().is_some());
    // 키오스크라도 정상으로 보여 준 장이 없으면 그대로(빈 화면).
    let mut fx = Fx::idle(14);
    fx.v.set_kiosk(true);
    fx.v.execute(Command::ToggleSlideshow);
    let mut t = 0;
    for _ in 0..=(crate::slideshow::MAX_CONSECUTIVE_SKIPS + 1) {
        t += 16;
        if let Some(s) = fx.v.source().cloned() {
            fx.v.on_failed(&s, ViewerError::new(ErrorKind::Corrupt, "bad"));
        }
        let now = fx.at(t);
        fx.v.tick_animation(now);
        fx.v.slideshow_tick(now);
    }
    assert!(fx.v.image().is_none() && fx.v.error().is_some());
}

// ---- 두 쪽 보기·웹툰 ----

#[test]
fn in_spread_mode_it_advances_by_whole_pairs_and_repeats() {
    let mut fx = Fx::idle(6);
    fx.v.execute(Command::ToggleSpread);
    // 모든 쪽을 미리 도착시킨다(두 쪽 보기는 짝 쪽도 있어야 쌍이 선다).
    for i in 0..6 {
        fx.v.on_outcome(Outcome {
            source: id(i),
            level: Level::Screen,
            stamp: Some(STAMP),
            result: Ok(pic(100)),
            hold: None,
        });
    }
    fx.v.execute(Command::ToggleSlideshow);
    let seen = fx.walk(4, 3000);
    assert_eq!(seen, [0, 2, 4, 0, 2], "쪽 묶음 단위로 넘긴다");
}

#[test]
fn webtoon_mode_cannot_start_a_slideshow_and_turning_it_on_stops_a_running_one() {
    let mut fx = Fx::idle(4);
    fx.v.execute(Command::ToggleWebtoon);
    assert!(fx.v.webtoon_active());
    fx.v.execute(Command::ToggleSlideshow);
    assert_eq!(fx.v.slideshow().run_state(), Run::Stopped);
    assert_eq!(fx.notice(), Some(Notice::SlideshowWebtoon));
    assert!(
        Notice::SlideshowWebtoon.message(Lang::Ko).contains("웹툰"),
        "이유를 말한다"
    );
    // 재생 중에 웹툰을 켜면 멈춘다.
    fx.v.execute(Command::ToggleWebtoon);
    fx.v.execute(Command::ToggleSlideshow);
    assert!(fx.v.slideshow().is_playing());
    fx.v.execute(Command::ToggleWebtoon);
    fx.frame(16);
    assert_eq!(fx.v.slideshow().run_state(), Run::Stopped);
}

// ---- 애니메이션 ----

fn slow_gif() -> Arc<DecodedImage> {
    // 10프레임 × 100 ms = 1초 한 바퀴, 무한 반복.
    let frames: Vec<GifFrame> = (0..10)
        .map(|i| GifFrame {
            delay_cs: 10,
            ..GifFrame::solid(0, 0, 4, 4, (i % 4) as u8, 1)
        })
        .collect();
    let bytes = gif(
        4,
        4,
        [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]],
        None,
        &frames,
    );
    Arc::new(decode(&bytes, &DecodeOptions::default()).unwrap())
}

fn animated_fx(wait: bool) -> Fx {
    let mut fx = Fx::idle(3);
    fx.v.set_slideshow_settings(SlideshowSettings {
        interval_tenths: 2, // 0.2초
        wait_anim: wait,
        ..SlideshowSettings::default()
    });
    fx.v.on_outcome(Outcome {
        source: id(0),
        level: Level::Screen,
        stamp: Some(STAMP),
        result: Ok(slow_gif()),
        hold: None,
    });
    fx.v.execute(Command::ToggleSlideshow);
    fx
}

#[test]
fn an_animation_plays_one_full_loop_before_the_show_moves_on() {
    let mut fx = animated_fx(true);
    for ms in (0..=900).step_by(50) {
        fx.frame(ms);
        assert_eq!(fx.cur(), 0, "{ms} ms: 한 바퀴(1초)가 끝나기 전");
    }
    let mut moved_at = None;
    for ms in (950..=1400).step_by(50) {
        fx.frame(ms);
        if fx.cur() == 1 {
            moved_at = Some(ms);
            break;
        }
    }
    let at = moved_at.expect("한 바퀴가 끝나면 넘어간다");
    assert!((1000..=1200).contains(&at), "{at}");
}

#[test]
fn with_the_animation_wait_off_the_interval_alone_decides() {
    let mut fx = animated_fx(false);
    fx.frame(0);
    fx.frame(250);
    assert_eq!(fx.cur(), 1);
}

// ---- 키오스크 ----

#[test]
fn the_kiosk_allow_list_blocks_every_other_command_at_the_core_execute_point() {
    let mut fx = Fx::idle(3);
    fx.v.set_kiosk(true);
    assert!(fx.v.kiosk_active());
    // 허용: 앞뒤 이동·일시정지(슬라이드쇼가 안 돌고 있어도 명령 자체는 통과한다).
    fx.v.execute(Command::Next);
    assert_eq!(fx.cur(), 1);
    fx.v.execute(Command::Prev);
    assert_eq!(fx.cur(), 0);
    // 막힘: 어떤 효과도 상태 변화도 없다.
    for c in [
        Command::OpenDialog,
        Command::Close,
        Command::Quit,
        Command::Delete,
        Command::DeletePermanent,
        Command::Rename,
        Command::CopyImage,
        Command::SaveVisible,
        Command::ConvertOpen,
        Command::ToggleFullscreen,
        Command::HelpToggle,
        Command::ToggleSlideshow,
        Command::SlideshowInterval(9),
        Command::ZoomIn,
        Command::OpenEditor(0),
        Command::LibrarySend(0),
        Command::Open(PathBuf::from("/other.png")),
        Command::Drop {
            entries: vec![Entry::file(PathBuf::from("/other.png"), STAMP)],
            append: false,
        },
    ] {
        let before = (fx.v.source().cloned(), fx.v.list().len(), fx.v.help_open());
        assert!(fx.v.execute(c.clone()).is_empty(), "{c:?}");
        assert_eq!(
            before,
            (fx.v.source().cloned(), fx.v.list().len(), fx.v.help_open()),
            "{c:?}"
        );
        assert!(
            fx.v.pending_delete().is_none() && !fx.v.convert_open(),
            "{c:?}"
        );
    }
    assert!(!fx.v.slideshow().is_active());
}

#[test]
fn the_app_itself_can_still_open_things_in_the_kiosk_through_the_trusted_path() {
    let mut fx = Fx::idle(3);
    fx.v.set_kiosk(true);
    let effects =
        fx.v.execute_trusted(Command::Open(PathBuf::from("/show/p0002.png")));
    assert!(!effects.is_empty());
    assert_eq!(fx.v.source(), Some(&id(2)));
    // 전체 화면도 앱이 스스로 켠다.
    assert!(!fx.v.execute_trusted(Command::ToggleFullscreen).is_empty());
    assert!(fx.v.fullscreen().is_active());
    assert!(fx.v.execute(Command::ExitFullscreen).is_empty());
    assert!(
        fx.v.fullscreen().is_active(),
        "사용자는 전체 화면을 끌 수 없다"
    );
}

#[test]
fn the_trusted_path_is_narrow_and_cannot_run_an_arbitrary_command() {
    // `execute_trusted`는 키오스크 허용 목록을 건너뛰므로 앱이 스스로 하는 세 가지(열기·놓기·전체 화면)밖에 받지 않는다.
    let mut fx = Fx::idle(3);
    fx.v.set_kiosk(true);
    let before = (fx.v.source().cloned(), fx.v.list().len());
    for c in [
        Command::Quit,
        Command::Close,
        Command::Delete,
        Command::DeletePermanent,
        Command::Rename,
        Command::NewWindow,
        Command::ZoomIn,
        Command::ConvertOpen,
        Command::ToggleSlideshow,
        Command::Next,
    ] {
        assert!(fx.v.execute_trusted(c.clone()).is_empty(), "{c:?}");
    }
    assert_eq!(before, (fx.v.source().cloned(), fx.v.list().len()));
    assert!(fx.v.pending_delete().is_none() && !fx.v.convert_open());
    assert!(!fx.v.slideshow().is_active());
    assert!(
        !fx.v
            .execute_trusted(Command::Drop {
                entries: vec![entry(7)],
                append: false
            })
            .is_empty()
    );
}

#[test]
fn the_kiosk_quit_command_quits_only_in_the_kiosk() {
    let mut fx = Fx::idle(2);
    assert!(
        fx.v.execute(Command::KioskQuit).is_empty(),
        "키오스크가 아니면 무시"
    );
    fx.v.set_kiosk(true);
    assert_eq!(fx.v.execute(Command::KioskQuit), vec![Effect::Quit]);
    assert!(
        fx.v.execute(Command::Quit).is_empty(),
        "일반 끝내기는 막혀 있다"
    );
}

#[test]
fn an_armed_show_in_the_kiosk_starts_by_itself_and_waits_for_images_when_the_list_empties() {
    let mut fx = Fx::idle(2);
    fx.v.set_kiosk(true);
    fx.v.slideshow_arm();
    fx.frame(0);
    assert!(fx.v.slideshow().is_playing(), "첫 이미지가 준비되면 시작");
    // 폴더가 비었다: 키오스크는 멈추지 않고 기다린다(시작 대기로 돌아간다).
    fx.v.on_rescan_entries(Vec::new(), false);
    for t in [100, 3200, 6400] {
        fx.frame(t);
    }
    assert!(fx.v.source().is_none());
    // 새 이미지가 생기면(재시도가 다시 열었다) 알아서 다시 돈다.
    fx.v.execute_trusted(Command::Open(PathBuf::from("/show/p0000.png")));
    fx.decode_current();
    fx.frame(9600);
    fx.frame(9616);
    assert!(fx.v.slideshow().is_active());
}

// ---- 장시간 ----

#[test]
fn thousands_of_slides_keep_the_cache_within_its_budget_and_the_history_bounded() {
    const N: usize = 3000;
    let limit = 1024 * 1024;
    let budget = MemoryBudget::with_cache_limit(limit);
    let mut v = Viewer::with_budget(Arc::clone(&budget));
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 600.0),
        pixels_per_point: 1.0,
    });
    v.set_random_seed(3);
    v.execute(Command::Drop {
        entries: (0..N).map(entry).collect(),
        append: false,
    });
    v.set_slideshow_settings(SlideshowSettings {
        interval_tenths: 1,
        order: Order::Random,
        ..SlideshowSettings::default()
    });
    let t0 = Instant::now();
    let feed = |v: &mut Viewer| {
        // 현재 장과 앞뒤 이웃이 도착한다(미리 디코드). 장당 150 KiB라 캐시 상한(1 MiB)에는 7장쯤 든다.
        let cur = v.list().current_index().unwrap_or(0);
        for i in [cur, cur + 1, cur + 2, cur.saturating_sub(1)] {
            if i < N {
                v.on_outcome(Outcome {
                    source: id(i),
                    level: Level::Screen,
                    stamp: Some(STAMP),
                    result: Ok(pic(150 * 1024)),
                    hold: None,
                });
            }
        }
    };
    feed(&mut v);
    v.execute(Command::ToggleSlideshow);
    let mut now = t0;
    let mut shown = std::collections::HashSet::new();
    for _ in 0..N {
        now += Duration::from_millis(100);
        v.tick_animation(now);
        v.slideshow_tick(now);
        feed(&mut v);
        shown.insert(v.list().current_index());
        assert!(
            budget.used(crate::cache::Kind::Cache) <= limit,
            "캐시가 상한을 넘었다: {}",
            budget.used(crate::cache::Kind::Cache)
        );
        assert!(v.cache_len() <= 8, "{}", v.cache_len());
        assert!(v.random_history_len() <= RANDOM_HISTORY_MAX);
    }
    assert!(
        shown.len() > 1000,
        "수천 장(무작위로 3000번 넘김)을 돌았다: {}",
        shown.len()
    );
}
