//! 적대적 입력 시험(S7): 상한마다 그 상한을 넘기는 입력, 결정적 변이(뒤집기·잘라내기·순환·범위 밖·거대 개수·거대 길이·
//! 깊은 중첩·zTXt 폭탄·XMP 엔티티 폭탄·잘못된 UTF-8/UTF-16·NUL). 성질: 패닉 없음, 시간 상한, 할당 상한.

use super::exif::{Ifd, exif_parse, exif_parse_with};
use super::report::read_meta_bytes;
use super::samples::*;
use super::xmp::{xmp_parse, xmp_parse_with};
use super::{MetaError, MetaLimits, png_text_parse};
use std::time::{Duration, Instant};

// ---- 손으로 짜는 TIFF ----------------------------------------------------------------------------------------

/// 리틀 엔디언 TIFF 머리 + 주어진 바이트.
pub(super) fn tiff_le(body: &[u8]) -> Vec<u8> {
    let mut v = b"II*\0\x08\0\0\0".to_vec();
    v.extend_from_slice(body);
    v
}

/// IFD(항목들, 다음 IFD 오프셋)를 LE로. 항목은 `(tag, 타입, 개수, 값 칸)`.
pub(super) fn ifd_le(entries: &[(u16, u16, u32, u32)], next: u32) -> Vec<u8> {
    let mut v = (entries.len() as u16).to_le_bytes().to_vec();
    for (tag, typ, count, val) in entries {
        v.extend_from_slice(&tag.to_le_bytes());
        v.extend_from_slice(&typ.to_le_bytes());
        v.extend_from_slice(&count.to_le_bytes());
        v.extend_from_slice(&val.to_le_bytes());
    }
    v.extend_from_slice(&next.to_le_bytes());
    v
}

fn within(max: Duration, f: impl FnOnce()) {
    let t = Instant::now();
    f();
    assert!(t.elapsed() < max, "{:?}", t.elapsed());
}

// ---- IFD 상한 ------------------------------------------------------------------------------------------------

#[test]
fn ifd_pointing_at_itself_terminates() {
    let info = exif_parse(&tiff_le(&ifd_le(&[(0x0112, 3, 1, 1)], 8))).unwrap();
    assert_eq!(info.tags.len(), 1);
    assert!(info.skipped >= 1);
}

#[test]
fn ifd_cycle_through_sub_ifd_and_next_chain_terminates() {
    // IFD0(8)의 ExifIFD 포인터 → IFD0 자신.
    let info = exif_parse(&tiff_le(&ifd_le(
        &[(0x8769, 4, 1, 8), (0x0112, 3, 1, 1)],
        0,
    )))
    .unwrap();
    assert_eq!(info.tags.len(), 1);
    // A(8) → B → A.
    let a = ifd_le(&[(0x0112, 3, 1, 1)], 8 + 18);
    let b = ifd_le(&[(0x0112, 3, 1, 2)], 8);
    let mut body = a;
    body.extend(b);
    let info = exif_parse(&tiff_le(&body)).unwrap();
    assert_eq!(info.tags.len(), 2);
}

#[test]
fn more_than_64_ifds_stop_at_the_limit() {
    // 100개 IFD 사슬(빈 IFD 하나는 2 + 4 = 6바이트).
    let mut body = Vec::new();
    for i in 0..100u32 {
        body.extend(ifd_le(&[], 8 + (i + 1) * 6));
    }
    let info = exif_parse(&tiff_le(&body)).unwrap();
    assert!(info.limits_hit);
}

#[test]
fn nesting_deeper_than_four_levels_is_cut() {
    // IFD가 ExifIFD 포인터로 이어지는 10단 사슬. 각 IFD는 18바이트(항목 1개).
    let mut body = Vec::new();
    for i in 0..10u32 {
        body.extend(ifd_le(&[(0x8769, 4, 1, 8 + (i + 1) * 18)], 0));
    }
    body.extend(ifd_le(&[(0x0112, 3, 1, 1)], 0));
    let info = exif_parse(&tiff_le(&body)).unwrap();
    assert!(info.limits_hit);
    assert!(
        info.tags.is_empty(),
        "깊이 4를 넘는 IFD의 태그는 읽지 않는다: {:?}",
        info.tags
    );
    // 깊이 4 안쪽(IFD0 → 1 → 2 → 3 → 4)의 값은 읽힌다.
    let mut body = Vec::new();
    for i in 0..4u32 {
        body.extend(ifd_le(&[(0x8769, 4, 1, 8 + (i + 1) * 18)], 0));
    }
    body.extend(ifd_le(&[(0x0112, 3, 1, 1)], 0));
    let info = exif_parse(&tiff_le(&body)).unwrap();
    assert_eq!(info.tags.len(), 1);
    assert!(!info.limits_hit);
}

