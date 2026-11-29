//! PCX 디코더(자체 구현, M9a·D-131). 1·2·4비트 면 결합 팔레트(최대 16색은 머리 팔레트, 8비트 색인은 끝의 256색 팔레트)와
//! 8비트 3면 트루컬러. RLE 출력은 선언된 크기(높이 × 줄 바이트 × 면)를 넘지 않는다(압축 폭탄 상한): 줄마다 정확히 그만큼만
//! 만들고 멈춘다. 인덱싱은 모두 `get`·검사 연산.
//! 불변식: `PcxDecoder`는 `pcx_header`가 거른 머리만 쥐므로 `bpp`는 1·2·4·8이고(`read_image`의 시프트가 넘치지 않는다) 면 수는
//! 1~4다. `new`가 팔레트 가능한 조합(색 인덱스 비트 ≤ 8 또는 8비트 3면)만 통과시킨다.

use super::sniff::{PcxHeader, pcx_header};
use super::{decode_err, len64};
use crate::error::{ErrorKind, ViewerError};
use image::{ColorType, ImageDecoder, ImageResult};

const FMT: &str = "PCX";
const HEADER_LEN: usize = 128;
/// 256색 팔레트: 끝에서 769번째 바이트가 0x0C, 그 뒤 768바이트.
const PALETTE_LEN: usize = 768;

pub(super) struct PcxDecoder<'a> {
    h: PcxHeader,
    bytes: &'a [u8],
}

/// 팔레트 색 하나.
type Rgb = [u8; 3];

/// RLE 읽개. 런(0xC0 이상 바이트의 하위 6비트 = 길이)이 줄을 넘어가도 이어 읽는다.
struct Rle<'a> {
    data: &'a [u8],
    pos: usize,
    run: u8,
    val: u8,
}

impl Rle<'_> {
    fn next(&mut self) -> Option<u8> {
        loop {
            if self.run > 0 {
                self.run -= 1;
                return Some(self.val);
            }
            let c = *self.data.get(self.pos)?;
            self.pos += 1;
            if c & 0xC0 == 0xC0 {
                self.val = *self.data.get(self.pos)?;
                self.pos += 1;
                self.run = c & 0x3F; // 0이면 아무것도 내지 않고 다음 바이트로
            } else {
                return Some(c);
            }
        }
    }

    fn fill(&mut self, row: &mut [u8]) -> bool {
        row.iter_mut().all(|b| match self.next() {
            Some(v) => {
                *b = v;
                true
            }
            None => false,
        })
    }
}

