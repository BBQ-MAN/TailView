//! `Viewer`의 웹툰 모드(D-61·D-62): 목록의 이미지를 세로 한 줄(`webtoon::Strip`)로 이어 붙여 스크롤한다.
//! 배치·앵커·가상화 계산은 `webtoon.rs`의 순수 함수이고, 여기는 상태(앵커·줄·창 안의 장 이미지)와 명령·요구·변경 감지를 맡는다.
//!
//! - 화면 맨 위선에 걸친 장이 "현재 장"이다(`list.current` = `source` = `image`). 상태 줄·삭제·이름 표시가 그대로 따라온다.
//! - 이미지는 `Level::Screen`만 쓴다(`Full`은 한 장 단위라 맞지 않다). 보이는 장 + 위아래 한 화면 여유까지 최대
//!   `WEBTOON_MAX_PAGES`장만 요구하고 그 밖의 장은 내려놓는다(캐시는 거리 순으로 비운다).
//! - 모르는 장의 높이는 추정(`Strip::build`)하고, 크기(디코드 결과·머리만 읽는 조회)가 도착하면 앵커가 화면을 붙든다.

use super::options::edge;
use super::webtoon::{
    ScrollAnchor, Strip, max_scroll, scroll_by, scroll_to, step_page, step_pages, window,
};
use super::{
    KEY_PAN_STEP, Placement, Rect, Vec2, Viewer, WEBTOON_WIDTH_RANGE, WEBTOON_WIDTH_STEPS,
};
use crate::command::{Command, Effect};
use crate::pixels::{DecodedImage, Level};
use crate::probe::ProbeResult;
use crate::service::Priority;
use crate::source::{SourceId, stat_stamp};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 한 번에 디코드해 두는(보이는 장 + 여유) 장 수의 상한.
pub const WEBTOON_MAX_PAGES: usize = 16;
/// 보이는 장 위아래로 더 올려 두는 여유(화면 수).
const MARGIN_SCREENS: f64 = 1.0;
/// 보이는 장의 파일이 바뀌었는지 보는 주기.
const CHECK_EVERY: Duration = Duration::from_secs(1);
/// 크기 조회를 부탁할 범위(현재 장에서 앞뒤로 이만큼).
const PROBE_RADIUS: usize = 256;
/// 한 페이지 스크롤 = 창 높이의 이 비율(한 장 보기의 `PageDown`과 같다).
const PAGE_FRACTION: f64 = 0.9;
/// `Level::Screen` 디코드의 긴 변 한도(웹툰): 최소·최대(논리 높이 × 배율이 이 안에서 정해진다).
const MIN_SCREEN_SIDE: u32 = 1024;
const MAX_SCREEN_SIDE: u32 = 16_384;
/// 스크롤 가능 판정의 여유(논리 픽셀).
const EDGE_EPS: f64 = 0.5;

/// 웹툰 상태.
#[derive(Debug, Default)]
pub(super) struct WebState {
    /// 웹툰 모드로 들어와 있다(켜고 끄는 전환을 한 번만 처리한다).
    on: bool,
    /// 화면 맨 위선의 위치.
    anchor: ScrollAnchor,
    strip: Strip,
    /// 줄을 만든 입력(쪽 수·폭·간격). 달라지거나 `dirty`면 다시 만든다.
    built_for: Option<(usize, u64, u64)>,
    /// 줄의 입력이 바뀌었다(크기 도착·목록 변경).
    pub(super) dirty: bool,
    /// 줄을 만든 폭(폭이 바뀌면 앵커의 장 안 오프셋을 같은 비율로 바꾼다).
    width: f64,
    visible: Range<usize>,
    keep: Range<usize>,
    /// 창(`keep`) 안에서 이미지가 도착한 장. 창을 벗어나면 내려놓는다.
    pub(super) pages: HashMap<SourceId, Arc<DecodedImage>>,
    last_check: Option<Instant>,
    /// 업로드·GPU 예약이 실패해 내려놓은 장. 창 안에서는 다시 쥐지 않는다(되풀이 방지). 창을 벗어나면 지운다.
    failed: HashSet<SourceId>,
    /// 흐리게 도착해 다시 요구한 장과 그때의 한도. 필요한 한도가 이 값을 넘을 때만 다시 요구한다(버퍼 상한 때문에
    /// 영영 못 미치는 장을 되풀이해 요구하지 않는다). 창을 벗어나면 지운다.
    asked: HashMap<SourceId, u32>,
    /// 크기 조회가 실패한 장(`probe_wanted`에서 뺀다). 조회 스레드도 다시 조회하지 않으므로 모드 전환에도 남기고,
    /// 목록을 새로 놓거나 닫을 때만 비운다.
    pub(super) probe_failed: HashSet<SourceId>,
    /// 위로 스크롤해 아래쪽에서 들어온 장(앵커 장이 이 장이면, 높이가 바뀔 때 장의 아래쪽을 붙든다).
    from_below: Option<usize>,
    #[cfg(test)]
    pub(super) builds: usize,
}

