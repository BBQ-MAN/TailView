//! 보기 처리 골든(M11 A2): GPU 결과 = 코어 기준 구현(`ViewAdjust::apply_rgb`).
//!
//! 허용 오차 ±1/255의 근거: 텍스처 샘플은 `v/255`로 정확하고, 셰이더 산술은 f32이며 `pow`만 GPU 근사(수 ULP)다.
//! 출력은 8비트로 반올림되므로 근사 오차는 반올림 경계에서 한 단계 어긋남으로만 나타난다. sRGB 표면은 선형 변환 뒤
//! 하드웨어 인코딩을 거치므로 같은 ±1을 쓴다(기존 `gpu_srgb_target_round_trips_gamma_values`와 같다).

use super::*;
use tailview_core::{AlphaMode, Channel, UpscaleFilter, ViewAdjust, ViewOptions};

const SIDE: u32 = 16;

fn px4(b: &[u8]) -> &[[u8; 4]] {
    b.as_chunks::<4>().0
}

/// 색 폭이 넓은 16x16 불투명 원본(1:1로 그리면 픽셀이 정확히 대응한다).
fn ramp(alpha: u8) -> PixelBuffer {
    buffer(SIDE, SIDE, |x, y| {
        [
            (x * 17) as u8,
            (y * 17) as u8,
            ((x * 9 + y * 7) % 256) as u8,
            alpha,
        ]
    })
}

fn fx_of(adjust: ViewAdjust) -> Fx {
    Fx {
        adjust,
        ..Fx::default()
    }
}

fn render_fx(
    g: &Gpu,
    format: wgpu::TextureFormat,
    src: &PixelBuffer,
    fx: Fx,
    size: (u32, u32),
) -> Vec<u8> {
    let mut r = ImageRenderer::new(&g.device, format);
    r.set_fx(fx);
    r.upload(&g.device, &g.queue, 1, src).unwrap();
    r.set_params(&g.queue, [-1.0, 1.0, 1.0, -1.0], Orientation::Normal);
    read_target(g, &r, format, size)
}

fn adjusts() -> Vec<(&'static str, ViewAdjust)> {
    let d = ViewAdjust::default;
    vec![
        (
            "invert",
            ViewAdjust {
                invert: true,
                ..d()
            },
        ),
        (
            "gamma+10",
            ViewAdjust {
                gamma_step: 10,
                ..d()
            },
        ),
        (
            "gamma-10",
            ViewAdjust {
                gamma_step: -10,
                ..d()
            },
        ),
        (
            "gamma+3",
            ViewAdjust {
                gamma_step: 3,
                ..d()
            },
        ),
        (
            "grayscale",
            ViewAdjust {
                grayscale: true,
                ..d()
            },
        ),
        ("sepia", ViewAdjust { sepia: true, ..d() }),
        (
            "bright+50",
            ViewAdjust {
                brightness: 50,
                ..d()
            },
        ),
        (
            "bright-50",
            ViewAdjust {
                brightness: -50,
                ..d()
            },
        ),
        (
            "contrast+60",
            ViewAdjust {
                contrast: 60,
                ..d()
            },
        ),
        (
            "contrast-60",
            ViewAdjust {
                contrast: -60,
                ..d()
            },
        ),
        (
            "sat+100",
            ViewAdjust {
                saturation: 100,
                ..d()
            },
        ),
        (
            "sat-100",
            ViewAdjust {
                saturation: -100,
                ..d()
            },
        ),
        (
            "sat-30",
            ViewAdjust {
                saturation: -30,
                ..d()
            },
        ),
        (
            "channel R",
            ViewAdjust {
                channel: Channel::R,
                ..d()
            },
        ),
        (
            "channel G",
            ViewAdjust {
                channel: Channel::G,
                ..d()
            },
        ),
        (
            "channel B",
            ViewAdjust {
                channel: Channel::B,
                ..d()
            },
        ),
        (
            "everything",
            ViewAdjust {
                invert: true,
                gamma_step: 4,
                grayscale: false,
                sepia: true,
                brightness: 20,
                contrast: 30,
                saturation: -20,
                channel: Channel::G,
            },
        ),
        (
            "gray+sepia+sat",
            ViewAdjust {
                grayscale: true,
                sepia: true,
                saturation: 40,
                gamma_step: -2,
                ..d()
            },
        ),
    ]
}

