//! PSD·PSB 병합 이미지 리더(자체 구현, M9b·D-138). Adobe 공개 명세의 "파일 머리 / 색 모드 자료 / 이미지 리소스 / 레이어·마스크 /
//! 이미지 자료" 구조에서 **병합(합성) 이미지**만 읽는다. 버전 1(PSD)·2(PSB: 길이 칸 8바이트, RLE 줄 길이 4바이트), 깊이 1·8·16·32,
//! 압축 0 원본·1 RLE(PackBits)·2 ZIP·3 ZIP+예측.
//! 안전 규칙(M9a 리뷰와 같은 결함을 피한다):
//! - 머리 26바이트만으로 크기·모드·채널 수를 검사한다(채널 ≤ 56, 한 변 ≤ 30,000/300,000). 외부 크레이트는 쓰지 않는다.
//! - 색 모드 자료·이미지 리소스·레이어/마스크 구역은 **길이 칸만 읽고 건너뛴다**(구역이 파일을 넘으면 `Corrupt`). 내용을 해석·복사하지
//!   않는다. 예외: ICC 리소스(1039)를 찾으려 리소스 블록 머리만 훑고(블록 ≤ 4096개, 할당 없음), 레이어 구역에서는 레이어 수 칸 2바이트만 본다.
//! - 데이터 길이 선검사(`whole`): 원본은 정확히 필요한 바이트, RLE는 줄 길이 표가 들어가고 합계가 남은 입력 이하이며 줄 하나가
//!   `줄 바이트 × 2 + 2` 이하, ZIP은 deflate 최대 압축비(1032:1)로 입력이 선언 크기를 낼 수 있어야 한다. 모자라면 버퍼 전에 `Corrupt`.
//! - 출력은 선언 크기로 고정: 줄 단위로 풀어 줄 밖으로 쓰지 않고, ZIP은 선언한 줄 수만 읽는다(압축 폭탄이 더 길어도 더 풀지 않는다).
//!
//! 인덱싱은 모두 `get`·검사 연산이다.

use super::bytes::{be16, be32, be64};
use super::{carry, decode_err, err, len64, try_zeroed};
use crate::error::{ErrorKind, ViewerError};
use flate2::read::ZlibDecoder;
use image::{ColorType, ImageDecoder, ImageResult};
use std::io::Read;

const FMT: &str = "PSD";
pub(super) const HEADER_LEN: usize = 26;
const PSD_MAX_SIDE: u32 = 30_000;
const PSB_MAX_SIDE: u32 = 300_000;
const MAX_CHANNELS: u16 = 56;
/// 이미지 리소스 블록을 이만큼까지만 훑는다(정상 파일은 수십 개).
const MAX_RESOURCE_BLOCKS: usize = 4096;
/// deflate 최대 압축비(≈1032:1).
const DEFLATE_MAX_RATIO: u64 = 1032;
const ICC_RESOURCE: u16 = 1039;
/// 알파 식별자: 알파(여분) 채널마다 4바이트 ID. Photoshop의 투명도 채널은 ID 0이다.
const ALPHA_IDS_RESOURCE: u16 = 1053;
/// 표시 정보: 버전 4바이트 + 여분 채널마다 13바이트(색 공간 2·색 8·불투명도 2·종류 1). 종류 2 = 별색.
const DISPLAY_INFO_RESOURCE: u16 = 1077;
const DISPLAY_INFO_KIND_AT: usize = 4 + 12;
const KIND_SPOT: u8 = 2;
/// 버전 정보: 버전 4·실제 병합 자료 1바이트 뒤에 만든 프로그램 이름(길이 4바이트(글자 수) + UTF-16BE).
const VERSION_INFO_RESOURCE: u16 = 1057;
const PHOTOSHOP_WRITER: &str = "Adobe Photoshop";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Bitmap,
    Gray,
    Indexed,
    Rgb,
    Cmyk,
    Lab,
}

impl Mode {
    /// 색 채널 수(알파 제외).
    fn color_channels(self) -> u16 {
        match self {
            Self::Bitmap | Self::Gray | Self::Indexed => 1,
            Self::Rgb | Self::Lab => 3,
            Self::Cmyk => 4,
        }
    }

    /// 병합 채널을 한 픽셀씩 모아야 변환되는 모드(원본 채널 8비트 임시 버퍼가 필요하다).
    fn derived(self) -> bool {
        matches!(self, Self::Indexed | Self::Cmyk | Self::Lab)
    }
}

#[derive(Clone, Copy, Debug)]
struct Header {
    psb: bool,
    channels: u16,
    height: u32,
    width: u32,
    depth: u16,
    mode: Mode,
}

