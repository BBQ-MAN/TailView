//! 슬라이드쇼 타이머 시험. 시계는 시험이 직접 흘린다(잠들지 않는다).

use super::*;
use crate::source::SourceId;
use std::time::{Duration, Instant};

fn src(n: u32) -> SourceId {
    SourceId::File {
        path: format!("/p/{n}.png").into(),
    }
}

/// 가짜 시계: `at(ms)`가 시작점에서 ms 뒤.
struct Clock(Instant);
impl Clock {
    fn new() -> Self {
        Self(Instant::now())
    }
    fn at(&self, ms: u64) -> Instant {
        self.0 + Duration::from_millis(ms)
    }
}

fn probe(source: &SourceId) -> Probe<'_> {
    Probe {
        source: Some(source),
        ready: true,
        failed: false,
        held: false,
        listed: 10,
        anim: Anim::None,
    }
}

fn playing(tenths: u16, c: &Clock) -> (Slideshow, SourceId) {
    let mut s = Slideshow::new(SlideshowSettings {
        interval_tenths: tenths,
        ..SlideshowSettings::default()
    });
    let a = src(1);
    s.start(c.at(0));
    assert_eq!(s.tick(c.at(0), &probe(&a)), Tick::Wait);
    (s, a)
}

// ---- 간격 ----

#[test]
fn the_default_interval_is_three_seconds_and_changes_snap_to_tenths_within_the_range() {
    assert_eq!(SlideshowSettings::default().interval_tenths, 30);
    assert_eq!(tenths_from_secs(3.0), 30);
    assert_eq!(tenths_from_secs(0.14), 1);
    assert_eq!(tenths_from_secs(0.15), 2);
    assert_eq!(tenths_from_secs(2.96), 30);
    assert_eq!(tenths_from_secs(0.0), MIN_TENTHS);
    assert_eq!(tenths_from_secs(-5.0), MIN_TENTHS);
    assert_eq!(tenths_from_secs(1.0e9), MAX_TENTHS);
    assert_eq!(tenths_from_secs(f64::NAN), DEFAULT_TENTHS);
    assert_eq!(tenths_from_secs(f64::INFINITY), MAX_TENTHS);
    let mut s = Slideshow::new(SlideshowSettings::default());
    s.set_interval_tenths(0);
    assert_eq!(s.settings().interval_tenths, 1);
    s.set_interval_tenths(u16::MAX);
    assert_eq!(s.settings().interval_tenths, 6000);
}

#[test]
fn the_cli_range_check_is_strict() {
    for ok in [0.1, 3.0, 600.0, 0.14] {
        assert!(secs_in_range(ok), "{ok}");
    }
    for bad in [0.0, 0.09, -1.0, 600.1, f64::NAN, f64::INFINITY] {
        assert!(!secs_in_range(bad), "{bad}");
    }
}

#[test]
fn plus_and_minus_steps_are_symmetric_and_stay_in_range() {
    let mut s = Slideshow::new(SlideshowSettings {
        interval_tenths: 5,
        ..SlideshowSettings::default()
    });
    let mut up = vec![s.settings().interval_tenths];
    for _ in 0..8 {
        s.nudge_interval(true);
        up.push(s.settings().interval_tenths);
    }
    assert_eq!(up, [5, 6, 7, 8, 9, 10, 15, 20, 25]);
    for want in up.iter().rev().skip(1) {
        s.nudge_interval(false);
        assert_eq!(s.settings().interval_tenths, *want);
    }
    s.set_interval_tenths(1);
    s.nudge_interval(false);
    assert_eq!(s.settings().interval_tenths, MIN_TENTHS);
    s.set_interval_tenths(MAX_TENTHS);
    s.nudge_interval(true);
    assert_eq!(s.settings().interval_tenths, MAX_TENTHS);
    s.set_interval_secs(7);
    assert_eq!(s.settings().interval_tenths, 70);
    s.set_interval_secs(0);
    assert_eq!(
        s.settings().interval_tenths,
        MIN_TENTHS,
        "0초는 최소(0.1초)로 깎는다"
    );
}

// ---- 타이머 ----

