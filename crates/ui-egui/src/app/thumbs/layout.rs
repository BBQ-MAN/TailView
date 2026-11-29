//! 썸네일 띠·격자의 배치 계산(순수 함수). 보이는 칸 수는 어떤 창 크기에서도 `POOL_MAX`(= GPU 텍스처 풀 상한) 이하가 되게
//! 칸 크기를 키운다(D-89). 좌표는 논리 픽셀이다.

/// 한 번에 올려 둘 수 있는 썸네일 텍스처 수의 상한(명세 7: ≤ 64).
pub(in crate::app) const POOL_MAX: usize = 64;
/// 띠의 썸네일 칸 한 변.
pub(in crate::app) const STRIP_BOX: f32 = 88.0;
/// 칸 아래 이름 줄 높이.
pub(in crate::app) const LABEL_H: f32 = 18.0;
/// 칸 사이·바깥 여백.
pub(in crate::app) const GAP: f32 = 8.0;
/// 띠 패널 높이.
pub(in crate::app) const STRIP_H: f32 = GAP + STRIP_BOX + LABEL_H + GAP;
/// 격자(선택창) 머리줄 높이.
pub(in crate::app) const HEADER_H: f32 = 28.0;
/// 격자 칸 폭의 기본값(창이 넓으면 이보다 커질 수 있다).
const GRID_BASE: f32 = 148.0;

/// 가로 띠 한 칸의 폭(간격 포함). 아주 넓은 창에서도 보이는 칸이 `POOL_MAX`를 넘지 않는다.
pub(in crate::app) fn strip_pitch(width: f32) -> f32 {
    let base = STRIP_BOX + GAP;
    if width.is_finite() && width > 0.0 {
        base.max(width / (POOL_MAX - 2) as f32)
    } else {
        base
    }
}

/// 스크롤 위치를 `[0, 내용 - 보이는 크기]`로 맞춘다(이상한 값은 0).
pub(in crate::app) fn clamp_scroll(offset: f32, content: f32, view: f32) -> f32 {
    let max = (content - view).max(0.0);
    if offset.is_finite() && max.is_finite() {
        offset.clamp(0.0, max)
    } else {
        0.0
    }
}

/// 구간 `[offset, offset + view)`에 걸치는 칸들 `[first, end)`(칸 크기 `pitch`, 전체 `n`칸).
fn range(offset: f32, view: f32, pitch: f32, n: usize, per: usize) -> (usize, usize) {
    if n == 0 || !(pitch > 0.0 && view > 0.0 && offset.is_finite()) {
        return (0, 0);
    }
    let lo = (offset.max(0.0) / pitch).floor() as usize;
    let hi = ((offset.max(0.0) + view) / pitch).ceil() as usize;
    (lo.saturating_mul(per).min(n), hi.saturating_mul(per).min(n))
}

/// 띠에서 보이는 칸 `[first, end)`.
pub(in crate::app) fn strip_range(offset: f32, width: f32, pitch: f32, n: usize) -> (usize, usize) {
    range(offset, width, pitch, n, 1)
}

/// `index`번 칸이 띠 한가운데 오는 스크롤 위치.
pub(in crate::app) fn strip_center(index: usize, pitch: f32, width: f32, n: usize) -> f32 {
    clamp_scroll(
        index as f32 * pitch + pitch / 2.0 - width / 2.0,
        n as f32 * pitch,
        width,
    )
}

/// 격자 배치: 한 줄 칸 수와 칸·줄 간격.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct Grid {
    pub cols: usize,
    pub pitch_x: f32,
    pub pitch_y: f32,
    /// 썸네일 그림 칸의 한 변.
    pub box_side: f32,
}

fn pitch_y(pitch_x: f32) -> f32 {
    pitch_x - GAP + LABEL_H + GAP
}

/// 보이는 영역(`width`×`height`)에 맞는 격자. 위아래로 걸친 줄까지 세어도 `POOL_MAX`칸 이하다.
pub(in crate::app) fn grid_for(width: f32, height: f32) -> Grid {
    let (w, h) = if width.is_finite() && height.is_finite() {
        (width.max(1.0), height.max(1.0))
    } else {
        (1.0, 1.0)
    };
    let mut pitch = GRID_BASE;
    let mut cols = 1;
    for _ in 0..80 {
        cols = ((w / pitch).floor() as usize).max(1);
        let rows = (h / pitch_y(pitch)).ceil() as usize + 1;
        if cols * rows <= POOL_MAX {
            break;
        }
        pitch *= 1.1;
    }
    // 남는 폭은 칸에 나눠 줄을 꽉 채운다.
    let pitch_x = (w / cols as f32).max(pitch.min(w));
    Grid {
        cols,
        pitch_x,
        pitch_y: pitch_y(pitch_x),
        box_side: (pitch_x - GAP).max(1.0),
    }
}

/// 격자 전체 높이(`n`칸).
pub(in crate::app) fn grid_content(g: &Grid, n: usize) -> f32 {
    n.div_ceil(g.cols.max(1)) as f32 * g.pitch_y
}

/// 격자에서 보이는 칸 `[first, end)`.
pub(in crate::app) fn grid_range(g: &Grid, scroll: f32, height: f32, n: usize) -> (usize, usize) {
    range(scroll, height, g.pitch_y, n, g.cols.max(1))
}

/// `index`번 칸의 줄이 다 보이게 하는 스크롤 위치. `center`면 그 줄이 가운데(처음 열 때), 아니면 가장 가까운 가장자리에
/// 붙는다(커서를 옮길 때). 이미 다 보이면 그대로.
pub(in crate::app) fn grid_reveal(
    g: &Grid,
    scroll: f32,
    height: f32,
    n: usize,
    index: usize,
    center: bool,
) -> f32 {
    let top = (index / g.cols.max(1)) as f32 * g.pitch_y;
    let content = grid_content(g, n);
    let target = if center {
        top + g.pitch_y / 2.0 - height / 2.0
    } else if top < scroll {
        top
    } else if top + g.pitch_y > scroll + height {
        top + g.pitch_y - height
    } else {
        scroll
    };
    clamp_scroll(target, content, height)
}

/// 선택창(격자) 패널의 높이: 창의 약 60%(작은 창에서도 머리줄과 한 줄은 보인다).
pub(in crate::app) fn grid_panel_height(window_height: f32) -> f32 {
    let w = if window_height.is_finite() {
        window_height.max(0.0)
    } else {
        0.0
    };
    (w * 0.6)
        .max(HEADER_H + GRID_BASE)
        .min(w.max(HEADER_H + 60.0))
}