/// 화면에 걸친 장 하나(그리기·자리 표시용).
#[derive(Clone, Debug, PartialEq)]
pub struct WebtoonPage {
    /// 목록 안 위치.
    pub index: usize,
    pub source: SourceId,
    /// 뷰포트 좌표의 자리(이미지가 아직 안 와도 추정 높이로 나온다).
    pub rect: Rect,
    /// 이미지가 도착해 그릴 수 있다.
    pub loaded: bool,
}

fn next_width_step(current: u16, up: bool) -> u16 {
    let next = if up {
        WEBTOON_WIDTH_STEPS.iter().copied().find(|&s| s > current)
    } else {
        WEBTOON_WIDTH_STEPS
            .iter()
            .rev()
            .copied()
            .find(|&s| s < current)
    };
    next.unwrap_or(current)
}

/// 한 장이 선명하게 보이려면 필요한 `Level::Screen` 긴 변(물리 픽셀): 표시 높이·폭 중 긴 쪽 × 배율, 한도 범위 안.
fn needed_side(height: f64, width: f64, ppp: f64) -> u32 {
    let side = (height.max(width) * ppp)
        .ceil()
        .clamp(f64::from(MIN_SCREEN_SIDE), f64::from(MAX_SCREEN_SIDE));
    side as u32
}

/// 원본보다 줄여 디코드한 이미지의 긴 변이 필요한 값(`needed`)의 80%에 못 미쳐 흐린가. `asked`는 전에 다시 요구했을
/// 때의 한도: 필요한 값이 그보다 클 때만 다시 요구한다(버퍼 상한으로 영영 못 미치는 장을 되풀이하지 않는다).
fn too_blurry(image: &DecodedImage, needed: u32, asked: Option<u32>) -> bool {
    let shrunk = image.width < image.source_width || image.height < image.source_height;
    let long = u64::from(image.width.max(image.height));
    shrunk && long * 5 < u64::from(needed) * 4 && needed > asked.unwrap_or(0)
}

impl Viewer {
    /// 웹툰 모드인가(두 쪽 보기 옵션이 켜져 있어도 웹툰이 앞선다).
    pub fn webtoon_active(&self) -> bool {
        self.options.webtoon
    }

    /// 한 줄의 폭(논리 픽셀) = 창 폭 × 폭 배율.
    pub(super) fn webtoon_content_width(&self) -> f64 {
        let w = f64::from(self.viewport().size.x) * f64::from(self.options.webtoon_width) / 100.0;
        w.max(1.0)
    }

    fn viewport_h(&self) -> f64 {
        f64::from(self.viewport().size.y)
    }

    /// 지금 스크롤 위치와 전체 높이(논리 픽셀). 웹툰이 아니면 `None`.
    pub fn webtoon_scroll(&self) -> Option<(f64, f64)> {
        self.webtoon_active()
            .then(|| (self.web.anchor.y(&self.web.strip), self.web.strip.total()))
    }

    /// 창에 올려 둔(이미지를 쥔) 장 수.
    pub fn webtoon_resident(&self) -> usize {
        self.web.pages.len()
    }

    fn webtoon_x(&self, content: f64) -> f64 {
        let vp = self.viewport();
        let o = Self::clamp_offset(self.state.offset, Vec2::new(content as f32, 0.0), vp);
        f64::from(vp.size.x) / 2.0 + f64::from(o.x) - content / 2.0
    }

    /// 화면에 걸친 장들(위에서부터)과 자리. 이미지가 아직 없는 장도 나온다(`loaded`가 거짓).
    pub fn webtoon_pages(&self) -> Vec<WebtoonPage> {
        if !self.webtoon_active() {
            return Vec::new();
        }
        let strip = &self.web.strip;
        let y = self.web.anchor.y(strip);
        let width = self.webtoon_content_width();
        let x = self.webtoon_x(width) as f32;
        self.web
            .visible
            .clone()
            .filter_map(|i| {
                let entry = self.list.entries().get(i)?;
                Some(WebtoonPage {
                    index: i,
                    source: entry.id.clone(),
                    rect: Rect {
                        min: Vec2::new(x, (strip.top(i)? - y) as f32),
                        size: Vec2::new(width as f32, strip.height(i) as f32),
                    },
                    loaded: self.web.pages.contains_key(&entry.id),
                })
            })
            .collect()
    }

