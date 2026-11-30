use super::*;
use crate::error::ErrorKind;

fn fit(src: (u32, u32), spec: ResizeSpec, up: bool) -> (u32, u32) {
    fit_size(src, spec, up)
}

fn bbox(w: u32, h: u32) -> ResizeSpec {
    ResizeSpec::Fit {
        width: Some(w),
        height: Some(h),
    }
}

#[test]
fn none_keeps_the_size() {
    assert_eq!(fit((4000, 3000), ResizeSpec::None, false), (4000, 3000));
    assert_eq!(fit((4000, 3000), ResizeSpec::None, true), (4000, 3000));
}

#[test]
fn max_side_limits_the_long_side_and_keeps_the_ratio() {
    assert_eq!(
        fit((4000, 3000), ResizeSpec::MaxSide(1000), false),
        (1000, 750)
    );
    assert_eq!(
        fit((3000, 4000), ResizeSpec::MaxSide(1000), false),
        (750, 1000)
    );
    assert_eq!(
        fit((1000, 1000), ResizeSpec::MaxSide(1000), false),
        (1000, 1000)
    );
}

#[test]
fn does_not_enlarge_unless_asked() {
    assert_eq!(
        fit((400, 300), ResizeSpec::MaxSide(1000), false),
        (400, 300)
    );
    assert_eq!(fit((400, 300), bbox(2000, 2000), false), (400, 300));
    assert_eq!(
        fit((400, 300), ResizeSpec::MaxSide(1000), true),
        (1000, 750)
    );
}

#[test]
fn box_fit_picks_the_tighter_axis() {
    assert_eq!(fit((4000, 3000), bbox(800, 800), false), (800, 600));
    assert_eq!(fit((4000, 3000), bbox(2000, 300), false), (400, 300));
    assert_eq!(
        fit(
            (4000, 3000),
            ResizeSpec::Fit {
                width: Some(1000),
                height: None
            },
            false
        ),
        (1000, 750)
    );
    assert_eq!(
        fit(
            (4000, 3000),
            ResizeSpec::Fit {
                width: None,
                height: Some(600)
            },
            false
        ),
        (800, 600)
    );
}

#[test]
fn extreme_ratios_never_reach_zero() {
    assert_eq!(fit((65_535, 1), ResizeSpec::MaxSide(100), false), (100, 1));
    assert_eq!(fit((1, 65_535), ResizeSpec::MaxSide(100), false), (1, 100));
}

#[test]
fn one_unbounded_axis_with_upscale_uses_the_bounded_one() {
    assert_eq!(
        fit(
            (100, 50),
            ResizeSpec::Fit {
                width: None,
                height: Some(500)
            },
            true
        ),
        (1000, 500)
    );
}

#[test]
fn padded_size_adds_all_sides_and_detects_overflow() {
    let p = Padding {
        top: 1,
        right: 2,
        bottom: 3,
        left: 4,
        color: [0; 4],
    };
    assert_eq!(padded_size((10, 10), &p), Some((16, 14)));
    let huge = Padding::uniform(u32::MAX);
    assert_eq!(padded_size((10, 10), &huge), None);
}

#[test]
fn output_size_checks_side_pixels_and_format_limits() {
    let l = Limits::default();
    assert!(check_output_size((32_768, 100), OutFormat::Png, &l).is_ok());
    for bad in [(32_769, 1), (1, 32_769), (0, 5)] {
        assert!(
            check_output_size(bad, OutFormat::Png, &l).is_err(),
            "{bad:?}"
        );
    }
    // WebP는 16383 이하만 담는다.
    assert!(check_output_size((16_383, 10), OutFormat::WebP, &l).is_ok());
    assert_eq!(
        check_output_size((16_384, 10), OutFormat::WebP, &l)
            .unwrap_err()
            .kind,
        ErrorKind::TooLarge
    );
    // 화소 상한: 낮춘 한도를 넘으면 거부.
    let small = Limits::default().lower_max_pixels(1_000);
    assert!(check_output_size((40, 40), OutFormat::Png, &small).is_err());
    assert!(check_output_size((31, 31), OutFormat::Png, &small).is_ok());
}

