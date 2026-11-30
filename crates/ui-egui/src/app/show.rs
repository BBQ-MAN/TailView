//! 슬라이드쇼·키오스크의 화면 연결(M14). 타이머 규칙·명령 허용 목록은 코어(`slideshow`, `Viewer`)에 있고, 여기는 시계를 넘기고
//! (프레임마다 `slideshow_tick`) 진행 막대·일시정지 표시를 그리고, 화면 보호기 막기·종료 키 길게 누르기·빈 폴더 재시도를 맡는다.

use super::ViewerApp;
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tailview_core::convert::KeepAwake;
use tailview_core::slideshow::Run;
use tailview_core::slideshow::kiosk::{HoldKey, Retry};
use tailview_core::{Command, MsgKey, text};

/// 진행 막대를 그릴 때 다시 그리는 최소 주기: 초당 10번이면 막대가 충분히 부드럽고(CPU는 50 ms의 절반) 전력을 아낀다.
const BAR_REPAINT: Duration = Duration::from_millis(100);
/// 진행 막대 두께(논리 픽셀).
const BAR_HEIGHT: f32 = 3.0;
/// 진행 막대를 다시 그리는 주기: 막대가 1픽셀(물리) 자라는 시간(`간격 / 화면 폭`)과 `BAR_REPAINT` 중 큰 쪽. 긴 간격에서는 그리는 횟수가 더 줄어든다.
pub(super) fn bar_period(interval: Duration, width_px: f32) -> Duration {
    let one_pixel = interval.as_secs_f32() / width_px.max(1.0);
    // 유한한 값으로 깎아 `from_secs_f32`가 패닉하지 않게 한다(NaN은 `max`가 `BAR_REPAINT` 쪽을 고른다).
    BAR_REPAINT.max(Duration::from_secs_f32(one_pixel.clamp(0.0, 60.0)))
}

/// 일시정지 표시 판의 한 변.
const PAUSE_SIZE: f32 = 36.0;

/// 키오스크 실행 상태(세션 한정). 키오스크인지 아닌지는 여기가 아니라 코어(`Viewer::kiosk_active`)가 정한다.
#[derive(Default)]
pub(super) struct KioskState {
    /// 다시 열 곳(명령줄이 가리킨 폴더·파일). 없으면 다시 열지 않는다.
    pub(super) root: Option<PathBuf>,
    pub(super) retry: Retry,
    pub(super) hold: HoldKey,
    /// 끝내기를 요청했다(이후의 창 닫기 요청은 막지 않는다).
    pub(super) exiting: bool,
}

/// 화면 보호기·절전 막기를 시작하는 함수(제품 경로만 `KeepAwake::start`를 꽂는다. 시험에서는 비어 있어 진짜 `caffeinate`를 띄우지 않는다).
pub type KeepAwakeStarter = fn() -> KeepAwake;

impl ViewerApp {
    /// 슬라이드쇼·키오스크 시계의 "지금". 시험은 실제 시계를 읽지 않고 `skew`만 늘려 잠들지 않고 시간을 흘린다.
    pub(super) fn show_now(&self) -> Instant {
        #[cfg(test)]
        {
            self.show_base + self.skew
        }
        #[cfg(not(test))]
        {
            Instant::now()
        }
    }

    /// 키오스크인가(코어가 유일한 진실: 허용 목록과 같은 값을 읽는다).
    pub fn is_kiosk(&self) -> bool {
        self.viewer.kiosk_active()
    }

    /// 화면 보호기를 막고 있는가(슬라이드쇼가 재생 중일 때만).
    pub fn keeping_awake(&self) -> bool {
        self.keep_awake.is_some()
    }

    /// 매 프레임: 최소화 여부를 알리고, 넘길 때면 넘기고, 화면 보호기·키오스크·다시 그리기 예약을 맞춘다.
    pub(super) fn drive_show(&mut self, ctx: &egui::Context, now: Instant) {
        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        self.viewer.set_slideshow_suspended(minimized, now);
        let effects = self.viewer.slideshow_tick(now);
        self.apply(effects);
        self.sync_keep_awake();
        self.drive_kiosk(ctx, now);
    }

    /// 프레임의 맨 끝에서 다음 깨어날 때를 예약한다. 키 처리(재개·시작)와 넘김이 이 프레임에서 모두 끝난 뒤의 상태를 보므로,
    /// 방금 넘겨 다음 장이 캐시에서 바로 채워졌거나 Space로 재개한 직후에도 입력 없이 다음 프레임이 온다.
    pub(super) fn schedule_show_repaint(&self, ctx: &egui::Context) {
        let width_px = ctx.content_rect().width() * ctx.pixels_per_point();
        if let Some(wake) = self.show_wake(width_px) {
            ctx.request_repaint_after(wake);
        }
    }

