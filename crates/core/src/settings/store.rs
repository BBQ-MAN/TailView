//! 설정 파일 위치와 원자적 저장. 새 크레이트 없이 std 환경변수로 직접 푼다(macOS `~/Library/Application Support/tailview`,
//! Windows `%APPDATA%\tailview`, 그 밖 `$XDG_CONFIG_HOME` 또는 `~/.config`). 쓰기는 같은 폴더에 임시 파일을 `create_new`로
//! 만들어 다 쓰고 `sync_all`한 뒤 `rename`한다. 오류 문구에는 경로를 넣지 않는다(S10).

use super::{MAX_TEXT_BYTES, Settings};
use crate::error::{ErrorKind, ViewerError};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub(super) const FILE_NAME: &str = "settings.txt";
const APP_DIR: &str = "tailview";

/// 설정 위치를 정하는 운영체제 종류(시험이 호스트와 상관없이 세 가지를 모두 검증한다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Windows,
    Other,
}

impl Os {
    /// 지금 실행 중인 운영체제.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Other
        }
    }
}

/// 환경변수 `name`의 값이 비어 있지 않고 절대 경로일 때만 쓴다(상대 경로면 작업 폴더에 쓰게 되므로 거부).
fn absolute_env(os: Os, env: &dyn Fn(&str) -> Option<OsString>, name: &str) -> Option<PathBuf> {
    let v = env(name).filter(|v| !v.is_empty())?;
    let p = PathBuf::from(v);
    let abs = match os {
        // 호스트가 다른 시험에서도 같게 판정한다: 드라이브 글자(`C:`) 또는 UNC가 아닌 `\\`로 시작.
        Os::Windows => {
            let s = p.to_string_lossy();
            let b = s.as_bytes();
            matches!(b, [d, b':', ..] if d.is_ascii_alphabetic())
        }
        _ => p.is_absolute(),
    };
    abs.then_some(p)
}

/// 설정 폴더를 직접 지정하는 환경변수(`TAILVIEW_SETTINGS_DIR`, 절대 경로만). 격리 실행(`--control`·벤치)과 스크립트가
/// 사용자 설정 대신 임시 폴더를 쓰게 한다. 폴더 이름은 `tailview`를 덧붙이지 않고 그 경로 그대로다.
pub fn settings_dir_override(os: Os, env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    absolute_env(os, env, "TAILVIEW_SETTINGS_DIR")
}

/// 운영체제별 설정 폴더(`TAILVIEW_SETTINGS_DIR`가 있으면 그것). 환경변수가 없거나 상대 경로면 `None`(그러면 저장하지
/// 않고 기본값으로 산다).
pub fn settings_dir_for(os: Os, env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if let Some(p) = settings_dir_override(os, env) {
        return Some(p);
    }
    let base = match os {
        Os::MacOs => absolute_env(os, env, "HOME")?
            .join("Library")
            .join("Application Support"),
        Os::Windows => absolute_env(os, env, "APPDATA")?,
        Os::Other => match absolute_env(os, env, "XDG_CONFIG_HOME") {
            Some(p) => p,
            None => absolute_env(os, env, "HOME")?.join(".config"),
        },
    };
    Some(base.join(APP_DIR))
}

/// 썸네일 디스크 캐시 폴더(D-83, M-4). 이미지 축소본이 들어 있어 **로밍·백업 대상이 아닌 캐시 위치**에 둔다: macOS
/// `~/Library/Caches/tailview/thumbs`, Windows `%LOCALAPPDATA%\tailview\thumbs`(`%APPDATA%`는 로밍이라 쓰지 않는다), 그 밖
/// `$XDG_CACHE_HOME` 또는 `~/.cache`의 `tailview/thumbs`. `TAILVIEW_SETTINGS_DIR`(격리 실행·시험)가 있으면 그 폴더 아래
/// `thumbs/`로 모은다. 위치를 못 정하면 `None`(그러면 디스크 캐시 없이 산다). 지우려면 이 폴더(또는 앱의 "캐시 지우기")를 지운다.
pub fn thumbs_dir_for(os: Os, env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if let Some(p) = settings_dir_override(os, env) {
        return Some(p.join("thumbs"));
    }
    let base = match os {
        Os::MacOs => absolute_env(os, env, "HOME")?
            .join("Library")
            .join("Caches"),
        Os::Windows => absolute_env(os, env, "LOCALAPPDATA")?,
        Os::Other => match absolute_env(os, env, "XDG_CACHE_HOME") {
            Some(p) => p,
            None => absolute_env(os, env, "HOME")?.join(".cache"),
        },
    };
    Some(base.join(APP_DIR).join("thumbs"))
}

/// 지금 프로세스의 썸네일 캐시 폴더.
pub fn thumbs_dir() -> Option<PathBuf> {
    thumbs_dir_for(Os::current(), &|k| std::env::var_os(k))
}

/// 지금 프로세스의 설정 폴더.
pub fn settings_dir() -> Option<PathBuf> {
    settings_dir_for(Os::current(), &|k| std::env::var_os(k))
}

