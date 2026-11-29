//! 디코더. 입력은 경로가 아니라 `&[u8]`과 상한(`Limits`)이다. JPG·PNG·BMP·WebP·GIF 첫 프레임, M9a에서 TIFF(첫 쪽)·TGA·PNM·
//! QOI·ICO·Radiance HDR·OpenEXR·DDS·PCX·애플 CgBI PNG, M9b에서 PSD·JPEG 2000·JPEG XL·JPEG XR. HDR 소스(HDR·EXR·BC6H·
//! 부동소수점 TIFF·JXL·JXR)는 `tonemap`으로 SDR이 된다.
//! 흐름: 머리만 읽어 `probe` → `plan`(상한·예약량 계산) → 원본 버퍼 디코드 → (축소) → RGBA8.

use crate::animation::{DECODER_CANVASES, decode_animated, may_animate, scan};
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::orientation::Orientation;
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat, Transfer};
use crate::tonemap;
use fast_image_resize::images::Image;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use guard::{Spliced, iccp_skip_range, is_progressive_jpeg};
use image::error::LimitErrorKind;
use image::{ColorType, ImageDecoder as _, ImageError, ImageReader};
use std::borrow::Cow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

/// 자체 디코더(`ImageDecoder` 구현)의 `read_image_boxed`: 값 하나로 `read_image`를 부른다.
macro_rules! boxed_read_image {
    () => {
        fn read_image_boxed(self: Box<Self>, buf: &mut [u8]) -> image::ImageResult<()> {
            (*self).read_image(buf)
        }
    };
}

mod bmff;
mod bytes;
mod cgbi;
mod dds;
pub(crate) mod guard;
mod j2k;
mod jxl;
#[cfg(feature = "jxr")]
mod jxr_dec;
mod pcx;
mod precheck;
mod psd;
mod sniff;

/// 지원하는 파일 형식(내용으로 판별, 확장자는 보지 않는다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    Bmp,
    WebP,
    Gif,
    /// 첫 쪽만(D-125).
    Tiff,
    Tga,
    Pnm,
    /// Radiance HDR.
    Hdr,
    Qoi,
    Ico,
    /// OpenEXR(첫 부분·첫 RGB(A) 레이어).
    Exr,
    Dds,
    Pcx,
    /// Photoshop PSD·PSB의 병합 이미지(자체 리더, D-138).
    Psd,
    /// JPEG 2000(JP2 컨테이너·J2K 코드스트림). 출력은 8비트(D-118).
    Jpeg2000,
    /// JPEG XL. 첫 프레임만(D-140).
    Jxl,
    /// JPEG XR(Cargo 기능 `jxr`이 꺼진 빌드는 `UnsupportedFormat`, D-141).
    Jxr,
}

