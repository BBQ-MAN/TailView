//! 애플 CgBI PNG(자체 처리, M9a·D-126). 표준 PNG와 달리 첫 청크가 `CgBI`이고, IDAT가 zlib 머리·adler 없는 순수 deflate이며,
//! 픽셀이 BGR(A)에 알파를 미리 곱한 값이다. 일반 PNG 경로(`image`의 png 디코더)는 이 청크를 모르므로 손대지 않고,
//! 여기서 IDAT를 줄 단위로 풀어(필터 복원 포함) 직선 알파 RGBA8로 내놓는다. 8비트·비인터레이스 RGB(2)·RGBA(6)만(애플
//! 도구의 출력). 풀린 크기는 높이 × (1 + 너비 × 채널)로 정확히 정해져 있고 그보다 더 읽지 않는다(압축 폭탄 상한).

use super::{decode_err, len64};
use crate::error::{ErrorKind, ViewerError};
use flate2::read::DeflateDecoder;
use image::{ColorType, ImageDecoder, ImageResult};
use std::io::Read;

const FMT: &str = "CgBI PNG";
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 13, 10, 26, 10];
/// 서명 다음 첫 청크가 CgBI인가.
pub(super) fn is_cgbi(b: &[u8]) -> bool {
    b.starts_with(&PNG_SIGNATURE) && b.get(12..16) == Some(b"CgBI")
}

pub(super) struct CgbiDecoder<'a> {
    bytes: &'a [u8],
    width: u32,
    height: u32,
    /// 2 = RGB(BGR 순서), 6 = RGBA(BGRA, 미리 곱한 알파).
    color: u8,
}

/// 청크 하나: (종류, 데이터, 다음 청크 오프셋). 길이가 입력을 넘으면 `None`.
fn chunk(b: &[u8], pos: usize) -> Option<([u8; 4], &[u8], usize)> {
    let head = b.get(pos..pos.checked_add(8)?)?;
    let len = usize::try_from(u32::from_be_bytes(head.get(..4)?.try_into().ok()?)).ok()?;
    let kind: [u8; 4] = head.get(4..8)?.try_into().ok()?;
    let start = pos.checked_add(8)?;
    let end = start.checked_add(len)?;
    let data = b.get(start..end)?;
    Some((kind, data, end.checked_add(4)?)) // CRC 4바이트
}

impl<'a> CgbiDecoder<'a> {
    /// 머리(CgBI·IHDR)만 읽는다.
    pub(super) fn new(bytes: &'a [u8], whole: bool) -> Result<Self, ViewerError> {
        let bad = |why: &str| ViewerError::new(ErrorKind::Corrupt, why.to_owned());
        let (_, _, next) = chunk(bytes, 8).ok_or_else(|| bad("CgBI chunk"))?;
        let (kind, ihdr, _) = chunk(bytes, next).ok_or_else(|| bad("IHDR"))?;
        if &kind != b"IHDR" || ihdr.len() != 13 {
            return Err(bad("IHDR"));
        }
        let be = |i: usize| -> Option<u32> {
            Some(u32::from_be_bytes(ihdr.get(i..i + 4)?.try_into().ok()?))
        };
        let (width, height) = (
            be(0).ok_or_else(|| bad("IHDR"))?,
            be(4).ok_or_else(|| bad("IHDR"))?,
        );
        let [depth, color, compression, filter, interlace] =
            <[u8; 5]>::try_from(ihdr.get(8..13).ok_or_else(|| bad("IHDR"))?)
                .map_err(|_| bad("IHDR"))?;
        if compression != 0 || filter != 0 {
            return Err(bad("IHDR methods"));
        }
        if depth != 8 || !matches!(color, 2 | 6) || interlace != 0 {
            return Err(ViewerError::new(
                ErrorKind::UnsupportedFormat,
                "CgBI: only 8-bit RGB/RGBA, not interlaced",
            ));
        }
        if whole {
            // deflate의 최대 압축비(약 1032:1): IDAT 합계가 선언 크기를 낼 수 없을 만큼 짧으면 버퍼를 잡기 전에 거부한다.
            let bpp = if color == 6 { 4u64 } else { 3 };
            let raw = u64::from(height) * (1 + u64::from(width) * bpp);
            let (mut pos, mut packed) = (8usize, 0u64);
            while let Some(data) = next_idat(bytes, &mut pos) {
                packed = packed.saturating_add(len64(data.len()));
            }
            if packed.saturating_mul(1032) < raw {
                return Err(bad("IDAT shorter than the declared size"));
            }
        }
        Ok(Self {
            bytes,
            width,
            height,
            color,
        })
    }
}

