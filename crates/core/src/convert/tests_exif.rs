use super::*;

/// 방향 태그 하나만 든 EXIF(IFD0 한 개). `le`로 바이트 순서를 고른다.
pub(crate) fn exif_with_orientation(le: bool, value: u16) -> Vec<u8> {
    let w16 = |v: u16| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let w32 = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let mut v = Vec::new();
    v.extend_from_slice(if le { b"II" } else { b"MM" });
    v.extend_from_slice(&w16(42));
    v.extend_from_slice(&w32(8));
    v.extend_from_slice(&w16(1)); // 항목 1개
    v.extend_from_slice(&w16(TAG_ORIENTATION));
    v.extend_from_slice(&w16(3));
    v.extend_from_slice(&w32(1));
    v.extend_from_slice(&w16(value));
    v.extend_from_slice(&[0, 0]);
    v.extend_from_slice(&w32(0)); // 다음 IFD 없음
    v
}

#[test]
fn orientation_is_reset_in_both_byte_orders() {
    for le in [true, false] {
        let src = exif_with_orientation(le, 6);
        let out = set_exif_orientation(&src, 1).unwrap();
        assert_eq!(out, exif_with_orientation(le, 1), "le={le}");
        assert_eq!(src, exif_with_orientation(le, 6), "입력은 그대로");
    }
}

#[test]
fn a_block_without_the_tag_is_copied_unchanged() {
    let mut v = exif_with_orientation(true, 6);
    // 태그 번호를 다른 것으로(0x010F Make).
    v.get_mut(10..12)
        .unwrap()
        .copy_from_slice(&0x010Fu16.to_le_bytes());
    assert_eq!(set_exif_orientation(&v, 1).unwrap(), v);
}

#[test]
fn malformed_blocks_are_refused_not_patched() {
    let good = exif_with_orientation(true, 6);
    assert!(set_exif_orientation(&[], 1).is_none());
    assert!(set_exif_orientation(b"II", 1).is_none());
    assert!(set_exif_orientation(b"XX\x2a\0\x08\0\0\0", 1).is_none());
    // 잘림: IFD 항목 일부가 없다.
    assert!(set_exif_orientation(good.get(..16).unwrap(), 1).is_none());
    // IFD 위치가 끝 밖이다.
    let mut far = good.clone();
    far.get_mut(4..8)
        .unwrap()
        .copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(set_exif_orientation(&far, 1).is_none());
    // 방향 태그의 형식이 SHORT가 아니다.
    let mut bad_type = good.clone();
    bad_type
        .get_mut(12..14)
        .unwrap()
        .copy_from_slice(&4u16.to_le_bytes());
    assert!(set_exif_orientation(&bad_type, 1).is_none());
    // 항목 수가 터무니없이 크고 방향 태그는 없다: 끝까지 훑다가 범위 밖을 만나 거부한다.
    let mut many = good;
    many.get_mut(8..10)
        .unwrap()
        .copy_from_slice(&u16::MAX.to_le_bytes());
    many.get_mut(10..12)
        .unwrap()
        .copy_from_slice(&0x010Fu16.to_le_bytes());
    assert!(set_exif_orientation(&many, 1).is_none());
}

fn tiff_with_pages(n: usize, cycle: bool) -> Vec<u8> {
    // 머리 8바이트 + 빈 IFD(항목 0개, 다음 위치 4바이트 = 6바이트)를 n개 이어 붙인다.
    let mut v = vec![b'I', b'I', 42, 0, 8, 0, 0, 0];
    for i in 0..n {
        v.extend_from_slice(&0u16.to_le_bytes());
        let next = if i + 1 < n {
            8 + 6 * (i + 1)
        } else if cycle {
            8
        } else {
            0
        };
        v.extend_from_slice(&(next as u32).to_le_bytes());
    }
    v
}

#[test]
fn tiff_pages_are_counted() {
    assert_eq!(tiff_page_count(&tiff_with_pages(1, false)), 1);
    assert_eq!(tiff_page_count(&tiff_with_pages(3, false)), 3);
}

#[test]
fn tiff_page_count_survives_cycles_and_garbage() {
    assert_eq!(tiff_page_count(&tiff_with_pages(3, true)), 3);
    assert_eq!(tiff_page_count(b""), 1);
    assert_eq!(tiff_page_count(b"not a tiff at all"), 1);
    assert!(tiff_page_count(&tiff_with_pages(5000, false)) <= MAX_PAGES);
}

#[test]
fn extract_finds_blocks_by_container() {
    use crate::testutil::{jpeg, jpeg_with_segment};
    let block = exif_with_orientation(true, 6);
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend_from_slice(&block);
    let j = jpeg_with_segment(&jpeg(8, 8), 0xE1, &payload);
    assert_eq!(
        extract_exif(&j, Some(Format::Jpeg)),
        SourceExif::Block(block)
    );
    assert_eq!(
        extract_exif(&jpeg(8, 8), Some(Format::Jpeg)),
        SourceExif::None
    );
    assert_eq!(
        extract_exif(b"", Some(Format::Tiff)),
        SourceExif::Unreadable
    );
    assert_eq!(extract_exif(b"BM", Some(Format::Bmp)), SourceExif::None);
    assert_eq!(extract_exif(b"", None), SourceExif::None);
}
