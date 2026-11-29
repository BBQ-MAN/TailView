use super::*;
use crate::testutil::*;
use image::{DynamicImage, ImageFormat, RgbaImage};
use std::time::{Duration, Instant};

fn opts() -> DecodeOptions {
    DecodeOptions::default()
}

fn px(img: &DecodedImage, x: u32, y: u32) -> [u8; 4] {
    img.still().and_then(|p| p.rgba8_at(x, y)).unwrap()
}

fn near(a: [u8; 4], b: [u8; 4], tol: i32) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| (i32::from(*x) - i32::from(*y)).abs() <= tol)
}

fn kind(r: Result<DecodedImage, ViewerError>) -> ErrorKind {
    r.unwrap_err().kind
}

// ---- 완료 조건 1: 포맷별 디코드 -------------------------------------------------

#[test]
fn png_decodes_size_and_exact_pixels_with_straight_alpha() {
    let src = gradient(40, 20, 128);
    let bytes = encode(&DynamicImage::ImageRgba8(src.clone()), ImageFormat::Png);
    let img = decode(&bytes, &opts()).unwrap();
    assert_eq!(
        (img.width, img.height, img.source_width, img.source_height),
        (40, 20, 40, 20)
    );
    assert_eq!(img.level, Level::Full);
    assert_eq!(img.orientation, Orientation::Normal);
    for (x, y) in [(0, 0), (39, 0), (0, 19), (39, 19), (17, 5)] {
        assert_eq!(px(&img, x, y), src.get_pixel(x, y).0, "{x},{y}");
    }
}

#[test]
fn bmp_decodes_exact_pixels() {
    let src = DynamicImage::ImageRgba8(gradient(33, 17, 255)).to_rgb8();
    let bytes = encode(&DynamicImage::ImageRgb8(src.clone()), ImageFormat::Bmp);
    let img = decode(&bytes, &opts()).unwrap();
    assert_eq!((img.width, img.height), (33, 17));
    for (x, y) in [(0, 0), (32, 0), (0, 16), (32, 16), (10, 9)] {
        let p = src.get_pixel(x, y).0;
        assert_eq!(px(&img, x, y), [p[0], p[1], p[2], 255], "{x},{y}");
    }
}

#[test]
fn webp_lossless_decodes_exact_pixels() {
    let src = gradient(31, 23, 255);
    let bytes = encode(&DynamicImage::ImageRgba8(src.clone()), ImageFormat::WebP);
    let img = decode(&bytes, &opts()).unwrap();
    assert_eq!((img.width, img.height), (31, 23));
    assert_eq!(px(&img, 30, 22), src.get_pixel(30, 22).0);
    assert_eq!(px(&img, 3, 4), src.get_pixel(3, 4).0);
}

#[test]
fn jpeg_decodes_size_and_approximate_pixels() {
    let img = decode(&jpeg(64, 48), &opts()).unwrap();
    assert_eq!((img.width, img.height), (64, 48));
    let want = gradient(64, 48, 255);
    assert!(
        near(px(&img, 32, 24), want.get_pixel(32, 24).0, 12),
        "{:?} {:?}",
        px(&img, 32, 24),
        want.get_pixel(32, 24)
    );
    assert_eq!(px(&img, 5, 5)[3], 255);
}

#[test]
fn a_multi_frame_gif_is_animated_and_its_poster_is_the_first_frame() {
    let red = RgbaImage::from_pixel(16, 8, image::Rgba([255, 0, 0, 255]));
    let blue = RgbaImage::from_pixel(16, 8, image::Rgba([0, 0, 255, 255]));
    let mut out = Vec::new();
    {
        let mut enc = image::codecs::gif::GifEncoder::new(&mut out);
        enc.encode_frames([image::Frame::new(red), image::Frame::new(blue)])
            .unwrap();
    }
    let img = decode(&out, &opts()).unwrap();
    assert_eq!((img.width, img.height), (16, 8));
    let h = img.animation().expect("애니메이션");
    assert_eq!(h.frame_count(), 2);
    let poster = h.poster().rgba8_at(8, 4).unwrap();
    assert!(near(poster, [255, 0, 0, 255], 8), "{poster:?}");
    assert!(img.still().is_none());
}

#[test]
fn a_one_frame_gif_stays_a_still_image() {
    let red = RgbaImage::from_pixel(16, 8, image::Rgba([255, 0, 0, 255]));
    let bytes = encode(&DynamicImage::ImageRgba8(red), ImageFormat::Gif);
    let img = decode(&bytes, &opts()).unwrap();
    assert!(matches!(img.frames, Frames::Still(_)));
}

