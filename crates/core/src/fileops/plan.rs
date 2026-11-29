//! 계획(`Plan`): 무엇을 어디로 할지를 파일 시스템을 바꾸지 않고 먼저 만든다(dry-run). 실행(`run`)은 단계별로 성공·실패를
//! 모으고, 취소하면 남은 단계를 하지 않는다. 한 단계가 실패해도 다른 단계는 계속한다.

use super::atomic::{Collision, Fs, Io, RealFs, check_dir, write_new};
use super::name::{NameProblem, Namer, sanitize_entry_name, validate_file_name};
use super::path::{long_path, same_file};
use super::transfer::{copy_file, erase_file, move_file, rename_file};
use crate::cancel::CancelToken;
use crate::delete::DeleteTarget;
use crate::error::{ErrorKind, ViewerError};
use crate::source::{SourceId, SourceReader};
use std::fs;
use std::io::Cursor;
use std::io::ErrorKind as IoKind;
use std::path::{Path, PathBuf};

/// 압축 항목 하나를 풀어 쓸 수 있는 최대 크기(압축 항목 상한과 같다).
pub const MAX_EXTRACT_BYTES: u64 = 256 * 1024 * 1024;

/// 알림에 쓰는 작업 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpKind {
    Copy,
    Move,
    Rename,
    Erase,
}

/// 복사냐 이동이냐.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferOp {
    Copy,
    Move,
}

/// 계획의 한 단계. `to`는 계획 시점에 정한 최종 경로(실행 때 같은 이름이 새로 생겼으면 접미사로 피한다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Copy {
        from: PathBuf,
        to: PathBuf,
        len: u64,
    },
    Move {
        from: PathBuf,
        to: PathBuf,
        len: u64,
        /// 계획 때의 원본 수정 시각(이동이 끝난 뒤에는 원본이 없어 못 읽는다: 썸네일 캐시 열쇠의 일부).
        mtime: Option<std::time::SystemTime>,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    Erase {
        target: DeleteTarget,
    },
    /// 압축 안 항목을 메모리로 풀어 파일로 쓴다(`to`의 이름은 정화된 이름).
    Extract {
        id: SourceId,
        to: PathBuf,
        len: u64,
    },
}

impl Step {
    /// 알림에 쓰는 종류(압축 풀기는 복사로 센다).
    pub fn op_kind(&self) -> OpKind {
        match self {
            Self::Copy { .. } | Self::Extract { .. } => OpKind::Copy,
            Self::Move { .. } => OpKind::Move,
            Self::Rename { .. } => OpKind::Rename,
            Self::Erase { .. } => OpKind::Erase,
        }
    }

    /// 원본 파일 경로(압축 항목은 없다).
    pub fn from(&self) -> Option<&Path> {
        match self {
            Self::Copy { from, .. } | Self::Move { from, .. } | Self::Rename { from, .. } => {
                Some(from)
            }
            Self::Erase { target } => Some(&target.path),
            Self::Extract { .. } => None,
        }
    }
    pub fn to(&self) -> Option<&Path> {
        match self {
            Self::Copy { to, .. }
            | Self::Move { to, .. }
            | Self::Rename { to, .. }
            | Self::Extract { to, .. } => Some(to),
            Self::Erase { .. } => None,
        }
    }
    fn len(&self) -> u64 {
        match self {
            Self::Copy { len, .. } | Self::Move { len, .. } | Self::Extract { len, .. } => *len,
            Self::Rename { .. } | Self::Erase { .. } => 0,
        }
    }
}

/// 진행 상황(바이트와 단계 수).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub steps_done: usize,
    pub steps_total: usize,
}

/// 끝난 단계. `path`는 새로 생긴 파일의 최종 경로(지우기는 없음).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub step: Step,
    pub path: Option<PathBuf>,
}

/// 실행 결과.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub done: Vec<Done>,
    pub failed: Vec<(Step, ViewerError)>,
    pub cancelled: bool,
}

/// 하려는 일의 목록.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    steps: Vec<Step>,
    total_bytes: u64,
}

fn not_regular() -> ViewerError {
    ViewerError::new(ErrorKind::NotRegularFile, "not a regular file")
}

