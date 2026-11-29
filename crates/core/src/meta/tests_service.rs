//! 메타 서비스 시험: 읽기·두 쪽 보기 두 장·압축 항목·캐시 상한·무효화·취소·세대. 기다림은 `Waker`가 보내는 채널로 한다.

use super::samples::*;
use super::service::{Loader, MetaService, MetaState};
use super::{MetaFormat, TextChunk, TextKind};
use crate::archive::testgen::{self as mk, Z};
use crate::cancel::CancelToken;
use crate::collection::Collection;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::source::FileStamp;
use crate::source::SourceId;
use crate::testutil::TempDir;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn service(cache: usize) -> (MetaService, Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let waker: crate::Waker = Arc::new(move || {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(());
        }
    });
    (
        MetaService::with_cache_bytes(Limits::default(), cache, waker),
        rx,
    )
}

fn file(p: PathBuf) -> SourceId {
    SourceId::File { path: p }
}

/// 조건이 참이 될 때까지(최대 10초) 깨움을 기다린다.
fn wait_until(rx: &Receiver<()>, mut ok: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !ok() {
        assert!(Instant::now() < end, "시간 초과");
        let _ = rx.recv_timeout(Duration::from_millis(50));
    }
}

fn ready(s: &MetaService, id: &SourceId) -> Option<Arc<super::MetaReport>> {
    match s.get(id) {
        Some(MetaState::Ready(r)) => Some(r),
        _ => None,
    }
}

fn camera_jpeg(model: &str) -> Vec<u8> {
    let mut ifd = camera_ifd();
    ifd.tags.retain(|(t, _)| *t != 0x0110);
    ifd.tags.push((0x0110, V::ascii(model)));
    jpeg_with_exif(&jpeg_image(24, 16), &ifd, true)
}

#[test]
fn unrequested_sources_have_no_state_and_requested_ones_load() {
    let dir = TempDir::new();
    let a = file(dir.write("a.jpg", &camera_jpeg("A1")));
    let (s, rx) = service(4 << 20);
    assert!(s.get(&a).is_none());
    s.set_wanted(vec![a.clone()]);
    wait_until(&rx, || ready(&s, &a).is_some());
    let r = ready(&s, &a).unwrap();
    assert_eq!(
        r.exif.as_ref().unwrap().summary().camera.as_deref(),
        Some("ACME A1")
    );
    assert_eq!(s.reads(), 1);
}

#[test]
fn spread_two_files_are_both_read_and_a_repeat_request_reads_nothing_more() {
    let dir = TempDir::new();
    let (a, b) = (
        file(dir.write("a.jpg", &camera_jpeg("L"))),
        file(dir.write("b.jpg", &camera_jpeg("R"))),
    );
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![a.clone(), b.clone()]);
    wait_until(&rx, || ready(&s, &a).is_some() && ready(&s, &b).is_some());
    let cams: Vec<_> = [&a, &b]
        .iter()
        .map(|id| {
            ready(&s, id)
                .unwrap()
                .exif
                .as_ref()
                .unwrap()
                .summary()
                .camera
        })
        .collect();
    assert_eq!(
        cams,
        vec![Some("ACME L".to_owned()), Some("ACME R".to_owned())]
    );
    let (reads, generation) = (s.reads(), s.generation());
    s.set_wanted(vec![a.clone(), b.clone()]);
    assert_eq!(
        s.generation(),
        generation,
        "같은 목록은 세대를 올리지 않는다"
    );
    s.set_wanted(vec![b.clone()]);
    assert_eq!(s.generation(), generation + 1);
    assert!(ready(&s, &b).is_some(), "캐시는 그대로");
    assert_eq!(s.reads(), reads);
}

#[test]
fn archive_entries_are_read_through_the_same_adapter() {
    let dir = TempDir::new();
    let zip = mk::zip(&[Z::new("p1.jpg", &camera_jpeg("ZIPPED"))]);
    let path = dir.write("book.cbz", &zip);
    let c =
        crate::archive::ArchiveCollection::open(&path, Default::default(), &CancelToken::default())
            .unwrap();
    let id = c.entries().first().unwrap().id.clone();
    assert!(matches!(id, SourceId::ArchiveEntry { .. }));
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![id.clone()]);
    wait_until(&rx, || {
        s.get(&id)
            .is_some_and(|st| !matches!(st, MetaState::Loading))
    });
    let r = ready(&s, &id).expect("압축 안 항목의 메타를 읽어야 한다");
    assert_eq!(
        r.exif.as_ref().unwrap().summary().camera.as_deref(),
        Some("ACME ZIPPED")
    );
}

