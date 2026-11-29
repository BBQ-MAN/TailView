//! M9b: PSD·PSB(자체 병합 이미지 리더), JPEG 2000, JPEG XL, JPEG XR와 그 적대적 입력.

use super::testgen::*;
use super::testgen_m9b::*;
use super::*;
use crate::service::HEADER_PEEK;
use crate::testutil::*;

fn opts() -> DecodeOptions {
    DecodeOptions::default()
}

fn dec(bytes: &[u8]) -> DecodedImage {
    decode(bytes, &opts()).unwrap()
}

fn px(img: &DecodedImage, x: u32, y: u32) -> [u8; 4] {
    img.still().and_then(|p| p.rgba8_at(x, y)).unwrap()
}

fn near(a: [u8; 4], b: [u8; 4], tol: i32) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| (i32::from(*x) - i32::from(*y)).abs() <= tol)
}

fn kind_of(bytes: Vec<u8>) -> ErrorKind {
    limited(move || decode(&bytes, &DecodeOptions::default()))
        .unwrap_err()
        .kind
}

fn lim() -> Limits {
    Limits::default()
}

fn open_err(bytes: &[u8], f: Format, whole: bool) -> ErrorKind {
    open(bytes, f, &lim(), whole)
        .err()
        .expect("open이 거부해야 한다")
        .kind
}

/// 의존 크레이트가 패닉하면 `catch_unwind`가 `Internal`로 바꾼다: 안전망이 일한 것이므로 시험은 그것도 실패로 본다.
fn assert_no_panic<T>(r: Result<T, ViewerError>, what: &str, n: usize) {
    if let Err(e) = r {
        assert_ne!(
            e.kind,
            ErrorKind::Internal,
            "{what} 입력 #{n}에서 디코더가 패닉했다: {}",
            e.detail
        );
    }
}

fn all_prefixes_never_panic(good: &[u8]) {
    let all: Vec<Vec<u8>> = (0..good.len()).map(|n| good[..n].to_vec()).collect();
    limited(move || {
        for (n, t) in all.iter().enumerate() {
            assert_no_panic(decode(t, &DecodeOptions::default()), "decode", n);
            assert_no_panic(ImageDecoder.probe(t, &Limits::default()), "probe", n);
        }
    });
}

fn mutations_never_panic(good: &[u8], seed: u64, n: usize) {
    let mut rng = Lcg(seed);
    let muts: Vec<Vec<u8>> = (0..n)
        .map(|_| {
            let mut m = good.to_vec();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(m.len());
                m[i] = rng.next() as u8;
            }
            m
        })
        .collect();
    limited(move || {
        for (n, m) in muts.iter().enumerate() {
            assert_no_panic(decode(m, &DecodeOptions::default()), "decode", n);
        }
    });
}

// ---- PSD·PSB -----------------------------------------------------------------------------

/// 채널 c, 위치 (x, y)의 8비트 값: 서로 달라서 채널 섞임을 잡는다.
fn val(c: u16, x: u32, y: u32) -> u8 {
    (c as u32 * 60 + x * 11 + y * 29 + 5) as u8
}

fn rgb_spec(w: u32, h: u32) -> PsdSpec {
    PsdSpec::new(3, 8, 3, w, h, planes8(w, h, 3, val))
}

#[test]
fn psd_rgb8_raw_decodes_channel_planes_in_place() {
    let img = dec(&psd_bytes(&rgb_spec(5, 3)));
    assert_eq!((img.width, img.height), (5, 3));
    for (x, y) in [(0, 0), (4, 0), (2, 1), (4, 2)] {
        assert_eq!(
            px(&img, x, y),
            [val(0, x, y), val(1, x, y), val(2, x, y), 255]
        );
    }
}

#[test]
fn psd_every_compression_gives_the_same_pixels() {
    let want = dec(&psd_bytes(&rgb_spec(7, 4)));
    for comp in [1u16, 2, 3] {
        let mut s = rgb_spec(7, 4);
        s.compression = comp;
        let img = dec(&psd_bytes(&s));
        assert_eq!(img.still(), want.still(), "compression {comp}");
    }
}

#[test]
fn psd_rle_handles_repeat_runs() {
    // 줄 하나: 같은 값 6개를 반복 런(0xFB = -5 → 6번)으로.
    let mut s = PsdSpec::new(1, 8, 1, 6, 1, vec![9; 6]);
    s.compression = 1;
    let mut f = psd_header(&s);
    f.extend_from_slice(&[0; 4]); // 색 모드 자료 길이
    f.extend_from_slice(&[0; 4]); // 리소스 길이
    f.extend_from_slice(&[0; 4]); // 레이어 구역 길이
    f.extend_from_slice(&[0, 1]); // RLE
    f.extend_from_slice(&[0, 2]); // 줄 길이 2
    f.extend_from_slice(&[0xFB, 9]);
    let img = dec(&f);
    assert_eq!(px(&img, 5, 0), [9, 9, 9, 255]);
}

