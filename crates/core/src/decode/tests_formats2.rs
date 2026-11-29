//! M9a: 자체 디코더 PCX·DDS·애플 CgBI PNG와 그 적대적 입력.

use super::testgen::*;
use super::*;
use crate::testutil::*;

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

fn kind_of(bytes: Vec<u8>) -> ErrorKind {
    limited(move || decode(&bytes, &DecodeOptions::default()))
        .unwrap_err()
        .kind
}

fn all_prefixes_never_panic(good: &[u8]) {
    let all: Vec<Vec<u8>> = (0..good.len()).map(|n| good[..n].to_vec()).collect();
    limited(move || {
        for t in &all {
            let _ = decode(t, &DecodeOptions::default());
        }
    });
}

fn mutations_never_panic(good: &[u8], seed: u64) {
    let mut rng = Lcg(seed);
    let muts: Vec<Vec<u8>> = (0..400)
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
        for m in &muts {
            let _ = decode(m, &DecodeOptions::default());
        }
    });
}

// ---- PCX ----------------------------------------------------------------------------------

fn pcx_spec(w: u16, h: u16, bpp: u8, planes: u8, bpl: u16, raw: &[u8]) -> PcxSpec {
    PcxSpec {
        w,
        h,
        bpp,
        planes,
        bytes_per_line: bpl,
        version: 5,
        header_palette: [0; 48],
        data: pcx_rle(raw),
        palette256: None,
    }
}

fn header_palette() -> [u8; 48] {
    let mut p = [0u8; 48];
    for i in 0..16 {
        p[i * 3] = (i * 16) as u8;
        p[i * 3 + 1] = (255 - i * 16) as u8;
        p[i * 3 + 2] = i as u8;
    }
    p
}

fn pcx_truecolor(w: u16, h: u16) -> Vec<u8> {
    let bpl = (w + 1) & !1;
    let rgb = rgb_bytes(u32::from(w), u32::from(h));
    let mut raw = Vec::new();
    for y in 0..usize::from(h) {
        for plane in 0..3 {
            for x in 0..usize::from(bpl) {
                raw.push(if x < usize::from(w) {
                    rgb[(y * usize::from(w) + x) * 3 + plane]
                } else {
                    0
                });
            }
        }
    }
    pcx_bytes(&pcx_spec(w, h, 8, 3, bpl, &raw))
}

#[test]
fn pcx_24_bit_planar_decodes_exactly() {
    let img = dec(&pcx_truecolor(13, 7));
    assert_eq!((img.width, img.height), (13, 7));
    let want = rgb_bytes(13, 7);
    for y in 0..7u32 {
        for x in 0..13u32 {
            let i = ((y * 13 + x) * 3) as usize;
            assert_eq!(px(&img, x, y), [want[i], want[i + 1], want[i + 2], 255]);
        }
    }
}

#[test]
fn pcx_256_color_uses_the_trailing_palette() {
    let (w, h) = (7u16, 3u16);
    let bpl = 8u16;
    let mut raw = Vec::new();
    for y in 0..h {
        for x in 0..bpl {
            raw.push(if x < w {
                ((x + y * w) * 11 % 256) as u8
            } else {
                0
            });
        }
    }
    let mut s = pcx_spec(w, h, 8, 1, bpl, &raw);
    s.palette256 = Some(
        (0..256u32)
            .flat_map(|i| [i as u8, (255 - i) as u8, (i / 2) as u8])
            .collect(),
    );
    let img = dec(&pcx_bytes(&s));
    for y in 0..u32::from(h) {
        for x in 0..u32::from(w) {
            let i = (x + y * u32::from(w)) * 11 % 256;
            assert_eq!(
                px(&img, x, y),
                [i as u8, (255 - i) as u8, (i / 2) as u8, 255]
            );
        }
    }
}

