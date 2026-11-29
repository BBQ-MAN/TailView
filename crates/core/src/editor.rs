//! 외부 편집기(M8 #K6, threat-model "외부 실행"). 등록은 사용자가 UI 대화상자에서 고른 실행 파일만이고, 실행 전에는 항상
//! 다시 확인한다(설정 파일 값은 믿지 않는다). 실행은 `Command::new(exe).args(..)`뿐이고(셸 없음) 파일은 정확히 인자 하나다.
//! 경로가 `-`로 시작하면 `./`를 붙인다. 압축 안 이미지는 0700 전용 임시 폴더에 `tailview-<난수>.<허용 확장자>`로 풀어 넘기고
//! (`TempArea`), 앱 종료·닫기 때 지운다. 압축 항목 이름은 경로에 쓰지 않는다.

use crate::collection::IMAGE_EXTENSIONS;
use crate::error::{ErrorKind, ViewerError};
use crate::source::{SourceId, SourceReader, is_rejected_path};
use std::ffi::OsString;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};

/// 등록할 수 있는 편집기 수.
pub const MAX_EDITORS: usize = 5;
pub const MAX_ARG_TOKENS: usize = 16;
pub const MAX_ARG_BYTES: usize = 1_024;
const MAX_NAME_CHARS: usize = 64;
/// 임시 파일 하나의 최대 크기(압축 항목 상한과 같다).
pub const MAX_TEMP_BYTES: u64 = 256 * 1024 * 1024;
/// 편집기로 쓸 수 없는 확장자(스크립트·바로가기·설치 파일). 모든 OS에서 대소문자 무시.
const BANNED_EXT: [&str; 11] = [
    "bat", "cmd", "lnk", "com", "vbs", "ps1", "scr", "pif", "msi", "js", "wsf",
];

/// 편집기로 쓸 수 없는 프로그램(셸·인터프리터·실행 도우미): 설정 파일 한 줄(`/bin/sh -c …`)이 단축키 하나로 임의 명령이 되는 것을
/// 막는다(보안 M2). 이름 몸통(확장자·끝 숫자·점 제외)을 소문자로 비교한다.
const BANNED_PROGRAMS: [&str; 33] = [
    "sh",
    "bash",
    "zsh",
    "dash",
    "ksh",
    "csh",
    "tcsh",
    "fish",
    "env",
    "xargs",
    "python",
    "pythonw",
    "perl",
    "ruby",
    "node",
    "nodejs",
    "deno",
    "bun",
    "osascript",
    "powershell",
    "pwsh",
    "cmd",
    "wscript",
    "cscript",
    "mshta",
    "rundll32",
    "regsvr32",
    "java",
    "javaw",
    "lua",
    "php",
    "awk",
    "sudo",
];

fn is_banned_program(exe: &Path) -> bool {
    let name = exe
        .file_stem()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    BANNED_PROGRAMS.contains(&base)
}

/// 등록된 편집기 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorEntry {
    pub name: String,
    pub exe: PathBuf,
    /// 공백으로 나눈 인자 틀. `{file}`이 든 토큰은 파일 경로로 바뀐다(따옴표·셸 문법은 없다).
    pub args: String,
}

fn bad_name() -> ViewerError {
    ViewerError::new(ErrorKind::BadName, "editor entry")
}

fn is_app_bundle(p: &Path) -> bool {
    cfg!(target_os = "macos")
        && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
        && p.is_dir()
}

