//! 사진 정보(M7)의 화면: 모서리 요약(#J1)과 정보 창(EXIF 표·XMP·AI 프롬프트·GPS·내장 썸네일, 두 쪽 보기는 두 파일 나란히).
//! 무엇을 읽을지·열림 상태·복사 텍스트·지도 주소는 코어 `Viewer`가 정하고(명령이 모든 일을 한다) 여기는 그리기만 한다.
//! 글자는 모두 문구 표에서 오고, 파일에서 온 문자열은 코어가 이미 정화했다.

use super::{ViewerApp, dialog};
use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tailview_core::{
    Command, MetaNote, MetaReport, MetaState, MetaTab, MsgKey, SourceId, ThumbPreview,
    source_label, text, tr,
};

/// "복사했습니다"를 보이는 시간.
const COPIED_FOR: Duration = Duration::from_secs(2);
/// EXIF MakerNote 태그 번호.
const MAKER_NOTE_TAG: u16 = 0x927C;
/// 정보 창 안의 원문 보기 상한(글자 바이트). 복사는 전체를 가져간다.
const RAW_SHOWN_BYTES: usize = 16 * 1024;

/// 정보 창의 UI 쪽 상태.
#[derive(Default)]
pub(super) struct MetaPanel {
    /// 태그 검색어.
    pub(super) filter: String,
    /// 복사한 시각(잠깐 알림).
    pub(super) copied: Option<Instant>,
    /// 내장 썸네일 텍스처(창이 닫히면 비운다).
    pub(super) thumbs: HashMap<SourceId, Option<egui::TextureHandle>>,
    /// 시작 때 열 탭(스크린샷용 `--meta-tab`).
    pub(super) pending_tab: Option<MetaTab>,
    /// 지난 프레임에 창이 열려 있었는가(처음 열릴 때 초점).
    was_open: bool,
    /// 이번에 창을 그린 마지막 줄 수(시험용 관찰값).
    pub(super) rows_shown: usize,
}

/// 정보 창 본문 한 칸(파일 하나)의 모양.
#[derive(Clone, Copy)]
struct ColumnShape {
    tab: MetaTab,
    titled: bool,
    body_h: f32,
    dy: f32,
}

fn tab_label(lang: tailview_core::Lang, tab: MetaTab) -> &'static str {
    text(
        lang,
        match tab {
            MetaTab::Exif => MsgKey::MetaTabExif,
            MetaTab::Xmp => MsgKey::MetaTabXmp,
            MetaTab::Prompt => MsgKey::MetaTabPrompt,
        },
    )
}

fn note_text(lang: tailview_core::Lang, n: MetaNote) -> &'static str {
    text(
        lang,
        match n {
            MetaNote::ExifUnreadable => MsgKey::MetaNoteExif,
            MetaNote::XmpUnreadable => MsgKey::MetaNoteXmp,
            MetaNote::ExifLimits => MsgKey::MetaNoteLimits,
            MetaNote::Truncated => MsgKey::MetaNoteTruncated,
            MetaNote::BadChecksum => MsgKey::MetaNoteCrc,
        },
    )
}

impl ViewerApp {
    /// 프레임 앞: 읽을 장을 서비스에 알리고, 시작 인자의 탭이 있으면 창을 연다.
    pub(super) fn meta_begin_frame(&mut self) {
        if let Some(tab) = self.meta.pending_tab
            && self.viewer.source().is_some()
        {
            self.meta.pending_tab = None;
            if !self.viewer.meta_open() {
                self.run(Command::ToggleMetaWindow);
            }
            // 탭이 셋뿐이라 최대 두 번이면 닿는다. 명령이 거부되는 빌드에서도 끝나게 횟수를 막는다.
            for _ in 0..MetaTab::ALL.len() {
                if self.viewer.meta_tab() == tab {
                    break;
                }
                self.run(Command::MetaTabNext);
            }
        }
        self.viewer.meta_sync();
    }

