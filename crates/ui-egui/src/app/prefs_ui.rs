//! 환경 설정 창(M15): "단축키" 탭(명령 목록·검색·키 누르기로 지정·충돌 경고·끔·초기화)과 "설정 내보내기·가져오기" 탭. 키 지정은
//! 코어 `KeyOverrides`가 검사하고(충돌·예약 키·상한), 여기서는 입력을 모아 결과를 보일 뿐이다. 창이 떠 있는 동안 일반 단축키는
//! 꺼진다(`handle_keys`): 키 입력은 이 창의 것이다.

use super::ViewerApp;
use eframe::egui::{self, RichText};
use std::time::Instant;
use tailview_core::{BindError, COMMANDS, CommandId, KeyChord, MsgKey, format_chord, text, tr};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Tab {
    #[default]
    Keys,
    General,
    Transfer,
}

#[derive(Default)]
pub(super) struct PrefsUi {
    pub(super) open: bool,
    pub(super) tab: Tab,
    pub(super) search: String,
    /// 키를 기다리는 명령과 "추가"인지(아니면 바꾸기).
    pub(super) capture: Option<(CommandId, bool)>,
    /// 마지막 결과 줄(충돌 경고·내보내기·가져오기 결과).
    pub(super) status: Option<String>,
    pub(super) include_history: bool,
    pub(super) export_requested: bool,
    pub(super) import_requested: bool,
    /// 처음 열린 프레임에 검색 칸으로 초점을 옮긴다.
    focus_search: bool,
    /// 확장자 입력 칸(열 때 설정에서 채운다).
    pub(super) ext_extra: String,
    pub(super) ext_ignore: String,
    /// 설정을 가져온 세션: 다시 시작할 때까지 저장을 멈춘다(가져온 값을 메모리의 옛 값으로 덮지 않는다).
    pub(super) import_applied: bool,
}

fn primary_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    }
}

impl ViewerApp {
    /// 스크린샷용(`--ui prefs-keys|prefs-conflict|prefs-export`, 제어 채널 빌드만): 창을 열고 상태를 만든다.
    #[cfg(feature = "control")]
    pub(super) fn prefs_shot(&mut self, name: &str) {
        use tailview_core::{Key, KeyChord, Mods, find_command};
        let id = |s: &str| find_command(s).map(|d| d.id);
        let chord = |key| KeyChord {
            key,
            mods: Mods::default(),
        };
        self.open_preferences();
        if let (Some(rot), Some(flip)) = (id("view.rotate_cw"), id("view.flip_h")) {
            let _ = self.assign_keys(rot, vec![chord(Key::F(6))]);
            if name == "prefs-conflict" {
                let v = chord(Key::Char('v'));
                self.prefs.status = self
                    .assign_keys(flip, vec![v])
                    .err()
                    .map(|e| self.bind_error_text(e, Some(v)));
            }
        }
        if name == "prefs-export" {
            self.prefs.tab = Tab::Transfer;
            if let Some(dir) = self.settings_dir.clone() {
                self.do_export(&dir.join("tailview-settings.txt"));
            }
        }
    }

    pub(super) fn open_preferences(&mut self) {
        self.prefs.open = true;
        self.prefs.capture = None;
        self.prefs.focus_search = true;
        self.prefs.ext_extra = self.settings.exts.extra_text();
        self.prefs.ext_ignore = self.settings.exts.ignore_text();
    }

    /// 단축키를 바꾼다: 검사는 코어가, 통과하면 키맵을 다시 만들고 저장 표시를 한다.
    pub(super) fn assign_keys(
        &mut self,
        id: CommandId,
        keys: Vec<KeyChord>,
    ) -> Result<(), BindError> {
        let mut next = self.settings.keys.clone();
        next.set(id.as_str(), keys)?;
        self.apply_keys(next);
        Ok(())
    }

    fn apply_keys(&mut self, next: tailview_core::KeyOverrides) {
        if next != self.settings.keys {
            self.keymap = next.keymap();
            self.settings.keys = next;
            self.mark_dirty(Instant::now());
        }
    }

