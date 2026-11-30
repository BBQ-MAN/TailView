//! 썸네일 서비스(M6a, D-83). 요청은 `Demand`처럼 "지금 보이는 항목 집합"을 통째로 바꾼다(스크롤하면 낡은 것은 취소).
//! 보이는 것 → 가까운 것 순으로 만든다. 디코드는 `DecodeService` 인스턴스 하나(작업자 2개, 전용 `MemoryBudget`)를 재사용해
//! `Level::Screen` 축소·`catch_unwind`·시간 상한·취소·압축 상한을 그대로 얻고, 이 서비스는 앞단 스레드 하나로 디스크
//! 캐시 조회, 결과의 썸네일 변환(방향 적용), 메모리 LRU·디스크 쓰기를 맡는다.
//! 요구는 바뀔 때만 훑고(디코드가 끝날 때마다 훑지 않는다), 디코드 서비스에는 앞쪽 `WINDOW`개씩만 맡긴다(D-94: 선형 시간).
//! 앞단 스레드는 어떤 패닉에도 죽지 않는다(항목·바퀴·waker `catch_unwind`).
//! 락 순서: 이 서비스의 락을 쥔 채 `DecodeService`를 부르지 않는다(그쪽 waker가 이 락을 잡는다).

use super::disk::{DiskCache, DiskConfig};
use super::make::{MAX_THUMB_SIDE, Thumb, make_thumb};
use super::mem::{SLOT_OVERHEAD, ThumbCache};
use crate::cache::MemoryBudget;
use crate::decode::{Decoder, ImageDecoder};
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::pixels::Level;
use crate::service::{DecodeService, Demand, DemandItem, Outcome, Priority, ServiceConfig, Waker};
use crate::source::{FileStamp, SourceId};
use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
#[cfg(test)]
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const MIB: u64 = 1024 * 1024;
/// 한 번에 받는 항목 수 상한(UI의 보이는 칸 + 여유).
const MAX_ITEMS: usize = 4096;
/// 실패 기록 상한(넘으면 비운다).
const MAX_FAILED: usize = 100_000;
/// 디스크 쓰기가 이만큼 연달아 실패하면 이번 실행에서는 디스크 쓰기를 멈춘다.
const DISK_FAIL_LIMIT: u32 = 8;
/// 디코드 서비스에 한 번에 맡기는 항목 수(보이는 것 앞쪽부터). 요구 전체를 맡기면 그쪽의 고르기가 항목 수에 비례해
/// 느려진다(N개 × N번). 끝날 때마다 다음 몫을 채운다.
const WINDOW: usize = 16;

/// 섬네일의 격리 자식 시한(작업 시작부터, M1): 섬네일은 화면보다 훨씬 작아 정상 문서는 이 안에 끝난다. 시간 폭탄 문서가 자리를 9초씩 쥐지 못하게 한다.
const ISOLATED_TIMEOUT: Duration = Duration::from_secs(3);

/// 섬네일 디코드 서비스의 설정: 격리 자식 자리는 낮은 우선순위로 쓰고(주 화면 몫을 남긴다) 시한은 짧게 둔다.
pub(super) fn decode_config(cfg: &ThumbConfig) -> ServiceConfig {
    ServiceConfig {
        workers: cfg.workers.max(1),
        limits: cfg.limits.clone(),
        background: true,
        isolated_timeout: Some(ISOLATED_TIMEOUT),
        ..ServiceConfig::default()
    }
}

/// 우선순위(보이는 것이 먼저).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThumbPriority {
    Visible,
    Near,
}

/// 원하는 썸네일 하나. `stamp`는 목록이 아는 지문이다(바뀌면 새 썸네일).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbItem {
    pub source: SourceId,
    pub stamp: FileStamp,
    pub priority: ThumbPriority,
}

