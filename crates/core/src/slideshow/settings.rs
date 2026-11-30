//! 슬라이드쇼 설정(M14): 기본 간격·반복·순서·애니메이션 대기·진행 막대. 설정 파일의 키와 읽을 때의 깎기 규칙을 여기에 모은다.

use super::{DEFAULT_TENTHS, tenths_from_secs};

/// 순서: 목록 순서 / 무작위(한 바퀴에 한 번씩, `Viewer`의 무작위 이동을 재사용).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Order {
    #[default]
    Sequential,
    Random,
}

impl Order {
    fn as_str(self) -> &'static str {
        match self {
            Self::Sequential => "sequential",
            Self::Random => "random",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "sequential" => Some(Self::Sequential),
            "random" => Some(Self::Random),
            _ => None,
        }
    }
}

/// 설정으로 저장되는 슬라이드쇼 값.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlideshowSettings {
    /// 간격(0.1초 단위, 1~6000).
    pub interval_tenths: u16,
    /// 끝에 닿으면 처음부터 반복(꺼 두면 끝에서 멈춘다).
    pub looping: bool,
    pub order: Order,
    /// 애니메이션은 한 바퀴가 끝나면 넘긴다(최대 60초).
    pub wait_anim: bool,
    /// 화면 아래 얇은 진행 막대.
    pub show_progress: bool,
}

impl Default for SlideshowSettings {
    fn default() -> Self {
        Self {
            interval_tenths: DEFAULT_TENTHS,
            looping: true,
            order: Order::Sequential,
            wait_anim: true,
            show_progress: true,
        }
    }
}

impl SlideshowSettings {
    /// `seen`에서 `now`로 **바뀐 필드만** `self`에 옮긴 값. 명령줄이 덮은 값(바뀌지 않은 필드)이 저장 설정에 섞여 들어가지 않게 한다.
    pub fn with_changes(self, seen: &Self, now: &Self) -> Self {
        fn pick<T: PartialEq>(stored: T, seen: &T, now: T) -> T {
            if *seen == now { stored } else { now }
        }
        Self {
            interval_tenths: pick(
                self.interval_tenths,
                &seen.interval_tenths,
                now.interval_tenths,
            ),
            looping: pick(self.looping, &seen.looping, now.looping),
            order: pick(self.order, &seen.order, now.order),
            wait_anim: pick(self.wait_anim, &seen.wait_anim, now.wait_anim),
            show_progress: pick(self.show_progress, &seen.show_progress, now.show_progress),
        }
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v {
        "true" | "1" | "on" => Some(true),
        "false" | "0" | "off" => Some(false),
        _ => None,
    }
}

impl SlideshowSettings {
    /// 설정 텍스트에서 읽는다. 범위 밖 간격은 상한으로 깎고, 손상된 값은 기본값이다.
    pub fn parse<'a>(get: &impl Fn(&str) -> Option<&'a str>) -> Self {
        let mut s = Self::default();
        if let Some(v) = get("slideshow_interval").and_then(|v| v.parse::<f64>().ok()) {
            s.interval_tenths = tenths_from_secs(v);
        }
        if let Some(b) = get("slideshow_loop").and_then(parse_bool) {
            s.looping = b;
        }
        if let Some(o) = get("slideshow_order").and_then(Order::parse) {
            s.order = o;
        }
        if let Some(b) = get("slideshow_wait_anim").and_then(parse_bool) {
            s.wait_anim = b;
        }
        if let Some(b) = get("slideshow_progress").and_then(parse_bool) {
            s.show_progress = b;
        }
        s
    }

    /// 설정 줄들을 `line(키, 값)`으로 낸다.
    pub fn write(&self, line: &mut dyn FnMut(&str, String)) {
        line(
            "slideshow_interval",
            format!(
                "{}.{}",
                self.interval_tenths / 10,
                self.interval_tenths % 10
            ),
        );
        line("slideshow_loop", self.looping.to_string());
        line("slideshow_order", self.order.as_str().to_owned());
        line("slideshow_wait_anim", self.wait_anim.to_string());
        line("slideshow_progress", self.show_progress.to_string());
    }
}