impl Plan {
    /// 단계들(dry-run으로 보여 줄 목록).
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// 복사·이동으로 움직일 바이트 합계.
    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    /// 파일들을 `dest_dir`로 복사·이동하는 계획. 원본이 같은 폴더면 `SameFile`, 일반 파일이 아니면(링크·폴더)
    /// `NotRegularFile`. 이름이 겹치면 접미사를 미리 정한다(같은 계획 안의 겹침 포함).
    pub fn transfer(
        op: TransferOp,
        sources: &[PathBuf],
        dest_dir: &Path,
    ) -> Result<Self, ViewerError> {
        check_dir(dest_dir)?;
        let taken = |n: &str| fs::symlink_metadata(long_path(&dest_dir.join(n))).is_ok();
        let mut namer = Namer::new(&taken);
        let (mut steps, mut total) = (Vec::with_capacity(sources.len()), 0u64);
        for from in sources {
            let meta = fs::symlink_metadata(long_path(from))?;
            if !meta.file_type().is_file() {
                return Err(not_regular());
            }
            if from.parent().is_some_and(|p| same_file(p, dest_dir)) {
                return Err(ViewerError::new(ErrorKind::SameFile, "same folder"));
            }
            let raw = from.file_name().map(|n| n.to_string_lossy().into_owned());
            let raw = raw.ok_or_else(|| ViewerError::new(ErrorKind::BadName, "no name"))?;
            let name = if validate_file_name(&raw).is_ok() {
                raw
            } else {
                sanitize_entry_name(&raw)
            };
            let name = namer
                .claim(&name)
                .ok_or_else(|| ViewerError::new(ErrorKind::AlreadyExists, "name taken"))?;
            let (to, len) = (dest_dir.join(name), meta.len());
            total = total.saturating_add(len);
            let from = from.clone();
            steps.push(match op {
                TransferOp::Copy => Step::Copy { from, to, len },
                TransferOp::Move => Step::Move {
                    from,
                    to,
                    len,
                    mtime: meta.modified().ok(),
                },
            });
        }
        Ok(Self {
            steps,
            total_bytes: total,
        })
    }

