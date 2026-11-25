//! 압축 항목 이름: 원 바이트 보존, 안전 검사, 코드페이지 판정, 표시 이름(NFC·제어·bidi 문자 제거).
//! 이름은 파일 경로로 쓰지 않는다. 여기서 "안전하지 않다"고 본 것은 목록에서 뺀다.

use super::MAX_NAME_BYTES;
use unicode_normalization::UnicodeNormalization;

/// ZIP·TAR 이름이 UTF-8이 아닐 때 쓸 문자 부호. `Auto`는 이름들을 보고 고른다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NameEncoding {
    #[default]
    Auto,
    Cp949,
    ShiftJis,
    Gbk,
    Big5,
    Cp437,
}

impl NameEncoding {
    /// 사용자가 순환하는 순서: 자동 → CP949 → Shift_JIS → GBK → Big5 → CP437 → 자동.
    pub const ALL: [NameEncoding; 6] = [
        Self::Auto,
        Self::Cp949,
        Self::ShiftJis,
        Self::Gbk,
        Self::Big5,
        Self::Cp437,
    ];

    /// 다음 부호(순환).
    #[must_use]
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|e| *e == self).unwrap_or(0);
        Self::ALL
            .get((i + 1) % Self::ALL.len())
            .copied()
            .unwrap_or_default()
    }

    /// 설정 파일에 적는 이름.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cp949 => "cp949",
            Self::ShiftJis => "shift_jis",
            Self::Gbk => "gbk",
            Self::Big5 => "big5",
            Self::Cp437 => "cp437",
        }
    }

    /// `as_str`의 역. 모르는 이름은 `None`.
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|e| e.as_str() == s)
    }

    /// 화면에 보일 짧은 이름.
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Cp949 => "CP949",
            Self::ShiftJis => "Shift_JIS",
            Self::Gbk => "GBK",
            Self::Big5 => "Big5",
            Self::Cp437 => "CP437",
        }
    }

    fn legacy(self) -> Option<&'static encoding_rs::Encoding> {
        match self {
            Self::Cp949 => Some(encoding_rs::EUC_KR),
            Self::ShiftJis => Some(encoding_rs::SHIFT_JIS),
            Self::Gbk => Some(encoding_rs::GBK),
            Self::Big5 => Some(encoding_rs::BIG5),
            Self::Auto | Self::Cp437 => None,
        }
    }
}

/// IBM437 0x80..=0xFF.
const CP437_HIGH: [char; 128] = [
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å', 'É', 'æ', 'Æ',
    'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ', 'á', 'í', 'ó', 'ú', 'ñ', 'Ñ',
    'ª', 'º', '¿', '⌐', '¬', '½', '¼', '¡', '«', '»', '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕',
    '╣', '║', '╗', '╝', '╜', '╛', '┐', '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦',
    '╠', '═', '╬', '╧', '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐',
    '▀', 'α', 'ß', 'Γ', 'π', 'Σ', 'σ', 'µ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', 'φ', 'ε', '∩', '≡', '±',
    '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\u{a0}',
];

fn decode_cp437(raw: &[u8]) -> String {
    raw.iter()
        .map(|&b| {
            if b < 0x80 {
                char::from(b)
            } else {
                CP437_HIGH
                    .get(usize::from(b - 0x80))
                    .copied()
                    .unwrap_or('\u{fffd}')
            }
        })
        .collect()
}

/// `enc`로 바이트를 문자열로 바꾼다. 오류가 있으면 `None`(CP437은 오류가 없다).
fn decode_strict(raw: &[u8], enc: NameEncoding) -> Option<String> {
    if enc == NameEncoding::Cp437 {
        return Some(decode_cp437(raw));
    }
    enc.legacy()?
        .decode_without_bom_handling_and_without_replacement(raw)
        .map(std::borrow::Cow::into_owned)
}

