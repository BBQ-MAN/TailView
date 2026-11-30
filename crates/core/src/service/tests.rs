use super::*;
use crate::cache::Kind;
use crate::cancel::CancelToken;
use crate::decode::{Decoder, Format, ImageInfo};
use crate::error::ErrorKind;
use crate::orientation::Orientation;
use crate::pixels::{ColorInfo, DecodedImage, Frames, PixelBuffer, PixelFormat};
use crate::testutil::{Gate, TempDir, png};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

type DecodeFn =
    Box<dyn Fn(&[u8], &DecodeOptions) -> Result<DecodedImage, ViewerError> + Send + Sync>;

/// 파일 내용으로 동작을 고르는 시험용 디코더.
struct FnDecoder {
    f: DecodeFn,
    native_bytes: u64,
    started: Mutex<Vec<String>>,
    /// `probe`가 받은 바이트 수(머리만 읽었는지 본다).
    probed: Mutex<Vec<usize>>,
    /// 머리 분석(probe)에 걸리는 시간(두 작업이 서로 파일 바이트를 쥔 채 만나게 한다).
    probe_delay: Duration,
}

impl FnDecoder {
    fn new(
        native_bytes: u64,
        f: impl Fn(&[u8], &DecodeOptions) -> Result<DecodedImage, ViewerError> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            f: Box::new(f),
            native_bytes,
            started: Mutex::new(Vec::new()),
            probed: Mutex::new(Vec::new()),
            probe_delay: Duration::ZERO,
        })
    }
    fn started(&self) -> Vec<String> {
        self.started.lock().unwrap().clone()
    }
}

impl Decoder for FnDecoder {
    fn probe(&self, bytes: &[u8], _limits: &Limits) -> Result<ImageInfo, ViewerError> {
        self.probed.lock().unwrap().push(bytes.len());
        std::thread::sleep(self.probe_delay);
        Ok(ImageInfo {
            format: Format::Png,
            width: 1,
            height: 1,
            native_bytes: self.native_bytes,
            wide: false,
            rgba8: true,
            heavy: false,
            animated: false,
            float: false,
            scratch_bytes: 0,
        })
    }
    fn decode(&self, bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
        self.started
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(bytes).into_owned());
        (self.f)(bytes, opts)
    }
}

fn tiny() -> DecodedImage {
    DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: 1,
            height: 1,
            bytes: vec![1, 2, 3, 4],
        }),
        width: 1,
        height: 1,
        source_width: 1,
        source_height: 1,
        color: ColorInfo::default(),
        orientation: Orientation::Normal,
        level: Level::Screen,
    }
}

fn sleepy(ms: u64) -> Arc<FnDecoder> {
    FnDecoder::new(4, move |_, _| {
        std::thread::sleep(Duration::from_millis(ms));
        Ok(tiny())
    })
}

struct Rig {
    svc: DecodeService,
    dir: TempDir,
    budget: Arc<MemoryBudget>,
    wakes: Arc<AtomicUsize>,
}

fn rig(cfg: ServiceConfig, decoder: Arc<dyn Decoder>) -> Rig {
    let budget = MemoryBudget::new(64 * 1024 * 1024, 64 * 1024 * 1024);
    rig_with(cfg, decoder, budget)
}

fn rig_with(cfg: ServiceConfig, decoder: Arc<dyn Decoder>, budget: Arc<MemoryBudget>) -> Rig {
    rig_spawn(cfg, decoder, budget, Arc::new(os_spawn))
}

fn rig_spawn(
    cfg: ServiceConfig,
    decoder: Arc<dyn Decoder>,
    budget: Arc<MemoryBudget>,
    spawn: Spawn,
) -> Rig {
    let wakes = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&wakes);
    let waker: Waker = Arc::new(move || {
        w.fetch_add(1, Ordering::SeqCst);
    });
    Rig {
        svc: DecodeService::build(cfg, Arc::clone(&budget), decoder, waker, spawn),
        dir: TempDir::new(),
        budget,
        wakes,
    }
}

fn cfg(workers: usize) -> ServiceConfig {
    ServiceConfig {
        workers,
        watchdog_tick: Duration::from_millis(5),
        ..ServiceConfig::default()
    }
}

