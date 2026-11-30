//! 원자적 쓰기: 같은 폴더에 임시 파일을 `create_new`로 만들고 → 전부 쓰고 → `sync_all` → (선택) 읽어 되짚어 검증 →
//! **덮어쓰지 않는** 확정(하드 링크, 못 쓰는 파일 시스템은 존재 확인 뒤 rename). 이름이 겹치면 접미사(` (2)`).
//! 실패·취소하면 임시 파일을 지우고 이미 있던 파일은 그대로다. 목적지 이름이 링크면 따라 쓰지 않는다.

use super::name::{MAX_SUFFIX, NameProblem, suffixed, validate_file_name};
use super::path::long_path;
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind as IoKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const CHUNK: usize = 256 * 1024;

/// 목적지 이름이 이미 있을 때.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collision {
    /// 접미사를 붙여 새 이름으로(기본).
    Suffix,
    /// 멈추고 `AlreadyExists`.
    Fail,
    /// 일반 파일이면 원자적으로 바꿔 놓는다(사용자가 덮어쓰기를 확인한 뒤에만 쓴다). 링크·폴더는 거부.
    Replace,
}

/// 쓴 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub path: PathBuf,
    pub len: u64,
}

/// 파일 시스템 호출의 이음새(시험이 "하드 링크 없음"·"다른 볼륨"을 흉내 낸다).
pub trait Fs: Send + Sync {
    fn hard_link(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
}

/// 진짜 파일 시스템(긴 경로 접두 적용).
#[derive(Clone, Copy, Debug, Default)]
pub struct RealFs;

impl Fs for RealFs {
    fn hard_link(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        fs::hard_link(long_path(from), long_path(to))
    }
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        fs::rename(long_path(from), long_path(to))
    }
}

/// 쓰는 동안의 문맥: 취소 표지, 쓴 바이트 알림(덩어리마다), 파일 시스템.
pub struct Io<'a> {
    pub cancel: &'a CancelToken,
    pub on_bytes: &'a mut dyn FnMut(u64),
    pub fs: &'a dyn Fs,
}

/// 비암호 검사값(FNV-1a 64): I/O 오류·짧게 써짐을 잡는 용도다.
pub(super) struct Fnv(u64);

