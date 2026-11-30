//! 일괄 변환 대화상자 그리기(M13b). 글은 모두 문구 표에서 온다. 동작은 `Act`로 모아 그린 뒤에 `ViewerApp`이 처리한다(코어 명령
//! `ConvertClose`는 `run`이 변환이 돌고 있을 때 취소 확인으로 바꾼다).

use super::ViewerApp;
use super::convert_form::{SizeMode, option_problem_key};
use super::convert_ui::{ConvertUi, Phase, Problem, RowKind};
use super::dialog::format_size;
use eframe::egui::{self, Color32, RichText};
use tailview_core::convert::{
    BatchError, ItemOutcome, MetaWhy, Note, OnExists, OutFormat, ResizePreset, SkipReason,
    SourceFate, StopReason,
};
use tailview_core::{Command, Lang, MsgKey, text, tr};

/// 한 번의 그리기가 낸 동작.
enum Act {
    Start,
    Cancel,
    Back,
    Close,
    KeepRunning,
    CancelAndClose,
    PickFolder,
    ClearOut,
    ClearAdded,
    SavePreset,
    DeletePreset,
    ApplyPreset(usize),
}

pub(super) fn format_name(lang: Lang, f: OutFormat) -> String {
    match f {
        OutFormat::WebP => text(lang, MsgKey::ConvertFmtWebp).to_owned(),
        OutFormat::Gif => text(lang, MsgKey::ConvertFmtGif).to_owned(),
        other => other.name().to_uppercase(),
    }
}

fn skip_text(lang: Lang, r: SkipReason) -> &'static str {
    text(
        lang,
        match r {
            SkipReason::Exists => MsgKey::SkipExists,
            SkipReason::DuplicateTarget => MsgKey::SkipDuplicateTarget,
            SkipReason::DuplicateInput => MsgKey::SkipDuplicateInput,
        },
    )
}

fn note_text(lang: Lang, n: Note) -> String {
    match n {
        Note::MetaNotCopied(w) => text(
            lang,
            match w {
                MetaWhy::TargetUnsupported => MsgKey::NoteMetaTarget,
                MetaWhy::SourceUnsupported => MsgKey::NoteMetaSource,
                MetaWhy::TooLarge => MsgKey::NoteMetaTooLarge,
                MetaWhy::Malformed => MsgKey::NoteMetaMalformed,
            },
        )
        .to_owned(),
        Note::FirstFrameOnly => text(lang, MsgKey::NoteFirstFrame).to_owned(),
        Note::FirstPageOnly(n) => tr(lang, MsgKey::NoteFirstPage, &[("pages", &n.to_string())]),
        Note::AlphaFlattened => text(lang, MsgKey::NoteAlphaFlattened).to_owned(),
    }
}

pub(super) fn problem_text(lang: Lang, p: &Problem) -> String {
    match p {
        Problem::Form(f) => text(lang, f.msg_key()).to_owned(),
        Problem::NoInputs => text(lang, MsgKey::ConvertInputNone).to_owned(),
        Problem::Spawn => tr(
            lang,
            MsgKey::ConvertStartFailed,
            &[("reason", text(lang, MsgKey::ReasonInternal))],
        ),
        Problem::Batch(BatchError::Options(o)) => text(lang, option_problem_key(*o)).to_owned(),
        Problem::Batch(BatchError::OutDir(e)) => tr(
            lang,
            MsgKey::ConvertStartFailed,
            &[("reason", text(lang, e.kind.msg_key()))],
        ),
        Problem::Batch(BatchError::Internal) => tr(
            lang,
            MsgKey::ConvertStartFailed,
            &[("reason", text(lang, MsgKey::ReasonInternal))],
        ),
        Problem::Batch(BatchError::Cancelled) => tr(
            lang,
            MsgKey::ConvertStartFailed,
            &[("reason", text(lang, MsgKey::ReasonCancelled))],
        ),
        Problem::Batch(BatchError::TooManyItems) => tr(
            lang,
            MsgKey::ConvertInputTruncated,
            &[("max", &tailview_core::convert::MAX_BATCH_ITEMS.to_string())],
        ),
    }
}

