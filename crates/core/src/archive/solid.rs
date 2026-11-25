//! 솔리드 압축(7z 솔리드 블록·압축된 tar)의 이어 풀기. 앞을 풀어야 뒤를 읽을 수 있으므로 항목마다 처음부터 풀면
//! 넘길 때 O(n²)이다. 그래서 요청이 오면 그 위치부터 순차 풀기("패스") 하나를 백그라운드 스레드로 돌린다.
//!
//! - 대상 항목이 풀리는 즉시 요청한 쪽이 돌려받는다(첫 쪽을 기다리며 뒤쪽까지 풀지 않는다).
//! - 패스는 이어서 뒤쪽 항목을 풀어 캐시에 쌓는다. 캐시가 차면 쉬고, 보는 위치가 앞으로 가 자리가 나면 다시 푼다:
//!   앞으로 넘기는 동안 압축을 처음부터 다시 풀지 않는다(이어 풀기).
//! - 패스가 이미 지나간 곳(되돌아가기)이나 건너뛴 곳은 패스를 취소하고 그 위치부터 새로 시작한다.
//!
//! 캐시는 `MemoryBudget` 밖이다: 압축 하나에 `SOLID_CACHE_BYTES`(64 MiB), 기억하는 압축은 최대 4개라 합계 256 MiB(D-48·D-51).

use super::{Backend, Origin, ReadCtx};
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// 보는 위치 뒤쪽을 이만큼(항목 수)은 캐시에 남긴다(되돌아가기·이전 프리페치).
const KEEP_BEHIND: usize = 8;
/// 대상 바로 앞 이웃을 몇 개 함께 담을지.
const BEHIND: usize = 3;
/// 패스가 항목 하나를 내놓지 못한 채 이만큼 지나면 시간 초과(디코더가 멈춘 것).
const STALL: Duration = Duration::from_secs(10);
/// 쉬는 패스가 요청 없이 이만큼 지나면 끝낸다(디코더·사전 메모리 반환).
const IDLE: Duration = Duration::from_secs(30);
/// 조건 변수를 기다리는 한 번의 길이(취소·시간 확인 주기).
const TICK: Duration = Duration::from_millis(5);
/// 기억해 두는 실패 위치 수(기다리는 요청자는 몇 개뿐이라 작아도 된다).
const MAX_FAILED: usize = 8;

/// 패스에 넘기는 계획.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SolidPlan {
    /// 대상만 앞쪽 이만큼 읽고 멈춘다(캐시보다 큰 항목의 머리 보기).
    pub prefix: Option<usize>,
    /// 대상 바로 앞 이웃을 몇 개 함께 낼지.
    pub behind: usize,
    /// 이 크기를 넘는 이웃은 메모리로 읽지 않고 버린다(캐시에 못 들어간다).
    pub max_neighbor: u64,
}

/// 패스가 항목을 내놓는 곳. `false`를 돌려주면 패스가 멈춘다.
pub(crate) type Sink<'a> = &'a mut dyn FnMut(usize, Vec<u8>) -> bool;

/// 캐시: 위치 순서로 둔다.
struct Cache {
    limit: u64,
    items: Vec<(usize, Arc<Vec<u8>>)>,
    bytes: u64,
    /// 캐시 바이트가 가장 컸던 때(시험·측정용).
    peak: u64,
}

impl Cache {
    fn get(&self, pos: usize) -> Option<Arc<Vec<u8>>> {
        self.items
            .binary_search_by_key(&pos, |(p, _)| *p)
            .ok()
            .and_then(|i| self.items.get(i))
            .map(|(_, v)| Arc::clone(v))
    }

    /// 보는 위치 뒤쪽 `KEEP_BEHIND`보다 먼 것을 내보낸다. 내보냈으면 `true`.
    fn evict_behind(&mut self, viewer: usize) -> bool {
        let floor = viewer.saturating_sub(KEEP_BEHIND);
        let n = self.items.partition_point(|(p, _)| *p < floor);
        if n == 0 {
            return false;
        }
        for (_, v) in self.items.drain(..n) {
            self.bytes = self.bytes.saturating_sub(v.len() as u64);
        }
        true
    }

    fn put(&mut self, pos: usize, data: Vec<u8>) {
        let size = data.len() as u64;
        match self.items.binary_search_by_key(&pos, |(p, _)| *p) {
            Ok(_) => {}
            Err(i) => {
                self.bytes += size;
                self.peak = self.peak.max(self.bytes);
                self.items.insert(i, (pos, Arc::new(data)));
            }
        }
    }

