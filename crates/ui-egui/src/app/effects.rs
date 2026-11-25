//! 코어 `Effect` 처리와 백그라운드 일: 폴더 스캔(취소 가능), 놓은 파일 정리, 전체 화면, 파일 관리자·새 창.
//! 파일 시스템을 오래 만지는 일은 모두 작업 스레드에서 하고 끝나면 UI를 깨운다(UI 스레드는 기다리지 않는다).

use super::ViewerApp;
use crate::system::{self, LaunchSpec};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use tailview_core::{
    CancelToken, Command, Effect, Entry, ErrorKind, FolderCollection, Notice, ScanOptions,
    ViewerError, entries_from_paths,
};

/// 돌고 있는 폴더 스캔. 버리면(새 스캔·닫기·앱 종료) 취소 표지를 켜서 작업 스레드가 곧 멈춘다.
pub(super) struct ScanJob {
    cancel: CancelToken,
    rx: Receiver<Result<FolderCollection, ViewerError>>,
}

impl Drop for ScanJob {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// 놓은 경로들을 항목으로 만드는 중(결과: 항목들, Shift였는가).
pub(super) type DropJob = Receiver<(Vec<Entry>, bool)>;

impl ViewerApp {
    /// 코어가 돌려준 일을 처리한다.
    pub(super) fn apply(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::ShowOpenDialog => self.pending_dialog = true,
                Effect::Quit => self.quit_requested = true,
                Effect::DemandChanged => self.sync_demand(),
                Effect::ScanFolder { dir, recursive } => self.start_scan(dir, recursive),
                Effect::SetFullscreen(on) => self
                    .ctx
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(on)),
                Effect::ResizeWindow { width, height } => self.resize_window(width, height),
                Effect::SetDecorations(on) => self
                    .ctx
                    .send_viewport_cmd(egui::ViewportCommand::Decorations(on)),
                Effect::Reveal(path) => match system::reveal_spec(&path) {
                    Some(spec) => self.launch(&spec),
                    None => self
                        .viewer
                        .set_notice(Notice::LaunchFailed(ErrorKind::Internal)),
                },
                Effect::CopyText(text) => self.copy_text(text),
                Effect::OpenUrl(url) => match system::open_url_spec(&url) {
                    Some(spec) => self.launch(&spec),
                    None => self
                        .viewer
                        .set_notice(Notice::LaunchFailed(ErrorKind::Internal)),
                },
                Effect::NewWindow(args) => match std::env::current_exe() {
                    Ok(exe) => self.launch(&system::new_window_spec(exe, args)),
                    Err(e) => self
                        .viewer
                        .set_notice(Notice::LaunchFailed(ViewerError::from(e).kind)),
                },
            }
        }
    }

    /// 다른 프로그램을 시작한다. 실패는 알림으로 보인다.
    fn launch(&mut self, spec: &LaunchSpec) {
        if let Err(e) = (self.launcher)(spec) {
            self.viewer
                .set_notice(Notice::LaunchFailed(ViewerError::from(e).kind));
        }
    }

    /// 폴더를 작업 스레드에서 훑는다(이전 스캔은 취소). 끝나면 `poll_scan`이 `Viewer::on_scan`에 넘긴다.
    fn start_scan(&mut self, dir: PathBuf, recursive: bool) {
        self.scan = None;
        let cancel = CancelToken::default();
        let (tx, rx) = mpsc::channel();
        let (token, wake) = (cancel.clone(), std::sync::Arc::clone(&self.wake));
        let spawned = std::thread::Builder::new()
            .name("tailview-scan".into())
            .spawn(move || {
                let opts = ScanOptions {
                    recursive,
                    ..ScanOptions::default()
                };
                let _ = tx.send(FolderCollection::scan(&dir, &opts, &token));
                wake();
            });
        match spawned {
            Ok(_) => self.scan = Some(ScanJob { cancel, rx }),
            Err(_) => self
                .viewer
                .set_notice(Notice::ScanFailed(ErrorKind::Internal)),
        }
    }

    /// 끝난 스캔을 반영한다. 취소된 것은 조용히 버리고, 읽기 실패는 알림으로 보인다.
    pub(super) fn poll_scan(&mut self) {
        let Some(job) = &self.scan else { return };
        let done = match job.rx.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return,
            // 스레드가 결과 없이 죽었다(패닉).
            Err(TryRecvError::Disconnected) => Err(ViewerError::new(ErrorKind::Internal, "scan")),
        };
        self.scan = None;
        match done {
            Ok(collection) => {
                let effects = self.viewer.on_scan(&collection);
                self.apply(effects);
            }
            Err(e) if e.kind == ErrorKind::Cancelled => {}
            Err(e) => self.viewer.set_notice(Notice::ScanFailed(e.kind)),
        }
    }

    /// 놓은 파일들. 하나(일반)는 열기(폴더면 첫 이미지), 여럿이거나 Shift면 작업 스레드에서 항목으로 만들어
    /// `Command::Drop`으로 새 목록(`append`=false) 또는 현재 목록에 추가(Shift)한다.
    pub(super) fn handle_drop(&mut self, paths: Vec<PathBuf>, shift: bool) {
        if let ([only], false) = (paths.as_slice(), shift) {
            return self.open_path(only.clone());
        }
        let (tx, rx) = mpsc::channel();
        let wake = std::sync::Arc::clone(&self.wake);
        let spawned = std::thread::Builder::new()
            .name("tailview-drop".into())
            .spawn(move || {
                let _ = tx.send((entries_from_paths(&paths), shift));
                wake();
            });
        match spawned {
            Ok(_) => self.dropping = Some(rx),
            Err(_) => self
                .viewer
                .set_notice(Notice::ScanFailed(ErrorKind::Internal)),
        }
    }

    /// 끝난 놓기 준비를 반영한다.
    pub(super) fn poll_drop(&mut self) {
        let Some(rx) = &self.dropping else { return };
        match rx.try_recv() {
            Ok((entries, append)) => {
                self.dropping = None;
                self.run(Command::Drop { entries, append });
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.dropping = None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_a_scan_job_cancels_its_worker() {
        let cancel = CancelToken::default();
        let (_tx, rx) = mpsc::channel();
        let job = ScanJob {
            cancel: cancel.clone(),
            rx,
        };
        assert!(!cancel.is_cancelled());
        drop(job);
        assert!(cancel.is_cancelled());
    }
}