/// 설정 파일을 읽은 결과: 파일이 없는 것(처음 실행)과 있는데 쓸 수 없는 것을 구분한다.
pub(super) enum Loaded {
    Missing,
    /// 권한·I/O 오류, 비 UTF-8, 64 KiB 초과, 버전 없음·불일치. 덮어쓰면 사용자 원본이 사라진다.
    Unusable,
    Good(Box<Settings>),
}

pub(super) fn read_file(dir: &Path) -> Loaded {
    // FIFO 같은 특수 파일이면 열다 멈추지 않고 "쓸 수 없음"(시작·가져오기·내보내기 공통 입구).
    let file = match super::transfer::open_regular(&dir.join(FILE_NAME)) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Loaded::Missing,
        Err(_) => return Loaded::Unusable,
    };
    // 상한 + 1바이트까지만 읽는다(거대한 파일을 통째로 올리지 않는다).
    let mut bytes = Vec::new();
    if file
        .take(MAX_TEXT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Loaded::Unusable;
    }
    String::from_utf8(bytes)
        .ok()
        .and_then(|t| Settings::try_parse(&t))
        .map_or(Loaded::Unusable, |s| Loaded::Good(Box::new(s)))
}

/// 폴더에서 설정을 읽는다. 없거나 못 읽거나 손상·너무 크면 기본값이다(실패하지 않는다). 읽은 뒤 저장할 때의
/// 원본 보호는 `load_session`·`save_merged`가 맡는다.
pub fn load_from(dir: &Path) -> Settings {
    match read_file(dir) {
        Loaded::Good(s) => *s,
        Loaded::Missing | Loaded::Unusable => Settings::default(),
    }
}

/// 쓸 수 없는 원본을 `settings.txt.bak`으로 옮긴다. 이미 `.bak`이 있으면(이전 원본 보호) 덮어쓰지 않고 `false`.
fn backup_unusable(dir: &Path) -> bool {
    let bak = dir.join(format!("{FILE_NAME}.bak"));
    fs::symlink_metadata(&bak).is_err() && fs::rename(dir.join(FILE_NAME), &bak).is_ok()
}

/// 시작 때 읽는다. 돌려주는 `bool`은 이 세션이 저장해도 되는가: 쓸 수 없는 원본은 `.bak`으로 옮기고(성공하면
/// `true`), 못 옮기면 원본을 그대로 두려고 `false`(그 세션은 저장을 끈다).
pub fn load_session(dir: &Path) -> (Settings, bool) {
    match read_file(dir) {
        Loaded::Good(s) => (*s, true),
        Loaded::Missing => (Settings::default(), true),
        Loaded::Unusable => (Settings::default(), backup_unusable(dir)),
    }
}

/// 저장 직전에 파일을 다시 읽어, 읽은 뒤(`base`) 다른 프로세스(새 창)가 바꾼 필드를 합쳐 쓴다(우리가 안 바꾼 것만).
/// 그 사이 쓸 수 없는 파일이 되었으면 `.bak`으로 옮긴 뒤에만 쓰고, 못 옮기면 오류로 끝낸다.
pub fn save_merged(dir: &Path, settings: &Settings, base: &Settings) -> Result<(), ViewerError> {
    let mut out = settings.clone();
    match read_file(dir) {
        Loaded::Good(disk) => out.merge_external(base, &disk),
        Loaded::Missing => {}
        Loaded::Unusable if backup_unusable(dir) => {}
        Loaded::Unusable => return Err(io_error()),
    }
    save_to(dir, &out)
}

fn io_error() -> ViewerError {
    // 경로·OS 원문을 넣지 않는다(S10).
    ViewerError::new(ErrorKind::Io, "settings could not be saved")
}

static NEXT: AtomicU32 = AtomicU32::new(0);

/// 같은 폴더에 임시 파일을 만들어 다 쓰고 `sync_all`한 뒤 `name`으로 옮긴다. `replace`가 아니면 이미 있는 파일은 그대로 두고
/// `AlreadyExists`(하드 링크로 이름을 만든다: 확인과 만들기 사이에 틈이 없다. 링크를 못 쓰는 파일 시스템이면 없을 때만 rename).
pub(super) fn write_atomic(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    replace: bool,
) -> std::io::Result<()> {
    let tmp = dir.join(format!(
        "{name}.tmp-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let target = dir.join(name);
    let written = (|| -> std::io::Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        if replace {
            return fs::rename(&tmp, &target);
        }
        match fs::hard_link(&tmp, &target) {
            Ok(()) => fs::remove_file(&tmp),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
            Err(_) if fs::symlink_metadata(&target).is_err() => fs::rename(&tmp, &target),
            Err(e) => Err(e),
        }
    })();
    if written.is_err() {
        // 임시 파일이 남지 않게 한다(지우기 실패는 무시: 다음 저장이 새 이름을 쓴다).
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// 원자적으로 저장한다: 임시 파일(`create_new`) → 전부 쓰기 → `sync_all` → `rename`. 중간에 끊겨도 옛 파일이 그대로다.
pub fn save_to(dir: &Path, settings: &Settings) -> Result<(), ViewerError> {
    fs::create_dir_all(dir).map_err(|_| io_error())?;
    write_atomic(dir, FILE_NAME, settings.to_text().as_bytes(), true).map_err(|_| io_error())
}
