//! 명령줄 문구(한국어·영어). 두 언어를 한 자리에서 같이 적어 누락이 생기지 않게 한다.

use crate::args::UsageError;
use tailview_core::convert::{MetaWhy, Note, SkipReason};
use tailview_core::{ErrorKind, Lang, MsgKey, text};

/// 두 언어 중 하나를 고른다.
pub fn bi(lang: Lang, ko: String, en: String) -> String {
    match lang {
        Lang::Ko => ko,
        Lang::En => en,
    }
}

/// 사람이 읽는 출력에 이름을 쓸 때: 제어 문자(터미널 이스케이프·줄바꿈)와 방향 바꿈 문자는 `\x1b`·`\n`·`\u{202e}`처럼 보이게 한다.
/// 이름은 적대적 입력이다(JSON 경로는 따로 이스케이프한다).
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_ascii_control() => out.push_str(&format!("\\x{:02x}", c as u32)),
            c if c.is_control()
                || matches!(
                    c,
                    '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
                ) =>
            {
                out.push_str(&format!("\\u{{{:x}}}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

/// 오류 종류의 사용자 문구(코어 표).
pub fn reason(lang: Lang, kind: ErrorKind) -> &'static str {
    text(lang, kind.msg_key())
}

pub fn same_file_reason(lang: Lang) -> &'static str {
    text(lang, MsgKey::ReasonSameFile)
}

pub fn skip_reason(lang: Lang, r: SkipReason) -> &'static str {
    match (lang, r) {
        (Lang::Ko, SkipReason::Exists) => "같은 이름이 이미 있음",
        (Lang::En, SkipReason::Exists) => "a file with that name exists",
        (Lang::Ko, SkipReason::DuplicateTarget) => "앞선 입력이 같은 출력 이름을 씀",
        (Lang::En, SkipReason::DuplicateTarget) => "an earlier input uses the same output name",
        (Lang::Ko, SkipReason::DuplicateInput) => "같은 입력이 목록에 또 있음",
        (Lang::En, SkipReason::DuplicateInput) => "the same input is listed twice",
    }
}

pub fn note(lang: Lang, n: Note) -> String {
    match n {
        Note::MetaNotCopied(w) => {
            let (ko, en) = match w {
                MetaWhy::TargetUnsupported => (
                    "출력 형식이 EXIF를 담지 못함",
                    "the output format cannot hold EXIF",
                ),
                MetaWhy::SourceUnsupported => (
                    "원본 형식에서 EXIF를 꺼낼 수 없음",
                    "EXIF cannot be read from this source format",
                ),
                MetaWhy::TooLarge => ("EXIF 블록이 너무 큼", "the EXIF block is too large"),
                MetaWhy::Malformed => ("EXIF 블록이 손상됨", "the EXIF block is damaged"),
            };
            bi(
                lang,
                format!("메타데이터를 복사하지 못함({ko})"),
                format!("Metadata not copied ({en})"),
            )
        }
        Note::FirstFrameOnly => bi(
            lang,
            "애니메이션의 첫 프레임만 변환함".into(),
            "Only the first frame was converted".into(),
        ),
        Note::FirstPageOnly(n) => bi(
            lang,
            format!("여러 쪽({n}) 중 첫 쪽만 변환함"),
            format!("Only the first of {n} pages was converted"),
        ),
        Note::AlphaFlattened => bi(
            lang,
            "투명을 배경색 위에 합성함".into(),
            "Transparency was flattened onto the background color".into(),
        ),
    }
}

pub fn usage_error(lang: Lang, e: &UsageError) -> String {
    let e = &escaped(e);
    let (ko, en) = match e {
        UsageError::NoCommand => (
            "명령이 없습니다(예: tailview-cli convert <입력...> --to webp)".to_owned(),
            "missing command (e.g. tailview-cli convert <inputs...> --to webp)".to_owned(),
        ),
        UsageError::UnknownCommand(c) => (
            format!("알 수 없는 명령: {c}"),
            format!("unknown command: {c}"),
        ),
        UsageError::UnknownOption(o) => (
            format!("알 수 없는 옵션: {o}"),
            format!("unknown option: {o}"),
        ),
        UsageError::MissingValue(o) => (
            format!("{o}에 값이 없습니다"),
            format!("missing value for {o}"),
        ),
        UsageError::BadValue(o) => (
            format!("{o}의 값이 올바르지 않습니다"),
            format!("invalid value for {o}"),
        ),
        UsageError::MissingFormat => (
            "출력 형식(--to <형식>)이 필요합니다".to_owned(),
            "the output format (--to <format>) is required".to_owned(),
        ),
        UsageError::NoInputs => (
            "입력 파일이나 폴더가 없습니다".to_owned(),
            "no input files or folders given".to_owned(),
        ),
        UsageError::Conflict(a, b) => (
            format!("{a}와 {b}는 같이 쓸 수 없습니다"),
            format!("{a} and {b} cannot be used together"),
        ),
        UsageError::Requires(a, b) => (
            format!("{a}는 {b}와 같이 써야 합니다"),
            format!("{a} must be used together with {b}"),
        ),
    };
    bi(
        lang,
        format!("오류: {ko}\n자세한 사용법: tailview-cli --help"),
        format!("Error: {en}\nSee: tailview-cli --help"),
    )
}

pub const HELP_KO: &str = "\
꼬리보기 명령줄 도구 (tailview-cli)

사용법:
  tailview-cli convert <입력...> --to <형식> [옵션]
  tailview-cli --help | --version

입력은 이미지 파일이나 폴더입니다. 폴더는 그 안의 이미지 파일을 모읍니다(--recursive: 하위 폴더까지).
원본은 덮어쓰지 않습니다. 출력이 입력과 같은 파일이면 어떤 옵션에서도 거부합니다.