impl Rig {
    fn src(&self, name: &str) -> SourceId {
        SourceId::File {
            path: self.dir.write(name, name.as_bytes()),
        }
    }
    fn demand(&self, items: &[(&SourceId, Priority)]) {
        self.demand_gen(0, items);
    }
    fn demand_gen(&self, generation: u64, items: &[(&SourceId, Priority)]) {
        self.svc.set_demand(Demand {
            generation,
            items: items
                .iter()
                .map(|(s, p)| DemandItem {
                    source: (*s).clone(),
                    level: Level::Screen,
                    priority: *p,
                })
                .collect(),
            screen_max_side: 4096,
        });
    }
    /// 결과가 `n`개 모일 때까지 기다린다. 결과를 소비하는 쪽(뷰어)처럼 예약(`hold`)은 바로 놓는다.
    fn collect(&self, n: usize, secs: u64) -> Vec<Outcome> {
        let mut got = Vec::new();
        let end = Instant::now() + Duration::from_secs(secs);
        while got.len() < n && Instant::now() < end {
            got.extend(
                self.svc
                    .poll()
                    .into_iter()
                    .map(|o| Outcome { hold: None, ..o }),
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        got
    }
}

fn wait_until(secs: u64, mut cond: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    cond()
}

fn name_of(o: &Outcome) -> String {
    match &o.source {
        SourceId::File { path } => path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

#[test]
fn decodes_a_real_file_with_the_default_decoder_and_wakes_the_ui() {
    let budget = MemoryBudget::new(64 * 1024 * 1024, 64 * 1024 * 1024);
    let r = rig_with(cfg(2), Arc::new(crate::decode::ImageDecoder), budget);
    let p = r.dir.write("a.png", &png(8, 6));
    let id = SourceId::File { path: p };
    r.demand(&[(&id, Priority::Visible)]);
    let out = r.collect(1, 10);
    assert_eq!(out.len(), 1);
    let img = out[0].result.as_ref().unwrap();
    assert_eq!((img.width, img.height), (8, 6));
    assert_eq!(out[0].level, Level::Screen);
    assert!(out[0].stamp.as_ref().is_some_and(|s| s.len > 0));
    assert!(r.wakes.load(Ordering::SeqCst) >= 1);
    assert!(
        wait_until(2, || r.budget.used(Kind::Inflight) == 0),
        "예약이 풀려야 한다"
    );
}

#[test]
fn failures_come_back_as_outcomes_not_silence() {
    let r = rig(cfg(1), Arc::new(crate::decode::ImageDecoder));
    let missing = SourceId::File {
        path: r.dir.path().join("nope.png"),
    };
    let junk = SourceId::File {
        path: r.dir.write("junk.png", b"not an image"),
    };
    r.demand(&[(&missing, Priority::Visible), (&junk, Priority::Next)]);
    let out = r.collect(2, 10);
    let kinds: Vec<_> = out
        .iter()
        .map(|o| o.result.as_ref().unwrap_err().kind)
        .collect();
    assert_eq!(
        kinds,
        vec![ErrorKind::NotFound, ErrorKind::UnsupportedFormat]
    );
    assert!(out.iter().all(|o| o.stamp.is_none() || o.result.is_err()));
}

#[test]
fn highest_priority_runs_first() {
    let dec = sleepy(5);
    let r = rig(cfg(1), dec.clone());
    let (x, y, z) = (r.src("x_other"), r.src("y_visible"), r.src("z_next"));
    r.demand(&[
        (&x, Priority::Other),
        (&y, Priority::Visible),
        (&z, Priority::Next),
    ]);
    assert_eq!(r.collect(3, 10).len(), 3);
    assert_eq!(dec.started(), vec!["y_visible", "z_next", "x_other"]);
}

#[test]
fn replacing_the_demand_cancels_the_running_job_and_drops_queued_ones() {
    let dec = FnDecoder::new(4, |bytes, opts| {
        if bytes == b"a" {
            // 취소될 때까지 도는 느린 작업(단계 사이 취소 확인).
            let end = Instant::now() + Duration::from_secs(5);
            while Instant::now() < end {
                opts.cancel.check()?;
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        Ok(tiny())
    });
    let r = rig(cfg(1), dec.clone());
    let (a, b, c) = (r.src("a"), r.src("b"), r.src("c"));
    r.demand(&[(&a, Priority::Visible), (&c, Priority::Next)]);
    assert!(wait_until(5, || dec.started().len() == 1));
    r.demand(&[(&b, Priority::Visible)]);
    let out = r.collect(1, 10);
    assert_eq!(out.iter().map(name_of).collect::<Vec<_>>(), vec!["b"]);
    // 작업자가 하나라 a·c의 결과가 있었다면 b보다 먼저 나왔을 것이다. 뒤에 d를 하나 더 시켜 그 뒤로도 없음을 확인한다.
    let d = r.src("d");
    r.demand(&[(&d, Priority::Visible)]);
    assert_eq!(
        r.collect(1, 10).iter().map(name_of).collect::<Vec<_>>(),
        vec!["d"],
        "취소된 a와 낡은 c는 결과가 없다"
    );
    assert_eq!(dec.started(), vec!["a", "b", "d"], "c는 시작도 하지 않는다");
    assert!(wait_until(2, || r.budget.used(Kind::Inflight) == 0));
}

#[test]
fn an_unchanged_demand_does_not_decode_again_but_a_returning_one_does() {
    let dec = sleepy(1);
    let r = rig(cfg(1), dec.clone());
    let (a, b) = (r.src("a"), r.src("b"));
    r.demand(&[(&a, Priority::Visible)]);
    assert_eq!(r.collect(1, 10).len(), 1);
    // 같은 요구를 다시 해도 a는 다시 하지 않는다. a가 더 높은 우선순위라 다시 했다면 b보다 먼저 시작했을 것이다.
    r.demand(&[(&a, Priority::Visible)]);
    r.demand(&[(&a, Priority::Visible), (&b, Priority::Other)]);
    assert_eq!(
        r.collect(1, 10).iter().map(name_of).collect::<Vec<_>>(),
        vec!["b"]
    );
    assert_eq!(dec.started(), vec!["a", "b"]);
    // a가 빠졌다가 돌아오면 다시 한다.
    r.demand(&[(&b, Priority::Visible)]);
    r.demand(&[(&a, Priority::Visible), (&b, Priority::Other)]);
    assert_eq!(
        r.collect(1, 10).iter().map(name_of).collect::<Vec<_>>(),
        vec!["a"]
    );
    assert_eq!(dec.started(), vec!["a", "b", "a"]);
}

#[test]
fn passes_level_and_screen_limit_to_the_decoder() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = Arc::clone(&seen);
    let dec = FnDecoder::new(4, move |_, o| {
        s.lock()
            .unwrap()
            .push((o.level, o.screen_max_side, o.limits.decode_timeout()));
        Ok(tiny())
    });
    let r = rig(cfg(1), dec);
    let a = r.src("a");
    r.demand(&[(&a, Priority::Visible)]);
    assert_eq!(r.collect(1, 10).len(), 1);
    assert_eq!(
        *seen.lock().unwrap(),
        vec![(Level::Screen, 4096, Duration::from_secs(10))]
    );
}

#[test]
fn a_job_over_the_time_limit_reports_timeout_and_the_service_keeps_working() {
    // slow는 문이 열릴 때까지 끝나지 않는다. 그래도 시간 초과와 뒤 작업 결과가 나오면 "끝나기를 기다리지 않는다"는 증명이다.
    let (open, gate) = Gate::new();
    let dec = FnDecoder::new(4, move |bytes, _| {
        if bytes == b"slow" {
            gate.wait();
        }
        Ok(tiny())
    });
    let mut c = cfg(1);
    c.limits = Limits::default().lower_decode_timeout(Duration::from_millis(80));
    let r = rig(c, dec);
    let (slow, fast) = (r.src("slow"), r.src("fast"));
    r.demand(&[(&slow, Priority::Visible), (&fast, Priority::Next)]);
    let out = r.collect(2, 10);
    let find = |n: &str| {
        out.iter()
            .find(|o| name_of(o) == n)
            .map(|o| o.result.clone())
    };
    assert_eq!(find("slow").unwrap().unwrap_err().kind, ErrorKind::Timeout);
    assert!(
        find("fast").unwrap().is_ok(),
        "워커가 하나여도 교체 워커가 이어서 처리한다"
    );
    assert_eq!(r.svc.stuck_workers(), 1, "slow는 아직 문에 걸려 있다");
    // 문을 열면 늦게 끝난 낡은 결과는 버려지고 멈춘 워커 수가 돌아온다.
    open.send(()).unwrap();
    assert!(wait_until(5, || r.svc.stuck_workers() == 0));
    assert!(r.svc.poll().is_empty());
    assert!(wait_until(2, || r.budget.used(Kind::Inflight) == 0));
}

#[test]
fn more_than_two_stuck_workers_makes_the_service_refuse_new_decodes() {
    let (open, gate) = Gate::new();
    let dec = FnDecoder::new(4, move |bytes, _| {
        if bytes.starts_with(b"stuck") {
            gate.wait();
        }
        Ok(tiny())
    });
    let mut c = cfg(1);
    c.limits = Limits::default().lower_decode_timeout(Duration::from_millis(60));
    let r = rig(c, dec);
    let s: Vec<_> = ["stuck1", "stuck2", "stuck3"]
        .iter()
        .map(|n| r.src(n))
        .collect();
    let ok = r.src("ok");
    r.demand(&[
        (&s[0], Priority::Visible),
        (&s[1], Priority::Visible),
        (&s[2], Priority::Visible),
        (&ok, Priority::Other),
    ]);
    let out = r.collect(4, 10);
    assert_eq!(out.len(), 4);
    for o in &out {
        let kind = o.result.as_ref().unwrap_err().kind;
        assert_eq!(
            kind,
            if name_of(o) == "ok" {
                ErrorKind::Busy
            } else {
                ErrorKind::Timeout
            },
            "{}",
            name_of(o)
        );
    }
    drop(open);
}

#[test]
fn a_panicking_decoder_fails_only_that_file() {
    let dec = FnDecoder::new(4, |bytes, _| {
        if bytes == b"boom" {
            let v: Vec<u8> = Vec::new();
            let i = bytes.len();
            return Ok(DecodedImage {
                color: ColorInfo {
                    icc: Some(vec![v[i]].into()),
                    ..ColorInfo::default()
                },
                ..tiny()
            });
        }
        Ok(tiny())
    });
    let r = rig(cfg(1), dec);
    let (boom, ok) = (r.src("boom"), r.src("ok"));
    r.demand(&[(&boom, Priority::Visible), (&ok, Priority::Next)]);
    let out = r.collect(2, 10);
    let find = |n: &str| {
        out.iter()
            .find(|o| name_of(o) == n)
            .map(|o| o.result.clone())
    };
    assert_eq!(find("boom").unwrap().unwrap_err().kind, ErrorKind::Internal);
    assert!(find("ok").unwrap().is_ok());
    // 패닉 뒤에도 같은 워커로 새 요구를 처리한다.
    let again = r.src("again");
    r.demand(&[(&again, Priority::Visible)]);
    assert!(r.collect(1, 10)[0].result.is_ok());
}

#[test]
fn memory_budget_reservation_failure_is_an_out_of_memory_error() {
    let budget = MemoryBudget::new(1024 * 1024, 100); // 진행 중 예약 100바이트뿐
    let r = rig_with(cfg(1), Arc::new(crate::decode::ImageDecoder), budget);
    let id = SourceId::File {
        path: r.dir.write("a.png", &png(16, 16)),
    };
    r.demand(&[(&id, Priority::Visible)]);
    let out = r.collect(1, 10);
    assert_eq!(
        out[0].result.as_ref().unwrap_err().kind,
        ErrorKind::OutOfMemory
    );
    assert_eq!(r.budget.used(Kind::Inflight), 0);
}

#[test]
fn workers_wait_for_reservations_held_by_others_instead_of_failing() {
    let running = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let (ru, pk) = (Arc::clone(&running), Arc::clone(&peak));
    let dec = FnDecoder::new(1000, move |_, _| {
        let now = ru.fetch_add(1, Ordering::SeqCst) + 1;
        pk.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(40));
        ru.fetch_sub(1, Ordering::SeqCst);
        Ok(tiny())
    });
    let budget = MemoryBudget::new(1024 * 1024, 1500); // 1000바이트짜리 작업은 동시에 하나만
    let r = rig_with(cfg(2), dec, budget);
    let (a, b, c) = (r.src("a"), r.src("b"), r.src("c"));
    r.demand(&[
        (&a, Priority::Visible),
        (&b, Priority::Visible),
        (&c, Priority::Visible),
    ]);
    let out = r.collect(3, 10);
    assert!(out.iter().all(|o| o.result.is_ok()), "{out:?}");
    assert_eq!(peak.load(Ordering::SeqCst), 1);
}

/// 한도 1000에서 파일 `file_len` 바이트 + 변환 `native` 바이트를 한 번에 예약하는 서비스.
fn tight_rig(workers: usize, native: u64, decode: DecodeFn) -> (Rig, Arc<MemoryBudget>) {
    let budget = MemoryBudget::new(1024 * 1024, 1000);
    let mut c = cfg(workers);
    c.limits = c
        .limits
        .lower_max_inflight_bytes(1000)
        .lower_decode_timeout(Duration::from_secs(3));
    let dec = Arc::new(FnDecoder {
        f: decode,
        native_bytes: native,
        started: Mutex::new(Vec::new()),
        probed: Mutex::new(Vec::new()),
        probe_delay: Duration::from_millis(100),
    });
    (rig_with(c, dec, Arc::clone(&budget)), budget)
}

#[test]
fn file_plus_transform_over_the_limit_fails_at_once_instead_of_waiting() {
    // 파일 500 + 변환 600 = 1100 > 1000: 각각은 들어가도 합이 안 된다. 기다려도 풀릴 일이 없다.
    let (r, budget) = tight_rig(1, 600, Box::new(|_, _| Ok(tiny())));
    let id = SourceId::File {
        path: r.dir.write("big.bin", &[7u8; 500]),
    };
    let t = Instant::now();
    r.demand(&[(&id, Priority::Visible)]);
    let out = r.collect(1, 10);
    let e = out[0].result.as_ref().unwrap_err();
    assert_eq!(e.kind, ErrorKind::OutOfMemory, "{e}");
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert_eq!(budget.used(Kind::Inflight), 0);
}

#[test]
fn two_big_jobs_never_hold_file_bytes_while_waiting_for_each_other() {
    // 파일 400 + 변환 400 = 800이 한 작업의 몫. 둘이 파일 400씩 쥔 채 서로 변환을 기다리면 교착(10초 시간 초과)이다.
    let peak = Arc::new(AtomicUsize::new(0));
    let running = Arc::new(AtomicUsize::new(0));
    let budget_cell: Arc<Mutex<Option<Arc<MemoryBudget>>>> = Arc::new(Mutex::new(None));
    let (pk, ru, bc) = (
        Arc::clone(&peak),
        Arc::clone(&running),
        Arc::clone(&budget_cell),
    );
    let (r, budget) = tight_rig(
        2,
        400,
        Box::new(move |_, _| {
            let now = ru.fetch_add(1, Ordering::SeqCst) + 1;
            let used = bc
                .lock()
                .unwrap()
                .as_ref()
                .map_or(0, |b| b.used(Kind::Inflight));
            pk.fetch_max(usize::try_from(used).unwrap(), Ordering::SeqCst);
            assert_eq!(now, 1, "둘이 동시에 디코드하면 합이 한도를 넘는다");
            std::thread::sleep(Duration::from_millis(30));
            ru.fetch_sub(1, Ordering::SeqCst);
            Ok(tiny())
        }),
    );
    *budget_cell.lock().unwrap() = Some(Arc::clone(&budget));
    let a = SourceId::File {
        path: r.dir.write("a.bin", &[1u8; 400]),
    };
    let b = SourceId::File {
        path: r.dir.write("b.bin", &[2u8; 400]),
    };
    let t = Instant::now();
    r.demand(&[(&a, Priority::Visible), (&b, Priority::Next)]);
    let out = r.collect(2, 10);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|o| o.result.is_ok()), "{out:?}");
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    assert_eq!(
        peak.load(Ordering::SeqCst),
        800,
        "디코드 중 예약은 파일+변환 한 몫(800)이고 한도(1000)를 넘지 않는다"
    );
    assert_eq!(budget.used(Kind::Inflight), 0);
}

#[test]
fn a_big_file_waiting_for_memory_holds_only_the_header_never_the_file() {
    // 파일 300,000 + 변환 600,000 = 900,000 ≤ 한도 1,000,000이지만 남이 500,000을 쥐고 있어 지금은 못 들어간다.
    let dec = FnDecoder::new(600_000, |_, _| Ok(tiny()));
    let budget = MemoryBudget::new(1024 * 1024, 1_000_000);
    let r = rig_with(
        cfg(1),
        Arc::clone(&dec) as Arc<dyn Decoder>,
        Arc::clone(&budget),
    );
    let hold = budget.try_reserve(Kind::Inflight, 500_000).unwrap();
    let id = SourceId::File {
        path: r.dir.write("big.bin", &vec![b'x'; 300_000]),
    };
    r.demand(&[(&id, Priority::Visible)]);
    assert!(
        wait_until(5, || !dec.probed.lock().unwrap().is_empty()),
        "머리 분석까지는 간다"
    );
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(
        *dec.probed.lock().unwrap(),
        vec![HEADER_PEEK],
        "기다리기 전에 읽은 것은 머리뿐이다"
    );
    assert!(dec.started().is_empty(), "예약을 못 얻어 디코드 전");
    assert_eq!(
        budget.used(Kind::Inflight),
        500_000,
        "파일 몫도 아직 잡지 않았다"
    );
    drop(hold);
    let out = r.collect(1, 10);
    assert!(out[0].result.is_ok(), "{out:?}");
    assert_eq!(
        dec.started().first().map(String::len),
        Some(300_000),
        "디코드에는 파일 전체"
    );
}

#[test]
fn a_header_that_does_not_fit_the_peek_falls_back_to_reading_the_whole_file_first() {
    // 머리 분석이 앞 64 KiB로는 못 끝나는 파일(큰 메타데이터가 먼저 오는 JPEG 등): 전체를 읽고 다시 본다.
    struct NeedsWhole(Arc<FnDecoder>);
    impl Decoder for NeedsWhole {
        fn probe(&self, bytes: &[u8], limits: &Limits) -> Result<ImageInfo, ViewerError> {
            if bytes.len() <= HEADER_PEEK {
                return Err(ViewerError::new(ErrorKind::Corrupt, "truncated"));
            }
            self.0.probe(bytes, limits)
        }
        fn decode(&self, bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
            self.0.decode(bytes, opts)
        }
    }
    let inner = FnDecoder::new(10, |_, _| Ok(tiny()));
    let r = rig(cfg(1), Arc::new(NeedsWhole(Arc::clone(&inner))));
    let id = SourceId::File {
        path: r.dir.write("big.bin", &vec![b'x'; 200_000]),
    };
    r.demand(&[(&id, Priority::Visible)]);
    let out = r.collect(1, 10);
    assert!(out[0].result.is_ok(), "{out:?}");
    assert_eq!(*inner.probed.lock().unwrap(), vec![200_000]);
    // 머리가 정말 깨진 작은 파일은 그대로 오류다.
    let small = SourceId::File {
        path: r.dir.write("small.bin", &[b'x'; 100]),
    };
    r.demand(&[(&small, Priority::Visible)]);
    let out = r.collect(1, 10);
    assert_eq!(out[0].result.as_ref().unwrap_err().kind, ErrorKind::Corrupt);
}

#[test]
fn the_inflight_reservation_travels_with_the_outcome_until_it_is_consumed() {
    let r = rig(cfg(1), FnDecoder::new(4, |_, _| Ok(tiny())));
    let id = r.src("a");
    r.demand(&[(&id, Priority::Visible)]);
    let mut out = Vec::new();
    assert!(wait_until(10, || {
        out.extend(r.svc.poll());
        !out.is_empty()
    }));
    assert!(out[0].result.is_ok());
    // 결과가 캐시에 들어가기 전에 예약이 풀리면 그 틈에 다음 디코드가 같은 몫을 또 잡는다.
    assert_eq!(
        r.budget.used(Kind::Inflight),
        1 + 4,
        "파일 1 + 변환 4가 결과에 실려 있다"
    );
    drop(out);
    assert_eq!(r.budget.used(Kind::Inflight), 0, "결과를 다 쓰면 풀린다");
}

#[test]
fn dropping_the_service_with_a_running_job_does_not_hang() {
    let dec = FnDecoder::new(4, |_, opts| {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            opts.cancel.check()?;
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(tiny())
    });
    let r = rig(cfg(2), dec.clone());
    let a = r.src("a");
    r.demand(&[(&a, Priority::Visible)]);
    assert!(wait_until(5, || !dec.started().is_empty()));
    let t = Instant::now();
    drop(r.svc);
    assert!(t.elapsed() < Duration::from_secs(1));
}

#[test]
fn default_config_uses_the_documented_worker_count_and_stack() {
    let c = ServiceConfig::default();
    assert!((1..=4).contains(&c.workers));
    assert_eq!(c.stack_bytes, 16 * 1024 * 1024);
    assert_eq!(c.limits.decode_timeout(), Duration::from_secs(10));
    assert_eq!(c.max_stuck, 2);
}

#[test]
fn an_item_requested_again_while_its_timed_out_job_is_still_running_is_not_stranded() {
    // 첫 디코드는 문에서 멈춰 시간 초과가 난다. 그 작업이 아직 달리는 동안 같은 항목을 다시 요청하고,
    // 그 뒤에 작업이 끝나 물러날 때 대기 중인 작업자를 깨우지 않으면 새 요청은 영영 처리되지 않는다.
    let (open, gate) = Gate::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let c2 = Arc::clone(&calls);
    let dec = FnDecoder::new(4, move |_, _| {
        if c2.fetch_add(1, Ordering::SeqCst) == 0 {
            gate.wait();
        }
        Ok(tiny())
    });
    let mut c = cfg(1);
    c.limits = Limits::default().lower_decode_timeout(Duration::from_millis(60));
    let r = rig(c, dec);
    let a = r.src("a");
    r.demand(&[(&a, Priority::Visible)]);
    let first = r.collect(1, 10);
    assert_eq!(
        first[0].result.as_ref().unwrap_err().kind,
        ErrorKind::Timeout
    );
    r.demand(&[]);
    r.demand(&[(&a, Priority::Visible)]);
    open.send(()).unwrap();
    let again = r.collect(1, 5);
    assert_eq!(again.len(), 1, "다시 요청한 항목의 결과가 와야 한다");
    assert!(again[0].result.is_ok());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

/// 처음 `allowed`번만 스레드를 만들고 그 뒤는 실패하는 생성 함수(자원 고갈 흉내).
fn failing_spawn(allowed: usize) -> Spawn {
    let made = Arc::new(AtomicUsize::new(0));
    Arc::new(move |name, stack, f| {
        if made.fetch_add(1, Ordering::SeqCst) < allowed {
            os_spawn(name, stack, f)
        } else {
            Err(io::Error::other("no threads left"))
        }
    })
}

fn budget() -> Arc<MemoryBudget> {
    MemoryBudget::new(64 * 1024 * 1024, 64 * 1024 * 1024)
}

#[test]
fn when_no_worker_thread_can_be_made_a_request_fails_with_internal_instead_of_loading_forever() {
    let r = rig_spawn(cfg(2), sleepy(1), budget(), failing_spawn(0));
    assert_eq!(r.svc.inner.lock().workers, 0);
    let a = r.src("a");
    r.demand(&[(&a, Priority::Visible)]);
    let out = r.collect(1, 5);
    assert_eq!(out.len(), 1, "영구 로딩 금지");
    assert_eq!(
        out[0].result.as_ref().unwrap_err().kind,
        ErrorKind::Internal
    );
    assert!(
        r.wakes.load(Ordering::SeqCst) >= 1,
        "UI를 깨워야 오류가 보인다"
    );
}

#[test]
fn a_failed_replacement_worker_lowers_the_count_and_the_last_loss_fails_pending_items() {
    // 만들 수 있는 스레드는 작업자 1 + 감시 1뿐이다. 시간 초과로 작업자가 버려지면 교체는 만들 수 없다.
    let (open, gate) = Gate::new();
    let dec = FnDecoder::new(4, move |bytes, _| {
        if bytes == b"slow" {
            gate.wait();
        }
        Ok(tiny())
    });
    let mut c = cfg(1);
    c.limits = Limits::default().lower_decode_timeout(Duration::from_millis(60));
    let r = rig_spawn(c, dec, budget(), failing_spawn(2));
    assert_eq!(r.svc.inner.lock().workers, 1);
    let (slow, next) = (r.src("slow"), r.src("next"));
    r.demand(&[(&slow, Priority::Visible), (&next, Priority::Next)]);
    let out = r.collect(2, 10);
    let kind_of = |n: &str| {
        out.iter()
            .find(|o| name_of(o) == n)
            .map(|o| o.result.as_ref().unwrap_err().kind)
    };
    assert_eq!(kind_of("slow"), Some(ErrorKind::Timeout));
    assert_eq!(kind_of("next"), Some(ErrorKind::Internal), "{out:?}");
    assert_eq!(r.svc.inner.lock().workers, 0, "교체 실패가 기록된다");
    // 이후 새 요청도 영구 로딩이 아니라 바로 오류다.
    let later = r.src("later");
    r.demand(&[(&later, Priority::Visible)]);
    let out = r.collect(1, 5);
    assert_eq!(
        out[0].result.as_ref().unwrap_err().kind,
        ErrorKind::Internal
    );
    drop(open);
}

#[test]
fn without_a_watchdog_decodes_are_refused_because_the_time_limit_cannot_be_kept() {
    let r = rig_spawn(cfg(1), sleepy(1), budget(), failing_spawn(1)); // 작업자는 만들고 감시는 실패
    assert_eq!(r.svc.inner.lock().workers, 1);
    let a = r.src("a");
    r.demand(&[(&a, Priority::Visible)]);
    let out = r.collect(1, 5);
    assert_eq!(
        out[0].result.as_ref().unwrap_err().kind,
        ErrorKind::Internal
    );
}

#[test]
fn a_cancelled_job_that_still_succeeds_is_dropped_and_the_item_can_be_asked_for_again() {
    // a는 취소돼도 취소를 확인하지 않고 성공으로 끝나는 디코더(마지막 단계에서 취소된 경우)다.
    let (open, gate) = Gate::new();
    let first_a = Arc::new(AtomicUsize::new(0));
    let dec = FnDecoder::new(4, move |bytes, _| {
        if bytes == b"a" && first_a.fetch_add(1, Ordering::SeqCst) == 0 {
            gate.wait();
        }
        Ok(tiny())
    });
    let r = rig(cfg(1), dec.clone());
    let (a, b) = (r.src("a"), r.src("b"));
    r.demand(&[(&a, Priority::Visible)]);
    assert!(wait_until(5, || dec.started().len() == 1));
    r.demand(&[(&b, Priority::Visible)]); // a를 취소한다
    open.send(()).unwrap();
    assert_eq!(
        r.collect(1, 10).iter().map(name_of).collect::<Vec<_>>(),
        vec!["b"]
    );
    // a가 끝난 것으로 남아 있지 않다: 다시 요구하면 다시 디코드한다.
    r.demand(&[(&a, Priority::Visible), (&b, Priority::Other)]);
    assert_eq!(
        r.collect(1, 10).iter().map(name_of).collect::<Vec<_>>(),
        vec!["a"]
    );
    assert_eq!(dec.started(), vec!["a", "b", "a"]);
}

#[test]
fn a_new_generation_decodes_the_same_item_again_in_one_call_and_the_same_generation_does_not() {
    let dec = sleepy(1);
    let r = rig(cfg(1), dec.clone());
    let (a, b) = (r.src("a"), r.src("b"));
    r.demand_gen(1, &[(&a, Priority::Visible)]);
    assert_eq!(r.collect(1, 10).len(), 1);
    // 같은 세대: 다시 하지 않는다(b가 낮은 우선순위라 a를 다시 했다면 b보다 먼저 시작한다).
    r.demand_gen(1, &[(&a, Priority::Visible), (&b, Priority::Other)]);
    assert_eq!(
        r.collect(1, 10).iter().map(name_of).collect::<Vec<_>>(),
        vec!["b"]
    );
    // 새 세대: 같은 항목도 한 번의 호출로 다시 한다.
    r.demand_gen(2, &[(&a, Priority::Visible)]);
    assert_eq!(
        r.collect(1, 10).iter().map(name_of).collect::<Vec<_>>(),
        vec!["a"]
    );
    assert_eq!(dec.started(), vec!["a", "b", "a"]);
}

#[test]
fn a_new_generation_cancels_the_running_decode_and_only_the_fresh_result_is_delivered() {
    let (open, gate) = Gate::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let c2 = Arc::clone(&calls);
    let dec = FnDecoder::new(4, move |_, _| {
        if c2.fetch_add(1, Ordering::SeqCst) == 0 {
            gate.wait(); // 낡은 파일을 읽는 첫 디코드
        }
        Ok(tiny())
    });
    let r = rig(cfg(1), dec.clone());
    let a = r.src("a");
    r.demand_gen(1, &[(&a, Priority::Visible)]);
    assert!(wait_until(5, || dec.started().len() == 1));
    r.demand_gen(2, &[(&a, Priority::Visible)]);
    open.send(()).unwrap();
    let out = r.collect(1, 10);
    assert_eq!(out.len(), 1);
    assert!(out[0].result.is_ok());
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "낡은 결과를 내지 않고 다시 디코드했다"
    );
    let d = r.src("d");
    r.demand_gen(2, &[(&d, Priority::Visible)]);
    assert_eq!(
        r.collect(1, 10).iter().map(name_of).collect::<Vec<_>>(),
        vec!["d"]
    );
}

#[test]
fn decodes_images_inside_zip_and_7z_archives_through_the_service() {
    use crate::archive::testgen::{self as mk, Z};
    use crate::archive::{ArchiveCollection, NameEncoding};
    use crate::collection::Collection;
    let r = rig(cfg(2), Arc::new(crate::decode::ImageDecoder));
    let (red, blue) = (png(8, 6), png(5, 9));
    let zip = r.dir.write(
        "book.cbz",
        &mk::zip(&[Z::new("a.png", &red), Z::new("b.png", &blue)]),
    );
    let sz = r.dir.write(
        "book.cb7",
        &mk::sevenz(
            &[("a.png", red.as_slice()), ("b.png", blue.as_slice())],
            true,
        ),
    );
    for path in [zip, sz] {
        let c =
            ArchiveCollection::open(&path, NameEncoding::Auto, &CancelToken::default()).unwrap();
        let mut entries = c.entries().to_vec();
        entries.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        let ids: Vec<SourceId> = entries.iter().map(|e| e.id.clone()).collect();
        r.demand(&[(&ids[0], Priority::Visible), (&ids[1], Priority::Next)]);
        let got = r.collect(2, 10);
        assert_eq!(got.len(), 2, "{path:?}");
        for o in got {
            let img = o.result.unwrap();
            let want = if o.source == ids[0] { (8, 6) } else { (5, 9) };
            assert_eq!((img.source_width, img.source_height), want, "{path:?}");
            // 서비스가 돌려주는 지문이 목록의 지문과 같아 캐시 키가 어긋나지 않는다.
            let e = entries.iter().find(|e| e.id == o.source).unwrap();
            assert_eq!(o.stamp.as_ref(), Some(&e.stamp));
        }
        r.svc.set_demand(Demand::default());
    }
}

#[test]
fn an_archive_entry_that_cannot_be_opened_ends_as_an_error_not_a_hang() {
    use crate::archive::testgen::{self as mk, Z};
    use crate::archive::{ArchiveCollection, NameEncoding};
    use crate::collection::Collection;
    let r = rig(cfg(1), Arc::new(crate::decode::ImageDecoder));
    let enc = r.dir.write(
        "locked.zip",
        &mk::zip(&[Z {
            flags: 1,
            ..Z::new("s.png", b"cipher")
        }]),
    );
    let c = ArchiveCollection::open(&enc, NameEncoding::Auto, &CancelToken::default()).unwrap();
    let id = c.entries()[0].id.clone();
    r.demand(&[(&id, Priority::Visible)]);
    let got = r.collect(1, 10);
    assert_eq!(
        got[0].result.as_ref().unwrap_err().kind,
        ErrorKind::EncryptedArchive
    );
}

/// JPEG XR 시험 파일(기능이 꺼진 빌드는 없다).
#[cfg(feature = "jxr")]
fn jxr_sample() -> Option<(&'static str, Vec<u8>, (u32, u32))> {
    use jxr::{ChannelLayout, EncodeRequest, PixelFormat, SourceImage, SourceSamples};
    let px: Vec<u8> = (0..16 * 16 * 3).map(|i| i as u8).collect();
    let img = SourceImage::new(
        16,
        16,
        PixelFormat::U8(ChannelLayout::Rgb),
        SourceSamples::U8(&px),
    )
    .ok()?;
    Some((
        "f.jxr",
        jxr::encode(&img, &EncodeRequest::lossless()).ok()?,
        (16, 16),
    ))
}

#[cfg(not(feature = "jxr"))]
fn jxr_sample() -> Option<(&'static str, Vec<u8>, (u32, u32))> {
    None
}

#[test]
fn m9b_formats_decode_through_the_service_with_thumbnails_and_release_the_reservation() {
    use crate::decode::testgen_m9b::*;
    use crate::decode::testvec::*;
    let budget = MemoryBudget::new(64 * 1024 * 1024, 64 * 1024 * 1024);
    let r = rig_with(cfg(2), Arc::new(crate::decode::ImageDecoder), budget);
    let psd = psd_bytes(&PsdSpec::new(
        3,
        8,
        3,
        6,
        4,
        planes8(6, 4, 3, |c, x, y| (c as u32 * 40 + x + y) as u8),
    ));
    let files: Vec<(&str, Vec<u8>, (u32, u32))> = [
        ("a.psd", psd, (6, 4)),
        ("b.j2k", J2K_RGB_8X4.to_vec(), (8, 4)),
        ("c.jp2", JP2_RGBA_8X4.to_vec(), (8, 4)),
        ("d.jxl", JXL_RGB_8X4.to_vec(), (8, 4)),
        ("e.jxl", JXL_RGB_CONTAINER_8X4.to_vec(), (8, 4)),
    ]
    .into_iter()
    .chain(jxr_sample())
    .collect();
    let dir = crate::testutil::TempDir::new();
    let ids: Vec<SourceId> = files
        .iter()
        .map(|(n, b, _)| SourceId::File {
            path: dir.write(n, b),
        })
        .collect();
    let items: Vec<(&SourceId, Priority)> = ids.iter().map(|i| (i, Priority::Visible)).collect();
    r.demand(&items);
    let out = r.collect(files.len(), 20);
    assert_eq!(out.len(), files.len());
    for o in &out {
        let name = name_of(o);
        let (_, _, want) = files.iter().find(|(n, _, _)| *n == name).unwrap();
        let img = o.result.as_ref().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((img.width, img.height), *want, "{name}");
        assert!(crate::thumb::make_thumb(img, 8).is_ok(), "{name}");
    }
    assert!(
        wait_until(2, || r.budget.used(Kind::Inflight) == 0),
        "디코드가 끝나면 진행 중 예약이 0"
    );
}

#[test]
fn m9a_formats_decode_through_the_service_and_a_tiff_with_its_ifd_past_the_header_peek_opens() {
    use crate::decode::testgen::*;
    use crate::testutil::{encode, gradient};
    use image::{DynamicImage, ImageFormat};
    let budget = MemoryBudget::new(64 * 1024 * 1024, 64 * 1024 * 1024);
    let r = rig_with(cfg(2), Arc::new(crate::decode::ImageDecoder), budget);
    // image 인코더의 TIFF는 그림 데이터 뒤에 IFD를 둔다: 300x300 RGB는 머리 64 KiB 안에 IFD가 없다.
    let big_tiff = encode(
        &DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(gradient(300, 300, 255)).to_rgb8()),
        ImageFormat::Tiff,
    );
    assert!(big_tiff.len() > HEADER_PEEK);
    let exr = encode(
        &DynamicImage::ImageRgb32F(image::Rgb32FImage::from_pixel(16, 8, image::Rgb([1.0; 3]))),
        ImageFormat::OpenExr,
    );
    let hdr = encode(
        &DynamicImage::ImageRgb32F(image::Rgb32FImage::from_pixel(16, 8, image::Rgb([1.0; 3]))),
        ImageFormat::Hdr,
    );
    let mut tga = tga_header(2, 3, 2, 24, 0x20);
    tga.extend_from_slice(&[9; 18]);
    tga.extend_from_slice(TGA_FOOTER);
    let mut dds = dds_header(&DdsHdr {
        w: 8,
        h: 8,
        fourcc: Some(b"DXT1"),
        ..DdsHdr::default()
    });
    dds.extend(std::iter::repeat_n(bc1_solid(0xF800), 4).flatten());
    let pcx = pcx_bytes(&PcxSpec {
        w: 4,
        h: 2,
        bpp: 8,
        planes: 3,
        bytes_per_line: 4,
        version: 5,
        header_palette: [0; 48],
        data: pcx_rle(&[7; 24]),
        palette256: None,
    });
    let files: Vec<(&str, Vec<u8>, (u32, u32))> = vec![
        ("a.tif", big_tiff, (300, 300)),
        ("b.exr", exr, (16, 8)),
        ("c.hdr", hdr, (16, 8)),
        ("d.tga", tga, (3, 2)),
        ("e.dds", dds, (8, 8)),
        ("f.pcx", pcx, (4, 2)),
        (
            "g.qoi",
            encode(
                &DynamicImage::ImageRgba8(gradient(5, 4, 255)),
                ImageFormat::Qoi,
            ),
            (5, 4),
        ),
        (
            "h.ico",
            encode(
                &DynamicImage::ImageRgba8(gradient(32, 32, 255)),
                ImageFormat::Ico,
            ),
            (32, 32),
        ),
        ("i.png", cgbi_png(2, 2, 6, &[[1, 2, 3, 255]; 4]), (2, 2)),
    ];
    let dir = crate::testutil::TempDir::new();
    let ids: Vec<SourceId> = files
        .iter()
        .map(|(n, b, _)| SourceId::File {
            path: dir.write(n, b),
        })
        .collect();
    let items: Vec<(&SourceId, Priority)> = ids.iter().map(|i| (i, Priority::Visible)).collect();
    r.demand(&items);
    let out = r.collect(files.len(), 20);
    assert_eq!(out.len(), files.len());
    for o in &out {
        let name = name_of(o);
        let (_, _, want) = files.iter().find(|(n, _, _)| *n == name).unwrap();
        let img = o.result.as_ref().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((img.width, img.height), *want, "{name}");
        if name.ends_with(".exr") || name.ends_with(".hdr") {
            // 장면값 1.0이 어두운 얼룩이나 탄 흰색이 아니라 밝은 회백색으로 나온다.
            let p = img.still().and_then(|p| p.rgba8_at(3, 3)).unwrap();
            assert!((235..=250).contains(&p[0]), "{name}: {p:?}");
            // 썸네일도 같은 8비트 결과에서 만들어진다.
            assert!(crate::thumb::make_thumb(img, 8).is_ok(), "{name}");
        }
    }
    assert!(
        wait_until(2, || r.budget.used(Kind::Inflight) == 0),
        "디코드가 끝나면 진행 중 예약이 0"
    );
}

// ---- ISO-3: 격리 선택·시한 연결(D-185) ----------------------------------------------------------------------

#[test]
fn isolation_defaults_follow_the_features_and_direct_decoding_stays_in_process() {
    // 직접 호출·자식 자신·기존 시험은 같은 프로세스에서 푼다.
    assert!(matches!(
        DecodeOptions::default().isolation,
        Isolation::InProcess
    ));
    assert!(DecodeOptions::default().deadline.is_none());
    // 서비스(주 디코드·썸네일이 `ServiceConfig::default()`를 바탕으로 한다)는 기능을 켠 빌드에서 자기 실행 파일을 자식으로 쓴다.
    let isolation = ServiceConfig::default().isolation;
    assert_eq!(
        !matches!(isolation, Isolation::InProcess),
        cfg!(any(feature = "svg", feature = "avif"))
    );
    #[cfg(any(feature = "svg", feature = "avif"))]
    if let Isolation::Worker(cmd) = isolation {
        assert_eq!(Some(cmd.exe.clone()), std::env::current_exe().ok());
        assert_eq!(cmd.args, vec![std::ffi::OsString::from("--decode-worker")]);
    }
}

#[test]
fn the_isolate_margin_is_a_tenth_of_the_limit_capped_at_a_second() {
    assert_eq!(
        isolate_margin(Duration::from_secs(10)),
        Duration::from_secs(1)
    );
    assert_eq!(
        isolate_margin(Duration::from_secs(2)),
        Duration::from_millis(200)
    );
    assert_eq!(
        isolate_margin(Duration::from_secs(600)),
        Duration::from_secs(1)
    );
    assert_eq!(isolate_margin(Duration::ZERO), Duration::ZERO);
}

#[test]
fn the_service_hands_the_decoder_its_isolation_and_a_deadline_before_the_watchdog_limit() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s2 = Arc::clone(&seen);
    let dec = FnDecoder::new(4, move |_, opts| {
        // 작업이 시작된 뒤에 부른다: 감시자의 기준(`started`)은 지금보다 이르다.
        s2.lock()
            .unwrap()
            .push((opts.deadline, opts.isolation.clone(), Instant::now()));
        Ok(tiny())
    });
    let mut c = cfg(1);
    c.limits = c.limits.lower_decode_timeout(Duration::from_secs(5));
    let limit = c.limits.decode_timeout();
    let r = rig(c, dec);
    let before = Instant::now();
    let a = r.src("a");
    r.demand(&[(&a, Priority::Visible)]);
    assert_eq!(r.collect(1, 10).len(), 1);
    let seen = seen.lock().unwrap();
    let (deadline, isolation, now) = seen.first().expect("decoded once").clone();
    let deadline = deadline.expect("the service sets a deadline");
    let margin = isolate_margin(limit);
    // 시작 시각(`before` 이후, 디코더 호출 `now` 이전) + 한도 − 여유보다 늦을 수 없고, `before` 기준보다 이를 수도 없다.
    assert!(deadline <= now + limit - margin, "too late");
    assert!(deadline >= before + limit - margin, "too early");
    #[cfg(any(feature = "svg", feature = "avif"))]
    assert!(matches!(isolation, Isolation::Worker(_)));
    #[cfg(not(any(feature = "svg", feature = "avif")))]
    assert!(matches!(isolation, Isolation::InProcess));
}
