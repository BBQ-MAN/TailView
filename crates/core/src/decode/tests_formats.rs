//! M9a: image 크레이트 경로의 새 포맷(TIFF·TGA·PNM·QOI·ICO·Radiance HDR·EXR)과 형식 판별.

use super::testgen::*;
use super::*;
use crate::testutil::*;
use image::{DynamicImage, ImageFormat};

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

fn dec(bytes: &[u8]) -> DecodedImage {
    decode(bytes, &opts()).unwrap()
}

/// 기대 RGB 그라디언트(`rgb_bytes`)와 모든 픽셀이 같은가.
fn assert_gradient(img: &DecodedImage, w: u32, h: u32) {
    let want = rgb_bytes(w, h);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            assert_eq!(
                px(img, x, y),
                [want[i], want[i + 1], want[i + 2], 255],
                "{x},{y}"
            );
        }
    }
}

// ---- 형식 판별 ----------------------------------------------------------------------------

#[test]
fn every_new_format_is_recognised_by_content() {
    assert_eq!(
        guess(&tiff_bytes(&TiffSpec::rgb(4, 4))).unwrap(),
        Format::Tiff
    );
    assert_eq!(
        guess(b"qoif\0\0\0\x01\0\0\0\x01\x04\x00").unwrap(),
        Format::Qoi
    );
    assert_eq!(
        guess(b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n").unwrap(),
        Format::Hdr
    );
    assert_eq!(
        guess(&[0x76, 0x2f, 0x31, 0x01, 2, 0, 0, 0]).unwrap(),
        Format::Exr
    );
    assert_eq!(guess(&[0, 0, 1, 0, 1, 0]).unwrap(), Format::Ico);
    assert_eq!(guess(b"P6\n1 1\n255\n\0\0\0").unwrap(), Format::Pnm);
    assert_eq!(guess(b"P7\nWIDTH 1\n").unwrap(), Format::Pnm);
    assert_eq!(guess(b"DDS \x7c\0\0\0").unwrap(), Format::Dds);
    let mut tga = tga_header(2, 1, 1, 24, 0);
    tga.extend_from_slice(&[1, 2, 3]);
    assert_eq!(guess(&tga).unwrap(), Format::Tga);
}

#[test]
fn pnm_magic_needs_a_whitespace_after_it() {
    for bad in [&b"P1x"[..], b"P9\n", b"P", b"Plan", b"P6", b"P2\x00 "] {
        assert!(
            !matches!(guess(bad), Ok(Format::Pnm)),
            "{:?}",
            String::from_utf8_lossy(bad)
        );
    }
    for good in [&b"P1 "[..], b"P2\t", b"P3\r\n", b"P4\n", b"P5\n"] {
        assert_eq!(guess(good).unwrap(), Format::Pnm);
    }
}

#[test]
fn tga_needs_a_footer_or_a_strictly_valid_header() {
    // 푸터가 있으면 머리가 어떻든(여기선 예약 비트가 선 것) TGA로 받는다.
    let mut odd = tga_header(2, 2, 2, 24, 0xC0);
    odd.extend_from_slice(&[0; 12]);
    assert!(
        !matches!(guess(&odd), Ok(Format::Tga)),
        "푸터 없이 이상한 머리"
    );
    odd.extend_from_slice(TGA_FOOTER);
    assert_eq!(guess(&odd).unwrap(), Format::Tga);
    // 푸터 없이도 엄격히 유효한 머리는 받는다.
    for (ty, depth) in [(2u8, 24u8), (2, 32), (2, 16), (3, 8), (10, 24), (11, 8)] {
        let mut f = tga_header(ty, 3, 3, depth, 0x20);
        f.extend_from_slice(&[0; 40]);
        assert_eq!(guess(&f).unwrap(), Format::Tga, "type {ty} depth {depth}");
    }
    // 어긋난 머리: 영 크기, 모르는 종류·깊이, 색표 형식 값 2.
    for h in [
        tga_header(2, 0, 3, 24, 0),
        tga_header(2, 3, 0, 24, 0),
        tga_header(5, 3, 3, 24, 0),
        tga_header(2, 3, 3, 7, 0),
        tga_header(2, 3, 3, 40, 0),
    ] {
        let mut f = h;
        f.extend_from_slice(&[0; 40]);
        assert!(!matches!(guess(&f), Ok(Format::Tga)));
    }
    let mut cm = tga_header(2, 3, 3, 24, 0);
    cm[1] = 2;
    assert!(!matches!(guess(&cm), Ok(Format::Tga)));
}

#[test]
fn random_bytes_text_and_known_formats_are_never_mistaken_for_tga_pcx_or_pnm() {
    let mut rng = Lcg(0xC0FFEE);
    for n in 0..3000 {
        let len = 18 + rng.below(300);
        let buf: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        let g = guess(&buf);
        assert!(
            !matches!(g, Ok(Format::Tga | Format::Pcx | Format::Pnm)),
            "#{n} {:?}",
            &buf[..20]
        );
    }
    for text in [
        &b"hello world, this is a text file\n"[..],
        b"<html><body>hi</body></html>",
        b"{\"a\": 1}",
        &[0u8; 200][..],
    ] {
        assert!(!matches!(
            guess(text),
            Ok(Format::Tga | Format::Pcx | Format::Pnm)
        ));
    }
    assert_eq!(guess(&jpeg(8, 8)).unwrap(), Format::Jpeg);
    assert_eq!(guess(&png(8, 8)).unwrap(), Format::Png);
}

// ---- TIFF ---------------------------------------------------------------------------------

#[test]
fn tiff_uncompressed_rgb_decodes_exactly_in_both_byte_orders() {
    for be in [false, true] {
        let mut s = TiffSpec::rgb(23, 11);
        s.big_endian = be;
        let img = dec(&tiff_bytes(&s));
        assert_eq!((img.width, img.height), (23, 11));
        assert_gradient(&img, 23, 11);
    }
}

#[test]
fn tiff_lzw_deflate_and_packbits_give_the_same_pixels_as_uncompressed() {
    for c in [5u16, 8, 32773] {
        let mut s = TiffSpec::rgb(37, 29);
        s.compression = c;
        let img = dec(&tiff_bytes(&s));
        assert_gradient(&img, 37, 29);
    }
}

#[test]
fn tiff_gray_alpha_and_sixteen_bit_variants() {
    // 8비트 회색
    let mut g = TiffSpec::rgb(8, 4);
    g.spp = 1;
    g.photometric = 1;
    g.raw = (0..32).map(|i| (i * 8) as u8).collect();
    let img = dec(&tiff_bytes(&g));
    assert_eq!(px(&img, 3, 2), [152, 152, 152, 255]); // (2*8+3)*8
    // 8비트 RGBA(곱하지 않은 알파)
    let mut a = TiffSpec::rgb(2, 2);
    a.spp = 4;
    a.alpha = true;
    a.raw = vec![
        10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160,
    ];
    let img = dec(&tiff_bytes(&a));
    assert_eq!(px(&img, 1, 1), [130, 140, 150, 160]);
    assert_eq!(px(&img, 0, 0), [10, 20, 30, 40]);
    // 16비트 RGB: 상위 바이트로 줄어든다.
    let mut w = TiffSpec::rgb(2, 1);
    w.bits = 16;
    w.raw = [0x1234u16, 0x8000, 0xFFFF, 0, 0x00FF, 0xABCD]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let img = dec(&tiff_bytes(&w));
    assert!(
        near(px(&img, 0, 0), [0x12, 0x80, 0xFF, 255], 1),
        "{:?}",
        px(&img, 0, 0)
    );
    assert!(near(px(&img, 1, 0), [0, 0, 0xAB, 255], 1));
}

#[test]
fn tiff_written_by_the_image_encoder_round_trips() {
    let src = gradient(19, 13, 200);
    let bytes = encode(&DynamicImage::ImageRgba8(src.clone()), ImageFormat::Tiff);
    let img = dec(&bytes);
    assert_eq!((img.width, img.height), (19, 13));
    assert_eq!(px(&img, 5, 7), src.get_pixel(5, 7).0);
    let wide = DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(
        3,
        3,
        image::Rgb([0xFFFFu16, 0x8000, 0]),
    ));
    let img = dec(&encode(&wide, ImageFormat::Tiff));
    assert!(near(px(&img, 1, 1), [255, 128, 0, 255], 1));
}

