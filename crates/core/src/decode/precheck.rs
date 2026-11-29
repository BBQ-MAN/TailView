//! 외부 크레이트(image·exr)가 머리를 읽기 전에 거는 머리 상한(HDR·EXR, D-133)과, 선언 크기 대비 입력 길이 선검사(D-134).
//! `plan`보다 앞서고, 모든 읽기는 `get`·checked 연산으로 입력 범위 안에서만 한다. 형식 판별은 `sniff.rs`.

use super::{Format, err, len64};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;

/// 타일 수·성분 수의 공용 상한(JPEG 2000 `SIZ`·JPEG XR 머리·크레이트 `DecodeLimits`가 같은 값을 쓴다).
pub(super) const TILES_MAX: u64 = 16_384;
pub(super) const COMPONENTS_MAX: u16 = 16;

/// 선언된 가로·세로가 0이 아니고 `Limits`(한 변·픽셀 수) 안인가. 컨테이너를 훑는 형식(JPEG 2000·AVIF)이 함께 쓴다. `what`은 오류 문구의 형식 이름.
pub(super) fn size_within(w: u64, h: u64, limits: &Limits, what: &str) -> Result<(), ViewerError> {
    if w == 0 || h == 0 {
        return Err(err(ErrorKind::Corrupt, format!("{what} zero size")));
    }
    let side = u64::from(limits.max_side());
    if w > side || h > side || w.saturating_mul(h) > limits.max_pixels() {
        return Err(err(
            ErrorKind::TooLarge,
            format!("{what} size exceeds the limit"),
        ));
    }
    Ok(())
}

// ---- HDR·EXR 머리 상한(D-133) ------------------------------------------------------------------

/// Radiance HDR 머리는 입력 앞 이만큼 안에 빈 줄로 끝나야 한다(정상 파일은 수백 바이트).
const HDR_HEADER_MAX: usize = 64 * 1024;
/// 머리 끝 뒤의 해상도 줄이 이 길이 안에 끝나야 한다(`-Y 65535 +X 65535`는 17바이트).
const HDR_RES_LINE_MAX: usize = 256;

/// HDR 머리 검사. `image`의 HDR 디코더는 머리 줄을 줄마다 `Vec`에 쌓아 파일의 30배 넘게 쓸 수 있어, 읽기 전에 막는다.
/// 입력이 `HDR_HEADER_MAX`보다 짧게 끝났으면 잘린 파일일 뿐이라 통과시킨다(크레이트가 짧은 입력으로 실패한다).
/// 상한까지 읽었는데 머리가 안 끝났으면 `Corrupt`.
pub(super) fn hdr_header_ok(b: &[u8]) -> Result<(), ViewerError> {
    let head = b.get(..HDR_HEADER_MAX).unwrap_or(b);
    let Some(end) = head.windows(2).position(|w| w == b"\n\n") else {
        return if b.len() >= HDR_HEADER_MAX {
            Err(err(ErrorKind::Corrupt, "HDR header too long"))
        } else {
            Ok(())
        };
    };
    let rest = b.get(end.saturating_add(2)..).unwrap_or_default();
    let line = rest.get(..HDR_RES_LINE_MAX);
    if line.is_some_and(|l| !l.contains(&b'\n')) {
        return Err(err(ErrorKind::Corrupt, "HDR resolution line too long"));
    }
    Ok(())
}

/// EXR 머리 구역 합계 상한(정상 파일은 수 KiB).
const EXR_SECTION_MAX: usize = 256 * 1024;
const EXR_HEADERS_MAX: usize = 8;
const EXR_ATTRS_MAX: usize = 512;
const EXR_CHANNELS_MAX: usize = 16;
const EXR_TILE_SIDE_MAX: u32 = 4096;
/// 압축 블록(스캔라인 묶음·타일) 하나의 풀린 바이트 상한. 크레이트는 블록마다 이만큼을 `vec![0; n]`로 잡는다.
const EXR_BLOCK_MAX: u64 = 64 << 20;
const EXR_TILES_MAX: u64 = 1 << 20;

/// 훑기를 멈춘 이유: 입력이 먼저 끝났거나, 규칙 위반.
enum Stop {
    End,
    Bad(ViewerError),
}

impl From<ViewerError> for Stop {
    fn from(e: ViewerError) -> Self {
        Self::Bad(e)
    }
}

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Stop> {
        let end = self.pos.checked_add(n).ok_or(Stop::End)?;
        let s = self.b.get(self.pos..end).ok_or(Stop::End)?;
        self.pos = end;
        Ok(s)
    }

    /// NUL로 끝나는 문자열(NUL은 먹고 돌려주지 않는다).
    fn cstr(&mut self) -> Result<&'a [u8], Stop> {
        let rest = self.b.get(self.pos..).ok_or(Stop::End)?;
        let n = rest.iter().position(|&c| c == 0).ok_or(Stop::End)?;
        self.pos = self.pos.saturating_add(n).saturating_add(1);
        rest.get(..n).ok_or(Stop::End)
    }

    fn i32(&mut self) -> Result<i32, Stop> {
        i32_at(self.take(4)?, 0).ok_or(Stop::End)
    }
}

