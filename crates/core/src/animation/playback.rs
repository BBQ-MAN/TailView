//! 재생 타이밍 상태기계. 시계를 직접 읽지 않고 시간을 인자(`Instant`)로 받는다: 시험은 가짜 시계로 검증한다.
//! 프레임 이동 명령(다음·이전·처음·끝)은 재생을 멈춘다. 반복이 끝나면 마지막 프레임에서 멈춘다.

use super::{FALLBACK_DELAY_MS, Loops};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Playback {
    delays: Vec<u32>,
    loops: Loops,
    index: u32,
    playing: bool,
    /// 다음 프레임으로 넘어갈 때(재생 중일 때만 뜻이 있다).
    due: Instant,
    /// 끝까지 지나간 횟수.
    passes: u32,
}

impl Playback {
    /// 프레임 지연(ms) 목록으로 만든다. 프레임이 둘 이상이면 `now`부터 바로 재생한다.
    pub fn new(delays: Vec<u32>, loops: Loops, now: Instant) -> Self {
        let mut p = Self {
            delays,
            loops,
            index: 0,
            playing: false,
            due: now,
            passes: 0,
        };
        if p.count() > 1 {
            p.playing = true;
            p.due = now + p.delay_of(0);
        }
        p
    }

    fn delay_of(&self, i: u32) -> Duration {
        let ms = usize::try_from(i)
            .ok()
            .and_then(|i| self.delays.get(i))
            .copied()
            .unwrap_or(FALLBACK_DELAY_MS);
        Duration::from_millis(u64::from(ms))
    }

    /// 프레임 수.
    pub fn count(&self) -> u32 {
        u32::try_from(self.delays.len()).unwrap_or(u32::MAX)
    }
    /// 지금 프레임(0부터).
    pub fn index(&self) -> u32 {
        self.index
    }
    /// 재생 중인가.
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    /// 반복이 모두 끝나 마지막 프레임에서 멈췄는가.
    pub fn is_finished(&self) -> bool {
        !self.playing && self.passes > 0 && self.index + 1 >= self.count() && self.loops_done()
    }
    /// 끝까지 지나간 횟수(슬라이드쇼가 "한 바퀴 끝남"을 안다).
    pub fn passes(&self) -> u32 {
        self.passes
    }
    /// 다음 프레임으로 넘어갈 때(멈췄으면 `None`). UI가 이때 다시 그리게 예약한다.
    pub fn due(&self) -> Option<Instant> {
        self.playing.then_some(self.due)
    }
    /// 모든 프레임 지연의 합(ms).
    pub fn total_ms(&self) -> u64 {
        self.delays.iter().map(|&d| u64::from(d)).sum()
    }

    fn loops_done(&self) -> bool {
        match self.loops {
            Loops::Infinite => false,
            Loops::Times(n) => self.passes >= n,
        }
    }

