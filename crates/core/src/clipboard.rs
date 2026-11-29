//! 클립보드·화면 저장용 이미지 처리(M8 #K7 #K8 #A4). 코어는 클립보드를 모른다: 여기는 **픽셀 버퍼를 만들고 검사하는 것**뿐이고
//! 실제 클립보드 읽기·쓰기는 UI 크레이트가 한다(`Effect`). 들어오는 비트맵(다른 앱이 복사한 이미지)은 적대적 입력이라 크기·
//! 픽셀 수·버퍼 상한(`Limits`)을 **할당 전에** 검사하고, 0 크기·잘못된 stride·모자란 데이터는 거부한다.
//! 나가는 이미지는 EXIF·GPS 같은 메타데이터를 담지 않는다(인코더가 쓰지 않는다).

use crate::error::{ErrorKind, ViewerError};
use crate::fileops::{Collision, validate_file_name, write_bytes};
use crate::limits::Limits;
use crate::orientation::Orientation;
use crate::pixels::{PixelBuffer, PixelFormat};
use crate::thumb::make::{orient, rgba_len, shrink};
use crate::view::{Rect, Vec2};
use image::{ExtendedColorType, ImageEncoder};
use std::path::{Path, PathBuf};

/// 곧은(straight) 알파의 촘촘한 RGBA8 이미지(클립보드·저장에 주고받는 모양).
#[derive(Clone, PartialEq, Eq)]
pub struct ClipImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for ClipImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ClipImage({}x{})", self.width, self.height)
    }
}

fn err(kind: ErrorKind, why: &str) -> ViewerError {
    ViewerError::new(kind, why)
}

/// 크기를 상한과 대조하고 RGBA 바이트 수를 돌려준다(곱셈은 검사한다).
fn check_dims(w: u32, h: u32, limits: &Limits) -> Result<usize, ViewerError> {
    if w == 0 || h == 0 {
        return Err(err(ErrorKind::Corrupt, "empty image"));
    }
    let px = u64::from(w) * u64::from(h);
    let bytes = px.checked_mul(4);
    if w > limits.max_side()
        || h > limits.max_side()
        || px > limits.max_pixels()
        || bytes.is_none_or(|b| b > limits.max_buffer_bytes())
    {
        return Err(err(ErrorKind::TooLarge, "image exceeds limits"));
    }
    rgba_len(w, h).ok_or_else(|| err(ErrorKind::TooLarge, "image exceeds limits"))
}