fn name_of(p: &std::path::Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// 결과 목록의 한 줄 글자와 중요한 줄인지(빨강).
pub(super) fn row_text(
    lang: Lang,
    c: &ConvertUi,
    idx: usize,
    kind: RowKind,
) -> Option<(String, bool)> {
    let item = c.report.as_ref()?.items.get(idx)?;
    let name = name_of(&item.source);
    let name = name.as_str();
    match (&item.outcome, kind) {
        (ItemOutcome::Failed(e), RowKind::Failed) => Some((
            tr(
                lang,
                MsgKey::ConvertRowFailed,
                &[("name", name), ("reason", text(lang, e.kind.msg_key()))],
            ),
            true,
        )),
        (ItemOutcome::Skipped { reason, .. }, RowKind::Skipped) => Some((
            tr(
                lang,
                MsgKey::ConvertRowSkipped,
                &[("name", name), ("reason", skip_text(lang, *reason))],
            ),
            false,
        )),
        (ItemOutcome::Converted(done), RowKind::Note(n)) => {
            let note = note_text(lang, *done.notes.get(n)?);
            Some((
                tr(
                    lang,
                    MsgKey::ConvertRowNote,
                    &[("name", name), ("note", &note)],
                ),
                false,
            ))
        }
        (ItemOutcome::Converted(done), RowKind::Kept) => match &done.source {
            SourceFate::TrashFailed(e) => Some((
                tr(
                    lang,
                    MsgKey::ConvertRowKept,
                    &[("name", name), ("reason", text(lang, e.kind.msg_key()))],
                ),
                true,
            )),
            _ => None,
        },
        _ => None,
    }
}

/// 결과 요약 줄들(변환·건너뜀·실패·합계 / 취소·중단 / 휴지통).
pub(super) fn summary_lines(lang: Lang, c: &ConvertUi) -> Vec<String> {
    let Some(report) = &c.report else {
        return Vec::new();
    };
    let s = report.summary();
    let mut lines = vec![tr(
        lang,
        MsgKey::ConvertSummary,
        &[
            ("converted", &s.converted.to_string()),
            ("skipped", &s.skipped.to_string()),
            ("failed", &s.failed.to_string()),
            ("size", &format_size(s.bytes_out)),
        ],
    )];
    let unfinished = (s.cancelled + s.aborted).to_string();
    match report.stopped {
        Some(StopReason::Cancelled) => lines.push(tr(
            lang,
            MsgKey::ConvertCancelled,
            &[("count", &unfinished)],
        )),
        Some(StopReason::RepeatedFailure(kind)) => lines.push(tr(
            lang,
            MsgKey::ConvertStopped,
            &[
                ("reason", text(lang, kind.msg_key())),
                ("count", &unfinished),
            ],
        )),
        None => {}
    }
    let trashed = report
        .items
        .iter()
        .filter(
            |i| matches!(&i.outcome, ItemOutcome::Converted(c) if c.source == SourceFate::Trashed),
        )
        .count();
    if trashed > 0 {
        lines.push(tr(
            lang,
            MsgKey::ConvertTrashed,
            &[("count", &trashed.to_string())],
        ));
    }
    if s.trash_failed > 0 {
        lines.push(tr(
            lang,
            MsgKey::ConvertTrashFailed,
            &[("count", &s.trash_failed.to_string())],
        ));
    }
    lines
}

/// 이름표가 붙은 글자 입력 칸(화면 낭독기가 칸 이름을 읽는다). 줄을 만들지 않는다: 부르는 쪽이 `horizontal` 안에 둔다.
fn edit_inline(ui: &mut egui::Ui, label: &str, value: &mut String, width: f32) {
    ui.label(label);
    let r = ui.add(egui::TextEdit::singleline(value).desired_width(width));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
}

fn edit(ui: &mut egui::Ui, label: &str, value: &mut String, width: f32) {
    ui.horizontal(|ui| edit_inline(ui, label, value, width));
}

fn setup(
    ui: &mut egui::Ui,
    lang: Lang,
    c: &mut ConvertUi,
    presets: &[ResizePreset],
    acts: &mut Vec<Act>,
) {
    let first = !c.shown;
    // ---- 입력 ----
    ui.strong(text(lang, MsgKey::ConvertInputs));
    if c.list_count() > 1 || (c.list_count() == 1 && !c.has_current_file()) {
        let n = c.list_count().to_string();
        let r = ui.radio_value(
            &mut c.whole_list,
            true,
            tr(lang, MsgKey::ConvertInputList, &[("count", &n)]),
        );
        if first {
            r.request_focus();
        }
    }
    if c.has_current_file() {
        ui.radio_value(
            &mut c.whole_list,
            false,
            text(lang, MsgKey::ConvertInputFile),
        );
    }
    if !c.added.is_empty() {
        ui.horizontal(|ui| {
            ui.label(tr(
                lang,
                MsgKey::ConvertInputAdded,
                &[("count", &c.added.len().to_string())],
            ));
            if ui.button(text(lang, MsgKey::ConvertInputClear)).clicked() {
                acts.push(Act::ClearAdded);
            }
        });
    }
    let total = c.input_count();
    if total == 0 {
        ui.colored_label(
            Color32::from_rgb(230, 150, 60),
            text(lang, MsgKey::ConvertInputNone),
        );
    } else {
        ui.label(tr(
            lang,
            MsgKey::ConvertInputTotal,
            &[("count", &total.to_string())],
        ));
    }
    if c.truncated {
        ui.label(tr(
            lang,
            MsgKey::ConvertInputTruncated,
            &[("max", &tailview_core::convert::MAX_BATCH_ITEMS.to_string())],
        ));
    }
    if c.left_out > 0 {
        ui.label(tr(
            lang,
            MsgKey::ConvertInputProblems,
            &[("count", &c.left_out.to_string())],
        ));
    }
    ui.label(RichText::new(text(lang, MsgKey::ConvertDropHint)).weak());
    ui.separator();
    // ---- 형식 ----
    let f = &mut c.form;
    egui::ComboBox::from_label(text(lang, MsgKey::ConvertFormat))
        .selected_text(format_name(lang, f.format))
        .show_ui(ui, |ui| {
            for fmt in OutFormat::ALL {
                ui.selectable_value(&mut f.format, fmt, format_name(lang, fmt));
            }
        });
    if f.format.takes_quality() {
        ui.add(egui::Slider::new(&mut f.quality, 1..=100).text(text(lang, MsgKey::ConvertQuality)));
    }
    ui.separator();
    // ---- 크기·여백 ----
    ui.strong(text(lang, MsgKey::ConvertSize));
    ui.radio_value(
        &mut f.size_mode,
        SizeMode::Keep,
        text(lang, MsgKey::ConvertSizeKeep),
    );
    ui.radio_value(
        &mut f.size_mode,
        SizeMode::MaxSide,
        text(lang, MsgKey::ConvertSizeMax),
    );
    if f.size_mode == SizeMode::MaxSide {
        edit(
            ui,
            text(lang, MsgKey::ConvertSizeMax),
            &mut f.max_side,
            80.0,
        );
    }
    ui.radio_value(
        &mut f.size_mode,
        SizeMode::Box,
        text(lang, MsgKey::ConvertSizeBox),
    );
    if f.size_mode == SizeMode::Box {
        ui.horizontal(|ui| {
            for (label, v) in [
                (MsgKey::ConvertWidth, &mut f.width),
                (MsgKey::ConvertHeight, &mut f.height),
            ] {
                ui.label(text(lang, label));
                let r = ui.add(egui::TextEdit::singleline(v).desired_width(70.0));
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::TextInput, true, text(lang, label))
                });
            }
        });
    }
    if f.size_mode != SizeMode::Keep {
        ui.checkbox(&mut f.upscale, text(lang, MsgKey::ConvertUpscale));
        preset_row(ui, lang, c, presets, acts);
    }
    let f = &mut c.form;
    edit(ui, text(lang, MsgKey::ConvertPad), &mut f.pad, 80.0);
    if f.format.can_embed_exif() {
        ui.checkbox(&mut f.copy_exif, text(lang, MsgKey::ConvertCopyExif));
    }
    ui.separator();
    // ---- 저장 위치·이름 ----
    ui.strong(text(lang, MsgKey::ConvertOutput));
    ui.horizontal(|ui| {
        if ui.button(text(lang, MsgKey::ConvertOutPick)).clicked() {
            acts.push(Act::PickFolder);
        }
        if f.out_dir.is_some()
            && ui
                .button(text(lang, MsgKey::ConvertOutBesideClear))
                .clicked()
        {
            acts.push(Act::ClearOut);
        }
        let shown = f.out_dir.as_ref().map_or_else(
            || text(lang, MsgKey::ConvertOutBeside).to_owned(),
            |p| p.display().to_string(),
        );
        ui.add(egui::Label::new(shown).truncate());
    });
    ui.horizontal_wrapped(|ui| {
        edit_inline(ui, text(lang, MsgKey::ConvertPrefix), &mut f.prefix, 90.0);
        edit_inline(ui, text(lang, MsgKey::ConvertSuffix), &mut f.suffix, 90.0);
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(text(lang, MsgKey::ConvertOnExists));
        for (v, key) in [
            (OnExists::Skip, MsgKey::ConvertSkip),
            (OnExists::Rename, MsgKey::ConvertRename),
            (OnExists::Overwrite, MsgKey::ConvertOverwrite),
        ] {
            ui.radio_value(&mut f.on_exists, v, text(lang, key));
        }
    });
    if f.on_exists == OnExists::Overwrite {
        ui.colored_label(
            Color32::from_rgb(230, 150, 60),
            text(lang, MsgKey::ConvertOverwriteWarn),
        );
    }
    ui.separator();
    ui.checkbox(
        &mut f.delete_source,
        text(lang, MsgKey::ConvertDeleteSource),
    );
    ui.label(RichText::new(text(lang, MsgKey::ConvertDeleteNote)).weak());
}

