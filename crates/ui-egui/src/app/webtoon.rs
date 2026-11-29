//! 웹툰 모드의 프레임 연동(D-61·D-62): 변경 감지 시계, 크기 조회 스레드 연결. 배치·스크롤·요구는 코어 `Viewer`가 하고,
//! 여기는 시계를 돌리고 결과를 코어에 넘기고 화면을 다시 그리게 예약만 한다.

use super::ViewerApp;
use eframe::egui;
use std::time::{Duration, Instant};

/// 한 번에 크기 조회를 부탁할 장 수(현재 장에서 가까운 순).
const PROBE_BATCH: usize = 64;
/// 다시 그리기 예약의 하한(시계가 이미 지났을 때 바쁜 루프가 되지 않게).
const MIN_REPAINT: Duration = Duration::from_millis(16);

impl ViewerApp {
    /// 웹툰이면 매 프레임: 보이는 장의 파일 변경을 1초마다 확인하고, 가까운 장의 크기 조회를 부탁하고, 도착한 크기를
    /// 코어에 넘긴다.
    pub(super) fn drive_webtoon(&mut self, ctx: &egui::Context, now: Instant) {
        if !self.viewer.webtoon_active() {
            // 웹툰을 끈 뒤에는 남은 조회 대기열을 비운다(D-83, L-1). 비어 있으면 값싸다.
            self.probe.set_wanted(Vec::new());
            return;
        }
        if self.viewer.tick_webtoon(now) {
            ctx.request_repaint();
        }
        if let Some(due) = self.viewer.webtoon_check_due(now) {
            ctx.request_repaint_after(due.saturating_duration_since(now).max(MIN_REPAINT));
        }
        self.probe.set_wanted(self.viewer.probe_wanted(PROBE_BATCH));
        self.viewer.on_probed_batch(&self.probe.poll());
    }
}
