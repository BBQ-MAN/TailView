//! 웹툰 모드의 순수 함수(D-61): 세로 이음 배치(`Strip`), 스크롤 위치 고정(`ScrollAnchor`), 가상화 창(`window`).
//! 상태·디코드·시간이 없고 입력만으로 결과가 정해진다. 위치는 `f64`다(20만 장 × 65,535 px 같은 합계도 소수 둘째 자리까지
//! 구별하려면 `f32`의 24비트로는 모자란다). 뷰어(`webtoon_view.rs`)가 이 함수들을 부른다.

use std::ops::Range;

/// 아무 크기도 모를 때의 높이/너비 비율(세로로 긴 웹툰 컷의 흔한 값).
pub const DEFAULT_ASPECT: f64 = 2.0;
/// 한 장의 최소 표시 높이(논리 픽셀). 아주 납작한 이미지가 수천 장씩 한 화면에 들어오는 것을 막는다.
pub const MIN_PAGE_HEIGHT: f64 = 1.0;
/// 이웃한 장으로 이동할 때 "움직였다"고 보는 최소 거리.
const EPS: f64 = 0.5;
/// 입력 정리 상한: 비율은 이미지 한 변 상한(65,535)의 비, 폭·간격은 터무니없는 값을 막는 값.
const MAX_ASPECT: f64 = 65_535.0;
const MAX_WIDTH: f64 = 1.0e7;
const MAX_GAP: f64 = 1.0e6;

fn sane(v: f64, max: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, max)
    } else {
        0.0
    }
}

fn valid_aspect(a: f64) -> Option<f64> {
    (a.is_finite() && a > 0.0).then(|| a.clamp(1.0 / MAX_ASPECT, MAX_ASPECT))
}

/// 중앙값(짝수 개면 위쪽 가운데). 비었으면 `None`. 순서가 바뀐다.
pub fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mid = values.len() / 2;
    let (_, m, _) = values.select_nth_unstable_by(mid, f64::total_cmp);
    Some(*m)
}

/// 세로 이음 배치: 쪽 `i`의 윗선 `tops[i]`(첫 쪽이 0). 마지막 항목은 끝 표지(마지막 쪽 아래 + 간격)다.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    tops: Vec<f64>,
    gap: f64,
}

impl Default for Strip {
    fn default() -> Self {
        Self {
            tops: vec![0.0],
            gap: 0.0,
        }
    }
}

impl Strip {
    /// `n`장을 폭 `width`(논리 픽셀)에 맞춰 쌓는다. `aspect(i)`는 쪽 `i`의 높이/너비(방향 적용; 모르면 `None`).
    /// 모르는 쪽의 높이는 아는 쪽 비율의 중앙값(하나도 모르면 `DEFAULT_ASPECT`)으로 추정한다.
    pub fn build(n: usize, aspect: impl Fn(usize) -> Option<f64>, width: f64, gap: f64) -> Self {
        let (width, gap) = (sane(width, MAX_WIDTH), sane(gap, MAX_GAP));
        let known: Vec<Option<f64>> = (0..n).map(|i| aspect(i).and_then(valid_aspect)).collect();
        let mut sample: Vec<f64> = known.iter().flatten().copied().collect();
        let estimate = median(&mut sample).unwrap_or(DEFAULT_ASPECT);
        let mut tops = Vec::with_capacity(n.saturating_add(1));
        let mut y = 0.0;
        tops.push(y);
        for a in known {
            y += (a.unwrap_or(estimate) * width).max(MIN_PAGE_HEIGHT) + gap;
            tops.push(y);
        }
        Self { tops, gap }
    }

    /// 쪽 수.
    pub fn len(&self) -> usize {
        self.tops.len().saturating_sub(1)
    }

    /// 쪽이 없는가.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 전체 높이(마지막 쪽 아래 간격은 뺀다).
    pub fn total(&self) -> f64 {
        if self.is_empty() {
            0.0
        } else {
            (self.tops.last().copied().unwrap_or(0.0) - self.gap).max(0.0)
        }
    }