    /// 창 안에서 이미지가 도착한 장의 이미지(웹툰이 아니면 `None`). UI가 `webtoon_pages()`의 장마다 텍스처를 올릴 때 쓴다.
    pub fn webtoon_image(&self, source: &SourceId) -> Option<&Arc<DecodedImage>> {
        self.webtoon_active().then(|| self.web.pages.get(source))?
    }

    /// 그릴 수 있는 장들의 `Placement`(위에서부터).
    pub(super) fn webtoon_layout(&self) -> Vec<Placement> {
        self.webtoon_pages()
            .into_iter()
            .filter_map(|p| {
                let image = self.web.pages.get(&p.source)?;
                Some(Placement {
                    orientation: self.total_orientation(image),
                    level: image.level,
                    source: p.source,
                    rect: p.rect,
                })
            })
            .collect()
    }

    /// 보이는 장 중 이미지가 온 것(애니메이션 재생 대상을 고른다).
    pub(super) fn webtoon_visible_images(&self) -> Vec<(SourceId, Arc<DecodedImage>)> {
        self.web
            .visible
            .clone()
            .filter_map(|i| {
                let id = &self.list.entries().get(i)?.id;
                Some((id.clone(), Arc::clone(self.web.pages.get(id)?)))
            })
            .collect()
    }

    // ---- 상태 맞추기 ----

    /// 웹툰이 켜지고 꺼지는 전환을 한 번만 처리한다.
    pub(super) fn webtoon_sync_mode(&mut self) {
        let on = self.webtoon_active();
        if on == self.web.on {
            return;
        }
        self.web = WebState {
            on,
            dirty: true,
            probe_failed: std::mem::take(&mut self.web.probe_failed),
            ..WebState::default()
        };
        self.demand_dirty = true;
        if on {
            self.state.offset = Vec2::default();
            self.webtoon_follow_current();
        }
    }

    /// 목록이나 현재 위치가 바뀌었다(스캔·정렬·삭제·열기): 앵커를 현재 파일의 맨 위로 맞추고 줄을 다시 만든다.
    pub(super) fn webtoon_follow_current(&mut self) {
        let i = self.list.current_index().unwrap_or(0);
        if self.web.anchor.index != i {
            self.web.anchor = ScrollAnchor { index: i, px: 0.0 };
        }
        self.web.from_below = None;
        self.web.dirty = true;
        self.web.keep = 0..0; // 창을 다시 맞춘다
    }

    /// 업로드·GPU 예약이 실패한 장을 내려놓고 실패로 기록한다(`on_failed`가 웹툰에서 부른다).
    pub(super) fn webtoon_drop_failed(&mut self, source: &SourceId) {
        if self.web.pages.remove(source).is_some() {
            self.web.failed.insert(source.clone());
        }
    }

    /// 열기·닫기·목록 교체: 쥐고 있던 이미지를 모두 내려놓고 현재 장의 맨 위로 간다.
    pub(super) fn webtoon_reset_pages(&mut self) {
        self.web.pages.clear();
        self.web.failed.clear();
        self.web.asked.clear();
        self.web.from_below = None;
        self.web.keep = 0..0;
        self.web.anchor.px = 0.0;
        self.web.dirty = true;
    }

    fn webtoon_build_strip(&self, width: f64, gap: f64) -> Strip {
        let entries = self.list.entries();
        let aspect = |i: usize| {
            let (w, h) = *entries.get(i).and_then(|e| self.dims.get(&e.id))?;
            (w > 0.0 && h > 0.0).then(|| f64::from(h) / f64::from(w))
        };
        Strip::build(entries.len(), aspect, width, gap)
    }

