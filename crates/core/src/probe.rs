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
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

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

#[derive(Default)]
struct State {
    queue: VecDeque<SourceId>,
    results: Vec<ProbeResult>,
    tried: HashSet<SourceId>,
    shutdown: bool,
}

struct Inner {
    state: Mutex<State>,
    cv: Condvar,
    decoder: Arc<dyn Decoder>,
    limits: Limits,
    waker: Waker,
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

    fn probe_one(&self, source: &SourceId) -> Option<(u32, u32)> {
        let mut open = SourceReader
            .open_with(source, self.limits.max_file_bytes(), &ReadCtx::default())
            .ok()?;
        let head = open.read_prefix(HEADER_PEEK).ok()?;
        let info = self.decoder.probe(&head, &self.limits).ok()?;
        (info.width > 0 && info.height > 0).then_some((info.width, info.height))
    }
}

fn worker(inner: &Inner) {
    loop {
        let source = {
            let mut st = inner.lock();
            loop {
                if st.shutdown {
                    return;
                }
                if let Some(s) = st.queue.pop_front() {
                    // 차례가 온 장만 "조회했음"으로 기억한다(대기열에서 빠진 장은 다시 부탁받으면 조회한다).
                    st.tried.insert(s.clone());
                    break s;
                }
                st = inner.cv.wait(st).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let found = catch_unwind(AssertUnwindSafe(|| inner.probe_one(&source)))
            .ok()
            .flatten();
        inner.lock().results.push(ProbeResult {
            source,
            size: found,
        });
        (inner.waker)();
    }
}

impl SizeProbe {
    /// 기본 디코더로 만든다. 새 결과가 생기면 `waker`로 UI를 깨운다.
    pub fn new(limits: Limits, waker: Waker) -> Self {
        Self::with_decoder(limits, Arc::new(ImageDecoder), waker)
    }

    /// 디코더를 바꿔 끼운다(시험).
    pub fn with_decoder(limits: Limits, decoder: Arc<dyn Decoder>, waker: Waker) -> Self {
        let inner = Arc::new(Inner {
            state: Mutex::new(State::default()),
            cv: Condvar::new(),
            decoder,
            limits,
            waker,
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
