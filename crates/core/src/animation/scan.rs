//! 애니메이션 머리 훑기(threat-model S6). 픽셀을 풀지 않고 블록·청크 목록만 읽어 캔버스·프레임 수·프레임별
//! 지연·반복 횟수를 얻는다. 그래서 프레임 수·캔버스·프레임 크기 상한을 디코드 전에 검사하고, 정보 표시(프레임 수·총
//! 재생 시간)를 전부 풀지 않고도 낸다. 입력 범위 밖은 읽지 않는다(`get`·`checked_*`). 잘린 파일은 읽은 데까지만 센다.

use super::{AnimFormat, AnimInfo, Loops, MAX_CANVAS_PIXELS, MAX_FRAMES, fix_delay};
use crate::error::{ErrorKind, ViewerError};

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 13, 10, 26, 10];

fn too_large(why: &str) -> ViewerError {
    ViewerError::new(ErrorKind::TooLarge, why)
}

/// 앞에서부터 읽는 바이트 읽개. 모자라면 `None`(잘린 파일).
struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, p: 0 }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.p.checked_add(n)?;
        let s = self.b.get(self.p..end)?;
        self.p = end;
        Some(s)
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        self.take(n).map(drop)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }
    fn u16le(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32be(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }
    /// 길이가 앞서는 하위 블록들을 0 길이 블록까지 건너뛴다(GIF).
    fn skip_subblocks(&mut self) -> Option<()> {
        loop {
            match self.u8()? {
                0 => return Some(()),
                n => self.skip(usize::from(n))?,
            }
        }
    }
}

fn le24(b: &[u8]) -> u32 {
    b.iter()
        .enumerate()
        .fold(0, |acc, (i, &v)| acc | (u32::from(v) << (8 * i)))
}

/// 형식 서명으로 갈라 훑는다. 애니메이션이 아니거나 프레임이 하나뿐이면 `None`(정지 이미지 경로).
pub fn scan(bytes: &[u8]) -> Result<Option<AnimInfo>, ViewerError> {
    let info = if bytes.starts_with(b"GIF8") {
        scan_gif(bytes)?
    } else if bytes.starts_with(&PNG_SIGNATURE) {
        scan_apng(bytes)?
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        scan_webp(bytes)?
    } else if bytes.starts_with(b"PK\x03\x04") {
        super::ugoira::scan_ugoira(bytes)?
    } else {
        None
    };
    Ok(info.filter(|i| i.delays_ms.len() > 1))
}

/// 캔버스·프레임 공통 검사. 프레임 수 상한과 캔버스 상한은 여기서만 정한다.
pub(super) fn check_canvas(w: u32, h: u32) -> Result<bool, ViewerError> {
    if w == 0 || h == 0 {
        return Ok(false);
    }
    if u64::from(w) * u64::from(h) > MAX_CANVAS_PIXELS {
        return Err(too_large("animation canvas exceeds 64 MP"));
    }
    Ok(true)
}

fn push_frame(delays: &mut Vec<u32>, ms: u32) -> Result<(), ViewerError> {
    if delays.len() >= MAX_FRAMES as usize {
        return Err(too_large("animation frame count exceeds limit"));
    }
    delays.push(fix_delay(ms));
    Ok(())
}

// ---- GIF ---------------------------------------------------------------------------------------