    /// 배치·앵커·창·현재 장을 최신으로 맞춘다. 창 크기·옵션·도착한 크기·명령이 바뀐 뒤 부른다(바뀐 것이 없으면 값싸다).
    pub(super) fn webtoon_refresh(&mut self) {
        if !self.webtoon_active() {
            return;
        }
        self.webtoon_sync_mode();
        let width = self.webtoon_content_width();
        let gap = f64::from(self.options.webtoon_gap);
        let key = (self.list.len(), width.to_bits(), gap.to_bits());
        if self.web.dirty || self.web.built_for != Some(key) {
            // 폭·쪽 수가 그대로이고 앵커 장이 위로 스크롤해 들어온 장이면, 그 장의 높이가 바뀔 때 장의 아래쪽을 붙든다.
            let same_shape =
                self.web.width == width && self.web.built_for.is_some_and(|k| k.0 == key.0);
            let old_height = self.web.strip.height(self.web.anchor.index);
            self.web.anchor = self.web.anchor.rescale(self.web.width, width);
            self.web.strip = self.webtoon_build_strip(width, gap);
            if same_shape && self.web.from_below == Some(self.web.anchor.index) {
                let new_height = self.web.strip.height(self.web.anchor.index);
                self.web.anchor.px =
                    (self.web.anchor.px + new_height - old_height).clamp(0.0, new_height);
            }
            #[cfg(test)]
            {
                self.web.builds += 1;
            }
            self.web.built_for = Some(key);
            self.web.width = width;
            self.web.dirty = false;
        }
        let h = self.viewport_h();
        // 앵커가 줄 밖이면(목록이 줄었거나 창이 커졌다) 끝으로 접는다. 범위 안이면 (장, 오프셋)을 그대로 둔다.
        let y = self.web.anchor.y(&self.web.strip);
        if self.web.anchor.index >= self.web.strip.len()
            || !(0.0..=max_scroll(&self.web.strip, h) + 1e-9).contains(&y)
        {
            self.web.anchor = scroll_to(&self.web.strip, y, h);
            self.web.from_below = None;
        }
        let y = self.web.anchor.y(&self.web.strip);
        let w = window(&self.web.strip, y, h, MARGIN_SCREENS, WEBTOON_MAX_PAGES);
        self.web.visible = w.visible;
        if w.keep != self.web.keep {
            self.webtoon_set_keep(w.keep);
        }
        self.webtoon_release_uncached();
        let current = self.web.anchor.index;
        if !self.list.is_empty() && Some(current) != self.list.current_index() {
            self.webtoon_set_current(current);
        }
    }

    /// 창이 바뀌었다: 벗어난 장은 내려놓고 새로 들어온 장은 캐시에서 꺼내 쥔다(없으면 요구한다). 실패한 장은 다시 쥐지
    /// 않고, 낮은 한도로 풀려 흐린 장은 캐시에서 빼고 다시 요구한다.
    fn webtoon_set_keep(&mut self, keep: Range<usize>) {
        let entries = self.list.entries();
        let in_window: Vec<&SourceId> = keep
            .clone()
            .filter_map(|i| entries.get(i))
            .map(|e| &e.id)
            .collect();
        self.web
            .pages
            .retain(|source, _| in_window.contains(&source));
        self.web.failed.retain(|source| in_window.contains(&source));
        self.web
            .asked
            .retain(|source, _| in_window.contains(&source));
        let ppp = f64::from(self.viewport().pixels_per_point);
        let wide = self.webtoon_content_width();
        let mut regenerate = false;
        let mut blurry = Vec::new();
        for i in keep.clone() {
            let Some(entry) = entries.get(i) else {
                continue;
            };
            if self.web.pages.contains_key(&entry.id) || self.web.failed.contains(&entry.id) {
                continue;
            }
            match self.cache.get(&Self::key_of(entry)) {
                Some(image) => {
                    let needed = needed_side(self.web.strip.height(i), wide, ppp);
                    if too_blurry(&image, needed, self.web.asked.get(&entry.id).copied()) {
                        blurry.push(entry.id.clone());
                    } else {
                        self.web.pages.insert(entry.id.clone(), image);
                    }
                }
                // 서비스는 끝난 것으로 아는데 우리에겐 없다: 새 세대로 다시 디코드시킨다.
                None => regenerate |= self.rejected.remove(&entry.id),
            }
        }
        self.web.keep = keep;
        regenerate |= self.webtoon_redo(&blurry);
        if regenerate {
            self.open_generation += 1;
            self.rejected.clear();
        }
        self.demand_dirty = true;
        // 현재 장이 그대로여도 창에 새로 들어온 장은 거리를 다시 매겨야 예산이 모자랄 때 첫 퇴출 대상이 되지 않는다.
        self.refresh_distances();
    }

