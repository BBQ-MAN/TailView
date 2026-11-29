//! M9b: JPEG 2000, JPEG XL, JPEG XR와 그 적대적 입력(PSD는 `tests_m9b.rs`).

use super::testgen::*;
use super::testgen_m9b::*;
use super::testvec::*;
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
pub(super) fn assert_no_panic<T>(r: Result<T, ViewerError>, what: &str, n: usize) {
    if let Err(e) = r {
        assert_ne!(
            e.kind,
            ErrorKind::Internal,
            "{what} 입력 #{n}에서 디코더가 패닉했다: {}",
            e.detail
        );
    }
}

pub(super) fn all_prefixes_never_panic(good: &[u8]) {
    let all: Vec<Vec<u8>> = (0..good.len()).map(|n| good[..n].to_vec()).collect();
    limited(move || {
        for (n, t) in all.iter().enumerate() {
            assert_no_panic(decode(t, &DecodeOptions::default()), "decode", n);
            assert_no_panic(ImageDecoder.probe(t, &Limits::default()), "probe", n);
        }
    });
}

pub(super) fn mutations_never_panic(good: &[u8], seed: u64, n: usize) {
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

// ---- JPEG 2000 ---------------------------------------------------------------------------

#[test]
fn j2k_codestream_decodes_exact_pixels_for_rgb_gray_alpha_and_16_bit() {
    let img = dec(J2K_RGB_8X4);
    assert_eq!((img.width, img.height), (8, 4));
    for (x, y) in [(0, 0), (7, 0), (3, 2), (7, 3)] {
        assert_eq!(px(&img, x, y), [(x * 30) as u8, (y * 60) as u8, 100, 255]);
    }
    let g = dec(J2K_GRAY_8X4);
    let v = (5 * 30 + 3) as u8;
    assert_eq!(px(&g, 5, 3), [v, v, v, 255]);
    let a = dec(JP2_RGBA_8X4);
    assert_eq!(px(&a, 6, 2), [180, 120, 100, 160]);
    // 16비트도 8비트로 나온다(크레이트 한계, D-118): 윗바이트.
    let g16 = dec(J2K_GRAY16_8X4);
    let v = (5 * 30 + 3) as u8;
    assert!(
        near(px(&g16, 5, 3), [v, v, v, 255], 1),
        "{:?}",
        px(&g16, 5, 3)
    );
}

#[test]
fn j2k_tiled_image_decodes_across_tile_borders() {
    let img = dec(J2K_RGB_40X24_TILED);
    assert_eq!((img.width, img.height), (40, 24));
    for (x, y) in [(0, 0), (15, 15), (16, 16), (39, 23), (20, 5)] {
        assert_eq!(
            px(&img, x, y),
            [(x * 6) as u8, (y * 10) as u8, ((x + y) * 3) as u8, 255]
        );
    }
}

#[test]
fn jp2_container_with_enumerated_color_and_with_icc_profile() {
    let jp2 = jp2_wrap(J2K_RGB_8X4, 8, 4, 3, 8, 16, None);
    assert_eq!(guess(&jp2).unwrap(), Format::Jpeg2000);
    let img = dec(&jp2);
    assert_eq!(px(&img, 7, 3), [210, 180, 100, 255]);
    assert!(img.color.icc.is_none());
    // RGB ICC(머리 128바이트의 색 공간 칸만 `RGB `인 최소 프로파일).
    let mut icc = vec![0u8; 132];
    icc[16..20].copy_from_slice(b"RGB ");
    icc[36..40].copy_from_slice(b"acsp");
    let jp2 = jp2_wrap(J2K_RGB_8X4, 8, 4, 3, 8, 0, Some(&icc));
    let img = dec(&jp2);
    assert_eq!(img.color.icc.as_deref(), Some(&icc[..]));
    assert_eq!(px(&img, 7, 3), [210, 180, 100, 255]);
}

#[test]
fn j2k_probe_reads_the_size_from_the_head_and_the_reservation_covers_the_planes() {
    let info = ImageDecoder.probe(J2K_RGB_40X24_TILED, &lim()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height),
        (Format::Jpeg2000, 40, 24)
    );
    assert!(info.scratch_bytes >= 40 * 24 * 12, "성분당 f32 평면");
    let jp2 = jp2_wrap(J2K_RGB_8X4, 8, 4, 3, 8, 16, None);
    let info = ImageDecoder
        .probe(&jp2[..jp2.len().min(HEADER_PEEK)], &lim())
        .unwrap();
    assert_eq!((info.width, info.height), (8, 4));
}