/// GPU 출력과 기준 구현이 ±1 안인 픽셀 수가 전부인지 확인한다. 알파는 곱한 값으로 비교한다.
fn assert_matches_cpu(out: &[u8], src: &PixelBuffer, a: &ViewAdjust, name: &str) {
    for (i, (got, px)) in px4(out).iter().zip(px4(&src.bytes).iter()).enumerate() {
        let alpha = f32::from(px[3]) / 255.0;
        let c = a.apply_rgb([px[0], px[1], px[2]].map(|v| f32::from(v) / 255.0));
        for k in 0..3 {
            let want = (c[k] * alpha * 255.0).round();
            assert!(
                (f32::from(got[k]) - want).abs() <= 1.0,
                "{name} 픽셀 {i} 채널 {k}: GPU {} 기준 {want}",
                got[k]
            );
        }
        assert_eq!(got[3], px[3], "{name}: 알파는 그대로");
    }
}

#[test]
fn every_adjustment_matches_the_cpu_reference_within_one_on_an_unorm_target() {
    let Some(g) = gpu() else { return };
    let src = ramp(255);
    for (name, a) in adjusts() {
        let out = render_fx(&g, UNORM, &src, fx_of(a), (SIDE, SIDE));
        assert_matches_cpu(&out, &src, &a, name);
        // `apply_rgba8`(정수 기준 구현)도 같은 값(±1)이다: 반올림 위치만 다르다.
        for (got, px) in px4(&out).iter().zip(px4(&src.bytes).iter()) {
            let want = a.apply_rgba8([px[0], px[1], px[2], px[3]]);
            assert!((0..3).all(|k| got[k].abs_diff(want[k]) <= 1), "{name}");
        }
    }
}

#[test]
fn every_adjustment_matches_the_cpu_reference_through_straight_alpha() {
    let Some(g) = gpu() else { return };
    let src = ramp(128);
    for (name, a) in adjusts() {
        let out = render_fx(&g, UNORM, &src, fx_of(a), (SIDE, SIDE));
        assert_matches_cpu(&out, &src, &a, name);
    }
}

#[test]
fn adjustments_also_match_on_an_srgb_target() {
    let Some(g) = gpu() else { return };
    let src = ramp(255);
    for (name, a) in adjusts() {
        let out = render_fx(
            &g,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            &src,
            fx_of(a),
            (SIDE, SIDE),
        );
        assert_matches_cpu(&out, &src, &a, name);
    }
}

#[test]
fn identity_ignores_every_field_that_only_matters_in_other_modes() {
    let Some(g) = gpu() else { return };
    // 선형 필터에서 선명도 값은 영향이 없고, 보기 처리가 항등이면 입력 그대로(기존 셰이더와 같은 경로, D-163).
    let src = buffer(7, 5, |x, y| {
        [
            (x * 37 + y * 11) as u8,
            (x * 5 + y * 71) as u8,
            (x * 90 + y * 3) as u8,
            (200 + x * 7 + y) as u8,
        ]
    });
    for fmt in [UNORM, wgpu::TextureFormat::Rgba8UnormSrgb] {
        let plain = render_fx(&g, fmt, &src, Fx::default(), (23, 31));
        let other = Fx {
            sharpen: 5,
            ..Fx::default()
        };
        assert_eq!(plain, render_fx(&g, fmt, &src, other, (23, 31)));
    }
}

#[test]
fn identity_at_one_to_one_is_the_source_byte_for_byte() {
    let Some(g) = gpu() else { return };
    let src = ramp(255);
    assert_eq!(
        render_fx(&g, UNORM, &src, Fx::default(), (SIDE, SIDE)),
        src.bytes
    );
}

