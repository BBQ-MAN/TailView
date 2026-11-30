//! 썸네일 띠(창 아래 가로 한 줄)와 파일 선택창(같은 패널을 큰 격자로)의 UI(M6b, D-89~D-91).
//! 목록·커서·이동은 코어 `Viewer`(명령)가 쥐고, 여기는 보이는 칸만 `ThumbService`에 요구하고(스크롤하면 요구가 바뀌어 낡은
//! 것은 취소된다) 만든 그림을 egui 텍스처(풀 ≤ 64)로 올려 그린다. 배치 계산은 `thumbs/layout.rs`.

pub(super) mod layout;

use super::ViewerApp;
use super::chrome::FOCUS_RING;
use eframe::egui::{self, Color32, Rect, pos2, vec2};
use layout::{GAP, HEADER_H, LABEL_H, POOL_MAX, STRIP_H};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tailview_core::color::srgb_to_display;
use tailview_core::{
    CancelToken, ColorPolicy, Command, DiskCache, DiskConfig, Entry, FileStamp, Lang, Limits,
    MsgKey, SourceId, Thumb, ThumbConfig, ThumbDemand, ThumbItem, ThumbPriority, ThumbService,
    ThumbStatus, Viewer, Waker, source_label, text, tr,
};

/// 보이는 칸 앞뒤로 미리 만들어 두는 칸 수의 상한(서비스가 받는 총량 `capacity()` 안에서).
const NEAR_MARGIN_MAX: usize = 96;
/// 현재 파일 표시색(띠·격자 테두리).
const ACCENT: Color32 = Color32::from_rgb(90, 160, 255);

/// 올려 둔 텍스처 하나(어느 `Thumb`에서 올렸는지 기억해 같으면 다시 올리지 않는다).
struct PoolTex {
    handle: egui::TextureHandle,
    thumb: Arc<Thumb>,
    used: u64,
}

/// 마지막으로 서비스에 보낸 요구의 서명(같으면 다시 보내지 않는다).
#[derive(Clone, PartialEq)]
struct Sent {
    first: usize,
    end: usize,
    len: usize,
    head: Option<SourceId>,
    tail: Option<SourceId>,
}

/// 이번 프레임에 그린 패널의 요약(제어 채널 `state`·벤치·시험이 읽는다).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Shown {
    pub open: bool,
    pub grid: bool,
    pub first: usize,
    pub end: usize,
    pub ready: usize,
    pub loading: usize,
    pub failed: usize,
    pub textures: usize,
}

/// 칸 그림 자리에 그린 것.
enum Drawn {
    Ready,
    Loading,
    Failed,
}

/// `paint`의 결과: 누른 칸과 격자의 한 줄 칸 수.
pub(super) struct Painted {
    pub clicked: Option<usize>,
    pub columns: usize,
}

/// 썸네일 UI 상태. 서비스는 처음 패널을 열 때 만든다(안 쓰면 스레드도 없다).
pub(super) struct ThumbUi {
    service: Option<ThumbService>,
    disk_dir: Option<PathBuf>,
    disk_on: bool,
    limits: Limits,
    /// 디코드가 따른 색 정책: `Display` 모드면 섬네일을 올릴 때 sRGB → 모니터로 바꾼다(D-197).
    color: ColorPolicy,
    pool: HashMap<SourceId, PoolTex>,
    tick: u64,
    pub(super) scroll: f32,
    /// 마지막으로 스크롤이 따라간 (격자인가, 목록 위치): 바뀔 때만 따라간다(손으로 스크롤한 뒤에는 붙잡지 않는다).
    followed: Option<(bool, usize)>,
    sent: Option<Sent>,
    /// 서비스에 요구를 실제로 보낸 횟수(서명이 같아 건너뛴 것은 세지 않는다, 시험이 읽는다).
    pub(super) sends: u64,
    /// 마지막으로 그린 패널 높이(줌 컨트롤이 그만큼 비켜선다). 안 보이면 0.
    pub(super) height: f32,
    pub(super) shown: Shown,
    /// 텍스처 수의 최댓값(시험·벤치가 풀 상한을 확인한다).
    pub(super) peak_textures: usize,
}