#[test]
fn sixteen_bit_gray_and_gray_alpha_become_rgba8() {
    let g16 = DynamicImage::ImageLuma16(image::ImageBuffer::from_pixel(
        4,
        4,
        image::Luma([0x8000u16]),
    ));
    let img = decode(&encode(&g16, ImageFormat::Png), &opts()).unwrap();
    assert!(
        near(px(&img, 1, 1), [128, 128, 128, 255], 1),
        "{:?}",
        px(&img, 1, 1)
    );
    let ga = DynamicImage::ImageLumaA8(image::ImageBuffer::from_pixel(
        4,
        4,
        image::LumaA([200u8, 100]),
    ));
    let img = decode(&encode(&ga, ImageFormat::Png), &opts()).unwrap();
    assert_eq!(px(&img, 2, 2), [200, 200, 200, 100]);
    let rgb16 = DynamicImage::ImageRgba16(image::ImageBuffer::from_pixel(
        4,
        4,
        image::Rgba([0xFFFFu16, 0, 0x8000, 0xFFFF]),
    ));
    let img = decode(&encode(&rgb16, ImageFormat::Png), &opts()).unwrap();
    assert!(near(px(&img, 0, 0), [255, 0, 128, 255], 1));
}

#[test]
fn exif_orientation_1_to_8_come_out_as_orientation_without_touching_pixels() {
    for v in 1u16..=8 {
        let img = decode(&jpeg_with_orientation(48, 16, v), &opts()).unwrap();
        assert_eq!(img.orientation, Orientation::from_exif(v), "{v}");
        assert_eq!(img.orientation.to_exif(), v as u8);
        assert_eq!((img.width, img.height), (48, 16), "픽셀은 돌리지 않는다");
    }
}

#[test]
fn exif_orientation_9_and_above_or_zero_fall_back_to_normal() {
    for v in [0u16, 9, 10, 255, 0x0100, 0xFFFF] {
        let img = decode(&jpeg_with_orientation(32, 16, v), &opts()).unwrap();
        assert_eq!(img.orientation, Orientation::Normal, "{v}");
    }
}

#[test]
fn small_icc_profile_is_kept_in_color_info() {
    let mut payload = b"ICC_PROFILE\0".to_vec();
    payload.extend_from_slice(&[1, 1]);
    payload.extend_from_slice(&[7u8; 300]);
    let img = decode(&jpeg_with_segment(&jpeg(32, 16), 0xE2, &payload), &opts()).unwrap();
    assert_eq!(img.color.icc.as_deref().map(<[u8]>::len), Some(300));
    assert_eq!(img.color.transfer, Transfer::Srgb);
    assert!(decode(&jpeg(32, 16), &opts()).unwrap().color.icc.is_none());
}

#[test]
fn oversized_icc_is_ignored_and_the_image_still_opens() {
    let mut data = jpeg(32, 16);
    let total = 5 * 1024 * 1024 / 60_000 + 1; // 4 MiB 초과
    for seq in (1..=total).rev() {
        let mut payload = b"ICC_PROFILE\0".to_vec();
        payload.extend_from_slice(&[seq as u8, total as u8]);
        payload.extend_from_slice(&vec![1u8; 60_000]);
        data = jpeg_with_segment(&data, 0xE2, &payload);
    }
    let img = decode(&data, &opts()).unwrap();
    assert!(img.color.icc.is_none());
    assert_eq!((img.width, img.height), (32, 16));
}

#[test]
fn corrupt_icc_chunks_never_panic() {
    for (seq, count) in [(0u8, 0u8), (9, 1), (1, 200), (255, 255)] {
        let mut payload = b"ICC_PROFILE\0".to_vec();
        payload.extend_from_slice(&[seq, count, 1, 2, 3]);
        let r = decode(&jpeg_with_segment(&jpeg(32, 16), 0xE2, &payload), &opts());
        // 열리거나 오류여도 되지만 패닉(→ Internal)이면 안 된다.
        if let Err(e) = r {
            assert_ne!(e.kind, ErrorKind::Internal, "{seq},{count}: {e}");
        }
    }
    let short = jpeg_with_segment(&jpeg(32, 16), 0xE2, b"ICC_PROFILE\0");
    if let Err(e) = decode(&short, &opts()) {
        assert_ne!(e.kind, ErrorKind::Internal, "{e}");
    }
}

#[test]
fn screen_level_shrinks_to_max_side_but_keeps_source_size() {
    let o = DecodeOptions {
        level: Level::Screen,
        screen_max_side: 100,
        ..opts()
    };
    let img = decode(&png(400, 200), &o).unwrap();
    assert_eq!((img.width, img.height), (100, 50));
    assert_eq!((img.source_width, img.source_height), (400, 200));
    assert_eq!(img.level, Level::Screen);
    assert_eq!(img.still().map(|p| p.bytes.len()), Some(100 * 50 * 4));
    // 작은 이미지는 늘리지 않는다.
    let img = decode(&png(10, 10), &o).unwrap();
    assert_eq!((img.width, img.height), (10, 10));
}

#[test]
fn screen_level_keeps_color_of_translucent_pixels_and_handles_gray() {
    let red =
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(64, 64, image::Rgba([255, 0, 0, 128])));
    let o = DecodeOptions {
        level: Level::Screen,
        screen_max_side: 16,
        ..opts()
    };
    let img = decode(&encode(&red, ImageFormat::Png), &o).unwrap();
    assert!(
        near(px(&img, 8, 8), [255, 0, 0, 128], 2),
        "{:?}",
        px(&img, 8, 8)
    );
    let gray =
        DynamicImage::ImageLuma8(image::ImageBuffer::from_pixel(64, 32, image::Luma([90u8])));
    let img = decode(&encode(&gray, ImageFormat::Png), &o).unwrap();
    assert_eq!((img.width, img.height), (16, 8));
    assert!(near(px(&img, 3, 3), [90, 90, 90, 255], 1));
}