#[test]
fn nearest_keeps_hard_texel_blocks_and_linear_blends_them() {
    let Some(g) = gpu() else { return };
    let src = buffer(4, 4, |x, y| {
        if (x + y) % 2 == 0 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    });
    let nearest = Fx {
        upscale: UpscaleFilter::Nearest,
        ..Fx::default()
    };
    let out = render_fx(&g, UNORM, &src, nearest, (16, 16));
    for y in 0..16usize {
        for x in 0..16usize {
            let i = (y * 16 + x) * 4;
            let want = src
                .bytes
                .get(((y / 4) * 4 + x / 4) * 4..((y / 4) * 4 + x / 4) * 4 + 4)
                .unwrap();
            assert_eq!(out.get(i..i + 4), Some(want), "({x},{y})");
        }
    }
    let smooth = render_fx(&g, UNORM, &src, Fx::default(), (16, 16));
    assert!(
        px4(&smooth).iter().any(|p| p[0] > 20 && p[0] < 235),
        "선형은 경계에서 섞인 값이 나온다"
    );
}

#[test]
fn sharp_leaves_flat_areas_alone_and_overshoots_an_edge() {
    let Some(g) = gpu() else { return };
    let src = buffer(8, 8, |x, _| {
        if x < 4 {
            [80, 80, 80, 255]
        } else {
            [160, 160, 160, 255]
        }
    });
    let flat = buffer(8, 8, |_, _| [90, 120, 150, 255]);
    let sharp = |n| Fx {
        upscale: UpscaleFilter::Sharp,
        sharpen: n,
        ..Fx::default()
    };
    let row = |out: &[u8], x: usize| out.get((3 * 32 + x) * 4).copied().unwrap();
    let lin = render_fx(&g, UNORM, &src, Fx::default(), (32, 32));
    let s2 = render_fx(&g, UNORM, &src, sharp(2), (32, 32));
    let s5 = render_fx(&g, UNORM, &src, sharp(5), (32, 32));
    // 경계(x=16) 양쪽: 어두운 쪽은 더 어둡게, 밝은 쪽은 더 밝게, 단계가 클수록 크다. 평평한 곳은 그대로.
    assert!(row(&s2, 14) < row(&lin, 14) && row(&s2, 17) > row(&lin, 17));
    assert!(row(&s5, 14) <= row(&s2, 14) && row(&s5, 17) >= row(&s2, 17));
    assert_eq!(row(&s2, 2), row(&lin, 2));
    assert_eq!(row(&s2, 29), row(&lin, 29));
    let f = render_fx(&g, UNORM, &flat, sharp(5), (32, 32));
    assert!(px4(&f).iter().all(|p| *p == [90, 120, 150, 255]));
}

#[test]
fn tiled_render_equals_the_single_texture_render_with_filters_and_adjustments() {
    let Some(g) = gpu() else { return };
    let src = buffer(150, 100, noisy);
    let a = ViewAdjust {
        sepia: true,
        contrast: 25,
        gamma_step: 2,
        ..ViewAdjust::default()
    };
    let variants = [
        Fx {
            adjust: a,
            ..Fx::default()
        },
        Fx {
            upscale: UpscaleFilter::Sharp,
            sharpen: 4,
            adjust: a,
            ..Fx::default()
        },
        Fx {
            upscale: UpscaleFilter::Nearest,
            ..Fx::default()
        },
    ];
    for fx in variants {
        // 확대(2배)로 그려 타일 경계가 보간·언샤프 영역에 걸리게 한다.
        let (w, h) = (300u32, 200u32);
        let mut tiled = ImageRenderer::new(&g.device, UNORM).with_tile_side(64);
        let mut whole = ImageRenderer::new(&g.device, UNORM);
        tiled.set_fx(fx);
        whole.set_fx(fx);
        let all = [-1.0, 1.0, 1.0, -1.0];
        let t = draw_with(&g, &mut tiled, &src, Orientation::Normal, (w, h), all);
        let o = draw_with(&g, &mut whole, &src, Orientation::Normal, (w, h), all);
        assert_eq!(tiled.resident_tiles(), 6);
        assert_eq!(t, o, "{fx:?}: 타일 경계가 한 장짜리와 같아야 한다");
    }
}

