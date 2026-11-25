//! 새 창(#A1)은 새 프로세스다: `current_exe`에 파일 경로 인자 하나(셸 금지, threat-model 외부 실행). 실행은 UI가
//! `Command::new(exe).args(new_window_args(path))`로 하고, 여기서는 인자만 만든다.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// 새 창 프로세스에 넘길 인자. 경로가 `-`로 시작하면 옵션으로 읽히지 않게 `./`를 붙인다.
pub fn new_window_args(path: &Path) -> Vec<OsString> {
    let starts_with_dash = path.as_os_str().to_string_lossy().starts_with('-');
    let arg = if starts_with_dash {
        Path::new(".").join(path)
    } else {
        PathBuf::from(path)
    };
    vec![arg.into_os_string()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(p: &str) -> OsString {
        let mut a = new_window_args(Path::new(p));
        assert_eq!(a.len(), 1, "{p}");
        a.remove(0)
    }

    #[test]
    fn ordinary_paths_are_passed_as_is() {
        assert_eq!(one("/pics/a.png"), OsString::from("/pics/a.png"));
        assert_eq!(one("a b/한글.png"), OsString::from("a b/한글.png"));
        assert_eq!(one("./-x.png"), OsString::from("./-x.png"));
        assert_eq!(one("C:\\pics\\a.png"), OsString::from("C:\\pics\\a.png"));
    }

    #[test]
    fn paths_starting_with_a_dash_get_a_dot_slash_prefix() {
        let got = one("-rf.png");
        assert_eq!(Path::new(&got), Path::new("./-rf.png"));
        assert!(!got.to_string_lossy().starts_with('-'));
        let got = one("--control");
        assert!(!got.to_string_lossy().starts_with('-'));
        assert!(Path::new(&got).ends_with("--control"));
    }

    #[test]
    fn empty_and_odd_paths_do_not_panic() {
        assert_eq!(new_window_args(Path::new("")).len(), 1);
        assert_eq!(one("-"), one("-"));
        assert!(!one("-").to_string_lossy().starts_with('-'));
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_paths_keep_their_exact_bytes() {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let p = Path::new(std::ffi::OsStr::from_bytes(b"/d/\xff.png"));
        assert_eq!(
            new_window_args(p).remove(0).into_vec(),
            b"/d/\xff.png".to_vec()
        );
        let dash = Path::new(std::ffi::OsStr::from_bytes(b"-\xff.png"));
        assert_eq!(
            new_window_args(dash).remove(0).into_vec(),
            b"./-\xff.png".to_vec()
        );
    }
}
