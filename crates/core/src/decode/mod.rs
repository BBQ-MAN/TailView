//! 디코더. 입력은 경로가 아니라 `&[u8]`과 상한(`Limits`)이다. JPG·PNG·BMP·WebP·GIF 첫 프레임.
//! 흐름: 머리만 읽어 `probe` → `plan`(상한·예약량 계산) → 원본 버퍼 디코드 → (축소) → RGBA8.

use crate::animation::{DECODER_CANVASES, decode_animated, may_animate, scan};
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::orientation::Orientation;
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat, Transfer};
use fast_image_resize::images::Image;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use guard::{Spliced, iccp_skip_range, is_progressive_jpeg};
use image::error::LimitErrorKind;
use image::{ColorType, ImageDecoder as _, ImageError, ImageReader};
use std::borrow::Cow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

pub(crate) mod guard;

/// 지원하는 파일 형식(내용으로 판별, 확장자는 보지 않는다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    Bmp,
    WebP,
    Gif,
}

impl Format {
    fn to_image(self) -> image::ImageFormat {
        match self {
            Self::Jpeg => image::ImageFormat::Jpeg,
            Self::Png => image::ImageFormat::Png,
            Self::Bmp => image::ImageFormat::Bmp,
            Self::WebP => image::ImageFormat::WebP,
            Self::Gif => image::ImageFormat::Gif,
        }
    }
}

/// 머리만 읽어 얻은 정보.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageInfo {
    pub format: Format,
    pub width: u32,
    pub height: u32,
    /// 디코더가 내놓는 원본 버퍼 바이트 수.
    pub native_bytes: u64,
    /// 채널당 16비트인가.
    pub wide: bool,
    /// 이미 8비트 RGBA인가(복사 없이 쓸 수 있다).
    pub rgba8: bool,
    /// 디코더 내부 버퍼가 원본 버퍼보다 큰 형식인가(프로그레시브 JPEG·WebP). 예약에 25%를 더한다.
    pub heavy: bool,
    /// 애니메이션일 수 있는가(GIF는 늘, PNG·WebP는 머리의 표지). 예약에 캔버스 몇 장을 더 잡는다.
    pub animated: bool,
}

/// 디코드 옵션.
#[derive(Clone, Debug)]
pub struct DecodeOptions {
    pub limits: Limits,
    pub level: Level,
    /// `Level::Screen`에서 한 변의 최대(UI가 텍스처 한도를 넘긴다).
    pub screen_max_side: u32,
    pub cancel: CancelToken,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            level: Level::Full,
            screen_max_side: 8192,
            cancel: CancelToken::default(),
        }
    }
}

/// 디코드 계획: 결과 크기와 메모리 예약량.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// 실제로 만들 수준(`Full` 요청이 상한을 넘으면 `Screen`으로 내려간다).
    pub level: Level,
    pub out_width: u32,
    pub out_height: u32,
    /// 캐시에 남는 RGBA8 바이트.
    pub retained_bytes: u64,
    /// 디코드 중 동시에 잡는 최대 바이트(원본 + 변환 사본 + 결과).
    pub transient_bytes: u64,
}

fn err(kind: ErrorKind, detail: impl Into<String>) -> ViewerError {
    ViewerError::new(kind, detail)
}

/// 이 픽셀 수 이상인 8비트 RGB를 줄이지 않고 열 때는 RGBA 버퍼에서 제자리로 늘린다(100 MP: 700 MB → 400 MB).
const IN_PLACE_RGBA_MIN_PIXELS: u64 = 16_000_000;

/// 원본이 8비트 RGB(채널 3개)이고 줄이지 않으며 충분히 커서 제자리 RGBA 변환을 쓰는가.
fn rgb_in_place(info: &ImageInfo, out: (u32, u32)) -> bool {
    let px = u64::from(info.width) * u64::from(info.height);
    out == (info.width, info.height)
        && !info.wide
        && !info.rgba8
        && px >= IN_PLACE_RGBA_MIN_PIXELS
        && info.native_bytes == px * 3
}

