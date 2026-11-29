//! JPEG XR(.jxr·.wdp·.hdp) 연결(M9b·D-138·D-141). 디코드는 `jxr` 크레이트(Cargo 기능 `jxr`). 기능이 꺼진 빌드는 `UnsupportedFormat`
//! ("JPEG XR 미지원")으로 끝난다.
//! - 크기·성분·타일 상한은 크레이트의 `DecodeLimits`로 **할당 전에** 건다(`prepare`가 계획 단계에서 검사). 머리 파서(`JxrView::parse`)는
//!   한도를 받지 못하므로 입력 길이 상한(`max_file_bytes`)과 **우리가 머리의 타일 수를 먼저 읽어** 거른다(`declared_tiles`, D-148).
//! - 스레드: 크레이트는 rayon 전역 풀을 쓴다(끄는 API 없음). 디코드를 2 스레드짜리 전용 풀에서 돌려(`install`) 전역 풀이 CPU 수만큼
//!   생기지 않게 한다(D-139). 풀 스레드의 스택은 서비스 작업자와 같은 16 MiB다(`install`은 클로저를 풀 스레드에서 돌린다, D-150).
//!   풀은 프로세스 수명이고 스레드가 둘뿐이다: 10초 시한이 지나 작업자를 교체해도 `install`된 디코드는 취소할 방법이 없어(크레이트에 취소 API
//!   없음) 끝날 때까지 풀 스레드를 쥔다. 악성 JXR이 오래 도는 동안 다음 JXR 디코드는 `install` 대기열에서 막힌다(다른 형식은 영향 없음).
//!   풀을 못 만들면 그 자리에서 돌린다(크레이트가 rayon 전역 풀을 만든다: D-139가 피하려던 것이지만 실패를 영구 기억해 매번 그렇다).
//! - 출력: 8비트 이하 → 8비트, 9~16비트 → 16비트, 부동소수(반정밀·단정밀)·고정소수 색 이미지 → f32(톤 매핑). 크레이트는 반정밀을 f32로
//!   바로 바꾸지 못하고 부동소수 회색을 RGB로도 못 바꾸므로(`UnsupportedCombination`), 반정밀은 `F16` 비트로 받아 우리가 f32로 넓히고
//!   회색 부동소수는 `Luma`로 받아 R=G=B로 복제해 RGB f32로 낸다(HDR 값이 1.0에서 잘리지 않는다, D-141 정정). 고정소수 회색은 16비트.
//!   방향은 `orientation()`으로 넘긴다.
//! - 오류: `ViewerError`로 끝까지 가고 `read_image` 경계에서 `carry`로 한 번만 싣는다(종류 보존, D-150).

use super::bytes::{le16, le32};
use super::precheck::{COMPONENTS_MAX, TILES_MAX};
use super::sniff::JXR_WAVELET;
use super::{Sample, carry, color_type, err, len64, try_zeroed};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use image::{ColorType, ImageDecoder, ImageResult};
use jxr::{
    AlphaMode, ChannelLayout, ColorFormat, DecodeLimits, DecodeRequest, JxrError, JxrErrorKind,
    JxrView, Orientation, PixelFormat, SampleFormat,
};
use std::sync::OnceLock;

const POOL_THREADS: usize = 2;
/// 풀 스레드의 스택(서비스 작업자 기본값과 같다: 디코드 본체가 풀 스레드에서 돈다).
const POOL_STACK_BYTES: usize = 16 * 1024 * 1024;
const TAG_IMAGE_OFFSET: u16 = 0xBCC0;
const DIRECTORY_ENTRIES_MAX: usize = 1024;