    /// 흐리게 푼 장들을 캐시에서 빼고(현재 장이면 이미지도 비워) 다시 요구하게 한다. 지금 한도를 `asked`에 적는다.
    /// 새 세대로 올리는 것은 부른 쪽이 한다. 하나라도 있으면 `true`.
    fn webtoon_redo(&mut self, sources: &[SourceId]) -> bool {
        let side = self.webtoon_screen_max_side();
        for source in sources {
            self.cache.remove_source(source);
            self.web.asked.insert(source.clone(), side);
            if self.source.as_ref() == Some(source) {
                // 요구는 현재 장의 이미지가 없을 때만 낸다. 선명한 것이 올 때까지 화면의 장(`pages`)은 그대로 둔다.
                self.image = None;
                self.screen_img = None;
                self.loading = true;
            }
        }
        !sources.is_empty()
    }

    /// 캐시가 내보낸 뒤에도 장 이미지를 쥐고 있으면 예산 밖 메모리가 된다: 화면에 보이지 않는(위아래 여유) 장은 캐시에 있을
    /// 때만 쥔다. 화면에 보이는 장(과 현재 장)은 그리는 중이라 쥐고 간다(상한: 보이는 장 수 × 장당 버퍼 상한, D-69).
    fn webtoon_release_uncached(&mut self) {
        if self.web.pages.is_empty() {
            return;
        }
        let entries = self.list.entries();
        let current = self.source.as_ref();
        let doomed: Vec<SourceId> = self
            .web
            .keep
            .clone()
            .filter(|i| !self.web.visible.contains(i))
            .filter_map(|i| entries.get(i))
            .filter(|e| {
                current != Some(&e.id)
                    && self.web.pages.contains_key(&e.id)
                    && !self.cache.contains(&Self::key_of(e))
            })
            .map(|e| e.id.clone())
            .collect();
        for id in doomed {
            self.web.pages.remove(&id);
        }
    }

    /// 화면 맨 위선에 걸친 장이 바뀌었다: 현재 장·이미지를 맞춘다(재생 상태·쥔 이미지는 그대로 둔다).
    fn webtoon_set_current(&mut self, i: usize) {
        if !self.list.set_index(i) {
            return;
        }
        let Some(entry) = self.list.current().cloned() else {
            return;
        };
        let image = self
            .web
            .pages
            .get(&entry.id)
            .cloned()
            .or_else(|| self.cache.get(&Self::key_of(&entry)));
        self.source = Some(entry.id.clone());
        self.current_stamp = Some(entry.stamp.clone());
        self.error = None;
        self.screen_img = image.clone();
        self.full_img = None;
        self.full_denied = false;
        self.last_full_need = false;
        self.loading = image.is_none();
        self.image = image;
        if self.image.is_none() && self.rejected.remove(&entry.id) {
            self.open_generation += 1;
            self.rejected.clear();
        }
        self.refresh_distances();
        self.demand_dirty = true;
    }

    /// 디코드 결과가 왔다(`accept` 끝에서 부른다): 창 안의 장이면 쥐고, 새 크기로 배치를 다시 맞춘다. 낮은 한도로 풀려
    /// 흐린 장(크기를 알기 전의 추정 높이로 한도가 정해졌다)이면 새 세대로 다시 요구한다.
    pub(super) fn webtoon_arrived(
        &mut self,
        source: &SourceId,
        level: Level,
        image: &Arc<DecodedImage>,
        cached: bool,
    ) {
        let index = (level == Level::Screen)
            .then(|| self.list.index_of(source))
            .flatten();
        if let Some(i) = index {
            let inside = self.web.keep.contains(&i);
            // 캐시가 거절한 장은 쥐지 않는다(예산 밖 메모리가 된다). 현재 장만 한 장 보기처럼 예외다.
            if inside
                && !self.web.failed.contains(source)
                && (cached || self.source.as_ref() == Some(source))
            {
                self.web.pages.insert(source.clone(), Arc::clone(image));
            }
        }
        self.demand_dirty = true;
        self.webtoon_refresh(); // 도착한 크기가 줄에 들어간다
        let Some(i) = index else { return };
        let holds = self
            .web
            .pages
            .get(source)
            .is_some_and(|held| Arc::ptr_eq(held, image));
        let needed = needed_side(
            self.web.strip.height(i),
            self.webtoon_content_width(),
            f64::from(self.viewport().pixels_per_point),
        );
        if holds && too_blurry(image, needed, self.web.asked.get(source).copied()) {
            self.webtoon_redo(std::slice::from_ref(source));
            self.open_generation += 1;
            self.rejected.clear();
        }
    }

    // ---- 요구 ----

