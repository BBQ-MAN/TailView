//! 코어 `Effect` 처리와 백그라운드 일: 폴더 스캔(취소 가능), 놓은 파일 정리, 전체 화면, 파일 관리자·새 창.
//! 파일 시스템을 오래 만지는 일은 모두 작업 스레드에서 하고 끝나면 UI를 깨운다(UI 스레드는 기다리지 않는다).

use super::ViewerApp;
use crate::system::{self, LaunchSpec};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use tailview_core::{
    CancelToken, Command, Effect, Entry, ErrorKind, Notice, ScanOptions, ScanTask, SiblingKind,
    ViewerError, entries_from_paths, find_sibling,
};

/// 폴더를 처음 읽을 때 이만큼 찾으면 목록을 먼저 보여 준다(느린 폴더·큰 폴더에서 바로 넘길 수 있게, #A6).
const FIRST_BATCH: usize = 200;
/// 읽는 동안 "읽는 중… N개"의 수를 이 간격으로 갱신한다.
const SCAN_REFRESH: std::time::Duration = std::time::Duration::from_millis(100);

/// 돌고 있는 폴더 스캔(`ScanTask`: 버리면 취소한다). `dir`·`recursive`는 이 스캔이 요청받은 폴더다.
pub(super) struct ScanJob {
    pub(super) task: ScanTask,
    pub(super) dir: PathBuf,
    pub(super) recursive: bool,
}

/// 돌고 있는 형제 폴더·압축 찾기(M6 #B2). 버리면 취소한다.
pub(super) struct SiblingJob {
    cancel: CancelToken,
    rx: Receiver<(SiblingKind, Result<Option<PathBuf>, ViewerError>)>,
}

impl Drop for SiblingJob {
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
                Effect::ShowPreferences => self.open_preferences(),
                Effect::Quit => self.quit_requested = true,
                Effect::DemandChanged => self.sync_demand(),
                Effect::ScanFolder { dir, recursive } => self.start_scan(dir, recursive),
                Effect::OpenPath(path) => self.open_path(path),
                Effect::ClearThumbCache => self.clear_thumb_cache(),
                Effect::ForgetThumb { id, stamp } => self.thumbs.forget(&id, &stamp),
                // 목록의 구성이 바뀌었다: 목록에서 파생한 썸네일 요구 서명을 버려 다음 프레임에 다시 요구한다(M6 H-1).
                Effect::ListChanged => self.thumbs.list_changed(),
                Effect::RunFileOp { id, plan } => self.start_fileop(id, plan),
                Effect::CancelFileOp(id) => self.cancel_fileop(id),
                Effect::SaveBookmarks => self.save_bookmarks(),
                Effect::PickLibraryFolder(slot) => self.pending_pick = Some((slot, true)),
                Effect::LaunchEditor { editor, target } => self.launch_editor(editor, target),
                Effect::CopyImage(image) => self.copy_image_to_clipboard(&image),
                Effect::CopyFiles(files) => self.copy_files_to_clipboard(&files),
                Effect::ReadClipboardImage => self.paste_open(),
                Effect::ShowSaveDialog { suggested } => self.pending_save = Some(suggested),
                Effect::SaveImage {
                    image,
                    path,
                    replace,
                } => self.save_image_bg(image, path, replace),
                Effect::FindSibling {
                    from,
                    forward,
                    kind,
                } => self.start_sibling(from, forward, kind),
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
                Effect::CopyText(text) => {
                    self.copy_text(text);
                    if self.clip_kind == Some(tailview_core::ClipKind::Path) {
                        self.viewer.note_copied(tailview_core::ClipKind::Path);
                    }
                }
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