#[test]
fn unreadable_and_non_image_sources_report_failure_or_empty_metadata() {
    let dir = TempDir::new();
    let missing = file(dir.path().join("nope.jpg"));
    let text = file(dir.write("t.jpg", b"not an image at all"));
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![missing.clone(), text.clone()]);
    wait_until(&rx, || {
        !matches!(s.get(&missing), Some(MetaState::Loading))
            && !matches!(s.get(&text), Some(MetaState::Loading))
    });
    assert!(matches!(
        s.get(&missing),
        Some(MetaState::Failed(ErrorKind::NotFound))
    ));
    assert!(!ready(&s, &text).unwrap().has_metadata());
}

#[test]
fn changed_file_is_dropped_by_revalidate_and_read_again() {
    let dir = TempDir::new();
    let p = dir.write("a.jpg", &camera_jpeg("OLD"));
    let a = file(p.clone());
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![a.clone()]);
    wait_until(&rx, || ready(&s, &a).is_some());
    s.revalidate();
    assert!(ready(&s, &a).is_some(), "바뀌지 않았으면 그대로");
    // 길이가 달라지도록 다시 쓴다(수정 시각 해상도에 기대지 않는다).
    std::fs::write(&p, camera_jpeg("A-MUCH-LONGER-MODEL-NAME")).unwrap();
    s.revalidate();
    assert_eq!(s.cached_len(), 0);
    wait_until(&rx, || ready(&s, &a).is_some());
    let cam = ready(&s, &a)
        .unwrap()
        .exif
        .as_ref()
        .unwrap()
        .summary()
        .camera;
    assert_eq!(cam.as_deref(), Some("ACME A-MUCH-LONGER-MODEL-NAME"));
    assert_eq!(s.reads(), 2);
}

#[test]
fn deleted_file_is_dropped_on_revalidate() {
    let dir = TempDir::new();
    let p = dir.write("a.jpg", &camera_jpeg("X"));
    let a = file(p.clone());
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![a.clone()]);
    wait_until(&rx, || ready(&s, &a).is_some());
    std::fs::remove_file(&p).unwrap();
    s.revalidate();
    wait_until(&rx, || matches!(s.get(&a), Some(MetaState::Failed(_))));
}

#[test]
fn cache_never_exceeds_its_byte_cap_and_keeps_wanted_items() {
    let dir = TempDir::new();
    let ids: Vec<SourceId> = (0..12)
        .map(|i| file(dir.write(&format!("{i}.jpg"), &camera_jpeg(&format!("M{i}")))))
        .collect();
    // 항목 하나가 대략 1~2 KiB: 상한 6 KiB.
    let (s, rx) = service(6 * 1024);
    for pair in ids.chunks(2) {
        s.set_wanted(pair.to_vec());
        wait_until(&rx, || pair.iter().all(|id| ready(&s, id).is_some()));
        assert!(s.cache_bytes() <= 6 * 1024, "{}", s.cache_bytes());
    }
    assert!(s.cached_len() < 12, "오래된 항목은 내보낸다");
    let last = ids.last().unwrap();
    assert!(ready(&s, last).is_some());
}

#[test]
fn a_report_larger_than_half_the_cap_is_failed_not_cached() {
    let dir = TempDir::new();
    let a = file(dir.write("a.jpg", &camera_jpeg("X")));
    let (s, rx) = service(64); // 절반 32바이트: 어떤 보고도 못 들어간다
    s.set_wanted(vec![a.clone()]);
    wait_until(&rx, || matches!(s.get(&a), Some(MetaState::Failed(_))));
    assert!(matches!(
        s.get(&a),
        Some(MetaState::Failed(ErrorKind::TooLarge))
    ));
    assert!(s.cache_bytes() <= 64);
}

