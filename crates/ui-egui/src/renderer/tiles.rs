//! 타일 격자·좌표 계산(순수 함수, GPU 없이 시험한다): 이미지를 한 변 `tile_side` 이하 타일로 나누고, 타일이 화면에
//! 놓일 NDC 사각형·텍스처 좌표 행렬·GPU 예약 타일 수를 낸다.

use tailview_core::{Orientation, PixelBuffer, Rect};

/// 타일 한 변(픽셀). 장치 한도가 더 작으면 그것에 맞춘다.
pub const TILE_SIDE: u32 = 2048;
/// GPU에 남겨 두는 타일 수의 상한(보이는 타일은 늘 올라가 있다).
pub const MAX_RESIDENT_TILES: usize = 8;

pub(super) const PARAMS_SIZE: u64 = 96;

/// 화면(표시) 점 → 텍스처 좌표 행렬 `[a, b, c, d]`: `uv = 0.5 + (a·dx + b·dy, c·dx + d·dy)`.
/// `Orientation::apply`(원본 → 화면)의 역행렬(직교 행렬이라 전치)이다.
pub fn uv_matrix(o: Orientation) -> [f32; 4] {
    let (a, c) = o.apply((1, 0));
    let (b, d) = o.apply((0, 1));
    [a as f32, c as f32, b as f32, d as f32]
}

/// 캔버스(왼쪽 위 기준 점 단위) 안의 사각형 → NDC `[왼, 위, 오른, 아래]`. 캔버스가 비면 모두 0.
pub fn rect_to_ndc(rect: Rect, canvas: (f32, f32)) -> [f32; 4] {
    let (cw, ch) = canvas;
    if !(cw > 0.0 && ch > 0.0) {
        return [0.0; 4];
    }
    let x = |v: f32| v / cw * 2.0 - 1.0;
    let y = |v: f32| 1.0 - v / ch * 2.0;
    [
        x(rect.min.x),
        y(rect.min.y),
        x(rect.min.x + rect.size.x),
        y(rect.min.y + rect.size.y),
    ]
}

pub(super) fn params_bytes(
    rect: [f32; 4],
    orient: [f32; 4],
    uvbox: [f32; 4],
    fx: &[[f32; 4]; 3],
) -> [u8; PARAMS_SIZE as usize] {
    let mut out = [0u8; PARAMS_SIZE as usize];
    let bytes = rect
        .into_iter()
        .chain(orient)
        .chain(uvbox)
        .chain(fx.iter().flatten().copied())
        .flat_map(f32::to_ne_bytes);
    for (dst, b) in out.iter_mut().zip(bytes) {
        *dst = b;
    }
    out
}

/// 격자 한 칸의 원본 픽셀 범위.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileSpan {
    pub col: u32,
    pub row: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// `w`×`h` 이미지를 한 변 `side` 이하 타일로 나눈 격자(왼쪽 위부터 행 우선). 빈 크기·`side == 0`이면 빈 목록.
pub fn tile_grid(w: u32, h: u32, side: u32) -> Vec<TileSpan> {
    if w == 0 || h == 0 || side == 0 {
        return Vec::new();
    }
    let cols = w.div_ceil(side);
    let rows = h.div_ceil(side);
    (0..rows)
        .flat_map(|row| {
            (0..cols).map(move |col| {
                let (x, y) = (col * side, row * side);
                TileSpan {
                    col,
                    row,
                    x,
                    y,
                    w: side.min(w - x),
                    h: side.min(h - y),
                }
            })
        })
        .collect()
}

/// 화면(`view_w`×`view_h` 물리 픽셀)에 동시에 걸칠 수 있는 타일 칸 수의 상한: 한 변마다 `올림(화면 / side) + 1`(칸 경계에
/// 걸치는 한 칸). 화면 크기가 이상하면(NaN·무한·음수)·`side == 0`이면 0.
pub fn max_visible_tiles(view_w: f32, view_h: f32, side: u32) -> usize {
    if side == 0 || ![view_w, view_h].iter().all(|v| v.is_finite() && *v >= 0.0) {
        return 0;
    }
    let per_axis = |v: f32| (v / side as f32).ceil() as usize + 1;
    per_axis(view_w).saturating_mul(per_axis(view_h))
}

