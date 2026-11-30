//! `Viewer`의 슬라이드쇼·키오스크 연결(M14). 타이머 규칙은 `slideshow::Slideshow`(시계 주입)가 갖고, 여기는 화면의 사실을
//! 모아 넘기고(`Probe`) 넘길 때 어디로 갈지(순서·끝 동작)를 정해 기존 이동 명령을 부른다. 키오스크의 명령 허용 목록
//! (`slideshow::kiosk::allows`)은 `execute`가 쓴다.

use super::Viewer;
use crate::command::{Command, Effect};
use crate::i18n::{Lang, MsgKey, text, tr};
use crate::notice::Notice;
use crate::slideshow::kiosk;
use crate::slideshow::{Anim, Order, Probe, Run, Slideshow, SlideshowSettings, Tick, format_secs};
use std::time::{Duration, Instant};

impl Viewer {
    /// 슬라이드쇼 상태.
    pub fn slideshow(&self) -> &Slideshow {
        &self.show
    }

    /// 설정의 슬라이드쇼 값을 꽂는다(간격은 범위로 깎인다).
    pub fn set_slideshow_settings(&mut self, settings: SlideshowSettings) {
        self.show.set_settings(settings);
    }

    /// 첫 이미지가 준비되면 자동으로 시작하게 한다(`--slideshow`·키오스크).
    pub fn slideshow_arm(&mut self) {
        self.show.arm();
    }

    /// 창이 가려졌다(최소화)·돌아왔다: 가려진 동안은 시간이 흐르지 않는다.
    pub fn set_slideshow_suspended(&mut self, suspended: bool, now: Instant) {
        self.show.set_suspended(suspended, now);
    }

    /// 키오스크 모드인가(세션 한정: 설정 파일에 남기지 않는다).
    pub fn kiosk_active(&self) -> bool {
        self.kiosk
    }

    pub fn set_kiosk(&mut self, on: bool) {
        self.kiosk = on;
    }

    /// 사용자 쪽 입력(키·메뉴·제어 채널·끌어 놓기)이 이 명령을 실행해도 되는가. 키오스크의 허용 목록은 여기 하나다.
    pub fn kiosk_allows(&self, command: &Command) -> bool {
        !self.kiosk || kiosk::allows(command)
    }

    fn show_now(&self) -> Instant {
        self.anim_now.unwrap_or_else(Instant::now)
    }

    fn show_notice_settings(&mut self) {
        self.notice = Some(Notice::SlideshowSettings(*self.show.settings()));
    }

    /// 슬라이드쇼·키오스크 명령.
    pub(super) fn show_execute(&mut self, command: Command) -> Vec<Effect> {
        let now = self.show_now();
        match command {
            Command::ToggleSlideshow => {
                if self.show.is_active() {
                    self.show.stop();
                } else if self.webtoon_active() {
                    self.notice = Some(Notice::SlideshowWebtoon);
                } else if self.list.is_empty() && self.source.is_none() {
                    self.notice = Some(Notice::SlideshowNoImages);
                } else {
                    self.show.start(now);
                }
            }
            Command::SlideshowPause => self.show.toggle_pause(now),
            Command::SlideshowIntervalUp => {
                self.show.nudge_interval(true);
                self.show_notice_settings();
            }
            Command::SlideshowIntervalDown => {
                self.show.nudge_interval(false);
                self.show_notice_settings();
            }
            Command::SlideshowInterval(n) => {
                self.show.set_interval_secs(n);
                self.show_notice_settings();
            }
            Command::ToggleSlideshowLoop => {
                self.show.toggle_looping();
                self.show_notice_settings();
            }
            Command::ToggleSlideshowOrder => {
                self.show.toggle_order();
                self.show_notice_settings();
            }
            Command::ToggleSlideshowProgress => {
                self.show.toggle_progress();
                self.show_notice_settings();
            }
            Command::ToggleSlideshowAnimWait => {
                self.show.toggle_wait_anim();
                self.show_notice_settings();
            }
            Command::KioskQuit if self.kiosk => return vec![Effect::Quit],
            _ => {}
        }
        Vec::new()
    }

    /// 지금 열려 있는 모달 창(도움말·선택창·정보·이름 입력·북마크·설정·변환·삭제 확인)이 있는가: 있으면 시계를 멈춘다.
    fn show_held(&self) -> bool {
        self.help_open
            || self.picker_open()
            || self.meta_open()
            || self.convert_open
            || self.pending_delete.is_some()
            || self.rename_dialog().is_some()
            || self.file_settings_open()
            || self.bookmark_cursor().is_some()
    }

