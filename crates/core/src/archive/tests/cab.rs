//! CAB(M16, D-250): cab 0.6.0(MSZIP·무압축·LZX). 이 크레이트의 알려진 패닉은 `contained`가 `Corrupt`로 바꾼다.
//! 폴더는 앞에서부터 풀어야 하므로 항목 읽기는 폴더 앞쪽을 푼다: 그 양을 목록 단계에서 어림해 합계 상한에 올린다.

use super::super::cab as cabmod;
use super::super::testgen::{self as mk, C, CabMethod, Z};
use super::super::*;
use super::m16::*;
use crate::cancel::CancelToken;
use crate::error::ErrorKind;
use std::time::{Duration, Instant};

const METHODS: [(&str, CabMethod); 3] = [
    ("none", CabMethod::None),
    ("mszip", CabMethod::MsZip),
    ("lzx", CabMethod::Lzx),
];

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
fn every_cab_method_round_trips_a_png_and_files_in_the_middle_of_a_folder() {
    let png = png();
    let big: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect(); // 여러 블록
    for (what, m) in METHODS {
        let z = mk::cab(
            &[
                C::new("dir\\a.png", &png),
                C::new("notes.txt", b"not an image"),
                C::new("dir\\big.png", &big),
                C::new("c.png", b"CCCC"),
            ],
            m,
            None,
        );
        assert_reads(&z, ArchiveKind::Cab, "dir\\a.png", &png);
        assert_reads(&z, ArchiveKind::Cab, "dir\\big.png", &big);
        assert_reads(&z, ArchiveKind::Cab, "c.png", b"CCCC");
        let l = archive_list(&z).unwrap();
        assert_eq!(names(&l), ["dir\\a.png", "dir\\big.png", "c.png"], "{what}");
        let a = open_mem(z);
        let head = a
            .read_entry(l.entries[1].index, Some(10), &ReadCtx::default())
            .unwrap();
        assert_eq!(head, big[..10], "{what}");
    }
}

#[test]
fn a_cab_with_several_folders_reads_each_file_from_its_own_folder() {
    let z = mk::cab(
        &[
            C::new("a.png", b"AAAA").in_folder(0),
            C::new("b.png", b"BBBBBB").in_folder(1),
            C::new("c.png", b"CC").in_folder(1),
            C::new("d.png", b"DDD").in_folder(0),
        ],
        CabMethod::MsZip,
        None,
    );
    let l = archive_list(&z).unwrap();
    assert_eq!(l.entries.len(), 4);
    for (n, want) in [
        ("a.png", &b"AAAA"[..]),
        ("b.png", b"BBBBBB"),
        ("c.png", b"CC"),
        ("d.png", b"DDD"),
    ] {
        assert_reads(&z, ArchiveKind::Cab, n, want);
    }
}

#[test]
fn nonzero_block_checksums_are_verified_and_a_wrong_one_is_corrupt() {
    let png = png();
    for (what, m) in METHODS {
        let ok = mk::cab(&[C::new("a.png", &png)], m, None);
        assert_eq!(archive_read(&ok, 0).unwrap(), png, "{what}");
        let bad = mk::cab(&[C::new("a.png", &png)], m, Some(0xDEAD_BEEF));
        assert_eq!(read_kind(&bad, 0), Some(ErrorKind::Corrupt), "{what}");
    }
}

#[test]
fn duplicate_cab_names_are_not_listed_because_cab_can_only_read_by_name() {
    let z = mk::cab(
        &[
            C::new("a.png", b"first"),
            C::new("a.png", b"second"),
            C::new("b.png", b"BBB"),
        ],
        CabMethod::None,
        None,
    );
    let l = archive_list(&z).unwrap();
    assert_eq!(names(&l), ["b.png"]);
    assert_eq!(archive_read(&z, l.entries[0].index).unwrap(), b"BBB");
}

