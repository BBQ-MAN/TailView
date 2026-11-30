//! 일괄 변환 실행(M13 #L6): 작업 스레드 풀·진행 이벤트·취소·연속 실패 중단·메모리 예산.

use super::awake::KeepAwake;
use super::item::{Ctx, Streak, run_item};
use super::plan::{BatchError, ConvertJob, PlannedItem, plan_batch_with, prepare_out_dir};
use super::report::{BatchReport, Event, ItemOutcome, ItemReport, Stage, StopReason};
use crate::cache::MemoryBudget;
use crate::cancel::CancelToken;
use crate::decode::Isolation;
use crate::delete::Trasher;
use crate::error::{ErrorKind, ViewerError};
use crate::fileops::{Fs, RealFs, is_temp_name, long_path};
use crate::limits::Limits;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// 변환 한 번이 동시에 쥐는 메모리 예산 기본값(디코드 버퍼·변환 사본·인코드 결과의 합). 앱의 진행 중 디코드 예산(512 MiB)보다
/// 크다: 일괄 변환은 큰 사진 몇 장을 동시에 다루는 일이 본업이다(D-203).
pub const DEFAULT_MEMORY_BYTES: u64 = 1024 * 1024 * 1024;
/// 같은 종류의 쓰기 실패가 이만큼 이어지면 일감을 멈춘다.
pub const MAX_WRITE_FAILURES: u32 = 5;

/// 단계 알림 콜백(항목 번호, 단계).
pub type StageHook = Arc<dyn Fn(usize, Stage) + Send + Sync>;

/// 변환이 기대는 바깥 세계. 시험이 가짜 `Fs`·`Trasher`를 끼운다.
#[derive(Clone)]
pub struct ConvertEnv {
    pub fs: Arc<dyn Fs>,
    /// 원본을 휴지통으로 보내는 일(없으면 원본 삭제를 요청해도 하지 못한다).
    pub trasher: Option<Arc<dyn Trasher>>,
    pub budget: Arc<MemoryBudget>,
    pub limits: Limits,
    /// SVG·AVIF를 어디서 푸나. 기본은 뷰어와 같다(`default_isolation`: 기능을 켠 빌드는 자기 재실행 자식). `InProcess`로 바꾸면
    /// 기능을 켠 빌드는 SVG·AVIF 입력을 "지원 안 함"으로 거부한다(같은 프로세스에서 풀지 않는다, 보안 M-3).
    pub isolation: Isolation,
    pub on_stage: Option<StageHook>,
    /// 도는 동안 화면 보호기·잠자기를 막는다(macOS `caffeinate`; 다른 OS는 아무것도 하지 않는다). 기본 꺼짐: 시험이 프로세스를
    /// 띄우지 않게. 앱·명령줄이 `with_keep_awake(true)`로 켠다.
    pub keep_awake: bool,
}

impl ConvertEnv {
    /// 진짜 파일 시스템, 휴지통 없음, 기본 상한·예산, 뷰어와 같은 격리, 화면 보호기 막기 꺼짐.
    pub fn new() -> Self {
        Self {
            fs: Arc::new(RealFs),
            trasher: None,
            budget: MemoryBudget::new(DEFAULT_MEMORY_BYTES / 2, DEFAULT_MEMORY_BYTES),
            limits: Limits::default(),
            isolation: crate::service::default_isolation(),
            on_stage: None,
            keep_awake: false,
        }
    }

    /// 도는 동안 화면 보호기·잠자기를 막을지 정한다.
    #[must_use]
    pub fn with_keep_awake(mut self, on: bool) -> Self {
        self.keep_awake = on;
        self
    }

    #[must_use]
    pub fn with_trasher(mut self, t: Arc<dyn Trasher>) -> Self {
        self.trasher = Some(t);
        self
    }

    #[must_use]
    pub fn with_fs(mut self, fs: Arc<dyn Fs>) -> Self {
        self.fs = fs;
        self
    }

    /// 동시 메모리 예산을 바이트로 정한다.
    #[must_use]
    pub fn with_memory(mut self, bytes: u64) -> Self {
        self.budget = MemoryBudget::new(bytes / 2, bytes);
        self
    }
}

impl Default for ConvertEnv {
    fn default() -> Self {
        Self::new()
    }
}

/// 작업 스레드 하나의 스택(디코더가 깊게 들어가도 넘치지 않게, 디코드 서비스와 같다).
const WORKER_STACK: usize = 16 * 1024 * 1024;

/// 스레드들이 나눠 쓰는 상태.
struct Shared<'a> {
    planned: &'a [PlannedItem],
    next: AtomicUsize,
    done: AtomicUsize,
    results: Mutex<Vec<Option<ItemReport>>>,
    /// (연속 실패 종류, 횟수).
    streak: Mutex<(Option<ErrorKind>, u32)>,
    stop: Mutex<Option<StopReason>>,
    aborted: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared<'_> {
    fn note_streak(&self, s: Streak) {
        let mut g = lock(&self.streak);
        match s {
            Streak::Reset => *g = (None, 0),
            Streak::Ignore => {}
            Streak::Count(kind) => {
                let n = if g.0 == Some(kind) { g.1 + 1 } else { 1 };
                *g = (Some(kind), n);
                if n >= MAX_WRITE_FAILURES {
                    lock(&self.stop).get_or_insert(StopReason::RepeatedFailure(kind));
                    self.aborted.store(true, Ordering::SeqCst);
                }
            }
        }
    }
}