    /// 매 프레임(`tick_animation` 뒤에) 부른다. 넘길 때가 되면 다음 장으로 가는 효과를 돌려준다.
    pub fn slideshow_tick(&mut self, now: Instant) -> Vec<Effect> {
        self.anim_now = Some(now);
        if !self.show.is_active() && !self.show.is_armed() {
            return Vec::new();
        }
        if self.webtoon_active() && self.show.is_active() {
            self.show.stop();
            self.notice = Some(Notice::SlideshowWebtoon);
            return Vec::new();
        }
        // 보던 것이 모두 사라졌다(폴더가 비었다·닫았다): 키오스크가 아니면 멈춘다(키오스크는 이미지가 생길 때까지 기다린다).
        if self.show.is_active() && self.source.is_none() && self.list.is_empty() && !self.kiosk {
            self.show.stop();
            return Vec::new();
        }
        let ready = self.image.is_some() && !self.is_loading() && self.error.is_none();
        let failed = self.error.is_some() && !self.loading;
        let held = self.show_held();
        let listed = self.list.len();
        let anim = match self.lead_cycle_done() {
            Some(done) => Anim::Cycling { done },
            None => Anim::None,
        };
        let probe = Probe {
            source: self.source.as_ref(),
            ready,
            failed,
            held,
            listed,
            anim,
        };
        match self.show.tick(now, &probe) {
            Tick::Wait => self.rest_on_last_good(),
            Tick::Advance => self.show_advance(),
        }
    }

    /// 키오스크에서 손상이 몰려 쉬는 동안은 빈 화면 대신 마지막 정상 장을 계속 보여 준다(없으면 지금 동작 그대로).
    fn rest_on_last_good(&mut self) -> Vec<Effect> {
        let Some(id) = self.show.take_rest_target() else {
            return Vec::new();
        };
        let Some(index) = self.kiosk.then(|| self.list.index_of(&id)).flatten() else {
            return Vec::new();
        };
        self.show.adopt_source(&id);
        self.goto_index(index)
    }

    fn show_end(&mut self) -> Vec<Effect> {
        self.show.stop();
        self.notice = Some(Notice::SlideshowEnded);
        Vec::new()
    }

    /// 다음 장으로: 순서(목록 순·무작위)와 끝 동작(처음부터 반복·멈춤)을 따른다. 목록이 비었거나 한 장뿐이어도 안전하다.
    fn show_advance(&mut self) -> Vec<Effect> {
        let len = self.list.len();
        let looping = self.show.settings().looping;
        // 폴더를 아직 읽는 중이면 목록이 곧 채워진다(파일 하나를 연 직후의 빈 목록·한 장짜리 목록을 끝으로 보지 않는다).
        if len < 2 && self.scanning.is_some() {
            return Vec::new();
        }
        if len == 0 {
            // 보여 줄 것이 없다. 키오스크는 이미지가 다시 생기면 자동으로 시작한다.
            self.show.stop();
            if self.kiosk {
                self.show.arm();
            }
            return Vec::new();
        }
        if len == 1 {
            if self.error.is_some() {
                // 한 장뿐인 손상 파일: 다시 시도한다(폴더가 고쳐졌을 수 있다).
                return self.show_current();
            }
            return if looping { Vec::new() } else { self.show_end() };
        }
        match self.show.settings().order {
            Order::Random => {
                if !looping && self.show.note_random_shown(len) {
                    return self.show_end();
                }
                self.random_step(true)
            }
            Order::Sequential => {
                if self.has_next() {
                    self.execute_command(Command::Next)
                } else if self.scanning.is_some() {
                    Vec::new()
                } else if looping {
                    self.execute_command(Command::First)
                } else {
                    self.show_end()
                }
            }
        }
    }

    /// 상태 문구: "슬라이드쇼 재생 중, 간격 3초" 등(멈춰 있으면 `None`). 화면 낭독기 라벨과 상태 줄에 쓴다.
    pub fn slideshow_text(&self, lang: Lang) -> Option<String> {
        let key = match self.show.run_state() {
            Run::Stopped => return None,
            Run::Playing => MsgKey::ShowPlaying,
            Run::Paused => MsgKey::ShowPaused,
        };
        let cfg = self.show.settings();
        let mut line = tr(
            lang,
            key,
            &[("interval", &format_secs(cfg.interval_tenths))],
        );
        if cfg.order == Order::Random {
            line = format!("{line}, {}", text(lang, MsgKey::ShowRandom));
        }
        if !cfg.looping {
            line = format!("{line}, {}", text(lang, MsgKey::ShowNoLoop));
        }
        Some(line)
    }

    /// 진행 막대 값 0~1(멈춰 있으면 `None`).
    pub fn slideshow_progress(&self) -> Option<f32> {
        self.show.is_active().then(|| self.show.progress())
    }

    /// 다음 넘김까지 남은 시간(다시 그릴 때를 정한다).
    pub fn slideshow_due(&self) -> Option<Duration> {
        self.show.due_in()
    }
}
