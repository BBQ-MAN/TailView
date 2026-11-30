//! LZH/LHA(M16, D-249): delharc. 헤더 수준 0·1·2, 무압축(lh0)·lh5. 헤더·크기·CRC는 믿지 않고, 지원 밖 방식은 안내로 끝낸다.

use super::super::testgen::{self as mk, L, Z};
use super::super::*;
use super::m16::*;
use crate::cancel::CancelToken;
use crate::error::ErrorKind;
use std::time::{Duration, Instant};

fn open_mem(data: Vec<u8>) -> Arc<Archive> {
    Archive::open(Origin::Memory(Arc::new(data)), 0, &ReadCtx::default()).unwrap()
}

fn read_kind(data: &[u8], i: u32) -> Option<ErrorKind> {
    archive_read(data, i).err().map(|e| e.kind)
}

fn names(l: &Listing) -> Vec<String> {
    l.entries
        .iter()
        .map(|e| String::from_utf8_lossy(&e.raw_name).into_owned())
        .collect()
}

// ---- 정상 ----

#[test]
fn lzh_header_levels_0_1_and_2_round_trip_a_png_with_directories() {
    let png = png();
    for level in 0..=2u8 {
        let z = mk::lzh(&[
            L::new("dir/a.png", &png).level(level),
            L::new("b.png", b"BBBB").level(level),
        ]);
        assert_reads(&z, ArchiveKind::Lzh, "dir/a.png", &png);
        assert_reads(&z, ArchiveKind::Lzh, "b.png", b"BBBB");
        let l = archive_list(&z).unwrap();
        assert_eq!(names(&l), ["dir/a.png", "b.png"], "level {level}");
        // 앞쪽만 읽기.
        let a = open_mem(z);
        let head = a.read_entry(0, Some(8), &ReadCtx::default()).unwrap();
        assert_eq!(head, png[..8], "level {level}");
    }
}

#[test]
fn lzh_dos_style_and_0xff_separators_become_slashes_for_the_safety_check() {
    // 수준 1은 0xFF를 경로 구분자로 쓴다. 안전 검사는 이를 `/`로 보고 `..`를 잡아야 한다.
    let z = mk::lzh(&[
        L::raw(b"ok\xFFa.png", b"A").level(1),
        L::raw(b"..\xFFx.png", b"E").level(1),
        L::raw(b"dos\\b.png", b"B"),
    ]);
    let l = archive_list(&z).unwrap();
    assert_eq!(l.entries.len(), 2);
    assert_eq!(l.entries[0].raw_name, b"ok/a.png");
    assert_eq!(l.entries[1].raw_name, b"dos\\b.png");
    assert_eq!(l.skipped_unsafe, 1);
}

#[test]
fn lzh_name_bytes_stay_raw_so_shift_jis_and_cp949_decode_by_the_users_choice() {
    let sjis = encoding_rs::SHIFT_JIS.encode("写真.png").0.into_owned();
    let kr = encoding_rs::EUC_KR.encode("그림.png").0.into_owned();
    let z = mk::lzh(&[L::raw(&sjis, b"J"), L::raw(&kr, b"K")]);
    let l = archive_list(&z).unwrap();
    assert_eq!(l.entries[0].raw_name, sjis);
    assert_eq!(l.entries[1].raw_name, kr);
    let raws: Vec<&[u8]> = l.entries.iter().map(|e| e.raw_name.as_slice()).collect();
    assert_eq!(
        decode_names(&raws[..1], NameEncoding::ShiftJis),
        ["写真.png"]
    );
    assert_eq!(decode_names(&raws[1..], NameEncoding::Cp949), ["그림.png"]);
}

#[test]
fn an_lh5_stream_decodes_through_the_backend() {
    // 문자·위치 트리가 기호 하나뿐인 블록 하나: 7바이트가 16,776,960바이트의 공백으로 풀린다(16 MiB 이하라 압축률은 안 본다).
    let body = mk::lh5_zero_bit_blocks(1);
    assert_eq!(body.len(), 7);
    let out = vec![b' '; mk::LH5_BLOCK_OUT as usize];
    let z = mk::lzh(&[L::new("blank.png", &out).method(b"-lh5-", body)]);
    assert_reads(&z, ArchiveKind::Lzh, "blank.png", &out);
}

