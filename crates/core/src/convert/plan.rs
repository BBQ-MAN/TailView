//! 변환 계획(M13 #L3): 입력마다 출력 이름·폴더를 **파일 시스템을 바꾸지 않고** 정한다(`--dry-run`이 이 결과를 그대로 보여 준다).
//! 덮어쓰기 안전의 중심이다:
//! - 출력이 입력과 같은 파일(경로·심볼릭·하드 링크·대소문자·`a/../b`)이면 **옵션과 무관하게** 거부한다.
//! - 같은 이름이 이미 있으면 정책(`Skip` 기본·`Rename`·`Overwrite`)대로. `Overwrite`도 **다른 입력**을 덮지 않는다.
//! - 한 번의 변환 안에서 같은 출력 이름이 되는 입력들(`a.png`·`a.jpg` → `a.webp`)은 입력 순서대로 미리 정해 병렬로 돌려도
//!   결과가 같고 서로 덮지 않는다(`Skip`이면 뒤의 것을 건너뛰고, 나머지 정책이면 뒤의 것이 새 이름을 받는다).

use super::options::{ConvertOptions, MAX_BATCH_ITEMS, OptionProblem};
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use crate::fileops::{MAX_SUFFIX, NameProblem, long_path, same_file, suffixed, validate_file_name};
use crate::source::is_rejected_path;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// 변환 일감 하나(대화상자·명령줄이 만든다).
#[derive(Clone, Debug)]
pub struct ConvertJob {
    /// 입력 파일들(순서가 결과 순서다). 폴더는 `collect_inputs`가 파일로 펼친 뒤에 넣는다.
    pub inputs: Vec<PathBuf>,
    /// 출력 폴더. `None`이면 각 원본 옆에(이름이 달라야 한다).
    pub out_dir: Option<PathBuf>,
    pub options: ConvertOptions,
}

/// 일감 전체가 시작도 못 하는 이유.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BatchError {
    Options(OptionProblem),
    /// 출력 폴더를 쓸 수 없다(파일이다·거부 경로·상위 폴더가 없다·만들지 못했다).
    OutDir(ViewerError),
    TooManyItems,
    /// 계획을 세우는 중에 취소됐다.
    Cancelled,
    /// 항목 밖(계획·보고)에서 예상 밖 실패(패닉)가 났다.
    Internal,
}

impl std::fmt::Display for BatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Options(p) => write!(f, "invalid option: {p:?}"),
            Self::OutDir(e) => write!(f, "output folder: {e}"),
            Self::TooManyItems => write!(f, "too many items (max {MAX_BATCH_ITEMS})"),
            Self::Cancelled => write!(f, "cancelled"),
            Self::Internal => write!(f, "internal error"),
        }
    }
}

impl std::error::Error for BatchError {}

/// 건너뛰는 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// 같은 이름이 이미 있다(`Skip` 정책).
    Exists,
    /// 같은 일감 안의 앞선 입력이 같은 출력 이름을 쓴다(`Skip` 정책).
    DuplicateTarget,
    /// 같은 입력 파일이 목록에 또 있다.
    DuplicateInput,
}

/// 입력 하나를 어떻게 할지.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanAction {
    /// 이 폴더에 이 이름으로 쓴다(`Rename`이면 쓸 때 더 겹치면 한 번 더 접미사가 붙을 수 있다).
    Write {
        dir: PathBuf,
        name: String,
    },
    Skip {
        dest: PathBuf,
        reason: SkipReason,
    },
    /// 이 항목만 오류(이름 불가·입력과 같은 파일·다른 입력을 덮을 뻔함…).
    Reject(ViewerError),
}

/// 계획된 입력 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedItem {
    pub index: usize,
    pub source: PathBuf,
    pub action: PlanAction,
}

impl PlannedItem {
    /// 쓸(또는 건너뛴) 출력 경로.
    pub fn dest(&self) -> Option<PathBuf> {
        match &self.action {
            PlanAction::Write { dir, name } => Some(dir.join(name)),
            PlanAction::Skip { dest, .. } => Some(dest.clone()),
            PlanAction::Reject(_) => None,
        }
    }
}

