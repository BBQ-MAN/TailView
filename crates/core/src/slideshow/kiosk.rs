//! 키오스크(M14 #M2): 명령 허용 목록 하나, 종료 키 길게 누르기, 빈 화면 재시도 시계. 시계는 호출자가 넘긴다.
//!
//! 허용 목록은 `Viewer::execute`(키·메뉴·제어 채널·끌어 놓기가 모두 지나는 코어 실행 지점)가 쓴다: UI에서 숨기기만 하는 것이
//! 아니다. **목록에 없는 명령은 모두 막힌다**(새 명령이 생겨도 기본은 막힘).

use crate::command::Command;
use std::time::{Duration, Instant};

/// Esc를 이만큼 계속 누르면 끝낸다.
pub const EXIT_HOLD: Duration = Duration::from_secs(2);
/// 보여 줄 이미지가 없을 때 폴더를 다시 훑는 주기.
pub const RETRY_EVERY: Duration = Duration::from_secs(3);

/// 키오스크에서 사용자가 부를 수 있는 명령: 종료(Ctrl+Shift+Q), 일시정지(Space), 앞뒤 한 장·처음·끝.
pub fn allows(command: &Command) -> bool {
    matches!(
        command,
        Command::KioskQuit
            | Command::SlideshowPause
            | Command::Next
            | Command::Prev
            | Command::First
            | Command::Last
    )
}

/// 키를 끊김 없이 `EXIT_HOLD` 동안 누르고 있는가.
#[derive(Clone, Copy, Debug, Default)]
pub struct HoldKey {
    since: Option<Instant>,
}

impl HoldKey {
    /// 매 프레임 부른다. 충분히 눌렀으면 `true`.
    pub fn update(&mut self, now: Instant, down: bool) -> bool {
        if !down {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if now.saturating_duration_since(since) >= EXIT_HOLD {
            self.since = None;
            return true;
        }
        false
    }
}

/// 보여 줄 것이 없는 동안 주기적으로 다시 시도하게 하는 시계.
#[derive(Clone, Copy, Debug, Default)]
pub struct Retry {
    next: Option<Instant>,
}

impl Retry {
    /// 매 프레임 부른다. `waiting`(보여 줄 이미지가 없다)이면 기다리기 시작한 때부터 `RETRY_EVERY`마다 `true`.
    pub fn due(&mut self, now: Instant, waiting: bool) -> bool {
        if !waiting {
            self.next = None;
            return false;
        }
        match self.next {
            None => {
                self.next = Some(now + RETRY_EVERY);
                false
            }
            Some(t) if now >= t => {
                self.next = Some(now + RETRY_EVERY);
                true
            }
            Some(_) => false,
        }
    }

    /// 다음 시도까지 남은 시간(다시 그릴 때를 정하는 데 쓴다).
    pub fn left(&self, now: Instant) -> Option<Duration> {
        self.next.map(|t| t.saturating_duration_since(now))
    }
}