#[test]
fn it_advances_exactly_when_the_interval_has_passed_and_the_timer_restarts_after_each_advance() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    assert_eq!(s.tick(c.at(1000), &probe(&a)), Tick::Wait);
    assert_eq!(s.tick(c.at(2999), &probe(&a)), Tick::Wait);
    assert!(
        s.progress() > 0.99 && s.progress() < 1.0,
        "{}",
        s.progress()
    );
    assert_eq!(s.tick(c.at(3000), &probe(&a)), Tick::Advance);
    // 넘김 뒤: 새 장이 준비돼야 다시 잰다.
    let b = src(2);
    assert_eq!(s.tick(c.at(3016), &probe(&b)), Tick::Wait);
    assert_eq!(s.tick(c.at(6015), &probe(&b)), Tick::Wait);
    assert_eq!(s.tick(c.at(6016), &probe(&b)), Tick::Advance);
}

#[test]
fn a_slow_decode_stops_the_clock_and_nothing_is_skipped_or_bunched_up() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    assert_eq!(s.tick(c.at(3000), &probe(&a)), Tick::Advance);
    let b = src(2);
    // 디코드가 10초 걸린다: 그동안 타이머는 멈춘다.
    let loading = Probe {
        ready: false,
        ..probe(&b)
    };
    for ms in (3016..13_000).step_by(500) {
        assert_eq!(s.tick(c.at(ms), &loading), Tick::Wait, "{ms}");
    }
    assert_eq!(s.progress(), 0.0);
    // 끝난 순간부터 간격을 잰다: 몰아서 넘기지 않는다.
    assert_eq!(s.tick(c.at(13_000), &probe(&b)), Tick::Wait);
    assert_eq!(s.tick(c.at(15_999), &probe(&b)), Tick::Wait);
    assert_eq!(s.tick(c.at(16_000), &probe(&b)), Tick::Advance);
    assert_eq!(
        s.tick(c.at(16_001), &probe(&b)),
        Tick::Wait,
        "한 번에 한 장만"
    );
}

#[test]
fn moving_by_hand_restarts_the_timer_and_the_show_goes_on() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    assert_eq!(s.tick(c.at(2900), &probe(&a)), Tick::Wait);
    let b = src(2);
    // 사용자가 직접 다음 장으로: 소스가 바뀐다.
    assert_eq!(s.tick(c.at(2950), &probe(&b)), Tick::Wait);
    assert_eq!(
        s.tick(c.at(3100), &probe(&b)),
        Tick::Wait,
        "곧바로 넘기지 않는다"
    );
    assert_eq!(s.tick(c.at(5949), &probe(&b)), Tick::Wait);
    assert_eq!(s.tick(c.at(5950), &probe(&b)), Tick::Advance);
    assert!(s.is_playing());
}

#[test]
fn pause_keeps_the_remaining_time_and_resume_continues_from_it() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    assert_eq!(s.tick(c.at(1000), &probe(&a)), Tick::Wait);
    s.toggle_pause(c.at(1000));
    assert_eq!(s.run_state(), Run::Paused);
    // 일시정지 중에는 몇 분이 지나도 넘기지 않는다.
    assert_eq!(s.tick(c.at(500_000), &probe(&a)), Tick::Wait);
    s.toggle_pause(c.at(500_000));
    assert_eq!(s.run_state(), Run::Playing);
    assert_eq!(s.tick(c.at(500_000), &probe(&a)), Tick::Wait);
    assert_eq!(s.tick(c.at(501_999), &probe(&a)), Tick::Wait);
    assert_eq!(s.tick(c.at(502_000), &probe(&a)), Tick::Advance, "남은 2초");
}

#[test]
fn changing_the_interval_takes_effect_at_once() {
    let c = Clock::new();
    let (mut s, a) = playing(100, &c); // 10초
    assert_eq!(s.tick(c.at(4000), &probe(&a)), Tick::Wait);
    s.set_interval_tenths(30); // 3초로 줄이면 이미 지났다
    assert_eq!(s.tick(c.at(4016), &probe(&a)), Tick::Advance);
    let b = src(2);
    assert_eq!(s.tick(c.at(4032), &probe(&b)), Tick::Wait);
    s.set_interval_tenths(50);
    assert_eq!(s.tick(c.at(9031), &probe(&b)), Tick::Wait);
    assert_eq!(s.tick(c.at(9032), &probe(&b)), Tick::Advance);
}

