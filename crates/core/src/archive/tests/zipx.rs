//! ZIPX(M16, D-251): LZMA·XZ·PPMd·Deflate64 항목. 사전·메모리 선언은 디코더에 넘기기 전에 거른다.

use super::super::testgen::{self as mk, Z};
use super::super::*;
use super::m16::*;
use crate::error::ErrorKind;
use std::time::{Duration, Instant};

fn kind_of(data: &[u8]) -> Option<ErrorKind> {
    archive_read(data, 0).err().map(|e| e.kind)
}

/// 방식별로 `png` 하나를 담은 ZIPX(이름 `a.png`).
fn each_method(png: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "lzma",
            mk::zip(&[Z::new("a.png", png).packed(mk::ZIP_LZMA, mk::lzma_body(png, 1 << 20))]),
        ),
        (
            "xz",
            mk::zip(&[Z::new("a.png", png).packed(mk::ZIP_XZ, mk::xz_body(png))]),
        ),
        ("ppmd", mk::zip_ppmd(&[("a.png", png)], 1)),
        (
            "deflate64",
            mk::zip(&[
                Z::new("a.png", png).packed(mk::ZIP_DEFLATE64, mk::deflate64_stored_body(png))
            ]),
        ),
    ]
}

#[test]
fn every_zipx_method_round_trips_a_png() {
    let png = png();
    for (what, z) in each_method(&png) {
        assert_reads(&z, ArchiveKind::Zip, "a.png", &png);
        // 앞쪽만 읽기.
        let a = Archive::open(Origin::Memory(Arc::new(z)), 0, &ReadCtx::default()).unwrap();
        let head = a.read_entry(0, Some(8), &ReadCtx::default()).unwrap();
        assert_eq!(head, png[..8], "{what}");
    }
}

#[test]
fn the_zipx_extension_is_a_supported_hint() {
    use std::path::Path;
    assert_eq!(
        archive_hint(Path::new("a.ZIPX")),
        Some(ArchiveHint::Supported)
    );
}

#[test]
fn a_zipx_inside_a_zip_is_a_nested_archive() {
    let inner =
        mk::zip(&[Z::new("a.png", b"x").packed(mk::ZIP_LZMA, mk::lzma_body(b"x", 1 << 20))]);
    let outer = mk::zip(&[Z::new("pack.zipx", &inner)]);
    let l = archive_list(&outer).unwrap();
    assert!(l.entries[0].is_archive);
}

// ---- 폭탄 ----

#[test]
fn zipx_bombs_over_the_ratio_are_refused_in_every_method() {
    let zeros = vec![0u8; 20 * MI];
    let bombs: Vec<(&str, Vec<u8>)> = vec![
        (
            "lzma",
            mk::zip(
                &[Z::new("b.png", &zeros).packed(mk::ZIP_LZMA, mk::lzma_body(&zeros, 1 << 20))],
            ),
        ),
        (
            "xz",
            mk::zip(&[Z::new("b.png", &zeros).packed(mk::ZIP_XZ, mk::xz_body(&zeros))]),
        ),
        ("ppmd", mk::zip_ppmd(&[("b.png", &zeros)], 1)),
    ];
    for (what, z) in bombs {
        assert!(z.len() < 512 * 1024, "{what}: {}", z.len());
        assert_eq!(archive_list(&z).unwrap().entries.len(), 1, "{what}");
        let ctx = ReadCtx::default();
        let a = Archive::open(Origin::Memory(Arc::new(z)), 0, &ctx).unwrap();
        let e = a.read_entry(0, None, &ctx).unwrap_err();
        assert_eq!(e.kind, ErrorKind::ArchiveBomb, "{what}");
        assert!(
            ctx.used() < 64 * MI as u64,
            "{what}: 풀린 양 {}",
            ctx.used()
        );
    }
}