#[test]
fn tiff_orientation_and_icc_are_reported() {
    for o in 1u16..=8 {
        let mut s = TiffSpec::rgb(6, 4);
        s.orientation = Some(o);
        let img = dec(&tiff_bytes(&s));
        assert_eq!(img.orientation, Orientation::from_exif(o), "{o}");
        assert_eq!((img.width, img.height), (6, 4), "픽셀은 돌리지 않는다");
    }
    // ICC 태그는 규격상 UNDEFINED(7)이고 BYTE(1)로 쓰는 도구도 있다: 둘 다 읽힌다.
    for icc_type in [1u16, 7] {
        let mut s = TiffSpec::rgb(6, 4);
        s.icc = Some((0..300u32).map(|i| i as u8).collect());
        s.icc_type = icc_type;
        let img = dec(&tiff_bytes(&s));
        assert_eq!(
            img.color.icc.as_deref().map(<[u8]>::len),
            Some(300),
            "type {icc_type}"
        );
    }
    // 4 MiB를 넘는 ICC는 무시하고 sRGB로 연다.
    let mut s = TiffSpec::rgb(6, 4);
    s.icc = Some(vec![7; 4 * 1024 * 1024 + 1]);
    assert!(dec(&tiff_bytes(&s)).color.icc.is_none());
}

