//! 두 쪽 보기의 쪽 배치(D-53): 입력만으로 정해지는 순수 함수. 화면에 보이는 쪽(리드 + 짝), 다음·이전 쌍, 좌우 자리를
//! 낸다. `Viewer`가 상태(리드 쪽 번호)를 쥐고, 여기는 "그 번호에서 무엇이 보이는가"만 안다.
//!
//! 규칙(요약, 근거는 `docs/decisions.md` D-53):
//! - **리드 쪽이 기준점**이다. 보이는 쌍은 항상 리드부터 시작하므로, 이웃의 크기가 나중에 도착해도 현재 쌍의 시작은
//!   흔들리지 않는다. 바뀔 수 있는 것은 짝 하나뿐이다(짝이 가로로 긴 쪽으로 밝혀지면 리드 혼자 보인다).
//! - **혼자 서는 쪽**: 표지 따로(0번), 가로로 긴 쪽(펼침면, `is_wide`). 크기를 아직 모르는 쪽은 혼자 서는 쪽이 **아니다**
//!   (짝 자리를 미리 잡는다).
//! - 앞 쌍은 리드 바로 앞 쪽부터 거꾸로 짝을 짓는다(`prev_lead`). 그러면 앞으로 가기·뒤로 가기가 서로 되돌린다
//!   (`next_lead(prev_lead(p)) == p`).

/// 가로로 긴 쪽(펼침면)인가: 방향을 적용한 너비 > 높이. 정사각형은 아니다. 크기가 이상하면(0·NaN·무한) 아니다.
pub fn is_wide(width: f32, height: f32) -> bool {
    width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 && width > height
}

/// 배치 입력: 총 장수, 표지 따로, 장의 크기 조회(방향 적용 뒤 가로·세로, 아직 모르면 `None`).
#[derive(Clone, Copy)]
pub struct Pages<'a> {
    pub total: usize,
    pub cover_alone: bool,
    pub sizes: &'a dyn Fn(usize) -> Option<(f32, f32)>,
}

/// 화면에 함께 보이는 쪽(읽는 순서). `trail`은 `lead + 1`이다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spread {
    pub lead: usize,
    pub trail: Option<usize>,
}

impl Spread {
    /// 보이는 쪽 수(1 또는 2).
    pub fn pages(&self) -> usize {
        1 + usize::from(self.trail.is_some())
    }

    /// 좌우 자리: (왼쪽 쪽, 오른쪽 쪽). 혼자면 (그 쪽, 없음)이고 화면 가운데에 놓인다.
    /// 오른쪽→왼쪽(`rtl`)이면 리드가 오른쪽, 짝이 왼쪽이다.
    pub fn sides(&self, rtl: bool) -> (usize, Option<usize>) {
        match self.trail {
            None => (self.lead, None),
            Some(t) if rtl => (t, Some(self.lead)),
            Some(t) => (self.lead, Some(t)),
        }
    }
}

impl Pages<'_> {
    /// 혼자 서는 쪽인가(표지 따로의 0번, 가로로 긴 쪽). 크기를 모르면 아니다.
    fn solo(&self, i: usize) -> bool {
        (self.cover_alone && i == 0) || (self.sizes)(i).is_some_and(|(w, h)| is_wide(w, h))
    }

    /// 다른 쪽과 짝지을 수 있는 쪽인가.
    fn pairable(&self, i: usize) -> bool {
        i < self.total && !self.solo(i)
    }

    /// 리드 `lead`에서 보이는 쪽. `lone`이면 짝지을 수 있어도 혼자(앞 쌍으로 거슬러 와서 겹침을 피할 때).
    /// `lead`가 범위 밖이면 `None`.
    pub fn spread_at(&self, lead: usize, lone: bool) -> Option<Spread> {
        if lead >= self.total {
            return None;
        }
        let next = lead.checked_add(1)?;
        let paired = !lone && self.pairable(lead) && self.pairable(next);
        Some(Spread {
            lead,
            trail: paired.then_some(next),
        })
    }

    /// 다음 쌍의 리드. 마지막이면 `None`.
    pub fn next_lead(&self, lead: usize, lone: bool) -> Option<usize> {
        let next = lead.checked_add(self.spread_at(lead, lone)?.pages())?;
        (next < self.total).then_some(next)
    }

    /// 앞 쌍의 (리드, 혼자 보이기 표지). 처음이면 `None`. 리드 바로 앞 쪽부터 거꾸로 짝을 짓고, 앞 쪽이 짝지을 수
    /// 없어 혼자 서야 하는데 지금 쌍과는 짝지을 수 있으면 표지(`lone`)를 켠다(그렇지 않으면 현재 쪽과 겹쳐 보인다).
    pub fn prev_lead(&self, lead: usize) -> Option<(usize, bool)> {
        let q = lead.checked_sub(1).filter(|&q| q < self.total)?;
        if let Some(p) = q.checked_sub(1)
            && self.pairable(q)
            && self.pairable(p)
        {
            return Some((p, false));
        }
        Some((q, self.pairable(q) && self.pairable(lead)))
    }

    /// 한 장씩 밀기: 리드를 한 장 뒤(`forward`)나 앞으로. 끝이면 `None`.
    pub fn shift_lead(&self, lead: usize, forward: bool) -> Option<usize> {
        let to = if forward {
            lead.checked_add(1)?
        } else {
            lead.checked_sub(1)?
        };
        (to < self.total).then_some(to)
    }

    /// 점프(처음·끝·10장) 뒤 쌍의 짝 위상을 지킨 리드: `target` 이하에서 `reference`(현재 리드)와 홀짝이 같은 가장 큰 쪽.
    /// 표지 따로의 0번 리드는 홀수 쪽(1·3·5…)과 같은 위상으로 본다(1번이 첫 쌍의 리드).
    pub fn snap_lead(&self, target: usize, reference: usize) -> usize {
        let target = target.min(self.total.saturating_sub(1));
        if target == 0 {
            return 0;
        }
        let odd = if reference == 0 {
            self.cover_alone
        } else {
            reference % 2 == 1
        };
        if (target % 2 == 1) == odd {
            target
        } else {
            target - 1
        }
    }
}

#[cfg(test)]
mod tests;
