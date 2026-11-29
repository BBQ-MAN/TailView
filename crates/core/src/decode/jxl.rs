//! JPEG XL 연결(M9b·D-138). 디코드는 `jxl-oxide`(+`moxcms`로 색 변환). 첫 프레임만 쓴다(애니메이션 JXL도 정지 첫 장으로 열고,
//! 안내는 하지 않는다: 첫 키프레임을 읽으면 나머지 입력은 더 먹이지 않는다).
//! 안전 규칙:
//! - 컨테이너는 **우리가** 푼다: `jxlc`/`jxlp` 박스 내용만 모아 맨 코드스트림으로 크레이트에 먹인다. `brob`(brotli)·Exif·xml·알 수 없는 박스는
//!   크레이트가 상한 없이 풀어 모으므로(압축 폭탄) 아예 넘기지 않는다(D-145).
//! - 첫 키프레임의 **앞** 프레임 수(키프레임이 아직 없으면 적재된 수)가 `FRAMES_MAX`를 넘으면 거부한다(참조 사슬 렌더 재귀가 스택을
//!   넘긴다, D-146). 모든 프레임이 키프레임인 애니메이션은 몇 장이든 열린다(D-170). 그리는 프레임(첫 키프레임까지)에 스플라인이 켜져
//!   있으면 `UnsupportedFormat`(선 길이만큼 샘플 벡터가 추적기 밖에서 커진다, D-147).
//! - 디코드 **전에** `ImageHeader`(코드스트림 첫 비트들: `SizeHeader`·메타데이터)를 읽어 `Limits`로 크기·내장 ICC 크기를 검사한다
//!   (`precheck`). 컨테이너는 `jxlc`/`jxlp` 박스의 조각을 모두 모아 `precheck`에 준다(`jxlp`가 여럿이면 복사본을 하나 만든다: 예약 밖, D-150).
//!   머리를 못 읽으면 거부한다.
//! - 스레드: 디코드는 우리 작업 스레드 안에서 돈다(`JxlThreadPool::none()`): rayon 전역 풀을 쓰지 않는다(D-139).
//! - 메모리: jxl-oxide의 `AllocTracker`에 `max_inflight_bytes` 상한을 건다(내부 격자 할당이 그 이상이면 오류). 예약량은 `info_of`.
//! - 오류: 이 모듈 안은 `ViewerError`로 끝까지 가고, `read_image` 경계에서 `carry`로 한 번만 `image` 오류에 싣는다(D-150).
//! - 방향(orientation)은 jxl-oxide가 출력 스트림에서 적용하므로 `ImageDecoder::orientation`은 항상 `NoTransforms`다.
//! - 16비트 정수는 `Rgb16`, 부동소수·HDR 전달 함수(PQ·HLG)는 선형 sRGB 부동소수로 받아 우리 톤 매핑을 거친다(ICC 없음, 이미 sRGB).
//!   회색 부동소수는 16비트로 받아 1.0에서 잘린다(한계, D-139).

use super::bmff::box_head;
use super::sniff::{JXL_CODESTREAM, JXL_CONTAINER};
use super::{Sample, carry, color_type, err, try_zeroed};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use image::{ColorType, ImageDecoder, ImageResult};
use jxl_bitstream::Bitstream;
use jxl_oxide::color::{EnumColourEncoding, RenderingIntent};
use jxl_oxide::image::{BitDepth, ImageHeader};
use jxl_oxide::{AllocTracker, ImageStream, InitializeResult, JxlImage, JxlThreadPool};
use jxl_oxide_common::Bundle;
use std::borrow::Cow;

const FMT: &str = "JPEG XL";
/// 입력을 이만큼씩 먹이며 첫 키프레임이 나오면 멈춘다.
const FEED_CHUNK: usize = 256 * 1024;
/// 컨테이너에서 박스 머리를 이만큼까지 훑는다(건너뛰는 박스는 값이 싸다).
const BOXES_MAX: usize = 4096;
const EXTRA_CHANNELS_MAX: usize = 16;
/// 첫 키프레임 앞에 있어도 되는 프레임 수(정상 파일의 LF·참조 프레임은 한 자리 수). 넘으면 거부(D-146).
const FRAMES_MAX: usize = 32;
const SRGB_CICP: [u8; 4] = [1, 13, 0, 1];

