//! 보기 옵션의 화면 요소(M3 2차): 투명 격자 배경(#D6), 스크롤바(#D4), 줌 컨트롤(#D4), 창 크기 맞추기(#D3).
//! 옵션 값과 계산은 코어(`Viewer::options` 등)에 있고, 여기는 그리기와 egui 명령 전달만 한다.

use super::ViewerApp;
use eframe::egui::{self, Color32};
use tailview_core::{AlphaMode, Command, MsgKey, text, tr};

/// 격자 한 칸(논리 픽셀). 칸이 너무 많아지면 키운다.
const CHECKER_CELL: f32 = 16.0;
const CHECKER_MAX_CELLS: f32 = 20_000.0;
const THUMB_MIN: f32 = 24.0;
const BAR_WIDTH: f32 = 6.0;
/// 창을 화면에 맞출 때 화면 크기에서 남기는 여유(메뉴 막대·독·제목줄 몫).
const MONITOR_MARGIN: f32 = 0.92;

/// 스크롤바 막대(`view` 길이 안에서 `content`가 `scrolled`만큼 밀려 있을 때)의 (위치, 길이). 내용이 창에
/// 들어가면 `None`.
pub(super) fn thumb(view: f32, content: f32, scrolled: f32) -> Option<(f32, f32)> {
    if !(view > 0.0 && content > view + 0.5 && scrolled.is_finite()) {
        return None;
    }
    let len = (view * view / content).clamp(THUMB_MIN.min(view), view);
    let pos = (scrolled / (content - view)).clamp(0.0, 1.0) * (view - len);
    Some((pos, len))
}

/// 요청한 창 크기를 화면(`monitor`, 알면) 안으로 줄인다.
pub(super) fn clamp_to_monitor(width: f32, height: f32, monitor: Option<egui::Vec2>) -> (f32, f32) {
    match monitor.filter(|m| m.x > 0.0 && m.y > 0.0) {
        Some(m) => (
            width.min(m.x * MONITOR_MARGIN),
            height.min(m.y * MONITOR_MARGIN),
        ),
        None => (width, height),
    }
}

/// 키보드 초점 링의 (안쪽, 바깥쪽) 색. 흰색+검정 이중 링이라 어떤 배경(사용자가 고른 색 포함)에서도 둘 중 하나는
/// 3:1 이상으로 보인다(egui 선택 색 하나는 다크 테마+흰 배경 1.4:1, 라이트 테마+검정 배경 2.5:1로 안 보였다).
pub(super) const FOCUS_RING: (Color32, Color32) = (Color32::WHITE, Color32::BLACK);

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

impl ViewerApp {
    /// 투명 이미지 뒤 격자: 그림 자리(`image_rect`, 캔버스 안쪽만)에 밝은 바탕 + 어두운 칸.
    pub(super) fn paint_checker(&self, painter: &egui::Painter, image_rect: egui::Rect) {
        let o = self.viewer.options();
        let visible = image_rect.intersect(painter.clip_rect());
        if !visible.is_positive() {
            return;
        }
        match o.alpha {
            AlphaMode::Checker => {}
            // 단색: 그림 자리 전체에 한 가지 색을 깐다(투명한 곳에 이 색이 비친다).
            AlphaMode::Solid => {
                painter.rect_filled(visible, 0.0, rgb(o.alpha_solid));
                return;
            }
            // 알파 무시는 셰이더가 알파를 1로 그린다. 배경이 비치지 않으니 깔 것이 없다.
            AlphaMode::Background | AlphaMode::Ignore => return,
        }
        let mut cell = CHECKER_CELL;
        while (visible.width() / cell).ceil() * (visible.height() / cell).ceil() > CHECKER_MAX_CELLS
        {
            cell *= 2.0;
        }
        painter.rect_filled(visible, 0.0, rgb(o.checker_light));
        let dark = rgb(o.checker_dark);
        // 격자는 그림의 왼쪽 위에 맞춘다(그림과 같이 움직인다).
        let first_col = ((visible.min.x - image_rect.min.x) / cell).floor() as i64;
        let first_row = ((visible.min.y - image_rect.min.y) / cell).floor() as i64;
        let cols = (visible.width() / cell).ceil() as i64 + 1;
        let rows = (visible.height() / cell).ceil() as i64 + 1;
        for j in first_row..first_row + rows {
            for i in first_col..first_col + cols {
                if (i + j).rem_euclid(2) == 1 {
                    let min = image_rect.min + egui::vec2(i as f32 * cell, j as f32 * cell);
                    let r =
                        egui::Rect::from_min_size(min, egui::vec2(cell, cell)).intersect(visible);
                    if r.is_positive() {
                        painter.rect_filled(r, 0.0, dark);
                    }
                }
            }
        }
    }

