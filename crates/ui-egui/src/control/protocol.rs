//! 제어 채널의 줄 프로토콜(threat-model S1). 소켓·egui를 모르는 순수 로직이라 단위 시험이 쉽다.
//! 한 줄 = 한 메시지. 첫 줄은 `auth <토큰>`, 그다음부터 JSON 객체 한 줄: `{"cmd": "...", "arg": "..."}`.

use serde_json::{Value, json};
use std::io::BufRead;
use tailview_core::{Command, RemoteError, remote_command};

/// 한 줄의 최대 바이트(줄바꿈 제외).
pub const MAX_LINE: usize = 64 * 1024;

/// 허용된 요청.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// 코어 허용 목록(`remote_allowed`)의 명령.
    Execute(Command),
    /// 상태 조회.
    State,
    /// 창 스크린샷(PNG를 소켓으로 돌려준다. 경로 인자는 없다).
    Screenshot,
    /// 일괄 변환 대화상자(M13b)의 칸을 채운다(`키=값` 줄들). 원본 삭제·덮어쓰기는 원격으로 켤 수 없다.
    ConvertSet(String),
    /// 대화상자의 "변환 시작" 버튼을 누른 것과 같다.
    ConvertStart,
    /// 도는 변환을 취소한다("취소" 버튼과 같다).
    ConvertCancel,
}

/// 요청을 받아들이지 않는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    /// JSON 객체 줄이 아님(HTTP 요청 줄 포함). 연결을 끊는다.
    NotJson,
    /// JSON 문법 오류.
    Json,
    /// 객체 모양이 틀림(`cmd` 없음, 문자열 아님, `screenshot`에 인자 등).
    BadRequest,
    UnknownCommand,
    /// 허용 목록 밖 명령.
    NotAllowed,
    MissingArg,
}

impl ParseError {
    /// 응답에 쓰는 짧은 코드.
    pub fn code(self) -> &'static str {
        match self {
            Self::NotJson => "not_json",
            Self::Json => "bad_json",
            Self::BadRequest => "bad_request",
            Self::UnknownCommand => "unknown_command",
            Self::NotAllowed => "not_allowed",
            Self::MissingArg => "missing_arg",
        }
    }

    /// 연결을 끊어야 하는 오류인가(프로토콜 위반).
    pub fn is_fatal(self) -> bool {
        self == Self::NotJson
    }
}

/// 한 줄을 읽은 결과.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// 줄바꿈을 뺀 바이트.
    Data(Vec<u8>),
    /// 상한(`max`)을 넘음. 나머지는 읽지 않는다.
    TooLong,
    /// 연결이 닫힘(줄바꿈 없이 끝난 마지막 조각은 버린다).
    Closed,
}

/// 줄 하나를 `max` 바이트까지만 읽는다. 상한을 넘으면 더 버퍼링하지 않고 `TooLong`.
pub fn read_line_limited<R: BufRead>(reader: &mut R, max: usize) -> std::io::Result<Line> {
    let mut line = Vec::new();
    loop {
        let buf = match reader.fill_buf() {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if buf.is_empty() {
            return Ok(Line::Closed);
        }
        let newline = buf.iter().position(|&b| b == b'\n');
        let take = newline.unwrap_or(buf.len());
        if line.len() + take > max {
            return Ok(Line::TooLong);
        }
        line.extend_from_slice(buf.get(..take).unwrap_or_default());
        reader.consume(take + usize::from(newline.is_some()));
        if newline.is_some() {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(Line::Data(line));
        }
    }
}

/// 두 토큰이 같은가(길이가 같을 때 모든 바이트를 훑는다).
pub fn token_matches(given: &[u8], expected: &[u8]) -> bool {
    given.len() == expected.len()
        && given
            .iter()
            .zip(expected)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// `auth <토큰>` 첫 줄이 맞는가.
pub fn check_auth(line: &[u8], token: &str) -> bool {
    line.strip_prefix(b"auth ")
        .is_some_and(|given| token_matches(given, token.as_bytes()))
}

/// JSON 줄 하나를 요청으로 바꾼다.
pub fn parse_request(line: &[u8]) -> Result<Request, ParseError> {
    let text = std::str::from_utf8(line).map_err(|_| ParseError::NotJson)?;
    if !text.trim_start().starts_with('{') {
        return Err(ParseError::NotJson);
    }
    let value: Value = serde_json::from_str(text).map_err(|_| ParseError::Json)?;
    let obj = value.as_object().ok_or(ParseError::BadRequest)?;
    let cmd = obj
        .get("cmd")
        .and_then(Value::as_str)
        .ok_or(ParseError::BadRequest)?;
    let arg = match obj.get("arg") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.as_str()),
        Some(_) => return Err(ParseError::BadRequest),
    };
    match cmd {
        "state" | "screenshot" if arg.is_some() || obj.len() > 1 => Err(ParseError::BadRequest),
        "convert.start" | "convert.cancel" if arg.is_some() || obj.len() > 1 => {
            Err(ParseError::BadRequest)
        }
        "state" => Ok(Request::State),
        "screenshot" => Ok(Request::Screenshot),
        "convert.start" => Ok(Request::ConvertStart),
        "convert.cancel" => Ok(Request::ConvertCancel),
        "convert.set" => arg
            .map(|a| Request::ConvertSet(a.to_owned()))
            .ok_or(ParseError::MissingArg),
        id => remote_command(id, arg)
            .map(Request::Execute)
            .map_err(|e| match e {
                RemoteError::Unknown => ParseError::UnknownCommand,
                RemoteError::NotAllowed => ParseError::NotAllowed,
                RemoteError::MissingArg => ParseError::MissingArg,
            }),
    }
}

