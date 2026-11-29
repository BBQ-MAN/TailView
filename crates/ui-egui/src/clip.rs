//! 클립보드(M8b, K7·A4). OS 클립보드는 `arboard`(UI 전용, D-108·D-111)이고 코어는 `Effect`로만 말한다. 시험은 `ClipboardPort`를
//! 바꿔 끼운다. 읽은 비트맵은 곧바로 코어 `ClipImage::from_clipboard`(상한·stride 검사)를 거친다.

use std::path::PathBuf;
use tailview_core::{ClipImage, ErrorKind, ViewerError};

/// 클립보드에서 받은 비트맵(RGBA8, 줄 간격 = `width * 4`). 검증은 `ClipImage::from_clipboard`가 한다.
#[derive(Debug)]
pub struct RawBitmap {
    pub width: usize,
    pub height: usize,
    pub bytes: Vec<u8>,
}

/// 쓰는 쪽이 바꿔 끼울 수 있는 클립보드.
pub trait ClipboardPort: Send {
    fn set_image(&mut self, image: &ClipImage) -> Result<(), ViewerError>;
    fn set_files(&mut self, files: &[PathBuf]) -> Result<(), ViewerError>;
    /// 이미지가 없으면 `NotFound`.
    fn get_image(&mut self) -> Result<RawBitmap, ViewerError>;
}

/// 실제 OS 클립보드. 호출마다 핸들을 새로 연다(오래 쥐지 않는다).
#[derive(Debug, Default)]
pub struct SystemClipboard;

fn kind_of(e: &arboard::Error) -> ErrorKind {
    match e {
        arboard::Error::ContentNotAvailable => ErrorKind::NotFound,
        arboard::Error::ClipboardOccupied => ErrorKind::Busy,
        arboard::Error::ClipboardNotSupported => ErrorKind::UnsupportedFormat,
        _ => ErrorKind::Internal,
    }
}

/// 원문(경로가 섞일 수 있다)은 버리고 종류만 남긴다.
fn fail(e: &arboard::Error) -> ViewerError {
    ViewerError::new(kind_of(e), "clipboard")
}

impl ClipboardPort for SystemClipboard {
    fn set_image(&mut self, image: &ClipImage) -> Result<(), ViewerError> {
        let mut c = arboard::Clipboard::new().map_err(|e| fail(&e))?;
        c.set_image(arboard::ImageData {
            width: image.width as usize,
            height: image.height as usize,
            bytes: std::borrow::Cow::Borrowed(&image.rgba),
        })
        .map_err(|e| fail(&e))
    }

    fn set_files(&mut self, files: &[PathBuf]) -> Result<(), ViewerError> {
        let mut c = arboard::Clipboard::new().map_err(|e| fail(&e))?;
        c.set().file_list(files).map_err(|e| fail(&e))
    }

    fn get_image(&mut self) -> Result<RawBitmap, ViewerError> {
        let mut c = arboard::Clipboard::new().map_err(|e| fail(&e))?;
        let img = c.get_image().map_err(|e| fail(&e))?;
        Ok(RawBitmap {
            width: img.width,
            height: img.height,
            bytes: img.bytes.into_owned(),
        })
    }
}

/// 받은 비트맵을 코어 상한으로 검사해 PNG 바이트로 만든다(작업 스레드에서 부른다). 줄 간격은 `width * 4`.
pub fn bitmap_to_png(
    raw: &RawBitmap,
    limits: &tailview_core::Limits,
) -> Result<Vec<u8>, ViewerError> {
    let too_big = || ViewerError::new(ErrorKind::TooLarge, "clipboard bitmap");
    let w = u32::try_from(raw.width).map_err(|_| too_big())?;
    let h = u32::try_from(raw.height).map_err(|_| too_big())?;
    let stride = raw.width.checked_mul(4).ok_or_else(too_big)?;
    let img = ClipImage::from_clipboard(w, h, stride, &raw.bytes, limits)?;
    img.to_png()
}