#[test]
fn ignoring_alpha_draws_opaque_straight_colors_and_the_file_pixels_stay_untouched() {
    let Some(g) = gpu() else { return };
    let src = buffer(2, 2, |x, _| [200, 100, 50, if x == 0 { 0 } else { 100 }]);
    let before = src.bytes.clone();
    let fx = Fx::from_options(&ViewOptions {
        alpha: AlphaMode::Ignore,
        ..ViewOptions::default()
    });
    assert!(fx.ignore_alpha);
    let out = render_fx(&g, UNORM, &src, fx, (2, 2));
    assert!(
        px4(&out).iter().all(|p| *p == [200, 100, 50, 255]),
        "{out:?}"
    );
    assert_eq!(src.bytes, before, "그리기가 원본 픽셀을 바꾸지 않는다");
    // 다른 모드는 알파를 그대로 쓴다.
    let plain = render_fx(&g, UNORM, &src, Fx::default(), (2, 2));
    assert_eq!(plain.get(3), Some(&0));
}

#[test]
fn changing_the_adjustment_recolours_without_uploading_again() {
    let Some(g) = gpu() else { return };
    let red = buffer(8, 8, |_, _| [200, 40, 40, 255]);
    let all = [-1.0, 1.0, 1.0, -1.0];
    let mut r = ImageRenderer::new(&g.device, UNORM);
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &red,
        false,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    let first = read_target(&g, &r, UNORM, (8, 8));
    assert_eq!(first.get(..4), Some(&[200, 40, 40, 255][..]));
    // 같은 번호에 다른 픽셀을 줘도(=다시 올리지 않으면) 원래 텍스처가 쓰인다: 필터만 바뀐다.
    let blue = buffer(8, 8, |_, _| [0, 0, 255, 255]);
    r.set_fx(fx_of(ViewAdjust {
        invert: true,
        ..ViewAdjust::default()
    }));
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &blue,
        false,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    let out = read_target(&g, &r, UNORM, (8, 8));
    assert_eq!(
        out.get(..4),
        Some(&[55, 215, 215, 255][..]),
        "원본 텍스처에 반전만 적용"
    );
    // 처리를 끄면 곧바로 원래 색.
    r.set_fx(Fx::default());
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &blue,
        false,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    assert_eq!(read_target(&g, &r, UNORM, (8, 8)), first);
}

