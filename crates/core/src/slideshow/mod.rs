//! 슬라이드쇼(M14 #M1) 타이머 상태 기계. egui를 모르고 **시계를 읽지 않는다**: 호출자가 매 프레임 `now`와 지금 화면의
//! 사실(`Probe`)을 넘기고, 시험은 시간을 직접 흘린다.
//!
//! 규칙: 간격은 "준비된 장을 보여 준 시간"만 잰다(디코드 중·모달 창·최소화 중·일시정지 중에는 멈춘다). 그래서 느린 장 때문에
//! 장이 건너뛰어지거나 몰아서 넘어가지 않고, 절전 복귀 같은 큰 시간 점프도 한 번만 넘긴다. 소스가 바뀌면(사용자가 직접
//! 옮겼든 우리가 넘겼든) 타이머는 처음부터다.

use crate::source::SourceId;
use std::time::{Duration, Instant};

pub mod kiosk;
mod settings;

pub use settings::{Order, SlideshowSettings};

/// 간격 범위(0.1초 단위): 0.1초 ~ 600초, 기본 3초.
pub const MIN_TENTHS: u16 = 1;
pub const MAX_TENTHS: u16 = 6000;
pub const DEFAULT_TENTHS: u16 = 30;
/// 애니메이션이 한 바퀴를 끝내길 기다리는 최대 시간.
pub const ANIM_WAIT_CAP: Duration = Duration::from_secs(60);
/// 손상 파일을 이만큼 연속으로 건너뛰면 `SKIP_BACKOFF`만큼 쉰다(전부 손상인 폴더에서 바쁘게 돌지 않는다).
pub const MAX_CONSECUTIVE_SKIPS: u32 = 10;
pub const SKIP_BACKOFF: Duration = Duration::from_secs(10);
/// 기다리는 동안(애니메이션 한 바퀴 대기) 다시 확인하는 주기.
const POLL: Duration = Duration::from_millis(100);

/// 초 → 0.1초 단위(반올림), 범위 안으로 깎는다. NaN은 기본값.
pub fn tenths_from_secs(secs: f64) -> u16 {
    if secs.is_nan() {
        return DEFAULT_TENTHS;
    }
    let t = (secs * 10.0)
        .round()
        .clamp(f64::from(MIN_TENTHS), f64::from(MAX_TENTHS));
    // `t`는 [1, 6000]의 정수 값이다.
    t as u16
}

/// 명령줄 값이 범위 안인가(0.1~600초, 유한). 범위 밖은 깎지 않고 사용법 오류로 돌려보내는 데 쓴다.
pub fn secs_in_range(secs: f64) -> bool {
    secs.is_finite() && (0.1..=600.0).contains(&secs)
}

/// 0.1초 단위 값의 표시: "3", "3.5".
pub fn format_secs(tenths: u16) -> String {
    if tenths.is_multiple_of(10) {
        (tenths / 10).to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    }
}

/// 간격 올리기 한 걸음: 1초 미만 0.1초, 10초 미만 0.5초, 그 위는 5초. 내릴 때는 한 칸 아래 구간의 걸음이라 오르내림이 대칭이다.
fn step_at(tenths: u16) -> u16 {
    match tenths {
        0..10 => 1,
        10..100 => 5,
        _ => 50,
    }
}

/// 실행 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Run {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// 지금 장이 애니메이션인가.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Anim {
    #[default]
    None,
    /// 재생할 수 있는 애니메이션. `done`: 한 바퀴를 끝냈거나 멈췄다(더 기다릴 것이 없다).
    Cycling { done: bool },
}

/// 매 프레임 호출자가 알려 주는 화면의 사실.
#[derive(Clone, Copy, Debug)]
pub struct Probe<'a> {
    /// 지금 보는 소스(바뀌면 타이머를 처음부터 잰다).
    pub source: Option<&'a SourceId>,
    /// 이미지가 떠 있고 디코드가 끝났다.
    pub ready: bool,
    /// 지금 장을 열지 못했다(손상 등).
    pub failed: bool,
    /// 모달 창(도움말·파일 선택창 …)이 떠 있다.
    pub held: bool,
    /// 목록의 장 수.
    pub listed: usize,
    pub anim: Anim,
}

/// `tick`의 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Wait,
    /// 다음 장으로 넘길 때다(어디로 갈지는 뷰어가 정한다). 타이머는 이미 처음으로 돌아갔다.
    Advance,
}

