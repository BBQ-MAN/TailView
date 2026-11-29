//! 폴더 넘김 × 실제 `DecodeService`(가짜 디코더): 프리페치 적중·취소·메모리 상한. 잠들지 않고 `Gate`와 채널로
//! 순서를 정한다(깨우기 채널을 기다릴 때의 10초 시한은 실패했을 때 멈추지 않으려는 안전 시한일 뿐).

use super::*;
use crate::cache::{CacheKey, Kind};
use crate::cancel::CancelToken;
use crate::collection::{FolderCollection, ScanOptions};
use crate::decode::{DecodeOptions, Decoder, Format, ImageInfo};
use crate::limits::Limits;
use crate::pixels::{ColorInfo, Frames, PixelBuffer, PixelFormat};
use crate::service::{DecodeService, Priority, ServiceConfig, Waker};
use crate::testutil::{Gate, TempDir};
use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MIB: usize = 1024 * 1024;

/// 파일 내용(= 파일 이름)으로 동작하는 가짜 디코더: 결과는 `bytes` 바이트짜리 이미지이고, `gated` 이름은
/// 문이 열릴 때까지 멈춘다. 시작한 이름은 채널로 알린다.
struct Fake {
    bytes: usize,
    gated: HashSet<&'static str>,
    gate: Arc<Gate>,
    started: Mutex<Vec<String>>,
    started_tx: Mutex<Sender<String>>,
}

impl Decoder for Fake {
    fn probe(&self, _: &[u8], _: &Limits) -> Result<ImageInfo, ViewerError> {
        Ok(ImageInfo {
            format: Format::Png,
            width: 1,
            height: 1,
            native_bytes: self.bytes as u64,
            wide: false,
            rgba8: true,
            heavy: false,
            animated: false,
            float: false,
            scratch_bytes: 0,
        })
    }
    fn decode(&self, bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
        let name = String::from_utf8_lossy(bytes).into_owned();
        self.started.lock().unwrap().push(name.clone());
        let _ = self.started_tx.lock().unwrap().send(name.clone());
        if self.gated.contains(name.as_str()) {
            self.gate.wait();
        }
        opts.cancel.check()?;
        Ok(DecodedImage {
            frames: Frames::Still(PixelBuffer {
                format: PixelFormat::Rgba8,
                width: 1,
                height: 1,
                bytes: vec![0; self.bytes],
            }),
            width: 1,
            height: 1,
            source_width: 1,
            source_height: 1,
            color: ColorInfo::default(),
            orientation: Orientation::Normal,
            level: Level::Screen,
        })
    }
}

struct Rig {
    dir: TempDir,
    v: Viewer,
    svc: DecodeService,
    fake: Arc<Fake>,
    wake: Receiver<()>,
    started: Receiver<String>,
    open_gate: Option<Sender<()>>,
}