fn i32_at(s: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(
        s.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// 머리 하나에서 모은 값.
#[derive(Default)]
struct Head {
    /// 자료 창의 가로·세로.
    window: Option<(u64, u64)>,
    /// 채널 한 줄(픽셀)의 바이트 합.
    px_bytes: Option<u64>,
    compression: u8,
    tile: Option<(u32, u32)>,
}

/// 압축 방식별 한 블록의 스캔라인 수. 모르는 번호는 가장 큰 값(DWAB 256).
fn lines_per_block(compression: u8) -> u64 {
    match compression {
        0..=2 => 1,
        3 | 5 => 16,
        4 | 6..=8 => 32,
        _ => 256,
    }
}

fn parse_attr(h: &mut Head, name: &[u8], val: &[u8], max_side: u32) -> Result<(), Stop> {
    match name {
        b"dataWindow" => {
            let g = |i| i32_at(val, i).map(i64::from);
            let (Some(x0), Some(y0), Some(x1), Some(y1)) = (g(0), g(4), g(8), g(12)) else {
                return Err(err(ErrorKind::Corrupt, "EXR dataWindow").into());
            };
            // i64로 계산한다(i32 극단값의 차도 넘치지 않는다).
            let (w, hh) = (x1 - x0 + 1, y1 - y0 + 1);
            if w < 1 || hh < 1 {
                return Err(err(ErrorKind::Corrupt, "EXR empty dataWindow").into());
            }
            if w > i64::from(max_side) || hh > i64::from(max_side) {
                return Err(err(ErrorKind::TooLarge, "EXR dataWindow exceeds side limit").into());
            }
            let (Ok(w), Ok(hh)) = (u64::try_from(w), u64::try_from(hh)) else {
                return Err(err(ErrorKind::Corrupt, "EXR dataWindow").into());
            };
            h.window = Some((w, hh));
        }
        b"channels" => {
            let mut r = Reader { b: val, pos: 0 };
            let (mut count, mut bytes) = (0usize, 0u64);
            let corrupt = |_| Stop::Bad(err(ErrorKind::Corrupt, "EXR channel list"));
            while !r.cstr().map_err(corrupt)?.is_empty() {
                count += 1;
                if count > EXR_CHANNELS_MAX {
                    return Err(err(ErrorKind::Corrupt, "EXR too many channels").into());
                }
                let rec = r.take(16).map_err(corrupt)?; // 형식 4, 선형 1, 예약 3, 샘플 간격 4+4
                bytes += if i32_at(rec, 0) == Some(1) { 2 } else { 4 };
            }
            h.px_bytes = Some(bytes);
        }
        b"compression" => h.compression = val.first().copied().unwrap_or(0),
        b"tiles" => {
            let at = |i| i32_at(val, i).and_then(|v| u32::try_from(v).ok());
            let (Some(x), Some(y)) = (at(0), at(4)) else {
                return Err(err(ErrorKind::Corrupt, "EXR tiles").into());
            };
            if x == 0 || y == 0 {
                return Err(err(ErrorKind::Corrupt, "EXR empty tile").into());
            }
            if x > EXR_TILE_SIDE_MAX || y > EXR_TILE_SIDE_MAX {
                return Err(err(ErrorKind::TooLarge, "EXR tile exceeds limit").into());
            }
            h.tile = Some((x, y));
        }
        _ => {}
    }
    Ok(())
}

/// 머리 하나가 끝났을 때: 블록 한 개의 풀린 바이트와 타일 수를 상한과 비교한다.
fn check_blocks(h: &Head) -> Result<(), ViewerError> {
    let (Some((w, ht)), Some(px)) = (h.window, h.px_bytes) else {
        return Ok(()); // 필수 속성이 없는 머리는 크레이트가 거부한다
    };
    let too_big = || err(ErrorKind::TooLarge, "EXR block exceeds limit");
    // w·ht ≤ 65,535, 줄 수 ≤ 256, px ≤ 64라 곱이 넘치지 않는다.
    let (block, tiles) = match h.tile {
        Some((tx, ty)) => (
            u64::from(tx) * u64::from(ty) * px,
            w.div_ceil(u64::from(tx)) * ht.div_ceil(u64::from(ty)),
        ),
        None => (w * lines_per_block(h.compression) * px, 0),
    };
    if block > EXR_BLOCK_MAX || tiles > EXR_TILES_MAX {
        return Err(too_big());
    }
    Ok(())
}

fn walk(r: &mut Reader, max_side: u32) -> Result<(), Stop> {
    let [_, _, _, _, version, flags, _, _] =
        <[u8; 8]>::try_from(r.take(8)?).map_err(|_| Stop::End)?;
    if version != 2 {
        return Err(err(ErrorKind::Corrupt, "EXR version").into());
    }
    let multipart = flags & 0x10 != 0; // 버전 칸의 12번 비트
    let (mut headers, mut attrs) = (0usize, 0usize);
    loop {
        if multipart && r.b.get(r.pos) == Some(&0) {
            return Ok(()); // 멀티파트는 빈 머리로 끝난다
        }
        headers += 1;
        if headers > EXR_HEADERS_MAX {
            return Err(err(ErrorKind::Corrupt, "EXR too many headers").into());
        }
        let mut head = Head::default();
        loop {
            let name = r.cstr()?;
            if name.is_empty() {
                break;
            }
            attrs += 1;
            if attrs > EXR_ATTRS_MAX {
                return Err(err(ErrorKind::Corrupt, "EXR too many attributes").into());
            }
            r.cstr()?; // 속성 형식 이름
            let size = usize::try_from(r.i32()?)
                .map_err(|_| Stop::Bad(err(ErrorKind::Corrupt, "EXR attribute size")))?;
            let val = r.take(size)?;
            parse_attr(&mut head, name, val, max_side)?;
        }
        check_blocks(&head)?;
        if !multipart {
            return Ok(());
        }
    }
}

/// EXR 머리 목록을 크레이트에 넘기기 전에 훑는다(`exr`은 머리 개수·속성 개수에 상한이 없고, 압축 블록 버퍼를 자료 창
/// 너비로 잡아 1 KB 파일이 수십 GB를 요구할 수 있다).
/// 거부: 머리 구역 > 256 KiB, 머리 > 8개, 속성 합계 > 512개, 자료 창 한 변 > `max_side`, 채널 > 16개,
/// 타일 한 변 > 4096, 타일 수 > 2^20, 블록 하나의 풀린 바이트 > 64 MiB.
/// 입력이 구역 상한보다 짧게 끝났으면 잘린 파일이라 통과시킨다(그때까지 읽은 속성은 이미 검사했다).
pub(super) fn exr_headers_ok(b: &[u8], max_side: u32) -> Result<(), ViewerError> {
    let scan = b.get(..EXR_SECTION_MAX).unwrap_or(b);
    match walk(&mut Reader { b: scan, pos: 0 }, max_side) {
        Ok(()) => Ok(()),
        Err(Stop::Bad(e)) => Err(e),
        Err(Stop::End) if b.len() >= EXR_SECTION_MAX => {
            Err(err(ErrorKind::Corrupt, "EXR header section too long"))
        }
        Err(Stop::End) => Ok(()),
    }
}

// ---- 선언 크기 대비 입력 길이(D-134) -----------------------------------------------------------------

/// 입력(파일 전체)이 머리가 선언한 크기를 낼 수 있을 만큼 긴가. 가능한 최대 압축비로 계산한 하한만 본다.
/// 머리를 읽지 못하거나 모르는 형태면 `true`(디코더가 알아서 거부한다). 거짓이면 버퍼를 잡기 전에 거부한다.
pub(super) fn data_len_ok(format: Format, b: &[u8]) -> bool {
    match format {
        Format::Tga => tga_len_ok(b),
        Format::Pnm => pnm_len_ok(b),
        Format::Qoi => qoi_len_ok(b),
        Format::Hdr => hdr_len_ok(b),
        _ => None,
    }
    .unwrap_or(true)
}

fn tga_len_ok(b: &[u8]) -> Option<bool> {
    let h = b.get(..18)?;
    let at = |i: usize| h.get(i).copied().map(u64::from);
    let le16 = |i: usize| Some(at(i)? | at(i + 1)? << 8);
    let (id_len, cmap_type, image_type) = (at(0)?, at(1)?, at(2)?);
    let (cmap_len, entry_bits) = (le16(5)?, at(7)?);
    let (w, ht, depth) = (le16(12)?, le16(14)?, at(16)?);
    let (px, bpp) = (w * ht, depth.div_ceil(8));
    let cmap = if cmap_type == 1 {
        cmap_len * entry_bits.div_ceil(8)
    } else {
        0
    };
    let data = match image_type {
        1..=3 => px * bpp,
        // RLE: 패킷 하나(머리 1바이트 + 픽셀 1개)가 최대 128픽셀.
        9..=11 => px.div_ceil(128) * (1 + bpp),
        _ => return None,
    };
    Some(len64(b.len()) >= 18 + id_len + cmap + data)
}

/// 다음 머리 토큰(공백으로 구분, `#`부터 줄 끝은 주석). 토큰 뒤 공백 한 칸까지 먹는다.
fn pnm_token<'a>(b: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    loop {
        match *b.get(*pos)? {
            b'#' => {
                let rest = b.get(*pos..)?;
                *pos += rest.iter().position(|&c| c == b'\n')? + 1;
            }
            c if c.is_ascii_whitespace() || c == 0x0b => *pos += 1,
            _ => break,
        }
    }
    let rest = b.get(*pos..)?;
    let n = rest
        .iter()
        .position(|&c| c.is_ascii_whitespace() || c == 0x0b)?;
    let tok = rest.get(..n)?;
    *pos += n + 1;
    Some(tok)
}

