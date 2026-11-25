//! 메모리 예산과 디코드 캐시(architecture.md H4). 예산 하나가 캐시 버퍼·GPU 텍스처·진행 중 디코드를 함께 센다.

use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::pixels::{DecodedImage, Level};
use crate::source::{FileStamp, SourceId};
use std::cmp::Reverse;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const MIB: u64 = 1024 * 1024;

/// 예산에서 세는 용도. `Cache`와 `Gpu`는 캐시 상한을 나눠 쓰고, `Inflight`는 따로 센다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cache,
    Gpu,
    Inflight,
}

/// 예약 실패 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReserveError {
    /// 다른 예약이 풀려도 들어갈 수 없다.
    TooBig,
    /// 지금은 가득 찼지만 다른 예약이 풀리면 들어간다.
    Busy,
}

#[derive(Debug, Default)]
struct Counters {
    cache: u64,
    gpu: u64,
    inflight: u64,
}

/// 프로세스에 하나. 모든 창·워커가 `Arc`로 공유한다.
#[derive(Debug)]
pub struct MemoryBudget {
    cache_limit: u64,
    inflight_limit: u64,
    counters: Mutex<Counters>,
}

/// 예약분. 버리면 자동으로 돌려준다.
#[derive(Debug)]
pub struct Reservation {
    budget: Arc<MemoryBudget>,
    kind: Kind,
    bytes: u64,
}

impl Reservation {
    /// 예약한 바이트.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// 같은 용도로 `extra` 바이트를 더 잡는다(기다리지 않는다). 못 잡으면 이 예약은 그대로다:
    /// `Busy`면 다른 예약이 풀린 뒤 다시 해 볼 수 있고, `TooBig`이면 합이 한도를 넘어 영영 안 된다.
    pub fn grow(&mut self, extra: u64) -> Result<(), ReserveError> {
        self.budget.take(self.kind, extra, self.bytes)?;
        self.bytes += extra;
        Ok(())
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let mut c = self.budget.lock();
        let slot = match self.kind {
            Kind::Cache => &mut c.cache,
            Kind::Gpu => &mut c.gpu,
            Kind::Inflight => &mut c.inflight,
        };
        *slot = slot.saturating_sub(self.bytes);
    }
}

impl MemoryBudget {
    /// 캐시(+GPU) 상한과 진행 중 디코드 상한.
    pub fn new(cache_limit: u64, inflight_limit: u64) -> Arc<Self> {
        Arc::new(Self {
            cache_limit,
            inflight_limit,
            counters: Mutex::new(Counters::default()),
        })
    }

    /// 캐시 상한만 정한다(진행 중 디코드는 기본 512 MiB).
    pub fn with_cache_limit(cache_limit: u64) -> Arc<Self> {
        Self::new(cache_limit, 512 * MIB)
    }

    fn lock(&self) -> MutexGuard<'_, Counters> {
        self.counters.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 캐시(+GPU) 상한.
    pub fn cache_limit(&self) -> u64 {
        self.cache_limit
    }

    /// `Level::Full` 결과 한 장의 상한 = 캐시 상한의 3/4(D-40). 현재 이미지 하나만 Full로 둔다.
    pub fn max_full_bytes(&self) -> u64 {
        self.cache_limit / 4 * 3
    }

    /// 디코드 결과 한 장의 상한 = min(`limits`의 버퍼 상한, 캐시 상한/2).
    pub fn max_image_bytes(&self, limits: &Limits) -> u64 {
        limits.max_buffer_bytes().min(self.cache_limit / 2)
    }

    /// 이미 `held` 바이트를 쥔 호출자가 `bytes`를 더 잡는다. 합(`held + bytes`)이 한도를 넘으면 `TooBig`.
    fn take(&self, kind: Kind, bytes: u64, held: u64) -> Result<(), ReserveError> {
        let limit = if kind == Kind::Inflight {
            self.inflight_limit
        } else {
            self.cache_limit
        };
        if held.saturating_add(bytes) > limit {
            return Err(ReserveError::TooBig);
        }
        let mut c = self.lock();
        let used = if kind == Kind::Inflight {
            c.inflight
        } else {
            c.cache.saturating_add(c.gpu)
        };
        if used.saturating_add(bytes) > limit {
            return Err(ReserveError::Busy);
        }
        match kind {
            Kind::Cache => c.cache += bytes,
            Kind::Gpu => c.gpu += bytes,
            Kind::Inflight => c.inflight += bytes,
        }
        Ok(())
    }