#[test]
fn results_for_sources_dropped_from_the_wanted_list_are_discarded() {
    let dir = TempDir::new();
    let ids: Vec<SourceId> = (0..6)
        .map(|i| file(dir.write(&format!("{i}.jpg"), &camera_jpeg(&format!("M{i}")))))
        .collect();
    let (s, rx) = service(4 << 20);
    // 빠르게 바꾼다: 마지막 목록만 남아야 한다.
    for id in &ids {
        s.set_wanted(vec![id.clone()]);
    }
    let last = ids.last().unwrap().clone();
    wait_until(&rx, || ready(&s, &last).is_some());
    // 이제 목록에서 빠진 장은 상태가 없다(캐시에 남은 것은 읽기를 마친 것뿐).
    for id in ids.iter().take(5) {
        let st = s.get(id);
        assert!(!matches!(st, Some(MetaState::Loading)), "{st:?}");
    }
    assert!(s.generation() >= 6);
}

#[test]
fn clear_empties_the_cache_and_drop_stops_the_worker() {
    let dir = TempDir::new();
    let a = file(dir.write("a.jpg", &camera_jpeg("X")));
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![a.clone()]);
    wait_until(&rx, || ready(&s, &a).is_some());
    s.clear();
    assert_eq!((s.cached_len(), s.cache_bytes()), (0, 0));
    drop(s); // 스레드가 끝나도 교착 없이 돌아온다
}

// ---- 수정 2회차: 낡은 결과 버림·취소·데드라인·캐시 밀어내기·재시도 루프 ---------------------------------------------

/// 한 번 열면 계속 열려 있는 문. 로더가 풀릴 때까지 기다린다.
#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<bool>, std::sync::Condvar)>);

impl Gate {
    fn open(&self) {
        let (m, cv) = &*self.0;
        if let Ok(mut g) = m.lock() {
            *g = true;
        }
        cv.notify_all();
    }

    fn wait(&self) {
        let (m, cv) = &*self.0;
        let mut g = m.lock().unwrap();
        while !*g {
            g = cv.wait(g).unwrap();
        }
    }
}

/// 글자 `n`바이트를 담은 보고(`approx_bytes`가 `n`에 비례).
fn report_of(n: usize) -> Arc<super::MetaReport> {
    Arc::new(super::MetaReport {
        format: MetaFormat::Png,
        file_len: 1,
        dimensions: None,
        exif: None,
        xmp: None,
        texts: vec![TextChunk {
            kind: TextKind::Text,
            keyword: "k".into(),
            text: "x".repeat(n),
        }],
        prompt: None,
        notes: Vec::new(),
    })
}

fn stub_service(loader: Loader, cap: usize, deadline: Duration) -> (MetaService, Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let waker: crate::Waker = Arc::new(move || {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(());
        }
    });
    (MetaService::with_loader(loader, cap, deadline, waker), rx)
}

fn named(n: &str) -> SourceId {
    file(PathBuf::from(n))
}

fn stamp() -> FileStamp {
    FileStamp {
        len: 1,
        mtime: None,
    }
}

#[test]
fn a_source_dropped_while_being_read_is_cancelled_and_its_result_never_cached() {
    let gate = Gate::default();
    let (started_tx, started_rx) = mpsc::channel();
    let started_tx = Mutex::new(started_tx);
    let saw_cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (g, saw) = (gate.clone(), Arc::clone(&saw_cancel));
    let slow = named("slow");
    let slow2 = slow.clone();
    let loader: Loader = Arc::new(move |id, cancel, _| {
        if *id == slow2 {
            let _ = started_tx.lock().unwrap().send(());
            g.wait();
            saw.store(cancel.is_cancelled(), std::sync::atomic::Ordering::SeqCst);
        }
        (stamp(), Ok(report_of(10)))
    });
    let (s, rx) = stub_service(loader, 4 << 20, Duration::from_secs(20));
    s.set_wanted(vec![slow.clone()]);
    started_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let other = named("other");
    s.set_wanted(vec![other.clone()]); // 읽는 중인 장을 목록에서 뺀다
    gate.open();
    wait_until(&rx, || ready(&s, &other).is_some());
    wait_until(&rx, || s.reads() >= 2);
    assert!(
        saw_cancel.load(std::sync::atomic::Ordering::SeqCst),
        "취소 표지가 걸려야 한다"
    );
    assert!(s.get(&slow).is_none(), "낡은 결과는 버린다");
    assert_eq!(s.cached_len(), 1);
    assert_eq!(s.cache_bytes(), report_of(10).approx_bytes());
}

