//! SVG 선검사 2단계(M9c·D-177). usvg가 **푼 트리**(CSS·`style`·문자 참조·`use`·단위·`transform`이 모두 계산된 값)로 렌더 비용을 잰다.
//! 1단계(`svg_scan.rs`)는 글자를 보고 파싱 비용만 막는다. 필터·패턴·레이어처럼 렌더에서 큰 픽스맵을 만드는 것은 글자로 짐작하면 파서와 다르게 읽어 우회되므로(D-175의
//! 재평가가 문자 참조·CSS 주석·`use` 누적 변환으로 다섯 번 우회했다) 여기서 resvg가 실제로 쓰는 값으로 계산한다. 닫힌 목록(허용 목록)이다: 아래 상한을 넘으면 거부한다.
//! - 변환은 그룹마다 `transform()`을 곱해 내려간다(resvg `render_group`과 같다. `abs_transform()`은 패턴 내용에서 낡은 값이다).
//! - 레이어(`should_isolate`인 그룹): resvg `render_layer`가 만드는 픽스맵을 캔버스 대비 배수로 어림한다. 필터가 있으면 레이어를 `rest`(변환의 열을 단위 길이로 맞춘
//!   선형 부분)의 역변환 공간에서 만들고 상한 상자(캔버스 5×5배)도 그 역변환으로 넓어지므로(`skewX(89.9)`는 수백 배) `min(객체 상자, 상한 상자)`의 넓이로 잰다.
//!   필터 그룹의 배수 > `FILTER_RATIO_MAX`이면 거부, 아니면 `(프리미티브 + 1) × 배수`를 레이어 수에 더한다(결과마다 한 장). 마스크·클립은 한 장씩 더한다.
//!   상자 상한은 패턴 타일 안에서도 **실제 캔버스** 기준이다(resvg가 `max_bbox`를 그대로 넘긴다).
//! - 패턴 칠: 타일 픽스맵은 `rect × get_scale(칠하는 변환 × patternTransform)`(resvg `render_pattern_pixmap`)이다. 타일의 한 변이 캔버스의 `TILE_SIDE_MAX`배, 넓이가
//!   `TILE_AREA_MAX`배를 넘으면 거부한다. 패턴 안의 패턴은 바깥 타일의 배율이 곱해져 같은 식으로 잰다.
//! - 필터 비용 매개변수(`stdDeviation`·`radius`·`numOctaves`·`order`), 필터 하나의 프리미티브 수, 필터를 거는 그룹 수(`use`로 펼친 것 포함), 방문 노드 수.
//! - 일감(`Cost::work`): 필터 프리미티브·패턴 타일이 캔버스 한 장 크기 픽셀을 처리하는 횟수의 어림. 래스터를 줄이는 데 쓴다(`svg.rs`).
//!
//! 시간 폭탄 가운데 필터·패턴 타일 밖의 것(경로 수·획·글꼴)은 이것으로도 못 막는다(D-177·D-176). 걷기는 명시적 스택이라 재귀하지 않는다.

use super::err;
use crate::error::{ErrorKind, ViewerError};
use resvg::usvg::filter::Kind;
use resvg::usvg::{Group, Node, Paint, Transform, Tree};

/// 방문 노드(`use`·패턴·마스크를 펼친 뒤) 상한.
const NODES_MAX: u64 = 2_000_000;
/// 필터를 거는 그룹 수 상한(`use`로 펼친 것 포함).
const FILTERED_MAX: u64 = 512;
/// 필터 하나의 프리미티브 상한: 결과마다 캔버스 한 장이 필터가 끝날 때까지 산다(실제 필터는 한 자리~수십 개).
const FILTER_PRIMS_PER_MAX: usize = 64;
const BLUR_MAX: f32 = 256.0;
const MORPH_MAX: f32 = 64.0;
const OCTAVES_MAX: u32 = 8;
const CONVOLVE_ORDER_MAX: u32 = 7;
/// 필터 레이어가 캔버스의 몇 배 넓이까지 커질 수 있는가(resvg는 5×5 = 25배로 자르고, 회전이 상자를 최대 2배로 넓힌다).
const FILTER_RATIO_MAX: f64 = 64.0;
/// 패턴 타일 픽스맵: 한 변·넓이가 캔버스의 몇 배까지인가.
const TILE_SIDE_MAX: f64 = 2.0;
const TILE_AREA_MAX: f64 = 4.0;
/// 동시에 살 수 있는 캔버스 크기 레이어 수의 상한(넘으면 래스터를 줄이는 것으로는 한 변이 200 픽셀 아래로 내려간다).
const LAYERS_MAX: f64 = 2048.0;

fn too_large(what: &str) -> ViewerError {
    err(ErrorKind::TooLarge, format!("SVG {what} is too large"))
}

