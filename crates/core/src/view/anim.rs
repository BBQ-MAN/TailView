//! 애니메이션 보기 상태: 재생 상태기계(`Playback`)와 풀어 둔 프레임 예약(`AnimState`). 시계는 `tick_animation`이
//! 받은 시각을 쓴다(UI가 매 프레임 `Instant::now()`를 넘기고, 시험은 가짜 시계를 넘긴다).

use super::Viewer;
use crate::animation::{AnimationHandle, MAX_RING, Playback};
use crate::i18n::{Lang, MsgKey, text, tr};
use crate::pixels::PixelBuffer;
use std::sync::Arc;
use std::time::Instant;

/// 한 애니메이션의 재생 상태. 버려지면 프레임 풀기를 멈춘다. 풀기 작업의 예산 몫은 작업 스레드가 쥐고 있다가
/// 디코더와 링을 놓은 뒤에 돌려준다(여기서 바로 놓으면 실제 메모리보다 예약이 먼저 풀린다).
#[derive(Debug)]
pub(super) struct AnimState {
    handle: AnimationHandle,
    playback: Playback,
    /// 프레임을 풀고 있는가(메모리가 모자라면 정지 화면으로만 보인다).
    active: bool,
    /// 시작할 때 링 예산을 나눈 애니메이션 수. 쌍이 생겨 몫이 더 잘게 나뉘면(합산 상한을 넘을 수 있다) 새 몫으로 다시
    /// 시작한다. 몫이 커지는 쪽(짝이 사라짐)은 작은 링을 그대로 쓴다(낭비일 뿐 상한은 지킨다).
    share: u64,
}

impl Drop for AnimState {
    fn drop(&mut self) {
        self.handle.deactivate();
    }
}

/// 화면 표시용 요약.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimStatus {
    /// 지금 프레임(0부터).
    pub frame: u32,
    pub count: u32,
    pub total_ms: u64,
    pub playing: bool,
    pub finished: bool,
    /// 프레임을 풀 수 있는가(아니면 정지 화면).
    pub playable: bool,
    /// 뒤쪽 프레임을 풀지 못했다.
    pub broken: bool,
}

impl Viewer {
    /// 프레임을 풀 수 있는 애니메이션을 보고 있는가(재생·프레임 이동 명령이 켜지는 조건). 두 쪽 보기는 두 쪽 중 하나라도.
    pub fn has_animation(&self) -> bool {
        self.anim.as_ref().is_some_and(|a| a.active)
            || self.partner_anim().is_some_and(|a| a.active)
    }

    fn partner_anim(&self) -> Option<&AnimState> {
        self.partner.as_ref()?.anim.as_ref()
    }

    /// 링 예산을 나눌 애니메이션 수: 두 쪽 보기에서 짝이 있는 쌍이면 2(장당 캐시/8), 아니면 1(캐시/4). 합산이 캐시/4를 넘지 않는다.
    fn anim_share(&self) -> u64 {
        if self.spread().is_some_and(|s| s.trail.is_some()) {
            2
        } else {
            1
        }
    }

    /// 지금 이미지에 맞게 재생 상태를 만들거나 버린다.
    fn sync_anim(&mut self, now: Instant) {
        let handle = self.image.as_ref().and_then(|i| i.animation()).cloned();
        let share = self.anim_share();
        match (&self.anim, handle) {
            (Some(a), Some(h)) if a.handle == h && a.share >= share => {}
            (_, Some(h)) => {
                self.anim = None; // 옛 예약을 먼저 돌려준다
                self.anim = Some(self.start_anim(h, now, share));
            }
            (_, None) => self.anim = None,
        }
    }

    /// 짝 쪽의 재생 상태를 맞춘다(리드와 같은 규칙, 링 예산은 절반씩).
    fn sync_partner_anim(&mut self, now: Instant) {
        let handle = self
            .partner
            .as_ref()
            .and_then(|p| p.image.as_ref())
            .and_then(|i| i.animation())
            .cloned();
        let share = self.anim_share();
        let current = self.partner_anim().map(|a| (a.handle.clone(), a.share));
        match (current, handle) {
            (Some((c, s)), Some(h)) if c == h && s >= share => {}
            (_, Some(h)) => {
                if let Some(p) = self.partner.as_mut() {
                    p.anim = None; // 옛 예약을 먼저 돌려준다
                }
                let state = self.start_anim(h, now, share);
                if let Some(p) = self.partner.as_mut() {
                    p.anim = Some(state);
                }
            }
            (_, None) => {
                if let Some(p) = self.partner.as_mut() {
                    p.anim = None;
                }
            }
        }
    }

    /// 재생을 시작한다. 링 크기는 ≤ 8개·캐시/4(`share`장이 나눠 쓴다) 이내이고, 프레임 + 디코더 캔버스 바이트를 캐시
    /// 예산에서 잡는다. 못 잡으면 링을 1개로 줄여 보고, 그래도 안 되면 정지 화면(0번 프레임)으로 둔다.
    fn start_anim(&mut self, handle: AnimationHandle, now: Instant, share: u64) -> AnimState {
        let frame_bytes = handle.frame_bytes().max(1);
        let by_budget = (self.budget.cache_limit() / 4 / share.max(1)) / frame_bytes;
        let wanted = usize::try_from(by_budget.min(MAX_RING as u64)).unwrap_or(0);
        let mut state = AnimState {
            playback: Playback::new(handle.delays_ms().to_vec(), handle.loops(), now),
            handle,
            active: false,
            share,
        };
        // 링 `wanted`개로 먼저, 안 되면 1개로. 한 장도 캐시/4에 안 들어가면(wanted == 0) 정지 화면이다.
        let tries = if wanted > 1 {
            vec![wanted, 1]
        } else {
            vec![wanted]
        };
        for cap in tries.into_iter().filter(|&c| c >= 1) {
            let Ok(r) = self.cache.reserve_extra(state.handle.working_bytes(cap)) else {
                continue;
            };
            state.active = state.handle.activate_leased(cap, Some(r));
            break;
        }
        state
    }