#[test]
fn tag_count_above_4096_is_capped_per_ifd() {
    let entries: Vec<(u16, u16, u32, u32)> = (0..5000u32)
        .map(|i| ((i % 60000) as u16 + 1, 3, 1, i))
        .collect();
    let info = exif_parse(&tiff_le(&ifd_le(&entries, 0))).unwrap();
    assert_eq!(info.tags.len(), 4096);
    assert!(info.limits_hit);
}

#[test]
fn declared_65535_tags_with_a_short_block_does_not_allocate_or_hang() {
    let mut v = b"II*\0\x08\0\0\0".to_vec();
    v.extend_from_slice(&65535u16.to_le_bytes());
    v.extend_from_slice(&[0; 36]);
    within(Duration::from_millis(500), || {
        let info = exif_parse(&v).unwrap();
        assert!(info.tags.len() <= 4096);
        assert!(info.limits_hit && info.skipped > 0);
    });
}

#[test]
fn total_tags_across_ifds_are_capped() {
    // IFD 3개 × 4096 태그(사슬)는 8192개에서 멈춘다.
    let mut body = Vec::new();
    let per = 2 + 4096 * 12 + 4;
    for k in 0..3u32 {
        let entries: Vec<(u16, u16, u32, u32)> =
            (0..4096u32).map(|i| (i as u16 + 1, 3, 1, i)).collect();
        body.extend(ifd_le(
            &entries,
            if k < 2 { 8 + (k + 1) * per as u32 } else { 0 },
        ));
    }
    let info = exif_parse(&tiff_le(&body)).unwrap();
    assert!(info.tags.len() <= 8192, "{}", info.tags.len());
    assert!(info.limits_hit);
}

#[test]
fn huge_value_lengths_are_not_read_or_allocated() {
    for (typ, count) in [
        (2u16, u32::MAX),
        (5, u32::MAX),
        (7, 0x7FFF_FFFF),
        (4, 0x4000_0001),
        (12, u32::MAX / 4),
    ] {
        let info = exif_parse(&tiff_le(&ifd_le(&[(0x010E, typ, count, 0x20)], 0))).unwrap();
        assert!(
            info.limits_hit || info.skipped > 0,
            "type {typ} count {count}"
        );
        assert!(
            info.tags.iter().all(|t| t.value.len() < 100),
            "{:?}",
            info.tags
        );
    }
    // 정확히 64 KiB + 1바이트짜리 값도 보여 주지 않는다.
    let body = ifd_le(&[(0x010E, 2, 64 * 1024 + 1, 0x20)], 0);
    let mut v = tiff_le(&body);
    v.resize(8 + 18 + 12 + 64 * 1024 + 2, b'a');
    assert!(exif_parse(&v).unwrap().limits_hit);
}

#[test]
fn offsets_outside_the_block_are_skipped() {
    let body = ifd_le(
        &[
            (0x010E, 2, 100, 0xFFFF_FFF0),
            (0x0110, 2, 10, 0x1000),
            (0x0112, 3, 1, 1),
        ],
        0xFFFF_FFFF,
    );
    let info = exif_parse(&tiff_le(&body)).unwrap();
    assert_eq!(info.tags.len(), 1);
    assert_eq!(info.skipped, 3);
    // 첫 IFD 오프셋이 범위 밖.
    let info = exif_parse(b"II*\0\xFF\xFF\xFF\xFF").unwrap();
    assert!(info.tags.is_empty());
}

#[test]
fn unknown_value_types_are_skipped_not_fatal() {
    let info = exif_parse(&tiff_le(&ifd_le(
        &[(0x0100, 99, 1, 5), (0x0112, 3, 1, 1)],
        0,
    )))
    .unwrap();
    assert_eq!(info.tags.len(), 1);
}

