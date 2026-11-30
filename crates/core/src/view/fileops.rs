//! `Viewer`의 파일 관리(M8): 이름 바꾸기·완전 삭제·보관함 보내기·묶기·북마크·외부 편집기·클립보드·보이는 그대로 저장.
//! 코어는 파일 시스템 일을 **계획(`Plan`)과 효과(`Effect`)로만** 내고(작업 스레드·클립보드·대화상자는 UI), 결과는
//! `on_fileop_done`으로 돌려받아 목록·캐시·북마크를 고친다. 목록이 바뀔 때마다 `list_revision`이 오르고 `ListChanged`가 나간다.

use super::Viewer;
use crate::bookmark::{AddResult, Bookmark, Bookmarks};
use crate::cancel::CancelToken;
use crate::clipboard::{ClipImage, render_visible};
use crate::collection::Entry;
use crate::color::{ColorPolicy, display_to_srgb};
use crate::command::{Command, Effect};
use crate::editor::EditTarget;
use crate::error::{ErrorKind, ViewerError};
use crate::fileops::{
    FileSettings, NameProblem, Plan, Report, Step, TransferOp, complete_extension, same_file,
    split_name, usable_dir, validate_file_name,
};
use crate::group::{members_on_disk, representatives};
use crate::limits::Limits;
use crate::notice::{ClipKind, Notice};
use crate::pixels::{Frames, PixelBuffer};
use crate::source::{FileStamp, SourceId, stat_stamp};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// 완전 삭제 확인 창이 이만큼 그려진 뒤에야 확정을 받는다(보지 못한 확정 방지, 보안 H1). 프레임 수라 시계에 기대지 않는다.
pub const CONFIRM_ARM_FRAMES: u32 = 20;

/// 이름 바꾸기 입력창이 열려 있다는 상태.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenameDialog {
    /// 지금 이름(입력창의 처음 글).
    pub original: String,
    /// 확장자 앞까지의 바이트 위치(UI가 이름 몸통만 선택해 보인다).
    pub stem_end: usize,
    pub error: Option<RenameError>,
    /// 입력창을 연 파일(확정은 이 파일에 한다: 입력 중 보던 파일이 바뀌어도 엉뚱한 파일을 바꾸지 않는다, 보안 L9).
    pub path: PathBuf,
}

/// 이름 바꾸기를 확정하지 못한 이유(입력창 아래에 보인다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameError {
    Name(NameProblem),
    /// 같은 이름이 이미 있다(덮어쓰지 않는다).
    Exists,
    Other(ErrorKind),
}

#[derive(Debug)]
enum JobKind {
    Rename { old: PathBuf, old_stamp: FileStamp },
    Transfer,
    Erase,
}

#[derive(Debug)]
struct Job {
    id: u64,
    kind: JobKind,
}

#[derive(Debug, Default)]
pub(super) struct FileState {
    pub files: FileSettings,
    pub rename: Option<RenameDialog>,
    pub bookmarks: Bookmarks,
    bookmark_cursor: Option<usize>,
    job: Option<Job>,
    next_job: u64,
    /// 북마크로 압축을 열 때 그 안에서 고를 항목 이름(`drop_files`가 한 번 쓴다).
    pub entry_hint: Option<String>,
    pub list_rev: u64,
    /// 파일 관리 설정 창(보관함·편집기)이 열려 있는가.
    settings_open: bool,
    /// 완전 삭제 확인 창이 실제로 그려진 프레임 수(새 확인이 뜰 때 0). `CONFIRM_ARM_FRAMES`가 차기 전의 확정은 무시한다.
    pub confirm_frames: u32,
    /// 클립보드 복사·보이는 그대로 만들기의 상한(설정의 한도, 기본은 `Limits::default()`).
    pub limits: Limits,
    /// 디코드가 따른 색 정책(내보내기가 모니터 색공간 픽셀을 sRGB로 되돌릴 때 쓴다, D-197).
    pub color: ColorPolicy,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

impl Viewer {
    // ---- 읽기 ----