impl Format {
    /// `image` 크레이트가 푸는 형식이면 그 이름. 자체·외부 전용 디코더(DDS·PCX·PSD·JPEG 2000·JPEG XL·JPEG XR)는 `None`.
    fn to_image(self) -> Option<image::ImageFormat> {
        Some(match self {
            Self::Jpeg => image::ImageFormat::Jpeg,
            Self::Png => image::ImageFormat::Png,
            Self::Bmp => image::ImageFormat::Bmp,
            Self::WebP => image::ImageFormat::WebP,
            Self::Gif => image::ImageFormat::Gif,
            Self::Tiff => image::ImageFormat::Tiff,
            Self::Tga => image::ImageFormat::Tga,
            Self::Pnm => image::ImageFormat::Pnm,
            Self::Hdr => image::ImageFormat::Hdr,
            Self::Qoi => image::ImageFormat::Qoi,
            Self::Ico => image::ImageFormat::Ico,
            Self::Exr => image::ImageFormat::OpenExr,
            Self::Dds | Self::Pcx | Self::Psd | Self::Jpeg2000 | Self::Jxl | Self::Jxr => {
                return None;
            }
        })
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
    /// 원본 샘플이 f32인가(HDR·EXR·BC6H). 톤 매핑한 8비트 중간 버퍼(원본 크기 × 4 B)가 원본 버퍼와 겹쳐 있다(D-128).
    pub float: bool,
    /// 디코더가 내부에 따로 잡는 임시 버퍼(원본 버퍼 밖): EXR의 f32 사본, TIFF 전체 읽기 버퍼, DDS 표면 사본. 예약에 더한다.
    pub scratch_bytes: u64,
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
    if info.float {
        // f32 원본에서 톤 매핑한 8비트 버퍼는 줄이기 전이라 원본 크기다(줄인 결과는 그 뒤에 따로).
        transient = transient.checked_add(full).ok_or_else(oom)?;
    } else if rgb_in_place(info, (ow, oh)) {
        // 큰 8비트 RGB를 줄이지 않고 열면 RGBA 버퍼 안에서 제자리로 늘린다: 원본과 결과가 따로 있지 않다.
        transient = transient.max(retained);
    } else if (ow, oh) != (w, h) || !info.rgba8 {
        transient = transient.checked_add(retained).ok_or_else(oom)?;
    }
    if info.scratch_bytes > 0 {
        transient = transient.checked_add(info.scratch_bytes).ok_or_else(oom)?;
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
    // `carry`로 실어 온 `ViewerError`는 종류·상세를 그대로 돌려준다.
    if let Some(v) = std::error::Error::source(&e).and_then(|s| s.downcast_ref::<ViewerError>()) {
        return v.clone();
    }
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

/// 머리(앞부분)만으로 형식을 알아낸다(메타 보고용). 푸터가 필요한 TGA는 머리 값이 엄격히 유효할 때만 잡힌다.
pub(crate) fn guess_format(bytes: &[u8]) -> Option<Format> {
    guess(bytes).ok()
}

fn guess(bytes: &[u8]) -> Result<Format, ViewerError> {
    use image::ImageFormat as I;
    let magic = match image::guess_format(bytes) {
        Ok(I::Jpeg) => Some(Format::Jpeg),
        Ok(I::Png) => Some(Format::Png),
        Ok(I::Bmp) => Some(Format::Bmp),
        Ok(I::WebP) => Some(Format::WebP),
        Ok(I::Gif) => Some(Format::Gif),
        Ok(I::Tiff) => Some(Format::Tiff),
        Ok(I::Ico) => Some(Format::Ico),
        Ok(I::Hdr) => Some(Format::Hdr),
        Ok(I::OpenExr) => Some(Format::Exr),
        Ok(I::Qoi) => Some(Format::Qoi),
        Ok(I::Dds) => Some(Format::Dds),
        // `image`는 "P1"로 시작하기만 해도 PNM이라 한다: 뒤에 공백이 있어야 받는다.
        Ok(I::Pnm) if sniff::is_pnm(bytes) => Some(Format::Pnm),
        _ => None,
    };
    // 표지가 약한 형식은 마지막에, 엄격한 검사를 통과할 때만(D-124).
    magic
        .or_else(|| sniff::is_psd(bytes).then_some(Format::Psd))
        .or_else(|| (sniff::is_jp2(bytes) || sniff::is_j2k(bytes)).then_some(Format::Jpeg2000))
        .or_else(|| sniff::is_jxr(bytes).then_some(Format::Jxr))
        .or_else(|| sniff::is_pcx(bytes).then_some(Format::Pcx))
        .or_else(|| sniff::is_tga(bytes).then_some(Format::Tga))
        // 맨 코드스트림 표지(`FF 0A`)는 두 바이트뿐이라 마지막에 둔다.
        .or_else(|| sniff::is_jxl(bytes).then_some(Format::Jxl))
        .ok_or_else(|| {
            err(
                ErrorKind::UnsupportedFormat,
                "unknown or unsupported signature",
            )
        })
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

/// ICO 디렉터리 항목 수 상한(규격 한도는 65,535지만 실제 아이콘은 수십 장 이하다).
const ICO_MAX_ENTRIES: u16 = 256;

/// ICO 검사: 항목 수 상한, 그리고 항목 안의 PNG에도 iCCP 폭탄 방어를 건다(`image`의 ICO 디코더는 항목 PNG를 자체
/// 디코더로 열어 `decoder_input`을 거치지 않는다, D-133). 폭탄이면 건너뛰지 않고 거부한다(건너뛰면 항목 오프셋을 고쳐야 한다).
fn check_ico(bytes: &[u8], limits: &Limits) -> Result<(), ViewerError> {
    let Some(n) = sniff::ico_entry_count(bytes) else {
        return Ok(());
    };
    if n > ICO_MAX_ENTRIES {
        return Err(err(ErrorKind::Corrupt, "too many ICO entries"));
    }
    let mut seen: Vec<(usize, Option<usize>)> = Vec::new(); // 같은 (오프셋, 길이)는 한 번만 본다
    for i in 0..usize::from(n) {
        let entry = i
            .checked_mul(16)
            .and_then(|o| o.checked_add(6))
            .and_then(|o| bytes.get(o..o.checked_add(16)?));
        let field = |at: usize| {
            let v = entry?.get(at..at.checked_add(4)?)?;
            usize::try_from(u32::from_le_bytes(v.try_into().ok()?)).ok()
        };
        // 항목이 파일 밖이거나 잘렸으면 디코더가 알아서 실패한다. 길이는 파일 끝까지로 줄여 본다.
        let (off, len) = (field(12), field(8));
        if seen.contains(&(off.unwrap_or(usize::MAX), len)) {
            continue;
        }
        seen.push((off.unwrap_or(usize::MAX), len));
        let Some(data) = off.and_then(|off| bytes.get(off..)) else {
            continue;
        };
        let data = len.and_then(|len| data.get(..len)).unwrap_or(data);
        match iccp_skip_range(data, limits) {
            Ok(None) => {}
            Ok(Some(_)) => return Err(err(ErrorKind::Corrupt, "ICO: oversized iCCP")),
            Err(e) => return Err(err(e.kind, format!("ICO: {}", e.detail))),
        }
    }
    Ok(())
}

/// `whole`이면 `bytes`가 파일 전체다(디코드): 자체 디코더는 선언 크기에 비해 입력이 모자라면 버퍼를 잡기 전에 거부한다.
/// 머리만 읽은 `probe`는 `false`.
fn open<'a>(
    bytes: &'a [u8],
    format: Format,
    limits: &Limits,
    whole: bool,
) -> Result<Box<dyn image::ImageDecoder + 'a>, ViewerError> {
    match format {
        Format::Dds => return Ok(Box::new(dds::DdsDecoder::new(bytes, whole)?)),
        Format::Pcx => return Ok(Box::new(pcx::PcxDecoder::new(bytes, whole)?)),
        Format::Psd => {
            return Ok(Box::new(psd::PsdDecoder::new(
                bytes,
                limits.max_icc_bytes(),
                whole,
            )?));
        }
        Format::Jpeg2000 => return Ok(Box::new(j2k::open(bytes, limits)?)),
        Format::Jxl => {
            return Ok(Box::new(jxl::JxlWithInput {
                dec: jxl::JxlDecoder::new(bytes, limits)?,
                whole,
            }));
        }
        #[cfg(feature = "jxr")]
        Format::Jxr => return Ok(Box::new(jxr_dec::JxrDecoder::new(bytes, limits)?)),
        #[cfg(not(feature = "jxr"))]
        Format::Jxr => {
            return Err(err(
                ErrorKind::UnsupportedFormat,
                "JPEG XR support is not built in",
            ));
        }
        Format::Png if cgbi::is_cgbi(bytes) => {
            return Ok(Box::new(cgbi::CgbiDecoder::new(bytes, whole)?));
        }
        Format::Ico => check_ico(bytes, limits)?,
        // 외부 크레이트가 머리를 읽기 전에 머리 상한을 건다(D-133).
        Format::Hdr => precheck::hdr_header_ok(bytes)?,
        Format::Exr => precheck::exr_headers_ok(bytes, limits.max_side())?,
        Format::Png // CgBI가 아닌 PNG(위 가드가 CgBI를 먼저 받는다)
        | Format::Jpeg
        | Format::Bmp
        | Format::WebP
        | Format::Gif
        | Format::Tiff
        | Format::Tga
        | Format::Pnm
        | Format::Qoi => {}
    }
    if whole && !precheck::data_len_ok(format, bytes) {
        return Err(err(
            ErrorKind::Corrupt,
            "data shorter than the declared size",
        ));
    }
    let Some(image_format) = format.to_image() else {
        return Err(err(ErrorKind::Internal, "no decoder for format"));
    };
    let il = image_limits(limits);
    if format == Format::Tiff {
        // image 0.25.10의 TIFF 디코더는 `set_limits` 뒤에는 ICC 태그를 읽지 못한다: 먼저 읽어 두고 한도를 건다.
        let mut d = image::codecs::tiff::TiffDecoder::new(decoder_input(bytes, format, limits)?)
            .map_err(map_image_err)?;
        let icc = d.icc_profile().ok().flatten();
        d.set_limits(il).map_err(map_image_err)?;
        return Ok(Box::new(Prefetched {
            inner: Box::new(d),
            icc,
        }));
    }
    let mut reader = ImageReader::with_format(decoder_input(bytes, format, limits)?, image_format);
    reader.limits(il);
    let dec = reader.into_decoder().map_err(map_image_err)?;
    Ok(Box::new(dec))
}

/// `image::Limits`: 가로·세로 상한은 모든 형식에 걸리지만 `max_alloc`은 TIFF에서만 효과가 있다(image 0.25.10에서 `set_limits`가
/// 읽는 곳이 TIFF뿐). 나머지 형식의 할당 상한은 전적으로 `plan`(머리의 선언 크기)과 `open`의 머리·길이 검사에 기댄다.
fn image_limits(limits: &Limits) -> image::Limits {
    let mut il = image::Limits::default();
    il.max_image_width = Some(limits.max_side());
    il.max_image_height = Some(limits.max_side());
    il.max_alloc = Some(limits.max_inflight_bytes());
    il
}

/// 미리 읽어 둔 ICC를 돌려주는 디코더 껍데기.
struct Prefetched<'a> {
    inner: Box<dyn image::ImageDecoder + 'a>,
    icc: Option<Vec<u8>>,
}

impl image::ImageDecoder for Prefetched<'_> {
    fn dimensions(&self) -> (u32, u32) {
        self.inner.dimensions()
    }
    fn color_type(&self) -> ColorType {
        self.inner.color_type()
    }
    fn original_color_type(&self) -> image::ExtendedColorType {
        self.inner.original_color_type()
    }
    fn icc_profile(&mut self) -> image::ImageResult<Option<Vec<u8>>> {
        Ok(self.icc.take())
    }
    fn orientation(&mut self) -> image::ImageResult<image::metadata::Orientation> {
        self.inner.orientation()
    }
    fn read_image(self, buf: &mut [u8]) -> image::ImageResult<()> {
        self.inner.read_image(buf)
    }
    boxed_read_image!();
}

