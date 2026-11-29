//! JPEG 2000(J2K 코드스트림·JP2 컨테이너) 연결(M9b·D-138). 디코드는 `hayro-jpeg2000`(8비트 출력: 16비트도 8비트로 줄어든다, D-118).
//! 크레이트가 머리를 읽기 **전에** 이 파일이 JP2 박스·SIZ 마커를 훑어 상한을 건다:
//! - 박스: 최상위 ≤ 1024개, `jp2h` 안 ≤ 64개, `jp2c` 앞에 와야 하는 박스는 입력 안에 있어야 한다. `colr`의 ICC가 `max_icc_bytes`를 넘으면
//!   거부한다(크레이트가 박스를 통째로 복사하므로 건너뛸 수 없다). `pclr` 항목 ≤ 1024.
//! - SIZ: 한 변·픽셀 수(`Limits`), 성분 수 ≤ 16, 비트 깊이 1~16, 성분 부표본화 없음(1:1만), 타일 수 ≤ 16,384.
//!   모두 u64로 계산한다. 크레이트는 크기를 신뢰해 성분 버퍼(성분당 f32)를 잡는다: 그 크기는 `plan`이 `scratch_bytes`로 예약한다.
//! - COD·COC(주 머리와 **타일 파트 머리의 재정의 포함**): 크레이트는 정밀 구역·코드블록·계층 구조를 데이터를 읽기 전에 만들고 입력 크기와
//!   무관하다(102바이트 파일이 수 GiB, abort). 선언한 분해 수·정밀 구역 지수·코드블록 크기·계층 수로 구조 바이트를 어림해(`structure_bytes`)
//!   `max_inflight_bytes`의 1/4을 넘으면 거부하고, 통과한 값은 `scratch_bytes`에 더해 예약한다(D-148).
//!
//! 인덱싱은 모두 `get`·검사 연산이다.

use super::bmff::box_head;
use super::bytes::{be16, be32};
use super::err;
use super::precheck::{COMPONENTS_MAX, TILES_MAX};
use super::sniff::{SOC_SIZ, is_jp2};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use hayro_jpeg2000::{DecodeError, DecodeSettings, FormatError, MarkerError, ValidationError};

const TOP_BOXES_MAX: usize = 1024;
const JP2H_BOXES_MAX: usize = 64;
const PALETTE_ENTRIES_MAX: u16 = 1024;
/// 코드스트림 머리·타일 파트 머리를 훑을 때의 상한(마커 세그먼트·타일 파트).
const HEADER_MARKERS_MAX: usize = 1024;
const TILE_PART_MARKERS_MAX: usize = 64;
const TILE_PARTS_MAX: u64 = TILES_MAX * 4;
const STYLE_SEGMENTS_MAX: usize = 4096;
const LEVELS_MAX: u8 = 32;
/// 구조 어림 계수(보안 리뷰 H1의 실측 1024² 1계층 230 MiB·32계층 974 MiB에서 거꾸로 맞췄고, 어림은 실측의 수 배로 넉넉하다).
const PRECINCT_BYTES: u64 = 256;
const CODE_BLOCK_BYTES: u64 = 192;
const CODE_BLOCK_LAYER_BYTES: u64 = 24;

/// 코드스트림 앞(SIZ까지)과 JP2 머리 박스를 검사한다. 통과해도 크레이트가 실패할 수 있다(내용 검사는 크레이트 몫).
pub(super) fn precheck(b: &[u8], limits: &Limits) -> Result<(), ViewerError> {
    let corrupt = |w: &str| err(ErrorKind::Corrupt, w);
    let codestream = if is_jp2(b) {
        let mut pos = 0usize;
        let mut found = None;
        for _ in 0..TOP_BOXES_MAX {
            let Some(h) = box_head(b, pos) else {
                break;
            };
            match &h.kind {
                b"jp2c" => {
                    found = b.get(h.start..h.end.min(b.len()));
                    break;
                }
                b"jp2h" => {
                    let inside = b
                        .get(h.start..h.end)
                        .ok_or_else(|| corrupt("JP2 header box beyond the input"))?;
                    jp2h_ok(inside, limits)?;
                }
                _ => {}
            }
            if h.end > b.len() {
                break; // 그 밖의 박스가 입력을 넘으면 코드스트림이 없다
            }
            pos = h.end;
        }
        found.ok_or_else(|| corrupt("JP2 codestream box not found"))?
    } else {
        b
    };
    siz_ok(codestream, limits)?;
    if structure_bytes(codestream)? > limits.max_inflight_bytes() / 4 {
        return Err(err(
            ErrorKind::TooLarge,
            "JPEG 2000 precinct/code-block structure exceeds the limit",
        ));
    }
    Ok(())
}