    fn drop_at(&mut self, i: usize) {
        if i < self.items.len() {
            let (_, v) = self.items.remove(i);
            self.bytes = self.bytes.saturating_sub(v.len() as u64);
        }
    }

    /// `pos`(크기 `size`)가 들어갈 자리를 만든다: `pos`보다 먼 앞쪽(큰 위치)부터 내보내고, `own`이면(대상 자신) 그래도
    /// 모자랄 때 앞쪽(작은 위치)도 내보낸다. 자리가 생겼으면 `true`. 캐시는 어떤 경우에도 `limit`을 넘지 않는다.
    fn make_room(&mut self, pos: usize, size: u64, own: bool) -> bool {
        while self.bytes.saturating_add(size) > self.limit {
            match self.items.last() {
                Some((p, _)) if *p > pos => self.drop_at(self.items.len() - 1),
                _ if own && !self.items.is_empty() => self.drop_at(0),
                _ => return false,
            }
        }
        true
    }
}

/// 돌고 있는 패스.
struct Pass {
    id: u64,
    cancel: CancelToken,
    /// 요청한 대상 위치.
    target: usize,
    /// 이 패스가 내놓기 시작하는 위치(대상 - 앞 이웃).
    first: usize,
    /// 다음에 내놓을 위치(이보다 작은 위치는 이미 내놓았거나 건너뛰었다).
    next: usize,
}

struct State {
    cache: Cache,
    /// 마지막으로 요청된 위치와 그 시각.
    viewer: usize,
    last_request: Instant,
    pass: Option<Pass>,
    /// 대상을 내놓지 못하고 실패한 패스들(대상 위치, 오류). 위치마다 하나, 오래된 것부터 `MAX_FAILED`개까지.
    failed: Vec<(usize, ViewerError)>,
    next_id: u64,
}

/// 솔리드 압축 하나의 이어 풀기 상태.
pub(crate) struct SolidShared {
    st: Mutex<State>,
    cv: Condvar,
    passes: AtomicU64,
    idle: Duration,
}

impl SolidShared {
    pub(super) fn new(limit: u64) -> Arc<Self> {
        Self::with_idle(limit, IDLE)
    }