#[test]
fn resize_has_the_requested_size_and_keeps_a_flat_color() {
    let src: Vec<u8> = std::iter::repeat_n([10u8, 200, 30, 255], 8 * 8)
        .flatten()
        .collect();
    let out = resize_rgba(&src, (8, 8), (4, 2)).unwrap();
    assert_eq!(out.len(), 4 * 2 * 4);
    for px in out.as_chunks::<4>().0 {
        assert_eq!(*px, [10, 200, 30, 255]);
    }
}

#[test]
fn resize_does_not_bleed_color_from_fully_transparent_pixels() {
    // 왼쪽 반은 불투명 빨강, 오른쪽 반은 투명 파랑(색은 의미 없다): 줄여도 불투명 화소는 빨강이어야 한다.
    let mut src = Vec::new();
    for _y in 0..4 {
        for x in 0..4 {
            src.extend_from_slice(if x < 2 {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 0]
            });
        }
    }
    let out = resize_rgba(&src, (4, 4), (2, 2)).unwrap();
    for px in out.as_chunks::<4>().0 {
        if px[3] > 0 {
            assert!(px[0] >= 250 && px[2] <= 5, "물든 색: {px:?}");
        }
    }
}

#[test]
fn padding_surrounds_the_image_with_the_color() {
    let src = [1u8, 2, 3, 255, 4, 5, 6, 255]; // 2x1
    let p = Padding {
        top: 1,
        right: 0,
        bottom: 2,
        left: 1,
        color: [9, 8, 7, 255],
    };
    let (out, w, h) = add_padding(&src, (2, 1), &p).unwrap();
    assert_eq!((w, h), (3, 4));
    let px = |x: usize, y: usize| out[(y * 3 + x) * 4..(y * 3 + x) * 4 + 4].to_vec();
    assert_eq!(px(0, 0), [9, 8, 7, 255]);
    assert_eq!(px(1, 1), [1, 2, 3, 255]);
    assert_eq!(px(2, 1), [4, 5, 6, 255]);
    assert_eq!(px(0, 1), [9, 8, 7, 255]);
    assert_eq!(px(2, 3), [9, 8, 7, 255]);
}

#[test]
fn padding_rejects_a_mismatched_buffer_instead_of_panicking() {
    let r = add_padding(&[0; 7], (2, 1), &Padding::uniform(1));
    assert!(r.is_err());
}

#[test]
fn transparent_padding_color_is_kept() {
    let (out, ..) = add_padding(
        &[1, 2, 3, 255],
        (1, 1),
        &Padding {
            color: [255, 0, 0, 0],
            ..Padding::uniform(1)
        },
    )
    .unwrap();
    assert_eq!(&out[..4], [255, 0, 0, 0]);
}

#[test]
fn flatten_composites_over_the_background() {
    let mut px = [200u8, 100, 0, 128, 10, 20, 30, 255, 77, 77, 77, 0];
    assert!(has_translucent(&px));
    assert!(flatten(&mut px, [255, 255, 255]));
    // a=128: (200*128 + 255*127)/255 = 227.5 -> 227 또는 228(반올림 방식 무관, ±1).
    assert!(px[0].abs_diff(227) <= 1, "{}", px[0]);
    assert!(px[1].abs_diff(177) <= 1, "{}", px[1]);
    assert!(px[2].abs_diff(127) <= 1, "{}", px[2]);
    assert_eq!(px[3], 255);
    assert_eq!(&px[4..8], [10, 20, 30, 255], "불투명 화소는 그대로");
    assert_eq!(&px[8..12], [255, 255, 255, 255], "완전 투명은 배경색");
}

#[test]
fn flatten_on_opaque_input_changes_nothing() {
    let mut px = [1u8, 2, 3, 255, 4, 5, 6, 255];
    assert!(!has_translucent(&px));
    assert!(!flatten(&mut px, [0, 0, 0]));
    assert_eq!(px, [1, 2, 3, 255, 4, 5, 6, 255]);
}
