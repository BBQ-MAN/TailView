//! OS를 부르는 일: 휴지통(`Trasher`), 파일 관리자에서 보기, 새 창. 코어는 이 모듈을 모른다(트레잇과 인자 구성만 안다).
//! 다른 프로그램은 셸 없이 `Command::new(<절대 경로>).args(..)`로만 부른다(threat-model 외부 실행).

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tailview_core::{ErrorKind, Trasher, ViewerError, new_window_args};

/// `trash` 크레이트로 휴지통에 보낸다. 실패해도 영구 삭제로 대신하지 않는다(그런 코드가 없다).
#[derive(Debug)]
pub struct SystemTrash {
    ctx: trash::TrashContext,
}

impl SystemTrash {
    pub fn new() -> Self {
        // 기본 Finder 방식은 `osascript`를 띄우고 자동화 권한을 물을 수 있다: 프로세스 안 호출로 바꾼다.
        #[cfg(target_os = "macos")]
        let ctx = {
            use trash::macos::{DeleteMethod, TrashContextExtMacos};
            let mut ctx = trash::TrashContext::default();
            ctx.set_delete_method(DeleteMethod::NsFileManager);
            ctx
        };
        #[cfg(not(target_os = "macos"))]
        let ctx = trash::TrashContext::default();
        Self { ctx }
    }
}

impl Default for SystemTrash {
    fn default() -> Self {
        Self::new()
    }
}

/// 휴지통 오류를 화면용 종류로. 원문(경로가 섞일 수 있다)은 버리고 종류만 남긴다.
///
/// `Os`·`Unknown`은 휴지통이 없는 위치(네트워크·외장 볼륨)에서 나는 모양이라 `NoTrash`로
/// 보고 코어가 "완전 삭제로 다시 묻기"를 낸다(D-103). 같은 모양의 다른 실패도 이쪽으로 오지만 그래도 확인(기본 취소)을
/// 다시 거치고 영구 삭제로 **대신하지는** 않는다. 위치별 확인은 실기기 항목(체크리스트 M8-14).
pub fn trash_error_kind(e: &trash::Error) -> ErrorKind {
    match e {
        trash::Error::CouldNotAccess { .. } => ErrorKind::PermissionDenied,
        trash::Error::TargetedRoot => ErrorKind::BadPath,
        trash::Error::Os { .. } | trash::Error::Unknown { .. } => ErrorKind::NoTrash,
        _ => ErrorKind::Io,
    }
}

impl Trasher for SystemTrash {
    fn trash(&self, path: &Path) -> Result<(), ViewerError> {
        self.ctx
            .delete(path)
            .map_err(|e| ViewerError::new(trash_error_kind(&e), "move to trash failed"))
    }
}

/// 시험 빌드에서 앱이 시작하는 휴지통: 부르면 횟수만 세고 거절한다(진짜 사용자 휴지통을 건드리지 않는다). 하네스가 횟수를 본다.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct ForbiddenTrash {
    calls: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl ForbiddenTrash {
    pub fn calls(&self) -> usize {
        self.calls.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
impl Trasher for ForbiddenTrash {
    fn trash(&self, _: &Path) -> Result<(), ViewerError> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(ViewerError::new(
            ErrorKind::NoTrash,
            "tests must inject a fake Trasher",
        ))
    }
}

/// 실행할 다른 프로그램: 절대 경로 실행 파일과 인자.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// 따옴표를 std에 맡기지 않고 그대로 붙이는 인자(Windows `explorer.exe /select,"<경로>"` 전용). 다른 OS는 쓰지 않는다.
    pub raw_args: Vec<OsString>,
}

/// 경로가 `-`로 시작해도 옵션으로 읽히지 않는 인자(코어 `new_window_args`와 같은 규칙).
fn safe_arg(path: &Path) -> OsString {
    new_window_args(path).into_iter().next().unwrap_or_default()
}

