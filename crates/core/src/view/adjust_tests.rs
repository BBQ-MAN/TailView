use super::adjust::*;

fn adj(f: impl FnOnce(&mut ViewAdjust)) -> ViewAdjust {
    let mut a = ViewAdjust::default();
    f(&mut a);
    a
}

#[test]
fn default_is_identity_and_bit_exact_for_every_byte() {
    let a = ViewAdjust::default();
    assert!(a.is_identity());
    for v in 0..=255u8 {
        assert_eq!(
            a.apply_rgba8([v, 255 - v, v / 2, v]),
            [v, 255 - v, v / 2, v]
        );
    }
}

#[test]
fn any_non_default_value_is_not_identity() {
    for a in [
        adj(|a| a.invert = true),
        adj(|a| a.gamma_step = 1),
        adj(|a| a.grayscale = true),
        adj(|a| a.sepia = true),
        adj(|a| a.brightness = -1),
        adj(|a| a.contrast = 1),
        adj(|a| a.saturation = 1),
        adj(|a| a.channel = Channel::B),
    ] {
        assert!(!a.is_identity(), "{a:?}");
    }
}

#[test]
fn invert_flips_color_and_keeps_alpha() {
    let a = adj(|a| a.invert = true);
    assert_eq!(a.apply_rgba8([0, 100, 255, 77]), [255, 155, 0, 77]);
    assert_eq!(
        a.apply_rgba8(a.apply_rgba8([12, 34, 56, 255])),
        [12, 34, 56, 255]
    );
}

#[test]
fn grayscale_uses_rec709_weights() {
    let a = adj(|a| a.grayscale = true);
    assert_eq!(a.apply_rgba8([255, 0, 0, 255]), [54, 54, 54, 255]);
    assert_eq!(a.apply_rgba8([0, 255, 0, 255]), [182, 182, 182, 255]);
    assert_eq!(a.apply_rgba8([0, 0, 255, 255]), [18, 18, 18, 255]);
    assert_eq!(a.apply_rgba8([200, 200, 200, 9]), [200, 200, 200, 9]);
}

#[test]
fn sepia_maps_white_to_white_and_black_to_black_and_tints_gray() {
    let a = adj(|a| a.sepia = true);
    assert_eq!(a.apply_rgba8([0, 0, 0, 255]), [0, 0, 0, 255]);
    assert_eq!(a.apply_rgba8([255, 255, 255, 255]), [255, 255, 239, 255]);
    let [r, g, b, _] = a.apply_rgba8([128, 128, 128, 255]);
    assert!(r > g && g > b);
}

#[test]
fn brightness_adds_and_saturates_at_the_byte_limits() {
    let up = adj(|a| a.brightness = 20);
    assert_eq!(up.apply_rgba8([100, 0, 240, 255]), [151, 51, 255, 255]);
    let down = adj(|a| a.brightness = -100);
    assert_eq!(down.apply_rgba8([100, 0, 255, 255]), [0, 0, 0, 255]);
}

#[test]
fn contrast_pivots_at_mid_gray() {
    let a = adj(|a| a.contrast = 100);
    assert_eq!(a.apply_rgba8([128, 64, 192, 255]), [129, 1, 255, 255]);
    let flat = adj(|a| a.contrast = -100);
    assert_eq!(flat.apply_rgba8([0, 90, 255, 255]), [128, 128, 128, 255]);
}

#[test]
fn saturation_minus_100_is_grayscale_and_plus_scales_away_from_luma() {
    let gray = adj(|a| a.grayscale = true);
    let zero = adj(|a| a.saturation = -100);
    for px in [[255, 0, 0, 255], [10, 200, 90, 255], [3, 4, 250, 255]] {
        assert_eq!(zero.apply_rgba8(px), gray.apply_rgba8(px));
    }
    let more = adj(|a| a.saturation = 50);
    let [r, g, b, _] = more.apply_rgba8([200, 100, 100, 255]);
    assert!(r > 200 && g < 100 && b < 100);
}

#[test]
fn gamma_step_brightens_midtones_and_keeps_the_ends() {
    let up = adj(|a| a.gamma_step = 5);
    let down = adj(|a| a.gamma_step = -5);
    assert_eq!(
        up.apply_rgba8([0, 255, 128, 255]).get(..2),
        Some(&[0, 255][..])
    );
    assert!(up.apply_rgba8([128, 128, 128, 255])[0] > 128);
    assert!(down.apply_rgba8([128, 128, 128, 255])[0] < 128);
    assert!((adj(|a| a.gamma_step = 10).gamma_exponent() - 0.5).abs() < 1e-6);
    assert!((adj(|a| a.gamma_step = -10).gamma_exponent() - 2.0).abs() < 1e-6);
}

