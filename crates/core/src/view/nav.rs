//! `Viewer`의 폴더 탐색·프리페치 요구·삭제·놓기·전체 화면. 상태는 `view/mod.rs`의 `Viewer`가 갖고, 여기는 그 위의 동작이다.

use super::Viewer;
use crate::archive::relabel_entries;
use crate::cache::{CacheKey, Reservation};
use crate::collection::{Collection, Entry, FolderCollection, Sort, SortKey};
use crate::command::Effect;
use crate::delete::{ConfirmDelete, DeleteTarget};
use crate::error::{ErrorKind, ViewerError};
use crate::i18n::{Lang, MsgKey, text, tr};
use crate::list::FileList;
use crate::notice::Notice;
use crate::pixels::{DecodedImage, Level};
use crate::service::{Demand, DemandItem, Priority};
use crate::source::{FileStamp, SourceId};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// "10장 단위" 이동 폭.
pub(super) const TEN: isize = 10;
/// 프리페치 창: (현재 기준 위치, 우선순위). 현재 → 다음 → 이전 → 그다음 순서로 요구한다.
const WINDOW: [(isize, Priority); 4] = [
    (0, Priority::Visible),
    (1, Priority::Next),
    (-1, Priority::Prev),
    (2, Priority::Other),
];
/// 압축 안 이미지에서만 더하는 창: 두 칸 앞(현재 ±2개).
const ARCHIVE_EXTRA: [(isize, Priority); 1] = [(-2, Priority::Other)];
/// 캐시 항목에 거리를 매기는 범위(창보다 조금 넓다).
const FOCUS: RangeInclusive<isize> = -2..=3;
/// 창보다 이만큼(논리 픽셀) 넘쳐야 넘친 것으로 본다(부동소수 오차 방지).
const OVERFLOW_EPS: f32 = 0.5;

/// 현재에서 `delta`장 떨어진 것의 캐시 거리. 앞쪽(다음)이 뒤쪽(이전)보다 가깝다: 0, 1, 2, 3(앞 2), …
fn distance(delta: isize) -> u32 {
    let n = u32::try_from(delta.unsigned_abs()).unwrap_or(u32::MAX / 2);
    match delta.signum() {
        0 => 0,
        1 => n.saturating_mul(2).saturating_sub(1),
        _ => n.saturating_mul(2),
    }
}