fn mode_of(code: u16) -> Result<Mode, ViewerError> {
    Ok(match code {
        0 => Mode::Bitmap,
        1 | 8 => Mode::Gray, // 8 = 듀오톤: 병합 이미지는 회색 채널 하나다
        2 => Mode::Indexed,
        3 => Mode::Rgb,
        4 => Mode::Cmyk,
        9 => Mode::Lab,
        _ => return Err(err(ErrorKind::UnsupportedFormat, "PSD color mode")),
    })
}

/// 비트맵은 1비트만, 색인은 8비트만, 32비트는 회색·RGB만(CMYK·Lab 부동소수는 지원 안 함). 모르는 깊이는 `Corrupt`, 아는 깊이의 맞지 않는 조합은 `UnsupportedFormat`.
fn depth_ok(mode: Mode, depth: u16) -> Result<(), ViewerError> {
    let ok = matches!(
        (mode, depth),
        (Mode::Bitmap, 1)
            | (Mode::Indexed, 8)
            | (Mode::Gray | Mode::Rgb, 8 | 16 | 32)
            | (Mode::Cmyk | Mode::Lab, 8 | 16)
    );
    if ok {
        return Ok(());
    }
    let kind = if matches!(depth, 1 | 8 | 16 | 32) {
        ErrorKind::UnsupportedFormat
    } else {
        ErrorKind::Corrupt
    };
    Err(err(kind, "PSD depth / color mode combination"))
}

/// 머리 26바이트를 검사한다. 모르는 모드·깊이 조합은 `UnsupportedFormat`, 규격 밖 값은 `Corrupt`.
fn parse_header(b: &[u8]) -> Result<Header, ViewerError> {
    let corrupt = |w: &str| err(ErrorKind::Corrupt, w);
    if b.get(..4) != Some(b"8BPS") {
        return Err(corrupt("PSD signature"));
    }
    let psb = match be16(b, 4) {
        Some(1) => false,
        Some(2) => true,
        _ => return Err(corrupt("PSD version")),
    };
    let (Some(channels), Some(height), Some(width), Some(depth), Some(mode)) = (
        be16(b, 12),
        be32(b, 14),
        be32(b, 18),
        be16(b, 22),
        be16(b, 24),
    ) else {
        return Err(corrupt("PSD header truncated"));
    };
    let side_max = if psb { PSB_MAX_SIDE } else { PSD_MAX_SIDE };
    if !(1..=MAX_CHANNELS).contains(&channels) {
        return Err(corrupt("PSD channel count"));
    }
    if width == 0 || height == 0 || width > side_max || height > side_max {
        return Err(corrupt("PSD size"));
    }
    let mode = mode_of(mode)?;
    depth_ok(mode, depth)?;
    if channels < mode.color_channels() {
        return Err(corrupt("PSD too few channels for the color mode"));
    }
    Ok(Header {
        psb,
        channels,
        height,
        width,
        depth,
        mode,
    })
}

/// 병합 이미지 구역.
#[derive(Clone, Copy)]
struct Image<'a> {
    compression: u16,
    data: &'a [u8],
}

pub(super) struct PsdDecoder<'a> {
    h: Header,
    /// 출력 알파 채널 유무. `whole`이 아니면(머리만) 여분 채널이 있으면 있다고 본다(예약을 넉넉히).
    alpha: bool,
    palette: Option<&'a [u8]>,
    resources: &'a [u8],
    image: Option<Image<'a>>,
    max_icc: u64,
    /// 병합 색이 흰색에 합성돼 저장된 투명도(Photoshop)라 알파를 쓸 때 매트를 벗긴다(D-170).
    matte: bool,
}

/// 구역 길이 칸 하나를 읽어 `(내용, 다음 오프셋)`. 구역이 입력을 넘으면 `None`.
fn section(b: &[u8], at: usize, wide: bool) -> Option<(&[u8], usize)> {
    let (len, start) = if wide {
        (be64(b, at)?, at.checked_add(8)?)
    } else {
        (u64::from(be32(b, at)?), at.checked_add(4)?)
    };
    let end = start.checked_add(usize::try_from(len).ok()?)?;
    Some((b.get(start..end)?, end))
}