impl ClipImage {
    /// (x, y) 픽셀.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (usize::try_from(y).ok()? * usize::try_from(self.width).ok()?
            + usize::try_from(x).ok()?)
            * 4;
        self.rgba.get(i..i + 4)?.try_into().ok()
    }

    /// 다른 앱에서 받은 비트맵(RGBA8, 줄 간격 `stride`바이트)을 검사해 촘촘한 이미지로 옮긴다(#A4).
    pub fn from_clipboard(
        width: u32,
        height: u32,
        stride: usize,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<Self, ViewerError> {
        let total = check_dims(width, height, limits)?;
        let row = usize::try_from(width).ok().and_then(|w| w.checked_mul(4));
        let rows_before = usize::try_from(height - 1).ok();
        let (Some(row), Some(rows_before)) = (row, rows_before) else {
            return Err(err(ErrorKind::TooLarge, "image exceeds limits"));
        };
        let needed = stride
            .checked_mul(rows_before)
            .and_then(|n| n.checked_add(row));
        if stride < row || needed.is_none_or(|n| n > bytes.len()) {
            return Err(err(ErrorKind::Corrupt, "bad stride or short data"));
        }
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(total)
            .map_err(|_| err(ErrorKind::OutOfMemory, "clipboard image"))?;
        for y in 0..=rows_before {
            let start = y * stride; // needed ≤ bytes.len() 이므로 넘치지 않는다
            let line = bytes
                .get(start..start + row)
                .ok_or_else(|| err(ErrorKind::Corrupt, "short data"))?;
            rgba.extend_from_slice(line);
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    /// 디코드된 버퍼에 방향(EXIF × 사용자 회전)을 적용한 이미지(#K7 이미지 복사).
    pub fn from_buffer(
        buf: &PixelBuffer,
        o: Orientation,
        limits: &Limits,
    ) -> Result<Self, ViewerError> {
        check_buffer(buf)?;
        check_dims(buf.width, buf.height, limits)?;
        let (rgba, width, height) = orient(&buf.bytes, (buf.width, buf.height), o)
            .ok_or_else(|| err(ErrorKind::OutOfMemory, "orientation"))?;
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    /// 필드가 공개라 크기와 버퍼 길이가 어긋난 값이 올 수 있다: 인코더가 단언으로 패닉하기 전에 거른다(Rust 리뷰 M-7).
    fn check_consistent(&self) -> Result<(), ViewerError> {
        let want = rgba_len(self.width, self.height);
        if self.width == 0 || self.height == 0 || want != Some(self.rgba.len()) {
            return Err(err(ErrorKind::Corrupt, "image buffer size mismatch"));
        }
        Ok(())
    }

    /// PNG(메타데이터 없음).
    pub fn to_png(&self) -> Result<Vec<u8>, ViewerError> {
        self.check_consistent()?;
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(
                &self.rgba,
                self.width,
                self.height,
                ExtendedColorType::Rgba8,
            )
            .map_err(|_| err(ErrorKind::Internal, "png encode"))?;
        Ok(out)
    }

    /// JPEG(메타데이터 없음). 투명은 흰색 위에 합성한다.
    pub fn to_jpeg(&self, quality: u8) -> Result<Vec<u8>, ViewerError> {
        self.check_consistent()?;
        let mut rgb = Vec::new();
        rgb.try_reserve_exact(self.rgba.len() / 4 * 3)
            .map_err(|_| err(ErrorKind::OutOfMemory, "jpeg buffer"))?;
        for &[r, g, b, a] in self.rgba.as_chunks::<4>().0 {
            let a = u32::from(a);
            for c in [r, g, b] {
                rgb.push(((u32::from(c) * a + 255 * (255 - a)) / 255) as u8);
            }
        }
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100))
            .write_image(&rgb, self.width, self.height, ExtendedColorType::Rgb8)
            .map_err(|_| err(ErrorKind::Internal, "jpeg encode"))?;
        Ok(out)
    }
}

fn check_buffer(buf: &PixelBuffer) -> Result<(), ViewerError> {
    if buf.format != PixelFormat::Rgba8 {
        return Err(err(ErrorKind::UnsupportedFormat, "needs Rgba8"));
    }
    if rgba_len(buf.width, buf.height) != Some(buf.bytes.len()) || buf.width == 0 || buf.height == 0
    {
        return Err(err(
            ErrorKind::Corrupt,
            "pixel buffer does not match its size",
        ));
    }
    Ok(())
}

/// 방향을 적용한 이미지 픽셀 좌표의 직사각형.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// 화면에 **보이는 부분**: 방향이 적용된 `dw×dh` 이미지가 뷰포트 좌표의 `rect`(논리 픽셀)에 놓여 있고 뷰포트가
/// `viewport` 크기일 때, 이미지 안의 보이는 영역과 화면 픽셀(× 배율)로 나온 출력 크기. 아무것도 안 보이거나 값이 비정상이거나
/// 출력이 상한을 넘으면 `None`.
pub fn visible_region(
    dw: u32,
    dh: u32,
    rect: Rect,
    viewport: Vec2,
    pixels_per_point: f32,
    limits: &Limits,
) -> Option<(Region, (u32, u32))> {
    let vals = [
        rect.min.x,
        rect.min.y,
        rect.size.x,
        rect.size.y,
        viewport.x,
        viewport.y,
        pixels_per_point,
    ];
    let positive = [
        rect.size.x,
        rect.size.y,
        viewport.x,
        viewport.y,
        pixels_per_point,
    ];
    if dw == 0
        || dh == 0
        || !vals.iter().all(|v| v.is_finite())
        || positive.iter().any(|v| *v <= 0.0)
    {
        return None;
    }
    let (sx, sy) = (rect.size.x / dw as f32, rect.size.y / dh as f32);
    let (vx0, vx1) = (
        rect.min.x.max(0.0),
        (rect.min.x + rect.size.x).min(viewport.x),
    );
    let (vy0, vy1) = (
        rect.min.y.max(0.0),
        (rect.min.y + rect.size.y).min(viewport.y),
    );
    if vx1 <= vx0 || vy1 <= vy0 {
        return None;
    }
    let span = |lo: f32, hi: f32, origin: f32, scale: f32, max: u32| {
        let a = (((lo - origin) / scale).floor().max(0.0) as u32).min(max);
        let b = (((hi - origin) / scale).ceil().max(0.0) as u32).min(max);
        (a, b.max(a + 1).min(max))
    };
    let (x0, x1) = span(vx0, vx1, rect.min.x, sx, dw);
    let (y0, y1) = span(vy0, vy1, rect.min.y, sy, dh);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let out = |len: f32| ((len * pixels_per_point).round().max(1.0)) as u32;
    let (ow, oh) = (out(vx1 - vx0), out(vy1 - vy0));
    check_dims(ow, oh, limits).ok()?;
    Some((
        Region {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        },
        (ow, oh),
    ))
}

const ALL: [Orientation; 8] = [
    Orientation::Normal,
    Orientation::FlipH,
    Orientation::Rotate180,
    Orientation::FlipV,
    Orientation::Transpose,
    Orientation::Rotate90,
    Orientation::Transverse,
    Orientation::Rotate270,
];

/// 방향 `o`를 되돌리는 방향.
fn inverse(o: Orientation) -> Orientation {
    ALL.into_iter()
        .find(|i| [(1, 2), (2, -1)].iter().all(|&p| i.apply(o.apply(p)) == p))
        .unwrap_or(Orientation::Normal)
}

/// 보이는 그대로의 이미지: 보이는 영역만 원본 버퍼에서 잘라(방향을 적용하기 전에 자르므로 큰 이미지도 메모리를 아낀다)
/// 방향을 적용하고 화면 픽셀 크기로 맞춘다. 보이는 것이 없으면 `NotFound`.
pub fn render_visible(
    buf: &PixelBuffer,
    o: Orientation,
    rect: Rect,
    viewport: Vec2,
    pixels_per_point: f32,
    limits: &Limits,
) -> Result<ClipImage, ViewerError> {
    check_buffer(buf)?;
    let (dw, dh) = o.display_size(buf.width, buf.height);
    let (region, (ow, oh)) = visible_region(dw, dh, rect, viewport, pixels_per_point, limits)
        .ok_or_else(|| err(ErrorKind::NotFound, "nothing visible"))?;
    // 보이는 영역의 두 모서리 픽셀을 원본 좌표로 되돌려 원본 직사각형을 얻는다.
    let inv = inverse(o);
    let to_src = |px: u32, py: u32| -> Option<(i64, i64)> {
        let (cx, cy) = (
            2 * i64::from(px) + 1 - i64::from(dw),
            2 * i64::from(py) + 1 - i64::from(dh),
        );
        let (sx, sy) = inv.apply((i32::try_from(cx).ok()?, i32::try_from(cy).ok()?));
        Some((
            (i64::from(sx) + i64::from(buf.width) - 1) / 2,
            (i64::from(sy) + i64::from(buf.height) - 1) / 2,
        ))
    };
    let (a, b) = (
        to_src(region.x, region.y),
        to_src(region.x + region.w - 1, region.y + region.h - 1),
    );
    let ((ax, ay), (bx, by)) = a.zip(b).ok_or_else(|| err(ErrorKind::Internal, "region"))?;
    let (x0, x1) = (ax.min(bx), ax.max(bx));
    let (y0, y1) = (ay.min(by), ay.max(by));
    let (cw, ch) = (
        u32::try_from(x1 - x0 + 1).map_err(|_| err(ErrorKind::Internal, "crop"))?,
        u32::try_from(y1 - y0 + 1).map_err(|_| err(ErrorKind::Internal, "crop"))?,
    );
    let mut crop = Vec::new();
    crop.try_reserve_exact(rgba_len(cw, ch).unwrap_or(usize::MAX))
        .map_err(|_| err(ErrorKind::OutOfMemory, "crop"))?;
    let row = |y: i64| -> Option<&[u8]> {
        let start = (usize::try_from(y).ok()? * usize::try_from(buf.width).ok()?
            + usize::try_from(x0).ok()?)
            * 4;
        buf.bytes.get(start..start + usize::try_from(cw).ok()? * 4)
    };
    for y in y0..=y1 {
        crop.extend_from_slice(row(y).ok_or_else(|| err(ErrorKind::Corrupt, "crop row"))?);
    }
    let (oriented, rw, rh) =
        orient(&crop, (cw, ch), o).ok_or_else(|| err(ErrorKind::OutOfMemory, "orientation"))?;
    if (rw, rh) != (region.w, region.h) {
        return Err(err(ErrorKind::Internal, "crop size"));
    }
    let rgba = if (rw, rh) == (ow, oh) {
        oriented
    } else {
        shrink(&oriented, (rw, rh), (ow, oh))?
    };
    Ok(ClipImage {
        width: ow,
        height: oh,
        rgba,
    })
}

/// 저장 형식.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFormat {
    Png,
    Jpeg,
}