#[test]
fn zipx_bombs_are_stopped_while_decoding_when_the_header_lies_about_the_packed_size() {
    // 헤더(로컬·중앙)가 압축 크기를 400 KiB로 적어 헤더 값 기준 압축률 검사(40 MiB / 200 < 400 KiB)를 통과한다.
    // 디코딩 중 실제로 읽은 입력 바이트로 `Guard`가 멈춰야 한다(그 검사를 끄면 40 MiB 전부 풀린다).
    let zeros = vec![0u8; 40 * MI];
    let lie = Some(400 * 1024);
    let bombs: Vec<(&str, Vec<u8>)> = vec![
        (
            "lzma",
            mk::zip(&[Z {
                lie_packed: lie,
                ..Z::new("b.png", &zeros).packed(mk::ZIP_LZMA, mk::lzma_body(&zeros, 1 << 20))
            }]),
        ),
        (
            "xz",
            mk::zip(&[Z {
                lie_packed: lie,
                ..Z::new("b.png", &zeros).packed(mk::ZIP_XZ, mk::xz_body(&zeros))
            }]),
        ),
    ];
    for (what, z) in bombs {
        assert!(z.len() < 300 * 1024, "{what}: {}", z.len());
        let ctx = ReadCtx::default();
        let a = Archive::open(Origin::Memory(Arc::new(z)), 0, &ctx).unwrap();
        let e = a.read_entry(0, None, &ctx).unwrap_err();
        assert_eq!(e.kind, ErrorKind::ArchiveBomb, "{what}: {e}");
        assert!(
            ctx.used() < 32 * MI as u64,
            "{what}: 풀린 양 {}",
            ctx.used()
        );
    }
}