#[test]
fn j2k_headers_with_hostile_values_are_refused_before_the_crate_reads_them() {
    let rgb = [(7u8, 1u8, 1u8); 3];
    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("0 x 0", j2k_siz(0, 0, 8, 8, &rgb, 0, 0)),
        (
            "u32::MAX 정사각형",
            j2k_siz(u32::MAX, u32::MAX, 8, 8, &rgb, 0, 0),
        ),
        (
            "한 변이 한도 초과",
            j2k_siz(70_000, 10, 70_000, 10, &rgb, 0, 0),
        ),
        (
            "픽셀 수 초과",
            j2k_siz(30_000, 30_000, 30_000, 30_000, &rgb, 0, 0),
        ),
        (
            "타일 수 거대(1x1 타일)",
            j2k_siz(4_000, 4_000, 1, 1, &rgb, 0, 0),
        ),
        ("타일 크기 0", j2k_siz(8, 8, 0, 8, &rgb, 0, 0)),
        ("오프셋이 크기 이상", j2k_siz(8, 8, 8, 8, &rgb, 8, 0)),
        ("성분 0", j2k_siz(8, 8, 8, 8, &[], 0, 0)),
        ("성분 17", j2k_siz(8, 8, 8, 8, &[(7, 1, 1); 17], 0, 0)),
        (
            "부표본화",
            j2k_siz(8, 8, 8, 8, &[(7, 2, 2), (7, 1, 1), (7, 1, 1)], 0, 0),
        ),
        ("비트 깊이 40", j2k_siz(8, 8, 8, 8, &[(39, 1, 1)], 0, 0)),
    ];
    // SIZ 길이 칸이 성분 수와 다르다.
    let mut bad_len = j2k_siz(8, 8, 8, 8, &rgb, 0, 0);
    bad_len[4..6].copy_from_slice(&40u16.to_be_bytes());
    cases.push(("Lsiz 불일치", bad_len));
    for (name, f) in cases {
        let k = open_err(&f, Format::Jpeg2000, false);
        assert!(
            matches!(
                k,
                ErrorKind::Corrupt | ErrorKind::TooLarge | ErrorKind::UnsupportedFormat
            ),
            "{name}: {k:?}"
        );
        // 디코드(whole)도 같은 곳에서 거부한다.
        assert!(decode(&f, &opts()).is_err(), "{name}");
    }
    assert_eq!(
        open_err(
            &j2k_siz(4_000, 4_000, 1, 1, &rgb, 0, 0),
            Format::Jpeg2000,
            false
        ),
        ErrorKind::TooLarge
    );
    assert_eq!(
        open_err(
            &j2k_siz(u32::MAX, u32::MAX, 8, 8, &rgb, 0, 0),
            Format::Jpeg2000,
            true
        ),
        ErrorKind::TooLarge
    );
}

#[test]
fn jp2_boxes_with_hostile_values_are_refused() {
    let cs = J2K_RGB_8X4;
    // ihdr가 거대한 크기를 선언.
    let huge = jp2_wrap(cs, u32::MAX, u32::MAX, 3, 8, 16, None);
    assert_eq!(
        open_err(&huge, Format::Jpeg2000, false),
        ErrorKind::TooLarge
    );
    // colr ICC가 한도(4 MiB)보다 크다: 크레이트가 박스를 통째로 복사하므로 열기 전에 거부.
    let icc = vec![0u8; 5 << 20];
    let big_icc = jp2_wrap(cs, 8, 4, 3, 8, 0, Some(&icc));
    assert_eq!(
        open_err(&big_icc, Format::Jpeg2000, false),
        ErrorKind::TooLarge
    );
    assert!(decode(&big_icc, &opts()).is_err());
    // 한도 안(100바이트 ICC가 한도 4 MiB 아래)이면 거부하지 않는다.
    let mut icc = vec![0u8; 132];
    icc[16..20].copy_from_slice(b"RGB ");
    assert!(
        open(
            &jp2_wrap(cs, 8, 4, 3, 8, 0, Some(&icc)),
            Format::Jpeg2000,
            &lim(),
            false
        )
        .is_ok()
    );
    // 박스 길이가 입력을 넘는 jp2h, 코드스트림 박스 없음, 길이가 머리보다 작은 박스.
    let mut v = jp2_wrap(cs, 8, 4, 3, 8, 16, None);
    let jp2h_at = 12 + 20; // 서명 박스(12) + ftyp(20)
    v[jp2h_at..jp2h_at + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(open_err(&v, Format::Jpeg2000, false), ErrorKind::Corrupt);
    let mut no_cs = jp2_wrap(cs, 8, 4, 3, 8, 16, None);
    let n = no_cs.len() - cs.len() - 8;
    no_cs.truncate(n);
    assert_eq!(
        open_err(&no_cs, Format::Jpeg2000, false),
        ErrorKind::Corrupt
    );
    let mut tiny = jp2_wrap(cs, 8, 4, 3, 8, 16, None);
    tiny[jp2h_at..jp2h_at + 4].copy_from_slice(&4u32.to_be_bytes());
    assert_eq!(open_err(&tiny, Format::Jpeg2000, false), ErrorKind::Corrupt);
    // 박스 수 폭탄: 8바이트 `free` 박스 수천 개 뒤에 코드스트림 박스가 와도 무한히 훑지 않고 거부.
    let mut many = jp2_wrap(cs, 8, 4, 3, 8, 16, None)[..32].to_vec();
    for _ in 0..5000 {
        many.extend_from_slice(&[0, 0, 0, 8, b'f', b'r', b'e', b'e']);
    }
    many.extend_from_slice(&[0, 0, 0, 8, b'j', b'p', b'2', b'c']);
    assert_eq!(open_err(&many, Format::Jpeg2000, false), ErrorKind::Corrupt);
}

#[test]
fn random_bytes_are_never_taken_for_a_new_format_or_decoded() {
    let mut rng = Lcg(0xFA15E);
    let all: Vec<Vec<u8>> = (0..3000)
        .map(|_| (0..16 + rng.below(240)).map(|_| rng.next() as u8).collect())
        .collect();
    limited(move || {
        for b in &all {
            assert!(
                !matches!(guess(b), Ok(Format::Psd | Format::Jpeg2000 | Format::Jxr)),
                "{b:02x?}"
            );
            assert!(decode(b, &DecodeOptions::default()).is_err(), "{b:02x?}");
        }
    });
    // 기존 형식의 서명은 새 형식으로 가로채이지 않는다.
    assert_eq!(
        guess(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]).unwrap(),
        Format::Jpeg
    );
    assert_eq!(guess(b"GIF89a\x01\0\x01\0").unwrap(), Format::Gif);
    assert_eq!(
        guess(&[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13]).unwrap(),
        Format::Png
    );
    assert_eq!(guess(b"II*\0\x08\0\0\0").unwrap(), Format::Tiff);
}

