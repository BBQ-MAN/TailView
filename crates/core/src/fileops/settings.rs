//! 파일 관리 설정(M8): 사진 보관함 4곳과 모드, RAW+JPG 묶기 우선순위, 외부 편집기(최대 5개). 값은 UI의 대화상자에서 사용자가
//! 직접 고른 것만 저장하고(`set_library`·`add_editor`), 설정 파일에서 읽은 값은 **쓰기 전에 항상 다시 확인**한다
//! (폴더는 `Plan`이, 편집기는 `prepare_launch`가).

use crate::editor::{EditorEntry, MAX_EDITORS, validate_editor};
use crate::error::ViewerError;
use crate::group::{DEFAULT_PRIORITY, GroupConfig};
use std::path::PathBuf;

/// 보관함 칸 수.
pub const LIBRARY_SLOTS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSettings {
    pub library: [Option<PathBuf>; LIBRARY_SLOTS],
    /// 보관함으로 보낼 때 옮기기(참) 또는 복사(거짓, 기본).
    pub library_move: bool,
    pub group_priority: Vec<String>,
    pub editors: Vec<EditorEntry>,
}

impl Default for FileSettings {
    fn default() -> Self {
        Self {
            library: Default::default(),
            library_move: false,
            group_priority: DEFAULT_PRIORITY.iter().map(|s| (*s).to_owned()).collect(),
            editors: Vec::new(),
        }
    }
}

impl FileSettings {
    /// 묶기 설정(켜짐 여부는 보기 옵션이 정한다).
    pub fn group_config(&self, enabled: bool) -> GroupConfig {
        GroupConfig::default()
            .enabled(enabled)
            .with_priority(self.group_priority.clone())
    }

    /// 보관함 칸을 정하거나(`Some`) 비운다. 범위 밖이면 `false`.
    pub fn set_library(&mut self, slot: usize, dir: Option<PathBuf>) -> bool {
        self.library.get_mut(slot).map(|s| *s = dir).is_some()
    }

    /// 편집기를 더한다(등록 때 확인한다: 있는 실행 파일·셸 스크립트 아님). 5개가 넘으면 `BadName`.
    pub fn add_editor(&mut self, e: EditorEntry) -> Result<(), ViewerError> {
        validate_editor(&e)?;
        if self.editors.len() >= MAX_EDITORS {
            return Err(ViewerError::new(
                crate::ErrorKind::BadName,
                "too many editors",
            ));
        }
        self.editors.push(e);
        Ok(())
    }

    pub fn remove_editor(&mut self, i: usize) -> bool {
        (i < self.editors.len())
            .then(|| self.editors.remove(i))
            .is_some()
    }
}
