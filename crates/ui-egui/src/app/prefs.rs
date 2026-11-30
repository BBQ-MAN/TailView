//! 설정 연결: 보기 상태·창 크기의 바뀜을 설정에 옮기고(최근 폴더·폴더별 마지막으로 본 이미지 포함) 파일로 저장한다.
//! 저장은 바뀐 지 `SAVE_DELAY` 뒤와 종료 때. 실패하면 `save_delay` 뒤부터 두 배씩(상한 60초) 늦춰 다시 시도하고, 알림은
//! 연속 실패에 한 번만 낸다. 경로는 어디에도 찍지 않는다(S10).

use super::ViewerApp;
use eframe::egui::{self, Color32};
use std::time::{Duration, Instant};
use tailview_core::{Notice, SourceId};

/// 저장이 연속으로 실패할 때 재시도 간격의 상한.
const MAX_RETRY: Duration = Duration::from_secs(60);

impl ViewerApp {
    /// 캔버스 배경색: 지정색, 없으면 다크 모드는 어두운 회색·아니면 밝은 회색(옵션은 코어 `Viewer`가 쥔다).
    pub(super) fn background_color(&self) -> Color32 {
        let o = self.viewer.options();
        match o.background {
            Some([r, g, b]) => Color32::from_rgb(r, g, b),
            None if o.dark_mode => Color32::from_gray(28),
            None => Color32::from_gray(238),
        }
    }

    /// 현재 설정(읽기 전용).
    pub fn settings(&self) -> &tailview_core::Settings {
        &self.settings
    }

    /// 지금까지 설정 파일을 쓴 횟수(시험용).
    pub fn settings_saves(&self) -> u32 {
        self.settings_saves
    }

    /// 저장을 시도한 횟수(성공·실패 모두, 시험용).
    pub fn settings_save_attempts(&self) -> u32 {
        self.settings_attempts
    }

    pub(super) fn mark_dirty(&mut self, now: Instant) {
        self.settings_dirty.get_or_insert(now);
    }

    /// 바뀐 지 얼마 뒤에 저장하는가: 처음엔 `save_delay`, 연속 실패 n번째 뒤엔 `save_delay × 2^(n-1)`(상한 60초).
    fn save_wait(&self) -> Duration {
        let n = self.settings_failures.saturating_sub(1).min(16);
        let wait = self.save_delay.saturating_mul(1 << n);
        if self.settings_failures == 0 {
            wait
        } else {
            wait.min(MAX_RETRY.max(self.save_delay))
        }
    }

    /// 매 프레임: 보기 상태·창 크기에서 바뀐 것을 설정에 옮기고, 때가 되면 저장한다.
    pub(super) fn note_settings(&mut self, ctx: &egui::Context) {
        self.note_settings_at(ctx, Instant::now());
    }