    /// 시각이 `now`가 되었다: 넘어갈 때가 지났으면 프레임을 옮기고 `true`. 늦었으면 여러 프레임을 건너뛰어 따라잡고,
    /// 한참 늦었으면 박자를 `now`에서 다시 잡는다.
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        // 정지 시간이 아무리 길어도 한 번에 한 바퀴를 넘기지 않는다.
        for _ in 0..self.count().max(1) {
            if !self.playing || now < self.due {
                return changed;
            }
            if self.index + 1 >= self.count() {
                self.passes += 1;
                if self.loops_done() {
                    self.playing = false;
                    return changed;
                }
                self.index = 0;
            } else {
                self.index += 1;
            }
            changed = true;
            self.due += self.delay_of(self.index);
        }
        if self.playing && now >= self.due {
            self.due = now + self.delay_of(self.index);
        }
        changed
    }

    /// 재생 ↔ 일시정지. 반복이 끝난 뒤에 누르면 처음부터 다시 재생한다.
    pub fn toggle(&mut self, now: Instant) {
        if self.playing {
            self.playing = false;
            return;
        }
        if self.count() < 2 {
            return;
        }
        if self.is_finished() {
            self.index = 0;
        }
        self.passes = if self.loops_done() { 0 } else { self.passes };
        self.playing = true;
        self.due = now + self.delay_of(self.index);
    }

    /// 프레임을 `delta`만큼 옮긴다(끝에서 처음으로 돌아간다). 재생은 멈춘다.
    pub fn step(&mut self, delta: i64) {
        self.playing = false;
        let n = i64::from(self.count().max(1));
        let next = (i64::from(self.index) + delta).rem_euclid(n);
        self.index = u32::try_from(next).unwrap_or(0);
    }

    /// 첫 프레임으로(재생은 멈춘다).
    pub fn first(&mut self) {
        self.playing = false;
        self.index = 0;
    }

    /// 마지막 프레임으로(재생은 멈춘다).
    pub fn last(&mut self) {
        self.playing = false;
        self.index = self.count().saturating_sub(1);
    }

    /// 뒤쪽 프레임을 풀 수 없게 되었다(디코드 실패): `n`개만 남긴다. 지금 프레임이 밖이면 마지막 남은 프레임으로.
    pub fn truncate(&mut self, n: u32) {
        let n = n.max(1);
        self.delays
            .truncate(usize::try_from(n).unwrap_or(usize::MAX));
        if self.index >= n {
            self.index = n - 1;
        }
        if self.count() < 2 {
            self.playing = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 가짜 시계: 기준 시각에 ms를 더한 `Instant`.
    struct Clock(Instant);
    impl Clock {
        fn at(&self, ms: u64) -> Instant {
            self.0 + Duration::from_millis(ms)
        }
    }

    fn clock() -> Clock {
        Clock(Instant::now())
    }

    fn pb(delays: &[u32], loops: Loops, c: &Clock) -> Playback {
        Playback::new(delays.to_vec(), loops, c.at(0))
    }

    #[test]
    fn frames_advance_exactly_when_their_delay_has_passed() {
        let c = clock();
        let mut p = pb(&[100, 200, 300], Loops::Infinite, &c);
        assert!(p.is_playing());
        assert_eq!(p.due(), Some(c.at(100)));
        assert!(!p.tick(c.at(99)));
        assert_eq!(p.index(), 0);
        assert!(p.tick(c.at(100)));
        assert_eq!(p.index(), 1);
        assert_eq!(p.due(), Some(c.at(300)));
        assert!(!p.tick(c.at(299)));
        assert!(p.tick(c.at(300)));
        assert_eq!((p.index(), p.due()), (2, Some(c.at(600))));
    }

    #[test]
    fn a_late_tick_catches_up_and_keeps_the_beat() {
        let c = clock();
        let mut p = pb(&[100, 100, 100, 100], Loops::Infinite, &c);
        // 250ms에 늘 깨어났다: 프레임 0→2로 따라잡고 다음은 300ms 박자.
        assert!(p.tick(c.at(250)));
        assert_eq!(p.index(), 2);
        assert_eq!(p.due(), Some(c.at(300)));
        // 한참(1시간) 멈췄다 와도 한 바퀴 안에서 끝나고 박자는 지금에서 다시 잡힌다.
        let t = c.at(3_600_000);
        assert!(p.tick(t));
        assert_eq!(p.due(), Some(t + Duration::from_millis(100)));
    }

    #[test]
    fn delays_of_zero_to_ten_ms_become_100_ms_but_11_stays() {
        assert_eq!(super::super::fix_delay(0), 100);
        assert_eq!(super::super::fix_delay(10), 100);
        assert_eq!(super::super::fix_delay(11), 11);
        assert_eq!(super::super::fix_delay(250), 250);
    }

    #[test]
    fn infinite_loop_wraps_to_the_first_frame_forever() {
        let c = clock();
        let mut p = pb(&[10, 10], Loops::Infinite, &c);
        for k in 1..=7u64 {
            assert!(p.tick(c.at(10 * k)), "k={k}");
            assert_eq!(p.index(), (k % 2) as u32);
        }
        assert!(p.is_playing() && !p.is_finished());
    }

    #[test]
    fn finite_loops_stop_on_the_last_frame_and_replay_restarts() {
        let c = clock();
        let mut p = pb(&[100, 100], Loops::Times(2), &c);
        assert!(p.tick(c.at(100))); // 프레임 1
        assert!(p.tick(c.at(200))); // 한 바퀴 끝 → 프레임 0
        assert!(p.tick(c.at(300))); // 프레임 1
        assert!(!p.tick(c.at(400))); // 두 바퀴 끝: 멈춤(프레임 그대로)
        assert!(!p.is_playing() && p.is_finished());
        assert_eq!((p.index(), p.due()), (1, None));
        assert!(!p.tick(c.at(10_000)));
        // 끝난 뒤 재생 → 처음부터 다시.
        p.toggle(c.at(10_000));
        assert!(p.is_playing() && !p.is_finished());
        assert_eq!(p.index(), 0);
        assert_eq!(p.due(), Some(c.at(10_100)));
    }

    #[test]
    fn a_single_pass_animation_plays_once_then_holds_the_last_frame() {
        let c = clock();
        let mut p = pb(&[50, 50, 50], Loops::Times(1), &c);
        p.tick(c.at(50));
        p.tick(c.at(100));
        assert_eq!(p.index(), 2);
        assert!(!p.tick(c.at(150)));
        assert!(p.is_finished());
        assert_eq!(p.index(), 2);
    }

    #[test]
    fn pause_freezes_the_frame_and_resume_waits_a_full_delay() {
        let c = clock();
        let mut p = pb(&[100, 100, 100], Loops::Infinite, &c);
        p.tick(c.at(100));
        p.toggle(c.at(150)); // 일시정지
        assert!(!p.is_playing() && p.due().is_none());
        assert!(!p.tick(c.at(5_000)));
        assert_eq!(p.index(), 1);
        p.toggle(c.at(5_000)); // 재개: 그 프레임을 한 지연만큼 더 보여 준다
        assert_eq!(p.due(), Some(c.at(5_100)));
        assert!(!p.tick(c.at(5_099)));
        assert!(p.tick(c.at(5_100)));
        assert_eq!(p.index(), 2);
    }

    #[test]
    fn frame_commands_pause_and_wrap_around() {
        let c = clock();
        let mut p = pb(&[100, 100, 100], Loops::Infinite, &c);
        p.step(1);
        assert_eq!((p.index(), p.is_playing()), (1, false));
        p.step(-2);
        assert_eq!(p.index(), 2, "처음에서 이전은 마지막으로");
        p.step(1);
        assert_eq!(p.index(), 0, "마지막에서 다음은 처음으로");
        p.last();
        assert_eq!(p.index(), 2);
        p.first();
        assert_eq!(p.index(), 0);
        p.step(i64::MIN);
        assert!(p.index() < 3);
    }

    #[test]
    fn single_frame_never_plays_and_total_time_sums_the_delays() {
        let c = clock();
        let mut p = pb(&[100], Loops::Infinite, &c);
        assert!(!p.is_playing());
        p.toggle(c.at(0));
        assert!(!p.is_playing());
        assert!(!p.tick(c.at(1_000_000)));
        let q = pb(&[100, 250, 30], Loops::Infinite, &c);
        assert_eq!(q.total_ms(), 380);
    }

    #[test]
    fn truncate_keeps_the_index_inside_and_stops_a_one_frame_remainder() {
        let c = clock();
        let mut p = pb(&[100, 100, 100, 100], Loops::Infinite, &c);
        p.step(3);
        p.truncate(2);
        assert_eq!((p.count(), p.index()), (2, 1));
        p.truncate(1);
        assert!(!p.is_playing());
        p.truncate(0);
        assert_eq!(p.count(), 1);
    }
}