    /// 복사·저장용 이미지를 만들 때의 크기·메모리 상한(설정에서 낮춘 값). 시작 때 UI가 정한다.
    pub fn set_limits(&mut self, limits: Limits) {
        self.fm.limits = limits;
    }
    /// 디코드 서비스에 준 색 정책과 같은 값(시작 때 UI가 정한다). `Display` 모드에서 복사·저장이 sRGB 픽셀을 내보내게 한다.
    pub fn set_color_policy(&mut self, policy: ColorPolicy) {
        self.fm.color = policy;
    }
    /// 파일 관리 설정(보관함·묶기 우선순위·편집기).
    pub fn file_settings(&self) -> &FileSettings {
        &self.fm.files
    }
    /// 설정을 꽂는다(시작 때, 그리고 UI가 대화상자에서 고른 값을 저장한 뒤).
    pub fn set_file_settings(&mut self, files: FileSettings) {
        self.fm.files = files;
    }
    /// UI가 폴더 대화상자에서 사용자가 직접 고른 폴더를 보관함 `slot`(0부터)에 정한다. 쓸 수 없는 폴더면 `false`.
    pub fn set_library_dir(&mut self, slot: usize, dir: PathBuf) -> bool {
        usable_dir(&dir) && self.fm.files.set_library(slot, Some(dir))
    }
    /// 이름 바꾸기 입력창(열려 있으면).
    pub fn rename_dialog(&self) -> Option<&RenameDialog> {
        self.fm.rename.as_ref()
    }
    /// 파일 작업이 돌고 있는가.
    pub fn fileop_running(&self) -> bool {
        self.fm.job.is_some()
    }
    /// 목록의 구성이 바뀔 때마다 오르는 번호. UI는 이 번호가 바뀌면 목록에서 파생한 상태(썸네일 요구 서명 등)를 버린다.
    pub fn list_revision(&self) -> u64 {
        self.fm.list_rev
    }
    /// UI가 완전 삭제 확인 창을 한 프레임 그렸다고 알린다. 그려진 프레임이 쌓여야 확정이 받아들여진다.
    pub fn note_confirm_drawn(&mut self) {
        if self.pending_delete.as_ref().is_some_and(|c| c.permanent) {
            self.fm.confirm_frames = self.fm.confirm_frames.saturating_add(1);
        }
    }
    /// 완전 삭제 확정을 받을 수 있는가(확인 창이 충분히 그려졌다).
    pub fn confirm_armed(&self) -> bool {
        self.pending_delete.as_ref().is_some_and(|c| c.permanent)
            && self.fm.confirm_frames >= CONFIRM_ARM_FRAMES
    }
    /// 파일 관리 설정 창이 열려 있는가.
    pub fn file_settings_open(&self) -> bool {
        self.fm.settings_open
    }
    pub fn bookmarks(&self) -> &Bookmarks {
        &self.fm.bookmarks
    }
    /// 북마크 목록 창이 열려 있으면 커서 위치.
    pub fn bookmark_cursor(&self) -> Option<usize> {
        self.fm.bookmark_cursor
    }
    /// 시작 때 읽은 북마크를 꽂는다.
    pub fn set_bookmarks(&mut self, b: Bookmarks) {
        self.fm.bookmarks = b;
    }

    pub fn can_rename(&self) -> bool {
        self.fm.job.is_none()
            && self.pending_delete.is_none()
            && self.fm.rename.is_none()
            && matches!(
                self.source,
                Some(SourceId::File { .. } | SourceId::ArchiveEntry { .. })
            )
    }
    pub fn can_delete_permanent(&self) -> bool {
        self.fm.job.is_none()
            && self.pending_delete.is_none()
            && matches!(self.source, Some(SourceId::File { .. }))
    }
    pub fn can_send_file(&self) -> bool {
        self.fm.job.is_none()
            && self.pending_delete.is_none()
            && matches!(
                self.source,
                Some(SourceId::File { .. } | SourceId::ArchiveEntry { .. })
            )
    }
    pub fn can_bookmark(&self) -> bool {
        matches!(
            self.source,
            Some(SourceId::File { .. } | SourceId::ArchiveEntry { .. })
        )
    }
    pub fn editor_configured(&self, slot: usize) -> bool {
        self.fm.files.editors.get(slot).is_some()
    }

