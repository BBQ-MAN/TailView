//! `Viewer`의 폴더 단위 동작(M6a, D-83): 다음/이전 폴더·압축, 다시 훑기(감시) 병합, 읽는 중 상태. 파일 시스템을 직접 읽지
//! 않는다: 형제 찾기·스캔은 UI가 작업 스레드에서 하고(`Effect::FindSibling`, `ScanTask`) 결과를 이 메서드들에 넘긴다.

use super::Viewer;
use crate::collection::{Collection, Entry, FolderCollection, SiblingKind, Sort};
use crate::command::Effect;
use crate::error::{ErrorKind, ViewerError};
use crate::list::RescanReport;
use crate::notice::Notice;
use crate::source::SourceId;
use crate::watch::WatchTarget;
use std::path::{Path, PathBuf};

/// 다시 훑기 병합의 결과: UI가 할 일과 바뀐 내용(썸네일·메타 캐시를 버릴 소스 목록 등).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RescanOutcome {
    pub effects: Vec<Effect>,
    pub report: RescanReport,
}

impl Viewer {
    /// 폴더를 읽는 중인가(`Some(지금까지 찾은 수)`). 끝나거나 실패하면 `None`.
    pub fn scanning(&self) -> Option<usize> {
        self.scanning
    }

    /// 기본 정렬(설정의 값). "폴더 이동 시 정렬 유지"를 끈 경우 다음 폴더는 이 정렬로 열린다.
    pub fn set_default_sort(&mut self, sort: Sort) {
        self.default_sort = sort;
    }

    /// 지켜볼 대상: 폴더에서 온 목록은 그 폴더(와 하위 폴더 포함 옵션), 압축 안이면 압축 파일 자체. 그 밖은 `None`.
    pub fn watch_target(&self) -> Option<WatchTarget> {
        if let Some((dir, recursive)) = &self.scan_root {
            return Some(WatchTarget::Folder {
                dir: dir.clone(),
                recursive: *recursive,
            });
        }
        self.archive_path().map(|path| WatchTarget::File {
            path: path.to_path_buf(),
            known: None,
        })
    }

    /// 지금 목록·소스가 속한 압축 파일(없으면 `None`).
    fn archive_path(&self) -> Option<&Path> {
        let from_source = self.source.as_ref().and_then(crate::watch::archive_of);
        from_source.or_else(|| {
            self.list
                .entries()
                .first()
                .and_then(|e| crate::watch::archive_of(&e.id))
        })
    }

    /// 다음·이전 폴더(압축 안이면 압축 파일) 찾기를 UI에 부탁한다.
    pub(super) fn folder_step(&mut self, forward: bool) -> Vec<Effect> {
        let (from, kind) = match self.source.as_ref() {
            Some(SourceId::File { path }) => {
                let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
                (
                    dir.unwrap_or(Path::new(".")).to_path_buf(),
                    SiblingKind::Folder,
                )
            }
            Some(SourceId::ArchiveEntry { archive, .. }) => (archive.clone(), SiblingKind::Archive),
            _ => return Vec::new(),
        };
        vec![Effect::FindSibling {
            from,
            forward,
            kind,
        }]
    }

    /// 형제 찾기가 끝났다. 찾았으면 열게 하고, 끝이면 알린다. 취소는 조용히 넘긴다.
    pub fn on_sibling(
        &mut self,
        kind: SiblingKind,
        result: Result<Option<PathBuf>, ViewerError>,
    ) -> Vec<Effect> {
        match result {
            Ok(Some(path)) => {
                // 새 폴더는 새 목록으로 열리므로 지금 정렬을 이어받을지 기본값으로 돌아갈지 여기서 정한다.
                if !self.options.keep_sort {
                    self.list.set_sort(self.default_sort);
                }
                vec![Effect::OpenPath(path)]
            }
            Ok(None) => {
                self.notice = Some(match kind {
                    SiblingKind::Folder => Notice::NoMoreFolders,
                    SiblingKind::Archive => Notice::NoMoreArchives,
                });
                Vec::new()
            }
            Err(e) if e.kind == ErrorKind::Cancelled => Vec::new(),
            Err(e) => {
                self.notice = Some(Notice::ScanFailed(e.kind));
                Vec::new()
            }
        }
    }

    /// 스캔이 진행 중이다. 요청한 폴더(와 재귀 여부)의 것일 때만 받는다. `first`(첫 N개)가 있으면 지금 목록에 반영해
    /// 이웃으로 넘길 수 있게 한다(현재 파일은 유지). 끝은 `on_scan`이 처리한다.
    pub fn on_scan_progress(
        &mut self,
        dir: &Path,
        recursive: bool,
        found: usize,
        first: Option<&[Entry]>,
    ) -> Vec<Effect> {
        let matches = self
            .scan_root
            .as_ref()
            .is_some_and(|(d, r)| d == dir && *r == recursive);
        if !matches || self.scanning.is_none() {
            return Vec::new();
        }
        self.scanning = Some(found);
        let Some(entries) = first else {
            return Vec::new();
        };
        let keep = self.current_entry();
        let entries: Vec<Entry> = entries
            .iter()
            .filter(|e| e.path().is_none_or(|p| !self.deleted.contains_key(p)))
            .cloned()
            .collect();
        let entries = self.grouped(entries);
        self.list.replace(entries, keep);
        self.lone = false;
        self.refresh_focus();
        self.sync_partner();
        self.webtoon_refresh();
        vec![Effect::DemandChanged]
    }