#[test]
fn j2k_is_not_a_false_positive_for_other_signatures() {
    assert!(guess(&[0xFF, 0x4F, 0xFF, 0x00]).is_err());
    assert!(guess(&[0xFF, 0x4F, 0xFF]).is_err());
    assert!(guess(&[0, 0, 0, 0x0C, b'j', b'P', b' ', b' ']).is_err());
    assert_eq!(guess(J2K_RGB_8X4).unwrap(), Format::Jpeg2000);
}

#[test]
fn j2k_prefix_truncation_and_mutations_never_panic() {
    for (i, f) in [J2K_RGB_8X4, J2K_GRAY_8X4, JP2_RGBA_8X4, J2K_RGB_40X24_TILED]
        .iter()
        .enumerate()
    {
        all_prefixes_never_panic(f);
        mutations_never_panic(f, 0x2000 + i as u64, 300);
    }
    let jp2 = jp2_wrap(J2K_RGB_8X4, 8, 4, 3, 8, 16, None);
    all_prefixes_never_panic(&jp2);
    mutations_never_panic(&jp2, 0x2100, 300);
}

// ---- JPEG XL -----------------------------------------------------------------------------

#[test]
fn jxl_decodes_exact_pixels_for_every_sample_kind() {
    for (name, f) in [
        ("코드스트림", JXL_RGB_8X4),
        ("컨테이너", JXL_RGB_CONTAINER_8X4),
    ] {
        assert_eq!(guess(f).unwrap(), Format::Jxl, "{name}");
        let img = dec(f);
        assert_eq!((img.width, img.height), (8, 4), "{name}");
        for (x, y) in [(0, 0), (7, 0), (3, 2), (7, 3)] {
            assert_eq!(
                px(&img, x, y),
                [(x * 30) as u8, (y * 60) as u8, 100, 255],
                "{name}"
            );
        }
    }
    let g = dec(JXL_GRAY_8X4);
    let v = (5 * 30 + 3) as u8;
    assert_eq!(px(&g, 5, 3), [v, v, v, 255]);
    let a = dec(JXL_RGBA_8X4);
    assert_eq!(px(&a, 6, 2), [180, 120, 100, 160]);
    // 16비트는 윗바이트: v * 257 >> 8 == v. 이 파일은 선형 sRGB(`Rgb_Relative_D65_Srgb_Linear`) ICC를 달고 있어, 색 변환을 끄면
    // 표본 그대로(이전 동작: 선형 값을 sRGB인 양 보였다)이고, 기본(sRGB로 변환, D-165)은 감마 부호화한 값이다.
    let off = DecodeOptions {
        color: crate::color::ColorPolicy {
            mode: crate::color::ColorMode::Off,
            display: None,
        },
        ..opts()
    };
    let raw = decode(JXL_RGB16_8X4, &off).unwrap();
    assert_eq!(px(&raw, 7, 3), [210, 180, 100, 255]);
    assert!(raw.color.icc.is_some());
    let w = dec(JXL_RGB16_8X4);
    let enc = |v: f64| {
        let l = v / 255.0;
        ((if l <= 0.003_130_8 {
            l * 12.92
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        }) * 255.0)
            .round() as u8
    };
    assert!(
        near(px(&w, 7, 3), [enc(210.0), enc(180.0), enc(100.0), 255], 1),
        "{:?}",
        px(&w, 7, 3)
    );
    assert!(
        w.color.icc.is_none(),
        "쓴 프로파일은 버린다: JXL은 디코더가 변환하지 않고 우리가 한 번만 바꾼다(이중 변환 없음)"
    );
}

#[test]
fn jxl_float_goes_through_the_tone_mapper_in_linear_light() {
    use crate::tonemap::{DEFAULT_EXPOSURE, to_srgb8};
    let img = dec(JXL_RGB_F32_8X4);
    for (x, y) in [(0u32, 0u32), (4, 1), (7, 3)] {
        let want = [
            to_srgb8(x as f32 * 0.25, DEFAULT_EXPOSURE),
            to_srgb8(y as f32 + 0.5, DEFAULT_EXPOSURE),
            to_srgb8(0.18, DEFAULT_EXPOSURE),
            255,
        ];
        assert!(
            near(px(&img, x, y), want, 2),
            "({x}, {y}) {:?} vs {want:?}",
            px(&img, x, y)
        );
    }
}

#[test]
fn jxl_probe_reports_the_kind_of_samples_for_the_reservation() {
    let i8 = ImageDecoder.probe(JXL_RGB_8X4, &lim()).unwrap();
    assert_eq!(
        (i8.format, i8.width, i8.height, i8.wide, i8.float),
        (Format::Jxl, 8, 4, false, false)
    );
    let i16 = ImageDecoder.probe(JXL_RGB16_8X4, &lim()).unwrap();
    assert!(i16.wide && !i16.float);
    let f = ImageDecoder.probe(JXL_RGB_F32_8X4, &lim()).unwrap();
    assert!(f.float);
    assert!(f.scratch_bytes >= 8 * 4 * 12, "채널당 f32 격자");
}

/// 비트 쓰개(LSB 먼저).
pub(super) struct Bw(pub(super) Vec<bool>);

