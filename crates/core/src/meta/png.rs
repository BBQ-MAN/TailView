//! PNG 청크 순회기(직접 구현): `tEXt`·`zTXt`·`iTXt`(AI 프롬프트 등)와 `eXIf`, iTXt의 XMP를 꺼낸다. 청크 수·길이·CRC 불일치
//! 횟수·zlib 풀림 크기(합계 1 MiB)·압축률을 제한한다. 풀림은 `flate2`(기존 의존성)에 상한을 걸어 읽는다.

use super::text::{decode_utf8_or_latin1, sanitize_block, sanitize_line, truncate_chars};
use super::{ByteSource, MetaClock, MetaLimits};
use std::io::Read;

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// 키워드 길이 상한(PNG 규격 79바이트).
const MAX_KEYWORD: usize = 79;
const RATIO_CHECK_FROM: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextKind {
    Text,
    ZText,
    IText,
}

/// 텍스트 청크 하나(정화됨).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextChunk {
    pub kind: TextKind,
    pub keyword: String,
    /// `\n`만 남기고 제어·bidi 문자를 정리한 본문.
    pub text: String,
}

/// PNG에서 꺼낸 것.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PngText {
    pub texts: Vec<TextChunk>,
    /// `eXIf` 청크(TIFF 블록).
    pub exif: Option<Vec<u8>>,
    /// iTXt `XML:com.adobe.xmp`의 본문.
    pub xmp: Option<Vec<u8>>,
    /// 건너뛴 CRC 불일치 청크 수.
    pub crc_errors: usize,
    /// 상한·압축 폭탄·잘림으로 일부를 읽지 않았다.
    pub truncated: bool,
}

/// 메모리의 PNG 바이트에서 텍스트 청크를 꺼낸다(퍼징 대상).
pub fn png_text_parse(bytes: &[u8]) -> PngText {
    let mut src = bytes;
    png_text_walk(&mut src, &MetaLimits::default())
}

fn be32(b: &[u8]) -> Option<u64> {
    let a: [u8; 4] = b.get(..4)?.try_into().ok()?;
    Some(u64::from(u32::from_be_bytes(a)))
}

/// 풀림. 결과가 `cap`을 넘으면 `cap`에서 자르고 두 번째 값이 참.
pub(super) fn inflate(data: &[u8], cap: usize) -> Option<(Vec<u8>, bool)> {
    let mut out = Vec::new();
    let mut dec = flate2::read::ZlibDecoder::new(data).take(cap as u64 + 1);
    dec.read_to_end(&mut out).ok()?;
    let over = out.len() > cap;
    out.truncate(cap);
    Some((out, over))
}

/// `ByteSource`를 훑는다.
pub fn png_text_walk(src: &mut dyn ByteSource, lim: &MetaLimits) -> PngText {
    let clock = MetaClock::new(lim.max_time);
    let mut out = PngText::default();
    let total = src.size();
    if src.read_at(0, 8).as_deref() != Some(SIGNATURE) {
        return out;
    }
    let mut pos: u64 = 8;
    let mut text_budget = lim.max_text_total;
    for _ in 0..lim.max_png_chunks {
        if clock.expired() {
            out.truncated = true;
            return out;
        }
        let Some(h) = src.read_at(pos, 8) else {
            return out;
        };
        let (Some(len), Some(kind)) = (h.get(..4).and_then(be32), h.get(4..8)) else {
            return out;
        };
        let Some(end) = (pos + 8)
            .checked_add(len)
            .filter(|e| e.saturating_add(4) <= total)
        else {
            out.truncated = true;
            return out;
        };
        if kind == b"IEND" {
            return out;
        }
        let is_text = matches!(kind, b"tEXt" | b"zTXt" | b"iTXt");
        let wanted = is_text || kind == b"eXIf";
        if is_text && out.texts.len() >= lim.max_text_chunks {
            // 개수 상한: 읽지 않고 건너뛴다(뒤의 eXIf·XMP는 계속 찾는다).
            out.truncated = true;
        } else if wanted {
            let cap = if kind == b"eXIf" {
                lim.max_exif_block
            } else {
                lim.max_text_total
            } as u64;
            if len > cap {
                out.truncated = true;
            } else if let Some(raw) = src.read_at(pos + 4, len as usize + 8) {
                // 형식: 종류(4) + 데이터(len) + CRC(4)
                if !crc_ok(&raw) {
                    out.crc_errors += 1;
                    if out.crc_errors > lim.max_png_crc_errors {
                        out.truncated = true;
                        return out;
                    }
                } else if let Some(data) = raw.get(4..4 + len as usize) {
                    chunk(kind, data, lim, &mut text_budget, &mut out);
                }
            }
        }
        if text_budget == 0 {
            out.truncated = true;
            return out;
        }
        pos = end + 4;
    }
    out.truncated = true;
    out
}