#[test]
fn parse_time_limit_stops_a_large_ifd() {
    let entries: Vec<(u16, u16, u32, u32)> =
        (0..4000u32).map(|i| (i as u16 + 1, 3, 1, i)).collect();
    let data = tiff_le(&ifd_le(&entries, 0));
    let lim = MetaLimits {
        max_time: Duration::ZERO,
        ..MetaLimits::default()
    };
    let info = exif_parse_with(&data, &lim).unwrap();
    assert!(info.limits_hit);
    assert!(info.tags.len() < 4000);
}

#[test]
fn lowered_limits_are_honored() {
    let lim = MetaLimits {
        max_tags_per_ifd: 2,
        max_value_bytes: 8,
        ..MetaLimits::default()
    };
    let info = exif_parse_with(&build_tiff(&camera_ifd(), true), &lim).unwrap();
    assert!(info.limits_hit);
    assert!(info.tags.len() <= 6);
    let small = MetaLimits {
        max_exif_block: 16,
        ..MetaLimits::default()
    };
    assert_eq!(
        exif_parse_with(&build_tiff(&camera_ifd(), true), &small).unwrap_err(),
        MetaError::TooLarge
    );
}

#[test]
fn large_but_legal_exif_parses_quickly() {
    let entries: Vec<(u16, u16, u32, u32)> =
        (0..4096u32).map(|i| (i as u16 + 1, 3, 1, i)).collect();
    let data = tiff_le(&ifd_le(&entries, 0));
    within(Duration::from_millis(300), || {
        assert_eq!(exif_parse(&data).unwrap().tags.len(), 4096);
    });
}

// ---- 결정적 변이 ---------------------------------------------------------------------------------------------

/// xorshift: 시험이 매번 같은 변이를 만든다.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn seeds() -> Vec<(&'static str, Vec<u8>)> {
    let mut ifd = camera_ifd();
    ifd.gps = Some(Box::new(gps_ifd("S", [33, 51, 35], "W", [151, 12, 40])));
    ifd.thumbnail = Some(jpeg_image(8, 8));
    let jpeg = jpeg_with_xmp(
        &jpeg_with_exif(&jpeg_image(16, 16), &ifd, true),
        &xmp_packet("t", "c", 2, &["k"], "x"),
    );
    let png = png_with_chunks(
        &png_image(16, 16),
        &[
            text_chunk("parameters", &webui_parameters()),
            ztxt_chunk("prompt", &comfy_prompt_json()),
            itxt_chunk("Comment", &novelai_comment_json(), true),
            itxt_chunk(
                "XML:com.adobe.xmp",
                &xmp_packet("t", "c", 2, &[], "x"),
                false,
            ),
            png_chunk(b"eXIf", &build_tiff(&ifd, false)),
        ],
    );
    let mut webp = webp_image(16, 16);
    let exif = build_tiff(&ifd, true);
    webp.extend_from_slice(b"EXIF");
    webp.extend_from_slice(&(exif.len() as u32).to_le_bytes());
    webp.extend_from_slice(&exif);
    let riff = (webp.len() - 8) as u32;
    webp[4..8].copy_from_slice(&riff.to_le_bytes());
    vec![
        ("jpeg", jpeg),
        ("png", png),
        ("webp", webp),
        ("tiff", build_tiff(&ifd, true)),
    ]
}

fn run_all(bytes: &[u8]) {
    let _ = read_meta_bytes(bytes);
    let _ = exif_parse(bytes);
    let _ = xmp_parse(bytes);
    let _ = png_text_parse(bytes);
}

#[test]
fn every_truncation_of_every_seed_is_survived() {
    within(Duration::from_secs(60), || {
        for (name, seed) in seeds() {
            // 앞 4 KiB는 모든 길이, 나머지는 건너뛰며(전부 하면 느리다).
            let step = (seed.len() / 600).max(1);
            let cuts = (0..seed.len().min(4096)).chain((4096..seed.len()).step_by(step));
            for n in cuts {
                run_all(seed.get(..n).unwrap_or(&[]));
            }
            let _ = name;
        }
    });
}

#[test]
fn byte_flips_of_every_seed_are_survived() {
    within(Duration::from_secs(60), || {
        for (_, seed) in seeds() {
            let step = (seed.len() / 800).max(1);
            for at in (0..seed.len()).step_by(step) {
                for flip in [0xFFu8, 0x80, 0x01, 0x00] {
                    let mut m = seed.clone();
                    if let Some(b) = m.get_mut(at) {
                        *b ^= flip;
                    }
                    run_all(&m);
                }
            }
        }
    });
}