    // ---- 묶기 ----

    /// 목록에 넣을 항목 중 묶음의 대표만 남긴다(지금 연 파일은 항상 남는다). 꺼져 있으면 그대로.
    pub(super) fn grouped(&self, entries: Vec<Entry>) -> Vec<Entry> {
        let cfg = self.fm.files.group_config(self.options.group_files);
        representatives(entries, &cfg, self.source.as_ref())
    }

    /// 파일 하나와 같은 묶음의 숨은 짝들을 삭제 대상으로 잡는다(켜져 있을 때만).
    pub(super) fn group_targets(&self, path: &Path) -> Vec<crate::delete::DeleteTarget> {
        let cfg = self.fm.files.group_config(self.options.group_files);
        members_on_disk(path, &cfg)
            .iter()
            .filter(|p| p.as_path() != path)
            .filter_map(|p| crate::delete::DeleteTarget::capture(p).ok())
            .collect()
    }

    fn bump_list(&mut self) -> Effect {
        self.fm.list_rev += 1;
        Effect::ListChanged
    }

    // ---- 명령 ----

    pub(super) fn files_execute(&mut self, c: Command) -> Vec<Effect> {
        match c {
            Command::Rename => self.open_rename(),
            Command::RenameApply(text) => self.apply_rename_text(&text),
            Command::RenameCancel => {
                self.fm.rename = None;
                Vec::new()
            }
            Command::DeletePermanent => {
                self.ask_delete_kind(true);
                Vec::new()
            }
            Command::DeletePermanentConfirm => self.confirm_permanent(),
            Command::LibrarySend(n) => self.library_send(usize::from(n)),
            Command::ToggleGroupFiles => self.toggle_group_files(),
            Command::CancelFileOp => self
                .fm
                .job
                .as_ref()
                .map(|j| vec![Effect::CancelFileOp(j.id)])
                .unwrap_or_default(),
            Command::FileSettingsToggle => {
                self.fm.settings_open = !self.fm.settings_open;
                Vec::new()
            }
            Command::FileSettingsClose => {
                self.fm.settings_open = false;
                Vec::new()
            }
            Command::BookmarkToggle => self.bookmark_toggle(),
            Command::BookmarksToggle => {
                self.fm.bookmark_cursor = match self.fm.bookmark_cursor {
                    Some(_) => None,
                    None => Some(0),
                };
                Vec::new()
            }
            Command::BookmarksClose => {
                self.fm.bookmark_cursor = None;
                Vec::new()
            }
            Command::BookmarkStep(d) => {
                let last = self.fm.bookmarks.len().saturating_sub(1);
                if let Some(c) = self.fm.bookmark_cursor.as_mut() {
                    *c = c.saturating_add_signed(isize::from(d)).min(last);
                }
                Vec::new()
            }
            Command::BookmarkOpen(i) => self.bookmark_open(i),
            Command::BookmarkRemove(i) => self.bookmark_remove(i),
            Command::OpenEditor(n) => self.open_editor(usize::from(n)),
            Command::CopyImage => self.copy_image(),
            Command::CopyVisible => self.copy_visible(),
            Command::CopyFile => match &self.source {
                Some(SourceId::File { path }) => vec![Effect::CopyFiles(vec![path.clone()])],
                _ => self.nothing_to_copy(),
            },
            Command::CopyPath => self.copy_path(),
            Command::PasteOpen => vec![Effect::ReadClipboardImage],
            Command::SaveVisible => self.ask_save_visible(),
            Command::SaveVisibleTo { path, replace } => self.save_visible_to(path, replace),
            _ => Vec::new(),
        }
    }