    /// 캔버스에 키보드 초점이 있을 때의 이중 링(바깥 검정 2 px, 안쪽 흰색 2 px).
    pub(super) fn paint_focus_ring(&self, painter: &egui::Painter, rect: egui::Rect) {
        let (inner, outer) = FOCUS_RING;
        for (inset, color) in [(2.0, outer), (4.0, inner)] {
            painter.rect_stroke(
                rect.shrink(inset),
                0.0,
                egui::Stroke::new(2.0, color),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// 그림이 창보다 클 때 오른쪽·아래 가장자리에 위치 막대를 그린다(끌 수는 없다). 웹툰은 세로 막대 하나이고
    /// 줄 전체(추정 포함) 길이 안의 스크롤 위치를 보인다.
    pub(super) fn paint_scrollbars(
        &self,
        painter: &egui::Painter,
        canvas: egui::Rect,
        image_rect: egui::Rect,
    ) {
        if !self.viewer.options().scrollbars {
            return;
        }
        let track = Color32::from_white_alpha(40);
        let bar = Color32::from_white_alpha(170);
        let vertical = match self.viewer.webtoon_scroll() {
            Some((y, total)) => thumb(canvas.height(), total as f32, y as f32),
            None => thumb(
                canvas.height(),
                image_rect.height(),
                canvas.min.y - image_rect.min.y,
            ),
        };
        if let Some((pos, len)) = vertical {
            let x = canvas.max.x - BAR_WIDTH - 2.0;
            let top = canvas.min.y;
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(x, top),
                    egui::vec2(BAR_WIDTH, canvas.height()),
                ),
                3.0,
                track,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(x, top + pos), egui::vec2(BAR_WIDTH, len)),
                3.0,
                bar,
            );
        }
        // 웹툰의 가로는 줄 폭(창 폭 × 배율)이 창보다 넓을 때만 `image_rect` 폭으로 같은 방식으로 보인다.
        if let Some((pos, len)) = thumb(
            canvas.width(),
            image_rect.width(),
            canvas.min.x - image_rect.min.x,
        ) {
            let y = canvas.max.y - BAR_WIDTH - 2.0;
            let left = canvas.min.x;
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(left, y),
                    egui::vec2(canvas.width(), BAR_WIDTH),
                ),
                3.0,
                track,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(left + pos, y), egui::vec2(len, BAR_WIDTH)),
                3.0,
                bar,
            );
        }
    }

    /// 줌 컨트롤: 오른쪽 아래의 [축소] 배율 [확대]. 버튼은 키보드 명령과 같은 코어 명령을 부른다.
    pub(super) fn zoom_controls(&mut self, ctx: &egui::Context) {
        if !self.viewer.options().zoom_controls || self.viewer.image().is_none() {
            return;
        }
        let lang = self.lang;
        let percent = format!("{:.0}", self.viewer.zoom_percent());
        let label = tr(lang, MsgKey::ZoomPercent, &[("percent", &percent)]);
        let mut command = None;
        egui::Area::new(egui::Id::unique("tailview_zoom_controls"))
            .order(egui::Order::Foreground)
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                egui::vec2(-16.0, -16.0 - self.thumbs.height),
            )
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (symbol, key, cmd) in [
                            ("−", MsgKey::CmdZoomOut, Command::ZoomOut),
                            ("+", MsgKey::CmdZoomIn, Command::ZoomIn),
                        ] {
                            let name = text(lang, key);
                            let resp = ui.button(symbol).on_hover_text(name);
                            // 기호 버튼의 접근성 이름은 명령 문구로(스크린 리더가 "−"만 읽지 않게).
                            resp.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, name)
                            });
                            if resp.clicked() {
                                command = Some(cmd.clone());
                            }
                            if symbol == "−" {
                                ui.label(&label);
                            }
                        }
                    });
                });
            });
        if let Some(c) = command {
            self.run(c);
        }
    }

    /// 창 안쪽 크기를 바꾼다(화면보다 크게는 만들지 않는다).
    pub(super) fn resize_window(&self, width: u32, height: u32) {
        let monitor = self.ctx.input(|i| i.viewport().monitor_size);
        let (w, h) = clamp_to_monitor(width as f32, height as f32, monitor);
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_is_hidden_when_the_content_fits() {
        assert_eq!(thumb(600.0, 600.0, 0.0), None);
        assert_eq!(thumb(600.0, 400.0, 0.0), None);
        assert_eq!(thumb(0.0, 400.0, 0.0), None);
        assert_eq!(thumb(600.0, 3000.0, f32::NAN), None);
    }

    #[test]
    fn thumb_size_is_proportional_and_position_tracks_the_scroll() {
        // 창 600, 내용 3000 → 막대 길이 120, 맨 위에서 맨 아래(2400)까지 0..480.
        let (pos, len) = thumb(600.0, 3000.0, 0.0).expect("보임");
        assert!((len - 120.0).abs() < 1e-3 && pos.abs() < 1e-3);
        let (pos, len) = thumb(600.0, 3000.0, 2400.0).expect("보임");
        assert!((pos - (600.0 - len)).abs() < 1e-3);
        let (pos, _) = thumb(600.0, 3000.0, 1200.0).expect("보임");
        assert!((pos - 240.0).abs() < 1e-3);
        // 경계를 넘은 값은 끝에 붙는다.
        let (pos, len) = thumb(600.0, 3000.0, 99_999.0).expect("보임");
        assert!((pos - (600.0 - len)).abs() < 1e-3);
    }

    #[test]
    fn thumb_has_a_minimum_length_for_huge_content() {
        let (_, len) = thumb(600.0, 1.0e7, 0.0).expect("보임");
        assert!((len - THUMB_MIN).abs() < 1e-3);
    }

    #[test]
    fn window_requests_are_kept_inside_the_monitor() {
        let m = Some(egui::vec2(1000.0, 800.0));
        assert_eq!(clamp_to_monitor(500.0, 400.0, m), (500.0, 400.0));
        let (w, h) = clamp_to_monitor(5000.0, 5000.0, m);
        assert!((w - 920.0).abs() < 1e-3 && (h - 736.0).abs() < 1e-3);
        assert_eq!(clamp_to_monitor(5000.0, 5000.0, None), (5000.0, 5000.0));
        assert_eq!(
            clamp_to_monitor(5000.0, 5000.0, Some(egui::vec2(0.0, 0.0))),
            (5000.0, 5000.0)
        );
    }
}
