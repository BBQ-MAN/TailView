//! 메타 서비스(M7): 정보 창·요약이 켜졌을 때만 현재 장(두 쪽 보기는 두 장)의 메타데이터를 작업 스레드에서 읽고, 결과를
//! 작은 LRU(바이트 상한 4 MiB, 키 = `SourceId` + `FileStamp`)에 둔다. 디코드 경로와 분리되어 있다(스레드·캐시가 따로).
//! 원하는 장 목록이 바뀌면 세대가 올라가고, 낡은 장의 진행 중 읽기는 취소·결과는 버린다. 파일이 바뀌면(`FileStamp`)
//! `revalidate`가 항목을 버려 다시 읽는다. 압축 항목은 같은 소스 어댑터(압축 상한 그대로)로 앞쪽만 읽는다.

use super::report::{MetaNote, MetaReport, read_meta_with};
use super::{ByteSource, MetaLimits};
use crate::archive::ReadCtx;
use crate::cancel::CancelToken;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::service::Waker;
use crate::source::{FileStamp, OpenSource, SourceId, SourceReader, stat_stamp};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// 결과 캐시의 바이트 상한.
pub const META_CACHE_BYTES: usize = 4 * 1024 * 1024;
/// 압축 항목에서 앞쪽으로 읽는 바이트(파일은 구간 읽기라 해당 없음).
const ARCHIVE_PREFIX: usize = 4 * 1024 * 1024;
/// 변경 감지(`stat`) 주기.
const REVALIDATE_EVERY: Duration = Duration::from_secs(1);
/// 장 하나를 읽는 전체 시간 상한(M2). 넘으면 결과를 버리고 실패(`Timeout`)로 기록한 뒤 다음 요청을 계속한다.
pub const META_DEADLINE: Duration = Duration::from_secs(8);
/// 데드라인 뒤 읽기 스레드가 협조적으로 끝낼 말미(이 안에 끝나면 그 결과를 쓴다).
const DEADLINE_GRACE: Duration = Duration::from_millis(250);
/// 멈춘 채 남은 읽기 스레드가 이만큼이면 새 읽기를 시작하지 않고 `Busy`로 처리한다.
const MAX_LIVE_READERS: usize = 4;
/// 한 번에 읽는 장 수 상한(두 쪽 보기는 2).
const MAX_WANTED: usize = 4;

/// 장 하나를 읽는 함수(소스, 취소 표지, 전체 마감 시각 → 지문과 결과). 시험이 느린 소스를 끼울 수 있다.
pub type Loader = Arc<
    dyn Fn(&SourceId, &CancelToken, Instant) -> (FileStamp, Result<Arc<MetaReport>, ErrorKind>)
        + Send
        + Sync,
>;

/// 지문을 알 수 없을 때의 값. 재확인(`revalidate`)은 이 값을 가진 항목을 다시 읽지 않는다(실패 재시도 루프 방지).
fn no_stamp() -> FileStamp {
    FileStamp {
        len: 0,
        mtime: None,
    }
}

/// 한 장의 메타 상태.
#[derive(Clone, Debug)]
pub enum MetaState {
    Loading,
    Ready(Arc<MetaReport>),
    Failed(ErrorKind),
}

/// 캐시 항목.
#[derive(Clone, Debug)]
pub struct MetaEntry {
    pub source: SourceId,
    pub stamp: FileStamp,
    pub result: Result<Arc<MetaReport>, ErrorKind>,
    bytes: usize,
}

struct State {
    wanted: Vec<SourceId>,
    generation: u64,
    /// 가장 최근에 쓴 것이 뒤.
    cache: VecDeque<MetaEntry>,
    cache_bytes: usize,
    /// 지금 읽는 장의 취소 표지(요청마다 새로 만든다).
    cancel: CancelToken,
    working: Option<SourceId>,
    last_check: Instant,
    shutdown: bool,
    /// 시험용 관찰값: 읽기를 끝낸 횟수.
    reads: u64,
}

struct Inner {
    state: Mutex<State>,
    cv: Condvar,
    loader: Loader,
    deadline: Duration,
    /// 아직 끝나지 않은 읽기 스레드 수(데드라인 뒤에도 멈춰 있는 것 포함).
    live: Arc<AtomicUsize>,
    cache_cap: usize,
    waker: Waker,
}