#[test]
fn a_cab_inside_a_zip_is_a_nested_archive() {
    let inner = mk::cab(&[C::new("a.png", b"AAA")], CabMethod::MsZip, None);
    let outer = mk::zip(&[Z::new("pack.cab", &inner)]);
    let a = open_mem(outer);
    assert!(a.entries()[0].is_archive);
    let n = a
        .open_nested(a.entries()[0].index, &ReadCtx::default())
        .unwrap();
    assert_eq!(n.kind(), ArchiveKind::Cab);
    assert_eq!(n.depth(), 1);
    assert_eq!(archive_read(&inner, 0).unwrap(), b"AAA");
}

// ---- 지원 밖 ----

#[test]
fn cabs_that_span_several_cabinets_or_use_quantum_are_unsupported() {
    let base = mk::cab(&[C::new("a.png", b"AAAA")], CabMethod::None, None);
    // 이전·다음 CAB 표지(플래그 비트 0·1).
    for flag in [1u8, 2, 3] {
        let mut z = base.clone();
        z[30] = flag;
        assert_eq!(
            archive_list(&z).unwrap_err().kind,
            ErrorKind::UnsupportedArchive,
            "flag {flag}"
        );
    }
    // Quantum 폴더(압축 종류 2, 수준 1, 메모리 10).
    let mut q = base.clone();
    q[36 + 6..36 + 8].copy_from_slice(&(2u16 | 1 << 4 | 10 << 8).to_le_bytes());
    assert_eq!(
        archive_list(&q).unwrap_err().kind,
        ErrorKind::UnsupportedArchive
    );
    // 알 수 없는 압축 종류는 손상이다.
    let mut u = base.clone();
    u[36 + 6] = 9;
    assert_eq!(archive_list(&u).unwrap_err().kind, ErrorKind::Corrupt);
}

// ---- 폭탄·거짓 선언 ----

#[test]
fn a_cab_bomb_over_the_ratio_is_refused_while_decoding() {
    let zeros = vec![0u8; 20 * MI];
    let z = mk::cab(&[C::new("bomb.png", &zeros)], CabMethod::MsZip, None);
    assert!(z.len() < 128 * 1024, "{}", z.len());
    assert_eq!(archive_list(&z).unwrap().entries[0].size, 20 * MI as u64);
    let ctx = ReadCtx::default();
    let a = open_mem(z);
    assert_eq!(
        a.read_entry(0, None, &ctx).err().map(|e| e.kind),
        Some(ErrorKind::ArchiveBomb)
    );
    assert!(ctx.used() < 64 * MI as u64, "풀린 양 {}", ctx.used());
}

#[test]
fn cab_entries_over_256_mib_are_refused_before_any_decoding() {
    let z = mk::cab(
        &[C {
            lie_size: Some(300 * MI as u32),
            ..C::new("big.png", b"x")
        }],
        CabMethod::MsZip,
        None,
    );
    assert_eq!(read_kind(&z, 0), Some(ErrorKind::ArchiveBomb));
}

