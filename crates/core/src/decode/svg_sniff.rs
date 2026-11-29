//! SVG 판별(M9c·D-120): XML 머리(BOM·`<?xml?>`·주석·DOCTYPE) 뒤 첫 요소가 `svg`인가, gzip(`.svgz`)이면 앞부분을 풀어 같은 검사. 렌더 기능(`svg`)과 무관하게 항상 컴파일된다:
//! 기능이 꺼진 빌드도 SVG를 알아보고 "이 빌드에서는 지원하지 않음"(D-158)을 말해야 한다.

use std::io::Read;

/// 판별용으로 앞에서 보는 바이트 수(DOCTYPE 내부 부분집합까지 넉넉히).
const SNIFF_MAX: usize = 16 * 1024;

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while b.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    i
}

/// `from` 뒤의 `pat` 끝 위치(없으면 `None`).
fn after(b: &[u8], from: usize, pat: &[u8]) -> Option<usize> {
    let rest = b.get(from..)?;
    rest.windows(pat.len())
        .position(|w| w == pat)
        .map(|p| from + p + pat.len())
}

/// DOCTYPE의 끝(`>`): 내부 부분집합 `[...]`이 있으면 그 `]` 뒤의 첫 `>`.
fn doctype_end(b: &[u8], from: usize) -> Option<usize> {
    let rest = b.get(from..)?;
    let open = rest.iter().position(|c| matches!(c, b'[' | b'>'))?;
    match rest.get(open)? {
        b'>' => Some(from + open + 1),
        _ => {
            let close = after(b, from + open, b"]")?;
            after(b, close, b">")
        }
    }
}

/// 문서 머리(BOM·공백·`<?xml?>`·주석·DOCTYPE)를 건너뛰고 첫 요소가 `svg`인가.
fn is_svg_text(b: &[u8]) -> bool {
    let b = b.get(..SNIFF_MAX).unwrap_or(b);
    let mut i = skip_ws(
        b,
        if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        },
    );
    loop {
        let Some(rest) = b.get(i..) else { return false };
        i = if rest.starts_with(b"<?") {
            let Some(e) = after(b, i, b"?>") else {
                return false;
            };
            e
        } else if rest.starts_with(b"<!--") {
            let Some(e) = after(b, i, b"-->") else {
                return false;
            };
            e
        } else if rest.len() >= 9
            && rest
                .get(..9)
                .is_some_and(|d| d.eq_ignore_ascii_case(b"<!DOCTYPE"))
        {
            let Some(e) = doctype_end(b, i) else {
                return false;
            };
            e
        } else {
            return starts_with_svg_tag(rest);
        };
        i = skip_ws(b, i);
    }
}

fn starts_with_svg_tag(rest: &[u8]) -> bool {
    let name = rest.strip_prefix(b"<").unwrap_or_default();
    let name = name.strip_prefix(b"svg:").unwrap_or(name);
    name.strip_prefix(b"svg")
        .and_then(|t| t.first())
        .is_some_and(|c| c.is_ascii_whitespace() || matches!(c, b'>' | b'/'))
}

/// gzip 머리(`1F 8B`)인가.
pub(super) fn is_gzip(b: &[u8]) -> bool {
    b.starts_with(&[0x1F, 0x8B])
}

/// 풀어서 최대 `max`바이트까지. 입력이 도중에 끊겨도 그때까지 푼 것을 돌려준다(머리만 읽은 입력). 상한에 닿으면 두 번째 값이 참.
pub(super) fn inflate(b: &[u8], max: usize) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    let mut dec = flate2::read::GzDecoder::new(b)
        .take(u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1));
    let _ = dec.read_to_end(&mut out); // 오류는 "끊김"으로 본다
    let over = out.len() > max;
    out.truncate(max);
    (out, over)
}

/// SVG인가: XML 머리 뒤 첫 요소가 `svg`이거나, gzip이고 푼 앞부분이 그렇다(`.svgz`).
pub(super) fn is_svg(b: &[u8]) -> bool {
    if is_gzip(b) {
        return is_svg_text(&inflate(b, SNIFF_MAX).0);
    }
    is_svg_text(b)
}
