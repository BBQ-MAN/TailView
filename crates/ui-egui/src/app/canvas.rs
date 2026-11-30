//! 이미지 영역(캔버스): 입력(키·끌기·휠·핀치) → 코어 명령, 장 그리기·스크롤바·빈 화면·상태 줄 겹치기.

use super::ViewerApp;
use crate::input::{chord_from_egui, wheel_factor};
use eframe::egui;
use std::path::PathBuf;
use std::time::Instant;
use tailview_core::{Command, MsgKey, Vec2, Viewport, text};

/// 키를 누르고 있을 때 반복을 허용하는 명령(나머지는 한 번만).
const REPEATABLE: &[&str] = &[
    "view.zoom_in",
    "view.zoom_out",
    "view.pan_up",
    "view.pan_down",
    "view.pan_left",
    "view.pan_right",
    // 이전·다음 키를 누르고 있으면 계속 넘어간다(정렬·삭제·전체 화면 같은 나머지는 한 번만).
    "nav.next",
    "nav.prev",
    // 스페이스를 길게 누르면 계속 스크롤한다(#C7). 미세 확대도 누르고 있으면 계속.
    "view.page_down",
    "view.page_up",
    "view.zoom_in_fine",
    "view.zoom_out_fine",
    // 웹툰: 간격·폭 단계와 PageUp/Down 스크롤도 누르고 있으면 계속(M5a의 명령 id는 `webtoon.*`·`view.webtoon_*`).
    "webtoon.page_up",
    "webtoon.page_down",
];

