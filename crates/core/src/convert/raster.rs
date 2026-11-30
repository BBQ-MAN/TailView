//! 변환의 픽셀 계산(M13 #L1·#L2): 크기 맞춤·여백·알파 합성. 입력은 곧은 알파 RGBA8이다.

use super::options::{MAX_OUT_SIDE, OutFormat, Padding, ResizeSpec};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};

fn err(kind: ErrorKind, why: &str) -> ViewerError {
    ViewerError::new(kind, why)
}

/// 맞춘 크기. 비율을 유지하고 각 변은 최소 1이며, `upscale`이 거짓이면 원본보다 커지지 않는다.
pub fn fit_size(src: (u32, u32), spec: ResizeSpec, upscale: bool) -> (u32, u32) {
    let (bw, bh) = match spec {
        ResizeSpec::None => return src,
        ResizeSpec::MaxSide(n) => (n, n),
        ResizeSpec::Fit { width, height } => {
            (width.unwrap_or(u32::MAX), height.unwrap_or(u32::MAX))
        }
    };
    let (bw, bh) = (bw.max(1), bh.max(1));
    if src.0 == 0 || src.1 == 0 || (!upscale && bw >= src.0 && bh >= src.1) {
        return src;
    }
    let (sw, sh) = (u128::from(src.0), u128::from(src.1));
    let (bw, bh) = (u128::from(bw), u128::from(bh));
    let scaled = |v: u128, num: u128, den: u128| {
        u32::try_from(((v * num + den / 2) / den).max(1)).unwrap_or(u32::MAX)
    };
    // 폭이 더 빡빡한가: bw/sw <= bh/sh.
    if bw * sh <= bh * sw {
        (u32::try_from(bw).unwrap_or(u32::MAX), scaled(sh, bw, sw))
    } else {
        (scaled(sw, bh, sh), u32::try_from(bh).unwrap_or(u32::MAX))
    }
}

/// 여백을 더한 크기. 넘치면 `None`.
pub fn padded_size(size: (u32, u32), pad: &Padding) -> Option<(u32, u32)> {
    let w = size.0.checked_add(pad.left)?.checked_add(pad.right)?;
    let h = size.1.checked_add(pad.top)?.checked_add(pad.bottom)?;
    Some((w, h))
}

/// 출력 크기가 한 변 상한·포맷 상한·화소 상한·버퍼 상한 안인가.
pub fn check_output_size(
    size: (u32, u32),
    format: OutFormat,
    limits: &Limits,
) -> Result<(), ViewerError> {
    let (w, h) = size;
    if w == 0 || h == 0 {
        return Err(err(ErrorKind::Corrupt, "empty output"));
    }
    let side = MAX_OUT_SIDE.min(format.max_side()).min(limits.max_side());
    let px = u64::from(w) * u64::from(h);
    if w > side
        || h > side
        || px > limits.max_pixels()
        || px
            .checked_mul(4)
            .is_none_or(|b| b > limits.max_full_bytes())
    {
        return Err(err(ErrorKind::TooLarge, "output exceeds limits"));
    }
    Ok(())
}

/// `w × h × 4`가 버퍼 길이와 같은가(곱셈은 검사한다).
pub(super) fn check_buf(len: usize, (w, h): (u32, u32)) -> Result<usize, ViewerError> {
    let want = u64::from(w)
        .checked_mul(u64::from(h))
        .and_then(|p| p.checked_mul(4))
        .and_then(|b| usize::try_from(b).ok());
    match want {
        Some(n) if w > 0 && h > 0 && n == len => Ok(n),
        _ => Err(err(
            ErrorKind::Corrupt,
            "pixel buffer does not match its size",
        )),
    }
}

/// 비율 유지로 줄이거나 늘린다(Lanczos3, 알파는 곱해서 섞는다).
pub fn resize_rgba(src: &[u8], from: (u32, u32), to: (u32, u32)) -> Result<Vec<u8>, ViewerError> {
    check_buf(src.len(), from)?;
    if to.0 == 0 || to.1 == 0 {
        return Err(err(ErrorKind::Corrupt, "empty output"));
    }
    let internal = |e: &dyn std::fmt::Display| err(ErrorKind::Internal, &format!("resize: {e}"));
    let image = ImageRef::new(from.0, from.1, src, PixelType::U8x4).map_err(|e| internal(&e))?;
    let mut dst = Image::new(to.0, to.1, PixelType::U8x4);
    let opts = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3))
        .use_alpha(true);
    Resizer::new()
        .resize(&image, &mut dst, &opts)
        .map_err(|e| internal(&e))?;
    Ok(dst.into_vec())
}

/// 사방에 여백을 붙인 새 버퍼와 크기.
pub fn add_padding(
    src: &[u8],
    size: (u32, u32),
    pad: &Padding,
) -> Result<(Vec<u8>, u32, u32), ViewerError> {
    check_buf(src.len(), size)?;
    let too_big = || err(ErrorKind::TooLarge, "padded image too large");
    let (w, h) = padded_size(size, pad).ok_or_else(too_big)?;
    let total = check_buf_len(w, h).ok_or_else(too_big)?;
    let to_usize = |v: u32| usize::try_from(v).map_err(|_| too_big());
    let row_bytes = to_usize(w)? * 4;
    let (left, right) = (to_usize(pad.left)? * 4, to_usize(pad.right)? * 4);
    let mut out = Vec::new();
    out.try_reserve_exact(total)
        .map_err(|_| err(ErrorKind::OutOfMemory, "padded buffer"))?;
    let color_row: Vec<u8> = pad.color.iter().copied().cycle().take(row_bytes).collect();
    for _ in 0..pad.top {
        out.extend_from_slice(&color_row);
    }
    let src_row = to_usize(size.0)? * 4;
    for line in src.chunks_exact(src_row.max(1)) {
        out.extend_from_slice(color_row.get(..left).unwrap_or(&[]));
        out.extend_from_slice(line);
        out.extend_from_slice(color_row.get(..right).unwrap_or(&[]));
    }
    for _ in 0..pad.bottom {
        out.extend_from_slice(&color_row);
    }
    Ok((out, w, h))
}

fn check_buf_len(w: u32, h: u32) -> Option<usize> {
    usize::try_from(u64::from(w).checked_mul(u64::from(h))?.checked_mul(4)?).ok()
}

/// 알파가 255가 아닌 화소가 있는가.
pub fn has_translucent(rgba: &[u8]) -> bool {
    rgba.as_chunks::<4>().0.iter().any(|&[_, _, _, a]| a != 255)
}

/// 배경색 위에 합성해 알파를 255로 만든다(제자리). 바뀐 화소가 있었는가.
pub fn flatten(rgba: &mut [u8], bg: [u8; 3]) -> bool {
    let mut changed = false;
    for px in rgba.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = *px;
        if a == 255 {
            continue;
        }
        changed = true;
        let a = u32::from(a);
        let mix =
            |c: u8, back: u8| ((u32::from(c) * a + u32::from(back) * (255 - a) + 127) / 255) as u8;
        *px = [mix(r, bg[0]), mix(g, bg[1]), mix(b, bg[2]), 255];
    }
    changed
}

#[cfg(test)]
#[path = "tests_raster.rs"]
mod tests;