#[test]
fn a_huge_time_jump_after_sleep_advances_only_once() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    assert_eq!(s.tick(c.at(1000), &probe(&a)), Tick::Wait);
    // 노트북 덮개를 닫았다 열었다: 하루가 지났다.
    let day = 86_400_000;
    assert_eq!(s.tick(c.at(day), &probe(&a)), Tick::Advance);
    let b = src(2);
    assert_eq!(s.tick(c.at(day + 16), &probe(&b)), Tick::Wait);
    assert_eq!(s.tick(c.at(day + 1000), &probe(&b)), Tick::Wait);
    // 시계가 거꾸로 가도 멈추거나 넘기지 않는다.
    assert_eq!(s.tick(c.at(5), &probe(&b)), Tick::Wait);
}

#[test]
fn suspending_for_a_minimized_window_holds_the_clock_and_resuming_continues() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    assert_eq!(s.tick(c.at(2000), &probe(&a)), Tick::Wait);
    s.set_suspended(true, c.at(2000));
    assert_eq!(s.tick(c.at(90_000), &probe(&a)), Tick::Wait);
    s.set_suspended(false, c.at(90_000));
    assert_eq!(s.tick(c.at(90_000), &probe(&a)), Tick::Wait);
    assert_eq!(s.tick(c.at(90_999), &probe(&a)), Tick::Wait);
    assert_eq!(s.tick(c.at(91_000), &probe(&a)), Tick::Advance);
}

#[test]
fn a_modal_window_holds_the_clock_but_keeps_the_elapsed_time() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    assert_eq!(s.tick(c.at(1000), &probe(&a)), Tick::Wait);
    let held = Probe {
        held: true,
        ..probe(&a)
    };
    assert_eq!(s.tick(c.at(60_000), &held), Tick::Wait);
    assert_eq!(s.tick(c.at(60_016), &probe(&a)), Tick::Wait);
    assert_eq!(s.tick(c.at(62_015), &probe(&a)), Tick::Wait);
    assert_eq!(s.tick(c.at(62_016), &probe(&a)), Tick::Advance);
}

#[test]
fn a_stopped_show_never_advances_and_has_no_progress() {
    let c = Clock::new();
    let mut s = Slideshow::new(SlideshowSettings::default());
    let a = src(1);
    assert_eq!(s.run_state(), Run::Stopped);
    assert_eq!(s.tick(c.at(100_000), &probe(&a)), Tick::Wait);
    assert_eq!(s.progress(), 0.0);
    assert_eq!(s.due_in(), None);
    s.start(c.at(0));
    s.stop();
    assert_eq!(s.tick(c.at(100_000), &probe(&a)), Tick::Wait);
}

#[test]
fn progress_runs_from_zero_to_one_and_due_in_counts_down() {
    let c = Clock::new();
    let (mut s, a) = playing(40, &c);
    assert_eq!(s.due_in(), Some(Duration::from_secs(4)));
    s.tick(c.at(1000), &probe(&a));
    assert!((s.progress() - 0.25).abs() < 1e-4);
    assert_eq!(s.due_in(), Some(Duration::from_secs(3)));
    s.tick(c.at(2000), &probe(&a));
    assert!((s.progress() - 0.5).abs() < 1e-4);
}

#[test]
fn only_the_fields_the_user_changed_are_carried_into_the_stored_settings() {
    let stored = SlideshowSettings {
        interval_tenths: 75,
        looping: false,
        ..SlideshowSettings::default()
    };
    // 명령줄이 간격 1초·무작위로 덮은 값이 `seen`이고, 사용자는 애니메이션 대기만 바꿨다.
    let seen = SlideshowSettings {
        interval_tenths: 10,
        looping: false,
        order: Order::Random,
        ..SlideshowSettings::default()
    };
    let now = SlideshowSettings {
        wait_anim: false,
        ..seen
    };
    let merged = stored.with_changes(&seen, &now);
    assert_eq!(merged.interval_tenths, 75, "덮은 간격은 저장하지 않는다");
    assert_eq!(
        merged.order,
        Order::Sequential,
        "덮은 순서는 저장하지 않는다"
    );
    assert!(!merged.looping && !merged.wait_anim && merged.show_progress);
    // 바뀐 것이 없으면 저장값 그대로, 모두 바뀌면 현재 값.
    assert_eq!(stored.with_changes(&seen, &seen), stored);
    assert_eq!(stored.with_changes(&stored, &now), now);
}

