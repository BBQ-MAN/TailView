//! 슬라이드쇼·키오스크 명령줄(M14): 사용법 오류는 창을 열지 않고 종료 코드 2로 끝나며 stdout은 비고 stderr에 이유와 사용법이 나온다.
//! 실제 실행 파일을 돌리지만 모두 창을 만들기 전에 끝나는 인자만 쓴다(어떤 파일도 열지 않는다).

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 이 시간 안에 끝나지 않으면 자식을 죽이고 시험을 실패시킨다: 사용법 오류 검사가 회귀하면 `--kiosk`가 진짜 전체 화면 창을
/// 띄워(커서도 없다) 시험이 영원히 멈추고 개발 기계가 잠기기 때문이다.
const DEADLINE: Duration = Duration::from_secs(10);

fn run(args: &[&str]) -> std::io::Result<(Option<i32>, String, String)> {
    run_with_deadline(env!("CARGO_BIN_EXE_tailview"), args, DEADLINE)
}

fn run_with_deadline(
    program: &str,
    args: &[&str],
    deadline: Duration,
) -> std::io::Result<(Option<i32>, String, String)> {
    let mut child = Command::new(program)
        .args(args)
        .env("TAILVIEW_LANG", "en")
        .env("TAILVIEW_KEEP_AWAKE", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let end = Instant::now() + deadline;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!(
                    "{args:?}: 창이 열린 채 끝나지 않아 죽였다(사용법 오류가 창을 열면 안 된다)"
                ),
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let (mut stdout, mut stderr) = (String::new(), String::new());
    if let Some(mut pipe) = child.stdout.take() {
        let _ = pipe.read_to_string(&mut stdout);
    }
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut stderr);
    }
    Ok((status.code(), stdout, stderr))
}

#[test]
fn usage_errors_exit_with_code_2_without_opening_a_window_and_print_the_usage() {
    for args in [
        &["--slideshow", "--interval", "0"][..],
        &["--slideshow", "--interval", "0.05"],
        &["--slideshow", "--interval", "601"],
        &["--slideshow", "--interval", "abc"],
        &["--slideshow", "--interval", "NaN"],
        &["--slideshow", "--interval"],
        &["--interval", "5"],
        &["--random"],
        &["--no-loop"],
        &["--kiosk"],
        &["--kiosk", "--interval", "9999", "/x"],
    ] {
        let (code, stdout, stderr) = run(args).unwrap();
        assert_eq!(code, Some(2), "{args:?}: {stderr}");
        assert!(stdout.is_empty(), "{args:?}: {stdout}");
        assert!(stderr.contains("Usage: tailview"), "{args:?}: {stderr}");
    }
}

#[test]
fn control_characters_in_a_bad_value_are_escaped_in_the_message() {
    let (code, _, stderr) = run(&["--slideshow", "--interval", "\u{1b}[31mred\u{7}\n"]).unwrap();
    assert_eq!(code, Some(2));
    assert!(
        !stderr.contains('\u{1b}') && !stderr.contains('\u{7}'),
        "{stderr:?}"
    );
    assert!(stderr.contains("\\x1b[31mred\\x07\\n"), "{stderr:?}");
}

#[cfg(unix)]
#[test]
fn a_child_that_would_not_exit_is_killed_at_the_deadline_instead_of_hanging_the_test() {
    // 시한 장치 자체의 시험: 끝나지 않는 프로그램(`sleep`)을 짧은 시한으로 돌리면 오류로 돌아온다(창을 띄우는 인자는 쓰지 않는다).
    let started = Instant::now();
    let err = run_with_deadline("sleep", &["60"], Duration::from_millis(200)).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(5));
}