impl<'a> PsdDecoder<'a> {
    /// `whole`이면 `bytes`가 파일 전체다: 구역·데이터 길이를 검사한다. 아니면 머리 26바이트만 본다.
    pub(super) fn new(bytes: &'a [u8], max_icc: u64, whole: bool) -> Result<Self, ViewerError> {
        let h = parse_header(bytes)?;
        let extra = h.channels > h.mode.color_channels() && h.mode != Mode::Bitmap;
        let mut d = Self {
            h,
            alpha: extra,
            palette: None,
            resources: &[],
            image: None,
            max_icc,
            matte: false,
        };
        if !whole {
            return Ok(d);
        }
        let corrupt = |w: &str| err(ErrorKind::Corrupt, w);
        // 구역 건너뛰기: 길이 칸만 읽는다.
        let (color, at) =
            section(bytes, HEADER_LEN, false).ok_or_else(|| corrupt("PSD color mode data"))?;
        let (resources, at) =
            section(bytes, at, false).ok_or_else(|| corrupt("PSD image resources"))?;
        let (layers, at) =
            section(bytes, at, h.psb).ok_or_else(|| corrupt("PSD layer and mask info"))?;
        if h.mode == Mode::Indexed {
            if color.len() != 768 {
                return Err(corrupt("PSD palette length"));
            }
            d.palette = Some(color);
        }
        d.resources = resources;
        if extra {
            d.alpha = d.first_extra_is_alpha(layers);
            d.matte = d.alpha && d.photoshop_transparency();
        }
        let compression = be16(bytes, at).ok_or_else(|| corrupt("PSD image data"))?;
        let data = bytes
            .get(at.checked_add(2).ok_or_else(|| corrupt("PSD image data"))?..)
            .ok_or_else(|| corrupt("PSD image data"))?;
        d.check_data(compression, data)?;
        d.image = Some(Image { compression, data });
        Ok(d)
    }

    /// 한 줄(채널 하나)의 바이트 수.
    fn row_bytes(&self) -> u64 {
        (u64::from(self.h.width) * u64::from(self.h.depth)).div_ceil(8)
    }

    /// 실제로 읽는 채널 수(색 + 알파).
    fn used_channels(&self) -> u16 {
        self.h.mode.color_channels() + u16::from(self.alpha)
    }

    /// 머리가 선언한 모든 채널의 줄 수(RLE 줄 길이 표의 항목 수).
    fn all_rows(&self) -> u64 {
        u64::from(self.h.channels) * u64::from(self.h.height)
    }

    /// 읽을 줄 수(채널 × 높이).
    fn rows(&self) -> u64 {
        u64::from(self.used_channels()) * u64::from(self.h.height)
    }

    /// 입력이 선언 크기를 낼 수 있는지 검사한다(버퍼 전). 규칙은 머리 주석.
    fn check_data(&self, compression: u16, data: &[u8]) -> Result<(), ViewerError> {
        let corrupt = |w: &str| err(ErrorKind::Corrupt, w);
        let rb = self.row_bytes();
        let need = rb
            .checked_mul(self.rows())
            .ok_or_else(|| corrupt("PSD size overflow"))?;
        match compression {
            0 => {
                if len64(data.len()) < need {
                    return Err(corrupt("PSD raw data shorter than the declared size"));
                }
            }
            1 => self.check_rle(data, rb)?,
            2 | 3 => {
                if compression == 3 && self.h.depth == 1 {
                    return Err(err(
                        ErrorKind::UnsupportedFormat,
                        "PSD 1-bit with prediction",
                    ));
                }
                if len64(data.len()).saturating_mul(DEFLATE_MAX_RATIO) < need {
                    return Err(corrupt("PSD ZIP data cannot expand to the declared size"));
                }
            }
            _ => return Err(corrupt("PSD compression")),
        }
        Ok(())
    }

