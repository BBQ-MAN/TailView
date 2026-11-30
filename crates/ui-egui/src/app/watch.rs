//! 폴더 감시 연결(M6b, D-89): 코어 `FolderWatcher`(폴링·디바운스)의 신호를 받으면 폴더를 다시 훑거나(압축이면 다시 열어)
//! `Viewer::on_rescan_*`로 증분 병합하고, 바뀐 소스의 썸네일을 버린다. 훑기는 작업 스레드(`ScanTask`)에서 하고 UI는 기다리지
//! 않는다. 한 번에 하나만 돌고(도는 중에 온 신호는 끝난 뒤 한 번 더), 감시 설정을 끄거나 대상이 바뀌면 감시를 다시 만든다.

use super::ViewerApp;
use super::effects::ScanJob;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};
use tailview_core::{
    ArchiveCollection, CancelToken, Entry, ErrorKind, FolderWatcher, Notice, ScanOptions, ScanTask,
    ViewerError, WatchTarget,
};

/// 감시 상태: 돌고 있는 감시자와 그 대상, 도는 중에 신호가 또 왔는가.
#[derive(Default)]
pub(super) struct Watch {
    watcher: Option<FolderWatcher>,
    pub(super) target: Option<WatchTarget>,
    again: bool,
    /// 마지막 다시 훑기를 시작한 때와 그것이 걸린 시간(다음 훑기까지 최소 간격을 정한다).
    pub(super) last_start: Option<Instant>,
    pub(super) last_took: Duration,
    /// 시험: 다음 훑기 시작이 실패한 것처럼 만든다(작업 스레드를 못 만드는 상황).
    #[cfg(test)]
    pub(super) fail_spawn: bool,
}

/// 마지막 훑기 시간의 이 배수만큼은 쉰다(훑기가 느린 곳일수록 덜 자주).
const GAP_FACTOR: u32 = 10;

impl Watch {
    /// 목록 판정이 바뀌었으니(확장자 규칙) 다음 틈에 다시 훑게 한다.
    pub(super) fn want_rescan(&mut self) {
        self.again = true;
    }

    /// 도는 중에 온 신호가 처리를 기다리는가(시험).
    #[cfg(test)]
    pub(super) fn again_pending(&self) -> bool {
        self.again
    }

    /// 다음 훑기를 시작할 수 있을 때까지 남은 시간(`Duration::ZERO`면 지금 해도 된다).
    fn wait_left(&self, min_gap: Duration) -> Duration {
        self.last_start.map_or(Duration::ZERO, |t| {
            min_gap
                .max(self.last_took.saturating_mul(GAP_FACTOR))
                .saturating_sub(t.elapsed())
        })
    }
}

/// 돌고 있는 다시 훑기(버리면 취소한다).
pub(super) enum RescanJob {
    /// 폴더 훑기와, 시작할 때의 삭제 횟수(그 뒤에 지운 파일을 낡은 결과가 되살리지 못하게 한다).
    Folder(ScanJob, u64),
    Archive {
        rx: Receiver<Result<Vec<Entry>, ViewerError>>,
        cancel: CancelToken,
    },
}

impl Drop for RescanJob {
    fn drop(&mut self) {
        if let Self::Archive { cancel, .. } = self {
            cancel.cancel();
        }
    }
}