fn preset_row(
    ui: &mut egui::Ui,
    lang: Lang,
    c: &mut ConvertUi,
    presets: &[ResizePreset],
    acts: &mut Vec<Act>,
) {
    let f = &mut c.form;
    let chosen = f.preset_sel.and_then(|i| presets.get(i)).map_or_else(
        || text(lang, MsgKey::ConvertPresetNone).to_owned(),
        |p| p.name.clone(),
    );
    if !presets.is_empty() {
        ui.horizontal(|ui| {
            egui::ComboBox::from_label(text(lang, MsgKey::ConvertPreset))
                .selected_text(chosen)
                .show_ui(ui, |ui| {
                    for (i, p) in presets.iter().enumerate() {
                        if ui
                            .selectable_label(f.preset_sel == Some(i), &p.name)
                            .clicked()
                        {
                            acts.push(Act::ApplyPreset(i));
                        }
                    }
                });
            if f.preset_sel.is_some()
                && ui.button(text(lang, MsgKey::ConvertPresetDelete)).clicked()
            {
                acts.push(Act::DeletePreset);
            }
        });
    }
    ui.horizontal(|ui| {
        let label = text(lang, MsgKey::ConvertPresetName);
        ui.label(label);
        let r = ui.add(egui::TextEdit::singleline(&mut f.preset_name).desired_width(120.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
        let can = !f.preset_name.trim().is_empty();
        if ui
            .add_enabled(
                can,
                egui::Button::new(text(lang, MsgKey::ConvertPresetSave)),
            )
            .clicked()
        {
            acts.push(Act::SavePreset);
        }
    });
}

fn running(ui: &mut egui::Ui, lang: Lang, c: &ConvertUi, acts: &mut Vec<Act>) {
    let label = if c.cancelling {
        text(lang, MsgKey::ConvertCancelling).to_owned()
    } else {
        tr(
            lang,
            MsgKey::ConvertRunning,
            &[
                ("done", &c.done.to_string()),
                ("total", &c.total.to_string()),
            ],
        )
    };
    ui.label(label);
    let fraction = if c.total == 0 {
        0.0
    } else {
        c.done as f32 / c.total as f32
    };
    ui.add(egui::ProgressBar::new(fraction.clamp(0.0, 1.0)).desired_width(360.0));
    ui.add_space(8.0);
    if ui
        .add_enabled(
            !c.cancelling,
            egui::Button::new(text(lang, MsgKey::ButtonCancel)),
        )
        .clicked()
    {
        acts.push(Act::Cancel);
    }
}

fn done(ui: &mut egui::Ui, lang: Lang, c: &ConvertUi) {
    for (i, line) in summary_lines(lang, c).into_iter().enumerate() {
        if i == 0 {
            ui.strong(line);
        } else {
            ui.label(line);
        }
    }
    if c.rows.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(text(lang, MsgKey::ConvertDetails))
        .default_open(true)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for &(idx, kind) in c.rows.iter().take(200) {
                        if let Some((line, bad)) = row_text(lang, c, idx, kind) {
                            let color = if bad {
                                Color32::from_rgb(230, 110, 110)
                            } else {
                                ui.visuals().text_color()
                            };
                            ui.label(RichText::new(line).color(color));
                        }
                    }
                    if c.rows.len() > 200 {
                        ui.label(tr(
                            lang,
                            MsgKey::ConvertRowMore,
                            &[("count", &(c.rows.len() - 200).to_string())],
                        ));
                    }
                });
        });
}