fn pnm_num(b: &[u8], pos: &mut usize) -> Option<u64> {
    std::str::from_utf8(pnm_token(b, pos)?).ok()?.parse().ok()
}

fn pnm_len_ok(b: &[u8]) -> Option<bool> {
    let (need, head_len) = if *b.get(1)? == b'7' {
        pam_need(b)?
    } else {
        pnm_need(b)?
    };
    Some(len64(b.get(head_len..)?.len()) >= need)
}

/// P1~P6: 래스터 최소 바이트와 래스터 시작 위치.
fn pnm_need(b: &[u8]) -> Option<(u64, usize)> {
    let kind = *b.get(1)?;
    let mut pos = 2usize;
    let (w, ht) = (pnm_num(b, &mut pos)?, pnm_num(b, &mut pos)?);
    let px = w.saturating_mul(ht);
    let maxval = if matches!(kind, b'1' | b'4') {
        1
    } else {
        pnm_num(b, &mut pos)?
    };
    let wide = if maxval < 256 { 1 } else { 2 };
    let need = match kind {
        // 글자 하나가 표본 하나(구분 공백은 세지 않는 하한).
        b'1' | b'2' => px,
        b'3' => px.saturating_mul(3),
        b'4' => w.div_ceil(8).saturating_mul(ht),
        b'5' => px.saturating_mul(wide),
        b'6' => px.saturating_mul(3).saturating_mul(wide),
        _ => return None,
    };
    Some((need, pos))
}

