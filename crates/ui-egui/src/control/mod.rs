//! 제어 채널(cargo 기능 `control`, 기본 꺼짐; threat-model S1). 평가자·벤치용 로컬 소켓.
//! 이 모듈은 egui를 모른다: 앱이 `Call`을 받아 처리하고 `Reply`로 답한다.

pub mod png;
pub mod protocol;
pub mod server;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// 스크린샷 요청을 이만큼 지나도 답이 없으면 대기 목록에서 뺀다(창이 가려져 그려지지 않을 때 다시 그리기를 멈춘다).
pub const SHOT_TTL: Duration = Duration::from_secs(10);

/// 아직 답을 못 받은 스크린샷 요청들. 대기 중이면 앱이 계속 다시 그린다(GPU 읽기는 프레임이 돌아야 끝난다).
#[derive(Debug, Default)]
pub struct PendingShots(Vec<(Instant, Arc<AtomicBool>)>);

impl PendingShots {
    /// 요청 하나를 등록한다. 돌려준 표지를 스크린샷 콜백이 끝나면 `true`로 바꾼다.
    pub fn add(&mut self, now: Instant) -> Arc<AtomicBool> {
        let done = Arc::new(AtomicBool::new(false));
        self.0.push((now, Arc::clone(&done)));
        done
    }

    /// 끝났거나 `SHOT_TTL`이 지난 요청을 뺀다.
    pub fn prune(&mut self, now: Instant) {
        self.0.retain(|(at, done)| {
            !done.load(Ordering::SeqCst) && now.saturating_duration_since(*at) < SHOT_TTL
        });
    }

    /// 기다리는 요청이 있는가.
    pub fn is_pending(&self) -> bool {
        !self.0.is_empty()
    }
}

/// 스크린샷 픽셀(RGBA8, 위에서 아래로).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// 앱이 소켓 쪽에 돌려주는 답.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Done,
    State(serde_json::Value),
    Shot(Shot),
    /// 요청을 받아들이지 않는다(짧은 이유 코드).
    Rejected(&'static str),
}

/// 소켓 쪽이 앱에 보내는 요청 한 건과 답을 받을 길.
#[derive(Debug)]
pub struct Call {
    pub request: protocol::Request,
    pub reply: Sender<Reply>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_shots_expire_after_the_ttl_or_when_done() {
        let t0 = Instant::now();
        let mut p = PendingShots::default();
        assert!(!p.is_pending());
        let _lost = p.add(t0);
        let done = p.add(t0 + Duration::from_secs(8));
        p.prune(t0 + Duration::from_secs(9));
        assert!(p.is_pending());
        // 첫 요청은 10초가 지나 빠지고, 둘째는 아직 대기.
        p.prune(t0 + Duration::from_secs(11));
        assert_eq!(p.0.len(), 1);
        done.store(true, Ordering::SeqCst);
        p.prune(t0 + Duration::from_secs(12));
        assert!(!p.is_pending(), "끝난 요청은 곧바로 빠진다");
        // 시계가 거꾸로 가도(now < at) 패닉 없이 대기로 둔다.
        let _x = p.add(t0 + Duration::from_secs(100));
        p.prune(t0);
        assert!(p.is_pending());
    }
}