// ---- 다음 깨우기(H1) ----

#[test]
fn right_after_an_advance_a_wake_up_is_already_scheduled_so_a_cached_next_slide_cannot_stall() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    assert_eq!(s.tick(c.at(3000), &probe(&a)), Tick::Advance);
    // 타이머가 막 처음으로 돌아가 아직 세지 않는 순간에도 다음 프레임이 예약돼야 한다(다음 장이 이미 캐시에 있으면 깨울 것이 없다).
    assert_eq!(s.due_in(), Some(POLL));
    // 그 프레임이 오면 다시 센다.
    let b = src(2);
    assert_eq!(s.tick(c.at(3100), &probe(&b)), Tick::Wait);
    assert_eq!(s.due_in(), Some(Duration::from_secs(3)));
}

#[test]
fn a_wake_up_is_scheduled_after_every_transition_that_stops_counting_but_never_while_it_cannot_run()
{
    let c = Clock::new();
    // 일시정지를 푼 직후.
    let (mut s, a) = playing(30, &c);
    s.toggle_pause(c.at(500));
    assert_eq!(s.due_in(), None, "일시정지 중에는 깨울 것이 없다");
    s.toggle_pause(c.at(900));
    assert_eq!(s.due_in(), Some(POLL));
    // 최소화에서 돌아온 직후.
    s.set_suspended(true, c.at(1000));
    assert_eq!(s.due_in(), None);
    s.set_suspended(false, c.at(1100));
    assert_eq!(s.due_in(), Some(POLL));
    // 모달 창이 떠 있는 동안에는 입력이 깨운다(바쁘게 돌지 않는다).
    let held = Probe {
        held: true,
        ..probe(&a)
    };
    assert_eq!(s.tick(c.at(1200), &held), Tick::Wait);
    assert_eq!(s.due_in(), None);
    assert_eq!(s.tick(c.at(1300), &probe(&a)), Tick::Wait);
    assert!(s.due_in().is_some());
    // 멈추면 없다.
    s.stop();
    assert_eq!(s.due_in(), None);
}

#[test]
fn loading_a_failed_slide_and_the_skip_backoff_keep_waking_up() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    let loading = Probe {
        ready: false,
        ..probe(&a)
    };
    assert_eq!(s.tick(c.at(100), &loading), Tick::Wait);
    assert_eq!(s.due_in(), Some(POLL), "디코드를 기다리는 동안에도 깨운다");
    let failed = Probe {
        ready: false,
        failed: true,
        ..probe(&a)
    };
    let mut t = 200;
    for _ in 0..=MAX_CONSECUTIVE_SKIPS {
        s.tick(c.at(t), &failed);
        t += 10;
    }
    assert!(s.due_in().is_some(), "쉬는 동안에도 쉼이 끝나면 깬다");
}

// ---- 애니메이션 ----

#[test]
fn an_animation_waits_for_one_full_pass_but_never_longer_than_the_cap() {
    let c = Clock::new();
    let (mut s, a) = playing(30, &c);
    let running = Probe {
        anim: Anim::Cycling { done: false },
        ..probe(&a)
    };
    // 간격이 지나도 한 바퀴가 안 끝났으면 기다린다.
    assert_eq!(s.tick(c.at(3000), &running), Tick::Wait);
    assert_eq!(s.tick(c.at(20_000), &running), Tick::Wait);
    assert_eq!(s.tick(c.at(59_999), &running), Tick::Wait);
    assert_eq!(s.tick(c.at(60_000), &running), Tick::Advance, "상한 60초");
    // 한 바퀴가 끝나면 곧바로(간격이 지났다면) 넘긴다.
    let (mut s, a) = playing(30, &c);
    let done = Probe {
        anim: Anim::Cycling { done: true },
        ..probe(&a)
    };
    assert_eq!(
        s.tick(
            c.at(3000),
            &Probe {
                anim: Anim::Cycling { done: false },
                ..probe(&a)
            }
        ),
        Tick::Wait
    );
    assert_eq!(s.tick(c.at(3500), &done), Tick::Advance);
    // 한 바퀴가 간격보다 짧아도 간격은 채운다.
    let (mut s, a) = playing(30, &c);
    let done = Probe {
        anim: Anim::Cycling { done: true },
        ..probe(&a)
    };
    assert_eq!(s.tick(c.at(1000), &done), Tick::Wait);
    assert_eq!(s.tick(c.at(3000), &done), Tick::Advance);
}

