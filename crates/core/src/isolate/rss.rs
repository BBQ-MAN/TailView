//! 자식 프로세스의 거주 메모리(RSS) 측정(설계 3.6). 외부 프로그램 출력을 읽는다(`unsafe`·FFI 없음).
//! macOS·다른 유닛스: `/bin/ps -o rss= -p <pid>`(KiB). Windows: `<SystemRoot>\System32\tasklist.exe /FI "PID eq n" /FO CSV /NH`(마지막 칸 "123,456 K", **실기기 확인 필요**).
//! 프로그램은 절대 경로로 부른다(PATH·앱 폴더의 가짜가 측정을 속이지 못하게, L4). 출력은 바이트로 읽는다: Windows 콘솔 출력은 로캘의 OEM 코드 페이지라 UTF-8이 아닐 수 있다.
//! 못 재면 `None`: 호출한 쪽(`runner`)이 연속 실패를 세어 감시가 꺼진 것을 드러내고 시한을 줄인다.

#[cfg(any(windows, test))]
use std::ffi::OsString;
use std::process::{Command, Stdio};

/// 프로세스 `pid`의 거주 메모리(KiB).
pub fn rss_kib(pid: u32) -> Option<u64> {
    let mut cmd = measure_command(pid);
    let out = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    parse(&out.stdout)
}

#[cfg(not(windows))]
fn measure_command(pid: u32) -> Command {
    let mut c = Command::new("/bin/ps");
    c.args(["-o", "rss=", "-p", &pid.to_string()]);
    c
}

#[cfg(windows)]
fn measure_command(pid: u32) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c =
        Command::new(windows_system_dir(std::env::var_os("SystemRoot")).join("tasklist.exe"));
    c.args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]);
    // 콘솔 창이 번쩍이지 않게(CREATE_NO_WINDOW).
    c.creation_flags(0x0800_0000);
    c
}

/// `%SystemRoot%\System32`(환경 값이 없으면 `C:\Windows\System32`). `tasklist.exe`와 자식의 작업 디렉터리가 쓴다: 사용자가 쓸 수 없는 폴더다.
#[cfg(any(windows, test))]
pub(super) fn windows_system_dir(system_root: Option<OsString>) -> std::path::PathBuf {
    std::path::PathBuf::from(system_root.unwrap_or_else(|| OsString::from("C:\\Windows")))
        .join("System32")
}

