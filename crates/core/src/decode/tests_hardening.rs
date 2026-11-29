//! M9a 2회차 보안 보강(fixlist-002): 외부 크레이트가 머리를 읽기 전의 거부(HDR·EXR 머리, ICO 안 PNG의 iCCP), CgBI 지연 탐색,
//! 선언 크기 대비 데이터 길이 선검사. 거부가 `open`에서 일어나는지(= 본체 버퍼를 잡기 전)를 구조로 단언한다.

use super::testgen::*;
use super::tests_formats::{exr_of, hdr_of, patch_box};
use super::*;
use crate::service::HEADER_PEEK;
use crate::testutil::*;
use image::{DynamicImage, ImageFormat};

fn lim() -> Limits {
    Limits::default()
}

/// `open`이 돌려준 오류 종류. `open`은 본체 버퍼를 만들지 않으므로, 여기서 거부되면 할당 전에 거부된 것이다.
fn open_err(bytes: &[u8], f: Format, whole: bool) -> ErrorKind {
    open(bytes, f, &lim(), whole)
        .err()
        .expect("open이 거부해야 한다")
        .kind
}

fn open_ok(bytes: &[u8], f: Format, whole: bool) -> bool {
    open(bytes, f, &lim(), whole).is_ok()
}

fn decoded(bytes: &[u8]) -> DecodedImage {
    decode(bytes, &DecodeOptions::default()).unwrap()
}

// ---- H2: Radiance HDR 머리 ------------------------------------------------------------------

fn hdr_with_header_lines(n: usize) -> Vec<u8> {
    let mut f = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n".to_vec();
    for _ in 0..n {
        f.extend_from_slice(b"a=b\n");
    }
    f.extend_from_slice(b"\n-Y 1 +X 1\n\x80\x80\x80\x80");
    f
}

#[test]
fn hdr_header_without_a_blank_line_in_64_kib_is_refused_before_the_crate_reads_it() {
    let bomb = hdr_with_header_lines(1 << 20); // 4 MiB의 `a=b` 줄
    assert_eq!(open_err(&bomb, Format::Hdr, false), ErrorKind::Corrupt);
    assert_eq!(open_err(&bomb, Format::Hdr, true), ErrorKind::Corrupt);
    // 64 KiB만 받은 probe도 거부(상한까지 읽었는데 머리가 안 끝났다).
    let e = ImageDecoder
        .probe(&bomb[..HEADER_PEEK], &lim())
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::Corrupt);
    assert!(decode(&bomb, &DecodeOptions::default()).is_err());
    // 머리 줄이 아니라 해상도 줄이 끝없이 이어지는 입력.
    let mut long_line = b"#?RADIANCE\n\n".to_vec();
    long_line.extend_from_slice(&[b'x'; 5000]);
    assert_eq!(open_err(&long_line, Format::Hdr, true), ErrorKind::Corrupt);
}

#[test]
fn hdr_with_a_long_but_bounded_header_still_opens() {
    let f = hdr_with_header_lines(300);
    assert!(open_ok(&f, Format::Hdr, false));
    let img = decoded(&f);
    assert_eq!((img.width, img.height), (1, 1));
    let normal = hdr_of(&[[0.5, 0.5, 0.5]; 4], 2);
    assert_eq!(decoded(&normal).width, 2);
}

// ---- H1·H2: OpenEXR 머리 -----------------------------------------------------------------------

fn attr(name: &str, ty: &str, val: &[u8]) -> Vec<u8> {
    let mut a = name.as_bytes().to_vec();
    a.push(0);
    a.extend_from_slice(ty.as_bytes());
    a.push(0);
    a.extend_from_slice(&(val.len() as i32).to_le_bytes());
    a.extend_from_slice(val);
    a
}

fn data_window(name: &str, b: [i32; 4]) -> Vec<u8> {
    attr(
        name,
        "box2i",
        &b.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(),
    )
}

