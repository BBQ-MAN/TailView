//! 크기 조회 스레드: 실제 파일의 크기, 적대적·없는 파일의 무시, 대기열 교체, 뷰어와의 연결.

use super::*;
use crate::archive::testgen::{Z, zip};
use crate::collection::Entry;
use crate::command::Command;
use crate::decode::ImageInfo;
use crate::error::{ErrorKind, ViewerError};
use crate::pixels::DecodedImage;
use crate::testutil::{Gate, TempDir, jpeg, png, png_with_size};
use crate::view::{Viewer, Viewport};
use crate::{DecodeOptions, Vec2};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn file(path: PathBuf) -> SourceId {
    SourceId::File { path }
}

fn probe() -> SizeProbe {
    SizeProbe::new(Limits::default(), Arc::new(|| {}))
}

/// 결과가 `n`개 모일 때까지(최대 5초) 기다려 꺼낸다.
fn collect(p: &SizeProbe, n: usize) -> Vec<ProbeResult> {
    let mut out = Vec::new();
    let end = Instant::now() + Duration::from_secs(5);
    while out.len() < n && Instant::now() < end {
        out.extend(p.poll());
        std::thread::sleep(Duration::from_millis(2));
    }
    out
}

#[test]
fn real_files_give_their_header_sizes_in_the_requested_order() {
    let d = TempDir::new();
    let a = d.write("a.png", &png(30, 90));
    let b = d.write("b.jpg", &jpeg(64, 200));
    let p = probe();
    p.set_wanted(vec![file(a.clone()), file(b.clone())]);
    let got = collect(&p, 2);
    let sizes: Vec<(PathBuf, u32, u32)> = got
        .into_iter()
        .filter_map(|r| match (r.source, r.size) {
            (SourceId::File { path }, Some((w, h))) => Some((path, w, h)),
            _ => None,
        })
        .collect();
    assert_eq!(sizes, vec![(a, 30, 90), (b, 64, 200)]);
}

#[test]
fn hostile_missing_and_non_file_sources_produce_no_result_and_no_crash() {
    let d = TempDir::new();
    let garbage = d.write("junk.png", b"not an image at all");
    let empty = d.write("empty.png", b"");
    let huge_claim = d.write("huge.png", &png_with_size(png(4, 4), 65_535, 65_535));
    let good = d.write("good.png", &png(5, 7));
    let dir = d.path().join("folder");
    std::fs::create_dir(&dir).expect("폴더");
    let p = probe();
    p.set_wanted(vec![
        file(garbage.clone()),
        file(empty.clone()),
        file(d.path().join("missing.png")),
        file(dir.clone()),
        file(huge_claim),
        file(good.clone()),
        SourceId::Memory {
            id: 1,
            label: "m".into(),
        },
    ]);
    // 한 스레드가 순서대로 처리하므로 마지막(good)이 오면 앞의 것들은 모두 끝났다.
    let mut got = Vec::new();
    let end = Instant::now() + Duration::from_secs(5);
    while !got
        .iter()
        .any(|r: &ProbeResult| r.source == file(good.clone()))
        && Instant::now() < end
    {
        got.extend(p.poll());
        std::thread::sleep(Duration::from_millis(2));
    }
    let size_of = |s: &SourceId| got.iter().find(|r| &r.source == s).map(|r| r.size);
    assert_eq!(size_of(&file(good.clone())), Some(Some((5, 7))));
    // 쓰레기·빈 파일·없는 파일·폴더는 "읽지 못함"으로 알린다(받는 쪽이 부탁 창에서 뺄 수 있게). 메모리 소스는 줄에 서지 않는다.
    for bad in [garbage, empty, d.path().join("missing.png"), dir] {
        assert_eq!(size_of(&file(bad.clone())), Some(None), "{bad:?}");
    }
    assert!(
        got.iter()
            .all(|r| !matches!(r.source, SourceId::Memory { .. }))
    );
    // 헤더가 큰 크기를 주장하는 파일은 값이 없거나, 있어도 쓸 수 있는 크기다.
    assert!(
        got.iter()
            .all(|r| r.size.is_none_or(|(w, h)| w > 0 && h > 0))
    );
}

/// 첫 호출에서 멈추는 디코더: 대기열 교체를 결정적으로 시험한다.
struct Blocking {
    started: Mutex<mpsc::Sender<()>>,
    gate: Arc<Gate>,
    calls: AtomicUsize,
}

impl Decoder for Blocking {
    fn probe(&self, bytes: &[u8], limits: &Limits) -> Result<ImageInfo, ViewerError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            let _ = self.started.lock().map(|s| s.send(()));
            self.gate.wait();
        }
        ImageDecoder.probe(bytes, limits)
    }
    fn decode(&self, bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
        ImageDecoder.decode(bytes, opts)
    }
}

