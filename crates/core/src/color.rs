//! 색 관리(M11 B): 디코드한 8비트 RGBA를 ICC 프로파일에서 sRGB(또는 사용자가 지정한 모니터 프로파일)로 바꾼다.
//!
//! 변환 지점(D-165): **디코드 작업 스레드 안, CPU**. 결과 `PixelBuffer`가 캐시·텍스처·섬네일·복사·저장의 같은 픽셀이라
//! 셰이더는 그대로다. 순서는 "16비트·HDR → 8비트(톤 매핑 포함) → ICC"다(HDR 전달 함수 PQ·HLG는 ICC를 무시하고 기존 톤 매핑
//! 그대로, 이월). 보수적으로 동작한다: 못 하는 입력(CMYK·Lab 등)·깨진·악의적 ICC·변환 실패는 **오류가 아니라 원본 픽셀
//! 그대로**이고(패닉도 잡는다), 취소만 오류로 끝난다.
//!
//! sRGB 판별(건너뛰기): 프로파일 이름이 아니라 **값**으로 본다. 프로파일을 목적지로 실제 변환하는 실행기를 만들어 고정 표본
//! (각 채널 {0, 64, 128, 192, 255}의 125색, 회색은 0~255 17단계)을 통과시키고, 모든 채널이 ±1 안이면 "사실상 같다"고
//! 보고 픽셀을 건드리지 않는다(스마트폰·카메라의 sRGB 프로파일이 대부분 여기에 든다). ICC가 없는 이미지는 모드가
//! `Srgb`일 때 이 모듈이 아무 일도 하지 않는다(비용 0).

use crate::cancel::CancelToken;
use crate::error::ViewerError;
use crate::pixels::{PixelBuffer, PixelFormat, Transfer};
use moxcms::{
    CmsError, ColorProfile, DataColorSpace, Layout, ParsingOptions, ProfileClass, TransformOptions,
};
use std::borrow::Cow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

/// 한 번에 변환하는 띠의 바이트(임시 메모리 상한: 띠 하나 + 변환 표).
const BAND_BYTES: usize = 1 << 20;
/// 프로파일 해석 상한(`max_icc_bytes` 4 MiB와 같다). 3D LUT 크기는 RGB 모니터 프로파일에 충분한 만큼만.
const MAX_PROFILE_BYTES: usize = 4 << 20;
const MAX_CLUT_BYTES: usize = 2_000_000;
/// 모니터 프로파일 파일 크기 상한(`max_icc_bytes`와 같다).
pub const MAX_DISPLAY_PROFILE_BYTES: u64 = 4 << 20;

/// ICC가 있는 이미지를 어디로 바꿔 보일지.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorMode {
    /// 바꾸지 않는다(픽셀 값을 sRGB로 가정).
    Off,
    /// sRGB로 바꾼다(기본).
    #[default]
    Srgb,
    /// 모니터 색공간(사용자가 지정한 ICC 파일)으로 바꾼다. 프로파일이 없거나 못 쓰면 `Srgb`와 같다.
    Display,
}

impl ColorMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Srgb => "srgb",
            Self::Display => "display",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Self::Off),
            "srgb" => Some(Self::Srgb),
            "display" => Some(Self::Display),
            _ => None,
        }
    }
}

/// 디코드가 따르는 색 정책(`DecodeOptions::color`).
#[derive(Clone, Debug, Default)]
pub struct ColorPolicy {
    pub mode: ColorMode,
    /// `Display` 모드의 목적지 프로파일 바이트(`load_display_profile`이 검증한 것).
    pub display: Option<Arc<[u8]>>,
}

/// 변환 결과(시험·관찰용).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    /// 픽셀을 바꿨다.
    Converted,
    /// 프로파일이 목적지와 사실상 같아 그대로 뒀다.
    SameAsTarget,
    /// 하지 않았다(모드 꺼짐·ICC 없음·미지원·실패·HDR).
    Skipped,
}

fn parse_profile(bytes: &[u8]) -> Option<ColorProfile> {
    let opts = ParsingOptions {
        max_profile_size: MAX_PROFILE_BYTES,
        max_allowed_clut_size: MAX_CLUT_BYTES,
        ..ParsingOptions::default()
    };
    if bytes.len() > MAX_PROFILE_BYTES {
        return None;
    }
    // 외부 크레이트 패닉은 "변환 안 함"으로 끝낸다(안전망).
    catch_unwind(AssertUnwindSafe(|| {
        ColorProfile::new_from_slice_with_options(bytes, opts).ok()
    }))
    .ok()
    .flatten()
}

