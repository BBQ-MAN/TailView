//! 보기 처리(M11 A): 반전·감마·흑백·세피아·밝기·대비·채도·채널 보기, 확대 필터, 알파 처리. 파일·섬네일·복사·저장은
//! 바뀌지 않는다(D-162): 이 값은 화면에 그릴 때만 쓰이고 `DecodedImage`·`PixelBuffer`는 건드리지 않는다.
//!
//! `ViewAdjust::apply_rgba8`가 **기준 구현**이다. GPU 셰이더(`ui-egui/src/renderer.rs`)는 같은 식을 같은 순서로
//! 계산하고, 골든 시험이 둘을 ±1/255로 맞춘다. 모든 값은 정수 단계라 설정 파일의 적대적 값은 범위로 깎으면 끝이다.
//!
//! 처리 순서(직선 알파의 sRGB 값에 적용, 알파는 그대로, 단계마다 [0, 1]로 자른다):
//! 채널 선택 → 흑백 → 세피아 → 채도 → 밝기 → 대비 → 감마 → 반전.

/// 밝기·대비·채도 단계 범위(0이 원본).
pub const ADJUST_RANGE: i8 = 100;
/// 감마 단계 범위(0이 원본).
pub const GAMMA_RANGE: i8 = 10;
/// 키 한 번에 밝기·대비가 움직이는 단계.
pub const ADJUST_NUDGE: i8 = 10;
/// 선명도 단계(1~) 범위.
pub const SHARPEN_RANGE: (u8, u8) = (1, 5);

/// 한 색 채널만 보기.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Channel {
    #[default]
    All,
    R,
    G,
    B,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::R => "r",
            Self::G => "g",
            Self::B => "b",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "all" => Some(Self::All),
            "r" => Some(Self::R),
            "g" => Some(Self::G),
            "b" => Some(Self::B),
            _ => None,
        }
    }

    /// 셰이더에 넘기는 번호(0 = 전체).
    pub fn index(self) -> u8 {
        match self {
            Self::All => 0,
            Self::R => 1,
            Self::G => 2,
            Self::B => 3,
        }
    }
}

/// 보기 처리 값. 전부 기본값이면 항등이다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewAdjust {
    pub invert: bool,
    /// 감마 단계(-10..=10). 양수면 중간 톤이 밝아진다: 지수 `2^(-step/10)`.
    pub gamma_step: i8,
    pub grayscale: bool,
    pub sepia: bool,
    /// 밝기(-100..=100): 값에 `brightness/100`을 더한다.
    pub brightness: i8,
    /// 대비(-100..=100): 0.5 기준으로 `1 + contrast/100`배.
    pub contrast: i8,
    /// 채도(-100..=100): 밝기 성분에서 `1 + saturation/100`배 멀어지게(-100이면 흑백).
    pub saturation: i8,
    pub channel: Channel,
}

/// Rec.709 밝기 가중치(sRGB 값에 그대로 곱한다: 단순 흑백 보기용이지 측광이 아니다).
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
const SEPIA: [[f32; 3]; 3] = [
    [0.393, 0.769, 0.189],
    [0.349, 0.686, 0.168],
    [0.272, 0.534, 0.131],
];

fn sat01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn mix3(m: &[[f32; 3]; 3], c: [f32; 3]) -> [f32; 3] {
    let row = |r: &[f32; 3]| sat01(r[0] * c[0] + r[1] * c[1] + r[2] * c[2]);
    [row(&m[0]), row(&m[1]), row(&m[2])]
}

fn luma(c: [f32; 3]) -> f32 {
    LUMA[0] * c[0] + LUMA[1] * c[1] + LUMA[2] * c[2]
}

impl ViewAdjust {
    /// 전부 기본값(아무것도 바꾸지 않음)인가.
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// 범위 밖 값을 범위로 깎은 사본(설정 파일·원격 값 방어).
    #[must_use]
    pub fn clamp(self) -> Self {
        Self {
            gamma_step: self.gamma_step.clamp(-GAMMA_RANGE, GAMMA_RANGE),
            brightness: self.brightness.clamp(-ADJUST_RANGE, ADJUST_RANGE),
            contrast: self.contrast.clamp(-ADJUST_RANGE, ADJUST_RANGE),
            saturation: self.saturation.clamp(-ADJUST_RANGE, ADJUST_RANGE),
            ..self
        }
    }

    /// 감마 지수(`out = in^exp`).
    pub fn gamma_exponent(&self) -> f32 {
        2f32.powf(-f32::from(self.gamma_step.clamp(-GAMMA_RANGE, GAMMA_RANGE)) / 10.0)
    }

    pub fn brightness_offset(&self) -> f32 {
        f32::from(self.brightness.clamp(-ADJUST_RANGE, ADJUST_RANGE)) / 100.0
    }

