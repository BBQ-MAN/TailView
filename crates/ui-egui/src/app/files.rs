//! 파일 관리 효과(M8b): 파일 작업 스레드·진행·취소, 북마크 저장, 외부 편집기 실행, 클립보드, 보이는 그대로 저장, 대화상자.
//! 오래 걸리는 일(파일 복사·이동·삭제, 편집기 준비(압축 풀기), 이미지 저장, 클립보드 비트맵 변환)은 모두 작업 스레드에서
//! 하고 끝나면 UI를 깨운다. 파일 시스템을 바꾸는 코드는 코어 `FileOpTask`·`save_image`·`TempArea`가 하고 여기는 잇기만 한다.

use super::ViewerApp;
use crate::clip::bitmap_to_png;
use crate::system::LaunchSpec;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tailview_core::{
    ClipImage, ClipKind, Command, EditTarget, EditorEntry, ErrorKind, FileOpTask, FilePlan, MsgKey,
    Notice, ViewerError, bookmark, finish_launch, save_image, stage_launch, text,
};

/// 패닉으로 오염된 자물쇠도 쓴다(그 작업만 실패한 것이다).
fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 진행 표시를 이 간격으로 다시 읽는다.
const PROGRESS_REFRESH: Duration = Duration::from_millis(100);

/// 돌고 있는 파일 작업(버리면 취소한다).
pub(super) struct FileOpJob {
    id: u64,
    task: FileOpTask,
}

/// 작업 스레드가 UI에 돌려주는 결과.
pub(super) enum BgDone {
    Editor(Result<(), ViewerError>),
    Saved {
        result: Result<PathBuf, ViewerError>,
        path: PathBuf,
        replace: bool,
    },
    Pasted(Result<PathBuf, ViewerError>),
    Panicked,
}