/// `img1.png`…`imgN.png`(내용은 자기 이름)를 만들고 `img1`을 연 뒤 목록까지 채운다.
fn rig(
    n: usize,
    workers: usize,
    bytes: usize,
    gated: &[&'static str],
    budget: Arc<MemoryBudget>,
) -> Rig {
    let dir = TempDir::new();
    for i in 1..=n {
        let name = format!("img{i}.png");
        dir.write(&name, name.as_bytes());
    }
    let (open_gate, gate) = Gate::new();
    let (started_tx, started) = mpsc::channel();
    let fake = Arc::new(Fake {
        bytes,
        gated: gated.iter().copied().collect(),
        gate,
        started: Mutex::new(Vec::new()),
        started_tx: Mutex::new(started_tx),
    });
    let (wake_tx, wake) = mpsc::channel::<()>();
    let wake_tx = Mutex::new(wake_tx);
    let waker: Waker = Arc::new(move || {
        let _ = wake_tx.lock().unwrap().send(());
    });
    let cfg = ServiceConfig {
        workers,
        ..ServiceConfig::default()
    };
    let svc = DecodeService::with_decoder(cfg, Arc::clone(&budget), fake.clone(), waker);
    let mut v = Viewer::with_budget(Arc::clone(&budget));
    v.execute(Command::Open(dir.path().join("img1.png")));
    let c = FolderCollection::scan(dir.path(), &ScanOptions::default(), &CancelToken::default())
        .unwrap();
    v.on_scan(&c);
    let r = Rig {
        dir,
        v,
        svc,
        fake,
        wake,
        started,
        open_gate: Some(open_gate),
    };
    r.sync();
    r
}

impl Rig {
    fn sync(&self) {
        self.svc.set_demand(self.v.demand(4096));
    }
    fn go(&mut self, c: Command) {
        self.v.execute(c);
        self.sync();
    }
    fn id(&self, n: usize) -> SourceId {
        SourceId::File {
            path: self.dir.path().join(format!("img{n}.png")),
        }
    }
    /// 서비스가 낸 결과를 모두 뷰어에 먹이고 그 이름들을 돌려준다.
    fn drain(&mut self) -> Vec<String> {
        let mut names = Vec::new();
        for o in self.svc.poll() {
            if let SourceId::File { path } = &o.source {
                names.push(path.file_name().unwrap().to_string_lossy().into_owned());
            }
            self.v.on_outcome(o);
        }
        names
    }
    /// 깨우기가 올 때까지 기다렸다가 결과를 먹인다.
    fn pump(&mut self) -> Vec<String> {
        self.wake
            .recv_timeout(Duration::from_secs(10))
            .expect("서비스가 결과를 내지 않았다");
        self.drain()
    }
    /// 조건이 될 때까지 결과를 받는다(잠들지 않고 깨우기만 기다린다).
    fn pump_until(&mut self, mut cond: impl FnMut(&Viewer) -> bool) -> Vec<String> {
        let mut all = self.drain();
        while !cond(&self.v) {
            all.extend(self.pump());
        }
        all
    }
    /// 이 이름의 디코드가 시작될 때까지(멈춰 있어도 시작은 알린다).
    fn wait_started(&self, name: &str) {
        loop {
            let got = self
                .started
                .recv_timeout(Duration::from_secs(10))
                .expect("디코드가 시작되지 않았다");
            if got == name {
                return;
            }
        }
    }
    fn starts_of(&self, name: &str) -> usize {
        self.fake
            .started
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.as_str() == name)
            .count()
    }
    fn cached(&self, n: usize) -> bool {
        self.v.list().stamp_of(&self.id(n)).is_some_and(|s| {
            self.v.cache.contains(&CacheKey {
                source: self.id(n),
                stamp: s.clone(),
                level: Level::Screen,
            })
        })
    }
}

fn roomy() -> Arc<MemoryBudget> {
    MemoryBudget::new(64 * MIB as u64, 64 * MIB as u64)
}

#[test]
fn a_prefetch_that_is_still_running_survives_flipping_forward_and_is_not_decoded_twice() {
    let mut r = rig(6, 3, 100, &["img2.png"], roomy());
    r.wait_started("img2.png"); // img2는 문에 걸려 있다
    r.pump_until(|v| v.image().is_some());
    assert!(r.cached(1));
    r.pump_until(|_| true);
    // 다음: img2는 아직 디코드 중이라 여는 중이다. 같은 작업이 Visible로 올라갈 뿐 새로 시작하지 않는다.
    r.go(Command::Next);
    assert!(r.v.is_loading() && r.v.image().is_none());
    assert_eq!(
        r.v.demand(4096).items.first().map(|i| i.priority),
        Some(Priority::Visible)
    );
    // 또 다음: img3은 이미 캐시에 있어 바로 보인다. img2는 이제 "이전"으로 남아 취소되지 않는다.
    r.pump_until(next_is_cached);
    r.go(Command::Next);
    assert!(!r.v.is_loading() && r.v.image().is_some(), "프리페치 적중");
    assert!(
        r.v.demand(4096)
            .items
            .iter()
            .any(|i| i.source == r.id(2) && i.priority == Priority::Prev),
        "img2는 이전 이웃으로 계속 요구된다"
    );
    // 문을 열면 img2 결과가 버려지지 않고 캐시에 든다.
    drop(r.open_gate.take());
    let two =
        r.v.list()
            .entries()
            .iter()
            .find(|e| e.id == r.id(2))
            .cloned()
            .unwrap();
    r.pump_until(|v| v.cache.contains(&Viewer::key_of(&two)));
    assert!(r.cached(2) && r.cached(3));
    r.go(Command::Prev);
    assert!(
        !r.v.is_loading() && r.v.image().is_some(),
        "되돌아가면 바로 보인다"
    );
    assert_eq!(r.starts_of("img2.png"), 1, "img2는 한 번만 디코드했다");
}

/// 다음 항목의 결과가 캐시에 들어왔는가.
fn next_is_cached(v: &Viewer) -> bool {
    v.list()
        .entry_at_offset(1)
        .is_some_and(|e| v.cache.contains(&Viewer::key_of(e)))
}

