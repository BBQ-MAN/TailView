//! XMP 요약(제목·작성자·평점·키워드·창작 도구)과 원문. `quick-xml`의 슬라이스 읽기를 쓰되 **DTD(`<!DOCTYPE`)가 있으면
//! 통째로 거부**하고, 엔티티는 미리 정의된 5개와 숫자 참조만 푼다(사용자 정의 엔티티는 확장하지 않는다). 크기 ≤ 1 MiB,
//! 이벤트 수·중첩 깊이·시간 상한을 둔다.

use super::text::{sanitize_block, sanitize_line, truncate_bytes, truncate_chars};
use super::{MetaClock, MetaError, MetaLimits};
use quick_xml::Reader;
use quick_xml::events::Event;

/// 요약 필드의 글자 수 상한.
const FIELD_CHARS: usize = 256;
/// 키워드 개수 상한.
const MAX_KEYWORDS: usize = 64;
const MAX_EVENTS: usize = 200_000;
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XmpInfo {
    pub title: Option<String>,
    pub creator: Option<String>,
    pub description: Option<String>,
    pub rating: Option<String>,
    pub keywords: Vec<String>,
    pub creator_tool: Option<String>,
    /// 정화된 원문(≤ 1 MiB).
    pub raw: String,
    /// 이벤트·깊이·시간 상한 때문에 일부를 읽지 않았다.
    pub truncated: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Title,
    Creator,
    Description,
    Keywords,
    Rating,
    Tool,
}

fn field_of(local: &[u8]) -> Option<Field> {
    Some(match local {
        b"title" => Field::Title,
        b"creator" => Field::Creator,
        b"description" => Field::Description,
        b"subject" => Field::Keywords,
        b"Rating" => Field::Rating,
        b"CreatorTool" => Field::Tool,
        _ => return None,
    })
}

impl XmpInfo {
    fn set(&mut self, f: Field, value: &str) {
        let v = truncate_chars(sanitize_line(value).trim(), FIELD_CHARS);
        if v.is_empty() {
            return;
        }
        let slot = match f {
            Field::Title => &mut self.title,
            Field::Creator => &mut self.creator,
            Field::Description => &mut self.description,
            Field::Rating => &mut self.rating,
            Field::Tool => &mut self.creator_tool,
            Field::Keywords => {
                if self.keywords.len() < MAX_KEYWORDS {
                    self.keywords.push(v);
                }
                return;
            }
        };
        match slot {
            // 여러 항목(`rdf:li`)이면 첫 값만 요약에 쓴다.
            Some(_) if f != Field::Creator => {}
            Some(prev) => {
                prev.push_str(", ");
                prev.push_str(&v);
            }
            None => *slot = Some(v),
        }
    }
}

/// XMP 패킷을 읽는다. UTF-16 패킷·DTD가 있는 문서·XML이 아닌 것은 거부한다.
pub fn xmp_parse(bytes: &[u8]) -> Result<XmpInfo, MetaError> {
    xmp_parse_with(bytes, &MetaLimits::default())
}

pub fn xmp_parse_with(bytes: &[u8], lim: &MetaLimits) -> Result<XmpInfo, MetaError> {
    if bytes.len() > lim.max_xmp {
        return Err(MetaError::TooLarge);
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) || bytes.contains(&0) {
        return Err(MetaError::Unsupported);
    }
    let text = String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes));
    let mut info = XmpInfo {
        raw: truncate_bytes(&sanitize_block(&text), lim.max_xmp).to_owned(),
        ..XmpInfo::default()
    };
    let clock = MetaClock::new(lim.max_time);
    let mut reader = Reader::from_str(&text);
    let mut stack: Vec<Option<Field>> = Vec::new();
    let mut buf = String::new();
    let mut seen_root = false;
    for n in 0..MAX_EVENTS {
        if n % 1024 == 1023 && clock.expired() {
            info.truncated = true;
            break;
        }
        match reader.read_event() {
            Ok(Event::DocType(_)) => return Err(MetaError::Rejected),
            Ok(Event::Start(e)) => {
                seen_root = true;
                if stack.len() >= MAX_DEPTH {
                    info.truncated = true;
                    break;
                }
                attributes(&mut info, &e);
                let f = field_of(e.local_name().as_ref());
                // `rdf:li`는 가장 가까운 속성 요소의 값 하나다.
                let f = f.or_else(|| {
                    (e.local_name().as_ref() == b"li")
                        .then(|| stack.iter().rev().find_map(|s| *s))
                        .flatten()
                });
                stack.push(f);
                buf.clear();
            }
            Ok(Event::Empty(e)) => {
                seen_root = true;
                attributes(&mut info, &e);
            }
            Ok(Event::Text(t)) => {
                if let Ok(s) = t.decode() {
                    push_limited(&mut buf, &s);
                }
            }
            Ok(Event::CData(c)) => {
                if let Ok(s) = c.decode() {
                    push_limited(&mut buf, &s);
                }
            }
            Ok(Event::GeneralRef(r)) => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    push_limited(&mut buf, c.encode_utf8(&mut [0; 4]));
                } else {
                    let name: &[u8] = &r;
                    match name {
                        b"amp" => buf.push('&'),
                        b"lt" => buf.push('<'),
                        b"gt" => buf.push('>'),
                        b"quot" => buf.push('"'),
                        b"apos" => buf.push('\''),
                        // 사용자 정의 엔티티는 확장하지 않는다.
                        _ => {}
                    }
                }
            }
            Ok(Event::End(_)) => {
                if let Some(Some(f)) = stack.pop() {
                    // 속성 요소 자체(`dc:title`)에는 값이 없고 `li`가 값이다: 비어 있지 않은 글자만 모은다.
                    if !buf.trim().is_empty() {
                        info.set(f, &buf);
                    }
                }
                buf.clear();
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            // 깨진 XML: 지금까지 모은 것과 원문을 보인다.
            Err(_) => {
                info.truncated = true;
                break;
            }
        }
        if n + 1 == MAX_EVENTS {
            info.truncated = true;
        }
    }
    if !seen_root {
        return Err(MetaError::Corrupt);
    }
    Ok(info)
}

fn push_limited(buf: &mut String, s: &str) {
    if buf.len() < 16 * 1024 {
        buf.push_str(s);
    }
}

/// `rdf:Description`의 속성형 값(`xmp:CreatorTool="…"`, `xmp:Rating="4"`, `dc:title="…"` 등).
fn attributes(info: &mut XmpInfo, e: &quick_xml::events::BytesStart<'_>) {
    for attr in e.attributes().flatten() {
        let local = attr.key.local_name();
        let Some(f) = field_of(local.as_ref()) else {
            continue;
        };
        if !matches!(
            f,
            Field::Rating | Field::Tool | Field::Title | Field::Creator
        ) {
            continue;
        }
        if let Ok(v) = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0) {
            info.set(f, &v);
        }
    }
}