#[test]
fn pcx_four_bit_packed_two_bit_and_one_bit_and_planar_16_colors() {
    // 4비트 한 면(니블 둘이 한 바이트).
    let (w, h) = (5u16, 2u16);
    let mut raw = Vec::new();
    for y in 0..h {
        let idx: Vec<u8> = (0..w).map(|x| ((x + y * w) % 16) as u8).collect();
        for pair in 0..3 {
            let hi = idx.get(pair * 2).copied().unwrap_or(0);
            let lo = idx.get(pair * 2 + 1).copied().unwrap_or(0);
            raw.push(hi << 4 | lo);
        }
    }
    let mut s = pcx_spec(w, h, 4, 1, 3, &raw);
    s.header_palette = header_palette();
    let img = dec(&pcx_bytes(&s));
    for y in 0..u32::from(h) {
        for x in 0..u32::from(w) {
            let i = ((x + y * u32::from(w)) % 16) as usize;
            let pal = header_palette();
            assert_eq!(
                px(&img, x, y),
                [pal[i * 3], pal[i * 3 + 1], pal[i * 3 + 2], 255]
            );
        }
    }
    // 2비트: 번호 x % 4.
    let mut s = pcx_spec(6, 1, 2, 1, 2, &[0b00_01_10_11, 0b00_01_00_00]);
    s.header_palette = header_palette();
    let img = dec(&pcx_bytes(&s));
    assert_eq!(px(&img, 1, 0)[0], 16);
    assert_eq!(px(&img, 3, 0)[0], 48);
    assert_eq!(px(&img, 5, 0)[0], 16);
    // 1비트 한 면: 0 검정, 1 흰색.
    let s = pcx_spec(
        10,
        2,
        1,
        1,
        2,
        &[0b1010_1010, 0b1100_0000, 0b0000_0000, 0b0100_0000],
    );
    let img = dec(&pcx_bytes(&s));
    assert_eq!(px(&img, 0, 0), [255, 255, 255, 255]);
    assert_eq!(px(&img, 1, 0), [0, 0, 0, 255]);
    assert_eq!(px(&img, 8, 0), [255, 255, 255, 255]);
    assert_eq!(px(&img, 9, 0), [255, 255, 255, 255]);
    assert_eq!(px(&img, 1, 1), [0, 0, 0, 255]);
    assert_eq!(px(&img, 9, 1), [255, 255, 255, 255]);
    assert_eq!(px(&img, 0, 1), [0, 0, 0, 255]);
    // 1비트 4면(16색 EGA 평면): 번호 = 면 비트 합.
    let (w, h) = (9u16, 1u16);
    let idx: Vec<u8> = (0..w).map(|x| ((x * 3) % 16) as u8).collect();
    let mut raw = Vec::new();
    for p in 0..4 {
        for byte in 0..2 {
            let mut b = 0u8;
            for bit in 0..8 {
                let x = byte * 8 + bit;
                if x < usize::from(w) {
                    b |= ((idx[x] >> p) & 1) << (7 - bit);
                }
            }
            raw.push(b);
        }
    }
    let mut s = pcx_spec(w, h, 1, 4, 2, &raw);
    s.header_palette = header_palette();
    let img = dec(&pcx_bytes(&s));
    for x in 0..u32::from(w) {
        let i = usize::from(idx[x as usize]);
        assert_eq!(px(&img, x, 0)[0], header_palette()[i * 3], "{x}");
    }
}

#[test]
fn pcx_rle_runs_may_cross_rows_and_literal_bytes_above_0xc0_are_escaped() {
    // 한 줄이 전부 같은 값(0xC5 = 이스케이프가 필요한 값)이고 줄 경계를 넘는 런.
    let w = 20u16;
    let raw: Vec<u8> = vec![0xC5; usize::from(w) * 3 * 4]; // 4줄 × 3면
    let img = dec(&pcx_bytes(&pcx_spec(w, 4, 8, 3, w, &raw)));
    assert_eq!(px(&img, 19, 3), [0xC5, 0xC5, 0xC5, 255]);
    // 길이 0 런은 아무것도 내지 않는다.
    let mut s = pcx_spec(1, 1, 8, 3, 2, &[]);
    s.data = vec![0xC0, 9, 7, 7, 7, 7, 7, 7];
    let img = dec(&pcx_bytes(&s));
    assert_eq!(px(&img, 0, 0), [7, 7, 7, 255]);
}

