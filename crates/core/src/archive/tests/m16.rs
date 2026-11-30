//! M16(LZH·CAB·ZIPX) 시험의 공통 도구: 결정적 비트 뒤집기 훑기와 허용되는 오류 종류.

use super::super::*;
use crate::error::ErrorKind;
use std::time::{Duration, Instant};

pub(super) const MI: usize = 1024 * 1024;

/// 압축 읽기가 낼 수 있는 오류 종류(패닉은 `Corrupt`로 바뀌어 나온다).
pub(super) fn is_clean_error(k: ErrorKind) -> bool {
    matches!(
        k,
        ErrorKind::Corrupt
            | ErrorKind::UnsupportedArchive
            | ErrorKind::ArchiveBomb
            | ErrorKind::EncryptedArchive
            | ErrorKind::TooManyEntries
            | ErrorKind::NotFound
    )
}

/// 목록과 항목 읽기가 깨끗하게 끝나는지: 성공이거나 허용된 오류. 패닉·정지는 시험 자체가 죽거나 시간 초과로 잡힌다.
pub(super) fn exercise(data: &[u8]) {
    match archive_list(data) {
        Ok(l) => {
            for e in l.entries.iter().take(8) {
                if let Err(err) = archive_read(data, e.index) {
                    assert!(is_clean_error(err.kind), "read: {err}");
                }
            }
        }
        Err(err) => assert!(is_clean_error(err.kind), "list: {err}"),
    }
}

/// 이 스레드에서 `contained`가 지금까지 잡은 패닉 수.
pub(super) fn contained_panics() -> usize {
    CONTAINED_PANICS.with(std::cell::Cell::get)
}

/// 앞 `first_n` 바이트를 전부 1비트씩 뒤집고(`8 × first_n`건), 모든 길이로 잘라(`step` 간격) 본다. `limit` 안에 끝나야 한다.
pub(super) fn sweep(what: &str, seed: &[u8], first_n: usize, step: usize, limit: Duration) {
    let started = Instant::now();
    for at in 0..first_n.min(seed.len()) {
        for bit in 0..8 {
            let mut m = seed.to_vec();
            if let Some(b) = m.get_mut(at) {
                *b ^= 1 << bit;
            }
            exercise(&m);
        }
    }
    for len in (0..seed.len()).step_by(step.max(1)) {
        exercise(seed.get(..len).unwrap_or(&[]));
    }
    assert!(
        started.elapsed() < limit,
        "{what}: sweep took {:?}",
        started.elapsed()
    );
}

/// 같은 결정적 난수로 임의 위치 비트 뒤집기(`rounds`회).
pub(super) fn random_flips(seed: &[u8], rounds: usize, rng_seed: u64) {
    let mut s = rng_seed;
    let mut next = || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        s >> 33
    };
    for round in 0..rounds {
        let mut m = seed.to_vec();
        for _ in 0..=(round % 4) {
            let at = (next() as usize) % m.len().max(1);
            if let Some(b) = m.get_mut(at) {
                *b ^= 1 << (next() % 8);
            }
        }
        exercise(&m);
    }
}

pub(super) fn png() -> Vec<u8> {
    crate::testutil::png(4, 4)
}

/// 어떤 이름으로 열든 그 항목 하나가 `expect`와 같은 바이트로 읽혀야 한다.
pub(super) fn assert_reads(data: &[u8], kind: ArchiveKind, name: &str, expect: &[u8]) {
    let l = archive_list(data).unwrap();
    assert_eq!(l.kind, kind);
    let e = l
        .entries
        .iter()
        .find(|e| e.raw_name == name.as_bytes())
        .unwrap_or_else(|| panic!("{name} not listed: {:?}", l.entries));
    assert_eq!(e.size, expect.len() as u64);
    assert_eq!(archive_read(data, e.index).unwrap(), expect, "{kind:?}");
}

#[test]
fn contained_turns_a_panic_into_corrupt_and_counts_it() {
    let before = contained_panics();
    let e = contained::<()>(|| panic!("boom")).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Corrupt);
    assert_eq!(contained_panics(), before + 1);
    assert_eq!(contained(|| Ok(5)).unwrap(), 5);
}