#[test]
fn full_request_that_exceeds_the_retained_cap_falls_back_to_a_smaller_screen_image() {
    let limits = Limits::default()
        .lower_max_buffer_bytes(100 * 100 * 4)
        .lower_max_full_bytes(100 * 100 * 4);
    let o = DecodeOptions {
        limits,
        level: Level::Full,
        ..opts()
    };
    let img = decode(&png(400, 400), &o).unwrap();
    assert_eq!(img.level, Level::Screen);
    assert!(img.byte_size() <= 100 * 100 * 4, "{}", img.byte_size());
    assert_eq!((img.source_width, img.source_height), (400, 400));
}

// ---- 완료 조건 2: 적대적 입력 ----------------------------------------------------

fn magic_samples() -> Vec<Vec<u8>> {
    vec![
        vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10],
        vec![0xFF, 0xD8, 0xFF],
        vec![0xFF, 0xD8, 0xFF, 0xE0],
        b"BM".to_vec(),
        b"GIF89a".to_vec(),
        b"RIFF\x04\0\0\0WEBP".to_vec(),
    ]
}

#[test]
fn empty_tiny_and_magic_only_inputs_fail_with_an_error_kind() {
    assert_eq!(kind(decode(&[], &opts())), ErrorKind::UnsupportedFormat);
    assert!(decode(&[0x42], &opts()).is_err());
    assert!(decode(&[0xFF], &opts()).is_err());
    for m in magic_samples() {
        let r = decode(&m, &opts());
        assert!(matches!(
            r.unwrap_err().kind,
            ErrorKind::Corrupt | ErrorKind::UnsupportedFormat
        ));
    }
}

#[test]
fn truncated_files_at_many_points_never_panic() {
    let samples = [
        png(40, 30),
        jpeg(40, 30),
        encode(
            &DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(gradient(40, 30, 255)).to_rgb8()),
            ImageFormat::Bmp,
        ),
        encode(
            &DynamicImage::ImageRgba8(gradient(40, 30, 255)),
            ImageFormat::WebP,
        ),
        encode(
            &DynamicImage::ImageRgba8(gradient(40, 30, 255)),
            ImageFormat::Gif,
        ),
    ];
    for s in &samples {
        for cut in (0..s.len()).step_by((s.len() / 40).max(1)) {
            match decode(&s[..cut], &opts()) {
                Ok(img) => assert_eq!(
                    img.still().map(|p| p.bytes.len() as u64),
                    Some(u64::from(img.width) * u64::from(img.height) * 4)
                ),
                Err(e) => assert!(!matches!(e.kind, ErrorKind::Internal), "cut {cut}: {e}"),
            }
        }
    }
}

#[test]
fn extension_mismatch_is_irrelevant_and_unknown_data_is_unsupported() {
    // .jpg라고 부르는 PNG도 내용으로 판별한다.
    assert!(decode(&png(8, 8), &opts()).is_ok());
    assert_eq!(
        kind(decode(b"this is plainly not an image at all", &opts())),
        ErrorKind::UnsupportedFormat
    );
    // HEIC(`ftypheic`)는 M10까지 지원 밖이다(SVG는 M9c에서 지원한다).
    assert_eq!(
        kind(decode(b"\0\0\0\x18ftypheic\0\0\0\0mif1heic", &opts())),
        ErrorKind::UnsupportedFormat
    );
    assert_eq!(
        kind(decode(b"<html><svg xmlns='x'/></html>", &opts())),
        ErrorKind::UnsupportedFormat
    );
}

#[test]
fn lying_headers_are_rejected_before_allocating() {
    let big = png_with_size(png(8, 8), 100_000, 100_000);
    assert_eq!(kind(decode(&big, &opts())), ErrorKind::TooLarge);
    let tall = png_with_size(png(8, 8), 1, 65_536);
    assert_eq!(kind(decode(&tall, &opts())), ErrorKind::TooLarge);
    let zero = png_with_size(png(8, 8), 0, 0);
    assert!(matches!(
        kind(decode(&zero, &opts())),
        ErrorKind::Corrupt | ErrorKind::UnsupportedFormat
    ));
    let t = Instant::now();
    // BMP 디코더는 자체 상한 위반을 형식 오류로 돌려준다. 어느 쪽이든 할당 전에 끝난다.
    assert!(matches!(
        kind(decode(&bmp_header_only(100_000, 100_000), &opts())),
        ErrorKind::TooLarge | ErrorKind::Corrupt
    ));
    assert!(decode(&bmp_header_only(0, 0), &opts()).is_err());
    assert!(t.elapsed() < Duration::from_secs(2));
}

