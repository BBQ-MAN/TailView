//! 비동기 스캔(#A6): UI 스레드를 막지 않음·첫 N개 먼저·취소·실패·패닉·지연 주입.

use super::*;
use crate::cancel::CancelToken;
use crate::error::ErrorKind;
use crate::service::Waker;
use crate::testutil::TempDir;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

fn folder_with(n: usize) -> TempDir {
    let d = TempDir::new();
    for i in 0..n {
        d.write(&format!("p{i:03}.png"), b"x");
    }
    d
}

fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < end, "시간 초과: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn waker() -> (Arc<AtomicUsize>, Waker) {
    let n = Arc::new(AtomicUsize::new(0));
    let n2 = Arc::clone(&n);
    (
        n,
        Arc::new(move || {
            n2.fetch_add(1, Ordering::Relaxed);
        }),
    )
}

#[test]
fn spawning_a_slow_scan_returns_at_once_and_shows_the_first_entries_before_the_end() {
    let d = folder_with(40);
    let (wakes, w) = waker();
    // 문 둘: 첫 항목에서 막혀 있게 하고(그래도 `spawn`이 돌아왔다면 호출한 쪽을 막지 않는다), 첫 묶음(10개)이 나온 뒤
    // 13번째 항목에서 다시 막아 "아직 읽는 중"을 시간 대신 상태로 단언한다.
    let (open_first, gate_first) = crate::testutil::Gate::new();
    let (open_rest, gate_rest) = crate::testutil::Gate::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let task = ScanTask::spawn(
        d.path().to_path_buf(),
        ScanOptions::default(),
        10,
        Some(Arc::new(move |_| {
            match calls.fetch_add(1, Ordering::SeqCst) {
                0 => gate_first.wait(),
                12 => gate_rest.wait(),
                _ => {}
            }
        })),
        w,
    )
    .unwrap();
    assert_eq!(task.found(), 0, "첫 항목에서 막힌 채로 호출이 돌아왔다");
    drop(open_first);
    assert!(task.is_running());
    assert!(task.take_result().is_none());
    wait_for("첫 10개", || task.first_batch_ready());
    wait_for("13번째 항목 앞에서 막힘", || task.found() == 12);
    assert!(task.is_running(), "아직 읽는 중이다(문에 막혀 있다)");
    let first = task.take_first().unwrap();
    assert_eq!(first.len(), 10);
    assert!(task.take_first().is_none(), "첫 묶음은 한 번만 준다");
    assert!(task.found() >= 10);
    assert!(
        wakes.load(Ordering::Relaxed) >= 1,
        "첫 묶음이 오면 UI를 깨운다"
    );
    drop(open_rest);
    wait_for("끝", || !task.is_running());
    let done = task.take_result().unwrap().unwrap();
    assert_eq!(done.entries().len(), 40);
    assert_eq!(task.found(), 40);
    assert!(task.take_result().is_none(), "결과는 한 번만 준다");
}

#[test]
fn a_small_folder_finishes_without_a_separate_first_batch_requirement() {
    let d = folder_with(3);
    let (_, w) = waker();
    let task =
        ScanTask::spawn(d.path().to_path_buf(), ScanOptions::default(), 100, None, w).unwrap();
    wait_for("끝", || !task.is_running());
    assert!(
        task.take_first().is_none(),
        "첫 묶음 크기에 못 미치면 최종 결과만 있다"
    );
    assert_eq!(task.take_result().unwrap().unwrap().entries().len(), 3);
}

#[test]
fn cancelling_stops_the_scan_quickly_and_reports_cancelled() {
    let d = folder_with(400);
    let (_, w) = waker();
    // 6번째 항목에서 문에 막아 둔 채 취소하고, 문을 열면 더 읽지 않고 멈춘다(시간 대신 상태).
    let (open, gate) = crate::testutil::Gate::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let task = ScanTask::spawn(
        d.path().to_path_buf(),
        ScanOptions::default(),
        10,
        Some(Arc::new(move |_| {
            if calls.fetch_add(1, Ordering::SeqCst) == 5 {
                gate.wait();
            }
        })),
        w,
    )
    .unwrap();
    wait_for("6번째 항목 앞에서 막힘", || task.found() == 5);
    task.cancel();
    drop(open);
    wait_for("멈춤", || !task.is_running());
    assert!(
        task.found() <= 6,
        "취소한 뒤에는 더 읽지 않는다: {}",
        task.found()
    );
    let r = task.take_result().unwrap();
    assert_eq!(r.unwrap_err().kind, ErrorKind::Cancelled);
}

#[test]
fn dropping_the_task_cancels_the_scan() {
    let d = folder_with(200);
    let seen = Arc::new(AtomicUsize::new(0));
    let s2 = Arc::clone(&seen);
    let hook: ScanHook = Arc::new(move |_| {
        s2.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(5));
    });
    let (_, w) = waker();
    let task = ScanTask::spawn(
        d.path().to_path_buf(),
        ScanOptions::default(),
        10,
        Some(hook),
        w,
    )
    .unwrap();
    wait_for("읽기 시작", || seen.load(Ordering::Relaxed) > 2);
    drop(task);
    std::thread::sleep(Duration::from_millis(100));
    let after = seen.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(
        seen.load(Ordering::Relaxed),
        after,
        "버린 뒤에는 더 읽지 않는다"
    );
    assert!(after < 100);
}

#[test]
fn a_missing_folder_and_a_panicking_hook_become_errors_not_hangs() {
    let d = TempDir::new();
    let (_, w) = waker();
    let task = ScanTask::spawn(
        d.path().join("nope"),
        ScanOptions::default(),
        10,
        None,
        Arc::clone(&w),
    )
    .unwrap();
    wait_for("끝", || !task.is_running());
    assert_eq!(
        task.take_result().unwrap().unwrap_err().kind,
        ErrorKind::NotFound
    );

    let d = folder_with(5);
    let hook: ScanHook = Arc::new(|_| panic!("시험용 훅 패닉"));
    let task = ScanTask::spawn(
        d.path().to_path_buf(),
        ScanOptions::default(),
        10,
        Some(hook),
        w,
    )
    .unwrap();
    wait_for("끝", || !task.is_running());
    assert_eq!(
        task.take_result().unwrap().unwrap_err().kind,
        ErrorKind::Internal
    );
}

#[test]
fn the_waker_is_called_even_if_it_panics_and_the_result_is_still_delivered() {
    let d = folder_with(3);
    let task = ScanTask::spawn(
        d.path().to_path_buf(),
        ScanOptions::default(),
        1,
        None,
        Arc::new(|| panic!("시험용 waker 패닉")),
    )
    .unwrap();
    wait_for("끝", || !task.is_running());
    assert_eq!(task.take_result().unwrap().unwrap().entries().len(), 3);
}

#[test]
fn the_result_matches_a_plain_synchronous_scan() {
    let d = folder_with(25);
    let sync =
        FolderCollection::scan(d.path(), &ScanOptions::default(), &CancelToken::default()).unwrap();
    let (_, w) = waker();
    let task = ScanTask::spawn(d.path().to_path_buf(), ScanOptions::default(), 5, None, w).unwrap();
    wait_for("끝", || !task.is_running());
    let got = task.take_result().unwrap().unwrap();
    let key = |c: &FolderCollection| {
        let mut v: Vec<_> = c.entries().iter().map(|e| e.id.clone()).collect();
        v.sort_by_key(|id| format!("{id:?}"));
        v
    };
    assert_eq!(key(&got), key(&sync));
}