impl ThumbUi {
    /// `color`: 서비스·디스크 캐시는 늘 sRGB 섬네일을 쥐고, 화면에 올리는 픽셀만 이 정책을 따른다(D-197).
    pub(super) fn new(
        disk_dir: Option<PathBuf>,
        disk_on: bool,
        limits: Limits,
        color: ColorPolicy,
    ) -> Self {
        Self {
            service: None,
            disk_dir,
            disk_on,
            limits,
            color,
            pool: HashMap::new(),
            tick: 0,
            scroll: 0.0,
            followed: None,
            sent: None,
            sends: 0,
            height: 0.0,
            shown: Shown::default(),
            peak_textures: 0,
        }
    }

    /// 스크롤 위치를 `d` 논리 px만큼 민다(벤치가 손 스크롤을 흉내 낸다). 범위는 다음 `paint`가 맞춘다.
    #[cfg(feature = "control")]
    pub(super) fn scroll_by(&mut self, d: f32) {
        if d.is_finite() {
            self.scroll += d;
        }
    }

    /// 올려 둔 텍스처 수(시험).
    #[cfg(test)]
    pub(super) fn pool_len(&self) -> usize {
        self.pool.len()
    }

    #[cfg(any(feature = "control", test))]
    pub(super) fn service(&self) -> Option<&ThumbService> {
        self.service.as_ref()
    }

    /// 디스크 캐시 폴더를 바꾼다(앱을 만들 때 한 번: 실제 실행은 캐시 위치로 옮긴다, `app::thumb_cache_dir`).
    pub(super) fn set_disk_dir(&mut self, dir: Option<PathBuf>) {
        self.disk_dir = dir;
    }

    /// 서비스가 없으면 만든다(`wake`는 새 썸네일이 생기면 UI를 깨운다).
    fn ensure(&mut self, wake: &Waker) -> &ThumbService {
        self.service.get_or_insert_with(|| {
            let svc = ThumbService::new(
                ThumbConfig {
                    limits: self.limits.clone(),
                    disk: self.disk_dir.clone().map(DiskConfig::new),
                    ..ThumbConfig::default()
                },
                Arc::clone(wake),
            );
            svc.set_disk_enabled(self.disk_on);
            svc
        })
    }

    /// 설정의 "디스크 캐시 켜기"가 바뀌었다.
    pub(super) fn set_disk_enabled(&mut self, on: bool) {
        self.disk_on = on;
        if let Some(s) = &self.service {
            s.set_disk_enabled(on);
        }
    }

    /// 디스크 캐시 파일을 모두 지운다(서비스가 아직 없어도 폴더를 직접 비운다). 지운 수.
    pub(super) fn clear_disk(&self) -> usize {
        match (&self.service, &self.disk_dir) {
            (Some(s), _) => s.clear_disk(),
            (None, Some(dir)) => {
                DiskCache::open(DiskConfig::new(dir.clone())).map_or(0, |d| d.clear())
            }
            (None, None) => 0,
        }
    }

    /// 지문이 바뀐 소스: 올려 둔 텍스처를 놓고 다음 프레임에 새 지문으로 다시 요구하게 한다. 서비스의 캐시는 (소스, 지문)이
    /// 키라 지문이 달라지면 저절로 새로 만든다(`ThumbService::invalidate`를 부르면 요구가 바뀌기 전 옛 지문으로 한 번 더 만든다).
    pub(super) fn invalidate(&mut self, id: &SourceId) {
        self.pool.remove(id);
        self.sent = None;
    }

    /// 앱에서 지운 사진의 썸네일을 텍스처·메모리·디스크에서 모두 지운다(`stamp`는 지우기 전 파일의 지문).
    pub(super) fn forget(&mut self, id: &SourceId, stamp: &FileStamp) {
        self.invalidate(id);
        match (&self.service, &self.disk_dir) {
            (Some(s), _) => s.forget(id, stamp),
            (None, Some(dir)) => {
                DiskCache::remove_in(dir, id, stamp);
            }
            (None, None) => {}
        }
    }

    /// 목록의 내용이 바뀌었을 수 있다(스캔·다시 훑기가 반영됐다): 다음 프레임에 요구를 다시 보내게 한다. 서명(처음·끝·길이)은
    /// 같은 길이로 바뀐 목록(이름 바꾸기·파일 하나가 사라지고 하나가 생김)을 못 알아보므로 비워서 새 `SourceId`를 요구하게 한다.
    /// 서비스는 (소스, 지문)이 같은 것을 다시 만들지 않아 비용은 요구 한 번이다.
    pub(super) fn list_changed(&mut self) {
        self.sent = None;
    }

    /// 시험: 이 소스의 텍스처가 풀에 있는가.
    #[cfg(test)]
    pub(super) fn has_texture(&self, id: &SourceId) -> bool {
        self.pool.contains_key(id)
    }

