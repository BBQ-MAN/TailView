//! DDS 디코더(M9a·D-117·D-127): `ddsfile`로 머리를 직접 읽고(크기·형식을 디코드 전에 `plan`이 검사하게 알려 준다), 첫 면·첫 밉
//! 레벨(3D는 첫 슬라이스)만 `image_dds`로 푼다. BC1~BC7·비압축 형식은 RGBA8, BC6H·부동소수점 형식은 RGBA32F로 내놓고
//! 호출 쪽이 톤 매핑한다. 파일 전체를 `Dds::read`로 복사하지 않고 머리만 읽어 표면 바이트를 빌린다.

use super::{decode_err, len64};
use crate::error::{ErrorKind, ViewerError};
use image::error::{ImageFormatHint, UnsupportedError, UnsupportedErrorKind};
use image::{ColorType, ImageDecoder, ImageError, ImageResult};
use image_dds::ddsfile::{FourCC, Header, Header10};
use image_dds::{ImageFormat as Fmt, Surface};
use std::io::Read as _;

const FMT: &str = "DDS";

pub(super) struct DdsDecoder<'a> {
    width: u32,
    height: u32,
    format: Fmt,
    /// 표면 바이트(머리 다음부터 파일 끝까지: 첫 면의 첫 밉이 맨 앞이다).
    data: &'a [u8],
}

/// 부동소수점으로 풀어 톤 매핑해야 하는 형식인가.
fn is_float(f: Fmt) -> bool {
    matches!(
        f,
        Fmt::BC6hRgbUfloat
            | Fmt::BC6hRgbSfloat
            | Fmt::Rgba16Float
            | Fmt::Rgba32Float
            | Fmt::Rgb32Float
            | Fmt::R16Float
            | Fmt::Rg16Float
            | Fmt::R32Float
            | Fmt::Rg32Float
    )
}

/// 첫 밉 한 면의 바이트 수(블록 압축은 4x4 블록 단위로 올림). 넘치면 `None`.
fn base_bytes(f: Fmt, w: u32, h: u32) -> Option<u64> {
    let (block, size) = match f {
        Fmt::BC1RgbaUnorm | Fmt::BC1RgbaUnormSrgb | Fmt::BC4RUnorm | Fmt::BC4RSnorm => (4, 8),
        Fmt::BC2RgbaUnorm
        | Fmt::BC2RgbaUnormSrgb
        | Fmt::BC3RgbaUnorm
        | Fmt::BC3RgbaUnormSrgb
        | Fmt::BC5RgUnorm
        | Fmt::BC5RgSnorm
        | Fmt::BC6hRgbUfloat
        | Fmt::BC6hRgbSfloat
        | Fmt::BC7RgbaUnorm
        | Fmt::BC7RgbaUnormSrgb => (4, 16),
        Fmt::R8Unorm | Fmt::R8Snorm => (1, 1),
        Fmt::Rg8Unorm
        | Fmt::Rg8Snorm
        | Fmt::Bgra4Unorm
        | Fmt::Bgr5A1Unorm
        | Fmt::R16Unorm
        | Fmt::R16Snorm
        | Fmt::R16Float => (1, 2),
        Fmt::Bgr8Unorm => (1, 3),
        Fmt::Rgba8Unorm
        | Fmt::Rgba8UnormSrgb
        | Fmt::Rgba8Snorm
        | Fmt::Bgra8Unorm
        | Fmt::Bgra8UnormSrgb
        | Fmt::Rg16Unorm
        | Fmt::Rg16Snorm
        | Fmt::Rg16Float
        | Fmt::R32Float => (1, 4),
        Fmt::Rgba16Float | Fmt::Rgba16Unorm | Fmt::Rgba16Snorm | Fmt::Rg32Float => (1, 8),
        Fmt::Rgb32Float => (1, 12),
        Fmt::Rgba32Float => (1, 16),
        // `ImageFormat`은 non_exhaustive: 모르는 형식(크레이트 판을 올렸을 때)은 크기를 몰라 거부한다.
        _ => return None,
    };
    u64::from(w.div_ceil(block))
        .checked_mul(u64::from(h.div_ceil(block)))?
        .checked_mul(size)
}