/// 입력 프로파일로 쓸 수 있는가: RGB·회색의 장치·색공간 종류만.
fn usable_source(p: &ColorProfile) -> bool {
    matches!(p.color_space, DataColorSpace::Rgb | DataColorSpace::Gray)
        && matches!(
            p.profile_class,
            ProfileClass::DisplayDevice
                | ProfileClass::InputDevice
                | ProfileClass::OutputDevice
                | ProfileClass::ColorSpace
        )
}

type Exec = Arc<moxcms::Transform8BitExecutor>;

fn make(src: &ColorProfile, dst: &ColorProfile) -> Result<(Exec, Layout, Layout), CmsError> {
    let (sl, dl) = match src.color_space {
        DataColorSpace::Gray => (Layout::Gray, Layout::Rgb),
        _ => (Layout::Rgba, Layout::Rgba),
    };
    let exec = src.create_transform_8bit(sl, dst, dl, TransformOptions::default())?;
    Ok((exec, sl, dl))
}

/// 고정 표본(RGBA 또는 Gray)을 통과시켜 사실상 항등인가.
fn is_identity(exec: &Exec, gray: bool) -> bool {
    let levels = [0u8, 64, 128, 192, 255];
    if gray {
        let src: Vec<u8> = (0..=255u8).step_by(17).collect();
        let mut out = vec![0u8; src.len() * 3];
        if exec.transform(&src, &mut out).is_err() {
            return false;
        }
        let (rgb, _) = out.as_chunks::<3>();
        return src
            .iter()
            .zip(rgb)
            .all(|(g, c)| c.iter().all(|v| v.abs_diff(*g) <= 1));
    }
    let mut src = Vec::new();
    for r in levels {
        for g in levels {
            for b in levels {
                src.extend_from_slice(&[r, g, b, 255]);
            }
        }
    }
    let mut out = vec![0u8; src.len()];
    if exec.transform(&src, &mut out).is_err() {
        return false;
    }
    let (a4, _) = src.as_chunks::<4>();
    let (b4, _) = out.as_chunks::<4>();
    a4.iter()
        .zip(b4)
        .all(|(a, b)| a.iter().zip(b).take(3).all(|(x, y)| x.abs_diff(*y) <= 1))
}

/// 띠 단위로 변환해 `px`를 덮어쓴다. 취소하면 `Err`, 변환 실패는 `Ok(false)`(그때까지 바뀐 띠는 되돌리지 못하므로
/// 실행기를 만든 직후 표본으로 한 번 시험해 실패를 미리 걸러 둔다).
fn run(
    px: &mut [u8],
    width: usize,
    exec: &Exec,
    gray: bool,
    cancel: &CancelToken,
) -> Result<bool, ViewerError> {
    let row = width.saturating_mul(4).max(4);
    let rows_per_band = (BAND_BYTES / row).max(1);
    let band_len = rows_per_band.saturating_mul(row);
    let mut out = vec![0u8; if gray { band_len / 4 * 3 } else { band_len }];
    let mut gray_in = if gray {
        vec![0u8; band_len / 4]
    } else {
        Vec::new()
    };
    for band in px.chunks_mut(band_len) {
        cancel.check()?;
        let n = band.len() / 4;
        if gray {
            let (Some(g), Some(o)) = (gray_in.get_mut(..n), out.get_mut(..n * 3)) else {
                return Ok(false);
            };
            let (b4, _) = band.as_chunks_mut::<4>();
            for (dst, p) in g.iter_mut().zip(b4.iter()) {
                *dst = p[0];
            }
            if exec.transform(g, o).is_err() {
                return Ok(false);
            }
            let (o3, _) = o.as_chunks::<3>();
            for (p, c) in b4.iter_mut().zip(o3) {
                // 알파(네 번째)는 그대로
                p[..3].copy_from_slice(c);
            }
        } else {
            let Some(o) = out.get_mut(..band.len()) else {
                return Ok(false);
            };
            if exec.transform(band, o).is_err() {
                return Ok(false);
            }
            band.copy_from_slice(o);
        }
    }
    Ok(true)
}