    pub(super) fn with_idle(limit: u64, idle: Duration) -> Arc<Self> {
        Arc::new(Self {
            st: Mutex::new(State {
                cache: Cache {
                    limit,
                    items: Vec::new(),
                    bytes: 0,
                    peak: 0,
                },
                viewer: 0,
                last_request: Instant::now(),
                pass: None,
                failed: Vec::new(),
                next_id: 0,
            }),
            cv: Condvar::new(),
            passes: AtomicU64::new(0),
            idle,
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 시작한 패스 수(측정·시험용).
    pub(super) fn passes(&self) -> u64 {
        self.passes.load(Ordering::Relaxed)
    }

    pub(super) fn limit(&self) -> u64 {
        self.lock().cache.limit
    }

    /// 캐시 바이트가 가장 컸던 때(시험·측정용).
    pub(super) fn peak(&self) -> u64 {
        self.lock().cache.peak
    }

    /// 돌고 있는 패스를 취소한다(압축이 기억에서 빠질 때).
    pub(super) fn shutdown(&self) {
        let mut g = self.lock();
        if let Some(p) = &g.pass {
            p.cancel.cancel();
        }
        g.cache.items.clear();
        g.cache.bytes = 0;
        drop(g);
        self.cv.notify_all();
    }

    /// 패스가 항목을 내놓는다. 쉬어야 하면(캐시가 참) 자리가 날 때까지 기다린다. 패스를 멈춰야 하면 `false`.
    fn produce(&self, id: u64, pos: usize, data: Vec<u8>, ctx: &ReadCtx) -> bool {
        let size = data.len() as u64;
        let mut g = self.lock();
        loop {
            let target = match &g.pass {
                Some(p) if p.id == id && !p.cancel.is_cancelled() => p.target,
                _ => return false,
            };
            let viewer = g.viewer;
            if size > g.cache.limit {
                // 캐시에 못 들어가는 항목: 건너뛴다(다음 위치부터 이어서).
                if let Some(p) = &mut g.pass {
                    p.next = pos + 1;
                }
                return true;
            }
            // 자리가 모자랄 때만 보는 위치 뒤쪽 먼 것을 내보낸다(자리가 남으면 되돌아가기에 대비해 둔다).
            if g.cache.bytes.saturating_add(size) > g.cache.limit {
                g.cache.evict_behind(viewer);
            }
            // 대상·보는 위치 자신은 먼 앞쪽 항목을 내보내고(필요하면 앞쪽도 비우고) 들어간다: 쉬느라 요청한 쪽이 영영
            // 기다리는 일이 없게 한다. 그 앞 이웃은 먼 앞쪽 항목을 내보내서라도 자리가 나면 담고 아니면 지나간다.
            // 대상·보는 위치 뒤쪽(큰 위치)은 자리가 날 때까지 쉰다. 어떤 경우에도 캐시는 한도를 넘지 않는다.
            let own = pos == target || pos == viewer;
            let near = pos <= target.max(viewer);
            let room = if near {
                g.cache.make_room(pos, size, own)
            } else {
                g.cache.bytes.saturating_add(size) <= g.cache.limit
            };
            if near && !room {
                if let Some(p) = &mut g.pass {
                    p.next = pos + 1;
                }
                return true;
            }
            if room {
                g.cache.put(pos, data);
                if let Some(p) = &mut g.pass {
                    p.next = pos + 1;
                }
                drop(g);
                self.cv.notify_all();
                // 진행이 있었으니 멈춤 감시를 늦춘다.
                ctx.touch(STALL);
                return true;
            }
            // 가득 참: 쉰다. 보는 위치가 앞으로 가면 자리가 나고, 요청이 한참 없으면 끝낸다.
            if g.last_request.elapsed() > self.idle {
                return false;
            }
            let (next, _) = self
                .cv
                .wait_timeout(g, TICK * 4)
                .unwrap_or_else(PoisonError::into_inner);
            g = next;
            // 쉬는 동안은 마감 시계가 가지 않게 한다.
            ctx.touch(STALL);
            if ctx.cancel_token().is_cancelled() {
                return false;
            }
        }
    }

    /// 패스를 끝낸다(오류가 있고 대상을 못 냈으면 기록한다).
    fn finish(&self, id: u64, target: usize, result: Result<(), ViewerError>) {
        let mut g = self.lock();
        let was_mine = g.pass.as_ref().is_some_and(|p| p.id == id);
        if was_mine {
            let delivered = g.cache.get(target).is_some();
            g.pass = None;
            if let (Err(e), false) = (result, delivered)
                && e.kind != ErrorKind::Cancelled
            {
                g.failed.retain(|(p, _)| *p != target);
                if g.failed.len() >= MAX_FAILED {
                    g.failed.remove(0);
                }
                g.failed.push((target, e));
            }
        }
        drop(g);
        self.cv.notify_all();
    }

    /// 위치 `pos`(크기 `size`)의 항목 전체를 얻는다. 캐시에 있으면 바로, 아니면 패스가 내놓을 때까지 기다린다.
    pub(super) fn fetch(
        self: &Arc<Self>,
        backend: &Arc<dyn Backend>,
        origin: &Origin,
        pos: usize,
        size: u64,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Arc<Vec<u8>>, ViewerError> {
        {
            let mut g = self.lock();
            g.viewer = pos;
            g.last_request = Instant::now();
            if let Some(hit) = g.cache.get(pos) {
                drop(g);
                // 보는 위치가 움직였으니 쉬던 패스를 깨운다.
                self.cv.notify_all();
                return Ok(hit);
            }
            if size > g.cache.limit {
                drop(g);
                return self.read_uncached(backend, origin, pos, prefix, ctx);
            }
            // 이전 실패는 다시 시도하게 둔다(같은 항목을 또 요청하면 새 패스).
            g.failed.retain(|(p, _)| *p != pos);
        }
        loop {
            ctx.check()?;
            let mut g = self.lock();
            g.last_request = Instant::now();
            if let Some(hit) = g.cache.get(pos) {
                return Ok(hit);
            }
            // 다른 위치를 기다리는 쪽의 실패는 건드리지 않는다.
            if let Some(i) = g.failed.iter().position(|(p, _)| *p == pos) {
                return Err(g.failed.remove(i).1);
            }
            enum Act {
                Wait,
                Cancel(CancelToken),
                Start,
            }
            let act = match &g.pass {
                // 이 패스가 앞으로 내놓을 위치: 기다린다.
                Some(p) if pos >= p.next.max(p.first) && !p.cancel.is_cancelled() => Act::Wait,
                // 지나갔거나 닿지 못하는 위치: 패스를 멈추고 끝나길 기다린다.
                Some(p) => Act::Cancel(p.cancel.clone()),
                None => Act::Start,
            };
            match act {
                Act::Wait => {
                    drop(
                        self.cv
                            .wait_timeout(g, TICK)
                            .unwrap_or_else(PoisonError::into_inner),
                    );
                }
                Act::Cancel(c) => {
                    c.cancel();
                    drop(
                        self.cv
                            .wait_timeout(g, TICK)
                            .unwrap_or_else(PoisonError::into_inner),
                    );
                }
                Act::Start => {
                    g.next_id += 1;
                    let id = g.next_id;
                    let cancel = CancelToken::default();
                    let first = pos.saturating_sub(BEHIND);
                    g.pass = Some(Pass {
                        id,
                        cancel: cancel.clone(),
                        target: pos,
                        first,
                        next: first,
                    });
                    drop(g);
                    self.passes.fetch_add(1, Ordering::Relaxed);
                    self.spawn_pass(backend, origin, pos, id, cancel);
                }
            }
        }
    }

    /// 패스 스레드를 시작한다. 스레드를 못 만들면 이 호출 안에서 대상까지만 푼다.
    fn spawn_pass(
        self: &Arc<Self>,
        backend: &Arc<dyn Backend>,
        origin: &Origin,
        target: usize,
        id: u64,
        cancel: CancelToken,
    ) {
        let (shared, backend2, origin2, cancel2) = (
            Arc::clone(self),
            Arc::clone(backend),
            origin.clone(),
            cancel.clone(),
        );
        let spawned = std::thread::Builder::new()
            .name("tailview-solid".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || shared.run_pass(&backend2, &origin2, target, id, &cancel2));
        if spawned.is_err() {
            // 스레드가 없다: 호출한 쪽에서 대상 하나만 동기로 푼다(이어 풀기 없이 가장 단순하게).
            self.run_pass_inline(backend, origin, target, id, &cancel);
        }
    }

    fn plan(&self, prefix: Option<usize>) -> SolidPlan {
        SolidPlan {
            prefix,
            behind: BEHIND,
            max_neighbor: self.limit(),
        }
    }

    fn run_pass(
        &self,
        backend: &Arc<dyn Backend>,
        origin: &Origin,
        target: usize,
        id: u64,
        cancel: &CancelToken,
    ) {
        let ctx = ReadCtx::with_timeout(cancel.clone(), STALL);
        let result = catch_unwind(AssertUnwindSafe(|| {
            let src = origin.open()?;
            let mut sink = |p: usize, d: Vec<u8>| self.produce(id, p, d, &ctx);
            backend.read_solid(src, target, &self.plan(None), &ctx, &mut sink)
        }))
        .unwrap_or_else(|_| {
            Err(ViewerError::new(
                ErrorKind::Internal,
                "solid decoder panicked",
            ))
        });
        self.finish(id, target, result);
    }

    /// 스레드 없이 대상까지만 푼다.
    fn run_pass_inline(
        &self,
        backend: &Arc<dyn Backend>,
        origin: &Origin,
        target: usize,
        id: u64,
        cancel: &CancelToken,
    ) {
        let ctx = ReadCtx::with_timeout(cancel.clone(), STALL);
        let result = catch_unwind(AssertUnwindSafe(|| {
            let src = origin.open()?;
            let mut sink = |p: usize, d: Vec<u8>| {
                let _ = self.produce(id, p, d, &ctx);
                p < target
            };
            backend.read_solid(src, target, &self.plan(None), &ctx, &mut sink)
        }))
        .unwrap_or_else(|_| {
            Err(ViewerError::new(
                ErrorKind::Internal,
                "solid decoder panicked",
            ))
        });
        self.finish(id, target, result);
    }

    /// 캐시에 못 넣는 큰 항목: 요청한 쪽에서 동기로 푼다(앞쪽만 보는 읽기는 거기서 멈춘다).
    fn read_uncached(
        &self,
        backend: &Arc<dyn Backend>,
        origin: &Origin,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Arc<Vec<u8>>, ViewerError> {
        self.passes.fetch_add(1, Ordering::Relaxed);
        let plan = SolidPlan {
            prefix,
            behind: 0,
            max_neighbor: 0,
        };
        let mut found: Option<Vec<u8>> = None;
        let mut sink = |p: usize, d: Vec<u8>| {
            if p == pos {
                found = Some(d);
            }
            false
        };
        backend.read_solid(origin.open()?, pos, &plan, ctx, &mut sink)?;
        found
            .map(Arc::new)
            .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "entry not produced"))
    }
}

/// 항목 데이터에서 `prefix`만큼 잘라 돌려준다. 앞쪽만이 아니고 소유자가 하나뿐이면(캐시 밖 큰 항목) 복사 없이 넘긴다.
pub(super) fn cut(v: Arc<Vec<u8>>, prefix: Option<usize>) -> Vec<u8> {
    match prefix {
        None => Arc::try_unwrap(v).unwrap_or_else(|shared| shared.as_ref().clone()),
        Some(p) => v.get(..p.min(v.len())).unwrap_or(&[]).to_vec(),
    }
}