    /// 디코드 요구의 창: (현재 장 기준 위치, 우선순위). 보이는 장 → 아래 여유 → 위 여유(가까운 쪽부터).
    pub(super) fn webtoon_window_offsets(&self) -> Vec<(isize, Priority)> {
        let Some(cur) = self.list.current_index() else {
            return Vec::new();
        };
        let rel = |i: usize| Some(isize::try_from(i).ok()? - isize::try_from(cur).ok()?);
        let (vis, keep) = (&self.web.visible, &self.web.keep);
        let mut out = vec![(0, Priority::Visible)];
        out.extend(
            vis.clone()
                .filter(|&i| i != cur)
                .filter_map(rel)
                .map(|d| (d, Priority::Visible)),
        );
        out.extend(
            (vis.end.max(keep.start)..keep.end)
                .filter(|&i| i != cur)
                .filter_map(rel)
                .map(|d| (d, Priority::Next)),
        );
        out.extend(
            (keep.start..vis.start.min(keep.end))
                .rev()
                .filter(|&i| i != cur)
                .filter_map(rel)
                .map(|d| (d, Priority::Prev)),
        );
        out
    }

    /// 웹툰 `Level::Screen` 디코드의 긴 변 한도(픽셀): 창 안 장들의 (추정 포함) 표시 높이 중 가장 긴 것을 물리 픽셀로.
    /// 원본보다 크게 늘리지는 않는다(디코더가 `min(1, 한도/긴 변)`로 줄이기만 한다). 아주 긴 장은 상한에서 줄어든다.
    pub(super) fn webtoon_screen_max_side(&self) -> u32 {
        let tallest = self
            .web
            .keep
            .clone()
            .map(|i| self.web.strip.height(i))
            .fold(0.0_f64, f64::max);
        needed_side(
            tallest,
            self.webtoon_content_width(),
            f64::from(self.viewport().pixels_per_point),
        )
    }

    /// 크기 조회를 부탁할 장들(가까운 순, 같으면 아래쪽 먼저): 아직 크기를 모르고 조회가 실패하지도 않은 일반 파일만, 최대 `max`개.
    /// 압축 안 장은 풀어야 해서 조회하지 않는다(디코드가 올 때까지 추정한다).
    pub fn probe_wanted(&self, max: usize) -> Vec<SourceId> {
        if !self.webtoon_active() {
            return Vec::new();
        }
        let n = self.list.len();
        let cur = self.web.anchor.index.min(n.saturating_sub(1));
        let entries = self.list.entries();
        let mut out = Vec::new();
        for d in 0..=PROBE_RADIUS {
            let (after, before) = (cur.checked_add(d), cur.checked_sub(d));
            for i in [after, before.filter(|_| d > 0)].into_iter().flatten() {
                if let Some(e) = entries.get(i)
                    && matches!(e.id, SourceId::File { .. })
                    && !self.dims.contains_key(&e.id)
                    && !self.web.probe_failed.contains(&e.id)
                {
                    out.push(e.id.clone());
                }
            }
            if out.len() >= max {
                break;
            }
        }
        out.truncate(max);
        out
    }

    /// 머리만 읽어 알아낸 크기가 도착했다(`SizeProbe`의 결과).
    pub fn on_probed(&mut self, source: &SourceId, width: u32, height: u32) {
        self.on_probed_batch(&[ProbeResult {
            source: source.clone(),
            size: Some((width, height)),
        }]);
    }

    /// 끝난 크기 조회들이 도착했다(프레임마다 한꺼번에: 줄 다시 만들기는 O(n)이라 결과마다 하지 않는다). 이미 아는 장·쓸 수
    /// 없는 크기는 무시하고, 읽지 못한 장(`size`가 `None`)은 다시 부탁하지 않게 기억한다.
    pub fn on_probed_batch(&mut self, results: &[ProbeResult]) {
        if !self.webtoon_active() {
            return;
        }
        let mut learned = false;
        for r in results {
            match r.size {
                None => {
                    if self.web.probe_failed.len() < crate::collection::MAX_LIST_ENTRIES {
                        self.web.probe_failed.insert(r.source.clone());
                    }
                }
                Some((width, height))
                    if width != 0
                        && height != 0
                        && !self.dims.contains_key(&r.source)
                        && self.dims.len() < crate::collection::MAX_LIST_ENTRIES =>
                {
                    self.dims
                        .insert(r.source.clone(), (width as f32, height as f32));
                    learned = true;
                }
                Some(_) => {}
            }
        }
        if learned {
            self.web.dirty = true;
            self.webtoon_refresh();
        }
    }