/// KS X 1001(EUC-KR의 2,350자) 완성형 한글인가: 확장(윈도 949) 글자는 EUC-KR 부호화의 앞 바이트가 0xB0 미만이다.
fn is_common_hangul(c: char) -> bool {
    let mut buf = [0u8; 4];
    let (bytes, _, unmappable) = encoding_rs::EUC_KR.encode(c.encode_utf8(&mut buf));
    !unmappable && bytes.len() == 2 && bytes.first().is_some_and(|b| (0xB0..=0xC8).contains(b))
}

fn is_hangul_syllable(cp: u32) -> bool {
    (0xAC00..=0xD7A3).contains(&cp)
}

fn is_ideograph(cp: u32) -> bool {
    (0x4E00..=0x9FFF).contains(&cp)
}

/// 그 부호로 읽었을 때 "그럴듯한" 정도. 오류가 있거나 사용자 정의 영역 글자가 나오면 `None`.
fn plausibility(raw_names: &[&[u8]], enc: NameEncoding) -> Option<i64> {
    let mut score = 0i64;
    for raw in raw_names {
        let text = decode_strict(raw, enc)?;
        for c in text.chars() {
            let cp = u32::from(c);
            if (0xE000..=0xF8FF).contains(&cp) {
                return None;
            }
            score += match enc {
                // 흔한 완성형 한글이 한국어의 증거. 확장 한글·한자는 다른 부호(주로 일본어·중국어)를 잘못 읽을 때
                // 나오므로 감점한다.
                NameEncoding::Cp949 if is_hangul_syllable(cp) => {
                    if is_common_hangul(c) {
                        2
                    } else {
                        -3
                    }
                }
                NameEncoding::Cp949 if is_ideograph(cp) => -4,
                // 가나는 일본어의 강한 증거. 반각 가타카나는 한 바이트씩 잘못 읽을 때 나오므로 감점.
                NameEncoding::ShiftJis if (0x3040..=0x30FF).contains(&cp) => 2,
                NameEncoding::ShiftJis if (0xFF61..=0xFF9F).contains(&cp) => -2,
                NameEncoding::ShiftJis if is_ideograph(cp) => 1,
                NameEncoding::Gbk | NameEncoding::Big5 if is_ideograph(cp) => 1,
                NameEncoding::Gbk | NameEncoding::Big5
                    if is_hangul_syllable(cp) || (0x3040..=0x30FF).contains(&cp) =>
                {
                    -2
                }
                _ => 0,
            };
        }
    }
    Some(score)
}

/// 부호 판정이 보는 이름 수·바이트 합계의 상한(표본).
pub(super) const DETECT_SAMPLE_NAMES: usize = 256;
pub(super) const DETECT_SAMPLE_BYTES: usize = 64 * 1024;

/// 이름들(UTF-8이 아닌 것만)을 보고 부호를 고른다.
// shortcut: GBK와 Big5는 한자만으로 구별하지 못해(빈도표 없음) GBK를 먼저 둔다. 한국어·일본어는 완성형 한글·가나가
// 있으면 거의 맞지만, 앞 바이트가 0xB0~0xC8에만 몰린 짧은 중국어(GB2312) 이름은 한국어로 잘못 읽힐 수 있다. 틀리면
// 사용자가 순환 명령으로 바꾼다. 글자 빈도표·언어 모델은 사용자 불만이 나올 때 올린다.
pub fn detect_encoding(non_utf8: &[&[u8]]) -> NameEncoding {
    // 표본: 앞의 이름 `DETECT_SAMPLE_NAMES`개·합계 `DETECT_SAMPLE_BYTES`까지만 본다(이름 10만 개로 UI가 서지 않게).
    let mut bytes = 0usize;
    let sample: Vec<&[u8]> = non_utf8
        .iter()
        .copied()
        .take(DETECT_SAMPLE_NAMES)
        .take_while(|r| {
            let more = bytes < DETECT_SAMPLE_BYTES;
            bytes = bytes.saturating_add(r.len());
            more
        })
        .collect();
    let non_utf8 = sample.as_slice();
    if non_utf8.is_empty() {
        return NameEncoding::Cp437;
    }
    let mut best: Option<(i64, NameEncoding)> = None;
    for enc in [
        NameEncoding::Cp949,
        NameEncoding::ShiftJis,
        NameEncoding::Gbk,
        NameEncoding::Big5,
    ] {
        if let Some(score) = plausibility(non_utf8, enc)
            && score > 0
            && best.is_none_or(|(s, _)| score > s)
        {
            best = Some((score, enc));
        }
    }
    best.map_or(NameEncoding::Cp437, |(_, e)| e)
}