#[test]
fn zipx_entries_lying_about_their_size_fail_without_allocating_it() {
    let data = vec![7u8; 5000];
    let body = mk::lzma_body(&data, 1 << 20);
    // 선언이 작다: 읽는 쪽이 자른다.
    let small = mk::zip(&[Z {
        lie_size: Some(5),
        ..Z::new("a.png", &data).packed(mk::ZIP_LZMA, body.clone())
    }]);
    assert_eq!(kind_of(&small), Some(ErrorKind::Corrupt));
    // 선언이 크다(10 MiB): 할당하지 않고 오류로 끝난다.
    let big = mk::zip(&[Z {
        lie_size: Some(10 * MI as u32),
        ..Z::new("a.png", &data).packed(mk::ZIP_LZMA, body)
    }]);
    let started = Instant::now();
    assert_eq!(kind_of(&big), Some(ErrorKind::Corrupt));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn zipx_crc_mismatch_is_corrupt_in_every_method() {
    let png = png();
    for (what, mut z) in each_method(&png) {
        // 중앙 디렉터리의 CRC-32를 바꾼다(로컬 헤더와 별개로 zip 크레이트는 중앙 값을 쓴다).
        let at = z.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        z[at + 16] ^= 0xFF;
        let e = archive_read(&z, 0).unwrap_err();
        assert_eq!(e.kind, ErrorKind::Corrupt, "{what}: {e}");
    }
}

// ---- 사전·메모리 선언 ----

#[test]
fn an_lzma_dictionary_declaration_over_256_mib_is_refused_before_decoding() {
    let png = png();
    let z = |dict: u32| {
        mk::zip(&[Z::new("a.png", &png).packed(mk::ZIP_LZMA, mk::lzma_body(&png, dict))])
    };
    // 16 MiB는 통과(읽힌다), 256 MiB + 1과 4 GiB - 1은 거부.
    assert_eq!(archive_read(&z(16 << 20), 0).unwrap(), png);
    assert_eq!(kind_of(&z((256 << 20) + 1)), Some(ErrorKind::ArchiveBomb));
    assert_eq!(kind_of(&z(u32::MAX)), Some(ErrorKind::ArchiveBomb));
}

#[test]
fn a_ppmd_memory_declaration_over_128_mib_is_refused_before_decoding() {
    let png = png();
    let base = mk::zip_ppmd(&[("a.png", &png)], 1);
    let with_mem = |mb: u16| {
        let mut z = base.clone();
        let at = mk::first_body_at(&z);
        let p = u16::from_le_bytes([z[at], z[at + 1]]);
        let p = (p & !0x0FF0) | ((mb - 1) << 4);
        z[at..at + 2].copy_from_slice(&p.to_le_bytes());
        z
    };
    assert_eq!(kind_of(&with_mem(129)), Some(ErrorKind::ArchiveBomb));
    assert_eq!(kind_of(&with_mem(256)), Some(ErrorKind::ArchiveBomb));
    // 상한 이하는 폭탄이 아니다(메모리가 달라 해독은 틀릴 수 있다).
    assert_ne!(kind_of(&with_mem(16)), Some(ErrorKind::ArchiveBomb));
}

#[test]
fn an_xz_method_entry_declaring_a_dictionary_over_256_mib_is_refused() {
    let z = |code: u8| {
        mk::zip(&[Z::new("a.png", b"x").packed(mk::ZIP_XZ, mk::xz_declaring_dict(code))])
    };
    assert_ne!(kind_of(&z(24)), Some(ErrorKind::ArchiveBomb));
    assert_eq!(kind_of(&z(33)), Some(ErrorKind::ArchiveBomb));
    assert_eq!(kind_of(&z(40)), Some(ErrorKind::ArchiveBomb));
}

// ---- 목록 안전 ----

#[test]
fn zipx_entry_count_over_the_limit_is_refused_while_listing() {
    let body = mk::lzma_body(b"", 1 << 20);
    let many = |n: usize| {
        mk::zip(
            &(0..n)
                .map(|i| Z::new(&format!("{i}.png"), b"").packed(mk::ZIP_LZMA, body.clone()))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(archive_list(&many(100_000)).unwrap().entries.len(), 100_000);
    assert_eq!(
        archive_list(&many(100_001)).unwrap_err().kind,
        ErrorKind::TooManyEntries
    );
}

#[test]
fn zipx_escaping_names_and_special_entries_are_not_listed() {
    let body = |d: &[u8]| mk::lzma_body(d, 1 << 20);
    let evil: [&[u8]; 6] = [
        b"../x.png",
        b"/abs.png",
        b"C:\\x.png",
        b"..\\y.png",
        b"a\0b.png",
        b"ok/../../esc.png",
    ];
    let mut z = vec![Z::new("good.png", b"G").packed(mk::ZIP_LZMA, body(b"G"))];
    z.extend(
        evil.iter()
            .map(|n| Z::raw(n, b"E").packed(mk::ZIP_LZMA, body(b"E"))),
    );
    z.push(Z {
        mode: 0o120_777,
        ..Z::new("link.png", b"E").packed(mk::ZIP_LZMA, body(b"E"))
    });
    let l = archive_list(&mk::zip(&z)).unwrap();
    assert_eq!(l.entries.len(), 1);
    assert_eq!(l.skipped_unsafe, evil.len());
}

#[test]
fn cancel_and_deadline_stop_a_zipx_read() {
    let zeros = vec![1u8; 4 * MI];
    for (what, z) in [
        (
            "lzma",
            mk::zip(
                &[Z::new("a.png", &zeros).packed(mk::ZIP_LZMA, mk::lzma_body(&zeros, 1 << 20))],
            ),
        ),
        (
            "xz",
            mk::zip(&[Z::new("a.png", &zeros).packed(mk::ZIP_XZ, mk::xz_body(&zeros))]),
        ),
    ] {
        let a = Archive::open(Origin::Memory(Arc::new(z)), 0, &ReadCtx::default()).unwrap();
        let token = crate::cancel::CancelToken::default();
        let ctx = ReadCtx::new(token.clone(), Instant::now() + WORK_TIME);
        token.cancel();
        assert_eq!(
            a.read_entry(0, None, &ctx).unwrap_err().kind,
            ErrorKind::Cancelled,
            "{what}"
        );
        let late = ReadCtx::new(crate::cancel::CancelToken::default(), Instant::now());
        assert_eq!(
            a.read_entry(0, None, &late).unwrap_err().kind,
            ErrorKind::Timeout,
            "{what}"
        );
    }
}

// ---- 손상 ----

#[test]
fn zipx_headers_cuts_and_bit_flips_never_panic_or_hang() {
    // 시드: 작은 PNG와 본문이 더 긴(1.5 KB, 반복 무늬) 입력: 압축 본문 안쪽 비트가 디코더를 더 오래 지나게 한다.
    let png = png();
    let long: Vec<u8> = (0..1500u32).map(|i| (i * i % 251) as u8).collect();
    let seeds = each_method(&png).into_iter().chain(each_method(&long));
    for (what, z) in seeds {
        // 파일 전체(지역 헤더·압축 머리·압축 본문·중앙 디렉터리)의 모든 비트 + 모든 길이 자르기 + 무작위 뒤집기.
        let caught = contained_panics();
        sweep(what, &z, z.len(), 1, Duration::from_secs(60));
        random_flips(&z, 300, 0x21F);
        assert_eq!(
            contained_panics(),
            caught,
            "{what}: 의존 크레이트가 패닉했다"
        );
    }
}

#[test]
fn zipx_methods_we_do_not_ship_read_as_unsupported_archive() {
    // 96 = WinZip JPEG, 97 = WavPack, 12 = bzip2(D-20 대기), 93 = zstd, 1 = Shrink(legacy-zip은 범위 밖).
    for method in [96u16, 97, 12, 93, 1] {
        let z = mk::zip(&[Z::new("a.png", b"AAAA").packed(method, b"AAAA".to_vec())]);
        assert_eq!(archive_list(&z).unwrap().entries.len(), 1, "{method}");
        assert_eq!(
            kind_of(&z),
            Some(ErrorKind::UnsupportedArchive),
            "method {method}"
        );
    }
}