/// 자체 디코더의 손상 오류(`map_image_err`가 `Corrupt`로 옮긴다). `format`은 오류 문구에 나오는 형식 이름.
fn decode_err(format: &'static str, why: &str) -> ImageError {
    ImageError::Decoding(image::error::DecodingError::new(
        image::error::ImageFormatHint::Name(format.into()),
        why.to_owned(),
    ))
}

/// `ViewerError`를 `image` 오류에 실어 `read_image`를 지나 보내는 단 하나의 길(`map_image_err`가 그대로 꺼낸다): 오류 종류가
/// 손상으로 뭉개지지 않고 문구에 접두가 겹치지 않는다(D-150). 자체·외부 디코더 연결(JPEG XL·JPEG XR)이 쓴다.
fn carry(e: ViewerError) -> ImageError {
    ImageError::Decoding(image::error::DecodingError::new(
        image::error::ImageFormatHint::Name("tailview".into()),
        e,
    ))
}

/// 길이를 `u64`로(`usize`가 더 넓은 플랫폼이 없어 실패하지 않지만 `as`를 쓰지 않는다).
fn len64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// 출력 표본 종류(JPEG XL·JPEG XR 연결 공용).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sample {
    U8,
    U16,
    F32,
}

/// 회색 여부·알파 여부·표본 종류 → 출력 색 형식. 회색 부동소수는 없다(두 연결 모두 16비트로 받는다): 방어로 `L16`·`La16`.
fn color_type(gray: bool, alpha: bool, sample: Sample) -> ColorType {
    match (gray, alpha, sample) {
        (true, false, Sample::U8) => ColorType::L8,
        (true, true, Sample::U8) => ColorType::La8,
        (true, false, Sample::U16 | Sample::F32) => ColorType::L16,
        (true, true, Sample::U16 | Sample::F32) => ColorType::La16,
        (false, false, Sample::U8) => ColorType::Rgb8,
        (false, true, Sample::U8) => ColorType::Rgba8,
        (false, false, Sample::U16) => ColorType::Rgb16,
        (false, true, Sample::U16) => ColorType::Rgba16,
        (false, false, Sample::F32) => ColorType::Rgb32F,
        (false, true, Sample::F32) => ColorType::Rgba32F,
    }
}

