//! 페이지 그리기: 텍스처 슬롯 풀(`TexSlot`)과 한 프레임의 장들(한 장 보기 1, 두 쪽 보기 2, 웹툰 N)을 슬롯에 맞춰
//! 올리고 그리는 코드. 슬롯은 렌더러(`SlotPool`)의 같은 번호 슬롯과 짝이고, 슬롯마다 GPU 예약·세대 번호·업로드
//! 실패 처리가 따로다(M4 리뷰 M-1: `swap`·`in_second` 해킹 대신).

use super::ViewerApp;
use crate::renderer::{
    ClearCallback, ImageCallback, PaintLog, SLOT_COUNT, Source, TILE_SIDE, reserved_tiles,
};
use eframe::egui::{self, Color32};
use eframe::egui_wgpu;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tailview_core::{DecodedImage, Level, Placement, Reservation, SourceId};

/// 텍스처 슬롯 하나의 상태(렌더러의 같은 번호 슬롯이 GPU 쪽을 쥔다).
pub(super) struct TexSlot {
    /// 지금 이 슬롯이 보여 주는 장(비면 비어 있다).
    pub(super) source: Option<SourceId>,
    /// 렌더러에 마지막으로 준 이미지(같으면 다시 올리지 않는다).
    pub(super) shown: Option<Arc<DecodedImage>>,
    /// 지금 텍스처에 든 애니메이션 프레임 번호(정지 이미지는 `None`).
    pub(super) shown_frame: Option<u32>,
    /// 이 슬롯의 이미지 번호(앱 전체에서 유일: 업로드 실패 알림이 번호로 슬롯을 가린다).
    pub(super) image_gen: u64,
    /// 올라간 텍스처의 예산 예약(텍스처와 같은 수명).
    pub(super) gpu: Option<Reservation>,
    /// 방금 바뀐 이전 텍스처의 예약. 새 텍스처 업로드가 끝난 뒤(다음 프레임)에야 놓는다: 업로드 동안 옛 텍스처·
    /// 스테이징이 장치에 함께 있으므로 그 몫을 예산에서 미리 빼면 안 된다.
    gpu_prev: Option<Reservation>,
    /// `gpu`가 잡은 바이트(창이 커져 더 필요해졌는지 비교한다).
    gpu_bytes: u64,
    /// 지금 `image_gen` 이미지를 렌더러에 넘기기로 한 시각(넘김 벤치가 "UI 쪽 준비" 시간을 잰다).
    pub(super) gen_at: Instant,
    pub(super) first_paint: Arc<OnceLock<Instant>>,
    /// 마지막으로 그려진 이미지(번호·시각). 넘김 벤치가 슬롯 0의 것을 읽는다.
    pub(super) paints: PaintLog,
}

impl TexSlot {
    pub(super) fn new() -> Self {
        Self {
            source: None,
            shown: None,
            shown_frame: None,
            image_gen: 0,
            gpu: None,
            gpu_prev: None,
            gpu_bytes: 0,
            gen_at: Instant::now(),
            first_paint: Arc::new(OnceLock::new()),
            paints: PaintLog::default(),
        }
    }

    /// 텍스처와 예약을 모두 놓는다(렌더러 쪽은 `ClearCallback`이 따로 비운다).
    fn release(&mut self) {
        self.source = None;
        self.shown = None;
        self.shown_frame = None;
        self.gpu = None;
        self.gpu_prev = None;
        self.gpu_bytes = 0;
    }

    /// 지난 프레임에 올린 새 텍스처가 장치에 있다: 옛 텍스처 몫을 이제 놓는다.
    pub(super) fn release_previous(&mut self) {
        self.gpu_prev = None;
    }
}

/// 슬롯 풀의 빈 상태.
pub(super) fn new_slots() -> [TexSlot; SLOT_COUNT] {
    std::array::from_fn(|_| TexSlot::new())
}

/// 이번 프레임에 그릴 장(`wanted`, 위에서부터)마다 쓸 슬롯 번호를 정한다. 못 구하면(슬롯 부족) `None`.
/// - 웹툰(`sticky`): 같은 장을 이미 쥔 슬롯을 그대로 쓰고, 새 장은 이번에 안 쓰이는 가장 낮은 번호의 슬롯을 쓴다
///   (스크롤해도 보이는 장의 텍스처를 다시 올리지 않는다).
/// - 그 밖: 자리가 정해져 있다. 리드(`lead`)는 슬롯 0, 나머지는 1, 2, … (한 장 보기는 늘 슬롯 0, 두 쪽 보기의 짝은 슬롯 1).
pub(super) fn assign_slots(
    held: &[Option<SourceId>],
    wanted: &[SourceId],
    lead: Option<&SourceId>,
    sticky: bool,
) -> Vec<Option<usize>> {
    if !sticky {
        let mut others = 0;
        return wanted
            .iter()
            .map(|w| {
                if Some(w) == lead {
                    Some(0)
                } else {
                    others += 1;
                    (others < held.len()).then_some(others)
                }
            })
            .collect();
    }
    let mut taken = vec![false; held.len()];
    let mut out: Vec<Option<usize>> = wanted
        .iter()
        .map(|w| {
            let i = held.iter().position(|h| h.as_ref() == Some(w))?;
            *taken.get_mut(i)? = true;
            Some(i)
        })
        .collect();
    for slot in out.iter_mut().filter(|slot| slot.is_none()) {
        let free = taken.iter().position(|t| !t);
        if let Some(i) = free {
            if let Some(t) = taken.get_mut(i) {
                *t = true;
            }
            *slot = Some(i);
        }
    }
    out
}