/// 크기·상한 검사와 예약량 계산. 곱셈은 모두 검사한다.
pub fn plan(info: &ImageInfo, opts: &DecodeOptions) -> Result<Plan, ViewerError> {
    let l = &opts.limits;
    let (w, h) = (info.width, info.height);
    if w == 0 || h == 0 {
        return Err(err(ErrorKind::Corrupt, "zero-sized image"));
    }
    if w > l.max_side() || h > l.max_side() {
        return Err(err(ErrorKind::TooLarge, "side exceeds limit"));
    }
    let px = u64::from(w) * u64::from(h);
    if px > l.max_pixels() {
        return Err(err(ErrorKind::TooLarge, "pixel count exceeds limit"));
    }
    let full = px
        .checked_mul(4)
        .ok_or_else(|| err(ErrorKind::TooLarge, "overflow"))?;
    // `Full`은 현재 이미지를 100% 이상 볼 때만 요청되므로 한 장 상한이 더 크다(D-40). 줄여 내려가는 `Screen`은 그대로.
    let screen_cap = l.max_buffer_bytes();
    let full_cap = l.max_full_bytes().max(screen_cap);
    let (ow, oh, level) = if opts.level == Level::Full && full <= full_cap {
        (w, h, Level::Full)
    } else {
        let mut f = (f64::from(opts.screen_max_side.max(1)) / f64::from(w.max(h))).min(1.0);
        if full as f64 * f * f > screen_cap as f64 {
            f = f.min((screen_cap as f64 / full as f64).sqrt());
        }
        let scale = |v: u32| {
            if f >= 1.0 {
                v
            } else {
                ((f64::from(v) * f).floor() as u32).clamp(1, v)
            }
        };
        (scale(w), scale(h), Level::Screen)
    };
    let retained = u64::from(ow) * u64::from(oh) * 4;
    let cap = if level == Level::Full {
        full_cap
    } else {
        screen_cap
    };
    if retained > cap {
        return Err(err(ErrorKind::OutOfMemory, "result exceeds buffer limit"));
    }
    let oom = || err(ErrorKind::OutOfMemory, "decode buffers exceed limit");
    if info.native_bytes > l.max_inflight_bytes() {
        return Err(oom());
    }
    let mut transient = info.native_bytes;
    if info.wide {
        transient = transient
            .checked_add(info.native_bytes / 2)
            .ok_or_else(oom)?;
    }
    if rgb_in_place(info, (ow, oh)) {
        // 큰 8비트 RGB를 줄이지 않고 열면 RGBA 버퍼 안에서 제자리로 늘린다: 원본과 결과가 따로 있지 않다.
        transient = transient.max(retained);
    } else if (ow, oh) != (w, h) || !info.rgba8 {
        transient = transient.checked_add(retained).ok_or_else(oom)?;
    }
    if info.animated {
        // 스트리밍 디코더의 합성 캔버스·직전 캔버스·돌려주는 프레임(애니메이션이 아니면 쓰이지 않는 여유).
        transient = transient
            .checked_add(info.native_bytes.saturating_mul(DECODER_CANVASES))
            .ok_or_else(oom)?;
    }
    if info.heavy {
        // 8000x8000 프로그레시브 JPEG에서 실제 RSS가 계획값보다 43% 컸다(내부 계수 버퍼).
        transient = transient.checked_add(transient / 4).ok_or_else(oom)?;
    }
    if transient > l.max_inflight_bytes() {
        return Err(oom());
    }
    Ok(Plan {
        level,
        out_width: ow,
        out_height: oh,
        retained_bytes: retained,
        transient_bytes: transient,
    })
}

