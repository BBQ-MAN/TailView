//! 탐색 목록 상태: 정렬된 `Entry` 목록과 현재 위치. 끝에서 멈추고(순환 없음), 정렬을 바꿔도 현재 파일을 유지한다.

mod rescan;

pub use rescan::RescanReport;

use crate::collection::{Entry, MAX_LIST_ENTRIES, Sort, sort_entries};
use crate::source::{FileStamp, SourceId};
use std::collections::HashMap;

/// 정렬된 항목과 현재 위치.
#[derive(Clone, Debug)]
pub struct FileList {
    entries: Vec<Entry>,
    sort: Sort,
    current: Option<usize>,
    /// 담을 수 있는 항목 수(S4). 기본 `MAX_LIST_ENTRIES`.
    limit: usize,
}

impl Default for FileList {
    fn default() -> Self {
        Self::new(Sort::default())
    }
}

impl FileList {
    /// 빈 목록.
    pub fn new(sort: Sort) -> Self {
        Self::with_limit(sort, MAX_LIST_ENTRIES)
    }

    /// 상한을 정한 빈 목록(시험은 작은 상한으로 잘림을 본다).
    pub fn with_limit(sort: Sort, limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            sort,
            current: None,
            limit,
        }
    }

    /// 담을 수 있는 항목 수.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// 정렬된 항목들.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    /// 항목 수.
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    /// 비었는가.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// 지금 정렬.
    pub fn sort(&self) -> Sort {
        self.sort
    }
    /// 현재 위치(0부터).
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }
    /// 현재 항목.
    pub fn current(&self) -> Option<&Entry> {
        self.current.and_then(|i| self.entries.get(i))
    }
    /// (현재 순번 1부터, 전체 수).
    pub fn position(&self) -> Option<(usize, usize)> {
        self.current.map(|i| (i + 1, self.entries.len()))
    }

    /// 현재 위치를 `i`로 옮긴다(범위 안일 때만). 옮겼으면 `true`.
    pub fn set_index(&mut self, i: usize) -> bool {
        if i < self.entries.len() {
            self.current = Some(i);
            true
        } else {
            false
        }
    }

    /// 현재에서 `delta`만큼 떨어진 항목(목록 밖이면 `None`). 움직이지 않는다.
    pub fn entry_at_offset(&self, delta: isize) -> Option<&Entry> {
        let i = self.current?.checked_add_signed(delta)?;
        self.entries.get(i)
    }

    /// 파일의 지문.
    pub fn stamp_of(&self, id: &SourceId) -> Option<&FileStamp> {
        self.entries.iter().find(|e| &e.id == id).map(|e| &e.stamp)
    }

    /// 현재 기준 위치(앞이 음수). 목록에 없거나 현재가 없으면 `None`.
    pub fn offset_of(&self, id: &SourceId) -> Option<isize> {
        let (i, cur) = (self.index_of(id)?, self.current?);
        Some(isize::try_from(i).ok()? - isize::try_from(cur).ok()?)
    }

    /// 목록 안 위치(0부터). 없으면 `None`.
    pub fn index_of(&self, id: &SourceId) -> Option<usize> {
        self.entries.iter().position(|e| &e.id == id)
    }

    /// 목록을 통째로 바꾼다. `keep`(보통 지금 열린 파일)은 스캔에 없어도 넣고 현재로 삼는다.
    /// 상한을 넘는 항목은 버린다(`keep`은 남긴다). 버렸으면 `true`.
    pub fn replace(&mut self, mut entries: Vec<Entry>, keep: Option<Entry>) -> bool {
        let missing = keep
            .as_ref()
            .is_some_and(|k| !entries.iter().any(|e| e.id == k.id));
        let room = self.limit.saturating_sub(usize::from(missing));
        let truncated = entries.len() > room;
        entries.truncate(room);
        self.entries = entries;
        let keep_id = keep.map(|k| {
            let id = k.id.clone();
            if missing {
                self.entries.push(k);
            }
            id
        });
        self.resort(keep_id);
        truncated
    }

    /// 정렬 뒤 `keep`이 가리키던 항목을 다시 찾아 현재로 삼는다(없으면 현재 없음).
    fn resort(&mut self, keep: Option<SourceId>) {
        sort_entries(&mut self.entries, self.sort);
        self.current = keep.and_then(|id| self.index_of(&id));
    }

    /// 정렬을 바꾼다. 현재 파일은 그대로다.
    pub fn set_sort(&mut self, sort: Sort) {
        let keep = self.current().map(|e| e.id.clone());
        self.sort = sort;
        self.resort(keep);
    }

    /// 항목을 더한다(Shift+놓기). 이미 있는 파일은 지문만 새것으로 갱신하고, 정렬과 현재 파일은 유지한다.
    /// 상한이 차면 새 항목은 버린다. 버렸으면 `true`.
    pub fn merge(&mut self, entries: Vec<Entry>) -> bool {
        let mut truncated = false;
        let keep = self.current().map(|e| e.id.clone());
        let mut known: HashMap<SourceId, usize> = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id.clone(), i))
            .collect();
        for e in entries {
            let full = self.entries.len() >= self.limit;
            match known.get(&e.id).and_then(|&i| self.entries.get_mut(i)) {
                Some(old) => old.stamp = e.stamp,
                None if full => truncated = true,
                None => {
                    known.insert(e.id.clone(), self.entries.len());
                    self.entries.push(e);
                }
            }
        }
        self.resort(keep);
        truncated
    }

    /// 파일을 선택한다. 목록에 없으면 `false`.
    pub fn select(&mut self, id: &SourceId) -> bool {
        match self.index_of(id) {
            Some(i) => {
                self.current = Some(i);
                true
            }
            None => false,
        }
    }

    /// `delta`만큼 움직인다. 처음·끝에서 멈추고 순환하지 않는다. 움직였으면 `true`.
    pub fn step(&mut self, delta: isize) -> bool {
        let (Some(cur), Some(last)) = (self.current, self.entries.len().checked_sub(1)) else {
            return false;
        };
        let target = cur.saturating_add_signed(delta).min(last);
        self.current = Some(target);
        target != cur
    }

    /// 처음으로(선택이 없었으면 첫 항목을 고른다). 움직였으면 `true`.
    pub fn first(&mut self) -> bool {
        if self.current.is_none() && !self.entries.is_empty() {
            self.current = Some(0);
            return true;
        }
        self.step(isize::MIN)
    }

    /// 끝으로. 움직였으면 `true`.
    pub fn last(&mut self) -> bool {
        self.step(isize::MAX)
    }

    /// 현재 항목을 목록에서 빼고 다음(없으면 이전)을 현재로 삼는다. 새 현재 항목을 돌려준다.
    pub fn remove_current(&mut self) -> Option<&Entry> {
        let i = self.current.filter(|&i| i < self.entries.len())?;
        self.entries.remove(i);
        self.current = match self.entries.len() {
            0 => None,
            n => Some(i.min(n - 1)),
        };
        self.current()
    }

    /// 항목 `old`를 `new`로 바꾼다(이름 바꾸기). 정렬을 다시 하고 현재 위치는 항목을 따라간다(`old`가 현재였으면 `new`).
    /// 목록에 `old`가 없으면 `false`.
    pub fn rename_entry(&mut self, old: &SourceId, new: Entry) -> bool {
        let Some(i) = self.index_of(old) else {
            return false;
        };
        let keep = self.current().map(|e| {
            if &e.id == old {
                new.id.clone()
            } else {
                e.id.clone()
            }
        });
        if let Some(slot) = self.entries.get_mut(i) {
            *slot = new;
        }
        self.resort(keep);
        true
    }

    /// 항목 하나를 빼되 현재 항목은 그대로 둔다(현재를 뺀 것이면 `remove_current`를 쓴다). 뺐으면 `true`.
    pub fn remove_id(&mut self, id: &SourceId) -> bool {
        let Some(i) = self.index_of(id) else {
            return false;
        };
        let keep = self.current().map(|e| e.id.clone()).filter(|c| c != id);
        self.entries.remove(i);
        self.current = keep.and_then(|k| self.index_of(&k));
        true
    }

    /// 파일의 지문을 새것으로(디코드 때 읽은 값).
    pub fn update_stamp(&mut self, id: &SourceId, stamp: FileStamp) {
        if let Some(e) = self.entries.iter_mut().find(|e| &e.id == id) {
            e.stamp = stamp;
        }
    }
}

#[cfg(test)]
mod rescan_tests;
#[cfg(test)]
mod tests;