    // ---- 변경 감지(작업 중 파일 갱신) ----

    /// 파일이 바뀌었다고 알려 온 장을 웹툰 상태에서 내려놓는다(다시 훑기 병합이 부른다; `tick_webtoon`이 하는 것과 같다).
    pub(super) fn webtoon_forget_source(&mut self, id: &SourceId) {
        self.web.pages.remove(id);
        self.web.failed.remove(id);
        self.web.asked.remove(id);
        self.web.probe_failed.remove(id);
        self.web.dirty = true;
    }

    /// 웹툰에서 열지 못한 장(현재 장이 아닌 것 포함)의 수. 상태 줄이 개수로 알린다(D-83).
    pub fn webtoon_failed_pages(&self) -> usize {
        if self.webtoon_active() {
            self.web.failed.len()
        } else {
            0
        }
    }

    /// 다음 변경 확인 시각(웹툰이 아니면 `None`). UI가 이때 다시 그리게 예약한다.
    pub fn webtoon_check_due(&self, now: Instant) -> Option<Instant> {
        self.webtoon_active()
            .then(|| self.web.last_check.map_or(now, |t| t + CHECK_EVERY))
    }

    /// 1초에 한 번 보이는 장들의 `FileStamp`(길이·수정 시각)를 보고, 바뀐 장은 내려놓고 다시 디코드시킨다
    /// (다른 장은 건드리지 않는다). 바뀐 것이 있으면 `true`.
    pub fn tick_webtoon(&mut self, now: Instant) -> bool {
        if !self.webtoon_active()
            || self
                .web
                .last_check
                .is_some_and(|t| now.saturating_duration_since(t) < CHECK_EVERY)
        {
            return false;
        }
        self.web.last_check = Some(now);
        let changed: Vec<(SourceId, crate::source::FileStamp)> = self
            .web
            .visible
            .clone()
            .filter_map(|i| self.list.entries().get(i))
            .filter_map(|e| {
                let stamp = stat_stamp(&e.id).filter(|s| *s != e.stamp)?;
                Some((e.id.clone(), stamp))
            })
            .collect();
        for (id, stamp) in &changed {
            self.list.update_stamp(id, stamp.clone());
            self.cache.remove_source(id);
            self.web.pages.remove(id);
            self.web.failed.remove(id);
            self.web.asked.remove(id);
            self.rejected.remove(id);
            self.drop_anim(id);
            if self.source.as_ref() == Some(id) {
                self.image = None;
                self.screen_img = None;
                self.current_stamp = Some(stamp.clone());
                self.loading = true;
            }
        }
        if changed.is_empty() {
            return false;
        }
        // 새 세대: 서비스가 끝난 것으로 아는 옛 결과를 버린다(캐시에 있는 다른 장은 요구에서 빠지므로 다시 풀지 않는다).
        self.open_generation += 1;
        self.rejected.clear();
        self.demand_dirty = true;
        self.webtoon_refresh();
        true
    }

    // ---- 명령 ----

    fn webtoon_max_scroll(&self) -> f64 {
        max_scroll(&self.web.strip, self.viewport_h())
    }

    /// 위·아래로 더 스크롤할 수 있는가(`down`).
    pub(super) fn webtoon_can_scroll(&self, down: bool) -> bool {
        let y = self.web.anchor.y(&self.web.strip);
        if down {
            y < self.webtoon_max_scroll() - EDGE_EPS
        } else {
            y > EDGE_EPS
        }
    }

    /// 다음·이전 장의 맨 위로 갈 수 있는가(끝에서 더 못 가면 거짓).
    pub(super) fn webtoon_can_step(&self, forward: bool) -> bool {
        step_page(self.web.anchor, &self.web.strip, forward, self.viewport_h()).is_some()
    }

    fn webtoon_scroll_by(&mut self, dy: f64) {
        let h = self.viewport_h();
        let before = self.web.anchor.index;
        self.web.anchor = scroll_by(self.web.anchor, &self.web.strip, dy, h);
        // 위로 스크롤해 윗장으로 들어갔다면 그 장은 아래쪽에서 읽기 시작한 것이다(아래로 가면 잊는다).
        self.web.from_below = if dy > 0.0 {
            None
        } else if self.web.anchor.index < before {
            Some(self.web.anchor.index)
        } else {
            self.web.from_below
        };
    }