#[test]
fn duplicate_lzh_names_are_all_kept_and_each_reads_its_own_data() {
    let z = mk::lzh(&[L::new("a.png", b"first"), L::new("a.png", b"second")]);
    let l = archive_list(&z).unwrap();
    assert_eq!(l.entries.len(), 2);
    assert_eq!(archive_read(&z, l.entries[0].index).unwrap(), b"first");
    assert_eq!(archive_read(&z, l.entries[1].index).unwrap(), b"second");
}

#[test]
fn lzh_non_images_directories_and_links_are_not_listed_but_indexes_are_kept() {
    let z = mk::lzh(&[
        L::new("notes.txt", b"n"),
        L {
            attr: 0x10,
            ..L::new("dir/", b"")
        }
        .method(b"-lhd-", Vec::new()),
        L {
            perm: Some(0xA1FF), // 심볼릭 링크
            ..L::new("link.png", b"/etc/passwd")
        }
        .level(2),
        L {
            perm: Some(0x81A4), // 보통 파일
            ..L::new("real.png", b"RRR")
        }
        .level(2),
        L {
            attr: 0x10, // 디렉터리 속성
            ..L::new("odd.png", b"")
        },
    ]);
    let l = archive_list(&z).unwrap();
    assert_eq!(names(&l), ["real.png"]);
    assert_eq!(l.entries[0].index, 3);
    assert_eq!(archive_read(&z, 3).unwrap(), b"RRR");
    assert_eq!(read_kind(&z, 0), Some(ErrorKind::NotFound));
}

#[test]
fn lzh_is_found_by_its_magic_inside_any_name_and_nested_one_level() {
    let inner = mk::lzh(&[L::new("a.png", b"AAA")]);
    let outer = mk::zip(&[Z::new("pack.lzh", &inner)]);
    let a = open_mem(outer);
    assert!(a.entries()[0].is_archive);
    let nested = a
        .open_nested(a.entries()[0].index, &ReadCtx::default())
        .unwrap();
    assert_eq!(nested.kind(), ArchiveKind::Lzh);
    assert_eq!(nested.depth(), 1);
    // 안쪽 LZH 안의 LZH는 두 번째 단계라 거부.
    let again = mk::lzh(&[L::new("x.lha", &mk::lzh(&[L::new("y.lzh", &inner)]))]);
    let a = open_mem(again);
    let n = a
        .open_nested(a.entries()[0].index, &ReadCtx::default())
        .unwrap();
    assert_eq!(
        n.open_nested(n.entries()[0].index, &ReadCtx::default())
            .unwrap_err()
            .kind,
        ErrorKind::NestedTooDeep
    );
}

#[test]
fn unsupported_lzh_methods_are_listed_but_read_as_unsupported_archive() {
    for m in [b"-lzs-", b"-lz5-", b"-pm1-", b"-pm2-", b"-lhx-"] {
        let z = mk::lzh(&[L::new("a.png", b"AAAA").method(m, b"AAAA".to_vec())]);
        let l = archive_list(&z).unwrap();
        assert_eq!(l.entries.len(), 1, "{m:?}");
        assert_eq!(
            read_kind(&z, 0),
            Some(ErrorKind::UnsupportedArchive),
            "{m:?}"
        );
    }
    // 모르는 방식(첫 항목이 아니면 목차까지는 읽힌다).
    let z = mk::lzh(&[
        L::new("a.png", b"AAAA"),
        L::new("b.png", b"BBBB").method(b"-xyz-", b"BBBB".to_vec()),
    ]);
    assert_eq!(archive_list(&z).unwrap().entries.len(), 2);
    assert_eq!(read_kind(&z, 1), Some(ErrorKind::UnsupportedArchive));
    assert_eq!(archive_read(&z, 0).unwrap(), b"AAAA");
    // lh1은 켜져 있다: 깨진 본문은 지원 밖이 아니라 손상이다.
    let z = mk::lzh(&[L::new("a.png", b"AAAA").method(b"-lh1-", vec![0xFF; 4])]);
    assert_ne!(read_kind(&z, 0), Some(ErrorKind::UnsupportedArchive));
    assert!(read_kind(&z, 0).is_some());
}

