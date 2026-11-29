//! HDR → SDR 톤 매핑(M9a, D-122·D-124). 선형 장면값(f32)을 sRGB 8비트로 줄이는 순수 함수. M12 셰이더가 같은 식을 쓴다.
//! 연산자: 무릎(`KNEE`)까지는 그대로(SDR 범위의 내용이 변하지 않는다), 그 위는 확장 Reinhard 어깨로 `WHITE`에서 정확히
//! 1.0에 닿고 이후는 1.0으로 포화한다. 채널별로 적용한다(밝은 포화색은 흰색 쪽으로 눕는다). 무릎에서 값·기울기가 이어져
//! 단조 증가다. NaN·음수는 0, +Inf·아주 큰 값은 `MAX_SCENE`로 줄여 항상 유한한 0..=255가 나온다.

use std::sync::OnceLock;

/// 이 값(선형)까지는 손대지 않는다.
pub const KNEE: f32 = 0.75;
/// 이 값(노출 적용 뒤)이 정확히 흰색(1.0)이 된다.
pub const WHITE: f32 = 8.0;
/// 기본 노출(선형 배수). 노출 조절은 M12의 몫이다(D-122).
pub const DEFAULT_EXPOSURE: f32 = 1.0;
/// 입력 상한(half float 최댓값). 더 큰 값·Inf는 이 값으로 본다.
pub const MAX_SCENE: f32 = 65_504.0;

/// 노출 인자(선형 배수)와 입력 값을 정리한다: NaN·음수 → 0, 상한 이하로.
fn sane(v: f32) -> f32 {
    if v.is_nan() || v <= 0.0 {
        0.0
    } else {
        v.min(MAX_SCENE)
    }
}

/// 선형 장면값 → 선형 표시값(0..=1). `exposure`는 선형 배수(1.0 = 그대로, 2^EV).
#[must_use]
pub fn tone_map(v: f32, exposure: f32) -> f32 {
    let c = sane(sane(v) * sane(exposure));
    if c <= KNEE {
        return c;
    }
    let span = 1.0 - KNEE;
    let x = (c - KNEE) / span;
    let xw = (WHITE - KNEE) / span;
    if x >= xw {
        return 1.0;
    }
    (KNEE + span * x * (1.0 + x / (xw * xw)) / (1.0 + x)).min(1.0)
}

const LUT_SIZE: usize = 4096;

/// 선형 0..1을 sRGB 8비트로 옮기는 표(전달 함수의 `powf`를 샘플마다 부르지 않는다).
fn srgb_lut() -> &'static [u8; LUT_SIZE] {
    static LUT: OnceLock<[u8; LUT_SIZE]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0u8; LUT_SIZE];
        for (i, o) in t.iter_mut().enumerate() {
            let l = i as f32 / (LUT_SIZE - 1) as f32;
            let s = if l <= 0.003_130_8 {
                12.92 * l
            } else {
                1.055 * l.powf(1.0 / 2.4) - 0.055
            };
            *o = (s * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
        t
    })
}

/// 선형 표시값(0..=1, 밖이면 잘라 냄)을 sRGB 8비트로.
#[must_use]
pub fn encode_srgb(l: f32) -> u8 {
    let i = (sane(l).min(1.0) * (LUT_SIZE - 1) as f32 + 0.5) as usize;
    srgb_lut().get(i).copied().unwrap_or(255)
}

/// 선형 장면값 하나를 sRGB 8비트로.
#[must_use]
pub fn to_srgb8(v: f32, exposure: f32) -> u8 {
    encode_srgb(tone_map(v, exposure))
}