impl Viewer {
    /// 정렬된 탐색 목록.
    pub fn list(&self) -> &FileList {
        &self.list
    }
    /// 잠깐 알릴 일(삭제 취소·실패 등).
    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }
    /// 떠 있는 삭제 확인(없으면 `None`).
    pub fn pending_delete(&self) -> Option<&ConfirmDelete> {
        self.pending_delete.as_ref()
    }
    /// 전체 화면 상태.
    pub fn fullscreen(&self) -> &crate::fullscreen::Fullscreen {
        &self.fullscreen
    }
    /// 지금 보는 것이 압축 안의 이미지인가.
    pub fn in_archive(&self) -> bool {
        matches!(self.source, Some(SourceId::ArchiveEntry { .. }))
    }
    /// 하위 폴더 포함 옵션.
    pub fn includes_subfolders(&self) -> bool {
        self.recursive
    }
    /// 목록이 폴더에서 온 것인가(끌어 놓은 묶음이 아니다).
    pub fn has_folder(&self) -> bool {
        self.scan_root.is_some()
    }
    /// 다음 사진이 있는가.
    pub fn has_next(&self) -> bool {
        if self.webtoon_active() {
            return self.webtoon_can_step(true);
        }
        if self.spread_active() {
            return self.spread_has_next();
        }
        self.list.entry_at_offset(1).is_some()
    }
    /// 이전 사진이 있는가.
    pub fn has_prev(&self) -> bool {
        if self.webtoon_active() {
            return self.webtoon_can_step(false);
        }
        if self.spread_active() {
            return self.spread_has_prev();
        }
        self.list.entry_at_offset(-1).is_some()
    }
    /// 지금 파일을 휴지통으로 보낼 수 있는가(휴지통 구현이 있고 일반 파일이며 확인이 떠 있지 않다).
    pub fn can_delete(&self) -> bool {
        self.trasher.is_some()
            && self.pending_delete.is_none()
            && !self.fileop_running()
            && matches!(self.source, Some(SourceId::File { .. }))
    }
    /// 캐시에 든 항목 수.
    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }
    /// 지금 파일의 표시 이름(NFC). 제목줄·상태 표시용.
    pub fn display_name(&self) -> Option<String> {
        let entry = self.current_entry()?;
        Some(entry.display_name)
    }
    /// 화면 아래에 보일 한 줄: 파일 이름, "3 / 120", 정렬 방식. 목록이 아직 없으면 이름만. 파일이 없으면 `None`.
    pub fn status_line(&self, lang: Lang) -> Option<String> {
        let mut line = self.list_status_line(lang)?;
        for extra in [
            self.animation_text(lang),
            self.slideshow_text(lang),
            self.scanning
                .map(|n| tr(lang, MsgKey::Scanning, &[("count", &n.to_string())])),
            // D-83(D-72 결정): 웹툰에서 현재 장이 아닌 장의 열기 실패는 상태 줄에 개수로 알린다.
            Some(self.webtoon_failed_pages())
                .filter(|n| *n > 0)
                .map(|n| tr(lang, MsgKey::WebFailedPages, &[("count", &n.to_string())])),
        ]
        .into_iter()
        .flatten()
        {
            line = format!("{line}   {extra}");
        }
        Some(line)
    }

    fn list_status_line(&self, lang: Lang) -> Option<String> {
        let name = self.display_name()?;
        let Some(position) = self.position_text() else {
            return Some(name);
        };
        let sort = self.list.sort();
        let key = match sort.key {
            SortKey::Name => MsgKey::SortLabelName,
            SortKey::Date => MsgKey::SortLabelDate,
            SortKey::Size => MsgKey::SortLabelSize,
            SortKey::FileManager => MsgKey::SortLabelFileManager,
        };
        let order = if sort.descending {
            MsgKey::SortDescending
        } else {
            MsgKey::SortAscending
        };
        Some(tr(
            lang,
            MsgKey::StatusLine,
            &[
                ("name", &name),
                ("position", &position),
                ("sort", text(lang, key)),
                ("order", text(lang, order)),
            ],
        ))
    }
    /// UI가 알릴 일을 올린다(파일 관리자·새 창 실행 실패, 폴더 읽기 실패).
    pub fn set_notice(&mut self, notice: Notice) {
        self.notice = Some(notice);
    }
    /// 방향키로 가로로 밀 수 있는가: 이미지가 창보다 넓게 보일 때만(아니면 방향키는 이전·다음이다).
    pub fn pannable_x(&self) -> bool {
        self.geometry()
            .is_some_and(|(_, shown)| shown.x - self.viewport().size.x > OVERFLOW_EPS)
    }
    /// 방향키로 세로로 밀 수 있는가.
    pub fn pannable_y(&self) -> bool {
        if self.webtoon_active() {
            return self.webtoon_can_scroll(true) || self.webtoon_can_scroll(false);
        }
        self.geometry()
            .is_some_and(|(_, shown)| shown.y - self.viewport().size.y > OVERFLOW_EPS)
    }

    /// 화면에 올린 텍스처의 바이트를 예산(`Kind::Gpu`)에 잡는다. 돌려받은 예약을 텍스처와 같은 수명으로 쥔다.
    /// 모자라면 현재가 아닌 먼 캐시 항목부터 내보내고, 그래도 안 되면 메모리 부족 오류.
    pub fn reserve_gpu(&mut self, bytes: u64) -> Result<Reservation, ViewerError> {
        self.cache.reserve_gpu(bytes)
    }

    /// 매 프레임 부른다. 전체 화면에서 움직임 없이 지났으면 커서를 숨겨야 하므로 `true`.
    pub fn update_cursor(&mut self, now: Instant, pointer_moved: bool) -> bool {
        self.fullscreen.update(now, pointer_moved)
    }
    /// 커서를 숨기기까지 남은 시간(다시 그릴 때를 정하는 데 쓴다).
    pub fn time_until_cursor_hide(&self, now: Instant) -> Option<Duration> {
        self.fullscreen.time_until_hide(now)
    }

    /// 미리 디코드할 이웃 창: (현재 기준 위치, 우선순위). 두 쪽 보기는 쌍 단위 창이고, `refresh_focus`가 같은 창을 쓴다.
    fn prefetch_window(&self) -> Vec<(isize, Priority)> {
        if self.webtoon_active() && self.list.current().is_some() {
            return self.webtoon_window_offsets();
        }
        if self.spread_active() && self.list.current().is_some() {
            return self.spread_window();
        }
        // 압축 안 이웃은 풀어야 하는 비용이 있어 현재 ±2개·선언 크기 합계 256 MiB까지만 미리 푼다(threat-model M4).
        let in_archive = matches!(self.source, Some(SourceId::ArchiveEntry { .. }));
        let extra: &[(isize, Priority)] = if in_archive { &ARCHIVE_EXTRA } else { &[] };
        WINDOW.iter().chain(extra).copied().collect()
    }

    /// 디코드 서비스에 알릴 요구: 현재 → 다음 → 이전 → 그다음(`Level::Screen`). 이미 보여 주는 것과 캐시에 있는
    /// 것은 빼서 서비스가 끝난 것으로 기억하지 않게 한다(캐시가 내보낸 뒤 다시 요구할 수 있다).
    pub fn demand(&self, screen_max_side: u32) -> Demand {
        let mut items = Vec::new();
        let mut archive_bytes = 0u64;
        for (delta, priority) in self.prefetch_window() {
            let source = if delta == 0 {
                // 아무것도 없을 때, 또는 원본을 보다 배율을 낮춰 축소본을 놓은 뒤 다시 필요할 때.
                self.source.clone().filter(|_| {
                    self.error.is_none()
                        && (self.image.is_none()
                            || (self.screen_img.is_none() && !self.needs_full_detail()))
                })
            } else {
                self.list
                    .entry_at_offset(delta)
                    .filter(|e| !self.cache.contains(&Self::key_of(e)))
                    .filter(|e| {
                        if !matches!(e.id, SourceId::ArchiveEntry { .. }) {
                            return true;
                        }
                        let total = archive_bytes.saturating_add(e.stamp.len);
                        // 보이는 짝(두 쪽 보기)은 상한과 상관없이 요구한다(현재 쪽처럼).
                        let fits = priority == Priority::Visible
                            || total <= crate::archive::PREFETCH_MAX_BYTES;
                        if fits {
                            archive_bytes = total;
                        }
                        fits
                    })
                    .map(|e| e.id.clone())
            };
            if let Some(source) = source {
                items.push(DemandItem {
                    source,
                    level: Level::Screen,
                    priority,
                });
            }
        }
        // 100% 이상 확대: 현재 이미지의 원본 크기(`Full`)만 따로 요구한다(이웃은 안 한다).
        if self.error.is_none()
            && !self.full_denied
            && self.full_img.is_none()
            && self.needs_full_detail()
            && let Some(source) = self.source.clone()
        {
            items.push(DemandItem {
                source,
                level: Level::Full,
                priority: Priority::Visible,
            });
        }
        Demand {
            items,
            // 웹툰은 폭에 맞춘 긴 세로 이미지라 창 크기 기준 한도로는 흐려진다: 보이는 장 높이로 정한다(D-62).
            screen_max_side: if self.webtoon_active() {
                self.webtoon_screen_max_side()
            } else {
                screen_max_side
            },
            generation: self.open_generation,
        }
    }

    pub(super) fn key_of(entry: &Entry) -> CacheKey {
        CacheKey {
            source: entry.id.clone(),
            stamp: entry.stamp.clone(),
            level: Level::Screen,
        }
    }

    /// 지금 파일의 항목(목록에 있으면 그 항목, 아니면 경로와 알려진 지문으로 만든다).
    pub(super) fn current_entry(&self) -> Option<Entry> {
        if let Some(e) = self.list.current() {
            return Some(e.clone());
        }
        let SourceId::File { path } = self.source.as_ref()? else {
            return None;
        };
        let stamp = self.current_stamp.clone().unwrap_or(FileStamp {
            len: 0,
            mtime: None,
        });
        Some(Entry::file(path.clone(), stamp))
    }

    fn distance_of(&self, source: &SourceId) -> u32 {
        if self.source.as_ref() == Some(source) {
            0
        } else {
            self.list.offset_of(source).map_or(u32::MAX, distance)
        }
    }

    /// 목록이나 위치가 바뀌었다: 웹툰이면 앵커를 현재 파일에 맞추고 거리를 다시 매긴다.
    pub(super) fn refresh_focus(&mut self) {
        if self.webtoon_active() {
            self.webtoon_follow_current();
        }
        self.refresh_distances();
    }

    /// 위치가 바뀌었다: 캐시 항목의 거리를 다시 매기고, 창 밖이 된 거절 기록은 버린다.
    pub(super) fn refresh_distances(&mut self) {
        // 요구하는 창은 거리를 매기는 범위 안에 있어야 한다(밖이면 방금 미리 푼 쪽이 가장 먼저 쫓겨난다).
        let offsets: Vec<isize> = FOCUS
            .chain(self.prefetch_window().into_iter().map(|(d, _)| d))
            .collect();
        let near: Vec<(SourceId, u32)> = offsets
            .into_iter()
            .filter_map(|d| {
                self.list
                    .entry_at_offset(d)
                    .map(|e| (e.id.clone(), distance(d)))
            })
            .collect();
        let current = self.source.clone();
        self.cache.set_distances(|s| {
            if Some(s) == current.as_ref() {
                0
            } else {
                near.iter()
                    .find(|(id, _)| id == s)
                    .map_or(u32::MAX, |(_, d)| *d)
            }
        });
        self.rejected
            .retain(|s| Some(s) == current.as_ref() || near.iter().any(|(id, _)| id == s));
    }

    /// 디코드 결과를 받는다: 지문을 알면 캐시에 넣고(거절되면 기록), 현재 소스면 보여 준다.
    pub(super) fn accept(
        &mut self,
        source: &SourceId,
        stamp: Option<FileStamp>,
        level: Level,
        image: Arc<DecodedImage>,
    ) {
        let is_current = self.source.as_ref() == Some(source);
        if level == Level::Screen || is_current {
            self.record_dim(source, &image);
        }
        // 원본 요청이 상한 때문에 축소본으로 내려왔다: 원본은 못 연다(캐시에도 넣지 않는다).
        if level == Level::Full && image.level != Level::Full {
            if is_current {
                self.full_denied = true;
            }
            return;
        }
        if let Some(s) = &stamp {
            // 디코드 때 읽은 지문이 가장 새것이다: 목록의 것을 고쳐 캐시 키가 어긋나지 않게 한다.
            self.list.update_stamp(source, s.clone());
            if is_current {
                self.current_stamp = Some(s.clone());
            }
        }
        let mut cached = true;
        let known = stamp.or_else(|| {
            if is_current {
                self.current_stamp.clone()
            } else {
                self.list.stamp_of(source).cloned()
            }
        });
        if let Some(stamp) = known {
            let key = CacheKey {
                source: source.clone(),
                stamp,
                level,
            };
            let d = self.distance_of(source);
            if self.cache.insert_at(key, Arc::clone(&image), d).is_err() {
                cached = false;
                // 원본 크기 실패는 방문 때 다시 시킬 일이 아니다(배율을 올릴 때만 다시 요구한다).
                if level == Level::Screen {
                    self.rejected.insert(source.clone());
                }
            }
        }
        if self.spread_active() && level == Level::Screen {
            self.partner_arrived(source, &image);
        }
        if is_current {
            self.take_current(level, Arc::clone(&image), cached);
            self.error = None;
            self.loading = false;
        }
        // 도착한 크기가 지금 쌍을 바꿀 수 있다(짝이 펼침면으로 밝혀지면 리드만 보인다).
        if self.spread_active() {
            self.sync_partner();
        }
        if self.webtoon_active() {
            self.webtoon_arrived(source, level, &image, cached);
        }
    }

    /// 폴더 스캔이 끝났다. 요청한 폴더(와 재귀 여부)의 결과일 때만 받는다. 현재 파일은 목록에 없어도 넣는다.
    pub fn on_scan(&mut self, scan: &FolderCollection) -> Vec<Effect> {
        let asked = self.scan_root.as_ref();
        if asked.is_none_or(|(dir, rec)| dir != scan.dir() || *rec != scan.recursive()) {
            return Vec::new();
        }
        let keep = self.current_entry();
        let entries = scan
            .entries()
            .iter()
            .filter(|e| e.path().is_none_or(|p| !self.deleted.contains_key(p)))
            .cloned()
            .collect();
        let entries = self.grouped(entries);
        let capped = self.list.replace(entries, keep);
        self.fm.list_rev += 1;
        self.scanning = None;
        self.notice = (scan.truncated() || capped).then_some(Notice::ListTruncated);
        self.lone = false; // 이웃이 달라졌을 수 있다
        self.refresh_focus();
        self.sync_partner();
        self.webtoon_refresh();
        vec![Effect::DemandChanged]
    }

    pub(super) fn open(&mut self, path: PathBuf) -> Vec<Effect> {
        let id = SourceId::File { path: path.clone() };
        self.pending_delete = None;
        self.fm.rename = None; // 보던 파일이 바뀌면 이름 입력창은 닫는다(M-2)
        self.notice = None;
        self.state = self.fresh_state();
        self.source = Some(id.clone());
        self.forget_images();
        self.error = None;
        self.loading = true;
        self.open_generation += 1;
        self.current_stamp = None;
        self.cache.remove_source(&id);
        self.rejected.clear();
        self.webtoon_reset_pages();
        // 요구가 먼저(P2): 파일 디코드를 시작하게 하고 폴더 목록은 UI가 뒤에서 만든다.
        let mut effects = vec![Effect::DemandChanged];
        if self.list.select(&id) {
            self.current_stamp = self.list.current().map(|e| e.stamp.clone());
        } else {
            self.list = FileList::new(self.list.sort());
            self.random.reset();
            self.scanning = Some(0);
            let dir = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf();
            self.scan_root = Some((dir.clone(), self.recursive));
            // 새 스캔은 지금의 폴더를 읽으므로 삭제 기록이 필요 없다.
            self.deleted.clear();
            effects.push(Effect::ScanFolder {
                dir,
                recursive: self.recursive,
            });
        }
        self.random.visit(&id);
        self.refresh_focus();
        self.sync_partner();
        effects
    }

    pub(super) fn close(&mut self) -> Vec<Effect> {
        self.state = self.fresh_state();
        self.source = None;
        self.forget_images();
        self.error = None;
        self.loading = false;
        self.pending_delete = None;
        self.fm.rename = None;
        self.notice = None;
        self.current_stamp = None;
        self.rejected.clear();
        self.scan_root = None;
        self.scanning = None;
        self.random.reset();
        self.list = FileList::new(self.list.sort());
        self.dims.clear();
        self.web.probe_failed.clear();
        self.lone = false;
        self.cache = crate::cache::ImageCache::new(Arc::clone(&self.budget));
        self.webtoon_reset_pages();
        vec![Effect::DemandChanged]
    }

    /// 목록 위치를 `f`로 옮기고(움직였으면) 새 현재 파일을 보여 준다.
    pub(super) fn go(&mut self, f: impl FnOnce(&mut FileList) -> bool) -> Vec<Effect> {
        if !f(&mut self.list) {
            return Vec::new();
        }
        self.show_current()
    }

    /// 목록의 현재 항목을 보여 준다: 캐시에 있으면 바로, 없으면 "여는 중"으로 두고 디코드를 요구한다.
    pub(super) fn show_current(&mut self) -> Vec<Effect> {
        let Some(entry) = self.list.current().cloned() else {
            return Vec::new();
        };
        self.state = self.fresh_state();
        if self.source.as_ref() != Some(&entry.id) {
            self.fm.rename = None;
        }
        self.source = Some(entry.id.clone());
        self.error = None;
        self.notice = None;
        self.current_stamp = Some(entry.stamp.clone());
        self.lone = std::mem::take(&mut self.next_lone);
        self.forget_images();
        match self.cache.get(&Self::key_of(&entry)) {
            Some(image) => {
                self.screen_img = Some(Arc::clone(&image));
                self.image = Some(image);
                self.loading = false;
            }
            None => {
                self.loading = true;
                // 서비스는 이 소스를 끝난 것으로 아는데 우리에겐 없다: 새 세대로 다시 디코드시킨다.
                if self.rejected.remove(&entry.id) {
                    self.open_generation += 1;
                    self.rejected.clear();
                }
            }
        }
        self.webtoon_reset_pages();
        self.random.visit(&entry.id);
        self.refresh_focus();
        self.sync_partner();
        vec![Effect::DemandChanged]
    }

    fn resort(&mut self, sort: Sort) -> Vec<Effect> {
        self.list.set_sort(sort);
        self.lone = false; // 이웃이 달라진다
        self.refresh_focus();
        self.sync_partner();
        if self.list.is_empty() {
            Vec::new()
        } else {
            vec![Effect::DemandChanged]
        }
    }

    pub(super) fn sort_by(&mut self, key: SortKey) -> Vec<Effect> {
        self.resort(Sort {
            key,
            ..self.list.sort()
        })
    }

    pub(super) fn toggle_sort_order(&mut self) -> Vec<Effect> {
        let sort = self.list.sort();
        self.resort(Sort {
            descending: !sort.descending,
            ..sort
        })
    }

    /// 압축 안 이름의 문자 부호를 다음 것으로 바꾸고 목록의 표시 이름·정렬을 다시 만든다. 원 바이트·`SourceId`·캐시 키는
    /// 그대로라 디코드한 것은 버려지지 않고, 현재 항목도 그대로다.
    pub(super) fn cycle_name_encoding(&mut self) -> Vec<Effect> {
        if !self.in_archive() {
            return Vec::new();
        }
        let enc = self.options.name_encoding.next();
        self.options.name_encoding = enc;
        let entries = relabel_entries(self.list.entries(), enc);
        let keep = self
            .list
            .current()
            .and_then(|c| entries.iter().find(|e| e.id == c.id))
            .cloned();
        self.list.replace(entries, keep);
        self.notice = Some(Notice::NameEncoding(enc));
        self.refresh_focus();
        vec![Effect::DemandChanged]
    }

    /// 하위 폴더 포함을 켜고 끈다: 같은 폴더를 새 옵션으로 다시 스캔하게 한다(현재 파일은 유지).
    pub(super) fn toggle_subfolders(&mut self) -> Vec<Effect> {
        let Some((dir, _)) = self.scan_root.clone() else {
            return Vec::new();
        };
        self.recursive = !self.recursive;
        self.scan_root = Some((dir.clone(), self.recursive));
        self.deleted.clear();
        self.scanning = Some(self.list.len());
        vec![Effect::ScanFolder {
            dir,
            recursive: self.recursive,
        }]
    }

    /// 놓은 파일들. `append`(Shift)면 현재 목록에 더하고(중복 제거·정렬 유지), 아니면 새 목록으로 바꿔 첫 파일을 연다.
    /// 목록은 더 이상 폴더 하나가 아니므로 늦게 오는 폴더 스캔 결과는 받지 않는다.
    pub(super) fn drop_files(&mut self, entries: Vec<Entry>, append: bool) -> Vec<Effect> {
        if entries.is_empty() {
            return Vec::new();
        }
        self.pending_delete = None;
        self.fm.rename = None;
        self.scan_root = None;
        self.scanning = None;
        self.fm.list_rev += 1;
        if append {
            if self.list.is_empty()
                && let Some(open) = self.current_entry()
            {
                self.list.replace(Vec::new(), Some(open));
            }
            let capped = self.list.merge(entries);
            self.refresh_focus();
            if capped {
                self.notice = Some(Notice::ListTruncated);
            }
            return vec![Effect::DemandChanged];
        }
        // `entries_from_paths`가 상한에서 멈췄을 수도 있어 상한만큼 온 것도 잘림으로 본다.
        let capped = self.list.replace(entries, None) || self.list.len() >= self.list.limit();
        self.random.reset();
        self.dims.clear();
        self.web.probe_failed.clear();
        // 북마크로 연 압축은 북마크한 항목에서 시작한다(없으면 첫 항목).
        let hinted = self.fm.entry_hint.take().and_then(|name| {
            let id = self
                .list
                .entries()
                .iter()
                .find(|e| e.display_name == name)?
                .id
                .clone();
            self.list.select(&id).then_some(())
        });
        if hinted.is_none() {
            self.list.first();
        }
        self.open_generation += 1;
        self.rejected.clear();
        let effects = self.show_current();
        if capped {
            self.notice = Some(Notice::ListTruncated);
        }
        effects
    }

    /// 삭제 확인을 띄운다: 확인창 시점의 경로·크기·mtime으로 대상을 고정한다.
    pub(super) fn ask_delete(&mut self) {
        self.ask_delete_kind(false);
    }

    /// 휴지통(`permanent == false`) 또는 완전 삭제 확인을 띄운다. 묶음(RAW+JPG)이 켜져 있으면 숨은 짝도 같이 대상이 된다.
    pub(super) fn ask_delete_kind(&mut self, permanent: bool) {
        let allowed = if permanent {
            self.can_delete_permanent()
        } else {
            self.can_delete()
        };
        if !allowed {
            return;
        }
        let Some(SourceId::File { path }) = &self.source else {
            return;
        };
        match DeleteTarget::capture(path) {
            Ok(target) => {
                let extras = self.group_targets(path);
                self.fm.confirm_frames = 0;
                self.pending_delete = Some(ConfirmDelete {
                    permanent,
                    ..ConfirmDelete::trash(target, extras)
                });
            }
            Err(e) => self.notice = Some(Notice::DeleteFailed(e.kind)),
        }
    }

    /// 확인 후 실행: 같은 파일인지 다시 확인하고(다르면 취소) 휴지통으로 보낸다. 실패해도 영구 삭제하지 않는다.
    /// 휴지통이 없는 위치(`NoTrash`)면 완전 삭제 확인으로 바꿔 다시 묻는다(그 확인에서도 기본은 취소).
    pub(super) fn confirm_delete(&mut self) -> Vec<Effect> {
        let (Some(confirm), Some(trasher)) = (self.pending_delete.take(), self.trasher.clone())
        else {
            return Vec::new();
        };
        if confirm.permanent {
            self.pending_delete = Some(confirm); // 완전 삭제는 별도 명령으로만 확정한다
            return Vec::new();
        }
        if !confirm.target.is_unchanged() {
            self.notice = Some(Notice::DeleteChanged);
            return Vec::new();
        }
        if let Err(e) = trasher.trash(&confirm.target.path) {
            if e.kind == ErrorKind::NoTrash {
                self.notice = Some(Notice::TrashUnavailable);
                self.fm.confirm_frames = 0;
                self.pending_delete = Some(ConfirmDelete {
                    permanent: true,
                    no_trash: true,
                    ..confirm
                });
            } else {
                self.notice = Some(Notice::DeleteFailed(e.kind));
            }
            return Vec::new();
        }
        // 숨은 짝은 대표가 지워진 뒤에 같이 보낸다(바뀐 것은 건너뛴다).
        for extra in confirm.extras.iter().filter(|x| x.is_unchanged()) {
            if let Err(e) = trasher.trash(&extra.path) {
                self.notice = Some(Notice::DeleteFailed(e.kind));
            }
        }
        let target = confirm.target;
        self.file_gone(target.path, target.len, target.mtime)
    }

    /// 지금 파일 경로로 만든 효과(파일이 아니면 없음).
    pub(super) fn file_effect(&self, make: impl FnOnce(PathBuf) -> Effect) -> Vec<Effect> {
        match &self.source {
            Some(SourceId::File { path }) => vec![make(path.clone())],
            _ => Vec::new(),
        }
    }
}
