//! 표시 문자열 정화(S7): 제어 문자·bidi 제어 문자를 없애고 길이를 자른다. 메타데이터의 글자는 모두 공격자가 쓴
//! 것이므로 화면·클립보드에 나가기 전에 여기를 지난다.

/// 화면에 내면 줄 모양·글 방향을 바꿀 수 있는 문자인가(bidi 제어, 줄·문단 구분, 제로폭 접합 등 보이지 않는 서식).
fn is_invisible_format(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}'
            // 비활성 서식(U+206A–206F)·몽골 모음 구분(180E)·소프트 하이픈·결합 그래핀 접합(034F)
            | '\u{206A}'..='\u{206F}' | '\u{180E}' | '\u{00AD}' | '\u{034F}'
            // 변이 선택자(FE00–FE0F, E0100–E01EF)와 태그 문자(E0000–E007F): 보이지 않는 글자를 숨겨 싣는 데 쓰인다.
            | '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}' | '\u{E0000}'..='\u{E007F}'
            // 한글 채움 문자(보이는 칸 없이 자리만 차지한다)
            | '\u{115F}' | '\u{1160}' | '\u{3164}' | '\u{FFA0}'
    )
}

/// 한 줄용: 모든 제어 문자(개행·탭 포함)는 공백이 되고 bidi 서식 문자는 사라진다. NUL 이하 제어는 공백이다.
pub fn sanitize_line(s: &str) -> String {
    s.chars()
        .filter(|c| !is_invisible_format(*c))
        .map(|c| {
            if c.is_control() || c == '\u{2028}' || c == '\u{2029}' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// 여러 줄용: `\n`은 남기고(`\r\n`·`\r`·U+2028·U+2029도 `\n`) 나머지 제어 문자는 공백(탭)·삭제.
pub fn sanitize_block(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_cr = false;
    for c in s.chars() {
        if is_invisible_format(c) {
            continue;
        }
        match c {
            '\r' => {
                out.push('\n');
                prev_cr = true;
                continue;
            }
            '\n' if prev_cr => {}
            '\n' | '\u{2028}' | '\u{2029}' => out.push('\n'),
            '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
        prev_cr = false;
    }
    out
}

/// 글자 수를 `max`로 자르고 잘렸으면 `…`을 붙인다(`max`가 0이면 빈 문자열).
pub fn truncate_chars(s: &str, max: usize) -> String {
    let mut it = s.chars();
    let head: String = it.by_ref().take(max).collect();
    if it.next().is_some() && max > 0 {
        let mut t: String = head.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    } else {
        head
    }
}

/// 바이트 수 상한으로 자른다(글자 경계에서).
pub fn truncate_bytes(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s.get(..end).unwrap_or("")
}

/// UTF-16(바이트 쌍, `le`가 거짓이면 big-endian)을 문자열로. BOM이 있으면 그 순서를 따르고 BOM은 뗀다. 짝 없는 서로게이트는 U+FFFD.
pub fn decode_utf16(bytes: &[u8], le: bool) -> String {
    let (bytes, le) = match bytes {
        [0xFF, 0xFE, rest @ ..] => (rest, true),
        [0xFE, 0xFF, rest @ ..] => (rest, false),
        _ => (bytes, le),
    };
    let units = bytes.as_chunks::<2>().0.iter().map(|p| {
        if le {
            u16::from_le_bytes(*p)
        } else {
            u16::from_be_bytes(*p)
        }
    });
    char::decode_utf16(units)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect()
}

/// UTF-8로 읽고, 아니면 Latin-1(PNG tEXt 규격)로 읽는다.
pub fn decode_utf8_or_latin1(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_removes_controls_and_bidi() {
        let s = "a\u{202E}b\u{0}c\nd\te\u{2066}f\u{200F}g\u{7F}h";
        assert_eq!(sanitize_line(s), "ab c d efg h");
    }

    #[test]
    fn line_keeps_ordinary_text_including_cjk_and_emoji() {
        assert_eq!(sanitize_line("한글 カメラ 😀 abc"), "한글 カメラ 😀 abc");
    }

    #[test]
    fn block_keeps_newlines_and_normalizes() {
        assert_eq!(sanitize_block("a\r\nb\rc\nd\u{2028}e"), "a\nb\nc\nd\ne");
        assert_eq!(sanitize_block("x\u{0}y\u{1B}z\u{202D}"), "xyz");
        assert_eq!(sanitize_block("a\tb"), "a b");
    }

    #[test]
    fn truncate_marks_ellipsis_and_respects_chars() {
        assert_eq!(truncate_chars("abcdef", 4), "abc…");
        assert_eq!(truncate_chars("abcd", 4), "abcd");
        assert_eq!(truncate_chars("한글한글한글", 3), "한글…");
        assert_eq!(truncate_chars("abc", 0), "");
        assert_eq!(truncate_bytes("한글", 4), "한");
        assert_eq!(truncate_bytes("한글", 2), "");
    }

    #[test]
    fn utf16_handles_bom_odd_length_and_lone_surrogates() {
        assert_eq!(decode_utf16(&[0, b'A', 0, b'B'], false), "AB");
        assert_eq!(decode_utf16(&[b'A', 0, b'B', 0], true), "AB");
        assert_eq!(decode_utf16(&[0xFF, 0xFE, b'A', 0], false), "A");
        assert_eq!(decode_utf16(&[0, b'A', 7], false), "A");
        assert_eq!(decode_utf16(&[0xD8, 0x00, 0, b'A'], false), "\u{FFFD}A");
    }

    #[test]
    fn latin1_fallback() {
        assert_eq!(decode_utf8_or_latin1("한".as_bytes()), "한");
        assert_eq!(decode_utf8_or_latin1(&[0x63, 0xE9]), "cé");
    }
}