    /// 다음에 깨어날 때까지의 시간(진행 막대가 있으면 `bar_period`로 더 자주). 재생 중이 아니거나 입력이 깨우는 동안이면 `None`.
    pub(super) fn show_wake(&self, width_px: f32) -> Option<Duration> {
        let due = self.viewer.slideshow_due()?;
        let bar = self.viewer.slideshow().settings().show_progress && !self.is_kiosk();
        Some(if bar {
            due.min(bar_period(self.viewer.slideshow().interval(), width_px))
        } else {
            due
        })
    }

    /// 재생 중이면 화면 보호기·절전을 막고, 멈추면 푼다.
    fn sync_keep_awake(&mut self) {
        let want = self.keep_awake_start.is_some() && self.viewer.slideshow().is_playing();
        match (want, self.keep_awake.is_some()) {
            (true, false) => self.keep_awake = self.keep_awake_start.map(|start| start()),
            (false, true) => self.keep_awake = None,
            _ => {}
        }
    }

    /// 키오스크: Esc를 2초 누르면 끝내고, 보여 줄 이미지가 없으면 주기적으로 폴더를 다시 연다.
    fn drive_kiosk(&mut self, ctx: &egui::Context, now: Instant) {
        if !self.is_kiosk() {
            return;
        }
        let esc = ctx.input(|i| i.key_down(egui::Key::Escape));
        let waiting = self.viewer.list().is_empty()
            && self.viewer.image().is_none()
            && !self.is_busy()
            && self.scan.is_none();
        let k = &mut self.kiosk;
        let quit = k.hold.update(now, esc);
        let reopen = k.retry.due(now, waiting).then(|| k.root.clone()).flatten();
        let repaint = if esc {
            Some(Duration::from_millis(200))
        } else if waiting {
            k.retry.left(now)
        } else {
            None
        };
        if let Some(after) = repaint {
            ctx.request_repaint_after(after);
        }
        if quit {
            self.run(Command::KioskQuit);
        }
        if let Some(root) = reopen {
            self.open_path_trusted(root);
        }
    }

    /// 진행 막대의 (바탕 줄, 찬 부분): 재생 중이고 설정이 켜져 있고 키오스크가 아닐 때만(키오스크는 컨트롤이 없다).
    pub(super) fn progress_bar_rects(
        &self,
        canvas: egui::Rect,
    ) -> Option<(egui::Rect, egui::Rect)> {
        let show = self.viewer.slideshow();
        if show.run_state() != Run::Playing || !show.settings().show_progress || self.is_kiosk() {
            return None;
        }
        let bar = egui::Rect::from_min_size(
            egui::pos2(canvas.min.x, canvas.max.y - BAR_HEIGHT),
            egui::vec2(canvas.width(), BAR_HEIGHT),
        );
        let fill = egui::Rect::from_min_size(
            bar.min,
            egui::vec2(bar.width() * show.progress(), BAR_HEIGHT),
        );
        Some((bar, fill))
    }

    /// 일시정지 표시 판(오른쪽 위). 일시정지 중일 때만(키오스크에서도 보인다: 방문자가 스페이스로 멈춘 것을 알 수 있게).
    pub(super) fn pause_icon_rect(&self, canvas: egui::Rect) -> Option<egui::Rect> {
        (self.viewer.slideshow().run_state() == Run::Paused).then(|| {
            egui::Rect::from_min_size(
                egui::pos2(canvas.max.x - PAUSE_SIZE - 12.0, canvas.min.y + 12.0),
                egui::vec2(PAUSE_SIZE, PAUSE_SIZE),
            )
        })
    }

    /// 진행 막대와 일시정지 표시를 그린다.
    pub(super) fn paint_slideshow(&self, painter: &egui::Painter, canvas: egui::Rect) {
        if let Some((bar, fill)) = self.progress_bar_rects(canvas) {
            painter.rect_filled(bar, 0.0, Color32::from_black_alpha(110));
            painter.rect_filled(fill, 0.0, Color32::from_white_alpha(220));
        }
        if let Some(back) = self.pause_icon_rect(canvas) {
            // 둥근 판(반투명 검정) 위 흰 세로 막대 둘: 어떤 그림 위에서도 보인다.
            painter.rect_filled(back, 8.0, Color32::from_black_alpha(170));
            for dx in [0.3, 0.58] {
                let bar = egui::Rect::from_min_size(
                    egui::pos2(back.min.x + PAUSE_SIZE * dx, back.min.y + PAUSE_SIZE * 0.25),
                    egui::vec2(PAUSE_SIZE * 0.12, PAUSE_SIZE * 0.5),
                );
                painter.rect_filled(bar, 1.0, Color32::WHITE);
            }
        }
    }

    /// 화면 낭독기가 읽는 그림 영역 라벨의 빈 화면 문구(키오스크는 기다리는 중이라고 말한다).
    pub(super) fn empty_label(&self) -> &'static str {
        if self.is_kiosk() {
            text(self.lang, MsgKey::KioskWaiting)
        } else {
            text(self.lang, MsgKey::EmptyHint)
        }
    }
}