#[test]
fn a_multi_page_tiff_opens_its_first_page_only() {
    let first = TiffSpec::rgb(5, 3);
    let mut second = TiffSpec::rgb(9, 9);
    second.raw = vec![255; 9 * 9 * 3];
    let probe = tiff_page(&first, 8, 0);
    let second_off = 8 + probe.len() as u32;
    let mut f = tiff_header(false);
    f.extend(tiff_page(&first, 8, second_off));
    f.extend(tiff_page(&second, second_off, 0));
    let img = dec(&f);
    assert_eq!((img.width, img.height), (5, 3));
    assert_gradient(&img, 5, 3);
}

#[test]
fn a_tiff_whose_ifd_chain_loops_back_still_opens_and_terminates() {
    let s = TiffSpec::rgb(5, 3);
    let mut f = tiff_header(false);
    f.extend(tiff_page(&s, 8, 8)); // 다음 IFD가 자기 자신
    // tiff 크레이트가 순환을 알아보고 Corrupt로 끝낸다(열리든 오류든 무한 루프만 아니면 된다).
    match limited(move || decode(&f, &DecodeOptions::default())) {
        Ok(img) => assert_gradient(&img, 5, 3),
        Err(e) => assert_eq!(e.kind, ErrorKind::Corrupt, "{e:?}"),
    }
}

#[test]
fn tiff_lying_sizes_are_refused_without_allocating() {
    for (w, h) in [
        (0, 5),
        (5, 0),
        (u32::MAX, u32::MAX),
        (65_536, 65_536),
        (u32::MAX, 1),
    ] {
        let mut s = TiffSpec::rgb(4, 4);
        s.w = w;
        s.h = h;
        let bytes = tiff_bytes(&s);
        let r = limited(move || decode(&bytes, &DecodeOptions::default()));
        let k = r.unwrap_err().kind;
        assert!(
            matches!(
                k,
                ErrorKind::TooLarge
                    | ErrorKind::Corrupt
                    | ErrorKind::OutOfMemory
                    | ErrorKind::UnsupportedFormat
            ),
            "{w}x{h}: {k:?}"
        );
    }
    // 스트립 길이를 u32::MAX로 속인다.
    let mut s = TiffSpec::rgb(4, 4);
    s.fake_strip_len = Some(u32::MAX);
    let bytes = tiff_bytes(&s);
    assert!(limited(move || decode(&bytes, &DecodeOptions::default())).is_err());
}

#[test]
fn truncated_and_mutated_tiffs_never_panic() {
    let mut s = TiffSpec::rgb(9, 7);
    s.compression = 8;
    let good = tiff_bytes(&s);
    let all: Vec<Vec<u8>> = (0..good.len()).map(|n| good[..n].to_vec()).collect();
    limited(move || {
        for t in &all {
            let _ = decode(t, &DecodeOptions::default());
        }
    });
    let mut rng = Lcg(7);
    let muts: Vec<Vec<u8>> = (0..400)
        .map(|_| {
            let mut m = good.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(m.len());
                m[i] = rng.next() as u8;
            }
            m
        })
        .collect();
    limited(move || {
        for m in &muts {
            let _ = decode(m, &DecodeOptions::default());
        }
    });
}

// ---- TGA ----------------------------------------------------------------------------------

#[test]
fn tga_uncompressed_24_bit_honours_the_origin_bit() {
    // 2x2: BGR 픽셀. 맨 아래 행부터 저장(원점 왼쪽 아래, 기본)이면 첫 행이 이미지의 아래쪽이다.
    let rows_bottom_first = [
        [0, 0, 255, 0, 255, 0],  // (B,G,R) = 빨강, 초록: 이미지 아래 행
        [255, 0, 0, 10, 20, 30], // 파랑, (R30,G20,B10): 이미지 위 행
    ];
    let mut f = tga_header(2, 2, 2, 24, 0);
    for r in rows_bottom_first {
        f.extend_from_slice(&r);
    }
    let img = dec(&f);
    assert_eq!(px(&img, 0, 0), [0, 0, 255, 255]); // 위 왼쪽 = 파랑
    assert_eq!(px(&img, 1, 0), [30, 20, 10, 255]);
    assert_eq!(px(&img, 0, 1), [255, 0, 0, 255]);
    assert_eq!(px(&img, 1, 1), [0, 255, 0, 255]);
    // 원점 왼쪽 위(0x20): 저장 순서 그대로.
    let mut g = tga_header(2, 2, 2, 24, 0x20);
    for r in rows_bottom_first {
        g.extend_from_slice(&r);
    }
    let img = dec(&g);
    assert_eq!(px(&img, 0, 0), [255, 0, 0, 255]);
    assert_eq!(px(&img, 1, 1), [30, 20, 10, 255]);
}