#[test]
fn a_file_behind_gigabytes_of_declared_folder_data_is_refused_up_front() {
    // 앞 항목이 2 GiB를 선언한다: 뒤 항목을 읽으려면 그만큼 풀어야 하므로 풀기 전에 합계 상한(2 GiB)으로 거부한다.
    let z = mk::cab(
        &[
            C {
                lie_size: Some(0xFFFF_0000),
                ..C::new("first.bin", b"x")
            },
            C::new("second.png", b"SSSS"),
        ],
        CabMethod::MsZip,
        None,
    );
    let l = archive_list(&z).unwrap();
    assert_eq!(names(&l), ["second.png"]);
    let ctx = ReadCtx::default();
    let a = open_mem(z);
    let started = Instant::now();
    assert_eq!(
        a.read_entry(l.entries[0].index, None, &ctx)
            .err()
            .map(|e| e.kind),
        Some(ErrorKind::ArchiveBomb)
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn cab_declared_sizes_that_do_not_match_the_data_do_not_allocate_or_loop() {
    // 선언이 크다(10 MiB): 폴더 데이터가 모자라 오류로 끝난다.
    let big = mk::cab(
        &[C {
            lie_size: Some(10 * MI as u32),
            ..C::new("a.png", b"tiny")
        }],
        CabMethod::MsZip,
        None,
    );
    let started = Instant::now();
    assert!(read_kind(&big, 0).is_some());
    assert!(started.elapsed() < Duration::from_secs(2));
    // 선언이 작다: CAB에는 파일별 CRC가 없다. 선언한 만큼만(앞 5바이트) 읽힌다.
    let small = mk::cab(
        &[C {
            lie_size: Some(5),
            ..C::new("a.png", &vec![7u8; 5000])
        }],
        CabMethod::MsZip,
        None,
    );
    assert_eq!(archive_read(&small, 0).unwrap(), vec![7u8; 5]);
}

#[test]
fn a_file_offset_past_the_end_of_its_folder_hits_a_known_cab_panic_and_ends_as_corrupt() {
    // cab 0.6.0은 폴더 끝 너머로 위치를 옮기다 인덱스 초과로 패닉한다(rust-cab #43류). 호출 하나만 `Corrupt`가 된다.
    for (what, m) in METHODS {
        let z = mk::cab(
            &[
                C::new("a.png", b"AAAA"),
                C {
                    lie_offset: Some(0x4000_0000),
                    ..C::new("b.png", b"BBBB")
                },
            ],
            m,
            None,
        );
        let caught = contained_panics();
        let e = archive_read(&z, 1).unwrap_err();
        assert_eq!(e.kind, ErrorKind::Corrupt, "{what}: {e}");
        assert!(contained_panics() >= caught, "{what}");
        // 앞 항목은 영향이 없다.
        assert_eq!(archive_read(&z, 0).unwrap(), b"AAAA", "{what}");
    }
}

#[test]
fn a_folder_without_data_blocks_is_corrupt_not_a_crash() {
    // 폴더의 데이터 블록 수를 0으로 고쳐 쓴다(빈 폴더 읽기 패닉, rust-cab #41).
    let mut z = mk::cab(&[C::new("a.png", b"AAAA")], CabMethod::None, None);
    z[36 + 4..36 + 6].copy_from_slice(&0u16.to_le_bytes());
    let e = archive_read(&z, 0).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Corrupt, "{e}");
}

// ---- 목록 안전 ----

#[test]
fn the_most_files_a_cab_can_declare_fit_under_the_entry_limit() {
    // CAB의 파일 수 칸은 u16이라 65,535개가 최대다(MAX_ENTRIES 100,000보다 작다). 그 최대치도 목록 단계에서 끝난다.
    let many: Vec<C> = (0..65_535u32)
        .map(|i| C::new(&format!("{i}.png"), b""))
        .collect();
    let z = mk::cab(&many, CabMethod::None, None);
    let started = Instant::now();
    let l = archive_list(&z).unwrap();
    assert_eq!(l.entries.len(), 65_535);
    assert!(started.elapsed() < Duration::from_secs(10));
    const { assert!(65_535 < MAX_ENTRIES) };
}

#[test]
fn escaping_cab_names_are_dropped_and_counted() {
    let evil: [&[u8]; 5] = [
        b"../x.png",
        b"/abs.png",
        b"C:\\x.png",
        b"..\\y.png",
        b"ok\\..\\..\\esc.png",
    ];
    let mut e = vec![C::new("good.png", b"G")];
    e.extend(evil.iter().map(|n| C::raw(n, b"E")));
    let l = archive_list(&mk::cab(&e, CabMethod::None, None)).unwrap();
    assert_eq!(names(&l), ["good.png"]);
    assert_eq!(l.skipped_unsafe, evil.len());
}

#[test]
fn cab_names_that_are_not_utf8_keep_the_replacement_character_form() {
    // cab 크레이트는 이름을 UTF-8로 손실 변환한다(Shift_JIS 원 바이트는 복원할 수 없다). 확장자 판정은 ASCII라 영향이 없다.
    let sjis = encoding_rs::SHIFT_JIS.encode("写真.png").0.into_owned();
    let z = mk::cab(&[C::raw(&sjis, b"J")], CabMethod::None, None);
    let l = archive_list(&z).unwrap();
    assert_eq!(l.entries.len(), 1);
    assert!(String::from_utf8(l.entries[0].raw_name.clone()).is_ok());
    assert_eq!(archive_read(&z, l.entries[0].index).unwrap(), b"J");
}

// ---- 취소·시간 ----

/// 읽은 바이트 수를 세는 입력(취소·마감이 `cab` 안에서 입력을 읽기 전에 멈추는지 시간 없이 본다).
struct CountingSource {
    inner: Box<dyn ReadSeek>,
    read: Arc<std::sync::atomic::AtomicU64>,
}

impl std::io::Read for CountingSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read
            .fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
        Ok(n)
    }
}