#[test]
fn images_near_256_megapixels_are_refused_within_limits_without_allocating() {
    // 16000x16000 = 256,000,000 px(상한 이내)이지만 24비트 원본 버퍼만 768 MB라 진행 중 상한 512 MiB를 넘는다.
    let t = Instant::now();
    assert_eq!(
        kind(decode(&bmp_header_only(16_000, 16_000), &opts())),
        ErrorKind::OutOfMemory
    );
    // 16385^2 > 256 MP.
    assert_eq!(
        kind(decode(&bmp_header_only(16_385, 16_385), &opts())),
        ErrorKind::TooLarge
    );
    assert!(t.elapsed() < Duration::from_secs(2));
}

#[test]
fn decompression_bomb_png_is_refused_by_limits_and_a_lying_ihdr_does_not_hang() {
    let gray = DynamicImage::ImageLuma8(image::ImageBuffer::from_pixel(
        8192,
        8192,
        image::Luma([0u8]),
    ));
    let bomb = encode(&gray, ImageFormat::Png);
    assert!(
        bomb.len() * 100 < 64 * 1024 * 1024,
        "압축본은 풀린 크기의 1% 미만이어야 한다: {}",
        bomb.len()
    );
    let strict = DecodeOptions {
        limits: Limits::default().lower_max_pixels(1_000_000),
        ..opts()
    };
    assert_eq!(kind(decode(&bomb, &strict)), ErrorKind::TooLarge);
    let small_buffers = DecodeOptions {
        limits: Limits::default().lower_max_inflight_bytes(8 * 1024 * 1024),
        ..opts()
    };
    assert_eq!(kind(decode(&bomb, &small_buffers)), ErrorKind::OutOfMemory);
    // 헤더는 16x16인데 IDAT는 64 MB로 풀린다.
    let lying = png_with_size(bomb, 16, 16);
    let t = Instant::now();
    let r = decode(&lying, &opts());
    assert!(t.elapsed() < Duration::from_secs(5));
    if let Ok(img) = r {
        assert_eq!((img.width, img.height), (16, 16));
    }
}

#[test]
fn exif_with_out_of_range_offsets_and_cycles_does_not_panic_or_hang() {
    let tiff = |body: &[u8]| {
        let mut p = b"Exif\0\0II*\0".to_vec();
        p.extend_from_slice(body);
        p
    };
    let cases: Vec<Vec<u8>> = vec![
        tiff(&[0xF0, 0xFF, 0xFF, 0xFF]),          // IFD0 오프셋이 범위 밖
        tiff(&[8, 0, 0, 0, 0xFF, 0xFF, 1, 2, 3]), // 항목 수 65535, 데이터 없음
        tiff(&[8, 0, 0, 0, 0, 0, 8, 0, 0, 0]),    // 다음 IFD가 자기 자신(순환)
        tiff(&[
            8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 0xF0, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0,
        ]), // 값 오프셋 범위 밖
        b"Exif\0\0".to_vec(),
        b"Exif\0\0MM\0*".to_vec(),
    ];
    for c in cases {
        let t = Instant::now();
        let r = decode(&jpeg_with_segment(&jpeg(32, 16), 0xE1, &c), &opts()).unwrap();
        assert_eq!(r.orientation, Orientation::Normal);
        assert!(t.elapsed() < Duration::from_secs(2));
    }
}

#[test]
fn cancelled_token_stops_before_decoding() {
    let cancel = CancelToken::default();
    cancel.cancel();
    let o = DecodeOptions { cancel, ..opts() };
    assert_eq!(kind(decode(&png(8, 8), &o)), ErrorKind::Cancelled);
}

#[test]
fn plan_computes_levels_and_reservations_with_checked_math() {
    let info = ImageInfo {
        format: Format::Jpeg,
        width: 10_000,
        height: 10_000,
        native_bytes: 100_000_000,
        wide: false,
        rgba8: false,
        heavy: false,
        animated: false,
        float: false,
        scratch_bytes: 0,
    };
    // 100 MP: Full은 400 MB. 한 장 상한(256 MiB)과 별개인 Full 상한(512 MiB, 앱은 캐시의 3/4)이면 그대로 열고,
    // 8비트 RGB라 제자리로 늘려 진행 중 예약이 결과 크기(400 MB)뿐이다(원본 300 MB를 따로 두지 않는다).
    let rgb = ImageInfo {
        native_bytes: 300_000_000,
        ..info
    };
    let p = plan(&rgb, &opts()).unwrap();
    assert_eq!((p.level, p.retained_bytes), (Level::Full, 400_000_000));
    assert_eq!(p.transient_bytes, 400_000_000);
    // 1채널 원본은 제자리로 늘릴 수 없어 원본 + 결과가 함께 있다.
    let gray = plan(&info, &opts()).unwrap();
    assert_eq!(gray.transient_bytes, 100_000_000 + 400_000_000);
    // 캐시 512 MiB 앱: Full 상한 384 MiB = 402,653,184 B ≥ 400 MB → 열린다. 256 MiB로 낮추면 Screen으로 내려간다.
    let app_cap = DecodeOptions {
        limits: Limits::default().lower_max_full_bytes(384 * 1024 * 1024),
        level: Level::Full,
        ..opts()
    };
    assert_eq!(plan(&info, &app_cap).unwrap().level, Level::Full);
    let small = DecodeOptions {
        limits: Limits::default().lower_max_full_bytes(256 * 1024 * 1024),
        level: Level::Full,
        ..opts()
    };
    let p = plan(&info, &small).unwrap();
    assert_eq!(p.level, Level::Screen);
    assert!(u64::from(p.out_width) * u64::from(p.out_height) * 4 <= 256 * 1024 * 1024);
    assert_eq!(p.transient_bytes, 100_000_000 + p.retained_bytes);
    let screen = DecodeOptions {
        level: Level::Screen,
        screen_max_side: 1000,
        ..opts()
    };
    let p = plan(&info, &screen).unwrap();
    assert_eq!(
        (p.out_width, p.out_height, p.retained_bytes),
        (1000, 1000, 4_000_000)
    );
    // 진행 중 상한을 넘으면 메모리 부족.
    let tight = DecodeOptions {
        limits: Limits::default().lower_max_inflight_bytes(100_000_000),
        ..screen
    };
    assert_eq!(
        plan(&info, &tight).unwrap_err().kind,
        ErrorKind::OutOfMemory
    );
    // 곱셈 넘침.
    let huge = ImageInfo {
        native_bytes: u64::MAX,
        ..info
    };
    assert!(plan(&huge, &opts()).is_err());
    let rgba = ImageInfo {
        rgba8: true,
        heavy: false,
        animated: false,
        native_bytes: 100,
        width: 5,
        height: 5,
        ..info
    };
    assert_eq!(plan(&rgba, &opts()).unwrap().transient_bytes, 100);
}