    fn nothing_to_copy(&mut self) -> Vec<Effect> {
        self.notice = Some(Notice::NothingToCopy);
        Vec::new()
    }

    fn start_job(&mut self, kind: JobKind, plan: Plan) -> Vec<Effect> {
        if self.fm.job.is_some() {
            self.notice = Some(Notice::FileOpBusy);
            return Vec::new();
        }
        self.fm.next_job += 1;
        let id = self.fm.next_job;
        self.fm.job = Some(Job { id, kind });
        self.notice = None;
        vec![Effect::RunFileOp { id, plan }]
    }

    /// 시험 전용: 번호가 `id`인 이름 바꾸기 작업(`old`가 대상)이 돌고 있는 것으로 만든다.
    #[cfg(test)]
    pub(super) fn fm_test_rename_job(&mut self, id: u64, old: PathBuf) {
        let old_stamp = stat_stamp(&SourceId::File { path: old.clone() }).unwrap_or(FileStamp {
            len: 0,
            mtime: None,
        });
        self.fm.job = Some(Job {
            id,
            kind: JobKind::Rename { old, old_stamp },
        });
    }

    /// UI가 작업을 시작하지 못했다(스레드 생성 실패 등): 작업 표시를 걷고 알린다.
    pub fn fileop_failed_to_start(&mut self, id: u64, kind: ErrorKind) {
        if self.fm.job.as_ref().is_some_and(|j| j.id == id) {
            self.fm.job = None;
            self.notice = Some(Notice::FileOpFailed(kind));
        }
    }

    // ---- 이름 바꾸기 ----

    fn open_rename(&mut self) -> Vec<Effect> {
        if self.in_archive() {
            self.notice = Some(Notice::RenameArchive);
            return Vec::new();
        }
        let Some(SourceId::File { path }) = &self.source else {
            return Vec::new();
        };
        let original = name_of(path);
        let stem_end = split_name(&original).0.len();
        self.fm.rename = Some(RenameDialog {
            original,
            stem_end,
            error: None,
            path: path.clone(),
        });
        Vec::new()
    }

    fn set_rename_error(&mut self, e: RenameError) {
        if let Some(d) = self.fm.rename.as_mut() {
            d.error = Some(e);
        }
    }

    fn apply_rename_text(&mut self, text: &str) -> Vec<Effect> {
        let Some((original, path)) = self
            .fm
            .rename
            .as_ref()
            .map(|d| (d.original.clone(), d.path.clone()))
        else {
            return Vec::new();
        };
        let new = complete_extension(&original, text.trim());
        if let Err(p) = validate_file_name(&new) {
            self.set_rename_error(RenameError::Name(p));
            return Vec::new();
        }
        // 입력창을 연 파일이 아직 목록의 보던 파일이어야 한다(아니면 아무것도 바꾸지 않고 닫는다).
        if self.source.as_ref() != Some(&SourceId::File { path: path.clone() }) {
            self.fm.rename = None;
            self.notice = Some(Notice::FileOpFailed(ErrorKind::SourceChanged));
            return Vec::new();
        }
        if new == original {
            self.fm.rename = None; // 바뀐 것이 없다
            return Vec::new();
        }
        match Plan::rename(&path, &new) {
            Ok(plan) => {
                self.fm.rename = None;
                let id = SourceId::File { path: path.clone() };
                let old_stamp = (self.list.stamp_of(&id).cloned())
                    .or_else(|| self.current_stamp.clone())
                    .or_else(|| stat_stamp(&id))
                    .unwrap_or(FileStamp {
                        len: 0,
                        mtime: None,
                    });
                let kind = JobKind::Rename {
                    old: path,
                    old_stamp,
                };
                self.start_job(kind, plan)
            }
            Err(e) => {
                self.set_rename_error(match e.kind {
                    ErrorKind::AlreadyExists => RenameError::Exists,
                    k => RenameError::Other(k),
                });
                Vec::new()
            }
        }
    }