fn is_wide(ct: ColorType) -> bool {
    matches!(
        ct,
        ColorType::L16 | ColorType::La16 | ColorType::Rgb16 | ColorType::Rgba16
    )
}

fn is_float(ct: ColorType) -> bool {
    matches!(ct, ColorType::Rgb32F | ColorType::Rgba32F)
}

fn info_of(format: Format, d: &(impl image::ImageDecoder + ?Sized), bytes: &[u8]) -> ImageInfo {
    let (width, height) = d.dimensions();
    let ct = d.color_type();
    let native = d.total_bytes();
    ImageInfo {
        format,
        width,
        height,
        native_bytes: native,
        wide: is_wide(ct),
        rgba8: ct == ColorType::Rgba8,
        heavy: match format {
            Format::Jpeg => is_progressive_jpeg(bytes),
            Format::WebP => true,
            Format::Png
            | Format::Bmp
            | Format::Gif
            | Format::Tiff
            | Format::Tga
            | Format::Pnm
            | Format::Hdr
            | Format::Qoi
            | Format::Ico
            | Format::Exr
            | Format::Dds
            | Format::Pcx
            | Format::Psd
            | Format::Jpeg2000
            | Format::Jxl
            | Format::Jxr => false,
        },
        animated: may_animate(bytes),
        float: is_float(ct),
        scratch_bytes: match format {
            // EXR 디코더는 f32 사본을 따로 만든 뒤 우리 버퍼로 복사한다.
            Format::Exr => native,
            // TIFF는 전체를 자기 버퍼(CMYK는 4채널)에 읽은 뒤 복사한다.
            Format::Tiff => native.saturating_add(native / 3),
            // image_dds는 표면을 디코드 벡터와 합친 벡터로 두 번 들고 있다.
            Format::Dds => native.saturating_mul(2),
            // PSD: CMYK·Lab·색인은 8비트 채널 임시 버퍼를 따로 잡는다.
            Format::Psd => psd::scratch_bytes(bytes, native),
            // 아래 세 형식의 계수는 실측 최고점 이상으로 정했다(D-143 정정·D-148: 회색·알파·노이즈 입력까지 잰 표).
            Format::Jpeg2000 => j2k::scratch_bytes(bytes, width, height),
            // jxl-oxide의 채널별 f32 격자와 렌더 사본(채널·픽셀당 9 B, 부동소수 12 B). 회색 손실(XYB)은 내부가 3채널이다.
            Format::Jxl => jxl::scratch_bytes(bytes, width, height, ct),
            // 작업 공간(알파 평면 등)이 원본의 0.85배 정도(RGBA 실측 최고)이고, 16비트·f32 출력은 타입 있는 임시 버퍼가 하나 더 있다.
            Format::Jxr => {
                let typed = if is_wide(ct) || is_float(ct) {
                    native
                } else {
                    0
                };
                native.saturating_sub(native / 8).saturating_add(typed)
            }
            Format::Jpeg
            | Format::Png
            | Format::Bmp
            | Format::WebP
            | Format::Gif
            | Format::Tga
            | Format::Pnm
            | Format::Hdr
            | Format::Qoi
            | Format::Ico
            | Format::Pcx => 0,
        },
    }
}