#[test]
fn lying_jpeg_webp_and_gif_headers_are_refused_quickly_without_allocating() {
    let refused = |what: &str, bytes: Vec<u8>| {
        let t = Instant::now();
        let Err(e) = decode(&bytes, &opts()) else {
            panic!("{what}: 열리면 안 된다");
        };
        assert!(
            matches!(
                e.kind,
                ErrorKind::TooLarge | ErrorKind::OutOfMemory | ErrorKind::Corrupt
            ),
            "{what}: {e}"
        );
        assert!(t.elapsed() < Duration::from_secs(2), "{what}");
        e.kind
    };
    // JPEG SOF 65535x65535, 1x65535, 0x0.
    assert_eq!(
        refused("jpeg 65535²", jpeg_with_size(jpeg(16, 16), 65_535, 65_535)),
        ErrorKind::TooLarge
    );
    refused("jpeg 0x0", jpeg_with_size(jpeg(16, 16), 0, 0));
    // 1x65535는 한 변 상한 안이라 합법이다: 열리면 그 크기, 아니면 오류. 어느 쪽이든 2초 안.
    let t = Instant::now();
    match decode(&jpeg_with_size(jpeg(16, 16), 1, 65_535), &opts()) {
        Ok(img) => assert_eq!((img.width, img.height), (1, 65_535)),
        Err(e) => assert_ne!(e.kind, ErrorKind::Internal, "{e}"),
    }
    assert!(t.elapsed() < Duration::from_secs(2));
    // WebP: VP8 16383², VP8L 16384², VP8X 캔버스 2^24.
    refused("vp8 16383²", webp_lossy_header(16_383, 16_383));
    refused("vp8l 16384²", webp_lossless_header(16_384, 16_384));
    refused("vp8x canvas", webp_with_canvas(1 << 24, 1 << 24));
    refused("vp8x canvas wide", webp_with_canvas(1 << 24, 1));
    // GIF 논리 화면.
    assert_eq!(
        refused("gif 65535²", gif_with_screen(65_535, 65_535)),
        ErrorKind::TooLarge
    );
    refused("gif 0x0", gif_with_screen(0, 0));
}

// ---- S-M1: PNG iCCP 압축 폭탄 ------------------------------------------------------

#[test]
fn iccp_bomb_png_opens_as_srgb_without_inflating_the_profile() {
    // 0으로 채운 200 MiB 프로파일: 압축본은 작지만 풀면 200 MiB.
    let bomb = png_with_icc(vec![0u8; 200 * 1024 * 1024]);
    assert!(
        bomb.len() < 1024 * 1024,
        "작은 파일이어야 한다: {}",
        bomb.len()
    );
    let limits = opts().limits;
    let range = iccp_skip_range(&bomb, &limits).unwrap();
    assert!(range.is_some(), "폭탄 iCCP는 건너뛸 범위로 잡혀야 한다");
    let t = Instant::now();
    let img = decode(&bomb, &opts()).unwrap();
    assert!(img.color.icc.is_none());
    assert_eq!((img.width, img.height), (1, 1));
    assert_eq!(px(&img, 0, 0), [10, 20, 30, 255]);
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
}

/// 디코더가 실제로 읽게 될 바이트 전부.
fn input_bytes(bytes: &[u8], format: Format, limits: &Limits) -> Vec<u8> {
    use std::io::Read;
    let mut out = Vec::new();
    decoder_input(bytes, format, limits)
        .unwrap()
        .read_to_end(&mut out)
        .unwrap();
    out
}