    /// RLE: 줄 길이 표(모든 채널의 줄)가 들어가고, 줄마다 `줄 바이트 × 2 + 2` 이하이며, 합계가 남은 입력 이하인가.
    fn check_rle(&self, data: &[u8], rb: u64) -> Result<(), ViewerError> {
        let corrupt = |w: &str| err(ErrorKind::Corrupt, w);
        let entry: usize = if self.h.psb { 4 } else { 2 };
        let table_len = self
            .all_rows()
            .checked_mul(len64(entry))
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| corrupt("PSD row table size"))?;
        let table = data
            .get(..table_len)
            .ok_or_else(|| corrupt("PSD row table beyond the data"))?;
        let rest = len64(data.len() - table_len);
        let row_max = rb.saturating_mul(2).saturating_add(2);
        let mut sum = 0u64;
        for e in table.chunks_exact(entry) {
            let n = if entry == 4 {
                u64::from(be32(e, 0).unwrap_or(u32::MAX))
            } else {
                u64::from(be16(e, 0).unwrap_or(u16::MAX))
            };
            if n > row_max {
                return Err(corrupt("PSD RLE row longer than possible"));
            }
            sum = sum.saturating_add(n);
        }
        if sum > rest {
            return Err(corrupt("PSD RLE rows exceed the data"));
        }
        Ok(())
    }

    /// 이미지 리소스 블록을 훑어 ID의 자료를 찾는다. 블록 머리만 읽고 복사하지 않는다.
    fn resource(&self, id: u16) -> Option<&'a [u8]> {
        let b = self.resources;
        let mut pos = 0usize;
        for _ in 0..MAX_RESOURCE_BLOCKS {
            if b.get(pos..pos.checked_add(4)?)? != b"8BIM" {
                return None;
            }
            let rid = be16(b, pos.checked_add(4)?)?;
            let name_len = usize::from(*b.get(pos.checked_add(6)?)?);
            // 파스칼 이름(길이 바이트 포함)은 짝수로 채워진다.
            let name = (1usize.checked_add(name_len)?).next_multiple_of(2);
            let size_at = pos.checked_add(6)?.checked_add(name)?;
            let size = usize::try_from(be32(b, size_at)?).ok()?;
            let start = size_at.checked_add(4)?;
            let end = start.checked_add(size)?;
            if rid == id {
                return b.get(start..end);
            }
            // 자료도 짝수로 채워진다.
            pos = end.checked_add(size % 2)?;
        }
        None
    }

    /// 첫 알파 ID(리소스 1053). 없거나 짧으면 `None`.
    fn first_alpha_id(&self) -> Option<u32> {
        be32(self.resource(ALPHA_IDS_RESOURCE)?, 0)
    }

    /// 병합 이미지의 첫 여분 채널이 투명도인가. 순서대로:
    /// 1. 알파 식별자(1053)가 있으면 첫 ID가 0일 때만(Photoshop은 투명도에 ID 0을 준다. 별색·저장한 선택 채널은 0이 아니다).
    /// 2. 레이어 수 칸이 음수면 알파(명세: 음수 = 첫 알파가 병합 결과의 투명도). 양수면 저장한 선택 영역 등이라 알파가 아니다.
    /// 3. 레이어 정보가 비었으면(평면 이미지) 알파. 단 표시 정보(1077)가 첫 여분 채널을 별색(종류 2)이라 하면 아니다.
    ///    식별 정보가 없는 평면 RGBA(다른 프로그램)는 예전처럼 알파다.
    fn first_extra_is_alpha(&self, layers: &[u8]) -> bool {
        if let Some(id) = self.first_alpha_id() {
            return id == 0;
        }
        let spot = self
            .resource(DISPLAY_INFO_RESOURCE)
            .and_then(|d| d.get(DISPLAY_INFO_KIND_AT))
            == Some(&KIND_SPOT);
        let (info, _) = section(layers, 0, self.h.psb).unzip();
        match info {
            None => layers.is_empty() && !spot,
            Some(i) => {
                (i.is_empty() && !spot)
                    || i.get(..2)
                        .is_some_and(|c| c.first().is_some_and(|&b| b & 0x80 != 0))
            }
        }
    }

    /// Photoshop이 투명도를 선언했는가: 투명도 ID 0이고 만든 프로그램 이름이 Adobe Photoshop으로 시작한다. Photoshop은 투명도가 있는
    /// 병합 이미지의 색을 흰색에 합성해 저장한다(공개 명세에는 없고 Photoshop 표본 파일 5개에서 확인: 투명 화소는 흰색, 반투명은 c ≥ 1 − a).
    /// GIMP·psd-tools 파일에는 이 선언이 없고 매트도 없다. 둘이 같이 있을 때만 벗겨서 어느 쪽도 망가뜨리지 않는다.
    fn photoshop_transparency(&self) -> bool {
        self.first_alpha_id() == Some(0)
            && self.resource(VERSION_INFO_RESOURCE).is_some_and(|d| {
                let name = d.get(5..).and_then(|n| {
                    let count = usize::try_from(be32(n, 0)?).ok()?.min(64);
                    n.get(4..4usize.checked_add(count.checked_mul(2)?)?)
                });
                name.is_some_and(|n| {
                    let units = n.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c));
                    String::from_utf16_lossy(&units.collect::<Vec<u16>>())
                        .starts_with(PHOTOSHOP_WRITER)
                })
            })
    }

    /// 출력 표본 바이트(비트맵은 8비트).
    fn sample_bytes(&self) -> usize {
        usize::from(self.h.depth.max(8) / 8)
    }

    /// 채널 평면 `c`를 줄마다 읽어 `dst`(줄 간격 `stride`바이트)에 쓴다. 쓰는 곳은 모드마다 다르다(비트맵·임시 버퍼·출력).
    fn read_plane(
        &self,
        rows: &mut Rows<'_>,
        line: &mut [u8],
        (c, w): (usize, usize),
        (dst, stride): (&mut [u8], usize),
    ) -> ImageResult<()> {
        let (sample, nch) = (self.sample_bytes(), usize::from(self.used_channels()));
        let out_ch = usize::from(self.out_color().channel_count());
        // 출력 채널 위치: 회색 부동소수는 R·G·B에 복제하고 알파는 넷째.
        let outs: &[usize] = if self.h.mode == Mode::Gray && self.h.depth == 32 {
            if c == 0 { &[0, 1, 2] } else { &[3] }
        } else {
            &[c][..]
        };
        for out in dst.chunks_exact_mut(stride) {
            rows.next_row(line, w)?;
            if self.h.mode == Mode::Bitmap {
                store_bitmap(line, out);
            } else if self.h.mode.derived() {
                store_derived(line, sample, (c, nch), out);
            } else {
                store_direct(line, sample, (outs, out_ch), out);
            }
        }
        Ok(())
    }

    /// 압축 방식에 맞는 줄 읽개. RLE는 줄 길이 표(모든 채널의 줄)를 데이터에서 떼어 둔다.
    fn open_rows(&self, img: Image<'a>) -> ImageResult<Rows<'a>> {
        Ok(match img.compression {
            0 => Rows::Raw {
                data: img.data,
                pos: 0,
            },
            1 => {
                let entry = if self.h.psb { 4 } else { 2 };
                let t = usize::try_from(self.all_rows())
                    .ok()
                    .and_then(|n| n.checked_mul(entry))
                    .ok_or_else(|| decode_err(FMT, "size"))?;
                let (table, data) = img
                    .data
                    .split_at_checked(t)
                    .ok_or_else(|| decode_err(FMT, "row table"))?;
                Rows::Rle {
                    table,
                    data,
                    wide: self.h.psb,
                    row: 0,
                    pos: 0,
                }
            }
            _ => Rows::Zip {
                z: ZlibDecoder::new(img.data),
                depth: self.h.depth,
                predict: img.compression == 3,
            },
        })
    }

    fn out_color(&self) -> ColorType {
        let a = self.alpha;
        let pick = |no, yes| if a { yes } else { no };
        match (self.h.mode, self.h.depth) {
            (Mode::Bitmap, _) => ColorType::L8,
            (Mode::Gray, 8) => pick(ColorType::L8, ColorType::La8),
            (Mode::Gray, 16) => pick(ColorType::L16, ColorType::La16),
            (Mode::Gray | Mode::Rgb, 32) => pick(ColorType::Rgb32F, ColorType::Rgba32F),
            (Mode::Rgb, 16) => pick(ColorType::Rgb16, ColorType::Rgba16),
            // 8비트 RGB와, 색 변환으로 RGB 8비트가 되는 색인·CMYK·Lab. `parse_header`가 다른 깊이 조합을 이미 거른다.
            (Mode::Gray | Mode::Rgb | Mode::Indexed | Mode::Cmyk | Mode::Lab, _) => {
                pick(ColorType::Rgb8, ColorType::Rgba8)
            }
        }
    }
}