#[test]
fn psb_version_2_uses_wide_length_fields() {
    for comp in [0u16, 1, 3] {
        let mut s = rgb_spec(6, 3);
        s.psb = true;
        s.compression = comp;
        let img = dec(&psd_bytes(&s));
        assert_eq!(
            px(&img, 5, 2),
            [val(0, 5, 2), val(1, 5, 2), val(2, 5, 2), 255]
        );
    }
}

#[test]
fn psd_gray_and_gray16_and_duotone() {
    let g = PsdSpec::new(1, 8, 1, 4, 2, planes8(4, 2, 1, val));
    let img = dec(&psd_bytes(&g));
    let g = val(0, 3, 1);
    assert_eq!(px(&img, 3, 1), [g, g, g, 255]);
    // 16비트: 윗바이트가 8비트 값.
    let mut p16 = Vec::new();
    for y in 0..2u32 {
        for x in 0..4u32 {
            p16.extend_from_slice(&u16::from_be_bytes([val(0, x, y), 7]).to_be_bytes());
        }
    }
    let img16 = dec(&psd_bytes(&PsdSpec::new(1, 16, 1, 4, 2, p16.clone())));
    assert_eq!(px(&img16, 2, 1)[0], val(0, 2, 1));
    // 듀오톤(8)은 회색으로 본다.
    let mut d = PsdSpec::new(8, 8, 1, 4, 2, planes8(4, 2, 1, val));
    d.color_data = vec![1, 2, 3];
    assert_eq!(px(&dec(&psd_bytes(&d)), 3, 1)[0], val(0, 3, 1));
    for comp in [1u16, 3] {
        let mut z = PsdSpec::new(1, 16, 1, 4, 2, p16.clone());
        z.compression = comp;
        assert_eq!(px(&dec(&psd_bytes(&z)), 2, 1)[0], val(0, 2, 1), "{comp}");
    }
}

#[test]
fn psd_rgb16_keeps_the_high_byte_and_alpha_follows_the_layer_count() {
    let mut p = Vec::new();
    for c in 0..4u16 {
        for y in 0..2u32 {
            for x in 0..3u32 {
                p.extend_from_slice(&[val(c, x, y), 0xAB]);
            }
        }
    }
    let mut s = PsdSpec::new(3, 16, 4, 3, 2, p);
    s.layer_count = Some(-1); // 첫 알파가 투명도
    let img = dec(&psd_bytes(&s));
    assert_eq!(
        px(&img, 2, 1),
        [val(0, 2, 1), val(1, 2, 1), val(2, 2, 1), val(3, 2, 1)]
    );
    // 레이어 수가 양수면 넷째 채널은 저장한 선택 영역일 수 있어 투명도로 쓰지 않는다.
    s.layer_count = Some(2);
    assert_eq!(px(&dec(&psd_bytes(&s)), 2, 1)[3], 255);
    // 레이어 구역이 비면(평면 이미지) 넷째 채널은 알파다.
    s.layer_count = None;
    assert_eq!(px(&dec(&psd_bytes(&s)), 2, 1)[3], val(3, 2, 1));
}

#[test]
fn psd_cmyk_is_stored_inverted_and_lab_and_indexed_and_bitmap_convert() {
    // CMYK(저장값은 255 = 잉크 없음): C=M=Y=255, K=255 → 흰색. K=0 → 검정. C=0(시안 100%) → (0, 255, 255)에 가깝다.
    let cmyk = |c: u8, m: u8, y: u8, k: u8| {
        let s = PsdSpec::new(4, 8, 4, 1, 1, vec![c, m, y, k]);
        px(&dec(&psd_bytes(&s)), 0, 0)
    };
    assert_eq!(cmyk(255, 255, 255, 255), [255, 255, 255, 255]);
    assert_eq!(cmyk(255, 255, 255, 0), [0, 0, 0, 255]);
    assert_eq!(cmyk(0, 255, 255, 255), [0, 255, 255, 255]);
    // 16비트 CMYK도 같다(윗바이트).
    let s = PsdSpec::new(4, 16, 4, 1, 1, vec![255, 0, 255, 0, 255, 0, 255, 0]);
    assert_eq!(px(&dec(&psd_bytes(&s)), 0, 0), [255, 255, 255, 255]);
    // Lab: L=100(255), a=b=0(128) → 흰색에 가깝고, L=0 → 검정, L=50 → 중간 회색.
    let lab = |l: u8, a: u8, b: u8| {
        let s = PsdSpec::new(9, 8, 3, 1, 1, vec![l, a, b]);
        px(&dec(&psd_bytes(&s)), 0, 0)
    };
    assert!(near(lab(255, 128, 128), [255, 255, 255, 255], 2));
    assert_eq!(lab(0, 128, 128), [0, 0, 0, 255]);
    let mid = lab(128, 128, 128);
    assert!(near(mid, [119, 119, 119, 255], 4), "{mid:?}");
    // 색이 있는 Lab: a가 +면 붉은 쪽.
    let red = lab(140, 200, 160);
    assert!(red[0] > red[2] && red[0] > red[1], "{red:?}");
    // 색인: 팔레트는 R 256 + G 256 + B 256.
    let mut pal = vec![0u8; 768];
    pal[1] = 10;
    pal[256 + 1] = 20;
    pal[512 + 1] = 30;
    let mut s = PsdSpec::new(2, 8, 1, 2, 1, vec![0, 1]);
    s.color_data = pal;
    let img = dec(&psd_bytes(&s));
    assert_eq!(px(&img, 1, 0), [10, 20, 30, 255]);
    assert_eq!(px(&img, 0, 0), [0, 0, 0, 255]);
    // 비트맵: 1 = 검정, 줄 바이트는 올림.
    let s = PsdSpec::new(0, 1, 1, 10, 2, vec![0b1010_0000, 0b0100_0000, 0xFF, 0xC0]);
    let img = dec(&psd_bytes(&s));
    assert_eq!(px(&img, 0, 0), [0, 0, 0, 255]);
    assert_eq!(px(&img, 1, 0), [255, 255, 255, 255]);
    assert_eq!(px(&img, 8, 0), [255, 255, 255, 255]);
    assert_eq!(px(&img, 9, 0), [0, 0, 0, 255]);
    assert_eq!(px(&img, 9, 1), [0, 0, 0, 255]);
    assert_eq!(px(&img, 7, 1), [0, 0, 0, 255]);
}

