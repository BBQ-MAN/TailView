//! 다시 훑기 병합(M6, #A7): 새로 읽은 목록을 현재 목록 위에 증분으로 합친다. 새 파일은 정렬 위치에 들어가고, 사라진
//! 파일은 빠지고, 지문이 바뀐 파일은 지문만 새것이 된다. 현재 파일은 유지되며 사라졌으면 이웃으로 옮긴다.

use super::FileList;
use crate::collection::{Entry, sort_entries};
use crate::source::SourceId;
use std::collections::{HashMap, HashSet};

/// 병합 결과.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RescanReport {
    pub added: usize,
    pub removed: usize,
    /// 지문이 바뀐 파일(디코드·썸네일·메타 캐시를 버려야 한다).
    pub changed: Vec<SourceId>,
    /// 지금 보던 파일이 사라져 이웃으로 옮겼다(이웃도 없으면 목록이 비었다).
    pub current_removed: bool,
    /// 목록 상한 때문에 새 파일 일부를 담지 못했다.
    pub truncated: bool,
}

impl RescanReport {
    /// 아무것도 달라지지 않았는가.
    pub fn is_noop(&self) -> bool {
        self.added == 0 && self.removed == 0 && self.changed.is_empty() && !self.current_removed
    }
}

impl FileList {
    /// `scanned`(새로 읽은 항목들)를 합친다. `truncated`(훑기가 상한에서 멈췄다)이면 목록에 없는 파일을 "사라졌다"고
    /// 보지 않는다(못 읽었을 뿐일 수 있다). 바뀐 것이 없으면 정렬도 하지 않는다. 같은 `SourceId`가 여럿이면 처음 것만 쓴다.
    pub fn apply_rescan(&mut self, scanned: Vec<Entry>, truncated: bool) -> RescanReport {
        let mut report = RescanReport::default();
        let mut fresh: HashMap<SourceId, Entry> = HashMap::with_capacity(scanned.len());
        for e in scanned {
            fresh.entry(e.id.clone()).or_insert(e);
        }
        let gone: HashSet<SourceId> = if truncated {
            HashSet::new()
        } else {
            self.entries
                .iter()
                .filter(|e| !fresh.contains_key(&e.id))
                .map(|e| e.id.clone())
                .collect()
        };
        let current_id = self.current().map(|e| e.id.clone());
        report.current_removed = current_id.as_ref().is_some_and(|c| gone.contains(c));
        // 현재가 사라졌다면 옛 목록에서 가장 가까운 살아남은 이웃(다음 먼저, 없으면 이전).
        let neighbour = match (self.current, report.current_removed) {
            (Some(cur), true) => {
                let alive = |e: &&Entry| !gone.contains(&e.id);
                self.entries
                    .iter()
                    .skip(cur + 1)
                    .find(alive)
                    .or_else(|| self.entries.iter().take(cur).rev().find(alive))
                    .map(|e| e.id.clone())
            }
            _ => None,
        };
        // 지문이 바뀐 것은 자리에서 고친다(정렬 키가 날짜·크기일 수 있어 아래에서 다시 정렬한다).
        for e in &mut self.entries {
            if let Some(f) = fresh.get(&e.id)
                && f.stamp != e.stamp
            {
                e.stamp = f.stamp.clone();
                report.changed.push(e.id.clone());
            }
        }
        let known: HashSet<&SourceId> = self.entries.iter().map(|e| &e.id).collect();
        let mut added: Vec<Entry> = fresh
            .values()
            .filter(|e| !known.contains(&e.id))
            .cloned()
            .collect();
        report.removed = gone.len();
        let room = self
            .limit
            .saturating_sub(self.entries.len().saturating_sub(gone.len()));
        if added.len() > room {
            report.truncated = true;
            // 어느 것을 남길지가 해시 순서에 달리지 않게 정렬 순서의 앞에서부터 남긴다.
            sort_entries(&mut added, self.sort);
            added.truncate(room);
        }
        report.added = added.len();
        if report.added == 0 && report.removed == 0 && report.changed.is_empty() {
            return report;
        }
        self.entries.retain(|e| !gone.contains(&e.id));
        self.entries.extend(added);
        let keep = if report.current_removed {
            neighbour
        } else {
            current_id
        };
        self.resort(keep);
        report
    }
}