impl Bw {
    pub(super) fn put(&mut self, v: u64, n: u32) {
        (0..n).for_each(|i| self.0.push(v >> i & 1 == 1));
    }
    /// 크기 칸: U32(1 + u(9), 1 + u(13), 1 + u(18), 1 + u(30)).
    fn size(&mut self, v: u32) {
        let v = u64::from(v) - 1;
        let (sel, bits) = match v {
            0..=511 => (0, 9),
            512..=8191 => (1, 13),
            _ if v < 1 << 18 => (2, 18),
            _ => (3, 30),
        };
        self.put(sel, 2);
        self.put(v, bits);
    }
    /// U64 칸(선택 3: 12비트 + 8비트씩 이어 붙임).
    pub(super) fn u64(&mut self, v: u64) {
        self.put(3, 2);
        self.put(v & 0xFFF, 12);
        let mut rest = v >> 12;
        while rest > 0 {
            self.put(1, 1);
            self.put(rest & 0xFF, 8);
            rest >>= 8;
        }
        self.put(0, 1);
    }
    pub(super) fn finish(self) -> Vec<u8> {
        let mut out = vec![0xFF, 0x0A];
        for c in self.0.chunks(8) {
            out.push(
                c.iter()
                    .enumerate()
                    .fold(0u8, |a, (i, &b)| a | u8::from(b) << i),
            );
        }
        out.extend_from_slice(&[0; 8]);
        out
    }
}

/// 크기 두 값 + 기본 메타데이터(all_default)만 있는 코드스트림 머리.
fn jxl_head(w: u32, h: u32) -> Vec<u8> {
    let mut b = Bw(Vec::new());
    b.put(0, 1); // div8 아님
    b.size(h);
    b.put(0, 3); // ratio 0: 가로를 따로
    b.size(w);
    b.put(1, 1); // 메타데이터 all_default
    b.put(1, 1); // default_m(기본 opsin 행렬)
    b.finish()
}

/// 색 공간을 XYB로 선언하는 머리(jxl-color의 ICC 합성이 `todo!()`하는 입력).
fn jxl_head_xyb_space() -> Vec<u8> {
    let mut b = Bw(Vec::new());
    b.put(0, 1);
    b.size(64);
    b.put(0, 3);
    b.size(64);
    b.put(0, 1); // all_default 아님
    b.put(0, 1); // extra_fields 없음
    b.put(0, 1); // 비트 깊이: 정수
    b.put(0, 2); // 8비트
    b.put(1, 1); // modular_16bit_buffers
    b.put(0, 2); // 여분 채널 0
    b.put(1, 1); // xyb_encoded
    b.put(0, 1); // 색 인코딩 all_default 아님
    b.put(0, 1); // want_icc 아님
    b.put(2, 2); // 색 공간 Enum: 2 + u(4) = XYB
    b.put(0, 4);
    b.put(0, 1); // 전달 함수: 감마 값 없음
    b.put(2, 2); // Enum 2 + u(4) = 13(sRGB)
    b.put(11, 4);
    b.put(0, 2); // 렌더링 의도: 0
    b.put(0, 2); // 확장 0
    b.put(1, 1); // default_m
    b.finish()
}

/// 내장 ICC를 선언하는 머리: 부호화된 ICC 크기 칸에 `enc`를 쓴다.
fn jxl_head_with_icc(enc: u64) -> Vec<u8> {
    jxl_icc_bits(enc).finish()
}

/// `jxl_head_with_icc`의 비트 쓰개(뒤에 ICC 스트림 비트를 이어 쓸 수 있다).
pub(super) fn jxl_icc_bits(enc: u64) -> Bw {
    let mut b = Bw(Vec::new());
    b.put(0, 1);
    b.size(64);
    b.put(0, 3);
    b.size(64);
    b.put(0, 1); // all_default 아님
    b.put(0, 1); // extra_fields 없음
    b.put(0, 1); // 비트 깊이: 정수
    b.put(0, 2); // 8비트
    b.put(1, 1); // modular_16bit_buffers
    b.put(0, 2); // 여분 채널 0
    b.put(1, 1); // xyb_encoded
    b.put(0, 1); // 색 인코딩 all_default 아님
    b.put(1, 1); // want_icc
    b.put(0, 2); // 색 공간 RGB
    b.put(0, 2); // 확장 0
    b.put(1, 1); // default_m
    b.u64(enc);
    b
}

#[test]
fn jxl_size_header_is_checked_before_the_decoder_sees_any_data() {
    for (w, h) in [
        (1u32 << 30, 1 << 30),
        (70_000, 10),
        (10, 70_000),
        (30_000, 30_000),
        (65_536, 65_536),
    ] {
        assert_eq!(
            open_err(&jxl_head(w, h), Format::Jxl, false),
            ErrorKind::TooLarge,
            "{w}x{h}"
        );
        assert!(decode(&jxl_head(w, h), &opts()).is_err());
    }
    // 정상 머리는 크기 검사를 통과한다(첫 프레임이 없어 디코드는 Corrupt로 끝난다).
    assert!(open(&jxl_head(100, 100), Format::Jxl, &lim(), true).is_ok());
    assert_eq!(
        decode(&jxl_head(100, 100), &opts()).unwrap_err().kind,
        ErrorKind::Corrupt
    );
    // 내장 ICC: 선언 크기가 한도(4 MiB)를 넘으면 jxl-oxide가 버퍼를 잡기 전에 거부한다(최대 256 MiB를 요구할 수 있다).
    for enc in [(4 << 20) + 1, 1 << 28, u64::from(u32::MAX)] {
        assert_eq!(
            open_err(&jxl_head_with_icc(enc), Format::Jxl, true),
            ErrorKind::TooLarge,
            "{enc}"
        );
    }
    // 한도 안이면 이 검사는 통과한다(뒤 ICC 자료가 없어 디코더가 Corrupt로 끝난다).
    assert_eq!(
        open_err(&jxl_head_with_icc(100), Format::Jxl, true),
        ErrorKind::Corrupt
    );
    // 머리를 읽을 수 없다(서명만, 컨테이너인데 코드스트림 박스 없음).
    assert_eq!(
        open_err(&[0xFF, 0x0A], Format::Jxl, false),
        ErrorKind::Corrupt
    );
    assert_eq!(
        open_err(&JXL_RGB_CONTAINER_8X4[..12], Format::Jxl, false),
        ErrorKind::Corrupt
    );
    // 한도를 낮추면 정상 파일도 거부된다(Limits가 실제로 쓰인다).
    let small = Limits::default().lower_max_side(4);
    assert_eq!(
        open(JXL_RGB_8X4, Format::Jxl, &small, false)
            .err()
            .map(|e| e.kind),
        Some(ErrorKind::TooLarge)
    );
}

