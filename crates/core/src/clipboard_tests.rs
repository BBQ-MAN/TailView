use super::*;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::orientation::Orientation;
use crate::pixels::{PixelBuffer, PixelFormat};
use crate::testutil::TempDir;
use crate::view::{Rect, Vec2};

const ALL: [Orientation; 8] = [
    Orientation::Normal,
    Orientation::FlipH,
    Orientation::Rotate180,
    Orientation::FlipV,
    Orientation::Transpose,
    Orientation::Rotate90,
    Orientation::Transverse,
    Orientation::Rotate270,
];

/// 픽셀마다 다른 값을 가진 w×h RGBA.
fn pattern(w: u32, h: u32) -> PixelBuffer {
    let mut bytes = Vec::new();
    for y in 0..h {
        for x in 0..w {
            bytes.extend_from_slice(&[x as u8 * 3, y as u8 * 5, (x + y) as u8, 255]);
        }
    }
    PixelBuffer {
        format: PixelFormat::Rgba8,
        width: w,
        height: h,
        bytes,
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect {
        min: Vec2::new(x, y),
        size: Vec2::new(w, h),
    }
}

fn kind<T>(r: Result<T, crate::ViewerError>) -> ErrorKind {
    r.err().expect("오류여야 한다").kind
}

// ---- 클립보드에서 들어오는 비트맵(A4) ----

#[test]
fn a_tight_bitmap_is_accepted_as_is() {
    let p = pattern(3, 2);
    let c = ClipImage::from_clipboard(3, 2, 12, &p.bytes, &Limits::default()).unwrap();
    assert_eq!((c.width, c.height), (3, 2));
    assert_eq!(c.rgba, p.bytes);
}

#[test]
fn a_padded_stride_is_repacked_without_the_padding() {
    let p = pattern(3, 2);
    let mut padded = Vec::new();
    for row in p.bytes.chunks(12) {
        padded.extend_from_slice(row);
        padded.extend_from_slice(&[0xEE; 8]);
    }
    let c = ClipImage::from_clipboard(3, 2, 20, &padded, &Limits::default()).unwrap();
    assert_eq!(c.rgba, p.bytes);
    // 마지막 줄 뒤의 패딩이 없어도 된다.
    let c =
        ClipImage::from_clipboard(3, 2, 20, padded.get(..32).unwrap(), &Limits::default()).unwrap();
    assert_eq!(c.rgba, p.bytes);
}

#[test]
fn bad_sizes_strides_and_lengths_are_rejected_before_any_big_allocation() {
    let l = Limits::default();
    let data = vec![0u8; 64];
    assert_eq!(
        kind(ClipImage::from_clipboard(0, 0, 0, &[], &l)),
        ErrorKind::Corrupt
    );
    assert_eq!(
        kind(ClipImage::from_clipboard(4, 0, 16, &data, &l)),
        ErrorKind::Corrupt
    );
    assert_eq!(
        kind(ClipImage::from_clipboard(0, 4, 16, &data, &l)),
        ErrorKind::Corrupt
    );
    // 한 줄보다 짧은 stride
    assert_eq!(
        kind(ClipImage::from_clipboard(4, 2, 15, &data, &l)),
        ErrorKind::Corrupt
    );
    // 데이터가 모자람
    assert_eq!(
        kind(ClipImage::from_clipboard(4, 4, 16, &data[..63], &l)),
        ErrorKind::Corrupt
    );
    // 거대·넘치는 값: 선언만 크고 데이터는 없다 → 상한에서 막힌다.
    for (w, h) in [
        (u32::MAX, u32::MAX),
        (65_536, 1),
        (1, 65_536),
        (60_000, 60_000),
        (20_000, 20_000),
    ] {
        assert_eq!(
            kind(ClipImage::from_clipboard(w, h, w as usize * 4, &data, &l)),
            ErrorKind::TooLarge,
            "{w}x{h}"
        );
    }
    assert_eq!(
        kind(ClipImage::from_clipboard(4, 4, usize::MAX, &data, &l)),
        ErrorKind::Corrupt
    );
    assert_eq!(
        kind(ClipImage::from_clipboard(4, 4, usize::MAX / 2, &data, &l)),
        ErrorKind::Corrupt
    );
}

#[test]
fn the_configured_limits_apply_to_clipboard_images() {
    let l = Limits::default().lower_max_pixels(100).lower_max_side(50);
    let data = vec![0u8; 4 * 200];
    assert_eq!(
        kind(ClipImage::from_clipboard(11, 10, 44, &data, &l)),
        ErrorKind::TooLarge
    );
    assert_eq!(
        kind(ClipImage::from_clipboard(60, 1, 240, &data, &l)),
        ErrorKind::TooLarge
    );
    assert!(ClipImage::from_clipboard(10, 10, 40, &data, &l).is_ok());
    let tiny = Limits::default().lower_max_buffer_bytes(100);
    assert_eq!(
        kind(ClipImage::from_clipboard(10, 10, 40, &data, &tiny)),
        ErrorKind::TooLarge
    );
}

// ---- 이미지 복사: 방향 반영 ----

#[test]
fn from_buffer_applies_the_orientation_and_validates_the_buffer() {
    let p = pattern(3, 2);
    let c = ClipImage::from_buffer(&p, Orientation::Rotate90, &Limits::default()).unwrap();
    assert_eq!((c.width, c.height), (2, 3));
    // 왼쪽 위 픽셀은 시계 방향 90도에서 오른쪽 위로 간다.
    assert_eq!(c.pixel(1, 0), p.rgba8_at(0, 0));
    let mut bad = p.clone();
    bad.bytes.pop();
    assert_eq!(
        kind(ClipImage::from_buffer(
            &bad,
            Orientation::Normal,
            &Limits::default()
        )),
        ErrorKind::Corrupt
    );
    let mut f16 = p;
    f16.format = PixelFormat::Rgba16;
    assert_eq!(
        kind(ClipImage::from_buffer(
            &f16,
            Orientation::Normal,
            &Limits::default()
        )),
        ErrorKind::UnsupportedFormat
    );
    let big = Limits::default().lower_max_buffer_bytes(10);
    assert_eq!(
        kind(ClipImage::from_buffer(
            &pattern(3, 2),
            Orientation::Normal,
            &big
        )),
        ErrorKind::TooLarge
    );
}

// ---- 보이는 그대로 ----

#[test]
fn a_fit_view_shows_the_whole_image_scaled_to_the_screen() {
    let (r, out) = visible_region(
        2000,
        1000,
        rect(0.0, 100.0, 800.0, 400.0),
        Vec2::new(800.0, 600.0),
        1.0,
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(
        r,
        Region {
            x: 0,
            y: 0,
            w: 2000,
            h: 1000
        }
    );
    assert_eq!(out, (800, 400));
}

#[test]
fn a_zoomed_view_crops_to_what_is_on_screen() {
    let (r, out) = visible_region(
        2000,
        1000,
        rect(-400.0, -100.0, 3200.0, 1600.0),
        Vec2::new(800.0, 600.0),
        1.0,
        &Limits::default(),
    )
    .unwrap();
    assert_eq!((r.x, r.y, r.w, r.h), (250, 62, 500, 376));
    assert_eq!(out, (800, 600));
    // 레티나는 화면 픽셀이 두 배.
    let (_, out) = visible_region(
        2000,
        1000,
        rect(-400.0, -100.0, 3200.0, 1600.0),
        Vec2::new(800.0, 600.0),
        2.0,
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(out, (1600, 1200));
}

#[test]
fn nothing_visible_or_nonsense_geometry_gives_none() {
    let vp = Vec2::new(800.0, 600.0);
    let l = Limits::default();
    assert!(visible_region(100, 100, rect(900.0, 0.0, 100.0, 100.0), vp, 1.0, &l).is_none());
    assert!(visible_region(100, 100, rect(0.0, 0.0, 0.0, 0.0), vp, 1.0, &l).is_none());
    assert!(visible_region(0, 100, rect(0.0, 0.0, 10.0, 10.0), vp, 1.0, &l).is_none());
    for bad in [f32::NAN, f32::INFINITY, -1.0] {
        if !bad.is_sign_negative() || bad.is_nan() {
            assert!(visible_region(100, 100, rect(bad, 0.0, 100.0, 100.0), vp, 1.0, &l).is_none());
        }
        assert!(visible_region(100, 100, rect(0.0, 0.0, bad, 100.0), vp, 1.0, &l).is_none());
        assert!(visible_region(100, 100, rect(0.0, 0.0, 100.0, 100.0), vp, bad, &l).is_none());
        assert!(
            visible_region(
                100,
                100,
                rect(0.0, 0.0, 100.0, 100.0),
                Vec2::new(bad, 600.0),
                1.0,
                &l
            )
            .is_none()
        );
    }
}

#[test]
fn the_output_is_capped_by_the_pixel_limit() {
    let l = Limits::default().lower_max_pixels(10_000);
    assert!(
        visible_region(
            100,
            100,
            rect(0.0, 0.0, 800.0, 600.0),
            Vec2::new(800.0, 600.0),
            1.0,
            &l
        )
        .is_none()
    );
}

#[test]
fn rendering_a_region_equals_cropping_the_fully_oriented_image_for_all_eight_orientations() {
    let src = pattern(7, 5);
    let l = Limits::default();
    for o in ALL {
        let full = ClipImage::from_buffer(&src, o, &l).unwrap();
        let (dw, dh) = (full.width, full.height);
        // 배율 1: 화면 (0,0)~(4,3)에 이미지의 (2,1)~(6,4) 영역이 보인다.
        let r = rect(-2.0, -1.0, dw as f32, dh as f32);
        let got = render_visible(&src, o, r, Vec2::new(4.0, 3.0), 1.0, &l).unwrap();
        assert_eq!(
            (got.width, got.height),
            (4.min(dw - 2), 3.min(dh - 1)),
            "{o:?}"
        );
        for y in 0..got.height {
            for x in 0..got.width {
                assert_eq!(got.pixel(x, y), full.pixel(x + 2, y + 1), "{o:?} ({x},{y})");
            }
        }
    }
}

#[test]
fn rendering_scales_to_the_screen_size_and_keeps_alpha() {
    let mut src = pattern(10, 10);
    src.bytes.chunks_mut(4).for_each(|p| p[3] = 128);
    let got = render_visible(
        &src,
        Orientation::Normal,
        rect(0.0, 0.0, 20.0, 20.0),
        Vec2::new(20.0, 20.0),
        1.0,
        &Limits::default(),
    )
    .unwrap();
    assert_eq!((got.width, got.height), (20, 20));
    assert!(got.rgba.chunks(4).all(|p| p[3] == 128));
    assert_eq!(
        kind(render_visible(
            &src,
            Orientation::Normal,
            rect(500.0, 0.0, 20.0, 20.0),
            Vec2::new(20.0, 20.0),
            1.0,
            &Limits::default()
        )),
        ErrorKind::NotFound
    );
}

// ---- 인코딩·저장(K8) ----

#[test]
fn png_round_trips_pixel_exactly_without_any_metadata() {
    let src = pattern(6, 4);
    let c = ClipImage::from_buffer(&src, Orientation::Normal, &Limits::default()).unwrap();
    let png = c.to_png().unwrap();
    let back = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(back.as_raw(), &src.bytes);
    for tag in [&b"eXIf"[..], b"Exif", b"GPS", b"iTXt", b"tEXt"] {
        assert!(!png.windows(tag.len()).any(|w| w == tag), "{tag:?}");
    }
}

#[test]
fn jpeg_composites_transparency_on_white_and_has_no_exif() {
    let mut src = pattern(16, 16);
    src.bytes.chunks_mut(4).for_each(|p| p.fill(0));
    let c = ClipImage::from_buffer(&src, Orientation::Normal, &Limits::default()).unwrap();
    let jpg = c.to_jpeg(90).unwrap();
    assert_eq!(&jpg[..2], &[0xFFu8, 0xD8][..]);
    assert!(!jpg.windows(4).any(|w| w == b"Exif"));
    let back = image::load_from_memory(&jpg).unwrap().to_rgb8();
    assert!(
        back.pixels().all(|p| p.0.iter().all(|&v| v > 240)),
        "투명은 흰색으로"
    );
}

#[test]
fn save_format_comes_from_the_file_name() {
    assert_eq!(SaveFormat::from_name("a.PNG"), Some(SaveFormat::Png));
    assert_eq!(SaveFormat::from_name("a.jpg"), Some(SaveFormat::Jpeg));
    assert_eq!(SaveFormat::from_name("a.JPEG"), Some(SaveFormat::Jpeg));
    assert_eq!(SaveFormat::from_name("a.bmp"), None);
    assert_eq!(SaveFormat::from_name("noext"), None);
}

#[test]
fn saving_writes_atomically_and_respects_the_overwrite_choice() {
    let d = TempDir::new();
    let c =
        ClipImage::from_buffer(&pattern(5, 5), Orientation::Normal, &Limits::default()).unwrap();
    let p = save_image(&c, &d.path().join("out.png"), false).unwrap();
    assert!(image::open(&p).is_ok());
    // 확인 없이는 덮어쓰지 않는다.
    assert_eq!(
        kind(save_image(&c, &d.path().join("out.png"), false)),
        ErrorKind::AlreadyExists
    );
    save_image(&c, &d.path().join("out.png"), true).unwrap();
    assert_eq!(
        kind(save_image(&c, &d.path().join("out.bmp"), true)),
        ErrorKind::UnsupportedFormat
    );
    assert_eq!(
        kind(save_image(&c, &d.path().join("con.png"), true)),
        ErrorKind::BadName
    );
    let names: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

/// Rust 리뷰 M-8: 덮어쓰지 않는 저장은 이름이 이미 있으면 인코딩 전에 `AlreadyExists`다(인코딩이 실패할 이미지로 확인).
#[test]
fn saving_without_replace_refuses_an_existing_name_before_encoding() {
    let d = TempDir::new();
    let taken = d.write("out.png", b"mine");
    let broken = ClipImage {
        width: 4,
        height: 4,
        rgba: Vec::new(), // 인코딩하면 실패한다
    };
    let e = save_image(&broken, &taken, false).unwrap_err();
    assert_eq!(e.kind, ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&taken).unwrap(), b"mine");
    // 이름이 비어 있으면 인코딩까지 가고, 크기가 어긋난 버퍼는 패닉이 아니라 오류다.
    let e = save_image(&broken, &d.path().join("new.png"), false).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Corrupt);
    assert_eq!(broken.to_jpeg(90).unwrap_err().kind, ErrorKind::Corrupt);
}