    /// 패널이 안 보인다: 요구를 비우고(진행 중 작업 취소) 텍스처를 놓는다. 메모리·디스크 캐시는 남는다.
    pub(super) fn hide(&mut self) {
        if self.sent.take().is_some()
            && let Some(s) = &self.service
        {
            s.set_demand(ThumbDemand::default());
        }
        self.pool.clear();
        self.followed = None;
        self.height = 0.0;
        self.shown = Shown::default();
    }

    /// 보이는 칸 `[first, end)`와 앞뒤 여유를 서비스에 요구한다(서명이 같으면 보내지 않는다).
    fn demand(&mut self, wake: &Waker, entries: &[Entry], first: usize, end: usize) {
        let sig = Sent {
            first,
            end,
            len: entries.len(),
            head: entries.get(first).map(|e| e.id.clone()),
            tail: end
                .checked_sub(1)
                .and_then(|i| entries.get(i))
                .map(|e| e.id.clone()),
        };
        if self.sent.as_ref() == Some(&sig) {
            return;
        }
        let svc = self.ensure(wake);
        let spare = svc.capacity().saturating_sub(end - first) / 2;
        let margin = spare.min(NEAR_MARGIN_MAX);
        let (lo, hi) = (
            first.saturating_sub(margin),
            (end + margin).min(entries.len()),
        );
        let items = (lo..hi)
            .filter_map(|i| entries.get(i).map(|e| (i, e)))
            .map(|(i, e)| ThumbItem {
                source: e.id.clone(),
                stamp: e.stamp.clone(),
                priority: if (first..end).contains(&i) {
                    ThumbPriority::Visible
                } else {
                    ThumbPriority::Near
                },
            })
            .collect();
        svc.set_demand(ThumbDemand {
            items,
            generation: 0,
        });
        self.sent = Some(sig);
        self.sends += 1;
    }

    /// 이 소스의 텍스처(같은 썸네일이면 올려 둔 것). 올릴 수 없는 모양이면 `None`(그리는 쪽이 실패 칸으로 그린다).
    fn texture(
        &mut self,
        ctx: &egui::Context,
        id: &SourceId,
        thumb: &Arc<Thumb>,
    ) -> Option<egui::TextureId> {
        let tick = self.tick;
        if let Some(p) = self.pool.get_mut(id)
            && Arc::ptr_eq(&p.thumb, thumb)
        {
            p.used = tick;
            return Some(p.handle.id());
        }
        let image = upload_image(thumb, &self.color)?;
        let handle = ctx.load_texture("tailview_thumb", image, egui::TextureOptions::LINEAR);
        let tex = handle.id();
        self.pool.insert(
            id.clone(),
            PoolTex {
                handle,
                thumb: Arc::clone(thumb),
                used: tick,
            },
        );
        Some(tex)
    }

    /// 풀이 상한을 넘으면 가장 오래 안 쓴 것부터 놓는다(이번 프레임에 쓴 칸은 `used`가 가장 크다).
    fn prune(&mut self) {
        if self.pool.len() <= POOL_MAX {
            return;
        }
        let mut by_age: Vec<(u64, SourceId)> =
            self.pool.iter().map(|(k, p)| (p.used, k.clone())).collect();
        by_age.sort_by_key(|(used, _)| *used);
        let excess = self.pool.len() - POOL_MAX;
        for (_, key) in by_age.into_iter().take(excess) {
            self.pool.remove(&key);
        }
    }
}

/// 텍스처로 올릴 이미지. 올릴 수 없는 모양이면 `None`. `Display` 모드면 sRGB 섬네일을 모니터 색공간으로 바꾼 사본을 올린다
/// (섬네일 자체는 그대로 sRGB다: 메모리·디스크 캐시를 오염시키지 않는다, D-197). 그 밖의 모드는 원본 바이트 그대로다.
fn upload_image(thumb: &Thumb, color: &ColorPolicy) -> Option<egui::ColorImage> {
    let (w, h) = (thumb.width as usize, thumb.height as usize);
    // `ColorImage::from_rgba_unmultiplied`는 길이가 안 맞으면 패닉이다: 먼저 확인한다.
    if w == 0 || h == 0 || w.checked_mul(h)?.checked_mul(4)? != thumb.rgba.len() {
        return None;
    }
    let width = u32::try_from(w).ok()?;
    // 실패(취소·프로파일 문제)는 원본 그대로다.
    let px = srgb_to_display(&thumb.rgba, width, color, &CancelToken::default())
        .unwrap_or(Cow::Borrowed(&thumb.rgba));
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &px))
}