fn worker(sh: &Shared, ctx: &Ctx, events: Option<&Sender<Event>>) {
    let total = sh.planned.len();
    loop {
        let i = sh.next.fetch_add(1, Ordering::SeqCst);
        let Some(item) = sh.planned.get(i) else {
            return;
        };
        let (outcome, streak) = if ctx.cancel.is_cancelled() {
            (ItemOutcome::Cancelled, Streak::Ignore)
        } else if sh.aborted.load(Ordering::SeqCst) {
            (ItemOutcome::Aborted, Streak::Ignore)
        } else {
            run_item(ctx, item)
        };
        sh.note_streak(streak);
        let report = ItemReport {
            index: item.index,
            source: item.source.clone(),
            outcome,
        };
        if let Some(slot) = lock(&sh.results).get_mut(i) {
            *slot = Some(report.clone());
        }
        let done = sh.done.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(tx) = events {
            let _ = tx.send(Event::Item {
                done,
                total,
                report,
            });
        }
    }
}

/// 작업 스레드의 마지막 안전망: 항목 밖(보고 쪽)에서 패닉해도 일감 전체가 죽지 않는다(이 스레드가 쥐었던 항목은 "결과 없음"
/// 오류가 되고 다른 스레드가 나머지를 이어 한다).
fn guarded_worker(sh: &Shared, ctx: &Ctx, events: Option<&Sender<Event>>) {
    let _ = catch_unwind(AssertUnwindSafe(|| worker(sh, ctx, events)));
}

/// 일감을 돌린다(끝날 때까지 막힌다: UI는 `ConvertTask`로 스레드에서 돌린다). 진행은 `events`로 보낸다.
/// 계획 단계의 거부(옵션·출력 폴더)는 `Err`, 항목별 실패는 결과 안에 담긴다. 결과는 입력 순서다.
pub fn run_batch(
    job: &ConvertJob,
    env: &ConvertEnv,
    cancel: &CancelToken,
    events: Option<&Sender<Event>>,
) -> Result<BatchReport, BatchError> {
    let started = Instant::now();
    let planned = match plan_batch_with(job, cancel) {
        Ok(p) => p,
        // 계획 도중 취소: 아무것도 시작하지 않은 취소로 끝낸다(항목은 모두 취소됨).
        Err(BatchError::Cancelled) => {
            return Ok(BatchReport {
                items: job
                    .inputs
                    .iter()
                    .enumerate()
                    .map(|(index, source)| ItemReport {
                        index,
                        source: source.clone(),
                        outcome: ItemOutcome::Cancelled,
                    })
                    .collect(),
                stopped: Some(StopReason::Cancelled),
                elapsed: started.elapsed(),
            });
        }
        Err(e) => return Err(e),
    };
    if let Some(dir) = &job.out_dir {
        prepare_out_dir(dir, true)?;
    }
    let total = planned.len();
    let _awake = env.keep_awake.then(KeepAwake::start);
    if let Some(tx) = events {
        let _ = tx.send(Event::Started { total });
    }
    let sh = Shared {
        planned: &planned,
        next: AtomicUsize::new(0),
        done: AtomicUsize::new(0),
        results: Mutex::new(vec![None; total]),
        streak: Mutex::new((None, 0)),
        stop: Mutex::new(None),
        aborted: AtomicBool::new(false),
    };
    let ctx = Ctx { job, env, cancel };
    let threads = job.options.worker_count().min(total.max(1));
    std::thread::scope(|scope| {
        // 이 스레드도 한 몫을 한다: 스레드를 못 만들어도 일은 끝난다.
        for n in 1..threads {
            let _ = std::thread::Builder::new()
                .name(format!("tailview-convert-{n}"))
                .stack_size(WORKER_STACK)
                .spawn_scoped(scope, || guarded_worker(&sh, &ctx, events));
        }
        guarded_worker(&sh, &ctx, events);
    });
    let items: Vec<ItemReport> = std::mem::take(&mut *lock(&sh.results))
        .into_iter()
        .zip(&planned)
        .map(|(r, p)| {
            r.unwrap_or_else(|| ItemReport {
                index: p.index,
                source: p.source.clone(),
                outcome: ItemOutcome::Failed(ViewerError::new(ErrorKind::Internal, "no result")),
            })
        })
        .collect();
    let stopped = lock(&sh.stop).or_else(|| {
        items
            .iter()
            .any(|i| i.outcome == ItemOutcome::Cancelled)
            .then_some(StopReason::Cancelled)
    });
    Ok(BatchReport {
        items,
        stopped,
        elapsed: started.elapsed(),
    })
}

/// 폴더 안의 낡은(`max_age`보다 오래된) 우리 임시 파일(`is_temp_name`이 참인 이름만)을 지우고 지운 수를 돌려준다. 다른 프로세스가 쓰는 중인
/// 임시 파일(최근 수정)은 건드리지 않는다. 명령줄이 시작할 때 부른다(비정상 종료가 남긴 것을 치운다).
pub fn clean_stale_temps(dir: &Path, max_age: Duration) -> usize {
    let Ok(rd) = std::fs::read_dir(long_path(dir)) else {
        return 0;
    };
    let now = SystemTime::now();
    rd.filter_map(Result::ok)
        .filter(|e| e.file_name().to_str().is_some_and(is_temp_name))
        .filter(|e| {
            std::fs::symlink_metadata(e.path()).is_ok_and(|m| {
                m.file_type().is_file()
                    && m.modified()
                        .ok()
                        .and_then(|t| now.duration_since(t).ok())
                        .is_some_and(|age| age >= max_age)
            })
        })
        .filter(|e| std::fs::remove_file(e.path()).is_ok())
        .count()
}

#[cfg(test)]
#[path = "tests_run.rs"]
mod tests;