/// GPU 예약이 쳐야 하는 동시 상주 타일 수: 격자 칸 수와 `max(MAX_RESIDENT_TILES, 보이는 칸 상한)` 중 작은 쪽.
/// 보이는 타일은 상한을 넘어도 전부 올라가므로(안 보이는 것만 내보낸다) 예약이 그 수를 덮어야 한다.
pub fn reserved_tiles(w: u32, h: u32, side: u32, view_w: f32, view_h: f32) -> usize {
    if w == 0 || h == 0 || side == 0 {
        return 0;
    }
    let grid = (w.div_ceil(side) as usize).saturating_mul(h.div_ceil(side) as usize);
    grid.min(MAX_RESIDENT_TILES.max(max_visible_tiles(view_w, view_h, side)))
}

/// 원본 좌표 → 표시 좌표의 2×2 행렬(`Orientation::apply`와 같은 방향).
fn display_matrix(o: Orientation) -> [f32; 4] {
    let (a, c) = o.apply((1, 0));
    let (b, d) = o.apply((0, 1));
    [a as f32, b as f32, c as f32, d as f32]
}

/// 타일이 화면에 그려질 NDC 사각형 `[왼, 위, 오른, 아래]`. `image`는 이미지 전체의 NDC 사각형(방향 적용 뒤).
pub fn tile_ndc(
    span: &TileSpan,
    (w, h): (u32, u32),
    image: [f32; 4],
    orientation: Orientation,
) -> [f32; 4] {
    let [m00, m01, m10, m11] = display_matrix(orientation);
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let (cx, cy) = ((image[0] + image[2]) / 2.0, (image[1] + image[3]) / 2.0);
    let (sx, sy) = (image[2] - image[0], image[3] - image[1]);
    // 원본의 중심 기준 정규화 좌표 → 표시 정규화 좌표 → NDC.
    let to_ndc = |px: f32, py: f32| {
        let (nx, ny) = (px / w - 0.5, py / h - 0.5);
        (
            cx + (m00 * nx + m01 * ny) * sx,
            cy + (m10 * nx + m11 * ny) * sy,
        )
    };
    let a = to_ndc(span.x as f32, span.y as f32);
    let b = to_ndc((span.x + span.w) as f32, (span.y + span.h) as f32);
    [a.0.min(b.0), a.1.max(b.1), a.0.max(b.0), a.1.min(b.1)]
}

/// NDC 사각형 `[왼, 위, 오른, 아래]`이 화면(`[-1, 1]²`)과 겹치는가.
pub(super) fn on_screen(r: [f32; 4]) -> bool {
    r[0] < 1.0 && r[2] > -1.0 && r[3] < 1.0 && r[1] > -1.0
}

/// 타일 한 장의 픽셀. 여러 타일일 때는 사방에 이웃 한 칸(가장자리는 복제)을 덧댄다.
pub(super) fn tile_pixels(p: &PixelBuffer, t: &TileSpan, pad: bool) -> Option<Vec<u8>> {
    let (w, h) = (
        usize::try_from(p.width).ok()?,
        usize::try_from(p.height).ok()?,
    );
    let (x0, y0) = (usize::try_from(t.x).ok()?, usize::try_from(t.y).ok()?);
    let (tw, th) = (usize::try_from(t.w).ok()?, usize::try_from(t.h).ok()?);
    let row = |sy: usize| {
        p.bytes
            .get(sy.checked_mul(w)?.checked_mul(4)?..)?
            .get(..w.checked_mul(4)?)
    };
    fn px(r: &[u8], x: usize) -> Option<&[u8]> {
        r.get(x.checked_mul(4)?..)?.get(..4)
    }
    let mut out = Vec::new();
    let extra = if pad { 2 } else { 0 };
    out.try_reserve_exact(
        tw.checked_add(extra)?
            .checked_mul(th.checked_add(extra)?)?
            .checked_mul(4)?,
    )
    .ok()?;
    for ty in 0..th + extra {
        // 덧댄 줄은 가장자리 줄을 복제한다.
        let sy = if pad {
            (y0 + ty).saturating_sub(1).min(h.checked_sub(1)?)
        } else {
            y0 + ty
        };
        let r = row(sy)?;
        if pad {
            out.extend_from_slice(px(r, x0.saturating_sub(1))?);
        }
        out.extend_from_slice(r.get(x0.checked_mul(4)?..(x0 + tw).checked_mul(4)?)?);
        if pad {
            out.extend_from_slice(px(r, (x0 + tw).min(w.checked_sub(1)?))?);
        }
    }
    Some(out)
}