// ---- 줄 읽개 -----------------------------------------------------------------------------

/// 채널 우선 순서로 줄을 하나씩 낸다.
enum Rows<'a> {
    Raw {
        data: &'a [u8],
        pos: usize,
    },
    Rle {
        table: &'a [u8],
        data: &'a [u8],
        wide: bool,
        row: usize,
        pos: usize,
    },
    Zip {
        z: ZlibDecoder<&'a [u8]>,
        depth: u16,
        predict: bool,
    },
}

/// PackBits 한 줄을 `dst`가 찰 때까지 푼다. 런이 줄 밖으로 넘치면 줄 끝에서 자른다(출력은 선언 크기로 고정).
fn unpack_bits(src: &[u8], dst: &mut [u8]) -> Option<()> {
    let (mut i, mut o) = (0usize, 0usize);
    while o < dst.len() {
        let n = i8::from_ne_bytes([*src.get(i)?]);
        i += 1;
        if n >= 0 {
            let c = usize::from(n.unsigned_abs()) + 1;
            let take = c.min(dst.len() - o);
            dst.get_mut(o..o + take)?
                .copy_from_slice(src.get(i..i.checked_add(take)?)?);
            i += c;
            o += take;
        } else if n != i8::MIN {
            let c = 1 + usize::from(n.unsigned_abs());
            let take = c.min(dst.len() - o);
            let v = *src.get(i)?;
            i += 1;
            dst.get_mut(o..o + take)?.fill(v);
            o += take;
        }
    }
    Some(())
}