    /// 클립보드에 텍스트를 넣고 잠깐 "복사했습니다"를 보인다.
    pub(super) fn copy_text(&mut self, text: String) {
        self.ctx.copy_text(text);
        self.meta.copied = Some(Instant::now());
        self.ctx.request_repaint_after(COPIED_FOR);
    }

    /// 요약 오버레이와 정보 창.
    pub(super) fn meta_overlay(&mut self, ctx: &egui::Context) {
        if self.viewer.meta_open() {
            self.meta_window(ctx);
        } else {
            self.meta.was_open = false;
            self.meta.thumbs.clear();
            self.meta.filter.clear();
            if self.viewer.meta_summary_on() && !self.viewer.help_open() {
                self.meta_summary(ctx);
            }
        }
    }

    fn state_line(&self, state: &Option<MetaState>) -> Option<String> {
        let lang = self.lang;
        match state {
            None | Some(MetaState::Loading) => Some(text(lang, MsgKey::MetaLoading).to_owned()),
            Some(MetaState::Failed(kind)) => Some(tr(
                lang,
                MsgKey::MetaFailed,
                &[("reason", text(lang, kind.msg_key()))],
            )),
            Some(MetaState::Ready(_)) => None,
        }
    }

    /// 화면 오른쪽 위 모서리의 요약: 촬영 일시·카메라·노출·크기·파일 크기(파일마다 한 묶음).
    fn meta_summary(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let states = self.viewer.meta_states();
        let many = states.len() > 1;
        let mut blocks: Vec<Vec<String>> = Vec::new();
        for (id, state) in &states {
            let mut lines = Vec::new();
            if many {
                lines.push(source_label(id));
            }
            match (self.state_line(state), state) {
                (Some(line), _) => lines.push(line),
                (None, Some(MetaState::Ready(r))) => lines.extend(self.summary_lines(r)),
                _ => {}
            }
            blocks.push(lines);
        }
        let a11y = text(lang, MsgKey::MetaSummaryA11y);
        egui::Area::new(egui::Id::unique("tailview_meta_summary"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 12.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_black_alpha(185))
                    .corner_radius(6.0)
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_max_width(380.0);
                        ui.label(RichText::new(a11y).small().color(Color32::LIGHT_GRAY));
                        for (i, lines) in blocks.iter().enumerate() {
                            if i > 0 {
                                ui.separator();
                            }
                            for line in lines {
                                ui.label(RichText::new(line).color(Color32::WHITE));
                            }
                        }
                    });
            });
    }

    /// 요약 줄들(없는 필드는 건너뛴다).
    fn summary_lines(&self, r: &MetaReport) -> Vec<String> {
        let lang = self.lang;
        let mut out = Vec::new();
        let s = r.exif.as_ref().map(tailview_core::ExifInfo::summary);
        let mut push = |key: MsgKey, v: Option<&str>| {
            if let Some(v) = v {
                out.push(format!("{}: {v}", text(lang, key)));
            }
        };
        push(
            MsgKey::MetaDate,
            s.as_ref().and_then(|s| s.date_time.as_deref()),
        );
        push(
            MsgKey::MetaCamera,
            s.as_ref().and_then(|s| s.camera.as_deref()),
        );
        push(
            MsgKey::MetaExposure,
            s.as_ref().and_then(|s| s.exposure.as_deref()),
        );
        let dims = r
            .dimensions
            .or_else(|| s.as_ref().and_then(|s| s.pixel_size))
            .map(|(w, h)| format!("{w}×{h}"));
        push(MsgKey::MetaDimensions, dims.as_deref());
        push(MsgKey::MetaFileSize, Some(&dialog::format_size(r.file_len)));
        if !r.has_metadata() {
            out.push(text(lang, MsgKey::MetaNone).to_owned());
        }
        out
    }

    /// 정보 창(모달): 탭·검색·복사·지도·닫기와 본문(파일마다 한 칸).
    fn meta_window(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let first = !self.meta.was_open;
        self.meta.was_open = true;
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("tailview_meta_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(false)
            .show(ctx, |ui| {
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_black_alpha(150));
            });
        let states = self.viewer.meta_states();
        let tab = self.viewer.meta_tab();
        let width = (screen.width() * 0.9).min(if states.len() > 1 { 1100.0 } else { 700.0 });
        let height = (screen.height() * 0.78).max(160.0);
        let mut actions: Vec<Command> = Vec::new();
        let mut copy_focus = first;
        egui::Window::new(text(lang, MsgKey::MetaTitle))
            .id(egui::Id::unique("tailview_meta_window"))
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .fixed_size(egui::vec2(width, height))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for t in MetaTab::ALL {
                        if ui.selectable_label(t == tab, tab_label(lang, t)).clicked() && t != tab {
                            let forward = match (tab, t) {
                                (MetaTab::Exif, MetaTab::Xmp)
                                | (MetaTab::Xmp, MetaTab::Prompt)
                                | (MetaTab::Prompt, MetaTab::Exif) => 1,
                                _ => 2,
                            };
                            for _ in 0..forward {
                                actions.push(Command::MetaTabNext);
                            }
                        }
                    }
                    ui.separator();
                    ui.label(text(lang, MsgKey::MetaFilter));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.meta.filter)
                            .hint_text(text(lang, MsgKey::MetaFilterHint))
                            .desired_width(180.0),
                    );
                });
                ui.horizontal(|ui| {
                    let copy = ui.button(text(lang, MsgKey::MetaCopyButton));
                    if copy_focus {
                        copy.request_focus();
                        copy_focus = false;
                    }
                    if copy.clicked() {
                        actions.push(Command::MetaCopy);
                    }
                    for (n, (_, state)) in states.iter().enumerate() {
                        let has_gps = matches!(state, Some(MetaState::Ready(r)) if r.exif.as_ref().is_some_and(|e| e.gps.is_some()));
                        if has_gps && ui.button(text(lang, MsgKey::MetaMapButton)).clicked() {
                            actions.push(Command::MetaOpenMap(n));
                        }
                    }
                    if self.meta.copied.is_some_and(|t| t.elapsed() < COPIED_FOR) {
                        ui.label(text(lang, MsgKey::MetaCopied));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(text(lang, MsgKey::MetaClose)).clicked() {
                            actions.push(Command::MetaClose);
                        }
                    });
                });
                ui.separator();
                let body_h = (height - 96.0).max(80.0);
                let view_h = body_h;
                let dy = super::help::scroll_delta(ctx, view_h);
                let shape = ColumnShape {
                    tab,
                    titled: states.len() > 1,
                    body_h,
                    dy,
                };
                ui.columns(states.len().max(1), |columns| {
                    for (col, (id, state)) in columns.iter_mut().zip(&states) {
                        self.meta_column(col, id, state, &shape);
                    }
                });
            });
        for c in actions {
            self.run(c);
        }
    }

    fn meta_column(
        &mut self,
        ui: &mut egui::Ui,
        id: &SourceId,
        state: &Option<MetaState>,
        shape: &ColumnShape,
    ) {
        let ColumnShape {
            tab,
            titled,
            body_h,
            dy,
        } = *shape;
        let lang = self.lang;
        if titled {
            ui.strong(source_label(id));
        }
        if let Some(line) = self.state_line(state) {
            ui.label(line);
            return;
        }
        let Some(MetaState::Ready(report)) = state else {
            return;
        };
        let report = std::sync::Arc::clone(report);
        egui::ScrollArea::vertical()
            .id_salt(("tailview_meta_scroll", id))
            .max_height(body_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if dy != 0.0 {
                    ui.scroll_with_delta_animation(
                        egui::vec2(0.0, dy),
                        egui::style::ScrollAnimation::none(),
                    );
                }
                for n in &report.notes {
                    ui.colored_label(Color32::from_rgb(230, 180, 60), note_text(lang, *n));
                }
                match tab {
                    MetaTab::Exif => self.exif_tab(ui, id, &report),
                    MetaTab::Xmp => self.xmp_tab(ui, &report),
                    MetaTab::Prompt => self.prompt_tab(ui, &report),
                }
            });
    }

    fn exif_tab(&mut self, ui: &mut egui::Ui, id: &SourceId, r: &MetaReport) {
        let lang = self.lang;
        ui.label(format!(
            "{}: {}",
            text(lang, MsgKey::MetaFileSize),
            dialog::format_size(r.file_len)
        ));
        if let Some(name) = r.format.name() {
            ui.label(format!("{}: {name}", text(lang, MsgKey::MetaFormat)));
        }
        if let Some((w, h)) = r.dimensions {
            ui.label(format!("{}: {w}×{h}", text(lang, MsgKey::MetaDimensions)));
        }
        let Some(exif) = &r.exif else {
            // "읽을 수 없음" 알림이 이미 있으면 "EXIF 없음"과 모순되므로 한 줄만 보인다.
            if !r.notes.contains(&MetaNote::ExifUnreadable) {
                ui.label(text(lang, MsgKey::MetaNoExif));
            }
            return;
        };
        if let Some(g) = &exif.gps {
            ui.label(format!("{}: {}", text(lang, MsgKey::MetaGps), g.display()));
        }
        if exif.has_maker_note {
            ui.label(text(lang, MsgKey::MetaMakerNote));
        }
        if let Some(t) = &exif.thumbnail {
            let size = dialog::format_size(t.len as u64);
            let info = match t.dimensions {
                Some((w, h)) => tr(
                    lang,
                    MsgKey::MetaThumbnailInfo,
                    &[
                        ("width", &w.to_string()),
                        ("height", &h.to_string()),
                        ("size", &size),
                    ],
                ),
                None => tr(lang, MsgKey::MetaThumbnailBytes, &[("size", &size)]),
            };
            ui.label(format!("{}: {info}", text(lang, MsgKey::MetaThumbnail)));
            if let Some(p) = &t.preview
                && let Some(tex) = self.thumbnail_texture(ui.ctx(), id, p)
            {
                let size = tex.size_vec2();
                let k = (160.0 / size.x.max(size.y)).min(1.0);
                ui.add(egui::Image::new(&tex).fit_to_exact_size(size * k));
            }
        }
        ui.separator();
        let needle = self.meta.filter.to_lowercase();
        let mut shown = 0usize;
        egui::Grid::new(("tailview_meta_grid", id))
            .num_columns(2)
            .striped(true)
            .spacing(egui::vec2(16.0, 3.0))
            .show(ui, |ui| {
                for t in &exif.tags {
                    if !needle.is_empty()
                        && !t.name.to_lowercase().contains(&needle)
                        && !t.value.to_lowercase().contains(&needle)
                    {
                        continue;
                    }
                    ui.label(RichText::new(&t.name).strong());
                    // 제조사 노트 값은 코어가 영어 자리표시를 담으므로 문구 표의 말로 바꿔 보인다.
                    let value = if t.tag == MAKER_NOTE_TAG {
                        text(lang, MsgKey::MetaMakerNoteCell)
                    } else {
                        &t.value
                    };
                    ui.add(egui::Label::new(value).wrap());
                    ui.end_row();
                    shown += 1;
                }
            });
        self.meta.rows_shown = shown;
    }

    /// 코어가 메타 스레드에서 줄여 둔 RGBA만 올린다(UI에서 풀지 않는다). 크기가 어긋나거나 텍스처 한도를 넘으면 만들지 않는다.
    fn thumbnail_texture(
        &mut self,
        ctx: &egui::Context,
        id: &SourceId,
        p: &ThumbPreview,
    ) -> Option<egui::TextureHandle> {
        let max_side = ctx.input(|i| i.max_texture_side);
        self.meta
            .thumbs
            .entry(id.clone())
            .or_insert_with(|| {
                let (w, h) = (
                    usize::try_from(p.width).ok()?,
                    usize::try_from(p.height).ok()?,
                );
                let ok = w > 0
                    && h > 0
                    && w.max(h) <= max_side
                    && w.checked_mul(h)?.checked_mul(4)? == p.rgba.len();
                ok.then(|| {
                    let color = egui::ColorImage::from_rgba_unmultiplied([w, h], &p.rgba);
                    ctx.load_texture("tailview_meta_thumb", color, egui::TextureOptions::LINEAR)
                })
            })
            .clone()
    }

    fn xmp_tab(&mut self, ui: &mut egui::Ui, r: &MetaReport) {
        let lang = self.lang;
        let Some(x) = &r.xmp else {
            ui.label(text(lang, MsgKey::MetaNoXmp));
            return;
        };
        let keywords = x.keywords.join(", ");
        egui::Grid::new("tailview_meta_xmp")
            .num_columns(2)
            .striped(true)
            .spacing(egui::vec2(16.0, 3.0))
            .show(ui, |ui| {
                for (key, v) in [
                    (MsgKey::MetaXmpTitle, x.title.as_deref()),
                    (MsgKey::MetaXmpCreator, x.creator.as_deref()),
                    (MsgKey::MetaXmpDescription, x.description.as_deref()),
                    (MsgKey::MetaXmpRating, x.rating.as_deref()),
                    (
                        MsgKey::MetaXmpKeywords,
                        (!keywords.is_empty()).then_some(keywords.as_str()),
                    ),
                    (MsgKey::MetaXmpTool, x.creator_tool.as_deref()),
                ] {
                    if let Some(v) = v {
                        ui.label(RichText::new(text(lang, key)).strong());
                        ui.add(egui::Label::new(v).wrap());
                        ui.end_row();
                    }
                }
            });
        ui.separator();
        ui.label(RichText::new(text(lang, MsgKey::MetaXmpRaw)).strong());
        let raw = tailview_core::meta::text::truncate_bytes(&x.raw, RAW_SHOWN_BYTES);
        ui.add(egui::Label::new(RichText::new(raw).monospace().small()).wrap());
    }

    fn prompt_tab(&mut self, ui: &mut egui::Ui, r: &MetaReport) {
        let lang = self.lang;
        if let Some(p) = &r.prompt {
            ui.label(RichText::new(text(lang, MsgKey::MetaPromptPositive)).strong());
            ui.add(egui::Label::new(&p.positive).wrap());
            if !p.negative.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(text(lang, MsgKey::MetaPromptNegative)).strong());
                ui.add(egui::Label::new(&p.negative).wrap());
            }
            if !p.settings.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(text(lang, MsgKey::MetaPromptSettings)).strong());
                egui::Grid::new("tailview_meta_prompt_settings")
                    .num_columns(2)
                    .striped(true)
                    .spacing(egui::vec2(16.0, 3.0))
                    .show(ui, |ui| {
                        for (k, v) in &p.settings {
                            ui.label(k);
                            ui.add(egui::Label::new(v).wrap());
                            ui.end_row();
                        }
                    });
            }
            return;
        }
        if r.texts.is_empty() {
            ui.label(text(lang, MsgKey::MetaNoPrompt));
            return;
        }
        ui.label(RichText::new(text(lang, MsgKey::MetaPromptRaw)).strong());
        for t in &r.texts {
            ui.label(RichText::new(&t.keyword).strong());
            let shown = tailview_core::meta::text::truncate_bytes(&t.text, RAW_SHOWN_BYTES);
            ui.add(egui::Label::new(shown).wrap());
        }
    }
}