    /// 바이트를 예약한다.
    pub fn try_reserve(
        self: &Arc<Self>,
        kind: Kind,
        bytes: u64,
    ) -> Result<Reservation, ReserveError> {
        self.take(kind, bytes, 0)?;
        Ok(Reservation {
            budget: Arc::clone(self),
            kind,
            bytes,
        })
    }

    /// 용도별 사용량.
    pub fn used(&self, kind: Kind) -> u64 {
        let c = self.lock();
        match kind {
            Kind::Cache => c.cache,
            Kind::Gpu => c.gpu,
            Kind::Inflight => c.inflight,
        }
    }

    /// 캐시·GPU가 더 쓸 수 있는 바이트(상한 - 캐시 - GPU).
    pub fn cache_free(&self) -> u64 {
        let c = self.lock();
        self.cache_limit
            .saturating_sub(c.cache.saturating_add(c.gpu))
    }

    /// 세 용도의 합(RSS 점검용).
    pub fn total_used(&self) -> u64 {
        let c = self.lock();
        c.cache + c.gpu + c.inflight
    }
}

/// 캐시 키: 파일이 바뀌면(`FileStamp`) 키가 바뀐다.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub source: SourceId,
    pub stamp: FileStamp,
    pub level: Level,
}

struct Entry {
    key: CacheKey,
    image: Arc<DecodedImage>,
    /// 현재 위치에서 얼마나 먼가(0 = 지금 보는 것). 클수록 먼저 내보낸다.
    distance: u32,
    reservation: Reservation,
}

/// 바이트 상한 캐시. 부족하면 `Full`을 먼저, 그다음 현재 위치에서 먼 것부터(같은 거리면 오래 안 쓴 것부터)
/// 내보낸다. 새 항목은 자기보다 가까운 항목을 밀어내지 못한다.
pub struct ImageCache {
    budget: Arc<MemoryBudget>,
    /// 앞쪽이 가장 오래 안 쓴 것.
    entries: Vec<Entry>,
}

impl std::fmt::Debug for ImageCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageCache")
            .field("entries", &self.entries.len())
            .finish()
    }
}

fn out_of_memory() -> ViewerError {
    ViewerError::new(ErrorKind::OutOfMemory, "cache budget")
}

impl ImageCache {
    /// 빈 캐시.
    pub fn new(budget: Arc<MemoryBudget>) -> Self {
        Self {
            budget,
            entries: Vec::new(),
        }
    }

    /// 항목 수.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 비었는가.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 있는가(최근 사용 순서는 건드리지 않는다).
    pub fn contains(&self, key: &CacheKey) -> bool {
        self.entries.iter().any(|e| &e.key == key)
    }

    /// 조회하고 최근 사용으로 올린다.
    pub fn get(&mut self, key: &CacheKey) -> Option<Arc<DecodedImage>> {
        let i = self.entries.iter().position(|e| &e.key == key)?;
        let e = self.entries.remove(i);
        let image = Arc::clone(&e.image);
        self.entries.push(e);
        Some(image)
    }

    /// 위치가 움직였다: 모든 항목의 거리를 다시 정한다.
    pub fn set_distances(&mut self, distance: impl Fn(&SourceId) -> u32) {
        for e in &mut self.entries {
            e.distance = distance(&e.key.source);
        }
    }

    /// 거리를 모르는(가장 먼) 항목으로 넣는다. 거리가 모두 같으면 LRU다.
    pub fn insert(&mut self, key: CacheKey, image: Arc<DecodedImage>) -> Result<(), ViewerError> {
        self.insert_at(key, image, u32::MAX)
    }

    /// 현재 위치에서 `distance`만큼 먼 항목으로 넣는다. 모자라면 `distance` 이상 먼 항목만 내보내고,
    /// 그래도 안 들어가면 아무것도 내보내지 않고 메모리 부족 오류.
    pub fn insert_at(
        &mut self,
        key: CacheKey,
        image: Arc<DecodedImage>,
        distance: u32,
    ) -> Result<(), ViewerError> {
        self.entries.retain(|e| e.key != key);
        let reservation = self.reserve(Kind::Cache, image.byte_size(), distance)?;
        self.entries.push(Entry {
            key,
            image,
            distance,
            reservation,
        });
        Ok(())
    }