fn scan_gif(b: &[u8]) -> Result<Option<AnimInfo>, ViewerError> {
    let mut r = Rd::new(b);
    let head = (|| {
        r.skip(6)?;
        let (w, h) = (u32::from(r.u16le()?), u32::from(r.u16le()?));
        let packed = r.u8()?;
        r.skip(2)?;
        if packed & 0x80 != 0 {
            r.skip(3usize << ((packed & 7) + 1))?;
        }
        Some((w, h))
    })();
    let Some((w, h)) = head else { return Ok(None) };
    if !check_canvas(w, h)? {
        return Ok(None);
    }
    let (mut delays, mut loops, mut delay_cs) = (Vec::new(), Loops::Times(1), 0u32);
    // 오류는 `?`로 곧장 나가고, 잘림은 `None`으로 훑기를 끝낸다.
    let mut walk = || -> Result<Option<()>, ViewerError> {
        loop {
            let Some(tag) = r.u8() else { return Ok(None) };
            let step: Option<()> = match tag {
                0x21 => (|| {
                    let label = r.u8()?;
                    let n = usize::from(r.u8()?);
                    let data = r.take(n)?;
                    match (label, data) {
                        // 그래픽 제어: [플래그, 지연(1/100초) 2바이트, 투명 색]
                        (0xF9, [_, lo, hi, ..]) => {
                            delay_cs = u32::from(u16::from_le_bytes([*lo, *hi]));
                            r.skip_subblocks()
                        }
                        (0xFF, id) if id == b"NETSCAPE2.0" || id == b"ANIMEXTS1.0" => {
                            let len = usize::from(r.u8()?);
                            if let [1, lo, hi, ..] = r.take(len)? {
                                loops = match u16::from_le_bytes([*lo, *hi]) {
                                    0 => Loops::Infinite,
                                    n => Loops::Times(u32::from(n) + 1),
                                };
                            }
                            r.skip_subblocks()
                        }
                        _ => r.skip_subblocks(),
                    }
                })(),
                0x2C => {
                    let fr = (|| {
                        r.skip(4)?;
                        let (fw, fh) = (u32::from(r.u16le()?), u32::from(r.u16le()?));
                        let packed = r.u8()?;
                        if packed & 0x80 != 0 {
                            r.skip(3usize << ((packed & 7) + 1))?;
                        }
                        r.skip(1)?;
                        r.skip_subblocks()?;
                        Some((fw, fh))
                    })();
                    // 프레임 크기를 읽었으면(잘리지 않았으면) 검사하고 센다.
                    if let Some((fw, fh)) = fr {
                        if fw > w || fh > h {
                            return Err(too_large("gif frame is larger than the canvas"));
                        }
                        push_frame(&mut delays, delay_cs.saturating_mul(10))?;
                        delay_cs = 0;
                    }
                    fr.map(drop)
                }
                0x3B => return Ok(Some(())),
                _ => None, // 알 수 없는 바이트: 여기서 끝
            };
            if step.is_none() {
                return Ok(None);
            }
        }
    };
    walk()?;
    Ok(Some(AnimInfo {
        format: AnimFormat::Gif,
        width: w,
        height: h,
        delays_ms: delays,
        loops,
    }))
}

// ---- APNG --------------------------------------------------------------------------------------

fn scan_apng(b: &[u8]) -> Result<Option<AnimInfo>, ViewerError> {
    let mut r = Rd::new(b);
    if r.skip(PNG_SIGNATURE.len()).is_none() {
        return Ok(None);
    }
    let (mut canvas, mut plays, mut declared) = ((0u32, 0u32), None, None);
    let mut delays = Vec::new();
    while let Some(len) = r.u32be() {
        let Some(kind) = r.take(4) else { break };
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        match kind {
            b"IHDR" | b"acTL" | b"fcTL" => {
                let Some(d) = r.take(len) else { break };
                let be = |i: usize| -> u32 {
                    d.get(i..i + 4)
                        .and_then(|s| <[u8; 4]>::try_from(s).ok())
                        .map_or(0, u32::from_be_bytes)
                };
                let be16 = |i: usize| -> u32 {
                    d.get(i..i + 2)
                        .and_then(|s| <[u8; 2]>::try_from(s).ok())
                        .map_or(0, |s| u32::from(u16::from_be_bytes(s)))
                };
                match kind {
                    b"IHDR" => {
                        canvas = (be(0), be(4));
                        if !check_canvas(canvas.0, canvas.1)? {
                            return Ok(None);
                        }
                    }
                    b"acTL" => {
                        if be(0) > MAX_FRAMES {
                            return Err(too_large("animation frame count exceeds limit"));
                        }
                        declared = Some(be(0));
                        plays = Some(be(4));
                    }
                    _ => {
                        let (fw, fh, fx, fy) = (be(4), be(8), be(12), be(16));
                        if fw > canvas.0 || fh > canvas.1 {
                            return Err(too_large("apng frame is larger than the canvas"));
                        }
                        if fx.saturating_add(fw) > canvas.0 || fy.saturating_add(fh) > canvas.1 {
                            return Err(ViewerError::new(
                                ErrorKind::Corrupt,
                                "apng frame outside the canvas",
                            ));
                        }
                        let den = match be16(22) {
                            0 => 100,
                            d => d,
                        };
                        let ms = u64::from(be16(20)) * 1000 / u64::from(den);
                        push_frame(&mut delays, u32::try_from(ms).unwrap_or(u32::MAX))?;
                    }
                }
                if r.skip(4).is_none() {
                    break;
                }
            }
            b"IEND" => break,
            _ => {
                if len.checked_add(4).and_then(|n| r.skip(n)).is_none() {
                    break;
                }
            }
        }
    }
    let Some(_) = declared else { return Ok(None) };
    Ok(Some(AnimInfo {
        format: AnimFormat::Apng,
        width: canvas.0,
        height: canvas.1,
        delays_ms: delays,
        loops: match plays {
            Some(n) if n > 0 => Loops::Times(n),
            _ => Loops::Infinite,
        },
    }))
}