/// 지금 원하는 항목 집합. 통째로 바꾼다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThumbDemand {
    pub items: Vec<ThumbItem>,
    /// 이전 호출과 다르면 메모리의 썸네일·실패 기록을 모두 버리고 진행 중 작업을 취소해 요구한 것을 처음부터 다시
    /// 만든다(디스크 캐시는 지문이 맞으면 그대로 쓴다). 같은 세대에서는 메모리에 있는 것을 다시 만들지 않는다. UI는 0을 보낸다.
    pub generation: u64,
}

/// 항목 하나의 상태.
#[derive(Clone, Debug)]
pub enum ThumbStatus {
    Ready(Arc<Thumb>),
    Loading,
    Failed(ErrorKind),
}

/// 읽기 전용 통계(제어 채널 `state`·시험).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThumbStats {
    /// 새로 요청된 항목 수(이전 요구에 없던 것).
    pub requested: u64,
    /// 새로 요청됐을 때 이미 메모리에 있던 항목 수.
    pub mem_hits: u64,
    /// 디스크 캐시에서 읽은 수.
    pub disk_hits: u64,
    /// 디코드해서 만든 수.
    pub decoded: u64,
    /// 실패한 수.
    pub failed: u64,
    pub disk_writes: u64,
    pub disk_write_errors: u64,
    /// 앞단이 요구 전체를 훑은 횟수(요구가 바뀔 때만 늘어야 한다: 디코드가 끝날 때마다 훑으면 제곱 시간이 된다).
    pub demand_passes: u64,
    /// 메모리 캐시의 항목 수·바이트.
    pub mem_items: usize,
    pub mem_bytes: u64,
    /// 지금 원하지만 아직 준비되지도 실패하지도 않은 항목 수.
    pub pending: usize,
}

/// 서비스 설정.
#[derive(Clone, Debug)]
pub struct ThumbConfig {
    /// 작업자 수(기본 2, architecture.md).
    pub workers: usize,
    pub limits: Limits,
    /// 메모리 LRU 바이트 상한(기본 64 MiB).
    pub mem_bytes: u64,
    /// 진행 중 디코드 합계 상한(기본 256 MiB: 주 디코드의 512 MiB와 따로 센다). 이를 넘는 큰 원본은 `OutOfMemory` 실패.
    pub inflight_bytes: u64,
    /// 긴 변 상한(기본 256).
    pub max_side: u32,
    /// 디스크 캐시(없으면 메모리만).
    pub disk: Option<DiskConfig>,
}

impl Default for ThumbConfig {
    fn default() -> Self {
        Self {
            workers: 2,
            limits: Limits::default(),
            mem_bytes: 64 * MIB,
            inflight_bytes: 256 * MIB,
            max_side: MAX_THUMB_SIDE,
            disk: None,
        }
    }
}

#[derive(Default)]
struct Counters {
    requested: u64,
    mem_hits: u64,
    disk_hits: u64,
    decoded: u64,
    failed: u64,
    disk_writes: u64,
    disk_write_errors: u64,
    demand_passes: u64,
}

struct State {
    demand: ThumbDemand,
    /// `set_demand` 호출 번호와 앞단이 마지막으로 가져간 번호.
    seq: u64,
    seen: u64,
    decode_ready: bool,
    shutdown: bool,
    mem: ThumbCache,
    failed: HashMap<SourceId, (FileStamp, ErrorKind)>,
    /// 지금 요구에 든 소스 → 요구한 지문.
    wanted: HashMap<SourceId, FileStamp>,
    /// 그중 지금 보이는 소스(메모리 캐시가 먼저 내보내지 않는다).
    visible: HashSet<SourceId>,
    /// `DecodeService`에 주는 세대(호출자 세대가 바뀌거나 `invalidate`하면 올린다).
    dgen: u64,
    caller_gen: u64,
    disk_enabled: bool,
    disk_streak: u32,
    c: Counters,
}