/// 다른 프로그램에 넘기기 전에 절대 경로로 만든다(현재 폴더가 달라져도 같은 파일을 가리킨다). 못 만들면 그대로.
fn absolute_or_same(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// macOS: `/usr/bin/open -R <경로>`(Finder에서 그 파일을 고른다).
pub fn reveal_spec_macos(path: &Path) -> LaunchSpec {
    LaunchSpec {
        program: PathBuf::from("/usr/bin/open"),
        args: vec![OsString::from("-R"), safe_arg(path)],
        raw_args: Vec::new(),
    }
}

/// explorer.exe의 `/select,"<경로>"` 한 덩어리. explorer는 이 꼴(쉼표 바로 뒤 따옴표)만 제대로 읽으므로 따옴표를
/// 항상 붙인다. `"`가 든 경로는 인자를 깨뜨릴 수 있어 `None`(Windows 파일 이름에는 `"`를 쓸 수 없다).
pub fn explorer_select_arg(path: &Path) -> Option<OsString> {
    if path.as_os_str().to_string_lossy().contains('"') {
        return None;
    }
    let mut arg = OsString::from("/select,\"");
    arg.push(path);
    arg.push("\"");
    Some(arg)
}

/// Windows: `<SystemRoot>\explorer.exe /select,"<경로>"`(`raw_args`로 한 덩어리).
pub fn reveal_spec_windows(path: &Path, system_root: &OsStr) -> Option<LaunchSpec> {
    Some(LaunchSpec {
        program: PathBuf::from(system_root).join("explorer.exe"),
        args: Vec::new(),
        raw_args: vec![explorer_select_arg(path)?],
    })
}

/// 이 OS의 "파일 관리자에서 보기". 지원하지 않는 OS면 `None`. 경로는 절대 경로로 만들어 넘긴다.
pub fn reveal_spec(path: &Path) -> Option<LaunchSpec> {
    let path = absolute_or_same(path);
    if cfg!(target_os = "macos") {
        Some(reveal_spec_macos(&path))
    } else if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        reveal_spec_windows(&path, &root)
    } else {
        None
    }
}

/// 지도 주소를 기본 브라우저로 여는 명령(셸 없이). 코어가 만든 고정 템플릿(`https://www.openstreetmap.org/?mlat=<수>&mlon=<수>#map=16/<수>/<수>`)
/// 모양만 받는다: 수는 숫자·`-`·`.`뿐이어야 한다(다른 문자열이 새어 들어가도 실행하지 않는다). macOS `/usr/bin/open <url>`,
/// Windows `%SystemRoot%\explorer.exe <url>`. 그 밖의 OS는 `None`.
pub fn open_url_spec(url: &str) -> Option<LaunchSpec> {
    const HEAD: &str = "https://www.openstreetmap.org/?mlat=";
    let rest = url.strip_prefix(HEAD)?;
    let ok = rest.chars().all(|c| {
        c.is_ascii_digit()
            || matches!(
                c,
                '-' | '.' | '&' | '=' | '#' | '/' | 'm' | 'l' | 'o' | 'n' | 'a' | 'p'
            )
    }) && rest.matches("&mlon=").count() == 1
        && rest.matches("#map=16/").count() == 1;
    if !ok {
        return None;
    }
    if cfg!(target_os = "macos") {
        Some(LaunchSpec {
            program: PathBuf::from("/usr/bin/open"),
            args: vec![OsString::from(url)],
            raw_args: Vec::new(),
        })
    } else if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Some(LaunchSpec {
            program: PathBuf::from(root).join("explorer.exe"),
            args: vec![OsString::from(url)],
            raw_args: Vec::new(),
        })
    } else {
        None
    }
}

/// 새 창: 지금 실행 파일을 파일 경로 인자로 다시 띄운다.
pub fn new_window_spec(exe: PathBuf, args: Vec<OsString>) -> LaunchSpec {
    LaunchSpec {
        program: exe,
        args,
        raw_args: Vec::new(),
    }
}

