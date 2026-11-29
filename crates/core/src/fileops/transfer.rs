//! 복사·이동·이름 바꾸기·완전 삭제의 낱개 동작. 원본은 쓰기가 성공(검증 포함)한 뒤에만 지운다.

use super::atomic::{
    Collision, Fs, Io, RealFs, Written, check_dir, place_no_clobber, temp_name, write_new,
};
use super::name::{MAX_SUFFIX, NameProblem, suffixed, validate_file_name};
use super::path::long_path;
use crate::delete::DeleteTarget;
use crate::error::{ErrorKind, ViewerError};
use crate::source::is_rejected_path;
use std::fs::{self, File};
use std::io::ErrorKind as IoKind;
use std::path::Path;

/// 일반 파일만 연다(링크·폴더·장치·FIFO 거부). 열기 뒤 핸들로 종류를 확인한다(TOCTOU).
fn open_regular(path: &Path) -> Result<(File, fs::Metadata), ViewerError> {
    if is_rejected_path(path) {
        return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut opts, libc::O_NONBLOCK);
    let file = opts.open(long_path(path))?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(ViewerError::new(
            ErrorKind::NotRegularFile,
            "not a regular file",
        ));
    }
    Ok((file, meta))
}

/// `from`을 `dir/name`으로 복사한다. 원본은 그대로.
pub fn copy_file(
    from: &Path,
    dir: &Path,
    name: &str,
    collision: Collision,
    verify: bool,
    io: &mut Io,
) -> Result<Written, ViewerError> {
    let (mut file, meta) = open_regular(from)?;
    write_new(
        dir,
        name,
        &mut file,
        Some(meta.len()),
        verify,
        collision,
        io,
    )
}

fn stamp(path: &Path) -> Result<(u64, Option<std::time::SystemTime>), ViewerError> {
    let m = fs::symlink_metadata(long_path(path))?;
    if !m.file_type().is_file() {
        return Err(ViewerError::new(
            ErrorKind::NotRegularFile,
            "not a regular file",
        ));
    }
    Ok((m.len(), m.modified().ok()))
}

/// `from`을 `dir/name`으로 옮긴다. 같은 볼륨이면 덮어쓰지 않는 이름 바꾸기, 다른 볼륨이면 복사 + 검증 뒤 원본 삭제:
/// 복사 도중 원본이 바뀌었으면(길이·mtime) 새 사본을 버리고 `SourceChanged`, 원본은 그대로다.
pub fn move_file(
    from: &Path,
    dir: &Path,
    name: &str,
    collision: Collision,
    io: &mut Io,
) -> Result<Written, ViewerError> {
    validate_file_name(name).map_err(NameProblem::to_error)?;
    check_dir(dir)?;
    let before = stamp(from)?;
    let limit = if collision == Collision::Suffix {
        MAX_SUFFIX
    } else {
        1
    };
    for n in 1..=limit {
        io.cancel.check()?;
        let cand = if n == 1 {
            name.to_owned()
        } else {
            suffixed(name, n)
        };
        let dest = dir.join(&cand);
        match place_no_clobber(io.fs, from, &dest) {
            Ok(()) => {
                return Ok(Written {
                    path: dest,
                    len: before.0,
                });
            }
            Err(e) if e.kind() == IoKind::AlreadyExists => {}
            Err(e) if e.kind() == IoKind::CrossesDevices => {
                return move_by_copy(from, dir, name, collision, before, io);
            }
            Err(e) => return Err(e.into()),
        }
    }
    Err(ViewerError::new(ErrorKind::AlreadyExists, "name taken"))
}

fn move_by_copy(
    from: &Path,
    dir: &Path,
    name: &str,
    collision: Collision,
    before: (u64, Option<std::time::SystemTime>),
    io: &mut Io,
) -> Result<Written, ViewerError> {
    // 복사의 확정은 목적 폴더 안(같은 볼륨)에서만 일어나므로 이음새는 진짜 파일 시스템이다.
    let mut inner = Io {
        cancel: io.cancel,
        on_bytes: &mut *io.on_bytes,
        fs: &RealFs,
    };
    let w = copy_file(from, dir, name, collision, true, &mut inner)?;
    if stamp(from).ok() != Some(before) {
        let _ = fs::remove_file(long_path(&w.path));
        return Err(ViewerError::new(ErrorKind::SourceChanged, "source changed"));
    }
    // 삭제가 실패하면 사본을 남기고 오류를 알린다(데이터는 어느 쪽도 잃지 않는다).
    fs::remove_file(long_path(from))?;
    Ok(w)
}

/// 두 경로가 **같은 항목**인가(링크를 따라가지 않는다): `a.jpg`와 그것을 가리키는 링크 `A.jpg`는 다르다. 대소문자만 다른 이름 바꾸기가
/// 링크를 덮어쓰지 않도록 쓴다(보안 L2). Unix는 `symlink_metadata`의 장치·inode, 그 밖은 `same_file`(링크가 아니면 같은 결과).
pub(super) fn same_entry(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (
            fs::symlink_metadata(long_path(a)),
            fs::symlink_metadata(long_path(b)),
        ) {
            (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let link =
            |p: &Path| fs::symlink_metadata(long_path(p)).is_ok_and(|m| m.file_type().is_symlink());
        !link(a) && !link(b) && super::path::same_file(a, b)
    }
}

/// 같은 폴더 안에서 이름만 바꾼다. 덮어쓰지 않는다. 대소문자만 다른 이름(대소문자 무시 파일 시스템에서는 같은 파일)은
/// 임시 이름을 거쳐 두 번에 바꾼다.
pub fn rename_file(from: &Path, to: &Path, fs_: &dyn Fs) -> Result<(), ViewerError> {
    stamp(from)?;
    let new_name = to.file_name().and_then(|n| n.to_str()).unwrap_or("");
    validate_file_name(new_name).map_err(NameProblem::to_error)?;
    match fs::symlink_metadata(long_path(to)) {
        Ok(_) => {
            let old_name = from.file_name().map(|n| n.to_string_lossy().to_lowercase());
            let case_only = old_name.is_some_and(|o| o == new_name.to_lowercase());
            if !(case_only && same_entry(from, to)) {
                return Err(ViewerError::new(ErrorKind::AlreadyExists, "name taken"));
            }
            let tmp = to.with_file_name(temp_name("rename"));
            fs_.rename(from, &tmp)?;
            if let Err(e) = fs_.rename(&tmp, to) {
                let _ = fs_.rename(&tmp, from);
                return Err(e.into());
            }
            Ok(())
        }
        Err(e) if e.kind() == IoKind::NotFound => {
            place_no_clobber(fs_, from, to).map_err(ViewerError::from)
        }
        Err(e) => Err(e.into()),
    }
}

/// 확인창 시점과 같은 파일일 때만 완전히 지운다(휴지통 아님).
pub fn erase_file(target: &DeleteTarget) -> Result<(), ViewerError> {
    if !target.is_unchanged() {
        return Err(ViewerError::new(ErrorKind::SourceChanged, "file changed"));
    }
    fs::remove_file(long_path(&target.path))?;
    Ok(())
}