/// `n`개 채널(`pixel_type`: 0 uint, 1 half, 2 float).
fn channels(n: usize, pixel_type: i32) -> Vec<u8> {
    let mut v = Vec::new();
    for i in 0..n {
        v.extend_from_slice(format!("c{i}\0").as_bytes());
        v.extend_from_slice(&pixel_type.to_le_bytes());
        v.extend_from_slice(&[0, 0, 0, 0]);
        v.extend_from_slice(&1i32.to_le_bytes());
        v.extend_from_slice(&1i32.to_le_bytes());
    }
    v.push(0);
    attr("channels", "chlist", &v)
}

fn compression(c: u8) -> Vec<u8> {
    attr("compression", "compression", &[c])
}

fn tiles(x: u32, y: u32) -> Vec<u8> {
    let mut v = x.to_le_bytes().to_vec();
    v.extend_from_slice(&y.to_le_bytes());
    v.push(0);
    attr("tiles", "tiledesc", &v)
}

/// 머리 목록으로 EXR 앞부분을 만든다(본체 없음). 머리가 둘 이상이면 멀티파트 표지와 끝 빈 머리를 붙인다.
fn exr_head(headers: &[Vec<Vec<u8>>]) -> Vec<u8> {
    let multi = headers.len() > 1;
    let mut f = vec![
        0x76,
        0x2f,
        0x31,
        0x01,
        2,
        if multi { 0x10 } else { 0 },
        0,
        0,
    ];
    for h in headers {
        for a in h {
            f.extend_from_slice(a);
        }
        f.push(0);
    }
    if multi {
        f.push(0);
    }
    f
}

/// 정상 모양의 머리 한 개: 창 `w`x`h`, 채널, 압축.
fn simple_head(w: i32, h: i32, nch: usize, pixel_type: i32, comp: u8) -> Vec<Vec<u8>> {
    vec![
        data_window("dataWindow", [0, 0, w - 1, h - 1]),
        channels(nch, pixel_type),
        compression(comp),
    ]
}

fn exr_checked(b: &[u8]) -> Result<(), ErrorKind> {
    precheck::exr_headers_ok(b, lim().max_side()).map_err(|e| e.kind)
}

#[test]
fn exr_header_limits_are_enforced_on_the_raw_bytes() {
    let ok = |h: Vec<Vec<u8>>| exr_checked(&exr_head(&[h]));
    // 정상 범위.
    assert_eq!(ok(simple_head(1000, 1000, 4, 2, 3)), Ok(()));
    assert_eq!(ok(simple_head(65_535, 65_535, 4, 1, 3)), Ok(()));
    // 자료 창: 한 변 상한 초과(i32 넘침이 나는 극단 포함).
    assert_eq!(
        ok(simple_head(500_000_000, 16, 4, 2, 3)),
        Err(ErrorKind::TooLarge)
    );
    assert_eq!(
        ok(simple_head(16, 65_536, 4, 2, 3)),
        Err(ErrorKind::TooLarge)
    );
    let extreme = vec![
        data_window("dataWindow", [i32::MIN, i32::MIN, i32::MAX, i32::MAX]),
        channels(4, 2),
        compression(3),
    ];
    assert_eq!(ok(extreme), Err(ErrorKind::TooLarge));
    // 거꾸로 된 창(max < min)은 크기가 0 이하다.
    let inverted = vec![
        data_window("dataWindow", [10, 10, 0, 0]),
        channels(4, 2),
        compression(3),
    ];
    assert!(ok(inverted).is_err());
    // 채널 수.
    assert_eq!(ok(simple_head(100, 100, 16, 2, 3)), Ok(()));
    assert_eq!(ok(simple_head(100, 100, 17, 2, 3)), Err(ErrorKind::Corrupt));
    // 한 블록 바이트: 65535 폭 x 32줄(PIZ) x 16채널 x 4바이트 = 134 MB > 64 MiB. ZIP(16줄) x 4 half = 8 MB는 통과.
    assert_eq!(
        ok(simple_head(65_535, 100, 16, 2, 4)),
        Err(ErrorKind::TooLarge)
    );
    assert_eq!(ok(simple_head(65_535, 100, 4, 1, 3)), Ok(()));
    // 모르는 압축 번호는 가장 높은 줄 수로 본다(DWAB 256줄).
    assert_eq!(
        ok(simple_head(65_535, 100, 4, 2, 9)),
        Err(ErrorKind::TooLarge)
    );
    // 타일: 한 변 4096까지, 타일 수 상한.
    let tiled = |x, y| {
        let mut h = simple_head(100, 100, 1, 2, 3);
        h.push(tiles(x, y));
        ok(h)
    };
    assert_eq!(tiled(4096, 4096), Ok(()));
    assert_eq!(tiled(4097, 64), Err(ErrorKind::TooLarge));
    assert_eq!(tiled(64, 5000), Err(ErrorKind::TooLarge));
    assert_eq!(tiled(0, 64), Err(ErrorKind::Corrupt));
    let mut many_tiles = vec![
        data_window("dataWindow", [0, 0, 65_534, 65_534]),
        channels(1, 1),
        compression(3),
    ];
    many_tiles.push(tiles(1, 1)); // 타일 43억 개
    assert_eq!(ok(many_tiles), Err(ErrorKind::TooLarge));
    // 버전 칸.
    let mut v3 = exr_head(&[simple_head(8, 8, 3, 2, 3)]);
    v3[4] = 3;
    assert!(exr_checked(&v3).is_err());
}