    /// 스캔이 실패했다(읽을 수 없는 폴더). 취소는 새 스캔이 이어받으므로 표시를 지우지 않는다.
    pub fn on_scan_failed(&mut self, error: &ViewerError) {
        if error.kind == ErrorKind::Cancelled {
            return;
        }
        self.scanning = None;
        self.notice = Some(Notice::ScanFailed(error.kind));
    }

    /// 감시가 "다시 훑기"를 알려 와서 읽은 폴더 결과를 증분 병합한다. 요청한 폴더(와 재귀 여부)가 아니면 무시한다.
    pub fn on_rescan_folder(&mut self, scan: &FolderCollection) -> RescanOutcome {
        self.on_rescan_folder_started_at(scan, 0)
    }

    /// `on_rescan_folder`에, 이 훑기를 시작했을 때의 `delete_epoch`를 더한 것. 그 뒤에 지운 파일은 낡은 목록에 들어 있을
    /// 수 있어 걸러 내고, 그 전에 지운 파일(휴지통에서 되돌렸을 수 있다)은 이 훑기를 믿어 되살리고 지운 기록을 걷는다.
    pub fn on_rescan_folder_started_at(
        &mut self,
        scan: &FolderCollection,
        started_epoch: u64,
    ) -> RescanOutcome {
        let asked = self.scan_root.as_ref();
        if asked.is_none_or(|(dir, rec)| dir != scan.dir() || *rec != scan.recursive()) {
            return RescanOutcome::default();
        }
        let entries = scan
            .entries()
            .iter()
            .filter(|e| {
                e.path().is_none_or(|p| {
                    self.deleted
                        .get(p)
                        .is_none_or(|epoch| *epoch <= started_epoch)
                })
            })
            .cloned()
            .collect();
        self.deleted.retain(|_, epoch| *epoch > started_epoch);
        self.on_rescan_entries(entries, scan.truncated() || scan.incomplete())
    }

    /// 지금까지 삭제를 확인한 횟수(훑기를 시작할 때 적어 두었다가 `on_rescan_folder_started_at`에 넘긴다).
    pub fn delete_epoch(&self) -> u64 {
        self.delete_epoch
    }

    /// 새로 읽은 항목들(폴더 스캔 또는 다시 연 압축 목록)을 지금 목록 위에 증분 병합한다.
    /// - 새 파일은 정렬 위치에 들어가고 사라진 파일은 빠진다(`truncated`면 빠진 것으로 보지 않는다).
    /// - 보던 파일은 유지한다. 사라졌으면 이웃으로 옮기고 알린다(이웃이 없으면 닫는다).
    /// - 지문이 바뀐 파일은 디코드 캐시·웹툰 기록·재생을 버리고, 보던 파일이면 새 세대로 다시 디코드한다.
    pub fn on_rescan_entries(&mut self, entries: Vec<Entry>, truncated: bool) -> RescanOutcome {
        let entries = self.grouped(entries);
        let report = self.list.apply_rescan(entries, truncated);
        if !report.is_noop() {
            self.fm.list_rev += 1;
        }
        if report.is_noop() {
            return RescanOutcome {
                effects: Vec::new(),
                report,
            };
        }
        let mut current_changed = false;
        for id in &report.changed {
            self.cache.remove_source(id);
            self.rejected.remove(id);
            self.dims.remove(id);
            self.drop_anim(id);
            self.webtoon_forget_source(id);
            if self.source.as_ref() == Some(id) {
                current_changed = true;
            }
        }
        let mut effects = if report.current_removed {
            if self.list.current().is_some() {
                self.show_current()
            } else {
                self.close()
            }
        } else {
            if current_changed {
                self.reload_current_after_change();
            }
            self.lone = false;
            self.refresh_focus();
            self.sync_partner();
            self.webtoon_refresh();
            vec![Effect::DemandChanged]
        };
        if !effects.contains(&Effect::DemandChanged) {
            effects.push(Effect::DemandChanged);
        }
        self.notice = if report.current_removed {
            Some(Notice::CurrentFileRemoved)
        } else if (report.added > 0 || report.removed > 0) && self.notice.is_none() {
            Some(Notice::FolderUpdated {
                added: report.added,
                removed: report.removed,
            })
        } else {
            self.notice
        };
        RescanOutcome { effects, report }
    }

    /// 보던 파일의 내용이 바뀌었다: 그림을 내려놓고 새 세대로 다시 디코드하게 한다.
    fn reload_current_after_change(&mut self) {
        self.current_stamp = self
            .source
            .as_ref()
            .and_then(|id| self.list.stamp_of(id).cloned());
        self.image = None;
        self.screen_img = None;
        self.full_img = None;
        self.full_denied = false;
        self.error = None;
        self.loading = true;
        self.open_generation += 1;
        self.rejected.clear();
        self.demand_dirty = true;
    }
}