impl ViewerApp {
    /// 일괄 변환 대화상자(모달). 한 프레임에 그리고 돌아온다.
    pub(super) fn convert_overlay(&mut self, ctx: &egui::Context) {
        if !self.viewer.convert_open() {
            self.convert.shown = false;
            self.convert.confirm_drawn = false;
            return;
        }
        let lang = self.lang;
        let presets = self.settings.convert_presets.clone();
        let screen = ctx.content_rect();
        let mut acts: Vec<Act> = Vec::new();
        let confirming = self.convert.confirm_close && self.convert.running();
        let c = &mut self.convert;
        egui::Modal::new(egui::Id::unique("tailview_convert")).show(ctx, |ui| {
            ui.set_max_width(540.0);
            ui.heading(text(lang, MsgKey::ConvertTitle));
            ui.add_space(6.0);
            if confirming {
                ui.label(RichText::new(text(lang, MsgKey::ConvertCloseTitle)).strong());
                ui.label(text(lang, MsgKey::ConvertCloseBody));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    // 기본 선택은 "계속 변환"이다(실수로 Enter를 쳐도 일을 버리지 않는다).
                    let keep = ui.button(text(lang, MsgKey::ConvertKeepRunning));
                    if !c.confirm_drawn {
                        keep.request_focus();
                    }
                    if keep.clicked() {
                        acts.push(Act::KeepRunning);
                    }
                    if ui
                        .button(text(lang, MsgKey::ConvertCancelAndClose))
                        .clicked()
                    {
                        acts.push(Act::CancelAndClose);
                    }
                });
                return;
            }
            match c.phase {
                Phase::Setup => {
                    egui::ScrollArea::vertical()
                        .max_height((screen.height() * 0.8 - 90.0).max(120.0))
                        .auto_shrink([true, true])
                        .show(ui, |ui| setup(ui, lang, c, &presets, &mut acts));
                    if let Some(p) = &c.problem {
                        ui.colored_label(Color32::from_rgb(230, 110, 110), problem_text(lang, p));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let start = egui::Button::new(text(lang, MsgKey::ConvertStart));
                        if ui.add_enabled(c.input_count() > 0, start).clicked() {
                            acts.push(Act::Start);
                        }
                        if ui.button(text(lang, MsgKey::ButtonClose)).clicked() {
                            acts.push(Act::Close);
                        }
                    });
                }
                Phase::Running => running(ui, lang, c, &mut acts),
                Phase::Done => {
                    done(ui, lang, c);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(text(lang, MsgKey::ConvertBack)).clicked() {
                            acts.push(Act::Back);
                        }
                        if ui.button(text(lang, MsgKey::ButtonClose)).clicked() {
                            acts.push(Act::Close);
                        }
                    });
                }
            }
        });
        let (was_confirm_drawn, esc) = (
            self.convert.confirm_drawn,
            ctx.input(|i| i.key_pressed(egui::Key::Escape)),
        );
        self.convert.shown = true;
        self.convert.confirm_drawn = confirming;
        // 입력 칸에 초점이 있으면 키표가 쉬므로 Esc는 여기서 받는다(키표가 이미 냈어도 같은 결과가 되게 짠다).
        if esc {
            if was_confirm_drawn {
                acts.push(Act::KeepRunning);
            } else {
                acts.push(Act::Close);
            }
        }
        for act in acts {
            match act {
                Act::Start => self.convert_start(),
                Act::Cancel => self.convert_cancel(),
                Act::Back => self.convert_back(),
                Act::Close => self.run(Command::ConvertClose),
                Act::KeepRunning => self.convert.confirm_close = false,
                Act::CancelAndClose => self.convert_cancel_and_close(),
                Act::PickFolder => self.convert.pick_requested = true,
                Act::ClearOut => self.convert.form.out_dir = None,
                Act::ClearAdded => self.convert.added.clear(),
                Act::SavePreset => self.convert_save_preset(),
                Act::DeletePreset => self.convert_delete_preset(),
                Act::ApplyPreset(i) => self.convert_apply_preset(i),
            }
        }
    }
}
