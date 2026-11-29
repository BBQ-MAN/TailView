//! 정지 AVIF 연결(M9c·D-119). 디코드는 `avif-decode`(AV1 = rav1d, YUV→RGB). 컨테이너 선검사·방향·색 정보는 `avif_scan.rs`.
//! - 크레이트가 못 하는 것을 우리가 한다: `irot`·`imir`은 방향(`orientation`)으로, `colr` ICC는 `icc_profile`로 돌려준다(크레이트는 둘 다 무시한다).
//! - HDR(`colr` nclx의 전달 함수가 PQ·HLG)은 선형 장면값 f32로 바꿔 돌려준다(BT.2020 원색이면 BT.709로). 이후 `tonemap`이 SDR로 줄인다.
//!   `ColorInfo.transfer`에는 원본 전달 함수를 적는다(`source_transfer`). ICC는 변환이 끝난 값이라 HDR에서는 주지 않는다.
//! - 단색(`av1C`)은 알파가 없으면 L8·L16, 나머지는 RGB(A). 크레이트가 돌려준 변종이 선언과 달라도 우리 표본 변환이 받아 낸다.
//! - 디코드 뒤 크기가 `ispe`와 다르면 손상. 예약은 `scratch_bytes`(둘 중 큰 크기 + 파일 사본, 측정은 D-152).
//! - 알려진 한계: 크레이트가 스레드 수를 정한다(논리 CPU 수, 최대 32)·`clap` 자르기와 `grid`는 적용하지 않는다(D-152).

use super::avif_scan::{AvifMeta, scan};
use super::{Sample, carry, color_type, err};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::pixels::Transfer;
use crate::tonemap::{bt2020_to_bt709, hlg_to_scene, pq_to_scene};
use avif_decode::Image;
use image::{ColorType, ImageDecoder, ImageResult};

pub(super) struct AvifDecoder<'a> {
    bytes: &'a [u8],
    meta: AvifMeta<'a>,
}

impl<'a> AvifDecoder<'a> {
    pub(super) fn new(bytes: &'a [u8], limits: &Limits, whole: bool) -> Result<Self, ViewerError> {
        Ok(Self {
            bytes,
            meta: scan(bytes, limits, whole)?,
        })
    }

    fn hdr(&self) -> bool {
        matches!(self.meta.transfer, Transfer::Pq | Transfer::Hlg)
    }

    fn render(&self, buf: &mut [u8]) -> Result<(), ViewerError> {
        let m = &self.meta;
        let image = avif_decode::Decoder::from_avif(self.bytes)
            .and_then(avif_decode::Decoder::to_image)
            .map_err(map_error)?;
        let (w, h) = dims(&image);
        if (w, h) != (m.width, m.height) {
            return Err(err(
                ErrorKind::Corrupt,
                "AVIF decoded size differs from ispe",
            ));
        }
        let ct = ImageDecoder::color_type(self);
        let out = Out {
            ct,
            hdr: self.hdr(),
            bt2020: m.primaries == 9,
            transfer: m.transfer,
        };
        out.write(&image, buf)
    }
}

/// 변환 대상: 출력 색 형식과 HDR 변환 설정.
struct Out {
    ct: ColorType,
    hdr: bool,
    bt2020: bool,
    transfer: Transfer,
}

impl Out {
    /// 표본 열(8비트 변종은 값이 0..=255, `wide = false`)을 출력 색 형식으로 `buf`에 쓴다.
    fn write(&self, image: &Image, buf: &mut [u8]) -> Result<(), ViewerError> {
        let (pixels, wide) = samples(image);
        let mut chunks = buf.chunks_exact_mut(pixel_bytes(self.ct).max(1));
        for px in pixels {
            let Some(out) = chunks.next() else {
                return Err(err(ErrorKind::Internal, "AVIF output buffer too small"));
            };
            for (dst, src) in out.iter_mut().zip(self.encode(px, wide)) {
                *dst = src;
            }
        }
        Ok(())
    }

    /// 표본 하나를 출력 형식의 바이트로(앞쪽 `bytes_per_pixel`개만 쓰인다).
    fn encode(&self, [r, g, b, a]: [u16; 4], wide: bool) -> [u8; 16] {
        let mut o = [0u8; 16];
        if self.hdr {
            let max = if wide { 65_535.0 } else { 255.0 };
            let [sr, sg, sb] = self.scene([r, g, b], max);
            for (dst, v) in
                o.as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip([sr, sg, sb, f32::from(a) / max])
            {
                dst.copy_from_slice(&v.to_ne_bytes());
            }
            return o;
        }
        let to8 = |v: u16| if wide { (v >> 8) as u8 } else { v as u8 };
        let to16 = |v: u16| if wide { v } else { v.saturating_mul(257) };
        if matches!(self.ct, ColorType::L8 | ColorType::Rgb8 | ColorType::Rgba8) {
            for (dst, v) in o.iter_mut().zip([r, g, b, a]) {
                *dst = to8(v);
            }
            if self.ct == ColorType::L8 {
                return o;
            }
        } else {
            for (dst, v) in o.as_chunks_mut::<2>().0.iter_mut().zip([r, g, b, a]) {
                dst.copy_from_slice(&to16(v).to_ne_bytes());
            }
        }
        o
    }

    /// PQ·HLG 신호 → 선형 장면값(BT.709 원색).
    fn scene(&self, rgb: [u16; 3], max: f32) -> [f32; 3] {
        let f = |v: u16| {
            let s = f32::from(v) / max;
            if self.transfer == Transfer::Pq {
                pq_to_scene(s)
            } else {
                hlg_to_scene(s)
            }
        };
        let lin = [f(rgb[0]), f(rgb[1]), f(rgb[2])];
        if self.bt2020 {
            bt2020_to_bt709(lin)
        } else {
            lin
        }
    }
}