#[test]
fn a_bomb_iccp_chunk_never_reaches_the_decoder_input() {
    // 배선 증명: `open`이 디코더에 주는 입력(`decoder_input`)에서 폭탄 청크가 빠져 있어야 한다.
    // (png 0.18은 풀림을 `max_alloc`으로 조용히 끊으므로 디코드 결과만으로는 건너뛰었는지 알 수 없다.)
    let l = opts().limits;
    let bomb = png_with_icc(vec![0u8; 8 * 1024 * 1024]);
    let at = bomb.windows(4).position(|w| w == b"iCCP").unwrap() - 4;
    let chunk = 12 + u32::from_be_bytes(bomb[at..at + 4].try_into().unwrap()) as usize;
    let fed = input_bytes(&bomb, Format::Png, &l);
    assert_eq!(fed.len(), bomb.len() - chunk);
    assert!(!fed.windows(4).any(|w| w == b"iCCP"));
    // 작은 프로파일·다른 형식은 그대로 넘긴다.
    let small = png_with_icc(vec![3u8; 3000]);
    assert_eq!(input_bytes(&small, Format::Png, &l), small);
    let jpg = jpeg(8, 8);
    assert_eq!(input_bytes(&jpg, Format::Jpeg, &l), jpg);
    // 건너뛴 입력으로도 이미지는 정상으로 열린다.
    assert_eq!(decode(&bomb, &opts()).unwrap().color.icc, None);
}

#[test]
fn small_png_icc_profile_is_kept_and_not_skipped() {
    let profile: Vec<u8> = (0..3000u32).map(|i| (i * 7) as u8).collect();
    let png = png_with_icc(profile.clone());
    assert_eq!(iccp_skip_range(&png, &opts().limits).unwrap(), None);
    let img = decode(&png, &opts()).unwrap();
    assert_eq!(img.color.icc.as_deref(), Some(profile.as_slice()));
}

#[test]
fn iccp_scan_is_bounded_to_the_input_and_ignores_other_formats() {
    let l = opts().limits;
    assert_eq!(iccp_skip_range(&jpeg(8, 8), &l).unwrap(), None);
    assert_eq!(iccp_skip_range(&[], &l).unwrap(), None);
    // 길이 칸이 입력보다 훨씬 큰 청크(거짓 길이)와 u32::MAX 길이: 입력 밖을 읽지 않고 끝난다.
    let mut lying = png(4, 4)[..8].to_vec();
    lying.extend_from_slice(&u32::MAX.to_be_bytes());
    lying.extend_from_slice(b"iCCP");
    lying.extend_from_slice(&[1; 16]);
    assert_eq!(iccp_skip_range(&lying, &l).unwrap(), None);
    for cut in 0..png_with_icc(vec![0; 100_000]).len().min(200) {
        let _ = iccp_skip_range(&png_with_icc(vec![0; 100_000])[..cut], &l);
    }
    // iCCP가 둘이면 png 디코더와 같이 손상으로 본다(첫째를 건너뛰어도 둘째가 살아나지 않게).
    let one = png_with_icc(vec![1u8; 5000]);
    let at = one.windows(4).position(|w| w == b"iCCP").unwrap() - 4;
    let len = u32::from_be_bytes(one[at..at + 4].try_into().unwrap()) as usize;
    let mut two = one[..at + 12 + len].to_vec();
    two.extend_from_slice(&one[at..at + 12 + len]);
    two.extend_from_slice(&one[at + 12 + len..]);
    assert_eq!(
        iccp_skip_range(&two, &l).unwrap_err().kind,
        ErrorKind::Corrupt
    );
}

#[test]
fn spliced_reader_reads_and_seeks_like_the_two_parts_joined() {
    use std::io::{BufRead, Read, Seek, SeekFrom};
    let data: Vec<u8> = (0..=255u8).collect();
    let mut s = Spliced::new(&data, Some(10..200));
    let mut all = Vec::new();
    s.read_to_end(&mut all).unwrap();
    let want: Vec<u8> = data[..10].iter().chain(&data[200..]).copied().collect();
    assert_eq!(all, want);
    assert_eq!(s.seek(SeekFrom::End(-3)).unwrap(), want.len() as u64 - 3);
    let mut tail = Vec::new();
    s.read_to_end(&mut tail).unwrap();
    assert_eq!(tail, &want[want.len() - 3..]);
    s.seek(SeekFrom::Start(8)).unwrap();
    assert_eq!(
        s.fill_buf().unwrap(),
        &data[8..10],
        "조각 경계에서 끊어 준다"
    );
    s.consume(2);
    assert_eq!(s.stream_position().unwrap(), 10);
    let mut b = [0u8; 2];
    s.read_exact(&mut b).unwrap();
    assert_eq!(b, [200, 201]);
    assert_eq!(s.seek(SeekFrom::Current(-12)).unwrap(), 0);
    assert!(s.seek(SeekFrom::Current(-1)).is_err());
    assert_eq!(s.seek(SeekFrom::Start(10_000)).unwrap(), 10_000);
    assert_eq!(s.read(&mut b).unwrap(), 0);
    // 건너뛸 범위가 없거나 입력 밖이면 원본 그대로.
    let mut plain = Vec::new();
    Spliced::new(&data, None).read_to_end(&mut plain).unwrap();
    assert_eq!(plain, data);
    let mut oob = Vec::new();
    Spliced::new(&data, Some(300..400))
        .read_to_end(&mut oob)
        .unwrap();
    assert_eq!(oob, data);
}