    /// 이름 바꾸기가 끝난 뒤 목록·캐시·썸네일·북마크를 새 이름에 맞춘다.
    fn apply_rename(&mut self, old: PathBuf, old_stamp: FileStamp, new: PathBuf) -> Vec<Effect> {
        let (old_id, new_id) = (
            SourceId::File { path: old.clone() },
            SourceId::File { path: new.clone() },
        );
        let stamp = stat_stamp(&new_id).unwrap_or_else(|| old_stamp.clone());
        let in_list = self
            .list
            .rename_entry(&old_id, Entry::file(new.clone(), stamp));
        let was_current = self.source.as_ref() == Some(&old_id);
        if self.scan_root.is_some() {
            self.delete_epoch += 1;
            self.deleted.insert(old.clone(), self.delete_epoch);
        }
        self.cache.remove_source(&old_id);
        self.rejected.remove(&old_id);
        self.dims.remove(&old_id);
        let mut effects = vec![Effect::ForgetThumb {
            id: old_id,
            stamp: old_stamp,
        }];
        if self.fm.bookmarks.rename_path(&old, &new) {
            effects.push(Effect::SaveBookmarks);
        }
        effects.push(self.bump_list());
        if was_current && in_list {
            self.source = Some(new_id.clone());
            self.list.select(&new_id);
            effects.extend(self.show_current());
        } else if was_current {
            effects.extend(self.open(new));
        } else {
            self.refresh_focus();
            effects.push(Effect::DemandChanged);
        }
        effects
    }

    // ---- 삭제(휴지통 확인 이후) ----

    /// 완전 삭제 확인을 받았다: 같은 파일일 때만 지우는 계획을 작업으로 돌린다.
    fn confirm_permanent(&mut self) -> Vec<Effect> {
        // 창이 그려지기 전(같은 프레임에 Shift+Delete·Shift+Enter가 같이 온 경우 등)의 확정은 무시한다.
        if !self.confirm_armed() {
            return Vec::new();
        }
        let Some(c) = self.pending_delete.take_if(|c| c.permanent) else {
            return Vec::new();
        };
        let mut targets = vec![c.target];
        targets.extend(c.extras);
        self.start_job(JobKind::Erase, Plan::erase(targets))
    }

    /// 파일 하나가 이 목록에서 사라졌다(휴지통·완전 삭제·옮기기). 보던 파일이면 다음(없으면 이전)으로 간다.
    pub(super) fn file_gone(
        &mut self,
        path: PathBuf,
        len: u64,
        mtime: Option<SystemTime>,
    ) -> Vec<Effect> {
        if self.scan_root.is_some() {
            self.delete_epoch += 1;
            self.deleted.insert(path.clone(), self.delete_epoch);
        }
        let id = SourceId::File { path };
        self.cache.remove_source(&id);
        self.rejected.remove(&id);
        let forget = Effect::ForgetThumb {
            id: id.clone(),
            stamp: FileStamp { len, mtime },
        };
        let is_current = self.source.as_ref() == Some(&id);
        let mut effects = if is_current && self.list.select(&id) {
            // 다음 항목, 없으면 이전. 목록이 비면 빈 화면.
            if self.list.remove_current().is_some() {
                self.show_current()
            } else {
                self.close()
            }
        } else if is_current {
            self.close()
        } else if self.list.remove_id(&id) {
            self.refresh_focus();
            vec![Effect::DemandChanged]
        } else {
            Vec::new()
        };
        effects.push(forget);
        effects.push(self.bump_list());
        effects
    }

    // ---- 보관함 ----

