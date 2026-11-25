//! 컨테이너 순회: JPEG 세그먼트·WebP RIFF 청크에서 EXIF·XMP 블록을 찾는다(PNG는 `png.rs`). 필요한 구간만 읽는다.

use super::{ByteSource, MetaClock, MetaLimits};

/// 컨테이너에서 꺼낸 날 블록.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blocks {
    /// EXIF(TIFF 헤더부터. `Exif\0\0` 접두는 뗀다).
    pub exif: Option<Vec<u8>>,
    /// XMP 패킷 원문.
    pub xmp: Option<Vec<u8>>,
    /// 상한·시간·잘림 때문에 끝까지 못 봤다.
    pub truncated: bool,
}

const XMP_JPEG_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

fn be16(b: &[u8]) -> Option<usize> {
    match b {
        [a, c, ..] => Some(usize::from(u16::from_be_bytes([*a, *c]))),
        _ => None,
    }
}

fn le32(b: &[u8]) -> Option<u64> {
    let a: [u8; 4] = b.get(..4)?.try_into().ok()?;
    Some(u64::from(u32::from_le_bytes(a)))
}

/// JPEG: SOI 뒤 세그먼트를 SOS/EOI까지 훑어 APP1의 EXIF·XMP를 찾는다. 확장 XMP(여러 APP1 조각)는 읽지 않는다.
pub fn jpeg_blocks(src: &mut dyn ByteSource, lim: &MetaLimits) -> Blocks {
    let clock = MetaClock::new(lim.max_time);
    let mut out = Blocks::default();
    let total = src.size();
    if src.read_at(0, 2).as_deref() != Some(&[0xFF, 0xD8]) {
        return out;
    }
    let mut pos: u64 = 2;
    for _ in 0..lim.max_segments {
        if clock.expired() {
            out.truncated = true;
            return out;
        }
        let Some(h) = src.read_at(pos, 4) else {
            return out;
        };
        let (Some(&0xFF), Some(&marker)) = (h.first(), h.get(1)) else {
            return out;
        };
        match marker {
            0xFF => {
                pos += 1;
                continue;
            }
            0x01 | 0xD0..=0xD8 => {
                pos += 2;
                continue;
            }
            0xD9 | 0xDA => return out,
            _ => {}
        }
        let Some(len) = h.get(2..).and_then(be16).filter(|l| *l >= 2) else {
            return out;
        };
        let payload = len - 2;
        let start = pos + 4;
        if start.saturating_add(payload as u64) > total {
            out.truncated = true;
            return out;
        }
        if marker == 0xE1 {
            read_app1(src, start, payload, lim, &mut out);
        }
        pos = start + payload as u64;
        if out.exif.is_some() && out.xmp.is_some() {
            return out;
        }
    }
    out.truncated = true;
    out
}

fn read_app1(
    src: &mut dyn ByteSource,
    start: u64,
    payload: usize,
    lim: &MetaLimits,
    out: &mut Blocks,
) {
    let Some(id) = src.read_at(start, XMP_JPEG_ID.len().min(payload)) else {
        return;
    };
    if id.starts_with(b"Exif\0\0") && out.exif.is_none() {
        if payload > lim.max_exif_block {
            out.truncated = true;
        } else if let Some(b) = src.read_at(start + 6, payload - 6) {
            out.exif = Some(b);
        }
    } else if id.starts_with(XMP_JPEG_ID) && out.xmp.is_none() {
        let body = payload - XMP_JPEG_ID.len();
        if body > lim.max_xmp {
            out.truncated = true;
        } else if let Some(b) = src.read_at(start + XMP_JPEG_ID.len() as u64, body) {
            out.xmp = Some(b);
        }
    }
}

/// WebP(RIFF): 최상위 청크를 건너뛰며 `EXIF`·`XMP ` 청크를 찾는다(이들은 이미지 데이터 뒤에 있으므로 건너뛰며 간다).
pub fn webp_blocks(src: &mut dyn ByteSource, lim: &MetaLimits) -> Blocks {
    let clock = MetaClock::new(lim.max_time);
    let mut out = Blocks::default();
    let total = src.size();
    let Some(head) = src.read_at(0, 12) else {
        return out;
    };
    if !(head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP")) {
        return out;
    }
    let mut pos: u64 = 12;
    for _ in 0..lim.max_segments {
        if clock.expired() {
            out.truncated = true;
            return out;
        }
        let Some(h) = src.read_at(pos, 8) else {
            return out;
        };
        let (Some(id), Some(size)) = (h.get(..4), h.get(4..).and_then(le32)) else {
            return out;
        };
        let body = pos + 8;
        if body.saturating_add(size) > total {
            out.truncated = true;
            return out;
        }
        let is_exif = id == b"EXIF";
        let is_xmp = id == b"XMP ";
        if (is_exif && out.exif.is_none()) || (is_xmp && out.xmp.is_none()) {
            let cap = if is_exif {
                lim.max_exif_block
            } else {
                lim.max_xmp
            } as u64;
            if size > cap {
                out.truncated = true;
            } else if let Some(b) = src.read_at(body, size as usize) {
                if is_exif {
                    out.exif = Some(b.strip_prefix(b"Exif\0\0").map(<[u8]>::to_vec).unwrap_or(b));
                } else {
                    out.xmp = Some(b);
                }
            }
        }
        pos = body + size + (size & 1);
        if pos >= total || (out.exif.is_some() && out.xmp.is_some()) {
            return out;
        }
    }
    out.truncated = true;
    out
}
