//! 화면 보호기·잠자기 막기(M13 #L6, M14 #M2): 긴 변환 동안 컴퓨터가 잠들어 일이 멈추지 않게 하고(`start`: 시스템 유휴 잠자기만),
//! 슬라이드쇼·키오스크 동안 화면이 꺼지거나 화면 보호기가 뜨지 않게 한다(`start_display`: 디스플레이 + 시스템). macOS는
//! `caffeinate [-d] -i -w <pid>` 하위 프로세스(절대 경로, 셸 없음; 못 띄워도 본 작업에는 영향이 없다). `-w`는 우리 프로세스가
//! 죽으면 스스로 끝난다. `-i`는 시스템 유휴 잠자기만 막고 화면 꺼짐·화면 보호기는 `-d`가 막는다. Windows는
//! `SetThreadExecutionState`가 `unsafe`라 이월한다(`docs/checklists/device-checklist.md` M13-04·M14-02, D-203).

use std::process::Child;

/// 살아 있는 동안 잠자기를 막는다(버리면 풀린다).
#[derive(Debug, Default)]
pub struct KeepAwake {
    child: Option<Child>,
}

impl KeepAwake {
    /// 시스템 유휴 잠자기만 막는다(일괄 변환). 이 OS에서 못 하거나 실패하면 아무것도 하지 않는 값이다(`is_active`가 거짓).
    pub fn start() -> Self {
        Self {
            child: spawn_caffeinate(false),
        }
    }

    /// 화면 꺼짐·화면 보호기까지 막는다(슬라이드쇼·키오스크).
    pub fn start_display() -> Self {
        Self {
            child: spawn_caffeinate(true),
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

/// `caffeinate`의 인자. `display`면 `-d`(디스플레이 잠자기·화면 보호기)를 더한다. 항상 `-i`(시스템 유휴)와 `-w <pid>`(우리가 죽으면 끝).
fn caffeinate_args(display: bool, pid: u32) -> Vec<String> {
    let mut args = Vec::with_capacity(4);
    if display {
        args.push("-d".to_owned());
    }
    args.extend(["-i".to_owned(), "-w".to_owned(), pid.to_string()]);
    args
}

fn spawn_program(program: &str, args: &[String]) -> Option<Child> {
    use std::process::{Command, Stdio};
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

fn spawn_caffeinate(display: bool) -> Option<Child> {
    // macOS 밖에서는 아무것도 하지 않는다(코드는 모든 OS에서 컴파일된다: 인자 구성을 어디서나 시험한다).
    if !cfg!(target_os = "macos") {
        return None;
    }
    spawn_program(
        "/usr/bin/caffeinate",
        &caffeinate_args(display, std::process::id()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_conversion_path_holds_only_system_idle_sleep() {
        assert_eq!(caffeinate_args(false, 42), ["-i", "-w", "42"]);
    }

    #[test]
    fn the_slideshow_path_also_holds_the_display_and_the_screen_saver() {
        let args = caffeinate_args(true, 42);
        assert_eq!(args, ["-d", "-i", "-w", "42"]);
        assert!(
            args.iter().any(|a| a == "-d"),
            "-d가 디스플레이 잠자기를 막는다"
        );
        assert!(!caffeinate_args(false, 42).iter().any(|a| a == "-d"));
    }

    #[test]
    fn a_missing_program_is_a_harmless_inactive_value() {
        assert!(spawn_program("/nonexistent/tailview-no-such-program", &[]).is_none());
        let mut k = KeepAwake::default();
        k.stop();
        assert!(!k.is_active());
    }

    // 진짜 `caffeinate`는 시험에서 띄우지 않는다: 같은 수명 관리(시작·`is_active`·`stop`)를 가짜 프로그램(`sleep`)으로 본다.
    #[cfg(unix)]
    #[test]
    fn the_child_lives_until_stopped_and_stop_is_idempotent() {
        let mut k = KeepAwake {
            child: spawn_program("/bin/sleep", &["60".to_owned()]),
        };
        assert!(k.is_active(), "자식이 살아 있어야 한다");
        k.stop();
        assert!(!k.is_active());
        k.stop();
        assert!(!k.is_active());
    }

    #[test]
    fn the_default_value_is_inactive() {
        assert!(!KeepAwake::default().is_active());
    }
}
