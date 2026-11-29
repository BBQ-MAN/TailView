//! 작업 스레드에서 계획을 실행한다(UI가 멈추지 않는다). 진행은 원자 값으로 읽고, 끝나면 `Waker`를 부르며 결과는 한 번만
//! 꺼낼 수 있다. 취소하거나 버리면(`Drop`) 멈춘다. 스레드의 패닉은 모든 단계를 `Internal` 실패로 돌려준다.

use super::atomic::RealFs;
use super::plan::{Plan, Progress, Report};
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use crate::service::Waker;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Default)]
struct Shared {
    bytes_done: AtomicU64,
    bytes_total: AtomicU64,
    steps_done: AtomicUsize,
    steps_total: AtomicUsize,
    result: Mutex<Option<Report>>,
}

/// 돌고 있는 파일 작업 하나.
pub struct FileOpTask {
    shared: Arc<Shared>,
    cancel: CancelToken,
}

impl FileOpTask {
    /// 시작한다. 스레드를 못 만들면 오류.
    pub fn spawn(plan: Plan, waker: Waker) -> std::io::Result<Self> {
        let shared = Arc::new(Shared::default());
        shared
            .bytes_total
            .store(plan.total_bytes(), Ordering::Relaxed);
        shared
            .steps_total
            .store(plan.steps().len(), Ordering::Relaxed);
        let cancel = CancelToken::default();
        let (s, token) = (Arc::clone(&shared), cancel.clone());
        std::thread::Builder::new()
            .name("tailview-fileop".into())
            .spawn(move || {
                // 패닉해도 이미 끝난 단계는 그대로 남기고, 아직 안 끝난(패닉한 것 포함) 단계만 `Internal` 실패로 적는다.
                let mut report = Report::default();
                let run = catch_unwind(AssertUnwindSafe(|| {
                    plan.run_into(
                        &RealFs,
                        &token,
                        &mut |p| {
                            s.bytes_done.store(p.bytes_done, Ordering::Relaxed);
                            s.steps_done.store(p.steps_done, Ordering::Relaxed);
                        },
                        &mut report,
                    )
                }));
                if run.is_err() {
                    let finished = report.done.len() + report.failed.len();
                    report.failed.extend(
                        plan.steps()
                            .iter()
                            .skip(finished)
                            .map(|st| (st.clone(), ViewerError::new(ErrorKind::Internal, "panic"))),
                    );
                }
                *s.result.lock().unwrap_or_else(PoisonError::into_inner) = Some(report);
                let _ = catch_unwind(AssertUnwindSafe(|| waker()));
            })?;
        Ok(Self { shared, cancel })
    }

    /// 지금까지의 진행.
    pub fn progress(&self) -> Progress {
        let s = &self.shared;
        Progress {
            bytes_done: s.bytes_done.load(Ordering::Relaxed),
            bytes_total: s.bytes_total.load(Ordering::Relaxed),
            steps_done: s.steps_done.load(Ordering::Relaxed),
            steps_total: s.steps_total.load(Ordering::Relaxed),
        }
    }

    /// 끝난 결과(한 번만).
    pub fn take_report(&self) -> Option<Report> {
        self.shared
            .result
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// 취소를 요청한다.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// 취소 표지(복제본).
    pub fn cancel_token(&self) -> CancelToken {
        self.cancel.clone()
    }
}

impl Drop for FileOpTask {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