// ---- S-M3: 내부 버퍼 여유와 진행형 JPEG 판별 ------------------------------------------

#[test]
fn heavy_formats_reserve_a_quarter_more_for_internal_buffers() {
    let info = ImageInfo {
        format: Format::Jpeg,
        width: 100,
        height: 100,
        native_bytes: 30_000,
        wide: false,
        rgba8: false,
        heavy: false,
        animated: false,
        float: false,
        scratch_bytes: 0,
    };
    let light = plan(&info, &opts()).unwrap().transient_bytes;
    let heavy = plan(
        &ImageInfo {
            heavy: true,
            ..info
        },
        &opts(),
    )
    .unwrap()
    .transient_bytes;
    // 작은 이미지는 제자리 변환을 쓰지 않는다(원본 + RGBA 결과).
    assert_eq!(light, 30_000 + 40_000);
    assert_eq!(heavy, light + light / 4);
    // 여유까지 더해 한도를 넘으면 거부.
    let tight = DecodeOptions {
        limits: Limits::default().lower_max_inflight_bytes(light + 1),
        ..opts()
    };
    assert!(plan(&info, &tight).is_ok());
    assert_eq!(
        plan(
            &ImageInfo {
                heavy: true,
                ..info
            },
            &tight
        )
        .unwrap_err()
        .kind,
        ErrorKind::OutOfMemory
    );
}

#[test]
fn probe_marks_progressive_jpeg_and_webp_as_heavy_but_not_baseline_jpeg_or_png() {
    let base = jpeg(32, 32);
    assert!(!ImageDecoder.probe(&base, &opts().limits).unwrap().heavy);
    assert!(!is_progressive_jpeg(&base));
    // SOF0 → SOF2로 표지만 바꾼 머리(프로그레시브 표시).
    let sof = base.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    let mut prog = base.clone();
    prog[sof + 1] = 0xC2;
    assert!(is_progressive_jpeg(&prog));
    assert!(!is_progressive_jpeg(&[0xFF, 0xD8]));
    assert!(!is_progressive_jpeg(&[]));
    assert!(!is_progressive_jpeg(&[0xFF, 0xD8, 0xFF, 0xE0, 0xFF, 0xFF]));
    let webp = encode(
        &DynamicImage::ImageRgba8(gradient(8, 8, 255)),
        ImageFormat::WebP,
    );
    assert!(ImageDecoder.probe(&webp, &opts().limits).unwrap().heavy);
    assert!(
        !ImageDecoder
            .probe(&png(8, 8), &opts().limits)
            .unwrap()
            .heavy
    );
}

// ---- 완료 조건 3: 속성 기반(고정 시드 변형) ---------------------------------------

#[test]
fn mutated_valid_files_never_panic_and_stay_within_limits() {
    let seeds = [
        png(24, 16),
        jpeg_with_orientation(24, 16, 6),
        encode(
            &DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(gradient(24, 16, 255)).to_rgb8()),
            ImageFormat::Bmp,
        ),
        encode(
            &DynamicImage::ImageRgba8(gradient(24, 16, 200)),
            ImageFormat::WebP,
        ),
        encode(
            &DynamicImage::ImageRgba8(gradient(24, 16, 255)),
            ImageFormat::Gif,
        ),
    ];
    let limits = Limits::default()
        .lower_max_pixels(4_000_000)
        .lower_max_inflight_bytes(64 * 1024 * 1024);
    let o = DecodeOptions { limits, ..opts() };
    let mut rng = Lcg(0x5EED_1234);
    let start = Instant::now();
    for seed in &seeds {
        for _ in 0..300 {
            let mut m = seed.clone();
            match rng.below(5) {
                0 => {
                    let i = rng.below(m.len());
                    m[i] ^= 1 << rng.below(8);
                }
                1 => m.truncate(rng.below(m.len())),
                2 => m.extend((0..rng.below(64)).map(|_| rng.next() as u8)),
                3 => {
                    let i = rng.below(m.len());
                    let n = rng.below(16).min(m.len() - i);
                    for b in &mut m[i..i + n] {
                        *b = rng.next() as u8;
                    }
                }
                _ => {
                    let i = rng.below(m.len().min(64));
                    m[i] = rng.next() as u8; // 머리 부분을 집중 변형
                }
            }
            match decode(&m, &o) {
                Ok(img) => {
                    let want = u64::from(img.width) * u64::from(img.height) * 4;
                    assert_eq!(img.still().map(|p| p.bytes.len() as u64), Some(want));
                    assert!(want <= o.limits.max_buffer_bytes());
                }
                Err(e) => assert_ne!(e.kind, ErrorKind::Internal, "{e}"),
            }
        }
    }
    assert!(start.elapsed() < Duration::from_secs(60));
}

