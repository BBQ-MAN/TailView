//! SVG 연결(M9c·D-120). 렌더는 `resvg`(usvg 파싱 + tiny-skia). 래스터는 배경 투명 RGBA8이다(체크무늬·배경색은 보기 쪽 몫).
//! 안전 규칙:
//! - 문서는 먼저 `svg_scan.rs`가 훑어 요소 수·깊이·크기 선언·엔티티·`use` 팽창·파싱 비용에 상한을 걸고, 파서(usvg)가 푼 트리를 `svg_tree.rs`가 한 번 더 재서
//!   필터·패턴·레이어의 렌더 비용에 상한을 건다(D-177). 입력은 ≤ 20 MiB(`svgz`는 푼 크기).
//! - **외부 참조 차단**: usvg `Options.resources_dir`는 없고, `<image href>`의 해석기는 문자열(파일·`file://`·`http://`·상대 경로)도 데이터 URL도 항상 `None`이다.
//!   resvg의 `raster-images` 기능도 끈다(D-158): `<image>`는 그려지지 않고 나머지 문서만 그려진다(PNG·JPEG 데이터 URL 폭탄·중첩 SVG 이미지 재귀가 없다).
//! - 레이어 메모리(D-158): resvg는 불투명도·마스크·필터·클립 레이어마다 캔버스 크기 픽스맵을 만든다. (레이어 수 + 1) × 캔버스 바이트가 `LAYER_BYTES_MAX` 안에 들도록
//!   래스터 크기를 줄이고, 예약(`scratch_bytes`)에 레이어 몫을 더한다(머리만 본 `probe`는 레이어를 몰라 0이다: 디코드 자체가 줄인다).
//! - 래스터 크기: 고유 크기를 긴 변 `FIT_SIDE`까지 키운 값을 "원본 크기"로 하고(벡터라 흐려지지 않는다) `Limits`로 줄인 뒤, `plan`이 화면 크기·버퍼 상한으로
//!   다시 줄인다. 렌더는 `plan`이 정한 크기로 직접 한다(축소 복사 없음).
//! - 글꼴: 텍스트(`<text>`)가 있는 첫 SVG에서 시스템 글꼴을 한 번 불러 모두가 공유한다(`memmap-fonts` 끔: 잘린 글꼴 파일 mmap은 SIGBUS).
//! - 시간 폭탄(복잡한 필터·패턴)은 렌더 안에서 취소할 수 없다: 우리 작업 스레드에서만 돌고 바깥 10초 시한이 결과를 버린다(D-153).

use super::svg_scan::{DEPTH_MAX, SvgScan, scan};
use super::svg_sniff::{inflate, is_gzip};
use super::svg_tree;
use super::{DecodeOptions, Plan};
use super::{ErrorKind, Format, ImageInfo, ViewerError, err, plan};
use crate::limits::Limits;
use crate::pixels::{ColorInfo, DecodedImage, Frames, PixelBuffer, PixelFormat, Transfer};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, ImageHrefResolver};
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

/// 입력(풀린 크기) 상한.
pub(super) const INPUT_MAX: usize = 20 * 1024 * 1024;
/// 래스터의 "원본 크기": 고유 크기의 긴 변이 이보다 작으면 이만큼으로 키운다. 아이콘 SVG도 화면에 맞춰 선명하게 본다.
const FIT_SIDE: f64 = 2048.0;
/// 래스터 긴 변의 최댓값(`Limits`가 더 낮으면 그쪽).
const RASTER_SIDE_MAX: f64 = 8192.0;
/// (레이어 수 + 1) × 캔버스 바이트의 상한. 넘으면 래스터를 줄인다.
const LAYER_BYTES_MAX: u64 = 256 << 20;
/// 일감(캔버스 한 장 크기 픽셀 처리 횟수, 1회 = 10 ns/픽셀) × 픽셀의 상한 = 약 2.7초(10초 시한에 느린 기계·여유를 둔다). 넘으면 래스터를 줄인다(D-177).
const WORK_PIXELS_MAX: u64 = 1 << 28;
/// usvg·roxmltree 트리가 입력의 몇 배인지 어림(실측 D-153).
const TREE_FACTOR: u64 = 16;
const SCRATCH_FIXED: u64 = 4 << 20;

