//! UI 스레드의 최상위 안전망(threat-model S5·S10). 패닉을 잡아 안내 문구(경로·패닉 내용 없음)를 내고 종료 코드를
//! 돌려준다. 어떤 프로필에도 `panic = "abort"`가 없으므로 여기까지 풀려 올라온다.
//! 기본 패닉 훅은 메시지와 위치를 stderr에 그대로 찍어(디코더 패닉 문구에 사용자 경로가 들어갈 수 있다) 그 안내를
//! 가리므로 `silence_panic_messages`가 조용한 훅으로 바꾼다. 안내는 `run_guarded`가 한 번만 낸다(작업 스레드의
//! 패닉은 `catch_unwind`로 잡혀 파일 하나의 오류 배너가 되므로 "종료" 안내를 찍으면 안 된다).
//! 한계: Windows release는 콘솔이 없어 stderr 안내가 보이지 않는다(대화상자는 M10 플랫폼 계층).

use std::io::Write;
use std::panic::{UnwindSafe, catch_unwind};
use tailview_core::{Lang, MsgKey, text};

/// 정상 종료.
pub const EXIT_OK: u8 = 0;
/// 앱이 오류를 돌려주고 끝남(창 만들기 실패 등).
pub const EXIT_ERROR: u8 = 1;
/// 패닉으로 끝남(Rust 기본 패닉 종료 코드와 같다).
pub const EXIT_PANIC: u8 = 101;

/// 기본 패닉 훅(메시지·경로를 stderr에 출력)을 아무것도 찍지 않는 훅으로 바꾼다. 프로세스 시작 때 한 번 부른다.
pub fn silence_panic_messages() {
    std::panic::set_hook(Box::new(|_| {}));
}

/// `run`을 돌린다. 오류는 한 줄로, 패닉은 `PanicNotice` 문구(언어별)로 `err`에 알리고 종료 코드를 돌려준다.
pub fn run_guarded<W: Write>(
    lang: Lang,
    err: &mut W,
    run: impl FnOnce() -> Result<(), String> + UnwindSafe,
) -> u8 {
    match catch_unwind(run) {
        Ok(Ok(())) => EXIT_OK,
        Ok(Err(message)) => {
            let _ = writeln!(err, "tailview: {message}");
            EXIT_ERROR
        }
        Err(_) => {
            let _ = writeln!(err, "tailview: {}", text(lang, MsgKey::PanicNotice));
            EXIT_PANIC
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lang: Lang, f: impl FnOnce() -> Result<(), String> + UnwindSafe) -> (u8, String) {
        let mut out = Vec::new();
        let code = run_guarded(lang, &mut out, f);
        (code, String::from_utf8(out).unwrap())
    }

    #[test]
    fn a_panic_on_the_ui_thread_prints_the_notice_and_exits_with_101() {
        for lang in [Lang::Ko, Lang::En] {
            let (code, said) = run(lang, || -> Result<(), String> {
                panic!("secret /home/user/private.png")
            });
            assert_eq!(code, 101);
            assert_eq!(
                said,
                format!("tailview: {}\n", text(lang, MsgKey::PanicNotice))
            );
            assert!(!said.contains("secret") && !said.contains("private.png"));
        }
        let (_, ko) = run(Lang::Ko, || panic!("x"));
        assert!(ko.contains("종료"), "{ko}");
    }

    /// 자식 프로세스(같은 시험 바이너리)에서 패닉을 일으키고 stderr를 모은다.
    fn stderr_of_panicking_child(silence: bool) -> String {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "crash::tests::child_that_panics_with_a_secret",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(
                "TAILVIEW_CRASH_CHILD",
                if silence { "silence" } else { "default" },
            )
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8_lossy(&out.stderr).into_owned()
    }

    /// 단독으로 돌면 아무 일도 하지 않는다. 부모 시험이 환경변수를 주고 다시 실행했을 때만 패닉을 낸다.
    #[test]
    fn child_that_panics_with_a_secret() {
        let Ok(mode) = std::env::var("TAILVIEW_CRASH_CHILD") else {
            return;
        };
        if mode == "silence" {
            silence_panic_messages();
        }
        let _ = std::thread::spawn(|| panic!("secret /home/user/private.png")).join();
        let _ = catch_unwind(|| panic!("secret2 /home/user/other.png"));
    }

    #[test]
    fn the_silenced_hook_keeps_panic_messages_and_paths_off_stderr() {
        // 대조: 기본 훅은 메시지와 경로를 그대로 찍는다(그래서 바꾼다).
        let default = stderr_of_panicking_child(false);
        assert!(default.contains("private.png"), "{default}");
        let quiet = stderr_of_panicking_child(true);
        assert!(
            !quiet.contains("secret")
                && !quiet.contains("private.png")
                && !quiet.contains("panicked"),
            "{quiet}"
        );
    }

    #[test]
    fn success_and_errors_keep_their_own_exit_codes() {
        assert_eq!(run(Lang::Ko, || Ok(())), (0, String::new()));
        let (code, said) = run(Lang::En, || Err("no gpu".to_owned()));
        assert_eq!((code, said.as_str()), (1, "tailview: no gpu\n"));
    }

    #[test]
    fn a_panic_with_a_non_string_payload_is_caught_too() {
        let (code, said) = run(Lang::Ko, || std::panic::panic_any(42u32));
        assert_eq!(code, 101);
        assert!(!said.contains("42"));
    }
}