#[test]
fn random_mutations_overwrites_and_splices_are_survived() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    within(Duration::from_secs(90), || {
        for (_, seed) in seeds() {
            for _ in 0..300 {
                let mut m = seed.clone();
                for _ in 0..=(rng.next() % 8) {
                    let at = (rng.next() as usize) % m.len().max(1);
                    match rng.next() % 4 {
                        0 => {
                            if let Some(b) = m.get_mut(at) {
                                *b = rng.next() as u8;
                            }
                        }
                        1 => m.truncate(at),
                        2 => {
                            let ins: Vec<u8> =
                                (0..(rng.next() % 16)).map(|_| rng.next() as u8).collect();
                            let tail = m.split_off(at.min(m.len()));
                            m.extend(ins);
                            m.extend(tail);
                        }
                        _ => {
                            // 4바이트를 0xFFFFFFFF/0으로(길이·오프셋 필드 공격).
                            let v = if rng.next().is_multiple_of(2) {
                                0xFF
                            } else {
                                0
                            };
                            for b in m.iter_mut().skip(at).take(4) {
                                *b = v;
                            }
                        }
                    }
                }
                run_all(&m);
            }
        }
    });
}

#[test]
fn pure_garbage_and_degenerate_inputs() {
    let mut rng = Rng(12345);
    for len in [0usize, 1, 2, 3, 7, 8, 12, 33, 100, 1000, 70_000] {
        let junk: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        run_all(&junk);
        let mut tiff = b"II*\0".to_vec();
        tiff.extend(&junk);
        run_all(&tiff);
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpeg.extend(&junk);
        run_all(&jpeg);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(&junk);
        run_all(&png);
    }
}

// ---- JPEG·WebP 컨테이너 --------------------------------------------------------------------------------------

#[test]
fn jpeg_segment_length_lies_are_survived() {
    // APP1 길이가 파일보다 길다 / 2 미만 / 0.
    for len in [0xFFFFu16, 0xFFFE, 0, 1, 2, 3] {
        let mut f = vec![0xFF, 0xD8, 0xFF, 0xE1];
        f.extend_from_slice(&len.to_be_bytes());
        f.extend_from_slice(b"Exif\0\0II*\0");
        let r = read_meta_bytes(&f);
        assert!(r.exif.is_none(), "len {len}");
    }
}

#[test]
fn jpeg_with_thousands_of_empty_segments_stops_at_the_segment_cap() {
    let mut f = vec![0xFF, 0xD8];
    for _ in 0..20_000 {
        f.extend_from_slice(&[0xFF, 0xFE, 0x00, 0x02]);
    }
    f.extend_from_slice(&[0xFF, 0xDA]);
    let r = read_meta_bytes(&f);
    assert!(r.exif.is_none());
    assert!(r.notes.contains(&super::MetaNote::Truncated));
}

#[test]
fn oversized_exif_block_in_jpeg_is_refused_not_read() {
    let mut f = vec![0xFF, 0xD8, 0xFF, 0xE1, 0xFF, 0xFF];
    f.extend_from_slice(b"Exif\0\0");
    f.resize(8 + 65_533, 0);
    let lim = MetaLimits {
        max_exif_block: 1000,
        ..MetaLimits::default()
    };
    let mut src: &[u8] = &f;
    let r = super::read_meta(&mut src, &lim);
    assert!(r.exif.is_none() && r.notes.contains(&super::MetaNote::Truncated));
}

#[test]
fn webp_chunk_sizes_that_lie_are_survived() {
    for size in [u32::MAX, 0x8000_0000, 0x1000_0000, 1, 0] {
        let mut w = b"RIFF\0\0\0\0WEBPEXIF".to_vec();
        w.extend_from_slice(&size.to_le_bytes());
        w.extend_from_slice(b"II*\0\x08\0\0\0");
        let r = read_meta_bytes(&w);
        assert!(r.exif.is_none() || size <= 8, "size {size}");
    }
}

// ---- PNG 텍스트 ----------------------------------------------------------------------------------------------

#[test]
fn ztxt_bomb_is_capped_at_one_mib_total() {
    // 64 MiB의 0 → 압축하면 수십 KiB.
    let bomb = "\0".repeat(64 * 1024 * 1024);
    let png = png_with_chunks(&png_image(8, 8), &[ztxt_chunk("bomb", &bomb)]);
    let t = within_value(Duration::from_secs(5), || png_text_parse(&png));
    let total: usize = t.texts.iter().map(|c| c.text.len()).sum();
    assert!(total <= 1024 * 1024, "{total}");
    assert!(t.truncated);
}