fn f32_planes(vals: &[[f32; 3]]) -> Vec<u8> {
    let mut v = Vec::new();
    for c in 0..3 {
        for p in vals {
            v.extend_from_slice(&p[c].to_be_bytes());
        }
    }
    v
}

#[test]
fn psd_32_bit_float_goes_through_the_tone_mapper() {
    let vals = [
        [0.0, 0.5, 1.0],
        [0.18, 4.0, 100.0],
        [-1.0, f32::NAN, f32::INFINITY],
    ];
    for comp in [0u16, 1, 2, 3] {
        let mut s = PsdSpec::new(3, 32, 3, 3, 1, f32_planes(&vals));
        s.compression = comp;
        let img = dec(&psd_bytes(&s));
        for (x, v) in vals.iter().enumerate() {
            let want = [
                crate::tonemap::to_srgb8(v[0], crate::tonemap::DEFAULT_EXPOSURE),
                crate::tonemap::to_srgb8(v[1], crate::tonemap::DEFAULT_EXPOSURE),
                crate::tonemap::to_srgb8(v[2], crate::tonemap::DEFAULT_EXPOSURE),
                255,
            ];
            assert_eq!(px(&img, x as u32, 0), want, "compression {comp} x {x}");
        }
    }
    // 골든(tonemap 식의 값): 선형 0 → 0, 0.18(중간 회색) → 118, 0.5 → 188, 1.0 → 240(어깨), 4.0 → 253, 8 이상·무한대 → 255.
    let s = PsdSpec::new(
        3,
        32,
        3,
        3,
        1,
        f32_planes(&[
            [0.0, 0.18, 0.5],
            [1.0, 4.0, 8.0],
            [-1.0, f32::NAN, f32::INFINITY],
        ]),
    );
    let img = dec(&psd_bytes(&s));
    assert_eq!(px(&img, 0, 0), [0, 118, 188, 255]);
    assert_eq!(px(&img, 1, 0), [240, 253, 255, 255]);
    assert_eq!(
        px(&img, 2, 0),
        [0, 0, 255, 255],
        "음수·NaN은 0, 무한대는 흰색"
    );
}

#[test]
fn psd_gray_32_bit_float_replicates_the_channel() {
    let mut p = Vec::new();
    for v in [0.5f32, 2.0] {
        p.extend_from_slice(&v.to_be_bytes());
    }
    let img = dec(&psd_bytes(&PsdSpec::new(1, 32, 1, 2, 1, p)));
    let a = px(&img, 0, 0);
    assert_eq!(a[0], a[1]);
    assert_eq!(a[1], a[2]);
    assert!(px(&img, 1, 0)[0] > a[0]);
}

#[test]
fn psd_icc_resource_is_extracted_within_the_limit() {
    let mut s = rgb_spec(2, 2);
    s.icc = Some((0..200u8).collect());
    let img = dec(&psd_bytes(&s));
    assert_eq!(
        img.color.icc.as_deref(),
        Some(&(0..200u8).collect::<Vec<_>>()[..])
    );
    // 상한 초과는 무시한다(sRGB로).
    let mut o = opts();
    o.limits = Limits::default().lower_max_icc_bytes(100);
    let img = decode(&psd_bytes(&s), &o).unwrap();
    assert!(img.color.icc.is_none());
    // 홀수 길이(채움 바이트)에서도 다음 블록 경계가 맞다.
    s.icc = Some(vec![7; 33]);
    assert_eq!(
        dec(&psd_bytes(&s)).color.icc.as_deref().map(<[u8]>::len),
        Some(33)
    );
}