    /// 쪽 `i`의 윗선.
    pub fn top(&self, i: usize) -> Option<f64> {
        (i < self.len())
            .then(|| self.tops.get(i).copied())
            .flatten()
    }

    /// 쪽 `i`의 높이(없는 쪽은 0).
    pub fn height(&self, i: usize) -> f64 {
        match (self.top(i), self.tops.get(i.saturating_add(1))) {
            (Some(t), Some(next)) => (next - t - self.gap).max(0.0),
            _ => 0.0,
        }
    }

    /// 선 `y`에 윗선이 닿은(`top <= y`) 마지막 쪽. 선이 맨 위 밖이면 0번, 맨 아래 밖이면 마지막 쪽. 쪽이 없으면 `None`.
    pub fn index_at(&self, y: f64) -> Option<usize> {
        let last = self.len().checked_sub(1)?;
        let heads = self.tops.get(..self.len())?;
        // NaN은 비교가 모두 거짓이라 0번으로 떨어진다.
        let n = heads.partition_point(|t| *t <= y);
        Some(n.saturating_sub(1).min(last))
    }

    /// 구간 `[y0, y1)`에 조금이라도 겹치는 쪽들(간격만 걸치면 비어 있다).
    pub fn range_in(&self, y0: f64, y1: f64) -> Range<usize> {
        if y1.is_nan() || y0.is_nan() || y1 <= y0 {
            return 0..0;
        }
        let ends = self.tops.get(1..).unwrap_or(&[]);
        // 아래 끝이 y0 이하인 쪽은 이미 위로 지나갔다.
        let first = ends.partition_point(|t| *t - self.gap <= y0);
        let heads = self.tops.get(..self.len()).unwrap_or(&[]);
        let last = heads.partition_point(|t| *t < y1);
        if first >= last { 0..0 } else { first..last }
    }
}

/// 스크롤 위치: 화면 맨 위선이 `index`번 쪽 윗선에서 `px`만큼 아래다. 윗쪽 쪽의 높이가 바뀌어도 이 쌍은 그대로라
/// 화면의 내용이 튀지 않는다(윗쪽 높이 변화는 절대 위치 `y`만 보정한다).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ScrollAnchor {
    pub index: usize,
    pub px: f64,
}

impl ScrollAnchor {
    /// 줄 위의 절대 위치(목록이 줄어 `index`가 넘치면 마지막 쪽 기준으로 접는다).
    pub fn y(self, strip: &Strip) -> f64 {
        let i = self.index.min(strip.len().saturating_sub(1));
        strip.top(i).unwrap_or(0.0) + self.px
    }

    /// 절대 위치 `y`에 해당하는 앵커.
    pub fn at(strip: &Strip, y: f64) -> Self {
        let index = strip.index_at(y).unwrap_or(0);
        let px = if y.is_finite() {
            y - strip.top(index).unwrap_or(0.0)
        } else {
            0.0
        };
        Self { index, px }
    }

    /// 폭이 `old`에서 `new`로 바뀌었다: 쪽 안 오프셋도 같은 비율로 바뀐다(알려진 쪽의 높이가 폭에 비례하므로).
    pub fn rescale(self, old: f64, new: f64) -> Self {
        if old.is_finite() && new.is_finite() && old > 0.0 && new > 0.0 {
            Self {
                px: self.px * new / old,
                ..self
            }
        } else {
            self
        }
    }
}

/// 가장 아래까지 내렸을 때의 `y`(창이 줄보다 길면 0).
pub fn max_scroll(strip: &Strip, viewport_h: f64) -> f64 {
    (strip.total() - sane(viewport_h, MAX_WIDTH)).max(0.0)
}

/// 절대 위치 `y`로 가는 앵커(범위 밖은 끝으로 접는다. ±무한은 끝, NaN은 맨 위).
pub fn scroll_to(strip: &Strip, y: f64, viewport_h: f64) -> ScrollAnchor {
    let y = if y.is_nan() { 0.0 } else { y };
    ScrollAnchor::at(strip, y.clamp(0.0, max_scroll(strip, viewport_h)))
}