fn within_value<T>(max: Duration, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let v = f();
    assert!(t.elapsed() < max, "{:?}", t.elapsed());
    v
}

#[test]
fn compression_ratio_check_rejects_a_small_bomb_below_the_total_cap() {
    // 512 KiB의 0은 몇백 바이트로 압축된다(비율 > 1000, 크기는 합계 상한 안).
    let png = png_with_chunks(
        &png_image(8, 8),
        &[ztxt_chunk("ratio", &"a".repeat(512 * 1024))],
    );
    let t = png_text_parse(&png);
    assert!(t.texts.is_empty() && t.truncated);
    // 보통의 압축(작은 글)은 통과한다.
    let png = png_with_chunks(&png_image(8, 8), &[ztxt_chunk("ok", &"word ".repeat(1000))]);
    assert_eq!(png_text_parse(&png).texts.len(), 1);
}

#[test]
fn many_text_chunks_stop_at_the_total_budget() {
    let chunks: Vec<Vec<u8>> = (0..40)
        .map(|i| text_chunk(&format!("k{i}"), &"x".repeat(60_000)))
        .collect();
    let t = png_text_parse(&png_with_chunks(&png_image(8, 8), &chunks));
    let total: usize = t.texts.iter().map(|c| c.text.len()).sum();
    assert!(total <= 1024 * 1024, "{total}");
    assert!(t.truncated && t.texts.len() < 40);
}

#[test]
fn crc_mismatches_are_skipped_and_counted_then_the_walk_stops() {
    let mut chunk = text_chunk("bad", "text");
    let n = chunk.len();
    chunk[n - 1] ^= 0xFF;
    let png = png_with_chunks(&png_image(8, 8), &[chunk.clone(), text_chunk("good", "ok")]);
    let t = png_text_parse(&png);
    assert_eq!(t.crc_errors, 1);
    assert_eq!(
        t.texts
            .iter()
            .map(|c| c.keyword.as_str())
            .collect::<Vec<_>>(),
        vec!["good"]
    );
    // 17개 연속 불일치 → 그만 본다.
    let many: Vec<Vec<u8>> = (0..30).map(|_| chunk.clone()).collect();
    let t = png_text_parse(&png_with_chunks(&png_image(8, 8), &many));
    assert!(
        t.crc_errors > 16 && t.crc_errors < 30 && t.truncated,
        "{}",
        t.crc_errors
    );
}

#[test]
fn png_chunk_lengths_that_lie_and_missing_terminators() {
    let mut png = png_image(8, 8)[..33].to_vec();
    png.extend_from_slice(&0xFFFF_FFFFu32.to_be_bytes());
    png.extend_from_slice(b"tEXt");
    png.extend_from_slice(b"k\0v");
    assert!(png_text_parse(&png).texts.is_empty());
    // 키워드 종결 NUL이 없다 / 키워드가 80바이트 / (zTXt·iTXt) 압축 방식 1·잘린 구조.
    for data in [
        b"nokeyword".to_vec(),
        [vec![b'k'; 80], b"\0v".to_vec()].concat(),
    ] {
        for kind in [b"tEXt", b"zTXt", b"iTXt"] {
            let p = png_with_chunks(&png_image(8, 8), &[png_chunk(kind, &data)]);
            assert!(png_text_parse(&p).texts.is_empty(), "{kind:?} {data:?}");
        }
    }
    for kind in [b"zTXt", b"iTXt"] {
        let p = png_with_chunks(&png_image(8, 8), &[png_chunk(kind, b"k\0\x01zz")]);
        assert!(png_text_parse(&p).texts.is_empty(), "{kind:?}");
    }
    let p = png_with_chunks(&png_image(8, 8), &[png_chunk(b"iTXt", b"k\0\x01\0en\0")]);
    assert!(png_text_parse(&p).texts.is_empty());
}

#[test]
fn chunk_count_cap_stops_a_chunk_flood() {
    let mut png = png_image(8, 8)[..33].to_vec();
    let unknown = png_chunk(b"abCd", b"");
    let lim = MetaLimits {
        max_png_chunks: 1000,
        ..MetaLimits::default()
    };
    for _ in 0..5000 {
        png.extend_from_slice(&unknown);
    }
    png.extend_from_slice(&text_chunk("late", "x"));
    let mut src: &[u8] = &png;
    let t = super::png::png_text_walk(&mut src, &lim);
    assert!(t.truncated && t.texts.is_empty());
}