/// 2×2 선형 변환(tiny-skia 필드 이름: 첫 열 `(sx, ky)`, 둘째 열 `(kx, sy)`).
#[derive(Clone, Copy)]
struct Lin {
    sx: f64,
    kx: f64,
    ky: f64,
    sy: f64,
}

const IDENTITY: Lin = Lin {
    sx: 1.0,
    kx: 0.0,
    ky: 0.0,
    sy: 1.0,
};

impl Lin {
    fn of(t: Transform) -> Self {
        Self {
            sx: f64::from(t.sx),
            kx: f64::from(t.kx),
            ky: f64::from(t.ky),
            sy: f64::from(t.sy),
        }
    }

    /// `self · o`(`o`를 먼저 적용).
    fn mul(self, o: Self) -> Self {
        Self {
            sx: self.sx * o.sx + self.kx * o.ky,
            kx: self.sx * o.kx + self.kx * o.sy,
            ky: self.ky * o.sx + self.sy * o.ky,
            sy: self.ky * o.kx + self.sy * o.sy,
        }
    }

    /// resvg `render_group`의 `rest`: 열을 단위 길이로 맞춘 선형 변환. 퇴화·비유한이면 `None`(resvg는 그 그룹을 그리지 않는다).
    fn rest(self) -> Option<Self> {
        let (a, b) = (self.sx.hypot(self.ky), self.kx.hypot(self.sy));
        let r = Self {
            sx: self.sx / a,
            kx: self.kx / b,
            ky: self.ky / a,
            sy: self.sy / b,
        };
        [r.sx, r.kx, r.ky, r.sy]
            .iter()
            .all(|v| v.is_finite())
            .then_some(r)
    }

    fn inverse(self) -> Option<Self> {
        let det = self.sx * self.sy - self.kx * self.ky;
        let r = Self {
            sx: self.sy / det,
            kx: -self.kx / det,
            ky: -self.ky / det,
            sy: self.sx / det,
        };
        (det != 0.0 && [r.sx, r.kx, r.ky, r.sy].iter().all(|v| v.is_finite())).then_some(r)
    }

    /// `w × h` 직사각형을 보낸 뒤 축 정렬 경계 상자의 넓이.
    fn aabb_area(self, w: f64, h: f64) -> f64 {
        (self.sx.abs() * w + self.kx.abs() * h) * (self.ky.abs() * w + self.sy.abs() * h)
    }
}

/// 걸을 그룹 하나와 그 문맥.
struct Item<'a> {
    group: &'a Group,
    /// 이 그룹의 부모까지 곱한 변환(마스크·클립 안은 걸린 요소의 변환, 패턴 타일 안은 타일 배율). 그룹마다 `transform()`을 곱해 내려가는 resvg `render_group`과 같은 식이다
    /// (`abs_transform()`은 쓰지 않는다: usvg가 `objectBoundingBox`·`viewBox` 패턴 내용에서 자손의 값을 갱신하지 않는다고 적어 둔 대로 낡은 값이다).
    /// 곱한 뒤의 좌표는 "래스터 배율 `k`를 곱하기 전의 픽셀"이다: 어디서든 캔버스 `W × H`(`tree.size()`)와 같은 단위로 견줄 수 있다.
    base: Transform,
    /// 조상 레이어가 동시에 잡은 캔버스 수.
    acc: f64,
}

/// 레이어·일감 어림(`SvgScan`에 담긴다).
pub(super) struct Cost {
    /// 동시에 살 수 있는 캔버스 크기 레이어 수.
    pub(super) layers: u32,
    /// 캔버스 한 장 크기 픽셀을 처리하는 횟수(필터 프리미티브·패턴 타일; 1회 = 10 ns/픽셀로 환산)와, 그 가운데 래스터 배율 `k`(사용자 단위당 픽셀)의 제곱에 비례하는 몫
    /// (`feMorphology`: 픽셀마다 `(2r + 1)²`칸을 훑는다). `svg.rs`가 래스터를 줄이는 데 쓴다.
    pub(super) work: f64,
    pub(super) work_k2: f64,
}

