//! 그릴 때 적용하는 보기 처리 묶음(M11): 보기 처리 값·확대 필터·알파 무시를 셰이더 유니폼 세 칸으로 바꾼다.

use tailview_core::view::adjust::SHARPEN_RANGE;
use tailview_core::{AlphaMode, UpscaleFilter, ViewAdjust, ViewOptions};

/// 선명도 한 단계가 더하는 언샤프 양.
const SHARPEN_PER_STEP: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fx {
    pub adjust: ViewAdjust,
    pub upscale: UpscaleFilter,
    pub sharpen: u8,
    /// 알파를 무시하고 불투명으로 그린다.
    pub ignore_alpha: bool,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            adjust: ViewAdjust::default(),
            upscale: UpscaleFilter::Linear,
            sharpen: SHARPEN_RANGE.0,
            ignore_alpha: false,
        }
    }
}

impl Fx {
    /// 보기 옵션에서.
    pub fn from_options(o: &ViewOptions) -> Self {
        Self {
            adjust: o.adjust.clamp(),
            upscale: o.upscale,
            sharpen: o.sharpen.clamp(SHARPEN_RANGE.0, SHARPEN_RANGE.1),
            ignore_alpha: o.alpha == AlphaMode::Ignore,
        }
    }

    /// 셰이더 `fx0`·`fx1`·`fx2`(렌더러 파일 머리의 `Params` 설명과 같은 배치).
    pub fn uniform(&self) -> [[f32; 4]; 3] {
        let a = &self.adjust;
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        [
            [
                f32::from(a.channel.index()),
                flag(a.invert),
                flag(a.grayscale),
                flag(a.sepia),
            ],
            [
                a.gamma_exponent(),
                a.brightness_offset(),
                a.contrast_factor(),
                a.saturation_factor(),
            ],
            [
                f32::from(self.upscale.index()),
                f32::from(self.sharpen) * SHARPEN_PER_STEP,
                flag(self.ignore_alpha),
                flag(!a.is_identity()),
            ],
        ]
    }
}