impl ViewerApp {
    /// 작업 스레드를 시작한다. 패닉은 `BgDone::Panicked`로 알리고 UI는 계속 돈다. 스레드를 못 만들면 `false`.
    fn spawn_bg(&self, name: &str, job: impl FnOnce() -> BgDone + Send + 'static) -> bool {
        let (tx, wake) = (self.bg_tx.clone(), Arc::clone(&self.wake));
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let done = catch_unwind(AssertUnwindSafe(job)).unwrap_or(BgDone::Panicked);
                let _ = tx.send(done);
                wake();
            })
            .is_ok()
    }

    // ---- 파일 작업(이름 바꾸기·옮기기·복사·삭제) ----

    pub(super) fn start_fileop(&mut self, id: u64, plan: FilePlan) {
        match FileOpTask::spawn(plan, Arc::clone(&self.wake)) {
            Ok(task) => self.fileop = Some(FileOpJob { id, task }),
            Err(e) => self
                .viewer
                .fileop_failed_to_start(id, ViewerError::from(e).kind),
        }
    }

    pub(super) fn cancel_fileop(&mut self, id: u64) {
        if let Some(job) = self.fileop.as_ref().filter(|j| j.id == id) {
            job.task.cancel();
        }
    }

    /// 끝난 파일 작업을 코어에 넘기고(목록·캐시·북마크가 고쳐진다), 돌고 있으면 진행 표시를 위해 다시 그리게 한다.
    pub(super) fn poll_fileop(&mut self) {
        let Some(job) = &self.fileop else { return };
        let Some(report) = job.task.take_report() else {
            self.ctx.request_repaint_after(PROGRESS_REFRESH);
            return;
        };
        let id = job.id;
        self.fileop = None;
        let effects = self.viewer.on_fileop_done(id, &report);
        self.apply(effects);
    }

    /// 진행(끝난 단계·전체 단계, 바이트). 돌고 있지 않으면 `None`.
    pub(super) fn fileop_progress(&self) -> Option<tailview_core::Progress> {
        self.fileop.as_ref().map(|j| j.task.progress())
    }

    // ---- 북마크 ----

    /// 북마크를 설정 폴더에 원자적으로 쓴다(≤ 256 KiB라 설정 저장처럼 그 자리에서 한다). 폴더가 없으면(시험) 쓰지 않는다.
    pub(super) fn save_bookmarks(&mut self) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        if bookmark::save(&dir, self.viewer.bookmarks()).is_err() {
            self.viewer.set_notice(Notice::SettingsSaveFailed);
        }
    }

    // ---- 외부 편집기 ----

    /// 편집기를 준비(다시 확인·압축 항목 풀기)하고 실행한다. 준비는 작업 스레드에서(큰 항목을 풀 수 있다).
    pub(super) fn launch_editor(&mut self, editor: EditorEntry, target: Option<EditTarget>) {
        let (temp, launcher) = (Arc::clone(&self.temp), Arc::clone(&self.launcher));
        let started = self.spawn_bg("tailview-editor", move || {
            // 큰 압축 항목은 임시 영역 자물쇠 밖에서 풀고, 자물쇠는 쓰는 동안만 쥔다(UI의 정리가 오래 기다리지 않게, 리뷰 M-3).
            let run = stage_launch(&editor, target.as_ref())
                .and_then(|staged| finish_launch(staged, &mut lock(&temp)))
                .and_then(|p| {
                    let spec = LaunchSpec {
                        program: p.exe,
                        args: p.args,
                        raw_args: Vec::new(),
                    };
                    launcher(&spec).map_err(ViewerError::from)
                });
            BgDone::Editor(run)
        });
        if !started {
            self.viewer
                .set_notice(Notice::EditorFailed(ErrorKind::Internal));
        }
    }

    // ---- 클립보드 ----

    /// UI 스레드에서 클립보드를 쓴다: 붙여넣기 스레드가 쥐고 있으면 기다리지 않고 `Busy`, 패닉은 `Internal`로(리뷰 M-5·M-7).
    fn with_clipboard<T>(
        &self,
        f: impl FnOnce(&mut dyn crate::clip::ClipboardPort) -> Result<T, ViewerError>,
    ) -> Result<T, ViewerError> {
        let mut guard = match self.clipboard.try_lock() {
            Ok(g) => g,
            Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                return Err(ViewerError::new(ErrorKind::Busy, "clipboard in use"));
            }
        };
        catch_unwind(AssertUnwindSafe(|| f(&mut **guard)))
            .unwrap_or_else(|_| Err(ViewerError::new(ErrorKind::Internal, "clipboard panic")))
    }

    pub(super) fn copy_image_to_clipboard(&mut self, image: &ClipImage) {
        match self.with_clipboard(|c| c.set_image(image)) {
            Ok(()) => self
                .viewer
                .note_copied(self.clip_kind.unwrap_or(ClipKind::Image)),
            Err(e) => self.viewer.set_notice(Notice::ClipboardFailed(e.kind)),
        }
    }

    pub(super) fn copy_files_to_clipboard(&mut self, files: &[PathBuf]) {
        match self.with_clipboard(|c| c.set_files(files)) {
            Ok(()) => self.viewer.note_copied(ClipKind::File),
            Err(e) => self.viewer.set_notice(Notice::ClipboardFailed(e.kind)),
        }
    }

    /// 클립보드의 비트맵을 작업 스레드에서 읽고(`arboard`가 OS 쪽 디코드를 한다: macOS TIFF·Windows PNG/DIB — 패닉은 잡아 알림으로),
    /// 설정 한도로 검사·PNG 변환·임시 파일 쓰기를 한 뒤 그 파일을 연다(A4, 보안 M3).
    pub(super) fn paste_open(&mut self) {
        let (temp, clip) = (Arc::clone(&self.temp), Arc::clone(&self.clipboard));
        let limits = self.settings.limits();
        let started = self.spawn_bg("tailview-paste", move || {
            let read = catch_unwind(AssertUnwindSafe(|| lock(&clip).get_image()))
                .unwrap_or_else(|_| Err(ViewerError::new(ErrorKind::Internal, "clipboard panic")));
            let made = read.and_then(|raw| {
                let png = bitmap_to_png(&raw, &limits)?;
                lock(&temp).write("png", &png)
            });
            BgDone::Pasted(made)
        });
        if !started {
            self.viewer
                .set_notice(Notice::ClipboardFailed(ErrorKind::Internal));
        }
    }

    // ---- 보이는 그대로 저장 ----

    pub(super) fn save_image_bg(&mut self, image: Arc<ClipImage>, path: PathBuf, replace: bool) {
        let started = self.spawn_bg("tailview-save", move || BgDone::Saved {
            result: save_image(&image, &path, replace),
            path,
            replace,
        });
        if !started {
            self.viewer
                .set_notice(Notice::SaveFailed(ErrorKind::Internal));
        }
    }

    // ---- 끝난 작업 반영·대화상자 ----

    /// 작업 스레드의 결과를 반영한다.
    pub(super) fn poll_bg(&mut self) {
        while let Ok(done) = self.bg_rx.try_recv() {
            match done {
                BgDone::Editor(Ok(())) | BgDone::Saved { result: Ok(_), .. } => {
                    if matches!(done, BgDone::Saved { .. }) {
                        self.viewer.set_notice(Notice::ImageSaved);
                    }
                }
                BgDone::Editor(Err(e)) => self.viewer.set_notice(Notice::EditorFailed(e.kind)),
                BgDone::Saved {
                    result: Err(e),
                    path,
                    replace,
                } => {
                    if e.kind == ErrorKind::AlreadyExists && !replace {
                        // 사용자가 덮어쓰기를 확인해야 한다(기본은 취소).
                        self.files_ui.replace = Some(path);
                    } else {
                        self.viewer.set_notice(Notice::SaveFailed(e.kind));
                    }
                }
                BgDone::Pasted(Ok(path)) => self.open_path(path),
                BgDone::Pasted(Err(e)) if e.kind == ErrorKind::NotFound => {
                    self.viewer.set_notice(Notice::ClipboardNoImage);
                }
                BgDone::Pasted(Err(e)) => self.viewer.set_notice(Notice::ClipboardFailed(e.kind)),
                BgDone::Panicked => self
                    .viewer
                    .set_notice(Notice::FileOpFailed(ErrorKind::Internal)),
            }
        }
    }

    /// 대화상자 요청(폴더 고르기·저장·편집기 고르기)을 프레임 끝에서 처리한다. OS 대화상자가 UI 스레드를 잠시 쥔다(열기
    /// 대화상자와 같다).
    pub(super) fn run_file_dialogs(&mut self) {
        if let Some((slot, send)) = self.pending_pick.take()
            && self.dialogs
        {
            let title = tailview_core::tr(
                self.lang,
                MsgKey::LibraryPickTitle,
                &[("slot", &(slot + 1).to_string())],
            );
            if let Some(dir) = rfd::FileDialog::new().set_title(title).pick_folder() {
                self.set_library(slot, dir, send);
            }
        }
        if let Some(name) = self.pending_save.take()
            && self.dialogs
        {
            let picked = rfd::FileDialog::new()
                .set_title(text(self.lang, MsgKey::SaveDialogTitle))
                .set_file_name(name)
                .add_filter(text(self.lang, MsgKey::FilterPng), &["png"])
                .add_filter(text(self.lang, MsgKey::FilterJpeg), &["jpg", "jpeg"])
                .save_file();
            if let Some(path) = picked {
                self.run(Command::SaveVisibleTo {
                    path,
                    replace: false,
                });
            }
        }
        self.convert_pick_folder();
        if std::mem::take(&mut self.pending_editor_pick) && self.dialogs {
            let picked = rfd::FileDialog::new()
                .set_title(text(self.lang, MsgKey::EditorPickTitle))
                .pick_file();
            if let Some(exe) = picked {
                self.add_editor(exe);
            }
        }
    }

    /// 사용자가 폴더 대화상자에서 고른 폴더를 보관함 칸에 정한다. 보내던 중이었으면(`send`) 이어서 보낸다.
    pub(super) fn set_library(&mut self, slot: usize, dir: PathBuf, send: bool) {
        if !self.viewer.set_library_dir(slot, dir) {
            return self.viewer.set_notice(Notice::LibraryUnavailable(slot + 1));
        }
        if send && let Ok(n) = u8::try_from(slot) {
            self.run(Command::LibrarySend(n));
        }
    }

    /// 사용자가 대화상자에서 고른 실행 파일을 편집기로 등록한다(이름은 파일 이름, 인자는 `{file}`).
    pub(super) fn add_editor(&mut self, exe: PathBuf) {
        let name: String = exe
            .file_stem()
            .map(|n| n.to_string_lossy().chars().take(64).collect())
            .unwrap_or_default();
        let entry = EditorEntry {
            name,
            exe,
            args: "{file}".to_owned(),
        };
        let mut files = self.viewer.file_settings().clone();
        match files.add_editor(entry) {
            Ok(()) => {
                self.viewer.set_file_settings(files);
                self.files_ui.editor_args.clear();
            }
            Err(e) => self.viewer.set_notice(Notice::EditorFailed(e.kind)),
        }
    }

    /// 임시 폴더(편집기용 압축 풀기·붙여넣은 이미지)를 지운다(우리가 만든 것만). 작업 스레드가 쓰는 중이면 기다리지 않고
    /// 보류 표지를 세워 두었다가 다음 프레임에 다시 한다(`retry_temp_cleanup`). `last`(종료)는 기다려서라도 지운다.
    pub(super) fn cleanup_temp(&mut self, last: bool) {
        self.temp_cleanup_pending = false;
        match self.temp.try_lock() {
            Ok(mut t) => t.cleanup(),
            Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner().cleanup(),
            Err(std::sync::TryLockError::WouldBlock) if last => lock(&self.temp).cleanup(),
            Err(std::sync::TryLockError::WouldBlock) => self.temp_cleanup_pending = true,
        }
    }

    /// 미뤄 둔 임시 폴더 정리를 한다.
    pub(super) fn retry_temp_cleanup(&mut self) {
        if self.temp_cleanup_pending {
            self.cleanup_temp(false);
            if self.temp_cleanup_pending {
                self.ctx.request_repaint_after(PROGRESS_REFRESH);
            }
        }
    }

    /// `path`가 우리 임시 폴더(`<임시>/tailview-<16자리 16진>`) 안인가(최근 폴더·마지막으로 본 파일 기록에 남기지 않는다).
    pub(super) fn is_temp_path(&self, path: &std::path::Path) -> bool {
        let Ok(rest) = path.strip_prefix(&self.temp_root) else {
            return false;
        };
        rest.components().next().is_some_and(|c| {
            let name = c.as_os_str().to_string_lossy();
            name.strip_prefix("tailview-")
                .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        })
    }

    /// 목록 번호가 바뀌었으면 목록에서 파생한 상태를 버린다(`Effect::ListChanged`를 놓쳐도 다음 프레임에 맞춘다).
    pub(super) fn sync_list_revision(&mut self) {
        let rev = self.viewer.list_revision();
        if rev != self.seen_list_rev {
            self.seen_list_rev = rev;
            self.thumbs.list_changed();
        }
    }
}

/// 진행 비율(0~1). 전체를 모르면 단계로, 그것도 0이면 0.
pub(super) fn progress_fraction(p: &tailview_core::Progress) -> f32 {
    let ratio = |done: u64, total: u64| {
        if total == 0 {
            0.0
        } else {
            (done as f64 / total as f64).clamp(0.0, 1.0) as f32
        }
    };
    if p.bytes_total > 0 {
        ratio(p.bytes_done, p.bytes_total)
    } else {
        ratio(p.steps_done as u64, p.steps_total as u64)
    }
}