    fn library_send(&mut self, slot: usize) -> Vec<Effect> {
        let Some(dir) = self.fm.files.library.get(slot).cloned().flatten() else {
            return vec![Effect::PickLibraryFolder(slot)];
        };
        if !usable_dir(&dir) {
            self.notice = Some(Notice::LibraryUnavailable(slot + 1));
            return Vec::new();
        }
        let moving = self.fm.files.library_move;
        let planned = match self.source.clone() {
            Some(SourceId::File { path }) => {
                let cfg = self.fm.files.group_config(self.options.group_files);
                let op = if moving {
                    TransferOp::Move
                } else {
                    TransferOp::Copy
                };
                Plan::transfer(op, &members_on_disk(&path, &cfg), &dir)
            }
            Some(id @ SourceId::ArchiveEntry { .. }) => {
                let name = self
                    .current_entry()
                    .map(|e| e.display_name)
                    .unwrap_or_default();
                let len = self.current_stamp.as_ref().map_or(0, |s| s.len);
                Plan::extract(id, &name, len, &dir)
            }
            _ => return Vec::new(),
        };
        match planned {
            Ok(plan) => {
                let archive = self.in_archive();
                let effects = self.start_job(JobKind::Transfer, plan);
                if archive && moving && !effects.is_empty() {
                    self.notice = Some(Notice::SentFromArchive);
                }
                effects
            }
            Err(e) => {
                self.notice = Some(Notice::FileOpFailed(e.kind));
                Vec::new()
            }
        }
    }

    // ---- 작업 결과 ----

    /// 파일 작업이 끝났다(UI가 `FileOpTask`의 결과를 넘긴다). 낡은 번호는 무시한다.
    pub fn on_fileop_done(&mut self, id: u64, report: &Report) -> Vec<Effect> {
        let Some(job) = self.fm.job.take_if(|j| j.id == id) else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        for done in &report.done {
            match (&job.kind, &done.step) {
                (JobKind::Rename { old, old_stamp }, Step::Rename { .. }) => {
                    if let Some(new) = &done.path {
                        effects.extend(self.apply_rename(
                            old.clone(),
                            old_stamp.clone(),
                            new.clone(),
                        ));
                    }
                }
                (
                    _,
                    Step::Move {
                        from, len, mtime, ..
                    },
                ) => effects.extend(self.file_gone(from.clone(), *len, *mtime)),
                (_, Step::Erase { target }) => {
                    effects.extend(self.file_gone(target.path.clone(), target.len, target.mtime));
                }
                _ => {}
            }
        }
        let op = report.done.first().map(|d| d.step.op_kind());
        self.notice = match report.failed.first() {
            Some((_, e))
                if e.kind == ErrorKind::SourceChanged
                    && op.is_none()
                    && matches!(job.kind, JobKind::Erase) =>
            {
                Some(Notice::DeleteChanged)
            }
            Some((_, e)) => Some(Notice::FileOpFailed(e.kind)),
            None if report.cancelled && report.done.is_empty() => Some(Notice::FileOpCancelled),
            None => op.map(|op| Notice::FileOpDone {
                op,
                count: report.done.len(),
            }),
        };
        effects
    }

    // ---- 묶기 전환 ----

    fn toggle_group_files(&mut self) -> Vec<Effect> {
        self.options.group_files = !self.options.group_files;
        let mut effects = vec![self.bump_list()];
        if let Some((dir, _)) = self.scan_root.clone() {
            // 폴더에서 온 목록은 다시 훑어야 숨겼던 짝이 돌아온다.
            self.deleted.clear();
            self.scanning = Some(self.list.len());
            effects.push(Effect::ScanFolder {
                dir,
                recursive: self.recursive,
            });
        } else if self.options.group_files {
            let keep = self.current_entry();
            let entries = self.grouped(self.list.entries().to_vec());
            self.list.replace(entries, keep);
            self.refresh_focus();
            effects.push(Effect::DemandChanged);
        }
        effects
    }

    // ---- 북마크 ----

    fn bookmark_target(&self) -> Option<(PathBuf, Option<String>, String)> {
        match self.source.as_ref()? {
            SourceId::File { path } => Some((path.clone(), None, name_of(path))),
            SourceId::ArchiveEntry { archive, .. } => {
                let entry = self.current_entry()?.display_name;
                let name = format!("{} › {entry}", name_of(archive));
                Some((archive.clone(), Some(entry), name))
            }
            SourceId::Memory { .. } => None,
        }
    }