    /// 매 프레임 부른다: 시각 `now`로 재생을 진행하고 프레임이 바뀌었으면 `true`.
    pub fn tick_animation(&mut self, now: Instant) -> bool {
        self.anim_now = Some(now);
        self.sync_anim(now);
        let partner_changed = self.tick_partner_animation(now);
        let Some(a) = self.anim.as_mut().filter(|a| a.active) else {
            return partner_changed;
        };
        let avail = a.handle.available_count();
        if avail < a.playback.count() {
            a.playback.truncate(avail);
        }
        let changed = a.playback.tick(now);
        a.handle.frame(a.playback.index()); // 지금 프레임을 알려 앞을 미리 풀게 한다
        changed || partner_changed
    }

    /// 두 쪽 보기의 짝 쪽 재생을 진행한다. 바뀌었으면 `true`.
    fn tick_partner_animation(&mut self, now: Instant) -> bool {
        self.sync_partner_anim(now);
        let Some(a) = self
            .partner
            .as_mut()
            .and_then(|p| p.anim.as_mut())
            .filter(|a| a.active)
        else {
            return false;
        };
        let avail = a.handle.available_count();
        if avail < a.playback.count() {
            a.playback.truncate(avail);
        }
        let changed = a.playback.tick(now);
        a.handle.frame(a.playback.index());
        changed
    }

    /// 다음 프레임으로 넘어갈 시각(멈췄으면 `None`; 두 쪽이면 이른 쪽). UI가 이때 다시 그리게 예약한다.
    pub fn animation_due(&self) -> Option<Instant> {
        let due = |a: Option<&AnimState>| a.filter(|a| a.active)?.playback.due();
        match (due(self.anim.as_ref()), due(self.partner_anim())) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// 지금 보여 줄 프레임 번호와 그 픽셀(아직 풀리지 않았으면 `None`). 애니메이션이 아니면 `None`.
    pub fn animation_frame(&self) -> Option<(u32, Option<Arc<PixelBuffer>>)> {
        let a = self.anim.as_ref()?;
        let index = if a.active { a.playback.index() } else { 0 };
        Some((index, a.handle.frame(index)))
    }

    /// 짝 쪽의 지금 프레임 번호와 픽셀(짝이 애니메이션이 아니면 `None`).
    pub fn partner_animation_frame(&self) -> Option<(u32, Option<Arc<PixelBuffer>>)> {
        let a = self.partner_anim()?;
        let index = if a.active { a.playback.index() } else { 0 };
        Some((index, a.handle.frame(index)))
    }

    /// 정보 표시용 요약(애니메이션이 아니면 `None`).
    pub fn animation_status(&self) -> Option<AnimStatus> {
        Self::status_of(self.anim.as_ref()?)
    }

    /// 짝 쪽의 요약(짝이 애니메이션이 아니면 `None`).
    pub fn partner_animation_status(&self) -> Option<AnimStatus> {
        Self::status_of(self.partner_anim()?)
    }

    fn status_of(a: &AnimState) -> Option<AnimStatus> {
        Some(AnimStatus {
            frame: if a.active { a.playback.index() } else { 0 },
            count: a.handle.frame_count(),
            total_ms: a.handle.total_ms(),
            playing: a.active && a.playback.is_playing(),
            finished: a.active && a.playback.is_finished(),
            playable: a.active,
            broken: a.handle.error().is_some(),
        })
    }

    /// "프레임 3 / 24 · 2.4초 · 재생 중" 같은 한 줄.
    pub fn animation_text(&self, lang: Lang) -> Option<String> {
        let s = self.animation_status()?;
        let state = if !s.playable {
            MsgKey::AnimStill
        } else if s.broken {
            MsgKey::AnimBroken
        } else if s.finished {
            MsgKey::AnimFinished
        } else if s.playing {
            MsgKey::AnimPlaying
        } else {
            MsgKey::AnimPaused
        };
        let seconds = format!("{:.1}", s.total_ms as f64 / 1000.0);
        Some(tr(
            lang,
            MsgKey::AnimInfo,
            &[
                ("frame", &(s.frame + 1).to_string()),
                ("count", &s.count.to_string()),
                ("seconds", &seconds),
                ("state", text(lang, state)),
            ],
        ))
    }

    /// 재생 명령을 리드와 짝(있으면)에 함께 건다.
    fn anim_apply(&mut self, mut f: impl FnMut(&mut Playback, Instant)) {
        let now = self.anim_now.unwrap_or_else(Instant::now);
        self.sync_anim(now);
        if let Some(a) = self.anim.as_mut().filter(|a| a.active) {
            f(&mut a.playback, now);
            a.handle.frame(a.playback.index());
        }
        self.sync_partner_anim(now);
        if let Some(a) = self
            .partner
            .as_mut()
            .and_then(|p| p.anim.as_mut())
            .filter(|a| a.active)
        {
            f(&mut a.playback, now);
            a.handle.frame(a.playback.index());
        }
    }

    pub(super) fn anim_toggle(&mut self) {
        self.anim_apply(|p, now| p.toggle(now));
    }
    pub(super) fn anim_step(&mut self, delta: i64) {
        self.anim_apply(|p, _| p.step(delta));
    }
    pub(super) fn anim_edge(&mut self, first: bool) {
        self.anim_apply(|p, _| {
            if first {
                p.first();
            } else {
                p.last();
            }
        });
    }
}