/// `jp2h` 안의 박스: `colr` ICC 크기, `pclr` 항목 수, `ihdr` 크기.
fn jp2h_ok(b: &[u8], limits: &Limits) -> Result<(), ViewerError> {
    let mut pos = 0usize;
    for _ in 0..JP2H_BOXES_MAX {
        let Some(h) = box_head(b, pos) else {
            return Ok(());
        };
        let body = b
            .get(h.start..h.end)
            .ok_or_else(|| err(ErrorKind::Corrupt, "JP2 sub-box beyond its parent"))?;
        match &h.kind {
            b"colr" => {
                // METH 2(제한 ICC)·3(임의 ICC)의 프로파일은 3바이트 머리 뒤다.
                if matches!(body.first(), Some(2 | 3))
                    && u64::try_from(body.len().saturating_sub(3)).unwrap_or(u64::MAX)
                        > limits.max_icc_bytes()
                {
                    return Err(err(
                        ErrorKind::TooLarge,
                        "JP2 ICC profile exceeds the limit",
                    ));
                }
            }
            b"pclr" => {
                if be16(body, 0).is_none_or(|n| n > PALETTE_ENTRIES_MAX) {
                    return Err(err(ErrorKind::Corrupt, "JP2 palette entry count"));
                }
            }
            b"ihdr" => {
                let (Some(h), Some(w)) = (be32(body, 0), be32(body, 4)) else {
                    return Err(err(ErrorKind::Corrupt, "JP2 ihdr"));
                };
                size_ok(u64::from(w), u64::from(h), limits)?;
            }
            _ => {}
        }
        pos = h.end;
    }
    Ok(())
}

fn size_ok(w: u64, h: u64, limits: &Limits) -> Result<(), ViewerError> {
    if w == 0 || h == 0 {
        return Err(err(ErrorKind::Corrupt, "JPEG 2000 zero size"));
    }
    let side = u64::from(limits.max_side());
    if w > side || h > side || w.saturating_mul(h) > limits.max_pixels() {
        return Err(err(ErrorKind::TooLarge, "JPEG 2000 size exceeds the limit"));
    }
    Ok(())
}

/// SIZ 마커(코드스트림의 첫 마커)의 선언 값을 검사한다.
fn siz_ok(cs: &[u8], limits: &Limits) -> Result<(), ViewerError> {
    let corrupt = |w: &str| err(ErrorKind::Corrupt, w);
    if !cs.starts_with(&SOC_SIZ) {
        return Err(corrupt("JPEG 2000 codestream must start with SOC and SIZ"));
    }
    // SIZ: Lsiz(2) Rsiz(2) Xsiz Ysiz XOsiz YOsiz XTsiz YTsiz XTOsiz YTOsiz (각 4) Csiz(2) 성분(각 3). 마커 코드 뒤 2바이트부터.
    let g = |at: usize| be32(cs, 4 + at).map(u64::from);
    let (
        Some(lsiz),
        Some(x),
        Some(y),
        Some(xo),
        Some(yo),
        Some(xt),
        Some(yt),
        Some(xto),
        Some(yto),
        Some(csiz),
    ) = (
        be16(cs, 4),
        g(4),
        g(8),
        g(12),
        g(16),
        g(20),
        g(24),
        g(28),
        g(32),
        be16(cs, 40),
    )
    else {
        return Err(corrupt("JPEG 2000 SIZ truncated"));
    };
    if csiz == 0 || csiz > COMPONENTS_MAX {
        return Err(corrupt("JPEG 2000 component count"));
    }
    if u64::from(lsiz) != 38 + 3 * u64::from(csiz) {
        return Err(corrupt("JPEG 2000 SIZ length"));
    }
    if x <= xo || y <= yo {
        return Err(corrupt("JPEG 2000 image area"));
    }
    size_ok(x - xo, y - yo, limits)?;
    if xt == 0 || yt == 0 || xto > xo || yto > yo || xto + xt <= xo || yto + yt <= yo {
        return Err(corrupt("JPEG 2000 tile grid"));
    }
    let tiles = (x - xto)
        .div_ceil(xt)
        .saturating_mul((y - yto).div_ceil(yt));
    if tiles > TILES_MAX {
        return Err(err(
            ErrorKind::TooLarge,
            "JPEG 2000 tile count exceeds the limit",
        ));
    }
    siz_components_ok(cs, usize::from(csiz))
}