/// 앵커를 `delta`(아래쪽이 +)만큼 옮긴다. NaN·무한 `delta`는 움직이지 않는다.
pub fn scroll_by(anchor: ScrollAnchor, strip: &Strip, delta: f64, viewport_h: f64) -> ScrollAnchor {
    if !delta.is_finite() {
        return anchor;
    }
    scroll_to(strip, anchor.y(strip) + delta, viewport_h)
}

/// 쪽 단위 이동(`steps` > 0 다음, < 0 이전): 그 쪽의 맨 위로 맞춘다. 뒤로는 쪽 중간이면 먼저 이 쪽의 맨 위다.
/// 줄 끝(최대 스크롤)에서 멈추고, 더 갈 수 없으면 `None`.
pub fn step_pages(
    anchor: ScrollAnchor,
    strip: &Strip,
    steps: isize,
    viewport_h: f64,
) -> Option<ScrollAnchor> {
    let last = isize::try_from(strip.len().checked_sub(1)?).unwrap_or(isize::MAX);
    let here = isize::try_from(anchor.index)
        .unwrap_or(isize::MAX)
        .min(last);
    let partial = steps < 0 && anchor.px > EPS;
    let target = here
        .saturating_add(steps)
        .saturating_add(isize::from(partial))
        .clamp(0, last);
    let to = usize::try_from(target).unwrap_or(0);
    let y = strip.top(to)?.clamp(0.0, max_scroll(strip, viewport_h));
    let now = anchor.y(strip);
    let moved = if steps >= 0 {
        y > now + EPS
    } else {
        y < now - EPS
    };
    moved.then(|| ScrollAnchor::at(strip, y))
}

/// 한 쪽 이동(`forward`가 다음).
pub fn step_page(
    anchor: ScrollAnchor,
    strip: &Strip,
    forward: bool,
    viewport_h: f64,
) -> Option<ScrollAnchor> {
    step_pages(anchor, strip, if forward { 1 } else { -1 }, viewport_h)
}

/// 가상화 창: 보이는 쪽과 디코드해 둘 쪽(보이는 쪽 + 위아래 여유).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub visible: Range<usize>,
    pub keep: Range<usize>,
}

/// 위 가장자리 `y`·창 높이 `viewport_h`의 가상화 창. 여유는 위아래 `margin_screens`화면씩이고, 합계는 `cap`장을 넘지 않는다
/// (보이는 쪽이 먼저, 남는 자리는 아래쪽부터 번갈아 채운다: 읽는 방향이 아래다).
pub fn window(strip: &Strip, y: f64, viewport_h: f64, margin_screens: f64, cap: usize) -> Window {
    let h = sane(viewport_h, MAX_WIDTH);
    let margin = h * sane(margin_screens, 100.0);
    let mut visible = strip.range_in(y, y + h);
    visible.end = visible.end.min(visible.start.saturating_add(cap));
    let wide = strip.range_in(y - margin, y + h + margin);
    let mut keep = visible.clone();
    let mut room = cap.saturating_sub(visible.len());
    // 보이는 쪽이 비었으면(간격 위) 여유 범위가 시작점이다.
    if keep.is_empty() {
        keep = wide.start.max(strip.index_at(y).unwrap_or(0))
            ..wide.start.max(strip.index_at(y).unwrap_or(0));
    }
    let (mut below, mut above) = (
        wide.end.saturating_sub(keep.end),
        keep.start.saturating_sub(wide.start),
    );
    while room > 0 && (below > 0 || above > 0) {
        if below > 0 {
            keep.end += 1;
            below -= 1;
            room -= 1;
        }
        if room > 0 && above > 0 {
            keep.start -= 1;
            above -= 1;
            room -= 1;
        }
    }
    Window { visible, keep }
}