impl<'a> DdsDecoder<'a> {
    pub(super) fn new(bytes: &'a [u8], whole: bool) -> Result<Self, ViewerError> {
        let bad = |why: &str| ViewerError::new(ErrorKind::Corrupt, why.to_owned());
        let mut cur = std::io::Cursor::new(bytes);
        let mut magic = [0u8; 4];
        cur.read_exact(&mut magic)
            .map_err(|_| bad("DDS: short header"))?;
        if &magic != b"DDS " {
            return Err(bad("DDS: magic"));
        }
        let header = Header::read(&mut cur).map_err(|e| bad(&format!("DDS: {e}")))?;
        let header10 = if header.spf.fourcc == Some(FourCC(FourCC::DX10)) {
            Some(Header10::read(&mut cur).map_err(|e| bad(&format!("DDS: {e}")))?)
        } else {
            None
        };
        let offset = usize::try_from(cur.position()).unwrap_or(usize::MAX);
        let data = bytes.get(offset..).unwrap_or_default();
        let (width, height) = (header.width, header.height);
        // image_dds가 `width * height`를 u32로 곱한다(릴리스에서 래핑): `plan`을 거치지 않는 호출에서도 안전하도록 여기서 막는다.
        if u64::from(width) * u64::from(height) > u64::from(u32::MAX) {
            return Err(ViewerError::new(
                ErrorKind::TooLarge,
                "DDS: pixel count exceeds u32",
            ));
        }
        // 형식 판별은 데이터 없는 껍데기 `Dds`로 한다.
        let shell = image_dds::ddsfile::Dds {
            header,
            header10,
            data: Vec::new(),
        };
        let format = image_dds::dds_image_format(&shell).map_err(|i| {
            ViewerError::new(
                ErrorKind::UnsupportedFormat,
                format!("DDS format {:?}/{:?}/{:?}", i.dxgi, i.d3d, i.fourcc),
            )
        })?;
        if whole {
            // 첫 면·첫 밉의 표면이 입력에 다 있어야 한다(없으면 버퍼를 잡기 전에 거부).
            let need = base_bytes(format, width, height)
                .ok_or_else(|| bad("DDS: unknown or overflowing surface size"))?;
            if len64(data.len()) < need {
                return Err(bad("DDS: data shorter than the declared surface"));
            }
        }
        Ok(Self {
            width,
            height,
            format,
            data,
        })
    }

    fn float(&self) -> bool {
        is_float(self.format)
    }
}

impl ImageDecoder for DdsDecoder<'_> {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn color_type(&self) -> ColorType {
        if self.float() {
            ColorType::Rgba32F
        } else {
            ColorType::Rgba8
        }
    }

    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        // 첫 면·첫 밉·첫 슬라이스만 푼다(배열·큐브맵·3D의 나머지는 건드리지 않는다).
        let surface = Surface {
            width: self.width,
            height: self.height,
            depth: 1,
            layers: 1,
            mipmaps: 1,
            image_format: self.format,
            data: self.data,
        };
        let unsupported = |e: image_dds::error::SurfaceError| match e {
            image_dds::error::SurfaceError::UnsupportedDdsFormat(_) => {
                ImageError::Unsupported(UnsupportedError::from_format_and_kind(
                    ImageFormatHint::Name(FMT.into()),
                    UnsupportedErrorKind::GenericFeature("DDS format".into()),
                ))
            }
            other => decode_err(FMT, &other.to_string()),
        };
        if self.float() {
            let out = surface.decode_rgbaf32().map_err(unsupported)?;
            if out.data.len().checked_mul(4) != Some(buf.len()) {
                return Err(decode_err(FMT, "DDS: decoded size"));
            }
            for (dst, v) in buf.as_chunks_mut::<4>().0.iter_mut().zip(out.data.iter()) {
                *dst = v.to_ne_bytes();
            }
        } else {
            let out = surface.decode_rgba8().map_err(unsupported)?;
            if out.data.len() != buf.len() {
                return Err(decode_err(FMT, "DDS: decoded size"));
            }
            buf.copy_from_slice(&out.data);
        }
        Ok(())
    }

    boxed_read_image!();
}