/// 디코드 결과의 8비트 RGBA(`buf`)를 정책에 따라 바꾼다. `icc`는 이미지에 박힌 프로파일, `channels`는 원본 채널 수
/// (1·2 = 회색: Gray 프로파일은 회색 원본에만 쓴다), `transfer`가 SDR sRGB가 아니면(HDR)
/// 아무것도 하지 않는다. 오류는 취소뿐이다.
pub fn to_target(
    buf: &mut PixelBuffer,
    icc: Option<&[u8]>,
    channels: usize,
    transfer: Transfer,
    policy: &ColorPolicy,
    cancel: &CancelToken,
) -> Result<Applied, ViewerError> {
    if policy.mode == ColorMode::Off
        || transfer != Transfer::Srgb
        || buf.format != PixelFormat::Rgba8
    {
        return Ok(Applied::Skipped);
    }
    let display = display_profile(policy);
    // 모니터 프로파일이 없으면 ICC 없는 이미지는 할 일이 없다(비용 0).
    if icc.is_none() && display.is_none() {
        return Ok(Applied::Skipped);
    }
    cancel.check()?;
    let Some(plan) = plan_for(icc, channels, display) else {
        return Ok(Applied::Skipped);
    };
    let Some((exec, gray)) = plan else {
        return Ok(Applied::SameAsTarget);
    };
    let width = usize::try_from(buf.width).unwrap_or(0);
    if width == 0 || !buf.bytes.len().is_multiple_of(4) {
        return Ok(Applied::Skipped);
    }
    // 변환 중 패닉(외부 크레이트)은 그 이미지만 "바꾸지 않음"이지만, 띠가 이미 바뀐 뒤 패닉이면 일부만 바뀐 채 남을 수
    // 있다. 그래서 표본 시험(`plan_for`)에서 같은 실행기로 먼저 한 번 돌려 본 뒤에만 여기까지 온다.
    let ran = catch_unwind(AssertUnwindSafe(|| {
        run(&mut buf.bytes, width, &exec, gray, cancel)
    }));
    match ran {
        Ok(Ok(true)) => Ok(Applied::Converted),
        Ok(Ok(false)) | Err(_) => Ok(Applied::Skipped),
        Ok(Err(e)) => Err(e),
    }
}

/// 변환 계획: `None` = 하지 않음, `Some(None)` = 사실상 같음, `Some(Some((실행기, 회색 여부)))`.
type Plan = Option<Option<(Exec, bool)>>;

fn plan_for(icc: Option<&[u8]>, channels: usize, display: Option<ColorProfile>) -> Plan {
    // 못 쓰는 입력 프로파일(CMYK·Lab·깨짐, Gray인데 컬러 원본)은 sRGB로 본다(ICC 없는 이미지와 같게).
    // 모니터 프로파일이 없으면 sRGB→sRGB라 할 일이 없다.
    let usable = icc
        .and_then(parse_profile)
        .filter(|p| usable_source(p) && (p.color_space != DataColorSpace::Gray || channels <= 2));
    let src = match (usable, &display) {
        (Some(p), _) => p,
        (None, Some(_)) => ColorProfile::new_srgb(),
        (None, None) => return None,
    };
    let dst = display.unwrap_or_else(ColorProfile::new_srgb);
    let built = catch_unwind(AssertUnwindSafe(|| {
        let (exec, _, _) = make(&src, &dst).ok()?;
        let gray = src.color_space == DataColorSpace::Gray;
        Some((exec, gray))
    }))
    .ok()
    .flatten()?;
    let (exec, gray) = built;
    let same = catch_unwind(AssertUnwindSafe(|| is_identity(&exec, gray))).ok()?;
    Some(if same { None } else { Some((exec, gray)) })
}

/// 모니터 프로파일: `Display` 모드이고 해석되는 RGB 프로파일일 때만(아니면 `Srgb`와 같다).
fn display_profile(policy: &ColorPolicy) -> Option<ColorProfile> {
    (policy.mode == ColorMode::Display)
        .then(|| policy.display.as_deref().and_then(parse_profile))
        .flatten()
        .filter(|p| p.color_space == DataColorSpace::Rgb && usable_source(p))
}

impl ColorPolicy {
    /// `Display` 모드이고 모니터 프로파일을 쓸 수 있는가(못 쓰면 `Srgb`와 같다).
    pub fn display_active(&self) -> bool {
        display_profile(self).is_some()
    }
}

/// 내보내기용(D-197): 모니터 색공간 RGBA8을 sRGB로 되돌린다. 순수 함수다: 입력을 바꾸지 않고, 바꿀 것이 없거나
/// (모드가 `Display`가 아님·프로파일 없음·못 씀·sRGB와 사실상 같음·모양이 이상함) 변환이 실패하면 **원본을 그대로 빌려 준다**.
/// 오류는 취소뿐이고 그때도 입력은 그대로다. 모니터 색 영역이 sRGB보다 넓으면 밖의 색은 sRGB 가장자리로 잘린다(한계).
pub fn display_to_srgb<'a>(
    px: &'a [u8],
    width: u32,
    policy: &ColorPolicy,
    cancel: &CancelToken,
) -> Result<Cow<'a, [u8]>, ViewerError> {
    through_display(px, width, policy, false, cancel)
}

