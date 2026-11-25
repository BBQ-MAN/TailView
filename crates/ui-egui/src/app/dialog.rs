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
        let body = tr(
            lang,
            MsgKey::DeleteBody,
            &[
                ("name", name.as_str()),
                ("size", format_size(confirm.target.len).as_str()),
            ],
        );
        let first = !self.dialog_open;
        let mut command = None;
        let shown = egui::Modal::new(egui::Id::unique("tailview_delete")).show(ctx, |ui| {
            ui.set_max_width(380.0);
            ui.heading(text(lang, MsgKey::DeleteTitle));
            ui.add_space(8.0);
            ui.label(body);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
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

    /// 이미지 위 왼쪽 아래의 상태 줄(파일 이름·"3 / 120"·정렬). 반투명 바탕 위 흰 글씨.
    pub(super) fn status_overlay(&self, painter: &egui::Painter, canvas: egui::Rect) {
        let Some(line) = self.viewer.status_line(self.lang) else {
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