/// 코드스트림(`WMPHOTO\0`로 시작하는 이미지 머리)이 시작하는 오프셋: 맨 코드스트림은 0, 컨테이너(Annex A)는 IFD의 IMAGE_OFFSET 항목.
fn codestream_start(b: &[u8]) -> Option<usize> {
    if b.starts_with(JXR_WAVELET) {
        return Some(0);
    }
    let ifd = usize::try_from(le32(b, 4)?).ok()?;
    let n = usize::from(le16(b, ifd)?).min(DIRECTORY_ENTRIES_MAX);
    (0..n).find_map(|i| {
        let e = ifd.checked_add(2)?.checked_add(i.checked_mul(12)?)?;
        // 항목: 태그(2) 형(2) 개수(4) 값(4). 값은 SHORT·LONG 하나가 그 자리에 들어 있다.
        (le16(b, e)? == TAG_IMAGE_OFFSET).then_some(())?;
        usize::try_from(le32(b, e.checked_add(8)?)?).ok()
    })
}

/// T.832 이미지 머리(서명 뒤 비트 필드, 상위 비트부터)가 선언한 타일 수(열 × 행). 타일 안 쓰면 1, 머리를 못 읽으면 `None`.
/// 머리 파서(`JxrView::parse`)는 한도를 받지 못하고 이 수로 색인 `Vec` 용량을 잡으므로 크레이트에 넘기기 전에 우리가 본다.
fn declared_tiles(b: &[u8]) -> Option<u64> {
    let head = b.get(codestream_start(b)?..)?;
    let f = head.strip_prefix(JXR_WAVELET)?;
    let bits = |at: usize, n: usize| -> Option<u64> {
        (at..at.checked_add(n)?).try_fold(0u64, |a, i| {
            let byte = *f.get(i / 8)?;
            Some(a << 1 | u64::from(byte >> (7 - i % 8) & 1))
        })
    };
    // 비트 위치: 타일 사용 8, 짧은 머리 16, 크기는 32부터(짧은 머리면 16비트 둘, 아니면 32비트 둘), 이어서 열-1·행-1(각 12비트).
    if bits(8, 1)? == 0 {
        return Some(1);
    }
    let dim = if bits(16, 1)? == 1 { 16 } else { 32 };
    let at = 32 + 2 * dim;
    Some((bits(at, 12)? + 1) * (bits(at + 12, 12)? + 1))
}

fn map_err(e: &JxrError) -> ViewerError {
    let kind = match e.kind {
        JxrErrorKind::Unsupported | JxrErrorKind::BackendUnavailable => {
            ErrorKind::UnsupportedFormat
        }
        JxrErrorKind::LimitExceeded { .. } | JxrErrorKind::ArithmeticOverflow => {
            ErrorKind::TooLarge
        }
        _ => ErrorKind::Corrupt,
    };
    ViewerError::new(kind, e.to_string())
}

/// 디코드를 돌릴 전용 풀(처음 쓸 때 만든다). 못 만들면 `None`(그 자리에서 돌린다: 크레이트가 rayon 전역 풀로 후퇴한다).
fn pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(POOL_THREADS)
            .stack_size(POOL_STACK_BYTES)
            .thread_name(|i| format!("tailview-jxr-{i}"))
            .build()
            .ok()
    })
    .as_ref()
}

/// 크레이트의 `DecodeLimits`(크기·성분·타일 수는 `prepare`가 계획 단계에서 검사한다). 모든 필드를 명시한다: 새 필드가 생기면 컴파일이 알려 준다.
fn decode_limits(input_len: usize, limits: &Limits) -> DecodeLimits {
    DecodeLimits {
        max_width: limits.max_side(),
        max_height: limits.max_side(),
        max_pixels: limits.max_pixels(),
        max_components: COMPONENTS_MAX,
        max_tiles: u32::try_from(TILES_MAX).unwrap_or(u32::MAX),
        max_compressed_bytes: len64(input_len),
        // 계수·출력 한도를 진행 중 합계에 맞춘다(기본은 둘 다 4 GiB, D-148).
        max_coefficient_bytes: limits.max_inflight_bytes(),
        max_host_allocation_bytes: limits.max_inflight_bytes(),
    }
}

/// IEEE binary16 비트 → f32(비정규·무한·NaN 포함). JXR 반정밀 출력은 이 비트다.
pub(super) fn half_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 == 0 { 1.0 } else { -1.0 };
    let (exp, man) = (i32::from(h >> 10 & 0x1F), f32::from(h & 0x3FF));
    sign * match exp {
        0 => man * 2f32.powi(-24),
        31 if man == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + man / 1024.0) * 2f32.powi(exp - 15),
    }
}

