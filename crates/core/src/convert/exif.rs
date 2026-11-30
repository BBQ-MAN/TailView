//! EXIF 블록 다루기(M13 #L4): 원본 파일에서 꺼내고, 방향 태그를 정상(1)으로 고치고, TIFF 쪽 수를 센다. 블록은 TIFF 머리부터
//! 시작하는 날 바이트다(`Exif\0\0` 접두 없음, `meta::container`와 같은 모양). 입력은 적대적이라 모든 읽기는 범위를 검사한다.

use crate::decode::Format;
use crate::meta::{MetaLimits, jpeg_blocks, png_text_parse, webp_blocks};

/// EXIF 방향 태그 번호.
const TAG_ORIENTATION: u16 = 0x0112;
/// TIFF 쪽 수를 세는 상한(IFD 고리·폭탄 방지).
const MAX_PAGES: u32 = 4096;

/// 원본에서 EXIF를 찾은 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceExif {
    /// 이 형식은 EXIF를 담을 수 없거나 담지 않았다(복사할 것이 없다).
    None,
    Block(Vec<u8>),
    /// EXIF가 있을 수 있지만 우리가 꺼내지 못한다(TIFF: 태그가 파일 자체의 IFD에 있다).
    Unreadable,
}

/// 파일 내용(`format`은 내용으로 판별한 형식)에서 EXIF 블록을 꺼낸다.
pub(crate) fn extract_exif(bytes: &[u8], format: Option<Format>) -> SourceExif {
    let lim = MetaLimits::default();
    let block = match format {
        Some(Format::Jpeg) => {
            let mut src = bytes;
            jpeg_blocks(&mut src, &lim).exif
        }
        Some(Format::WebP) => {
            let mut src = bytes;
            webp_blocks(&mut src, &lim).exif
        }
        Some(Format::Png) => png_text_parse(bytes).exif,
        Some(Format::Tiff | Format::Raw) => return SourceExif::Unreadable,
        _ => None,
    };
    block
        .filter(|b| !b.is_empty())
        .map_or(SourceExif::None, SourceExif::Block)
}

struct Reader<'a> {
    b: &'a [u8],
    le: bool,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Option<Self> {
        let le = match b.get(..2)? {
            b"II" => true,
            b"MM" => false,
            _ => return None,
        };
        let r = Self { b, le };
        (r.u16(2)? == 42).then_some(r)
    }
    fn u16(&self, at: usize) -> Option<u16> {
        let a: [u8; 2] = self.b.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.le {
            u16::from_le_bytes(a)
        } else {
            u16::from_be_bytes(a)
        })
    }
    fn u32(&self, at: usize) -> Option<u32> {
        let a: [u8; 4] = self.b.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.le {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        })
    }
    /// 다음 IFD 위치(IFD의 항목 수 `n`을 알려 준다).
    fn entries(&self, ifd: usize) -> Option<(usize, usize)> {
        let n = usize::from(self.u16(ifd)?);
        Some((n, ifd.checked_add(2)?))
    }
}

/// 첫 IFD의 방향 태그를 `value`로 바꾼 사본. 태그가 없으면 그대로의 사본이다. 머리·IFD·태그 모양이 이상하면 `None`
/// (이때는 EXIF를 복사하지 않는다: 깨진 블록을 새 파일에 넣지 않는다).
pub fn set_exif_orientation(exif: &[u8], value: u16) -> Option<Vec<u8>> {
    let r = Reader::new(exif)?;
    let ifd = usize::try_from(r.u32(4)?).ok()?;
    let (n, first) = r.entries(ifd)?;
    let mut out = exif.to_vec();
    for i in 0..n {
        let e = first.checked_add(i.checked_mul(12)?)?;
        if r.u16(e)? != TAG_ORIENTATION {
            continue;
        }
        // SHORT(3) 하나만 인정한다.
        if r.u16(e.checked_add(2)?)? != 3 || r.u32(e.checked_add(4)?)? != 1 {
            return None;
        }
        let bytes = if r.le {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        let at = e.checked_add(8)?;
        out.get_mut(at..at.checked_add(2)?)?.copy_from_slice(&bytes);
        return Some(out);
    }
    Some(out)
}

/// TIFF 파일의 쪽(IFD) 수. TIFF가 아니거나 깨졌으면 1(첫 쪽만 변환하므로 "여러 쪽"일 때만 표시하면 된다).
pub(crate) fn tiff_page_count(bytes: &[u8]) -> u32 {
    let Some(r) = Reader::new(bytes) else {
        return 1;
    };
    let mut seen = std::collections::HashSet::new();
    let mut at = r.u32(4).and_then(|v| usize::try_from(v).ok());
    let mut pages = 0u32;
    while let Some(ifd) = at.filter(|&o| o != 0) {
        if !seen.insert(ifd) || pages >= MAX_PAGES {
            break;
        }
        let Some((n, first)) = r.entries(ifd) else {
            break;
        };
        pages += 1;
        at = n
            .checked_mul(12)
            .and_then(|len| first.checked_add(len))
            .and_then(|next| r.u32(next))
            .and_then(|v| usize::try_from(v).ok());
    }
    pages.max(1)
}

#[cfg(test)]
#[path = "tests_exif.rs"]
pub(crate) mod tests;