/// 푼 UTF-8 문서. `whole`이 아니면 머리 조각이라 끊긴 글자·압축은 앞부분만 쓴다.
fn text_of(b: &[u8], whole: bool) -> Result<Cow<'_, str>, ViewerError> {
    let bytes: Cow<[u8]> = if is_gzip(b) {
        let (out, over) = inflate(b, INPUT_MAX);
        if over {
            return Err(err(
                ErrorKind::TooLarge,
                "SVG is too large once decompressed",
            ));
        }
        Cow::Owned(out)
    } else if b.len() > INPUT_MAX {
        return Err(err(ErrorKind::TooLarge, "SVG input is too large"));
    } else {
        Cow::Borrowed(b)
    };
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    let end = match std::str::from_utf8(body) {
        Ok(_) => body.len(),
        Err(e) if !whole => e.valid_up_to(),
        Err(_) => return Err(err(ErrorKind::Corrupt, "SVG is not valid UTF-8")),
    };
    let text = std::str::from_utf8(body.get(..end).unwrap_or_default()).unwrap_or_default();
    Ok(Cow::Owned(text.to_owned()))
}

/// "원본 크기": 고유 크기를 긴 변 `FIT_SIDE`(작으면 키움)·`RASTER_SIDE_MAX`·`Limits` 안으로. 비율 유지, 각 변은 1 이상.
fn native_size(s: &SvgScan, limits: &Limits) -> (u32, u32) {
    let long = s.width.max(s.height);
    let side = f64::from(limits.max_side()).min(RASTER_SIDE_MAX);
    let mut k = long.max(FIT_SIDE).min(side) / long;
    let px = limits.max_pixels() as f64;
    if s.width * k * s.height * k > px {
        k = (px / (s.width * s.height)).sqrt();
    }
    let dim = |v: f64, k: f64| ((v * k).round().clamp(1.0, side)) as u32;
    let (w, h) = (dim(s.width, k), dim(s.height, k));
    // 메모리((레이어 + 1) × 캔버스 바이트)와 시간(일감 × 픽셀) 중 더 빡빡한 상한에 맞춰 줄인다. 일감의 `k²` 몫은 변 길이의 네제곱으로 줄므로 이분 탐색한다.
    let (w0, h0) = (f64::from(w), f64::from(h));
    let size = |t: f64| ((w0 * t).floor().max(1.0), (h0 * t).floor().max(1.0));
    let over = |t: f64| {
        let (w, h) = size(t);
        let px = w * h;
        let k = w / s.width;
        let mem = px * 4.0 * (f64::from(s.layers) + 1.0);
        let time = px * (s.work.max(1.0) + s.work_k2 * k * k);
        (mem / LAYER_BYTES_MAX as f64).max(time / WORK_PIXELS_MAX as f64)
    };
    if over(1.0) <= 1.0 {
        return (w, h);
    }
    // 내림: 반올림하면 상한을 조금 넘을 수 있다(`lo`는 늘 상한 안인 쪽).
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if over(mid) <= 1.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (w, h) = size(lo);
    (w as u32, h as u32)
}

/// 머리 또는 전체로 알아낸 정보(형식·원본 크기·예약). 머리만 본 `probe`는 요소·레이어 수를 몰라 예약은 읽은 입력 길이 기준이다.
pub(super) fn probe(bytes: &[u8], limits: &Limits, whole: bool) -> Result<ImageInfo, ViewerError> {
    let text = text_of(bytes, whole)?;
    let s = scan(&text, whole)?;
    probe_of(&s, &text, limits)
}

/// 시험용: 두 단계 선검사를 거친 뒤 렌더하지 않고 래스터 크기(레이어·일감 예산으로 줄인)만 돌려준다.
#[cfg(test)]
pub(super) fn planned_size(
    text: &str,
    limits: &Limits,
) -> Result<(u32, u32, SvgScan), ViewerError> {
    let (s, _tree) = precheck(text)?;
    let info = probe_of(&s, text, limits)?;
    Ok((info.width, info.height, s))
}

fn probe_of(s: &SvgScan, text: &str, limits: &Limits) -> Result<ImageInfo, ViewerError> {
    let (width, height) = native_size(s, limits);
    let canvas = u64::from(width) * u64::from(height) * 4;
    Ok(ImageInfo {
        format: Format::Svg,
        width,
        height,
        native_bytes: canvas,
        wide: false,
        rgba8: true,
        heavy: false,
        animated: false,
        float: false,
        scratch_bytes: SCRATCH_FIXED
            + TREE_FACTOR * u64::try_from(text.len()).unwrap_or(u64::MAX / 32)
            + u64::from(s.layers) * canvas,
    })
}

