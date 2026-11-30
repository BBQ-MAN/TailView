//! 도움말 화면: `COMMANDS` 표에서 만든 줄(`tailview_core::help_rows`)을 중앙 창에 보인다. F1·?로 열고 Esc·F1·?·
//! 닫기 버튼으로 닫는다(모두 코어 명령). 글자는 전부 문구 표(`MsgKey`)에서 온다.

use super::ViewerApp;
use eframe::egui::{self, Color32};
use tailview_core::{Command, MsgKey, help_rows_with, text};

/// 단축키 표시의 주 보조키 이름(macOS Cmd, 그 밖 Ctrl).
fn primary_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    }
}

/// 이번 프레임의 키보드 스크롤 양(논리 픽셀, 위로 가는 것이 +). 한 줄 40, 한 화면은 보이는 높이의 90%.
pub(super) fn scroll_delta(ctx: &egui::Context, view_h: f32) -> f32 {
    use egui::Key;
    ctx.input(|i| {
        let mut d = 0.0;
        if i.key_pressed(Key::ArrowDown) {
            d -= 40.0;
        }
        if i.key_pressed(Key::ArrowUp) {
            d += 40.0;
        }
        if i.key_pressed(Key::PageDown) {
            d -= view_h * 0.9;
        }
        if i.key_pressed(Key::PageUp) {
            d += view_h * 0.9;
        }
        if i.key_pressed(Key::End) {
            d -= 1.0e6;
        }
        if i.key_pressed(Key::Home) {
            d += 1.0e6;
        }
        d
    })
}

impl ViewerApp {
    pub(super) fn help_overlay(&mut self, ctx: &egui::Context) {
        if !self.viewer.help_open() {
            return;
        }
        let lang = self.lang;
        let rows = help_rows_with(lang, primary_name(), &self.settings.keys);
        let screen = ctx.content_rect();
        // 뒤를 어둡게 덮는다.
        egui::Area::new(egui::Id::unique("tailview_help_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(false)
            .show(ctx, |ui| {
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_black_alpha(150));
            });
        let mut close = false;
        egui::Window::new(text(lang, MsgKey::HelpTitle))
            .id(egui::Id::unique("tailview_help"))
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                // 키보드로도 스크롤한다(도움말이 열린 동안 보기 명령은 꺼져 있다): ↑↓ 한 줄, PgUp/PgDn 한 화면, Home/End 처음·끝.
                let view_h = (screen.height() * 0.7).max(120.0);
                let dy = scroll_delta(ctx, view_h);
                let out = egui::ScrollArea::vertical()
                    .max_height(view_h)
                    .show(ui, |ui| {
                        if dy != 0.0 {
                            ui.scroll_with_delta_animation(
                                egui::vec2(0.0, dy),
                                egui::style::ScrollAnimation::none(),
                            );
                        }
                        egui::Grid::new("tailview_help_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing(egui::vec2(24.0, 4.0))
                            .show(ui, |ui| {
                                for row in &rows {
                                    ui.label(row.label);
                                    if row.keys.is_empty() {
                                        ui.weak(text(lang, MsgKey::HelpNoKey));
                                    } else {
                                        ui.label(row.keys.join("  /  "));
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                self.help_scroll = out.state.clamped_offset().y;
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(text(lang, MsgKey::HelpHint));
                    close = ui.button(text(lang, MsgKey::HelpCloseButton)).clicked();
                });
            });
        if close {
            self.run(Command::HelpClose);
        }
    }
}
