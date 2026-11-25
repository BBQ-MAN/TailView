//! `Viewer`의 두 쪽 보기(D-53): 리드 쪽 = 목록의 현재 위치, 짝 쪽은 `partner`가 쥔다. 쪽 배치 규칙은 `spread.rs`(순수 함수)이고
//! 여기는 상태·넘기기·묶음 기하·요구 창을 맡는다. 묶음(두 쪽)이 확대·이동·맞춤의 단위다.

use super::spread::{Pages, Spread};
use super::{Vec2, Viewer};
use crate::cache::CacheKey;
use crate::command::Effect;
use crate::pixels::{DecodedImage, Level};
use crate::service::Priority;
use crate::source::SourceId;
use std::sync::Arc;

/// 방향 적용 크기를 기억하는 쪽 수의 상한(목록 상한과 같다).
const MAX_DIMS: usize = crate::collection::MAX_LIST_ENTRIES;

/// 두 쪽 보기의 짝 쪽. 디코드가 끝나기 전에는 `image`가 없다.
#[derive(Debug)]
pub(super) struct Partner {
    pub(super) source: SourceId,
    pub(super) image: Option<Arc<DecodedImage>>,
    /// 디코드가 실패했다: 리드만 보인다.
    pub(super) failed: bool,
}

/// 묶음의 한 쪽: 출처·이미지·묶음 안에서의 너비(공통 높이로 맞춘 가상 픽셀).
pub(super) struct BundlePage<'a> {
    pub(super) source: &'a SourceId,
    pub(super) image: &'a Arc<DecodedImage>,
    pub(super) width: f32,
}

/// 화면에 함께 놓이는 쪽들(왼쪽부터)과 묶음 크기(가상 픽셀).
pub(super) struct Bundle<'a> {
    pub(super) pages: Vec<BundlePage<'a>>,
    pub(super) size: Vec2,
}

pub(super) fn usable(d: Vec2) -> bool {
    d.x.is_finite() && d.y.is_finite() && d.x > 0.0 && d.y > 0.0
}

impl Viewer {
    /// 두 쪽 보기가 켜져 있는가.
    pub fn spread_active(&self) -> bool {
        self.options.spread && !self.options.webtoon
    }

    /// 지금 보이는 쪽(리드·짝). 한 장 보기이거나 목록에 현재 위치가 없으면 `None`.
    pub fn spread(&self) -> Option<Spread> {
        if !self.spread_active() {
            return None;
        }
        let lead = self.list.current_index()?;
        self.with_pages(|p| p.spread_at(lead, self.lone))
    }