impl SaveFormat {
    /// 파일 이름의 확장자로 정한다(`png`·`jpg`·`jpeg`, 대소문자 무시).
    pub fn from_name(name: &str) -> Option<Self> {
        match Path::new(name)
            .extension()?
            .to_str()?
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            _ => None,
        }
    }
}

/// 이미지를 파일로 저장한다(원자적 쓰기). `replace`가 거짓이면 같은 이름이 있을 때 `AlreadyExists`(UI가 덮어쓰기를 물은 뒤
/// 참으로 다시 부른다). 형식은 확장자가 정한다.
pub fn save_image(img: &ClipImage, path: &Path, replace: bool) -> Result<PathBuf, ViewerError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| err(ErrorKind::BadName, "no file name"))?;
    validate_file_name(name).map_err(crate::fileops::NameProblem::to_error)?;
    let fmt = SaveFormat::from_name(name)
        .ok_or_else(|| err(ErrorKind::UnsupportedFormat, "save extension"))?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // 덮어쓰지 않는 저장은 큰 이미지를 인코딩하기 전에 이름이 이미 있는지부터 본다(확정은 `write_bytes`가 다시 한다).
    if !replace && std::fs::symlink_metadata(crate::fileops::long_path(&dir.join(name))).is_ok() {
        return Err(err(ErrorKind::AlreadyExists, "name taken"));
    }
    let bytes = match fmt {
        SaveFormat::Png => img.to_png()?,
        SaveFormat::Jpeg => img.to_jpeg(92)?,
    };
    let collision = if replace {
        Collision::Replace
    } else {
        Collision::Fail
    };
    write_bytes(dir, name, &bytes, collision).map(|w| w.path)
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