#[test]
fn tga_rle_32_bit_keeps_straight_alpha() {
    // 런 3개(같은 BGRA) + 날것 1개.
    let mut f = tga_header(10, 2, 2, 32, 0x28); // 위 왼쪽 원점, 알파 8비트
    f.extend_from_slice(&[0x82, 10, 20, 30, 128]); // 런 길이 3
    f.extend_from_slice(&[0x00, 1, 2, 3, 4]); // 날것 1
    let img = dec(&f);
    assert_eq!(px(&img, 0, 0), [30, 20, 10, 128]);
    assert_eq!(px(&img, 1, 1), [3, 2, 1, 4]);
}

#[test]
fn tga_gray_and_color_mapped_decode() {
    let mut g = tga_header(3, 2, 1, 8, 0x20);
    g.extend_from_slice(&[40, 200]);
    let img = dec(&g);
    assert_eq!(px(&img, 1, 0), [200, 200, 200, 255]);
    // 색표 2칸(24비트 BGR) + 8비트 인덱스.
    let mut c = tga_header(1, 2, 1, 8, 0x20);
    c[1] = 1; // 색표 있음
    c[5..7].copy_from_slice(&2u16.to_le_bytes()); // 길이
    c[7] = 24; // 항목 크기
    c.extend_from_slice(&[1, 2, 3, 4, 5, 6]); // 색표: (B1,G2,R3), (B4,G5,R6)
    c.extend_from_slice(&[1, 0]);
    let img = dec(&c);
    assert_eq!(px(&img, 0, 0), [6, 5, 4, 255]);
    assert_eq!(px(&img, 1, 0), [3, 2, 1, 255]);
}

#[test]
fn tga_lying_and_truncated_inputs_fail_cleanly() {
    let mut huge = tga_header(2, u16::MAX, u16::MAX, 32, 0x20);
    huge.extend_from_slice(&[0; 64]);
    huge.extend_from_slice(TGA_FOOTER);
    let r = limited(move || decode(&huge, &DecodeOptions::default()));
    assert!(r.is_err());
    let mut f = tga_header(2, 50, 50, 24, 0x20);
    f.extend_from_slice(&[7; 300]);
    let f2 = f.clone();
    assert!(limited(move || decode(&f2, &DecodeOptions::default())).is_err());
    for n in 0..60 {
        let t = f[..n].to_vec();
        limited(move || {
            let _ = decode(&t, &DecodeOptions::default());
        });
    }
}

// ---- PNM ----------------------------------------------------------------------------------

#[test]
fn pnm_binary_and_ascii_variants_decode() {
    let mut p6 = b"P6\n2 1\n255\n".to_vec();
    p6.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
    assert_eq!(px(&dec(&p6), 1, 0), [4, 5, 6, 255]);
    let mut p5 = b"P5\n# comment\n2 1\n255\n".to_vec();
    p5.extend_from_slice(&[9, 99]);
    assert_eq!(px(&dec(&p5), 1, 0), [99, 99, 99, 255]);
    assert_eq!(
        px(&dec(b"P3\n2 1\n255\n1 2 3  4 5 6\n"), 0, 0),
        [1, 2, 3, 255]
    );
    assert_eq!(px(&dec(b"P2\n2 1\n15\n0 15\n"), 1, 0)[0], 255);
    // 비트맵: 1은 검정, 0은 흰색.
    let bm = dec(b"P1\n2 1\n1 0\n");
    assert_eq!(px(&bm, 0, 0), [0, 0, 0, 255]);
    assert_eq!(px(&bm, 1, 0), [255, 255, 255, 255]);
    let mut p4 = b"P4\n8 1\n".to_vec();
    p4.push(0b1000_0000);
    let bm = dec(&p4);
    assert_eq!(px(&bm, 0, 0), [0, 0, 0, 255]);
    assert_eq!(px(&bm, 1, 0), [255, 255, 255, 255]);
}