#[test]
fn jxl_prefix_truncation_and_mutations_never_panic() {
    for (i, f) in [
        JXL_RGB_8X4,
        JXL_GRAY_8X4,
        JXL_RGBA_8X4,
        JXL_RGB16_8X4,
        JXL_RGB_F32_8X4,
        JXL_RGB_CONTAINER_8X4,
    ]
    .iter()
    .enumerate()
    {
        all_prefixes_never_panic(f);
        mutations_never_panic(f, 0x3000 + i as u64, 300);
    }
}

#[test]
fn jxl_xyb_color_space_declaration_does_not_trip_the_icc_synthesis_panic() {
    let f = jxl_head_xyb_space();
    let img = open(&f, Format::Jxl, &lim(), true);
    assert!(img.is_ok(), "{:?}", img.err());
    // 첫 프레임이 없어 디코드는 Corrupt로 끝난다(패닉이 `Internal`로 새지 않는다).
    assert_eq!(decode(&f, &opts()).unwrap_err().kind, ErrorKind::Corrupt);
}

#[test]
fn jxl_input_that_the_decoder_never_consumes_ends_instead_of_looping() {
    // 퍼징이 찾은 입력: 끝까지 줘도 소비가 0이라 첫 프레임 적재 루프가 끝나지 않았다.
    assert!(limited(|| decode(JXL_FEED_LOOP_REGRESSION, &DecodeOptions::default())).is_err());
}

/// `JXL_RGB_8X4` 머리에 방향 칸을 끼워 넣은 코드스트림(비트 단위 재조립): `extra_fields`를 켜고 방향 3비트·내장 크기·미리보기·애니메이션
/// 없음 3비트를 넣고, 확장(2비트)·`default_m`(1비트) 앞에 톤 매핑 `all_default`를 넣는다. 프레임 데이터는 바이트 경계부터 그대로.
fn jxl_with_orientation(orientation: u8) -> Vec<u8> {
    jxl_with_fields(orientation, false)
}

/// `jxl_with_orientation`에 `animated`면 애니메이션 머리(틱 100/1, 반복 0, 타임코드 없음)도 켠다(프레임에 지속 시간 칸이 생기므로 **머리만** 돌려준다).
pub(super) fn jxl_with_fields(orientation: u8, animated: bool) -> Vec<u8> {
    use jxl_bitstream::Bitstream;
    use jxl_oxide::image::{ImageHeader, SizeHeader};
    use jxl_oxide_common::Bundle;
    let src = JXL_RGB_8X4;
    let bit = |i: usize| src[i / 8] >> (i % 8) & 1 == 1;
    let mut r = Bitstream::new(src);
    ImageHeader::parse(&mut r, ()).unwrap();
    let end = r.num_read_bits();
    let mut r = Bitstream::new(src);
    r.read_bits(16).unwrap();
    SizeHeader::parse(&mut r, ()).unwrap();
    let all_default_at = r.num_read_bits();
    // 원본: all_default = 0, extra_fields = 0 여야 한다.
    assert!(!bit(all_default_at) && !bit(all_default_at + 1));
    let mut out: Vec<bool> = (0..=all_default_at).map(bit).collect();
    out.push(true); // extra_fields
    out.extend((0..3).map(|i| (orientation - 1) >> i & 1 == 1));
    out.extend([false, false, animated]); // 내장 크기·미리보기 없음, 애니메이션 여부
    if animated {
        out.extend([false; 7]); // tps 분자·분모·반복 횟수 선택 0(각 2비트) + 타임코드 없음
    }
    out.extend((all_default_at + 2..end - 3).map(bit));
    out.push(true); // 톤 매핑 all_default
    out.extend((end - 3..end).map(bit)); // 확장 0(2비트) + default_m
    while !out.len().is_multiple_of(8) {
        out.push(false);
    }
    let mut bytes: Vec<u8> = out
        .chunks(8)
        .map(|c| {
            c.iter()
                .enumerate()
                .fold(0u8, |a, (i, &b)| a | u8::from(b) << i)
        })
        .collect();
    if !animated {
        bytes.extend_from_slice(&src[end.div_ceil(8)..]); // 애니메이션이면 머리만(프레임은 부르는 쪽이 지속 시간 칸을 넣어 쓴다)
    }
    bytes
}

#[test]
fn jxl_orientation_is_applied_once_by_the_decoder_and_the_size_is_swapped() {
    // 방향 1은 원본과 같고, 6(90도 시계 방향 회전)은 8x4가 4x8이 되며 원본 (x, y)가 (3 - y, x)로 간다.
    let plain = dec(&jxl_with_orientation(1));
    assert_eq!(px(&plain, 7, 3), [210, 180, 100, 255]);
    let rot = dec(&jxl_with_orientation(6));
    assert_eq!((rot.width, rot.height), (4, 8));
    assert_eq!((rot.source_width, rot.source_height), (4, 8));
    for (x, y) in [(0u32, 0u32), (7, 0), (3, 2), (7, 3)] {
        assert_eq!(px(&rot, 3 - y, x), px(&plain, x, y), "({x}, {y})");
    }
    // 이중 회전 방지: 우리 쪽 방향 값은 항상 정상이다.
    assert_eq!(rot.orientation, crate::orientation::Orientation::Normal);
    // probe도 방향 적용 크기를 알린다.
    let info = ImageDecoder
        .probe(&jxl_with_orientation(6), &lim())
        .unwrap();
    assert_eq!((info.width, info.height), (4, 8));
}

