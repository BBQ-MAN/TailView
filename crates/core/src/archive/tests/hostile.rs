//! 적대적 압축(threat-model M4 압축 행): 폭탄·경로 탈출·항목 수·중복·링크·암호·손상·거짓 크기·중첩·취소.
//! 모두 코드로 만든 압축이다.

use super::super::testgen::{self as mk, T, Z};
use super::super::*;
use crate::cancel::CancelToken;
use crate::error::ErrorKind;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MIB: usize = 1024 * 1024;

fn names(l: &Listing) -> Vec<String> {
    l.entries
        .iter()
        .map(|e| String::from_utf8_lossy(&e.raw_name).into_owned())
        .collect()
}

fn open_mem(data: Vec<u8>) -> Arc<Archive> {
    Archive::open(Origin::Memory(Arc::new(data)), 0, &ReadCtx::default()).unwrap()
}

#[test]
fn limits_match_the_threat_model_table() {
    assert_eq!(MAX_ENTRIES, 100_000);
    assert_eq!(MAX_ENTRY_BYTES, 256 * 1024 * 1024);
    assert_eq!(MAX_TOTAL_BYTES, 2 * 1024 * 1024 * 1024);
    assert_eq!(RATIO_FREE_BYTES, 16 * 1024 * 1024);
    assert_eq!(MAX_RATIO, 200);
    assert_eq!(MAX_NEST_DEPTH, 1);
    assert_eq!(SEVENZ_MAX_DICT, 256 * 1024 * 1024);
    assert_eq!(SEVENZ_MAX_BLOCK, 1024 * 1024 * 1024);
    assert_eq!(WORK_TIME, Duration::from_secs(10));
    assert_eq!(PREFETCH_MAX_BYTES, 256 * 1024 * 1024);
}

// ---- 압축 폭탄 ----

#[test]
fn a_zip_bomb_over_the_ratio_is_refused_but_small_dense_entries_are_not() {
    let bomb = mk::zip(&[Z::new("big.png", &vec![0u8; 20 * MIB])]);
    assert!(bomb.len() < 100 * 1024, "압축이 잘 됐다: {}", bomb.len());
    let l = archive_list(&bomb).unwrap();
    assert_eq!(l.entries.len(), 1);
    assert_eq!(
        archive_read(&bomb, 0).unwrap_err().kind,
        ErrorKind::ArchiveBomb
    );
    // 16 MiB 이하는 압축률과 무관(절대 상한만): 1:1000이어도 읽힌다.
    let small = mk::zip(&[Z::new("ok.png", &vec![0u8; 8 * MIB])]);
    assert_eq!(archive_read(&small, 0).unwrap().len(), 8 * MIB);
}

#[test]
fn a_zip_lying_about_its_compressed_size_is_caught_by_the_bytes_really_read() {
    // 헤더(로컬·중앙)가 압축 크기를 30 MiB라 거짓으로 적어 헤더 값 기준 압축률 검사(40 MiB / 200 < 30 MiB)를 통과한다.
    let data = vec![0u8; 40 * MIB];
    let honest = mk::zip(&[Z::new("big.png", &data)]);
    let lie = mk::zip(&[Z {
        lie_packed: Some(30 * MIB as u32),
        ..Z::new("big.png", &data)
    }]);
    assert!(lie.len() < 200 * 1024);
    assert_eq!(
        archive_read(&honest, 0).err().map(|e| e.kind),
        Some(ErrorKind::ArchiveBomb)
    );
    let ctx = ReadCtx::default();
    let a = open_mem(lie);
    assert_eq!(
        a.read_entry(0, None, &ctx).err().map(|e| e.kind),
        Some(ErrorKind::ArchiveBomb)
    );
    // 실제 입력 비율로 멈췄으니 상한(256 MiB)까지 가지 못한다.
    assert!(ctx.used() < 64 * MIB as u64, "풀린 양 {}", ctx.used());
}