impl Fnv {
    pub(super) fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    pub(super) fn update(&mut self, data: &[u8]) {
        for &b in data {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    pub(super) fn finish(&self) -> u64 {
        self.0
    }
}

/// 폴더가 있고 폴더인가.
pub(super) fn check_dir(dir: &Path) -> Result<(), ViewerError> {
    if fs::metadata(long_path(dir))?.is_dir() {
        Ok(())
    } else {
        Err(ViewerError::new(ErrorKind::BadPath, "not a directory"))
    }
}

/// 쓰기 임시 파일 이름의 앞부분(`temp_name("tmp")`).
pub const TEMP_PREFIX: &str = ".tailview-tmp-";

/// 우리가 쓰는 임시 파일 이름인가: `.tailview-tmp-<pid>-<카운터>-<16진>` 전체 모양만 맞다(`temp_name("tmp")`가 만드는 모양).
/// 낡은 임시 파일 청소(`convert::clean_stale_temps`)가 이 판정 하나로 지운다: 접두만 같은 사용자 파일은 지우지 않는다.
pub fn is_temp_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(TEMP_PREFIX) else {
        return false;
    };
    let mut parts = rest.split('-');
    let all = |p: Option<&str>, ok: fn(&char) -> bool| {
        p.is_some_and(|s| !s.is_empty() && s.chars().all(|c| ok(&c)))
    };
    all(parts.next(), char::is_ascii_digit)
        && all(parts.next(), char::is_ascii_digit)
        && all(parts.next(), char::is_ascii_hexdigit)
        && parts.next().is_none()
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// 같은 폴더의 임시 이름(점으로 시작해 목록에 안 보인다).
pub(crate) fn temp_name(tag: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    format!(
        ".tailview-{tag}-{}-{}-{nanos:x}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

fn create_temp(dir: &Path) -> Result<(PathBuf, File), ViewerError> {
    for _ in 0..8 {
        let tmp = dir.join(temp_name("tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(long_path(&tmp))
        {
            Ok(f) => return Ok((tmp, f)),
            Err(e) if e.kind() == IoKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    Err(ViewerError::new(ErrorKind::Io, "temp name"))
}

/// `from`이 `to`라는 이름으로 나타나고 `from`은 사라지게 한다. **`to`를 절대 덮어쓰지 않는다**: 하드 링크(원자적)를
/// 먼저, 못 쓰는 파일 시스템(FAT·일부 네트워크 폴더)이면 목적지를 `create_new`로 **먼저 예약**한 뒤 그 위로 rename한다
/// (예약이 이름을 쥐고 있어 확인과 rename 사이에 남이 같은 이름을 만들 수 없다, 보안 M1). rename이 실패하면 예약을 지운다.
/// 폴백은 링크가 안 되는 종류의 오류에만 쓰고, 없는 폴더·용량·읽기 전용 같은 오류는 그대로 돌려준다.
/// 다른 볼륨이면 `CrossesDevices`를 그대로 돌려준다.
pub(super) fn place_no_clobber(fs_: &dyn Fs, from: &Path, to: &Path) -> std::io::Result<()> {
    match fs_.hard_link(from, to) {
        Ok(()) => {
            if let Err(e) = fs::remove_file(long_path(from)) {
                let _ = fs::remove_file(long_path(to)); // 이름이 둘이 되지 않게 되돌린다
                return Err(e);
            }
            Ok(())
        }
        Err(e)
            if matches!(
                e.kind(),
                IoKind::AlreadyExists
                    | IoKind::CrossesDevices
                    | IoKind::NotFound
                    | IoKind::StorageFull
                    | IoKind::QuotaExceeded
                    | IoKind::ReadOnlyFilesystem
                    | IoKind::OutOfMemory
                    | IoKind::Interrupted
                    | IoKind::TimedOut
            ) =>
        {
            Err(e)
        }
        Err(_) => {
            // 예약: 이미 있으면(링크 포함) `AlreadyExists`로 끝난다.
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(long_path(to))?;
            fs_.rename(from, to).inspect_err(|_| {
                let _ = fs::remove_file(long_path(to));
            })
        }
    }
}

fn commit(
    tmp: &Path,
    dir: &Path,
    name: &str,
    collision: Collision,
    fs_: &dyn Fs,
) -> Result<PathBuf, ViewerError> {
    let exists_err = || ViewerError::new(ErrorKind::AlreadyExists, "name taken");
    match collision {
        Collision::Replace => {
            let dest = dir.join(name);
            if let Ok(m) = fs::symlink_metadata(long_path(&dest))
                && !m.file_type().is_file()
            {
                return Err(ViewerError::new(
                    ErrorKind::NotRegularFile,
                    "destination is not a regular file",
                ));
            }
            fs_.rename(tmp, &dest)?;
            Ok(dest)
        }
        Collision::Fail => {
            let dest = dir.join(name);
            place_no_clobber(fs_, tmp, &dest).map_err(ViewerError::from)?;
            Ok(dest)
        }
        Collision::Suffix => {
            for n in 1..=MAX_SUFFIX {
                let cand = if n == 1 {
                    name.to_owned()
                } else {
                    suffixed(name, n)
                };
                let dest = dir.join(&cand);
                match place_no_clobber(fs_, tmp, &dest) {
                    Ok(()) => return Ok(dest),
                    Err(e) if e.kind() == IoKind::AlreadyExists => {}
                    Err(e) => return Err(e.into()),
                }
            }
            Err(exists_err())
        }
    }
}

/// 읽기 → 쓰기 덩어리 반복. 취소는 덩어리 사이에 본다. 기대 길이를 넘는 순간(자라는 파일) 멈춘다.
fn copy_loop(
    file: &mut File,
    src: &mut dyn Read,
    expect_len: Option<u64>,
    io: &mut Io,
) -> Result<(u64, u64), ViewerError> {
    let mut buf = Vec::new();
    buf.try_reserve_exact(CHUNK)
        .map_err(|_| ViewerError::new(ErrorKind::OutOfMemory, "copy buffer"))?;
    buf.resize(CHUNK, 0);
    let (mut total, mut hash) = (0u64, Fnv::new());
    loop {
        io.cancel.check()?;
        let n = match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == IoKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        let chunk = buf.get(..n).unwrap_or(&[]);
        total += chunk.len() as u64;
        if expect_len.is_some_and(|e| total > e) {
            return Err(ViewerError::new(ErrorKind::SourceChanged, "source grew"));
        }
        file.write_all(chunk)?;
        hash.update(chunk);
        (io.on_bytes)(chunk.len() as u64);
    }
    if expect_len.is_some_and(|e| total != e) {
        return Err(ViewerError::new(ErrorKind::SourceChanged, "source shrank"));
    }
    Ok((total, hash.finish()))
}

fn verify_file(path: &Path, len: u64, hash: u64) -> Result<(), ViewerError> {
    let mut f = File::open(long_path(path))?;
    let (mut h, mut n) = (Fnv::new(), 0u64);
    let mut buf = vec![0u8; CHUNK];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(k) => {
                let chunk = buf.get(..k).unwrap_or(&[]);
                h.update(chunk);
                n += chunk.len() as u64;
            }
            Err(e) if e.kind() == IoKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    }
    if n == len && h.finish() == hash {
        Ok(())
    } else {
        Err(ViewerError::new(ErrorKind::Corrupt, "verification failed"))
    }
}

struct Spec<'a> {
    dir: &'a Path,
    name: &'a str,
    expect_len: Option<u64>,
    verify: bool,
    collision: Collision,
}

fn fill_and_commit(
    tmp: &Path,
    mut file: File,
    src: &mut dyn Read,
    spec: &Spec,
    io: &mut Io,
) -> Result<Written, ViewerError> {
    let (len, hash) = copy_loop(&mut file, src, spec.expect_len, io)?;
    file.sync_all()?;
    drop(file);
    if spec.verify {
        verify_file(tmp, len, hash)?;
    }
    let path = commit(tmp, spec.dir, spec.name, spec.collision, io.fs)?;
    Ok(Written { path, len })
}

/// `src`의 내용을 `dir/name`(충돌하면 `collision` 규칙)에 원자적으로 쓴다. `expect_len`이 있으면 읽은 길이가 정확히 같아야
/// 하고(원본이 도중에 바뀌면 `SourceChanged`), `verify`면 쓴 파일을 다시 읽어 검사값을 확인한다.
pub fn write_new(
    dir: &Path,
    name: &str,
    src: &mut dyn Read,
    expect_len: Option<u64>,
    verify: bool,
    collision: Collision,
    io: &mut Io,
) -> Result<Written, ViewerError> {
    validate_file_name(name).map_err(NameProblem::to_error)?;
    check_dir(dir)?;
    io.cancel.check()?;
    let (tmp, file) = create_temp(dir)?;
    let spec = Spec {
        dir,
        name,
        expect_len,
        verify,
        collision,
    };
    let r = fill_and_commit(&tmp, file, src, &spec, io);
    if r.is_err() {
        let _ = fs::remove_file(long_path(&tmp));
    }
    r
}

/// 메모리의 바이트를 원자적으로 쓴다(취소 없음).
pub fn write_bytes(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    collision: Collision,
) -> Result<Written, ViewerError> {
    let token = CancelToken::default();
    let mut on = |_: u64| {};
    let mut io = Io {
        cancel: &token,
        on_bytes: &mut on,
        fs: &RealFs,
    };
    write_new(
        dir,
        name,
        &mut std::io::Cursor::new(bytes),
        Some(bytes.len() as u64),
        false,
        collision,
        &mut io,
    )
}
