//! 경로 도우미: Windows 긴 경로(`\\?\` 접두)와 같은 파일 판정. 접두는 **파일 시스템을 부르는 자리**에서만 붙이고(검증·표시·
//! 저장에는 원래 경로), 검증 함수 `is_rejected_path`는 로컬 드라이브 접두(`\\?\C:\`)를 이미 허용한다.

use std::borrow::Cow;
use std::path::Path;

/// 이보다 짧은 경로는 접두 없이도 된다(MAX_PATH 260, 폴더 248에 여유).
const LONG: usize = 240;

/// Windows 규칙의 문자열 변환(어느 OS에서나 시험된다): 긴 드라이브·UNC 절대 경로를 `\\?\` 형태로 바꾼다. `/`는 `\`로,
/// `.`·`..`·겹친 구분자는 접두 경로가 해석해 주지 않으므로 미리 정리한다. 바꿀 필요가 없거나 바꿀 수 없으면(상대 경로,
/// 이미 접두, 장치 경로, 루트 위로 올라가는 `..`) `None`.
pub fn extended_path_text(s: &str) -> Option<String> {
    if s.len() < LONG {
        return None;
    }
    let norm = s.replace('/', "\\");
    if ["\\\\?\\", "\\\\.\\", "\\??\\"]
        .iter()
        .any(|p| norm.starts_with(p))
    {
        return None;
    }
    let (head, rest) = if let Some(unc) = norm.strip_prefix("\\\\") {
        let mut it = unc.splitn(3, '\\');
        let (server, share) = (it.next()?, it.next()?);
        if server.is_empty() || share.is_empty() {
            return None;
        }
        (
            format!("\\\\?\\UNC\\{server}\\{share}\\"),
            it.next().unwrap_or(""),
        )
    } else {
        let b = norm.as_bytes();
        let drive = b.first().is_some_and(u8::is_ascii_alphabetic)
            && b.get(1) == Some(&b':')
            && b.get(2) == Some(&b'\\');
        if !drive {
            return None;
        }
        (format!("\\\\?\\{}\\", norm.get(..2)?), norm.get(3..)?)
    };
    let mut parts: Vec<&str> = Vec::new();
    for c in rest.split('\\') {
        match c {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            c => parts.push(c),
        }
    }
    Some(format!("{head}{}", parts.join("\\")))
}

/// 파일 시스템 호출에 넘길 경로. Windows에서 긴 경로면 `\\?\` 접두 경로, 그 밖에는 그대로.
pub fn long_path(path: &Path) -> Cow<'_, Path> {
    #[cfg(windows)]
    if let Some(long) = path.to_str().and_then(extended_path_text) {
        return Cow::Owned(std::path::PathBuf::from(long));
    }
    Cow::Borrowed(path)
}

/// 두 경로가 같은 파일(링크·대소문자 무시 파일 시스템 포함)인가. 하나라도 없으면 `false`.
pub fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(a), std::fs::metadata(b)) {
            (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        match (
            std::fs::canonicalize(long_path(a)),
            std::fs::canonicalize(long_path(b)),
        ) {
            (Ok(x), Ok(y)) => x == y,
            _ => false,
        }
    }
}

/// 보관함 같은 대상 폴더를 쓸 수 있는가: 거부 경로가 아니고, 있고, 폴더이고, 쓰기 금지(읽기 전용)가 아니다. 설정 파일에서 읽은
/// 값이므로 쓰기 직전에 다시 확인한다. 실제 쓰기 권한은 쓸 때 오류(`PermissionDenied`)로 드러난다.
pub fn usable_dir(dir: &Path) -> bool {
    !crate::source::is_rejected_path(dir)
        && std::fs::metadata(long_path(dir))
            .is_ok_and(|m| m.is_dir() && !m.permissions().readonly())
}