#[test]
fn pnm_sixteen_bit_and_pam_with_alpha() {
    let mut p6 = b"P6\n1 1\n65535\n".to_vec();
    p6.extend_from_slice(&[0xFF, 0xFF, 0x80, 0x00, 0x00, 0x00]);
    let img = dec(&p6);
    assert!(
        near(px(&img, 0, 0), [255, 128, 0, 255], 1),
        "{:?}",
        px(&img, 0, 0)
    );
    let mut pam =
        b"P7\nWIDTH 1\nHEIGHT 1\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n".to_vec();
    pam.extend_from_slice(&[10, 20, 30, 40]);
    assert_eq!(px(&dec(&pam), 0, 0), [10, 20, 30, 40]);
}

#[test]
fn pnm_lying_sizes_and_truncation_fail_cleanly() {
    for h in [
        &b"P6\n4294967295 4294967295\n255\n"[..],
        b"P6\n100000 100000\n255\n",
        b"P5\n0 0\n255\n",
        b"P6\n99999999999999999999 1\n255\n",
        b"P3\n2 2\n255\n1 2 3",
        b"P6\n10 10\n255\nshort",
        b"P1\n3 3\n1 0",
    ] {
        let v = h.to_vec();
        let r = limited(move || decode(&v, &DecodeOptions::default()));
        assert!(r.is_err(), "{:?}", String::from_utf8_lossy(h));
    }
}

// ---- QOI ----------------------------------------------------------------------------------

#[test]
fn qoi_round_trips_rgb_and_rgba_exactly() {
    let src = gradient(17, 9, 77);
    let img = dec(&encode(
        &DynamicImage::ImageRgba8(src.clone()),
        ImageFormat::Qoi,
    ));
    assert_eq!(px(&img, 16, 8), src.get_pixel(16, 8).0);
    assert_eq!(px(&img, 3, 4), src.get_pixel(3, 4).0);
    let rgb = DynamicImage::ImageRgba8(gradient(9, 9, 255)).to_rgb8();
    let img = dec(&encode(
        &DynamicImage::ImageRgb8(rgb.clone()),
        ImageFormat::Qoi,
    ));
    let p = rgb.get_pixel(4, 4).0;
    assert_eq!(px(&img, 4, 4), [p[0], p[1], p[2], 255]);
}

#[test]
fn qoi_lying_header_and_truncation_fail_cleanly() {
    let mut f = b"qoif".to_vec();
    f.extend_from_slice(&u32::MAX.to_be_bytes());
    f.extend_from_slice(&u32::MAX.to_be_bytes());
    f.extend_from_slice(&[4, 0]);
    f.extend_from_slice(&[0; 32]);
    assert!(limited(move || decode(&f, &DecodeOptions::default())).is_err());
    let good = encode(
        &DynamicImage::ImageRgba8(gradient(8, 8, 255)),
        ImageFormat::Qoi,
    );
    for n in (0..good.len()).step_by(3) {
        let t = good[..n].to_vec();
        limited(move || {
            let _ = decode(&t, &DecodeOptions::default());
        });
    }
}

// ---- ICO ----------------------------------------------------------------------------------

#[test]
fn ico_opens_the_largest_image_and_keeps_png_alpha() {
    let small = encode(
        &DynamicImage::ImageRgba8(gradient(16, 16, 90)),
        ImageFormat::Png,
    );
    let big = encode(
        &DynamicImage::ImageRgba8(gradient(48, 32, 200)),
        ImageFormat::Png,
    );
    let ico = ico_of_pngs(&[
        (16, 16, 32, small),
        (48, 32, 32, big),
        (16, 16, 32, png(16, 16)),
    ]);
    let img = dec(&ico);
    assert_eq!((img.width, img.height), (48, 32));
    assert_eq!(px(&img, 10, 10)[3], 200);
}

#[test]
fn ico_written_by_the_image_encoder_opens() {
    let src = gradient(32, 32, 255);
    let img = dec(&encode(
        &DynamicImage::ImageRgba8(src.clone()),
        ImageFormat::Ico,
    ));
    assert_eq!((img.width, img.height), (32, 32));
    assert_eq!(px(&img, 7, 9), src.get_pixel(7, 9).0);
}

#[test]
fn ico_directory_limits_and_bad_entries_fail_cleanly() {
    // 항목 수가 상한(256)을 넘는다.
    let mut many = vec![0, 0, 1, 0];
    many.extend_from_slice(&257u16.to_le_bytes());
    many.extend_from_slice(&vec![0u8; 16 * 257]);
    let e = decode(&many, &opts()).unwrap_err();
    assert!(
        matches!(e.kind, ErrorKind::TooLarge | ErrorKind::Corrupt),
        "{e:?}"
    );
    // 항목 0개, 65535개(디렉터리가 파일보다 길다), 오프셋이 파일 밖.
    assert!(decode(&[0, 0, 1, 0, 0, 0], &opts()).is_err());
    let mut lie = vec![0, 0, 1, 0, 0xFF, 0xFF];
    lie.extend_from_slice(&[0; 40]);
    assert!(limited(move || decode(&lie, &DecodeOptions::default())).is_err());
    let mut off = ico_of_pngs(&[(16, 16, 32, png(16, 16))]);
    off[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode(&off, &opts()).is_err());
    // 항목은 16x16이라지만 PNG는 크기가 다르다.
    let ico = ico_of_pngs(&[(16, 16, 32, png(40, 40))]);
    assert!(decode(&ico, &opts()).is_err());
}

