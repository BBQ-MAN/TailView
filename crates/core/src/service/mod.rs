//! 디코드 서비스(architecture.md H3, threat-model S5). 프로세스에 하나. 요청 큐가 아니라 `Demand`를 통째로
//! 바꾸고, 작업자는 최신 `Demand`에서 우선순위가 높은 것을 꺼낸다. 워커 스택 16 MiB·`catch_unwind`·시간 상한 10초.

use crate::archive::ReadCtx;
use crate::cache::{Kind, MemoryBudget, Reservation, ReserveError};
use crate::cancel::CancelToken;
use crate::decode::{DecodeOptions, Decoder, ImageDecoder, Isolation, plan};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::pixels::{DecodedImage, Level};
use crate::source::{FileStamp, SourceId, SourceReader};
use std::collections::HashSet;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// 예약 없이 먼저 읽는 파일 머리의 크기. 이만큼으로 형식·크기를 알아내 필요한 예약량을 정한다(작업자 수 × 이 값이
/// 예약 밖에서 쥐는 바이트의 상한이다). 머리가 이보다 길면(큰 메타데이터가 앞서는 파일) 전체를 읽고 판단한다.
pub(crate) const HEADER_PEEK: usize = 64 * 1024;

/// 우선순위(앞쪽이 높다).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Visible,
    Next,
    Prev,
    Other,
}

/// 원하는 항목 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemandItem {
    pub source: SourceId,
    pub level: Level,
    pub priority: Priority,
}

/// 원하는 `(소스, 수준)` 집합과 우선순위. 요청 큐가 아니라 통째로 바꾼다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Demand {
    pub items: Vec<DemandItem>,
    /// `Level::Screen` 축소의 한 변 한도.
    pub screen_max_side: u32,
    /// 세대 번호. 이전 호출과 다르면 끝난 결과를 모두 버리고 진행 중 작업을 취소해 같은 항목도 다시
    /// 디코드한다(같은 파일 "강제 새로고침"). 한 번의 원자적 호출이라 비웠다 다시 넣을 필요가 없다.
    pub generation: u64,
}

/// 끝났을 때 UI를 깨우는 콜백(코어는 egui를 모른다).
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// 서비스 설정.
#[derive(Clone, Debug)]
pub struct ServiceConfig {
    /// 작업자 수(기본 min(코어 수 - 1, 4), 최소 1).
    pub workers: usize,
    pub limits: Limits,
    /// 작업자 스레드 스택(기본 16 MiB).
    pub stack_bytes: usize,
    /// 시간 초과를 살피는 주기.
    pub watchdog_tick: Duration,
    /// 멈춘 작업자가 이 수를 넘으면 새 디코드를 거부한다.
    pub max_stuck: usize,
    /// ICC 색 변환 정책(M11, 시작할 때 설정에서; 바꾸면 다시 시작해야 적용된다, D-168).
    pub color: crate::color::ColorPolicy,
    /// SVG·AVIF를 어디서 푸나. 기능을 켠 빌드의 기본은 자기 실행 파일을 `--decode-worker`로 다시 띄우는 자식(D-185).
    pub isolation: Isolation,
    /// 이 서비스의 디코드는 모두 낮은 우선순위로 격리 자리를 쓴다(섬네일 서비스, M1). 주 서비스는 `Priority::Visible`이 아닌 작업만 그렇게 쓴다.
    pub background: bool,
    /// 격리 자식의 시한(작업 시작부터)을 `decode_timeout`보다 짧게 한다(섬네일은 화면보다 작아 정상 문서는 짧게 끝난다, M1). `None`이면 그대로.
    pub isolated_timeout: Option<Duration>,
}

/// 격리 자식을 감시자의 시한보다 이만큼 일찍 죽인다: 서비스가 `Timeout`을 내는 것이 감시자가 작업자를 "멈춘 것"으로 세는 것보다 먼저여야
/// `stuck_workers()`가 시한 때 늘지 않는다. `run`이 시한을 알아채고 kill·wait·복귀하는 데 드는 시간(대기 루프 5 ms, 부하 있는 기계에서 수십 ms)을 덮는다(D-185).
fn isolate_margin(limit: Duration) -> Duration {
    (limit / 10).min(Duration::from_secs(1))
}