#[test]
fn png_text_with_nul_invalid_utf8_and_utf16_bytes_is_cleaned() {
    let mut d = b"key\0".to_vec();
    d.extend_from_slice(&[0xFF, 0xFE, b'a', 0, 0, 0, b'b', 0, 0xD8, 0x00]);
    let t = png_text_parse(&png_with_chunks(
        &png_image(8, 8),
        &[png_chunk(b"tEXt", &d)],
    ));
    let c = t.texts.first().unwrap();
    assert!(!c.text.chars().any(char::is_control), "{:?}", c.text);
}

// ---- XMP -----------------------------------------------------------------------------------------------------

#[test]
fn xmp_nesting_and_event_floods_are_bounded() {
    let deep = format!("{}x{}", "<a>".repeat(5000), "</a>".repeat(5000));
    let x = within_value(Duration::from_secs(2), || {
        xmp_parse(deep.as_bytes()).unwrap()
    });
    assert!(x.truncated);
    let wide = format!("<r>{}</r>", "<a/>".repeat(300_000));
    // 1 MiB 상한 안(1.2 MB는 넘으므로 거부)과 이벤트 상한.
    assert_eq!(xmp_parse(wide.as_bytes()).unwrap_err(), MetaError::TooLarge);
    let wide = format!("<r>{}</r>", "<a/>".repeat(200_000));
    let x = within_value(Duration::from_secs(3), || {
        xmp_parse(wide.as_bytes()).unwrap()
    });
    assert!(x.raw.len() <= 1024 * 1024);
}

#[test]
fn xmp_time_limit_is_honored() {
    let wide = format!("<r>{}</r>", "<a/>".repeat(50_000));
    let lim = MetaLimits {
        max_time: Duration::ZERO,
        ..MetaLimits::default()
    };
    let x = xmp_parse_with(wide.as_bytes(), &lim).unwrap();
    assert!(x.truncated);
}

#[test]
fn xmp_billion_laughs_attribute_form_is_rejected_too() {
    let doc = "<!DOCTYPE r [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;\">]><r x=\"&b;\"/>";
    assert_eq!(xmp_parse(doc.as_bytes()).unwrap_err(), MetaError::Rejected);
}

// ---- 기타 ----------------------------------------------------------------------------------------------------

#[test]
fn exif_list_memory_stays_small_for_the_worst_legal_input() {
    // 4096 태그 × 최대 길이 값(256자로 잘림) → 표시 목록은 수 MiB 이하.
    let big = "가".repeat(20_000);
    let tags: Vec<(u16, V)> = (0..10u16)
        .map(|i| (0x1000 + i, V::Ascii(big.clone())))
        .collect();
    let spec = IfdSpec {
        tags,
        ..IfdSpec::default()
    };
    let info = exif_parse(&build_tiff(&spec, true)).unwrap();
    assert!(info.tags.iter().all(|t| t.value.chars().count() <= 256));
    assert!(
        info.approx_bytes() < 2 * 1024 * 1024,
        "{}",
        info.approx_bytes()
    );
    assert!(info.tags.iter().all(|t| t.ifd == Ifd::Primary));
}

#[test]
fn a_valid_header_with_only_unreadable_ifds_is_reported_as_unreadable() {
    let bad = jpeg_with_app1(&jpeg_image(8, 8), b"Exif\0\0II*\0\xff\xff\xff\xffgarbage");
    let r = read_meta_bytes(&bad);
    assert!(r.exif.is_none());
    assert!(r.notes.contains(&super::MetaNote::ExifUnreadable));
}

#[test]
fn inflate_never_allocates_beyond_its_cap_for_a_bomb() {
    use std::io::Write;
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(&vec![0u8; 64 * 1024 * 1024]).unwrap();
    let bomb = e.finish().unwrap();
    let (out, over) = super::png::inflate(&bomb, 1000).unwrap();
    assert_eq!(out.len(), 1000);
    assert!(over);
    // 메모리 상한: 64 MiB가 아니라 상한 근처만 잡는다.
    assert!(out.capacity() < 64 * 1024, "{}", out.capacity());
}
