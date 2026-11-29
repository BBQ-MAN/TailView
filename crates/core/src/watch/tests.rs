//! 폴더 감시(폴링): 변경 감지·디바운스(폭주도 신호 하나)·변화 없음·사라짐·압축 파일·느린 조사·종료.

use super::*;
use crate::testutil::TempDir;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

fn fast() -> WatchConfig {
    WatchConfig {
        poll: Duration::from_millis(15),
        debounce: Duration::from_millis(120),
        max_wait: Duration::from_secs(5),
        rescan_every: None,
    }
}

fn folder(d: &TempDir) -> WatchTarget {
    WatchTarget::Folder {
        dir: d.path().to_path_buf(),
        recursive: false,
    }
}

struct Counter {
    wakes: Arc<AtomicUsize>,
}

fn counter() -> (Counter, Waker) {
    let wakes = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&wakes);
    (
        Counter { wakes },
        Arc::new(move || {
            w.fetch_add(1, Ordering::Relaxed);
        }),
    )
}

fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < end, "시간 초과: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_new_file_is_reported_once_after_the_debounce() {
    let d = TempDir::new();
    d.write("a.png", b"x");
    let (c, waker) = counter();
    let w = FolderWatcher::start(folder(&d), fast(), waker);
    assert!(w.is_alive());
    std::thread::sleep(Duration::from_millis(100));
    assert!(!w.take_changed(), "바뀐 것이 없으면 신호도 없다");
    let t0 = Instant::now();
    d.write("b.png", b"y");
    wait_for("신호", || w.changed());
    assert!(
        t0.elapsed() >= Duration::from_millis(100),
        "디바운스보다 빨리 오지 않는다: {:?}",
        t0.elapsed()
    );
    assert!(w.take_changed());
    assert!(!w.take_changed(), "신호는 한 번 읽으면 비워진다");
    assert_eq!(c.wakes.load(Ordering::Relaxed), 1);
}

#[test]
fn removing_a_file_and_removing_the_whole_folder_are_reported() {
    let d = TempDir::new();
    let a = d.write("a.png", b"x");
    d.write("b.png", b"x");
    let w = FolderWatcher::start(folder(&d), fast(), Arc::new(|| {}));
    std::thread::sleep(Duration::from_millis(60));
    std::fs::remove_file(a).unwrap();
    wait_for("삭제 신호", || w.take_changed());
    std::fs::remove_dir_all(d.path()).unwrap();
    wait_for("폴더 삭제 신호", || w.take_changed());
    std::fs::create_dir_all(d.path()).unwrap(); // TempDir이 지울 수 있게 되돌린다
}

#[test]
fn a_subfolder_change_is_seen_only_when_recursive() {
    let d = TempDir::new();
    let sub = d.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    let flat = FolderWatcher::start(folder(&d), fast(), Arc::new(|| {}));
    let deep = FolderWatcher::start(
        WatchTarget::Folder {
            dir: d.path().to_path_buf(),
            recursive: true,
        },
        fast(),
        Arc::new(|| {}),
    );
    std::thread::sleep(Duration::from_millis(60));
    std::fs::write(sub.join("p.png"), b"x").unwrap();
    wait_for("재귀 신호", || deep.take_changed());
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !flat.take_changed(),
        "하위 폴더 안은 재귀가 아니면 보지 않는다"
    );
}

/// 시작 뒤 `storm_ms` 동안 값이 계속 바뀌다가 멈추는 가짜 조사(디렉터리에 파일이 쏟아지는 시늉).
fn storm(storm_ms: u128) -> (Probe, Arc<AtomicU64>) {
    let calls = Arc::new(AtomicU64::new(0));
    let c2 = Arc::clone(&calls);
    let t0 = Instant::now();
    let probe: Probe = Arc::new(move |_| {
        c2.fetch_add(1, Ordering::Relaxed);
        // 1 ms마다 다른 값(= 조사할 때마다 달라 보인다), 폭주가 끝나면 고정.
        let v = t0.elapsed().as_millis().min(storm_ms);
        Some(Signature(v as u64, 0))
    });
    (probe, calls)
}