#[test]
fn exr_header_count_and_size_caps() {
    // 머리 8개까지.
    let part = || simple_head(8, 8, 3, 2, 3);
    assert_eq!(exr_checked(&exr_head(&vec![part(); 8])), Ok(()));
    assert_eq!(
        exr_checked(&exr_head(&vec![part(); 9])),
        Err(ErrorKind::Corrupt)
    );
    // 속성 합계 512개까지(필수 3개 + 덧붙임).
    let with_extras = |n: usize| {
        let mut h = part();
        for i in 0..n {
            h.push(attr(&format!("x{i}"), "string", b"v"));
        }
        exr_head(&[h])
    };
    assert_eq!(exr_checked(&with_extras(509)), Ok(()));
    assert_eq!(exr_checked(&with_extras(510)), Err(ErrorKind::Corrupt));
    // 머리 구역 256 KiB까지: 큰 속성 하나, 끝나지 않는 이름.
    let mut big = part();
    big.push(attr("note", "string", &vec![b'x'; 300 * 1024]));
    assert_eq!(exr_checked(&exr_head(&[big])), Err(ErrorKind::Corrupt));
    let mut endless = exr_head(&[part()]);
    endless.truncate(8);
    endless.extend_from_slice(&vec![b'a'; 300 * 1024]);
    assert_eq!(exr_checked(&endless), Err(ErrorKind::Corrupt));
}

#[test]
fn exr_header_scan_stops_quietly_when_the_input_ends_early() {
    // 입력이 상한보다 짧게 끝나면(잘림, 64 KiB probe) 거부하지 않는다: 크레이트가 짧은 입력으로 알아서 실패한다.
    let good = exr_head(&[simple_head(1000, 1000, 4, 2, 3)]);
    for n in 0..good.len() {
        assert_eq!(exr_checked(&good[..n]), Ok(()), "{n}");
    }
    // 잘렸어도 이미 읽은 속성이 규칙을 어기면 거부한다.
    let bad = exr_head(&[simple_head(500_000_000, 16, 4, 2, 3)]);
    let cut = bad.len() - 30;
    assert_eq!(exr_checked(&bad[..cut]), Err(ErrorKind::TooLarge));
    // 64 KiB만 받아도 속성 개수 상한(512)은 이미 넘었다.
    let mut long = exr_head(&[simple_head(8, 8, 3, 2, 3)]);
    long.truncate(long.len() - 1);
    for i in 0..30_000 {
        long.extend_from_slice(&attr(&format!("n{i}"), "string", b"v"));
    }
    assert_eq!(exr_checked(&long[..HEADER_PEEK]), Err(ErrorKind::Corrupt));
}