#[test]
fn jumping_far_cancels_prefetches_that_became_useless_and_never_uses_their_results() {
    // 작업자 하나: 앞 작업이 끝나야 다음을 시작하므로 "취소된 img2의 마무리 → 새 요구 처리" 순서가 정해진다.
    let mut r = rig(6, 1, 100, &["img2.png"], roomy());
    r.pump_until(|v| v.image().is_some()); // img1 완료. 이어서 img2가 시작되어 문에 걸린다.
    r.wait_started("img2.png");
    r.go(Command::Last); // 끝으로 점프: img2·img3은 쓸모없어졌다
    assert_eq!(r.v.list().position(), Some((6, 6)));
    drop(r.open_gate.take()); // 문을 열면 취소된 img2가 끝난다(결과는 버려져야 한다)
    let mut seen = r.pump_until(|v| v.image().is_some());
    seen.extend(r.pump_until(|v| {
        v.demand(4096)
            .items
            .iter()
            .all(|i| i.priority != Priority::Prev)
    }));
    assert!(
        !seen.iter().any(|n| n == "img2.png" || n == "img3.png"),
        "{seen:?}"
    );
    assert_eq!(
        r.starts_of("img3.png"),
        0,
        "시작도 안 한 낡은 항목은 버려졌다"
    );
    assert!(!r.cached(2));
    // 새 요구(img6, img5) 결과는 정상으로 쓰인다.
    assert!(r.cached(6) && r.cached(5));
    r.go(Command::Prev);
    assert!(!r.v.is_loading(), "이전(img5)은 프리페치되어 있었다");
}

#[test]
fn fast_flipping_keeps_memory_inside_the_budget_and_never_leaves_the_view_stuck_loading() {
    // 캐시 6 MiB·진행 중 8 MiB, 이미지 1 MiB: 연속 넘김 100번 동안 예산 합이 한 번도 상한을 넘지 않는다.
    let (cache_limit, inflight_limit) = (6 * MIB as u64, 8 * MIB as u64);
    let budget = MemoryBudget::new(cache_limit, inflight_limit);
    let mut r = rig(30, 3, MIB, &[], Arc::clone(&budget));
    let mut gpu = None;
    let mut peak_total = 0;
    for i in 0..100 {
        // 앞으로 가다가 가끔 되돌아간다(초당 10장쯤 넘기는 사용자). 끝에 닿으면 처음으로.
        let c = match i % 7 {
            3 => Command::Prev,
            _ if r.v.has_next() => Command::Next,
            _ => Command::First,
        };
        r.go(c);
        r.drain(); // 기다리지 않는다: 디코드는 넘김과 겹쳐 진행 중이다
        gpu = None; // 새 이미지로 바뀌면 옛 텍스처를 놓는다
        if let Some(img) = r.v.image().cloned() {
            gpu = r.v.reserve_gpu(img.byte_size()).ok();
        }
        let (cache, gpu_used, inflight) = (
            budget.used(Kind::Cache),
            budget.used(Kind::Gpu),
            budget.used(Kind::Inflight),
        );
        assert!(
            cache + gpu_used <= cache_limit,
            "{i}: 캐시+GPU {cache}+{gpu_used}"
        );
        assert!(inflight <= inflight_limit, "{i}: 진행 중 {inflight}");
        peak_total = peak_total.max(budget.total_used());
        assert!(
            r.v.demand(4096).items.len() <= 4,
            "{i}: 요구는 현재+이웃 셋까지"
        );
        assert!(r.v.cache_len() <= 6, "{i}: 캐시 {}장", r.v.cache_len());
    }
    // 프로세스 상한 = 캐시 + 진행 중 + 300 MiB(performance.md P6). 예산이 세는 몫은 앞의 둘이다.
    assert!(peak_total <= cache_limit + inflight_limit, "{peak_total}");
    // 넘김을 멈추면 현재 이미지가 반드시 나온다(영구 "여는 중" 없음).
    r.pump_until(|v| !v.is_loading());
    assert!(r.v.image().is_some() && r.v.error().is_none());
    drop(gpu);
    assert_eq!(budget.used(Kind::Gpu), 0);
}

#[test]
fn the_default_budget_numbers_give_the_documented_worst_case() {
    // 기본: 캐시 512 MiB, 진행 중 512 MiB → 상한 + 진행 중 + 300 MiB = 1324 MiB(P6 계산식).
    let b = MemoryBudget::with_cache_limit(512 * MIB as u64);
    let cache = b.try_reserve(Kind::Cache, 512 * MIB as u64).unwrap();
    let inflight = b.try_reserve(Kind::Inflight, 512 * MIB as u64).unwrap();
    assert!(
        b.try_reserve(Kind::Gpu, 1).is_err(),
        "GPU도 캐시 몫이라 더 잡히지 않는다"
    );
    assert!(b.try_reserve(Kind::Inflight, 1).is_err());
    assert_eq!(b.total_used() + 300 * MIB as u64, 1324 * MIB as u64);
    drop((cache, inflight));
}