#[test]
fn pcx_extra_data_beyond_the_declared_size_is_ignored_and_never_expanded() {
    // 선언은 8x2 트루컬러(48바이트)지만 RLE 스트림은 63바이트 런 수만 개다.
    let mut s = pcx_spec(8, 2, 8, 3, 8, &[]);
    s.data = [0xFF, 0x41].repeat(200_000);
    // 시간 대신 결과로 본다: 선언 크기만큼만 만들고 끝난다(멈추면 `limited`가 30초에 실패).
    let img = limited(move || dec(&pcx_bytes(&s)));
    assert_eq!((img.width, img.height), (8, 2));
    assert_eq!(px(&img, 7, 1), [0x41, 0x41, 0x41, 255]);
}

#[test]
fn pcx_headers_that_lie_about_size_are_refused_before_allocating() {
    // 10000x10000 8비트(팔레트): 데이터는 겨우 몇 바이트.
    let mut s = pcx_spec(10_000, 10_000, 8, 1, 10_000, &[1, 2, 3]);
    s.palette256 = Some(vec![0; 768]);
    assert_eq!(kind_of(pcx_bytes(&s)), ErrorKind::Corrupt);
    // 65535×65536 → 한 변 상한 초과.
    let mut h = pcx_bytes(&pcx_spec(1, 1, 8, 3, 2, &[0; 6]));
    h[8..10].copy_from_slice(&65_534u16.to_le_bytes());
    h[10..12].copy_from_slice(&u16::MAX.to_le_bytes());
    h[66..68].copy_from_slice(&u16::MAX.to_le_bytes());
    let k = kind_of(h); // 데이터가 모자란 거짓 머리는 Corrupt, 데이터가 있는 진짜 거대 파일은 TooLarge
    assert!(
        matches!(k, ErrorKind::TooLarge | ErrorKind::Corrupt),
        "{k:?}"
    );
    let mut real = pcx_bytes(&pcx_spec(1, 65_535, 8, 3, 2, &[]));
    real[10..12].copy_from_slice(&65_535u16.to_le_bytes()); // 높이 65536
    real.extend(std::iter::repeat_n([0xFFu8, 0x00].into_iter(), 1_000_000 / 2).flatten());
    assert_eq!(kind_of(real), ErrorKind::TooLarge);
    // 줄 바이트 수가 픽셀 폭보다 작다 → PCX로 받지 않는다.
    let mut bad = pcx_bytes(&pcx_spec(16, 1, 8, 3, 16, &[0; 48]));
    bad[66..68].copy_from_slice(&4u16.to_le_bytes());
    assert_eq!(kind_of(bad), ErrorKind::UnsupportedFormat);
}

#[test]
fn pcx_missing_or_short_palette_and_unsupported_combinations_fail_cleanly() {
    // 256색인데 팔레트가 없다 / 마커가 틀리다 / 팔레트가 잘렸다.
    let raw = vec![1u8; 4 * 2];
    let mut s = pcx_spec(4, 2, 8, 1, 4, &raw);
    assert_eq!(kind_of(pcx_bytes(&s)), ErrorKind::Corrupt);
    s.palette256 = Some(vec![0; 700]);
    assert_eq!(kind_of(pcx_bytes(&s)), ErrorKind::Corrupt);
    let mut ok = pcx_spec(4, 2, 8, 1, 4, &raw);
    ok.palette256 = Some(vec![5; 768]);
    let mut b = pcx_bytes(&ok);
    let at = b.len() - 769;
    b[at] = 0x0B;
    assert_eq!(kind_of(b), ErrorKind::Corrupt);
    // 지원하지 않는 비트/면 조합.
    let s = pcx_spec(4, 2, 8, 4, 4, &[0; 32]);
    assert_eq!(kind_of(pcx_bytes(&s)), ErrorKind::UnsupportedFormat);
    let s = pcx_spec(4, 2, 4, 3, 2, &[0; 12]);
    assert_eq!(kind_of(pcx_bytes(&s)), ErrorKind::UnsupportedFormat);
}