#[test]
fn with_the_animation_wait_off_the_interval_alone_decides() {
    let c = Clock::new();
    let mut s = Slideshow::new(SlideshowSettings {
        wait_anim: false,
        ..SlideshowSettings::default()
    });
    let a = src(1);
    s.start(c.at(0));
    let running = Probe {
        anim: Anim::Cycling { done: false },
        ..probe(&a)
    };
    assert_eq!(s.tick(c.at(0), &running), Tick::Wait);
    assert_eq!(s.tick(c.at(3000), &running), Tick::Advance);
}

#[test]
fn an_interval_longer_than_the_cap_is_never_cut_short() {
    let c = Clock::new();
    let (mut s, a) = playing(1200, &c); // 120초
    let running = Probe {
        anim: Anim::Cycling { done: false },
        ..probe(&a)
    };
    assert_eq!(s.tick(c.at(119_999), &running), Tick::Wait);
    assert_eq!(s.tick(c.at(120_000), &running), Tick::Advance);
}

// ---- 손상 파일 ----

#[test]
fn a_failed_slide_is_skipped_at_once_and_a_run_of_failures_backs_off() {
    let c = Clock::new();
    let (mut s, _a) = playing(30, &c);
    let mut t = 100;
    for i in 0..MAX_CONSECUTIVE_SKIPS {
        let bad = src(10 + i);
        let p = Probe {
            ready: false,
            failed: true,
            ..probe(&bad)
        };
        assert_eq!(s.tick(c.at(t), &p), Tick::Advance, "{i}번째");
        t += 16;
    }
    // 상한을 넘으면 기다린다(바쁜 되풀이 금지).
    let bad = src(99);
    let p = Probe {
        ready: false,
        failed: true,
        ..probe(&bad)
    };
    assert_eq!(s.tick(c.at(t), &p), Tick::Wait);
    assert_eq!(s.tick(c.at(t + 9000), &p), Tick::Wait);
    // 대기가 끝나면 다시 시도한다.
    assert_eq!(s.tick(c.at(t + 10_001), &p), Tick::Advance);
}

#[test]
fn a_good_slide_clears_the_run_of_failures() {
    let c = Clock::new();
    let (mut s, _a) = playing(30, &c);
    let mut t = 100;
    for round in 0..3 {
        for i in 0..(MAX_CONSECUTIVE_SKIPS - 1) {
            let bad = src(100 * round + i);
            let p = Probe {
                ready: false,
                failed: true,
                ..probe(&bad)
            };
            assert_eq!(s.tick(c.at(t), &p), Tick::Advance);
            t += 16;
        }
        let good = src(5000 + round);
        assert_eq!(s.tick(c.at(t), &probe(&good)), Tick::Wait);
        t += 16;
    }
}

#[test]
fn moving_by_hand_cancels_the_failure_back_off() {
    let c = Clock::new();
    let (mut s, _a) = playing(30, &c);
    let mut t = 100;
    for i in 0..=MAX_CONSECUTIVE_SKIPS {
        let bad = src(10 + i);
        let p = Probe {
            ready: false,
            failed: true,
            ..probe(&bad)
        };
        s.tick(c.at(t), &p);
        t += 16;
    }
    let bad = src(10 + MAX_CONSECUTIVE_SKIPS);
    let p = Probe {
        ready: false,
        failed: true,
        ..probe(&bad)
    };
    assert_eq!(s.tick(c.at(t), &p), Tick::Wait, "대기 중");
    // 사용자가 다른 장으로 옮기면 대기는 풀린다.
    let other = src(500);
    let p = Probe {
        ready: false,
        failed: true,
        ..probe(&other)
    };
    assert_eq!(s.tick(c.at(t + 100), &p), Tick::Advance);
}

// ---- 자동 시작(armed) ----