/// SIZ의 성분 항목(Ssiz·XRsiz·YRsiz) `count`개: 비트 깊이 1~16, 부표본화 없음(1:1만).
fn siz_components_ok(cs: &[u8], count: usize) -> Result<(), ViewerError> {
    for i in 0..count {
        let at = 42 + 3 * i;
        let (Some(&ssiz), Some(&xr), Some(&yr)) = (cs.get(at), cs.get(at + 1), cs.get(at + 2))
        else {
            return Err(err(
                ErrorKind::Corrupt,
                "JPEG 2000 SIZ components truncated",
            ));
        };
        if !(1..=16).contains(&((ssiz & 0x7F) + 1)) {
            return Err(err(ErrorKind::UnsupportedFormat, "JPEG 2000 bit depth"));
        }
        if xr != 1 || yr != 1 {
            return Err(err(
                ErrorKind::UnsupportedFormat,
                "JPEG 2000 component subsampling",
            ));
        }
    }
    Ok(())
}

/// 마커 세그먼트(마커 코드 + 길이 칸부터 본문)를 `at`에서 읽는다.
fn segment(cs: &[u8], at: usize) -> Option<(u16, &[u8])> {
    let marker = be16(cs, at)?;
    let body_at = at.checked_add(2)?;
    let len = usize::from(be16(cs, body_at)?);
    Some((marker, cs.get(body_at..body_at.checked_add(len)?)?))
}

/// 주 머리와 모든 타일 파트 머리의 COD(0xFF52)·COC(0xFF53) 세그먼트(타일 파트 머리의 재정의가 주 머리 검사를 우회하지 못하게).
fn style_segments(cs: &[u8]) -> Result<Vec<(u16, &[u8])>, ViewerError> {
    let mut out = Vec::new();
    let mut pos = 2usize; // SOC 뒤
    for _ in 0..HEADER_MARKERS_MAX {
        let Some((m, body)) = segment(cs, pos) else {
            return Ok(out);
        };
        if m == 0xFF90 {
            break; // SOT: 타일 파트 시작
        }
        if matches!(m, 0xFF52 | 0xFF53) {
            out.push((m, body));
        }
        pos = pos.saturating_add(2).saturating_add(body.len());
    }
    let mut tp = pos;
    for _ in 0..TILE_PARTS_MAX {
        // SOT: 마커(2) Lsot(2) Isot(2) Psot(4) TPsot(1) TNsot(1) 뒤에 머리 마커들, SOD(0xFF93)에서 끝.
        if be16(cs, tp) != Some(0xFF90) {
            break;
        }
        let psot = be32(cs, tp.saturating_add(6)).unwrap_or(0);
        let mut at = tp.saturating_add(12);
        for _ in 0..TILE_PART_MARKERS_MAX {
            if be16(cs, at) == Some(0xFF93) {
                break;
            }
            let Some((m, body)) = segment(cs, at) else {
                break;
            };
            if matches!(m, 0xFF52 | 0xFF53) {
                out.push((m, body));
            }
            at = at.saturating_add(2).saturating_add(body.len());
        }
        if out.len() > STYLE_SEGMENTS_MAX {
            return Err(err(
                ErrorKind::TooLarge,
                "JPEG 2000 coding style overrides exceed the limit",
            ));
        }
        if psot < 14 {
            break; // 0 = 마지막 타일 파트(끝까지)
        }
        tp = tp.saturating_add(usize::try_from(psot).unwrap_or(usize::MAX));
    }
    Ok(out)
}

