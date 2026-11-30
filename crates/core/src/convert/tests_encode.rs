use super::*;
use crate::convert::exif::{SourceExif, extract_exif};
use crate::convert::tests_exif_helpers::exif_with_orientation;
use crate::decode::{DecodeOptions, Format, decode};

fn gradient(w: u32, h: u32, alpha: u8) -> Vec<u8> {
    crate::testutil::gradient(w, h, alpha).into_raw()
}

fn decode_back(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let img = decode(bytes, &DecodeOptions::default()).unwrap();
    let p = img.still().unwrap().clone();
    (p.width, p.height, p.bytes)
}

fn enc(fmt: OutFormat, rgba: &[u8], size: (u32, u32), exif: Option<&[u8]>) -> Encoded {
    encode(rgba, size, fmt, 90, exif).unwrap()
}

#[test]
fn lossless_formats_round_trip_pixel_exact_with_alpha() {
    let px = gradient(17, 13, 200);
    for fmt in [
        OutFormat::Png,
        OutFormat::WebP,
        OutFormat::Tiff,
        OutFormat::Qoi,
    ] {
        let e = enc(fmt, &px, (17, 13), None);
        let (w, h, back) = decode_back(&e.bytes);
        assert_eq!((w, h), (17, 13), "{fmt:?}");
        assert_eq!(back, px, "{fmt:?}");
    }
}

#[test]
fn rgb_formats_round_trip_pixel_exact_when_opaque() {
    let px = gradient(9, 7, 255);
    let e = enc(OutFormat::Bmp, &px, (9, 7), None);
    let (w, h, back) = decode_back(&e.bytes);
    assert_eq!((w, h), (9, 7));
    assert_eq!(back, px);
}

#[test]
fn jpeg_is_close_and_quality_changes_the_size() {
    let px = gradient(64, 48, 255);
    let hi = encode(&px, (64, 48), OutFormat::Jpeg, 95, None).unwrap();
    let lo = encode(&px, (64, 48), OutFormat::Jpeg, 10, None).unwrap();
    assert!(lo.bytes.len() < hi.bytes.len());
    let (w, h, back) = decode_back(&hi.bytes);
    assert_eq!((w, h), (64, 48));
    let err: u64 = back
        .iter()
        .zip(&px)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    assert!(
        err / (px.len() as u64) <= 4,
        "평균 오차 {}",
        err / px.len() as u64
    );
}

#[test]
fn jpeg_quality_is_clamped_not_rejected() {
    let px = gradient(8, 8, 255);
    assert!(encode(&px, (8, 8), OutFormat::Jpeg, 0, None).is_ok());
    assert!(encode(&px, (8, 8), OutFormat::Jpeg, 255, None).is_ok());
}

#[test]
fn gif_is_a_single_decodable_frame_of_the_same_size() {
    let px = gradient(20, 10, 255);
    let e = enc(OutFormat::Gif, &px, (20, 10), None);
    assert!(e.bytes.starts_with(b"GIF8"));
    let (w, h, _) = decode_back(&e.bytes);
    assert_eq!((w, h), (20, 10));
}

#[test]
fn a_buffer_that_does_not_match_the_size_is_an_error_for_every_format() {
    for fmt in OutFormat::ALL {
        assert!(encode(&[0; 11], (2, 2), fmt, 90, None).is_err(), "{fmt:?}");
        assert!(encode(&[], (0, 0), fmt, 90, None).is_err(), "{fmt:?}");
    }
}

#[test]
fn exif_is_embedded_in_jpeg_png_and_webp() {
    let block = exif_with_orientation(true, 1);
    let px = gradient(16, 16, 255);
    for (fmt, kind) in [
        (OutFormat::Jpeg, Format::Jpeg),
        (OutFormat::Png, Format::Png),
        (OutFormat::WebP, Format::WebP),
    ] {
        let e = enc(fmt, &px, (16, 16), Some(&block));
        assert_eq!(e.meta, MetaCopy::Copied, "{fmt:?}");
        assert_eq!(
            extract_exif(&e.bytes, Some(kind)),
            SourceExif::Block(block.clone()),
            "{fmt:?}"
        );
        let (w, h, _) = decode_back(&e.bytes);
        assert_eq!((w, h), (16, 16), "{fmt:?}: 그림도 온전");
    }
}

#[test]
fn formats_without_exif_say_so_and_still_write_the_image() {
    let block = exif_with_orientation(false, 1);
    let px = gradient(8, 8, 255);
    for fmt in [
        OutFormat::Gif,
        OutFormat::Bmp,
        OutFormat::Tiff,
        OutFormat::Qoi,
    ] {
        let e = enc(fmt, &px, (8, 8), Some(&block));
        assert_eq!(
            e.meta,
            MetaCopy::NotCopied(MetaWhy::TargetUnsupported),
            "{fmt:?}"
        );
        assert!(!e.bytes.is_empty());
    }
}

#[test]
fn no_exif_requested_means_none() {
    let e = enc(OutFormat::Png, &gradient(4, 4, 255), (4, 4), None);
    assert_eq!(e.meta, MetaCopy::None);
}

#[test]
fn an_exif_block_over_the_jpeg_segment_limit_is_left_out_with_a_reason() {
    let mut block = exif_with_orientation(true, 1);
    block.resize(MAX_JPEG_EXIF + 1, 0);
    let e = enc(OutFormat::Jpeg, &gradient(8, 8, 255), (8, 8), Some(&block));
    assert_eq!(e.meta, MetaCopy::NotCopied(MetaWhy::TooLarge));
    assert_eq!(extract_exif(&e.bytes, Some(Format::Jpeg)), SourceExif::None);
    let (w, h, _) = decode_back(&e.bytes);
    assert_eq!((w, h), (8, 8), "파일은 온전");
    // 상한 안이면 들어간다.
    block.truncate(MAX_JPEG_EXIF);
    let e = enc(OutFormat::Jpeg, &gradient(8, 8, 255), (8, 8), Some(&block));
    assert_eq!(e.meta, MetaCopy::Copied);
}