    /// 화면에 올린 텍스처 바이트를 `Kind::Gpu`로 예산에 잡는다(UI가 텍스처와 같은 수명으로 쥔다). 모자라면
    /// 현재(거리 0)가 아닌 먼 항목부터 내보낸다. 그래도 안 되면 아무것도 내보내지 않고 메모리 부족 오류.
    pub fn reserve_gpu(&mut self, bytes: u64) -> Result<Reservation, ViewerError> {
        self.reserve(Kind::Gpu, bytes, 1)
    }

    /// 지금 보는 애니메이션이 풀어 둔 프레임·디코더 캔버스 바이트를 캐시 몫으로 잡는다(보는 동안 쥔다).
    /// 모자라면 현재가 아닌 먼 항목부터 내보내고, 그래도 안 되면 오류.
    pub fn reserve_extra(&mut self, bytes: u64) -> Result<Reservation, ViewerError> {
        self.reserve(Kind::Cache, bytes, 1)
    }

    /// `bytes`를 예약한다. `victims_from` 이상 먼 항목만 내보낼 수 있다.
    fn reserve(
        &mut self,
        kind: Kind,
        bytes: u64,
        victims_from: u32,
    ) -> Result<Reservation, ViewerError> {
        let evictable: u64 = self
            .entries
            .iter()
            .filter(|e| e.distance >= victims_from)
            .map(|e| e.reservation.bytes())
            .sum();
        if bytes > self.budget.cache_free().saturating_add(evictable) {
            return Err(out_of_memory());
        }
        loop {
            match self.budget.try_reserve(kind, bytes) {
                Ok(r) => return Ok(r),
                Err(ReserveError::TooBig) => return Err(out_of_memory()),
                Err(ReserveError::Busy) => {
                    // `Full`이 먼저, 그다음 먼 것, 같으면 오래된 것(앞쪽).
                    let victim = self
                        .entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| e.distance >= victims_from)
                        .min_by_key(|(i, e)| {
                            (Reverse((e.key.level == Level::Full, e.distance)), *i)
                        })
                        .map(|(i, _)| i);
                    match victim {
                        Some(i) => {
                            self.entries.remove(i);
                        }
                        None => return Err(out_of_memory()),
                    }
                }
            }
        }
    }

    /// 항목의 현재 거리(시험용: 거리를 다시 매겼는지 본다).
    #[cfg(test)]
    pub(crate) fn distance_of(&self, key: &CacheKey) -> Option<u32> {
        self.entries
            .iter()
            .find(|e| &e.key == key)
            .map(|e| e.distance)
    }

    /// 항목 하나를 버린다(예산을 돌려준다).
    pub fn remove(&mut self, key: &CacheKey) {
        self.entries.retain(|e| &e.key != key);
    }

    /// 소스의 모든 항목을 버린다.
    pub fn remove_source(&mut self, source: &SourceId) {
        self.entries.retain(|e| &e.key.source != source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orientation::Orientation;
    use crate::pixels::{ColorInfo, Frames, PixelBuffer, PixelFormat};

    fn img(bytes: usize, level: Level) -> Arc<DecodedImage> {
        Arc::new(DecodedImage {
            frames: Frames::Still(PixelBuffer {
                format: PixelFormat::Rgba8,
                width: 1,
                height: 1,
                bytes: vec![0; bytes],
            }),
            width: 1,
            height: 1,
            source_width: 1,
            source_height: 1,
            color: ColorInfo::default(),
            orientation: Orientation::Normal,
            level,
        })
    }

    fn key(name: &str, level: Level) -> CacheKey {
        CacheKey {
            source: SourceId::File { path: name.into() },
            stamp: FileStamp {
                len: 1,
                mtime: None,
            },
            level,
        }
    }

    #[test]
    fn reservations_count_per_kind_and_release_on_drop() {
        let b = MemoryBudget::new(100, 50);
        let r1 = b.try_reserve(Kind::Cache, 60).unwrap();
        let r2 = b.try_reserve(Kind::Gpu, 40).unwrap();
        assert_eq!(
            b.try_reserve(Kind::Cache, 1).unwrap_err(),
            ReserveError::Busy
        );
        let inflight = b.try_reserve(Kind::Inflight, 50).unwrap();
        assert_eq!(b.total_used(), 150);
        assert_eq!(
            b.try_reserve(Kind::Inflight, 1).unwrap_err(),
            ReserveError::Busy
        );
        drop(r1);
        assert_eq!(
            (
                b.used(Kind::Cache),
                b.used(Kind::Gpu),
                b.used(Kind::Inflight)
            ),
            (0, 40, 50)
        );
        assert!(b.try_reserve(Kind::Cache, 60).is_ok());
        drop((r2, inflight));
    }

    #[test]
    fn grow_adds_to_one_reservation_and_fails_without_changing_it() {
        let b = MemoryBudget::new(100, 100);
        let mut r = b.try_reserve(Kind::Inflight, 40).unwrap();
        r.grow(30).unwrap();
        assert_eq!((r.bytes(), b.used(Kind::Inflight)), (70, 70));
        // 다른 예약이 있어 지금은 못 늘림(Busy): 기존 예약은 그대로.
        let other = b.try_reserve(Kind::Inflight, 20).unwrap();
        assert_eq!(r.grow(20).unwrap_err(), ReserveError::Busy);
        assert_eq!((r.bytes(), b.used(Kind::Inflight)), (70, 90));
        // 혼자여도 합이 한도를 넘으면 TooBig.
        drop(other);
        assert_eq!(r.grow(31).unwrap_err(), ReserveError::TooBig);
        assert_eq!(b.used(Kind::Inflight), 70);
        drop(r);
        assert_eq!(b.used(Kind::Inflight), 0, "늘린 만큼도 함께 돌려준다");
        let mut c = b.try_reserve(Kind::Cache, 10).unwrap();
        assert_eq!(c.grow(u64::MAX).unwrap_err(), ReserveError::TooBig);
    }

    #[test]
    fn too_big_is_distinguished_from_busy() {
        let b = MemoryBudget::new(100, 50);
        assert_eq!(
            b.try_reserve(Kind::Cache, 101).unwrap_err(),
            ReserveError::TooBig
        );
        assert_eq!(
            b.try_reserve(Kind::Inflight, 51).unwrap_err(),
            ReserveError::TooBig
        );
        assert_eq!(
            b.try_reserve(Kind::Inflight, u64::MAX).unwrap_err(),
            ReserveError::TooBig
        );
    }

    #[test]
    fn per_image_cap_is_min_of_limit_and_half_the_cache() {
        let l = Limits::default();
        assert_eq!(
            MemoryBudget::with_cache_limit(512 * MIB).max_image_bytes(&l),
            256 * MIB
        );
        assert_eq!(
            MemoryBudget::with_cache_limit(128 * MIB).max_image_bytes(&l),
            64 * MIB
        );
        assert_eq!(
            MemoryBudget::with_cache_limit(4096 * MIB).max_image_bytes(&l),
            256 * MIB
        );
    }

    #[test]
    fn cache_hits_by_key_and_misses_when_the_file_stamp_changes() {
        let b = MemoryBudget::new(1000, 1000);
        let mut c = ImageCache::new(Arc::clone(&b));
        c.insert(key("a", Level::Screen), img(100, Level::Screen))
            .unwrap();
        assert!(c.get(&key("a", Level::Screen)).is_some());
        assert!(c.get(&key("a", Level::Full)).is_none());
        let mut changed = key("a", Level::Screen);
        changed.stamp.len = 2;
        assert!(c.get(&changed).is_none());
        assert_eq!(b.used(Kind::Cache), 100);
    }

    #[test]
    fn evicts_least_recently_used_when_over_budget() {
        let b = MemoryBudget::new(250, 1000);
        let mut c = ImageCache::new(Arc::clone(&b));
        c.insert(key("a", Level::Screen), img(100, Level::Screen))
            .unwrap();
        c.insert(key("b", Level::Screen), img(100, Level::Screen))
            .unwrap();
        assert!(c.get(&key("a", Level::Screen)).is_some()); // a가 최근
        c.insert(key("c", Level::Screen), img(100, Level::Screen))
            .unwrap();
        assert!(c.get(&key("b", Level::Screen)).is_none());
        assert!(
            c.get(&key("a", Level::Screen)).is_some() && c.get(&key("c", Level::Screen)).is_some()
        );
        assert_eq!(b.used(Kind::Cache), 200);
    }

    #[test]
    fn full_level_entries_are_evicted_before_screen_ones() {
        let b = MemoryBudget::new(250, 1000);
        let mut c = ImageCache::new(b);
        c.insert(key("old", Level::Screen), img(100, Level::Screen))
            .unwrap();
        c.insert(key("big", Level::Full), img(100, Level::Full))
            .unwrap();
        c.insert(key("new", Level::Screen), img(100, Level::Screen))
            .unwrap();
        assert!(c.get(&key("big", Level::Full)).is_none());
        assert!(c.get(&key("old", Level::Screen)).is_some());
    }

    #[test]
    fn an_image_that_cannot_fit_is_an_out_of_memory_error_and_leaves_the_cache_intact() {
        let b = MemoryBudget::new(100, 1000);
        let mut c = ImageCache::new(Arc::clone(&b));
        c.insert(key("a", Level::Screen), img(60, Level::Screen))
            .unwrap();
        let e = c
            .insert(key("huge", Level::Screen), img(101, Level::Screen))
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::OutOfMemory);
        assert!(c.get(&key("a", Level::Screen)).is_some());
        // GPU가 예산을 쥐고 있어 비워도 안 들어가면 오류이고, 쓸데없이 내보내지도 않는다.
        let _gpu = b.try_reserve(Kind::Gpu, 40).unwrap();
        assert!(
            c.insert(key("b", Level::Screen), img(60, Level::Screen))
                .is_ok()
        );
        assert_eq!(c.len(), 1, "a를 내보내고 b가 들어감");
        assert_eq!(
            c.insert(key("c", Level::Screen), img(70, Level::Screen))
                .unwrap_err()
                .kind,
            ErrorKind::OutOfMemory
        );
        assert!(
            c.get(&key("b", Level::Screen)).is_some(),
            "실패해도 기존 항목은 그대로"
        );
    }

    fn at(c: &mut ImageCache, name: &str, bytes: usize, distance: u32) -> Result<(), ViewerError> {
        c.insert_at(
            key(name, Level::Screen),
            img(bytes, Level::Screen),
            distance,
        )
    }

    fn has(c: &mut ImageCache, name: &str) -> bool {
        c.get(&key(name, Level::Screen)).is_some()
    }

    #[test]
    fn eviction_takes_the_farthest_entry_first_and_keeps_current_and_next() {
        let b = MemoryBudget::new(300, 1000);
        let mut c = ImageCache::new(Arc::clone(&b));
        at(&mut c, "far", 100, 5).unwrap();
        at(&mut c, "cur", 100, 0).unwrap();
        at(&mut c, "next", 100, 1).unwrap();
        // 가장 오래된 것은 "far"지만 LRU가 아니라 거리로 고른다: "cur"을 먼저 넣었어도 가장 먼 것이 나간다.
        at(&mut c, "prev", 100, 2).unwrap();
        assert!(!has(&mut c, "far"));
        assert!(has(&mut c, "cur") && has(&mut c, "next") && has(&mut c, "prev"));
        at(&mut c, "after", 100, 3).unwrap_err();
        assert_eq!(c.len(), 3, "더 먼 것이 가까운 것을 밀어내지 못한다");
        assert_eq!(b.used(Kind::Cache), 300);
    }

    #[test]
    fn among_evictable_entries_the_farthest_goes_first_even_when_it_is_not_the_oldest() {
        let mut c = ImageCache::new(MemoryBudget::new(300, 1000));
        at(&mut c, "old", 100, 5).unwrap(); // 가장 오래됨
        at(&mut c, "far", 100, 9).unwrap(); // 가장 멂
        at(&mut c, "mid", 100, 3).unwrap();
        at(&mut c, "new", 100, 1).unwrap();
        assert!(!has(&mut c, "far") && has(&mut c, "old") && has(&mut c, "mid"));
        at(&mut c, "newer", 100, 2).unwrap();
        assert!(!has(&mut c, "old"), "다음으로 먼 것");
    }

    #[test]
    fn an_entry_never_evicts_nearer_entries_and_equal_distance_falls_back_to_lru() {
        let b = MemoryBudget::new(200, 1000);
        let mut c = ImageCache::new(b);
        at(&mut c, "cur", 100, 0).unwrap();
        at(&mut c, "next", 100, 1).unwrap();
        assert!(at(&mut c, "far", 100, 9).is_err());
        assert!(has(&mut c, "cur") && has(&mut c, "next"));
        // 같은 거리면 오래 안 쓴 것부터.
        let mut c = ImageCache::new(MemoryBudget::new(200, 1000));
        at(&mut c, "x", 100, 4).unwrap();
        at(&mut c, "y", 100, 4).unwrap();
        assert!(has(&mut c, "x")); // x를 최근으로
        at(&mut c, "z", 100, 4).unwrap();
        assert!(!has(&mut c, "y") && has(&mut c, "x") && has(&mut c, "z"));
    }

    #[test]
    fn set_distances_re_ranks_entries_when_the_position_moves() {
        let b = MemoryBudget::new(200, 1000);
        let mut c = ImageCache::new(b);
        at(&mut c, "a", 100, 0).unwrap();
        at(&mut c, "b", 100, 1).unwrap();
        // 한 장 넘어가서 b가 현재, a가 이전이 되었다.
        c.set_distances(|s| match s {
            SourceId::File { path } if path.to_str() == Some("b") => 0,
            SourceId::File { path } if path.to_str() == Some("a") => 2,
            _ => u32::MAX,
        });
        at(&mut c, "n", 100, 1).unwrap();
        assert!(!has(&mut c, "a") && has(&mut c, "b") && has(&mut c, "n"));
    }

    #[test]
    fn contains_does_not_touch_the_lru_order() {
        let mut c = ImageCache::new(MemoryBudget::new(200, 1000));
        c.insert(key("a", Level::Screen), img(100, Level::Screen))
            .unwrap();
        c.insert(key("b", Level::Screen), img(100, Level::Screen))
            .unwrap();
        assert!(c.contains(&key("a", Level::Screen)) && !c.contains(&key("z", Level::Screen)));
        c.insert(key("c", Level::Screen), img(100, Level::Screen))
            .unwrap();
        assert!(!has(&mut c, "a"), "contains로 a가 최근이 되지 않았다");
    }

    #[test]
    fn gpu_bytes_are_counted_in_the_budget_and_released_on_drop() {
        let b = MemoryBudget::new(300, 1000);
        let mut c = ImageCache::new(Arc::clone(&b));
        at(&mut c, "cur", 100, 0).unwrap();
        at(&mut c, "next", 100, 1).unwrap();
        let lease = c.reserve_gpu(80).unwrap();
        assert_eq!((b.used(Kind::Gpu), b.used(Kind::Cache)), (80, 200));
        assert_eq!(lease.bytes(), 80);
        // 모자라면 먼 것부터 내보내되 현재(거리 0)는 지킨다: 200 + 80 + 100 > 300.
        let second = c.reserve_gpu(100).unwrap();
        assert!(!has(&mut c, "next") && has(&mut c, "cur"));
        assert_eq!((b.used(Kind::Gpu), b.used(Kind::Cache)), (180, 100));
        drop((lease, second));
        assert_eq!(b.used(Kind::Gpu), 0, "텍스처를 놓으면 돌려준다");
    }

    #[test]
    fn a_gpu_reservation_that_cannot_fit_fails_without_evicting_anything() {
        let b = MemoryBudget::new(300, 1000);
        let mut c = ImageCache::new(Arc::clone(&b));
        at(&mut c, "cur", 200, 0).unwrap();
        at(&mut c, "next", 50, 1).unwrap();
        assert_eq!(c.reserve_gpu(200).unwrap_err().kind, ErrorKind::OutOfMemory);
        assert_eq!(
            c.len(),
            2,
            "현재를 지키느라 못 들어가는 경우 이웃도 헛되이 비우지 않는다"
        );
        assert_eq!(b.used(Kind::Gpu), 0);
        assert_eq!(
            c.reserve_gpu(u64::MAX).unwrap_err().kind,
            ErrorKind::OutOfMemory
        );
    }

    #[test]
    fn reinserting_a_key_replaces_without_double_counting_and_remove_source_frees() {
        let b = MemoryBudget::new(1000, 1000);
        let mut c = ImageCache::new(Arc::clone(&b));
        c.insert(key("a", Level::Screen), img(100, Level::Screen))
            .unwrap();
        c.insert(key("a", Level::Screen), img(150, Level::Screen))
            .unwrap();
        assert_eq!((c.len(), b.used(Kind::Cache)), (1, 150));
        c.remove_source(&SourceId::File { path: "a".into() });
        assert_eq!((c.len(), b.used(Kind::Cache)), (0, 0));
    }
}