/// 메타 서비스. 버리면 스레드에 종료를 알린다.
pub struct MetaService {
    inner: Arc<Inner>,
    alive: bool,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 열린 소스를 `ByteSource`로: 파일은 구간 읽기, 압축 항목은 앞쪽 4 MiB를 메모리로. 취소·마감 뒤의 읽기는 `None`이다.
struct Adapter {
    open: Option<OpenSource>,
    head: Vec<u8>,
    len: u64,
    cancel: CancelToken,
    deadline: Instant,
    /// 압축 항목에서 앞쪽 `ARCHIVE_PREFIX` 밖을 읽으려 했다(D-83, D-82 이월): 그 뒤의 메타는 못 본다.
    beyond_head: bool,
}

impl Adapter {
    fn new(
        mut open: OpenSource,
        cancel: CancelToken,
        deadline: Instant,
    ) -> Result<Self, ErrorKind> {
        let len = open.len();
        let mut a = Self {
            open: None,
            head: Vec::new(),
            len,
            cancel,
            deadline,
            beyond_head: false,
        };
        if open.is_file() {
            a.open = Some(open);
        } else {
            a.head = open.read_prefix(ARCHIVE_PREFIX).map_err(|e| e.kind)?;
        }
        Ok(a)
    }

    /// 앞쪽만 메모리에 푼 압축 항목이고, 읽는 쪽이 그 밖의 바이트를 찾았는가(= 일부 메타를 못 봤다).
    fn cut_short(&self) -> bool {
        self.open.is_none() && self.beyond_head && self.len > self.head.len() as u64
    }

    fn stopped(&self) -> bool {
        self.cancel.is_cancelled() || Instant::now() >= self.deadline
    }
}

impl ByteSource for Adapter {
    fn size(&self) -> u64 {
        self.len
    }

    fn read_at(&mut self, offset: u64, len: usize) -> Option<Vec<u8>> {
        if self.stopped() {
            return None;
        }
        match &mut self.open {
            Some(open) => open.read_range(offset, len).ok(),
            None => {
                let end = offset.saturating_add(len as u64);
                if end > self.head.len() as u64 && self.len > self.head.len() as u64 {
                    self.beyond_head = true;
                }
                let mut slice: &[u8] = &self.head;
                slice.read_at(offset, len)
            }
        }
    }
}

fn load(
    limits: &Limits,
    meta_limits: &MetaLimits,
    id: &SourceId,
    cancel: &CancelToken,
    deadline: Instant,
) -> (FileStamp, Result<Arc<MetaReport>, ErrorKind>) {
    let ctx = ReadCtx::new(cancel.clone(), deadline);
    let open = match SourceReader.open_with(id, limits.max_file_bytes(), &ctx) {
        Ok(o) => o,
        // 실패도 실제 지문을 남긴다: 같은 상태면 다시 읽지 않고, 파일이 바뀌어야 재시도한다.
        Err(e) => return (stat_stamp(id).unwrap_or_else(no_stamp), Err(e.kind)),
    };
    let stamp = open.stamp.clone();
    let result = Adapter::new(open, cancel.clone(), deadline).map(|mut a| {
        let stop = || cancel.is_cancelled() || Instant::now() >= deadline;
        let mut report = read_meta_with(&mut a, meta_limits, &stop);
        if a.cut_short() && !report.notes.contains(&MetaNote::Truncated) {
            report.notes.push(MetaNote::Truncated);
        }
        Arc::new(report)
    });
    (stamp, result)
}

/// 읽기를 별도 스레드에서 돌리고 마감까지만 기다린다. 마감을 넘기면 취소를 걸고 결과를 버린다(멈춘 스레드는 남아도
/// 워커는 다음 요청으로 간다; 남은 스레드가 4개면 새 읽기를 거부한다). 반환의 마지막 값은 "마감 초과".
fn run_loader(
    inner: &Inner,
    id: &SourceId,
    cancel: &CancelToken,
) -> (FileStamp, Result<Arc<MetaReport>, ErrorKind>, bool) {
    let fail = |kind| (no_stamp(), Err(kind), false);
    if inner.live.load(Ordering::Relaxed) >= MAX_LIVE_READERS {
        return fail(ErrorKind::Busy);
    }
    let deadline = Instant::now() + inner.deadline;
    let (tx, rx) = mpsc::channel();
    let (loader, live) = (Arc::clone(&inner.loader), Arc::clone(&inner.live));
    let (id2, cancel2) = (id.clone(), cancel.clone());
    live.fetch_add(1, Ordering::Relaxed);
    let spawned = std::thread::Builder::new()
        .name("tailview-meta-read".into())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            let done = catch_unwind(AssertUnwindSafe(|| loader(&id2, &cancel2, deadline)));
            live.fetch_sub(1, Ordering::Relaxed);
            let _ = tx.send(done);
        });
    if spawned.is_err() {
        inner.live.fetch_sub(1, Ordering::Relaxed);
        return fail(ErrorKind::Internal);
    }
    match rx.recv_timeout(inner.deadline + DEADLINE_GRACE) {
        Ok(Ok((stamp, result))) => (stamp, result, false),
        Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => fail(ErrorKind::Internal),
        Err(RecvTimeoutError::Timeout) => {
            cancel.cancel();
            (no_stamp(), Err(ErrorKind::Timeout), true)
        }
    }
}