    /// 지정 실패를 사용자 문구로.
    fn bind_error_text(&self, e: BindError, chord: Option<KeyChord>) -> String {
        let lang = self.lang;
        let key = chord.map_or_else(String::new, |c| format_chord(&c, primary_name()));
        match e {
            BindError::Conflict(other) => {
                let name = COMMANDS
                    .iter()
                    .find(|d| d.id == other)
                    .map_or("", |d| text(lang, d.label));
                tr(
                    lang,
                    MsgKey::PrefsErrConflict,
                    &[("key", &key), ("name", name)],
                )
            }
            BindError::Reserved => tr(lang, MsgKey::PrefsErrReserved, &[("key", &key)]),
            BindError::TooMany => tr(
                lang,
                MsgKey::PrefsErrTooMany,
                &[("n", &tailview_core::MAX_KEYS_PER_COMMAND.to_string())],
            ),
            BindError::Locked | BindError::UnknownCommand => {
                text(lang, MsgKey::PrefsErrLocked).to_owned()
            }
        }
    }

    /// 이번 프레임에 눌린 키 조합(보조키만으로는 이벤트가 없다).
    fn pressed_chord(ctx: &egui::Context) -> Option<(egui::Key, KeyChord)> {
        ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat: false,
                    ..
                } => crate::input::chord_from_egui(*key, *modifiers).map(|c| (*key, c)),
                _ => None,
            })
        })
    }

    pub(super) fn prefs_overlay(&mut self, ctx: &egui::Context) {
        if !self.prefs.open {
            return;
        }
        let lang = self.lang;
        // 키 기다리는 중: 눌린 첫 키가 지정할 키(Esc는 취소).
        if let Some((id, add)) = self.prefs.capture
            && let Some((egui_key, chord)) = Self::pressed_chord(ctx)
        {
            self.prefs.capture = None;
            if egui_key != egui::Key::Escape {
                let mut keys = if add {
                    self.settings.keys.keys_for(id)
                } else {
                    Vec::new()
                };
                keys.push(chord);
                self.prefs.status = self
                    .assign_keys(id, keys)
                    .err()
                    .map(|e| self.bind_error_text(e, Some(chord)));
            } else {
                self.prefs.status = None;
            }
        } else if self.prefs.capture.is_none()
            && !ctx.text_edit_focused()
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.prefs.open = false;
            return;
        }
        let screen = ctx.content_rect();
        let mut close = false;
        egui::Window::new(text(lang, MsgKey::PrefsTitle))
            .id(egui::Id::unique("tailview_prefs"))
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .fixed_size(egui::vec2((screen.width() * 0.85).clamp(320.0, 720.0), 0.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tab, key) in [
                        (Tab::Keys, MsgKey::PrefsTabKeys),
                        (Tab::General, MsgKey::PrefsTabGeneral),
                        (Tab::Transfer, MsgKey::PrefsTabTransfer),
                    ] {
                        if ui
                            .selectable_label(self.prefs.tab == tab, text(lang, key))
                            .clicked()
                        {
                            self.prefs.tab = tab;
                            self.prefs.capture = None;
                        }
                    }
                });
                ui.separator();
                match self.prefs.tab {
                    Tab::Keys => self.keys_tab(ui, screen.height()),
                    Tab::General => self.general_tab(ui),
                    Tab::Transfer => self.transfer_tab(ui),
                }
                if let Some(msg) = &self.prefs.status {
                    ui.separator();
                    ui.label(RichText::new(msg.as_str()).strong());
                }
                ui.separator();
                close = ui.button(text(lang, MsgKey::ButtonClose)).clicked();
            });
        if close {
            self.prefs.open = false;
            self.prefs.capture = None;
        }
    }

    fn keys_tab(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let lang = self.lang;
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.prefs.search)
                .hint_text(text(lang, MsgKey::PrefsSearch))
                .desired_width(f32::INFINITY),
        );
        search.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::TextInput, true, text(lang, MsgKey::PrefsSearch))
        });
        if std::mem::take(&mut self.prefs.focus_search) {
            search.request_focus();
        }
        if let Some((id, _)) = self.prefs.capture
            && let Some(d) = COMMANDS.iter().find(|d| d.id == id)
        {
            ui.label(
                RichText::new(tr(
                    lang,
                    MsgKey::PrefsPressKey,
                    &[("name", text(lang, d.label))],
                ))
                .strong(),
            );
        }
        let needle = self.prefs.search.trim().to_lowercase();
        let keys = self.settings.keys.clone();
        let mut action: Option<(CommandId, Action)> = None;
        let list_h = (screen_h * 0.6).max(120.0);
        egui::ScrollArea::vertical()
            .min_scrolled_height(list_h)
            .max_height(list_h)
            .show(ui, |ui| {
                egui::Grid::new("tailview_prefs_keys")
                    .num_columns(3)
                    .striped(true)
                    .spacing(egui::vec2(16.0, 4.0))
                    .show(ui, |ui| {
                        for d in COMMANDS {
                            let label = text(lang, d.label);
                            let shown: Vec<String> = keys
                                .keys_for(d.id)
                                .iter()
                                .map(|k| format_chord(k, primary_name()))
                                .collect();
                            let hay = format!("{label} {} {}", d.id.as_str(), shown.join(" "))
                                .to_lowercase();
                            if !needle.is_empty() && !hay.contains(&needle) {
                                continue;
                            }
                            let custom = keys.is_custom(d.id);
                            let fixed = d.id.as_str() == "kiosk.quit";
                            ui.label(if custom {
                                RichText::new(label).strong()
                            } else {
                                RichText::new(label)
                            });
                            let keys_text = if shown.is_empty() {
                                text(lang, MsgKey::PrefsNoKey).to_owned()
                            } else {
                                shown.join("  /  ")
                            };
                            let mut cell = keys_text;
                            if custom {
                                cell = format!("{cell}  ({})", text(lang, MsgKey::PrefsChanged));
                            }
                            if fixed {
                                cell = format!("{cell}  ({})", text(lang, MsgKey::PrefsFixed));
                            }
                            ui.label(cell);
                            ui.horizontal(|ui| {
                                if fixed {
                                    return;
                                }
                                let capturing = self.prefs.capture.map(|(c, _)| c) == Some(d.id);
                                for (act, key) in [
                                    (Action::Assign, MsgKey::PrefsAssign),
                                    (Action::Add, MsgKey::PrefsAddKey),
                                    (Action::Off, MsgKey::PrefsTurnOff),
                                    (Action::Reset, MsgKey::PrefsResetOne),
                                ] {
                                    if act == Action::Reset && !custom {
                                        continue;
                                    }
                                    let b = ui.selectable_label(
                                        capturing && matches!(act, Action::Assign | Action::Add),
                                        text(lang, key),
                                    );
                                    b.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::Role::Button,
                                            true,
                                            format!("{label}: {}", text(lang, key)),
                                        )
                                    });
                                    if b.clicked() {
                                        action = Some((d.id, act));
                                    }
                                }
                            });
                            ui.end_row();
                        }
                    });
            });
        if let Some((id, act)) = action {
            self.prefs.status = None;
            match act {
                Action::Assign => self.prefs.capture = Some((id, false)),
                Action::Add => self.prefs.capture = Some((id, true)),
                Action::Off => {
                    self.prefs.capture = None;
                    self.prefs.status = self
                        .assign_keys(id, Vec::new())
                        .err()
                        .map(|e| self.bind_error_text(e, None));
                }
                Action::Reset => {
                    self.prefs.capture = None;
                    let mut next = self.settings.keys.clone();
                    next.reset(id.as_str());
                    self.apply_keys(next);
                }
            }
        }
        if !self.settings.keys.is_empty() && ui.button(text(lang, MsgKey::PrefsResetAll)).clicked()
        {
            self.prefs.capture = None;
            self.apply_keys(tailview_core::KeyOverrides::default());
        }
    }

    fn general_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let mut remember = self.settings.remember_window;
        if ui
            .checkbox(&mut remember, text(lang, MsgKey::PrefsRememberWindow))
            .changed()
        {
            self.settings.remember_window = remember;
            if !remember {
                self.settings.window_pos = None;
            }
            self.mark_dirty(Instant::now());
        }
        ui.separator();
        ui.label(text(lang, MsgKey::PrefsRenderer));
        let os = tailview_core::Os::current();
        ui.horizontal(|ui| {
            for c in tailview_core::RendererChoice::ALL
                .into_iter()
                .filter(|c| c.supported_on(os))
            {
                let name = if c == tailview_core::RendererChoice::Auto {
                    text(lang, MsgKey::PrefsRendererAuto)
                } else {
                    c.as_str()
                };
                if ui
                    .selectable_label(self.settings.renderer == c, name)
                    .clicked()
                    && self.settings.renderer != c
                {
                    self.settings.renderer = c;
                    self.mark_dirty(Instant::now());
                }
            }
        });
        ui.label(RichText::new(text(lang, MsgKey::PrefsRestartNote)).weak());
        ui.separator();
        let mut changed = false;
        for (key, buf) in [
            (MsgKey::PrefsExtExtra, &mut self.prefs.ext_extra),
            (MsgKey::PrefsExtIgnore, &mut self.prefs.ext_ignore),
        ] {
            ui.label(text(lang, key));
            let edit = ui.add(
                egui::TextEdit::singleline(buf)
                    .char_limit(512)
                    .desired_width(f32::INFINITY),
            );
            edit.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, text(lang, key))
            });
            changed |= edit.changed();
        }
        ui.label(RichText::new(text(lang, MsgKey::PrefsExtHint)).weak());
        if changed {
            self.apply_ext_text();
        }
    }

    /// 입력 칸의 두 목록을 규칙으로 적용한다. 쓸 수 없는 항목(못 쓰는 글자·길이·실행 파일 형식)은 조용히 사라지지 않게 알린다.
    pub(super) fn apply_ext_text(&mut self) {
        let lang = self.lang;
        let (rules, dropped) =
            tailview_core::ExtRules::parse_report(&self.prefs.ext_extra, &self.prefs.ext_ignore);
        self.prefs.status = (!dropped.is_empty()).then(|| {
            let list: Vec<String> = dropped
                .iter()
                .map(|d| crate::cli::escape_control(d))
                .collect();
            tr(lang, MsgKey::PrefsExtDropped, &[("list", &list.join(", "))])
        });
        self.apply_ext_rules(rules);
    }

    /// 확장자 규칙을 바꾼다: 설정·전역 판정(`is_image_path`)에 반영하고 지금 폴더를 다시 훑게 한다.
    pub(super) fn apply_ext_rules(&mut self, rules: tailview_core::ExtRules) {
        if rules != self.settings.exts {
            tailview_core::set_extension_rules(rules.clone());
            self.settings.exts = rules;
            self.watch.want_rescan();
            self.mark_dirty(Instant::now());
        }
    }

    fn transfer_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.checkbox(
            &mut self.prefs.include_history,
            text(lang, MsgKey::PrefsIncludeHistory),
        );
        ui.horizontal(|ui| {
            if ui.button(text(lang, MsgKey::PrefsExport)).clicked() {
                self.prefs.export_requested = true;
            }
            if ui.button(text(lang, MsgKey::PrefsImport)).clicked() {
                self.prefs.import_requested = true;
            }
        });
    }

    fn transfer_error_text(&self, e: tailview_core::TransferError, key: MsgKey) -> String {
        let why = e.reason_key();
        tr(self.lang, key, &[("why", text(self.lang, why))])
    }

    /// 설정을 파일로 내보낸다(대화상자가 덮어쓰기를 이미 물었으므로 `replace`).
    pub(super) fn do_export(&mut self, path: &std::path::Path) {
        let r = tailview_core::export_settings_file(
            &self.settings,
            path,
            self.prefs.include_history,
            true,
        );
        self.prefs.status = Some(match r {
            Ok(()) => text(self.lang, MsgKey::PrefsExported).to_owned(),
            Err(e) => self.transfer_error_text(e, MsgKey::PrefsExportFailed),
        });
    }

    /// 파일의 설정을 검증한 뒤 한 번에 가져온다(현재 설정은 백업). 실행 중인 화면은 바꾸지 않고, 다시 시작하면 적용된다.
    pub(super) fn do_import(&mut self, path: &std::path::Path) {
        let r = match self.settings_dir.clone() {
            Some(dir) => tailview_core::import_settings_file(&dir, &self.settings, path),
            None => Err(tailview_core::TransferError::Io),
        };
        self.prefs.status = Some(match r {
            Ok(done) => {
                // 이 세션은 더 저장하지 않는다: 메모리의 옛 값이 가져온 설정을 덮지 않게.
                self.prefs.import_applied = true;
                self.settings_dirty = None;
                done.message(self.lang)
            }
            Err(e) => self.transfer_error_text(e, MsgKey::PrefsImportFailed),
        });
    }

    /// 내보내기·가져오기 대화상자 요청을 프레임 끝에서 처리한다.
    pub(super) fn run_prefs_dialogs(&mut self) {
        let lang = self.lang;
        if std::mem::take(&mut self.prefs.export_requested) && self.dialogs {
            let picked = rfd::FileDialog::new()
                .set_title(text(lang, MsgKey::PrefsExportTitle))
                .set_file_name("tailview-settings.txt")
                .save_file();
            if let Some(path) = picked {
                self.do_export(&path);
            }
        }
        if std::mem::take(&mut self.prefs.import_requested) && self.dialogs {
            let picked = rfd::FileDialog::new()
                .set_title(text(lang, MsgKey::PrefsImportTitle))
                .pick_file();
            if let Some(path) = picked {
                self.do_import(&path);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Assign,
    Add,
    Off,
    Reset,
}