#[test]
fn a_stuck_read_times_out_and_the_next_request_is_still_served() {
    let gate = Gate::default();
    let g = gate.clone();
    let stuck = named("stuck");
    let stuck2 = stuck.clone();
    let loader: Loader = Arc::new(move |id, _cancel, _| {
        if *id == stuck2 {
            g.wait(); // 취소도 마감도 보지 않는 멈춘 읽기
        }
        (stamp(), Ok(report_of(10)))
    });
    let (s, rx) = stub_service(loader, 4 << 20, Duration::from_millis(100));
    let fine = named("fine");
    let t = Instant::now();
    s.set_wanted(vec![stuck.clone(), fine.clone()]);
    wait_until(&rx, || ready(&s, &fine).is_some());
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    assert!(matches!(
        s.get(&stuck),
        Some(MetaState::Failed(ErrorKind::Timeout))
    ));
    assert_eq!(s.live_readers(), 1, "멈춘 읽기 스레드 하나가 남아 있다");
    // 풀리면 스레드는 정리되고 결과는 버려진다(이미 실패로 기록됨).
    gate.open();
    wait_until(&rx, || s.live_readers() == 0);
    assert!(matches!(
        s.get(&stuck),
        Some(MetaState::Failed(ErrorKind::Timeout))
    ));
    // 같은 장을 곧바로 다시 읽으려 들지 않는다.
    assert_eq!(s.reads(), 2);
}

#[test]
fn too_many_stuck_readers_make_new_reads_busy_instead_of_piling_up_threads() {
    let gate = Gate::default();
    let g = gate.clone();
    let loader: Loader = Arc::new(move |_, _, _| {
        g.wait();
        (stamp(), Ok(report_of(10)))
    });
    let (s, rx) = stub_service(loader, 4 << 20, Duration::from_millis(30));
    let ids: Vec<SourceId> = (0..4).map(|i| named(&format!("s{i}"))).collect();
    for id in &ids {
        s.set_wanted(vec![id.clone()]);
        wait_until(&rx, || matches!(s.get(id), Some(MetaState::Failed(_))));
    }
    assert!(s.live_readers() <= 4);
    let extra = named("extra");
    s.set_wanted(vec![extra.clone()]);
    wait_until(&rx, || matches!(s.get(&extra), Some(MetaState::Failed(_))));
    assert!(s.live_readers() <= 4, "{}", s.live_readers());
    gate.open();
    wait_until(&rx, || s.live_readers() == 0);
}

#[test]
fn a_full_cache_evicts_unwanted_entries_before_wanted_ones() {
    let loader: Loader = Arc::new(|_, _, _| (stamp(), Ok(report_of(100))));
    let one = report_of(100).approx_bytes();
    // 셋은 못 들어가고 둘은 들어간다(항목 하나 ≤ 상한/2).
    let cap = one * 5 / 2;
    let (s, rx) = stub_service(loader, cap, Duration::from_secs(20));
    let (a, b, c) = (named("a"), named("b"), named("c"));
    s.set_wanted(vec![a.clone(), b.clone()]);
    wait_until(&rx, || s.cached_len() == 2);
    s.set_wanted(vec![a.clone(), c.clone()]); // b는 원하는 목록에서 빠졌지만 아직 캐시에 있다
    wait_until(&rx, || ready(&s, &c).is_some());
    assert!(
        ready(&s, &a).is_some(),
        "원하는 장(가장 오래됨)은 밀려나지 않는다"
    );
    assert!(s.get(&b).is_none(), "원하지 않는 장이 먼저 나간다");
    // 원하는 장이 밀려났다면 워커가 곧 다시 읽는다: 읽기 횟수가 3(a, b, c)에서 늘지 않아야 한다.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(s.reads(), 3);
    assert!(s.cache_bytes() <= cap);
}