#[test]
fn a_7z_lying_about_its_pack_size_is_caught_by_the_bytes_really_read() {
    use std::io::Write;
    let mut w = lzma_rust2::Lzma2Writer::new(Vec::new(), lzma_rust2::Lzma2Options::with_preset(1));
    w.write_all(&vec![0u8; 40 * MIB]).unwrap();
    let mut packed = w.finish().unwrap();
    assert!(packed.len() < 200 * 1024);
    // 헤더에는 압축된 쪽이 30 MiB라고 적힌다(40 MiB / 200 < 30 MiB라 헤더 값 검사는 통과한다).
    packed.resize(30 * MIB, 0);
    let a = open_mem(mk::sevenz_raw(0x21, &[0x10], 40 * MIB as u64, &packed));
    let ctx = ReadCtx::default();
    assert_eq!(
        a.read_entry(0, None, &ctx).err().map(|e| e.kind),
        Some(ErrorKind::ArchiveBomb)
    );
    assert!(ctx.used() < 64 * MIB as u64, "풀린 양 {}", ctx.used());
}

#[test]
fn tar_gz_and_zst_bombs_are_stopped_while_reading_by_the_ratio_guard() {
    let t = mk::tar(&[T::new("big.png", &vec![0u8; 24 * MIB])]);
    for packed in [mk::gzip(&t), mk::zstd(&t)] {
        assert!(packed.len() < 200 * 1024);
        // 목록을 만들 때 이미 풀어 보므로 목록 단계에서 막힌다.
        assert_eq!(
            archive_list(&packed).unwrap_err().kind,
            ErrorKind::ArchiveBomb
        );
    }
}

#[test]
fn huge_tar_extension_headers_are_refused_in_plain_and_compressed_tars() {
    // GNU 긴 이름·PAX 머리글이 1 GiB를 선언한다. 압축하면 작지만 읽어 들이면 메모리를 터뜨린다.
    for kind in *b"Lx" {
        let t = mk::tar(&[
            T {
                lie_size: Some(1 << 30),
                ..T::raw(b"x", &vec![b'a'; 4 * MIB]).kind(kind)
            },
            T::new("a.png", b"A"),
        ]);
        for packed in [t.clone(), mk::gzip(&t), mk::xz(&t), mk::zstd(&t)] {
            assert_eq!(
                archive_list(&packed).err().map(|e| e.kind),
                Some(ErrorKind::ArchiveBomb),
                "{}",
                kind as char
            );
        }
    }
}

#[test]
fn an_entry_declaring_more_than_256_mib_is_refused_before_any_decoding() {
    let z = mk::zip(&[Z {
        lie_size: Some(300 * MIB as u32),
        ..Z::new("huge.png", b"tiny")
    }]);
    let a = open_mem(z);
    let ctx = ReadCtx::default();
    assert_eq!(
        a.read_entry(0, None, &ctx).unwrap_err().kind,
        ErrorKind::ArchiveBomb
    );
    assert_eq!(ctx.used(), 0, "한 바이트도 풀지 않았다");
}

#[test]
fn total_extracted_bytes_per_open_are_capped_and_shared() {
    let z = mk::zip(&[
        Z::new("a.png", &vec![1u8; MIB]),
        Z::new("b.png", &vec![2u8; MIB]),
        Z::new("c.png", &vec![3u8; MIB]),
    ]);
    let a = open_mem(z);
    let ctx = ReadCtx::default().with_total_limit(5 * MIB as u64 / 2);
    assert!(a.read_entry(0, None, &ctx).is_ok());
    assert!(a.read_entry(1, None, &ctx).is_ok());
    assert_eq!(
        a.read_entry(2, None, &ctx).unwrap_err().kind,
        ErrorKind::ArchiveBomb
    );
}

// ---- 항목 수 ----