/// 칸 안에 비율을 지켜 들어가는 그림 사각형(확대는 원본 크기까지).
fn fit(boxed: Rect, w: f32, h: f32) -> Rect {
    if !(w > 0.0 && h > 0.0) {
        return boxed;
    }
    let s = (boxed.width() / w).min(boxed.height() / h).min(1.0);
    Rect::from_center_size(boxed.center(), vec2(w * s, h * s))
}

/// 패널 색: 다크 모드면 어두운 회색, 아니면 밝은 회색(캔버스 배경과 구분된다).
fn panel_colors(dark: bool) -> (Color32, Color32, Color32, Color32) {
    if dark {
        (
            Color32::from_gray(22),
            Color32::from_gray(44),
            Color32::from_gray(64),
            Color32::from_gray(225),
        )
    } else {
        (
            Color32::from_gray(228),
            Color32::from_gray(205),
            Color32::from_gray(185),
            Color32::from_gray(30),
        )
    }
}

/// 그릴 때 쓰는 값 묶음.
struct Look {
    lang: Lang,
    dark: bool,
    current: Option<usize>,
    cursor: Option<usize>,
}

impl ThumbUi {
    /// 패널 안을 그리고 보이는 칸을 요구한다. 누른 칸(목록 위치)과 격자 한 줄 칸 수를 돌려준다.
    pub(super) fn paint(
        &mut self,
        ui: &mut egui::Ui,
        viewer: &Viewer,
        lang: Lang,
        wake: &Waker,
    ) -> Painted {
        let ctx = ui.ctx().clone();
        self.tick += 1;
        let grid = viewer.picker_open();
        let entries = viewer.list().entries();
        let n = entries.len();
        let look = Look {
            lang,
            dark: viewer.options().dark_mode,
            current: viewer.list().current_index(),
            cursor: viewer.picker_cursor(),
        };
        let (bg, cell_bg, hover_bg, fg) = panel_colors(look.dark);
        let panel = ui.max_rect();
        let header = if grid { HEADER_H } else { 0.0 };
        if grid {
            let title = format!(
                "{}   {} / {}   {}",
                text(lang, MsgKey::ThumbPickerLabel),
                look.cursor.map_or(0, |c| c + 1),
                n,
                text(lang, MsgKey::ThumbPickerHint)
            );
            ui.painter().text(
                panel.min + vec2(GAP, HEADER_H / 2.0),
                egui::Align2::LEFT_CENTER,
                title,
                egui::FontId::proportional(13.0),
                fg,
            );
        }
        let body = Rect::from_min_max(pos2(panel.min.x, panel.min.y + header), panel.max);
        let resp = ui.allocate_rect(body, egui::Sense::CLICK | egui::Sense::DRAG);
        let list_name = text(
            lang,
            if grid {
                MsgKey::ThumbPickerLabel
            } else {
                MsgKey::ThumbListLabel
            },
        );
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListBox, true, list_name));

        // 배치와 보이는 구간.
        let g = layout::grid_for(body.width(), body.height());
        let pitch = layout::strip_pitch(body.width());
        let content = if grid {
            layout::grid_content(&g, n)
        } else {
            n as f32 * pitch
        };
        let view = if grid { body.height() } else { body.width() };
        // 휠·끌기로 스크롤(띠는 가로, 격자는 세로).
        let (wheel, drag) = if resp.hovered() || resp.dragged() {
            let w = ctx.input(|i| i.smooth_scroll_delta);
            let d = resp.drag_delta();
            if grid { (w.y, d.y) } else { (w.x + w.y, d.x) }
        } else {
            (0.0, 0.0)
        };
        self.scroll -= wheel + drag;
        // 현재 칸(격자는 커서)이 바뀌었으면 그리로 따라간다.
        let target = if grid { look.cursor } else { look.current };
        if let Some(t) = target
            && self.followed != Some((grid, t))
        {
            let first_time = self.followed.is_none_or(|(g0, _)| g0 != grid);
            self.scroll = if grid {
                layout::grid_reveal(&g, self.scroll, view, n, t, first_time)
            } else {
                layout::strip_center(t, pitch, view, n)
            };
            self.followed = Some((grid, t));
        }
        self.scroll = layout::clamp_scroll(self.scroll, content, view);
        let (first, end) = if grid {
            layout::grid_range(&g, self.scroll, view, n)
        } else {
            layout::strip_range(self.scroll, view, pitch, n)
        };
        self.demand(wake, entries, first, end);

        let painter = ui.painter_at(body);
        painter.rect_filled(body, 0.0, bg);
        let mut shown = Shown {
            open: true,
            grid,
            first,
            end,
            ..Shown::default()
        };
        let mut clicked = None;
        for i in first..end {
            let Some(entry) = entries.get(i) else {
                continue;
            };
            let cell = if grid {
                let (row, col) = (i / g.cols, i % g.cols);
                Rect::from_min_size(
                    pos2(
                        body.min.x + col as f32 * g.pitch_x + GAP / 2.0,
                        body.min.y + row as f32 * g.pitch_y - self.scroll + GAP / 2.0,
                    ),
                    vec2(g.box_side, g.pitch_y - GAP),
                )
            } else {
                Rect::from_min_size(
                    pos2(
                        body.min.x + i as f32 * pitch - self.scroll + GAP / 2.0,
                        body.min.y + GAP,
                    ),
                    vec2(pitch - GAP, STRIP_H - 2.0 * GAP),
                )
            };
            let id = ui.make_persistent_id(("thumb-cell", i));
            let cell_resp = ui.interact(cell.intersect(body), id, egui::Sense::CLICK);
            if cell_resp.clicked() {
                clicked = Some(i);
            }
            let boxed = Rect::from_min_size(cell.min, vec2(cell.width(), cell.height() - LABEL_H));
            let status = self.status_of(entry);
            let hovered = cell_resp.hovered();
            let fill = if hovered { hover_bg } else { cell_bg };
            painter.rect_filled(cell, 4.0, fill);
            let name = source_label(&entry.id);
            let a11y = self.cell_label(&look, i, &name, &status);
            cell_resp.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::ListBoxOption,
                    true,
                    look.current == Some(i),
                    a11y.clone(),
                )
            });
            match self.paint_thumb(&ctx, &painter, &entry.id, boxed, &status, fg) {
                Drawn::Ready => shown.ready += 1,
                Drawn::Loading => shown.loading += 1,
                Drawn::Failed => shown.failed += 1,
            }
            self.paint_label(&painter, cell, i, &name, fg);
            if look.current == Some(i) {
                painter.rect_stroke(
                    cell,
                    4.0,
                    egui::Stroke::new(2.0, ACCENT),
                    egui::StrokeKind::Inside,
                );
            }
            if grid && look.cursor == Some(i) {
                let (inner, outer) = FOCUS_RING;
                painter.rect_stroke(
                    cell,
                    4.0,
                    egui::Stroke::new(3.0, outer),
                    egui::StrokeKind::Inside,
                );
                painter.rect_stroke(
                    cell.shrink(1.5),
                    3.0,
                    egui::Stroke::new(1.5, inner),
                    egui::StrokeKind::Inside,
                );
            }
        }
        self.prune();
        shown.textures = self.pool.len();
        self.peak_textures = self.peak_textures.max(shown.textures);
        self.height = panel.height();
        self.shown = shown;
        Painted {
            clicked,
            columns: g.cols,
        }
    }

    fn status_of(&self, entry: &Entry) -> ThumbStatus {
        self.service
            .as_ref()
            .map_or(ThumbStatus::Loading, |s| s.status(&entry.id, &entry.stamp))
    }

    /// 칸의 접근성 이름: "3번째, 이름" + 상태(만드는 중·실패).
    fn cell_label(&self, look: &Look, i: usize, name: &str, status: &ThumbStatus) -> String {
        let pos = (i + 1).to_string();
        let mut label = match status {
            ThumbStatus::Ready(_) => tr(
                look.lang,
                MsgKey::ThumbCell,
                &[("position", &pos), ("name", name)],
            ),
            ThumbStatus::Loading => tr(
                look.lang,
                MsgKey::ThumbCellLoading,
                &[("position", &pos), ("name", name)],
            ),
            ThumbStatus::Failed(kind) => tr(
                look.lang,
                MsgKey::ThumbCellFailed,
                &[
                    ("position", &pos),
                    ("name", name),
                    ("reason", text(look.lang, kind.msg_key())),
                ],
            ),
        };
        if look.current == Some(i) {
            label.push_str(", ");
            label.push_str(text(look.lang, MsgKey::ThumbCurrent));
        }
        label
    }

    /// 칸의 그림 자리: 준비된 썸네일, 만드는 중 표시, 실패 아이콘(조용히 빈칸으로 두지 않는다). 그린 종류를 돌려준다.
    fn paint_thumb(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        id: &SourceId,
        boxed: Rect,
        status: &ThumbStatus,
        fg: Color32,
    ) -> Drawn {
        let placeholder = |color: Color32| painter.rect_filled(boxed.shrink(2.0), 3.0, color);
        match status {
            ThumbStatus::Ready(t) => match self.texture(ctx, id, t) {
                Some(tex) => {
                    let r = fit(boxed.shrink(2.0), t.width as f32, t.height as f32);
                    painter.image(
                        tex,
                        r,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    Drawn::Ready
                }
                None => {
                    placeholder(Color32::from_rgb(120, 40, 40));
                    paint_failed_mark(painter, boxed);
                    Drawn::Failed
                }
            },
            ThumbStatus::Loading => {
                placeholder(fg.gamma_multiply(0.12));
                painter.text(
                    boxed.center(),
                    egui::Align2::CENTER_CENTER,
                    "…",
                    egui::FontId::proportional(18.0),
                    fg.gamma_multiply(0.6),
                );
                Drawn::Loading
            }
            ThumbStatus::Failed(_) => {
                placeholder(Color32::from_rgb(120, 40, 40));
                paint_failed_mark(painter, boxed);
                Drawn::Failed
            }
        }
    }

    /// 번호(왼쪽 위 배지)와 파일 이름(한 줄, 넘치면 말줄임).
    fn paint_label(&self, painter: &egui::Painter, cell: Rect, i: usize, name: &str, fg: Color32) {
        let badge = painter.layout_no_wrap(
            (i + 1).to_string(),
            egui::FontId::proportional(10.0),
            Color32::WHITE,
        );
        let at = cell.min + vec2(4.0, 4.0);
        let back = Rect::from_min_size(at, badge.size() + vec2(6.0, 2.0));
        painter.rect_filled(back, 3.0, Color32::from_black_alpha(170));
        painter.galley(at + vec2(3.0, 1.0), badge, Color32::WHITE);
        let mut job = egui::text::LayoutJob::simple(
            name.to_owned(),
            egui::FontId::proportional(11.0),
            fg,
            (cell.width() - 6.0).max(1.0),
        );
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = painter.layout_job(job);
        painter.galley(
            pos2(cell.min.x + 3.0, cell.max.y - LABEL_H + 2.0),
            galley,
            fg,
        );
    }
}