/// 출력 파일 이름: 접두 + 원본 이름 몸통 + 접미 + 새 확장자. 파일 이름 한 요소로 쓸 수 있어야 한다(`validate_file_name`).
pub fn output_name(source: &Path, o: &ConvertOptions) -> Result<String, ViewerError> {
    let stem = source
        .file_stem()
        .and_then(OsStr::to_str)
        .ok_or_else(|| ViewerError::new(ErrorKind::BadName, "source name is not valid text"))?;
    let name = format!("{}{stem}{}.{}", o.prefix, o.suffix, o.format.extension());
    validate_file_name(&name).map_err(NameProblem::to_error)?;
    Ok(name)
}

fn exists(p: &Path) -> bool {
    std::fs::symlink_metadata(long_path(p)).is_ok()
}

/// 출력 폴더 검사. 있으면 폴더여야 하고, 없으면 만들 수 있어야 한다(마지막 한 단계만 만든다: 상위가 없으면 오류,
/// 오타가 폴더 트리를 만들지 않게). `create`가 참이면 실제로 만든다.
pub(super) fn prepare_out_dir(dir: &Path, create: bool) -> Result<(), BatchError> {
    let bad = |kind, why: &str| BatchError::OutDir(ViewerError::new(kind, why));
    if dir.as_os_str().is_empty() || is_rejected_path(dir) {
        return Err(bad(ErrorKind::BadPath, "path not allowed"));
    }
    match std::fs::metadata(long_path(dir)) {
        Ok(m) if m.is_dir() => return Ok(()),
        Ok(_) => return Err(bad(ErrorKind::BadPath, "not a directory")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(BatchError::OutDir(e.into())),
    }
    let parent = dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !std::fs::metadata(long_path(parent)).is_ok_and(|m| m.is_dir()) {
        return Err(bad(ErrorKind::NotFound, "parent folder missing"));
    }
    if create {
        std::fs::create_dir(long_path(dir))
            .map_err(|e| BatchError::OutDir(ViewerError::from(e).as_write()))?;
    }
    Ok(())
}

/// 같은 폴더·같은 이름(대소문자·유니코드 정규화 무시)을 하나로 보는 열쇠.
fn claim_key(dir: &Path, name: &str) -> String {
    format!(
        "{}\u{0}{}",
        dir.display(),
        name.nfc().collect::<String>().to_lowercase()
    )
}

struct Planner<'a> {
    job: &'a ConvertJob,
    claimed: HashSet<String>,
    dirs: HashMap<PathBuf, PathBuf>,
    /// 입력들의 정규 경로(`Overwrite`가 다른 입력을 덮지 않게).
    input_paths: HashSet<PathBuf>,
    /// 이름(`claim_key`)별로 다음에 시도할 ` (n)` 번호: 같은 이름이 거듭 와도 처음부터 다시 훑지 않는다(항목당 상수 시간).
    /// 확보한 이름은 늘기만 하므로 건너뛴 번호는 다시 비지 않는다.
    next_suffix: HashMap<String, u32>,
}