    fn webtoon_pan_x(&mut self, dx: f32) {
        if !dx.is_finite() {
            return;
        }
        let shown = Vec2::new(self.webtoon_content_width() as f32, 0.0);
        let vp = self.viewport();
        let o = Self::clamp_offset(self.state.offset, shown, vp);
        self.state.offset = Self::clamp_offset(Vec2::new(o.x + dx, 0.0), shown, vp);
    }

    fn webtoon_step(&mut self, steps: isize) {
        if let Some(a) = step_pages(self.web.anchor, &self.web.strip, steps, self.viewport_h()) {
            self.web.anchor = a;
        }
    }

    fn set_webtoon_width(&mut self, percent: u16) {
        let (lo, hi) = WEBTOON_WIDTH_RANGE;
        self.options.webtoon_width = percent.clamp(lo, hi);
    }

    /// 웹툰에서 뜻이 달라지는 보기 명령을 처리한다. 처리했으면 `Some`(효과 목록), 아니면 `None`(일반 처리로).
    /// 회전·뒤집기·창 맞추기는 웹툰에서는 아무 일도 하지 않는다(장마다 크기가 달라 뜻이 없다).
    pub(super) fn webtoon_execute(&mut self, command: &Command) -> Option<Vec<Effect>> {
        // 스크롤이 아닌 명령(이동·점프·확대)은 "아래쪽에서 들어온 장" 기억을 지운다.
        if !matches!(
            command,
            Command::Pan { .. }
                | Command::PanUp
                | Command::PanDown
                | Command::PageUp
                | Command::PageDown
        ) {
            self.web.from_below = None;
        }
        let page = self.viewport_h() * PAGE_FRACTION;
        let key_step = f64::from(KEY_PAN_STEP) * f64::from(self.options.wheel_percent) / 100.0;
        match command {
            Command::Pan { delta } if delta.finite() => {
                self.webtoon_scroll_by(-f64::from(delta.y));
                self.webtoon_pan_x(delta.x);
            }
            Command::Pan { .. } => {}
            Command::PanUp => self.webtoon_scroll_by(-key_step),
            Command::PanDown => self.webtoon_scroll_by(key_step),
            Command::PanLeft => self.webtoon_pan_x(KEY_PAN_STEP),
            Command::PanRight => self.webtoon_pan_x(-KEY_PAN_STEP),
            Command::PageDown => self.webtoon_scroll_by(page),
            Command::PageUp => self.webtoon_scroll_by(-page),
            Command::Next => self.webtoon_step(1),
            Command::Prev => self.webtoon_step(-1),
            Command::NextTen => self.webtoon_step(super::nav::TEN),
            Command::PrevTen => self.webtoon_step(-super::nav::TEN),
            Command::First => self.web.anchor = scroll_to(&self.web.strip, 0.0, self.viewport_h()),
            Command::Last => {
                self.web.anchor = scroll_to(&self.web.strip, f64::INFINITY, self.viewport_h());
            }
            Command::MoveTo(anchor) => {
                let (dx, dy) = anchor.dir();
                if dy != 0 {
                    let y = if dy < 0 { 0.0 } else { f64::INFINITY };
                    self.web.anchor = scroll_to(&self.web.strip, y, self.viewport_h());
                }
                self.state.offset = Vec2::new(edge(dx), 0.0);
            }
            // 맞춤류·초기화는 창 폭에 맞춘다. 확대·축소는 폭 배율을 단계로 바꾼다.
            Command::Fit
            | Command::Actual
            | Command::FitWidth
            | Command::FitHeight
            | Command::ResetView => {
                self.set_webtoon_width(100);
                self.state.offset = Vec2::default();
            }
            Command::ZoomIn | Command::ZoomInStep | Command::ZoomInFine => {
                self.set_webtoon_width(next_width_step(self.options.webtoon_width, true));
            }
            Command::ZoomOut | Command::ZoomOutStep | Command::ZoomOutFine => {
                self.set_webtoon_width(next_width_step(self.options.webtoon_width, false));
            }
            Command::ZoomAt { factor, .. } => {
                if factor.is_finite() && *factor > 0.0 {
                    let w = (f32::from(self.options.webtoon_width) * factor).round();
                    self.set_webtoon_width(w.clamp(1.0, f32::from(u16::MAX)) as u16);
                }
            }
            Command::RotateCw
            | Command::RotateCcw
            | Command::FlipH
            | Command::FlipV
            | Command::FitWindow => {}
            _ => return None,
        }
        Some(Vec::new())
    }
}