impl Rows<'_> {
    fn next_row(&mut self, out: &mut [u8], width: usize) -> ImageResult<()> {
        match self {
            Rows::Raw { data, pos } => {
                let end = pos
                    .checked_add(out.len())
                    .ok_or_else(|| decode_err(FMT, "size"))?;
                out.copy_from_slice(
                    data.get(*pos..end)
                        .ok_or_else(|| decode_err(FMT, "truncated data"))?,
                );
                *pos = end;
            }
            Rows::Rle {
                table,
                data,
                wide,
                row,
                pos,
            } => {
                let entry = if *wide { 4 } else { 2 };
                let at = row
                    .checked_mul(entry)
                    .ok_or_else(|| decode_err(FMT, "size"))?;
                let len = if *wide {
                    be32(table, at).map(|v| usize::try_from(v).unwrap_or(usize::MAX))
                } else {
                    be16(table, at).map(usize::from)
                }
                .ok_or_else(|| decode_err(FMT, "row table"))?;
                let end = pos
                    .checked_add(len)
                    .ok_or_else(|| decode_err(FMT, "size"))?;
                let src = data
                    .get(*pos..end)
                    .ok_or_else(|| decode_err(FMT, "RLE row beyond the data"))?;
                unpack_bits(src, out).ok_or_else(|| decode_err(FMT, "RLE row"))?;
                *pos = end;
                *row += 1;
            }
            Rows::Zip { z, depth, predict } => {
                z.read_exact(out)
                    .map_err(|_| decode_err(FMT, "ZIP stream"))?;
                if *predict {
                    undo_prediction(out, *depth, width);
                }
            }
        }
        Ok(())
    }
}

/// ZIP 예측기를 되돌린다(줄 단위): 8비트 바이트 차분, 16비트 u16 차분, 32비트는 바이트 차분 뒤 바이트 평면을 풀어 섞는다.
fn undo_prediction(row: &mut [u8], depth: u16, width: usize) {
    match depth {
        16 => {
            let mut prev = 0u16;
            for c in row.as_chunks_mut::<2>().0 {
                prev = prev.wrapping_add(u16::from_be_bytes(*c));
                *c = prev.to_be_bytes();
            }
        }
        32 => {
            let mut prev = 0u8;
            for b in row.iter_mut() {
                prev = prev.wrapping_add(*b);
                *b = prev;
            }
            let planar = row.to_vec();
            for x in 0..width {
                for k in 0..4 {
                    if let (Some(d), Some(&s)) = (row.get_mut(x * 4 + k), planar.get(k * width + x))
                    {
                        *d = s;
                    }
                }
            }
        }
        _ => {
            let mut prev = 0u8;
            for b in row.iter_mut() {
                prev = prev.wrapping_add(*b);
                *b = prev;
            }
        }
    }
}

// ---- 색 변환 -----------------------------------------------------------------------------

/// Lab(D50) → sRGB 8비트. `l`은 0~100, `a`·`b`는 -128~127 범위의 값.
fn lab_to_srgb(l: f32, a: f32, b: f32) -> [u8; 3] {
    let fy = (l + 16.0) / 116.0;
    let (fx, fz) = (fy + a / 500.0, fy - b / 200.0);
    let inv = |t: f32| {
        if t > 6.0 / 29.0 {
            t * t * t
        } else {
            3.0 * (6.0f32 / 29.0).powi(2) * (t - 4.0 / 29.0)
        }
    };
    // D50 기준 백색.
    let (x, y, z) = (0.9642 * inv(fx), inv(fy), 0.8249 * inv(fz));
    // 브래드퍼드 적응을 포함한 XYZ(D50) → 선형 sRGB.
    let r = 3.1339 * x - 1.6169 * y - 0.4906 * z;
    let g = -0.9788 * x + 1.9161 * y + 0.0335 * z;
    let bl = 0.0719 * x - 0.2290 * y + 1.4052 * z;
    [r, g, bl].map(crate::tonemap::encode_srgb)
}