/// P7(PAM): `키 값` 줄들이 `ENDHDR`로 끝난다.
fn pam_need(b: &[u8]) -> Option<(u64, usize)> {
    let (mut pos, mut w, mut ht, mut depth, mut maxval) = (3usize, None, None, None, None);
    loop {
        let rest = b.get(pos..)?;
        let nl = rest.iter().position(|&c| c == b'\n')?;
        let line = std::str::from_utf8(rest.get(..nl)?).ok()?;
        pos += nl + 1;
        let mut it = line.split_ascii_whitespace();
        let (key, val) = (it.next(), it.next().and_then(|v| v.parse::<u64>().ok()));
        match key {
            Some("ENDHDR") => break,
            Some("WIDTH") => w = val,
            Some("HEIGHT") => ht = val,
            Some("DEPTH") => depth = val,
            Some("MAXVAL") => maxval = val,
            _ => {}
        }
    }
    let wide = if maxval? < 256 { 1 } else { 2 };
    let need = w?
        .saturating_mul(ht?)
        .saturating_mul(depth?)
        .saturating_mul(wide);
    Some((need, pos))
}

fn qoi_len_ok(b: &[u8]) -> Option<bool> {
    let be = |i: usize| -> Option<u64> {
        Some(u64::from(u32::from_be_bytes(
            b.get(i..i + 4)?.try_into().ok()?,
        )))
    };
    let px = be(4)? * be(8)?;
    // QOI_OP_RUN 한 바이트가 최대 62픽셀이다.
    Some(len64(b.get(14..).unwrap_or_default().len()) >= px.div_ceil(62))
}

fn hdr_len_ok(b: &[u8]) -> Option<bool> {
    let head = b.get(..HDR_HEADER_MAX).unwrap_or(b);
    let end = head.windows(2).position(|w| w == b"\n\n")? + 2;
    let rest = b.get(end..)?;
    let nl = rest.iter().position(|&c| c == b'\n')?;
    let res = std::str::from_utf8(rest.get(..nl)?).ok()?;
    let nums: Vec<u64> = res
        .split_ascii_whitespace()
        .filter_map(|t| t.parse().ok())
        .collect();
    // 스캔라인 수는 두 수 중 하나(`-Y h +X w`는 h, 회전형은 w). 줄마다 첫 4바이트(rgbe 한 개)는 반드시 있다.
    let lines = *nums.iter().min()?;
    let data = len64(rest.get(nl + 1..).unwrap_or_default().len());
    (nums.len() == 2).then_some(data >= lines.saturating_mul(4))
}