/// 기능 `svg`·`avif`를 켠 빌드는 자기 실행 파일을 자식으로 쓴다(뷰어와 일괄 변환이 같은 길을 쓴다, M13). `current_exe()`가 실패하면 빈 경로라 기동이 실패해 `Internal`로 끝난다
/// (같은 프로세스로 대신 푸는 길은 두지 않는다: 격리를 조용히 잃지 않는다).
pub fn default_isolation() -> Isolation {
    #[cfg(any(feature = "svg", feature = "avif"))]
    {
        let exe = std::env::current_exe().unwrap_or_default();
        Isolation::Worker(Arc::new(crate::isolate::WorkerCmd::for_exe(exe)))
    }
    #[cfg(not(any(feature = "svg", feature = "avif")))]
    Isolation::InProcess
}

impl Default for ServiceConfig {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        Self {
            workers: cores.saturating_sub(1).clamp(1, 4),
            limits: Limits::default(),
            stack_bytes: 16 * 1024 * 1024,
            watchdog_tick: Duration::from_millis(50),
            max_stuck: 2,
            color: crate::color::ColorPolicy::default(),
            isolation: default_isolation(),
            background: false,
            isolated_timeout: None,
        }
    }
}

/// 디코드 하나의 결과(성공이든 실패든 하나씩 나온다).
#[derive(Clone, Debug)]
pub struct Outcome {
    pub source: SourceId,
    /// 요청한 수준(결과 이미지의 `level`은 상한 때문에 `Screen`으로 내려갈 수 있다).
    pub level: Level,
    /// 읽은 파일의 지문(읽기 전에 실패하면 `None`).
    pub stamp: Option<FileStamp>,
    pub result: Result<Arc<DecodedImage>, ViewerError>,
    /// 이 결과를 만든 디코드의 진행 중 예약. 결과를 소비할 때(캐시에 예약이 잡힌 뒤) 함께 버려져 풀린다.
    /// 먼저 풀면 그 틈에 다음 디코드가 같은 몫을 또 잡아 예산 밖 메모리가 겹친다.
    pub hold: Option<Arc<Reservation>>,
}

type Key = (SourceId, Level);

struct Running {
    id: u64,
    key: Key,
    started: Instant,
    cancel: CancelToken,
    /// 시간 초과로 버려졌다. 끝나면 결과를 버리고 그 작업자는 물러난다.
    abandoned: bool,
}

#[derive(Default)]
struct State {
    demand: Demand,
    finished: HashSet<Key>,
    running: Vec<Running>,
    outcomes: Vec<Outcome>,
    next_job: u64,
    stuck: usize,
    /// 살아 있는(시간 초과로 버려지지 않은) 작업자 스레드 수. 생성 실패는 세지 않는다.
    workers: usize,
    /// 감시 스레드를 못 만들었다: 시간 상한을 지킬 수 없으니 디코드를 시작하지 않는다.
    unwatched: bool,
    shutdown: bool,
}

struct Job {
    id: u64,
    key: Key,
    cancel: CancelToken,
    screen_max_side: u32,
    /// 감시자가 "멈춘 작업자"를 재는 시작점과 같은 값(`Running::started`).
    started: Instant,
    /// 격리 자식 자리를 낮은 우선순위로 쓴다(`ServiceConfig::background` 또는 `Visible`이 아닌 작업, M1).
    background: bool,
}

/// 디코드 성공 결과와 그 진행 중 예약.
type Decoded = Result<(Arc<DecodedImage>, Reservation), ViewerError>;