/// 바이트에서 이미지를 만드는 디코더(OS 디코더 등을 같은 모양으로 끼울 수 있다).
pub trait Decoder: Send + Sync {
    /// 머리만 읽어 형식·크기를 알아낸다.
    fn probe(&self, bytes: &[u8], limits: &Limits) -> Result<ImageInfo, ViewerError>;
    /// 한 장을 디코드한다. 오류는 `ViewerError`로 끝난다.
    fn decode(&self, bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError>;
    /// 바이트를 넘겨받아 디코드한다. 애니메이션은 파일 바이트를 쥐고 있어야 해서 복사 없이 받는다.
    fn decode_vec(
        &self,
        bytes: Vec<u8>,
        opts: &DecodeOptions,
    ) -> Result<DecodedImage, ViewerError> {
        self.decode(&bytes, opts)
    }
}

/// 기본 디코더(image 크레이트).
#[derive(Clone, Copy, Debug, Default)]
pub struct ImageDecoder;

/// 기본 디코더로 한 장 디코드하는 동기 함수(CLI·썸네일 공급자용).
pub fn decode(bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
    ImageDecoder.decode(bytes, opts)
}

pub(crate) fn map_image_err(e: ImageError) -> ViewerError {
    let text = e.to_string();
    let detail: String = text.chars().take(200).collect();
    match e {
        ImageError::Limits(l) => match l.kind() {
            LimitErrorKind::DimensionError => err(ErrorKind::TooLarge, detail),
            _ => err(ErrorKind::OutOfMemory, detail),
        },
        ImageError::Unsupported(_) => err(ErrorKind::UnsupportedFormat, detail),
        _ => err(ErrorKind::Corrupt, detail),
    }
}

fn guess(bytes: &[u8]) -> Result<Format, ViewerError> {
    match image::guess_format(bytes) {
        Ok(image::ImageFormat::Jpeg) => Ok(Format::Jpeg),
        Ok(image::ImageFormat::Png) => Ok(Format::Png),
        Ok(image::ImageFormat::Bmp) => Ok(Format::Bmp),
        Ok(image::ImageFormat::WebP) => Ok(Format::WebP),
        Ok(image::ImageFormat::Gif) => Ok(Format::Gif),
        _ => Err(err(
            ErrorKind::UnsupportedFormat,
            "unknown or unsupported signature",
        )),
    }
}

/// 디코더에 줄 입력. PNG iCCP 폭탄은 청크째 건너뛴 것처럼 읽힌다(ICC 무시, sRGB).
pub(crate) fn decoder_input<'a>(
    bytes: &'a [u8],
    format: Format,
    limits: &Limits,
) -> Result<Spliced<'a>, ViewerError> {
    let skip = if format == Format::Png {
        iccp_skip_range(bytes, limits)?
    } else {
        None
    };
    Ok(Spliced::new(bytes, skip))
}

fn open<'a>(
    bytes: &'a [u8],
    format: Format,
    limits: &Limits,
) -> Result<impl image::ImageDecoder + 'a, ViewerError> {
    let mut reader =
        ImageReader::with_format(decoder_input(bytes, format, limits)?, format.to_image());
    let mut il = image::Limits::default();
    il.max_image_width = Some(limits.max_side());
    il.max_image_height = Some(limits.max_side());
    il.max_alloc = Some(limits.max_inflight_bytes());
    reader.limits(il);
    reader.into_decoder().map_err(map_image_err)
}

fn is_wide(ct: ColorType) -> bool {
    matches!(
        ct,
        ColorType::L16 | ColorType::La16 | ColorType::Rgb16 | ColorType::Rgba16
    )
}

fn info_of(format: Format, d: &impl image::ImageDecoder, bytes: &[u8]) -> ImageInfo {
    let (width, height) = d.dimensions();
    let ct = d.color_type();
    ImageInfo {
        format,
        width,
        height,
        native_bytes: d.total_bytes(),
        wide: is_wide(ct),
        rgba8: ct == ColorType::Rgba8,
        heavy: match format {
            Format::Jpeg => is_progressive_jpeg(bytes),
            Format::WebP => true,
            _ => false,
        },
        animated: may_animate(bytes),
    }
}

