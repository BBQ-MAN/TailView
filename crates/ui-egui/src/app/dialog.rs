//! 화면 덧그림: 삭제 확인 대화(모달), 알림·오류 띠, 아래쪽 상태 줄. 글자는 모두 코어 문구 표에서 온다.
//! 키보드(Enter 확인·Esc 취소)는 코어 `Keymap`이 처리하고, 여기서는 같은 명령을 버튼·바깥 클릭으로도 부른다.

use super::ViewerApp;
use eframe::egui::{self, Color32, RichText};
use tailview_core::{Command, ConfirmDelete, MsgKey, text, tr};

/// 바이트 수를 "1.2 MB"처럼(1024 단위, 소수 한 자리). 1 KB 미만은 정수 바이트.
pub(crate) fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS.get(unit).copied().unwrap_or("GB"))
}

impl ViewerApp {
    /// 띠 하나(아래쪽). 닫기 버튼이 눌렸으면 `true`. `details`가 있으면 "자세히" 접이식을 단다.
    pub(super) fn banner(
        &self,
        ui: &mut egui::Ui,
        id: &'static str,
        fill: Color32,
        message: &str,
        details: Option<&str>,
    ) -> bool {
        let mut dismissed = false;
        egui::Panel::bottom(id)
            .frame(
                egui::Frame::NONE
                    .fill(fill)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(message).strong().color(Color32::WHITE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        dismissed = ui
                            .button(text(self.lang, MsgKey::CmdDismissError))
                            .clicked();
                    });
                });
                if let Some(details) = details {
                    egui::CollapsingHeader::new(
                        RichText::new(text(self.lang, MsgKey::Details)).color(Color32::WHITE),
                    )
                    .show(ui, |ui| {
                        ui.label(RichText::new(details).color(Color32::WHITE));
                    });
                }
            });
        dismissed
    }

    /// 삭제 확인 모달. 한 프레임에 그리고 바로 돌아온다(UI 스레드를 막지 않는다: 디코드·스캔 결과도 계속 반영된다).
    /// 처음 뜰 때 "삭제" 버튼에 초점을 둔다(Enter가 확인이므로 초점 표시와 일치).
    pub(super) fn delete_dialog(&mut self, ctx: &egui::Context, confirm: &ConfirmDelete) {
        let lang = self.lang;
        let name = self.viewer.display_name().unwrap_or_else(|| {
            confirm
                .target
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let permanent = confirm.permanent;
        let body = tr(
            lang,
            if permanent {
                MsgKey::DeletePermanentBody
            } else {
                MsgKey::DeleteBody
            },
            &[
                ("name", name.as_str()),
                ("size", format_size(confirm.target.len).as_str()),
            ],
        );
        let extras = (!confirm.extras.is_empty()).then(|| {
            tr(
                lang,
                MsgKey::DeleteExtras,
                &[("count", &confirm.extras.len().to_string())],
            )
        });
        // 짝 파일은 이름을 최대 5개까지 보인다(보지 못한 파일이 같이 지워지지 않게, 보안 M4).
        let extra_names: Vec<String> = confirm
            .extras
            .iter()
            .take(5)
            .map(|t| {
                t.path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect();
        let more = confirm.extras.len().saturating_sub(extra_names.len());
        // 완전 삭제 확인은 충분히 그려진 뒤에야 확정을 받는다(보안 H1). 그려진 프레임이 쌓이도록 계속 그린다.
        if permanent {
            self.viewer.note_confirm_drawn();
            if !self.viewer.confirm_armed() {
                ctx.request_repaint();
            }
        }
        let armed = !permanent || self.viewer.confirm_armed();
        let first = !self.dialog_open;
        let mut command = None;
        let shown = egui::Modal::new(egui::Id::unique("tailview_delete")).show(ctx, |ui| {
            ui.set_max_width(380.0);
            ui.heading(text(
                lang,
                if permanent {
                    MsgKey::DeletePermanentTitle
                } else {
                    MsgKey::DeleteTitle
                },
            ));
            ui.add_space(8.0);
            ui.label(body);
            if let Some(extras) = &extras {
                ui.label(extras.as_str());
                for n in &extra_names {
                    ui.label(format!("  · {n}"));
                }
                if more > 0 {
                    ui.label(tr(
                        lang,
                        MsgKey::DeleteMore,
                        &[("count", &more.to_string())],
                    ));
                }
            }
            if confirm.no_trash {
                ui.label(
                    RichText::new(text(lang, MsgKey::DeletePermanentNoTrash))
                        .color(Color32::from_rgb(230, 150, 60)),
                );
            }
            ui.add_space(12.0);
            if permanent {
                ui.label(RichText::new(text(lang, MsgKey::DeletePermanentKeys)).weak());
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                if permanent {
                    // 완전 삭제: 기본 선택은 취소(Enter = 취소, 확정은 Shift+Enter 또는 이 버튼을 눌러서만).
                    let cancel = ui.button(text(lang, MsgKey::CmdDeleteCancel));
                    if first {
                        cancel.request_focus();
                    }
                    if cancel.clicked() {
                        command = Some(Command::DeleteCancel);
                    }
                    // 위험 버튼: 빨간 바탕, 창이 충분히 그려지기 전에는 눌리지 않는다.
                    let erase = ui.add_enabled(
                        armed,
                        egui::Button::new(
                            RichText::new(text(lang, MsgKey::ButtonDeletePermanent))
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(150, 36, 36)),
                    );
                    if erase.clicked() {
                        command = Some(Command::DeletePermanentConfirm);
                    }
                } else {
                    let delete = ui.button(text(lang, MsgKey::CmdDeleteConfirm));
                    if first {
                        delete.request_focus();
                    }
                    if delete.clicked() {
                        command = Some(Command::DeleteConfirm);
                    }
                    if ui.button(text(lang, MsgKey::CmdDeleteCancel)).clicked() {
                        command = Some(Command::DeleteCancel);
                    }
                }
            });
        });
        self.dialog_open = true;
        // 바깥(어두운 곳)을 누르면 취소.
        if shown.backdrop_response.clicked() {
            command = Some(Command::DeleteCancel);
        }
        if let Some(command) = command {
            self.run(command);
        }
    }

    /// 상태 줄 글(파일 이름·"3 / 120"·정렬). 보기 처리 중이면 글로 알린다(색만으로 알리지 않는다).
    pub(super) fn status_text(&self) -> Option<String> {
        let mut line = self.viewer.status_line(self.lang)?;
        if self.viewer.options().adjust_active() {
            line.push_str(" · ");
            line.push_str(text(self.lang, MsgKey::StatusAdjusted));
        }
        Some(line)
    }

    /// 이미지 위 왼쪽 아래의 상태 줄(파일 이름·"3 / 120"·정렬). 반투명 바탕 위 흰 글씨.
    pub(super) fn status_overlay(&self, painter: &egui::Painter, canvas: egui::Rect) {
        let Some(line) = self.status_text() else {
            return;
        };
        let galley = painter.layout_no_wrap(line, egui::FontId::proportional(14.0), Color32::WHITE);
        let pad = egui::vec2(8.0, 4.0);
        let size = galley.size() + pad * 2.0;
        let min = egui::pos2(canvas.min.x + 8.0, canvas.max.y - 8.0 - size.y);
        let back = egui::Rect::from_min_size(min, size);
        painter.rect_filled(back, 4.0, Color32::from_black_alpha(170));
        painter.galley(back.min + pad, galley, Color32::WHITE);
    }
}