// ---- WebP --------------------------------------------------------------------------------------

fn scan_webp(b: &[u8]) -> Result<Option<AnimInfo>, ViewerError> {
    let mut r = Rd::new(b);
    if r.skip(12).is_none() {
        return Ok(None);
    }
    let (mut canvas, mut animated, mut loops) = ((0u32, 0u32), false, Loops::Infinite);
    let mut delays = Vec::new();
    while let Some(kind) = r.take(4) {
        let Some(len) = r.take(4).map(le24) else {
            break;
        };
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        let padded = len.saturating_add(len & 1);
        match kind {
            b"VP8X" | b"ANIM" | b"ANMF" => {
                let Some(d) = r.take(len) else { break };
                match kind {
                    b"VP8X" => {
                        animated = d.first().is_some_and(|f| f & 0x02 != 0);
                        canvas = (
                            1 + d.get(4..7).map_or(0, le24),
                            1 + d.get(7..10).map_or(0, le24),
                        );
                        if !animated || !check_canvas(canvas.0, canvas.1)? {
                            return Ok(None);
                        }
                    }
                    b"ANIM" => {
                        loops = match d.get(4..6).map_or(0, le24) {
                            0 => Loops::Infinite,
                            n => Loops::Times(n),
                        };
                    }
                    _ => {
                        let part = |a: usize, z: usize| d.get(a..z).map_or(0, le24);
                        let (fx, fy) = (part(0, 3) * 2, part(3, 6) * 2);
                        let (fw, fh) = (part(6, 9) + 1, part(9, 12) + 1);
                        if fw > canvas.0 || fh > canvas.1 {
                            return Err(too_large("webp frame is larger than the canvas"));
                        }
                        if fx.saturating_add(fw) > canvas.0 || fy.saturating_add(fh) > canvas.1 {
                            return Err(ViewerError::new(
                                ErrorKind::Corrupt,
                                "webp frame outside the canvas",
                            ));
                        }
                        push_frame(&mut delays, part(12, 15))?;
                    }
                }
                if r.skip(padded - len).is_none() {
                    break;
                }
            }
            _ => {
                if r.skip(padded).is_none() {
                    break;
                }
            }
        }
    }
    if !animated {
        return Ok(None);
    }
    Ok(Some(AnimInfo {
        format: AnimFormat::WebP,
        width: canvas.0,
        height: canvas.1,
        delays_ms: delays,
        loops,
    }))
}

/// 머리(앞 64 KiB 등)만 보고 "애니메이션일 수 있는가". 디코드 예약에 캔버스 몇 장을 더 잡을지 정한다.
/// GIF는 첫 프레임이 머리보다 길 수 있어 늘 참이다.
pub fn may_animate(head: &[u8]) -> bool {
    if head.starts_with(b"GIF8") {
        return true;
    }
    if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        // 첫 청크 VP8X의 플래그 바이트(파일 오프셋 20)의 애니메이션 비트.
        return head.get(12..16) == Some(b"VP8X") && head.get(20).is_some_and(|f| f & 0x02 != 0);
    }
    if !head.starts_with(&PNG_SIGNATURE) {
        return false;
    }
    // acTL은 첫 IDAT보다 앞에 있어야 한다.
    let mut r = Rd::new(head);
    if r.skip(PNG_SIGNATURE.len()).is_none() {
        return false;
    }
    while let (Some(len), Some(kind)) = (r.u32be(), r.take(4)) {
        match kind {
            b"acTL" => return true,
            b"IDAT" | b"IEND" => return false,
            _ => {}
        }
        let skip = usize::try_from(len).ok().and_then(|l| l.checked_add(4));
        if skip.and_then(|n| r.skip(n)).is_none() {
            return false;
        }
    }
    false
}