/// 실패 표시: 붉은 원 안의 느낌표(글꼴에 없는 기호를 쓰지 않는다).
fn paint_failed_mark(painter: &egui::Painter, boxed: Rect) {
    let r = (boxed.width().min(boxed.height()) * 0.22).clamp(8.0, 20.0);
    painter.circle_filled(boxed.center(), r, Color32::from_rgb(200, 60, 60));
    painter.text(
        boxed.center(),
        egui::Align2::CENTER_CENTER,
        "!",
        egui::FontId::proportional(r * 1.3),
        Color32::WHITE,
    );
}

impl ViewerApp {
    /// 창 아래 썸네일 패널(띠 또는 선택창 격자). 안 보이면 요구를 비우고 텍스처를 놓는다.
    pub(super) fn thumb_panel(&mut self, ui: &mut egui::Ui) {
        let grid = self.viewer.picker_open();
        if !(grid || self.viewer.thumb_strip_on()) || self.viewer.list().is_empty() {
            self.thumbs.hide();
            return;
        }
        self.thumbs
            .set_disk_enabled(self.viewer.options().thumb_disk_cache);
        let total = ui.ctx().content_rect().height();
        let height = if grid {
            layout::grid_panel_height(total)
        } else {
            STRIP_H
        };
        let (bg, ..) = panel_colors(self.viewer.options().dark_mode);
        let painted = egui::Panel::bottom("tailview_thumbs")
            .resizable(false)
            .exact_size(height)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(bg))
            .show(ui, |ui| {
                self.thumbs.paint(ui, &self.viewer, self.lang, &self.wake)
            })
            .inner;
        if grid {
            self.viewer.set_picker_columns(painted.columns);
        }
        if let Some(i) = painted.clicked {
            self.run(Command::GoTo(i));
            if grid {
                self.run(Command::PickerClose);
            }
        }
    }

    /// 썸네일 디스크 캐시를 지우고 지운 수를 알린다(`Effect::ClearThumbCache`).
    pub(super) fn clear_thumb_cache(&mut self) {
        let files = self.thumbs.clear_disk();
        self.viewer
            .set_notice(tailview_core::Notice::ThumbCacheCleared(files));
    }
}