impl ViewerApp {
    /// 지금 보기 처리(그릴 때 적용: 텍스처·섬네일·복사·저장은 원본 픽셀, D-162).
    fn fx(&self) -> crate::renderer::Fx {
        crate::renderer::Fx::from_options(self.viewer.options())
    }

    /// 이 이미지의 GPU 예약 바이트: 텍스처 전체, 타일로 올리면 동시에 올라가 있을 칸 수(`reserved_tiles`)만큼.
    fn gpu_bytes_for(&self, image: &DecodedImage) -> u64 {
        let rect = self.ctx.content_rect();
        let ppp = self.ctx.pixels_per_point();
        let tiles = reserved_tiles(
            image.width,
            image.height,
            TILE_SIDE,
            rect.width() * ppp,
            rect.height() * ppp,
        );
        let tile_bytes = (u64::from(TILE_SIDE) + 2).pow(2) * 4;
        image.texture_bytes().min(tile_bytes * tiles as u64)
    }

    /// 슬롯 `i`에 이 이미지를 올릴 텍스처의 (번호, 같은 크기 텍스처를 제자리 갱신해도 되는가). 새 이미지면 텍스처
    /// 바이트를 `Kind::Gpu`로 예산에 잡고(예약은 텍스처와 같은 수명), 모자라 못 잡으면 그 장의 열기 실패로 올리고
    /// `None`. 애니메이션은 프레임이 바뀔 때마다 새 번호를 주되(`frame`) 예약은 이미지 단위로 한 번만 잡는다.
    /// 타일로 올리는 큰 이미지는 올라가 있을 타일 수 상한만큼만 잡는다.
    fn texture_id(
        &mut self,
        i: usize,
        source: &SourceId,
        image: &Arc<DecodedImage>,
        frame: Option<u32>,
    ) -> Option<(u64, bool)> {
        let want = self.gpu_bytes_for(image);
        let Self {
            slots,
            viewer,
            next_gen,
            ..
        } = self;
        let slot = slots.get_mut(i)?;
        if slot.shown.as_ref().is_some_and(|s| Arc::ptr_eq(s, image)) {
            if frame.is_some() && frame != slot.shown_frame {
                slot.shown_frame = frame;
                *next_gen += 1;
                slot.image_gen = *next_gen;
                return Some((slot.image_gen, true));
            }
            // 창이 커져 한꺼번에 보이는 칸이 늘면 예약도 늘린다(못 늘리면 그대로 그린다: 그림이 사라지지는 않는다).
            if want > slot.gpu_bytes
                && let Ok(more) = viewer.reserve_gpu(want)
            {
                slot.gpu_prev = slot.gpu.replace(more);
                slot.gpu_bytes = want;
            }
            return Some((slot.image_gen, false));
        }
        // 원본 크기(Full)로 바꿀 때는 축소본의 텍스처 몫을 먼저 돌려준다: 100 MP급은 둘을 함께 잡으면 예산을 넘는다.
        // 그 밖에는 새 예약을 먼저 잡은 뒤 이전 것을 놓는다(업로드 중에는 둘 다 장치에 있을 수 있다).
        if image.level == Level::Full {
            slot.gpu = None;
            slot.gpu_prev = None;
        }
        let reserved = if want == 0 {
            Ok(None)
        } else {
            viewer.reserve_gpu(want).map(Some)
        };
        match reserved {
            // 옛 예약은 놓지 않고 다음 프레임까지 쥔다(`gpu_prev`).
            Ok(reservation) => slot.gpu_prev = std::mem::replace(&mut slot.gpu, reservation),
            // 원본 크기의 텍스처 몫을 못 잡으면 오류가 아니라 축소본으로 돌아간다.
            Err(_) if image.level == Level::Full && viewer.full_in_use() => {
                viewer.deny_full();
                return None;
            }
            Err(e) => {
                viewer.on_failed(source, e);
                return None;
            }
        }
        slot.gpu_bytes = want;
        slot.shown = Some(Arc::clone(image));
        slot.shown_frame = frame;
        slot.source = Some(source.clone());
        *next_gen += 1;
        slot.image_gen = *next_gen;
        slot.gen_at = Instant::now();
        Some((slot.image_gen, false))
    }

    /// 이 장의 이미지: 웹툰은 창 안에서 도착한 장, 그 밖은 리드(`viewer.image`)나 짝.
    fn page_image(&self, source: &SourceId, lead: Option<&SourceId>) -> Option<Arc<DecodedImage>> {
        if self.viewer.webtoon_active() {
            self.viewer.webtoon_image(source).cloned()
        } else if Some(source) == lead {
            self.viewer.image().cloned()
        } else {
            self.viewer.partner_image().cloned()
        }
    }