/// `pos`(다음 청크 오프셋)부터 다음 IDAT의 데이터. IEND·끝·잘린 청크에서 멈추고 `pos`를 `usize::MAX`로 둔다.
/// 조각 목록을 만들지 않고 하나씩 찾는다(길이 0 IDAT 수백만 개로 메모리가 늘지 않게, D-133).
fn next_idat<'a>(bytes: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    loop {
        let Some((kind, data, next)) = chunk(bytes, *pos).filter(|(k, ..)| k != b"IEND") else {
            *pos = usize::MAX;
            return None;
        };
        *pos = next;
        if &kind == b"IDAT" {
            return Some(data);
        }
    }
}

/// 여러 IDAT 조각을 이어 읽는다(복사 없음, 조각은 읽는 동안 하나씩 찾는다).
struct Chain<'a> {
    bytes: &'a [u8],
    pos: usize,
    cur: &'a [u8],
}

impl Read for Chain<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.cur.is_empty() {
            match next_idat(self.bytes, &mut self.pos) {
                Some(data) => self.cur = data,
                None => return Ok(0),
            }
        }
        let n = self.cur.len().min(buf.len());
        let (head, rest) = self.cur.split_at(n);
        if let Some(dst) = buf.get_mut(..n) {
            dst.copy_from_slice(head);
        }
        self.cur = rest;
        Ok(n)
    }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i32::from(a), i32::from(b), i32::from(c));
    let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// PNG 필터 복원(한 줄). 모르는 필터 종류면 `false`.
fn unfilter(kind: u8, cur: &mut [u8], prev: &[u8], bpp: usize) -> bool {
    if kind == 0 {
        return true;
    }
    if kind > 4 {
        return false;
    }
    for i in 0..cur.len() {
        let left = i.checked_sub(bpp);
        let a = left.and_then(|j| cur.get(j)).copied().unwrap_or(0);
        let b = prev.get(i).copied().unwrap_or(0);
        let c = left.and_then(|j| prev.get(j)).copied().unwrap_or(0);
        let add = match kind {
            1 => a,
            2 => b,
            3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
            _ => paeth(a, b, c),
        };
        if let Some(x) = cur.get_mut(i) {
            *x = x.wrapping_add(add);
        }
    }
    true
}

impl ImageDecoder for CgbiDecoder<'_> {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn color_type(&self) -> ColorType {
        ColorType::Rgba8
    }

    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        let (Ok(w), Ok(h)) = (usize::try_from(self.width), usize::try_from(self.height)) else {
            return Err(decode_err(FMT, "size"));
        };
        let out_row = w.checked_mul(4).ok_or_else(|| decode_err(FMT, "size"))?;
        if out_row.checked_mul(h) != Some(buf.len()) || out_row > 1 << 20 {
            return Err(decode_err(FMT, "buffer size"));
        }
        let bpp = if self.color == 6 { 4 } else { 3 };
        let row_len = w * bpp;
        let chain = Chain {
            bytes: self.bytes,
            pos: 8,
            cur: &[],
        };
        let mut inflate = DeflateDecoder::new(chain);
        let (mut prev, mut cur) = (vec![0u8; row_len], vec![0u8; row_len]);
        for out in buf.chunks_exact_mut(out_row.max(1)) {
            let mut f = [0u8; 1];
            inflate
                .read_exact(&mut f)
                .and_then(|()| inflate.read_exact(&mut cur))
                .map_err(|_| decode_err(FMT, "truncated or damaged IDAT"))?;
            let [ft] = f;
            if !unfilter(ft, &mut cur, &prev, bpp) {
                return Err(decode_err(FMT, "filter type"));
            }
            for (px, src) in out
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(cur.chunks_exact(bpp))
            {
                let (b, g, r) = (
                    src.first().copied().unwrap_or(0),
                    src.get(1).copied().unwrap_or(0),
                    src.get(2).copied().unwrap_or(0),
                );
                let a = if bpp == 4 {
                    src.get(3).copied().unwrap_or(255)
                } else {
                    255
                };
                // 미리 곱한 알파를 풀어 직선 알파로(알파 0이면 색은 의미 없다).
                let un = |c: u8| -> u8 {
                    if a == 0 || a == 255 {
                        if a == 0 { 0 } else { c }
                    } else {
                        ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                    }
                };
                *px = [un(r), un(g), un(b), a];
            }
            std::mem::swap(&mut prev, &mut cur);
        }
        Ok(())
    }

    boxed_read_image!();
}