#[test]
fn set_wanted_replaces_the_queue_and_already_tried_sources_are_not_probed_twice() {
    let d = TempDir::new();
    let paths: Vec<PathBuf> = (0..4)
        .map(|i| d.write(&format!("p{i}.png"), &png(10 + i, 20)))
        .collect();
    let (tx, gate) = Gate::new();
    let (started_tx, started_rx) = mpsc::channel();
    let dec = Arc::new(Blocking {
        started: Mutex::new(started_tx),
        gate,
        calls: AtomicUsize::new(0),
    });
    let p = SizeProbe::with_decoder(
        Limits::default(),
        Arc::clone(&dec) as Arc<dyn Decoder>,
        Arc::new(|| {}),
    );
    p.set_wanted(vec![file(paths[0].clone()), file(paths[1].clone())]);
    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("첫 조회 시작");
    // 첫 조회가 멈춰 있는 동안 대기열(1번)을 2번으로 바꾼다.
    p.set_wanted(vec![file(paths[2].clone())]);
    tx.send(()).expect("열기");
    let got = collect(&p, 2);
    let mut names: Vec<_> = got.iter().filter_map(|r| r.size.map(|(w, _)| w)).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        vec![10, 12],
        "0번(진행 중)과 2번만: 대기하던 1번은 빠졌다"
    );
    // 같은 장을 또 부탁해도 다시 조회하지 않는다.
    let before = dec.calls.load(Ordering::SeqCst);
    p.set_wanted(vec![file(paths[0].clone()), file(paths[2].clone())]);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(dec.calls.load(Ordering::SeqCst), before);
    // 목록을 새로 열면 기억을 비운다.
    p.reset();
    p.set_wanted(vec![file(paths[3].clone())]);
    assert_eq!(collect(&p, 1).len(), 1);
}

#[test]
fn a_source_dropped_from_the_queue_before_its_turn_is_probed_when_asked_again() {
    // 빠르게 스크롤하면 부탁 목록이 프레임마다 바뀐다. 차례가 오기 전에 빠진 장이 "조회했음"으로 남으면 영영 높이를 모른다.
    let d = TempDir::new();
    let paths: Vec<PathBuf> = (0..3)
        .map(|i| d.write(&format!("q{i}.png"), &png(10 + i, 20)))
        .collect();
    let (tx, gate) = Gate::new();
    let (started_tx, started_rx) = mpsc::channel();
    let dec = Arc::new(Blocking {
        started: Mutex::new(started_tx),
        gate,
        calls: AtomicUsize::new(0),
    });
    let p = SizeProbe::with_decoder(
        Limits::default(),
        Arc::clone(&dec) as Arc<dyn Decoder>,
        Arc::new(|| {}),
    );
    p.set_wanted(vec![file(paths[0].clone()), file(paths[1].clone())]);
    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("첫 조회 시작");
    p.set_wanted(vec![file(paths[2].clone())]); // 1번은 차례 전에 빠졌다
    tx.send(()).expect("열기");
    assert_eq!(collect(&p, 2).len(), 2);
    p.set_wanted(vec![file(paths[1].clone())]);
    let got = collect(&p, 1);
    assert_eq!(
        got.iter()
            .filter_map(|r| r.size.map(|(w, _)| w))
            .collect::<Vec<_>>(),
        vec![11]
    );
}

#[test]
fn the_waker_fires_for_each_result_and_dropping_the_probe_stops_the_thread() {
    let d = TempDir::new();
    let a = d.write("a.png", &png(3, 3));
    let hits = Arc::new(AtomicUsize::new(0));
    let h = Arc::clone(&hits);
    let p = SizeProbe::new(
        Limits::default(),
        Arc::new(move || {
            h.fetch_add(1, Ordering::SeqCst);
        }),
    );
    p.set_wanted(vec![file(a)]);
    assert_eq!(collect(&p, 1).len(), 1);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    drop(p); // 패닉·교착 없이 끝난다
}

#[test]
fn a_webtoon_viewer_learns_real_sizes_through_the_probe_nearest_first() {
    let d = TempDir::new();
    // 폭 40·높이 400(비율 10)인 장 12개.
    let paths: Vec<PathBuf> = (0..12)
        .map(|i| d.write(&format!("p{i:02}.png"), &png(40, 400)))
        .collect();
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: paths
            .iter()
            .map(|p| {
                let m = std::fs::metadata(p).expect("파일");
                Entry::file(
                    p.clone(),
                    crate::FileStamp {
                        len: m.len(),
                        mtime: m.modified().ok(),
                    },
                )
            })
            .collect(),
        append: false,
    });
    v.execute(Command::ToggleWebtoon);
    let estimated = v.webtoon_scroll().map(|s| s.1).unwrap_or(0.0);
    assert_eq!(estimated, 12.0 * 1600.0, "아무것도 모를 때는 비율 2로 추정");
    let p = probe();
    let wanted = v.probe_wanted(8);
    assert_eq!(wanted.len(), 8);
    p.set_wanted(wanted);
    for r in collect(&p, 8) {
        if let Some((w, h)) = r.size {
            v.on_probed(&r.source, w, h);
        }
    }
    // 8장은 실제(40×400 → 폭 800에서 8000 px), 나머지 4장은 아는 것의 중앙값(비율 10)으로 추정한다.
    let total = v.webtoon_scroll().map(|s| s.1).unwrap_or(0.0);
    assert!((total - 12.0 * 8000.0).abs() < 1e-6, "{total}");
    assert_eq!(v.probe_wanted(8).len(), 4, "남은 4장");
}

