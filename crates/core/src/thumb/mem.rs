//! 썸네일 메모리 캐시: 바이트 상한 LRU. 지금 보이는 항목(`pinned`)은 화면 밖 항목을 모두 내보낸 뒤에야 내보낸다.
//! `MemoryBudget`의 `Cache` 몫(디코드 캐시·GPU와 공유)에는 잡지 않는다: 썸네일이 현재 이미지의 캐시를 밀어내면 안 되고
//! (P6 식에 썸네일 상한을 더해 따로 센다, D-83), 이 캐시 자체가 바이트 상한이다.

use super::Thumb;
use crate::source::{FileStamp, SourceId};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// 항목마다 더해 세는 고정 몫(맵 항목·`Arc`·키). 아주 작은 썸네일이 수만 개 쌓여 상한을 몰래 넘지 못하게 한다.
pub(super) const SLOT_OVERHEAD: u64 = 256;

fn cost(t: &Thumb) -> u64 {
    t.byte_size() + SLOT_OVERHEAD
}

struct Slot {
    stamp: FileStamp,
    thumb: Arc<Thumb>,
    used: u64,
    pinned: bool,
}

/// 소스별 썸네일 하나(지문이 다르면 낡은 것이라 없는 것으로 본다).
pub struct ThumbCache {
    cap: u64,
    bytes: u64,
    clock: u64,
    map: HashMap<SourceId, Slot>,
}

impl ThumbCache {
    /// 바이트 상한을 정해 만든다.
    pub fn new(cap: u64) -> Self {
        Self {
            cap,
            bytes: 0,
            clock: 0,
            map: HashMap::new(),
        }
    }

    /// 항목 수.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// 비었는가.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// 담긴 바이트(항목마다 `SLOT_OVERHEAD`를 더해 센다).
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// 바이트 상한.
    pub fn cap(&self) -> u64 {
        self.cap
    }

    /// 있는가(최근 사용은 건드리지 않는다).
    pub fn contains(&self, source: &SourceId, stamp: &FileStamp) -> bool {
        self.map.get(source).is_some_and(|s| &s.stamp == stamp)
    }

    /// 조회하고 최근 사용으로 올린다. 지문이 다르면 `None`.
    pub fn get(&mut self, source: &SourceId, stamp: &FileStamp) -> Option<Arc<Thumb>> {
        self.clock += 1;
        let slot = self.map.get_mut(source).filter(|s| &s.stamp == stamp)?;
        slot.used = self.clock;
        Some(Arc::clone(&slot.thumb))
    }

    /// 넣는다(같은 소스의 이전 것은 바꾼다). 상한을 넘으면 화면 밖 → 오래된 순으로 내보낸다. 한 장이 상한보다 크면
    /// 넣지 않고 `false`. `pinned`는 지금 보이는 항목이다.
    pub fn insert(
        &mut self,
        source: SourceId,
        stamp: FileStamp,
        thumb: Arc<Thumb>,
        pinned: bool,
    ) -> bool {
        let size = cost(&thumb);
        if size > self.cap {
            self.remove(&source);
            return false;
        }
        self.remove(&source);
        self.clock += 1;
        self.bytes += size;
        self.map.insert(
            source.clone(),
            Slot {
                stamp,
                thumb,
                used: self.clock,
                pinned,
            },
        );
        while self.bytes > self.cap {
            let victim = self
                .map
                .iter()
                .filter(|(k, _)| **k != source)
                .min_by_key(|(_, s)| (s.pinned, s.used))
                .map(|(k, s)| (k.clone(), s.pinned));
            match victim {
                // 보이지 않는 새 것이 보이는 것을 밀어내지는 않는다: 새 것을 버린다.
                Some((k, victim_pinned)) if pinned || !victim_pinned => self.remove(&k),
                _ => {
                    self.remove(&source);
                    return false;
                }
            }
        }
        true
    }

    /// 소스의 썸네일을 버린다.
    pub fn remove(&mut self, source: &SourceId) {
        if let Some(s) = self.map.remove(source) {
            self.bytes = self.bytes.saturating_sub(cost(&s.thumb));
        }
    }

    /// 지금 보이는 소스들만 `pinned`로 둔다(나머지는 해제).
    pub fn set_visible(&mut self, visible: &HashSet<SourceId>) {
        for (k, s) in &mut self.map {
            s.pinned = visible.contains(k);
        }
    }

