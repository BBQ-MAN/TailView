//! 변환 결과 타입(M13 #L3·#L4·#L6): 항목마다 결과·경고, 일감 요약, 진행 이벤트. UI와 명령줄이 같은 타입을 문구로 바꾼다.

use super::encode::MetaWhy;
use super::plan::SkipReason;
use crate::error::{ErrorKind, ViewerError};
use std::path::PathBuf;
use std::time::Duration;

/// 결과에 붙는 경고(변환은 성공했지만 사용자가 알아야 할 것).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// EXIF 복사를 요청했지만 복사하지 못했다.
    MetaNotCopied(MetaWhy),
    /// 애니메이션의 첫 프레임만 변환했다.
    FirstFrameOnly,
    /// 여러 쪽 TIFF의 첫 쪽만 변환했다(여러 쪽 분리는 이월, D-202). 값은 원본 쪽 수.
    FirstPageOnly(u32),
    /// 투명을 배경색 위에 합성했다(출력 포맷이 알파를 담지 못한다).
    AlphaFlattened,
}

impl Note {
    /// 이 경고가 붙은 변환은 원본에 있던 정보를 잃었다: 원본을 지우면 되돌릴 수 없으므로 원본 삭제 관문이 막는다(보안 H-1).
    /// 새 경고를 더하면 여기서 정하게 된다(`match`가 빠뜨림을 막는다).
    pub fn loses_information(self) -> bool {
        match self {
            Self::MetaNotCopied(_)
            | Self::FirstFrameOnly
            | Self::FirstPageOnly(_)
            | Self::AlphaFlattened => true,
        }
    }
}

/// 원본 파일의 운명.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceFate {
    /// 그대로 둔다(삭제를 요청하지 않았다).
    Kept,
    /// 검증을 마치고 휴지통으로 보냈다.
    Trashed,
    /// 삭제를 요청했지만 하지 않았다(출력 검증 실패·원본이 바뀜·휴지통 없음·휴지통 오류). 원본은 남아 있다.
    TrashFailed(ViewerError),
}

/// 변환에 성공한 항목.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Converted {
    pub output: PathBuf,
    /// 쓴 파일 크기.
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub notes: Vec<Note>,
    pub source: SourceFate,
}

/// 항목 하나의 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemOutcome {
    Converted(Converted),
    Skipped {
        dest: PathBuf,
        reason: SkipReason,
    },
    Failed(ViewerError),
    /// 취소로 시작하지 않았거나 도중에 멈췄다(임시 파일은 지웠다).
    Cancelled,
    /// 같은 종류의 쓰기 실패가 이어져 일감을 멈추면서 시작하지 않았다.
    Aborted,
}

/// 입력 순서의 결과 한 줄.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemReport {
    pub index: usize,
    pub source: PathBuf,
    pub outcome: ItemOutcome,
}

/// 일감이 끝까지 가지 못한 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    Cancelled,
    /// 같은 종류의 쓰기 실패가 `MAX_WRITE_FAILURES`번 이어졌다(디스크 부족이면 계속해도 모두 실패한다).
    RepeatedFailure(ErrorKind),
}

/// 개수 요약.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub converted: usize,
    pub skipped: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub aborted: usize,
    /// 변환은 했지만 원본 삭제를 요청하고도 하지 못한 항목 수.
    pub trash_failed: usize,
    /// 쓴 바이트 합계.
    pub bytes_out: u64,
}

/// 일감 전체의 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchReport {
    /// 입력 순서(스레드 수와 무관하다).
    pub items: Vec<ItemReport>,
    pub stopped: Option<StopReason>,
    pub elapsed: Duration,
}

impl BatchReport {
    pub fn summary(&self) -> Summary {
        let mut s = Summary::default();
        for item in &self.items {
            match &item.outcome {
                ItemOutcome::Converted(c) => {
                    s.converted += 1;
                    s.bytes_out = s.bytes_out.saturating_add(c.bytes);
                    if matches!(c.source, SourceFate::TrashFailed(_)) {
                        s.trash_failed += 1;
                    }
                }
                ItemOutcome::Skipped { .. } => s.skipped += 1,
                ItemOutcome::Failed(_) => s.failed += 1,
                ItemOutcome::Cancelled => s.cancelled += 1,
                ItemOutcome::Aborted => s.aborted += 1,
            }
        }
        s
    }

    /// 모두 성공했는가(건너뜀은 실패가 아니다).
    pub fn all_ok(&self) -> bool {
        let s = self.summary();
        self.stopped.is_none()
            && s.failed == 0
            && s.trash_failed == 0
            && s.aborted == 0
            && s.cancelled == 0
    }
}

/// 항목이 지금 하는 일(UI가 "읽는 중…" 같은 표시를 하고, 시험이 도중 취소를 맞춘다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Read,
    Decode,
    Transform,
    Encode,
    /// 임시 파일을 만든 뒤 내용을 쓰기 시작할 때.
    Write,
    /// 출력을 다시 읽어 검증할 때(원본 삭제를 켠 경우).
    Verify,
}

/// 진행 이벤트(채널로 UI에 간다). 항목은 끝나는 순서로 온다: 입력 순서의 최종 결과는 `BatchReport.items`다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// 계획을 마치고 `total`개를 시작한다.
    Started { total: usize },
    /// 항목 하나가 끝났다(`done`은 지금까지 끝난 수).
    Item {
        done: usize,
        total: usize,
        report: ItemReport,
    },
}