#[test]
fn psd_probe_needs_only_the_26_byte_header_and_reports_the_size() {
    let f = psd_bytes(&rgb_spec(40, 30));
    let info = ImageDecoder.probe(&f[..26], &lim()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height),
        (Format::Psd, 40, 30)
    );
    assert!(!info.wide && !info.float);
    assert_eq!(info.native_bytes, 40 * 30 * 3);
    let mut s32 = PsdSpec::new(3, 32, 3, 4, 4, vec![0; 4 * 4 * 12]);
    s32.psb = true;
    let info = ImageDecoder.probe(&psd_bytes(&s32)[..26], &lim()).unwrap();
    assert!(info.float);
    // 64 KiB 머리 창으로도 같다.
    let big = psd_bytes(&rgb_spec(300, 300));
    let info = ImageDecoder
        .probe(&big[..HEADER_PEEK.min(big.len())], &lim())
        .unwrap();
    assert_eq!((info.width, info.height), (300, 300));
}

#[test]
fn psd_is_recognised_by_content_not_by_extension_and_has_no_false_positives() {
    assert_eq!(guess(&psd_bytes(&rgb_spec(2, 2))).unwrap(), Format::Psd);
    assert!(guess(b"8BPX\0\x01").is_err());
    assert!(guess(b"8BP").is_err());
    // 버전 칸이 1·2가 아니면 PSD가 아니다.
    let mut f = psd_bytes(&rgb_spec(2, 2));
    f[5] = 3;
    assert!(decode(&f, &opts()).is_err());
}

#[test]
fn psd_rejects_bad_headers_before_any_allocation() {
    let good = rgb_spec(4, 4);
    let with = |f: &dyn Fn(&mut Vec<u8>)| {
        let mut v = psd_bytes(&good);
        f(&mut v);
        v
    };
    // 채널 수: 0, 57, 65535.
    for ch in [0u16, 57, 65535] {
        let v = with(&|v| v[12..14].copy_from_slice(&ch.to_be_bytes()));
        assert_eq!(
            open_err(&v, Format::Psd, false),
            ErrorKind::Corrupt,
            "channels {ch}"
        );
    }
    // 크기: 0, PSD 30,000 초과, u32::MAX, 곱셈 넘침(둘 다 큼).
    for (w, h) in [
        (0u32, 4u32),
        (4, 0),
        (30_001, 4),
        (4, 30_001),
        (u32::MAX, 4),
        (u32::MAX, u32::MAX),
    ] {
        let v = with(&|v| {
            v[14..18].copy_from_slice(&h.to_be_bytes());
            v[18..22].copy_from_slice(&w.to_be_bytes());
        });
        let k = open_err(&v, Format::Psd, false);
        assert!(
            matches!(k, ErrorKind::Corrupt | ErrorKind::TooLarge),
            "{w}x{h} {k:?}"
        );
        let k = open_err(&v, Format::Psd, true);
        assert!(
            matches!(k, ErrorKind::Corrupt | ErrorKind::TooLarge),
            "{w}x{h} {k:?}"
        );
    }
    // 깊이·모드 조합.
    for (depth, mode) in [
        (7u16, 3u16),
        (0, 3),
        (24, 3),
        (8, 0),
        (16, 2),
        (32, 4),
        (32, 9),
        (8, 7),
        (8, 5),
        (8, 99),
    ] {
        let v = with(&|v| {
            v[22..24].copy_from_slice(&depth.to_be_bytes());
            v[24..26].copy_from_slice(&mode.to_be_bytes());
        });
        let k = open_err(&v, Format::Psd, false);
        assert!(
            matches!(k, ErrorKind::Corrupt | ErrorKind::UnsupportedFormat),
            "{depth}/{mode} {k:?}"
        );
    }
    // 채널 수가 모드에 모자란다(RGB인데 2채널).
    let v = with(&|v| v[12..14].copy_from_slice(&2u16.to_be_bytes()));
    assert_eq!(open_err(&v, Format::Psd, false), ErrorKind::Corrupt);
    // PSB는 300,000까지.
    let mut big = rgb_spec(2, 2);
    big.psb = true;
    let mut v = psd_bytes(&big);
    v[18..22].copy_from_slice(&300_000u32.to_be_bytes());
    assert!(
        open(&v, Format::Psd, &lim(), false).is_ok(),
        "머리 크기 상한 안(한계는 plan이 건다)"
    );
    v[18..22].copy_from_slice(&300_001u32.to_be_bytes());
    assert_eq!(open_err(&v, Format::Psd, false), ErrorKind::Corrupt);
}