#[test]
fn jxl_container_boxes_with_hostile_lengths_are_not_followed() {
    let mut v = JXL_RGB_CONTAINER_8X4.to_vec();
    // 서명 박스 뒤 첫 박스(ftyp)의 길이 칸을 거대하게.
    v[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(decode(&v, &opts()).is_err());
    // 확장 길이(1)에 u64::MAX.
    let mut w = JXL_RGB_CONTAINER_8X4[..12].to_vec();
    w.extend_from_slice(&[0, 0, 0, 1, b'j', b'x', b'l', b'c']);
    w.extend_from_slice(&u64::MAX.to_be_bytes());
    assert!(decode(&w, &opts()).is_err());
}

// ---- JPEG XR -----------------------------------------------------------------------------

#[cfg(feature = "jxr")]
mod jxr_tests {
    use super::*;
    use jxr::{ChannelLayout, EncodeRequest, PixelFormat, SourceImage, SourceSamples};

    fn enc_u8(w: u32, h: u32, layout: ChannelLayout, samples: &[u8]) -> Vec<u8> {
        let img =
            SourceImage::new(w, h, PixelFormat::U8(layout), SourceSamples::U8(samples)).unwrap();
        jxr::encode(&img, &EncodeRequest::lossless()).unwrap()
    }

    fn rgb_samples(w: u32, h: u32, ch: usize) -> Vec<u8> {
        let mut v = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let p = [(x * 17) as u8, (y * 23) as u8, 100, (40 + x * 9) as u8];
                v.extend_from_slice(&p[..ch]);
            }
        }
        v
    }

    #[test]
    fn jxr_decodes_exact_pixels_for_rgb_rgba_and_gray() {
        let rgb = enc_u8(16, 16, ChannelLayout::Rgb, &rgb_samples(16, 16, 3));
        assert_eq!(guess(&rgb).unwrap(), Format::Jxr);
        let img = dec(&rgb);
        assert_eq!((img.width, img.height), (16, 16));
        for (x, y) in [(0u32, 0u32), (15, 0), (7, 9), (15, 15)] {
            assert_eq!(px(&img, x, y), [(x * 17) as u8, (y * 23) as u8, 100, 255]);
        }
        let rgba = enc_u8(16, 16, ChannelLayout::Rgba, &rgb_samples(16, 16, 4));
        assert_eq!(
            px(&dec(&rgba), 9, 4),
            [(9 * 17) as u8, (4 * 23) as u8, 100, (40 + 9 * 9) as u8]
        );
        let gray = enc_u8(16, 16, ChannelLayout::Luma, &rgb_samples(16, 16, 1));
        let g = (5 * 17) as u8;
        assert_eq!(px(&dec(&gray), 5, 2), [g, g, g, 255]);
    }

    #[test]
    fn jxr_16_bit_and_float_samples() {
        let (w, h) = (16u32, 16u32);
        let s16: Vec<u16> = (0..w * h * 3).map(|i| ((i % 251) * 257) as u16).collect();
        let img = SourceImage::new(
            w,
            h,
            PixelFormat::U16(ChannelLayout::Rgb),
            SourceSamples::U16(&s16),
        )
        .unwrap();
        let f = jxr::encode(&img, &EncodeRequest::lossless()).unwrap();
        let out = dec(&f);
        let want = |i: u32| (i % 251) as u8;
        assert_eq!(px(&out, 1, 0)[..3], [want(3), want(4), want(5)]);
        let f32s: Vec<f32> = (0..w * h * 3).map(|i| (i % 7) as f32 * 0.5).collect();
        let img = SourceImage::new(
            w,
            h,
            PixelFormat::F32(ChannelLayout::Rgb),
            SourceSamples::F32(&f32s),
        )
        .unwrap();
        let f = jxr::encode(&img, &EncodeRequest::lossless()).unwrap();
        let out = dec(&f);
        let t = |v: f32| crate::tonemap::to_srgb8(v, crate::tonemap::DEFAULT_EXPOSURE);
        let p = px(&out, 1, 0);
        // 픽셀 1의 표본은 i = 3, 4, 5.
        assert!(near(p, [t(1.5), t(2.0), t(2.5), 255], 2), "{p:?}");
    }

    /// 컨테이너 IFD(ImageWidth·ImageLength, 태그 0xBC80·0xBC81)와 코드스트림 짧은 머리의 가로·세로(−1)를 같이 속인다.
    fn patch_dims(f: &mut [u8], w: u32, h: u32) {
        let find = |pat: &[u8]| f.windows(pat.len()).position(|x| x == pat).unwrap();
        let wmp = find(b"WMPHOTO\0");
        let tag = |t: u16| {
            let mut p = t.to_le_bytes().to_vec();
            p.extend_from_slice(&[4, 0, 1, 0, 0, 0]);
            find(&p) + 8
        };
        let (tw, th) = (tag(0xBC80), tag(0xBC81));
        f[tw..tw + 4].copy_from_slice(&w.to_le_bytes());
        f[th..th + 4].copy_from_slice(&h.to_le_bytes());
        f[wmp + 12..wmp + 14].copy_from_slice(&((w - 1) as u16).to_be_bytes());
        f[wmp + 14..wmp + 16].copy_from_slice(&((h - 1) as u16).to_be_bytes());
    }

    #[test]
    fn jxr_hostile_dimensions_are_refused_by_the_limits_before_any_big_buffer() {
        let good = enc_u8(48, 32, ChannelLayout::Rgb, &rgb_samples(48, 32, 3));
        for (w, h, kinds) in [
            (65_535u32, 65_535u32, vec![ErrorKind::TooLarge]), // 4.3 G 픽셀: `plan`의 픽셀 수 상한
            // 한 변 상한 안이고 픽셀 수도 작지만 데이터가 없다: 오류로 끝난다(할당은 선언 크기 대비 한도 안).
            (65_535, 32, vec![ErrorKind::Corrupt]),
            (48, 65_535, vec![ErrorKind::Corrupt]),
            (16_384, 16_384, vec![ErrorKind::OutOfMemory]), // 256 MP: 픽셀 수는 한도 안, 원본 버퍼가 진행 중 합계 초과
        ] {
            let mut f = good.clone();
            patch_dims(&mut f, w, h);
            let k = limited(move || decode(&f, &DecodeOptions::default()))
                .unwrap_err()
                .kind;
            assert!(kinds.contains(&k), "{w}x{h}: {k:?}");
        }
        // 한도 안이지만 데이터가 없는 크기(8192²): 계획이 통과해도 디코드는 오류로 끝난다(패닉 아님).
        let mut f = good;
        patch_dims(&mut f, 8192, 8192);
        let k = limited(move || decode(&f, &DecodeOptions::default()))
            .unwrap_err()
            .kind;
        assert_ne!(k, ErrorKind::Internal);
    }

    /// 회귀(리뷰 M2): `read_image`가 모든 크레이트 오류를 "손상"으로 만들어 디코드 때 걸리는 한도 초과가 "파일이 손상됨"으로 보였다.
    /// 머리(`parse`)는 한도를 보지 않고 `prepare`가 디코드 때 거절하므로, 진행 중 합계를 낮춘 한도로 디코더만 만들어 `read_image`의 오류 종류를 본다.
    #[test]
    fn jxr_limit_exceeded_at_decode_time_keeps_its_kind() {
        use image::ImageDecoder as _;
        let f = enc_u8(48, 32, ChannelLayout::Rgb, &rgb_samples(48, 32, 3));
        let limits = lim().lower_max_inflight_bytes(64);
        let d = crate::decode::jxr_dec::JxrDecoder::new(&f, &limits).unwrap();
        let mut buf = vec![0u8; usize::try_from(d.total_bytes()).unwrap()];
        let e = map_image_err(d.read_image(&mut buf).unwrap_err());
        assert_eq!(e.kind, ErrorKind::TooLarge, "{}", e.detail);
    }

    #[test]
    fn jxr_probe_and_reservation() {
        let f = enc_u8(16, 16, ChannelLayout::Rgb, &rgb_samples(16, 16, 3));
        let info = ImageDecoder.probe(&f, &lim()).unwrap();
        assert_eq!(
            (info.format, info.width, info.height),
            (Format::Jxr, 16, 16)
        );
    }

    #[test]
    fn jxr_prefix_truncation_and_mutations_never_panic() {
        for (i, layout, ch) in [
            (0u64, ChannelLayout::Rgb, 3usize),
            (1, ChannelLayout::Luma, 1),
            (2, ChannelLayout::Rgba, 4),
        ] {
            let f = enc_u8(32, 16, layout, &rgb_samples(32, 16, ch));
            all_prefixes_never_panic(&f);
            mutations_never_panic(&f, 0x4000 + i, 300);
        }
    }

    /// 전체 퍼징(D-141 판정 기준): 시드 파일 5종(RGB·RGBA·회색·16비트·f32)의 접두 잘림 전부 + 무작위 변이 3,000건 × 3 시드, 건당 5초 제한,
    /// 패닉(`Internal`) 0. 평소엔 건너뛴다(`cargo test -p tailview-core jxr_full_fuzz -- --ignored --nocapture`).
    /// 최대 RSS는 시험 바이너리를 `/usr/bin/time -l`로 돌려 잰다.
    #[test]
    #[ignore = "전체 퍼징(보고용)"]
    fn jxr_full_fuzz_3000_x_3_seeds() {
        let (w, h) = (48u32, 32u32);
        let u16s: Vec<u16> = (0..w * h * 3).map(|i| (i % 4093) as u16 * 16).collect();
        let f32s: Vec<f32> = (0..w * h * 3).map(|i| (i % 11) as f32 * 0.3).collect();
        let enc16 = SourceImage::new(
            w,
            h,
            PixelFormat::U16(ChannelLayout::Rgb),
            SourceSamples::U16(&u16s),
        )
        .unwrap();
        let encf = SourceImage::new(
            w,
            h,
            PixelFormat::F32(ChannelLayout::Rgb),
            SourceSamples::F32(&f32s),
        )
        .unwrap();
        let req = EncodeRequest::lossless();
        let seeds = [
            enc_u8(w, h, ChannelLayout::Rgb, &rgb_samples(w, h, 3)),
            enc_u8(w, h, ChannelLayout::Rgba, &rgb_samples(w, h, 4)),
            enc_u8(w, h, ChannelLayout::Luma, &rgb_samples(w, h, 1)),
            jxr::encode(&enc16, &req).unwrap(),
            jxr::encode(&encf, &req).unwrap(),
        ];
        let (mut total, mut ok, mut panics, mut worst) =
            (0usize, 0usize, 0usize, std::time::Duration::ZERO);
        let mut run = |c: Vec<u8>| {
            let t = std::time::Instant::now();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(decode(&c, &DecodeOptions::default()));
            });
            let r = rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("5초 안에 끝나지 않음(멈춤)");
            total += 1;
            ok += usize::from(r.is_ok());
            panics += usize::from(r.is_err_and(|e| e.kind == ErrorKind::Internal));
            worst = worst.max(t.elapsed());
        };
        for f in &seeds {
            (0..f.len()).for_each(|n| run(f[..n].to_vec()));
            for seed in [0xF00D_u64, 0xBEEF, 0x1234_5678] {
                let mut rng = Lcg(seed);
                for _ in 0..3000 {
                    let mut m = f.clone();
                    for _ in 0..1 + rng.below(6) {
                        let i = rng.below(m.len());
                        m[i] = rng.next() as u8;
                    }
                    run(m);
                }
            }
        }
        println!("jxr fuzz: {total} cases, {ok} decoded ok, {panics} panics, worst {worst:?}");
        assert_eq!(panics, 0);
    }
}