// ---- Radiance HDR ---------------------------------------------------------------------------

pub(super) fn hdr_of(values: &[[f32; 3]], w: u32) -> Vec<u8> {
    let img = image::Rgb32FImage::from_raw(
        w,
        (values.len() as u32) / w,
        values.iter().flatten().copied().collect(),
    )
    .unwrap();
    encode(&DynamicImage::ImageRgb32F(img), ImageFormat::Hdr)
}

#[test]
fn radiance_hdr_is_tone_mapped_to_sdr_golden_values() {
    let bytes = hdr_of(
        &[
            [0.0, 0.0, 0.0],
            [0.18, 0.18, 0.18],
            [1.0, 1.0, 1.0],
            [100.0, 100.0, 100.0],
        ],
        4,
    );
    let img = dec(&bytes);
    assert_eq!((img.width, img.height), (4, 1));
    assert_eq!(px(&img, 0, 0), [0, 0, 0, 255]);
    let mid = px(&img, 1, 0);
    assert!(near(mid, [118, 118, 118, 255], 3), "{mid:?}");
    let white = px(&img, 2, 0);
    assert!(white[0] >= 235 && white[0] <= 250, "{white:?}");
    assert_eq!(px(&img, 3, 0), [255, 255, 255, 255]);
    assert_eq!(img.color.transfer, Transfer::Srgb);
}

#[test]
fn radiance_hdr_info_counts_the_f32_buffer() {
    let bytes = hdr_of(&[[0.5, 0.5, 0.5]; 6], 3);
    let info = ImageDecoder.probe(&bytes, &Limits::default()).unwrap();
    assert_eq!(info.format, Format::Hdr);
    assert_eq!((info.width, info.height), (3, 2));
    assert_eq!(info.native_bytes, 3 * 2 * 12);
    assert!(info.float && !info.wide && !info.rgba8);
}

#[test]
fn radiance_hdr_lying_headers_and_truncation_fail_cleanly() {
    for dims in [
        "-Y 4294967295 +X 4294967295",
        "-Y 100000 +X 100000",
        "-Y 0 +X 0",
        "-Y 2 +X 99999999999",
    ] {
        let f = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n{dims}\n").into_bytes();
        let r = limited(move || decode(&f, &DecodeOptions::default()));
        assert!(r.is_err(), "{dims}");
    }
    let good = hdr_of(&[[0.5, 0.25, 2.0]; 16], 4);
    for n in 0..good.len() {
        let t = good[..n].to_vec();
        limited(move || {
            let _ = decode(&t, &DecodeOptions::default());
        });
    }
}

// ---- OpenEXR ------------------------------------------------------------------------------

pub(super) fn exr_of(w: u32, h: u32, alpha: bool, f: impl Fn(u32, u32) -> [f32; 4]) -> Vec<u8> {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let p = f(x, y);
            data.extend_from_slice(if alpha { &p[..] } else { &p[..3] });
        }
    }
    let img = if alpha {
        DynamicImage::ImageRgba32F(image::Rgba32FImage::from_raw(w, h, data).unwrap())
    } else {
        DynamicImage::ImageRgb32F(image::Rgb32FImage::from_raw(w, h, data).unwrap())
    };
    encode(&img, ImageFormat::OpenExr)
}

#[test]
fn exr_is_tone_mapped_and_alpha_is_linear_and_straight() {
    let bytes = exr_of(4, 2, true, |x, _| match x {
        0 => [0.0, 0.0, 0.0, 0.0],
        1 => [0.18, 0.18, 0.18, 0.5],
        2 => [1.0, 1.0, 1.0, 1.0],
        _ => [50.0, 0.18, 0.0, 1.0],
    });
    let img = dec(&bytes);
    assert_eq!((img.width, img.height), (4, 2));
    assert_eq!(px(&img, 0, 0), [0, 0, 0, 0]);
    let mid = px(&img, 1, 0);
    assert!(
        near([mid[0], mid[1], mid[2], 0], [118, 118, 118, 0], 2),
        "{mid:?}"
    );
    assert_eq!(mid[3], 128);
    let white = px(&img, 2, 1);
    assert!((235..=250).contains(&white[0]), "{white:?}");
    // 아주 밝은 R은 흰색으로 포화, 중간 G는 그대로(채널별 연산).
    let hot = px(&img, 3, 0);
    assert_eq!(hot[0], 255);
    assert!(near(hot, [255, 118, 0, 255], 2), "{hot:?}");
}

