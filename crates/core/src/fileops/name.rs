//! 파일 이름 검증·충돌 접미사·압축 항목 이름 정화. 사용자가 입력한 이름이든 압축 안 이름이든 파일 경로의 한 요소로만
//! 쓰이게 한다(경로 탈출 차단). 규칙은 Windows 기준으로 가장 엄격하게 모든 OS에 같이 적용한다.

use crate::error::{ErrorKind, ViewerError};
use crate::i18n::MsgKey;
use crate::source::is_reserved_device_name;

/// 파일 이름 한 요소의 바이트 상한.
pub const MAX_NAME_BYTES: usize = 255;
/// 충돌 접미사 ` (n)`의 끝(이를 넘으면 포기).
pub const MAX_SUFFIX: u32 = 9_999;

/// 이름을 거부하는 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    TooLong,
    Separator,
    DotName,
    ForbiddenChar,
    Reserved,
    TrailingDotOrSpace,
}

impl NameProblem {
    /// 입력창 아래에 보일 문구 키.
    pub fn msg_key(self) -> MsgKey {
        match self {
            Self::Empty => MsgKey::NameEmpty,
            Self::TooLong => MsgKey::NameTooLong,
            Self::Separator => MsgKey::NameSeparator,
            Self::DotName => MsgKey::NameDot,
            Self::ForbiddenChar => MsgKey::NameForbiddenChar,
            Self::Reserved => MsgKey::NameReserved,
            Self::TrailingDotOrSpace => MsgKey::NameTrailing,
        }
    }

    /// `BadName` 오류로.
    pub fn to_error(self) -> ViewerError {
        ViewerError::new(ErrorKind::BadName, format!("{self:?}"))
    }
}

fn forbidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')
        // 방향 제어 문자: 확장자를 속이는 데 쓰인다.
        || matches!(c, '\u{200b}' | '\u{200d}' | '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
        || matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// 파일 이름(경로 아님) 하나가 쓸 수 있는가.
pub fn validate_file_name(name: &str) -> Result<(), NameProblem> {
    if name.trim().is_empty() {
        return Err(NameProblem::Empty);
    }
    if name == "." || name == ".." {
        return Err(NameProblem::DotName);
    }
    if name.contains(['/', '\\']) {
        return Err(NameProblem::Separator);
    }
    if name.chars().any(forbidden) {
        return Err(NameProblem::ForbiddenChar);
    }
    if is_reserved_device_name(name) {
        return Err(NameProblem::Reserved);
    }
    if name.ends_with(['.', ' ']) {
        return Err(NameProblem::TrailingDotOrSpace);
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(NameProblem::TooLong);
    }
    Ok(())
}

/// (이름 몸통, 확장자(점 포함)). 맨 앞 점(`.hidden`)과 끝 점(`a.`)은 확장자가 아니다.
pub fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name.split_at(i),
        _ => (name, ""),
    }
}

/// 확장자 앞에 ` (n)`을 붙인 이름.
pub fn suffixed(name: &str, n: u32) -> String {
    let (stem, ext) = split_name(name);
    format!("{stem} ({n}){ext}")
}

/// `taken`이 아닌 첫 이름: 그대로, 안 되면 ` (2)`, ` (3)`… `MAX_SUFFIX`까지 확인하고 포기(`None`).
pub fn unique_name(name: &str, taken: &dyn Fn(&str) -> bool) -> Option<String> {
    if !taken(name) {
        return Some(name.to_owned());
    }
    (2..=MAX_SUFFIX)
        .map(|n| suffixed(name, n))
        .find(|c| !taken(c))
}

/// 압축 항목의 원래 이름 → 안전한 평평한 파일 이름. 마지막 요소만 쓰고, 금지 문자는 `_`, 장치 이름은 `_` 접두,
/// 끝 점·공백 제거, 길이는 확장자를 남기고 글자 경계에서 자른다. 결과는 항상 `validate_file_name`을 통과한다.
pub fn sanitize_entry_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let mut s: String = last
        .chars()
        .map(|c| if forbidden(c) { '_' } else { c })
        .collect();
    s.truncate(s.trim_end_matches(['.', ' ']).len());
    if s.trim().is_empty() || s == "." || s == ".." {
        return "image".to_owned();
    }
    if is_reserved_device_name(&s) {
        s.insert(0, '_');
    }
    if s.len() > MAX_NAME_BYTES {
        let (stem, ext) = split_name(&s);
        let ext = if ext.len() <= 16 { ext } else { "" };
        let room = MAX_NAME_BYTES - ext.len();
        let cut = (0..=room.min(stem.len()))
            .rev()
            .find(|&i| stem.is_char_boundary(i))
            .unwrap_or(0);
        s = format!("{}{ext}", stem.get(..cut).unwrap_or(""));
        // 자른 뒤 끝이 점·공백이 되면 다시 걷는다(보안 L5). 다 걷히면 기본 이름.
        s.truncate(s.trim_end_matches(['.', ' ']).len());
        if s.is_empty() {
            return "image".to_owned();
        }
    }
    s
}

/// 한 작업(계획) 안에서 이름을 겹치지 않게 나눠 주는 도구. 대상 폴더에 이미 있는 이름(`taken`)과 이미 나눠 준 이름을
/// 피하고(대소문자 무시), 같은 이름이 거듭 오면 이어서 세므로 N개에 확인 횟수가 O(N)이다(제곱 아님).
pub struct Namer<'a> {
    taken: &'a dyn Fn(&str) -> bool,
    planned: std::collections::HashSet<String>,
    next: std::collections::HashMap<String, u32>,
}

impl<'a> Namer<'a> {
    pub fn new(taken: &'a dyn Fn(&str) -> bool) -> Self {
        Self {
            taken,
            planned: Default::default(),
            next: Default::default(),
        }
    }

    /// `name`(충돌하면 접미사를 붙인 이름)을 확보한다. 접미사가 바닥나면 `None`.
    pub fn claim(&mut self, name: &str) -> Option<String> {
        let key = name.to_lowercase();
        let start = self.next.get(&key).copied().unwrap_or(1);
        for n in start..=MAX_SUFFIX {
            let cand = if n == 1 {
                name.to_owned()
            } else {
                suffixed(name, n)
            };
            let lower = cand.to_lowercase();
            if !self.planned.contains(&lower) && !(self.taken)(&cand) {
                self.planned.insert(lower);
                self.next.insert(key, n.saturating_add(1));
                return Some(cand);
            }
        }
        None
    }
}

/// 이름 바꾸기 입력에 확장자가 없으면 원래 확장자를 붙인다("확장자 유지" 기본). 입력이 비면 그대로 비어 있다.
pub fn complete_extension(old: &str, typed: &str) -> String {
    let (_, old_ext) = split_name(old);
    let (_, new_ext) = split_name(typed);
    // 입력의 점 뒤가 이미지 확장자(또는 원래 확장자)일 때만 "확장자를 직접 쓴 것"으로 본다: `2024.01.05`의 `05`는 확장자가 아니다.
    let ext = new_ext.trim_start_matches('.').to_ascii_lowercase();
    let typed_ext = !ext.is_empty()
        && (ext == old_ext.trim_start_matches('.').to_ascii_lowercase()
            || crate::collection::IMAGE_EXTENSIONS.contains(&ext.as_str()));
    if typed.is_empty() || typed_ext {
        typed.to_owned()
    } else {
        format!("{typed}{old_ext}")
    }
}
