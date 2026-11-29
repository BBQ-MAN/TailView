//! ISO BMFF 박스 머리(JPEG 2000 JP2·JPEG XL 컨테이너 공용). 입력 범위 밖·규격 밖이면 `None`.

use super::bytes::{be32, be64};

/// 박스 하나: 종류, 내용의 시작, 끝(입력 길이로 줄이지 않은 값).
pub(super) struct BoxHead {
    pub(super) kind: [u8; 4],
    pub(super) start: usize,
    pub(super) end: usize,
}

/// `at`의 박스 머리. 길이 칸 0은 "입력 끝까지", 1은 확장 길이(8바이트). 머리보다 작은 길이는 규격 밖이라 `None`.
pub(super) fn box_head(b: &[u8], at: usize) -> Option<BoxHead> {
    let kind: [u8; 4] = b
        .get(at.checked_add(4)?..at.checked_add(8)?)?
        .try_into()
        .ok()?;
    let (head, len) = match be32(b, at)? {
        0 => (8, u64::try_from(b.len().checked_sub(at)?).ok()?),
        1 => (16, be64(b, at.checked_add(8)?)?),
        n => (8, u64::from(n)),
    };
    if len < head {
        return None;
    }
    Some(BoxHead {
        kind,
        start: at.checked_add(usize::try_from(head).ok()?)?,
        end: at.checked_add(usize::try_from(len).ok()?)?,
    })
}