#[test]
fn animation_frames_take_the_same_adjustment_in_place() {
    let Some(g) = gpu() else { return };
    let f1 = buffer(8, 8, |_, _| [255, 0, 0, 255]);
    let f2 = buffer(8, 8, |_, _| [0, 255, 0, 255]);
    let all = [-1.0, 1.0, 1.0, -1.0];
    let mut r = ImageRenderer::new(&g.device, UNORM);
    r.set_fx(fx_of(ViewAdjust {
        grayscale: true,
        ..ViewAdjust::default()
    }));
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &f1,
        false,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    let a = read_target(&g, &r, UNORM, (8, 8));
    r.prepare_image(
        &g.device,
        &g.queue,
        2,
        &f2,
        true,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    let b = read_target(&g, &r, UNORM, (8, 8));
    // 빨강 → 54, 초록 → 182(Rec.709), 두 프레임 모두 흑백.
    assert!(
        a[0].abs_diff(54) <= 1 && a[0] == a[1] && a[1] == a[2],
        "{a:?}"
    );
    assert!(
        b[0].abs_diff(182) <= 1 && b[0] == b[1] && b[1] == b[2],
        "{b:?}"
    );
}

#[test]
fn the_callback_carries_the_fx_from_the_view_options_to_the_pixels() {
    let Some(g) = gpu() else { return };
    let mut resources = CallbackResources::default();
    resources.insert(SlotPool::new(ImageRenderer::new(&g.device, UNORM)));
    let image = image_of(buffer(4, 4, |_, _| [10, 20, 30, 255]));
    let failure = UploadFailure::default();
    let mut cb = callback(1, image, &failure);
    cb.fx = Fx::from_options(&ViewOptions {
        adjust: ViewAdjust {
            invert: true,
            ..ViewAdjust::default()
        },
        ..ViewOptions::default()
    });
    prepare(&g, &mut resources, &cb);
    let pool = resources.get::<SlotPool>().unwrap();
    let out = read_target(&g, pool.get(0).unwrap(), UNORM, (4, 4));
    assert_eq!(out.get(..4), Some(&[245, 235, 225, 255][..]));
}

#[test]
fn fx_from_options_clamps_hostile_values_and_matches_the_uniform_layout() {
    let o = ViewOptions {
        adjust: ViewAdjust {
            brightness: i8::MAX,
            gamma_step: i8::MIN,
            ..ViewAdjust::default()
        },
        sharpen: 200,
        upscale: UpscaleFilter::Sharp,
        ..ViewOptions::default()
    };
    let fx = Fx::from_options(&o);
    let [f0, f1, f2] = fx.uniform();
    assert_eq!(f0, [0.0, 0.0, 0.0, 0.0]);
    assert!((f1[0] - 2.0).abs() < 1e-6 && (f1[1] - 1.0).abs() < 1e-6);
    assert_eq!((f2[0], f2[1], f2[2], f2[3]), (2.0, 2.5, 0.0, 1.0));
    assert_eq!(
        Fx::default().uniform()[2],
        [1.0, 0.5, 0.0, 0.0],
        "기본은 선형·보기 처리 꺼짐"
    );
}

/// P10(성능 지표): 보기 처리를 켠 프레임의 GPU 시간. 창 없이 3840×2160 오프스크린 대상에 600만 화소 원본 한 장을 그려
/// 제출 → 완료 대기까지를 잰다(화면 제시·vsync 없음). `cargo test -p tailview-ui --release p10 -- --ignored --nocapture`.
#[test]
#[ignore = "측정(성능 지표 P10): 수동 실행"]
fn p10_frame_time_with_adjustments_on() {
    let Some(g) = gpu() else { return };
    let src = buffer(3000, 2000, noisy);
    let (w, h) = (3840u32, 2160u32);
    let target = g.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: UNORM,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let all = ViewAdjust {
        invert: true,
        gamma_step: 3,
        sepia: true,
        brightness: 10,
        contrast: 20,
        saturation: 30,
        ..ViewAdjust::default()
    };
    let cases = [
        ("처리 없음(선형)", Fx::default()),
        ("보기 처리 전부", fx_of(all)),
        (
            "선명하게(4탭)",
            Fx {
                upscale: UpscaleFilter::Sharp,
                sharpen: 3,
                ..Fx::default()
            },
        ),
        (
            "선명하게 + 전부",
            Fx {
                upscale: UpscaleFilter::Sharp,
                sharpen: 3,
                adjust: all,
                ..Fx::default()
            },
        ),
        (
            "최근접",
            Fx {
                upscale: UpscaleFilter::Nearest,
                ..Fx::default()
            },
        ),
    ];
    for (name, fx) in cases {
        let mut r = ImageRenderer::new(&g.device, UNORM);
        r.set_fx(fx);
        r.upload(&g.device, &g.queue, 1, &src).unwrap();
        r.set_params(&g.queue, [-1.0, 1.0, 1.0, -1.0], Orientation::Normal);
        let mut ms = Vec::new();
        for i in 0..41 {
            let started = std::time::Instant::now();
            let mut enc = g
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..wgpu::RenderPassDescriptor::default()
                });
                assert!(r.draw(&mut pass));
            }
            g.queue.submit([enc.finish()]);
            g.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            if i > 0 {
                ms.push(started.elapsed().as_secs_f64() * 1000.0);
            }
        }
        ms.sort_by(f64::total_cmp);
        eprintln!(
            "P10 {name}: 중앙값 {:.2} ms, p95 {:.2} ms, 최대 {:.2} ms (n={})",
            ms[ms.len() / 2],
            ms[(ms.len() * 95).div_ceil(100) - 1],
            ms[ms.len() - 1],
            ms.len()
        );
    }
}