옵션:
  --to <형식>               출력 형식: jpeg, png, webp(무손실), gif, bmp, tiff, qoi (필수)
  --out, -o <폴더>          출력 폴더(없으면 한 단계만 만듦). 생략하면 각 원본 옆에 저장
  --quality <1-100>         JPEG 화질(기본 90)
  --max-side <px>           긴 변이 이 값 이하가 되게 줄임(비율 유지)
  --resize <WxH>            폭x높이 상자 안에 맞춤(800x, x600도 가능). --max-side와 같이 쓸 수 없음
  --upscale                 작은 이미지도 키움(기본: 키우지 않음)
  --pad <px>                사방 여백(px)
  --pad-color <RRGGBB[AA]>  여백 색(기본 흰색)
  --background <RRGGBB>     알파 없는 형식(JPEG·BMP·GIF)으로 갈 때 투명을 깔 배경색(기본 흰색)
  --prefix <글자>           출력 이름 앞에 붙임
  --suffix <글자>           출력 이름 뒤(확장자 앞)에 붙임
  --on-exists <정책>        같은 이름이 있을 때: skip(기본) | rename | overwrite
  --delete-source           변환하고 검증한 원본만 휴지통으로 보냄(기본 꺼짐)
  --copy-exif               EXIF(GPS 포함) 복사. JPEG·PNG·WebP로 갈 때만(기본 꺼짐)
  --no-fix-orientation      EXIF 방향을 픽셀에 반영하지 않음(--copy-exif와 함께일 때만)
  --jobs <1-20>             동시 작업 수(기본: 코어 수 - 1)
  --recursive, -r           폴더 입력을 하위 폴더까지
  --dry-run, -n             아무것도 쓰지 않고 계획만 보여 줌
  --json                    결과를 JSON 문서 하나로 출력
  --lang <ko|en>            메시지 언어

파일 연결·우클릭 메뉴 생성물(시스템에는 아무것도 등록하지 않고 파일만 씁니다):
  tailview-cli os-integration print --platform windows|macos --out <폴더> [--exe <exe 경로>] [--bundle-id <id>] [--version <버전>] [--extra-ext a,b] [--ignore-ext c] [--overwrite]
  tailview-cli os-integration plist [--bundle-id <id>] [--version <버전>]   (Info.plist를 표준 출력으로)

종료 코드:
  0 모두 성공(건너뜀 포함)
  1 일부 실패
  2 사용법 오류
  3 취소·중단(같은 쓰기 오류가 이어져 멈춘 경우 포함)
";

pub const HELP_EN: &str = "\
tailview-cli - command line tool of tailview

Usage:
  tailview-cli convert <inputs...> --to <format> [options]
  tailview-cli --help | --version

Inputs are image files or folders. A folder gives the image files in it (--recursive: subfolders too).
Originals are never overwritten. An output that would be the input file is refused under every option.

Options:
  --to <format>             output format: jpeg, png, webp (lossless), gif, bmp, tiff, qoi (required)
  --out, -o <folder>        output folder (one level is created if missing). Default: next to each source
  --quality <1-100>         JPEG quality (default 90)
  --max-side <px>           shrink so the long side is at most this (keeps the ratio)
  --resize <WxH>            fit inside a width x height box (800x or x600 also work). Not with --max-side
  --upscale                 also enlarge small images (default: never enlarge)
  --pad <px>                padding on all four sides (px)
  --pad-color <RRGGBB[AA]>  padding color (default white)
  --background <RRGGBB>     color under transparency for formats without alpha (JPEG, BMP, GIF; default white)
  --prefix <text>           put before the output name
  --suffix <text>           put after the output name (before the extension)
  --on-exists <policy>      when the name exists: skip (default) | rename | overwrite
  --delete-source           move a source to the trash only after its output is written and verified (default off)
  --copy-exif               copy EXIF (GPS included) when writing JPEG, PNG or WebP (default off)
  --no-fix-orientation      do not apply the EXIF orientation to the pixels (only with --copy-exif)
  --jobs <1-20>             parallel workers (default: cores - 1)
  --recursive, -r           descend into subfolders of folder inputs
  --dry-run, -n             write nothing, only show the plan
  --json                    print the result as one JSON document
  --lang <ko|en>            message language

File association and context menu files (writes files only; nothing is registered with the system):
  tailview-cli os-integration print --platform windows|macos --out <folder> [--exe <exe path>] [--bundle-id <id>] [--version <version>] [--extra-ext a,b] [--ignore-ext c] [--overwrite]
  tailview-cli os-integration plist [--bundle-id <id>] [--version <version>]   (Info.plist to stdout)

Exit codes:
  0 all succeeded (skips included)
  1 some items failed
  2 usage error
  3 cancelled or stopped (including repeated write failures)
";

/// 사용법 오류 안의 사용자 입력 문자열을 `plain`으로 바꾼 사본.
fn escaped(e: &UsageError) -> UsageError {
    match e {
        UsageError::UnknownCommand(c) => UsageError::UnknownCommand(plain(c)),
        UsageError::UnknownOption(o) => UsageError::UnknownOption(plain(o)),
        UsageError::MissingValue(o) => UsageError::MissingValue(plain(o)),
        UsageError::BadValue(o) => UsageError::BadValue(plain(o)),
        UsageError::Conflict(a, b) => UsageError::Conflict(plain(a), plain(b)),
        UsageError::Requires(a, b) => UsageError::Requires(plain(a), plain(b)),
        UsageError::NoCommand | UsageError::MissingFormat | UsageError::NoInputs => e.clone(),
    }
}
