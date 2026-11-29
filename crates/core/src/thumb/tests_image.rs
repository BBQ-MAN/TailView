//! 썸네일 만들기: 크기 상한·방향·알파·애니메이션 포스터·잘못된 버퍼.

use super::make::{MAX_THUMB_SIDE, make_thumb};
use crate::animation::testgen as anim;
use crate::error::ErrorKind;
use crate::orientation::Orientation;
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat};

fn still(w: u32, h: u32, bytes: Vec<u8>, o: Orientation) -> DecodedImage {
    DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: w,
            height: h,
            bytes,
        }),
        width: w,
        height: h,
        source_width: w * 4,
        source_height: h * 4,
        color: ColorInfo::default(),
        orientation: o,
        level: Level::Screen,
    }
}

/// 픽셀마다 (x, y)를 R·G에 넣은 그림.
fn coords(w: u32, h: u32) -> Vec<u8> {
    (0..h)
        .flat_map(|y| (0..w).flat_map(move |x| [x as u8, y as u8, 7, 255]))
        .collect()
}

#[test]
fn a_small_image_is_kept_as_is_with_its_alpha() {
    let mut px = coords(3, 2);
    px[3] = 10; // 첫 픽셀 반투명
    let t = make_thumb(
        &still(3, 2, px.clone(), Orientation::Normal),
        MAX_THUMB_SIDE,
    )
    .unwrap();
    assert_eq!((t.width, t.height), (3, 2));
    assert_eq!(t.rgba, px);
    assert_eq!(t.rgba.get(3), Some(&10), "알파가 곱해지지 않고 그대로");
    assert_eq!((t.source_width, t.source_height), (12, 8));
    assert_eq!(t.byte_size(), 24);
}

#[test]
fn a_big_buffer_is_shrunk_so_the_long_side_is_at_most_the_limit_keeping_the_aspect() {
    let t = make_thumb(
        &still(1000, 500, vec![200; 1000 * 500 * 4], Orientation::Normal),
        256,
    )
    .unwrap();
    assert_eq!((t.width, t.height), (256, 128));
    assert_eq!(t.rgba.len(), 256 * 128 * 4);
    assert!(t.rgba.iter().all(|&b| b == 200), "단색은 줄여도 단색");
    let tall = make_thumb(
        &still(10, 3000, vec![0; 10 * 3000 * 4], Orientation::Normal),
        256,
    )
    .unwrap();
    assert_eq!((tall.width, tall.height), (1, 256), "한 변은 최소 1");
}

#[test]
fn orientation_is_applied_to_the_pixels_for_all_eight_values() {
    // 3x2: 위 줄 (0,0)(1,0)(2,0), 아래 줄 (0,1)(1,1)(2,1).
    let at = |t: &super::Thumb, x: u32, y: u32| {
        let i = ((y * t.width + x) * 4) as usize;
        (t.rgba[i], t.rgba[i + 1])
    };
    let make = |o| make_thumb(&still(3, 2, coords(3, 2), o), 256).unwrap();
    let n = make(Orientation::Normal);
    assert_eq!((n.width, n.height, at(&n, 2, 0)), (3, 2, (2, 0)));
    let fh = make(Orientation::FlipH);
    assert_eq!(at(&fh, 0, 0), (2, 0));
    let r180 = make(Orientation::Rotate180);
    assert_eq!(at(&r180, 0, 0), (2, 1));
    let fv = make(Orientation::FlipV);
    assert_eq!(at(&fv, 0, 0), (0, 1));
    // 시계 방향 90도(EXIF 6): 2x3, 왼쪽 위에는 원본 왼쪽 아래.
    let r90 = make(Orientation::Rotate90);
    assert_eq!((r90.width, r90.height), (2, 3));
    assert_eq!(at(&r90, 0, 0), (0, 1));
    assert_eq!(at(&r90, 1, 0), (0, 0));
    assert_eq!(at(&r90, 1, 2), (2, 0));
    let r270 = make(Orientation::Rotate270);
    assert_eq!(at(&r270, 0, 0), (2, 0));
    assert_eq!(at(&r270, 1, 2), (0, 1));
    let tr = make(Orientation::Transpose);
    assert_eq!((tr.width, tr.height, at(&tr, 1, 0)), (2, 3, (0, 1)));
    let tv = make(Orientation::Transverse);
    assert_eq!(at(&tv, 0, 0), (2, 1));
    assert_eq!(at(&tv, 1, 2), (0, 0));
}

#[test]
fn a_rotated_thumbnail_keeps_the_limit_on_the_displayed_long_side() {
    let t = make_thumb(
        &still(800, 400, vec![9; 800 * 400 * 4], Orientation::Rotate90),
        256,
    )
    .unwrap();
    assert_eq!((t.width, t.height), (128, 256));
}

#[test]
fn an_animation_uses_its_poster_frame() {
    let frames = [
        anim::GifFrame::solid(0, 0, 4, 4, 1, 1),
        anim::GifFrame::solid(0, 0, 4, 4, 2, 1),
    ];
    let bytes = anim::gif(
        4,
        4,
        [[0; 3], [255, 0, 0], [0, 255, 0], [0, 0, 255]],
        Some(0),
        &frames,
    );
    let img = crate::decode::decode(&bytes, &Default::default()).unwrap();
    assert!(img.animation().is_some());
    let t = make_thumb(&img, 256).unwrap();
    assert_eq!((t.width, t.height), (4, 4));
}

#[test]
fn a_buffer_that_does_not_match_its_size_or_format_is_rejected_not_indexed() {
    let short = still(10, 10, vec![0; 12], Orientation::Normal);
    assert_eq!(
        make_thumb(&short, 256).unwrap_err().kind,
        ErrorKind::Corrupt
    );
    let mut wide = still(1, 1, vec![0; 8], Orientation::Normal);
    if let Frames::Still(p) = &mut wide.frames {
        p.format = PixelFormat::Rgba16;
    }
    assert_eq!(
        make_thumb(&wide, 256).unwrap_err().kind,
        ErrorKind::UnsupportedFormat
    );
    let zero = still(0, 5, vec![], Orientation::Normal);
    assert_eq!(make_thumb(&zero, 256).unwrap_err().kind, ErrorKind::Corrupt);
    assert_eq!(
        make_thumb(&still(2, 2, vec![0; 16], Orientation::Normal), 0)
            .unwrap()
            .width,
        1
    );
}
