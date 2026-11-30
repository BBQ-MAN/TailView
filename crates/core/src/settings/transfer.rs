//! 설정 내보내기·가져오기(M15 #N2). 단일 텍스트 파일: 고정 머리(버전·본문 길이·FNV-1a 검사값) + `---` + 설정 본문.
//! 가져오기는 **검증을 모두 마친 뒤 한 번에** 적용한다(부분 적용 없음): 크기·UTF-8·제어 문자·머리·검사값·본문 형식 → 적용할 설정
//! 계산(`apply_import`) → 현재 설정 백업 → 원자적 저장. 기계마다 다르거나 위험한 값(외부 편집기·보관함 경로·모니터 프로필·메모리
//! 상한·원본 삭제·덮어쓰기)은 파일에 있어도 가져오지 않고 지금 값을 둔다. 최근 폴더·마지막 본 이미지·창 위치는 내보낼 때 선택.
//! 오류 문구에는 경로를 넣지 않는다(S10).

use super::store::{FILE_NAME, Loaded, read_file, save_to, write_atomic};
use super::{MAX_TEXT_BYTES, Settings};
use crate::i18n::{Lang, MsgKey, text, tr};
use std::fs;
use std::io::Read;
use std::path::Path;

/// 내보내기 파일 전체 상한(본문 상한 + 머리 여유).
pub const MAX_EXPORT_BYTES: usize = MAX_TEXT_BYTES + 512;
/// 가져오기 직전의 현재 설정 백업(하나만 유지: 다음 가져오기가 교체한다).
pub const BACKUP_NAME: &str = "settings.import-backup.txt";
const EXPORT_VERSION: u32 = 1;

/// 내보내기·가져오기 실패 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferError {
    /// 읽기·쓰기 오류, 일반 파일 아님, 위치 없음.
    Io,
    /// 같은 이름의 파일이 있고 덮어쓰기를 허락하지 않았다.
    Exists,
    TooLarge,
    /// 우리 파일 형식이 아니다(UTF-8 아님·제어 문자·머리 틀림).
    Format,
    Version,
    /// 길이 또는 검사값 불일치(손상·변조).
    Checksum,
    /// 검사값은 맞지만 본문이 설정으로 읽히지 않는다.
    Content,
    /// 내보낼 저장된 설정 파일이 아직 없다.
    NoSettings,
    /// 내보낼 설정 파일이 있지만 읽을 수 없다(손상·다른 버전·너무 큼). 기본값을 대신 내보내지 않는다.
    OwnUnusable,
}

impl TransferError {
    /// 사용자에게 보일 이유 문구 키(경로 없음).
    pub fn reason_key(self) -> crate::i18n::MsgKey {
        use crate::i18n::MsgKey as K;
        match self {
            Self::Io => K::PrefsWhyUnreadable,
            Self::Exists => K::PrefsWhyExists,
            Self::TooLarge => K::PrefsWhyTooLarge,
            Self::Format => K::PrefsWhyFormat,
            Self::Version => K::PrefsWhyVersion,
            Self::Checksum => K::PrefsWhyChecksum,
            Self::Content => K::PrefsWhyContent,
            Self::NoSettings => K::PrefsWhyNoSettings,
            Self::OwnUnusable => K::PrefsWhyOwnUnusable,
        }
    }
}

/// FNV-1a 64비트(손상 검출용이지 보안 서명이 아니다).
pub(super) fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn header(history: bool, body: &str) -> String {
    format!(
        "# tailview settings export\nexport_version = {EXPORT_VERSION}\nexport_history = {history}\nexport_length = {}\nexport_checksum = {:016x}\n---\n",
        body.len(),
        checksum(body.as_bytes())
    )
}

pub(super) fn export_with_body(body: &str, history: bool) -> String {
    format!("{}{body}", header(history, body))
}