/// 컨테이너의 코드스트림 조각(`jxlc` 전체, `jxlp`의 4바이트 순번 뒤)을 순서대로 돌려준다. 그 밖의 박스는 건너뛴다(내용을 읽지 않는다).
/// 맨 코드스트림이면 입력 전체 하나. 머리가 잘린 박스에서 끝나면 거기까지 모은 것만 돌려준다(머리 64 KiB `probe`).
fn codestream_ranges(b: &[u8]) -> Vec<&[u8]> {
    if !b.starts_with(&JXL_CONTAINER) {
        return vec![b];
    }
    let mut out = Vec::new();
    let mut pos = 0usize;
    for _ in 0..BOXES_MAX {
        let Some(h) = box_head(b, pos) else { break };
        let end = h.end.min(b.len());
        let body = match &h.kind {
            b"jxlc" => b.get(h.start..end),
            b"jxlp" => b.get(h.start.saturating_add(4)..end),
            _ => None,
        };
        if let Some(x) = body.filter(|x| !x.is_empty()) {
            out.push(x);
        }
        if h.end >= b.len() {
            break;
        }
        pos = h.end;
    }
    out
}

/// 크레이트에 먹일 순수 코드스트림. 조각이 하나면 입력을 빌려 주고(복사 없음), 여럿이면(`jxlp` 분할) 이어 붙인다(상한: 진행 중 합계의 절반).
/// 이어 붙인 복사본은 `open`에서 생기고 예약(`plan`)이 그 뒤에 계산되므로 예약 밖이다(D-150: 파일 크기 이하, 디코드 내내 쥔다).
pub(super) fn codestream_of<'a>(
    b: &'a [u8],
    limits: &Limits,
) -> Result<Cow<'a, [u8]>, ViewerError> {
    let ranges = codestream_ranges(b);
    match ranges.as_slice() {
        [] => Err(err(ErrorKind::Corrupt, "JPEG XL codestream box not found")),
        [one] => Ok(Cow::Borrowed(one)),
        many => {
            let total = many.iter().map(|r| r.len()).sum::<usize>();
            let cap = usize::try_from(limits.max_inflight_bytes() / 2).unwrap_or(usize::MAX);
            if total > cap {
                return Err(err(
                    ErrorKind::TooLarge,
                    "JPEG XL codestream parts too large",
                ));
            }
            let mut v = Vec::new();
            v.try_reserve_exact(total)
                .map_err(|_| err(ErrorKind::OutOfMemory, "allocation failed"))?;
            for r in many {
                v.extend_from_slice(r);
            }
            Ok(Cow::Owned(v))
        }
    }
}

/// 코드스트림 머리의 크기와 ICC 크기를 `Limits`로 검사한다(디코더에 입력을 먹이기 전). `ImageHeader`는 jxl-oxide가 쓰는 같은 파서다.
/// 내장 ICC는 jxl-oxide가 복원 크기(`output_size`, 최대 256 MiB)만큼 버퍼를 추적기 밖에서 먼저 잡으므로(`Vec::with_capacity`),
/// 부호화 크기와 **복원 크기 선언** 둘 다 `max_icc_bytes`를 넘으면 거부한다(D-145). 색 채널 밖 여분 채널은 16개까지만 받는다.
pub(super) fn precheck(cs: &[u8], limits: &Limits) -> Result<(), ViewerError> {
    let corrupt = || err(ErrorKind::Corrupt, "JPEG XL image header unreadable");
    if !cs.starts_with(&JXL_CODESTREAM) {
        return Err(corrupt()); // 파서는 서명 두 바이트도 읽는다
    }
    let mut bits = Bitstream::new(cs);
    let head = ImageHeader::parse(&mut bits, ()).map_err(|_| corrupt())?;
    let (w, h) = (u64::from(head.size.width), u64::from(head.size.height));
    let side = u64::from(limits.max_side());
    if w == 0 || h == 0 || w > side || h > side || w.saturating_mul(h) > limits.max_pixels() {
        return Err(err(ErrorKind::TooLarge, "JPEG XL size exceeds the limit"));
    }
    if head.metadata.ec_info.len() > EXTRA_CHANNELS_MAX {
        return Err(err(
            ErrorKind::UnsupportedFormat,
            "JPEG XL extra channel count",
        ));
    }
    if head.metadata.colour_encoding.want_icc() {
        let too_large = || err(ErrorKind::TooLarge, "JPEG XL ICC profile exceeds the limit");
        // 부호화 크기를 먼저 본다: `read_icc`는 그 크기만큼 버퍼를 늘린다.
        let enc = bits.clone().read_u64().map_err(|_| corrupt())?;
        if enc > limits.max_icc_bytes() {
            return Err(too_large());
        }
        let stream = jxl_color::icc::read_icc(&mut bits).map_err(|_| corrupt())?;
        // 복원 크기는 부호화 스트림의 첫 LEB128 값이다(`decode_icc`가 `with_capacity`로 쓴다).
        let mut out = 0u64;
        for (i, &byte) in stream.iter().take(10).enumerate() {
            out |= u64::from(byte & 0x7F)
                .checked_shl(u32::try_from(7 * i).unwrap_or(u32::MAX))
                .unwrap_or(0);
            if byte & 0x80 == 0 {
                break;
            }
        }
        if out > limits.max_icc_bytes() {
            return Err(too_large());
        }
    }
    Ok(())
}