// ---- 폭탄·거짓 크기 ----

#[test]
fn an_lh5_bomb_over_the_ratio_is_refused_while_decoding() {
    // 21 바이트가 50 MiB로 풀린다.
    let blocks = 3;
    let declared = mk::LH5_BLOCK_OUT as u32 * blocks;
    let z = mk::lzh(&[L {
        lie_size: Some(declared),
        ..L::new("bomb.png", b"")
    }
    .method(b"-lh5-", mk::lh5_zero_bit_blocks(blocks as usize))]);
    assert!(z.len() < 100);
    assert_eq!(
        archive_list(&z).unwrap().entries[0].size,
        u64::from(declared)
    );
    let ctx = ReadCtx::default();
    let a = open_mem(z);
    let e = a.read_entry(0, None, &ctx).unwrap_err();
    assert_eq!(e.kind, ErrorKind::ArchiveBomb, "{e}");
    assert!(ctx.used() < 64 * MI as u64, "풀린 양 {}", ctx.used());
}

#[test]
fn lzh_entries_over_256_mib_are_refused_before_any_decoding() {
    let z = mk::lzh(&[L {
        lie_size: Some(300 * MI as u32),
        ..L::new("big.png", b"x")
    }]);
    assert_eq!(read_kind(&z, 0), Some(ErrorKind::ArchiveBomb));
}

