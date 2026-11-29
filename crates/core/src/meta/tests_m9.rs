//! M9a 형식이 늘어난 메타 보고: 형식 판별(내용으로), 형식 이름, TIFF 안의 EXIF 재사용, 그 밖의 새 형식은 크기만.

use super::report::{MetaFormat, MetaNote, read_meta_bytes};
use super::samples::*;
use crate::decode::testgen::*;

use crate::i18n::{Lang, MsgKey, text};
use crate::testutil::{encode, gradient};
use image::{DynamicImage, ImageFormat};

#[test]
fn every_new_format_is_sniffed_by_content_and_named() {
    let hdr = encode(
        &DynamicImage::ImageRgb32F(image::Rgb32FImage::from_pixel(2, 2, image::Rgb([0.5; 3]))),
        ImageFormat::Hdr,
    );
    let exr = encode(
        &DynamicImage::ImageRgb32F(image::Rgb32FImage::from_pixel(2, 2, image::Rgb([0.5; 3]))),
        ImageFormat::OpenExr,
    );
    let cases: Vec<(Vec<u8>, MetaFormat, &str)> = vec![
        (tiff_bytes(&TiffSpec::rgb(3, 3)), MetaFormat::Tiff, "TIFF"),
        (
            encode(
                &DynamicImage::ImageRgba8(gradient(4, 4, 255)),
                ImageFormat::Qoi,
            ),
            MetaFormat::Qoi,
            "QOI",
        ),
        (hdr, MetaFormat::Hdr, "Radiance HDR"),
        (exr, MetaFormat::Exr, "OpenEXR"),
        (
            encode(
                &DynamicImage::ImageRgba8(gradient(16, 16, 255)),
                ImageFormat::Ico,
            ),
            MetaFormat::Ico,
            "ICO",
        ),
        (b"P6\n1 1\n255\n\0\0\0".to_vec(), MetaFormat::Pnm, "PNM"),
        (
            {
                let mut f = tga_header(2, 1, 1, 24, 0x20);
                f.extend_from_slice(&[1, 2, 3]);
                f
            },
            MetaFormat::Tga,
            "TGA",
        ),
        (
            pcx_bytes(&PcxSpec {
                w: 2,
                h: 1,
                bpp: 8,
                planes: 3,
                bytes_per_line: 2,
                version: 5,
                header_palette: [0; 48],
                data: pcx_rle(&[1, 2, 3, 4, 5, 6]),
                palette256: None,
            }),
            MetaFormat::Pcx,
            "PCX",
        ),
        (
            {
                let mut f = dds_header(&DdsHdr {
                    fourcc: Some(b"DXT1"),
                    ..DdsHdr::default()
                });
                f.extend_from_slice(&bc1_solid(0));
                f
            },
            MetaFormat::Dds,
            "DDS",
        ),
    ];
    let mut cases = cases;
    cases.extend([
        (
            crate::decode::testgen_m9b::psd_bytes(&crate::decode::testgen_m9b::PsdSpec::new(
                3,
                8,
                3,
                2,
                2,
                vec![0; 12],
            )),
            MetaFormat::Psd,
            "PSD",
        ),
        (
            crate::decode::testvec::J2K_RGB_8X4.to_vec(),
            MetaFormat::Jpeg2000,
            "JPEG 2000",
        ),
        (
            crate::decode::testvec::JXL_RGB_8X4.to_vec(),
            MetaFormat::Jxl,
            "JPEG XL",
        ),
        (
            vec![0x49, 0x49, 0xBC, 0x01, 8, 0, 0, 0],
            MetaFormat::Jxr,
            "JPEG XR",
        ),
    ]);
    for (bytes, fmt, name) in cases {
        let r = read_meta_bytes(&bytes);
        assert_eq!(r.format, fmt, "{name}");
        assert_eq!(fmt.name(), Some(name));
        // TIFF만 EXIF 표를 읽는다(아래 시험). 나머지는 크기·파일 크기만.
        assert!(fmt == MetaFormat::Tiff || r.exif.is_none(), "{name}");
        assert!(r.xmp.is_none() && r.notes.is_empty(), "{name}");
        assert_eq!(r.file_len, bytes.len() as u64);
    }
    assert_eq!(MetaFormat::Unknown.name(), None);
    assert_eq!(MetaFormat::Jpeg.name(), Some("JPEG"));
    assert_eq!(MetaFormat::WebP.name(), Some("WebP"));
}

#[test]
fn m9b_formats_report_their_pixel_size() {
    use crate::decode::testgen_m9b::*;
    use crate::decode::testvec::*;
    let psd = psd_bytes(&PsdSpec::new(3, 8, 3, 7, 5, vec![0; 7 * 5 * 3]));
    assert_eq!(read_meta_bytes(&psd).dimensions, Some((7, 5)));
    assert_eq!(read_meta_bytes(J2K_RGB_8X4).dimensions, Some((8, 4)));
    assert_eq!(read_meta_bytes(JXL_RGB_8X4).dimensions, Some((8, 4)));
    assert_eq!(
        read_meta_bytes(JXL_RGB_CONTAINER_8X4).dimensions,
        Some((8, 4))
    );
}