/// 내보낼 설정: 기계마다 다르거나 위험한 값을 뺀다. `history`가 아니면 최근 폴더·마지막 본 이미지·창 위치도 뺀다.
fn portable(s: &Settings, history: bool) -> Settings {
    let mut p = s.clone();
    p.files.editors.clear();
    p.files.library = Default::default();
    p.files.library_move = false;
    p.display_profile = None;
    p.convert_last.delete_source = false;
    if !history {
        p.recent.clear();
        p.last_seen.clear();
        p.window = None;
        p.window_pos = None;
    }
    p
}

/// 내보내기 파일 내용.
pub fn export_text(s: &Settings, include_history: bool) -> String {
    export_with_body(&portable(s, include_history).to_text(), include_history)
}

/// 내보내기 파일을 검증해 설정으로 읽는다. 어떤 문제든 통째로 거부한다.
pub fn parse_export(text: &str) -> Result<Settings, TransferError> {
    if text.len() > MAX_EXPORT_BYTES {
        return Err(TransferError::TooLarge);
    }
    // 제어 문자와 방향 바꿈·제로폭 글자(이름 위장)는 거부한다.
    if text
        .chars()
        .any(|c| crate::os_integration::unsafe_char(c) && c != '\n' && c != '\t')
    {
        return Err(TransferError::Format);
    }
    let (head, body) = text.split_once("\n---\n").ok_or(TransferError::Format)?;
    let value = |key: &str| {
        head.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(" = "))
    };
    let version: u32 = value("export_version")
        .and_then(|v| v.parse().ok())
        .ok_or(TransferError::Format)?;
    if version != EXPORT_VERSION {
        return Err(TransferError::Version);
    }
    let history = match value("export_history") {
        Some("true") => true,
        Some("false") => false,
        _ => return Err(TransferError::Format),
    };
    let (length, sum) = value("export_length")
        .and_then(|v| v.parse::<usize>().ok())
        .zip(
            value("export_checksum")
                .filter(|v| v.len() == 16)
                .and_then(|v| u64::from_str_radix(v, 16).ok()),
        )
        .ok_or(TransferError::Format)?;
    if length != body.len() || sum != checksum(body.as_bytes()) {
        return Err(TransferError::Checksum);
    }
    // 머리는 우리가 쓴 모양 그대로여야 한다(모르는 줄·주석·바뀐 글자 거부). 끝의 "---\n"은 위에서 뗐다.
    if header(history, body).strip_suffix("---\n") != Some(&format!("{head}\n")) {
        return Err(TransferError::Format);
    }
    let mut settings = Settings::try_parse(body).ok_or(TransferError::Content)?;
    // 파일이 기록 없음이라 했으면 본문의 기록 항목은 믿지 않는다(내보낸 파일이 아니라 손으로 만든 것일 수 있다).
    if !history {
        settings.recent.clear();
        settings.last_seen.clear();
        settings.window = None;
        settings.window_pos = None;
    }
    Ok(settings)
}