/// 오류 종류로 분류한다(문자열이 아니라 `source()` 사슬의 `OutOfMemory` 형으로): 추적기 한도는 `OutOfMemory`, 나머지는 손상.
/// 한계(D-150): `jxl-frame`은 `try_reserve` 실패의 원인을 버리고 단위 변형 `Error::OutOfMemory`(`source()`가 `None`)로 바꾸고 그 열거형은
/// 이름으로 검사할 수 없으므로, 그 경로의 할당 실패는 `Corrupt`로 분류된다. 그래서 `TryReserveError` 검사는 두지 않는다(이 경로에서 참이 될 수 없다).
pub(super) fn map_err(e: &(dyn std::error::Error + 'static)) -> ViewerError {
    let oom = std::iter::successors(Some(e), |x| x.source())
        .take(16)
        .any(|x| x.is::<jxl_grid::OutOfMemory>());
    let kind = if oom {
        ErrorKind::OutOfMemory
    } else {
        ErrorKind::Corrupt
    };
    let text = e.to_string();
    ViewerError::new(
        kind,
        format!("{FMT}: {}", text.chars().take(160).collect::<String>()),
    )
}

/// 첫 프레임 머리가 노이즈를 켰는가(예약용). 이미지 머리·내장 ICC·바이트 맞춤 뒤가 프레임 머리다(`jxl-oxide`의 `try_init`과 같은 순서).
/// 미리보기 프레임이 있거나 머리를 못 읽으면(잘림·ICC 오류) `false`다: 노이즈를 놓치는 쪽의 한계(D-170).
fn first_frame_has_noise(cs: &[u8]) -> bool {
    let mut bits = Bitstream::new(cs);
    let Ok(head) = ImageHeader::parse(&mut bits, ()) else {
        return false;
    };
    if head.metadata.preview.is_some() {
        return false;
    }
    if head.metadata.colour_encoding.want_icc() && jxl_color::icc::read_icc(&mut bits).is_err() {
        return false;
    }
    bits.zero_pad_to_byte().is_ok()
        && jxl_oxide::FrameHeader::parse(&mut bits, &head).is_ok_and(|f| f.flags.noise())
}

/// 예약용 임시 바이트: 채널·픽셀당 9 B(부동소수 12 B, 평가 실측: RGBA 손실 노이즈 최고점이 8 B 계수의 1.004배였다). 회색 손실(XYB 부호화)은
/// jxl-oxide가 내부에서 색 3채널로 다뤄(실측 1.92배) 회색 채널 수를 3으로 센다. 머리를 못 읽으면 보수적으로 XYB로 본다.
/// 첫 프레임이 노이즈를 켰으면 픽셀당 8 B를 더한다(평가 실측: 4096×3072 RGB 손실 + 광자 노이즈가 예약의 1.19배, 초과분 약 6.4 B/px).
pub(super) fn scratch_bytes(file: &[u8], w: u32, h: u32, ct: ColorType) -> u64 {
    let first = codestream_ranges(file).first().copied();
    let xyb = first
        .and_then(|cs| ImageHeader::parse(&mut Bitstream::new(cs), ()).ok())
        .is_none_or(|head| head.metadata.xyb_encoded);
    let noise = first.is_some_and(first_frame_has_noise);
    let gray = matches!(
        ct,
        ColorType::L8 | ColorType::La8 | ColorType::L16 | ColorType::La16
    );
    let float = matches!(ct, ColorType::Rgb32F | ColorType::Rgba32F);
    let channels = u64::from(ct.channel_count()) + if gray && xyb { 2 } else { 0 };
    let pixels = u64::from(w).saturating_mul(u64::from(h));
    pixels
        .saturating_mul(channels)
        .saturating_mul(if float { 12 } else { 9 })
        .saturating_add(if noise { pixels.saturating_mul(8) } else { 0 })
}

/// 입력 `bytes[pos..]`에서 `want`바이트 조각을 `feed`(크레이트에 먹이는 호출)에 주고 소비한 바이트 수를 돌려준다. 소비가 0이면 다음에 더 큰
/// 조각을 주도록 `want`를 키운다. 입력이 끝났거나 끝까지 줬는데도 소비가 없으면 `truncated`(무한 루프 방지).
fn feed_step(
    feed: impl FnOnce(&[u8]) -> jxl_oxide::Result<usize>,
    bytes: &[u8],
    (pos, want): (usize, &mut usize),
    truncated: &str,
) -> Result<usize, ViewerError> {
    let end = pos.saturating_add(*want).min(bytes.len());
    let chunk = bytes.get(pos..end).unwrap_or_default();
    if chunk.is_empty() {
        return Err(err(ErrorKind::Corrupt, truncated));
    }
    let used = feed(chunk).map_err(|e| map_err(&*e))?;
    if used == 0 {
        if end >= bytes.len() {
            return Err(err(ErrorKind::Corrupt, truncated));
        }
        *want = want.saturating_mul(2);
    }
    Ok(used)
}

/// 이미지 머리가 끝날 때까지만 먹여 초기화된 `JxlImage`와 먹인 바이트 수를 돌려준다.
fn init_image(bytes: &[u8], limits: &Limits) -> Result<(JxlImage, usize), ViewerError> {
    let tracker = AllocTracker::with_limit(
        usize::try_from(limits.max_inflight_bytes()).unwrap_or(usize::MAX),
    );
    let mut uninit = JxlImage::builder()
        .pool(JxlThreadPool::none())
        .alloc_tracker(tracker)
        .build_uninit();
    let (mut pos, mut want) = (0usize, FEED_CHUNK);
    let truncated = "JPEG XL header truncated";
    loop {
        let used = feed_step(|c| uninit.feed_bytes(c), bytes, (pos, &mut want), truncated)?;
        if used == 0 {
            continue;
        }
        pos = pos.saturating_add(used);
        match uninit.try_init().map_err(|e| map_err(&*e))? {
            InitializeResult::Initialized(image) => return Ok((image, pos)),
            InitializeResult::NeedMoreData(u) => uninit = u,
        }
        if pos >= bytes.len() {
            return Err(err(ErrorKind::Corrupt, truncated));
        }
    }
}

/// 출력 표본 종류를 정하고 크레이트에 색 공간을 요청한다. CMYK는 sRGB로, 부동소수·HDR 전달 함수의 색 이미지는 선형 sRGB 부동소수로 받아
/// 우리가 톤 매핑한다(회색 부동소수는 16비트로 받아 1.0에서 잘린다: 한계, D-139).
fn request_output(image: &mut JxlImage) -> Sample {
    let meta = &image.image_header().metadata;
    let bits = meta.bit_depth.bits_per_sample();
    let float = matches!(meta.bit_depth, BitDepth::FloatSample { .. }) || bits > 16;
    let to_f32 = (float || image.hdr_type().is_some()) && !image.pixel_format().is_grayscale();
    if to_f32 {
        image.request_color_encoding(EnumColourEncoding::srgb_linear(RenderingIntent::Relative));
        Sample::F32
    } else {
        if image.pixel_format().has_black() {
            image.request_color_encoding(EnumColourEncoding::srgb(RenderingIntent::Relative));
        }
        if bits > 8 { Sample::U16 } else { Sample::U8 }
    }
}

pub(super) struct JxlDecoder<'a> {
    image: JxlImage,
    /// 크레이트에 먹이는 순수 코드스트림(컨테이너의 다른 박스는 없다).
    cs: Cow<'a, [u8]>,
    bytes_fed: usize,
    sample: Sample,
    gray: bool,
    alpha: bool,
    /// 내장 색 공간의 ICC를 아직 안 돌려줬고 돌려줄 수 있는가(`icc_profile`이 처음 불릴 때 합성한다: `probe`는 부르지 않는다, D-150).
    want_icc: bool,
}