#[cfg(not(feature = "jxr"))]
#[test]
fn jxr_without_the_feature_is_recognised_and_reported_as_unsupported() {
    let f = [0x49, 0x49, 0xBC, 0x01, 0, 0, 0, 0];
    assert_eq!(guess(&f).unwrap(), Format::Jxr);
    assert_eq!(
        open_err(&f, Format::Jxr, true),
        ErrorKind::UnsupportedFormat
    );
}

// ---- 변이 퍼징 스모크(새 포맷 전부, 포맷당 1,000건 이상) --------------------------------------

/// 시드 하나의 접두 잘림 전부 + 무작위 변이(덮어쓰기·잘라내기·끼워 넣기) `n`건이 패닉(`Internal`)·멈춤 없이 끝난다.
fn fuzz_seed(name: &str, good: &[u8], seed: u64, n: usize) {
    let mut rng = Lcg(seed);
    let mut cases: Vec<Vec<u8>> = (0..good.len()).map(|k| good[..k].to_vec()).collect();
    for _ in 0..n {
        let mut m = good.to_vec();
        for _ in 0..1 + rng.below(5) {
            let i = rng.below(m.len());
            match rng.below(4) {
                0 => m.truncate(i.max(1)),
                1 => m.insert(i, rng.next() as u8),
                _ => m[i] = rng.next() as u8,
            }
            if m.is_empty() {
                m.push(0);
            }
        }
        cases.push(m);
    }
    let name = name.to_owned();
    limited(move || {
        for (k, c) in cases.iter().enumerate() {
            assert_no_panic(decode(c, &DecodeOptions::default()), &name, k);
        }
    });
}

