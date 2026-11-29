//! 색 변환 시험(M11 B4). ICC는 전부 시험 안에서 moxcms가 직렬화한 합성 프로파일이다(파일 커밋 없음).

use super::*;
use crate::decode::testgen::{TiffSpec, tiff_bytes};
use crate::testutil::TempDir;
use crate::{DecodeOptions, Level, decode};

fn p3() -> Vec<u8> {
    ColorProfile::new_display_p3().encode().unwrap()
}
fn adobe() -> Vec<u8> {
    ColorProfile::new_adobe_rgb().encode().unwrap()
}
fn srgb_icc() -> Vec<u8> {
    ColorProfile::new_srgb().encode().unwrap()
}
fn gray22() -> Vec<u8> {
    ColorProfile::new_gray_with_gamma(2.2).encode().unwrap()
}

fn buf(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> PixelBuffer {
    let mut bytes = Vec::new();
    for y in 0..h {
        for x in 0..w {
            bytes.extend_from_slice(&f(x, y));
        }
    }
    PixelBuffer {
        format: PixelFormat::Rgba8,
        width: w,
        height: h,
        bytes,
    }
}

fn convert(b: &mut PixelBuffer, icc: Option<&[u8]>) -> Applied {
    convert_ch(b, icc, 4)
}

/// `channels` = 디코더가 알려 주는 원본 채널 수(1·2 회색, 3·4 컬러).
fn convert_ch(b: &mut PixelBuffer, icc: Option<&[u8]>, channels: usize) -> Applied {
    to_target(
        b,
        icc,
        channels,
        Transfer::Srgb,
        &ColorPolicy::default(),
        &CancelToken::default(),
    )
    .unwrap()
}

fn srgb_decode(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn srgb_encode(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let e = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (e * 255.0).round() as u8
}

/// 독립 참조: 선형 RGB → XYZ(D65) 행렬 → sRGB 선형 → 부호화(범위 밖은 자름).
fn reference(rgb: [u8; 3], lin: impl Fn(f64) -> f64, to_xyz: [[f64; 3]; 3]) -> [u8; 3] {
    const XYZ_TO_SRGB: [[f64; 3]; 3] = [
        [3.240_454_2, -1.537_138_5, -0.498_531_4],
        [-0.969_266, 1.876_010_8, 0.041_556],
        [0.055_643_4, -0.204_025_9, 1.057_225_2],
    ];
    let c = rgb.map(|v| lin(f64::from(v) / 255.0));
    let xyz: Vec<f64> = to_xyz
        .iter()
        .map(|r| r[0] * c[0] + r[1] * c[1] + r[2] * c[2])
        .collect();
    let out: Vec<u8> = XYZ_TO_SRGB
        .iter()
        .map(|r| srgb_encode(r[0] * xyz[0] + r[1] * xyz[1] + r[2] * xyz[2]))
        .collect();
    [out[0], out[1], out[2]]
}

const P3_TO_XYZ: [[f64; 3]; 3] = [
    [0.486_570_9, 0.265_667_7, 0.198_217_3],
    [0.228_974_6, 0.691_738_5, 0.079_286_9],
    [0.0, 0.045_113_4, 1.043_944_4],
];
const ADOBE_TO_XYZ: [[f64; 3]; 3] = [
    [0.576_730_9, 0.185_554, 0.188_185_2],
    [0.297_376_9, 0.627_349_1, 0.075_274_1],
    [0.027_034_3, 0.070_687_2, 0.991_108_5],
];

fn near(a: [u8; 3], b: [u8; 3], tol: u8) -> bool {
    a.iter().zip(&b).all(|(x, y)| x.abs_diff(*y) <= tol)
}

const SAMPLES: [[u8; 3]; 8] = [
    [200, 100, 50],
    [30, 160, 220],
    [128, 128, 128],
    [250, 240, 10],
    [10, 10, 10],
    [90, 200, 120],
    [255, 255, 255],
    [0, 0, 0],
];

#[test]
fn display_p3_converts_to_srgb_within_one_of_an_independent_reference() {
    // 표본이 gamut 안(sRGB로 표현 가능)인 색만 비교한다. 밖의 색은 자름(자른 값은 별도 시험).
    let mut b = buf(SAMPLES.len() as u32, 1, |x, _| {
        let s = SAMPLES.get(x as usize).copied().unwrap_or([0; 3]);
        [s[0], s[1], s[2], 77]
    });
    assert_eq!(convert(&mut b, Some(&p3())), Applied::Converted);
    for (i, s) in SAMPLES.iter().enumerate() {
        let got = b.rgba8_at(i as u32, 0).unwrap();
        let want = reference(*s, srgb_decode, P3_TO_XYZ);
        assert!(
            near([got[0], got[1], got[2]], want, 1),
            "{s:?}: {got:?} vs {want:?}"
        );
        assert_eq!(got[3], 77, "알파는 그대로");
    }
}

#[test]
fn adobe_rgb_converts_within_one_of_the_reference() {
    let lin = |v: f64| v.powf(563.0 / 256.0);
    let mut b = buf(SAMPLES.len() as u32, 1, |x, _| {
        let s = SAMPLES.get(x as usize).copied().unwrap_or([0; 3]);
        [s[0], s[1], s[2], 255]
    });
    assert_eq!(convert(&mut b, Some(&adobe())), Applied::Converted);
    for (i, s) in SAMPLES.iter().enumerate() {
        let got = b.rgba8_at(i as u32, 0).unwrap();
        let want = reference(*s, lin, ADOBE_TO_XYZ);
        assert!(
            near([got[0], got[1], got[2]], want, 1),
            "{s:?}: {got:?} vs {want:?}"
        );
    }
}

#[test]
fn out_of_gamut_p3_red_is_clipped_not_wrapped() {
    let mut b = buf(1, 1, |_, _| [255, 0, 0, 255]);
    convert(&mut b, Some(&p3()));
    let [r, g, bl, _] = b.rgba8_at(0, 0).unwrap();
    assert!(r >= 250 && g <= 5 && bl <= 5, "{r} {g} {bl}");
}

#[test]
fn a_srgb_profile_is_recognised_by_value_and_leaves_pixels_byte_identical() {
    let mut b = buf(64, 64, |x, y| {
        [(x * 4) as u8, (y * 4) as u8, (x * y) as u8, 200]
    });
    let before = b.bytes.clone();
    assert_eq!(convert(&mut b, Some(&srgb_icc())), Applied::SameAsTarget);
    assert_eq!(b.bytes, before, "sRGB 항등은 오차 0");
}

#[test]
fn a_gray_gamma_22_profile_converts_gray_pixels_and_keeps_alpha() {
    let mut b = buf(17, 1, |x, _| {
        let v = (x * 15) as u8;
        [v, v, v, 10 + x as u8]
    });
    assert_eq!(convert_ch(&mut b, Some(&gray22()), 1), Applied::Converted);
    for x in 0..17u32 {
        let v = f64::from((x * 15) as u8) / 255.0;
        let want = srgb_encode(v.powf(2.2));
        let [r, g, bl, a] = b.rgba8_at(x, 0).unwrap();
        assert!(
            near([r, g, bl], [want; 3], 1),
            "x={x}: {r} {g} {bl} vs {want}"
        );
        assert_eq!(a, 10 + x as u8);
    }
}

#[test]
fn off_mode_srgb_without_icc_and_hdr_leave_pixels_untouched() {
    let mut b = buf(8, 8, |x, y| [(x * 30) as u8, (y * 30) as u8, 9, 255]);
    let before = b.bytes.clone();
    let off = ColorPolicy {
        mode: ColorMode::Off,
        display: None,
    };
    let run = |b: &mut PixelBuffer, icc: Option<&[u8]>, t: Transfer, p: &ColorPolicy| {
        to_target(b, icc, 4, t, p, &CancelToken::default()).unwrap()
    };
    assert_eq!(
        run(&mut b, Some(&p3()), Transfer::Srgb, &off),
        Applied::Skipped
    );
    assert_eq!(
        run(&mut b, None, Transfer::Srgb, &ColorPolicy::default()),
        Applied::Skipped
    );
    for t in [Transfer::Pq, Transfer::Hlg, Transfer::Linear] {
        assert_eq!(
            run(&mut b, Some(&p3()), t, &ColorPolicy::default()),
            Applied::Skipped
        );
    }
    assert_eq!(b.bytes, before);
}

#[test]
fn a_large_image_is_converted_in_bands_exactly_like_one_whole_transform() {
    let (w, h) = (1000u32, 700u32); // 2.8 MB: 띠(1 MiB) 3개 이상
    let mut b = buf(w, h, |x, y| {
        [
            (x % 251) as u8,
            (y % 241) as u8,
            ((x + y) % 239) as u8,
            (x % 256) as u8,
        ]
    });
    let mut whole = b.bytes.clone();
    let src = ColorProfile::new_from_slice(&p3()).unwrap();
    let dst = ColorProfile::new_srgb();
    let exec = src
        .create_transform_8bit(
            Layout::Rgba,
            &dst,
            Layout::Rgba,
            TransformOptions::default(),
        )
        .unwrap();
    let input = whole.clone();
    exec.transform(&input, &mut whole).unwrap();
    assert_eq!(convert(&mut b, Some(&p3())), Applied::Converted);
    assert_eq!(b.bytes, whole);
}

#[test]
fn cancellation_stops_the_conversion_with_an_error() {
    let mut b = buf(1000, 700, |_, _| [10, 200, 30, 255]);
    let token = CancelToken::default();
    token.cancel();
    let r = to_target(
        &mut b,
        Some(&p3()),
        4,
        Transfer::Srgb,
        &ColorPolicy::default(),
        &token,
    );
    assert!(r.is_err());
}

#[test]
fn unsupported_inputs_fall_back_to_the_original_pixels() {
    let mut cmyk = p3();
    cmyk.get_mut(16..20).unwrap().copy_from_slice(b"CMYK");
    let mut lab = p3();
    lab.get_mut(16..20).unwrap().copy_from_slice(b"Lab ");
    for icc in [
        cmyk,
        lab,
        Vec::new(),
        vec![0u8],
        vec![0u8; 128],
        b"not an icc profile at all".to_vec(),
    ] {
        let mut b = buf(4, 4, |x, y| [(x * 60) as u8, (y * 60) as u8, 5, 255]);
        let before = b.bytes.clone();
        assert_eq!(
            convert(&mut b, Some(&icc)),
            Applied::Skipped,
            "{} bytes",
            icc.len()
        );
        assert_eq!(b.bytes, before);
    }
}

#[test]
fn an_oversized_icc_is_ignored() {
    let mut big = p3();
    big.resize(MAX_PROFILE_BYTES + 1, 0);
    let mut b = buf(2, 2, |_, _| [1, 2, 3, 4]);
    assert_eq!(convert(&mut b, Some(&big)), Applied::Skipped);
    assert_eq!(b.bytes, [1, 2, 3, 4].repeat(4));
}

/// 간단한 xorshift(외부 난수 의존 없음, 시드 고정).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn mutated_and_truncated_icc_never_panics_and_failures_keep_the_pixels() {
    let seeds = [p3(), adobe(), gray22(), srgb_icc()];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut converted = 0;
    let mut skipped = 0;
    for icc in &seeds {
        // 모든 접두 길이(잘림).
        for n in (0..icc.len()).step_by(7) {
            let mut b = buf(3, 3, |x, y| [(x * 80) as u8, (y * 80) as u8, 40, 255]);
            let before = b.bytes.clone();
            let r = convert(&mut b, icc.get(..n));
            if r == Applied::Skipped {
                assert_eq!(b.bytes, before, "실패하면 원본 그대로");
            }
        }
        // 무작위 바이트 변이 3,000건(머리·태그 표 쪽에 치우쳐서).
        for i in 0..750 {
            let mut m = icc.clone();
            let flips = 1 + (rng.next() % 6) as usize;
            for _ in 0..flips {
                let span = if i % 2 == 0 {
                    200.min(m.len())
                } else {
                    m.len()
                };
                let at = (rng.next() as usize) % span.max(1);
                if let Some(v) = m.get_mut(at) {
                    *v = rng.next() as u8;
                }
            }
            let mut b = buf(3, 3, |x, y| [(x * 80) as u8, (y * 80) as u8, 40, 255]);
            let before = b.bytes.clone();
            match convert(&mut b, Some(&m)) {
                Applied::Skipped => {
                    skipped += 1;
                    assert_eq!(b.bytes, before);
                }
                _ => converted += 1,
            }
        }
    }
    assert!(converted + skipped >= 3_000, "{converted} {skipped}");
}

#[test]
fn display_mode_converts_to_the_given_profile_and_falls_back_to_srgb_without_one() {
    let p3_arc: Arc<[u8]> = Arc::from(p3());
    let policy = ColorPolicy {
        mode: ColorMode::Display,
        display: Some(p3_arc),
    };
    // ICC 없는(sRGB) 이미지를 P3 화면용으로: sRGB(255,0,0)은 P3에서 (234,51,35) 근처로 내려간다.
    let mut b = buf(1, 1, |_, _| [255, 0, 0, 255]);
    let r = to_target(
        &mut b,
        None,
        4,
        Transfer::Srgb,
        &policy,
        &CancelToken::default(),
    )
    .unwrap();
    assert_eq!(r, Applied::Converted);
    let [rr, g, bl, _] = b.rgba8_at(0, 0).unwrap();
    assert!(rr < 250 && g > 30 && bl > 15, "{rr} {g} {bl}");
    // 프로파일이 없거나 깨졌으면 ICC 없는 이미지는 손대지 않는다.
    for display in [None, Some(Arc::<[u8]>::from(vec![1u8, 2, 3]))] {
        let policy = ColorPolicy {
            mode: ColorMode::Display,
            display,
        };
        let mut b = buf(1, 1, |_, _| [255, 0, 0, 255]);
        let r = to_target(
            &mut b,
            None,
            4,
            Transfer::Srgb,
            &policy,
            &CancelToken::default(),
        )
        .unwrap();
        assert_eq!(r, Applied::Skipped);
        assert_eq!(b.bytes, [255, 0, 0, 255]);
    }
}

#[test]
fn display_profile_files_are_validated_for_kind_size_and_content() {
    let dir = TempDir::new();
    assert!(load_display_profile(&dir.path().join("missing.icc")).is_none());
    assert!(load_display_profile(dir.path()).is_none(), "폴더");
    assert!(load_display_profile(&dir.write("empty.icc", b"")).is_none());
    assert!(load_display_profile(&dir.write("junk.icc", b"junk junk junk")).is_none());
    assert!(
        load_display_profile(&dir.write("gray.icc", &gray22())).is_none(),
        "RGB가 아님"
    );
    let mut cmyk = p3();
    cmyk.get_mut(16..20).unwrap().copy_from_slice(b"CMYK");
    assert!(load_display_profile(&dir.write("cmyk.icc", &cmyk)).is_none());
    let mut huge = p3();
    huge.resize(MAX_DISPLAY_PROFILE_BYTES as usize + 1, 0);
    assert!(
        load_display_profile(&dir.write("huge.icc", &huge)).is_none(),
        "크기 상한"
    );
    let ok = load_display_profile(&dir.write("p3.icc", &p3())).unwrap();
    assert_eq!(&ok[..], &p3()[..]);
}

fn tiff_with_icc(icc: Option<Vec<u8>>) -> Vec<u8> {
    let mut s = TiffSpec::rgb(8, 8);
    // 불투명 단색들: 변환 결과를 보기 쉽게.
    s.raw = [200u8, 100, 50].repeat(64);
    s.icc = icc;
    tiff_bytes(&s)
}

#[test]
fn decode_applies_the_conversion_once_and_drops_the_used_profile() {
    let bytes = tiff_with_icc(Some(p3()));
    let on = decode(&bytes, &DecodeOptions::default()).unwrap();
    let px = on.still().unwrap().rgba8_at(0, 0).unwrap();
    let want = reference([200, 100, 50], srgb_decode, P3_TO_XYZ);
    assert!(near([px[0], px[1], px[2]], want, 1), "{px:?} vs {want:?}");
    assert!(on.color.icc.is_none(), "쓴 프로파일은 버린다");
    // 끄면 원본 픽셀과 프로파일이 그대로.
    let off = DecodeOptions {
        color: ColorPolicy {
            mode: ColorMode::Off,
            display: None,
        },
        ..DecodeOptions::default()
    };
    let raw = decode(&bytes, &off).unwrap();
    assert_eq!(
        raw.still().unwrap().rgba8_at(0, 0),
        Some([200, 100, 50, 255])
    );
    assert!(raw.color.icc.is_some());
    // ICC 없는 파일은 두 모드가 같은 픽셀(변환 비용 0).
    let plain = tiff_with_icc(None);
    let a = decode(&plain, &DecodeOptions::default()).unwrap();
    let b = decode(&plain, &off).unwrap();
    assert_eq!(a.still(), b.still());
    // 같은 파일의 sRGB ICC는 픽셀을 바꾸지 않는다.
    let s = decode(&tiff_with_icc(Some(srgb_icc())), &DecodeOptions::default()).unwrap();
    assert_eq!(s.still().unwrap().rgba8_at(0, 0), Some([200, 100, 50, 255]));
    let _ = Level::Full;
}

#[test]
fn a_hostile_icc_inside_a_file_still_decodes_with_the_file_pixels() {
    let mut bad = p3();
    for v in bad.iter_mut().skip(128).step_by(3) {
        *v = 0xFF;
    }
    let img = decode(&tiff_with_icc(Some(bad)), &DecodeOptions::default()).unwrap();
    assert_eq!(
        img.still().unwrap().rgba8_at(0, 0),
        Some([200, 100, 50, 255])
    );
}

#[test]
fn a_display_profile_source_must_pass_validation_before_use() {
    struct Fixed(Option<Vec<u8>>);
    impl DisplayProfileSource for Fixed {
        fn current_profile(&self) -> Option<Vec<u8>> {
            self.0.clone()
        }
    }
    let ok = Fixed(Some(p3()));
    assert!(
        ok.current_profile()
            .is_some_and(|b| validate_display_profile(&b))
    );
    for bad in [
        Fixed(None),
        Fixed(Some(vec![1, 2, 3])),
        Fixed(Some(gray22())),
    ] {
        assert!(
            !bad.current_profile()
                .is_some_and(|b| validate_display_profile(&b))
        );
    }
}

fn tiff_gray_with_icc(icc: Option<Vec<u8>>) -> Vec<u8> {
    let mut s = TiffSpec::rgb(8, 8);
    s.spp = 1;
    s.photometric = 1;
    s.raw = vec![100u8; 64];
    s.icc = icc;
    tiff_bytes(&s)
}

#[test]
fn a_gray_profile_only_applies_to_gray_sources() {
    // 컬러 픽셀(채널 3·4)에 Gray 프로파일이 붙으면 건드리지 않는다(흑백이 되면 안 된다).
    for channels in [3, 4] {
        let mut b = buf(2, 2, |_, _| [200, 30, 60, 255]);
        assert_eq!(
            convert_ch(&mut b, Some(&gray22()), channels),
            Applied::Skipped
        );
        assert_eq!(b.rgba8_at(0, 0), Some([200, 30, 60, 255]));
    }
    // 파일 단위: RGB TIFF + Gray ICC는 불변, 회색 TIFF + Gray ICC는 변환.
    let rgb = decode(&tiff_with_icc(Some(gray22())), &DecodeOptions::default()).unwrap();
    assert_eq!(
        rgb.still().unwrap().rgba8_at(0, 0),
        Some([200, 100, 50, 255])
    );
    assert!(rgb.color.icc.is_some(), "못 쓴 프로파일은 남긴다");
    // 선형(감마 1.0) 회색: 100 → sRGB 약 170
    let linear_gray = ColorProfile::new_gray_with_gamma(1.0).encode().unwrap();
    let gray = decode(
        &tiff_gray_with_icc(Some(linear_gray)),
        &DecodeOptions::default(),
    )
    .unwrap();
    let [r, g, b, _] = gray.still().unwrap().rgba8_at(0, 0).unwrap();
    assert!(r == g && g == b && r > 150, "{r} {g} {b}");
    // RGB 프로파일 + 회색 원본은 지금처럼 변환(회색 → 회색 계열, 오류 아님).
    let g_p3 = decode(&tiff_gray_with_icc(Some(p3())), &DecodeOptions::default()).unwrap();
    assert!(g_p3.color.icc.is_none());
}

#[test]
fn display_mode_treats_an_unusable_icc_as_srgb() {
    let policy = ColorPolicy {
        mode: ColorMode::Display,
        display: Some(Arc::from(p3())),
    };
    let run = |icc: Option<&[u8]>, channels: usize| {
        let mut b = buf(2, 2, |_, _| [255, 30, 60, 255]);
        let r = to_target(
            &mut b,
            icc,
            channels,
            Transfer::Srgb,
            &policy,
            &CancelToken::default(),
        )
        .unwrap();
        (r, b.bytes)
    };
    let (plain_applied, plain) = run(None, 4);
    assert_eq!(plain_applied, Applied::Converted);
    assert_ne!(
        plain,
        [255, 30, 60, 255].repeat(4),
        "모니터 변환이 걸려야 시험이 의미 있다"
    );
    let mut cmyk = p3();
    cmyk.get_mut(16..20).unwrap().copy_from_slice(b"CMYK");
    let mut lab = p3();
    lab.get_mut(16..20).unwrap().copy_from_slice(b"Lab ");
    for (icc, ch) in [
        (cmyk, 4),
        (lab, 4),
        (vec![1u8, 2, 3], 4),
        (gray22(), 4), // 채널 불일치
    ] {
        let (_, got) = run(Some(&icc), ch);
        assert_eq!(got, plain, "ICC 없는 이미지와 같은 출력이어야 한다");
    }
}

#[cfg(unix)]
#[test]
fn a_fifo_display_profile_path_does_not_block() {
    let dir = TempDir::new();
    let fifo = dir.path().join("p.icc");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    if !made.is_ok_and(|s| s.success()) {
        return; // mkfifo 없음: 건너뜀
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(load_display_profile(&fifo));
    });
    let got = rx.recv_timeout(std::time::Duration::from_secs(5));
    assert!(matches!(got, Ok(None)), "FIFO는 열지 않고 거절해야 한다");
}