#[test]
fn exr_without_alpha_is_opaque_and_info_counts_f32_with_scratch() {
    let bytes = exr_of(5, 3, false, |_, _| [0.5, 0.5, 0.5, 1.0]);
    let info = ImageDecoder.probe(&bytes, &Limits::default()).unwrap();
    assert_eq!(info.format, Format::Exr);
    assert_eq!((info.width, info.height), (5, 3));
    assert_eq!(info.native_bytes, 5 * 3 * 12);
    assert!(info.float);
    assert_eq!(info.scratch_bytes, info.native_bytes, "exr 내부 f32 사본");
    let img = dec(&bytes);
    assert_eq!(px(&img, 2, 1)[3], 255);
}

#[test]
fn exr_nan_inf_and_negative_samples_become_finite_pixels() {
    let bytes = exr_of(4, 1, false, |x, _| match x {
        0 => [f32::NAN, f32::NAN, f32::NAN, 1.0],
        1 => [f32::INFINITY, f32::INFINITY, f32::INFINITY, 1.0],
        2 => [-3.0, -0.5, -1e9, 1.0],
        _ => [f32::NEG_INFINITY, 1e38, 0.0, 1.0],
    });
    let img = dec(&bytes);
    assert_eq!(px(&img, 0, 0), [0, 0, 0, 255]);
    assert_eq!(px(&img, 1, 0), [255, 255, 255, 255]);
    assert_eq!(px(&img, 2, 0), [0, 0, 0, 255]);
    assert_eq!(px(&img, 3, 0), [0, 255, 0, 255]);
}

/// EXR 헤더의 `box2i` 속성 값 16바이트를 찾아 바꾼다.
pub(super) fn patch_box(exr: &mut [u8], name: &[u8], b: [i32; 4]) {
    let mut pat = name.to_vec();
    pat.extend_from_slice(b"\0box2i\0\x10\0\0\0");
    let at = exr
        .windows(pat.len())
        .position(|w| w == pat.as_slice())
        .expect("속성 없음")
        + pat.len();
    for (i, v) in b.iter().enumerate() {
        exr[at + 4 * i..at + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }
}

#[test]
fn exr_lying_windows_are_refused_before_decoding() {
    for (xmax, ymax) in [
        (65_534, 65_534),
        (i32::MAX - 1, 0),
        (0, i32::MAX - 1),
        (1 << 28, 1 << 28),
    ] {
        let mut b = exr_of(4, 4, false, |_, _| [0.5; 4]);
        patch_box(&mut b, b"dataWindow", [0, 0, xmax, ymax]);
        patch_box(&mut b, b"displayWindow", [0, 0, xmax, ymax]);
        let r = limited(move || decode(&b, &DecodeOptions::default()));
        let k = r.unwrap_err().kind;
        assert!(
            matches!(
                k,
                ErrorKind::TooLarge | ErrorKind::Corrupt | ErrorKind::OutOfMemory
            ),
            "{xmax}x{ymax}: {k:?}"
        );
    }
    // 음수 크기(max < min): exr 크레이트가 절댓값 크기로 읽는다. 열리든 오류든 상한 안에서 끝난다.
    let mut b = exr_of(4, 4, false, |_, _| [0.5; 4]);
    patch_box(&mut b, b"displayWindow", [10, 10, 0, 0]);
    if let Ok(img) = limited(move || decode(&b, &DecodeOptions::default())) {
        assert!(u64::from(img.width) * u64::from(img.height) <= 1024);
    }
}

#[test]
fn exr_truncated_and_mutated_inputs_never_panic_or_hang() {
    let good = exr_of(9, 7, true, |x, y| [x as f32, y as f32, 0.5, 1.0]);
    let all: Vec<Vec<u8>> = (0..good.len())
        .step_by(2)
        .map(|n| good[..n].to_vec())
        .collect();
    limited(move || {
        for t in &all {
            let _ = decode(t, &DecodeOptions::default());
        }
    });
    let mut rng = Lcg(99);
    let muts: Vec<Vec<u8>> = (0..400)
        .map(|_| {
            let mut m = good.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(m.len());
                m[i] = rng.next() as u8;
            }
            m
        })
        .collect();
    limited(move || {
        for m in &muts {
            let _ = decode(m, &DecodeOptions::default());
        }
    });
}