impl ImageDecoder for PsdDecoder<'_> {
    fn dimensions(&self) -> (u32, u32) {
        (self.h.width, self.h.height)
    }

    fn color_type(&self) -> ColorType {
        self.out_color()
    }

    fn icc_profile(&mut self) -> ImageResult<Option<Vec<u8>>> {
        Ok(self
            .resource(ICC_RESOURCE)
            .filter(|p| len64(p.len()) <= self.max_icc)
            .map(<[u8]>::to_vec))
    }

    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        let size = || decode_err(FMT, "size");
        let mul = |a: usize, b: usize| a.checked_mul(b).ok_or_else(size);
        let (w, h) = (
            usize::try_from(self.h.width).map_err(|_| size())?,
            usize::try_from(self.h.height).map_err(|_| size())?,
        );
        let Some(img) = self.image else {
            return Err(decode_err(FMT, "image data was not read"));
        };
        let sample = self.sample_bytes();
        let out_ch = usize::from(self.out_color().channel_count());
        let nch = usize::from(self.used_channels());
        let px = mul(w, h)?;
        let want = mul(px, out_ch).and_then(|n| mul(n, out_sample_bytes(self.out_color())));
        if want.ok() != Some(buf.len()) {
            return Err(decode_err(FMT, "buffer size"));
        }
        let mut rows = self.open_rows(img)?;
        let mut line = try_zeroed::<u8>(usize::try_from(self.row_bytes()).map_err(|_| size())?)
            .map_err(carry)?;
        // 한 픽셀씩 모아야 하는 모드는 8비트 임시 버퍼(채널 interleaved)에 먼저 모은다.
        let derived = self.h.mode.derived();
        let mut raw = if derived {
            try_zeroed::<u8>(mul(px, nch)?).map_err(carry)?
        } else {
            Vec::new()
        };
        let (dst, stride) = if derived {
            (raw.as_mut_slice(), mul(w, nch)?)
        } else {
            (&mut *buf, mul(mul(w, out_ch)?, sample)?)
        };
        if stride == 0 || mul(stride, h)? != dst.len() {
            return Err(decode_err(FMT, "buffer size"));
        }
        for c in 0..nch {
            self.read_plane(&mut rows, &mut line, (c, w), (&mut *dst, stride))?;
        }
        if derived {
            convert_derived(self.h.mode, self.palette, &raw, nch, self.alpha, buf)?;
        }
        if self.matte {
            unmatte(buf, self.out_color());
        }
        Ok(())
    }

    boxed_read_image!();
}

/// 흰 매트 제거: 저장된 색 c는 원래 색 x를 흰색 위에 알파 a로 합성한 c = x·a + 1·(1 − a)이므로 x = (c − (1 − a)) / a.
/// 정수는 `max`(255·65535)에 비례해 반올림하고 [0, max]로 자른다. a = 0이면 색을 알 수 없어 0.
fn unmatte_int(c: u32, a: u32, max: u32) -> u32 {
    let a = a.min(max);
    if a == 0 {
        return 0;
    }
    let num = u64::from(c.saturating_sub(max - a));
    u32::try_from((num * u64::from(max) + u64::from(a) / 2) / u64::from(a))
        .unwrap_or(max)
        .min(max)
}

/// 부동소수(PSD 32비트는 선형): 같은 식, 음수·NaN은 0. 위는 자르지 않는다(HDR).
fn unmatte_f32(c: f32, a: f32) -> f32 {
    let a = a.min(1.0);
    if a > 0.0 {
        ((c - (1.0 - a)) / a).max(0.0)
    } else {
        0.0
    }
}

/// 화소마다 마지막 채널(알파)로 앞 채널(색)을 되돌린다. `N`은 표본 바이트 수.
fn per_pixel<const N: usize>(
    buf: &mut [u8],
    channels: usize,
    f: impl Fn([u8; N], [u8; N]) -> [u8; N],
) {
    for px in buf.chunks_exact_mut(channels.max(1) * N) {
        if let Some((a, color)) = px.as_chunks_mut::<N>().0.split_last_mut() {
            let a = *a;
            for c in color {
                *c = f(*c, a);
            }
        }
    }
}

/// 출력 버퍼(알파 있는 형식)의 색을 흰 매트에서 벗긴다. 병합 이미지 한 번 더 훑을 뿐이다(표본당 정수 곱·나눗셈 하나).
fn unmatte(buf: &mut [u8], ct: ColorType) {
    let ch = usize::from(ct.channel_count());
    match ct {
        ColorType::La8 | ColorType::Rgba8 => per_pixel::<1>(buf, ch, |[c], [a]| {
            [u8::try_from(unmatte_int(c.into(), a.into(), 255)).unwrap_or(u8::MAX)]
        }),
        ColorType::La16 | ColorType::Rgba16 => per_pixel::<2>(buf, ch, |c, a| {
            let v = unmatte_int(
                u16::from_ne_bytes(c).into(),
                u16::from_ne_bytes(a).into(),
                65_535,
            );
            u16::try_from(v).unwrap_or(u16::MAX).to_ne_bytes()
        }),
        ColorType::Rgba32F => per_pixel::<4>(buf, ch, |c, a| {
            unmatte_f32(f32::from_ne_bytes(c), f32::from_ne_bytes(a)).to_ne_bytes()
        }),
        _ => {}
    }
}

/// 출력 표본 하나의 바이트 수.
fn out_sample_bytes(ct: ColorType) -> usize {
    match ct {
        ColorType::L16 | ColorType::La16 | ColorType::Rgb16 | ColorType::Rgba16 => 2,
        ColorType::Rgb32F | ColorType::Rgba32F => 4,
        _ => 1,
    }
}