#[test]
fn psd_section_lengths_larger_than_the_file_are_corrupt_and_only_skipped() {
    let base = psd_bytes(&rgb_spec(4, 4));
    // 색 모드 자료·리소스·레이어 구역 길이 칸을 파일보다 크게.
    for at in [26usize, 30, 34] {
        for huge in [u32::MAX, 0x8000_0000, 1 << 20] {
            let mut v = base.clone();
            v[at..at + 4].copy_from_slice(&huge.to_be_bytes());
            assert_eq!(kind_of(v), ErrorKind::Corrupt, "at {at} {huge:#x}");
        }
    }
    // PSB 레이어 구역 길이 8바이트 칸이 u64::MAX.
    let mut s = rgb_spec(4, 4);
    s.psb = true;
    let mut v = psd_bytes(&s);
    v[34..42].copy_from_slice(&u64::MAX.to_be_bytes());
    assert_eq!(kind_of(v), ErrorKind::Corrupt);
    // 색인 모드인데 색 모드 자료가 768이 아니다.
    let mut ix = PsdSpec::new(2, 8, 1, 2, 1, vec![0, 1]);
    ix.color_data = vec![0; 767];
    assert_eq!(kind_of(psd_bytes(&ix)), ErrorKind::Corrupt);
    // 큰 구역을 건너뛰어도 그 내용은 읽지 않는다: 유효한 큰 리소스(1 MiB 쓰레기) 뒤의 이미지가 열린다.
    let mut s = rgb_spec(3, 3);
    s.icc = Some(vec![0x55; 1 << 20]);
    let img = dec(&psd_bytes(&s));
    assert_eq!(px(&img, 2, 2)[0], val(0, 2, 2));
    // 1 MiB는 ICC 상한(4 MiB) 안이라 그대로 읽힌다.
    assert_eq!(img.color.icc.as_deref().map(<[u8]>::len), Some(1 << 20));
}

#[test]
fn psd_data_shorter_than_declared_is_refused_before_the_buffers() {
    // 20000x20000 RGB를 선언하고 데이터는 몇 바이트: 원본·RLE·ZIP 모두 `open`이 거부한다(버퍼 전).
    for comp in [0u16, 1, 2, 3] {
        let mut s = PsdSpec::new(3, 8, 3, 20_000, 20_000, vec![1, 2, 3, 4]);
        s.compression = comp;
        let mut v = psd_header(&s);
        v.extend_from_slice(&[0; 12]); // 세 구역 길이 0
        v.extend_from_slice(&comp.to_be_bytes());
        v.extend_from_slice(&[0x78, 0x9c, 3, 0, 0, 0, 0, 1]);
        assert_eq!(
            open_err(&v, Format::Psd, true),
            ErrorKind::Corrupt,
            "compression {comp}"
        );
        assert!(
            open(&v, Format::Psd, &lim(), false).is_ok(),
            "머리만 읽는 probe는 통과"
        );
    }
}

#[test]
fn psd_rle_bombs_and_bad_row_tables_are_refused() {
    // 줄 길이 표가 파일보다 크다(채널 3 × 높이 1000 × 2바이트 표가 들어갈 자리가 없다).
    let mut s = PsdSpec::new(3, 8, 3, 8, 1000, vec![0; 8 * 1000 * 3]);
    s.compression = 1;
    let mut v = psd_header(&s);
    v.extend_from_slice(&[0; 12]);
    v.extend_from_slice(&[0, 1, 0, 2, 0, 2]);
    assert_eq!(open_err(&v, Format::Psd, true), ErrorKind::Corrupt);
    // 줄 하나가 선언 줄 바이트의 두 배를 넘는다.
    let mut s = rgb_spec(4, 1);
    s.compression = 1;
    let mut v = psd_bytes(&s);
    let at = v.len() - (3 * 2 + 3 * 5); // 표 시작: 채널 3 × u16, 데이터 3 × 5바이트
    v[at..at + 2].copy_from_slice(&60_000u16.to_be_bytes());
    assert_eq!(open_err(&v, Format::Psd, true), ErrorKind::Corrupt);
    // 줄 길이 합이 데이터보다 크다(각각은 작다).
    let mut s = rgb_spec(4, 1);
    s.compression = 1;
    let mut v = psd_bytes(&s);
    let at = v.len() - (3 * 2 + 3 * 5);
    for i in 0..3 {
        v[at + i * 2..at + i * 2 + 2].copy_from_slice(&6u16.to_be_bytes());
    }
    assert_eq!(open_err(&v, Format::Psd, true), ErrorKind::Corrupt);
    // 풀린 출력은 선언 크기로 고정: 반복 런이 줄을 넘어도 줄 밖으로 쓰지 않고 정상 종료한다.
    let mut f = PsdSpec::new(1, 8, 1, 4, 1, vec![0; 4]);
    f.compression = 1;
    let mut v = psd_header(&f);
    v.extend_from_slice(&[0; 12]);
    v.extend_from_slice(&[0, 1, 0, 2, 0x81, 9]); // 런 128개(= 줄보다 길다)
    let img = dec(&v);
    assert_eq!(px(&img, 3, 0)[0], 9);
}

