//! 무작위 이동(#B3, D-83): 한 바퀴에 모든 장을 한 번씩(섞은 가방에서 뽑고, 비면 다시 섞는다), "이전"은 직전에 본 것으로
//! 되돌아가는 히스토리(상한 1,000). 시드를 넣을 수 있는 xorshift64* RNG(외부 크레이트 없음). 손으로 옮긴 것도 히스토리에
//! 들어가고(`visit`), 되짚은 뒤의 "다음"은 기록을 따라 앞으로 간 다음에야 새로 뽑는다(브라우저 앞으로 가기와 같다).

use super::Viewer;
use crate::command::Effect;
use crate::source::SourceId;

/// 히스토리 길이 상한.
pub const RANDOM_HISTORY_MAX: usize = 1000;

/// xorshift64* 난수. 시험이 시드를 고정한다.
#[derive(Clone, Debug)]
pub(super) struct XorShift(u64);

impl XorShift {
    pub(super) fn new(seed: u64) -> Self {
        // 0은 고정점이라 피한다(splitmix 상수로 섞는다).
        let s = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        Self(if s == 0 { 0x2545_F491_4F6C_DD1D } else { s })
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// `0..n`(n ≥ 1). 모듈로 편향은 n이 작아(≤ 20만) 무시할 만하다.
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % (n.max(1) as u64)).unwrap_or(0)
    }
}

/// 기본 시드: 시계(나노초)와 프로세스 번호. 시험은 `set_random_seed`로 고정한다.
fn default_seed() -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    t ^ (u64::from(std::process::id()) << 32)
}

#[derive(Debug)]
pub(super) struct RandomNav {
    rng: XorShift,
    /// 이번 바퀴에 아직 안 본 장들(뒤에서 뽑는다).
    bag: Vec<SourceId>,
    /// 본 순서. `pos`가 지금 위치다(되짚으면 뒤에 앞쪽 기록이 남는다).
    history: Vec<SourceId>,
    pos: usize,
}

impl Default for RandomNav {
    fn default() -> Self {
        Self {
            rng: XorShift::new(default_seed()),
            bag: Vec::new(),
            history: Vec::new(),
            pos: 0,
        }
    }
}

impl RandomNav {
    pub(super) fn set_seed(&mut self, seed: u64) {
        self.rng = XorShift::new(seed);
        self.bag.clear();
    }

    /// 새 목록: 가방과 기록을 비운다(난수 상태는 이어 간다).
    pub(super) fn reset(&mut self) {
        self.bag.clear();
        self.history.clear();
        self.pos = 0;
    }

    pub(super) fn history_len(&self) -> usize {
        self.history.len()
    }

    /// 기록 끝에 새 장을 더하고 상한을 지킨다.
    fn push(&mut self, id: SourceId) {
        self.history.push(id);
        if self.history.len() > RANDOM_HISTORY_MAX {
            self.history.remove(0);
        }
        self.pos = self.history.len().saturating_sub(1);
    }

    /// 어떤 이동이든 새 장을 보여 줄 때 부른다. 이미 기록의 현재 자리(`random_step`이 먼저 옮겨 둔다)면 그대로 둔다.
    pub(super) fn visit(&mut self, id: &SourceId) {
        self.bag.retain(|b| b != id);
        if self.history.get(self.pos) == Some(id) {
            return;
        }
        // 되짚은 뒤에 새 곳으로 갔다: 앞쪽 기록은 버린다.
        if !self.history.is_empty() {
            self.history.truncate(self.pos + 1);
        }
        self.push(id.clone());
    }

    /// 가방을 다시 채워 섞는다: `all`에서 `current`를 뺀 모든 장(Fisher–Yates).
    fn refill(&mut self, all: &[SourceId], current: &SourceId) {
        self.bag = all.iter().filter(|i| *i != current).cloned().collect();
        for i in (1..self.bag.len()).rev() {
            let j = self.rng.below(i + 1);
            self.bag.swap(i, j);
        }
    }
}

impl Viewer {
    /// 무작위 난수 시드를 정한다(시험·재현).
    pub fn set_random_seed(&mut self, seed: u64) {
        self.random.set_seed(seed);
    }

    /// 무작위 이동 히스토리의 길이(상한 `RANDOM_HISTORY_MAX`).
    pub fn random_history_len(&self) -> usize {
        self.random.history_len()
    }

    fn in_list(&self, id: &SourceId) -> bool {
        self.list.index_of(id).is_some()
    }

    /// 무작위 다음(`forward`)·이전. 목록이 한 장 이하면 아무 일도 하지 않는다.
    pub(super) fn random_step(&mut self, forward: bool) -> Vec<Effect> {
        let Some(current) = self.list.current().map(|e| e.id.clone()) else {
            return Vec::new();
        };
        if self.list.len() < 2 {
            return Vec::new();
        }
        // 처음 쓸 때: 지금 보는 장이 기록의 시작이다.
        self.random.visit(&current);
        let target = if forward {
            self.random_forward(&current)
        } else {
            self.random_back()
        };
        let Some(index) = target.and_then(|id| self.list.index_of(&id)) else {
            return Vec::new();
        };
        if self.spread_active() {
            return self.spread_jump(index);
        }
        self.list.set_index(index);
        self.show_current()
    }

    fn random_forward(&mut self, current: &SourceId) -> Option<SourceId> {
        // 되짚었다면 기록을 따라 앞으로(목록에서 사라진 것은 건너뛴다).
        while self.random.pos + 1 < self.random.history.len() {
            let next = self.random.history.get(self.random.pos + 1)?.clone();
            if self.in_list(&next) {
                self.random.pos += 1;
                return Some(next);
            }
            self.random.history.remove(self.random.pos + 1);
        }
        // 새로 뽑는다: 가방이 비면 새 바퀴.
        for _ in 0..2 {
            while let Some(id) = self.random.bag.pop() {
                if &id != current && self.in_list(&id) {
                    self.random.push(id.clone());
                    return Some(id);
                }
            }
            let all: Vec<SourceId> = self.list.entries().iter().map(|e| e.id.clone()).collect();
            self.random.refill(&all, current);
        }
        None
    }

    fn random_back(&mut self) -> Option<SourceId> {
        while self.random.pos > 0 {
            let prev = self.random.history.get(self.random.pos - 1)?.clone();
            if self.in_list(&prev) {
                self.random.pos -= 1;
                return Some(prev);
            }
            self.random.history.remove(self.random.pos - 1);
            self.random.pos -= 1;
        }
        None
    }
}