fn alloc(n: usize) -> Result<Vec<u8>, ViewerError> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| err(ErrorKind::OutOfMemory, "allocation failed"))?;
    Ok(v)
}

/// 16비트 채널을 8비트로(상위 바이트).
fn narrow(buf: Vec<u8>) -> Result<Vec<u8>, ViewerError> {
    let mut out = alloc(buf.len() / 2)?;
    for &c in buf.as_chunks::<2>().0 {
        out.push((u16::from_ne_bytes(c) >> 8) as u8);
    }
    Ok(out)
}

/// 원본 버퍼를 8비트 채널 배열과 채널 수(1~4)로.
fn to_8bit(ct: ColorType, buf: Vec<u8>) -> Result<(Vec<u8>, usize), ViewerError> {
    Ok(match ct {
        ColorType::L8 => (buf, 1),
        ColorType::La8 => (buf, 2),
        ColorType::Rgb8 => (buf, 3),
        ColorType::Rgba8 => (buf, 4),
        ColorType::L16 => (narrow(buf)?, 1),
        ColorType::La16 => (narrow(buf)?, 2),
        ColorType::Rgb16 => (narrow(buf)?, 3),
        ColorType::Rgba16 => (narrow(buf)?, 4),
        _ => {
            return Err(err(
                ErrorKind::UnsupportedFormat,
                "unsupported pixel layout",
            ));
        }
    })
}

fn resize(
    src: Vec<u8>,
    (w, h): (u32, u32),
    channels: usize,
    (ow, oh): (u32, u32),
) -> Result<Vec<u8>, ViewerError> {
    let pt = match channels {
        1 => PixelType::U8,
        2 => PixelType::U8x2,
        3 => PixelType::U8x3,
        _ => PixelType::U8x4,
    };
    let internal = |e: &dyn std::fmt::Display| err(ErrorKind::Internal, format!("resize: {e}"));
    let src = Image::from_vec_u8(w, h, src, pt).map_err(|e| internal(&e))?;
    let mut dst = Image::new(ow, oh, pt);
    let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear));
    Resizer::new()
        .resize(&src, &mut dst, &opts)
        .map_err(|e| internal(&e))?;
    Ok(dst.into_vec())
}

fn to_rgba(mut buf: Vec<u8>, channels: usize) -> Result<Vec<u8>, ViewerError> {
    if channels == 4 {
        return Ok(buf);
    }
    if channels == 3 && buf.len() as u64 / 3 >= IN_PLACE_RGBA_MIN_PIXELS {
        // 제자리: 용량이 이미 RGBA 크기면 새 버퍼 없이 뒤에서부터 펼친다(앞쪽 3바이트가 뒤쪽 4바이트로 옮겨진다).
        let n = buf.len() / 3;
        buf.try_reserve_exact(n)
            .map_err(|_| err(ErrorKind::OutOfMemory, "allocation failed"))?;
        buf.resize(n * 4, 0);
        for i in (0..n).rev() {
            buf.copy_within(3 * i..3 * i + 3, 4 * i);
            if let Some(a) = buf.get_mut(4 * i + 3) {
                *a = 255;
            }
        }
        return Ok(buf);
    }
    let mut out = alloc(buf.len() / channels.max(1) * 4)?;
    match channels {
        1 => buf
            .iter()
            .for_each(|&g| out.extend_from_slice(&[g, g, g, 255])),
        2 => buf
            .as_chunks::<2>()
            .0
            .iter()
            .for_each(|&[g, a]| out.extend_from_slice(&[g, g, g, a])),
        _ => buf
            .as_chunks::<3>()
            .0
            .iter()
            .for_each(|&[r, g, b]| out.extend_from_slice(&[r, g, b, 255])),
    }
    Ok(out)
}