fn worker(inner: &Inner) {
    loop {
        let (id, cancel) = {
            let mut st = inner.lock();
            loop {
                if st.shutdown {
                    return;
                }
                let next = st
                    .wanted
                    .iter()
                    .find(|w| !st.cache.iter().any(|c| &c.source == *w))
                    .cloned();
                if let Some(id) = next {
                    st.working = Some(id.clone());
                    st.cancel = CancelToken::default();
                    break (id, st.cancel.clone());
                }
                st = inner.cv.wait(st).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let (stamp, result, timed_out) = run_loader(inner, &id, &cancel);
        {
            let mut st = inner.lock();
            st.working = None;
            st.reads += 1;
            // 낡은 결과 버리기: 취소됐거나 그 사이 원하는 목록에서 빠졌다. 마감 초과는 실패로 남겨 같은 장을 곧바로 다시 읽지 않는다.
            let keep = st.wanted.contains(&id) && (timed_out || !cancel.is_cancelled());
            if keep {
                let bytes = result.as_ref().map_or(64, |r| r.approx_bytes());
                // 상한의 절반을 넘는 보고(악의적으로 큰 메타)는 실패로 돌려 4 MiB를 지키고, 두 쪽 보기의 두 장이 항상 들어가게 한다.
                let (result, bytes) = if bytes > inner.cache_cap / 2 {
                    (Err(ErrorKind::TooLarge), 64)
                } else {
                    (result, bytes)
                };
                st.cache_bytes += bytes;
                st.cache.push_back(MetaEntry {
                    source: id,
                    stamp,
                    result,
                    bytes,
                });
                // 최근 것을 지키며 오래된 것부터 내보낸다(원하는 장은 마지막까지 남긴다).
                while st.cache_bytes > inner.cache_cap {
                    let wanted = st.wanted.clone();
                    let pos = st
                        .cache
                        .iter()
                        .position(|c| !wanted.contains(&c.source))
                        .unwrap_or(0);
                    match st.cache.remove(pos) {
                        Some(old) => st.cache_bytes = st.cache_bytes.saturating_sub(old.bytes),
                        None => break,
                    }
                }
            }
        }
        (inner.waker)();
    }
}

impl MetaService {
    pub fn new(limits: Limits, waker: Waker) -> Self {
        Self::with_cache_bytes(limits, META_CACHE_BYTES, waker)
    }

    /// 캐시 상한을 바꿔 만든다(시험).
    pub fn with_cache_bytes(limits: Limits, cache_cap: usize, waker: Waker) -> Self {
        let meta_limits = MetaLimits::default();
        let loader: Loader =
            Arc::new(move |id, cancel, deadline| load(&limits, &meta_limits, id, cancel, deadline));
        Self::with_loader(loader, cache_cap, META_DEADLINE, waker)
    }

    /// 읽는 함수와 전체 시간 상한을 지정해 만든다(시험이 느린·멈춘 소스를 끼운다).
    pub fn with_loader(loader: Loader, cache_cap: usize, deadline: Duration, waker: Waker) -> Self {
        let inner = Arc::new(Inner {
            state: Mutex::new(State {
                wanted: Vec::new(),
                generation: 0,
                cache: VecDeque::new(),
                cache_bytes: 0,
                cancel: CancelToken::default(),
                working: None,
                last_check: Instant::now(),
                shutdown: false,
                reads: 0,
            }),
            cv: Condvar::new(),
            loader,
            deadline,
            live: Arc::new(AtomicUsize::new(0)),
            cache_cap,
            waker,
        });
        let i = Arc::clone(&inner);
        let alive = std::thread::Builder::new()
            .name("tailview-meta".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || worker(&i))
            .is_ok();
        Self { inner, alive }
    }

    /// 읽을 장을 통째로 바꾼다(같은 목록이면 아무 일도 없고, 1초에 한 번 파일 변경만 확인한다). 목록에서 빠진 장의
    /// 진행 중 읽기는 취소한다.
    pub fn set_wanted(&self, mut wanted: Vec<SourceId>) {
        if !self.alive {
            return;
        }
        wanted.truncate(MAX_WANTED);
        let mut st = self.inner.lock();
        if st.wanted == wanted {
            let due = st.last_check.elapsed() >= REVALIDATE_EVERY;
            drop(st);
            if due {
                self.revalidate();
            }
            return;
        }
        if st.working.as_ref().is_some_and(|w| !wanted.contains(w)) {
            st.cancel.cancel();
        }
        st.wanted = wanted;
        st.generation += 1;
        drop(st);
        self.inner.cv.notify_all();
    }

    /// 일반 파일의 지문이 캐시 항목과 다르면(바뀌었거나 사라짐) 항목을 버려 다시 읽게 한다.
    pub fn revalidate(&self) {
        let ids: Vec<(SourceId, FileStamp)> = {
            let mut st = self.inner.lock();
            st.last_check = Instant::now();
            st.cache
                .iter()
                .map(|c| (c.source.clone(), c.stamp.clone()))
                .collect()
        };
        let stale: Vec<SourceId> = ids
            .into_iter()
            .filter(|(id, stamp)| {
                matches!(id, SourceId::File { .. })
                    && *stamp != no_stamp()
                    && stat_stamp(id).as_ref() != Some(stamp)
            })
            .map(|(id, _)| id)
            .collect();
        if stale.is_empty() {
            return;
        }
        let mut st = self.inner.lock();
        let before = st.cache_bytes;
        st.cache.retain(|c| !stale.contains(&c.source));
        st.cache_bytes = st.cache.iter().map(|c| c.bytes).sum();
        let changed = st.cache_bytes != before || !stale.is_empty();
        drop(st);
        if changed {
            self.inner.cv.notify_all();
            (self.inner.waker)();
        }
    }

    /// 이 장의 상태. 원하는 목록에도 캐시에도 없으면 `None`.
    pub fn get(&self, id: &SourceId) -> Option<MetaState> {
        let st = self.inner.lock();
        if let Some(c) = st.cache.iter().find(|c| &c.source == id) {
            return Some(match &c.result {
                Ok(r) => MetaState::Ready(Arc::clone(r)),
                Err(k) => MetaState::Failed(*k),
            });
        }
        st.wanted.contains(id).then_some(MetaState::Loading)
    }

    /// 캐시를 비운다(닫기·새 목록).
    pub fn clear(&self) {
        let mut st = self.inner.lock();
        st.cache.clear();
        st.cache_bytes = 0;
    }

    /// 캐시가 쥔 바이트(시험용).
    pub fn cache_bytes(&self) -> usize {
        self.inner.lock().cache_bytes
    }

    /// 캐시에 있는 장 수(시험용).
    pub fn cached_len(&self) -> usize {
        self.inner.lock().cache.len()
    }

    /// 지금까지 읽기를 끝낸 횟수(시험용).
    pub fn reads(&self) -> u64 {
        self.inner.lock().reads
    }

    /// 데드라인 뒤에도 끝나지 않은 읽기 스레드 수를 포함한 살아 있는 읽기 스레드 수(시험용).
    pub fn live_readers(&self) -> usize {
        self.inner.live.load(Ordering::Relaxed)
    }

    /// 현재 세대(시험용).
    pub fn generation(&self) -> u64 {
        self.inner.lock().generation
    }
}

impl std::fmt::Debug for MetaService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetaService")
            .field("alive", &self.alive)
            .finish_non_exhaustive()
    }
}

impl Drop for MetaService {
    fn drop(&mut self) {
        let mut st = self.inner.lock();
        st.shutdown = true;
        st.cancel.cancel();
        drop(st);
        self.inner.cv.notify_all();
    }
}
