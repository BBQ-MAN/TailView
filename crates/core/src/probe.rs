//! 머리만 읽어 이미지 크기를 알아내는 조회 스레드(M5, D-62). 웹툰은 폴더의 모든 장 높이를 알아야 스크롤 길이와 위치가
//! 맞는데, 디코드는 보이는 장 근처만 하므로 먼 장은 헤더 64 KiB만 읽어 `ImageInfo`의 크기를 얻는다. 디코드 서비스와 같은
//! 소스 열기(`SourceReader::open_with`: 일반 파일·크기 상한·거부 경로)와 `Decoder::probe`를 쓰고, 픽셀은 만들지 않으며
//! 예산(`MemoryBudget`)에 잡히는 것이 없다(스레드 하나, 한 번에 헤더 하나). 압축 안 장은 풀어야 해서 다루지 않는다.
//! 실패(깨진 파일·모르는 형식·없음)는 `size: None` 결과로 알린다(화면에는 아무 오류도 띄우지 않는다: 디코드가 오면 거기서
//! 오류로 드러난다). 알리지 않으면 받는 쪽이 같은 장을 계속 부탁 창에 채워 먼 장이 조회되지 못한다.

use crate::archive::ReadCtx;
use crate::decode::{Decoder, ImageDecoder};
use crate::limits::Limits;
use crate::service::{HEADER_PEEK, Waker};
use crate::source::{SourceId, SourceReader};
use std::collections::{HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// 한 장의 조회 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeResult {
    pub source: SourceId,
    /// 헤더의 (너비, 높이)(방향을 적용하지 않은 값). 읽지 못했으면(깨짐·모르는 형식·없음) `None`: 받는 쪽이 이 장을
    /// 다시 부탁하지 않으면 먼 장이 부탁 창에서 밀려나지 않는다.
    pub size: Option<(u32, u32)>,
}

/// 같은 장을 다시 조회하지 않으려고 기억하는 수의 상한(넘으면 비운다).
const TRIED_MAX: usize = 4096;
/// 대기열 길이의 상한(`set_wanted`가 자른다).
const QUEUE_MAX: usize = 512;
/// 장 하나를 열고 읽는 시간 상한(D-83, L-1). 넘으면 "읽지 못함"으로 알리고 다음 장으로 간다(멈춘 스레드는 남는다).
pub const PROBE_DEADLINE: Duration = Duration::from_secs(5);
/// 멈춘 채 남은 읽기 스레드가 이만큼이면 새 읽기를 시작하지 않고 곧바로 "읽지 못함"으로 처리한다.
const MAX_STUCK: usize = 4;

#[derive(Default)]
struct State {
    queue: VecDeque<SourceId>,
    results: Vec<ProbeResult>,
    tried: HashSet<SourceId>,
    /// `reset`마다 올라간다. 조회를 시작할 때의 값과 다르면 그 결과는 이전 목록의 것이라 버린다(D-83, L-2).
    generation: u64,
    shutdown: bool,
}

struct Inner {
    state: Mutex<State>,
    cv: Condvar,
    decoder: Arc<dyn Decoder>,
    limits: Limits,
    waker: Waker,
    deadline: Duration,
    /// 아직 끝나지 않은 읽기 스레드 수(마감 뒤에도 멈춰 있는 것 포함).
    live: Arc<AtomicUsize>,
}