/// 스레드를 만드는 함수(이름, 스택 바이트, 할 일). 시험이 생성 실패를 주입하는 자리.
type Spawn = Arc<
    dyn Fn(&'static str, Option<usize>, Box<dyn FnOnce() + Send>) -> io::Result<()> + Send + Sync,
>;

fn os_spawn(
    name: &'static str,
    stack: Option<usize>,
    f: Box<dyn FnOnce() + Send>,
) -> io::Result<()> {
    let mut b = std::thread::Builder::new().name(name.into());
    if let Some(bytes) = stack {
        b = b.stack_size(bytes);
    }
    b.spawn(f).map(drop)
}

struct Inner {
    state: Mutex<State>,
    cv: Condvar,
    cfg: ServiceConfig,
    budget: Arc<MemoryBudget>,
    decoder: Arc<dyn Decoder>,
    waker: Waker,
    spawn: Spawn,
}

/// 비동기 디코드 서비스. 버리면 작업자들에게 종료를 알린다(기다리지는 않는다).
pub struct DecodeService {
    inner: Arc<Inner>,
}

enum Pick {
    Job(Job),
    /// 멈춘 작업자가 많아 대기 항목을 오류로 돌려보냈다.
    Refused,
    Nothing,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 원하지만 아직 끝나지도 달리지도 않는 항목.
    fn wanted(st: &State) -> Vec<DemandItem> {
        st.demand
            .items
            .iter()
            .filter(|i| {
                let k = (i.source.clone(), i.level);
                !st.finished.contains(&k) && !st.running.iter().any(|r| r.key == k)
            })
            .cloned()
            .collect()
    }

    /// 대기 항목 전부를 같은 오류로 끝낸다(영구 로딩 방지).
    fn refuse(st: &mut State, wanted: Vec<DemandItem>, kind: ErrorKind, why: &str) {
        for i in wanted {
            st.finished.insert((i.source.clone(), i.level));
            st.outcomes.push(Outcome {
                source: i.source,
                level: i.level,
                stamp: None,
                result: Err(ViewerError::new(kind, why)),
                hold: None,
            });
        }
    }

    /// 일할 스레드가 하나도 없으면(생성 실패) 대기 항목을 `Internal` 오류로 끝내고 UI를 깨운다.
    fn fail_pending_if_dead(&self) {
        let mut st = self.lock();
        if st.workers > 0 && !st.unwatched {
            return;
        }
        let wanted = Self::wanted(&st);
        if wanted.is_empty() {
            return;
        }
        Self::refuse(&mut st, wanted, ErrorKind::Internal, "no decode threads");
        drop(st);
        (self.waker)();
    }

    fn pick(&self, st: &mut State) -> Pick {
        let wanted = Self::wanted(st);
        if wanted.is_empty() {
            return Pick::Nothing;
        }
        if st.stuck > self.cfg.max_stuck {
            Self::refuse(st, wanted, ErrorKind::Busy, "too many stuck decoders");
            return Pick::Refused;
        }
        let Some(best) = wanted.iter().min_by_key(|i| i.priority) else {
            return Pick::Nothing;
        };
        let key = (best.source.clone(), best.level);
        let cancel = CancelToken::default();
        st.next_job += 1;
        let id = st.next_job;
        let started = Instant::now();
        st.running.push(Running {
            id,
            key: key.clone(),
            started,
            cancel: cancel.clone(),
            abandoned: false,
        });
        Pick::Job(Job {
            id,
            key,
            cancel,
            screen_max_side: st.demand.screen_max_side,
            started,
            background: self.cfg.background || best.priority != Priority::Visible,
        })
    }

    /// 예약을 얻을 때까지 기다린다. 취소·시간 초과·절대 못 들어가면 오류.
    fn reserve_wait(
        &self,
        bytes: u64,
        cancel: &CancelToken,
        deadline: Instant,
    ) -> Result<Reservation, ViewerError> {
        loop {
            match self.budget.try_reserve(Kind::Inflight, bytes) {
                Ok(r) => return Ok(r),
                Err(ReserveError::TooBig) => {
                    return Err(ViewerError::new(
                        ErrorKind::OutOfMemory,
                        "decode reservation",
                    ));
                }
                Err(ReserveError::Busy) => {
                    cancel.check()?;
                    if Instant::now() >= deadline {
                        return Err(ViewerError::new(ErrorKind::Timeout, "waiting for memory"));
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
    }

    /// 읽기 → 예약 → 디코드. 단계 사이마다 취소를 확인한다. 성공하면 진행 중 예약도 돌려줘 결과와 함께 간다.
    fn process(&self, job: &Job) -> (Option<FileStamp>, Decoded) {
        let mut stamp = None;
        let r = self.process_inner(job, &mut stamp);
        (stamp, r)
    }

    fn process_inner(&self, job: &Job, stamp: &mut Option<FileStamp>) -> Decoded {
        let (source, level) = &job.key;
        // 감시자와 같은 시작점에서 잰다(D-185).
        let deadline = job.started + self.cfg.limits.decode_timeout();
        let limits = self
            .cfg
            .limits
            .clone()
            .lower_max_buffer_bytes(self.budget.max_image_bytes(&self.cfg.limits))
            .lower_max_full_bytes(self.budget.max_full_bytes());
        // 격리 자식의 시한: 감시자보다 조금 일찍(D-185), 서비스가 더 짧게 정했으면 그것(섬네일, M1).
        let isolated_end = deadline
            .checked_sub(isolate_margin(limits.decode_timeout()))
            .unwrap_or(deadline);
        let isolated_end = self
            .cfg
            .isolated_timeout
            .map_or(isolated_end, |t| isolated_end.min(job.started + t));
        let opts = DecodeOptions {
            limits: limits.clone(),
            level: *level,
            screen_max_side: job.screen_max_side,
            cancel: job.cancel.clone(),
            color: self.cfg.color.clone(),
            isolation: self.cfg.isolation.clone(),
            deadline: Some(isolated_end),
            background: job.background,
        };
        // 압축 항목을 풀 때도 같은 취소 표지·시간 상한이 걸린다(풀림량 합계는 읽기 하나마다 처음부터).
        let read_ctx = ReadCtx::new(job.cancel.clone(), deadline);
        let mut open = SourceReader.open_with(source, limits.max_file_bytes(), &read_ctx)?;
        *stamp = Some(open.stamp.clone());
        job.cancel.check()?;
        let file_len = open.len();
        // 머리만 예약 없이 읽는다(예약 밖에서 쥐는 바이트는 `HEADER_PEEK` 이하). 그 머리로 필요한 몫(파일 + 변환)을
        // 알아내 한 번에 기다리고, 예약을 얻은 뒤에 나머지를 읽는다: 기다리는 동안 큰 파일 바이트를 쥐지 않는다.
        let head = open.read_prefix(HEADER_PEEK)?;
        job.cancel.check()?;
        let whole = head.len() as u64 >= file_len;
        let (bytes, reserved) = match self.decoder.probe(&head, &limits) {
            Ok(info) => {
                let transient = plan(&info, &opts)?.transient_bytes;
                // 혼자서도 한도를 넘으면 기다려 봐야 소용없으니 `reserve_wait`가 바로 실패시킨다.
                let reserved =
                    self.reserve_wait(file_len.saturating_add(transient), &job.cancel, deadline)?;
                (open.read_rest(head)?, reserved)
            }
            // 머리가 앞 `HEADER_PEEK`보다 길다: 파일 몫을 잡고 전체를 읽어 다시 본다.
            Err(_) if !whole => {
                let first = open.stamp.clone();
                let mut reserved = self.reserve_wait(file_len, &job.cancel, deadline)?;
                let bytes = open.read_rest(head)?;
                job.cancel.check()?;
                let transient = plan(&self.decoder.probe(&bytes, &limits)?, &opts)?.transient_bytes;
                match reserved.grow(transient) {
                    Ok(()) => (bytes, reserved),
                    Err(ReserveError::TooBig) => {
                        return Err(ViewerError::new(
                            ErrorKind::OutOfMemory,
                            "file and decode buffers exceed limit",
                        ));
                    }
                    Err(ReserveError::Busy) => {
                        // 지금은 못 늘린다: 바이트와 예약을 모두 놓고 한 몫을 기다린 뒤 다시 읽는다.
                        drop((bytes, reserved));
                        let total = file_len.saturating_add(transient);
                        let reserved = self.reserve_wait(total, &job.cancel, deadline)?;
                        let again =
                            SourceReader.open_with(source, limits.max_file_bytes(), &read_ctx)?;
                        if again.stamp != first {
                            return Err(ViewerError::new(
                                ErrorKind::Io,
                                "file changed while reading",
                            ));
                        }
                        (again.read_rest(Vec::new())?, reserved)
                    }
                }
            }
            Err(e) => return Err(e),
        };
        job.cancel.check()?;
        let image = self.decoder.decode_vec(bytes, &opts).map(Arc::new)?;
        Ok((image, reserved))
    }

    /// 작업을 끝낸다. 버려진(시간 초과) 작업이면 `false`: 그 작업자는 물러난다.
    fn finish(&self, job: Job, stamp: Option<FileStamp>, result: Decoded) -> bool {
        let mut st = self.lock();
        let Some(i) = st.running.iter().position(|r| r.id == job.id) else {
            return true;
        };
        let run = st.running.remove(i);
        // 이 키가 비었다: 그동안 같은 항목을 다시 요청받고 기다리던 작업자를 깨운다.
        let abandoned = run.abandoned;
        if abandoned {
            st.stuck = st.stuck.saturating_sub(1);
        }
        // 취소된 작업은 성공했어도 낡은 결과다. 버리고 끝난 것으로도 치지 않는다(다시 요청되면 다시 한다).
        let stale = abandoned
            || job.cancel.is_cancelled()
            || result
                .as_ref()
                .err()
                .is_some_and(|e| e.kind == ErrorKind::Cancelled);
        let (result, hold) = match result {
            Ok((image, reservation)) => (Ok(image), Some(Arc::new(reservation))),
            Err(e) => (Err(e), None),
        };
        if stale {
            drop(st);
            self.cv.notify_all();
            return !abandoned;
        }
        st.finished.insert(job.key.clone());
        st.outcomes.push(Outcome {
            source: job.key.0,
            level: job.key.1,
            stamp,
            result,
            hold,
        });
        drop(st);
        (self.waker)();
        true
    }
}

fn worker_loop(inner: Arc<Inner>) {
    loop {
        let job = {
            let mut st = inner.lock();
            loop {
                if st.shutdown {
                    return;
                }
                match inner.pick(&mut st) {
                    Pick::Job(j) => break j,
                    Pick::Refused => {
                        drop(st);
                        (inner.waker)();
                        st = inner.lock();
                    }
                    Pick::Nothing => st = inner.cv.wait(st).unwrap_or_else(PoisonError::into_inner),
                }
            }
        };
        let (stamp, result) = catch_unwind(AssertUnwindSafe(|| inner.process(&job)))
            .unwrap_or_else(|_| {
                (
                    None,
                    Err(ViewerError::new(ErrorKind::Internal, "decoder panicked")),
                )
            });
        if !inner.finish(job, stamp, result) {
            return;
        }
    }
}

fn watchdog_loop(inner: Arc<Inner>) {
    loop {
        let mut respawn = 0;
        {
            let mut st = inner.lock();
            if st.shutdown {
                return;
            }
            let (guard, _) = inner
                .cv
                .wait_timeout(st, inner.cfg.watchdog_tick)
                .unwrap_or_else(PoisonError::into_inner);
            st = guard;
            let limit = inner.cfg.limits.decode_timeout();
            let mut timed_out = Vec::new();
            for r in st
                .running
                .iter_mut()
                .filter(|r| !r.abandoned && r.started.elapsed() > limit)
            {
                r.abandoned = true;
                r.cancel.cancel();
                timed_out.push(r.key.clone());
            }
            for key in timed_out {
                st.stuck += 1;
                st.workers = st.workers.saturating_sub(1);
                st.finished.insert(key.clone());
                let e = ViewerError::new(ErrorKind::Timeout, "decode time limit");
                st.outcomes.push(Outcome {
                    source: key.0,
                    level: key.1,
                    stamp: None,
                    result: Err(e),
                    hold: None,
                });
                respawn += 1;
            }
        }
        if respawn > 0 {
            for _ in 0..respawn {
                // 실패하면 그 몫의 작업자는 없다(`workers`가 줄어든 채 남는다).
                spawn_worker(&inner);
            }
            inner.fail_pending_if_dead();
            (inner.waker)();
        }
    }
}

/// 작업자 스레드를 하나 만든다. 못 만들면 `false`(작업자 수에 세지 않는다).
fn spawn_worker(inner: &Arc<Inner>) -> bool {
    inner.lock().workers += 1;
    let i = Arc::clone(inner);
    let made = (inner.spawn)(
        "tailview-decode",
        Some(inner.cfg.stack_bytes),
        Box::new(move || worker_loop(i)),
    )
    .is_ok();
    if !made {
        let mut st = inner.lock();
        st.workers = st.workers.saturating_sub(1);
    }
    made
}

impl DecodeService {
    /// 기본 디코더(image 크레이트)로 만든다.
    pub fn new(cfg: ServiceConfig, budget: Arc<MemoryBudget>, waker: Waker) -> Self {
        Self::with_decoder(cfg, budget, Arc::new(ImageDecoder), waker)
    }

    /// 디코더를 주입해 만든다(시험·OS 디코더).
    pub fn with_decoder(
        cfg: ServiceConfig,
        budget: Arc<MemoryBudget>,
        decoder: Arc<dyn Decoder>,
        waker: Waker,
    ) -> Self {
        Self::build(cfg, budget, decoder, waker, Arc::new(os_spawn))
    }

    fn build(
        cfg: ServiceConfig,
        budget: Arc<MemoryBudget>,
        decoder: Arc<dyn Decoder>,
        waker: Waker,
        spawn: Spawn,
    ) -> Self {
        let workers = cfg.workers.max(1);
        let inner = Arc::new(Inner {
            state: Mutex::new(State::default()),
            cv: Condvar::new(),
            cfg,
            budget,
            decoder,
            waker,
            spawn,
        });
        for _ in 0..workers {
            spawn_worker(&inner);
        }
        let w = Arc::clone(&inner);
        let watched = (inner.spawn)(
            "tailview-watchdog",
            None,
            Box::new(move || watchdog_loop(w)),
        )
        .is_ok();
        inner.lock().unwatched = !watched;
        Self { inner }
    }

    /// 원하는 것을 통째로 바꾼다. 빠진 진행 중 작업은 취소하고, 시작 안 한 낡은 항목은 버린다.
    pub fn set_demand(&self, demand: Demand) {
        let mut st = self.inner.lock();
        let wanted: HashSet<Key> = demand
            .items
            .iter()
            .map(|i| (i.source.clone(), i.level))
            .collect();
        if demand.generation == st.demand.generation {
            st.finished.retain(|k| wanted.contains(k));
        } else {
            // 새 세대: 끝난 것은 모두 낡았고, 달리는 것도 낡은 파일을 읽었을 수 있다.
            st.finished.clear();
            st.running.iter().for_each(|r| r.cancel.cancel());
        }
        for r in st.running.iter().filter(|r| !wanted.contains(&r.key)) {
            r.cancel.cancel();
        }
        st.demand = demand;
        drop(st);
        self.inner.fail_pending_if_dead();
        self.inner.cv.notify_all();
    }

    /// 끝난 결과를 꺼낸다(UI가 `Waker`로 깨어난 뒤 부른다).
    pub fn poll(&self) -> Vec<Outcome> {
        std::mem::take(&mut self.inner.lock().outcomes)
    }

    /// 시간 초과로 버려졌지만 아직 끝나지 않은 작업자 수.
    pub fn stuck_workers(&self) -> usize {
        self.inner.lock().stuck
    }
}

impl Drop for DecodeService {
    fn drop(&mut self) {
        let mut st = self.inner.lock();
        st.shutdown = true;
        st.running.iter().for_each(|r| r.cancel.cancel());
        drop(st);
        self.inner.cv.notify_all();
    }
}

#[cfg(test)]
mod tests;