#[test]
fn exr_chunk_size_declared_huge_fails_without_allocating_it() {
    let mut b = exr_of(8, 8, false, |_, _| [0.5; 4]);
    // 오프셋 표의 첫 항목이 가리키는 청크의 (y좌표 4바이트 다음) 데이터 크기를 i32::MAX로 쓴다.
    let n = b.len();
    let mut patched = 0;
    for i in 0..n.saturating_sub(12) {
        // 마지막 청크 머리 후보: 크기 칸이 실제 남은 길이와 같은 4바이트.
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        if len > 0 && i + 8 + len == n && patched == 0 {
            b[i + 4..i + 8].copy_from_slice(&i32::MAX.to_le_bytes());
            patched += 1;
        }
    }
    assert_eq!(patched, 1, "청크 머리를 찾지 못함");
    let r = limited(move || decode(&b, &DecodeOptions::default()));
    assert!(r.is_err());
}

// ---- 계획(plan)과 f32 ---------------------------------------------------------------------------

fn info(format: Format, w: u32, h: u32, native: u64) -> ImageInfo {
    ImageInfo {
        format,
        width: w,
        height: h,
        native_bytes: native,
        wide: false,
        rgba8: false,
        heavy: false,
        animated: false,
        float: false,
        scratch_bytes: 0,
    }
}

#[test]
fn plan_reserves_for_the_f32_buffer_plus_the_8_bit_intermediate() {
    let (w, h) = (4000u32, 3000u32);
    let px = u64::from(w) * u64::from(h);
    let mut i = info(Format::Exr, w, h, px * 16);
    i.float = true;
    let p = plan(&i, &opts()).unwrap();
    // 원본 f32(16 B/px) + 8비트 결과(4 B/px)
    assert_eq!(p.transient_bytes, px * 16 + px * 4);
    // 줄여 열어도 중간 8비트 버퍼는 원본 크기다.
    let o = DecodeOptions {
        level: Level::Screen,
        screen_max_side: 1000,
        ..opts()
    };
    let p = plan(&i, &o).unwrap();
    assert_eq!(p.level, Level::Screen);
    assert_eq!(p.transient_bytes, px * 16 + px * 4);
    // 디코더 내부 임시 버퍼는 따로 더한다.
    i.scratch_bytes = px * 16;
    assert_eq!(
        plan(&i, &opts()).unwrap().transient_bytes,
        px * 16 * 2 + px * 4
    );
}

#[test]
fn plan_refuses_f32_sources_that_cannot_fit_even_when_the_pixel_count_is_allowed() {
    // 100 MP RGBA f32 = 1.6 GB: 픽셀 수 상한 안이지만 진행 중 합계(512 MiB)를 넘는다.
    let mut i = info(Format::Exr, 10_000, 10_000, 10_000 * 10_000 * 16);
    i.float = true;
    assert_eq!(plan(&i, &opts()).unwrap_err().kind, ErrorKind::OutOfMemory);
    // scratch만으로 넘는 경우도 막는다.
    let mut j = info(Format::Dds, 4000, 4000, 4000 * 4000 * 4);
    j.rgba8 = true;
    j.scratch_bytes = 600 * 1024 * 1024;
    assert_eq!(plan(&j, &opts()).unwrap_err().kind, ErrorKind::OutOfMemory);
}

#[test]
fn exr_without_r_g_b_channels_is_an_error() {
    // 채널 R의 이름을 Y로 바꾼다(B·G·Y는 정렬 순서가 유지된다): RGB가 아니다.
    let mut b = exr_of(4, 4, false, |_, _| [0.5; 4]);
    let at = b
        .windows(6)
        .position(|w| w == b"R\0\x02\0\0\0")
        .expect("채널 목록에서 R을 찾지 못함");
    b[at] = b'Y';
    let r = limited(move || decode(&b, &DecodeOptions::default()));
    assert_eq!(r.unwrap_err().kind, ErrorKind::Corrupt);
}

#[test]
fn tga_color_index_outside_the_palette_never_panics() {
    // 색표는 2칸인데 인덱스는 5.
    let mut c = tga_header(1, 2, 1, 8, 0x20);
    c[1] = 1;
    c[5..7].copy_from_slice(&2u16.to_le_bytes());
    c[7] = 24;
    c.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
    c.extend_from_slice(&[5, 0]);
    let r = limited(move || decode(&c, &DecodeOptions::default()));
    // 열리면 검은색 같은 안전한 값이고, 아니면 오류다(둘 다 패닉이 아니다).
    if let Ok(img) = r {
        assert_eq!(px(&img, 1, 0)[3], 255);
    }
}
