//! 아이콘 산출물(assets/)이 형식대로인가: 창 아이콘 PNG, Windows `.ico`(PNG-in-ICO), macOS `.icns`.
//! 통합 시험은 인덱싱·panic lint 예외가 없어서 `get`과 `Result`로 쓴다.

use std::path::PathBuf;

type Check = Result<(), String>;

fn asset(name: &str) -> Result<Vec<u8>, String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets")
        .join(name);
    std::fs::read(&path).map_err(|e| format!("{name} 읽기 실패: {e}"))
}

fn bytes<const N: usize>(b: &[u8], at: usize) -> Result<[u8; N], String> {
    b.get(at..at + N)
        .and_then(|s| <[u8; N]>::try_from(s).ok())
        .ok_or_else(|| format!("{at}번째 바이트부터 {N}개가 없음"))
}
fn u16_le(b: &[u8], at: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(bytes::<2>(b, at)?))
}
fn u32_le(b: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(bytes::<4>(b, at)?))
}

#[test]
fn window_icon_png_decodes_to_256_square() -> Check {
    let icon = eframe::icon_data::from_png_bytes(&asset("icon-256.png")?)
        .map_err(|e| format!("PNG 디코드: {e}"))?;
    assert_eq!((icon.width, icon.height), (256, 256));
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    Ok(())
}

#[test]
fn ico_is_a_png_in_ico_container_with_all_sizes() -> Check {
    let ico = asset("icon.ico")?;
    assert_eq!(
        (u16_le(&ico, 0)?, u16_le(&ico, 2)?),
        (0, 1),
        "예약 0, 종류 1(아이콘)"
    );
    let count = usize::from(u16_le(&ico, 4)?);
    let mut sizes = Vec::new();
    for i in 0..count {
        let entry = 6 + 16 * i;
        let [w] = bytes::<1>(&ico, entry)?;
        let size = if w == 0 { 256 } else { u32::from(w) };
        let (len, off) = (
            u32_le(&ico, entry + 8)? as usize,
            u32_le(&ico, entry + 12)? as usize,
        );
        let png = ico.get(off..off + len).ok_or("항목 범위가 파일 밖")?;
        assert_eq!(
            png.get(..8),
            Some(&b"\x89PNG\r\n\x1a\n"[..]),
            "{size}px 항목이 PNG"
        );
        let width = u32::from_be_bytes(bytes::<4>(png, 16)?);
        assert_eq!(width, size, "항목 헤더의 크기와 PNG 폭이 같다");
        sizes.push(size);
    }
    assert_eq!(sizes, [16, 24, 32, 48, 64, 128, 256]);
    Ok(())
}

#[test]
fn icns_has_magic_and_declared_length() -> Check {
    let icns = asset("icon.icns")?;
    assert_eq!(icns.get(..4), Some(&b"icns"[..]));
    assert_eq!(
        u32::from_be_bytes(bytes::<4>(&icns, 4)?) as usize,
        icns.len()
    );
    Ok(())
}