impl ViewerApp {
    /// 매 프레임: 감시 대상이 바뀌었으면 감시를 다시 만들고, 신호가 오면 다시 훑기를 시작한다.
    pub(super) fn drive_watch(&mut self) {
        let wanted = if self.viewer.options().watch_folder {
            self.viewer.watch_target()
        } else {
            None
        };
        if wanted != self.watch.target {
            self.watch.watcher = wanted.clone().map(|t| {
                FolderWatcher::start(t, self.watch_config.clone(), Arc::clone(&self.wake))
            });
            self.watch.target = wanted;
            self.watch.again = false;
            self.watch.last_start = None;
            self.watch.last_took = Duration::ZERO;
            self.rescan = None;
        }
        if self
            .watch
            .watcher
            .as_ref()
            .is_some_and(FolderWatcher::take_changed)
        {
            self.watch.again = true;
        }
        // 첫 읽기나 열기가 끝나기 전에는 훑지 않는다(그 결과가 곧 목록을 만든다).
        if self.watch.again
            && self.rescan.is_none()
            && self.scan.is_none()
            && self.resolving.is_none()
        {
            let wait = self.watch.wait_left(self.rescan_min_gap);
            if wait.is_zero() {
                self.watch.again = false;
                self.watch.last_start = Some(Instant::now());
                if !self.start_rescan() {
                    // 조용히 넘기지 않는다: 알리고, 최소 간격 뒤에 다시 시도한다(신호를 지우지 않는다).
                    self.watch.again = true;
                    self.viewer
                        .set_notice(Notice::ScanFailed(ErrorKind::Internal));
                }
            } else {
                self.ctx.request_repaint_after(wait);
            }
        }
    }

    /// 다시 훑기를 시작한다. 작업 스레드를 못 만들면 `false`.
    fn start_rescan(&mut self) -> bool {
        #[cfg(test)]
        if self.watch.fail_spawn {
            return false;
        }
        match self.watch.target.clone() {
            Some(WatchTarget::Folder { dir, recursive }) => {
                let opts = ScanOptions {
                    recursive,
                    ..ScanOptions::default()
                };
                let spawned = ScanTask::spawn(
                    dir.clone(),
                    opts,
                    0,
                    self.scan_hook.clone(),
                    Arc::clone(&self.wake),
                );
                let Ok(task) = spawned else { return false };
                let epoch = self.viewer.delete_epoch();
                self.rescan = Some(RescanJob::Folder(
                    ScanJob {
                        task,
                        dir,
                        recursive,
                    },
                    epoch,
                ));
                true
            }
            Some(WatchTarget::File { path, .. }) => {
                let (tx, rx) = mpsc::channel();
                let cancel = CancelToken::default();
                let (token, wake) = (cancel.clone(), Arc::clone(&self.wake));
                let names = self.viewer.options().name_encoding;
                let spawned = std::thread::Builder::new()
                    .name("tailview-rescan".into())
                    .spawn(move || {
                        let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            ArchiveCollection::open(&path, names, &token)
                                .map(ArchiveCollection::into_entries)
                        }))
                        .unwrap_or_else(|_| Err(ViewerError::new(ErrorKind::Internal, "rescan")));
                        let _ = tx.send(opened);
                        wake();
                    });
                if spawned.is_err() {
                    return false;
                }
                self.rescan = Some(RescanJob::Archive { rx, cancel });
                true
            }
            None => true,
        }
    }

    /// 끝난 다시 훑기를 병합한다. 취소는 조용히, 읽기 실패는 알림으로 보인다.
    pub(super) fn poll_rescan(&mut self) {
        let done = match &self.rescan {
            None => return,
            Some(RescanJob::Folder(job, epoch)) => match job.task.take_result() {
                None => return,
                Some(Ok(scan)) => Ok(self.viewer.on_rescan_folder_started_at(&scan, *epoch)),
                Some(Err(e)) => Err(e),
            },
            Some(RescanJob::Archive { rx, .. }) => match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    Err(ViewerError::new(ErrorKind::Internal, "rescan"))
                }
                Ok(Ok(entries)) => Ok(self.viewer.on_rescan_entries(entries, false)),
                Ok(Err(e)) => Err(e),
            },
        };
        self.rescan = None;
        self.watch.last_took = self
            .watch
            .last_start
            .map_or(Duration::ZERO, |t| t.elapsed());
        match done {
            Ok(outcome) => {
                if !outcome.report.is_noop() {
                    self.thumbs.list_changed();
                }
                for id in &outcome.report.changed {
                    self.thumbs.invalidate(id);
                }
                self.apply(outcome.effects);
            }
            Err(e) if e.kind == ErrorKind::Cancelled => {}
            Err(e) => self.viewer.set_notice(Notice::ScanFailed(e.kind)),
        }
    }
}