/// 레이어·일감 어림을 돌려주거나, 상한을 넘으면 `TooLarge`.
pub(super) fn cost(tree: &Tree) -> Result<Cost, ViewerError> {
    let size = tree.size();
    let canvas = (f64::from(size.width()), f64::from(size.height()));
    if !(canvas.0 > 0.0 && canvas.1 > 0.0 && canvas.0.is_finite() && canvas.1.is_finite()) {
        return Err(err(ErrorKind::Corrupt, "SVG has no usable size"));
    }
    let mut stack = vec![Item {
        group: tree.root(),
        base: Transform::identity(),
        acc: 0.0,
    }];
    let (mut worst, mut work, mut work_k2) = (0.0f64, 0.0f64, 0.0f64);
    let (mut visited, mut filtered) = (0u64, 0u64);
    while let Some(it) = stack.pop() {
        visited += 1;
        let g = it.group;
        let abs = it.base.pre_concat(g.transform());
        let mut live = it.acc;
        if g.should_isolate() {
            let has_filter = !g.filters().is_empty();
            let ratio = layer_ratio(g, abs, canvas, has_filter);
            if has_filter {
                filtered += 1;
                if filtered > FILTERED_MAX {
                    return Err(too_large("filter count"));
                }
                if ratio.is_some_and(|r| r > FILTER_RATIO_MAX) {
                    return Err(too_large("filter region"));
                }
            }
            // 조상 레이어 + 이 레이어(필터면 프리미티브 결과 포함) + 마스크·클립 픽스맵(체인 포함).
            let (prims, passes, k2) = filter_results(g, abs)?;
            let results = 1
                + prims
                + chain_len(g.mask(), |m| m.mask())
                + chain_len(g.clip_path(), |c| c.clip_path());
            live += ratio.map_or(0.0, |r| r.max(1.0)) * results as f64;
            work += ratio.unwrap_or(0.0) * (1.0 + passes);
            work_k2 += ratio.unwrap_or(0.0) * k2;
        }
        worst = worst.max(live);
        if worst > LAYERS_MAX {
            return Err(too_large("layer nesting"));
        }
        let mut mask = g.mask();
        while let Some(m) = mask {
            push(&mut stack, m.root(), abs, live);
            mask = m.mask();
        }
        let mut clip = g.clip_path();
        while let Some(c) = clip {
            push(&mut stack, c.root(), abs.pre_concat(c.transform()), live);
            clip = c.clip_path();
        }
        for f in g.filters() {
            for p in f.primitives() {
                if let Kind::Image(image) = p.kind() {
                    push(&mut stack, image.root(), abs, live);
                }
            }
        }
        visited += g.children().len() as u64;
        if visited > NODES_MAX {
            return Err(too_large("node count"));
        }
        for node in g.children() {
            match node {
                Node::Group(c) => push(&mut stack, c, abs, live),
                Node::Text(t) => push(&mut stack, t.flattened(), abs, live),
                Node::Path(p) => {
                    let paints = [p.fill().map(|f| f.paint()), p.stroke().map(|s| s.paint())];
                    for paint in paints.into_iter().flatten() {
                        let Paint::Pattern(pat) = paint else {
                            continue;
                        };
                        let ts = Lin::of(abs.pre_concat(pat.transform()));
                        // tiny-skia `Transform::get_scale`.
                        let (sx, sy) = (ts.sx.hypot(ts.kx), ts.ky.hypot(ts.sy));
                        let rect = pat.rect();
                        // 타일 픽스맵의 캔버스 대비 변 길이·넓이(`ts`의 배율은 바깥 패턴 타일의 것까지 곱해져 있다: 패턴 안의 패턴도 같은 식).
                        let side = (
                            f64::from(rect.width()) * sx / canvas.0,
                            f64::from(rect.height()) * sy / canvas.1,
                        );
                        let area = side.0 * side.1;
                        if !(side.0 <= TILE_SIDE_MAX
                            && side.1 <= TILE_SIDE_MAX
                            && area <= TILE_AREA_MAX)
                        {
                            return Err(too_large("pattern tile"));
                        }
                        let tile_live = live + area.max(1.0);
                        worst = worst.max(tile_live);
                        work += area;
                        // 타일 안은 타일 배율만큼 확대된 좌표계다. resvg는 타일 안 레이어의 상자 상한을 **타일이 아닌 실제 캔버스**의 5×5배로 두므로(`ctx.max_bbox`를
                        // 그대로 넘긴다) 레이어 어림도 실제 캔버스 대비로 잰다.
                        stack.push(Item {
                            group: pat.root(),
                            base: Transform::from_scale(sx as f32, sy as f32),
                            acc: tile_live,
                        });
                    }
                }
                Node::Image(_) => {}
            }
        }
    }
    if worst > LAYERS_MAX {
        return Err(too_large("layer nesting"));
    }
    Ok(Cost {
        layers: worst.ceil() as u32,
        work,
        work_k2,
    })
}

fn push<'a>(stack: &mut Vec<Item<'a>>, group: &'a Group, base: Transform, acc: f64) {
    stack.push(Item { group, base, acc });
}

/// 사슬(마스크 안의 마스크 등)의 길이.
fn chain_len<T>(first: Option<&T>, next: impl Fn(&T) -> Option<&T>) -> usize {
    let (mut n, mut cur) = (0, first);
    while let Some(x) = cur {
        n += 1;
        cur = next(x);
    }
    n
}