    /// 쪽 배치 입력(목록 길이·표지 따로·알려진 크기)으로 `f`를 부른다.
    pub(super) fn with_pages<R>(&self, f: impl FnOnce(Pages<'_>) -> R) -> R {
        let entries = self.list.entries();
        let lookup = |i: usize| entries.get(i).and_then(|e| self.dims.get(&e.id)).copied();
        f(Pages {
            total: entries.len(),
            cover_alone: self.options.cover_alone,
            sizes: &lookup,
        })
    }

    /// 두 쪽 보기의 짝 쪽 이미지(아직 안 왔거나 짝이 없으면 `None`).
    pub fn partner_image(&self) -> Option<&Arc<DecodedImage>> {
        self.partner.as_ref()?.image.as_ref()
    }

    /// 두 쪽 보기의 짝 쪽 출처(짝이 있어야 하면).
    pub fn partner_source(&self) -> Option<&SourceId> {
        self.partner.as_ref().map(|p| &p.source)
    }

    /// 쪽 `i`의 출처.
    fn id_at(&self, i: usize) -> Option<SourceId> {
        self.list.entries().get(i).map(|e| e.id.clone())
    }

    /// 짝을 기다리는 중인가(짝이 있어야 하는데 아직 안 왔고 실패도 아니다).
    pub(super) fn partner_pending(&self) -> bool {
        self.partner
            .as_ref()
            .is_some_and(|p| p.image.is_none() && !p.failed)
    }

    /// 한 쪽의 방향 적용 크기를 기억한다(이웃이 펼침면인지 알려면 디코드가 한 번은 끝나야 한다).
    pub(super) fn record_dim(&mut self, source: &SourceId, image: &DecodedImage) {
        if self.dims.len() >= MAX_DIMS && !self.dims.contains_key(source) {
            return;
        }
        let (w, h) = image
            .orientation
            .display_size(image.source_width as f32, image.source_height as f32);
        if self.dims.insert(source.clone(), (w, h)) != Some((w, h)) {
            self.web.dirty = true; // 웹툰 배치의 높이가 바뀐다
        }
    }

    /// 지금 쌍의 짝이 `partner`와 맞도록 고친다: 짝이 바뀌었으면 캐시에서 가져오고(없으면 기다림), 짝이 없어졌으면
    /// 놓는다(애니메이션 재생도 함께 멈춘다). 바뀌었으면 디코드 요구가 달라진 것이다.
    pub(super) fn sync_partner(&mut self) {
        let want = self
            .spread()
            .and_then(|s| s.trail)
            .and_then(|t| self.id_at(t));
        match (&self.partner, want) {
            (Some(p), Some(w)) if p.source == w => {}
            (None, None) => {}
            (_, None) => {
                self.release_partner_anim();
                self.partner = None;
                self.demand_dirty = true;
            }
            (_, Some(w)) => {
                let image = self.list.stamp_of(&w).cloned().and_then(|stamp| {
                    self.cache.get(&CacheKey {
                        source: w.clone(),
                        stamp,
                        level: Level::Screen,
                    })
                });
                if image.is_none() && self.rejected.remove(&w) {
                    // 서비스는 끝난 것으로 아는데 우리에겐 없다: 새 세대로 다시 디코드시킨다.
                    self.open_generation += 1;
                    self.rejected.clear();
                }
                self.release_partner_anim();
                self.partner = Some(Partner {
                    source: w,
                    image,
                    failed: false,
                });
                self.demand_dirty = true;
            }
        }
    }

    /// 짝 쪽 재생을 멈추고 예약을 돌려준다(짝이 사라지거나 바뀐다).
    fn release_partner_anim(&mut self) {
        if let Some(source) = self.partner.as_ref().map(|p| p.source.clone()) {
            self.drop_anim(&source);
        }
    }

    /// 디코드가 끝난 `source`가 짝이면 받는다.
    pub(super) fn partner_arrived(&mut self, source: &SourceId, image: &Arc<DecodedImage>) {
        if let Some(p) = self.partner.as_mut().filter(|p| &p.source == source) {
            p.image = Some(Arc::clone(image));
            p.failed = false;
        }
    }

    /// `source`가 짝이면 실패로 표시한다(리드만 보인다). 짝이었으면 `true`.
    pub(super) fn partner_failed(&mut self, source: &SourceId) -> bool {
        match self.partner.as_mut().filter(|p| &p.source == source) {
            Some(p) => {
                p.failed = true;
                true
            }
            None => false,
        }
    }

    /// 화면에 놓일 쪽들. 한 장 보기(또는 짝이 없는 쪽)는 한 장, 두 쪽이면 두 장을 공통 높이(짧은 쪽에 맞춤: 확대하지 않아
    /// 화질이 그대로다)로 놓는다. 오른쪽→왼쪽이면 짝이 왼쪽에 온다.
    pub(super) fn bundle(&self) -> Option<Bundle<'_>> {
        let source = self.source.as_ref()?;
        let image = self.image.as_ref()?;
        let d0 = self.display_pixels(image);
        if !usable(d0) {
            return None;
        }
        let single = || Bundle {
            pages: vec![BundlePage {
                source,
                image,
                width: d0.x,
            }],
            size: d0,
        };
        let Some(partner) = self.partner.as_ref().filter(|p| !p.failed) else {
            return Some(single());
        };
        let Some(pimage) = partner.image.as_ref() else {
            return Some(single());
        };
        let d1 = self.display_pixels(pimage);
        if !usable(d1) {
            return Some(single());
        }
        let height = d0.y.min(d1.y);
        let lead = BundlePage {
            source,
            image,
            width: d0.x * height / d0.y,
        };
        let trail = BundlePage {
            source: &partner.source,
            image: pimage,
            width: d1.x * height / d1.y,
        };
        let size = Vec2::new(lead.width + trail.width, height);
        let pages = if self.options.rtl {
            vec![trail, lead]
        } else {
            vec![lead, trail]
        };
        Some(Bundle { pages, size })
    }

    /// 두 쪽 보기 옵션(보기 방식·오른쪽→왼쪽·표지 따로)이 바뀐 뒤: 모드를 맞추고 리드는 그대로 두고 짝을 다시 정한다.
    pub(super) fn apply_spread_options(&mut self) -> Vec<Effect> {
        self.state.mode = self.options.view_mode();
        self.lone = false;
        self.release_partner_anim();
        self.partner = None;
        self.sync_partner();
        self.state.offset = self.anchor_offset();
        self.webtoon_sync_mode();
        self.reselect();
        self.webtoon_refresh();
        if self.list.current_index().is_some() {
            vec![Effect::DemandChanged]
        } else {
            Vec::new()
        }
    }

    /// 앞쪽 이동 후보를 리드로 옮기고 현재 쪽을 보여 준다. `lone`은 겹침 방지로 혼자 보일 때.
    fn go_spread(&mut self, target: Option<(usize, bool)>) -> Vec<Effect> {
        let Some((to, lone)) = target else {
            return Vec::new();
        };
        if Some(to) == self.list.current_index() && lone == self.lone {
            return Vec::new();
        }
        if !self.list.set_index(to) {
            return Vec::new();
        }
        self.next_lone = lone;
        self.show_current()
    }

    fn lead_index(&self) -> Option<usize> {
        self.list.current_index()
    }

    /// 다음 쌍으로.
    pub(super) fn spread_next(&mut self) -> Vec<Effect> {
        let target = self
            .lead_index()
            .and_then(|l| self.with_pages(|p| p.next_lead(l, self.lone)))
            .map(|to| (to, false));
        self.go_spread(target)
    }