    fn bookmark_toggle(&mut self) -> Vec<Effect> {
        let Some((path, entry, name)) = self.bookmark_target() else {
            self.notice = Some(Notice::BookmarkUnavailable);
            return Vec::new();
        };
        if self.fm.bookmarks.remove_matching(&path, entry.as_deref()) {
            self.notice = Some(Notice::BookmarkRemoved);
            return vec![Effect::SaveBookmarks];
        }
        let b = Bookmark {
            path,
            entry,
            name: name
                .chars()
                .take(crate::bookmark::MAX_NAME_BYTES / 4)
                .collect(),
            added: now_secs(),
        };
        match self.fm.bookmarks.add(b) {
            AddResult::Added => {
                self.notice = Some(Notice::BookmarkAdded);
                vec![Effect::SaveBookmarks]
            }
            AddResult::Full => {
                self.notice = Some(Notice::BookmarksFull);
                Vec::new()
            }
            AddResult::AlreadyThere => Vec::new(),
        }
    }

    fn bookmark_index(&self, i: Option<usize>) -> Option<usize> {
        i.or(self.fm.bookmark_cursor)
            .filter(|&i| i < self.fm.bookmarks.len())
    }

    fn bookmark_open(&mut self, i: Option<usize>) -> Vec<Effect> {
        let Some(b) = self
            .bookmark_index(i)
            .and_then(|i| self.fm.bookmarks.items().get(i))
            .cloned()
        else {
            return Vec::new();
        };
        self.fm.bookmark_cursor = None;
        // 파일이 아직 있는가(링크·폴더가 아닌 일반 파일). 거부 경로(UNC·장치)는 파일 시스템을 만지기 전에 막는다(보안 L7).
        let exists = !crate::source::is_rejected_path(&b.path)
            && std::fs::metadata(crate::fileops::long_path(&b.path)).is_ok_and(|m| m.is_file());
        if !exists {
            self.notice = Some(Notice::BookmarkMissing);
            return Vec::new();
        }
        self.fm.entry_hint = b.entry;
        vec![Effect::OpenPath(b.path)]
    }

    fn bookmark_remove(&mut self, i: Option<usize>) -> Vec<Effect> {
        let Some(i) = self.bookmark_index(i) else {
            return Vec::new();
        };
        self.fm.bookmarks.remove(i);
        if let Some(c) = self.fm.bookmark_cursor.as_mut() {
            *c = (*c).min(self.fm.bookmarks.len().saturating_sub(1));
        }
        vec![Effect::SaveBookmarks]
    }

    // ---- 외부 편집기 ----

    fn open_editor(&mut self, slot: usize) -> Vec<Effect> {
        let Some(editor) = self.fm.files.editors.get(slot).cloned() else {
            self.notice = Some(Notice::EditorNotSet);
            return Vec::new();
        };
        let target = match &self.source {
            Some(SourceId::File { path }) => Some(EditTarget::File(path.clone())),
            Some(id @ SourceId::ArchiveEntry { .. }) => {
                let name = self
                    .current_entry()
                    .map(|e| e.display_name)
                    .unwrap_or_default();
                Some(EditTarget::Entry {
                    id: id.clone(),
                    name,
                })
            }
            _ => None,
        };
        vec![Effect::LaunchEditor { editor, target }]
    }

    // ---- 클립보드·저장 ----

    /// 지금 보이는 한 장의 (버퍼, 방향 포함 배치, 버퍼가 모니터 색공간인가). 두 쪽·웹툰은 리드 한 장.
    fn shown_buffer(&self) -> Option<(&PixelBuffer, crate::view::Placement, bool)> {
        let placement = self.layout().into_iter().next()?;
        let img = self.full_img.as_ref().or(self.image.as_ref())?;
        let (buf, monitor) = match &img.frames {
            Frames::Still(p) => (p, img.color.display_space),
            Frames::Animated(a) => (&**a.poster(), false), // 애니메이션 프레임은 색 변환을 하지 않는다(D-169)
        };
        Some((buf, placement, monitor))
    }