/// 등록·실행 전 확인.
pub fn validate_editor(e: &EditorEntry) -> Result<(), ViewerError> {
    let n = e.name.chars().count();
    if n == 0 || n > MAX_NAME_CHARS || e.name.chars().any(char::is_control) {
        return Err(bad_name());
    }
    if e.args.len() > MAX_ARG_BYTES
        || e.args.chars().any(char::is_control)
        || e.args.split_whitespace().count() > MAX_ARG_TOKENS
    {
        return Err(bad_name());
    }
    // Windows는 끝의 점·공백을 무시하고 `:`는 대체 데이터 스트림이다: `run.bat.`·`run.bat ` 같은 이름으로 확장자 검사를 피할 수 없게
    // 다듬은 뒤 검사한다(모든 OS에서 같은 규칙, 보안 L6).
    let file_name = e
        .exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let trimmed = file_name.trim_end_matches(['.', ' ']);
    let ext = Path::new(trimmed)
        .extension()
        .map(|x| x.to_string_lossy().to_ascii_lowercase());
    let banned = ext.is_some_and(|x| BANNED_EXT.contains(&x.as_str()))
        || file_name.contains(':')
        || is_banned_program(Path::new(trimmed));
    if banned || !e.exe.is_absolute() || is_rejected_path(&e.exe) {
        return Err(ViewerError::new(ErrorKind::BadPath, "editor path"));
    }
    let meta = std::fs::metadata(&e.exe)?;
    if meta.is_dir() && is_app_bundle(&e.exe) {
        return Ok(());
    }
    if !meta.is_file() {
        return Err(ViewerError::new(ErrorKind::NotRegularFile, "editor"));
    }
    #[cfg(unix)]
    if std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o111 == 0 {
        return Err(ViewerError::new(
            ErrorKind::PermissionDenied,
            "not executable",
        ));
    }
    Ok(())
}

/// 실행 인자. `file`이 없으면 `{file}`이 든 토큰은 뺀다(이미지 없이 편집기만 연다).
pub fn build_args(e: &EditorEntry, file: Option<&Path>) -> Vec<OsString> {
    let file_arg = file.and_then(|p| crate::launch::new_window_args(p).into_iter().next());
    let mut out = Vec::new();
    for tok in e.args.split_whitespace() {
        if !tok.contains("{file}") {
            out.push(OsString::from(tok));
        } else if let Some(f) = &file_arg {
            out.push(if tok == "{file}" {
                f.clone()
            } else {
                OsString::from(tok.replace("{file}", &f.to_string_lossy()))
            });
        }
    }
    out
}

/// 임시 폴더. 처음 쓸 때 `root/tailview-<난수>`(Unix 0700)를 만들고, 파일은 0600이다.
#[derive(Debug)]
pub struct TempArea {
    root: PathBuf,
    dir: Option<PathBuf>,
    files: Vec<PathBuf>,
}