/// 슬라이드쇼 상태.
#[derive(Clone, Debug)]
pub struct Slideshow {
    cfg: SlideshowSettings,
    run: Run,
    /// 첫 이미지가 준비되면 자동으로 시작한다(명령줄 `--slideshow`·키오스크).
    armed: bool,
    suspended: bool,
    /// 지금 장을 보여 준 시간(준비된 동안만).
    elapsed: Duration,
    /// 지난 틱 시각과, 그때 이미 준비돼 있었는가(이번 틱의 간격을 `elapsed`에 더해도 되는가).
    last: Option<Instant>,
    counting: bool,
    /// 지난 틱에 모달 창이 떠 있었다(입력이 깨우므로 따로 깨우지 않는다).
    held: bool,
    source: Option<SourceId>,
    /// 마지막으로 정상으로 보여 준 장(손상이 몰려 쉴 때 이 장으로 돌아간다).
    last_ok: Option<SourceId>,
    /// 쉬기 시작하면서 정해진, 돌아갈 정상 장(뷰어가 가져간다).
    rest_target: Option<SourceId>,
    skips: u32,
    backoff: Option<Instant>,
    /// 무작위 순서·반복 없음에서 지금까지 보여 준 장 수(한 바퀴를 채우면 끝).
    visited: usize,
}

impl Slideshow {
    pub fn new(cfg: SlideshowSettings) -> Self {
        Self {
            cfg,
            run: Run::Stopped,
            armed: false,
            suspended: false,
            elapsed: Duration::ZERO,
            last: None,
            counting: false,
            held: false,
            source: None,
            last_ok: None,
            rest_target: None,
            skips: 0,
            backoff: None,
            visited: 0,
        }
    }

    pub fn settings(&self) -> &SlideshowSettings {
        &self.cfg
    }
    pub fn set_settings(&mut self, cfg: SlideshowSettings) {
        self.cfg = SlideshowSettings {
            interval_tenths: cfg.interval_tenths.clamp(MIN_TENTHS, MAX_TENTHS),
            ..cfg
        };
    }
    pub fn run_state(&self) -> Run {
        self.run
    }
    pub fn is_playing(&self) -> bool {
        self.run == Run::Playing
    }
    /// 재생 중이거나 일시정지 중인가.
    pub fn is_active(&self) -> bool {
        self.run != Run::Stopped
    }
    pub fn is_armed(&self) -> bool {
        self.armed
    }
    pub fn interval(&self) -> Duration {
        Duration::from_millis(u64::from(self.cfg.interval_tenths) * 100)
    }

    pub fn set_interval_tenths(&mut self, tenths: u16) {
        self.cfg.interval_tenths = tenths.clamp(MIN_TENTHS, MAX_TENTHS);
    }
    /// 숫자 키 1~9(초). 0 이하는 최소로 깎는다.
    pub fn set_interval_secs(&mut self, secs: u8) {
        self.set_interval_tenths(u16::from(secs).saturating_mul(10));
    }
    pub fn nudge_interval(&mut self, up: bool) {
        let t = self.cfg.interval_tenths;
        let next = if up {
            t.saturating_add(step_at(t))
        } else {
            t.saturating_sub(step_at(t.saturating_sub(1)))
        };
        self.set_interval_tenths(next);
    }
    pub fn toggle_looping(&mut self) {
        self.cfg.looping = !self.cfg.looping;
    }
    pub fn toggle_order(&mut self) {
        self.cfg.order = match self.cfg.order {
            Order::Sequential => Order::Random,
            Order::Random => Order::Sequential,
        };
    }
    pub fn toggle_progress(&mut self) {
        self.cfg.show_progress = !self.cfg.show_progress;
    }
    pub fn toggle_wait_anim(&mut self) {
        self.cfg.wait_anim = !self.cfg.wait_anim;
    }

    /// 첫 이미지가 준비되면 자동으로 시작하게 한다.
    pub fn arm(&mut self) {
        self.armed = true;
    }

    /// 시작한다(타이머는 처음부터).
    pub fn start(&mut self, now: Instant) {
        self.run = Run::Playing;
        self.armed = false;
        self.visited = 1;
        self.skips = 0;
        self.backoff = None;
        self.reset_timer(now);
    }

    pub fn stop(&mut self) {
        self.run = Run::Stopped;
        self.armed = false;
        self.elapsed = Duration::ZERO;
        self.counting = false;
        self.backoff = None;
        self.rest_target = None;
    }

    /// 일시정지 ↔ 재개. 남은 시간은 그대로다. 멈춰 있으면 아무 일도 하지 않는다.
    pub fn toggle_pause(&mut self, now: Instant) {
        match self.run {
            Run::Playing => self.run = Run::Paused,
            Run::Paused => {
                self.run = Run::Playing;
                self.last = Some(now);
                self.counting = false;
            }
            Run::Stopped => {}
        }
    }

    /// 창이 가려졌다(최소화)·돌아왔다. 가려진 동안은 시간이 흐르지 않는다.
    pub fn set_suspended(&mut self, suspended: bool, now: Instant) {
        if self.suspended != suspended {
            self.suspended = suspended;
            self.last = Some(now);
            self.counting = false;
        }
    }