fn alloc(n: usize) -> Result<Vec<u8>, ViewerError> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| err(ErrorKind::OutOfMemory, "allocation failed"))?;
    Ok(v)
}

/// 0으로 채운 `n`개짜리 벡터. 메모리가 모자라면 abort하지 않고 `OutOfMemory`로 돌려준다(`vec![0; n]`은 abort).
fn try_zeroed<T: Clone + Default>(n: usize) -> Result<Vec<T>, ViewerError> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| err(ErrorKind::OutOfMemory, "allocation failed"))?;
    v.resize(n, T::default());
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

/// 선형 f32 채널(네이티브 바이트 순서)을 sRGB 8비트로 톤 매핑한다. 알파(4채널의 넷째)는 선형 그대로 8비트로.
fn tone_map_f32(buf: &[u8], channels: usize) -> Result<Vec<u8>, ViewerError> {
    let mut out = alloc(buf.len() / 4)?;
    let samples = buf
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&c| f32::from_ne_bytes(c));
    let mut c = 0usize;
    for v in samples {
        out.push(if channels == 4 && c == 3 {
            tonemap::alpha8(v)
        } else {
            tonemap::to_srgb8(v, tonemap::DEFAULT_EXPOSURE)
        });
        c = if c + 1 == channels { 0 } else { c + 1 };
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
        ColorType::Rgb32F => (tone_map_f32(&buf, 3)?, 3),
        ColorType::Rgba32F => (tone_map_f32(&buf, 4)?, 4),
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
    if channels == 3 && len64(buf.len()) / 3 >= IN_PLACE_RGBA_MIN_PIXELS {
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
        let mut dec = open(bytes, format, &opts.limits, true)?;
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
            .filter(|p| !p.is_empty() && len64(p.len()) <= opts.limits.max_icc_bytes())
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
        // 머리 분석도 의존 크레이트(tiff·exr·ddsfile 등)를 부른다: 패닉은 이 파일만의 실패로 끝낸다(안전망).
        catch_unwind(AssertUnwindSafe(|| {
            let format = guess(bytes)?;
            let dec = open(bytes, format, limits, false)?;
            Ok(info_of(format, &dec, bytes))
        }))
        .unwrap_or_else(|_| Err(err(ErrorKind::Internal, "decoder panicked")))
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
pub(crate) mod testgen;
#[cfg(test)]
pub(crate) mod testgen_m9b;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_formats;
#[cfg(test)]
mod tests_formats2;
#[cfg(test)]
mod tests_hardening;
#[cfg(test)]
mod tests_m9b;
#[cfg(test)]
mod tests_m9b2;
#[cfg(test)]
mod tests_m9b3;
#[cfg(test)]
pub(crate) mod testvec;