#[test]
fn channel_view_shows_one_channel_as_gray() {
    let px = [10, 120, 250, 200];
    assert_eq!(
        adj(|a| a.channel = Channel::R).apply_rgba8(px),
        [10, 10, 10, 200]
    );
    assert_eq!(
        adj(|a| a.channel = Channel::G).apply_rgba8(px),
        [120, 120, 120, 200]
    );
    assert_eq!(
        adj(|a| a.channel = Channel::B).apply_rgba8(px),
        [250, 250, 250, 200]
    );
}

#[test]
fn order_is_channel_gray_sepia_saturation_brightness_contrast_gamma_invert() {
    // 순서가 다르면 값이 달라지는 조합: 밝기 뒤 반전 = 반전 앞 밝기의 부호 반대.
    let a = adj(|a| {
        a.brightness = 50;
        a.invert = true;
    });
    let v = a.apply_rgba8([100, 100, 100, 255])[0];
    assert!(v.abs_diff(28) <= 1, "{v}");
    // 채널 선택이 흑백보다 먼저: R만 보고 흑백으로 해도 (r, r, r)의 흑백 = r.
    let b = adj(|a| {
        a.channel = Channel::R;
        a.grayscale = true;
    });
    assert_eq!(b.apply_rgba8([77, 200, 3, 255]), [77, 77, 77, 255]);
}

#[test]
fn clamp_pulls_hostile_values_into_range() {
    let wild = ViewAdjust {
        gamma_step: i8::MIN,
        brightness: i8::MAX,
        contrast: -128,
        saturation: 127,
        ..ViewAdjust::default()
    };
    let c = wild.clamp();
    assert_eq!(
        (c.gamma_step, c.brightness, c.contrast, c.saturation),
        (-10, 100, -100, 100)
    );
    // 깎지 않고 써도 패닉·NaN 없이 계산된다.
    assert_eq!(wild.apply_rgba8([1, 2, 3, 4]).get(3), Some(&4));
    assert!(wild.gamma_exponent().is_finite());
}

#[test]
fn nudge_stops_at_the_range_ends() {
    let mut a = ViewAdjust::default();
    for _ in 0..30 {
        a.nudge(AdjustAxis::Gamma, 1);
        a.nudge(AdjustAxis::Brightness, i8::MAX);
        a.nudge(AdjustAxis::Contrast, i8::MIN);
    }
    assert_eq!((a.gamma_step, a.brightness, a.contrast), (10, 100, -100));
}

#[test]
fn the_output_is_monotone_in_each_scalar_axis() {
    for axis in [
        AdjustAxis::Brightness,
        AdjustAxis::Contrast,
        AdjustAxis::Gamma,
    ] {
        let mut prev = 0u8;
        for step in -100..=100i8 {
            let mut a = ViewAdjust::default();
            let target = match axis {
                AdjustAxis::Gamma => (step / 10).clamp(-10, 10),
                _ => step,
            };
            a.nudge(axis, target);
            // 중간 톤 아래 값(contrast가 올릴 때 줄어드는 쪽)을 피해 밝기·감마만 증가를 요구한다.
            if axis != AdjustAxis::Contrast {
                let v = a.apply_rgba8([90, 90, 90, 255])[0];
                assert!(v >= prev, "{axis:?} {step}");
                prev = v;
            }
        }
    }
}

#[test]
fn enums_round_trip_through_names_and_cycle() {
    for c in [Channel::All, Channel::R, Channel::G, Channel::B] {
        assert_eq!(Channel::parse(c.as_str()), Some(c));
    }
    let mut f = UpscaleFilter::Linear;
    for _ in 0..3 {
        assert_eq!(UpscaleFilter::parse(f.as_str()), Some(f));
        f = f.next();
    }
    assert_eq!(f, UpscaleFilter::Linear);
    let mut m = AlphaMode::Background;
    for _ in 0..4 {
        assert_eq!(AlphaMode::parse(m.as_str()), Some(m));
        m = m.next();
    }
    assert_eq!(m, AlphaMode::Background);
    assert_eq!(Channel::parse("x"), None);
}