impl Planner<'_> {
    /// 같은 폴더를 다르게 적은 경로(`./a`·`a`)가 하나로 모이게 정규화한다(없으면 그대로).
    fn canon_dir(&mut self, dir: &Path) -> PathBuf {
        self.dirs
            .entry(dir.to_path_buf())
            .or_insert_with(|| {
                std::fs::canonicalize(long_path(dir)).unwrap_or_else(|_| dir.to_path_buf())
            })
            .clone()
    }

    fn taken(&mut self, dir: &Path, name: &str) -> bool {
        let key = claim_key(&self.canon_dir(dir), name);
        self.claimed.contains(&key) || exists(&dir.join(name))
    }

    fn claim(&mut self, dir: &Path, name: &str) {
        let key = claim_key(&self.canon_dir(dir), name);
        self.claimed.insert(key);
    }

    fn rename_free(&mut self, dir: &Path, name: &str) -> Result<String, ViewerError> {
        if !self.taken(dir, name) {
            return Ok(name.to_owned());
        }
        let key = claim_key(&self.canon_dir(dir), name);
        let start = self.next_suffix.get(&key).copied().unwrap_or(2);
        for n in start..=MAX_SUFFIX {
            let cand = suffixed(name, n);
            if !self.taken(dir, &cand) {
                self.next_suffix.insert(key, n.saturating_add(1));
                return Ok(cand);
            }
        }
        self.next_suffix.insert(key, MAX_SUFFIX.saturating_add(1));
        Err(ViewerError::new(ErrorKind::AlreadyExists, "no free name"))
    }

    fn one(&mut self, source: &Path) -> PlanAction {
        let o = &self.job.options;
        let name = match output_name(source, o) {
            Ok(n) => n,
            Err(e) => return PlanAction::Reject(e),
        };
        let dir = match &self.job.out_dir {
            Some(d) => d.clone(),
            None => source
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf(),
        };
        let dest = dir.join(&name);
        if same_file(source, &dest) {
            return PlanAction::Reject(ViewerError::new(
                ErrorKind::SameFile,
                "output is the input file",
            ));
        }
        let in_batch = {
            let key = claim_key(&self.canon_dir(&dir), &name);
            self.claimed.contains(&key)
        };
        let on_disk = exists(&dest);
        let name = match o.on_exists {
            super::options::OnExists::Skip if in_batch => {
                return PlanAction::Skip {
                    dest,
                    reason: SkipReason::DuplicateTarget,
                };
            }
            super::options::OnExists::Skip if on_disk => {
                return PlanAction::Skip {
                    dest,
                    reason: SkipReason::Exists,
                };
            }
            super::options::OnExists::Skip => name,
            super::options::OnExists::Rename => match self.rename_free(&dir, &name) {
                Ok(n) => n,
                Err(e) => return PlanAction::Reject(e),
            },
            super::options::OnExists::Overwrite => {
                if in_batch {
                    // 같은 일감의 앞선 결과를 덮지 않는다.
                    match self.rename_free(&dir, &name) {
                        Ok(n) => n,
                        Err(e) => return PlanAction::Reject(e),
                    }
                } else if on_disk
                    && std::fs::canonicalize(long_path(&dest))
                        .is_ok_and(|c| self.input_paths.contains(&c))
                {
                    return PlanAction::Reject(ViewerError::new(
                        ErrorKind::SameFile,
                        "would overwrite another input",
                    ));
                } else {
                    name
                }
            }
        };
        self.claim(&dir, &name);
        PlanAction::Write { dir, name }
    }
}

/// 일감의 계획을 세운다(파일 시스템은 읽기만 한다: 출력 폴더도 만들지 않는다).
pub fn plan_batch(job: &ConvertJob) -> Result<Vec<PlannedItem>, BatchError> {
    plan_batch_with(job, &CancelToken::default())
}

/// `plan_batch`에 취소 표지를 건다: 항목 사이마다 확인해 취소되면 `BatchError::Cancelled`.
pub fn plan_batch_with(
    job: &ConvertJob,
    cancel: &CancelToken,
) -> Result<Vec<PlannedItem>, BatchError> {
    job.options.validate().map_err(BatchError::Options)?;
    if job.inputs.len() > MAX_BATCH_ITEMS {
        return Err(BatchError::TooManyItems);
    }
    if let Some(d) = &job.out_dir {
        prepare_out_dir(d, false)?;
    }
    let canon = |p: &Path| std::fs::canonicalize(long_path(p)).unwrap_or_else(|_| p.to_path_buf());
    let mut planner = Planner {
        job,
        claimed: HashSet::new(),
        dirs: HashMap::new(),
        input_paths: job.inputs.iter().map(|p| canon(p)).collect(),
        next_suffix: HashMap::new(),
    };
    let mut seen = HashSet::new();
    let mut items = Vec::with_capacity(job.inputs.len());
    for (index, source) in job.inputs.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(BatchError::Cancelled);
        }
        let action = if seen.insert(canon(source)) {
            planner.one(source)
        } else {
            let dest = match output_name(source, &job.options) {
                Ok(n) => job
                    .out_dir
                    .clone()
                    .unwrap_or_else(|| source.parent().map(Path::to_path_buf).unwrap_or_default())
                    .join(n),
                Err(_) => PathBuf::new(),
            };
            PlanAction::Skip {
                dest,
                reason: SkipReason::DuplicateInput,
            }
        };
        items.push(PlannedItem {
            index,
            source: source.clone(),
            action,
        });
    }
    Ok(items)
}

#[cfg(test)]
#[path = "tests_plan.rs"]
mod tests;