    /// 모두 비운다.
    pub fn clear(&mut self) {
        self.map.clear();
        self.bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn id(n: u32) -> SourceId {
        SourceId::File {
            path: PathBuf::from(format!("/t/{n}.png")),
        }
    }
    fn stamp(len: u64) -> FileStamp {
        FileStamp { len, mtime: None }
    }
    /// `bytes` 바이트짜리 썸네일(4의 배수).
    fn thumb(bytes: usize) -> Arc<Thumb> {
        Arc::new(Thumb {
            width: 1,
            height: u32::try_from(bytes / 4).unwrap(),
            rgba: vec![0; bytes],
            source_width: 1,
            source_height: 1,
        })
    }

    #[test]
    fn evicts_the_least_recently_used_when_over_the_byte_cap() {
        let mut c = ThumbCache::new(2 * (40 + SLOT_OVERHEAD) + 20);
        for n in 0..4 {
            assert!(c.insert(id(n), stamp(1), thumb(40), true));
            c.set_visible(&HashSet::new()); // 아무것도 안 보인다
        }
        // 네 장은 두 장 몫을 넘어 앞의 둘이 나갔다(차례로 0, 1).
        assert_eq!((c.len(), c.bytes()), (2, 2 * (40 + SLOT_OVERHEAD)));
        assert!(!c.contains(&id(0), &stamp(1)) && !c.contains(&id(1), &stamp(1)));
        assert!(c.get(&id(2), &stamp(1)).is_some());
        // 2를 방금 썼으니 새 항목이 들어오면 3이 먼저 나간다.
        c.insert(id(9), stamp(1), thumb(40), true);
        assert!(c.contains(&id(2), &stamp(1)) && !c.contains(&id(3), &stamp(1)));
        assert!(c.bytes() <= c.cap());
    }

    #[test]
    fn every_slot_costs_a_fixed_overhead_so_many_tiny_thumbnails_cannot_exceed_the_cap_by_count() {
        let mut c = ThumbCache::new(10 * (4 + SLOT_OVERHEAD));
        for n in 0..100 {
            c.insert(id(n), stamp(1), thumb(4), false);
        }
        assert_eq!(c.len(), 10, "항목 수도 상한이 있다(맵·Arc 몫)");
        assert_eq!(c.bytes(), 10 * (4 + SLOT_OVERHEAD));
    }

    #[test]
    fn pinned_items_survive_until_everything_else_is_gone() {
        let mut c = ThumbCache::new(2 * (40 + SLOT_OVERHEAD));
        c.insert(id(1), stamp(1), thumb(40), true);
        c.insert(id(2), stamp(1), thumb(40), true);
        c.set_visible(&HashSet::from([id(1)]));
        c.insert(id(3), stamp(1), thumb(40), true); // 새 항목은 pinned, 2(안 보임)가 나간다
        assert!(c.contains(&id(1), &stamp(1)) && !c.contains(&id(2), &stamp(1)));
        c.set_visible(&HashSet::from([id(1), id(3)]));
        c.insert(id(4), stamp(1), thumb(40), true); // 둘 다 보이면 더 오래된 보이는 것이 나간다
        assert!(!c.contains(&id(1), &stamp(1)) && c.contains(&id(4), &stamp(1)));
        assert!(c.bytes() <= c.cap());
    }

    #[test]
    fn a_changed_stamp_is_a_miss_and_replacing_keeps_the_byte_count_right() {
        let mut c = ThumbCache::new(10_000);
        c.insert(id(1), stamp(1), thumb(40), true);
        assert!(c.get(&id(1), &stamp(2)).is_none());
        c.insert(id(1), stamp(2), thumb(100), true);
        assert_eq!((c.len(), c.bytes()), (1, 100 + SLOT_OVERHEAD));
        assert!(c.get(&id(1), &stamp(2)).is_some() && c.get(&id(1), &stamp(1)).is_none());
        c.remove(&id(1));
        assert_eq!((c.len(), c.bytes()), (0, 0));
        assert!(c.is_empty());
    }

    #[test]
    fn an_unpinned_newcomer_never_pushes_out_a_visible_item() {
        let mut c = ThumbCache::new(2 * (40 + SLOT_OVERHEAD));
        c.insert(id(1), stamp(1), thumb(40), true);
        c.insert(id(2), stamp(1), thumb(40), true);
        assert!(
            !c.insert(id(3), stamp(1), thumb(40), false),
            "자리가 없으면 새 것을 버린다"
        );
        assert!(c.contains(&id(1), &stamp(1)) && c.contains(&id(2), &stamp(1)));
        assert!(!c.contains(&id(3), &stamp(1)));
        assert_eq!(c.bytes(), 2 * (40 + SLOT_OVERHEAD));
    }

    #[test]
    fn one_item_bigger_than_the_cap_is_not_stored_and_drops_the_old_one() {
        let mut c = ThumbCache::new(50 + SLOT_OVERHEAD);
        c.insert(id(1), stamp(1), thumb(40), true);
        assert!(!c.insert(id(1), stamp(2), thumb(60), true));
        assert_eq!((c.len(), c.bytes()), (0, 0), "낡은 것을 남기지 않는다");
        c.insert(id(2), stamp(1), thumb(40), true);
        c.clear();
        assert_eq!((c.len(), c.bytes()), (0, 0));
    }
}