impl ImageDecoder {
    /// 애니메이션(프레임 ≥ 2)이면 스트리밍 경로, 아니면 정지 이미지 경로.
    fn decode_routed(
        bytes: Cow<'_, [u8]>,
        opts: &DecodeOptions,
    ) -> Result<DecodedImage, ViewerError> {
        opts.cancel.check()?;
        match scan(&bytes)? {
            Some(info) => decode_animated(bytes.into_owned(), info, opts),
            None => Self::decode_inner(&bytes, opts),
        }
    }

    fn decode_inner(bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
        opts.cancel.check()?;
        let format = guess(bytes)?;
        let mut dec = open(bytes, format, &opts.limits)?;
        let info = info_of(format, &dec, bytes);
        let plan = plan(&info, opts)?;
        let ct = dec.color_type();
        let orientation = dec
            .orientation()
            .map(|o| Orientation::from_exif(u16::from(o.to_exif())))
            .unwrap_or_default();
        let icc = dec
            .icc_profile()
            .ok()
            .flatten()
            .filter(|p| !p.is_empty() && p.len() as u64 <= opts.limits.max_icc_bytes())
            .map(Arc::<[u8]>::from);
        opts.cancel.check()?;
        let n = usize::try_from(info.native_bytes)
            .map_err(|_| err(ErrorKind::OutOfMemory, "buffer too large"))?;
        // 제자리 RGBA 변환을 쓸 크기면 처음부터 RGBA 용량으로 잡는다(복사 없이 늘리려면 용량이 있어야 한다).
        let in_place =
            ct == ColorType::Rgb8 && rgb_in_place(&info, (plan.out_width, plan.out_height));
        let mut native = alloc(if in_place { n / 3 * 4 } else { n })?;
        native.resize(n, 0);
        dec.read_image(&mut native).map_err(map_image_err)?;
        opts.cancel.check()?;
        let (buf8, channels) = to_8bit(ct, native)?;
        let buf8 = if (plan.out_width, plan.out_height) != (info.width, info.height) {
            resize(
                buf8,
                (info.width, info.height),
                channels,
                (plan.out_width, plan.out_height),
            )?
        } else {
            buf8
        };
        let bytes = to_rgba(buf8, channels)?;
        opts.cancel.check()?;
        Ok(DecodedImage {
            frames: Frames::Still(PixelBuffer {
                format: PixelFormat::Rgba8,
                width: plan.out_width,
                height: plan.out_height,
                bytes,
            }),
            width: plan.out_width,
            height: plan.out_height,
            source_width: info.width,
            source_height: info.height,
            color: ColorInfo {
                icc,
                transfer: Transfer::Srgb,
                gain_map: false,
            },
            orientation,
            level: plan.level,
        })
    }
}

impl Decoder for ImageDecoder {
    fn probe(&self, bytes: &[u8], limits: &Limits) -> Result<ImageInfo, ViewerError> {
        let format = guess(bytes)?;
        let dec = open(bytes, format, limits)?;
        Ok(info_of(format, &dec, bytes))
    }

    fn decode(&self, bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
        // 의존 크레이트의 패닉도 이 파일만의 실패로 끝낸다(안전망).
        catch_unwind(AssertUnwindSafe(|| {
            Self::decode_routed(Cow::Borrowed(bytes), opts)
        }))
        .unwrap_or_else(|_| Err(err(ErrorKind::Internal, "decoder panicked")))
    }

    fn decode_vec(
        &self,
        bytes: Vec<u8>,
        opts: &DecodeOptions,
    ) -> Result<DecodedImage, ViewerError> {
        catch_unwind(AssertUnwindSafe(|| {
            Self::decode_routed(Cow::Owned(bytes), opts)
        }))
        .unwrap_or_else(|_| Err(err(ErrorKind::Internal, "decoder panicked")))
    }
}

#[cfg(test)]
mod tests;