    /// `note_settings`의 시계를 받는 형태(시험이 시계를 준다).
    pub(super) fn note_settings_at(&mut self, ctx: &egui::Context, now: Instant) {
        // 보기 옵션(다크 모드·배경·격자 등)은 바뀌면 설정에 옮기고, 다크 모드는 egui 테마에도 적용한다.
        let options = *self.viewer.options();
        if self.settings.set_view_options(&options) {
            self.mark_dirty(now);
        }
        if options.dark_mode != self.applied_dark {
            self.applied_dark = options.dark_mode;
            ctx.set_visuals(super::visuals_for(options.dark_mode));
        }
        // 파일 관리 설정(보관함·편집기·묶기 우선순위)은 창에서 바뀐 값만 옮긴다.
        if self.viewer.file_settings() != &self.settings.files {
            self.settings.files = self.viewer.file_settings().clone();
            self.mark_dirty(now);
        }
        // 슬라이드쇼 설정(간격·반복·순서·애니메이션 대기·진행 막대)은 **사용자가 바꾼 필드만** 옮긴다(명령줄이 덮은 값은 그 필드를
        // 사용자가 직접 바꾸기 전까지 저장하지 않는다).
        let show = *self.viewer.slideshow().settings();
        if show != self.show_seen {
            self.settings.slideshow = self.settings.slideshow.with_changes(&self.show_seen, &show);
            self.show_seen = show;
            self.mark_dirty(now);
        }
        let sort = self.viewer.list().sort();
        if sort != self.settings.sort {
            self.settings.sort = sort;
            self.mark_dirty(now);
        }
        // 창 크기(전체 화면·최소화 중에는 기록하지 않는다).
        if !self.viewer.fullscreen().is_active() {
            let size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
            if let Some(s) = size.filter(|s| s.x >= 1.0 && s.y >= 1.0 && !self.cli_size) {
                let w = (s.x.round() as u32, s.y.round() as u32);
                if self.window_size != Some(w) {
                    self.window_size = Some(w);
                    if self.settings.window != Some(w) {
                        self.settings.window = Some(w);
                        self.mark_dirty(now);
                    }
                }
            }
        }
        // 창 위치(전체 화면 중에는 기록하지 않는다, 끄면 저장도 복원도 없다, `--pos`로 연 실행은 저장하지 않는다). 시작 직후 한 번, 복원한
        // 위치가 주 모니터에서 아주 멀면(모니터가 빠진 경우) 주 모니터 안으로 옮긴다.
        if self.settings.remember_window
            && !self.viewer.fullscreen().is_active()
            && let Some((r, monitor)) = ctx.input(|i| {
                i.viewport()
                    .outer_rect
                    .map(|r| (r, i.viewport().monitor_size))
            })
        {
            let pos = (r.min.x.round() as i32, r.min.y.round() as i32);
            let size = (
                r.width().round().max(1.0) as u32,
                r.height().round().max(1.0) as u32,
            );
            let mut moved = false;
            if self.pos_check
                && let Some(m) = monitor
            {
                self.pos_check = false;
                let primary = tailview_core::Monitor {
                    x: 0,
                    y: 0,
                    w: m.x.round().max(1.0) as u32,
                    h: m.y.round().max(1.0) as u32,
                };
                if tailview_core::is_stray(pos, size, primary) {
                    let (x, y) = tailview_core::fit_on_screens(pos, size, &[primary]);
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                        x as f32, y as f32,
                    )));
                    moved = true;
                    if !self.cli_pos {
                        self.settings.window_pos = Some((x, y));
                        self.mark_dirty(now);
                    }
                }
            }
            if !moved && !self.pos_check && !self.cli_pos && self.settings.window_pos != Some(pos) {
                self.settings.window_pos = Some(pos);
                self.mark_dirty(now);
            }
        }
        // 보고 있는 이미지의 폴더와 파일 이름(열린 것만: 열지 못한 파일은 기록하지 않는다).
        if self.viewer.image().is_some()
            && let Some(SourceId::File { path }) = self.viewer.source()
            && let (Some(folder), Some(name)) =
                (path.parent(), path.file_name().and_then(|n| n.to_str()))
            && !folder.as_os_str().is_empty()
            && !self.is_temp_path(folder)
        {
            let seen = self.settings.last_seen_in(folder) == Some(name);
            let first = self.settings.recent.first().is_some_and(|p| p == folder);
            if self.settings.recent_enabled && !(seen && first) {
                let (folder, name) = (folder.to_path_buf(), name.to_owned());
                if !first {
                    self.settings.remember_folder(&folder);
                }
                self.settings.remember_seen(&folder, &name);
                self.mark_dirty(now);
            }
        }
        match (self.settings_dirty, self.settings_dir.is_some()) {
            (Some(since), true) => {
                let due = since + self.save_wait();
                if now >= due {
                    self.save_settings_at(now);
                } else {
                    ctx.request_repaint_after(due - now);
                }
            }
            // 저장할 곳이 없으면(환경변수 없음) 기록만 메모리에 둔다.
            (Some(_), false) => self.settings_dirty = None,
            _ => {}
        }
    }

    /// 바뀐 설정이 있으면 지금 저장한다(종료 때: 재시도 간격을 기다리지 않는다). 실패는 알림 한 번으로 알린다.
    pub fn save_settings_now(&mut self) {
        self.save_settings_at(Instant::now());
    }

    fn save_settings_at(&mut self, now: Instant) {
        let (Some(dir), Some(_)) = (self.settings_dir.as_deref(), self.settings_dirty) else {
            return;
        };
        if self.prefs.import_applied {
            return;
        }
        self.settings_attempts += 1;
        // 다른 창이 읽은 뒤 바꾼 필드는 합쳐 쓰고, 합친 것은 파일에만 둔다(화면 상태와 갈리지 않게).
        if tailview_core::save_settings_merged(dir, &self.settings, &self.settings_base).is_ok() {
            self.settings_dirty = None;
            self.settings_saves += 1;
            self.settings_failures = 0;
            self.settings_base = self.settings.clone();
        } else {
            // 바뀐 채로 두되 시각을 지금으로 옮겨 다음 시도를 `save_wait` 뒤로 미룬다(프레임마다 다시 쓰지 않는다).
            if self.settings_failures == 0 {
                self.viewer.set_notice(Notice::SettingsSaveFailed);
            }
            self.settings_failures = self.settings_failures.saturating_add(1);
            self.settings_dirty = Some(now);
        }
    }
}