impl<'a> JxlDecoder<'a> {
    /// 머리를 읽는다(`precheck` 후 `ImageHeader`가 끝날 때까지만 먹인다). 첫 키프레임은 `JxlWithInput::read_image`가 이어서 먹인다.
    pub(super) fn new(file: &'a [u8], limits: &Limits) -> Result<Self, ViewerError> {
        let cs = codestream_of(file, limits)?;
        precheck(&cs, limits)?;
        let (mut image, bytes_fed) = init_image(&cs, limits)?;
        let sample = request_output(&mut image);
        let fmt = image.pixel_format();
        Ok(Self {
            cs,
            bytes_fed,
            sample,
            gray: fmt.is_grayscale(),
            alpha: fmt.has_alpha(),
            // 부동소수 경로는 이미 sRGB(선형)로 받아 ICC가 없다.
            want_icc: sample != Sample::F32,
            image,
        })
    }

    /// 그리기에 필요한 프레임의 수·스플라인을 본다(렌더 전). 참조 사슬이 길면 `render_frame`의 재귀가 스택을 넘기고(abort), 스플라인은
    /// 선 길이만큼 샘플 벡터를 추적기 밖에서 키운다. 둘 다 `catch_unwind`로 못 잡으므로 크레이트에 그리게 하기 전에 거부한다.
    /// `render_frame(0)`은 첫 키프레임과 그 **앞** 프레임만 그리므로(D-146 정정) 첫 키프레임이 적재돼 있으면 그 색인까지만 본다
    /// (모든 프레임이 키프레임인 애니메이션은 몇 장이든 통과). 아직 없으면 적재된 전부와 적재 중인 프레임 하나를 본다.
    fn check_frames(&self) -> Result<(), ViewerError> {
        let needed = self
            .image
            .frame_by_keyframe(0)
            .map_or_else(|| self.image.num_loaded_frames(), |f| f.index());
        if needed > FRAMES_MAX {
            return Err(err(
                ErrorKind::Corrupt,
                "JPEG XL: too many frames before the first keyframe",
            ));
        }
        if (0..=needed).any(|i| {
            self.image
                .frame(i)
                .is_some_and(|f| f.header().flags.splines())
        }) {
            return Err(err(
                ErrorKind::UnsupportedFormat,
                "JPEG XL splines are not supported",
            ));
        }
        Ok(())
    }