#[test]
fn failed_reads_are_not_retried_every_second_but_a_changed_file_is() {
    let dir = TempDir::new();
    let missing = file(dir.path().join("nope.jpg"));
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![missing.clone()]);
    wait_until(&rx, || {
        matches!(s.get(&missing), Some(MetaState::Failed(_)))
    });
    for _ in 0..3 {
        s.revalidate();
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(s.reads(), 1, "없는 파일을 매초 다시 읽지 않는다");

    // 열 수는 없지만 있는 파일(상한 초과): 실제 지문이 남아 바뀔 때까지 다시 읽지 않는다.
    let big = file(dir.write("big.jpg", &camera_jpeg("B")));
    let (tx, rx2) = mpsc::channel();
    let tx = Mutex::new(tx);
    let waker: crate::Waker = Arc::new(move || {
        if let Ok(t) = tx.lock() {
            let _ = t.send(());
        }
    });
    let s2 =
        MetaService::with_cache_bytes(Limits::default().lower_max_file_bytes(10), 4 << 20, waker);
    s2.set_wanted(vec![big.clone()]);
    wait_until(&rx2, || {
        matches!(
            s2.get(&big),
            Some(MetaState::Failed(ErrorKind::FileTooLarge))
        )
    });
    for _ in 0..3 {
        s2.revalidate();
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(s2.reads(), 1);
    assert_eq!(s2.cached_len(), 1);
}

#[test]
fn the_wanted_list_is_capped_at_four_sources() {
    let loader: Loader = Arc::new(|_, _, _| (stamp(), Ok(report_of(10))));
    let (s, rx) = stub_service(loader, 4 << 20, Duration::from_secs(20));
    let ids: Vec<SourceId> = (0..100).map(|i| named(&format!("n{i}"))).collect();
    s.set_wanted(ids.clone());
    wait_until(&rx, || s.cached_len() == 4);
    assert!(s.get(ids.get(3).unwrap()).is_some());
    assert!(s.get(ids.get(4).unwrap()).is_none());
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(s.cached_len(), 4);
}

// ---- D-83(D-82 이월): 압축 항목 어댑터가 "앞쪽 4 MiB에서 잘렸다"를 알린다 -------------------------------------------------

/// 큰 알 수 없는 청크(5 MiB) 뒤에 eXIf가 오는 PNG: 앞쪽 4 MiB 밖에 EXIF가 있다.
fn png_with_late_exif() -> Vec<u8> {
    let late = png_with_chunks(
        &png_image(8, 8),
        &[
            png_chunk(b"juNk", &vec![0u8; 5 * 1024 * 1024]),
            png_chunk(b"eXIf", &build_tiff(&camera_ifd(), true)),
        ],
    );
    assert!(late.len() > 5 * 1024 * 1024);
    late
}

fn archive_entry_id(dir: &TempDir, name: &str, body: &[u8]) -> SourceId {
    let path = dir.write(name, &mk::zip(&[Z::new("p.png", body).stored()]));
    let c =
        crate::archive::ArchiveCollection::open(&path, Default::default(), &CancelToken::default())
            .unwrap();
    c.entries().first().unwrap().id.clone()
}

#[test]
fn an_archive_entry_whose_exif_lies_beyond_the_first_4_mib_reports_truncated_not_silence() {
    let dir = TempDir::new();
    let id = archive_entry_id(&dir, "big.cbz", &png_with_late_exif());
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![id.clone()]);
    wait_until(&rx, || ready(&s, &id).is_some());
    let r = ready(&s, &id).unwrap();
    assert!(r.exif.is_none(), "4 MiB 밖의 EXIF는 읽지 못한다");
    assert!(
        r.notes.contains(&super::MetaNote::Truncated),
        "조용히 빠지지 않고 잘림을 알린다: {:?}",
        r.notes
    );
}

#[test]
fn small_archive_entries_and_the_same_late_exif_in_a_plain_file_are_not_reported_truncated() {
    let dir = TempDir::new();
    let small = archive_entry_id(
        &dir,
        "small.cbz",
        &png_with_chunks(
            &png_image(8, 8),
            &[png_chunk(b"eXIf", &build_tiff(&camera_ifd(), true))],
        ),
    );
    let plain = file(dir.write("late.png", &png_with_late_exif()));
    let (s, rx) = service(4 << 20);
    s.set_wanted(vec![small.clone(), plain.clone()]);
    wait_until(&rx, || {
        ready(&s, &small).is_some() && ready(&s, &plain).is_some()
    });
    for id in [&small, &plain] {
        let r = ready(&s, id).unwrap();
        assert!(r.exif.is_some(), "{id:?}");
        assert!(
            !r.notes.contains(&super::MetaNote::Truncated),
            "{id:?}: {:?}",
            r.notes
        );
    }
}