/// 측정 프로그램의 출력을 KiB로 읽는다. `ps`는 숫자 한 줄. `tasklist`는 CSV 한 줄이고 마지막 칸이 "123,456 K"인데, 자릿수 구분 기호·단위는 로캘마다 달라
/// (쉼표·점·NBSP·`Ko`) **마지막 칸의 ASCII 숫자만** 모은다. 다른 칸(로캘 문자열, UTF-8이 아닐 수 있다)은 읽지 않는다.
fn parse(out: &[u8]) -> Option<u64> {
    let line = out
        .split(|b| *b == b'\n')
        .map(<[u8]>::trim_ascii)
        .find(|l| !l.is_empty())?;
    let cell = if line.first() == Some(&b'"') {
        // 마지막 `","` 뒤가 마지막 칸.
        let from = line
            .windows(3)
            .rposition(|w| w == b"\",\"")
            .map_or(0, |at| at + 3);
        line.get(from..)?
    } else if line
        .iter()
        .all(|b| b.is_ascii_digit() || b.is_ascii_whitespace())
    {
        line
    } else {
        // 숫자·공백뿐이 아닌 줄("INFO: ..." 같은 안내 문장)은 측정이 아니다.
        return None;
    };
    let mut digits = cell.iter().filter(|b| b.is_ascii_digit()).peekable();
    digits.peek()?;
    digits.try_fold(0u64, |n, d| {
        n.checked_mul(10)?.checked_add(u64::from(d - b'0'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn parses_ps_output() {
        assert_eq!(parse(b"  12345\n"), Some(12_345));
        assert_eq!(parse(b""), None);
        assert_eq!(parse(b"\n\n"), None);
        assert_eq!(parse(b"rss"), None);
        assert_eq!(parse(b"1 2 junk"), None);
    }

    #[test]
    fn parses_tasklist_csv_with_any_digit_grouping() {
        // 쉼표(en-US)·점(de-DE)·공백(fr-FR, 좁은 공백)·단위 없음: 마지막 칸의 ASCII 숫자만 모은다.
        for (cell, want) in [
            ("123,456 K", 123_456),
            ("123.456 K", 123_456),
            ("123 456 K", 123_456),
            ("9 K", 9),
            ("7", 7),
        ] {
            let row = format!("\"tailview.exe\",\"1234\",\"Console\",\"1\",\"{cell}\"\r\n");
            assert_eq!(parse(row.as_bytes()), Some(want), "{cell}");
        }
    }

    #[test]
    fn locale_bytes_do_not_blind_the_parser() {
        // 프랑스어: 자릿수 구분이 NBSP(UTF-8 `C2 A0`), 단위 `Ko`.
        let mut row = b"\"tailview.exe\",\"1\",\"Console\",\"1\",\"123".to_vec();
        row.extend([0xC2, 0xA0]);
        row.extend(b"456 Ko\"\r\n");
        assert_eq!(parse(&row), Some(123_456));
        // OEM 코드 페이지 850: NBSP가 한 바이트 `FF`, UTF-8이 아니다.
        let mut row = b"\"tailview.exe\",\"1\",\"Console\",\"1\",\"123".to_vec();
        row.push(0xFF);
        row.extend(b"456 Ko\"");
        assert_eq!(parse(&row), Some(123_456));
        // CP949(한국어): 세션 이름 칸이 UTF-8이 아닌 바이트(`C4 DC BC D6`), 메모리 칸은 `12,345 K`.
        let mut row = b"\"tailview.exe\",\"1234\",\"".to_vec();
        row.extend([0xC4, 0xDC, 0xBC, 0xD6]);
        row.extend(b"\",\"1\",\"12,345 K\"\r\n");
        assert_eq!(parse(&row), Some(12_345));
    }

    #[test]
    fn a_message_instead_of_a_row_is_not_a_measurement() {
        assert_eq!(
            parse(b"INFO: No tasks are running which match the specified criteria.\r\n"),
            None
        );
        // CP949 안내 문장(숫자 없음).
        assert_eq!(
            parse(&[0xC1, 0xB6, 0xB0, 0xC7, 0xBF, 0xA1, b'\r', b'\n']),
            None
        );
        // 숫자가 없는 마지막 칸.
        assert_eq!(parse(b"\"a.exe\",\"1\",\"Console\",\"1\",\"N/A\""), None);
        // 20자리를 넘는 값은 오버플로라 측정이 아니다.
        assert_eq!(parse(b"99999999999999999999999999"), None);
    }

    #[test]
    fn the_measuring_programs_are_run_by_absolute_path() {
        // PATH(유닉스)·앱 폴더(Windows)에 놓인 가짜 `ps`·`tasklist`가 측정을 속이지 못하게(L4).
        let cmd = measure_command(1);
        assert!(
            Path::new(cmd.get_program()).is_absolute(),
            "{:?}",
            cmd.get_program()
        );
    }

    #[test]
    fn the_windows_system_folder_comes_from_systemroot_or_the_default() {
        let given = windows_system_dir(Some(OsString::from("D:\\Win")))
            .to_string_lossy()
            .into_owned();
        assert!(
            given.starts_with("D:\\Win") && given.ends_with("System32"),
            "{given}"
        );
        let fallback = windows_system_dir(None).to_string_lossy().into_owned();
        assert!(
            fallback.starts_with("C:\\Windows") && fallback.ends_with("System32"),
            "{fallback}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn measures_this_process() {
        let kib = rss_kib(std::process::id()).expect("ps works");
        assert!(kib > 1000, "{kib} KiB");
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_process_is_not_over_the_limit() {
        // 존재하지 않는 PID(pid_max보다 큼): `ps`는 아무것도 안 찍는다.
        assert_eq!(rss_kib(u32::MAX - 1), None);
    }
}