    /// 같은 폴더 안에서 이름 바꾸기. 덮어쓰기 금지, 바뀌지 않는 이름은 `SameFile`, 대소문자만 바뀌는 이름은 허용.
    pub fn rename(from: &Path, new_name: &str) -> Result<Self, ViewerError> {
        validate_file_name(new_name).map_err(NameProblem::to_error)?;
        if !fs::symlink_metadata(long_path(from))?.file_type().is_file() {
            return Err(not_regular());
        }
        let old = from.file_name().map(|n| n.to_string_lossy().into_owned());
        let old = old.ok_or_else(|| ViewerError::new(ErrorKind::BadName, "no name"))?;
        if old == new_name {
            return Err(ViewerError::new(ErrorKind::SameFile, "same name"));
        }
        let to = from.with_file_name(new_name);
        match fs::symlink_metadata(long_path(&to)) {
            Ok(_) if old.to_lowercase() == new_name.to_lowercase() && same_file(from, &to) => {}
            Ok(_) => return Err(ViewerError::new(ErrorKind::AlreadyExists, "name taken")),
            Err(e) if e.kind() == IoKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        Ok(Self {
            steps: vec![Step::Rename {
                from: from.to_path_buf(),
                to,
            }],
            total_bytes: 0,
        })
    }

    /// 압축 안 항목 하나를 `dest_dir`에 파일로 푸는 계획. 이름은 항목 이름의 마지막 요소를 정화한 것이고(경로 탈출 없음),
    /// 풀린 크기가 항목 상한(256 MiB)을 넘으면 `FileTooLarge`.
    pub fn extract(
        id: SourceId,
        display_name: &str,
        len: u64,
        dest_dir: &Path,
    ) -> Result<Self, ViewerError> {
        if !matches!(id, SourceId::ArchiveEntry { .. }) {
            return Err(ViewerError::new(
                ErrorKind::UnsupportedFormat,
                "not an archive entry",
            ));
        }
        if len > MAX_EXTRACT_BYTES {
            return Err(ViewerError::new(ErrorKind::FileTooLarge, "entry too large"));
        }
        check_dir(dest_dir)?;
        let taken = |n: &str| fs::symlink_metadata(long_path(&dest_dir.join(n))).is_ok();
        let name = Namer::new(&taken)
            .claim(&sanitize_entry_name(display_name))
            .ok_or_else(|| ViewerError::new(ErrorKind::AlreadyExists, "name taken"))?;
        Ok(Self {
            steps: vec![Step::Extract {
                id,
                to: dest_dir.join(name),
                len,
            }],
            total_bytes: len,
        })
    }

    /// 확인창을 거친 대상들을 완전히 지우는 계획.
    pub fn erase(targets: Vec<DeleteTarget>) -> Self {
        Self {
            steps: targets
                .into_iter()
                .map(|target| Step::Erase { target })
                .collect(),
            total_bytes: 0,
        }
    }

    /// 실행한다(진짜 파일 시스템).
    pub fn run(&self, cancel: &CancelToken, progress: &mut dyn FnMut(Progress)) -> Report {
        self.run_with(&RealFs, cancel, progress)
    }

    /// 파일 시스템 이음새를 지정해 실행한다(시험이 다른 볼륨·하드 링크 없음을 흉내 낸다).
    pub fn run_with(
        &self,
        fs_: &dyn Fs,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(Progress),
    ) -> Report {
        let mut report = Report::default();
        self.run_into(fs_, cancel, progress, &mut report);
        report
    }

    /// `run_with`와 같되 결과를 바깥 `report`에 쌓는다(실행 중 패닉이 나도 이미 끝난 단계가 남는다).
    pub fn run_into(
        &self,
        fs_: &dyn Fs,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(Progress),
        report: &mut Report,
    ) {
        let (total, n) = (self.total_bytes, self.steps.len());
        let mut done_bytes = 0u64;
        for (i, step) in self.steps.iter().enumerate() {
            if cancel.is_cancelled() {
                report.cancelled = true;
                break;
            }
            let base = done_bytes;
            let res = {
                let mut on = |b: u64| {
                    done_bytes = done_bytes.saturating_add(b);
                    progress(Progress {
                        bytes_done: done_bytes,
                        bytes_total: total,
                        steps_done: i,
                        steps_total: n,
                    });
                };
                let mut io = Io {
                    cancel,
                    on_bytes: &mut on,
                    fs: fs_,
                };
                run_step(step, &mut io)
            };
            done_bytes = base.saturating_add(step.len());
            match res {
                Ok(path) => report.done.push(Done {
                    step: step.clone(),
                    path,
                }),
                Err(e) if e.kind == ErrorKind::Cancelled => {
                    report.cancelled = true;
                    break;
                }
                Err(e) => {
                    report.failed.push((step.clone(), e));
                    // 첫 단계는 대표 파일이다: 실패하면 그 짝(RAW 등)만 따로 지우거나 옮기지 않는다(보안 M4).
                    if i == 0 {
                        break;
                    }
                }
            }
            progress(Progress {
                bytes_done: done_bytes,
                bytes_total: total,
                steps_done: i + 1,
                steps_total: n,
            });
        }
    }
}

fn run_step(step: &Step, io: &mut Io) -> Result<Option<PathBuf>, ViewerError> {
    let split = |to: &Path| -> Result<(PathBuf, String), ViewerError> {
        let dir = to.parent().map(Path::to_path_buf);
        let name = to.file_name().map(|n| n.to_string_lossy().into_owned());
        dir.zip(name)
            .ok_or_else(|| ViewerError::new(ErrorKind::BadPath, "no parent"))
    };
    match step {
        Step::Copy { from, to, .. } => {
            let (dir, name) = split(to)?;
            copy_file(from, &dir, &name, Collision::Suffix, false, io).map(|w| Some(w.path))
        }
        Step::Move { from, to, .. } => {
            let (dir, name) = split(to)?;
            move_file(from, &dir, &name, Collision::Suffix, io).map(|w| Some(w.path))
        }
        Step::Rename { from, to } => rename_file(from, to, io.fs).map(|()| Some(to.clone())),
        Step::Erase { target } => erase_file(target).map(|()| None),
        Step::Extract { id, to, .. } => {
            let (dir, name) = split(to)?;
            let (bytes, _) = SourceReader.read(id, MAX_EXTRACT_BYTES)?;
            io.cancel.check()?;
            let len = bytes.len() as u64;
            write_new(
                &dir,
                &name,
                &mut Cursor::new(bytes),
                Some(len),
                false,
                Collision::Suffix,
                io,
            )
            .map(|w| Some(w.path))
        }
    }
}