/// 읽은 설정(`imported`)을 지금 설정(`current`) 위에 적용한 결과와 무시한 항목(설정 파일 키 이름). 기계마다 다르거나 위험한 값과
/// 개인정보에 영향을 주는 켜기(최근 기록·섬네일 디스크 캐시·EXIF 복사)는 가져와도 지금 값을 둔다(끄는 쪽은 가져온다). 검사값은
/// 위조할 수 있어 파일을 믿을 근거가 못 된다.
pub fn apply_import(current: &Settings, imported: &Settings) -> (Settings, Vec<&'static str>) {
    let base = Settings::default();
    let mut out = imported.clone();
    let mut ignored: Vec<&'static str> = Vec::new();
    // 파일의 값이 기본도 지금 값도 아닌데 지금 값을 둔 항목만 "무시함"으로 알린다.
    let mut keep = |name: &'static str, differs: bool| {
        if differs {
            ignored.push(name);
        }
    };
    keep(
        "editor",
        imported.files.editors != base.files.editors
            && imported.files.editors != current.files.editors,
    );
    keep(
        "library",
        (imported.files.library != base.files.library || imported.files.library_move)
            && (imported.files.library != current.files.library
                || imported.files.library_move != current.files.library_move),
    );
    keep(
        "display_profile",
        imported.display_profile.is_some() && imported.display_profile != current.display_profile,
    );
    keep(
        "max_buffer_bytes",
        imported.max_buffer_bytes != base.max_buffer_bytes
            && imported.max_buffer_bytes != current.max_buffer_bytes,
    );
    keep(
        "max_pixels",
        imported.max_pixels != base.max_pixels && imported.max_pixels != current.max_pixels,
    );
    keep("convert_delete_source", imported.convert_last.delete_source);
    keep(
        "recent_enabled",
        imported.recent_enabled && !current.recent_enabled,
    );
    keep(
        "thumb_disk_cache",
        imported.view.thumb_disk_cache && !current.view.thumb_disk_cache,
    );
    keep(
        "convert_copy_exif",
        imported.convert_last.copy_exif && !current.convert_last.copy_exif,
    );
    out.files.editors.clone_from(&current.files.editors);
    out.files.library.clone_from(&current.files.library);
    out.files.library_move = current.files.library_move;
    out.display_profile.clone_from(&current.display_profile);
    out.max_buffer_bytes = current.max_buffer_bytes;
    out.max_pixels = current.max_pixels;
    out.convert_last.delete_source = false;
    out.recent_enabled &= current.recent_enabled;
    out.view.thumb_disk_cache &= current.view.thumb_disk_cache;
    out.convert_last.copy_exif &= current.convert_last.copy_exif;
    // 파일에 기록이 없으면(내보낼 때 뺐으면) 지금 기록을 그대로 둔다.
    if imported.recent.is_empty() && imported.last_seen.is_empty() {
        out.recent.clone_from(&current.recent);
        out.last_seen.clone_from(&current.last_seen);
    }
    if imported.window.is_none() {
        out.window = current.window;
    }
    if imported.window_pos.is_none() {
        out.window_pos = current.window_pos;
    }
    (out, ignored)
}

/// 읽기 전용으로 일반 파일만 연다. Unix에서는 `O_NONBLOCK`으로 열어 FIFO를 열어도 멈추지 않게 하고(UI 스레드도 쓴다), 열린 핸들의
/// 종류만 믿는다(검사와 열기 사이 바꿔치기 없음).
pub(super) fn open_regular(path: &Path) -> std::io::Result<fs::File> {
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut opts, libc::O_NONBLOCK);
    let file = opts.open(path)?;
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(std::io::Error::other("not a regular file"))
    }
}

/// 한도(`cap`) 안에서 읽는다. 넘으면 `None`.
fn read_capped(file: fs::File, cap: usize) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    file.take(cap as u64 + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() <= cap).then_some(bytes))
}

/// 내보내기 파일을 한도 안에서 읽는다(일반 파일만, UTF-8만).
pub fn read_export_file(path: &Path) -> Result<String, TransferError> {
    let file = open_regular(path).map_err(|_| TransferError::Io)?;
    let bytes = read_capped(file, MAX_EXPORT_BYTES)
        .map_err(|_| TransferError::Io)?
        .ok_or(TransferError::TooLarge)?;
    String::from_utf8(bytes).map_err(|_| TransferError::Format)
}

/// 내보내기 파일을 원자적으로 쓴다(임시 파일 → 이름 바꾸기). `replace`가 아니면 이미 있는 파일은 건드리지 않는다.
pub fn write_export_file(path: &Path, text: &str, replace: bool) -> Result<(), TransferError> {
    write_new_file(path, text.as_bytes(), replace)
}

/// 바이트를 파일로 원자적으로 쓴다(임시 파일 → 이름 바꾸기, `replace`가 아니면 있는 파일을 건드리지 않는다). OS 통합 생성물도 쓴다.
pub fn write_new_file(path: &Path, bytes: &[u8], replace: bool) -> Result<(), TransferError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(TransferError::Io)?;
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    let dir = dir.unwrap_or_else(|| Path::new("."));
    write_atomic(dir, name, bytes, replace).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            TransferError::Exists
        } else {
            TransferError::Io
        }
    })
}

