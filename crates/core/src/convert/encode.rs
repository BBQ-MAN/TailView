//! 인코드(M13 #L1·#L4): RGBA8 → 포맷별 바이트. 인코더는 `image`가 이미 켠 것만이다(WebP는 무손실). EXIF는 인코더가 받는 포맷
//! (JPEG·PNG·WebP)에만 넣고, 못 넣으면 이유를 돌려준다(조용히 버리지 않는다).

use super::options::OutFormat;
use super::raster::check_buf;
use crate::error::{ErrorKind, ViewerError};
use image::{ExtendedColorType, ImageEncoder};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// JPEG APP1 한 조각에 들어가는 EXIF 최대 바이트(세그먼트 길이는 u16, 머리 `Exif\0\0`·길이 8바이트 몫을 뺀다).
pub const MAX_JPEG_EXIF: usize = 65_000;

/// EXIF를 못 넣은 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetaWhy {
    /// 출력 포맷이 EXIF를 담지 못한다.
    TargetUnsupported,
    /// 원본 포맷(TIFF·RAW)에서 EXIF를 꺼내지 못한다.
    SourceUnsupported,
    /// 블록이 출력 포맷의 한 조각 상한을 넘는다.
    TooLarge,
    /// 블록이 깨졌다.
    Malformed,
}

/// 메타 복사 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetaCopy {
    /// 복사를 요청하지 않았거나 복사할 메타가 없었다.
    None,
    Copied,
    NotCopied(MetaWhy),
}

/// 인코드 결과.
#[derive(Debug)]
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub meta: MetaCopy,
}

fn internal(e: &dyn std::fmt::Display) -> ViewerError {
    // 인코더 원문은 길이만 줄여 남긴다(경로가 섞이지 않는다).
    let text: String = e.to_string().chars().take(120).collect();
    ViewerError::new(ErrorKind::Internal, format!("encode: {text}"))
}

/// 알파를 뺀 RGB8.
fn rgb_of(rgba: &[u8]) -> Result<Vec<u8>, ViewerError> {
    let mut rgb = Vec::new();
    rgb.try_reserve_exact(rgba.len() / 4 * 3)
        .map_err(|_| ViewerError::new(ErrorKind::OutOfMemory, "rgb buffer"))?;
    for &[r, g, b, _] in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&[r, g, b]);
    }
    Ok(rgb)
}

/// 이 크기의 EXIF 블록을 이 포맷이 담을 수 있는가(방향 태그를 실어 보낼 수 있는지 `item`이 미리 알 때도 쓴다).
pub(super) fn can_carry_exif(format: OutFormat, len: usize) -> bool {
    format.can_embed_exif() && (format != OutFormat::Jpeg || len <= MAX_JPEG_EXIF)
}

/// 인코더에 EXIF를 건다(담을 수 있는 포맷에서만).
fn attach_exif<E: ImageEncoder>(enc: &mut E, format: OutFormat, exif: Option<&[u8]>) -> MetaCopy {
    let Some(x) = exif else {
        return MetaCopy::None;
    };
    if !format.can_embed_exif() {
        return MetaCopy::NotCopied(MetaWhy::TargetUnsupported);
    }
    if !can_carry_exif(format, x.len()) {
        return MetaCopy::NotCopied(MetaWhy::TooLarge);
    }
    match enc.set_exif_metadata(x.to_vec()) {
        Ok(()) => MetaCopy::Copied,
        Err(_) => MetaCopy::NotCopied(MetaWhy::TargetUnsupported),
    }
}

/// 인코더 하나를 돌린다: EXIF를 걸고 그림을 쓴다.
fn run<E: ImageEncoder>(
    mut enc: E,
    format: OutFormat,
    exif: Option<&[u8]>,
    (data, w, h, color): (&[u8], u32, u32, ExtendedColorType),
) -> Result<MetaCopy, ViewerError> {
    let meta = attach_exif(&mut enc, format, exif);
    enc.write_image(data, w, h, color)
        .map_err(|e| internal(&e))?;
    Ok(meta)
}

fn encode_inner(
    rgba: &[u8],
    (w, h): (u32, u32),
    format: OutFormat,
    quality: u8,
    exif: Option<&[u8]>,
) -> Result<Encoded, ViewerError> {
    use image::codecs::{bmp, gif, jpeg, png, qoi, tiff, webp};
    let mut out = Vec::new();
    let rgba_args = (rgba, w, h, ExtendedColorType::Rgba8);
    let meta = match format {
        OutFormat::Jpeg => {
            let rgb = rgb_of(rgba)?;
            let enc = jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
            run(enc, format, exif, (&rgb, w, h, ExtendedColorType::Rgb8))?
        }
        OutFormat::Png => run(png::PngEncoder::new(&mut out), format, exif, rgba_args)?,
        OutFormat::WebP => run(
            webp::WebPEncoder::new_lossless(&mut out),
            format,
            exif,
            rgba_args,
        )?,
        OutFormat::Gif => {
            let rgb = rgb_of(rgba)?;
            run(
                gif::GifEncoder::new(&mut out),
                format,
                exif,
                (&rgb, w, h, ExtendedColorType::Rgb8),
            )?
        }
        OutFormat::Bmp => {
            let rgb = rgb_of(rgba)?;
            run(
                bmp::BmpEncoder::new(&mut out),
                format,
                exif,
                (&rgb, w, h, ExtendedColorType::Rgb8),
            )?
        }
        OutFormat::Tiff => {
            let mut cur = std::io::Cursor::new(Vec::new());
            let meta = run(tiff::TiffEncoder::new(&mut cur), format, exif, rgba_args)?;
            out = cur.into_inner();
            meta
        }
        OutFormat::Qoi => run(qoi::QoiEncoder::new(&mut out), format, exif, rgba_args)?,
    };
    Ok(Encoded { bytes: out, meta })
}

/// `rgba`(곧은 알파, `w × h × 4`)를 인코드한다. 알파를 담지 못하는 포맷은 알파를 버리므로 호출자가 먼저 `flatten`한다.
/// `quality`는 JPEG만 쓴다(1~100으로 맞춘다). `exif`가 있으면 담을 수 있는 포맷에서만 넣는다.
/// 인코더가 패닉해도(안전망) 이 항목의 `Internal` 오류로 끝난다.
pub fn encode(
    rgba: &[u8],
    size: (u32, u32),
    format: OutFormat,
    quality: u8,
    exif: Option<&[u8]>,
) -> Result<Encoded, ViewerError> {
    check_buf(rgba.len(), size)?;
    if size.0 > format.max_side() || size.1 > format.max_side() {
        return Err(ViewerError::new(
            ErrorKind::TooLarge,
            "side exceeds format limit",
        ));
    }
    catch_unwind(AssertUnwindSafe(|| {
        encode_inner(rgba, size, format, quality, exif)
    }))
    .unwrap_or_else(|_| Err(ViewerError::new(ErrorKind::Internal, "encoder panicked")))
}

#[cfg(test)]
#[path = "tests_encode.rs"]
mod tests;
