//! 전체 화면 상태(D1). 움직임이 없으면 커서를 숨긴다. 타이머 상태는 여기, 숨김을 실제로 적용하는 것은 UI다.
//! 시각은 호출자가 넘긴다(시험에서 잠들지 않고 시간을 건너뛴다).

use std::time::{Duration, Instant};

/// 마지막 움직임에서 이만큼 지나면 커서를 숨긴다.
pub const CURSOR_HIDE_AFTER: Duration = Duration::from_secs(2);

/// 전체 화면 상태와 커서 숨김 타이머.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fullscreen {
    active: bool,
    /// 마지막으로 포인터가 움직인(또는 전체 화면에 들어온 뒤 처음 본) 시각.
    last_motion: Option<Instant>,
}

impl Fullscreen {
    /// 전체 화면인가.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// 켜고 끈다. 새로 켜면 타이머는 다음 `update`에서 시작한다. 바뀐 뒤의 값을 돌려준다.
    pub fn toggle(&mut self) -> bool {
        self.active = !self.active;
        self.last_motion = None;
        self.active
    }

    /// 매 프레임 부른다. 포인터가 움직였으면 타이머를 다시 시작한다. 지금 커서를 숨겨야 하면 `true`.
    pub fn update(&mut self, now: Instant, pointer_moved: bool) -> bool {
        if !self.active {
            return false;
        }
        let last = match (self.last_motion, pointer_moved) {
            (Some(t), false) => t,
            _ => {
                self.last_motion = Some(now);
                now
            }
        };
        now.saturating_duration_since(last) >= CURSOR_HIDE_AFTER
    }

    /// 커서를 숨기기까지 남은 시간(다시 그릴 때를 정하는 데 쓴다). 숨겼거나 전체 화면이 아니면 `None`.
    pub fn time_until_hide(&self, now: Instant) -> Option<Duration> {
        let last = self.last_motion.filter(|_| self.active)?;
        CURSOR_HIDE_AFTER.checked_sub(now.saturating_duration_since(last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_flips_and_reports_the_new_state() {
        let mut f = Fullscreen::default();
        assert!(!f.is_active());
        assert!(f.toggle() && f.is_active());
        assert!(!f.toggle() && !f.is_active());
    }

    #[test]
    fn the_cursor_hides_after_the_idle_time_and_motion_restarts_the_timer() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut f = Fullscreen::default();
        f.toggle();
        assert!(!f.update(at(0), false), "들어온 순간부터 센다");
        assert!(!f.update(at(1999), false));
        assert!(f.update(at(2000), false), "정확히 한도에서 숨김");
        assert!(f.update(at(60_000), false));
        assert!(!f.update(at(60_001), true), "움직이면 바로 보임");
        assert!(!f.update(at(61_000), false));
        assert!(f.update(at(62_001), false));
    }

    #[test]
    fn the_cursor_is_never_hidden_outside_fullscreen() {
        let t0 = Instant::now();
        let mut f = Fullscreen::default();
        assert!(!f.update(t0, false) && !f.update(t0 + Duration::from_secs(60), false));
        f.toggle();
        f.update(t0, false);
        f.toggle();
        assert!(!f.update(t0 + Duration::from_secs(60), false));
        assert_eq!(f.time_until_hide(t0), None);
    }

    #[test]
    fn re_entering_fullscreen_restarts_the_timer_and_a_clock_going_backwards_is_safe() {
        let t0 = Instant::now();
        let mut f = Fullscreen::default();
        f.toggle();
        f.update(t0 + Duration::from_secs(10), false);
        assert!(!f.update(t0, false), "시계가 거꾸로 가도 패닉·숨김 없음");
        f.toggle();
        f.toggle();
        assert!(
            !f.update(t0 + Duration::from_secs(100), false),
            "다시 들어오면 처음부터"
        );
    }

    #[test]
    fn time_until_hide_counts_down_for_repaint_scheduling() {
        let t0 = Instant::now();
        let mut f = Fullscreen::default();
        f.toggle();
        assert_eq!(f.time_until_hide(t0), None, "타이머가 아직 시작 전");
        f.update(t0, false);
        assert_eq!(
            f.time_until_hide(t0 + Duration::from_millis(500)),
            Some(Duration::from_millis(1500))
        );
        assert_eq!(
            f.time_until_hide(t0 + Duration::from_secs(5)),
            None,
            "이미 숨김"
        );
    }
}