    /// 폴더를 작업 스레드에서 훑는다(이전 스캔·다시 훑기는 취소). 첫 `FIRST_BATCH`개가 나오면 `poll_scan`이 목록을 먼저
    /// 보여 주고, 끝나면 `Viewer::on_scan`에 넘긴다.
    fn start_scan(&mut self, dir: PathBuf, recursive: bool) {
        self.scan = None;
        self.rescan = None;
        let opts = ScanOptions {
            recursive,
            ..ScanOptions::default()
        };
        let spawned = ScanTask::spawn(
            dir.clone(),
            opts,
            FIRST_BATCH,
            self.scan_hook.clone(),
            std::sync::Arc::clone(&self.wake),
        );
        match spawned {
            Ok(task) => {
                self.scan = Some(ScanJob {
                    task,
                    dir,
                    recursive,
                });
            }
            // "읽는 중" 표시도 함께 걷는다(`on_scan_failed`).
            Err(_) => self
                .viewer
                .on_scan_failed(&ViewerError::new(ErrorKind::Internal, "scan thread")),
        }
    }

    /// 형제 폴더(압축)를 작업 스레드에서 찾는다(이전 찾기는 취소). 끝나면 `poll_sibling`이 `Viewer::on_sibling`에 넘긴다.
    fn start_sibling(&mut self, from: PathBuf, forward: bool, kind: SiblingKind) {
        self.sibling = None;
        let cancel = CancelToken::default();
        let (tx, rx) = mpsc::channel();
        let (token, wake) = (cancel.clone(), std::sync::Arc::clone(&self.wake));
        let spawned = std::thread::Builder::new()
            .name("tailview-sibling".into())
            .spawn(move || {
                let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    find_sibling(&from, forward, kind, &token)
                }))
                .unwrap_or_else(|_| Err(ViewerError::new(ErrorKind::Internal, "sibling")));
                let _ = tx.send((kind, found));
                wake();
            });
        match spawned {
            Ok(_) => self.sibling = Some(SiblingJob { cancel, rx }),
            Err(_) => self
                .viewer
                .set_notice(Notice::ScanFailed(ErrorKind::Internal)),
        }
    }

    /// 끝난 형제 찾기를 반영한다.
    pub(super) fn poll_sibling(&mut self) {
        let Some(job) = &self.sibling else { return };
        let (kind, result) = match job.rx.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => (
                SiblingKind::Folder,
                Err(ViewerError::new(ErrorKind::Internal, "sibling")),
            ),
        };
        self.sibling = None;
        let effects = self.viewer.on_sibling(kind, result);
        self.apply(effects);
    }

    /// 스캔 진행을 반영한다: 첫 묶음이 나오면 목록을 먼저 보이고, 읽은 수를 갱신하고, 끝나면 결과를 넘긴다. 취소된 것은
    /// 조용히 버리고 읽기 실패는 알림으로 보인다.
    pub(super) fn poll_scan(&mut self) {
        let Some(job) = &self.scan else { return };
        let (first, found) = (job.task.take_first(), job.task.found());
        let result = job.task.take_result();
        let (dir, recursive) = (job.dir.clone(), job.recursive);
        if result.is_none() {
            self.ctx.request_repaint_after(SCAN_REFRESH);
        }
        let effects = self
            .viewer
            .on_scan_progress(&dir, recursive, found, first.as_deref());
        self.apply(effects);
        let Some(done) = result else { return };
        self.scan = None;
        match done {
            Ok(collection) => {
                let effects = self.viewer.on_scan(&collection);
                self.thumbs.list_changed();
                self.apply(effects);
            }
            Err(e) if e.kind == ErrorKind::Cancelled => {}
            Err(e) => self.viewer.on_scan_failed(&e),
        }
    }

    /// 놓은 파일들. 하나(일반)는 열기(폴더면 첫 이미지), 여럿이거나 Shift면 작업 스레드에서 항목으로 만들어
    /// `Command::Drop`으로 새 목록(`append`=false) 또는 현재 목록에 추가(Shift)한다.
    pub(super) fn handle_drop(&mut self, paths: Vec<PathBuf>, shift: bool) {
        // 키오스크에서는 끌어다 놓기를 받지 않는다(열 파일을 읽기 전에 막는다. 같은 허용 목록: `Viewer::kiosk_allows`).
        let probe = Command::Drop {
            entries: Vec::new(),
            append: shift,
        };
        if !self.viewer.kiosk_allows(&probe) {
            return;
        }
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