// 아래 세 함수는 줄 하나(`line`: 채널 평면의 한 줄)를 출력의 한 줄(`out`)에 쓴다. 출력 줄은 호출부가 `chunks_exact_mut`로 잘라 주므로
// 경계 검사가 표본마다가 아니라 줄마다 한 번이다(D-150).

/// 1비트 비트맵: 비트 1이 검정(0), 0이 흰색(255). `out`은 픽셀당 1바이트.
fn store_bitmap(line: &[u8], out: &mut [u8]) {
    for (x, d) in out.iter_mut().enumerate() {
        let bit = line.get(x / 8).is_some_and(|b| b >> (7 - x % 8) & 1 == 1);
        *d = if bit { 0 } else { 255 };
    }
}

/// 색인·CMYK·Lab: 채널 c를 8비트(16비트는 윗바이트)로 줄여 채널 interleaved 줄(`out`, 픽셀당 `nch`바이트)의 c번째에 쓴다.
fn store_derived(line: &[u8], sample: usize, (c, nch): (usize, usize), out: &mut [u8]) {
    for (src, px) in line
        .chunks_exact(sample.max(1))
        .zip(out.chunks_exact_mut(nch.max(1)))
    {
        if let (Some(&v), Some(d)) = (src.first(), px.get_mut(c)) {
            *d = v;
        }
    }
}

/// 그 밖의 모드: 표본(`sample`바이트)을 큰 엔디언에서 네이티브로 바꿔 `outs`의 출력 채널마다 쓴다(`out`은 픽셀당 `out_ch`개 표본).
fn store_direct(line: &[u8], sample: usize, (outs, out_ch): (&[usize], usize), out: &mut [u8]) {
    for &oc in outs {
        match sample {
            1 => scatter::<1>(line, (oc, out_ch), out),
            2 => scatter::<2>(line, (oc, out_ch), out),
            _ => scatter::<4>(line, (oc, out_ch), out),
        }
    }
}

/// `N`바이트 표본을 큰 엔디언에서 네이티브로 바꿔 `out`의 `oc`번째 채널 자리(픽셀당 `out_ch`개)에 쓴다. 표본 단위 검사 없이 반복자로 건넌다.
fn scatter<const N: usize>(line: &[u8], (oc, out_ch): (usize, usize), out: &mut [u8]) {
    let (src, _) = line.as_chunks::<N>();
    let (dst, _) = out.as_chunks_mut::<N>();
    for (d, s) in dst.iter_mut().skip(oc).step_by(out_ch.max(1)).zip(src) {
        *d = *s;
        if cfg!(target_endian = "little") {
            d.reverse();
        }
    }
}

/// 색인·CMYK·Lab의 8비트 채널 버퍼 → 출력(RGB 또는 RGBA 8비트).
fn convert_derived(
    mode: Mode,
    palette: Option<&[u8]>,
    raw: &[u8],
    nch: usize,
    alpha: bool,
    out: &mut [u8],
) -> ImageResult<()> {
    let oc = 3 + usize::from(alpha);
    for (src, dst) in raw.chunks_exact(nch).zip(out.chunks_exact_mut(oc)) {
        let rgb: [u8; 3] = match mode {
            Mode::Indexed => {
                let i = usize::from(*src.first().unwrap_or(&0));
                let p = palette.ok_or_else(|| decode_err(FMT, "palette"))?;
                let at = |plane: usize| p.get(plane * 256 + i).copied().unwrap_or(0);
                [at(0), at(1), at(2)]
            }
            // 저장값은 반전(255 = 잉크 없음)이라 R = C·K/255.
            Mode::Cmyk => {
                let g = |i: usize| u32::from(src.get(i).copied().unwrap_or(0));
                let k = g(3);
                [0, 1, 2].map(|i| u8::try_from((g(i) * k + 127) / 255).unwrap_or(255))
            }
            _ => {
                let g = |i: usize| f32::from(src.get(i).copied().unwrap_or(0));
                lab_to_srgb(g(0) * 100.0 / 255.0, g(1) - 128.0, g(2) - 128.0)
            }
        };
        if let Some(d) = dst.get_mut(..3) {
            d.copy_from_slice(&rgb);
        }
        if alpha && let (Some(d), Some(&a)) = (dst.get_mut(3), src.get(nch - 1)) {
            *d = a;
        }
    }
    Ok(())
}

/// 예약용: 색 변환이 임시 8비트 채널 버퍼를 쓰는 모드면 그 크기(원본 버퍼의 2배까지 잡는다). 머리를 읽지 못하면 0.
pub(super) fn scratch_bytes(bytes: &[u8], native: u64) -> u64 {
    parse_header(bytes).map_or(0, |h| {
        if h.mode.derived() {
            native.saturating_mul(2)
        } else {
            0
        }
    })
}
