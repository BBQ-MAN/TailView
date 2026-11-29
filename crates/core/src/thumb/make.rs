//! 디코드 결과 → 썸네일: 긴 변 상한으로 줄이고(`fast_image_resize`) EXIF 방향을 픽셀에 적용한다. 알파는 곱하지 않은
//! 그대로(직선 알파). 애니메이션은 포스터(0번 프레임)를 쓴다.

use crate::error::{ErrorKind, ViewerError};
use crate::orientation::Orientation;
use crate::pixels::{DecodedImage, Frames, PixelBuffer, PixelFormat};
use fast_image_resize::images::Image;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};

/// 썸네일 긴 변의 최대(px).
pub const MAX_THUMB_SIDE: u32 = 256;

/// 썸네일 한 장(방향이 이미 적용된 RGBA8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumb {
    pub width: u32,
    pub height: u32,
    /// `width × height × 4` 바이트, 직선 알파.
    pub rgba: Vec<u8>,
    /// 원본 이미지 크기(방향 적용 전).
    pub source_width: u32,
    pub source_height: u32,
}

impl Thumb {
    /// 메모리 LRU가 세는 바이트.
    pub fn byte_size(&self) -> u64 {
        self.rgba.len() as u64
    }
}

fn err(kind: ErrorKind, why: &str) -> ViewerError {
    ViewerError::new(kind, why)
}

/// `w × h × 4`(검사한 곱셈). 못 곱하면 `None`.
pub(crate) fn rgba_len(w: u32, h: u32) -> Option<usize> {
    usize::try_from(u64::from(w).checked_mul(u64::from(h))?.checked_mul(4)?).ok()
}

/// 긴 변이 `max_side` 이하가 되는 크기(비율 유지, 각 변 최소 1).
fn fit(w: u32, h: u32, max_side: u32) -> (u32, u32) {
    let long = w.max(h);
    if long <= max_side {
        return (w, h);
    }
    let scale = |v: u32| {
        u32::try_from((u64::from(v) * u64::from(max_side) / u64::from(long)).max(1)).unwrap_or(1)
    };
    (scale(w), scale(h))
}

pub(crate) fn shrink(
    src: &[u8],
    (w, h): (u32, u32),
    (ow, oh): (u32, u32),
) -> Result<Vec<u8>, ViewerError> {
    let internal = |e: &dyn std::fmt::Display| err(ErrorKind::Internal, &format!("resize: {e}"));
    let image =
        Image::from_vec_u8(w, h, src.to_vec(), PixelType::U8x4).map_err(|e| internal(&e))?;
    let mut dst = Image::new(ow, oh, PixelType::U8x4);
    let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear));
    Resizer::new()
        .resize(&image, &mut dst, &opts)
        .map_err(|e| internal(&e))?;
    Ok(dst.into_vec())
}

/// 방향을 픽셀에 적용한다. 원본 픽셀 중심을 `Orientation::apply`의 중심 좌표(2배 단위)로 보내 도착 자리를 얻는다.
pub(crate) fn orient(
    src: &[u8],
    (w, h): (u32, u32),
    o: Orientation,
) -> Option<(Vec<u8>, u32, u32)> {
    if o == Orientation::Normal {
        return Some((src.to_vec(), w, h));
    }
    let (dw, dh) = o.display_size(w, h);
    let mut out = Vec::new();
    out.try_reserve_exact(rgba_len(dw, dh)?).ok()?;
    out.resize(rgba_len(dw, dh)?, 0);
    let (wi, hi) = (i64::from(w), i64::from(h));
    let (dwi, dhi) = (i64::from(dw), i64::from(dh));
    for sy in 0..hi {
        for sx in 0..wi {
            let (x, y) = o.apply((
                i32::try_from(2 * sx + 1 - wi).ok()?,
                i32::try_from(2 * sy + 1 - hi).ok()?,
            ));
            let dx = (i64::from(x) + dwi - 1) / 2;
            let dy = (i64::from(y) + dhi - 1) / 2;
            let s = usize::try_from((sy * wi + sx) * 4).ok()?;
            let d = usize::try_from((dy * dwi + dx) * 4).ok()?;
            out.get_mut(d..d + 4)?.copy_from_slice(src.get(s..s + 4)?);
        }
    }
    Some((out, dw, dh))
}

fn pixels_of(img: &DecodedImage) -> &PixelBuffer {
    match &img.frames {
        Frames::Still(p) => p,
        Frames::Animated(a) => a.poster(),
    }
}

/// 디코드 결과에서 썸네일을 만든다. 버퍼 크기가 선언과 다르면 `Corrupt`(인덱싱하지 않는다), `Rgba8`이 아니면
/// `UnsupportedFormat`.
pub fn make_thumb(img: &DecodedImage, max_side: u32) -> Result<Thumb, ViewerError> {
    let buf = pixels_of(img);
    if buf.format != PixelFormat::Rgba8 {
        return Err(err(ErrorKind::UnsupportedFormat, "thumbnail needs Rgba8"));
    }
    let (w, h) = (buf.width, buf.height);
    if w == 0 || h == 0 || rgba_len(w, h) != Some(buf.bytes.len()) {
        return Err(err(
            ErrorKind::Corrupt,
            "pixel buffer does not match its size",
        ));
    }
    // 방향 때문에 가로·세로가 바뀌어도 보이는 긴 변이 상한이다(정사각 상한이라 같은 값).
    let (tw, th) = fit(w, h, max_side.max(1));
    let small;
    let pixels: &[u8] = if (tw, th) == (w, h) {
        &buf.bytes
    } else {
        small = shrink(&buf.bytes, (w, h), (tw, th))?;
        &small
    };
    let (rgba, width, height) = orient(pixels, (tw, th), img.orientation)
        .ok_or_else(|| err(ErrorKind::OutOfMemory, "thumbnail orientation"))?;
    Ok(Thumb {
        width,
        height,
        rgba,
        source_width: img.source_width,
        source_height: img.source_height,
    })
}