/// 이름 바이트들을 문자열로 푼다. UTF-8로 읽히는 이름은 그대로 두고, 아닌 이름만 `enc`(`Auto`면 판정)로 읽는다.
pub fn decode_names(raw_names: &[&[u8]], enc: NameEncoding) -> Vec<String> {
    let resolved = if enc == NameEncoding::Auto {
        let bad: Vec<&[u8]> = raw_names
            .iter()
            .copied()
            .filter(|r| std::str::from_utf8(r).is_err())
            .collect();
        detect_encoding(&bad)
    } else {
        enc
    };
    raw_names
        .iter()
        .map(|raw| match std::str::from_utf8(raw) {
            Ok(s) => s.to_owned(),
            Err(_) => decode_strict(raw, resolved).unwrap_or_else(|| {
                // 지정한 부호로 읽을 수 없는 이름: 깨진 글자를 대체 문자로 두고 읽는다.
                resolved.legacy().map_or_else(
                    || String::from_utf8_lossy(raw).into_owned(),
                    |e| e.decode_without_bom_handling(raw).0.into_owned(),
                )
            }),
        })
        .collect()
}

fn is_bidi(c: char) -> bool {
    matches!(c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// 표시 이름: `\`를 `/`로, 제어·bidi 문자를 지우고, 앞의 `./`를 떼고, NFC로 정규화한다.
pub fn clean_display(decoded: &str) -> String {
    let cleaned: String = decoded
        .replace('\\', "/")
        .chars()
        .filter(|c| !c.is_control() && !is_bidi(*c))
        .collect();
    let mut s = cleaned.as_str();
    while let Some(rest) = s.strip_prefix("./") {
        s = rest;
    }
    s.nfc().collect()
}

/// 목록에 넣으면 안 되는 이름인가: NUL 포함, 너무 김, 절대 경로(`/`·`\`로 시작, 드라이브 글자), `..` 요소.
/// 이름을 경로로 쓰지는 않지만(저장 이름은 새로 만든다) 미래의 어떤 코드도 위험한 이름을 받지 않게 목록에서 뺀다.
pub fn is_unsafe_name(raw: &[u8]) -> bool {
    if raw.is_empty() || raw.len() > MAX_NAME_BYTES || raw.contains(&0) {
        return true;
    }
    if matches!(raw.first(), Some(b'/' | b'\\')) {
        return true;
    }
    if matches!(raw.get(1), Some(b':')) && raw.first().is_some_and(u8::is_ascii_alphabetic) {
        return true;
    }
    raw.split(|b| matches!(b, b'/' | b'\\')).any(|c| c == b"..")
}

/// 압축 항목을 (외부 편집기 등을 위해) 파일로 내보낼 때 쓸 저장 이름을 새로 만든다: 항목 이름은 쓰지 않고 위치와
/// 허용된 이미지 확장자만 쓴다(`entry-<위치>.<확장자>`, 허용 밖이면 `bin`). 경로 탈출·장치 이름·긴 이름이 생길 수 없다.
pub fn generated_file_name(index: u32, display: &str) -> String {
    let ext = display
        .rsplit(['/', '\\'])
        .next()
        .and_then(|n| n.rsplit_once('.'))
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| crate::collection::IMAGE_EXTENSIONS.contains(&e.as_str()))
        .unwrap_or_else(|| "bin".to_owned());
    format!("entry-{index}.{ext}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_names_are_generated_and_never_contain_the_entry_name() {
        assert_eq!(generated_file_name(7, "dir/Page 1.PNG"), "entry-7.png");
        assert_eq!(generated_file_name(0, "a.jpeg"), "entry-0.jpeg");
        for evil in [
            "../../etc/passwd",
            "C:\\x\\con.exe",
            "a\0b.png\u{202E}fdp.exe",
            "x.png ",
            "",
            "noext",
            "a/b/",
        ] {
            let n = generated_file_name(3, evil);
            assert!(n == "entry-3.bin" || n == "entry-3.png", "{evil:?} -> {n}");
            assert!(
                n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'),
                "{n}"
            );
        }
        assert_eq!(
            generated_file_name(u32::MAX, "x.gif"),
            "entry-4294967295.gif"
        );
    }

    #[test]
    fn escape_and_odd_names_are_unsafe_but_normal_ones_are_not() {
        for bad in [
            &b"../x.png"[..],
            b"a/../../x.png",
            b"/abs/x.png",
            b"\\abs\\x.png",
            b"C:\\x.png",
            b"c:x.png",
            b"..\\x.png",
            b"a\\..\\..\\x.png",
            b"a\0b.png",
            b"",
            b"..",
        ] {
            assert!(is_unsafe_name(bad), "{:?}", String::from_utf8_lossy(bad));
        }
        let long = vec![b'a'; MAX_NAME_BYTES + 1];
        assert!(is_unsafe_name(&long));
        assert!(!is_unsafe_name(&vec![b'a'; MAX_NAME_BYTES]));
        for ok in [
            &b"a.png"[..],
            b"dir/a.png",
            b"dir\\a.png",
            b"a..b.png",
            b"./a.png",
            b"..x/a.png",
            "한글/그림.png".as_bytes(),
        ] {
            assert!(!is_unsafe_name(ok), "{:?}", String::from_utf8_lossy(ok));
        }
    }

    #[test]
    fn display_names_drop_controls_and_bidi_and_use_nfc() {
        assert_eq!(clean_display("a\\b/c.png"), "a/b/c.png");
        assert_eq!(
            clean_display("a\u{202E}gnp.exe\u{0007}.png"),
            "agnp.exe.png"
        );
        assert_eq!(clean_display("./././a.png"), "a.png");
        // NFD 한글은 NFC로.
        assert_eq!(clean_display("\u{1112}\u{1161}\u{11AB}.png"), "한.png");
        assert_eq!(clean_display("a\u{200F}\u{2066}b\u{061C}"), "ab");
        assert_eq!(clean_display("tab\tname\n.png"), "tabname.png");
    }

    fn cp949(s: &str) -> Vec<u8> {
        encoding_rs::EUC_KR.encode(s).0.into_owned()
    }
    fn sjis(s: &str) -> Vec<u8> {
        encoding_rs::SHIFT_JIS.encode(s).0.into_owned()
    }

    #[test]
    fn korean_and_japanese_names_are_detected_automatically() {
        let ko = [cp949("만화/제1화.png"), cp949("만화/제2화.png")];
        let refs: Vec<&[u8]> = ko.iter().map(Vec::as_slice).collect();
        assert_eq!(
            decode_names(&refs, NameEncoding::Auto),
            ["만화/제1화.png", "만화/제2화.png"]
        );
        let ja = [sjis("ひらがなカタカナ/第1話.png")];
        let refs: Vec<&[u8]> = ja.iter().map(Vec::as_slice).collect();
        assert_eq!(
            decode_names(&refs, NameEncoding::Auto),
            ["ひらがなカタカナ/第1話.png"]
        );
    }

    #[test]
    fn detection_looks_only_at_a_bounded_sample_of_names() {
        // 앞 256개는 일본어, 그 뒤 수천 개는 한국어: 표본(앞 256개)만 보므로 일본어로 판정한다(상한이 없다면 한국어).
        let mut raw: Vec<Vec<u8>> = (0..DETECT_SAMPLE_NAMES)
            .map(|i| sjis(&format!("ひらがなカタカナ{i}.png")))
            .collect();
        raw.extend((0..5_000).map(|i| cp949(&format!("만화제목그림{i}장.png"))));
        let refs: Vec<&[u8]> = raw.iter().map(Vec::as_slice).collect();
        assert_eq!(detect_encoding(&refs), NameEncoding::ShiftJis);
        // 바이트 상한: 앞의 긴 일본어 이름 몇 개(4,000바이트씩, 표본 64 KiB를 넘긴다)가 표본을 채우면 그 뒤 한국어 이름은 보지 않는다.
        let mut raw: Vec<Vec<u8>> = vec![sjis(&"ひ".repeat(2_000)); 20];
        raw.extend((0..400).map(|i| cp949(&format!("만화제목그림{i}장.png"))));
        let refs: Vec<&[u8]> = raw.iter().map(Vec::as_slice).collect();
        const { assert!(20 * 4_000 > DETECT_SAMPLE_BYTES) };
        assert_eq!(detect_encoding(&refs), NameEncoding::ShiftJis);
    }

    #[test]
    fn utf8_names_stay_and_mixed_archives_decode_each_name() {
        let raw = [
            cp949("그림.png"),
            "ascii.png".as_bytes().to_vec(),
            "한글.png".as_bytes().to_vec(),
        ];
        let refs: Vec<&[u8]> = raw.iter().map(Vec::as_slice).collect();
        assert_eq!(
            decode_names(&refs, NameEncoding::Auto),
            ["그림.png", "ascii.png", "한글.png"]
        );
    }

    #[test]
    fn explicit_encoding_overrides_the_guess_and_cp437_decodes_western_names() {
        // CP437의 "é"(0x82)·"ü"(0x81).
        let raw = [b"caf\x82 \x81ber.png".to_vec()];
        let refs: Vec<&[u8]> = raw.iter().map(Vec::as_slice).collect();
        assert_eq!(decode_names(&refs, NameEncoding::Auto), ["café über.png"]);
        assert_eq!(decode_names(&refs, NameEncoding::Cp437), ["café über.png"]);
        // 같은 바이트를 CP949로 읽으라고 하면 오류가 대체 문자로 남을 뿐 패닉이 없다.
        assert_eq!(decode_names(&refs, NameEncoding::Cp949).len(), 1);
        // 같은 CP949 바이트도 지정하면 지정한 대로 읽는다(Shift_JIS로 읽으면 다른 글자).
        let ko = [cp949("제목.png")];
        let refs: Vec<&[u8]> = ko.iter().map(Vec::as_slice).collect();
        assert_eq!(decode_names(&refs, NameEncoding::Cp949), ["제목.png"]);
        assert_ne!(decode_names(&refs, NameEncoding::ShiftJis), ["제목.png"]);
    }

    #[test]
    fn encoding_cycles_through_all_and_round_trips_through_text() {
        let mut e = NameEncoding::Auto;
        let mut seen = Vec::new();
        for _ in 0..NameEncoding::ALL.len() {
            seen.push(e);
            e = e.next();
        }
        assert_eq!(e, NameEncoding::Auto);
        assert_eq!(seen.len(), 6);
        for e in NameEncoding::ALL {
            assert_eq!(NameEncoding::parse(e.as_str()), Some(e));
            assert!(!e.label().is_empty());
        }
        assert_eq!(NameEncoding::parse("utf-16"), None);
    }

    #[test]
    fn cp437_table_covers_the_whole_high_half() {
        assert_eq!(CP437_HIGH.len(), 128);
        assert_eq!(decode_cp437(&[0x80, 0xE1, 0xFF]), "Çß\u{a0}");
        assert_eq!(decode_cp437(b"abc"), "abc");
    }
}
