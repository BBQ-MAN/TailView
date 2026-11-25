//! 스크린샷 PNG 인코딩(image 크레이트).

use super::Shot;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};

/// RGBA8 → PNG 바이트. 크기와 바이트 수가 어긋나면 오류.
pub fn encode_png(shot: &Shot) -> Result<Vec<u8>, String> {
    let expected = u64::from(shot.width)
        .checked_mul(u64::from(shot.height))
        .and_then(|n| n.checked_mul(4));
    if shot.width == 0 || shot.height == 0 || expected != Some(shot.rgba.len() as u64) {
        return Err("bad screenshot buffer".into());
    }
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(
            &shot.rgba,
            shot.width,
            shot.height,
            ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_pixels() {
        let rgba = vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 8, 7, 6];
        let png = encode_png(&Shot {
            width: 2,
            height: 2,
            rgba: rgba.clone(),
        })
        .unwrap();
        assert_eq!(
            png.get(..8),
            Some(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A][..])
        );
        let back = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (2, 2));
        assert_eq!(back.into_raw(), rgba);
    }

    #[test]
    fn rejects_mismatched_buffers() {
        let bad = |w, h, n| {
            encode_png(&Shot {
                width: w,
                height: h,
                rgba: vec![0; n],
            })
        };
        assert!(bad(2, 2, 15).is_err());
        assert!(bad(0, 2, 0).is_err());
        assert!(bad(2, 0, 0).is_err());
        assert!(bad(u32::MAX, u32::MAX, 4).is_err());
    }
}