#[test]
fn pcx_truncation_and_mutation_never_panic() {
    let good = pcx_truecolor(9, 5);
    all_prefixes_never_panic(&good);
    mutations_never_panic(&good, 11);
    let mut s = pcx_spec(6, 3, 8, 1, 6, &[3; 18]);
    s.palette256 = Some((0..768).map(|i| i as u8).collect());
    let good = pcx_bytes(&s);
    all_prefixes_never_panic(&good);
    mutations_never_panic(&good, 12);
}

#[test]
fn pcx_header_checks_reject_look_alikes() {
    let good = pcx_truecolor(4, 4);
    assert_eq!(guess(&good).unwrap(), Format::Pcx);
    for (i, v) in [
        (0usize, 11u8),
        (1, 1),
        (1, 6),
        (2, 0),
        (3, 3),
        (3, 16),
        (65, 0),
        (65, 5),
        (64, 1),
    ] {
        let mut b = good.clone();
        b[i] = v;
        assert!(!matches!(guess(&b), Ok(Format::Pcx)), "byte {i} = {v}");
    }
    // xmax < xmin.
    let mut b = good.clone();
    b[8..10].copy_from_slice(&0u16.to_le_bytes());
    b[4..6].copy_from_slice(&5u16.to_le_bytes());
    assert!(!matches!(guess(&b), Ok(Format::Pcx)));
    // 머리가 128바이트에 못 미친다.
    assert!(!matches!(guess(&good[..127]), Ok(Format::Pcx)));
}

// ---- DDS ----------------------------------------------------------------------------------

fn dds_file(hdr: &DdsHdr, data: &[u8]) -> Vec<u8> {
    let mut f = dds_header(hdr);
    f.extend_from_slice(data);
    f
}

fn bc1_file(w: u32, h: u32, blocks: &[[u8; 8]]) -> Vec<u8> {
    let data: Vec<u8> = blocks.iter().flatten().copied().collect();
    dds_file(
        &DdsHdr {
            w,
            h,
            fourcc: Some(b"DXT1"),
            ..DdsHdr::default()
        },
        &data,
    )
}

#[test]
fn dds_uncompressed_rgba8_with_masks_and_dx10_decode_exactly() {
    let data: Vec<u8> = (0..6u8)
        .flat_map(|i| [i * 10, i * 20, i * 30, 200 + i])
        .collect();
    let f = dds_file(
        &DdsHdr {
            w: 3,
            h: 2,
            rgba_masks: true,
            ..DdsHdr::default()
        },
        &data,
    );
    let img = dec(&f);
    assert_eq!((img.width, img.height), (3, 2));
    assert_eq!(px(&img, 2, 1), [50, 100, 150, 205]);
    assert_eq!(px(&img, 0, 0), [0, 0, 0, 200]);
    // DXGI_FORMAT_R8G8B8A8_UNORM(28)
    let f = dds_file(
        &DdsHdr {
            w: 3,
            h: 2,
            fourcc: Some(b"DX10"),
            dxgi: Some(28),
            ..DdsHdr::default()
        },
        &data,
    );
    assert_eq!(px(&dec(&f), 1, 1), [40, 80, 120, 204]);
    // DXGI_FORMAT_B8G8R8A8_UNORM(87): 파랑·빨강 자리가 바뀐다.
    let f = dds_file(
        &DdsHdr {
            w: 1,
            h: 1,
            fourcc: Some(b"DX10"),
            dxgi: Some(87),
            ..DdsHdr::default()
        },
        &[1, 2, 3, 4],
    );
    assert_eq!(px(&dec(&f), 0, 0), [3, 2, 1, 4]);
}