    /// 손상이 몰려 쉬기 시작했고 그 전에 정상으로 보여 준 장이 있으면 그 장(한 번만 돌려준다). 뷰어가 그 장으로 돌아가
    /// 쉬는 동안 빈 화면 대신 보여 준다(키오스크).
    pub fn take_rest_target(&mut self) -> Option<SourceId> {
        self.rest_target.take()
    }

    /// 뷰어가 쉬는 장으로 옮겼다: 소스가 바뀐 것을 사용자 이동으로 보아 쉼을 풀지 않게 이 소스를 지금 장으로 받아들인다.
    pub fn adopt_source(&mut self, source: &SourceId) {
        self.source = Some(source.clone());
    }

    /// 무작위·반복 없음에서 한 장을 더 보였다. 한 바퀴(`total`장)를 채웠으면 `true`(끝낼 때다).
    pub fn note_random_shown(&mut self, total: usize) -> bool {
        if self.visited >= total {
            return true;
        }
        self.visited += 1;
        false
    }

    fn reset_timer(&mut self, now: Instant) {
        self.elapsed = Duration::ZERO;
        self.counting = false;
        self.last = Some(now);
    }

    /// 진행 막대 값 0~1(멈춰 있으면 0).
    pub fn progress(&self) -> f32 {
        if self.run == Run::Stopped {
            return 0.0;
        }
        let total = self.interval().as_secs_f32();
        if total <= 0.0 {
            return 0.0;
        }
        (self.elapsed.as_secs_f32() / total).clamp(0.0, 1.0)
    }

    /// 다음에 깨어날 때까지의 시간(다시 그릴 때를 정하는 데 쓴다). 재생 중이 아니면 `None`.
    /// 아직 세지 않는 순간(방금 넘겼다·재개했다·디코드를 기다린다)에도 `POLL` 뒤를 돌려준다: 다음 장이 이미 캐시에 있어
    /// 동기로 채워지면 깨울 것이 없어 입력이 올 때까지 멈추기 때문이다. 모달 창이 떠 있으면 입력이 깨우므로 `None`.
    pub fn due_in(&self) -> Option<Duration> {
        if self.run != Run::Playing || self.suspended {
            return None;
        }
        if self.last.is_none() {
            return Some(self.interval());
        }
        if self.held {
            return None;
        }
        if !self.counting {
            return Some(POLL);
        }
        let left = self.interval().saturating_sub(self.elapsed);
        Some(if left.is_zero() { POLL } else { left })
    }

    /// 매 프레임 부른다. 넘길 때면 `Advance`(타이머는 처음부터 다시 시작한다).
    pub fn tick(&mut self, now: Instant, p: &Probe<'_>) -> Tick {
        let mut dt = self
            .last
            .map_or(Duration::ZERO, |l| now.saturating_duration_since(l));
        self.last = Some(now);
        if self.armed {
            if p.ready || (p.failed && p.listed > 0) {
                self.start(now);
                dt = Duration::ZERO;
            } else {
                return Tick::Wait;
            }
        }
        if self.run != Run::Playing || self.suspended {
            self.counting = false;
            return Tick::Wait;
        }
        // 소스가 바뀌었다: 사용자가 직접 옮겼거나 우리가 넘긴 직후다. 처음부터 다시 잰다(대기 중이던 손상 휴지도 푼다).
        if self.source.as_ref() != p.source {
            self.source = p.source.cloned();
            self.elapsed = Duration::ZERO;
            self.counting = false;
            self.backoff = None;
        }
        self.held = p.held;
        if let Some(until) = self.backoff {
            if now < until {
                return Tick::Wait;
            }
            self.backoff = None;
        }
        if p.held {
            self.counting = false;
            return Tick::Wait;
        }
        if p.failed {
            self.counting = false;
            self.elapsed = Duration::ZERO;
            self.skips += 1;
            if self.skips > MAX_CONSECUTIVE_SKIPS {
                self.skips = 0;
                self.backoff = Some(now + SKIP_BACKOFF);
                self.rest_target = self.last_ok.clone().filter(|ok| Some(ok) != p.source);
                return Tick::Wait;
            }
            return Tick::Advance;
        }
        if !p.ready {
            self.counting = false;
            return Tick::Wait;
        }
        self.skips = 0;
        self.last_ok = p.source.cloned();
        if self.counting {
            self.elapsed = self.elapsed.saturating_add(dt);
        }
        self.counting = true;
        let long_enough = self.elapsed >= self.interval();
        let anim_ok = match p.anim {
            Anim::Cycling { done } if self.cfg.wait_anim => done || self.elapsed >= ANIM_WAIT_CAP,
            _ => true,
        };
        if long_enough && anim_ok {
            self.reset_timer(now);
            return Tick::Advance;
        }
        Tick::Wait
    }
}

#[cfg(test)]
mod kiosk_tests;
#[cfg(test)]
mod tests;