#[test]
fn psd_zip_streams_longer_than_declared_are_not_inflated_further() {
    // 압축 폭탄: 선언 4x4 RGB 평면(48바이트)에 대해 zlib이 1 MiB 0을 낸다 → 선언 크기만 읽고 끝(오류 없이 정상).
    let mut s = rgb_spec(4, 4);
    s.compression = 2;
    let mut v = psd_header(&s);
    v.extend_from_slice(&[0; 12]);
    v.extend_from_slice(&2u16.to_be_bytes());
    v.extend_from_slice(&zlib(&vec![0u8; 1 << 20]));
    let img = dec(&v);
    assert_eq!(px(&img, 3, 3), [0, 0, 0, 255]);
    // 손상된 zlib.
    let mut v2 = psd_header(&s);
    v2.extend_from_slice(&[0; 12]);
    v2.extend_from_slice(&2u16.to_be_bytes());
    v2.extend_from_slice(&[0x78, 0x9c, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
    assert_eq!(kind_of(v2), ErrorKind::Corrupt);
}

#[test]
fn psd_unknown_compression_and_truncation_are_corrupt() {
    for comp in [4u16, 255, 0xFFFF] {
        let mut v = psd_bytes(&rgb_spec(2, 2));
        let at = v.len() - 12 - 2;
        v[at..at + 2].copy_from_slice(&comp.to_be_bytes());
        assert_eq!(kind_of(v), ErrorKind::Corrupt, "{comp}");
    }
    let good = psd_bytes(&rgb_spec(2, 2));
    assert_eq!(kind_of(good[..good.len() - 1].to_vec()), ErrorKind::Corrupt);
}

#[test]
fn psd_prefix_truncation_and_mutations_never_panic() {
    for comp in [0u16, 1, 2, 3] {
        let mut s = rgb_spec(6, 4);
        s.compression = comp;
        s.icc = Some(vec![3; 40]);
        s.layer_count = Some(-1);
        let f = psd_bytes(&s);
        all_prefixes_never_panic(&f);
        mutations_never_panic(&f, 0xC0FFEE + u64::from(comp), 300);
    }
}

#[test]
fn psd_small_decode_budget_reaches_the_screen_level_without_failing() {
    // 큰 PSD도 plan 상한 안에서 열린다(축소 경로).
    let s = PsdSpec::new(3, 8, 3, 64, 64, planes8(64, 64, 3, val));
    let mut o = opts();
    o.level = Level::Screen;
    o.screen_max_side = 16;
    let img = decode(&psd_bytes(&s), &o).unwrap();
    assert_eq!((img.width, img.height), (16, 16));
    assert_eq!((img.source_width, img.source_height), (64, 64));
}

/// 100 MP급 합성 PSD의 `PsdDecoder::read_image`만 잰다(D-150). 평소엔 건너뛴다:
/// `cargo test --release -p tailview-core psd_read_image_speed -- --ignored --nocapture`. 시간은 출력만 하고 단언하지 않는다.
#[test]
#[ignore = "속도 측정(보고용, 출력만)"]
fn psd_read_image_speed() {
    use image::ImageDecoder as _;
    // (이름, 모드, 깊이, 채널, 압축)
    let cases = [
        ("RGB8 raw", 3u16, 8u16, 3u16, 0u16),
        ("RGB8 RLE", 3, 8, 3, 1),
        ("RGBA8 raw", 3, 8, 4, 0),
        ("RGB16 raw", 3, 16, 3, 0),
        ("CMYK8 raw", 4, 8, 4, 0),
    ];
    let (w, h) = (10_000u32, 10_000u32);
    for (name, mode, depth, ch, comp) in cases {
        let rb = w as usize * usize::from(depth) / 8;
        let planar: Vec<u8> = (0..rb * h as usize * usize::from(ch))
            .map(|i| ((i / 7) ^ (i >> 9)) as u8)
            .collect();
        let mut s = PsdSpec::new(mode, depth, ch, w, h, planar);
        s.compression = comp;
        if ch > mode_channels(mode) {
            s.layer_count = Some(-1);
        }
        let file = psd_bytes(&s);
        drop(s);
        let mut times = Vec::new();
        for _ in 0..3 {
            let d = psd::PsdDecoder::new(&file, 4 << 20, true).unwrap();
            let mut buf = vec![0u8; usize::try_from(d.total_bytes()).unwrap()];
            let t = std::time::Instant::now();
            d.read_image(&mut buf).unwrap();
            times.push(t.elapsed().as_millis());
        }
        println!("PSD 100MP {name}: {times:?} ms");
    }
}

fn mode_channels(mode: u16) -> u16 {
    if mode == 4 { 4 } else { 3 }
}

// ---- 투명도: Photoshop 흰 매트, 별색·저장 채널(평가 M1, D-170) ---------------------------------------

/// 알파 식별자 리소스(1053): 알파 채널마다 4바이트 ID. Photoshop의 투명도 채널은 ID 0이다.
fn alpha_ids(ids: &[u32]) -> Vec<u8> {
    ids.iter().flat_map(|i| i.to_be_bytes()).collect()
}

/// 버전 정보 리소스(1057): 버전 1, 실제 병합 자료 있음, 만든 프로그램 이름(UTF-16BE, 길이는 글자 수), 읽는 프로그램 이름, 파일 버전.
fn version_info(writer: &str) -> Vec<u8> {
    let name = |s: &str| {
        let mut v = u32::try_from(s.encode_utf16().count())
            .unwrap()
            .to_be_bytes()
            .to_vec();
        v.extend(s.encode_utf16().flat_map(u16::to_be_bytes));
        v
    };
    let mut d = vec![0, 0, 0, 1, 1];
    d.extend(name(writer));
    d.extend(name(writer));
    d.extend([0, 0, 0, 1]);
    d
}

/// 표시 정보 리소스(1077): 버전 1 + 채널마다 13바이트(색 공간 2, 색 8, 불투명도 2, 종류 1: 0 선택·1 보호·2 별색).
fn display_info(kinds: &[u8]) -> Vec<u8> {
    let mut d = vec![0, 0, 0, 1];
    for k in kinds {
        d.extend([0u8; 12]);
        d.push(*k);
    }
    d
}

fn rgba_spec(depth: u16, planar: Vec<u8>, count: i16) -> PsdSpec {
    let mut s = PsdSpec::new(3, depth, 4, 4, 1, planar);
    s.layer_count = Some(count);
    s
}

/// 8비트 RGBA 한 줄 4화소(채널 우선): 알파 204·0·255·128, 색은 흰색에 합성된 값(Photoshop이 저장하는 모양).
fn matted_8bit() -> Vec<u8> {
    let (a, r, g, b) = (
        [204u8, 0, 255, 128],
        [255u8, 255, 10, 177],
        [51u8, 255, 20, 227],
        [51u8, 255, 30, 127],
    );
    [r, g, b, a].concat()
}

fn photoshop_res(spec: &mut PsdSpec) {
    spec.resources = vec![
        (1053, alpha_ids(&[0])),
        (1057, version_info("Adobe Photoshop 25.0")),
    ];
}

#[test]
fn psd_photoshop_transparency_is_unmatted_from_white() {
    let mut s = rgba_spec(8, matted_8bit(), -1);
    photoshop_res(&mut s);
    let img = dec(&psd_bytes(&s));
    // 80% 빨강(255, 0, 0)을 흰색에 합성하면 (255, 51, 51): 되돌리면 (255, 0, 0).
    assert_eq!(px(&img, 0, 0), [255, 0, 0, 204]);
    // 완전 투명 화소는 색 0.
    assert_eq!(px(&img, 1, 0), [0, 0, 0, 0]);
    // 불투명 화소는 그대로.
    assert_eq!(px(&img, 2, 0), [10, 20, 30, 255]);
    // 알파 128: 원래 색 (100, 200, 0)에 ±1.
    let p = px(&img, 3, 0);
    assert!(near(p, [100, 200, 0, 128], 1), "{p:?}");
}

#[test]
fn psd_without_the_photoshop_marks_keeps_the_stored_colors() {
    let want = [255, 51, 51, 204];
    // GIMP·psd-tools식: 투명도 선언(1053·1057)이 없다.
    let s = rgba_spec(8, matted_8bit(), -1);
    assert_eq!(px(&dec(&psd_bytes(&s)), 0, 0), want);
    // 1053의 ID 0만 있고 만든 프로그램이 Photoshop이 아니다.
    let mut s = rgba_spec(8, matted_8bit(), -1);
    s.resources = vec![
        (1053, alpha_ids(&[0])),
        (1057, version_info("psd-tools 1.10.0")),
    ];
    assert_eq!(px(&dec(&psd_bytes(&s)), 0, 0), want);
    // Photoshop이 만들었지만 투명도 ID(0)가 없다(첫 알파가 저장한 채널): 알파로도 쓰지 않는다.
    let mut s = rgba_spec(8, matted_8bit(), -1);
    s.resources = vec![
        (1053, alpha_ids(&[7])),
        (1057, version_info("Adobe Photoshop 25.0")),
    ];
    assert_eq!(px(&dec(&psd_bytes(&s)), 0, 0)[3], 255);
}

#[test]
fn psd_photoshop_transparency_is_unmatted_for_16_bit_and_float() {
    // 16비트: 알파 32768, 빨강(65535, 0, 0)을 흰색에 합성한 값은 (65535, 32767, 32767).
    let be = |v: &[u16]| v.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
    let planar = be(&[
        65535, 65535, 0, 0, // R
        32767, 65535, 0, 0, // G
        32767, 65535, 0, 0, // B
        32768, 0, 65535, 0, // A
    ]);
    let mut s = rgba_spec(16, planar, -1);
    photoshop_res(&mut s);
    let img = dec(&psd_bytes(&s));
    let p = px(&img, 0, 0);
    assert!(near(p, [255, 0, 0, 128], 1), "{p:?}");
    assert_eq!(px(&img, 1, 0), [0, 0, 0, 0]);
    assert_eq!(px(&img, 2, 0), [0, 0, 0, 255]);
    // 32비트(선형 부동소수): 검정을 알파 0.5로 합성하면 0.5이고, 완전 투명은 흰색 1.0이다.
    let bef = |v: &[f32]| v.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
    let planar = bef(&[
        0.5, 1.0, 0.0, 0.25, // R
        0.5, 1.0, 0.0, 0.25, // G
        0.5, 1.0, 0.0, 0.25, // B
        0.5, 0.0, 1.0, 0.0, // A
    ]);
    let mut s = rgba_spec(32, planar, -1);
    photoshop_res(&mut s);
    let img = dec(&psd_bytes(&s));
    assert_eq!(px(&img, 0, 0), [0, 0, 0, crate::tonemap::alpha8(0.5)]);
    assert_eq!(px(&img, 1, 0), [0, 0, 0, 0]);
    assert_eq!(px(&img, 2, 0), [0, 0, 0, 255]);
    // 알파 0, 색 0.25: 색을 알 수 없으므로 0(NaN·음수도 0).
    assert_eq!(px(&img, 3, 0), [0, 0, 0, 0]);
}

#[test]
fn psd_spot_and_saved_channels_are_not_alpha() {
    let cmyk5 = |layers: Option<i16>, res: Vec<(u16, Vec<u8>)>| {
        let mut s = PsdSpec::new(
            4,
            8,
            5,
            2,
            1,
            vec![255, 255, 255, 255, 255, 255, 255, 255, 40, 200],
        );
        s.layer_count = layers;
        s.resources = res;
        px(&dec(&psd_bytes(&s)), 1, 0)
    };
    // 별색 채널(표시 정보 종류 2) + 레이어 0: 불투명(흰색).
    assert_eq!(
        cmyk5(None, vec![(1077, display_info(&[2]))]),
        [255, 255, 255, 255]
    );
    // 저장한 선택 채널(알파 식별자 ≠ 0) + 레이어 0: 불투명.
    assert_eq!(
        cmyk5(None, vec![(1053, alpha_ids(&[3]))]),
        [255, 255, 255, 255]
    );
    // 별색과 저장 채널이 같이 있어도(식별자에 0이 없다) 불투명.
    assert_eq!(
        cmyk5(
            None,
            vec![(1053, alpha_ids(&[3, 2])), (1077, display_info(&[2, 1]))]
        ),
        [255, 255, 255, 255]
    );
    // 식별 정보가 없는 평면 파일(다른 프로그램)은 지금까지처럼 첫 여분 채널을 알파로 쓴다.
    assert_eq!(cmyk5(None, vec![])[3], 200);
    // 투명도(ID 0)는 알파다.
    assert_eq!(cmyk5(None, vec![(1053, alpha_ids(&[0]))])[3], 200);
    // 보호(종류 1)인 첫 채널은 별색이 아니므로 예전처럼 알파.
    assert_eq!(cmyk5(None, vec![(1077, display_info(&[1]))])[3], 200);
    // 레이어 수가 음수(명세: 첫 알파 = 병합 투명도)이면 식별 정보가 없을 때 알파.
    assert_eq!(cmyk5(Some(-1), vec![])[3], 200);
    // 레이어가 있는 문서에서 식별자 ≠ 0이면 음수여도 알파가 아니다(Photoshop은 투명도에 항상 ID 0을 준다).
    assert_eq!(cmyk5(Some(-1), vec![(1053, alpha_ids(&[5]))])[3], 255);
}

#[test]
fn psd_hostile_resource_blocks_do_not_panic_the_transparency_probe() {
    // 짧은 1053(3바이트)·빈 1057·길이만 큰 1057 이름: 알파·매트 판정이 패닉 없이 보수적으로 끝난다.
    for res in [
        vec![(1053, vec![0, 0, 0])],
        vec![(1053, alpha_ids(&[0])), (1057, vec![])],
        vec![
            (1053, alpha_ids(&[0])),
            (1057, vec![0, 0, 0, 1, 1, 0xFF, 0xFF, 0xFF, 0xFF, 0, 65]),
        ],
    ] {
        let mut s = rgba_spec(8, matted_8bit(), -1);
        s.resources = res;
        let img = dec(&psd_bytes(&s));
        assert_eq!(px(&img, 0, 0)[..3], [255, 51, 51]); // 매트 선언이 성립하지 않아 그대로
    }
}