#[test]
fn lzh_declared_sizes_that_do_not_match_the_data_are_corrupt() {
    // 선언이 작다: 잘린 내용은 CRC가 틀린다.
    let small = mk::lzh(&[L {
        lie_size: Some(5),
        ..L::new("a.png", &vec![7u8; 5000])
    }]);
    assert_eq!(read_kind(&small, 0), Some(ErrorKind::Corrupt));
    // 선언이 크다(10 MiB): 할당하지 않고 오류로 끝난다.
    let big = mk::lzh(&[L {
        lie_size: Some(10 * MI as u32),
        ..L::new("a.png", b"tiny")
    }]);
    let started = Instant::now();
    assert_eq!(read_kind(&big, 0), Some(ErrorKind::Corrupt));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_wrong_file_crc_is_corrupt_for_whole_reads_only() {
    let z = mk::lzh(&[L {
        lie_crc: Some(0xBEEF),
        ..L::new("a.png", b"AAAA")
    }]);
    assert_eq!(read_kind(&z, 0), Some(ErrorKind::Corrupt));
    // 앞쪽만 읽는 머리 보기는 CRC를 볼 수 없다.
    let a = open_mem(z);
    assert_eq!(
        a.read_entry(0, Some(2), &ReadCtx::default()).unwrap(),
        b"AA"
    );
}

// ---- 헤더 ----

#[test]
fn damaged_lzh_headers_fail_cleanly() {
    let z = mk::lzh(&[L::new("a.png", b"AAAA"), L::new("b.png", b"BBBB")]);
    // 헤더 검사합 불일치(수준 0·1).
    for level in [0u8, 1] {
        let mut bad = mk::lzh(&[L::new("a.png", b"AAAA").level(level)]);
        bad[1] ^= 0x55;
        assert_eq!(
            archive_list(&bad).err().map(|e| e.kind),
            Some(ErrorKind::Corrupt),
            "level {level}"
        );
    }
    // 잘림: 두 번째 헤더 중간, 첫 본문 중간.
    for cut in [z.len() - 8, 30, 10, 3] {
        let e = archive_list(&z[..cut]).unwrap_err();
        assert!(is_clean_error(e.kind), "{cut}: {e}");
    }
    // 알 수 없는 헤더 수준.
    let mut lvl = z.clone();
    lvl[20] = 9;
    assert!(archive_list(&lvl).is_err());
}

#[test]
fn a_level_3_header_declaring_gigabytes_fails_without_allocating_them() {
    // 수준 3: 첫 두 바이트 = 4, 0. 긴 머리 길이·첫 확장 길이를 약 2 GiB로 속이고 파일은 몇십 바이트다.
    let mut h = vec![0x04, 0x00];
    h.extend_from_slice(b"-lh0-");
    h.extend_from_slice(&[0; 4]); // 압축 크기
    h.extend_from_slice(&[0; 4]); // 원래 크기
    h.extend_from_slice(&[0; 4]); // 시각
    h.extend_from_slice(&[0x20, 3]); // 속성·수준
    h.extend_from_slice(&[0, 0]); // CRC
    h.push(b'U');
    h.extend_from_slice(&0x7FFF_FFF0u32.to_le_bytes()); // 긴 머리 길이
    h.extend_from_slice(&0x7FFF_FFC0u32.to_le_bytes()); // 첫 확장 헤더 길이
    h.extend_from_slice(&[1; 16]);
    let started = Instant::now();
    let e = archive_list(&h).unwrap_err();
    assert!(is_clean_error(e.kind), "{e}");
    assert!(started.elapsed() < Duration::from_secs(2));
}

/// 수준 1 머리 하나: 이름 `a.png`, 확장 헤더 조각 `chunks`개(각 `chunk`바이트), 본문 없음.
fn level1_with_extension_chain(chunk: usize, chunks: usize) -> Vec<u8> {
    let mut base = b"-lh0-".to_vec();
    base.extend_from_slice(&((chunk * chunks) as u32).to_le_bytes()); // 건너뛰기 크기 = 확장 헤더 합계(+ 본문 0)
    base.extend_from_slice(&[0; 4]);
    base.extend_from_slice(&[0; 4]);
    base.extend_from_slice(&[0x20, 1]);
    base.push(5);
    base.extend_from_slice(b"a.png");
    base.extend_from_slice(&mk::crc16(b"").to_le_bytes());
    base.push(b'M');
    base.extend_from_slice(&(chunk as u16).to_le_bytes());
    let mut z = vec![
        base.len() as u8,
        base.iter().fold(0u8, |a, b| a.wrapping_add(*b)),
    ];
    z.extend_from_slice(&base);
    for i in 0..chunks {
        let mut c = vec![0x71u8];
        c.resize(chunk - 2, 0);
        let next = if i + 1 < chunks { chunk as u16 } else { 0 };
        c.extend_from_slice(&next.to_le_bytes());
        z.extend_from_slice(&c);
    }
    z.push(0);
    z
}

#[test]
fn a_header_with_an_extension_chain_over_1_mib_is_refused_as_a_bomb() {
    // 확장 헤더 조각 20개(각 65,535바이트 = 약 1.3 MiB): 머리 하나가 1 MiB를 넘게 읽게 만들 수 없다.
    let z = level1_with_extension_chain(65_535, 20);
    assert_eq!(archive_list(&z).unwrap_err().kind, ErrorKind::ArchiveBomb);
    // 조각 4개(약 256 KiB)는 정상 머리다.
    let ok = level1_with_extension_chain(65_535, 4);
    assert_eq!(archive_list(&ok).unwrap().entries.len(), 1);
}

// ---- 항목 수·이름 ----

#[test]
fn lzh_entry_count_over_the_limit_stops_the_listing_at_the_next_header() {
    let many = |n: usize| {
        mk::lzh(
            &(0..n)
                .map(|i| L::new(&format!("{i}.png"), b""))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(archive_list(&many(100_000)).unwrap().entries.len(), 100_000);
    // 100,001번째 머리 뒤를 깨 둔다: 상한 오류가 나야 하고(깨진 머리를 읽다 `Corrupt`가 나면 안 된다), 그 뒤는 읽지 않는다.
    let mut z = many(100_001);
    let n = z.len();
    z.truncate(n - 1);
    z.extend_from_slice(&[0xFF; 64]);
    assert_eq!(
        archive_list(&z).unwrap_err().kind,
        ErrorKind::TooManyEntries
    );
}

#[test]
fn escaping_lzh_names_are_dropped_and_counted() {
    let evil: [&[u8]; 6] = [
        b"../x.png",
        b"/abs.png",
        b"C:\\x.png",
        b"..\\y.png",
        b"ok/../../esc.png",
        b"\\\\server\\share\\z.png",
    ];
    let mut e = vec![L::new("good.png", b"G")];
    e.extend(evil.iter().map(|n| L::raw(n, b"E")));
    // 수준 2 이름(경로 확장 헤더)으로도.
    e.push(L::raw(b"../up.png", b"E").level(2));
    let l = archive_list(&mk::lzh(&e)).unwrap();
    assert_eq!(names(&l), ["good.png"]);
    assert_eq!(l.skipped_unsafe, evil.len() + 1);
}

// ---- 취소·시간 ----

#[test]
fn cancel_and_deadline_stop_lzh_reading_and_listing() {
    let out = vec![b' '; mk::LH5_BLOCK_OUT as usize];
    let z = mk::lzh(&[L::new("a.png", &out).method(b"-lh5-", mk::lh5_zero_bit_blocks(1))]);
    let a = open_mem(z);
    let token = CancelToken::default();
    let ctx = ReadCtx::new(token.clone(), Instant::now() + WORK_TIME);
    token.cancel();
    assert_eq!(
        a.read_entry(0, None, &ctx).unwrap_err().kind,
        ErrorKind::Cancelled
    );
    let late = ReadCtx::new(CancelToken::default(), Instant::now());
    assert_eq!(
        a.read_entry(0, None, &late).unwrap_err().kind,
        ErrorKind::Timeout
    );
    // 열기(목록 작성) 중 마감.
    let many = mk::lzh(
        &(0..2000)
            .map(|i| L::new(&format!("{i}.png"), b"x"))
            .collect::<Vec<_>>(),
    );
    assert_eq!(
        Archive::open(Origin::Memory(Arc::new(many)), 0, &late)
            .unwrap_err()
            .kind,
        ErrorKind::Timeout
    );
}

// ---- 손상 훑기 ----

#[test]
fn lzh_headers_cuts_and_bit_flips_never_panic_or_hang() {
    let png = png();
    let seeds: Vec<(&str, Vec<u8>)> = vec![
        (
            "level 0",
            mk::lzh(&[L::new("d/a.png", &png), L::new("b.png", b"BBBB")]),
        ),
        (
            "level 1",
            mk::lzh(&[
                L::new("d/a.png", &png).level(1),
                L::new("b.png", b"BBBB").level(1),
            ]),
        ),
        (
            "level 2",
            mk::lzh(&[
                L::new("d/a.png", &png).level(2),
                L {
                    perm: Some(0x81A4),
                    ..L::new("b.png", b"BBBB")
                }
                .level(2),
            ]),
        ),
        (
            "lh5",
            mk::lzh(&[L {
                // 선언을 작게 둔다: 뒤집기 한 번마다 16 MiB를 풀지 않도록(폭탄 자체는 위 시험이 본다).
                lie_size: Some(100_000),
                ..L::new("x.png", b"")
            }
            .method(b"-lh5-", mk::lh5_zero_bit_blocks(2))]),
        ),
    ];
    for (what, z) in seeds {
        let caught = contained_panics();
        sweep(what, &z, z.len().min(200), 1, Duration::from_secs(30));
        random_flips(&z, 300, 0x1A5);
        // `contained`가 잡은 패닉도 0이어야 한다(안전망은 허가가 아니다).
        assert_eq!(
            contained_panics(),
            caught,
            "{what}: 의존 크레이트가 패닉했다"
        );
    }
}