/// 섬네일 표시용(D-197): sRGB RGBA8을 모니터 색공간으로 바꾼다. 규칙은 `display_to_srgb`와 같다.
pub fn srgb_to_display<'a>(
    px: &'a [u8],
    width: u32,
    policy: &ColorPolicy,
    cancel: &CancelToken,
) -> Result<Cow<'a, [u8]>, ViewerError> {
    through_display(px, width, policy, true, cancel)
}

fn through_display<'a>(
    px: &'a [u8],
    width: u32,
    policy: &ColorPolicy,
    to_display: bool,
    cancel: &CancelToken,
) -> Result<Cow<'a, [u8]>, ViewerError> {
    let keep = Ok(Cow::Borrowed(px));
    let width = usize::try_from(width).unwrap_or(0);
    if width == 0 || px.is_empty() || !px.len().is_multiple_of(4) {
        return keep;
    }
    let Some(display) = display_profile(policy) else {
        return keep;
    };
    cancel.check()?;
    let srgb = ColorProfile::new_srgb();
    let (from, to) = if to_display {
        (&srgb, &display)
    } else {
        (&display, &srgb)
    };
    // 실행기를 만들고 표본으로 항등인지 본다. 외부 크레이트 패닉은 "바꾸지 않음"이다.
    let exec = catch_unwind(AssertUnwindSafe(|| {
        let (exec, _, _) = make(from, to).ok()?;
        (!is_identity(&exec, false)).then_some(exec)
    }))
    .ok()
    .flatten();
    let Some(exec) = exec else {
        return keep;
    };
    // 새 버퍼에 쓰고 끝까지 성공했을 때만 돌려준다: 취소·실패가 어느 시점에 와도 입력은 원본 그대로다.
    let mut out = Vec::new();
    if out.try_reserve_exact(px.len()).is_err() {
        return keep;
    }
    out.resize(px.len(), 0);
    let row = width.saturating_mul(4).max(4);
    let band_len = (BAND_BYTES / row).max(1).saturating_mul(row);
    let done = catch_unwind(AssertUnwindSafe(|| -> Result<bool, ViewerError> {
        for (src, dst) in px.chunks(band_len).zip(out.chunks_mut(band_len)) {
            cancel.check()?;
            if exec.transform(src, dst).is_err() {
                return Ok(false);
            }
        }
        Ok(true)
    }));
    match done {
        Ok(Ok(true)) => Ok(Cow::Owned(out)),
        Ok(Ok(false)) | Err(_) => keep,
        Ok(Err(e)) => Err(e),
    }
}

/// 사용자가 지정한 모니터 프로파일(ICC 파일)을 읽고 검증한다. 일반 파일·크기 상한·RGB 출력 프로파일·sRGB에서 변환 가능
/// 이어야 하고, 하나라도 어긋나면 `None`(호출자는 sRGB로 간다). 경로는 오류 문구에 싣지 않는다.
pub fn load_display_profile(path: &Path) -> Option<Arc<[u8]>> {
    use std::io::Read;
    // 열기 전에 확인: FIFO·장치를 열면 UI 스레드가 막힌다(열린 뒤 한 번 더 본다).
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_DISPLAY_PROFILE_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_DISPLAY_PROFILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_DISPLAY_PROFILE_BYTES {
        return None;
    }
    validate_display_profile(&bytes).then(|| Arc::from(bytes))
}

/// 모니터 프로파일로 쓸 수 있는 바이트인가.
pub fn validate_display_profile(bytes: &[u8]) -> bool {
    let Some(p) = parse_profile(bytes) else {
        return false;
    };
    p.color_space == DataColorSpace::Rgb
        && usable_source(&p)
        && catch_unwind(AssertUnwindSafe(|| {
            make(&ColorProfile::new_srgb(), &p).is_ok()
        }))
        .unwrap_or(false)
}

/// 창이 놓인 모니터의 ICC 프로파일을 OS에서 알려 주는 공급자(M11 I2 자리, D-168). 구현은 `platform` 크레이트(macOS
/// `CGDisplayCopyColorSpace`·Windows `GetICMProfile`: 둘 다 FFI·unsafe라 코어 금지, 실기기 필요)가 맡고 이번엔 구현하지
/// 않았다(이월). 돌려준 바이트는 쓰기 전에 `validate_display_profile`로 검증해야 한다.
pub trait DisplayProfileSource: Send + Sync {
    fn current_profile(&self) -> Option<Vec<u8>>;
}

#[cfg(test)]
mod color_tests;