    pub fn contrast_factor(&self) -> f32 {
        1.0 + f32::from(self.contrast.clamp(-ADJUST_RANGE, ADJUST_RANGE)) / 100.0
    }

    pub fn saturation_factor(&self) -> f32 {
        1.0 + f32::from(self.saturation.clamp(-ADJUST_RANGE, ADJUST_RANGE)) / 100.0
    }

    /// 0..=1 값 세 개(직선 알파의 sRGB 값)에 적용한다.
    pub fn apply_rgb(&self, rgb: [f32; 3]) -> [f32; 3] {
        let mut c = rgb.map(sat01);
        c = match self.channel {
            Channel::All => c,
            Channel::R => [c[0]; 3],
            Channel::G => [c[1]; 3],
            Channel::B => [c[2]; 3],
        };
        if self.grayscale {
            c = [luma(c); 3];
        }
        if self.sepia {
            c = mix3(&SEPIA, c);
        }
        let (sat, off, con, exp) = (
            self.saturation_factor(),
            self.brightness_offset(),
            self.contrast_factor(),
            self.gamma_exponent(),
        );
        let l = luma(c);
        c = c.map(|v| sat01(l + (v - l) * sat));
        c = c.map(|v| sat01(v + off));
        c = c.map(|v| sat01((v - 0.5) * con + 0.5));
        c = c.map(|v| v.powf(exp));
        if self.invert {
            c = c.map(|v| 1.0 - v);
        }
        c.map(sat01)
    }

    /// 기준 구현: 직선 알파 RGBA8 한 픽셀. 알파는 그대로다. 항등이면 입력 그대로(부동소수 왕복 없음).
    pub fn apply_rgba8(&self, px: [u8; 4]) -> [u8; 4] {
        if self.is_identity() {
            return px;
        }
        let [r, g, b, a] = px;
        let out = self.apply_rgb([r, g, b].map(|v| f32::from(v) / 255.0));
        let q = |v: f32| (sat01(v) * 255.0 + 0.5) as u8;
        [q(out[0]), q(out[1]), q(out[2]), a]
    }
}

/// 확대 필터(E1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpscaleFilter {
    /// 최근접(픽셀이 그대로 보인다).
    Nearest,
    /// 선형(기본: 지금까지의 동작).
    #[default]
    Linear,
    /// 선형 + 언샤프 마스크(선명도 단계는 `ViewOptions::sharpen`).
    Sharp,
}

impl UpscaleFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Linear => "linear",
            Self::Sharp => "sharp",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "nearest" => Some(Self::Nearest),
            "linear" => Some(Self::Linear),
            "sharp" => Some(Self::Sharp),
            _ => None,
        }
    }

    /// 순환: 최근접 → 선형 → 선형+선명하게 → 최근접.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Nearest => Self::Linear,
            Self::Linear => Self::Sharp,
            Self::Sharp => Self::Nearest,
        }
    }

    /// 셰이더에 넘기는 번호.
    pub fn index(self) -> u8 {
        match self {
            Self::Nearest => 0,
            Self::Linear => 1,
            Self::Sharp => 2,
        }
    }
}

/// 알파(투명) 처리(E5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlphaMode {
    /// 투명한 곳에 보기 배경이 비친다(기본).
    #[default]
    Background,
    /// 격자 무늬.
    Checker,
    /// 지정한 단색(`ViewOptions::alpha_solid`).
    Solid,
    /// 알파를 무시하고 불투명으로 본다(파일은 그대로).
    Ignore,
}

impl AlphaMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Checker => "checker",
            Self::Solid => "solid",
            Self::Ignore => "ignore",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "background" => Some(Self::Background),
            "checker" => Some(Self::Checker),
            "solid" => Some(Self::Solid),
            "ignore" => Some(Self::Ignore),
            _ => None,
        }
    }

    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Background => Self::Checker,
            Self::Checker => Self::Solid,
            Self::Solid => Self::Ignore,
            Self::Ignore => Self::Background,
        }
    }
}

/// 보기 처리 단계를 올리고 내리는 축.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdjustAxis {
    Brightness,
    Contrast,
    Gamma,
}

impl ViewAdjust {
    /// 축의 단계를 `delta`만큼 옮긴다(범위에서 멈춘다).
    pub fn nudge(&mut self, axis: AdjustAxis, delta: i8) {
        let (slot, range) = match axis {
            AdjustAxis::Brightness => (&mut self.brightness, ADJUST_RANGE),
            AdjustAxis::Contrast => (&mut self.contrast, ADJUST_RANGE),
            AdjustAxis::Gamma => (&mut self.gamma_step, GAMMA_RANGE),
        };
        *slot = slot.saturating_add(delta).clamp(-range, range);
    }
}