impl<'a> PcxDecoder<'a> {
    /// 머리만 검사한다(머리만 읽은 64 KiB에서도 부를 수 있다). 지원하지 않는 조합은 `UnsupportedFormat`.
    pub(super) fn new(bytes: &'a [u8], whole: bool) -> Result<Self, ViewerError> {
        let h = pcx_header(bytes)
            .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "bad PCX header"))?;
        let d = Self { h, bytes };
        if !d.true_color() && d.index_bits() > 8 {
            return Err(ViewerError::new(
                ErrorKind::UnsupportedFormat,
                "PCX bit depth / plane combination",
            ));
        }
        if whole {
            // RLE는 2바이트로 최대 63바이트를 낸다: 입력이 선언 크기에 비해 이보다 짧으면 버퍼를 잡기 전에 거부한다.
            let total =
                u64::from(d.h.height) * u64::from(d.h.bytes_per_line) * u64::from(d.h.planes);
            let have = len64(bytes.len().saturating_sub(HEADER_LEN));
            if have < total.div_ceil(63) * 2 {
                return Err(ViewerError::new(
                    ErrorKind::Corrupt,
                    "PCX data shorter than the declared size",
                ));
            }
        }
        Ok(d)
    }

    fn index_bits(&self) -> u32 {
        u32::from(self.h.bpp) * u32::from(self.h.planes)
    }

    fn true_color(&self) -> bool {
        self.h.bpp == 8 && self.h.planes == 3
    }

    /// 색 번호 → RGB 표와 RLE 데이터 범위.
    fn palette_and_data(&self) -> ImageResult<(Vec<Rgb>, &'a [u8])> {
        let body = self.bytes.get(HEADER_LEN..).unwrap_or_default();
        if self.true_color() {
            return Ok((Vec::new(), body));
        }
        let bits = self.index_bits();
        if bits == 1 {
            return Ok((vec![[0, 0, 0], [255, 255, 255]], body));
        }
        if bits <= 4 {
            // 머리의 16색 팔레트(offset 16, 48바이트).
            let p = self
                .bytes
                .get(16..64)
                .ok_or_else(|| decode_err(FMT, "palette"))?;
            return Ok((p.as_chunks::<3>().0.to_vec(), body));
        }
        // 5~8비트 색인: 끝의 256색 팔레트가 있어야 한다(없으면 색 번호가 팔레트 밖).
        let total = self.bytes.len();
        let marker = total
            .checked_sub(PALETTE_LEN + 1)
            .filter(|&m| m >= HEADER_LEN)
            .ok_or_else(|| decode_err(FMT, "missing palette"))?;
        if self.bytes.get(marker) != Some(&0x0C) {
            return Err(decode_err(FMT, "missing palette marker"));
        }
        let p = self
            .bytes
            .get(marker + 1..)
            .ok_or_else(|| decode_err(FMT, "palette"))?;
        let pal: Vec<Rgb> = p.as_chunks::<3>().0.to_vec();
        let data = self
            .bytes
            .get(HEADER_LEN..marker)
            .ok_or_else(|| decode_err(FMT, "data"))?;
        Ok((pal, data))
    }
}

impl ImageDecoder for PcxDecoder<'_> {
    fn dimensions(&self) -> (u32, u32) {
        (self.h.width, self.h.height)
    }

    fn color_type(&self) -> ColorType {
        ColorType::Rgb8
    }

    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        let (Ok(w), Ok(h), Ok(bpl)) = (
            usize::try_from(self.h.width),
            usize::try_from(self.h.height),
            usize::try_from(self.h.bytes_per_line),
        ) else {
            return Err(decode_err(FMT, "size"));
        };
        let out_row = w.checked_mul(3).ok_or_else(|| decode_err(FMT, "size"))?;
        if out_row.checked_mul(h) != Some(buf.len()) {
            return Err(decode_err(FMT, "buffer size"));
        }
        let planes = usize::from(self.h.planes);
        let row_len = bpl
            .checked_mul(planes)
            .ok_or_else(|| decode_err(FMT, "size"))?;
        let (palette, data) = self.palette_and_data()?;
        let mut rle = Rle {
            data,
            pos: 0,
            run: 0,
            val: 0,
        };
        let mut row = vec![0u8; row_len];
        let bpp = usize::from(self.h.bpp);
        let true_color = self.true_color();
        let mask = ((1u16 << bpp) - 1) as u8;
        for out in buf.chunks_exact_mut(out_row.max(1)) {
            if !rle.fill(&mut row) {
                return Err(decode_err(FMT, "truncated PCX data"));
            }
            for (x, px) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                let rgb: Rgb = if true_color {
                    let at = |p: usize| row.get(p * bpl + x).copied().unwrap_or(0);
                    [at(0), at(1), at(2)]
                } else {
                    let mut idx = 0usize;
                    for p in 0..planes {
                        let bit = x * bpp;
                        let byte = row.get(p * bpl + bit / 8).copied().unwrap_or(0);
                        let shift = 8 - bpp - bit % 8;
                        idx |= usize::from((byte >> shift) & mask) << (p * bpp);
                    }
                    // 번호가 팔레트 밖이면(머리 팔레트가 모자라는 경우 등) 손상.
                    palette
                        .get(idx)
                        .copied()
                        .ok_or_else(|| decode_err(FMT, "color index outside the palette"))?
                };
                *px = rgb;
            }
        }
        Ok(())
    }

    boxed_read_image!();
}
