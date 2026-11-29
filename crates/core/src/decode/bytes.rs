//! 입력 바이트에서 고정 폭 정수 하나를 읽는다. 범위 밖이면 `None`(인덱싱·패닉 없음). PSD·JPEG 2000·JPEG XR 연결이 함께 쓴다(M9c도 여기서 가져간다).

fn array<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..)?.first_chunk().copied()
}

pub(super) fn be16(b: &[u8], at: usize) -> Option<u16> {
    array(b, at).map(u16::from_be_bytes)
}

pub(super) fn be32(b: &[u8], at: usize) -> Option<u32> {
    array(b, at).map(u32::from_be_bytes)
}

pub(super) fn be64(b: &[u8], at: usize) -> Option<u64> {
    array(b, at).map(u64::from_be_bytes)
}

#[cfg(feature = "jxr")]
pub(super) fn le16(b: &[u8], at: usize) -> Option<u16> {
    array(b, at).map(u16::from_le_bytes)
}

#[cfg(feature = "jxr")]
pub(super) fn le32(b: &[u8], at: usize) -> Option<u32> {
    array(b, at).map(u32::from_le_bytes)
}