#[test]
fn dds_bc1_solid_blocks_and_sizes_that_are_not_multiples_of_four() {
    let red = bc1_solid(0xF800);
    let green = bc1_solid(0x07E0);
    let img = dec(&bc1_file(4, 4, &[red]));
    assert_eq!(px(&img, 2, 2), [255, 0, 0, 255]);
    // 6x5: 블록 2x2개, 가장자리는 잘려 나온다.
    let img = dec(&bc1_file(6, 5, &[red, green, green, red]));
    assert_eq!((img.width, img.height), (6, 5));
    assert_eq!(px(&img, 0, 0), [255, 0, 0, 255]);
    assert_eq!(px(&img, 5, 0), [0, 255, 0, 255]);
    assert_eq!(px(&img, 0, 4), [0, 255, 0, 255]);
    assert_eq!(px(&img, 5, 4), [255, 0, 0, 255]);
}

#[test]
fn dds_bc7_solid_block_is_exact() {
    let f = dds_file(
        &DdsHdr {
            fourcc: Some(b"DX10"),
            dxgi: Some(98), // BC7_UNORM
            ..DdsHdr::default()
        },
        &bc7_solid(201, 101, 51, 255),
    );
    let img = dec(&f);
    assert_eq!(px(&img, 0, 0), [201, 101, 51, 255]);
    assert_eq!(px(&img, 3, 3), [201, 101, 51, 255]);
}

#[test]
fn dds_bc6h_is_tone_mapped_with_golden_values() {
    // 10비트 끝점 0x100 → 약 0.0069, 0x200 → 약 1.51, 0x300 → 약 323(선형): sRGB 약 20 / 248 / 255.
    let f = dds_file(
        &DdsHdr {
            fourcc: Some(b"DX10"),
            dxgi: Some(95), // BC6H_UF16
            ..DdsHdr::default()
        },
        &bc6h_solid(0x200, 0x100, 0x300),
    );
    let img = dec(&f);
    let p = px(&img, 1, 1);
    assert!(near(p, [248, 20, 255, 255], 4), "{p:?}");
    let info = ImageDecoder.probe(&f, &Limits::default()).unwrap();
    assert_eq!(info.format, Format::Dds);
    assert!(info.float && !info.rgba8);
    assert_eq!(info.native_bytes, 4 * 4 * 16);
    assert_eq!(info.scratch_bytes, 2 * info.native_bytes);
}

#[test]
fn dds_float_rgba32_is_tone_mapped_and_alpha_stays_linear() {
    let data: Vec<u8> = [0.18f32, 1.0, 50.0, 0.5]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let f = dds_file(
        &DdsHdr {
            w: 1,
            h: 1,
            fourcc: Some(b"DX10"),
            dxgi: Some(2), // R32G32B32A32_FLOAT
            ..DdsHdr::default()
        },
        &data,
    );
    let p = px(&dec(&f), 0, 0);
    assert!(near(p, [118, 243, 255, 128], 4), "{p:?}");
}

#[test]
fn dds_mip_chain_cube_map_and_volume_use_the_first_surface_only() {
    let red = bc1_solid(0xF800);
    let green = bc1_solid(0x07E0);
    // 밉 4단계: 첫 밉(8x8 = 블록 4개)은 빨강, 나머지는 초록.
    let mut data: Vec<u8> = [red; 4].iter().flatten().copied().collect();
    data.extend([green; 1 + 1 + 1].iter().flatten());
    let f = dds_file(
        &DdsHdr {
            w: 8,
            h: 8,
            mips: 4,
            fourcc: Some(b"DXT1"),
            ..DdsHdr::default()
        },
        &data,
    );
    assert_eq!(px(&dec(&f), 7, 7), [255, 0, 0, 255]);
    // 큐브맵: 첫 면(+X)만. 면 6개가 모두 있다.
    let mut data: Vec<u8> = red.to_vec();
    for _ in 0..5 {
        data.extend_from_slice(&green);
    }
    let f = dds_file(
        &DdsHdr {
            cube: true,
            fourcc: Some(b"DXT1"),
            ..DdsHdr::default()
        },
        &data,
    );
    assert_eq!(px(&dec(&f), 0, 0), [255, 0, 0, 255]);
    // 3D 텍스처 4x4x3: 첫 슬라이스만.
    let mut data = Vec::new();
    for s in 0..3u8 {
        data.extend((0..16).flat_map(|_| [10 + s, 20 + s, 30 + s, 255]));
    }
    let f = dds_file(
        &DdsHdr {
            depth: 3,
            rgba_masks: true,
            ..DdsHdr::default()
        },
        &data,
    );
    let img = dec(&f);
    assert_eq!((img.width, img.height), (4, 4));
    assert_eq!(px(&img, 3, 3), [10, 20, 30, 255]);
}