fn token() -> String {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    h.write_u64(nanos);
    h.write_u32(std::process::id());
    h.write_u64(N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    format!("{:016x}", h.finish())
}

impl TempArea {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            dir: None,
            files: Vec::new(),
        }
    }

    fn ensure_dir(&mut self) -> Result<PathBuf, ViewerError> {
        if let Some(d) = &self.dir {
            return Ok(d.clone());
        }
        for _ in 0..8 {
            let d = self.root.join(format!("tailview-{}", token()));
            let mut b = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
            match b.create(&d) {
                Ok(()) => {
                    self.dir = Some(d.clone());
                    return Ok(d);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err(ViewerError::new(ErrorKind::Io, "temp folder"))
    }

    /// `tailview-<난수>.<ext>` 파일을 만든다. 확장자는 이미지 확장자만(대소문자 무시, 소문자로 적는다).
    pub fn write(&mut self, ext: &str, bytes: &[u8]) -> Result<PathBuf, ViewerError> {
        self.write_limited(ext, bytes, MAX_TEMP_BYTES)
    }

    pub fn write_limited(
        &mut self,
        ext: &str,
        bytes: &[u8],
        limit: u64,
    ) -> Result<PathBuf, ViewerError> {
        let ext = ext.to_ascii_lowercase();
        if !IMAGE_EXTENSIONS.contains(&ext.as_str()) {
            return Err(ViewerError::new(
                ErrorKind::UnsupportedFormat,
                "temp extension",
            ));
        }
        if bytes.len() as u64 > limit {
            return Err(ViewerError::new(ErrorKind::FileTooLarge, "temp file"));
        }
        let dir = self.ensure_dir()?;
        for _ in 0..8 {
            let p = dir.join(format!("tailview-{}.{ext}", token()));
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            match o.open(&p) {
                Ok(mut f) => {
                    self.files.push(p.clone());
                    std::io::Write::write_all(&mut f, bytes)?;
                    return Ok(p);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err(ViewerError::new(ErrorKind::Io, "temp file"))
    }

    /// 우리가 만든 파일과(비었으면) 폴더를 지운다. 남이 넣은 파일은 지우지 않는다.
    pub fn cleanup(&mut self) {
        for f in self.files.drain(..) {
            let _ = std::fs::remove_file(f);
        }
        if let Some(d) = self.dir.take() {
            let _ = std::fs::remove_dir(d);
        }
    }
}

impl Drop for TempArea {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// 편집기에 넘길 대상.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditTarget {
    File(PathBuf),
    /// 압축 안 항목: `name`은 표시 이름(확장자를 정하는 데만 쓴다).
    Entry {
        id: SourceId,
        name: String,
    },
}

/// 실행할 프로그램과 인자(`Command::new(exe).args(args)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    pub exe: PathBuf,
    pub args: Vec<OsString>,
}

/// 실행 준비 1단계에서 읽어 둔 것(임시 영역을 쥐지 않고 큰 압축 항목을 풀 수 있게 읽기와 쓰기를 가른다, Rust 리뷰 M-3).
#[derive(Debug)]
pub struct Staged {
    editor: EditorEntry,
    file: Option<PathBuf>,
    /// 압축 항목이면 (확장자, 풀린 바이트): 2단계가 임시 영역에 쓴다.
    extract: Option<(String, Vec<u8>)>,
}

/// 실행 준비 1단계: 편집기를 다시 확인하고, 압축 항목이면 메모리로 푼다(임시 영역은 건드리지 않는다).
pub fn stage_launch(e: &EditorEntry, target: Option<&EditTarget>) -> Result<Staged, ViewerError> {
    validate_editor(e)?;
    let (mut file, mut extract) = (None, None);
    match target {
        None => {}
        Some(EditTarget::File(p)) => {
            if is_rejected_path(p) {
                return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
            }
            file = Some(p.clone());
        }
        Some(EditTarget::Entry { id, name }) => {
            let ext = Path::new(name)
                .extension()
                .map(|x| x.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
                return Err(ViewerError::new(
                    ErrorKind::UnsupportedFormat,
                    "entry extension",
                ));
            }
            let (bytes, _) = SourceReader.read(id, MAX_TEMP_BYTES)?;
            extract = Some((ext, bytes));
        }
    }
    Ok(Staged {
        editor: e.clone(),
        file,
        extract,
    })
}

/// 실행 준비 2단계: 풀린 바이트를 임시 영역에 쓰고 인자를 만든다(짧게 끝난다).
pub fn finish_launch(staged: Staged, area: &mut TempArea) -> Result<Prepared, ViewerError> {
    let Staged {
        editor: e,
        mut file,
        extract,
    } = staged;
    if let Some((ext, bytes)) = extract {
        file = Some(area.write(&ext, &bytes)?);
    }
    let mut args = build_args(&e, file.as_deref());
    let mut exe = e.exe.clone();
    if is_app_bundle(&e.exe) {
        args.splice(0..0, [OsString::from("-a"), e.exe.clone().into_os_string()]);
        exe = PathBuf::from("/usr/bin/open");
    }
    Ok(Prepared { exe, args })
}

/// 실행 준비: 편집기를 다시 확인하고, 압축 항목이면 임시 영역에 풀어 그 경로를 인자로 만든다. 대상이 없으면 인자에서
/// 파일 자리를 뺀다. (두 단계를 이어 붙인 것: UI는 임시 영역 자물쇠를 오래 쥐지 않도록 두 단계를 따로 부른다.)
pub fn prepare_launch(
    e: &EditorEntry,
    target: Option<&EditTarget>,
    area: &mut TempArea,
) -> Result<Prepared, ViewerError> {
    finish_launch(stage_launch(e, target)?, area)
}

#[cfg(test)]
#[path = "editor_tests.rs"]
mod tests;