#[test]
fn a_large_rgb_image_is_expanded_in_place_with_exact_pixels_at_full_level() {
    // 16 MP 이상 8비트 RGB를 줄이지 않고 열면 RGBA 버퍼에서 제자리로 늘린다(결과는 같아야 한다).
    let (w, h) = (4000u32, 4000u32);
    let rgb = image::RgbImage::from_fn(w, h, |x, y| {
        image::Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8])
    });
    let bytes = encode(&DynamicImage::ImageRgb8(rgb.clone()), ImageFormat::Bmp);
    let o = DecodeOptions {
        level: Level::Full,
        ..opts()
    };
    let img = decode(&bytes, &o).unwrap();
    assert_eq!((img.level, img.width, img.height), (Level::Full, w, h));
    let p = img.still().unwrap();
    assert_eq!(p.bytes.len() as u64, u64::from(w) * u64::from(h) * 4);
    for (x, y) in [
        (0, 0),
        (1, 0),
        (3999, 0),
        (0, 3999),
        (3999, 3999),
        (1234, 2345),
        (2000, 2000),
    ] {
        let want = rgb.get_pixel(x, y).0;
        assert_eq!(
            p.rgba8_at(x, y),
            Some([want[0], want[1], want[2], 255]),
            "({x},{y})"
        );
    }
    // 같은 이미지를 Screen(줄임)으로 열어도 따로 동작한다.
    let s = decode(
        &bytes,
        &DecodeOptions {
            level: Level::Screen,
            screen_max_side: 1000,
            ..opts()
        },
    )
    .unwrap();
    assert_eq!((s.level, s.width, s.height), (Level::Screen, 1000, 1000));
}

#[test]
fn an_animated_plan_reserves_the_decoder_canvases_on_top_of_the_source_bytes() {
    // 애니메이션 디코더는 합성 캔버스·직전 캔버스·돌려주는 프레임, 캔버스 3장을 더 쥔다(D-41). 0장으로 잡으면 진행 중
    // 예약이 실제보다 작아 512 MiB 상한이 새는데도 다른 시험이 모르던 자리다.
    let gif = ImageInfo {
        format: Format::Gif,
        width: 100,
        height: 100,
        native_bytes: 40_000,
        wide: false,
        rgba8: true,
        heavy: false,
        animated: true,
        float: false,
        scratch_bytes: 0,
    };
    let still = ImageInfo {
        animated: false,
        ..gif
    };
    assert_eq!(plan(&still, &opts()).unwrap().transient_bytes, 40_000);
    let p = plan(&gif, &opts()).unwrap();
    assert_eq!(
        p.transient_bytes,
        40_000 + 3 * 40_000,
        "원본 캔버스 + 디코더 캔버스 3장"
    );
    assert_eq!(p.retained_bytes, 40_000);
    // 경계: 정확히 한도면 통과, 1바이트 모자라면 메모리 부족(3장이 실제로 셈에 들어간다).
    let at = |limit: u64| DecodeOptions {
        limits: Limits::default().lower_max_inflight_bytes(limit),
        ..opts()
    };
    assert!(plan(&gif, &at(160_000)).is_ok());
    assert_eq!(
        plan(&gif, &at(159_999)).unwrap_err().kind,
        ErrorKind::OutOfMemory
    );
}

// ---- 기본 꺼짐 기능(`avif`·`svg`)이 꺼진 빌드의 동작 고정(D-152·D-158) --------------------------------

#[cfg(not(all(feature = "avif", feature = "svg")))]
fn feature_off_message_is_korean_and_english(e: &ViewerError) {
    assert_eq!(e.kind, ErrorKind::FeatureOff, "{e:?}");
    let ko = crate::i18n::text(crate::i18n::Lang::Ko, e.kind.msg_key());
    let en = crate::i18n::text(crate::i18n::Lang::En, e.kind.msg_key());
    assert!(ko.contains("이 빌드"), "{ko}");
    assert!(en.contains("this build"), "{en}");
}

#[cfg(not(feature = "avif"))]
#[test]
fn an_avif_file_is_recognized_but_reports_the_feature_off_message_without_decoding() {
    let avif = b"\0\0\0\x18ftypavif\0\0\0\0avifmif1\0\0\0\x10meta\xFF\xFF\xFF\xF0";
    assert_eq!(guess(avif).unwrap(), Format::Avif);
    feature_off_message_is_korean_and_english(&decode(avif, &opts()).unwrap_err());
    feature_off_message_is_korean_and_english(
        &ImageDecoder.probe(avif, &Limits::default()).unwrap_err(),
    );
}

#[cfg(not(feature = "svg"))]
#[test]
fn an_svg_or_svgz_file_is_recognized_but_reports_the_feature_off_message() {
    let svg = b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"><rect width=\"9\" height=\"9\"/></svg>";
    assert_eq!(guess(svg).unwrap(), Format::Svg);
    feature_off_message_is_korean_and_english(&decode(svg, &opts()).unwrap_err());
    feature_off_message_is_korean_and_english(
        &ImageDecoder.probe(svg, &Limits::default()).unwrap_err(),
    );
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut z, svg).unwrap();
    let z = z.finish().unwrap();
    assert_eq!(guess(&z).unwrap(), Format::Svg);
    feature_off_message_is_korean_and_english(&decode(&z, &opts()).unwrap_err());
}