/// 알파(선형 0..1)를 8비트로. NaN·음수는 0, 1 초과는 255.
#[must_use]
pub fn alpha8(a: f32) -> u8 {
    (sane(a).min(1.0) * 255.0 + 0.5) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_maps_to_zero_and_white_to_white() {
        assert_eq!(to_srgb8(0.0, 1.0), 0);
        assert_eq!(to_srgb8(WHITE, 1.0), 255);
        assert_eq!(tone_map(0.0, 1.0), 0.0);
        assert_eq!(tone_map(WHITE, 1.0), 1.0);
    }

    #[test]
    fn values_below_the_knee_pass_through() {
        for v in [0.0, 0.01, 0.18, 0.5, KNEE] {
            assert_eq!(tone_map(v, 1.0), v, "{v}");
        }
    }

    #[test]
    fn mid_gray_and_sdr_white_land_where_a_viewer_expects() {
        // 선형 0.18(18% 회색) → sRGB 약 118, 선형 0.5 → 약 188.
        assert!((i32::from(to_srgb8(0.18, 1.0)) - 118).abs() <= 1);
        assert!((i32::from(to_srgb8(0.5, 1.0)) - 188).abs() <= 1);
        // 장면값 1.0(SDR 흰색)이 탄 얼룩이나 어두운 회색이 되지 않는다.
        let w = to_srgb8(1.0, 1.0);
        assert!((235..=250).contains(&w), "{w}");
    }

    #[test]
    fn monotonic_non_decreasing_over_a_dense_sweep() {
        let mut prev = -1.0f32;
        let mut prev8 = 0u8;
        let mut v = 0.0f32;
        while v < 100.0 {
            let t = tone_map(v, 1.0);
            assert!(t >= prev, "{v}: {t} < {prev}");
            let e = to_srgb8(v, 1.0);
            assert!(e >= prev8, "{v}: {e} < {prev8}");
            (prev, prev8) = (t, e);
            v += 0.003;
        }
    }

    #[test]
    fn shoulder_is_continuous_at_the_knee() {
        let below = tone_map(KNEE - 1e-4, 1.0);
        let above = tone_map(KNEE + 1e-4, 1.0);
        assert!((above - below).abs() < 5e-4, "{below} {above}");
    }

    #[test]
    fn nan_inf_and_negative_inputs_stay_finite_and_in_range() {
        for v in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -1.0,
            -1e30,
            1e30,
            f32::MAX,
            f32::MIN_POSITIVE,
            -0.0,
        ] {
            for e in [0.0, 1.0, 1e10, f32::NAN, f32::INFINITY, -2.0] {
                let t = tone_map(v, e);
                assert!(t.is_finite() && (0.0..=1.0).contains(&t), "{v} {e} {t}");
            }
        }
        assert_eq!(to_srgb8(f32::NAN, 1.0), 0);
        assert_eq!(to_srgb8(-5.0, 1.0), 0);
        assert_eq!(to_srgb8(f32::INFINITY, 1.0), 255);
        assert_eq!(alpha8(f32::NAN), 0);
        assert_eq!(alpha8(-1.0), 0);
        assert_eq!(alpha8(7.0), 255);
        assert_eq!(alpha8(0.5), 128);
    }

    #[test]
    fn huge_values_saturate_stably() {
        assert_eq!(to_srgb8(1e6, 1.0), 255);
        assert_eq!(to_srgb8(f32::MAX, 1.0), 255);
        assert_eq!(to_srgb8(MAX_SCENE, 1.0), to_srgb8(f32::MAX, 1.0));
    }

    #[test]
    fn exposure_scales_before_the_curve() {
        // 노출 2배: 선형 0.1 → 0.2와 같다. 0 또는 음수 노출은 검은 화면.
        assert_eq!(to_srgb8(0.1, 2.0), to_srgb8(0.2, 1.0));
        assert_eq!(to_srgb8(5.0, 0.0), 0);
        assert!(to_srgb8(0.3, 4.0) > to_srgb8(0.3, 1.0));
    }

    #[test]
    fn srgb_encoding_is_close_to_the_exact_curve_everywhere() {
        let mut l = 0.0f32;
        while l <= 1.0 {
            let exact = if l <= 0.003_130_8 {
                12.92 * l
            } else {
                1.055 * l.powf(1.0 / 2.4) - 0.055
            } * 255.0;
            let got = f32::from(encode_srgb(l));
            assert!((got - exact).abs() <= 1.01, "{l}: {got} vs {exact}");
            l += 0.0007;
        }
    }
}