fn crc_ok(raw: &[u8]) -> bool {
    let Some(body_len) = raw.len().checked_sub(4) else {
        return false;
    };
    let (body, crc) = raw.split_at(body_len);
    let mut c = flate2::Crc::new();
    c.update(body);
    be32(crc) == Some(u64::from(c.sum()))
}

fn chunk(kind: &[u8], data: &[u8], lim: &MetaLimits, budget: &mut usize, out: &mut PngText) {
    if kind == b"eXIf" {
        if out.exif.is_none() {
            out.exif = Some(data.to_vec());
        }
        return;
    }
    let Some(nul) = data.iter().position(|&b| b == 0) else {
        return;
    };
    let (key, rest) = data.split_at(nul);
    let rest = rest.get(1..).unwrap_or(&[]);
    if key.is_empty() || key.len() > MAX_KEYWORD {
        return;
    }
    let keyword = truncate_chars(&sanitize_line(&decode_utf8_or_latin1(key)), MAX_KEYWORD);
    let (tkind, body): (TextKind, Option<Vec<u8>>) = match kind {
        b"tEXt" => (TextKind::Text, Some(rest.to_vec())),
        b"zTXt" => match rest.split_first() {
            // 압축 방식 0(zlib)만.
            Some((0, z)) => (TextKind::ZText, bomb_checked(z, lim, budget, out)),
            _ => return,
        },
        _ => match itxt_body(rest, lim, budget, out) {
            Some(b) => (TextKind::IText, Some(b)),
            None => return,
        },
    };
    let Some(body) = body else { return };
    // 텍스트 합계 예산(압축을 푼 뒤의 바이트).
    let take = body.len().min(*budget);
    if take < body.len() {
        out.truncated = true;
    }
    *budget -= take;
    let body = body.get(..take).unwrap_or(&[]);
    if kind == b"iTXt" && key == b"XML:com.adobe.xmp" {
        if out.xmp.is_none() {
            out.xmp = Some(body.to_vec());
        }
        return;
    }
    out.texts.push(TextChunk {
        kind: tkind,
        keyword,
        text: sanitize_block(&decode_utf8_or_latin1(body)),
    });
}

/// iTXt: 압축 표지·압축 방식·언어 태그·번역된 키워드 뒤의 본문(UTF-8, 압축이면 풀어서).
fn itxt_body(
    rest: &[u8],
    lim: &MetaLimits,
    budget: &mut usize,
    out: &mut PngText,
) -> Option<Vec<u8>> {
    let (flag, rest) = rest.split_first()?;
    let (method, rest) = rest.split_first()?;
    let lang_end = rest.iter().position(|&b| b == 0)?;
    let rest = rest.get(lang_end + 1..)?;
    let tr_end = rest.iter().position(|&b| b == 0)?;
    let body = rest.get(tr_end + 1..)?;
    match (*flag, *method) {
        (0, _) => Some(body.to_vec()),
        (1, 0) => bomb_checked(body, lim, budget, out),
        _ => None,
    }
}

/// 풀림 크기는 남은 예산까지만, 큰 결과의 압축률은 `max_zlib_ratio`까지만 허용한다.
fn bomb_checked(
    z: &[u8],
    lim: &MetaLimits,
    budget: &mut usize,
    out: &mut PngText,
) -> Option<Vec<u8>> {
    let (bytes, over) = inflate(z, *budget)?;
    if over {
        out.truncated = true;
    }
    if bytes.len() > RATIO_CHECK_FROM && bytes.len() / z.len().max(1) > lim.max_zlib_ratio {
        out.truncated = true;
        return None;
    }
    Some(bytes)
}
