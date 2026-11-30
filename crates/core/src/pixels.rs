//! 디코드 결과 타입(architecture.md "디코드 결과"). M1은 `Rgba8`·`Still`만 만든다.

use crate::orientation::Orientation;
use std::sync::Arc;

/// 픽셀 형식. 알파는 항상 직선(곱하지 않은) 알파.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PixelFormat {
    Rgba8,
    Rgba16,
    RgbaF16,
}

impl PixelFormat {
    /// 한 픽셀의 바이트 수.
    pub fn bytes_per_pixel(self) -> u64 {
        match self {
            Self::Rgba8 => 4,
            Self::Rgba16 | Self::RgbaF16 => 8,
        }
    }
}

/// 형식 태그가 붙은 픽셀 바이트.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelBuffer {
    pub format: PixelFormat,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

impl PixelBuffer {
    /// `Rgba8` 버퍼의 (x, y) 픽셀. 범위 밖이거나 형식이 다르면 `None`.
    pub fn rgba8_at(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if self.format != PixelFormat::Rgba8 || x >= self.width || y >= self.height {
            return None;
        }
        let i = (usize::try_from(y)
            .ok()?
            .checked_mul(usize::try_from(self.width).ok()?)?
            .checked_add(usize::try_from(x).ok()?)?)
        .checked_mul(4)?;
        self.bytes.get(i..i.checked_add(4)?)?.try_into().ok()
    }
}

/// 전달 함수.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Transfer {
    #[default]
    Srgb,
    Linear,
    Pq,
    Hlg,
}

/// 색 정보. ICC는 상한(S7) 이하일 때만 채운다.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ColorInfo {
    pub icc: Option<Arc<[u8]>>,
    pub transfer: Transfer,
    pub gain_map: bool,
    /// 픽셀이 모니터 색공간이다(`Display` 모드에서 `color::to_target`이 모니터 프로파일로 바꿨다, D-197). 내보내기(복사·저장)는
    /// 이 값이 참일 때만 sRGB로 되돌린다. 애니메이션 프레임·SVG·변환하지 못한 이미지는 거짓이다.
    pub display_space: bool,
}

/// 캐시 수준. `Screen`은 화면에 맞게 줄인 본, `Full`은 원본 크기.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Screen,
    Full,
}

pub use crate::animation::AnimationHandle;

/// 프레임. M1은 `Still`만 만든다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frames {
    Still(PixelBuffer),
    Animated(AnimationHandle),
}

/// 디코드 결과 한 장. EXIF 방향은 픽셀에 적용하지 않고 `orientation`으로 넘긴다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedImage {
    pub frames: Frames,
    /// 버퍼의 크기(`Screen`이면 줄어든 크기).
    pub width: u32,
    pub height: u32,
    /// 원본 이미지 크기(100% 배율 기준).
    pub source_width: u32,
    pub source_height: u32,
    pub color: ColorInfo,
    pub orientation: Orientation,
    pub level: Level,
}

impl DecodedImage {
    /// 정지 이미지의 픽셀. 애니메이션이면 `None`(0번 프레임은 `AnimationHandle::poster`).
    pub fn still(&self) -> Option<&PixelBuffer> {
        match &self.frames {
            Frames::Still(p) => Some(p),
            Frames::Animated(_) => None,
        }
    }

    /// 애니메이션이면 그 핸들.
    pub fn animation(&self) -> Option<&AnimationHandle> {
        match &self.frames {
            Frames::Animated(a) => Some(a),
            Frames::Still(_) => None,
        }
    }

    /// 화면에 올릴 텍스처 한 장의 바이트(애니메이션은 캔버스 × 4, 프레임이 바뀌어도 같다).
    pub fn texture_bytes(&self) -> u64 {
        match &self.frames {
            Frames::Still(p) => p.bytes.len() as u64,
            Frames::Animated(a) => a.frame_bytes(),
        }
    }

    /// 캐시가 세는 바이트 수. 애니메이션은 파일 바이트 + 포스터(풀린 프레임은 보는 동안 따로 예약한다).
    pub fn byte_size(&self) -> u64 {
        let icc = self.color.icc.as_ref().map_or(0, |i| i.len() as u64);
        match &self.frames {
            Frames::Still(p) => p.bytes.len() as u64 + icc,
            Frames::Animated(a) => a.retained_bytes() + icc,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf() -> PixelBuffer {
        PixelBuffer {
            format: PixelFormat::Rgba8,
            width: 2,
            height: 1,
            bytes: vec![1, 2, 3, 4, 5, 6, 7, 8],
        }
    }

    #[test]
    fn rgba8_at_reads_pixels_and_rejects_out_of_range() {
        let b = buf();
        assert_eq!(b.rgba8_at(1, 0), Some([5, 6, 7, 8]));
        assert_eq!(b.rgba8_at(2, 0), None);
        assert_eq!(b.rgba8_at(0, 1), None);
        let short = PixelBuffer {
            bytes: vec![1, 2, 3],
            ..b
        };
        assert_eq!(short.rgba8_at(0, 0), None);
    }

    #[test]
    fn byte_size_counts_pixels_and_icc() {
        let img = DecodedImage {
            frames: Frames::Still(buf()),
            width: 2,
            height: 1,
            source_width: 2,
            source_height: 1,
            color: ColorInfo {
                icc: Some(Arc::from(vec![0u8; 10])),
                ..ColorInfo::default()
            },
            orientation: Orientation::Normal,
            level: Level::Full,
        };
        assert_eq!(img.byte_size(), 18);
        assert_eq!(PixelFormat::RgbaF16.bytes_per_pixel(), 8);
    }
}