#[test]
fn a_storm_of_changes_collapses_into_one_signal() {
    let (probe, calls) = storm(400);
    let (c, waker) = counter();
    let cfg = WatchConfig {
        poll: Duration::from_millis(1),
        debounce: Duration::from_millis(90),
        max_wait: Duration::from_secs(30),
        rescan_every: None,
    };
    let t0 = Instant::now();
    let w = FolderWatcher::start_with_probe(
        WatchTarget::File {
            path: "/x".into(),
            known: None,
        },
        cfg,
        waker,
        probe,
    );
    wait_for("폭주가 끝난 뒤의 신호", || w.changed());
    assert!(
        t0.elapsed() >= Duration::from_millis(400),
        "폭주 중에는 신호를 내지 않는다: {:?}",
        t0.elapsed()
    );
    std::thread::sleep(Duration::from_millis(250));
    assert!(calls.load(Ordering::Relaxed) >= 8, "폭주가 실제로 이어졌다");
    assert_eq!(c.wakes.load(Ordering::Relaxed), 1, "UI를 한 번만 깨운다");
    assert!(w.take_changed() && !w.take_changed());
}

#[test]
fn a_change_that_never_settles_is_still_reported_after_the_max_wait() {
    let n = Arc::new(AtomicU64::new(0));
    let n2 = Arc::clone(&n);
    let probe: Probe = Arc::new(move |_| Some(Signature(n2.fetch_add(1, Ordering::Relaxed), 0)));
    let cfg = WatchConfig {
        poll: Duration::from_millis(2),
        debounce: Duration::from_millis(200),
        max_wait: Duration::from_millis(300),
        rescan_every: None,
    };
    let t0 = Instant::now();
    let w = FolderWatcher::start_with_probe(
        WatchTarget::File {
            path: "/x".into(),
            known: None,
        },
        cfg,
        Arc::new(|| {}),
        probe,
    );
    wait_for("끝없는 변화에도 신호", || w.changed());
    assert!(t0.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_watched_archive_file_reports_when_its_stamp_differs_from_the_known_one() {
    let d = TempDir::new();
    let p = d.write("book.zip", b"12345");
    let known = crate::source::stat_stamp(&SourceId::File { path: p.clone() });
    let w = FolderWatcher::start(
        WatchTarget::File {
            path: p.clone(),
            known: known.clone(),
        },
        fast(),
        Arc::new(|| {}),
    );
    std::thread::sleep(Duration::from_millis(100));
    assert!(!w.take_changed());
    std::fs::write(&p, b"1234567890").unwrap();
    wait_for("압축 파일 변경 신호", || w.take_changed());
    // 시작 전에 이미 바뀌어 있었다면(열 때 지문과 다름) 첫 조사에서 바로 알린다.
    let stale = known.map(|k| FileStamp {
        len: k.len + 99,
        ..k
    });
    let w2 = FolderWatcher::start(
        WatchTarget::File {
            path: p,
            known: stale,
        },
        fast(),
        Arc::new(|| {}),
    );
    wait_for("열 때와 다른 지문", || w2.take_changed());
}

#[test]
fn the_periodic_rescan_fires_even_when_nothing_looks_different() {
    let d = TempDir::new();
    d.write("a.png", b"x");
    let cfg = WatchConfig {
        rescan_every: Some(Duration::from_millis(150)),
        ..fast()
    };
    let w = FolderWatcher::start(folder(&d), cfg, Arc::new(|| {}));
    wait_for("주기 훑기 신호", || w.take_changed());
    wait_for("두 번째 주기 신호", || w.take_changed());
}

#[test]
fn a_panicking_probe_does_not_kill_the_watcher() {
    let calls = Arc::new(AtomicU64::new(0));
    let c2 = Arc::clone(&calls);
    let probe: Probe = Arc::new(move |_| {
        let n = c2.fetch_add(1, Ordering::Relaxed);
        assert!(n != 3, "시험용 조사 패닉");
        Some(Signature(u64::from(n >= 6), 0))
    });
    let (_c, waker) = counter();
    let w = FolderWatcher::start_with_probe(
        WatchTarget::File {
            path: "/x".into(),
            known: None,
        },
        fast(),
        waker,
        probe,
    );
    wait_for("패닉 뒤에도 신호", || w.changed());
    assert!(w.is_alive());
}

#[test]
fn a_waker_that_panics_once_does_not_stop_the_watcher_from_reporting_the_next_change() {
    // 서명이 두 번 바뀐다(조사 6번째, 30번째). 첫 신호의 waker가 패닉해도 두 번째 신호가 와야 한다.
    let calls = Arc::new(AtomicU64::new(0));
    let c2 = Arc::clone(&calls);
    let probe: Probe = Arc::new(move |_| {
        let n = c2.fetch_add(1, Ordering::Relaxed);
        Some(Signature(u64::from(n >= 6) + u64::from(n >= 30), 0))
    });
    let wakes = Arc::new(AtomicUsize::new(0));
    let w2 = Arc::clone(&wakes);
    let waker: Waker = Arc::new(move || {
        assert!(w2.fetch_add(1, Ordering::SeqCst) != 0, "시험용 waker 패닉");
    });
    let cfg = WatchConfig {
        poll: Duration::from_millis(5),
        debounce: Duration::from_millis(30),
        ..fast()
    };
    let w = FolderWatcher::start_with_probe(
        WatchTarget::File {
            path: "/x".into(),
            known: None,
        },
        cfg,
        waker,
        probe,
    );
    wait_for("waker가 두 번 불림", || {
        wakes.load(Ordering::SeqCst) >= 2
    });
    assert!(w.take_changed());
}

#[test]
fn a_zero_poll_period_is_clamped_instead_of_spinning() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c2 = Arc::clone(&calls);
    let probe: Probe = Arc::new(move |_| {
        c2.fetch_add(1, Ordering::Relaxed);
        Some(Signature(0, 0))
    });
    let cfg = WatchConfig {
        poll: Duration::ZERO,
        ..fast()
    };
    let _w = FolderWatcher::start_with_probe(
        WatchTarget::File {
            path: "/x".into(),
            known: None,
        },
        cfg,
        Arc::new(|| {}),
        probe,
    );
    std::thread::sleep(Duration::from_millis(200));
    let n = calls.load(Ordering::Relaxed);
    assert!(n < 400, "하한 없이 돌면 수만 번이다: {n}");
}

#[test]
fn a_slow_probe_stretches_the_polling_interval() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c2 = Arc::clone(&calls);
    let probe: Probe = Arc::new(move |_| {
        c2.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(40));
        Some(Signature(0, 0))
    });
    let cfg = WatchConfig {
        poll: Duration::from_millis(1),
        ..fast()
    };
    let _w = FolderWatcher::start_with_probe(
        WatchTarget::File {
            path: "/x".into(),
            known: None,
        },
        cfg,
        Arc::new(|| {}),
        probe,
    );
    std::thread::sleep(Duration::from_millis(600));
    let n = calls.load(Ordering::Relaxed);
    // 조사가 40 ms 걸리면 간격이 그의 몇 배로 늘어 600 ms 안에 15번(= 연달아)이 되지 못한다.
    assert!(n < 9, "{n}번 조사했다: 느린 폴더를 계속 두드린다");
}