    /// 앞 쌍으로.
    pub(super) fn spread_prev(&mut self) -> Vec<Effect> {
        let target = self
            .lead_index()
            .and_then(|l| self.with_pages(|p| p.prev_lead(l)));
        self.go_spread(target)
    }

    /// 처음(`0`)·끝(`usize::MAX`)으로: 현재 짝 위상을 지킨다.
    pub(super) fn spread_jump(&mut self, target: usize) -> Vec<Effect> {
        let to = self.lead_index().map(|l| {
            if target == 0 {
                0
            } else {
                self.with_pages(|p| p.snap_lead(target, l))
            }
        });
        self.go_spread(to.map(|t| (t, false)))
    }

    /// 10쪽 뒤·앞으로(`TEN`쪽, 쌍이 모두 둘이면 5쌍): 짝 위상을 지키고 끝에서 멈춘다.
    pub(super) fn spread_ten(&mut self, forward: bool) -> Vec<Effect> {
        let to = self.lead_index().map(|l| {
            let wanted = if forward {
                l.saturating_add(super::nav::TEN.unsigned_abs())
            } else {
                l.saturating_sub(super::nav::TEN.unsigned_abs())
            };
            self.with_pages(|p| p.snap_lead(wanted, l))
        });
        self.go_spread(to.map(|t| (t, false)))
    }

    /// 한 장씩 밀기: 리드를 한 장 뒤(`forward`)나 앞으로 옮겨 어긋난 짝을 맞춘다.
    pub(super) fn spread_shift(&mut self, forward: bool) -> Vec<Effect> {
        if !self.spread_active() {
            return Vec::new();
        }
        let target = self
            .lead_index()
            .and_then(|l| self.with_pages(|p| p.shift_lead(l, forward)))
            .map(|to| (to, false));
        self.go_spread(target)
    }

    /// 한 장씩 밀 수 있는가(두 쪽 보기이고 그쪽에 쪽이 있다).
    pub fn can_shift_spread(&self, forward: bool) -> bool {
        self.spread_active()
            && self
                .lead_index()
                .and_then(|l| self.with_pages(|p| p.shift_lead(l, forward)))
                .is_some()
    }

    /// 다음 쌍이 있는가(두 쪽 보기).
    pub(super) fn spread_has_next(&self) -> bool {
        self.lead_index()
            .and_then(|l| self.with_pages(|p| p.next_lead(l, self.lone)))
            .is_some()
    }

    /// 앞 쌍이 있는가(두 쪽 보기).
    pub(super) fn spread_has_prev(&self) -> bool {
        self.lead_index()
            .and_then(|l| self.with_pages(|p| p.prev_lead(l)))
            .is_some()
    }

    /// 상태 줄의 위치: 두 쪽이면 "12-13 / 120"(1부터), 짝이 실패했으면 "12 / 120".
    pub(super) fn position_text(&self) -> Option<String> {
        let (pos, total) = self.list.position()?;
        // 짝이 풀리지 않았으면 화면에는 리드만 있다: 범위로 적지 않는다.
        let partner_failed = self.partner.as_ref().is_some_and(|p| p.failed);
        Some(match self.spread().and_then(|s| s.trail) {
            Some(t) if !partner_failed => format!("{pos}-{} / {total}", t + 1),
            _ => format!("{pos} / {total}"),
        })
    }

    /// 디코드 요구의 창: (현재 리드 기준 위치, 우선순위). 두 쪽 보기는 보이는 두 쪽 → 다음 쌍 → 앞 쌍 → 그다음 쌍의 리드.
    pub(super) fn spread_window(&self) -> Vec<(isize, Priority)> {
        let Some(lead) = self.lead_index() else {
            return vec![(0, Priority::Visible)];
        };
        let at = |i: usize| isize::try_from(i).ok().zip(isize::try_from(lead).ok());
        let rel = |i: usize| at(i).map(|(i, l)| i - l);
        let mut out = vec![(0, Priority::Visible)];
        self.with_pages(|p| {
            let Some(current) = p.spread_at(lead, self.lone) else {
                return;
            };
            if let Some(t) = current.trail.and_then(rel) {
                out.push((t, Priority::Visible));
            }
            let after = p.next_lead(lead, self.lone);
            if let Some(n) = after {
                for i in p
                    .spread_at(n, false)
                    .into_iter()
                    .flat_map(|s| std::iter::once(s.lead).chain(s.trail))
                {
                    out.extend(rel(i).map(|d| (d, Priority::Next)));
                }
            }
            if let Some((q, lone)) = p.prev_lead(lead) {
                for i in p
                    .spread_at(q, lone)
                    .into_iter()
                    .flat_map(|s| std::iter::once(s.lead).chain(s.trail))
                {
                    out.extend(rel(i).map(|d| (d, Priority::Prev)));
                }
            }
            if let Some(n2) = after.and_then(|n| p.next_lead(n, false)) {
                out.extend(rel(n2).map(|d| (d, Priority::Other)));
            }
        });
        out
    }
}