impl ViewerApp {
    /// 키 눌림을 코어 `Keymap`으로 찾아 명령으로 실행한다.
    pub(super) fn handle_keys(&mut self, ctx: &egui::Context) {
        // 글자 입력 칸(사진 정보 창의 검색)에 초점이 있으면 키는 그 칸의 것이다.
        if ctx.text_edit_focused() || self.replace_pending() || self.prefs.open {
            return;
        }
        let presses: Vec<_> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        repeat,
                        ..
                    } => Some((*key, *modifiers, *repeat)),
                    _ => None,
                })
                .collect()
        });
        for (key, mods, repeat) in presses {
            let Some(chord) = chord_from_egui(key, mods) else {
                continue;
            };
            // 같은 키에 명령이 여럿이면(방향키: 패닝/이전·다음) 지금 켜진 첫 명령이다.
            let Some(def) = self
                .keymap
                .resolve(self.viewer.state().mode, chord, &self.viewer)
            else {
                continue;
            };
            if repeat && !REPEATABLE.contains(&def.id.as_str()) {
                continue;
            }
            // 스페이스를 길게 눌러 스크롤하다 끝에 닿아도 다음 사진으로 줄줄이 넘어가지 않는다(처음 누를 때만).
            if repeat
                && chord.key == tailview_core::Key::Space
                && !matches!(def.id.as_str(), "view.page_down" | "view.page_up")
            {
                continue;
            }
            self.run((def.build)());
        }
    }

    /// 끌기·휠·핀치. 웹툰에서는 휠·트랙패드가 스크롤(`Pan`), 핀치·Ctrl+휠이 폭 배율이고, 그 밖에서는 휠이 확대다.
    fn pointer_input(&mut self, ctx: &egui::Context, resp: &egui::Response, rect: egui::Rect) {
        if resp.dragged() {
            let d = resp.drag_delta();
            self.run(Command::Pan {
                delta: Vec2::new(d.x, d.y),
            });
        }
        if !resp.hovered() {
            return;
        }
        let (scroll, pinch, hover) =
            ctx.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        let speed = f32::from(self.viewer.options().wheel_percent) / 100.0;
        let factor = if self.viewer.webtoon_active() {
            if scroll != egui::Vec2::ZERO {
                self.run(Command::Pan {
                    delta: Vec2::new(scroll.x * speed, scroll.y * speed),
                });
            }
            pinch
        } else {
            wheel_factor(scroll.y * speed) * pinch
        };
        if let (Some(pos), true) = (hover, (factor - 1.0).abs() > 1e-6) {
            let cursor = Vec2::new(pos.x - rect.min.x, pos.y - rect.min.y);
            self.run(Command::ZoomAt { factor, cursor });
        }
    }

    /// 이미지 영역: 입력(끌기·휠·키), 장 그리기, 빈 화면·진행 중 표시, 상태 줄.
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let resp = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
        let rect = resp.rect;
        // 화면 낭독기가 그림 영역을 "<파일 이름> 3 / 120 …"(없으면 안내 문구)로 읽게 한다.
        let name = self
            .viewer
            .status_line(self.lang)
            .unwrap_or_else(|| self.empty_label().to_owned());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name.clone()));
        self.viewer.set_viewport(Viewport {
            size: Vec2::new(rect.width(), rect.height()),
            pixels_per_point: ctx.pixels_per_point(),
        });
        if !self.focus_requested {
            // 키보드 초점 표시가 처음부터 보이게 한다.
            resp.request_focus();
            self.focus_requested = true;
        }

        self.handle_keys(&ctx);
        self.pointer_input(&ctx, &resp, rect);

        let painter = ui.painter_at(rect);
        // 한 장 보기는 자리 하나, 두 쪽 보기는 둘(왼쪽부터), 웹툰은 화면에 걸친 장들.
        let painted = self.paint_pages(&ctx, &painter, rect);
        let placeholders = self.paint_placeholders(&painter, rect);
        match (painted, placeholders) {
            // 키오스크의 빈 화면은 정말 비어 있다(안내·열기 버튼·최근 폴더 없음). 폴더를 다시 훑으며 기다린다.
            (None, None) if self.is_kiosk() => {}
            (None, None) => self.empty_state(ui, rect),
            (a, b) => {
                let shown = a.map_or(b, |a| Some(b.map_or(a, |b| a.union(b))));
                if let Some(image_rect) = shown {
                    self.paint_scrollbars(&painter, rect, image_rect);
                }
            }
        }
        // 전체 화면에서 커서가 숨은 동안에는 상태 줄도 숨겨 사진만 보이게 한다(키오스크는 늘 숨긴다).
        if !self.is_kiosk()
            && !(self.viewer.fullscreen().is_active()
                && self.viewer.time_until_cursor_hide(Instant::now()).is_none())
        {
            self.status_overlay(&painter, rect);
        }
        self.paint_slideshow(&painter, rect);
        if resp.has_focus() && !self.is_kiosk() {
            self.paint_focus_ring(&painter, rect);
        }
    }

    /// 이미지가 없을 때: 여는 중 표시, 오류면 빈 화면(배너가 말한다), 처음이면 안내와 열기 버튼.
    fn empty_state(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let lang = self.lang;
        let loading = self.is_busy();
        let idle = self.viewer.source().is_none();
        if loading {
            ui.ctx().request_repaint();
        }
        let mut open = false;
        let mut pick: Option<PathBuf> = None;
        // 최근 폴더(#A8): 기록을 켰고 있을 때만, 처음 화면에서 바로 다시 열 수 있게 한다.
        let recent: Vec<PathBuf> = if idle && self.settings.recent_enabled {
            self.settings.recent.iter().take(5).cloned().collect()
        } else {
            Vec::new()
        };
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::TopDown,
                )),
            |ui| {
                if loading {
                    ui.vertical_centered(|ui| {
                        ui.add_space(rect.height() / 2.0 - 24.0);
                        ui.add(egui::Spinner::new());
                        ui.label(text(lang, MsgKey::Loading));
                    });
                } else if idle {
                    ui.vertical_centered(|ui| {
                        ui.add_space(rect.height() / 2.0 - 36.0);
                        ui.label(text(lang, MsgKey::EmptyHint));
                        open = ui.button(text(lang, MsgKey::CmdOpenDialog)).clicked();
                        if !recent.is_empty() {
                            ui.add_space(16.0);
                            ui.label(text(lang, MsgKey::RecentFolders));
                            for folder in &recent {
                                if ui.button(folder.display().to_string()).clicked() {
                                    pick = Some(folder.clone());
                                }
                            }
                        }
                    });
                }
            },
        );
        if open {
            self.run(Command::OpenDialog);
        }
        if let Some(folder) = pick {
            self.open_path(folder);
        }
    }
}