struct Shared {
    st: Mutex<State>,
    cv: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Inner {
    shared: Arc<Shared>,
    decode: DecodeService,
    disk: Option<DiskCache>,
    max_side: u32,
    mem_cap: u64,
    waker: Waker,
    /// 시험용 고장 주입 지점(0 = 없음).
    #[cfg(test)]
    fault: AtomicU8,
}

/// 비동기 썸네일 서비스. 버리면 스레드에 종료를 알린다(기다리지는 않는다).
pub struct ThumbService {
    inner: Arc<Inner>,
    alive: bool,
}

fn unknown_stamp() -> FileStamp {
    FileStamp {
        len: 0,
        mtime: None,
    }
}

impl Inner {
    fn aborted(&self, seq: u64) -> bool {
        let st = self.shared.lock();
        st.shutdown || st.seq != seq
    }

    /// 안 잡히는 패닉이 앞단을 죽이지 않게 감싼 waker.
    fn wake(&self) {
        let _ = catch_unwind(AssertUnwindSafe(|| (self.waker)()));
    }

    /// 시험용 고장 주입(번호가 맞으면 한 번 패닉한다). 비시험 빌드에서는 아무 일도 안 한다.
    #[cfg(test)]
    fn inject(&self, at: u8) {
        let hit = self
            .fault
            .compare_exchange(at, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok();
        assert!(!hit, "시험용 고장 주입 {at}");
    }

    #[cfg(not(test))]
    fn inject(&self, _at: u8) {}

    fn record_failure(&self, source: SourceId, stamp: FileStamp, kind: ErrorKind) {
        let mut st = self.shared.lock();
        st.c.failed += 1;
        if st.failed.len() >= MAX_FAILED {
            st.failed.clear();
        }
        st.failed.insert(source, (stamp, kind));
    }

    /// 끝난 디코드를 썸네일로 바꿔 메모리·디스크에 넣는다. 새로 끝난 것이 있으면 `true`. 항목 하나의 패닉은 그 항목만
    /// `Internal` 실패로 기록한다.
    fn collect_outcomes(&self) -> bool {
        let outs = self.decode.poll();
        let any = !outs.is_empty();
        for o in outs {
            let (source, stamp) = (o.source.clone(), o.stamp.clone());
            if catch_unwind(AssertUnwindSafe(|| self.handle_outcome(o))).is_err() {
                let wanted = self.shared.lock().wanted.get(&source).cloned();
                let stamp = wanted.or(stamp).unwrap_or_else(unknown_stamp);
                self.record_failure(source, stamp, ErrorKind::Internal);
            }
        }
        any
    }

    fn handle_outcome(&self, o: Outcome) {
        self.inject(1);
        let requested = self.shared.lock().wanted.get(&o.source).cloned();
        let key_stamp = requested.or_else(|| o.stamp.clone());
        let made = match o.result {
            Ok(img) => make_thumb(&img, self.max_side).map(Arc::new),
            // 취소는 실패가 아니다(스크롤로 빠진 칸이 실패 칸으로 굳으면 안 된다).
            Err(e) if e.kind == ErrorKind::Cancelled => return,
            Err(e) => Err(e),
        };
        match made {
            Ok(t) => {
                // 디스크에는 실제로 읽은 지문으로(목록이 낡았어도 키가 내용과 맞는다).
                if let Some(actual) = &o.stamp {
                    self.write_disk(&o.source, actual, &t);
                }
                let mut st = self.shared.lock();
                st.c.decoded += 1;
                if let Some(stamp) = key_stamp {
                    st.failed.remove(&o.source);
                    let pinned = st.visible.contains(&o.source);
                    st.mem.insert(o.source, stamp, t, pinned);
                }
            }
            Err(e) => {
                self.record_failure(o.source, key_stamp.unwrap_or_else(unknown_stamp), e.kind)
            }
        }
    }

    /// 패닉 뒤 수습: 지금 원하는데 아직 준비도 실패도 아닌 항목을 `Internal` 실패로 둔다(영구 "만드는 중" 방지).
    fn fail_pending(&self) {
        let pending: Vec<(SourceId, FileStamp)> = {
            let st = self.shared.lock();
            st.wanted
                .iter()
                .filter(|(s, stamp)| !done(&st, s, stamp))
                .map(|(s, stamp)| (s.clone(), stamp.clone()))
                .collect()
        };
        for (s, stamp) in pending {
            self.record_failure(s, stamp, ErrorKind::Internal);
        }
    }

    fn write_disk(&self, source: &SourceId, stamp: &FileStamp, t: &Thumb) {
        let Some(disk) = &self.disk else { return };
        if !self.shared.lock().disk_enabled {
            return;
        }
        let r = disk.put(source, stamp, t);
        let mut st = self.shared.lock();
        match r {
            Ok(()) => {
                st.c.disk_writes += 1;
                st.disk_streak = 0;
            }
            // 일반 파일이 아닌 소스(압축 항목)는 설계상 거절이고 실패가 아니다.
            Err(e) if e.kind == ErrorKind::BadPath => {}
            Err(_) => {
                st.c.disk_write_errors += 1;
                st.disk_streak += 1;
                if st.disk_streak >= DISK_FAIL_LIMIT {
                    st.disk_enabled = false;
                }
            }
        }
    }

    /// 요구를 훑는다: 메모리에 있거나 실패한 것은 빼고, 디스크 캐시를 조회하고, 디코드할 것을 우선순위 순으로 돌려준다.
    /// 중간에 새 요구가 오면 `None`(앞단 루프가 새 요구로 다시 온다). 요구가 바뀔 때마다 한 번만 부른다.
    fn process_demand(&self, demand: &ThumbDemand, seq: u64) -> Option<VecDeque<Todo>> {
        let mut items: Vec<&ThumbItem> = demand.items.iter().collect();
        items.sort_by_key(|i| i.priority);
        let mut todo = VecDeque::new();
        let mut disk_hit = false;
        for item in items {
            if self.aborted(seq) {
                return None;
            }
            let disk = {
                let st = self.shared.lock();
                if done(&st, &item.source, &item.stamp) {
                    continue;
                }
                self.disk.as_ref().filter(|_| st.disk_enabled)
            };
            if let Some(t) = disk.and_then(|d| d.get(&item.source, &item.stamp)) {
                let mut st = self.shared.lock();
                st.c.disk_hits += 1;
                let pinned = item.priority == ThumbPriority::Visible;
                st.mem
                    .insert(item.source.clone(), item.stamp.clone(), Arc::new(t), pinned);
                disk_hit = true;
                continue;
            }
            todo.push_back(Todo {
                item: DemandItem {
                    source: item.source.clone(),
                    level: Level::Screen,
                    priority: match item.priority {
                        ThumbPriority::Visible => Priority::Visible,
                        ThumbPriority::Near => Priority::Next,
                    },
                },
                stamp: item.stamp.clone(),
            });
        }
        if disk_hit {
            self.wake();
        }
        Some(todo)
    }

    /// 끝난 항목을 걷어내고 앞쪽 `WINDOW`개를 디코드 서비스에 맡긴다. 락을 쥐지 않고 부른다. 창은 **끝나지 않은 것만**
    /// 뽑는다: 머리 하나가 멈춰(느린 파일) 있어도 그 뒤 항목이 창 밖에 굶지 않는다.
    fn feed(&self, front: &mut Front) {
        let window: Vec<DemandItem> = {
            let st = self.shared.lock();
            // 끝난 머리는 하나씩 걷는다(보통 이것으로 충분하다: 한 번에 O(걷은 수)).
            while front
                .todo
                .front()
                .is_some_and(|t| done(&st, &t.item.source, &t.stamp))
            {
                front.todo.pop_front();
            }
            // 창을 뽑으며 건너뛴 끝난 항목을 센다. 멈춘 머리 뒤에 그것이 창의 몇 배로 쌓이면 한꺼번에 걷는다(매번 걷으면
            // 제곱이다: 평소에는 머리가 걷혀 건너뛸 것이 없다).
            let mut window = Vec::with_capacity(WINDOW);
            let mut skipped = 0usize;
            for t in &front.todo {
                if window.len() >= WINDOW {
                    break;
                }
                if done(&st, &t.item.source, &t.stamp) {
                    skipped += 1;
                } else {
                    window.push(t.item.clone());
                }
            }
            if skipped > 4 * WINDOW {
                front.todo.retain(|t| !done(&st, &t.item.source, &t.stamp));
            }
            window
        };
        self.decode.set_demand(Demand {
            items: window,
            screen_max_side: self.max_side,
            generation: front.dgen,
        });
    }

    /// 앞단 한 바퀴: 끝난 결과를 거두고, 요구가 바뀌었으면 다시 훑고, 디코드 서비스에 다음 몫을 맡긴다.
    fn step(&self, front: &mut Front, fresh: Option<(ThumbDemand, u64, u64)>) {
        if self.collect_outcomes() {
            self.wake();
        }
        if let Some((demand, seq, dgen)) = fresh {
            self.inject(2);
            let Some(todo) = self.process_demand(&demand, seq) else {
                return;
            };
            front.todo = todo;
            front.dgen = dgen;
            self.feed(front);
            // 디코드 서비스에 맡긴 뒤에 센다(시험이 "새 요구가 반영됐다"를 이 값으로 기다린다).
            self.shared.lock().c.demand_passes += 1;
        } else {
            self.feed(front);
        }
    }
}

/// 디코드할 항목(요구한 지문 포함).
struct Todo {
    item: DemandItem,
    stamp: FileStamp,
}

/// 앞단 스레드만 쥐는 상태.
#[derive(Default)]
struct Front {
    todo: VecDeque<Todo>,
    dgen: u64,
}

/// 다시 시도해 볼 만한 실패(시스템이 바쁘거나 느렸을 뿐 파일 탓이 아니다).
fn transient(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::Busy | ErrorKind::Timeout)
}

/// 더 만들 필요가 없는가(메모리에 있거나 같은 지문으로 실패했다).
fn done(st: &State, source: &SourceId, stamp: &FileStamp) -> bool {
    st.mem.contains(source, stamp) || st.failed.get(source).is_some_and(|(s, _)| s == stamp)
}

fn front_loop(inner: &Inner) {
    let mut front = Front::default();
    loop {
        let fresh = {
            let mut st = inner.shared.lock();
            loop {
                if st.shutdown {
                    return;
                }
                if st.decode_ready || st.seq != st.seen {
                    break;
                }
                st = inner
                    .shared
                    .cv
                    .wait(st)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            let changed = st.seq != st.seen;
            st.decode_ready = false;
            st.seen = st.seq;
            // 요구 전체는 요구가 바뀌었을 때만 다시 훑는다: 디코드가 하나 끝날 때마다 훑으면 제곱 시간이 된다.
            changed.then(|| (st.demand.clone(), st.seq, st.dgen))
        };
        // 어떤 패닉도 앞단을 죽이지 못한다(죽으면 모든 칸이 영구 "만드는 중"이 된다).
        if catch_unwind(AssertUnwindSafe(|| inner.step(&mut front, fresh))).is_err() {
            front = Front::default();
            inner.fail_pending();
            inner.wake();
        }
    }
}

impl ThumbService {
    /// 기본 디코더로 만든다. 새 썸네일·실패가 생기면 `waker`로 UI를 깨운다.
    pub fn new(cfg: ThumbConfig, waker: Waker) -> Self {
        Self::with_decoder(cfg, Arc::new(ImageDecoder), waker)
    }

    /// 디코더를 바꿔 끼운다(시험).
    pub fn with_decoder(cfg: ThumbConfig, decoder: Arc<dyn Decoder>, waker: Waker) -> Self {
        let shared = Arc::new(Shared {
            st: Mutex::new(State {
                demand: ThumbDemand::default(),
                seq: 0,
                seen: 0,
                decode_ready: false,
                shutdown: false,
                mem: ThumbCache::new(cfg.mem_bytes),
                failed: HashMap::new(),
                wanted: HashMap::new(),
                visible: HashSet::new(),
                dgen: 0,
                caller_gen: 0,
                disk_enabled: true,
                disk_streak: 0,
                c: Counters::default(),
            }),
            cv: Condvar::new(),
        });
        let on_decoded: Waker = {
            let sh = Arc::clone(&shared);
            Arc::new(move || {
                sh.lock().decode_ready = true;
                sh.cv.notify_all();
            })
        };
        // 이 예산은 썸네일 디코드 전용이다: 캐시 몫은 한 장(≤ 256 KiB)만 맞으면 되고, 진행 중 합계가 주 디코드와 따로 센다.
        let budget = MemoryBudget::new(4 * MIB, cfg.inflight_bytes);
        let decode = DecodeService::with_decoder(decode_config(&cfg), budget, decoder, on_decoded);
        let disk = cfg.disk.and_then(|c| DiskCache::open(c).ok());
        let inner = Arc::new(Inner {
            shared,
            decode,
            disk,
            max_side: cfg.max_side.clamp(1, MAX_THUMB_SIDE),
            mem_cap: cfg.mem_bytes,
            waker,
            #[cfg(test)]
            fault: AtomicU8::new(0),
        });
        let worker = Arc::clone(&inner);
        let alive = std::thread::Builder::new()
            .name("tailview-thumb".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || front_loop(&worker))
            .is_ok();
        Self { inner, alive }
    }

    /// 원하는 것을 통째로 바꾼다. 빠진 진행 중 작업은 취소되고, 시작 안 한 낡은 항목은 버려진다.
    pub fn set_demand(&self, mut demand: ThumbDemand) {
        // 보이는 것이 앞으로 오게 하고, 메모리 캐시에 다 들어갈 수 있는 수까지만 받는다(넘치면 서로 밀어내며 다시 만든다).
        demand.items.sort_by_key(|i| i.priority);
        demand.items.truncate(self.capacity());
        let mut st = self.inner.shared.lock();
        let prev = std::mem::take(&mut st.wanted);
        let regenerate = demand.generation != st.caller_gen;
        if regenerate {
            st.caller_gen = demand.generation;
            st.dgen += 1;
            st.mem.clear();
            st.failed.clear();
        }
        let mut wanted = HashMap::new();
        let mut visible = HashSet::new();
        for i in &demand.items {
            let new = regenerate || prev.get(&i.source) != Some(&i.stamp);
            if new {
                // 바쁨·시간 초과는 영구 실패가 아니다: 다시 요구에 들어오면(스크롤해 돌아오면) 한 번 더 시도한다.
                if st.failed.get(&i.source).is_some_and(|(_, k)| transient(*k)) {
                    st.failed.remove(&i.source);
                }
                st.c.requested += 1;
                if st.mem.contains(&i.source, &i.stamp) {
                    st.c.mem_hits += 1;
                }
            }
            if i.priority == ThumbPriority::Visible {
                visible.insert(i.source.clone());
            }
            wanted.insert(i.source.clone(), i.stamp.clone());
        }
        st.mem.set_visible(&visible);
        st.visible = visible;
        if !self.alive {
            for (s, stamp) in &wanted {
                st.failed
                    .insert(s.clone(), (stamp.clone(), ErrorKind::Internal));
            }
        }
        st.wanted = wanted;
        st.demand = demand;
        st.seq += 1;
        drop(st);
        self.inner.shared.cv.notify_all();
        if !self.alive {
            (self.inner.waker)();
        }
    }

    /// 한 번에 요구할 수 있는 항목 수(메모리 상한 ÷ 썸네일 한 장의 최대 바이트, 최대 4,096). 넘는 항목은 무시된다.
    pub fn capacity(&self) -> usize {
        let one = u64::from(self.inner.max_side).pow(2) * 4 + SLOT_OVERHEAD;
        usize::try_from(self.inner.mem_cap / one).map_or(MAX_ITEMS, |n| n.clamp(1, MAX_ITEMS))
    }

    /// 항목 하나의 상태(메모리에 있으면 최근 사용으로 올린다). 요구한 지문과 다르면 아직 만드는 중이다.
    pub fn status(&self, source: &SourceId, stamp: &FileStamp) -> ThumbStatus {
        let mut st = self.inner.shared.lock();
        if let Some(t) = st.mem.get(source, stamp) {
            return ThumbStatus::Ready(t);
        }
        match st.failed.get(source) {
            Some((s, kind)) if s == stamp => ThumbStatus::Failed(*kind),
            _ => ThumbStatus::Loading,
        }
    }

    /// 소스의 썸네일과 실패 기록을 버리고 다시 만들게 한다(파일이 바뀌었다고 알 때; 지문이 바뀌면 자동이다).
    pub fn invalidate(&self, source: &SourceId) {
        let mut st = self.inner.shared.lock();
        st.mem.remove(source);
        st.failed.remove(source);
        st.dgen += 1;
        st.seq += 1;
        drop(st);
        self.inner.shared.cv.notify_all();
    }

    /// 앱이 지운 사진의 썸네일을 메모리·실패 기록·디스크 캐시에서 모두 지운다(`stamp`는 지우기 전 파일의 지문).
    pub fn forget(&self, source: &SourceId, stamp: &FileStamp) {
        {
            let mut st = self.inner.shared.lock();
            st.mem.remove(source);
            st.failed.remove(source);
        }
        if let Some(disk) = &self.inner.disk {
            disk.remove(source, stamp);
        }
    }

    /// 앞단 스레드가 다음 번에 지나갈 때 패닉하게 한다(시험: 1 = 결과 하나를 처리하다, 2 = 요구를 훑다).
    #[cfg(test)]
    pub(super) fn inject_fault(&self, at: u8) {
        self.inner.fault.store(at, Ordering::SeqCst);
    }

    /// 끝난 결과 하나를 앞단이 받은 것처럼 처리한다(시험: 디코드 서비스는 낡은 결과를 걸러 내므로 방어 경로를 직접 친다).
    #[cfg(test)]
    pub(super) fn deliver(&self, o: Outcome) {
        self.inner.handle_outcome(o);
    }

    /// 읽기 전용 통계.
    pub fn stats(&self) -> ThumbStats {
        let st = self.inner.shared.lock();
        let pending = st
            .wanted
            .iter()
            .filter(|(s, stamp)| {
                !st.mem.contains(s, stamp) && !st.failed.get(*s).is_some_and(|(fs, _)| fs == *stamp)
            })
            .count();
        ThumbStats {
            requested: st.c.requested,
            mem_hits: st.c.mem_hits,
            disk_hits: st.c.disk_hits,
            decoded: st.c.decoded,
            failed: st.c.failed,
            disk_writes: st.c.disk_writes,
            disk_write_errors: st.c.disk_write_errors,
            demand_passes: st.c.demand_passes,
            mem_items: st.mem.len(),
            mem_bytes: st.mem.bytes(),
            pending,
        }
    }

    /// 디스크 캐시를 열 수 있었는가(설정 폴더가 없거나 막혀 있으면 `false`: 메모리만으로 동작한다).
    pub fn disk_available(&self) -> bool {
        self.inner.disk.is_some()
    }

    /// 디스크 캐시 읽기·쓰기를 켜고 끈다(끄면 파일은 그대로 두고 쓰지도 읽지도 않는다).
    pub fn set_disk_enabled(&self, on: bool) {
        let mut st = self.inner.shared.lock();
        st.disk_enabled = on;
        st.disk_streak = 0;
    }

    /// 디스크 캐시 파일을 모두 지운다. 지운 수.
    pub fn clear_disk(&self) -> usize {
        self.inner.disk.as_ref().map_or(0, DiskCache::clear)
    }

    /// 디스크 캐시 사용량(바이트, 파일 수).
    pub fn disk_usage(&self) -> (u64, usize) {
        self.inner.disk.as_ref().map_or((0, 0), DiskCache::usage)
    }
}

impl Drop for ThumbService {
    fn drop(&mut self) {
        self.inner.shared.lock().shutdown = true;
        self.inner.shared.cv.notify_all();
    }
}