/// 코딩 스타일 하나(COD·COC의 SPcod 이하)가 타일 하나·성분 하나에 만드는 구조 바이트의 어림.
fn style_bytes(
    sp: &[u8],
    precincts: bool,
    layers: u64,
    (tw, th): (u64, u64),
) -> Result<u64, ViewerError> {
    let corrupt = || err(ErrorKind::Corrupt, "JPEG 2000 coding style");
    let levels = *sp.first().ok_or_else(corrupt)?;
    let xcb = u32::from(*sp.get(1).ok_or_else(corrupt)?) + 2;
    let ycb = u32::from(*sp.get(2).ok_or_else(corrupt)?) + 2;
    if levels > LEVELS_MAX || xcb > 10 || ycb > 10 || xcb + ycb > 12 {
        return Err(corrupt());
    }
    let mut total = 0u64;
    for r in 0..=levels {
        let shift = u32::from(levels - r);
        let (wr, hr) = (
            tw.div_ceil(1 << shift).max(1),
            th.div_ceil(1 << shift).max(1),
        );
        let (px, py) = if precincts {
            let b = *sp.get(5 + usize::from(r)).ok_or_else(corrupt)?;
            (u32::from(b & 0xF), u32::from(b >> 4))
        } else {
            (15, 15)
        };
        // 해상도 0은 정밀 구역 그대로, 그 위는 부대역이라 한 비트 작다.
        let (bx, by) = if r == 0 {
            (px, py)
        } else {
            (px.saturating_sub(1), py.saturating_sub(1))
        };
        let (cx, cy) = (xcb.min(bx), ycb.min(by));
        let (wb, hb) = if r == 0 {
            (wr, hr)
        } else {
            (wr.div_ceil(2), hr.div_ceil(2))
        };
        let bands = if r == 0 { 1u64 } else { 3 };
        let (npx, npy) = (wr.div_ceil(1 << px).max(1), hr.div_ceil(1 << py).max(1));
        // 정밀 구역 경계가 코드블록을 쪼개므로 (블록 수 + 정밀 구역 수) 곱으로 넉넉하게 어림한다.
        let blocks = bands
            .saturating_mul(wb.div_ceil(1 << cx).saturating_add(npx))
            .saturating_mul(hb.div_ceil(1 << cy).saturating_add(npy));
        total = total
            .saturating_add(npx.saturating_mul(npy).saturating_mul(PRECINCT_BYTES))
            .saturating_add(
                blocks.saturating_mul(CODE_BLOCK_BYTES + CODE_BLOCK_LAYER_BYTES * layers),
            );
    }
    Ok(total)
}

/// 크레이트가 코드스트림 선언(COD·COC, 타일 파트 머리 재정의 포함)으로 데이터를 읽기 전에 만드는 정밀 구역·코드블록·계층 구조의 바이트를
/// 어림한다(가장 큰 스타일이 모든 성분·모든 타일에 적용된다고 본다). `siz_ok`를 통과한 코드스트림에만 부른다.
fn structure_bytes(cs: &[u8]) -> Result<u64, ViewerError> {
    let g = |at: usize| be32(cs, 4 + at).map(u64::from);
    let (Some(x), Some(y), Some(xt), Some(yt), Some(xto), Some(yto), Some(csiz)) =
        (g(4), g(8), g(20), g(24), g(28), g(32), be16(cs, 40))
    else {
        return Ok(0);
    };
    let tiles = x
        .saturating_sub(xto)
        .div_ceil(xt.max(1))
        .saturating_mul(y.saturating_sub(yto).div_ceil(yt.max(1)));
    let tile = (xt.min(x), yt.min(y));
    let segs = style_segments(cs)?;
    let layers = segs
        .iter()
        .filter(|(m, _)| *m == 0xFF52)
        .filter_map(|(_, b)| be16(b, 4))
        .max()
        .map_or(1, u64::from);
    if layers > 32 {
        return Err(err(ErrorKind::Corrupt, "JPEG 2000 layer count"));
    }
    let mut worst = 0u64;
    for (m, b) in &segs {
        // COD: Lcod(2) Scod(1) SGcod(4) SPcod…  COC: Lcoc(2) Ccoc(1, 성분 ≤ 16) Scoc(1) SPcoc…
        let (scod, sp) = if *m == 0xFF52 {
            (b.get(2), b.get(7..))
        } else {
            (b.get(3), b.get(4..))
        };
        let (Some(&scod), Some(sp)) = (scod, sp) else {
            return Err(err(ErrorKind::Corrupt, "JPEG 2000 coding style segment"));
        };
        worst = worst.max(style_bytes(sp, scod & 1 == 1, layers.max(1), tile)?);
    }
    Ok(worst.saturating_mul(tiles).saturating_mul(u64::from(csiz)))
}