/// 헤더 끝(빈 이름) 위치를 찾아 거기에 속성을 끼워 넣는다.
fn insert_attrs(exr: &[u8], extra: &[u8]) -> Vec<u8> {
    let mut pos = 8;
    while exr[pos] != 0 {
        while exr[pos] != 0 {
            pos += 1;
        }
        pos += 1;
        while exr[pos] != 0 {
            pos += 1;
        }
        pos += 1;
        let n = i32::from_le_bytes(exr[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4 + n;
    }
    let mut out = exr[..pos].to_vec();
    out.extend_from_slice(extra);
    out.extend_from_slice(&exr[pos..]);
    out
}

#[test]
fn exr_report_repros_are_refused_by_open() {
    let good = exr_of(16, 16, true, |x, y| [x as f32, y as f32, 0.5, 1.0]);
    assert!(open_ok(&good, Format::Exr, false));
    // H1: 표시 창은 16x16 그대로이고 자료 창만 거대하다(작은 파일이 96 GB 할당을 요청하던 입력).
    let mut huge = good.clone();
    patch_box(&mut huge, b"dataWindow", [0, 0, 499_999_999, 15]);
    assert_eq!(open_err(&huge, Format::Exr, false), ErrorKind::TooLarge);
    let mut tall = good.clone();
    patch_box(&mut tall, b"dataWindow", [0, 0, 15, 499_999_999]);
    assert_eq!(open_err(&tall, Format::Exr, true), ErrorKind::TooLarge);
    assert!(decode(&huge, &DecodeOptions::default()).is_err());
    // H2: 고유 이름 속성이 수천 개.
    let mut extra = Vec::new();
    for i in 0..30_000 {
        extra.extend_from_slice(&attr(&format!("attr{i}"), "string", b"v"));
    }
    let many = insert_attrs(&good, &extra);
    assert_eq!(open_err(&many, Format::Exr, false), ErrorKind::Corrupt);
    assert!(decode(&many, &DecodeOptions::default()).is_err());
    // 정상 EXR은 그대로 열린다.
    assert_eq!(decoded(&good).width, 16);
    // 속성을 끼우면 청크 오프셋표가 어긋나 본체는 못 읽지만, 머리 검사는 통과한다.
    let few = insert_attrs(&good, &attr("comments", "string", b"hello"));
    assert!(open_ok(&few, Format::Exr, true));
}

// ---- H3: ICO 안의 PNG ------------------------------------------------------------------------

#[test]
fn ico_with_an_iccp_bomb_png_is_refused() {
    let bomb = png_with_icc(vec![0u8; 8 * 1024 * 1024]); // 압축본 약 8 KiB, 풀면 8 MiB(상한 4 MiB 초과)
    assert!(bomb.len() < 64 * 1024);
    let ico = ico_of_pngs(&[(1, 1, 32, bomb.clone())]);
    assert_eq!(open_err(&ico, Format::Ico, false), ErrorKind::Corrupt);
    assert!(ImageDecoder.probe(&ico, &lim()).is_err());
    assert!(decode(&ico, &DecodeOptions::default()).is_err());
    // 둘째 항목에 있어도, 더 큰 정상 항목이 있어도 거부한다.
    let both = ico_of_pngs(&[(16, 16, 32, png(16, 16)), (1, 1, 8, bomb)]);
    assert_eq!(open_err(&both, Format::Ico, true), ErrorKind::Corrupt);
    // 정상 PNG만 든 ICO는 열린다.
    let fine = ico_of_pngs(&[(16, 16, 32, png(16, 16))]);
    assert_eq!(decoded(&fine).width, 16);
}

#[test]
fn ico_entries_sharing_one_png_are_checked_once_and_keep_the_error_detail() {
    let bomb = png_with_icc(vec![0u8; 8 * 1024 * 1024]);
    let one = ico_of_pngs(&[(1, 1, 32, bomb)]);
    // 같은 (오프셋, 길이)를 가리키는 항목 둘: 항목 하나를 복제하고 오프셋을 16바이트 뒤로 민다.
    let mut f = one[..6].to_vec();
    f[4] = 2;
    let mut entry = one[6..22].to_vec();
    let off = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) + 16;
    entry[12..16].copy_from_slice(&off.to_le_bytes());
    f.extend_from_slice(&entry);
    f.extend_from_slice(&entry);
    f.extend_from_slice(&one[22..]);
    let e = open(&f, Format::Ico, &lim(), true).err().expect("거부");
    assert_eq!(e.kind, ErrorKind::Corrupt);
    assert!(e.detail.starts_with("ICO: "), "{}", e.detail);
}

// ---- M1: CgBI 청크 지연 탐색 --------------------------------------------------------------------

fn empty_idat() -> [u8; 12] {
    [0, 0, 0, 0, b'I', b'D', b'A', b'T', 0, 0, 0, 0]
}

#[test]
fn cgbi_with_millions_of_empty_idat_chunks_still_decodes() {
    // 청크 목록을 만들지 않는 것은 구조로 보장한다(`idat_parts`가 없고 `next_idat`가 하나씩 찾는다): 이 시험은 결과만 본다.
    let px: Vec<[u8; 4]> = (0..4u8).map(|i| [i * 40, i * 20, 7, 255]).collect();
    let base = cgbi_png(2, 2, 6, &px);
    let at = base.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
    let mut f = base[..at].to_vec();
    for _ in 0..2_000_000 {
        f.extend_from_slice(&empty_idat());
    }
    f.extend_from_slice(&base[at..]);
    let want = decoded(&base);
    let got = limited(move || decode(&f, &DecodeOptions::default()).unwrap());
    assert_eq!(
        got.still().map(|p| &p.bytes),
        want.still().map(|p| &p.bytes)
    );
    // 빈 IDAT만 있으면 오류.
    let mut only = base[..at].to_vec();
    for _ in 0..2_000_000 {
        only.extend_from_slice(&empty_idat());
    }
    only.extend_from_slice(&base[base.len() - 12..]);
    let k = limited(move || {
        open(&only, Format::Png, &Limits::default(), true)
            .err()
            .map(|e| e.kind)
    });
    assert_eq!(k, Some(ErrorKind::Corrupt));
}

// ---- 선언 크기 대비 데이터 길이(할당 전 거부) -----------------------------------------------------------

#[test]
fn declared_sizes_larger_than_the_data_are_refused_in_open_before_any_buffer() {
    let mut tga = tga_header(2, 11_000, 11_000, 24, 0x20);
    tga.extend_from_slice(&[0; 64]);
    let mut tga_rle = tga_header(10, 11_000, 11_000, 24, 0x20);
    tga_rle.extend_from_slice(&[0; 64]);
    let mut qoi = b"qoif".to_vec();
    qoi.extend_from_slice(&11_000u32.to_be_bytes());
    qoi.extend_from_slice(&11_000u32.to_be_bytes());
    qoi.extend_from_slice(&[4, 0, 0, 0, 0, 0]);
    let mut hdr = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 9000 +X 9000\n".to_vec();
    hdr.extend_from_slice(&[0x80; 100]);
    let cases: Vec<(&str, Vec<u8>, Format)> = vec![
        ("P6", b"P6\n11000 11000\n255\nabc".to_vec(), Format::Pnm),
        ("P5", b"P5\n30000 30000\n255\nabc".to_vec(), Format::Pnm),
        ("P4", b"P4\n30000 30000\nabc".to_vec(), Format::Pnm),
        ("P3", b"P3\n11000 11000\n255\n1 2 3".to_vec(), Format::Pnm),
        ("P1", b"P1\n30000 30000\n1 0".to_vec(), Format::Pnm),
        (
            "P7",
            b"P7\nWIDTH 9000\nHEIGHT 9000\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\nabc"
                .to_vec(),
            Format::Pnm,
        ),
        ("TGA", tga, Format::Tga),
        ("TGA RLE", tga_rle, Format::Tga),
        ("QOI", qoi, Format::Qoi),
        ("HDR", hdr, Format::Hdr),
    ];
    for (name, bytes, format) in cases {
        // 머리만 보는 probe 쪽 `open`은 통과하고, 전체를 받은 `open`이 거부한다: 거부는 버퍼를 잡기 전이다.
        assert!(open_ok(&bytes, format, false), "{name}: 머리는 정상");
        assert_eq!(open_err(&bytes, format, true), ErrorKind::Corrupt, "{name}");
        assert!(decode(&bytes, &DecodeOptions::default()).is_err(), "{name}");
    }
}

#[test]
fn data_exactly_as_long_as_declared_still_decodes() {
    let rgb12 = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    let with = |head: &[u8], data: &[u8]| [head, data].concat();
    // 경계: 정확히 맞으면 열리고 한 바이트 모자라면 닫힌다.
    for (name, head, need) in [
        ("P6", &b"P6\n2 2\n255\n"[..], 12),
        ("P6 comment", b"P6\n# note\n2 2\n# x\n255\n", 12),
        ("P5 16", b"P5\n2 2\n65535\n", 8),
        ("P4", b"P4\n9 2\n", 4),
        (
            "P7",
            b"P7\nWIDTH 2\nHEIGHT 2\nDEPTH 3\nMAXVAL 255\nTUPLTYPE RGB\nENDHDR\n",
            12,
        ),
    ] {
        let data = vec![0x55u8; need];
        assert!(
            decode(&with(head, &data), &DecodeOptions::default()).is_ok(),
            "{name}"
        );
        assert!(
            decode(&with(head, &data[..need - 1]), &DecodeOptions::default()).is_err(),
            "{name} -1"
        );
    }
    let mut tga = tga_header(2, 2, 2, 24, 0x20);
    tga.extend_from_slice(&rgb12);
    assert_eq!(decoded(&tga).width, 2);
    tga.pop();
    assert!(decode(&tga, &DecodeOptions::default()).is_err());
    // QOI 한 장 왕복(런이 많은 단색)은 하한 w*h/62 바이트보다 길어 그대로 열린다.
    let flat = encode(
        &DynamicImage::ImageRgba8(gradient(64, 64, 255)),
        ImageFormat::Qoi,
    );
    assert_eq!(decoded(&flat).width, 64);
    // 한 색으로만 채운 큰 QOI: 62픽셀이 1바이트(런)라 하한에 거의 닿는다.
    let solid = image::RgbaImage::from_pixel(620, 62, image::Rgba([9, 9, 9, 255]));
    let solid = encode(&DynamicImage::ImageRgba8(solid), ImageFormat::Qoi);
    assert_eq!(decoded(&solid).width, 620);
}

// ---- L3: DDS 곱 --------------------------------------------------------------------------------

#[test]
fn dds_width_times_height_beyond_u32_is_refused_at_open() {
    let f = [
        dds_header(&DdsHdr {
            w: 65_536,
            h: 65_536,
            fourcc: Some(b"DXT1"),
            ..DdsHdr::default()
        }),
        vec![0; 64],
    ]
    .concat();
    assert_eq!(open_err(&f, Format::Dds, false), ErrorKind::TooLarge);
    let ok = [
        dds_header(&DdsHdr {
            w: 65_535,
            h: 65_535,
            fourcc: Some(b"DXT1"),
            ..DdsHdr::default()
        }),
        vec![0; 64],
    ]
    .concat();
    assert!(open_ok(&ok, Format::Dds, false));
}