/// 입출력을 연결하지 않고 시작한다. 끝난 자식은 작은 스레드가 거둔다(좀비 방지).
pub fn spawn(spec: &LaunchSpec) -> io::Result<()> {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    for raw in &spec.raw_args {
        std::os::windows::process::CommandExt::raw_arg(&mut command, raw);
    }
    let mut child = command.spawn()?;
    // 스레드를 못 만들면 자식은 우리가 끝날 때까지 좀비로 남을 뿐이다.
    let _ = std::thread::Builder::new()
        .name("tailview-reap".into())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_reveal_runs_the_absolute_open_with_dash_r_and_the_path_last() {
        let s = reveal_spec_macos(Path::new("/Users/a/사진 10.png"));
        assert_eq!(s.program, Path::new("/usr/bin/open"));
        assert!(s.program.is_absolute());
        assert_eq!(
            s.args,
            vec![OsString::from("-R"), OsString::from("/Users/a/사진 10.png")]
        );
    }

    #[test]
    fn a_path_starting_with_a_dash_gets_a_dot_slash_so_it_cannot_be_an_option() {
        let s = reveal_spec_macos(Path::new("-rf.png"));
        assert_eq!(s.args.get(1), Some(&OsString::from("./-rf.png")));
        // Windows는 경로가 `/select,"…"` 한 인자 안에 있어 옵션으로 읽힐 수 없다.
    }

    #[test]
    fn windows_reveal_uses_explorer_under_system_root_with_one_raw_select_argument() {
        let s = reveal_spec_windows(Path::new(r"D:\사진 a,b\1.png"), OsStr::new(r"C:\Windows"))
            .unwrap();
        assert_eq!(s.program, PathBuf::from(r"C:\Windows").join("explorer.exe"));
        assert!(
            s.args.is_empty(),
            "일반 인자로는 따옴표가 달라진다: {:?}",
            s.args
        );
        // 쉼표가 든 경로도 `/select,"<경로>"` 한 덩어리로 따옴표가 강제된다(explorer는 이 꼴만 받는다).
        assert_eq!(
            s.raw_args,
            vec![OsString::from(r#"/select,"D:\사진 a,b\1.png""#)]
        );
    }

    #[test]
    fn the_select_argument_always_quotes_even_without_spaces_and_refuses_a_quote_in_the_path() {
        assert_eq!(
            explorer_select_arg(Path::new(r"C:\a.png")),
            Some(OsString::from(r#"/select,"C:\a.png""#))
        );
        // `"`는 Windows 파일 이름에 못 쓴다. 인자를 깨뜨릴 수 있으니 만들지 않는다.
        assert_eq!(explorer_select_arg(Path::new(r#"C:\a".png"#)), None);
        assert_eq!(
            reveal_spec_windows(Path::new(r#"C:\a".png"#), OsStr::new(r"C:\Windows")),
            None
        );
    }

    #[test]
    fn a_relative_path_is_made_absolute_before_it_is_handed_to_another_program() {
        let rel = absolute_or_same(Path::new("x/y.png"));
        assert!(rel.is_absolute(), "{rel:?}");
        assert!(rel.ends_with("x/y.png"));
        let already = std::env::temp_dir().join("a.png");
        assert_eq!(absolute_or_same(&already), already);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_real_reveal_spec_hands_over_an_absolute_path() {
        let last = reveal_spec(Path::new("x/y.png")).and_then(|s| s.args.last().cloned());
        assert!(Path::new(&last.unwrap_or_default()).is_absolute());
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_paths_keep_their_bytes_in_the_reveal_arguments() {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let p = Path::new(OsStr::from_bytes(b"/d/\xff.png"));
        let s = reveal_spec_macos(p);
        assert_eq!(
            s.args.get(1).cloned().unwrap_or_default().into_vec(),
            b"/d/\xff.png".to_vec()
        );
    }

    #[test]
    fn new_window_passes_the_core_arguments_through_unchanged() {
        let args = new_window_args(Path::new("-a.png"));
        let s = new_window_spec(PathBuf::from("/app/tailview"), args.clone());
        assert_eq!(
            (s.program.as_path(), s.args),
            (Path::new("/app/tailview"), args)
        );
    }

    #[test]
    fn spawning_a_missing_program_is_an_error_not_a_panic() {
        let spec = LaunchSpec {
            program: PathBuf::from("/no/such/tailview-program"),
            args: Vec::new(),
            raw_args: Vec::new(),
        };
        assert_eq!(spawn(&spec).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    const MAP: &str =
        "https://www.openstreetmap.org/?mlat=37.566500&mlon=126.978000#map=16/37.566500/126.978000";

    #[test]
    fn open_url_accepts_only_the_fixed_map_template() {
        let spec = open_url_spec(MAP);
        if cfg!(any(target_os = "macos", windows)) {
            let spec = spec.unwrap();
            assert_eq!(spec.args, vec![OsString::from(MAP)]);
            assert!(spec.raw_args.is_empty());
            if cfg!(target_os = "macos") {
                assert_eq!(spec.program, PathBuf::from("/usr/bin/open"));
            } else {
                assert!(spec.program.ends_with("explorer.exe"));
            }
        } else {
            assert!(spec.is_none(), "다른 OS에는 지도 열기가 없다");
        }
    }

    #[test]
    fn open_url_rejects_anything_that_is_not_the_template() {
        for bad in [
            "",
            "file:///etc/passwd",
            "https://evil.example/?mlat=1&mlon=2#map=16/1/2",
            "http://www.openstreetmap.org/?mlat=1&mlon=2#map=16/1/2",
            "https://www.openstreetmap.org/?mlat=1;rm -rf /&mlon=2#map=16/1/2",
            "https://www.openstreetmap.org/?mlat=1&mlon=2#map=16/1/2 --flag",
            "https://www.openstreetmap.org/?mlat=1&mlon=2&mlon=3#map=16/1/2",
            "https://www.openstreetmap.org/?mlat=1&mlon=2",
            "https://www.openstreetmap.org/?mlat=$(id)&mlon=2#map=16/1/2",
            "https://www.openstreetmap.org/?mlat=1\"&mlon=2#map=16/1/2",
            "-a Calculator",
        ] {
            assert!(open_url_spec(bad).is_none(), "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn spawning_a_real_program_succeeds_without_waiting_for_it() {
        let spec = LaunchSpec {
            program: PathBuf::from("/usr/bin/true"),
            args: vec![OsString::from("--ignored")],
            raw_args: Vec::new(),
        };
        assert!(spawn(&spec).is_ok());
    }

    #[test]
    fn trash_errors_map_to_reasons_without_carrying_the_original_text() {
        let k = |e: trash::Error| trash_error_kind(&e);
        assert_eq!(
            k(trash::Error::CouldNotAccess {
                target: "/secret/path".into()
            }),
            ErrorKind::PermissionDenied
        );
        assert_eq!(k(trash::Error::TargetedRoot), ErrorKind::BadPath);
        assert_eq!(
            k(trash::Error::Unknown {
                description: "/secret/path boom".into()
            }),
            ErrorKind::NoTrash
        );
        assert_eq!(
            k(trash::Error::Os {
                code: 1,
                description: "/secret/path".into()
            }),
            ErrorKind::NoTrash
        );
        assert_eq!(
            k(trash::Error::CanonicalizePath {
                original: "/secret/path".into()
            }),
            ErrorKind::Io
        );
        let none = SystemTrash::new().trash(Path::new("/no/such/tailview-file.png"));
        let e = none.unwrap_err();
        assert!(!e.detail.contains("/no/such"), "{}", e.detail);
    }

    /// 진짜 휴지통을 부른다(사용자의 휴지통에 작은 파일 하나가 남는다): `cargo test -p tailview-ui -- --ignored real_trash`.
    #[test]
    #[ignore = "실제 휴지통에 파일을 보낸다(수동 확인)"]
    fn real_trash_moves_a_file_out_of_its_folder() {
        let dir = std::env::temp_dir().join(format!("tailview-trash-probe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("tailview-trash-probe.png");
        std::fs::write(&file, b"probe").unwrap();
        SystemTrash::new().trash(&file).unwrap();
        assert!(!file.exists(), "원래 자리에서 사라져야 한다");
    }
}