#[test]
fn fuzz_smoke_every_new_format_survives_1000_mutations_without_panics() {
    let mut seeds: Vec<(String, Vec<u8>)> = Vec::new();
    for comp in [0u16, 1, 2, 3] {
        let mut s = PsdSpec::new(
            3,
            8,
            3,
            6,
            4,
            planes8(6, 4, 3, |c, x, y| (c as u32 * 50 + x * 7 + y) as u8),
        );
        s.compression = comp;
        s.layer_count = Some(-1);
        s.icc = Some(vec![9; 30]);
        seeds.push((format!("psd c{comp}"), psd_bytes(&s)));
    }
    let mut psb = PsdSpec::new(4, 16, 4, 3, 3, vec![200; 4 * 9 * 2]);
    psb.psb = true;
    psb.compression = 3;
    seeds.push(("psb cmyk16 zip".into(), psd_bytes(&psb)));
    let f32p = PsdSpec::new(3, 32, 3, 2, 2, vec![0x3F; 3 * 4 * 4]);
    seeds.push(("psd f32".into(), psd_bytes(&f32p)));
    for (n, f) in [
        ("j2k rgb", J2K_RGB_8X4),
        ("j2k gray16", J2K_GRAY16_8X4),
        ("jp2 rgba", JP2_RGBA_8X4),
        ("j2k tiled", J2K_RGB_40X24_TILED),
        ("jxl rgb", JXL_RGB_8X4),
        ("jxl rgba", JXL_RGBA_8X4),
        ("jxl rgb16", JXL_RGB16_8X4),
        ("jxl f32", JXL_RGB_F32_8X4),
        ("jxl container", JXL_RGB_CONTAINER_8X4),
    ] {
        seeds.push((n.to_owned(), f.to_vec()));
    }
    seeds.push((
        "jp2 wrapped".into(),
        jp2_wrap(J2K_RGB_8X4, 8, 4, 3, 8, 16, None),
    ));
    #[cfg(feature = "jxr")]
    {
        use jxr::{ChannelLayout, EncodeRequest, PixelFormat, SourceImage, SourceSamples};
        let px: Vec<u8> = (0..16 * 16 * 3).map(|i| (i * 7) as u8).collect();
        let img = SourceImage::new(
            16,
            16,
            PixelFormat::U8(ChannelLayout::Rgb),
            SourceSamples::U8(&px),
        )
        .unwrap();
        seeds.push((
            "jxr rgb".into(),
            jxr::encode(&img, &EncodeRequest::lossless()).unwrap(),
        ));
    }
    // 평소 1,000건. 더 오래 돌리려면 `TAILVIEW_FUZZ_N=20000`(시한은 `limited`의 30초가 아니라 시드마다 새로 센다).
    let n = std::env::var("TAILVIEW_FUZZ_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    let base = std::env::var("TAILVIEW_FUZZ_SEED")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0x9000);
    for (i, (name, good)) in seeds.iter().enumerate() {
        fuzz_seed(name, good, base + i as u64, n);
    }
}