    /// 이번 프레임의 장들을 슬롯에 맞춰 올리고 그린다. 안 쓰인 슬롯은 텍스처·예약을 놓고, 그린 화면 사각형들의
    /// 합집합을 돌려준다(아무것도 못 그렸으면 `None`).
    pub(super) fn paint_pages(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: egui::Rect,
    ) -> Option<egui::Rect> {
        let placements = self.viewer.layout();
        let lead = self.viewer.source().cloned();
        let wanted: Vec<SourceId> = placements.iter().map(|p| p.source.clone()).collect();
        let held: Vec<Option<SourceId>> = self.slots.iter().map(|s| s.source.clone()).collect();
        let slots = assign_slots(&held, &wanted, lead.as_ref(), self.viewer.webtoon_active());
        let mut used = [false; SLOT_COUNT];
        let mut painted: Option<egui::Rect> = None;
        for (p, slot) in placements.iter().zip(slots) {
            let Some(slot) = slot else { continue };
            let Some(image_rect) = self.paint_page(ctx, painter, rect, p, slot, lead.as_ref())
            else {
                continue;
            };
            if let Some(u) = used.get_mut(slot) {
                *u = true;
            }
            painted = Some(painted.map_or(image_rect, |u| u.union(image_rect)));
        }
        self.release_unused(painter, rect, &used);
        painted
    }

    /// 쓰이지 않은 슬롯(두 쪽 보기가 끝남·웹툰에서 장이 화면을 벗어남·이미지를 닫음)의 텍스처·예약을 놓는다.
    fn release_unused(&mut self, painter: &egui::Painter, rect: egui::Rect, used: &[bool]) {
        let mut cleared = Vec::new();
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if !used.get(i).copied().unwrap_or(false) && slot.shown.is_some() {
                slot.release();
                cleared.push(i);
            }
        }
        if !cleared.is_empty() {
            painter.add(egui_wgpu::Callback::new_paint_callback(
                rect,
                ClearCallback { slots: cleared },
            ));
        }
    }

    /// 한 장(`p`)을 슬롯 `slot`에 올리고 그리기 콜백을 낸다. 그린 화면 사각형을 돌려준다(텍스처를 못 올렸으면 `None`).
    fn paint_page(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: egui::Rect,
        p: &Placement,
        slot: usize,
        lead: Option<&SourceId>,
    ) -> Option<egui::Rect> {
        let image = self.page_image(&p.source, lead)?;
        let frame = self.viewer.animation_frame_of(&p.source);
        // 애니메이션이면 지금 프레임의 픽셀. 아직 안 풀렸으면 올라간 앞 프레임을 그대로 두고 곧 다시 본다.
        let frame_key = frame.as_ref().and_then(|(i, px)| px.as_ref().map(|_| *i));
        if matches!(frame, Some((_, None))) {
            ctx.request_repaint_after(Duration::from_millis(8));
        }
        let (id, in_place) = self.texture_id(slot, &p.source, &image, frame_key)?;
        let source = match frame {
            Some((_, Some(pixels))) => Source::Frame { pixels, in_place },
            Some((_, None)) => Source::Keep,
            None => Source::Still,
        };
        let image_rect = egui::Rect::from_min_size(
            rect.min + egui::vec2(p.rect.min.x, p.rect.min.y),
            egui::vec2(p.rect.size.x, p.rect.size.y),
        );
        self.paint_checker(painter, image_rect);
        let tex = self.slots.get(slot)?;
        painter.add(egui_wgpu::Callback::new_paint_callback(
            rect,
            ImageCallback {
                slot,
                id,
                source,
                image,
                rect: p.rect,
                canvas: rect.size(),
                orientation: p.orientation,
                fx: self.fx(),
                first_paint: Arc::clone(&tex.first_paint),
                paints: Arc::clone(&tex.paints),
                failure: Arc::clone(&self.upload_failure),
                ctx: ctx.clone(),
            },
        ));
        Some(image_rect)
    }

    /// 웹툰에서 이미지가 아직 안 온 장은 추정 높이의 조용한 회색 칸으로 자리를 잡아 둔다(스크롤이 튀지 않는다).
    /// 그린 칸들의 합집합을 돌려준다.
    pub(super) fn paint_placeholders(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
    ) -> Option<egui::Rect> {
        let tint = if self.viewer.options().dark_mode {
            Color32::from_white_alpha(14)
        } else {
            Color32::from_black_alpha(14)
        };
        let mut all: Option<egui::Rect> = None;
        for page in self.viewer.webtoon_pages().iter().filter(|p| !p.loaded) {
            let cell = egui::Rect::from_min_size(
                rect.min + egui::vec2(page.rect.min.x, page.rect.min.y),
                egui::vec2(page.rect.size.x, page.rect.size.y),
            );
            painter.rect_filled(cell, 0.0, tint);
            all = Some(all.map_or(cell, |u| u.union(cell)));
        }
        all
    }
}
