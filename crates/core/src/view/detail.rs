//! 100% 이상 확대할 때만 원본 크기(`Level::Full`)를 쓴다(D-40). 화면 맞춤 축소본(`Screen`)은 늘 있고, 확대하면 현재
//! 이미지의 `Full`을 따로 디코드해 바꿔 보여 준다. `Full`은 예산에서 가장 먼저 버려지며, 못 열면(메모리 부족·실패)
//! 오류 없이 축소본을 그대로 보여 준다. `Full`이 들어오면 축소본을 놓아 예산을 돌려주고, 배율이 100% 밑으로 내려가면
//! `Full`을 놓고 축소본을 다시 요구한다.

use super::Viewer;
use crate::pixels::{DecodedImage, Level};
use std::sync::Arc;

/// 이 배율(%) 이상이면 원본 해상도가 필요하다.
const FULL_FROM_PERCENT: f32 = 100.0;

impl Viewer {
    /// 지금 배율에서 원본 해상도가 필요한가: 100% 이상이고, 열린 것이 줄인 것이다(Full로 가는 중이거나 Full이다).
    pub fn needs_full_detail(&self) -> bool {
        let downscaled = |i: &DecodedImage| {
            i.level == Level::Screen && (i.width < i.source_width || i.height < i.source_height)
        };
        let shrunk = self.full_img.is_some() || self.screen_img.as_deref().is_some_and(downscaled);
        // 두 쪽 보기·웹툰은 축소본으로만 본다(원본 크기는 한 쪽 단위라 묶음에는 맞지 않는다: D-53).
        shrunk
            && !self.spread_active()
            && !self.webtoon_active()
            && self.zoom_percent() >= FULL_FROM_PERCENT - 0.01
    }

    /// 지금 보이는 것이 원본 크기 이미지인가.
    pub fn full_in_use(&self) -> bool {
        self.full_img.is_some() && self.image.as_ref().is_some_and(|i| i.level == Level::Full)
    }

    /// 원본 크기를 쓸 수 없다(GPU 예약 실패 등): 이 이미지는 축소본으로만 본다. 오류로 보이지 않는다.
    pub fn deny_full(&mut self) {
        self.full_denied = true;
        self.release_full();
        self.reselect();
        if self.screen_img.is_none() {
            // 축소본을 놓았으니 다시 디코드한다(`demand`가 요구한다).
            self.image = None;
            self.loading = true;
            self.demand_dirty = true;
        }
    }

    /// `Full`을 놓는다(캐시 항목도 버려 예산을 돌려준다).
    pub(super) fn release_full(&mut self) {
        self.full_img = None;
        if let (Some(src), Some(stamp)) = (self.source.clone(), self.current_stamp.clone()) {
            self.cache.remove(&crate::cache::CacheKey {
                source: src,
                stamp,
                level: Level::Full,
            });
        }
    }

    /// 보여 줄 이미지를 고른다(배율·도착한 것에 따라): 원본이 필요하고 있으면 `Full`, 아니면 `Screen`.
    pub(super) fn reselect(&mut self) {
        let need = self.needs_full_detail();
        match (self.full_img.clone(), need) {
            (Some(full), true) => self.image = Some(full),
            (Some(full), false) => {
                // 축소본이 있으면 되돌리고 `Full`을 놓는다. 없으면(놓았다) 다시 올 때까지 `Full`을 보여 준다.
                if let Some(screen) = self.screen_img.clone() {
                    self.image = Some(screen);
                    self.release_full();
                } else {
                    self.image = Some(full);
                }
            }
            (None, _) => {
                if let Some(screen) = self.screen_img.clone() {
                    self.image = Some(screen);
                }
            }
        }
        let want = self.needs_full_detail();
        if want != self.last_full_need {
            self.last_full_need = want;
            self.demand_dirty = true;
        }
    }

    /// 요구(`demand`)가 달라졌을 수 있다(배율이 100%를 넘나듦 등). 한 번 읽으면 꺼진다.
    pub fn take_demand_dirty(&mut self) -> bool {
        std::mem::take(&mut self.demand_dirty)
    }

    /// 현재 이미지 관련 복사본을 모두 놓는다(닫기·다른 파일 열기·이동).
    pub(super) fn forget_images(&mut self) {
        self.partner = None;
        self.anims.clear();
        self.image = None;
        self.screen_img = None;
        self.full_img = None;
        self.full_denied = false;
        self.last_full_need = false;
    }

    /// 도착한 현재 소스의 결과를 `screen_img`/`full_img` 중 알맞은 쪽에 둔다.
    pub(super) fn take_current(&mut self, level: Level, image: Arc<DecodedImage>, cached: bool) {
        if level == Level::Full {
            if !cached {
                // 예산에 못 잡은 원본은 쓰지 않는다(예산 밖 메모리가 된다).
                self.full_denied = true;
                return;
            }
            // 원본이 오면 축소본은 놓는다: 둘을 함께 두면 100 MP급에서 예산을 넘는다.
            if let (Some(src), Some(stamp)) = (self.source.clone(), self.current_stamp.clone()) {
                self.cache.remove(&crate::cache::CacheKey {
                    source: src,
                    stamp,
                    level: Level::Screen,
                });
            }
            self.screen_img = None;
            self.full_img = Some(image);
        } else {
            self.screen_img = Some(image);
        }
        self.reselect();
    }
}