#[test]
fn new_formats_report_their_pixel_size() {
    let r = read_meta_bytes(&encode(
        &DynamicImage::ImageRgba8(gradient(7, 5, 255)),
        ImageFormat::Qoi,
    ));
    assert_eq!(r.dimensions, Some((7, 5)));
    let r = read_meta_bytes(&tiff_bytes(&TiffSpec::rgb(11, 9)));
    assert_eq!(r.dimensions, Some((11, 9)));
}

#[test]
fn a_tiff_file_reuses_the_exif_parser() {
    // IFD0에 카메라 태그만 있는 TIFF 블록(그림 데이터 없음): EXIF 표가 나온다.
    for le in [true, false] {
        let r = read_meta_bytes(&build_tiff(&camera_ifd(), le));
        assert_eq!(r.format, MetaFormat::Tiff);
        let exif = r.exif.expect("TIFF의 IFD가 EXIF 표로 읽힌다");
        assert_eq!(exif.get(super::exif::Ifd::Primary, 0x010F), Some("ACME"));
        assert!(r.notes.is_empty(), "{:?}", r.notes);
    }
    // 그림 데이터 뒤에 IFD가 있는 실제 TIFF(image 인코더): 크기와 EXIF 표가 함께 나온다.
    let bytes = encode(
        &DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(gradient(20, 10, 255)).to_rgb8()),
        ImageFormat::Tiff,
    );
    let r = read_meta_bytes(&bytes);
    assert_eq!(r.format, MetaFormat::Tiff);
    assert_eq!(r.dimensions, Some((20, 10)));
    assert!(r.exif.is_some());
}

/// IFD가 그림 데이터 뒤(파일 끝)에 있는 TIFF(libtiff·image 인코더의 배치). `pad`는 IFD 앞 채움 바이트.
fn tiff_with_ifd_at_end(pad: usize) -> Vec<u8> {
    let mut spec = TiffSpec::rgb(4, 3);
    spec.orientation = Some(6);
    spec.icc = Some(vec![7; 10]); // 칸 밖(IFD 뒤)에 놓이는 값: 구역 기준 오프셋 검증
    let off = 8 + pad;
    let mut f = b"II*\0".to_vec();
    f.extend_from_slice(&u32::try_from(off).unwrap().to_le_bytes());
    f.resize(off, 0);
    f.extend(tiff_page(&spec, u32::try_from(off).unwrap(), 0));
    f
}

#[test]
fn a_large_tiff_with_its_ifd_at_the_end_still_reports_exif_and_size() {
    let lim = super::MetaLimits::default();
    for pad in [lim.max_exif_block + 200_000, lim.max_exif_block - 100] {
        let r = read_meta_bytes(&tiff_with_ifd_at_end(pad));
        assert_eq!(r.format, MetaFormat::Tiff, "{pad}");
        assert!(r.notes.is_empty(), "{pad}: {:?}", r.notes);
        let exif = r.exif.expect("IFD가 파일 끝이어도 EXIF 표가 나온다");
        assert!(exif.get(super::exif::Ifd::Primary, 0x0112).is_some());
        assert_eq!(r.dimensions, Some((4, 3)), "{pad}");
    }
    // 실제 인코더가 만든 300 KiB 이상 TIFF(IFD가 끝)도 같다.
    let big = encode(
        &DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(gradient(600, 600, 255)).to_rgb8()),
        ImageFormat::Tiff,
    );
    assert!(big.len() > 300 * 1024);
    let r = read_meta_bytes(&big);
    assert!(r.exif.is_some() && r.notes.is_empty(), "{:?}", r.notes);
    assert_eq!(r.dimensions, Some((600, 600)));
}

#[test]
fn a_damaged_tiff_ifd_is_noted_not_fatal() {
    let mut f = b"II*\0".to_vec();
    f.extend_from_slice(&0xFFFF_FFF0u32.to_le_bytes()); // IFD 오프셋이 파일 밖
    f.extend_from_slice(&[0; 16]);
    let r = read_meta_bytes(&f);
    assert_eq!(r.format, MetaFormat::Tiff);
    assert!(r.exif.is_none());
    assert_eq!(r.notes, [MetaNote::ExifUnreadable]);
}

#[test]
fn the_format_label_exists_in_both_languages() {
    assert_eq!(text(Lang::Ko, MsgKey::MetaFormat), "형식");
    assert_eq!(text(Lang::En, MsgKey::MetaFormat), "Format");
}