    /// 첫 키프레임이 나올 때까지 나머지 입력을 먹인다(조각마다 `check_frames`).
    fn load_first_frame(&mut self) -> Result<(), ViewerError> {
        let mut want = FEED_CHUNK;
        loop {
            self.check_frames()?;
            if self.image.num_loaded_keyframes() > 0 {
                return Ok(());
            }
            let used = feed_step(
                |c| self.image.feed_bytes(c),
                &self.cs,
                (self.bytes_fed, &mut want),
                "JPEG XL data truncated before the first frame",
            )?;
            self.bytes_fed = self.bytes_fed.saturating_add(used);
        }
    }
}

/// 코드스트림을 쥔 디코더(`read_image`가 첫 키프레임까지 입력을 먹인다).
pub(super) struct JxlWithInput<'a> {
    pub(super) dec: JxlDecoder<'a>,
    /// 머리만 읽은 `probe`이면 `read_image`를 부르지 않는다.
    pub(super) whole: bool,
}

/// 크레이트가 한 줄씩 써 주는 임시 줄 버퍼(표본 종류별).
enum RowBuf {
    U8(Vec<u8>),
    U16(Vec<u16>),
    F32(Vec<f32>),
}

impl RowBuf {
    fn new(sample: Sample, samples: usize) -> Result<Self, ViewerError> {
        Ok(match sample {
            Sample::U8 => Self::U8(try_zeroed(samples)?),
            Sample::U16 => Self::U16(try_zeroed(samples)?),
            Sample::F32 => Self::F32(try_zeroed(samples)?),
        })
    }