#[test]
fn reset_forgets_what_was_probed_so_the_same_path_is_probed_again() {
    let d = TempDir::new();
    let a = d.write("a.png", &png(3, 4));
    let p = probe();
    p.set_wanted(vec![file(a.clone())]);
    assert_eq!(collect(&p, 1).len(), 1);
    // 같은 목록 안에서는 다시 조회하지 않는다.
    p.set_wanted(vec![file(a.clone())]);
    std::thread::sleep(Duration::from_millis(50));
    assert!(p.poll().is_empty());
    // 새 목록을 열면(같은 경로여도) 다시 조회한다.
    p.reset();
    p.set_wanted(vec![file(a)]);
    assert_eq!(
        collect(&p, 1).len(),
        1,
        "reset 뒤에는 같은 경로도 다시 조회한다"
    );
}

#[test]
fn archive_entries_are_not_probed_even_when_the_archive_holds_a_real_image() {
    let d = TempDir::new();
    let cbz = d.write("book.cbz", &zip(&[Z::new("a.png", &png(11, 22))]));
    let good = d.write("g.png", &png(5, 7));
    let entry = SourceId::ArchiveEntry {
        archive: cbz,
        index: 0,
        raw_name: b"a.png".to_vec(),
        inner: None,
    };
    let p = probe();
    p.set_wanted(vec![entry.clone(), file(good.clone())]);
    // 한 스레드가 순서대로 처리한다: 압축 항목이 조회됐다면 good보다 먼저 결과가 와 있다.
    let mut got = collect(&p, 1);
    std::thread::sleep(Duration::from_millis(50));
    got.extend(p.poll());
    assert_eq!(
        got.iter().map(|r| r.source.clone()).collect::<Vec<_>>(),
        vec![file(good)],
        "압축 안 장은 조회하지 않는다(풀어야 한다)"
    );
    assert!(got.iter().all(|r| r.source != entry));
}