/// 그룹의 필터가 레이어 말고 더 쥐는 픽스맵 수(가장 큰 필터의 프리미티브 수)와 일감(프리미티브 비용의 합, `k²` 몫). 필터 매개변수 상한도 여기서 본다.
fn filter_results(g: &Group, abs: Transform) -> Result<(usize, f64, f64), ViewerError> {
    let (mut most, mut passes, mut k2) = (0, 0.0, 0.0);
    // 필터 함수 사슬(`blur() blur() …`)은 usvg에서 함수마다 필터 하나가 된다: 한 그룹의 필터 수도 같은 상한.
    if g.filters().len() > FILTER_PRIMS_PER_MAX {
        return Err(too_large("filter count"));
    }
    for f in g.filters() {
        let prims = f.primitives();
        if prims.len() > FILTER_PRIMS_PER_MAX {
            return Err(too_large("filter count"));
        }
        most = most.max(prims.len());
        for p in prims {
            if !kind_ok(p.kind()) {
                return Err(too_large("filter parameter"));
            }
            let (flat, quad) = pass_cost(p.kind(), abs);
            passes += flat;
            k2 += quad;
        }
    }
    Ok((most, passes, k2))
}

/// 캔버스 한 장을 처리하는 횟수로 센 프리미티브 하나의 비용 (`k`와 무관한 몫, `k²`에 비례하는 몫). 1회 = 10 ns/픽셀: 2048² 캔버스 전체 영역을 `/usr/bin/time`으로 쟀다
/// (D-177): 흐림 약 40 ns, 난수 옥타브당 약 20 ns, 7×7 합성곱 약 90 ns, 그림자 약 55 ns, 채우기·조명·이동 약 1~7 ns, 형태 연산 `(2r + 1)²` × 0.1~0.75 ns(r은 픽셀 반경; 큰 레이어일수록 느려 퍼징 문서에서 0.75를 봤다: 계수 0.4 = 4r² × 1 ns / 10 ns).
fn pass_cost(k: &Kind, abs: Transform) -> (f64, f64) {
    match k {
        Kind::GaussianBlur(_) => (4.0, 0.0),
        Kind::DropShadow(_) => (6.0, 0.0),
        Kind::Morphology(m) => {
            // 반경은 요소의 사용자 단위이므로 누적 변환의 배율(`viewBox`·`scale` 포함)을 곱해야 캔버스 단위가 된다(resvg는 `get_scale`로 곱한다).
            let (sx, sy) = (
                f64::from(abs.sx).hypot(f64::from(abs.kx)),
                f64::from(abs.ky).hypot(f64::from(abs.sy)),
            );
            let (rx, ry) = (
                f64::from(m.radius_x().get()) * sx,
                f64::from(m.radius_y().get()) * sy,
            );
            (2.0, 0.4 * rx * ry)
        }
        Kind::Turbulence(t) => (2.0 * f64::from(t.num_octaves().max(1)), 0.0),
        Kind::ConvolveMatrix(c) => (
            1.0 + f64::from(c.matrix().columns() * c.matrix().rows()) / 5.0,
            0.0,
        ),
        _ => (1.0, 0.0),
    }
}

fn kind_ok(k: &Kind) -> bool {
    match k {
        Kind::GaussianBlur(b) => b.std_dev_x().get() <= BLUR_MAX && b.std_dev_y().get() <= BLUR_MAX,
        Kind::DropShadow(d) => d.std_dev_x().get() <= BLUR_MAX && d.std_dev_y().get() <= BLUR_MAX,
        Kind::Morphology(m) => m.radius_x().get() <= MORPH_MAX && m.radius_y().get() <= MORPH_MAX,
        Kind::Turbulence(t) => t.num_octaves() <= OCTAVES_MAX,
        Kind::ConvolveMatrix(c) => {
            c.matrix().columns() <= CONVOLVE_ORDER_MAX && c.matrix().rows() <= CONVOLVE_ORDER_MAX
        }
        _ => true,
    }
}

/// resvg가 이 그룹에 만드는 레이어 픽스맵이 캔버스의 몇 배 넓이인가(`render_layer`: 객체 상자와 상자 상한의 교집합). `None`이면 resvg가 그리지 않는다.
fn layer_ratio(g: &Group, abs: Transform, canvas: (f64, f64), filtered: bool) -> Option<f64> {
    let rect = g.layer_bounding_box()?;
    let lin = Lin::of(abs);
    let inv = if filtered {
        lin.rest()?.inverse()?
    } else {
        IDENTITY
    };
    let object = inv
        .mul(lin)
        .aabb_area(f64::from(rect.width()), f64::from(rect.height()));
    // `max_filter_bbox`: 캔버스의 5×5배 상자(좌표계는 `inv`로 되돌려진다).
    let limit = inv.aabb_area(5.0 * canvas.0, 5.0 * canvas.1);
    let ratio = object.min(limit) / (canvas.0 * canvas.1);
    Some(if ratio.is_finite() { ratio } else { f64::MAX })
}