    /// 스트림의 다음 한 줄을 받아 네이티브 바이트로 `out`(줄 바이트 수와 같은 길이)에 쓴다.
    fn write_row(&mut self, stream: &mut ImageStream<'_>, out: &mut [u8]) {
        match self {
            Self::U8(r) => {
                stream.write_to_buffer(r);
                out.copy_from_slice(r);
            }
            Self::U16(r) => {
                stream.write_to_buffer(r);
                for (d, v) in out.as_chunks_mut::<2>().0.iter_mut().zip(r.iter()) {
                    *d = v.to_ne_bytes();
                }
            }
            Self::F32(r) => {
                stream.write_to_buffer(r);
                for (d, v) in out.as_chunks_mut::<4>().0.iter_mut().zip(r.iter()) {
                    *d = v.to_ne_bytes();
                }
            }
        }
    }
}

impl JxlWithInput<'_> {
    /// 첫 키프레임을 그려 `buf`에 쓴다. 오류는 `ViewerError` 그대로(경계 `read_image`가 한 번만 싣는다).
    fn render_first_frame(mut self, buf: &mut [u8]) -> Result<(), ViewerError> {
        if !self.whole {
            return Err(err(ErrorKind::Corrupt, "JPEG XL header-only decoder"));
        }
        self.dec.load_first_frame()?;
        let render = self.dec.image.render_frame(0).map_err(|e| map_err(&*e))?;
        let mut stream = render.stream();
        let size = || err(ErrorKind::Corrupt, "JPEG XL size");
        let dim = |v: u32| usize::try_from(v).map_err(|_| size());
        let (w, h, ch) = (
            dim(stream.width())?,
            dim(stream.height())?,
            dim(stream.channels())?,
        );
        let sample_bytes = match self.dec.sample {
            Sample::U8 => 1,
            Sample::U16 => 2,
            Sample::F32 => 4,
        };
        let row_samples = w.checked_mul(ch).ok_or_else(size)?;
        let row_bytes = row_samples.checked_mul(sample_bytes).ok_or_else(size)?;
        if row_bytes.checked_mul(h) != Some(buf.len()) {
            return Err(err(ErrorKind::Corrupt, "JPEG XL buffer size"));
        }
        let mut row = RowBuf::new(self.dec.sample, row_samples)?;
        for out in buf.chunks_exact_mut(row_bytes.max(1)) {
            row.write_row(&mut stream, out);
        }
        Ok(())
    }
}

impl ImageDecoder for JxlWithInput<'_> {
    fn dimensions(&self) -> (u32, u32) {
        (self.dec.image.width(), self.dec.image.height())
    }

    fn color_type(&self) -> ColorType {
        let d = &self.dec;
        color_type(d.gray, d.alpha, d.sample)
    }

    /// 이미 sRGB인 일반 이미지는 ICC를 주지 않는다(불필요한 색 변환 방지). 처음 부를 때 한 번만 합성한다.
    /// jxl-color의 ICC 합성은 XYB 색 공간·모르는 전달 함수에서 `todo!()`/`panic!()`한다(변이 퍼징으로 확인). 그 입력은 ICC 없이(sRGB로) 연다.
    /// `rendered_icc`·`rendered_cicp`는 `&self`만 쓴다(가변 내부 상태가 없어 패닉 뒤에도 `image`를 계속 써도 된다).
    fn icc_profile(&mut self) -> ImageResult<Option<Vec<u8>>> {
        if !std::mem::take(&mut self.dec.want_icc) {
            return Ok(None);
        }
        let image = &self.dec.image;
        Ok(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (image.rendered_cicp() != Some(SRGB_CICP)).then(|| image.rendered_icc())
        }))
        .unwrap_or(None))
    }

    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        self.render_first_frame(buf).map_err(carry)
    }

    boxed_read_image!();
}
