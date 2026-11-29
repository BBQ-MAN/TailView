//! 비동기 폴더 스캔(#A6, D-83): 느린(네트워크) 폴더에서도 호출한 쪽(UI 스레드)이 막히지 않게 스캔을 작업 스레드로 돌린다.
//! `FolderCollection::scan`을 그대로 쓰고(링크·깊이·항목 수·취소 규칙 동일), 읽는 동안 지금까지 찾은 수(`found`)와 **첫 N개**
//! (`take_first`: 한 번만)를 내보내 "읽는 중…" 표시와 점진 표시를 할 수 있게 한다. `ScanHook`은 항목마다 불리는 자리라
//! 시험이 지연을 넣어 느린 `read_dir`을 흉내 낸다. 취소하거나 버리면 스캔이 멈춘다.

use super::{Collection, Entry, FolderCollection, ScanOptions};
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use crate::service::Waker;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// 디렉터리 항목을 살피기 직전에 불리는 함수(시험의 지연 주입).
pub type ScanHook = Arc<dyn Fn(&Path) + Send + Sync>;

#[derive(Default)]
struct Slots {
    first: Option<Vec<Entry>>,
    result: Option<Result<FolderCollection, ViewerError>>,
}

struct Shared {
    slots: Mutex<Slots>,
    found: AtomicUsize,
    running: AtomicBool,
}

/// 돌고 있는 스캔 하나. 버리면 취소한다.
pub struct ScanTask {
    shared: Arc<Shared>,
    cancel: CancelToken,
}

fn call_waker(waker: &Waker) {
    let _ = catch_unwind(AssertUnwindSafe(|| waker()));
}

impl ScanTask {
    /// 스캔을 시작한다. `first_batch`개를 찾으면 그 목록을 `take_first`로 꺼낼 수 있고(그보다 적게 찾고 끝나면 없다),
    /// 끝나면 `take_result`로 결과를 꺼낸다. 각 단계에서 `waker`를 부른다. 스레드를 못 만들면 오류.
    pub fn spawn(
        dir: PathBuf,
        opts: ScanOptions,
        first_batch: usize,
        hook: Option<ScanHook>,
        waker: Waker,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            slots: Mutex::new(Slots::default()),
            found: AtomicUsize::new(0),
            running: AtomicBool::new(true),
        });
        let cancel = CancelToken::default();
        let (s, token) = (Arc::clone(&shared), cancel.clone());
        std::thread::Builder::new()
            .name("tailview-scan".into())
            .spawn(move || {
                let mut first_sent = first_batch == 0;
                let outcome = catch_unwind(AssertUnwindSafe(|| {
                    FolderCollection::scan_observed(
                        &dir,
                        &opts,
                        &token,
                        &mut |p| {
                            if let Some(h) = &hook {
                                h(p);
                            }
                        },
                        &mut |entries| {
                            s.found.store(entries.len(), Ordering::Relaxed);
                            if !first_sent && entries.len() >= first_batch {
                                first_sent = true;
                                let head = entries.iter().take(first_batch).cloned().collect();
                                s.slots.lock().unwrap_or_else(PoisonError::into_inner).first =
                                    Some(head);
                                call_waker(&waker);
                            }
                        },
                    )
                }))
                .unwrap_or_else(|_| Err(ViewerError::new(ErrorKind::Internal, "scan task")));
                if let Ok(c) = &outcome {
                    s.found.store(c.entries().len(), Ordering::Relaxed);
                }
                s.slots
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .result = Some(outcome);
                s.running.store(false, Ordering::Release);
                call_waker(&waker);
            })?;
        Ok(Self { shared, cancel })
    }

    /// 아직 읽는 중인가.
    pub fn is_running(&self) -> bool {
        self.shared.running.load(Ordering::Acquire)
    }

    /// 지금까지 찾은 이미지 수("읽는 중… N개").
    pub fn found(&self) -> usize {
        self.shared.found.load(Ordering::Relaxed)
    }

    /// 첫 묶음이 나왔고 아직 안 꺼냈는가.
    pub fn first_batch_ready(&self) -> bool {
        self.shared
            .slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .first
            .is_some()
    }

    /// 첫 N개를 꺼낸다(한 번만).
    pub fn take_first(&self) -> Option<Vec<Entry>> {
        self.shared
            .slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .first
            .take()
    }

    /// 끝난 결과를 꺼낸다(한 번만). 취소됐으면 `Cancelled` 오류.
    pub fn take_result(&self) -> Option<Result<FolderCollection, ViewerError>> {
        self.shared
            .slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .result
            .take()
    }

    /// 스캔을 멈추게 한다.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

impl Drop for ScanTask {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