/// 크기 조회 스레드. 버리면 스레드에 종료를 알린다(기다리지는 않는다).
pub struct SizeProbe {
    inner: Arc<Inner>,
    /// 스레드를 만들지 못했다: 조회 없이 추정만으로 간다.
    alive: bool,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 열기·읽기·헤더 분석을 별도 스레드에서 돌리고 마감까지만 기다린다. 마감을 넘기면 "읽지 못함"(`None`)이고, 멈춘 스레드가
    /// `MAX_STUCK`개면 새 읽기를 시작하지 않는다(스레드가 쌓이지 않는다).
    fn probe_one(&self, source: &SourceId) -> Option<(u32, u32)> {
        if self.live.load(Ordering::Relaxed) >= MAX_STUCK {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        let (decoder, limits, live) = (
            Arc::clone(&self.decoder),
            self.limits.clone(),
            Arc::clone(&self.live),
        );
        let source = source.clone();
        live.fetch_add(1, Ordering::Relaxed);
        let spawned = std::thread::Builder::new()
            .name("tailview-probe-read".into())
            .stack_size(2 * 1024 * 1024)
            .spawn(move || {
                let found =
                    catch_unwind(AssertUnwindSafe(|| read_size(&*decoder, &limits, &source)))
                        .ok()
                        .flatten();
                live.fetch_sub(1, Ordering::Relaxed);
                let _ = tx.send(found);
            });
        if spawned.is_err() {
            self.live.fetch_sub(1, Ordering::Relaxed);
            return None;
        }
        // 마감 초과·스레드 소멸은 둘 다 "읽지 못함".
        rx.recv_timeout(self.deadline).unwrap_or_default()
    }
}

/// 소스를 열어 머리만 읽고 크기를 얻는다(`SourceReader`의 검사·상한을 그대로 쓴다).
fn read_size(decoder: &dyn Decoder, limits: &Limits, source: &SourceId) -> Option<(u32, u32)> {
    let mut open = SourceReader
        .open_with(source, limits.max_file_bytes(), &ReadCtx::default())
        .ok()?;
    let head = open.read_prefix(HEADER_PEEK).ok()?;
    let info = decoder.probe(&head, limits).ok()?;
    (info.width > 0 && info.height > 0).then_some((info.width, info.height))
}

fn worker(inner: &Inner) {
    loop {
        let (source, generation) = {
            let mut st = inner.lock();
            loop {
                if st.shutdown {
                    return;
                }
                if let Some(s) = st.queue.pop_front() {
                    // 차례가 온 장만 "조회했음"으로 기억한다(대기열에서 빠진 장은 다시 부탁받으면 조회한다).
                    st.tried.insert(s.clone());
                    break (s, st.generation);
                }
                st = inner.cv.wait(st).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let found = catch_unwind(AssertUnwindSafe(|| inner.probe_one(&source)))
            .ok()
            .flatten();
        {
            let mut st = inner.lock();
            // 조회하는 사이 새 목록이 열렸다: 이전 목록의 결과는 버린다.
            if st.generation != generation {
                continue;
            }
            st.results.push(ProbeResult {
                source,
                size: found,
            });
        }
        // waker의 패닉이 조회 스레드를 죽이지 않게 한다.
        let _ = catch_unwind(AssertUnwindSafe(|| (inner.waker)()));
    }
}

impl SizeProbe {
    /// 기본 디코더로 만든다. 새 결과가 생기면 `waker`로 UI를 깨운다.
    pub fn new(limits: Limits, waker: Waker) -> Self {
        Self::with_decoder(limits, Arc::new(ImageDecoder), waker)
    }

    /// 디코더를 바꿔 끼운다(시험).
    pub fn with_decoder(limits: Limits, decoder: Arc<dyn Decoder>, waker: Waker) -> Self {
        Self::with_deadline(limits, decoder, waker, PROBE_DEADLINE)
    }

    /// 장 하나의 시간 상한을 정해 만든다(시험).
    pub fn with_deadline(
        limits: Limits,
        decoder: Arc<dyn Decoder>,
        waker: Waker,
        deadline: Duration,
    ) -> Self {
        let inner = Arc::new(Inner {
            state: Mutex::new(State::default()),
            cv: Condvar::new(),
            decoder,
            limits,
            waker,
            deadline,
            live: Arc::new(AtomicUsize::new(0)),
        });
        let i = Arc::clone(&inner);
        let alive = std::thread::Builder::new()
            .name("tailview-probe".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || worker(&i))
            .is_ok();
        Self { inner, alive }
    }

    /// 조회할 장을 통째로 바꾼다(앞쪽이 먼저). 이미 조회한 장·일반 파일이 아닌 소스는 뺀다.
    pub fn set_wanted(&self, sources: Vec<SourceId>) {
        if !self.alive {
            return;
        }
        let mut st = self.inner.lock();
        // 부탁할 것이 없고 대기열도 비었으면 깨울 일이 없다(웹툰이 아닐 때 프레임마다 불려도 값싸다).
        if sources.is_empty() && st.queue.is_empty() {
            return;
        }
        if st.tried.len() > TRIED_MAX {
            st.tried.clear();
        }
        let mut queue = VecDeque::new();
        for s in sources
            .into_iter()
            .filter(|s| matches!(s, SourceId::File { .. }))
            .take(QUEUE_MAX)
        {
            if !st.tried.contains(&s) && !queue.contains(&s) {
                queue.push_back(s);
            }
        }
        st.queue = queue;
        drop(st);
        self.inner.cv.notify_all();
    }

    /// 새 목록을 열었다: 기억을 비운다.
    pub fn reset(&self) {
        let mut st = self.inner.lock();
        st.tried.clear();
        st.queue.clear();
        st.results.clear();
        st.generation += 1;
    }

    /// 끝난 조회를 꺼낸다(UI가 `Waker`로 깨어난 뒤 부른다).
    pub fn poll(&self) -> Vec<ProbeResult> {
        std::mem::take(&mut self.inner.lock().results)
    }
}

impl Drop for SizeProbe {
    fn drop(&mut self) {
        self.inner.lock().shutdown = true;
        self.inner.cv.notify_all();
    }
}

#[cfg(test)]
mod tests;