/// 오류 응답 줄(줄바꿈 제외).
pub fn error_line(code: &str) -> String {
    json!({"ok": false, "error": code}).to_string()
}

/// 성공 응답 줄. `extra`의 키를 `ok` 옆에 합친다.
pub fn ok_line(extra: Value) -> String {
    let mut obj = serde_json::Map::new();
    obj.insert("ok".into(), Value::Bool(true));
    if let Value::Object(more) = extra {
        obj.extend(more);
    }
    Value::Object(obj).to_string()
}

/// 표준 base64(패딩 있음).
pub fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let sym = |n: u32| char::from(ALPHABET.get((n & 63) as usize).copied().unwrap_or(b'='));
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (b(0) << 16) | (b(1) << 8) | b(2);
        out.push(sym(n >> 18));
        out.push(sym(n >> 12));
        out.push(if chunk.len() > 1 { sym(n >> 6) } else { '=' });
        out.push(if chunk.len() > 2 { sym(n) } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn read(bytes: &[u8], max: usize) -> Line {
        read_line_limited(&mut Cursor::new(bytes.to_vec()), max).unwrap()
    }

    #[test]
    fn reads_one_line_without_newline() {
        assert_eq!(read(b"abc\nrest", 10), Line::Data(b"abc".to_vec()));
        assert_eq!(read(b"abc\r\n", 10), Line::Data(b"abc".to_vec()));
        assert_eq!(read(b"\n", 10), Line::Data(Vec::new()));
    }

    #[test]
    fn line_limit_is_exact() {
        assert_eq!(read(b"12345\n", 5), Line::Data(b"12345".to_vec()));
        assert_eq!(read(b"123456\n", 5), Line::TooLong);
    }

    #[test]
    fn overlong_line_without_newline_is_rejected_not_buffered() {
        let big = vec![b'a'; MAX_LINE + 1];
        assert_eq!(read(&big, MAX_LINE), Line::TooLong);
    }

    #[test]
    fn max_line_is_64_kib() {
        assert_eq!(MAX_LINE, 65_536);
        let mut ok = vec![b'a'; MAX_LINE];
        ok.push(b'\n');
        assert!(matches!(read(&ok, MAX_LINE), Line::Data(d) if d.len() == MAX_LINE));
    }

    #[test]
    fn closed_connection_is_reported() {
        assert_eq!(read(b"", 10), Line::Closed);
        assert_eq!(read(b"partial", 10), Line::Closed);
    }

    #[test]
    fn reads_across_small_buffers() {
        let mut r = std::io::BufReader::with_capacity(2, Cursor::new(b"hello world\nx".to_vec()));
        assert_eq!(
            read_line_limited(&mut r, 100).unwrap(),
            Line::Data(b"hello world".to_vec())
        );
    }

    #[test]
    fn auth_accepts_only_exact_token() {
        assert!(check_auth(b"auth secret", "secret"));
        assert!(!check_auth(b"auth secreT", "secret"));
        assert!(!check_auth(b"auth secret ", "secret"));
        assert!(!check_auth(b"auth", "secret"));
        assert!(!check_auth(b"auth ", "secret"));
        assert!(!check_auth(b"AUTH secret", "secret"));
        assert!(!check_auth(b"secret", "secret"));
        assert!(!check_auth(b"", "secret"));
        assert!(!check_auth(b"GET / HTTP/1.1", "secret"));
    }

    #[test]
    fn http_request_lines_are_fatal() {
        for l in [
            "GET / HTTP/1.1",
            "POST /x HTTP/1.1",
            "PUT / HTTP/1.1",
            "OPTIONS * HTTP/1.1",
            "CONNECT a:1 HTTP/1.1",
        ] {
            let e = parse_request(l.as_bytes()).unwrap_err();
            assert_eq!(e, ParseError::NotJson, "{l}");
            assert!(e.is_fatal());
        }
    }

    #[test]
    fn non_utf8_and_non_object_lines_are_fatal_or_bad() {
        assert_eq!(parse_request(&[0xFF, 0xFE]), Err(ParseError::NotJson));
        assert_eq!(parse_request(b""), Err(ParseError::NotJson));
        assert_eq!(parse_request(b"hello"), Err(ParseError::NotJson));
        assert_eq!(parse_request(b"{not json"), Err(ParseError::Json));
        assert!(!ParseError::Json.is_fatal());
    }

    #[test]
    fn parses_state_and_screenshot() {
        assert_eq!(parse_request(br#"{"cmd":"state"}"#), Ok(Request::State));
        assert_eq!(
            parse_request(br#"{"cmd":"screenshot"}"#),
            Ok(Request::Screenshot)
        );
        assert_eq!(
            parse_request(br#"  {"cmd" : "state"}  "#),
            Ok(Request::State)
        );
    }

    #[test]
    fn the_convert_requests_are_parsed_and_only_set_takes_an_argument() {
        assert_eq!(
            parse_request(br#"{"cmd":"convert.start"}"#),
            Ok(Request::ConvertStart)
        );
        assert_eq!(
            parse_request(br#"{"cmd":"convert.cancel"}"#),
            Ok(Request::ConvertCancel)
        );
        assert_eq!(
            parse_request(br#"{"cmd":"convert.set","arg":"format=png\nquality=80"}"#),
            Ok(Request::ConvertSet("format=png\nquality=80".into()))
        );
        assert_eq!(
            parse_request(br#"{"cmd":"convert.set"}"#),
            Err(ParseError::MissingArg)
        );
        for l in [
            r#"{"cmd":"convert.start","arg":"x"}"#,
            r#"{"cmd":"convert.cancel","arg":"x"}"#,
        ] {
            assert_eq!(
                parse_request(l.as_bytes()),
                Err(ParseError::BadRequest),
                "{l}"
            );
        }
        // 대화상자를 여닫는 코어 명령은 원격 불가다(열려면 `--ui convert`).
        for id in ["convert.open", "convert.close"] {
            let line = format!(r#"{{"cmd":"{id}"}}"#);
            assert_eq!(parse_request(line.as_bytes()), Err(ParseError::NotAllowed));
        }
    }

    #[test]
    fn screenshot_never_takes_a_path() {
        for l in [
            r#"{"cmd":"screenshot","path":"/tmp/x.png"}"#,
            r#"{"cmd":"screenshot","arg":"/tmp/x.png"}"#,
            r#"{"cmd":"state","arg":"x"}"#,
        ] {
            assert_eq!(
                parse_request(l.as_bytes()),
                Err(ParseError::BadRequest),
                "{l}"
            );
        }
    }

    #[test]
    fn executes_allowed_commands_only() {
        assert_eq!(
            parse_request(br#"{"cmd":"view.zoom_in"}"#),
            Ok(Request::Execute(Command::ZoomIn))
        );
        assert_eq!(
            parse_request(br#"{"cmd":"file.open","arg":"/a/b.png"}"#),
            Ok(Request::Execute(Command::Open("/a/b.png".into())))
        );
        assert_eq!(
            parse_request(br#"{"cmd":"file.open"}"#),
            Err(ParseError::MissingArg)
        );
        assert_eq!(
            parse_request(br#"{"cmd":"app.quit"}"#),
            Err(ParseError::NotAllowed)
        );
        assert_eq!(
            parse_request(br#"{"cmd":"file.open_dialog"}"#),
            Err(ParseError::NotAllowed)
        );
        assert_eq!(
            parse_request(br#"{"cmd":"view.pan"}"#),
            Err(ParseError::NotAllowed)
        );
        assert_eq!(
            parse_request(br#"{"cmd":"rm -rf"}"#),
            Err(ParseError::UnknownCommand)
        );
    }

    #[test]
    fn every_command_outside_the_allow_list_is_rejected() {
        for def in tailview_core::COMMANDS.iter().filter(|d| !d.remote_allowed) {
            let line = format!(r#"{{"cmd":"{}","arg":"/x"}}"#, def.id.as_str());
            assert_eq!(
                parse_request(line.as_bytes()),
                Err(ParseError::NotAllowed),
                "{line}"
            );
        }
    }

    #[test]
    fn malformed_shapes_are_bad_requests() {
        for l in [
            r#"{}"#,
            r#"{"cmd":5}"#,
            r#"{"cmd":null}"#,
            r#"{"cmd":"view.fit","arg":5}"#,
            r#"{"arg":"x"}"#,
        ] {
            assert_eq!(
                parse_request(l.as_bytes()),
                Err(ParseError::BadRequest),
                "{l}"
            );
        }
    }

    #[test]
    fn deeply_nested_json_does_not_crash() {
        let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        let line = format!(r#"{{"cmd":{deep}}}"#);
        assert_eq!(parse_request(line.as_bytes()), Err(ParseError::Json));
    }

    #[test]
    fn response_lines_are_single_line_json() {
        let e = error_line("not_allowed");
        assert_eq!(e, r#"{"error":"not_allowed","ok":false}"#);
        let o = ok_line(json!({"state": {"loading": false}}));
        assert!(!o.contains('\n'));
        let v: Value = serde_json::from_str(&o).unwrap();
        assert_eq!(v["ok"], Value::Bool(true));
        assert_eq!(v["state"]["loading"], Value::Bool(false));
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        for (input, want) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64_encode(input.as_bytes()), want);
        }
        assert_eq!(base64_encode(&[0xFB, 0xFF, 0xBF]), "+/+/");
    }
}
