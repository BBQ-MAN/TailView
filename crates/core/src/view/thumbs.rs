//! 썸네일 띠·파일 선택창의 상태와 명령(M6b, D-89): 띠 켜기/끄기(옵션, 저장), 선택창(세션 값) 열기·커서 이동·열기·닫기,
//! 목록 위치로 이동(`GoTo`), 감시·썸네일 디스크 캐시 옵션. 그리기와 썸네일 요청은 UI가 한다(코어는 egui를 모른다).

use super::Viewer;
use crate::command::{Command, Effect};

/// 선택창 커서를 옮기는 방향(`Up`·`Down`은 한 줄(`columns`칸), `Home`·`End`는 처음·끝).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerStep {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

/// 선택창 열림 상태: 목록 위치 커서와 UI가 알려 주는 한 줄 칸 수.
#[derive(Clone, Copy, Debug)]
pub(super) struct Picker {
    cursor: usize,
    columns: usize,
}

/// 한 줄 칸 수의 상한(UI가 이상한 값을 줘도 `Down`이 오버플로하지 않게).
const MAX_COLUMNS: usize = 256;

impl Viewer {
    /// 썸네일 띠를 보이는가.
    pub fn thumb_strip_on(&self) -> bool {
        self.options.thumb_strip
    }

    /// 파일 선택창이 열려 있는가(목록이 비면 닫힌 것으로 본다).
    pub fn picker_open(&self) -> bool {
        self.picker.is_some() && !self.list.is_empty()
    }

    /// 선택창의 커서(목록 위치, 목록 끝으로 맞춤). 닫혀 있으면 `None`.
    pub fn picker_cursor(&self) -> Option<usize> {
        let p = self.picker.filter(|_| !self.list.is_empty())?;
        Some(p.cursor.min(self.list.len().saturating_sub(1)))
    }

    /// UI가 지금 그리는 선택창의 한 줄 칸 수(위·아래 이동이 쓴다).
    pub fn set_picker_columns(&mut self, columns: usize) {
        if let Some(p) = &mut self.picker {
            p.columns = columns.clamp(1, MAX_COLUMNS);
        }
    }

    /// 목록 `index`번 파일을 보여 준다(두 쪽 보기는 짝 위상을 지키고 웹툰은 그 장으로 간다). 이미 보는 파일이거나
    /// 범위 밖이면 아무 일도 하지 않는다.
    pub fn goto_index(&mut self, index: usize) -> Vec<Effect> {
        if index >= self.list.len() || self.list.current_index() == Some(index) {
            return Vec::new();
        }
        if self.spread_active() {
            return self.spread_jump(index);
        }
        self.list.set_index(index);
        self.show_current()
    }

    fn picker_move(&mut self, step: PickerStep) {
        let len = self.list.len();
        let Some(cursor) = self.picker_cursor() else {
            return;
        };
        let cols = self.picker.map_or(1, |p| p.columns).max(1);
        let last = len.saturating_sub(1);
        let to = match step {
            PickerStep::Left => cursor.saturating_sub(1),
            PickerStep::Right => (cursor + 1).min(last),
            PickerStep::Home => 0,
            PickerStep::End => last,
            PickerStep::Up => cursor.checked_sub(cols).unwrap_or(cursor),
            // 다음 줄이 있으면 한 줄 아래(마지막 줄이 짧으면 끝 칸).
            PickerStep::Down if cursor / cols < last / cols => (cursor + cols).min(last),
            PickerStep::Down => cursor,
        };
        if let Some(p) = &mut self.picker {
            p.cursor = to;
        }
    }

    /// 썸네일·선택창·감시·디스크 캐시 명령(`execute_command`가 넘긴다).
    pub(super) fn thumbs_execute(&mut self, command: Command) -> Vec<Effect> {
        match command {
            // 선택창이 열려 있으면 `L`은 그것을 닫는다(띠는 그대로).
            Command::ToggleThumbs if self.picker.is_some() => self.picker = None,
            Command::ToggleThumbs => self.options.thumb_strip = !self.options.thumb_strip,
            Command::TogglePicker if self.picker.is_some() => self.picker = None,
            Command::TogglePicker => {
                if let Some(cursor) = self.list.current_index() {
                    self.picker = Some(Picker { cursor, columns: 1 });
                }
            }
            Command::PickerMove(step) => self.picker_move(step),
            Command::PickerClose => self.picker = None,
            Command::PickerOpen => {
                let target = self.picker_cursor();
                self.picker = None;
                if let Some(i) = target {
                    return self.goto_index(i);
                }
            }
            Command::GoTo(index) => return self.goto_index(index),
            Command::ToggleWatch => self.options.watch_folder = !self.options.watch_folder,
            Command::ToggleThumbDiskCache => {
                self.options.thumb_disk_cache = !self.options.thumb_disk_cache;
            }
            Command::ClearThumbCache => return vec![Effect::ClearThumbCache],
            _ => {}
        }
        Vec::new()
    }
}