/// 측정용(평소엔 건너뛴다): `cargo test -p tailview-core measure_m16 -- --ignored --nocapture`. 압축되지 않는 의사 난수 본문(JPEG 쪽)
/// 100개 × 1 MiB를 CAB(무압축·MSZIP·LZX)에, 1,000개 × 100 KiB를 LZH(lh0)에 담아 열기·읽기 시간을 잰다.
#[test]
#[ignore = "measurement"]
fn measure_m16_open_and_read_times() {
    use super::super::testgen::{self as mk, C, CabMethod, L};
    let noise = |n: usize, seed: u64| {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (s >> 33) as u8
            })
            .collect::<Vec<u8>>()
    };
    let med = |f: &mut dyn FnMut() -> Duration| {
        let mut v: Vec<Duration> = (0..5).map(|_| f()).collect();
        v.sort();
        v[2]
    };
    let ms = |d: Duration| format!("{:.1} ms", d.as_secs_f64() * 1000.0);
    let files: Vec<C> = (0..100)
        .map(|i| C::new(&format!("p{i:03}.jpg"), &noise(MI, i)))
        .collect();
    for (what, m) in [
        ("cab none", CabMethod::None),
        ("cab mszip", CabMethod::MsZip),
        ("cab lzx", CabMethod::Lzx),
    ] {
        let data = mk::cab(&files, m, None);
        let open = med(&mut || {
            let t = Instant::now();
            archive_list(&data).unwrap();
            t.elapsed()
        });
        let at = |i: u32| {
            med(&mut || {
                let t = Instant::now();
                archive_read(&data, i).unwrap();
                t.elapsed()
            })
        };
        eprintln!(
            "{what}: {} MiB, open {}, read #0 {}, #50 {}, #99 {}",
            data.len() / MI,
            ms(open),
            ms(at(0)),
            ms(at(50)),
            ms(at(99))
        );
    }
    let lz: Vec<L> = (0..1000)
        .map(|i| L::new(&format!("p{i:04}.jpg"), &noise(100 * 1024, i)))
        .collect();
    let data = mk::lzh(&lz);
    let open = med(&mut || {
        let t = Instant::now();
        archive_list(&data).unwrap();
        t.elapsed()
    });
    let at = |i: u32| {
        med(&mut || {
            let t = Instant::now();
            archive_read(&data, i).unwrap();
            t.elapsed()
        })
    };
    eprintln!(
        "lzh lh0: {} MiB, open {}, read #0 {}, #500 {}, #999 {}",
        data.len() / MI,
        ms(open),
        ms(at(0)),
        ms(at(500)),
        ms(at(999))
    );
    let blank = vec![b' '; mk::LH5_BLOCK_OUT as usize];
    let z = mk::lzh(&[L::new("a.png", &blank).method(b"-lh5-", mk::lh5_zero_bit_blocks(1))]);
    let t = med(&mut || {
        let t = Instant::now();
        archive_read(&z, 0).unwrap();
        t.elapsed()
    });
    eprintln!("lzh lh5: 16 MiB out, read {}", ms(t));
}

/// 측정용(평소엔 건너뛴다): CAB의 파일 수 최대치(65,535개, 각 64바이트)에서 열기와 항목 읽기 시간.
/// `cargo test --release -p tailview-core measure_m16_cab_max_files -- --ignored --nocapture`
#[test]
#[ignore = "measurement"]
fn measure_m16_cab_max_files() {
    use super::super::testgen::{self as mk, C, CabMethod};
    let files: Vec<C> = (0..65_535u32)
        .map(|i| C::new(&format!("dir\\p{i:05}.png"), &[i as u8; 64]))
        .collect();
    let data = mk::cab(&files, CabMethod::MsZip, None);
    let med = |f: &mut dyn FnMut() -> Duration| {
        let mut v: Vec<Duration> = (0..7).map(|_| f()).collect();
        v.sort();
        v[3]
    };
    let ms = |d: Duration| format!("{:.2} ms", d.as_secs_f64() * 1000.0);
    let open = med(&mut || {
        let t = Instant::now();
        archive_list(&data).unwrap();
        t.elapsed()
    });
    let a = Archive::open(
        Origin::Memory(Arc::new(data.clone())),
        0,
        &ReadCtx::default(),
    )
    .unwrap();
    let read = |i: u32| {
        med(&mut || {
            let t = Instant::now();
            a.read_entry(i, None, &ReadCtx::default()).unwrap();
            t.elapsed()
        })
    };
    let (first, mid, last) = (read(0), read(32_767), read(65_534));
    let t = Instant::now();
    for i in 0..20 {
        a.read_entry(i, None, &ReadCtx::default()).unwrap();
    }
    let twenty = t.elapsed();
    eprintln!(
        "cab 65,535 files ({} MiB): open {}, read #0 {}, #32767 {}, #65534 {}, 20 sequential {}",
        data.len() / MI,
        ms(open),
        ms(first),
        ms(mid),
        ms(last),
        ms(twenty)
    );
}