fn pixel_bytes(ct: ColorType) -> usize {
    usize::from(ct.bytes_per_pixel())
}

fn dims(image: &Image) -> (u32, u32) {
    let (w, h) = match image {
        Image::Rgb8(i) => (i.width(), i.height()),
        Image::Rgb16(i) => (i.width(), i.height()),
        Image::Rgba8(i) => (i.width(), i.height()),
        Image::Rgba16(i) => (i.width(), i.height()),
        Image::Gray8(i) => (i.width(), i.height()),
        Image::Gray16(i) => (i.width(), i.height()),
    };
    (
        u32::try_from(w).unwrap_or(u32::MAX),
        u32::try_from(h).unwrap_or(u32::MAX),
    )
}

/// 모든 변종을 RGBA `[u16; 4]` 표본 열로 본다(8비트 변종은 값이 0..=255라 `wide = false`). 알파 없는 변종은 알파 가득.
fn samples(image: &Image) -> (Box<dyn Iterator<Item = [u16; 4]> + '_>, bool) {
    match image {
        Image::Rgb8(i) => (
            Box::new(
                i.pixels()
                    .map(|p| [p.r.into(), p.g.into(), p.b.into(), 255]),
            ),
            false,
        ),
        Image::Rgba8(i) => (
            Box::new(
                i.pixels()
                    .map(|p| [p.r.into(), p.g.into(), p.b.into(), p.a.into()]),
            ),
            false,
        ),
        Image::Gray8(i) => (
            Box::new(
                i.pixels()
                    .map(|p| [p.value().into(), p.value().into(), p.value().into(), 255]),
            ),
            false,
        ),
        Image::Rgb16(i) => (Box::new(i.pixels().map(|p| [p.r, p.g, p.b, 65_535])), true),
        Image::Rgba16(i) => (Box::new(i.pixels().map(|p| [p.r, p.g, p.b, p.a])), true),
        Image::Gray16(i) => (
            Box::new(
                i.pixels()
                    .map(|p| [p.value(), p.value(), p.value(), 65_535]),
            ),
            true,
        ),
    }
}

/// `avif-decode` 오류를 종류로 나눈다: 지원 밖은 `UnsupportedFormat`, 메모리 모자람은 `OutOfMemory`, 나머지는 손상.
fn map_error(e: avif_decode::Error) -> ViewerError {
    let detail: String = e.to_string().chars().take(200).collect();
    match e {
        avif_decode::Error::Unsupported(_) => err(ErrorKind::UnsupportedFormat, detail),
        avif_decode::Error::Io(io) if io.kind() == std::io::ErrorKind::OutOfMemory => {
            err(ErrorKind::OutOfMemory, detail)
        }
        _ => err(ErrorKind::Corrupt, detail),
    }
}

impl ImageDecoder for AvifDecoder<'_> {
    fn dimensions(&self) -> (u32, u32) {
        (self.meta.width, self.meta.height)
    }

    fn color_type(&self) -> ColorType {
        let m = &self.meta;
        if self.hdr() {
            return color_type(false, m.alpha, Sample::F32);
        }
        let sample = if m.depth > 8 { Sample::U16 } else { Sample::U8 };
        color_type(m.mono && !m.alpha, m.alpha, sample)
    }

    fn icc_profile(&mut self) -> ImageResult<Option<Vec<u8>>> {
        Ok(self.meta.icc.filter(|_| !self.hdr()).map(<[u8]>::to_vec))
    }

    fn orientation(&mut self) -> ImageResult<image::metadata::Orientation> {
        Ok(
            image::metadata::Orientation::from_exif(self.meta.orientation.to_exif())
                .unwrap_or(image::metadata::Orientation::NoTransforms),
        )
    }

    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        self.render(buf).map_err(carry)
    }

    boxed_read_image!();
}

/// 원본 전달 함수(`ColorInfo.transfer`에 적는다). 컨테이너를 못 읽으면 sRGB.
pub(super) fn source_transfer(bytes: &[u8], limits: &Limits) -> Transfer {
    scan(bytes, limits, true).map_or(Transfer::Srgb, |m| m.transfer)
}

/// `plan`에 더할 크레이트 내부 임시 바이트(실측 계수는 D-152). 파일 사본 + 프레임 버퍼·변환 사본(둘 중 큰 크기 기준).
pub(super) fn scratch_bytes(bytes: &[u8], width: u32, height: u32) -> u64 {
    let Ok(m) = scan(bytes, &Limits::default(), false) else {
        return u64::MAX / 4;
    };
    let px = (u64::from(width) * u64::from(height))
        .max(m.seq_max.map_or(0, |(w, h)| u64::from(w) * u64::from(h)));
    let per_pixel = if m.depth > 8 {
        PER_PIXEL_WIDE
    } else {
        PER_PIXEL_8
    };
    FIXED
        .saturating_add(FILE_COPIES.saturating_mul(m.data_end))
        .saturating_add(px.saturating_mul(per_pixel))
}

/// 파일 바이트 위에 크레이트가 더 만드는 사본 수(`mdat` 복사·주 항목 복사·rav1d 입력 복사).
const FILE_COPIES: u64 = 2;
/// 작은 그림에서도 rav1d 문맥·스레드별 버퍼가 100~500 KB 든다(스레드 수는 크레이트가 정한다: 여유로 2 MiB).
const FIXED: u64 = 2 << 20;
/// 실측(D-152): 8비트 RGB 노이즈 4096x2048 0.52·알파 노이즈 2048x1024 0.78·10비트 0.58(계획 대비 최고점). 가장 높은 알파 0.78 위로 잡았다.
const PER_PIXEL_8: u64 = 12;
const PER_PIXEL_WIDE: u64 = 20;