/// `settings`를 내보내기 파일 `path`로 쓴다.
pub fn export_settings_file(
    settings: &Settings,
    path: &Path,
    include_history: bool,
    replace: bool,
) -> Result<(), TransferError> {
    write_export_file(path, &export_text(settings, include_history), replace)
}

/// 원본 설정 파일을 이 크기까지 백업한다(정상 설정은 64 KiB 이하; 손상된 큰 파일도 보존하되 무한정은 아니다).
const MAX_BACKUP_BYTES: usize = 16 * 1024 * 1024;

/// 내보낼 설정: 저장된 설정 파일을 읽는다. 파일이 없거나 쓸 수 없으면 기본값을 대신 내보내지 않고 오류다.
pub fn load_for_export(dir: &Path) -> Result<Settings, TransferError> {
    match read_file(dir) {
        Loaded::Good(s) => Ok(*s),
        Loaded::Missing => Err(TransferError::NoSettings),
        Loaded::Unusable => Err(TransferError::OwnUnusable),
    }
}

/// 가져오기 결과.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    /// 저장한 설정.
    pub settings: Settings,
    /// 원본 설정 파일을 `BACKUP_NAME`으로 그대로 복사해 두었는가(원본이 없었으면 `false`).
    pub backed_up: bool,
    /// 파일에 있었지만 가져오지 않은 항목(설정 파일 키 이름).
    pub ignored: Vec<&'static str>,
}

impl Imported {
    /// 결과 한 줄 안내: 백업했을 때만 백업했다고 말하고, 무시한 항목이 있으면 이름을 보여 준다.
    pub fn message(&self, lang: Lang) -> String {
        let key = if self.backed_up {
            MsgKey::PrefsImported
        } else {
            MsgKey::PrefsImportedNoBackup
        };
        let mut out = text(lang, key).to_owned();
        if !self.ignored.is_empty() {
            out.push(' ');
            out.push_str(&tr(
                lang,
                MsgKey::PrefsImportIgnored,
                &[("list", &self.ignored.join(", "))],
            ));
        }
        out
    }
}

/// 디스크의 원본 설정 파일 바이트(없으면 `None`). 읽을 수 없으면 오류: 백업 없이 덮지 않는다.
fn original_bytes(dir: &Path) -> Result<Option<Vec<u8>>, TransferError> {
    let file = match open_regular(&dir.join(FILE_NAME)) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(TransferError::Io),
    };
    match read_capped(file, MAX_BACKUP_BYTES) {
        Ok(Some(b)) => Ok(Some(b)),
        _ => Err(TransferError::Io),
    }
}

/// 내보내기 파일 내용 `text`를 검증해 `dir`의 설정으로 적용한다: 검증 실패면 디스크를 건드리지 않고, 통과하면 **디스크의 원본
/// 설정 파일을 바이트 그대로** 백업한 뒤 저장한다(원본이 없으면 백업 없음, 읽거나 백업하지 못하면 중단). `current`는 기계마다
/// 다른 값과 개인정보 설정을 지키는 기준이다.
pub fn import_into(dir: &Path, current: &Settings, text: &str) -> Result<Imported, TransferError> {
    let (settings, ignored) = apply_import(current, &parse_export(text)?);
    fs::create_dir_all(dir).map_err(|_| TransferError::Io)?;
    let backed_up = match original_bytes(dir)? {
        Some(bytes) => {
            write_atomic(dir, BACKUP_NAME, &bytes, true).map_err(|_| TransferError::Io)?;
            true
        }
        None => false,
    };
    save_to(dir, &settings).map_err(|_| TransferError::Io)?;
    Ok(Imported {
        settings,
        backed_up,
        ignored,
    })
}

/// 파일 `path`에서 읽어 `import_into`.
pub fn import_settings_file(
    dir: &Path,
    current: &Settings,
    path: &Path,
) -> Result<Imported, TransferError> {
    import_into(dir, current, &read_export_file(path)?)
}