#[test]
fn zip_entry_count_boundary_is_100000() {
    let many = |n: usize| {
        mk::zip(
            &(0..n)
                .map(|i| Z::new(&format!("{i}.png"), b""))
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
fn tar_entry_count_stops_during_the_listing_even_when_compressed() {
    let many = |n: usize| {
        mk::tar(
            &(0..n)
                .map(|i| T::new(&format!("{i}.png"), b""))
                .collect::<Vec<_>>(),
        )
    };
    let t = many(100_001);
    assert_eq!(
        archive_list(&t).unwrap_err().kind,
        ErrorKind::TooManyEntries
    );
    assert_eq!(
        archive_list(&mk::gzip(&t)).unwrap_err().kind,
        ErrorKind::TooManyEntries
    );
    assert_eq!(archive_list(&many(100_000)).unwrap().entries.len(), 100_000);
}

#[test]
fn sevenz_entry_count_over_the_limit_is_refused() {
    let owned: Vec<String> = (0..100_001).map(|i| format!("{i}.png")).collect();
    let refs: Vec<(&str, &[u8])> = owned.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
    assert_eq!(
        archive_list(&mk::sevenz(&refs, true)).unwrap_err().kind,
        ErrorKind::TooManyEntries
    );
}

// ---- 이름 ----

#[test]
fn the_sum_of_listed_name_bytes_is_capped_at_16_mib() {
    assert_eq!(MAX_NAME_TOTAL, 16 * MIB);
    // 이름 하나가 상한(4,096바이트)인 항목 4,096개 = 정확히 16 MiB: 통과, 한 개 더: 목록 중단.
    let many = |n: usize| {
        mk::zip(
            &(0..n)
                .map(|i| {
                    let mut name = format!("{i:05}").into_bytes();
                    name.resize(MAX_NAME_BYTES - 4, b'a');
                    name.extend_from_slice(b".png");
                    Z::raw(&name, b"")
                })
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(archive_list(&many(4096)).unwrap().entries.len(), 4096);
    assert_eq!(
        archive_list(&many(4097)).err().map(|e| e.kind),
        Some(ErrorKind::ArchiveBomb)
    );
}

#[test]
fn escaping_names_are_dropped_from_every_format_and_counted() {
    let evil: Vec<Vec<u8>> = vec![
        b"../x.png".to_vec(),
        b"/abs.png".to_vec(),
        b"C:\\x.png".to_vec(),
        b"..\\y.png".to_vec(),
        b"a\0b.png".to_vec(),
        [b"d".repeat(5000), b"/z.png".to_vec()].concat(),
        b"ok/../../esc.png".to_vec(),
    ];
    let mut zip = vec![Z::new("good.png", b"G")];
    zip.extend(evil.iter().map(|n| Z::raw(n, b"E")));
    let l = archive_list(&mk::zip(&zip)).unwrap();
    assert_eq!(names(&l), ["good.png"]);
    assert_eq!(l.skipped_unsafe, evil.len());

    let mut tar = vec![T::new("good.png", b"G")];
    tar.extend(
        evil.iter()
            .filter(|n| !n.contains(&0) && n.len() < 100)
            .map(|n| T::raw(n, b"E")),
    );
    let l = archive_list(&mk::tar(&tar)).unwrap();
    assert_eq!(names(&l), ["good.png"]);

    let l = archive_list(&mk::sevenz(
        &[
            ("good.png", b"G"),
            ("../x.png", b"E"),
            ("a/../../y.png", b"E"),
            ("/abs.png", b"E"),
        ],
        false,
    ))
    .unwrap();
    assert_eq!(names(&l), ["good.png"]);
    assert_eq!(l.skipped_unsafe, 3);
}

#[test]
fn duplicate_names_are_all_kept_and_each_reads_its_own_data() {
    let z = mk::zip(&[Z::new("a.png", b"first"), Z::new("a.png", b"second")]);
    let l = archive_list(&z).unwrap();
    assert_eq!(l.entries.len(), 2);
    assert_ne!(l.entries[0].index, l.entries[1].index);
    assert_eq!(archive_read(&z, l.entries[0].index).unwrap(), b"first");
    assert_eq!(archive_read(&z, l.entries[1].index).unwrap(), b"second");
    let t = mk::tar(&[T::new("a.png", b"one"), T::new("a.png", b"two!")]);
    let l = archive_list(&t).unwrap();
    assert_eq!(archive_read(&t, l.entries[1].index).unwrap(), b"two!");
    let s = mk::sevenz(&[("a.png", b"seven"), ("a.png", b"eight")], true);
    let l = archive_list(&s).unwrap();
    assert_eq!(l.entries.len(), 2);
    assert_eq!(archive_read(&s, l.entries[1].index).unwrap(), b"eight");
}

// ---- 링크·장치·특수 ----

#[test]
fn links_devices_and_reparse_points_are_excluded() {
    let z = mk::zip(&[
        Z {
            mode: 0o120_777,
            ..Z::new("link.png", b"/etc/passwd")
        },
        Z {
            mode: 0o020_666,
            ..Z::new("chardev.png", b"")
        },
        Z {
            mode: 0o100_644,
            ..Z::new("file.png", b"F")
        },
        Z::new("folder.png/", b""),
    ]);
    assert_eq!(names(&archive_list(&z).unwrap()), ["file.png"]);
    for attr in [0x400u32, 0x8000 | (0o120_777 << 16)] {
        let l = archive_list(&mk::sevenz_with_attr(attr)).unwrap();
        assert_eq!(names(&l), ["real.png"], "{attr:#x}");
    }
    assert_eq!(
        names(&archive_list(&mk::sevenz_with_attr(0x20)).unwrap()),
        ["special.png", "real.png"]
    );
}

// ---- 암호 ----

#[test]
fn encrypted_zip_entries_are_listed_as_locked_and_refuse_to_open() {
    let z = mk::zip(&[
        Z {
            flags: 1,
            ..Z::new("secret.png", b"cipher")
        },
        Z::new("open.png", b"plain"),
    ]);
    let l = archive_list(&z).unwrap();
    assert!(l.entries[0].encrypted && !l.entries[1].encrypted);
    assert_eq!(
        archive_read(&z, l.entries[0].index).unwrap_err().kind,
        ErrorKind::EncryptedArchive
    );
    assert_eq!(archive_read(&z, l.entries[1].index).unwrap(), b"plain");
}

#[test]
fn encrypted_7z_is_reported_as_locked_whether_the_header_or_only_the_content_is_encrypted() {
    use sevenz_rust2::encoder_options::AesEncoderOptions;
    use sevenz_rust2::{
        ArchiveEntry, ArchiveWriter, EncoderConfiguration, EncoderMethod, Password,
    };
    for encrypt_header in [true, false] {
        let mut w = ArchiveWriter::new(std::io::Cursor::new(Vec::new())).unwrap();
        w.set_content_methods(vec![
            AesEncoderOptions::new(Password::new("pw")).into(),
            EncoderConfiguration::new(EncoderMethod::LZMA2),
        ]);
        w.set_encrypt_header(encrypt_header);
        w.push_archive_entry(
            ArchiveEntry::new_file("a.png"),
            Some(std::io::Cursor::new(b"AAA".to_vec())),
        )
        .unwrap();
        let data = w.finish().unwrap().into_inner();
        let listed = archive_list(&data);
        if encrypt_header {
            // 헤더까지 암호: 열 때부터 "암호 걸림".
            assert_eq!(listed.unwrap_err().kind, ErrorKind::EncryptedArchive);
        } else {
            // 내용만 암호: 목록에는 있고 읽으면 "암호 걸림".
            let l = listed.unwrap();
            assert!(l.entries[0].encrypted);
            assert_eq!(
                archive_read(&data, l.entries[0].index).unwrap_err().kind,
                ErrorKind::EncryptedArchive
            );
        }
    }
}

// ---- 손상·잘림·거짓 크기 ----

#[test]
fn damaged_and_truncated_archives_fail_cleanly() {
    let z = mk::zip(&[Z::new("a.png", b"AAAA"), Z::new("b.png", b"BBBB")]);
    // 중앙 디렉터리 시작·끝 레코드를 지운다.
    assert!(archive_list(&z[..z.len() - 5]).is_err());
    let mut broken = z.clone();
    let n = broken.len();
    broken[n - 6..n - 2].copy_from_slice(&[0xFF; 4]);
    assert!(archive_list(&broken).is_err());
    // 7z·tar.gz 머리만.
    let s = mk::sevenz(&[("a.png", b"AAAA")], false);
    assert!(archive_list(&s[..s.len() / 2]).is_err());
    let g = mk::gzip(&mk::tar(&[T::new("a.png", b"AAAA")]));
    assert!(archive_list(&g[..g.len() / 2]).is_err());
}

#[test]
fn a_header_that_understates_the_size_is_cut_by_the_reader() {
    let z = mk::zip(&[Z {
        lie_size: Some(5),
        ..Z::new("a.png", &vec![7u8; 5000])
    }]);
    let l = archive_list(&z).unwrap();
    assert_eq!(l.entries[0].size, 5);
    assert_eq!(archive_read(&z, 0).unwrap_err().kind, ErrorKind::Corrupt);
}

#[test]
fn a_header_that_overstates_the_size_does_not_allocate_it() {
    let z = mk::zip(&[Z {
        lie_size: Some(10 * MIB as u32),
        stored: true,
        ..Z::new("a.png", b"tiny")
    }]);
    let started = Instant::now();
    assert_eq!(archive_read(&z, 0).unwrap_err().kind, ErrorKind::Corrupt);
    assert!(started.elapsed() < Duration::from_secs(2));
    // tar: 선언이 실제 남은 바이트보다 크다.
    let t = mk::tar(&[T {
        lie_size: Some(100 * MIB as u64),
        ..T::new("a.png", b"tiny")
    }]);
    let outcome = archive_list(&t).and_then(|l| {
        l.entries
            .first()
            .map_or(Ok(Vec::new()), |e| archive_read(&t, e.index))
    });
    assert!(outcome.is_err());
}

// ---- 7z 선언 ----

#[test]
fn a_7z_declaring_a_huge_dictionary_is_refused_from_the_header_alone() {
    let ok = mk::sevenz_with_dict(16 * MIB as u32);
    assert_eq!(archive_list(&ok).unwrap().entries.len(), 1);
    let huge = mk::sevenz_with_dict(512 * MIB as u32);
    assert_eq!(
        archive_list(&huge).unwrap_err().kind,
        ErrorKind::ArchiveBomb
    );
}

#[test]
fn a_7z_block_declaring_over_1_gib_or_a_bomb_ratio_is_refused_before_decoding() {
    const LZMA2: u8 = 0x21;
    let open = |unpack: u64, packed: usize| {
        let ctx = ReadCtx::default();
        let data = mk::sevenz_raw(LZMA2, &[0x10], unpack, &vec![0u8; packed]);
        let r = Archive::open(Origin::Memory(Arc::new(data)), 0, &ctx);
        assert_eq!(ctx.used(), 0, "목록 단계에서 풀지 않았다");
        r.map(|a| a.entries().len())
    };
    // 헤더가 선언한 블록 크기가 1 GiB 이하면 통과(압축률이 맞을 때), 1 GiB + 1이면 거부.
    assert_eq!(open(1024 * MIB as u64, 8 * MIB).unwrap(), 1);
    assert_eq!(
        open(1024 * MIB as u64 + 1, 8 * MIB).unwrap_err().kind,
        ErrorKind::ArchiveBomb
    );
    // 풀린 크기 16 MiB 이하는 압축률을 안 본다. 그보다 크고 1:200을 넘으면 거부.
    assert_eq!(open(16 * MIB as u64, 1).unwrap(), 1);
    assert_eq!(
        open(16 * MIB as u64 + 1, 10).unwrap_err().kind,
        ErrorKind::ArchiveBomb
    );
    assert_eq!(open(32 * MIB as u64, 200 * 1024).unwrap(), 1);
    // 기본 사전(코드 0x10)은 통과, 40(= 4 GiB 쪽)은 사전 상한 초과.
    let dict = |code: u8| {
        let data = mk::sevenz_raw(LZMA2, &[code], 100, &[0u8; 100]);
        Archive::open(Origin::Memory(Arc::new(data)), 0, &ReadCtx::default())
            .map(|a| a.entries().len())
    };
    assert_eq!(dict(0x10).unwrap(), 1);
    assert_eq!(dict(40).unwrap_err().kind, ErrorKind::ArchiveBomb);
}

#[test]
fn a_7z_header_over_the_header_limit_is_refused_before_any_entry_object_is_made() {
    const LZMA2: u8 = 0x21;
    let open = |dummy: usize| {
        let data = mk::sevenz_raw_padded(LZMA2, &[0x10], 100, &[0u8; 100], dummy);
        Archive::open(Origin::Memory(Arc::new(data)), 0, &ReadCtx::default())
            .map(|a| a.entries().len())
    };
    assert_eq!(open(MIB).unwrap(), 1);
    // 헤더가 상한(16 MiB)을 넘으면 라이브러리가 헤더 버퍼도 항목 객체도 만들기 전에 거부한다.
    assert_eq!(
        open(SEVENZ_MAX_HEADER as usize).unwrap_err().kind,
        ErrorKind::ArchiveBomb
    );
    // 최악의 경우(선언 파일 수 = 헤더 바이트 수)의 항목 객체 할당량은 2 GiB 아래다(D-50에 적힌 계산).
    let worst = SEVENZ_MAX_HEADER as usize * std::mem::size_of::<sevenz_rust2::ArchiveEntry>();
    assert!(worst < 2048 * MIB, "worst case {worst}");
}

// ---- 중첩 ----

#[test]
fn nesting_is_allowed_one_level_and_the_second_is_refused() {
    let inner = mk::zip(&[Z::new("i.png", b"INNER")]);
    let outer = mk::zip(&[Z::new("vol1.zip", &inner), Z::new("cover.png", b"C")]);
    let a = open_mem(outer.clone());
    let ctx = ReadCtx::default();
    let nested_index = a.entries().iter().find(|e| e.is_archive).unwrap().index;
    let n = a.open_nested(nested_index, &ctx).unwrap();
    assert_eq!(n.depth(), 1);
    assert_eq!(n.read_entry(0, None, &ctx).unwrap(), b"INNER");
    // 둘째 단계: zip 안의 zip 안의 zip.
    let deep = mk::zip(&[Z::new("deep.zip", &outer)]);
    let a = open_mem(deep);
    let n1 = a.open_nested(0, &ctx).unwrap();
    let nested_index = n1.entries().iter().find(|e| e.is_archive).unwrap().index;
    assert_eq!(
        n1.open_nested(nested_index, &ctx).unwrap_err().kind,
        ErrorKind::NestedTooDeep
    );
    // 이미지는 중첩 압축으로 열 수 없다.
    assert!(a.open_nested(1, &ctx).is_err());
}

#[test]
fn nested_extraction_is_charged_to_the_same_total() {
    let inner = mk::zip(&[Z::new("i.png", &vec![5u8; 2 * MIB])]);
    let outer = mk::zip(&[Z::new("v.zip", &inner)]);
    let a = open_mem(outer);
    // 바깥 항목(안쪽 압축 파일)만으로 한도를 쓴다: 안쪽 이미지를 읽는 순간 합계를 넘는다.
    let ctx = ReadCtx::default().with_total_limit(inner.len() as u64 + MIB as u64);
    let n = a.open_nested(0, &ctx).unwrap();
    assert_eq!(
        n.read_entry(0, None, &ctx).unwrap_err().kind,
        ErrorKind::ArchiveBomb
    );
}

// ---- 취소·시간 ----

#[test]
fn cancel_and_deadline_stop_every_format_before_and_while_decoding() {
    let img = vec![9u8; 4 * MIB];
    let plain = mk::tar(&[T::new("a.png", &img)]);
    let all: Vec<Vec<u8>> = vec![
        mk::zip(&[Z::new("a.png", &img)]),
        mk::sevenz(&[("a.png", img.as_slice())], true),
        plain.clone(),
        mk::gzip(&plain),
        mk::xz(&plain),
        mk::zstd(&plain),
    ];
    for data in all {
        let a = open_mem(data);
        let token = CancelToken::default();
        let ctx = ReadCtx::new(token.clone(), Instant::now() + WORK_TIME);
        token.cancel();
        let e = a.read_entry(a.entries()[0].index, None, &ctx).unwrap_err();
        assert_eq!(e.kind, ErrorKind::Cancelled, "{:?}", a.kind());
        let late = ReadCtx::new(CancelToken::default(), Instant::now());
        let e = a.read_entry(a.entries()[0].index, None, &late).unwrap_err();
        assert_eq!(e.kind, ErrorKind::Timeout, "{:?}", a.kind());
    }
    // 열기(목록 작성) 중에도 마감이 지나면 멈춘다.
    let z = mk::zip(
        &(0..2000)
            .map(|i| Z::new(&format!("{i}.png"), b"x"))
            .collect::<Vec<_>>(),
    );
    let late = ReadCtx::new(CancelToken::default(), Instant::now());
    assert_eq!(
        Archive::open(Origin::Memory(Arc::new(z)), 0, &late)
            .unwrap_err()
            .kind,
        ErrorKind::Timeout
    );
}

/// 읽기 위치가 `[from, to)`인 읽기를 하면 토큰을 취소하고, 가장 멀리 읽은 위치를 `far`에 기록한다(`count_below`
/// 이상 위치의 읽기는 기록하지 않는다: 끝 디렉터리 레코드를 찾느라 끝쪽을 훑는 읽기를 빼려는 것).
struct CancelAt {
    inner: Cursor<Vec<u8>>,
    token: CancelToken,
    from: u64,
    to: u64,
    count_below: u64,
    far: Arc<AtomicU64>,
}

impl Read for CancelAt {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let at = self.inner.position();
        let n = self.inner.read(buf)?;
        if at < self.count_below {
            self.far.fetch_max(at + n as u64, Ordering::Relaxed);
        }
        if (self.from..self.to).contains(&at) {
            self.token.cancel();
        }
        Ok(n)
    }
}

impl Seek for CancelAt {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

/// `data`를 `[from, to)`를 읽는 순간 취소되는 원천으로 만들어 (목록 결과의 오류 종류, 가장 멀리 읽은 위치)를 돌려준다.
fn list_cancelled_at(
    data: Vec<u8>,
    (from, to, count_below): (u64, u64, u64),
    list: impl FnOnce(Box<dyn ReadSeek>, &ReadCtx) -> Result<(), crate::error::ViewerError>,
) -> (Option<ErrorKind>, u64) {
    let token = CancelToken::default();
    let ctx = ReadCtx::new(token.clone(), Instant::now() + WORK_TIME);
    let far = Arc::new(AtomicU64::new(0));
    let src = CancelAt {
        inner: Cursor::new(data),
        token,
        from,
        to,
        count_below,
        far: Arc::clone(&far),
    };
    let r = list(Box::new(src), &ctx);
    (r.err().map(|e| e.kind), far.load(Ordering::Relaxed))
}

fn le32_at(data: &[u8], at: usize) -> u64 {
    u64::from(u32::from_le_bytes(data[at..at + 4].try_into().unwrap()))
}

#[test]
fn cancelling_while_the_zip_listing_runs_stops_it_early() {
    let zip_of = |n: usize| {
        mk::zip(
            &(0..n)
                .map(|i| Z::new(&format!("{i}.png"), b""))
                .collect::<Vec<_>>(),
        )
    };
    let list = |src: Box<dyn ReadSeek>, ctx: &ReadCtx| zipfile::list(src, ctx).map(|_| ());
    // 항목 3개: 중앙 디렉터리를 읽는 순간 취소되면 첫 항목에서 알아챈다(목록 루프의 확인이 없으면 끝까지 만든다).
    let small = zip_of(3);
    let cd = le32_at(&small, small.len() - 22 + 16);
    let end = small.len() as u64;
    let (kind, _) = list_cancelled_at(small, (cd, end, end), list);
    assert_eq!(kind, Some(ErrorKind::Cancelled));
    // 항목 20,000개: 중앙 디렉터리 중간에서 취소하면 256개 단위 확인에서 멈추고 나머지는 읽지 않는다.
    let big = zip_of(20_000);
    let cd = le32_at(&big, big.len() - 22 + 16);
    let cd_len = le32_at(&big, big.len() - 22 + 12);
    let tail = cd + cd_len - 128 * 1024;
    let (kind, far) = list_cancelled_at(big, (cd + 8192, cd + 16384, tail), list);
    assert_eq!(kind, Some(ErrorKind::Cancelled));
    assert!(
        far < cd + 64 * 1024,
        "중간에서 멈췄다: {far} / {}",
        cd + cd_len
    );
}

#[test]
fn cancelling_while_the_plain_tar_listing_runs_stops_it_early() {
    let t = mk::tar(
        &(0..5_000)
            .map(|i| T::new(&format!("{i}.png"), b""))
            .collect::<Vec<_>>(),
    );
    let len = t.len() as u64;
    let (kind, far) = list_cancelled_at(t, (len / 4, len, len), |src, ctx| {
        tarfile::list_plain(src, ctx).map(|_| ())
    });
    assert_eq!(kind, Some(ErrorKind::Cancelled));
    assert!(far < len / 2, "중간에서 멈췄다: {far} / {len}");
}

#[test]
fn cancelling_while_the_7z_header_is_read_stops_before_the_entry_loop_builds_the_list() {
    let data = mk::sevenz(&[("a.png", b"A"), ("b.png", b"B"), ("c.png", b"C")], false);
    let (kind, _) = list_cancelled_at(data, (32, u64::MAX, u64::MAX), |src, ctx| {
        sevenz::list(src, ctx).map(|_| ())
    });
    assert_eq!(kind, Some(ErrorKind::Cancelled));
}

// ---- xz 사전·zstd 창 한도 ----

/// 사전 코드 `dict_code`(LZMA2 속성)를 선언하는 xz 스트림 머리와 첫 블록 머리(본문은 없다).
fn xz_declaring_dict(dict_code: u8) -> Vec<u8> {
    let crc = |b: &[u8]| {
        let mut c = flate2::Crc::new();
        c.update(b);
        c.sum().to_le_bytes()
    };
    let mut out = vec![0xFD, b'7', b'z', b'X', b'Z', 0x00, 0x00, 0x04];
    out.extend_from_slice(&crc(&[0x00, 0x04]));
    // 블록 머리: 크기 바이트(12바이트 = 2), 플래그(필터 1개), 필터 LZMA2(0x21)·속성 1바이트·사전 코드, 패딩, CRC32.
    let block = [0x02, 0x00, 0x21, 0x01, dict_code, 0x00, 0x00, 0x00];
    out.extend_from_slice(&block);
    out.extend_from_slice(&crc(&block));
    out.extend_from_slice(&[0x00]); // LZMA2 끝
    out
}

#[test]
fn an_xz_declaring_a_dictionary_over_256_mib_is_refused_but_a_small_one_is_not() {
    // 코드 24 = 16 MiB(통과: 본문이 없어 잘림 오류일 뿐 폭탄이 아니다), 32 = 256 MiB(상한 정확히), 33 = 384 MiB(거부).
    let kind = |code: u8| archive_list(&xz_declaring_dict(code)).err().map(|e| e.kind);
    assert_ne!(kind(24), Some(ErrorKind::ArchiveBomb));
    assert_eq!(kind(33), Some(ErrorKind::ArchiveBomb));
    assert_eq!(kind(40), Some(ErrorKind::ArchiveBomb));
}

/// zstd 프레임 머리: 창 설명 바이트 `window`가 가리키는 크기를 선언하고 빈 원시 블록 하나로 끝난다.
fn zstd_declaring_window(window: u8) -> Vec<u8> {
    vec![0x28, 0xB5, 0x2F, 0xFD, 0x00, window, 0x01, 0x00, 0x00]
}

#[test]
fn a_zstd_frame_declaring_a_window_over_128_mib_is_refused() {
    // 창 = 2^(10 + 지수) + 2^(10 + 지수) / 8 × 가수. 지수 17 = 128 MiB(상한 정확히, 통과), 가수 1이면 초과.
    let kind = |w: u8| {
        archive_list(&zstd_declaring_window(w))
            .err()
            .map(|e| e.kind)
    };
    assert_eq!(kind(17 << 3), None, "128 MiB는 통과");
    assert_eq!(kind((17 << 3) | 1), Some(ErrorKind::ArchiveBomb));
    assert_eq!(kind(18 << 3), Some(ErrorKind::ArchiveBomb));
}

// ---- 결정적 변이: 패닉 없음 ----

/// 작은 결정적 난수(재현 가능한 변이용).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

fn exercise(data: &[u8]) {
    // 목록과 항목 읽기가 무엇을 만나도 패닉하지 않고 끝나야 한다(결과는 Ok든 Err든 상관없다).
    if let Ok(l) = archive_list(data) {
        for e in l.entries.iter().take(8) {
            let _ = archive_read(data, e.index);
        }
    }
}

#[test]
fn hundreds_of_byte_flips_and_cuts_never_panic_in_any_format() {
    let f: Vec<(String, Vec<u8>)> = (0..4)
        .map(|i| (format!("d/p{i}.png"), vec![i as u8; 300 + i * 50]))
        .collect();
    let refs: Vec<(&str, &[u8])> = f.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    let tar = mk::tar(&f.iter().map(|(n, d)| T::new(n, d)).collect::<Vec<_>>());
    let seeds: Vec<(&str, Vec<u8>)> = vec![
        (
            "zip",
            mk::zip(&f.iter().map(|(n, d)| Z::new(n, d)).collect::<Vec<_>>()),
        ),
        ("7z", mk::sevenz(&refs, false)),
        ("7z solid", mk::sevenz(&refs, true)),
        ("tar", tar.clone()),
        ("tgz", mk::gzip(&tar)),
        ("txz", mk::xz(&tar)),
        ("tzst", mk::zstd(&tar)),
        ("zst", mk::zstd(&crate::testutil::png(8, 8))),
    ];
    for (what, seed) in seeds {
        let mut rng = Lcg(0x5EED);
        // 자르기: 앞에서부터 여러 길이.
        let step = (seed.len() / 40).max(1);
        for len in (0..seed.len()).step_by(step) {
            exercise(&seed[..len]);
        }
        // 비트 뒤집기: 한 곳, 여러 곳.
        for round in 0..120 {
            let mut m = seed.clone();
            for _ in 0..=(round % 4) {
                let at = (rng.next() as usize) % m.len();
                m[at] ^= 1 << (rng.next() % 8);
            }
            exercise(&m);
        }
        // 덧붙이기와 맨 앞 지우기.
        let mut appended = seed.clone();
        appended.extend_from_slice(&[0xAB; 700]);
        exercise(&appended);
        exercise(&seed[seed.len().min(7)..]);
        let _ = what;
    }
}
