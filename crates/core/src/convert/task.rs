//! 작업 스레드에서 일괄 변환을 돌리는 손잡이(UI용, M13b가 쓴다). 진행 이벤트는 채널로, 최종 결과는 한 번만 꺼내며, 끝나면
//! `Waker`를 부른다. 취소하거나 버리면(`Drop`) 멈춘다. 항목의 패닉은 그 항목의 오류이고, 항목 밖의 패닉은 `BatchError::Internal`이다.

use super::plan::{BatchError, ConvertJob};
use super::report::{BatchReport, Event};
use super::run::{ConvertEnv, run_batch};
use crate::cancel::CancelToken;
use crate::service::Waker;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

type Outcome = Result<BatchReport, BatchError>;
/// 일감을 돌리는 함수(취소 표지, 이벤트 보내는 쪽).
pub(super) type Runner = Box<dyn FnOnce(&CancelToken, &Sender<Event>) -> Outcome + Send>;

/// 돌고 있는 일괄 변환 하나.
pub struct ConvertTask {
    rx: Receiver<Event>,
    result: Arc<Mutex<Option<Outcome>>>,
    cancel: CancelToken,
}

impl ConvertTask {
    /// 시작한다. 스레드를 못 만들면 오류.
    pub fn spawn(job: ConvertJob, env: ConvertEnv, waker: Waker) -> std::io::Result<Self> {
        Self::spawn_with(job, env, waker, CancelToken::default())
    }

    /// 바깥에서 쥔 취소 표지로 시작한다(명령줄이 자기 취소 표지를 넘긴다).
    pub fn spawn_with(
        job: ConvertJob,
        env: ConvertEnv,
        waker: Waker,
        cancel: CancelToken,
    ) -> std::io::Result<Self> {
        Self::spawn_runner(
            Box::new(move |token, tx| run_batch(&job, &env, token, Some(tx))),
            waker,
            cancel,
        )
    }

    /// 일감을 돌리는 함수를 받아 스레드에서 돌린다(시험이 패닉하는 함수를 끼운다). 패닉은 `BatchError::Internal`이다:
    /// 빈 성공 보고서로 보이면 호출자가 "변환할 파일이 없음"으로 오해한다.
    pub(super) fn spawn_runner(
        runner: Runner,
        waker: Waker,
        cancel: CancelToken,
    ) -> std::io::Result<Self> {
        let (tx, rx) = channel();
        let result = Arc::new(Mutex::new(None));
        let (slot, token) = (Arc::clone(&result), cancel.clone());
        std::thread::Builder::new()
            .name("tailview-convert".into())
            .spawn(move || {
                // 항목 안·작업 스레드 안 패닉은 `run_batch`가 이미 항목 오류로 잡는다. 여기는 그 바깥(계획·보고)의 안전망이다.
                let out = catch_unwind(AssertUnwindSafe(|| runner(&token, &tx)))
                    .unwrap_or(Err(BatchError::Internal));
                *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(out);
                let _ = catch_unwind(AssertUnwindSafe(|| waker()));
            })?;
        Ok(Self { rx, result, cancel })
    }

    /// 진행 이벤트 채널(끝난 항목마다 하나).
    pub fn events(&self) -> &Receiver<Event> {
        &self.rx
    }

    /// 끝난 결과(한 번만).
    pub fn take_report(&self) -> Option<Outcome> {
        self.result
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// 취소를 요청한다(진행 중 항목은 임시 파일을 지우고 멈춘다).
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// 취소 표지(복제본).
    pub fn cancel_token(&self) -> CancelToken {
        self.cancel.clone()
    }
}

impl Drop for ConvertTask {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
