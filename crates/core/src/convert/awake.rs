//! 화면 보호기·잠자기 막기(M13 #L6): 긴 변환 동안 컴퓨터가 잠들어 일이 멈추지 않게 한다. macOS는 `caffeinate -i -w <pid>`
//! 하위 프로세스(절대 경로, 셸 없음; 못 띄워도 변환에는 영향이 없다). `-w`는 우리 프로세스가 죽으면 스스로 끝난다. Windows는
//! `SetThreadExecutionState`가 `unsafe`라 이월한다(`docs/checklists/device-checklist.md` M13-04, D-203).

use std::process::Child;

/// 살아 있는 동안 잠자기를 막는다(버리면 풀린다).
#[derive(Debug, Default)]
pub struct KeepAwake {
    child: Option<Child>,
}

impl KeepAwake {
    /// 시작한다. 이 OS에서 못 하거나 실패하면 아무것도 하지 않는 값이다(`is_active`가 거짓).
    pub fn start() -> Self {
        Self {
            child: spawn_caffeinate(),
        }
    }

    /// 지금 잠자기를 막고 있는가.
    pub fn is_active(&mut self) -> bool {
        self.child
            .as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }

    /// 풀고 하위 프로세스를 거둔다(여러 번 불러도 된다).
    pub fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(target_os = "macos")]
fn spawn_caffeinate() -> Option<Child> {
    use std::process::{Command, Stdio};
    Command::new("/usr/bin/caffeinate")
        .args(["-i", "-w", &std::process::id().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

#[cfg(not(target_os = "macos"))]
fn spawn_caffeinate() -> Option<Child> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_is_idempotent_and_leaves_it_inactive() {
        let mut k = KeepAwake::start();
        k.stop();
        assert!(!k.is_active());
        k.stop();
        assert!(!k.is_active());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_a_caffeinate_child_runs_until_stopped() {
        let mut k = KeepAwake::start();
        assert!(k.is_active(), "caffeinate가 떠 있어야 한다");
        k.stop();
        assert!(!k.is_active());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn elsewhere_it_is_a_harmless_no_op() {
        assert!(!KeepAwake::start().is_active());
    }

    #[test]
    fn the_default_value_is_inactive() {
        assert!(!KeepAwake::default().is_active());
    }
}