#[test]
fn a_failed_lookup_is_reported_and_wakes_the_ui() {
    let d = TempDir::new();
    let junk = d.write("junk.png", b"not an image");
    let hits = Arc::new(AtomicUsize::new(0));
    let h = Arc::clone(&hits);
    let p = SizeProbe::new(
        Limits::default(),
        Arc::new(move || {
            h.fetch_add(1, Ordering::SeqCst);
        }),
    );
    p.set_wanted(vec![file(junk.clone())]);
    let got = collect(&p, 1);
    assert_eq!(
        got,
        vec![ProbeResult {
            source: file(junk),
            size: None
        }]
    );
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

// ---- D-83: L-1(열기 시간 제한·waker 패닉·큐 비우기)·L-2(reset 뒤 낡은 결과) -----------------------------------------------

/// 호출마다 멈추는(문이 열릴 때까지) 디코더. 열린 호출 수를 센다.
struct Stuck {
    gate: Arc<Gate>,
    calls: AtomicUsize,
}

impl Decoder for Stuck {
    fn probe(&self, bytes: &[u8], limits: &Limits) -> Result<ImageInfo, ViewerError> {
        let n = self.calls.fetch_add(1, Ordering::SeqCst);
        if n < 2 {
            self.gate.wait();
        }
        ImageDecoder.probe(bytes, limits)
    }
    fn decode(&self, bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
        ImageDecoder.decode(bytes, opts)
    }
}

#[test]
fn a_stuck_open_gives_up_after_the_deadline_and_the_probe_goes_on_with_the_next_source() {
    let d = TempDir::new();
    let paths: Vec<PathBuf> = (0..4)
        .map(|i| d.write(&format!("s{i}.png"), &png(10 + i, 20)))
        .collect();
    let (_open, gate) = Gate::new(); // 열어 주지 않는다(느린 SMB·끊긴 장치 시늉)
    let dec = Arc::new(Stuck {
        gate,
        calls: AtomicUsize::new(0),
    });
    let p = SizeProbe::with_deadline(
        Limits::default(),
        dec as Arc<dyn Decoder>,
        Arc::new(|| {}),
        Duration::from_millis(150),
    );
    p.set_wanted(paths.iter().cloned().map(file).collect());
    let got = collect(&p, 4);
    assert_eq!(got.len(), 4, "멈춘 두 장도 결과를 낸다: {got:?}");
    assert_eq!(
        got.iter().filter(|r| r.size.is_none()).count(),
        2,
        "멈춘 장은 읽지 못함"
    );
    assert_eq!(
        got.iter().filter(|r| r.size.is_some()).count(),
        2,
        "그 뒤 장은 정상 조회"
    );
}

#[test]
fn too_many_stuck_reads_stop_new_ones_from_piling_up_threads() {
    let d = TempDir::new();
    let paths: Vec<PathBuf> = (0..10)
        .map(|i| d.write(&format!("t{i}.png"), &png(10 + i, 20)))
        .collect();
    let (_open, gate) = Gate::new();
    struct AlwaysStuck(Arc<Gate>, AtomicUsize);
    impl Decoder for AlwaysStuck {
        fn probe(&self, _: &[u8], _: &Limits) -> Result<ImageInfo, ViewerError> {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.wait();
            Err(ViewerError::new(ErrorKind::Corrupt, "x"))
        }
        fn decode(&self, b: &[u8], o: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
            ImageDecoder.decode(b, o)
        }
    }
    let dec = Arc::new(AlwaysStuck(gate, AtomicUsize::new(0)));
    let p = SizeProbe::with_deadline(
        Limits::default(),
        Arc::clone(&dec) as Arc<dyn Decoder>,
        Arc::new(|| {}),
        Duration::from_millis(60),
    );
    p.set_wanted(paths.into_iter().map(file).collect());
    let got = collect(&p, 10);
    assert_eq!(got.len(), 10);
    assert!(got.iter().all(|r| r.size.is_none()));
    assert!(
        dec.1.load(Ordering::SeqCst) <= 4,
        "멈춘 읽기 스레드는 4개를 넘지 않는다"
    );
}

#[test]
fn a_panicking_waker_does_not_kill_the_probe_thread() {
    let d = TempDir::new();
    let a = d.write("a.png", &png(3, 4));
    let b = d.write("b.png", &png(5, 6));
    let p = SizeProbe::new(Limits::default(), Arc::new(|| panic!("시험용 waker 패닉")));
    p.set_wanted(vec![file(a)]);
    assert_eq!(collect(&p, 1).len(), 1);
    p.set_wanted(vec![file(b)]);
    assert_eq!(collect(&p, 1).len(), 1, "패닉 뒤에도 다음 조회가 된다");
}

#[test]
fn a_probe_in_flight_during_reset_never_delivers_its_result_to_the_new_list() {
    let d = TempDir::new();
    let old = d.write("old.png", &png(10, 20));
    let new = d.write("new.png", &png(11, 22));
    let (tx, gate) = Gate::new();
    let (started_tx, started_rx) = mpsc::channel();
    let dec = Arc::new(Blocking {
        started: Mutex::new(started_tx),
        gate,
        calls: AtomicUsize::new(0),
    });
    let p = SizeProbe::with_decoder(Limits::default(), dec as Arc<dyn Decoder>, Arc::new(|| {}));
    p.set_wanted(vec![file(old.clone())]);
    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("조회 시작");
    p.reset(); // 새 목록을 열었다: 진행 중이던 이전 목록의 조회
    p.set_wanted(vec![file(new.clone())]);
    tx.send(()).expect("열기");
    let got = collect(&p, 2);
    std::thread::sleep(Duration::from_millis(50));
    let all: Vec<_> = got.into_iter().chain(p.poll()).collect();
    assert!(
        all.iter().all(|r| r.source != file(old.clone())),
        "이전 목록의 결과는 버린다: {all:?}"
    );
    assert!(all.iter().any(|r| r.source == file(new.clone())));
}

#[test]
fn an_empty_wanted_list_drops_everything_still_queued() {
    let d = TempDir::new();
    let paths: Vec<PathBuf> = (0..6)
        .map(|i| d.write(&format!("q{i}.png"), &png(10 + i, 20)))
        .collect();
    let (tx, gate) = Gate::new();
    let (started_tx, started_rx) = mpsc::channel();
    let dec = Arc::new(Blocking {
        started: Mutex::new(started_tx),
        gate,
        calls: AtomicUsize::new(0),
    });
    let p = SizeProbe::with_decoder(
        Limits::default(),
        Arc::clone(&dec) as Arc<dyn Decoder>,
        Arc::new(|| {}),
    );
    p.set_wanted(paths.into_iter().map(file).collect());
    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("조회 시작");
    p.set_wanted(Vec::new()); // 웹툰을 껐다
    tx.send(()).expect("열기");
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(
        dec.calls.load(Ordering::SeqCst),
        1,
        "남은 5장은 조회하지 않는다"
    );
}