#[test]
fn an_armed_show_starts_when_the_first_image_is_ready_and_not_before() {
    let c = Clock::new();
    let mut s = Slideshow::new(SlideshowSettings::default());
    s.arm();
    assert!(s.is_armed() && !s.is_playing());
    let a = src(1);
    let loading = Probe {
        ready: false,
        ..probe(&a)
    };
    assert_eq!(s.tick(c.at(0), &loading), Tick::Wait);
    assert!(!s.is_playing());
    assert_eq!(s.tick(c.at(500), &probe(&a)), Tick::Wait);
    assert!(s.is_playing() && !s.is_armed());
    // 시작 시각부터 잰다.
    assert_eq!(s.tick(c.at(3499), &probe(&a)), Tick::Wait);
    assert_eq!(s.tick(c.at(3500), &probe(&a)), Tick::Advance);
}

#[test]
fn an_armed_show_also_starts_on_a_failed_first_file_if_the_list_is_known() {
    let c = Clock::new();
    let mut s = Slideshow::new(SlideshowSettings::default());
    s.arm();
    let bad = src(1);
    // 목록이 아직 비었다(폴더를 못 열었다): 시작하지 않는다.
    let none = Probe {
        ready: false,
        failed: true,
        listed: 0,
        ..probe(&bad)
    };
    assert_eq!(s.tick(c.at(0), &none), Tick::Wait);
    assert!(!s.is_playing());
    let listed = Probe { listed: 5, ..none };
    s.tick(c.at(16), &listed);
    assert!(s.is_playing());
}

// ---- 설정 ----

fn parse(text: &str) -> SlideshowSettings {
    let pairs: Vec<(&str, &str)> = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect();
    SlideshowSettings::parse(&|key: &str| {
        pairs.iter().rev().find(|(k, _)| *k == key).map(|(_, v)| *v)
    })
}

fn write(s: &SlideshowSettings) -> String {
    let mut out = String::new();
    s.write(&mut |k: &str, v: String| out.push_str(&format!("{k} = {v}\n")));
    out
}

#[test]
fn settings_round_trip_and_damage_falls_back_to_defaults_or_the_limits() {
    let s = SlideshowSettings {
        interval_tenths: 25,
        looping: false,
        order: Order::Random,
        wait_anim: false,
        show_progress: false,
    };
    assert_eq!(parse(&write(&s)), s);
    assert_eq!(
        parse(&write(&SlideshowSettings::default())),
        SlideshowSettings::default()
    );
    assert_eq!(parse(""), SlideshowSettings::default());
    // 범위 밖은 상한으로 깎고, 손상은 기본값.
    assert_eq!(
        parse("slideshow_interval = 99999").interval_tenths,
        MAX_TENTHS
    );
    assert_eq!(parse("slideshow_interval = 0").interval_tenths, MIN_TENTHS);
    assert_eq!(parse("slideshow_interval = -4").interval_tenths, MIN_TENTHS);
    assert_eq!(
        parse("slideshow_interval = abc").interval_tenths,
        DEFAULT_TENTHS
    );
    assert_eq!(
        parse("slideshow_interval = NaN").interval_tenths,
        DEFAULT_TENTHS
    );
    assert_eq!(parse("slideshow_interval = 2.46").interval_tenths, 25);
    assert_eq!(parse("slideshow_order = sideways").order, Order::Sequential);
    assert!(parse("slideshow_loop = maybe").looping);
    assert!(
        !parse(
            "slideshow_wait_anim = 0
slideshow_progress = false"
        )
        .wait_anim
    );
}

#[test]
fn the_interval_is_written_in_seconds_with_one_decimal() {
    let t = write(&SlideshowSettings {
        interval_tenths: 35,
        ..SlideshowSettings::default()
    });
    assert!(t.contains("slideshow_interval = 3.5\n"), "{t}");
    let t = write(&SlideshowSettings::default());
    assert!(t.contains("slideshow_interval = 3.0\n"), "{t}");
}

#[test]
fn seconds_are_shown_without_a_needless_decimal() {
    assert_eq!(format_secs(30), "3");
    assert_eq!(format_secs(35), "3.5");
    assert_eq!(format_secs(1), "0.1");
    assert_eq!(format_secs(6000), "600");
}
