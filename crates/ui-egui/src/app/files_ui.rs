//! 파일 관리 화면(M8b): 이름 바꾸기 입력창, 북마크 목록 창, 파일 관리 설정 창(보관함 4곳·편집기), 덮어쓰기 확인, 진행 표시.
//! 모든 동작은 코어 명령이다(버튼·키보드가 같은 `Command`를 부른다). 글은 문구 표에서만 온다.

use super::ViewerApp;
use super::dialog::format_size;
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;
use tailview_core::{
    Command, FileSettings, MsgKey, Notice, RenameError, text, tr, validate_editor,
};

/// 이 모듈의 창 상태(코어가 모르는 입력 칸 글·지난 프레임에 떠 있었는가).
#[derive(Default)]
pub(super) struct FilesUi {
    pub rename_text: String,
    rename_shown: bool,
    /// 입력 칸이 초점을 얻은 뒤 확장자를 뺀 이름 몸통만 선택해야 한다(초점을 얻기 전의 선택은 egui가 지운다).
    rename_select: bool,
    settings_shown: bool,
    bookmarks_shown: bool,
    bookmark_cursor_seen: Option<usize>,
    /// 편집기 인자 입력 칸의 초안(설정 창이 열릴 때 코어 값으로 채운다).
    pub editor_args: Vec<String>,
    /// 덮어쓰기 확인을 기다리는 저장 경로.
    pub replace: Option<PathBuf>,
    replace_shown: bool,
}

fn rename_error_text(lang: tailview_core::Lang, e: RenameError) -> String {
    match e {
        RenameError::Name(p) => text(lang, p.msg_key()).to_owned(),
        RenameError::Exists => text(lang, MsgKey::ReasonAlreadyExists).to_owned(),
        RenameError::Other(k) => text(lang, k.msg_key()).to_owned(),
    }
}

impl ViewerApp {
    /// 파일 관리 창들을 그린다(캔버스 위).
    pub(super) fn files_overlays(&mut self, ctx: &egui::Context) {
        self.rename_overlay(ctx);
        self.bookmarks_overlay(ctx);
        self.settings_overlay(ctx);
        self.replace_overlay(ctx);
    }

    /// 파일 관리 창이 키 입력을 가져가는가(캔버스가 키를 코어 키표로 보내지 않아도 되는 경우는 코어가 막으므로, 여기서는
    /// 코어가 모르는 덮어쓰기 확인만 본다).
    pub(super) fn replace_pending(&self) -> bool {
        self.files_ui.replace.is_some()
    }

    // ---- 이름 바꾸기 ----