#[test]
fn dds_huge_mip_or_array_counts_do_not_matter_but_huge_sizes_are_refused() {
    let red = bc1_solid(0xF800);
    // 밉 수 u32::MAX는 첫 밉만 풀어 무시한다.
    let mut f = bc1_file(4, 4, &[red]);
    f[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(px(&dec(&f), 0, 0), [255, 0, 0, 255]);
    // DX10 배열 크기 u32::MAX도 무시.
    let f = dds_file(
        &DdsHdr {
            fourcc: Some(b"DX10"),
            dxgi: Some(71), // BC1_UNORM
            array_size: u32::MAX,
            ..DdsHdr::default()
        },
        &red,
    );
    assert_eq!(px(&dec(&f), 0, 0), [255, 0, 0, 255]);
    // 크기: 0, u32::MAX, 곱셈 넘침, 65536, 입력보다 큰 표면.
    for (w, h) in [
        (0, 4),
        (4, 0),
        (u32::MAX, u32::MAX),
        (u32::MAX, 1),
        (65_536, 65_536),
        (16_384, 16_384),
    ] {
        let f = bc1_file(w, h, &[red]);
        let k = kind_of(f);
        assert!(
            matches!(
                k,
                ErrorKind::TooLarge | ErrorKind::Corrupt | ErrorKind::OutOfMemory
            ),
            "{w}x{h}: {k:?}"
        );
    }
}

#[test]
fn dds_unsupported_format_short_data_and_bad_headers_fail_cleanly() {
    // 모르는 FourCC, 지원 밖 DXGI(R10G10B10A2 = 24).
    let f = dds_file(
        &DdsHdr {
            fourcc: Some(b"ABCD"),
            ..DdsHdr::default()
        },
        &[0; 64],
    );
    assert_eq!(kind_of(f), ErrorKind::UnsupportedFormat);
    let f = dds_file(
        &DdsHdr {
            fourcc: Some(b"DX10"),
            dxgi: Some(24),
            ..DdsHdr::default()
        },
        &[0; 64],
    );
    assert_eq!(kind_of(f), ErrorKind::UnsupportedFormat);
    // 표면이 모자란다.
    let f = dds_file(
        &DdsHdr {
            w: 64,
            h: 64,
            fourcc: Some(b"DXT1"),
            ..DdsHdr::default()
        },
        &[0; 16],
    );
    assert_eq!(kind_of(f), ErrorKind::Corrupt);
    // 머리 크기 칸이 124가 아니다.
    let mut f = bc1_file(4, 4, &[bc1_solid(0)]);
    f[4..8].copy_from_slice(&123u32.to_le_bytes());
    assert_eq!(kind_of(f), ErrorKind::Corrupt);
}

#[test]
fn dds_truncation_and_mutation_never_panic() {
    let good = bc1_file(8, 8, &[bc1_solid(0xF800); 4]);
    all_prefixes_never_panic(&good);
    mutations_never_panic(&good, 21);
    let good = dds_file(
        &DdsHdr {
            fourcc: Some(b"DX10"),
            dxgi: Some(98),
            ..DdsHdr::default()
        },
        &bc7_solid(1, 1, 1, 1),
    );
    all_prefixes_never_panic(&good);
    mutations_never_panic(&good, 22);
}

// ---- 애플 CgBI PNG ----------------------------------------------------------------------------

fn cgbi_pixels() -> Vec<[u8; 4]> {
    vec![
        [255, 0, 0, 255],
        [0, 255, 0, 128],
        [10, 20, 30, 0],
        [200, 100, 50, 64],
    ]
}

#[test]
fn cgbi_rgba_is_swapped_and_unpremultiplied() {
    let bytes = cgbi_png(2, 2, 6, &cgbi_pixels());
    let img = dec(&bytes);
    assert_eq!((img.width, img.height), (2, 2));
    assert_eq!(px(&img, 0, 0), [255, 0, 0, 255]);
    assert!(
        near(px(&img, 1, 0), [0, 255, 0, 128], 1),
        "{:?}",
        px(&img, 1, 0)
    );
    assert_eq!(px(&img, 0, 1), [0, 0, 0, 0], "알파 0은 색이 없다");
    // 알파 64에서 미리 곱하며 잃은 정밀도(채널당 최대 ±2) 안에서 되돌린다.
    assert!(
        near(px(&img, 1, 1), [200, 100, 50, 64], 3),
        "{:?}",
        px(&img, 1, 1)
    );
}

#[test]
fn cgbi_rgb_without_alpha_is_opaque_and_bgr_is_swapped() {
    let bytes = cgbi_png(2, 1, 2, &[[1, 2, 3, 255], [200, 100, 50, 255]]);
    let img = dec(&bytes);
    assert_eq!(px(&img, 0, 0), [1, 2, 3, 255]);
    assert_eq!(px(&img, 1, 0), [200, 100, 50, 255]);
}

#[test]
fn cgbi_all_png_filters_are_restored() {
    // 줄마다 필터 0~4를 돌려 쓴 6줄 이미지(알파 255라 곱하기 영향 없음).
    let (w, h) = (9u32, 6u32);
    let pixels: Vec<[u8; 4]> = (0..w * h)
        .map(|i| {
            [
                (i * 7 % 256) as u8,
                (i * 13 % 256) as u8,
                (i * 29 % 256) as u8,
                255,
            ]
        })
        .collect();
    let img = dec(&cgbi_png_filtered(w, h, &pixels));
    for y in 0..h {
        for x in 0..w {
            assert_eq!(px(&img, x, y), pixels[(y * w + x) as usize], "{x},{y}");
        }
    }
}

#[test]
fn a_plain_png_is_not_treated_as_cgbi_and_still_decodes() {
    let p = png(12, 9);
    assert!(!cgbi::is_cgbi(&p));
    assert!(cgbi::is_cgbi(&cgbi_png(1, 1, 6, &[[0, 0, 0, 255]])));
    let img = dec(&p);
    assert_eq!((img.width, img.height), (12, 9));
    assert_eq!(
        px(&img, 11, 8),
        crate::testutil::gradient(12, 9, 255).get_pixel(11, 8).0
    );
}

#[test]
fn cgbi_unsupported_layouts_and_damaged_streams_fail_cleanly() {
    // 16비트·팔레트·인터레이스.
    let good = cgbi_png(2, 2, 6, &cgbi_pixels());
    let ihdr_data = 8 + 16 + 8; // 서명 + CgBI 청크(길이 4 + 종류 4 + 데이터 4 + CRC 4) + IHDR 길이·종류
    for (off, v) in [(8usize, 16u8), (9, 3), (12, 1)] {
        let mut b = good.clone();
        b[ihdr_data + off] = v;
        assert_eq!(kind_of(b), ErrorKind::UnsupportedFormat, "off {off}");
    }
    // IDAT가 없다 / 짧다 / 깨졌다 / 잘렸다.
    assert_eq!(kind_of(cgbi_png_raw(2, 2, 6, &[])), ErrorKind::Corrupt);
    assert_eq!(
        kind_of(cgbi_png_raw(40, 40, 6, &raw_deflate(&[0; 30]))),
        ErrorKind::Corrupt
    );
    assert_eq!(
        kind_of(cgbi_png_raw(2, 2, 6, &[0xFF; 40])),
        ErrorKind::Corrupt
    );
    all_prefixes_never_panic(&good);
    mutations_never_panic(&good, 31);
    // 모르는 필터 종류.
    let raw = [vec![9u8], vec![0u8; 8]].concat();
    assert_eq!(
        kind_of(cgbi_png_raw(2, 1, 6, &raw_deflate(&raw))),
        ErrorKind::Corrupt
    );
}

#[test]
fn cgbi_lying_sizes_and_deflate_bombs_are_bounded() {
    // 크기를 속인다: 상한 밖 / 상한 안이지만 IDAT가 한참 모자라다(버퍼를 잡기 전에 거부).
    assert_eq!(
        kind_of(cgbi_png_raw(u32::MAX, u32::MAX, 6, &raw_deflate(&[0; 16]))),
        ErrorKind::TooLarge
    );
    assert_eq!(
        kind_of(cgbi_png_raw(60_000, 60_000, 6, &raw_deflate(&[0; 16]))),
        ErrorKind::TooLarge
    );
    let (w, h) = (7_000u32, 7_000u32);
    assert_eq!(
        kind_of(cgbi_png_raw(w, h, 6, &raw_deflate(&[0; 64]))),
        ErrorKind::Corrupt
    );
    // 압축 폭탄: 2x2 선언인데 IDAT는 40 MB를 낸다. 필요한 줄만 읽고 끝난다.
    let mut raw = Vec::new();
    for _ in 0..2 {
        raw.push(0u8);
        raw.extend_from_slice(&[0, 0, 0, 255, 0, 0, 0, 255]);
    }
    raw.resize(40 * 1024 * 1024, 0);
    let img = limited(move || dec(&cgbi_png_raw(2, 2, 6, &raw_deflate(&raw))));
    assert_eq!(px(&img, 1, 1), [0, 0, 0, 255]);
    // 청크 길이가 입력보다 길다.
    let mut b = cgbi_png(2, 2, 6, &cgbi_pixels());
    let pos = b.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
    b[pos..pos + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(kind_of(b), ErrorKind::Corrupt);
}

// ---- 정보(probe) --------------------------------------------------------------------------------

#[test]
fn probe_reports_each_new_format_with_its_buffer_sizes() {
    let l = Limits::default();
    let p = ImageDecoder.probe(&pcx_truecolor(10, 4), &l).unwrap();
    assert_eq!(
        (p.format, p.width, p.height, p.native_bytes),
        (Format::Pcx, 10, 4, 120)
    );
    assert!(!p.rgba8 && !p.wide && !p.float);
    let p = ImageDecoder
        .probe(&bc1_file(8, 8, &[bc1_solid(0); 4]), &l)
        .unwrap();
    assert_eq!(
        (p.format, p.native_bytes, p.scratch_bytes),
        (Format::Dds, 256, 512)
    );
    assert!(p.rgba8 && !p.float);
    let p = ImageDecoder
        .probe(&cgbi_png(3, 2, 6, &[[0, 0, 0, 255]; 6]), &l)
        .unwrap();
    assert_eq!((p.format, p.native_bytes), (Format::Png, 24));
    assert!(p.rgba8);
    let p = ImageDecoder
        .probe(&tiff_bytes(&TiffSpec::rgb(10, 10)), &l)
        .unwrap();
    assert_eq!((p.format, p.native_bytes), (Format::Tiff, 300));
    assert_eq!(p.scratch_bytes, 400);
}

#[test]
fn probing_a_header_prefix_of_a_pcx_or_dds_works_and_cancelling_is_honoured() {
    let l = Limits::default();
    let mut s = pcx_spec(10_000, 10_000, 8, 1, 10_000, &[0; 10]);
    s.palette256 = Some(vec![0; 768]);
    let p = ImageDecoder.probe(&pcx_bytes(&s)[..200], &l).unwrap();
    assert_eq!((p.width, p.height), (10_000, 10_000));
    let o = DecodeOptions::default();
    o.cancel.cancel();
    assert_eq!(
        decode(&pcx_truecolor(4, 4), &o).unwrap_err().kind,
        ErrorKind::Cancelled
    );
}