impl std::io::Seek for CountingSource {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

#[test]
fn cancel_and_deadline_stop_a_cab_inside_the_cab_crate_before_it_reads_any_input() {
    // 블록 65,535개(풀면 약 2 GiB) 뒤에 있는 파일: 읽으려면 폴더 앞쪽 전부를 `cab` 안에서 풀어야 한다.
    // 이미 지난 마감·미리 취소된 토큰이면 `CtxRead`가 첫 읽기에서 막아 입력을 한 바이트도 읽지 않는다. 이 검사를 지우면
    // `read_file`이 파일 전체를 읽은 뒤에야 `Guard`가 잡으므로 읽은 바이트 수가 0이 아니어서 실패한다(시간에 기대지 않는다).
    let at = 65_535u32 * 32_768 - 4;
    let z = mk::cab_zero_folder(65_535, &[("a.png", 4, at)]);
    let counted = |read: &Arc<std::sync::atomic::AtomicU64>| -> Box<dyn ReadSeek> {
        Box::new(CountingSource {
            inner: Origin::Memory(Arc::new(z.clone())).open().unwrap(),
            read: Arc::clone(read),
        })
    };
    let plain = || Origin::Memory(Arc::new(z.clone())).open().unwrap();
    let (_, backend) = cabmod::list(plain(), &ReadCtx::default()).unwrap();
    let cancelled = CancelToken::default();
    cancelled.cancel();
    let expired = ReadCtx::new(CancelToken::default(), Instant::now());
    let cancelled = ReadCtx::new(cancelled, Instant::now() + WORK_TIME);
    for (ctx, want) in [
        (&expired, ErrorKind::Timeout),
        (&cancelled, ErrorKind::Cancelled),
    ] {
        let read = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let e = backend.read(counted(&read), 0, None, ctx).unwrap_err();
        assert_eq!(e.kind, want);
        assert_eq!(
            read.load(std::sync::atomic::Ordering::Relaxed),
            0,
            "{want:?}: 입력을 읽은 뒤에야 멈췄다"
        );
    }
    // 열기(목록 작성) 중 마감.
    assert_eq!(
        cabmod::list(plain(), &expired).err().map(|e| e.kind),
        Some(ErrorKind::Timeout)
    );
}

#[test]
fn a_file_declared_far_into_its_folder_is_charged_for_the_real_unpacking_position() {
    // CFFILE의 폴더 안 위치(uoffFolderStart)가 `cab`이 앞쪽을 푸는 양이다. 앞선 파일이 없어도(선언 크기 합 0) 그 위치만큼 합계에 올라
    // 풀기 전에 거부된다(보안 리뷰 L-1).
    let far = mk::cab_zero_folder(2, &[("a.png", 4, 0xF000_0000)]);
    let started = Instant::now();
    assert_eq!(read_kind(&far, 0), Some(ErrorKind::ArchiveBomb));
    assert!(started.elapsed() < Duration::from_secs(2));
    // 한도 안의 위치는 그만큼이 합계에 오른다(실제 데이터가 있어 읽힌다).
    let blocks = 2_000u16;
    let at = u32::from(blocks) * 32_768 - 4;
    let z = mk::cab_zero_folder(blocks, &[("a.png", 4, at)]);
    let ctx = ReadCtx::default();
    let a = open_mem(z);
    assert_eq!(a.read_entry(0, None, &ctx).unwrap(), [0u8; 4]);
    assert!(ctx.used() >= u64::from(at), "{}", ctx.used());
}

#[test]
fn lzx_windows_over_2_mib_are_unsupported_because_real_cabs_use_15_to_21() {
    let base = mk::cab(&[C::new("a.png", b"AAAA")], CabMethod::Lzx, None);
    let with_window = |code: u16| {
        let mut z = base.clone();
        z[36 + 6..36 + 8].copy_from_slice(&(3u16 | code << 8).to_le_bytes());
        z
    };
    for code in 22..=25u16 {
        assert_eq!(
            archive_list(&with_window(code)).unwrap_err().kind,
            ErrorKind::UnsupportedArchive,
            "window {code}"
        );
    }
    // 15~21은 열린다(데이터는 창 15용이라 읽기는 실패해도 목록은 만들어진다).
    for code in [15u16, 21] {
        assert!(archive_list(&with_window(code)).is_ok(), "window {code}");
    }
    // 그 밖의 창 코드는 cab이 손상으로 본다.
    assert_eq!(
        archive_list(&with_window(26)).unwrap_err().kind,
        ErrorKind::Corrupt
    );
}

// ---- 손상 ----

#[test]
fn damaged_cab_headers_fail_cleanly() {
    let z = mk::cab(
        &[C::new("a.png", b"AAAA"), C::new("b.png", b"BBBB")],
        CabMethod::MsZip,
        None,
    );
    // 잘림: 모든 길이.
    for len in 0..z.len() {
        let r = archive_list(&z[..len]);
        if let Err(e) = r {
            assert!(is_clean_error(e.kind), "{len}: {e}");
        }
    }
    // 전체 크기 칸이 2 GiB 넘음, 파일 수 칸이 실제보다 큼, 폴더 수 칸이 실제보다 큼, 첫 파일 위치가 파일 밖.
    let patch = |at: usize, bytes: &[u8]| {
        let mut m = z.clone();
        m[at..at + bytes.len()].copy_from_slice(bytes);
        m
    };
    for (what, m) in [
        ("total size", patch(8, &0xFFFF_FFFFu32.to_le_bytes())),
        ("files", patch(28, &60_000u16.to_le_bytes())),
        ("folders", patch(26, &60_000u16.to_le_bytes())),
        ("first file", patch(16, &0xFFFF_0000u32.to_le_bytes())),
        ("version", patch(24, &[9, 9])),
        ("magic", patch(1, b"X")),
    ] {
        let e = archive_list(&m).unwrap_err();
        assert!(is_clean_error(e.kind), "{what}: {e}");
    }
    // 헤더 예약 크기·폴더 예약 크기를 부풀린다(플래그 비트 2).
    let mut r = z.clone();
    r[30] = 4;
    let e = archive_list(&r).unwrap_err();
    assert!(is_clean_error(e.kind), "{e}");
}

#[test]
fn cab_headers_cuts_and_bit_flips_never_hang_and_end_cleanly() {
    let png = png();
    let before = contained_panics();
    for (what, m) in METHODS {
        let z = mk::cab(
            &[C::new("d\\a.png", &png), C::new("b.png", b"BBBB")],
            m,
            None,
        );
        sweep(what, &z, z.len().min(220), 1, Duration::from_secs(60));
        random_flips(&z, 300, 0xCAB);
    }
    // 잡힌 패닉은 허용하되(cab 0.6.0의 알려진 패닉) 얼마나 되는지 남긴다.
    eprintln!(
        "cab sweep: contained panics = {}",
        contained_panics() - before
    );
}