#[test]
fn dropping_the_watcher_stops_the_thread() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c2 = Arc::clone(&calls);
    let probe: Probe = Arc::new(move |_| {
        c2.fetch_add(1, Ordering::Relaxed);
        Some(Signature(0, 0))
    });
    let w = FolderWatcher::start_with_probe(
        WatchTarget::File {
            path: "/x".into(),
            known: None,
        },
        fast(),
        Arc::new(|| {}),
        probe,
    );
    std::thread::sleep(Duration::from_millis(80));
    drop(w);
    std::thread::sleep(Duration::from_millis(80));
    let after_drop = calls.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(
        calls.load(Ordering::Relaxed),
        after_drop,
        "버린 뒤에는 조사하지 않는다"
    );
}

#[test]
fn the_default_debounce_is_at_least_300_ms_and_the_floor_is_enforced_outside_tests() {
    let c = WatchConfig::default();
    assert!(c.debounce >= Duration::from_millis(300));
    assert!(c.poll >= Duration::from_millis(500) && c.poll <= Duration::from_secs(2));
    assert!(MIN_DEBOUNCE <= c.debounce);
}

#[test]
fn the_folder_signature_changes_with_names_and_counts_but_not_with_unrelated_reads() {
    let d = TempDir::new();
    d.write("a.png", b"x");
    let t = folder(&d);
    let s1 = fs_signature(&t);
    assert_eq!(s1, fs_signature(&t));
    d.write("b.png", b"x");
    let s2 = fs_signature(&t);
    assert_ne!(s1, s2);
    std::fs::rename(d.path().join("b.png"), d.path().join("c.png")).unwrap();
    assert_ne!(s2, fs_signature(&t), "이름만 바뀌어도 다르다");
    assert_eq!(
        fs_signature(&WatchTarget::Folder {
            dir: d.path().join("nope"),
            recursive: false
        }),
        None
    );
}