    fn rename_overlay(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.viewer.rename_dialog().cloned() else {
            self.files_ui.rename_shown = false;
            return;
        };
        let lang = self.lang;
        let first = !self.files_ui.rename_shown;
        self.files_ui.rename_shown = true;
        let input_id = egui::Id::unique("tailview_rename_input");
        if first {
            self.files_ui.rename_text.clone_from(&dialog.original);
            self.files_ui.rename_select = true;
        }
        let mut command = None;
        egui::Modal::new(egui::Id::unique("tailview_rename")).show(ctx, |ui| {
            ui.set_max_width(440.0);
            let title = ui.heading(text(lang, MsgKey::RenameTitle));
            ui.add_space(8.0);
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.files_ui.rename_text)
                    .id(input_id)
                    .hint_text(text(lang, MsgKey::RenameHint))
                    .desired_width(f32::INFINITY),
            );
            edit.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::TextInput,
                    true,
                    text(lang, MsgKey::RenameTitle),
                )
            });
            let _ = title;
            if first {
                edit.request_focus();
            }
            if self.files_ui.rename_select && edit.has_focus() {
                self.files_ui.rename_select = false;
                // 확장자를 뺀 이름 몸통만 선택해 둔다(바로 타이핑하면 이름만 바뀐다).
                let stem_chars = dialog
                    .original
                    .get(..dialog.stem_end)
                    .map_or(0, |s| s.chars().count());
                let mut state = egui::TextEdit::load_state(ui.ctx(), input_id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(stem_chars),
                    )));
                egui::TextEdit::store_state(ui.ctx(), input_id, state);
            }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if edit.lost_focus() && enter {
                command = Some(Command::RenameApply(self.files_ui.rename_text.clone()));
                edit.request_focus();
            }
            if let Some(e) = dialog.error {
                ui.add_space(4.0);
                ui.colored_label(Color32::from_rgb(230, 90, 90), rename_error_text(lang, e));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button(text(lang, MsgKey::ButtonRename)).clicked() {
                    command = Some(Command::RenameApply(self.files_ui.rename_text.clone()));
                }
                if ui.button(text(lang, MsgKey::ButtonCancel)).clicked() {
                    command = Some(Command::RenameCancel);
                }
            });
        });
        // 입력 칸에 초점이 있으면 키표가 쉬므로 Esc는 여기서 받는다(초점이 없으면 키표가 같은 명령을 이미 냈다).
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            command = Some(Command::RenameCancel);
        }
        if let Some(command) = command {
            self.run(command);
        }
    }

    // ---- 북마크 목록 ----

    fn bookmarks_overlay(&mut self, ctx: &egui::Context) {
        let Some(cursor) = self.viewer.bookmark_cursor() else {
            self.files_ui.bookmarks_shown = false;
            self.files_ui.bookmark_cursor_seen = None;
            return;
        };
        self.files_ui.bookmarks_shown = true;
        let lang = self.lang;
        let screen = ctx.content_rect();
        let moved = self.files_ui.bookmark_cursor_seen != Some(cursor);
        self.files_ui.bookmark_cursor_seen = Some(cursor);
        let items = self.viewer.bookmarks().items().to_vec();
        let mut commands: Vec<Command> = Vec::new();
        egui::Window::new(text(lang, MsgKey::BookmarksTitle))
            .id(egui::Id::unique("tailview_bookmarks"))
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .fixed_size(egui::vec2(
                (screen.width() * 0.8).clamp(280.0, 640.0),
                (screen.height() * 0.6).clamp(160.0, 420.0),
            ))
            .show(ctx, |ui| {
                ui.label(RichText::new(text(lang, MsgKey::BookmarksHint)).weak());
                ui.separator();
                if items.is_empty() {
                    ui.label(text(lang, MsgKey::BookmarksEmpty));
                }
                let height = (ui.available_height() - 40.0).max(60.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, b) in items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let place = b
                                    .path
                                    .parent()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_default();
                                // 긴 경로는 `…`로 줄인다(지우기 버튼 자리를 남기고 나머지 폭을 쓴다).
                                let width = (ui.available_width() - 90.0).max(80.0);
                                let row = ui.add_sized(
                                    [width, 0.0],
                                    egui::Button::selectable(
                                        i == cursor,
                                        format!("{}   {place}", b.name),
                                    )
                                    .truncate(),
                                );
                                if moved && i == cursor {
                                    row.scroll_to_me(None);
                                }
                                if row.clicked() {
                                    commands.push(Command::BookmarkOpen(Some(i)));
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .button(text(lang, MsgKey::BookmarkRemoveButton))
                                            .clicked()
                                        {
                                            commands.push(Command::BookmarkRemove(Some(i)));
                                        }
                                    },
                                );
                            });
                        }
                    });
                ui.separator();
                if ui.button(text(lang, MsgKey::ButtonClose)).clicked() {
                    commands.push(Command::BookmarksClose);
                }
            });
        for c in commands {
            self.run(c);
        }
    }

    // ---- 파일 관리 설정(보관함 4곳·편집기·묶기) ----

    fn settings_overlay(&mut self, ctx: &egui::Context) {
        if !self.viewer.file_settings_open() {
            self.files_ui.settings_shown = false;
            return;
        }
        let lang = self.lang;
        let first = !self.files_ui.settings_shown;
        self.files_ui.settings_shown = true;
        let mut files: FileSettings = self.viewer.file_settings().clone();
        if first || self.files_ui.editor_args.len() != files.editors.len() {
            self.files_ui.editor_args = files.editors.iter().map(|e| e.args.clone()).collect();
        }
        let screen = ctx.content_rect();
        let mut changed = false;
        let mut commands: Vec<Command> = Vec::new();
        let mut pick: Option<usize> = None;
        let mut pick_editor = false;
        let mut remove_editor: Option<usize> = None;
        let mut commit_args: Option<usize> = None;
        let group_on = self.viewer.options().group_files;
        let mut group = group_on;
        egui::Window::new(text(lang, MsgKey::FileSettingsTitle))
            .id(egui::Id::unique("tailview_file_settings"))
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .fixed_size(egui::vec2((screen.width() * 0.85).clamp(300.0, 680.0), 0.0))
            .show(ctx, |ui| {
                ui.strong(text(lang, MsgKey::LibrarySection));
                for slot in 0..files.library.len() {
                    ui.horizontal(|ui| {
                        let name = tr(lang, MsgKey::LibrarySlot, &[("n", &(slot + 1).to_string())]);
                        ui.label(name);
                        let shown = files
                            .library
                            .get(slot)
                            .and_then(Option::as_ref)
                            .map(|p| p.display().to_string());
                        // 버튼을 먼저 두고 긴 경로는 남은 칸에서 줄인다(좁은 창에서도 버튼이 찌그러지지 않는다).
                        if ui.button(text(lang, MsgKey::LibraryPick)).clicked() {
                            pick = Some(slot);
                        }
                        if shown.is_some() && ui.button(text(lang, MsgKey::LibraryClear)).clicked()
                        {
                            files.set_library(slot, None);
                            changed = true;
                        }
                        match &shown {
                            Some(p) => ui.add(egui::Label::new(p.as_str()).truncate()),
                            None => ui.add(
                                egui::Label::new(
                                    RichText::new(text(lang, MsgKey::LibraryEmpty)).weak(),
                                )
                                .truncate(),
                            ),
                        };
                    });
                }
                ui.horizontal(|ui| {
                    ui.label(text(lang, MsgKey::LibraryModeLabel));
                    if ui
                        .radio_value(
                            &mut files.library_move,
                            false,
                            text(lang, MsgKey::LibraryModeCopy),
                        )
                        .changed()
                        | ui.radio_value(
                            &mut files.library_move,
                            true,
                            text(lang, MsgKey::LibraryModeMove),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
                ui.separator();
                ui.strong(text(lang, MsgKey::EditorsSection));
                if files.editors.is_empty() {
                    ui.label(RichText::new(text(lang, MsgKey::EditorsEmpty)).weak());
                }
                for (i, e) in files.editors.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, MsgKey::EditorSlot, &[("n", &(i + 1).to_string())]));
                        if ui.button(text(lang, MsgKey::EditorRemove)).clicked() {
                            remove_editor = Some(i);
                        }
                        ui.add(
                            egui::Label::new(format!("{} — {}", e.name, e.exe.display()))
                                .truncate(),
                        );
                    });
                    if let Some(draft) = self.files_ui.editor_args.get_mut(i) {
                        ui.horizontal(|ui| {
                            ui.label(text(lang, MsgKey::EditorArgsLabel));
                            let r = ui.add(
                                egui::TextEdit::singleline(draft).desired_width(f32::INFINITY),
                            );
                            if r.lost_focus() {
                                commit_args = Some(i);
                            }
                        });
                    }
                }
                if files.editors.len() < tailview_core::editor::MAX_EDITORS
                    && ui.button(text(lang, MsgKey::EditorAdd)).clicked()
                {
                    pick_editor = true;
                }
                ui.separator();
                if ui
                    .checkbox(&mut group, text(lang, MsgKey::CmdGroupFiles))
                    .changed()
                {
                    commands.push(Command::ToggleGroupFiles);
                }
                ui.add_space(6.0);
                if ui.button(text(lang, MsgKey::ButtonClose)).clicked() {
                    commands.push(Command::FileSettingsClose);
                }
            });
        // 인자 초안 확정(포커스를 잃을 때): 규칙에 어긋나면 알리고 초안을 코어 값으로 되돌린다.
        if let Some(i) = commit_args {
            let draft = self
                .files_ui
                .editor_args
                .get(i)
                .cloned()
                .unwrap_or_default();
            if let Some(entry) = files.editors.get_mut(i) {
                let old = std::mem::replace(&mut entry.args, draft);
                match validate_editor(entry) {
                    Ok(()) => changed = true,
                    Err(e) => {
                        entry.args = old.clone();
                        if let Some(d) = self.files_ui.editor_args.get_mut(i) {
                            *d = old;
                        }
                        self.viewer.set_notice(Notice::EditorFailed(e.kind));
                    }
                }
            }
        }
        if let Some(i) = remove_editor {
            files.remove_editor(i);
            self.files_ui.editor_args.clear();
            changed = true;
        }
        if changed {
            self.viewer.set_file_settings(files);
        }
        if let Some(slot) = pick {
            self.pending_pick = Some((slot, false));
        }
        self.pending_editor_pick |= pick_editor;
        // 입력 칸에 초점이 있으면 키표가 쉬므로 Esc는 여기서도 받는다.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            commands.push(Command::FileSettingsClose);
        }
        for c in commands {
            self.run(c);
        }
    }

    // ---- 덮어쓰기 확인(보이는 그대로 저장) ----

    fn replace_overlay(&mut self, ctx: &egui::Context) {
        let Some(path) = self.files_ui.replace.clone() else {
            self.files_ui.replace_shown = false;
            return;
        };
        let lang = self.lang;
        let first = !self.files_ui.replace_shown;
        self.files_ui.replace_shown = true;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (mut overwrite, mut cancel) = (false, false);
        egui::Modal::new(egui::Id::unique("tailview_replace")).show(ctx, |ui| {
            ui.set_max_width(380.0);
            ui.heading(text(lang, MsgKey::ReplaceTitle));
            ui.add_space(8.0);
            ui.label(tr(lang, MsgKey::ReplaceBody, &[("name", name.as_str())]));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                // 기본 선택은 취소다.
                let no = ui.button(text(lang, MsgKey::ButtonCancel));
                if first {
                    no.request_focus();
                }
                cancel |= no.clicked();
                overwrite |= ui.button(text(lang, MsgKey::ButtonOverwrite)).clicked();
            });
        });
        cancel |= ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if overwrite {
            self.files_ui.replace = None;
            self.run(Command::SaveVisibleTo {
                path,
                replace: true,
            });
        } else if cancel {
            self.files_ui.replace = None;
        }
    }

    // ---- 진행 표시 ----

    /// 파일 작업이 돌고 있으면 아래에 진행 줄(진행 막대·취소 버튼)을 낸다.
    pub(super) fn fileop_banner(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.fileop_progress() else {
            return;
        };
        let lang = self.lang;
        let mut cancel = false;
        egui::Panel::bottom("tailview_fileop")
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(24, 64, 110))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let label = tr(
                        lang,
                        MsgKey::FileOpRunning,
                        &[
                            ("done", &p.steps_done.to_string()),
                            ("total", &p.steps_total.to_string()),
                        ],
                    );
                    let sizes = format!(
                        "{} / {}",
                        format_size(p.bytes_done),
                        format_size(p.bytes_total)
                    );
                    ui.label(
                        RichText::new(format!("{label}  ({sizes})"))
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.add(
                        egui::ProgressBar::new(super::files::progress_fraction(&p))
                            .desired_width(180.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        cancel = ui.button(text(lang, MsgKey::ButtonCancel)).clicked();
                    });
                });
            });
        if cancel {
            self.run(Command::CancelFileOp);
        }
    }
}