    /// 모니터 색공간 픽셀이면 sRGB로 되돌린다(`Display` 모드의 복사·저장, D-197). 그 밖에는 그대로다.
    fn srgb_for_export(&self, mut img: ClipImage, monitor: bool) -> Result<ClipImage, ViewerError> {
        if monitor
            && let Cow::Owned(px) = display_to_srgb(
                &img.rgba,
                img.width,
                &self.fm.color,
                &CancelToken::default(),
            )?
        {
            img.rgba = px;
        }
        Ok(img)
    }

    fn copy_image(&mut self) -> Vec<Effect> {
        let Some((buf, placement, monitor)) = self.shown_buffer() else {
            return self.nothing_to_copy();
        };
        let made = ClipImage::from_buffer(buf, placement.orientation, &self.fm.limits)
            .and_then(|img| self.srgb_for_export(img, monitor));
        match made {
            Ok(img) => vec![Effect::CopyImage(Arc::new(img))],
            Err(e) => {
                self.notice = Some(Notice::ClipboardFailed(e.kind));
                Vec::new()
            }
        }
    }

    fn visible_image(&self) -> Result<ClipImage, ViewerError> {
        let none = || ViewerError::new(ErrorKind::NotFound, "nothing shown");
        let (buf, p, monitor) = self.shown_buffer().ok_or_else(none)?;
        if self.layout().len() != 1 {
            return Err(none()); // 두 쪽·웹툰은 한 장이 아니다
        }
        let vp = self.viewport();
        let img = render_visible(
            buf,
            p.orientation,
            p.rect,
            vp.size,
            vp.pixels_per_point,
            &self.fm.limits,
        )?;
        self.srgb_for_export(img, monitor)
    }

    fn copy_visible(&mut self) -> Vec<Effect> {
        match self.visible_image() {
            Ok(img) => vec![Effect::CopyImage(Arc::new(img))],
            Err(e) if e.kind == ErrorKind::NotFound => self.nothing_to_copy(),
            Err(e) => {
                self.notice = Some(Notice::ClipboardFailed(e.kind));
                Vec::new()
            }
        }
    }

    fn copy_path(&mut self) -> Vec<Effect> {
        match &self.source {
            Some(SourceId::File { path } | SourceId::ArchiveEntry { archive: path, .. }) => {
                vec![Effect::CopyText(path.to_string_lossy().into_owned())]
            }
            _ => self.nothing_to_copy(),
        }
    }

    fn ask_save_visible(&mut self) -> Vec<Effect> {
        let base = self
            .current_entry()
            .map(|e| e.display_name)
            .unwrap_or_default();
        let stem = split_name(&base).0;
        let stem = if stem.is_empty() { "image" } else { stem };
        vec![Effect::ShowSaveDialog {
            suggested: crate::fileops::sanitize_entry_name(&format!("{stem}-view.png")),
        }]
    }

    fn save_visible_to(&mut self, path: PathBuf, replace: bool) -> Vec<Effect> {
        // 원본을 덮어쓰지 않는다(같은 파일이면 거부).
        if let Some(SourceId::File { path: src } | SourceId::ArchiveEntry { archive: src, .. }) =
            &self.source
            && same_file(src, &path)
        {
            self.notice = Some(Notice::SaveFailed(ErrorKind::SameFile));
            return Vec::new();
        }
        match self.visible_image() {
            Ok(img) => vec![Effect::SaveImage {
                image: Arc::new(img),
                path,
                replace,
            }],
            Err(e) if e.kind == ErrorKind::NotFound => self.nothing_to_copy(),
            Err(e) => {
                self.notice = Some(Notice::SaveFailed(e.kind));
                Vec::new()
            }
        }
    }

    /// `ClipKind`의 성공 알림(UI가 클립보드에 실제로 넣은 뒤 부른다).
    pub fn note_copied(&mut self, kind: ClipKind) {
        self.notice = Some(Notice::ClipboardCopied(kind));
    }
}