/// 입력 표본 흐름(f32)을 `out`(f32 네이티브 바이트)에 쓴다. `expand`면 입력은 회색(+알파)이고 R=G=B로 복제한다(알파는 끝).
pub(super) fn store_f32(
    mut vals: impl Iterator<Item = f32>,
    expand: bool,
    alpha: bool,
    out: &mut [u8],
) {
    let mut dst = out.as_chunks_mut::<4>().0.iter_mut();
    if !expand {
        for (d, v) in dst.zip(vals) {
            *d = v.to_ne_bytes();
        }
        return;
    }
    while let Some(l) = vals.next() {
        let a = alpha.then(|| vals.next()).flatten();
        for d in dst.by_ref().take(3) {
            *d = l.to_ne_bytes();
        }
        if alpha && let Some(d) = dst.next() {
            *d = a.unwrap_or(1.0).to_ne_bytes();
        }
    }
}

pub(super) struct JxrDecoder<'a> {
    view: JxrView<'a>,
    limits: DecodeLimits,
    layout: ChannelLayout,
    sample: Sample,
    color: ColorType,
    max_icc: u64,
    gray: bool,
    alpha: bool,
    /// 반정밀 파일: `F16` 비트로 받아 f32로 넓힌다.
    half: bool,
    /// 회색 부동소수: `Luma`(+알파)로 받아 RGB(+알파) f32로 복제한다.
    expand: bool,
}

impl<'a> JxrDecoder<'a> {
    pub(super) fn new(bytes: &'a [u8], limits: &Limits) -> Result<Self, ViewerError> {
        if len64(bytes.len()) > limits.max_file_bytes() {
            return Err(err(ErrorKind::TooLarge, "JPEG XR input too large"));
        }
        if declared_tiles(bytes).is_some_and(|t| t > TILES_MAX) {
            return Err(err(
                ErrorKind::TooLarge,
                "JPEG XR tile count exceeds the limit",
            ));
        }
        let view = JxrView::parse(bytes).map_err(|e| map_err(&e))?;
        let info = view.info();
        let alpha = info.alpha_mode != AlphaMode::None;
        let unsupported = |w: &str| err(ErrorKind::UnsupportedFormat, w);
        let gray = match info.primary.color_format {
            ColorFormat::Luma => true,
            ColorFormat::Rgb | ColorFormat::Yuv(_) => false,
            _ => return Err(unsupported("JPEG XR color format")),
        };
        let half = info.primary.sample_format == SampleFormat::Float16;
        let float = half || info.primary.sample_format == SampleFormat::Float32;
        let sample = match info.primary.sample_format {
            SampleFormat::Unsigned { bits } if bits <= 8 => Sample::U8,
            SampleFormat::Unsigned { bits } if bits <= 16 => Sample::U16,
            SampleFormat::Float16 | SampleFormat::Float32 => Sample::F32,
            SampleFormat::FixedPoint { .. } if gray => Sample::U16,
            SampleFormat::FixedPoint { .. } => Sample::F32,
            _ => return Err(unsupported("JPEG XR sample format")),
        };
        let expand = gray && float;
        let layout = match (gray, alpha) {
            (true, false) => ChannelLayout::Luma,
            (true, true) => ChannelLayout::LumaAlpha,
            (false, false) => ChannelLayout::Rgb,
            (false, true) => ChannelLayout::Rgba,
        };
        Ok(Self {
            view,
            limits: decode_limits(bytes.len(), limits),
            layout,
            sample,
            color: color_type(gray && !expand, alpha, sample),
            max_icc: limits.max_icc_bytes(),
            gray,
            alpha,
            half,
            expand,
        })
    }