/// 예약용: 크레이트가 성분마다 잡는 f32 평면·타일 계수의 바이트(성분·픽셀당 8 B, 회색은 10 B: 실측 1.08~1.09배, JP2에 `cdef`(채널 정의)
/// 박스가 있으면 크레이트가 성분을 복제해 정렬하므로 11 B, D-143 정정)에 정밀 구역·코드블록 구조 어림(`structure_bytes`)을 더한다.
/// 머리를 못 읽으면 보수적으로 성분 4개·11 B.
pub(super) fn scratch_bytes(b: &[u8], w: u32, h: u32) -> u64 {
    let cs = codestream(b).unwrap_or_default();
    let comps = u64::from(be16(cs, 40).unwrap_or(4)).max(1);
    let per = match (has_cdef(b), comps) {
        (true, _) => 11,
        (false, 1) => 10,
        (false, _) => 8,
    };
    u64::from(w)
        .saturating_mul(u64::from(h))
        .saturating_mul(comps)
        .saturating_mul(per)
        .saturating_add(structure_bytes(cs).unwrap_or(0))
}

/// JP2의 첫 코드스트림 박스 내용(맨 코드스트림이면 입력 전체).
fn codestream(b: &[u8]) -> Option<&[u8]> {
    if !is_jp2(b) {
        return Some(b);
    }
    let mut pos = 0usize;
    for _ in 0..TOP_BOXES_MAX {
        let h = box_head(b, pos)?;
        if &h.kind == b"jp2c" {
            return b.get(h.start..h.end.min(b.len()));
        }
        pos = h.end;
    }
    None
}

/// `jp2h` 안에 `cdef` 박스가 있는가.
fn has_cdef(b: &[u8]) -> bool {
    let mut pos = 0usize;
    for _ in 0..TOP_BOXES_MAX {
        let Some(h) = box_head(b, pos) else {
            return false;
        };
        if &h.kind == b"jp2h" {
            let mut at = 0usize;
            let Some(inside) = b.get(h.start..h.end) else {
                return false;
            };
            for _ in 0..JP2H_BOXES_MAX {
                let Some(s) = box_head(inside, at) else {
                    return false;
                };
                if &s.kind == b"cdef" {
                    return true;
                }
                at = s.end;
            }
            return false;
        }
        if &h.kind == b"jp2c" || !is_jp2(b) {
            return false;
        }
        pos = h.end;
    }
    false
}

/// 크레이트의 머리 파서. 상한 검사(`precheck`)를 통과한 입력에만 부른다.
pub(super) fn open<'a>(
    bytes: &'a [u8],
    limits: &Limits,
) -> Result<hayro_jpeg2000::Image<'a>, ViewerError> {
    precheck(bytes, limits)?;
    hayro_jpeg2000::Image::new(bytes, &DecodeSettings::default()).map_err(map_err)
}

fn map_err(e: DecodeError) -> ViewerError {
    let kind = match e {
        DecodeError::Format(FormatError::Unsupported)
        | DecodeError::Marker(MarkerError::Unsupported) => ErrorKind::UnsupportedFormat,
        DecodeError::Validation(ValidationError::ImageTooLarge) => ErrorKind::TooLarge,
        _ => ErrorKind::Corrupt,
    };
    ViewerError::new(kind, format!("JPEG 2000: {e}"))
}