/// 래스터 한 장. `plan`이 화면 크기·버퍼 상한으로 줄인 크기로 직접 그린다.
pub(super) fn decode(bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
    let text = text_of(bytes, true)?;
    let (s, tree) = precheck(&text)?;
    opts.cancel.check()?;
    let info = probe_of(&s, &text, &opts.limits)?;
    let p = plan(&info, opts)?;
    opts.cancel.check()?;
    let bytes = render(&tree, &p)?;
    opts.cancel.check()?;
    Ok(DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: p.out_width,
            height: p.out_height,
            bytes,
        }),
        width: p.out_width,
        height: p.out_height,
        source_width: info.width,
        source_height: info.height,
        color: ColorInfo {
            icc: None,
            transfer: Transfer::Srgb,
            gain_map: false,
            display_space: false,
        },
        orientation: crate::orientation::Orientation::Normal,
        level: p.level,
    })
}

/// 선검사 두 단계(D-177): 글자를 훑어 파싱 비용을 막고(`svg_scan`), 파서가 푼 트리로 렌더 비용을 잰다(`svg_tree`). 렌더 전에 거부해야 하는 입력은 여기서 `Err`다.
pub(super) fn precheck(text: &str) -> Result<(SvgScan, usvg::Tree), ViewerError> {
    let mut s = scan(text, true)?;
    let tree = parse(text, s.has_text)?;
    let cost = svg_tree::cost(&tree)?;
    (s.layers, s.work, s.work_k2) = (cost.layers, cost.work, cost.work_k2);
    Ok((s, tree))
}

fn parse(text: &str, has_text: bool) -> Result<usvg::Tree, ViewerError> {
    let mut opt = usvg::Options {
        resources_dir: None,
        max_depth: DEPTH_MAX,
        image_href_resolver: no_images(),
        ..usvg::Options::default()
    };
    opt.fontdb = if has_text {
        system_fonts()
    } else {
        Arc::new(usvg::fontdb::Database::new())
    };
    let tree = usvg::Tree::from_str(text, &opt).map_err(|e| {
        err(
            ErrorKind::Corrupt,
            format!("SVG: {e}").chars().take(200).collect::<String>(),
        )
    })?;
    let sz = tree.size();
    if !(sz.width().is_finite() && sz.height().is_finite() && sz.width() > 0.0 && sz.height() > 0.0)
    {
        return Err(err(ErrorKind::Corrupt, "SVG has no usable size"));
    }
    Ok(tree)
}

/// 시스템 글꼴 목록: 텍스트가 있는 첫 SVG가 한 번 불러 모두가 나눠 쓴다.
fn system_fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone()
}

/// `<image href>` 해석기: 문자열도 데이터 URL도 받지 않는다(그려지지 않는 이미지로 남는다).
fn no_images() -> ImageHrefResolver<'static> {
    ImageHrefResolver {
        resolve_data: Box::new(|_, _, _| None),
        resolve_string: Box::new(|_, _| None),
    }
}

/// 트리를 `p`가 정한 크기의 투명 배경 RGBA8(미리 곱하지 않은 값)로 그린다.
fn render(tree: &usvg::Tree, p: &Plan) -> Result<Vec<u8>, ViewerError> {
    let mut pixmap = Pixmap::new(p.out_width, p.out_height)
        .ok_or_else(|| err(ErrorKind::OutOfMemory, "SVG raster buffer"))?;
    let sz = tree.size();
    let ts = Transform::from_scale(
        p.out_width as f32 / sz.width(),
        p.out_height as f32 / sz.height(),
    );
    resvg::render(tree, ts, &mut pixmap.as_mut());
    let mut data = pixmap.take();
    for px in data.as_chunks_mut::<4>().0 {
        demultiply(px);
    }
    Ok(data)
}

/// 미리 곱한 RGBA 한 픽셀을 되돌린다(알파 0은 검정 투명).
fn demultiply(px: &mut [u8; 4]) {
    let [r, g, b, a] = px;
    match *a {
        255 => {}
        0 => (*r, *g, *b) = (0, 0, 0),
        alpha => {
            let un = |c: u8| {
                ((u32::from(c) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8
            };
            (*r, *g, *b) = (un(*r), un(*g), un(*b));
        }
    }
}