    fn pixel_format(&self) -> PixelFormat {
        match self.sample {
            Sample::U8 => PixelFormat::U8(self.layout),
            Sample::U16 => PixelFormat::U16(self.layout),
            Sample::F32 if self.half => PixelFormat::F16(self.layout),
            Sample::F32 => PixelFormat::F32(self.layout),
        }
    }

    /// 디코드되는 채널 수(회색 1 또는 색 3, 알파 +1)와 출력 채널 수(회색 부동소수는 RGB로 복제).
    fn channels(&self) -> (usize, usize) {
        let a = usize::from(self.alpha);
        let input = a + if self.gray { 1 } else { 3 };
        (input, if self.expand { 3 + a } else { input })
    }
}

fn exif_code(o: Orientation) -> u8 {
    match o {
        Orientation::Identity => 1,
        Orientation::MirrorHorizontal => 2,
        Orientation::Rotate180 => 3,
        Orientation::MirrorVertical => 4,
        Orientation::Transpose => 5,
        Orientation::Rotate90 => 6,
        Orientation::Transverse => 7,
        Orientation::Rotate270 => 8,
    }
}

impl JxrDecoder<'_> {
    /// 풀에서 디코드해 `buf`에 네이티브 바이트로 쓴다. 한도 초과·미지원은 그 종류로(`map_err`), 16비트·f32 임시 버퍼는 실패해도 abort하지 않는다.
    fn decode_samples(self, buf: &mut [u8]) -> Result<(), ViewerError> {
        let mut req = DecodeRequest::new(self.pixel_format());
        req.limits = self.limits;
        let mut dec = self.view.decoder();
        let fail = |e: JxrError| map_err(&e);
        match self.sample {
            Sample::U8 => {
                in_pool(|| dec.decode_into::<u8>(&req, buf)).map_err(fail)?;
            }
            Sample::U16 => {
                let mut tmp = try_zeroed::<u16>(buf.len() / 2)?;
                in_pool(|| dec.decode_into::<u16>(&req, &mut tmp)).map_err(fail)?;
                for (d, v) in buf.as_chunks_mut::<2>().0.iter_mut().zip(&tmp) {
                    *d = v.to_ne_bytes();
                }
            }
            Sample::F32 => {
                let (input, output) = self.channels();
                let n = (buf.len() / 4 / output).saturating_mul(input);
                if self.half {
                    let mut tmp = try_zeroed::<u16>(n)?;
                    in_pool(|| dec.decode_into::<u16>(&req, &mut tmp)).map_err(fail)?;
                    let vals = tmp.iter().map(|&b| half_to_f32(b));
                    store_f32(vals, self.expand, self.alpha, buf);
                } else {
                    let mut tmp = try_zeroed::<f32>(n)?;
                    in_pool(|| dec.decode_into::<f32>(&req, &mut tmp)).map_err(fail)?;
                    store_f32(tmp.iter().copied(), self.expand, self.alpha, buf);
                }
            }
        }
        Ok(())
    }
}

/// 풀에서(또는 그 자리에서) 클로저를 돈다.
fn in_pool<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    match pool() {
        Some(p) => p.install(f),
        None => f(),
    }
}

impl ImageDecoder for JxrDecoder<'_> {
    fn dimensions(&self) -> (u32, u32) {
        self.view.info().dimensions()
    }

    fn color_type(&self) -> ColorType {
        self.color
    }

    fn icc_profile(&mut self) -> ImageResult<Option<Vec<u8>>> {
        // 부동소수 경로는 톤 매핑 뒤 sRGB다(프로파일 무시).
        if self.sample == Sample::F32 {
            return Ok(None);
        }
        Ok(self
            .view
            .icc_profile()
            .filter(|p| len64(p.len()) <= self.max_icc)
            .map(<[u8]>::to_vec))
    }

    fn orientation(&mut self) -> ImageResult<image::metadata::Orientation> {
        Ok(image::metadata::Orientation::from_exif(exif_code(
            self.view.info().metadata.orientation,
        ))
        .unwrap_or(image::metadata::Orientation::NoTransforms))
    }

    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        self.decode_samples(buf).map_err(carry)
    }

    boxed_read_image!();
}
