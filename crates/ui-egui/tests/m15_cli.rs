//! M15 명령줄(실제 실행 파일): 잘못된 `--pos`·`--size`·`--renderer`는 창을 열지 않고 종료 코드 2, `--export-settings`·`--import-settings`는
//! 창 없이 끝나 종료 코드 0·1을 낸다. 모두 창을 만들기 전에 끝나는 인자만 쓰고 설정 폴더는 `TAILVIEW_SETTINGS_DIR`로 임시 폴더에 가둔다.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 이 시간 안에 끝나지 않으면 자식을 죽이고 시험을 실패시킨다: 사용법 오류 검사가 회귀하면 `--kiosk`가 진짜 전체 화면 창을
/// 띄워(커서도 없다) 시험이 영원히 멈추고 개발 기계가 잠기기 때문이다.
const DEADLINE: Duration = Duration::from_secs(10);

fn run(args: &[&str]) -> std::io::Result<(Option<i32>, String, String)> {
    run_with_deadline(env!("CARGO_BIN_EXE_tailview"), args, DEADLINE, None)
}

fn run_with_deadline(
    program: &str,
    args: &[&str],
    deadline: Duration,
    settings_dir: Option<&std::path::Path>,
) -> std::io::Result<(Option<i32>, String, String)> {
    // 방어: 시험이 실제 사용자 설정 폴더를 쓰게 되면(주입을 빠뜨리거나 잘못 줌) 실행하기 전에 실패한다.
    let isolated = settings_dir.unwrap_or(std::path::Path::new("/nonexistent-tailview-test"));
    let real = tailview_core::settings_dir_for(tailview_core::Os::current(), &|k| {
        (k != "TAILVIEW_SETTINGS_DIR")
            .then(|| std::env::var_os(k))
            .flatten()
    });
    assert!(
        real.is_none_or(|r| !isolated.starts_with(&r)),
        "시험이 실제 설정 폴더를 가리킨다"
    );
    let mut child = Command::new(program)
        .args(args)
        .env("TAILVIEW_LANG", "en")
        .env("TAILVIEW_KEEP_AWAKE", "0")
        .env(
            "TAILVIEW_SETTINGS_DIR",
            settings_dir.unwrap_or(std::path::Path::new("/nonexistent-tailview-test")),
        )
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
fn bad_placement_and_renderer_options_exit_2_without_a_window() {
    for args in [
        &["--pos", "x"][..],
        &["--pos", "1"],
        &["--pos", "999999,0"],
        &["--pos", "-2147483648,0"],
        &["--pos=-2147483648,0"],
        &["--pos=x"],
        &["--size=1,1"],
        &["--renderer=directx"],
        &["--import-settings="],
        &["--size", "10,10"],
        &["--size", "800"],
        &["--renderer", "directx"],
        &["--renderer"],
        &["--export-settings"],
        &["--export-settings", "a", "--import-settings", "b"],
    ] {
        let (code, stdout, stderr) = run(args).expect("끝났다");
        assert_eq!(code, Some(2), "{args:?}: {stderr}");
        assert!(stdout.is_empty(), "{args:?}");
        assert!(stderr.starts_with("tailview:"), "{args:?}: {stderr}");
    }
}

#[test]
fn settings_export_and_import_run_without_a_window_and_report_with_exit_codes() {
    let base =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/eval-tmp/m15cli");
    let _ = std::fs::remove_dir_all(&base);
    let (store, other) = (base.join("store"), base.join("other"));
    std::fs::create_dir_all(&store).expect("폴더");
    std::fs::create_dir_all(&other).expect("폴더");
    let file = base.join("exported.txt");
    let file_arg = file.to_string_lossy().into_owned();
    let go = |args: &[&str], dir: &std::path::Path| {
        run_with_deadline(env!("CARGO_BIN_EXE_tailview"), args, DEADLINE, Some(dir))
            .expect("끝났다")
    };
    // 저장된 설정이 없으면 기본값을 내보내지 않고 실패한다.
    let (code, out, err) = go(&["--export-settings", &file_arg], &store);
    assert_eq!(code, Some(1), "{out}{err}");
    assert!(err.contains("no saved settings") && !file.exists(), "{err}");
    tailview_core::save_settings(&store, &tailview_core::Settings::default()).expect("저장");
    let (code, out, err) = go(&["--export-settings", &file_arg], &store);
    assert_eq!(
        (code, out.trim(), err.as_str()),
        (Some(0), "Settings exported", "")
    );
    assert!(
        std::fs::read_to_string(&file)
            .expect("파일")
            .contains("export_checksum")
    );
    let (code, out, err) = go(&["--export-settings", &file_arg], &store);
    assert_eq!(code, Some(1));
    assert!(
        out.is_empty() && err.contains("already exists") && !err.contains("exported.txt"),
        "{err}"
    );
    let (code, out, _) = go(&["--import-settings", &file_arg], &other);
    assert_eq!(
        (code, out.trim().starts_with("Settings imported")),
        (Some(0), true)
    );
    assert!(other.join("settings.txt").exists());
    std::fs::write(base.join("bad.txt"), "nonsense").expect("쓰기");
    let (code, _, err) = go(
        &["--import-settings", &base.join("bad.txt").to_string_lossy()],
        &other,
    );
    assert_eq!(code, Some(1), "{err}");
    let _ = std::fs::remove_dir_all(&base);
}

/// 가져오기 파일이 FIFO여도 멈추지 않고 실패한다(창 없이).
#[cfg(unix)]
#[test]
fn importing_from_a_fifo_fails_fast_instead_of_hanging() {
    let base =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/eval-tmp/m15fifo");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("폴더");
    let fifo = base.join("fifo");
    if !Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .is_ok_and(|s| s.success())
    {
        return;
    }
    let (code, _, err) = run_with_deadline(
        env!("CARGO_BIN_EXE_tailview"),
        &["--import-settings", &fifo.to_string_lossy()],
        DEADLINE,
        Some(&base),
    )
    .expect("멈추지 않고 끝났다");
    assert_eq!(code, Some(1), "{err}");
    let _ = std::fs::remove_dir_all(&base);
}
