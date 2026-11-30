//! 부모 쪽 러너(설계 3.1·3.5~3.7): 자식을 띄우고 요청을 보내고 응답을 받는다. 시한·취소·메모리 상한에서 자식을 죽이고 회수한다(좀비 없음).

use super::Isolated;
use super::protocol::{Expect, ReadErr, Request, read_response};
use super::rss::rss_kib;
#[cfg(windows)]
use super::rss::windows_system_dir;
use crate::cancel::CancelToken;
use crate::decode::{DecodeOptions, Format};
use crate::error::{ErrorKind, ViewerError};
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// 동시에 사는 자식의 최대 수(주 디코드·섬네일이 함께 센다).
pub const MAX_CHILDREN: usize = 2;
/// 그중 낮은 우선순위(섬네일·이웃 미리 읽기: `DecodeOptions::background`)가 동시에 쥘 수 있는 자리. 나머지 한 자리는 늘 주 화면 몫이다(M1):
/// 시간 폭탄 문서가 든 폴더의 섬네일이 두 자리를 9초씩 연달아 쥐고 주 화면 SVG·AVIF를 `Timeout`으로 만드는 것을 막는다.
pub const MAX_BACKGROUND: usize = 1;
/// 자식 거주 메모리 상한(KiB): 1 GiB = `max_inflight_bytes` 512 MiB + 바탕·글꼴 512 MiB(설계 3.6).
const RSS_MAX_KIB: u64 = 1 << 20;
/// 대기 루프 주기: 취소·시한·종료를 이 간격으로 본다. 설계는 20 ms였으나 macOS 타이머가 주기보다 수십 ms 늦게 깨워(부하 3에서 20 ms 주기 → 취소 반응 중앙값 70 ms, 최대 160 ms 측정)
/// 5 ms로 줄였다(같은 기계에서 중앙값 20~27 ms, 최대 45 ms). 깨어 하는 일은 원자 변수 읽기와 `try_wait` 하나라 비용은 무시할 만하다(D-183).
const TICK: Duration = Duration::from_millis(5);
/// RSS 측정 간격(호출당 외부 프로세스 하나라 자주 하지 않는다).
const RSS_EVERY: Duration = Duration::from_millis(100);
/// 자식이 자기 자식을 못 띄우게 하는 표지(L7): 부모가 자식의 환경에 넣고, 표지가 있는 프로세스의 `run`은 거부한다.
const WORKER_MARK: &str = "TAILVIEW_DECODE_WORKER";

/// 메모리 감시의 값들. 운영은 `WATCHING`, 시험은 빠른 값과 가짜 측정 함수를 넣는다.
struct Watching {
    measure: fn(u32) -> Option<u64>,
    every: Duration,
    /// 측정이 이만큼 연속 실패하면 감시가 꺼진 것으로 본다(100 ms 주기에서 0.5초).
    blind_after: u32,
    /// 감시가 꺼진 작업의 격리 시한(작업 시작부터): 메모리 상한이 안 걸리는 만큼 짧게 둔다(M2의 fail-safe).
    blind_limit: Duration,
}

const WATCHING: Watching = Watching {
    measure: rss_kib,
    every: RSS_EVERY,
    blind_after: 5,
    blind_limit: Duration::from_secs(3),
};

static RSS_SAMPLES_FAILED: AtomicU64 = AtomicU64::new(0);
static BLIND_RUNS: AtomicU64 = AtomicU64::new(0);

/// 격리 러너의 진단 수치(프로세스 전체 누적). 두 값이 0이 아니면 메모리 감시가 눈이 먼 적이 있다는 뜻이다(`ps`·`tasklist`를 못 부르거나 출력을 못 읽음).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Diagnostics {
    /// 실패한 RSS 측정 수.
    pub rss_samples_failed: u64,
    /// 측정이 연속으로 실패해 감시가 꺼진 것으로 보고 시한을 줄인 작업 수.
    pub blind_runs: u64,
}

pub fn diagnostics() -> Diagnostics {
    Diagnostics {
        rss_samples_failed: RSS_SAMPLES_FAILED.load(Ordering::Relaxed),
        blind_runs: BLIND_RUNS.load(Ordering::Relaxed),
    }
}

/// 자식을 띄우는 명령. 운영은 `for_exe(current_exe)`, 시험은 시험 바이너리와 환경 변수로 바꾼다.
#[derive(Clone, Debug)]
pub struct WorkerCmd {
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    /// `env_clear()` 뒤에 넘길 환경 변수.
    pub extra_env: Vec<(OsString, OsString)>,
}

/// `env_clear()` 뒤에 자식에게 넘기는 부모의 환경 변수(OS별). 유닉스: `HOME`(fontdb가 사용자 글꼴 폴더 `~/Library/Fonts`를 찾는 데 쓴다).
/// Windows: `SystemRoot`(없으면 fontdb가 `C:\Windows\Fonts`로 고정하고 일부 시스템 DLL 로딩이 흔들린다)·`USERPROFILE`(사용자 글꼴). 그 밖에는 아무것도 넘기지 않는다(L6).
const PASS_ENV_UNIX: [&str; 1] = ["HOME"];
const PASS_ENV_WINDOWS: [&str; 2] = ["SystemRoot", "USERPROFILE"];

impl WorkerCmd {
    /// `exe --decode-worker` + 허용 목록(`PASS_ENV_*`)의 환경 변수.
    pub fn for_exe(exe: PathBuf) -> Self {
        let names: &[&str] = if cfg!(windows) {
            &PASS_ENV_WINDOWS
        } else {
            &PASS_ENV_UNIX
        };
        let extra_env = names
            .iter()
            .filter_map(|n| std::env::var_os(n).map(|v| (OsString::from(*n), v)))
            .collect();
        Self {
            exe,
            args: vec![OsString::from("--decode-worker")],
            extra_env,
        }
    }
}

/// 자식의 작업 디렉터리: 항상 있고 남이 쓰지 못하는 곳(L5). 임시 폴더는 다른 프로그램이 파일을 떨구는 곳이라, Windows의 DLL 검색 순서(현재 디렉터리)나
/// 상대 경로가 거기서 무언가를 줍게 할 수 있다. 자식은 파일을 열지 않으므로 기능에는 영향이 없다. 유닉스는 `/`, Windows는 `%SystemRoot%\System32`.
fn safe_cwd() -> PathBuf {
    #[cfg(windows)]
    {
        windows_system_dir(std::env::var_os("SystemRoot"))
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/")
    }
}

fn spawn(cmd: &WorkerCmd) -> Result<Child, ViewerError> {
    let mut c = Command::new(&cmd.exe);
    c.args(&cmd.args)
        .env_clear()
        .envs(cmd.extra_env.iter().map(|(k, v)| (k, v)))
        .env(WORKER_MARK, "1")
        .current_dir(safe_cwd())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // 새 프로세스 그룹의 우두머리로: 죽일 때 자식이 만든 손자까지 한 번에 보낸다(`Reaper::reap`). 터미널의 Ctrl-C도 자식에게 가지 않는다(부모가 죽이고, 자체 시한이 있다).
        c.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // 콘솔 창이 번쩍이지 않게(CREATE_NO_WINDOW).
        c.creation_flags(0x0800_0000);
    }
    c.spawn().map_err(|e| {
        ViewerError::new(
            ErrorKind::Internal,
            format!("decode worker spawn: {:?}", e.kind()),
        )
    })
}

// ---------------------------------------------------------------- 자식 자리(전역)

struct Slots {
    live: usize,
    background: usize,
}

static SLOTS: Mutex<Slots> = Mutex::new(Slots {
    live: 0,
    background: 0,
});
static FREED: Condvar = Condvar::new();

/// 자식 한 자리. 버리면 돌려준다(자식을 회수한 뒤에 버려야 "동시 자식 수"가 맞는다).
struct Slot {
    background: bool,
}

impl Slot {
    /// 자리가 날 때까지 기다린다. 취소·시한이 오면 그만둔다(자리를 기다리는 것도 작업의 시한 안이다).
    /// 낮은 우선순위(`background`)는 `MAX_BACKGROUND`개까지만 동시에 쥔다.
    fn acquire(
        cancel: &CancelToken,
        deadline: Instant,
        background: bool,
    ) -> Result<Self, ViewerError> {
        let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            cancel.check()?;
            if slots.live < MAX_CHILDREN && (!background || slots.background < MAX_BACKGROUND) {
                slots.live += 1;
                slots.background += usize::from(background);
                return Ok(Self { background });
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ViewerError::new(
                    ErrorKind::Timeout,
                    "waiting for decode worker",
                ));
            }
            slots = FREED
                .wait_timeout(slots, left.min(TICK))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
        slots.live = slots.live.saturating_sub(1);
        slots.background = slots
            .background
            .saturating_sub(usize::from(self.background));
        drop(slots);
        // 기다리는 쪽의 조건이 서로 달라(높은/낮은 우선순위) 하나만 깨우면 엉뚱한 쪽이 깰 수 있다.
        FREED.notify_all();
    }
}

/// 자식을 가진다. 어떤 길로 떠나든(오류·패닉 포함) 죽이고 회수한다.
struct Reaper(Child);

impl Reaper {
    fn reap(&mut self) {
        // 아직 살아 있을 때만(= 아직 회수 전이라 프로세스 그룹 번호가 다른 프로세스에 재사용될 수 없다) 그룹 전체를 죽인다.
        #[cfg(unix)]
        if matches!(self.0.try_wait(), Ok(None)) {
            kill_group(self.0.id());
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Reaper {
    fn drop(&mut self) {
        self.reap();
    }
}

/// 자식이 만든 손자까지 보낸다. `unsafe`(FFI `kill(2)`) 없이 갈 수 있는 길은 `/bin/kill -KILL -- -<pgid>` 하나라 외부 프로그램을 부른다(수 ms). 실패해도 직계 자식은 `Child::kill`이 죽인다.
/// 한계: 손자가 새 세션·그룹으로 빠져나가면 못 잡는다. Windows는 Job Object(`tailview-platform`, 이월)가 필요해 직계 자식만 죽인다(설계 5절).
#[cfg(unix)]
fn kill_group(pid: u32) {
    let _ = Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

// ---------------------------------------------------------------- 실행

/// 대기를 끝낸 이유.
enum Ended {
    Exited(ExitStatus),
    Cancelled,
    TimedOut,
    OverMemory,
    /// 응답 내용이 규칙 위반이라 서둘러 죽였다.
    Violation,
    /// 종료 상태를 못 읽었다.
    Lost,
}

type Reply = Result<Result<Isolated, ViewerError>, ReadErr>;

/// 입력 `input`을 자식에게 보내 디코드시킨다. `format`은 SVG·AVIF만. 색 변환은 하지 않는다(돌려준 채널 수·프로파일로 부모가 한다).
/// `deadline`은 작업의 시한(자리 대기 포함)이다. `expect`는 부모의 계획에서 나온 결과 상한이다(없으면 한도만 본다).
/// 입력은 `Arc`로 받는다: 쓰기·읽기 보조 스레드가 입력을 쥐므로, 손자가 파이프를 쥐어 그 스레드가 끝나지 않아도 `run`은 시한에 돌아온다(L1).
pub fn run(
    cmd: &WorkerCmd,
    input: Arc<Vec<u8>>,
    format: Format,
    opts: &DecodeOptions,
    deadline: Instant,
    expect: Option<Expect>,
) -> Result<Isolated, ViewerError> {
    run_with(&WATCHING, cmd, input, format, opts, deadline, expect)
}

fn run_with(
    watching: &Watching,
    cmd: &WorkerCmd,
    input: Arc<Vec<u8>>,
    format: Format,
    opts: &DecodeOptions,
    deadline: Instant,
    expect: Option<Expect>,
) -> Result<Isolated, ViewerError> {
    opts.cancel.check()?;
    if std::env::var_os(WORKER_MARK).is_some() {
        // 이 프로세스가 이미 자식이다(`ServiceConfig::default()`가 "자기 실행 파일 = 자식"이라 `--decode-worker`를 못 받는 다른 바이너리가 재귀로 기동할 수 있다, L7).
        return Err(ViewerError::new(
            ErrorKind::Internal,
            "a decode worker may not start another worker",
        ));
    }
    if !matches!(format, Format::Svg | Format::Avif) {
        return Err(ViewerError::new(
            ErrorKind::Internal,
            "format is not isolated",
        ));
    }
    let request = Request {
        format,
        level: opts.level,
        screen_max_side: opts.screen_max_side,
        limits: opts.limits.clone(),
        input_len: input.len() as u64,
    };
    let head = request.to_bytes();
    let _slot = Slot::acquire(&opts.cancel, deadline, opts.background)?;
    let started = Instant::now();
    let mut child = Reaper(spawn(cmd)?);
    let (Some(mut stdin), Some(mut stdout)) = (child.0.stdin.take(), child.0.stdout.take()) else {
        return Err(ViewerError::new(ErrorKind::Internal, "decode worker pipes"));
    };
    let (tx, rx) = mpsc::channel::<Reply>();
    let watch = watch(child.0.id(), watching);
    let (limits, level) = (opts.limits.clone(), opts.level);
    // 쓰기·읽기는 보조 스레드: 막힌 파이프가 시한 검사를 막지 않는다. 자식이 죽으면 파이프가 닫혀 둘 다 끝난다.
    // 기다리지 않고 놓아 준다: 손자가 파이프를 쥐고 있으면 이 스레드는 그 손자가 끝날 때까지 남지만 `run`은 돌아온다.
    let writer = thread::Builder::new()
        .name("tailview-isolate-write".into())
        .spawn(move || {
            // 자식이 입력을 다 읽기 전에 죽으면 쓰기가 실패한다: 그 결과는 종료 상태가 말해 준다.
            let _ = stdin
                .write_all(&head)
                .and_then(|()| stdin.write_all(&input));
        });
    let reader = thread::Builder::new()
        .name("tailview-isolate-read".into())
        .spawn(move || {
            let _ = tx.send(read_response(&mut stdout, &limits, level, expect));
        });
    if writer.is_err() || reader.is_err() {
        return Err(ViewerError::new(ErrorKind::Internal, "isolate threads"));
    }
    let result = supervise(
        &mut child,
        &rx,
        &opts.cancel,
        deadline,
        &watch,
        started,
        watching,
    );
    // 감시 스레드를 먼저 멈춘다(자식이 사라진 뒤의 측정 실패를 세지 않게).
    drop(watch.stop);
    // 읽기·쓰기 스레드가 파이프에서 풀리도록 자식은 여기서 반드시 죽어 있다.
    child.reap();
    result
}

/// `TICK`마다 취소·시한·메모리 초과 표지·종료·응답을 보고, 결과를 정한다.
fn supervise(
    child: &mut Reaper,
    rx: &mpsc::Receiver<Reply>,
    cancel: &CancelToken,
    deadline: Instant,
    watch: &Watch,
    started: Instant,
    watching: &Watching,
) -> Result<Isolated, ViewerError> {
    let mut reply: Option<Reply> = None;
    let mut exit: Option<ExitStatus> = None;
    let ended = loop {
        if cancel.is_cancelled() {
            break Ended::Cancelled;
        }
        if watch.over_memory.load(Ordering::Relaxed) {
            break Ended::OverMemory;
        }
        // 메모리 감시가 꺼졌으면(측정이 연속 실패) 상한이 안 걸리는 만큼 시한을 줄인다(M2).
        let cutoff = if watch.blind.load(Ordering::Relaxed) {
            deadline.min(started + watching.blind_limit)
        } else {
            deadline
        };
        if Instant::now() >= cutoff {
            break Ended::TimedOut;
        }
        if exit.is_none() {
            match child.0.try_wait() {
                Ok(status) => exit = status,
                Err(_) => break Ended::Lost,
            }
        }
        // 비정상 종료는 응답이 어떻든 비정상 종료다.
        if let Some(status) = exit.filter(|s| !s.success()) {
            break Ended::Exited(status);
        }
        match (&reply, exit) {
            (Some(Err(ReadErr::Bad(_))), _) => break Ended::Violation,
            (Some(_), Some(status)) => break Ended::Exited(status),
            // 응답이 다 왔다: 자식은 곧 끝난다. 짧게 기다린다.
            (Some(_), None) => thread::sleep(Duration::from_millis(1)),
            // 자식은 끝났는데 읽기가 안 끝났다(파이프를 쥔 손자 등): 취소·시한을 보며 기다린다.
            (None, _) => match rx.recv_timeout(TICK) {
                Ok(r) => reply = Some(r),
                Err(RecvTimeoutError::Timeout) => {}
                // 읽기 스레드가 응답 없이 사라졌다: 더 올 것이 없다.
                Err(RecvTimeoutError::Disconnected) => reply = Some(Err(ReadErr::Eof)),
            },
        }
    };
    match ended {
        Ended::Cancelled => Err(ViewerError::new(ErrorKind::Cancelled, "cancelled")),
        Ended::TimedOut => Err(ViewerError::new(ErrorKind::Timeout, "decode time limit")),
        Ended::OverMemory => Err(ViewerError::new(
            ErrorKind::TooLarge,
            "decode worker memory limit",
        )),
        Ended::Lost => Err(ViewerError::new(
            ErrorKind::Internal,
            "decode worker status",
        )),
        Ended::Violation => match reply {
            Some(Err(e)) => Err(e.into_error()),
            _ => Err(ViewerError::new(
                ErrorKind::Internal,
                "decode worker protocol",
            )),
        },
        Ended::Exited(status) if !status.success() => Err(crashed()),
        Ended::Exited(_) => match reply {
            Some(Ok(done)) => done,
            Some(Err(e)) => Err(e.into_error()),
            None => Err(ReadErr::Eof.into_error()),
        },
    }
}

/// 메모리 감시 상태: 상한을 넘었나, 측정이 연속으로 실패해 감시가 꺼졌나.
struct Watch {
    over_memory: Arc<AtomicBool>,
    blind: Arc<AtomicBool>,
    /// 버리면(= `run`이 끝나면) 감시 스레드가 곧 끝난다.
    stop: mpsc::Sender<()>,
}

/// 자식의 RSS를 `every`마다 재서 상한을 넘으면 표지를 세운다. 외부 프로세스(`ps`·`tasklist`) 호출이 수십 ms 걸려 대기 루프와 따로 돈다
/// (같이 돌리면 그동안 취소를 못 본다: 측정). 측정이 연속 `blind_after`번 실패하면 `blind`를 세우고(성공하면 내린다) 진단에 센다(M2).
/// 스레드를 못 만들면 메모리 감시 없이 시한만 건다(그 경우도 `blind`로 보아 시한을 줄인다).
fn watch(pid: u32, w: &Watching) -> Watch {
    let over_memory = Arc::new(AtomicBool::new(false));
    let blind = Arc::new(AtomicBool::new(false));
    let (stop, stopped) = mpsc::channel::<()>();
    let (over, dark) = (Arc::clone(&over_memory), Arc::clone(&blind));
    let (measure, every, blind_after) = (w.measure, w.every, w.blind_after);
    let started = thread::Builder::new()
        .name("tailview-isolate-rss".into())
        .spawn(move || {
            let (mut streak, mut counted) = (0u32, false);
            while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(every) {
                match measure(pid) {
                    Some(kib) => {
                        streak = 0;
                        dark.store(false, Ordering::Relaxed);
                        if kib > RSS_MAX_KIB {
                            over.store(true, Ordering::Relaxed);
                            return;
                        }
                    }
                    None => {
                        // `run`이 이미 끝났다면 자식이 사라져서 못 잰 것이다: 세지 않는다.
                        if matches!(stopped.try_recv(), Err(TryRecvError::Disconnected)) {
                            return;
                        }
                        RSS_SAMPLES_FAILED.fetch_add(1, Ordering::Relaxed);
                        streak = streak.saturating_add(1);
                        if streak >= blind_after {
                            dark.store(true, Ordering::Relaxed);
                            if !counted {
                                counted = true;
                                BLIND_RUNS.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                }
            }
        });
    if started.is_err() {
        blind.store(true, Ordering::Relaxed);
        BLIND_RUNS.fetch_add(1, Ordering::Relaxed);
    }
    Watch {
        over_memory,
        blind,
        stop,
    }
}

/// 비정상 종료(abort·시그널)는 원인이 입력이다: `Internal`은 우리 버그로 읽힌다.
fn crashed() -> ViewerError {
    ViewerError::new(ErrorKind::Corrupt, "decoder process crashed")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(bytes: &[u8]) -> Arc<Vec<u8>> {
        Arc::new(bytes.to_vec())
    }

    #[test]
    fn the_worker_command_is_the_exe_with_one_fixed_argument() {
        let c = WorkerCmd::for_exe(PathBuf::from("/some/tailview"));
        assert_eq!(c.exe, PathBuf::from("/some/tailview"));
        assert_eq!(c.args, vec![OsString::from("--decode-worker")]);
        // 환경은 허용 목록의 변수만 넘긴다(OS별), 그 밖에는 아무것도 넘기지 않는다.
        let allowed = if cfg!(windows) {
            ["SystemRoot", "USERPROFILE"].as_slice()
        } else {
            ["HOME"].as_slice()
        };
        assert!(
            c.extra_env
                .iter()
                .all(|(k, _)| allowed.iter().any(|a| k == a)),
            "{:?}",
            c.extra_env
        );
        assert_eq!(PASS_ENV_WINDOWS, ["SystemRoot", "USERPROFILE"]);
        assert_eq!(PASS_ENV_UNIX, ["HOME"]);
    }

    #[test]
    fn a_format_that_is_not_isolated_is_refused_before_any_child_starts() {
        let c = WorkerCmd::for_exe(PathBuf::from("/definitely/not/here"));
        let opts = DecodeOptions::default();
        let far = Instant::now() + Duration::from_secs(5);
        let e =
            run(&c, input(b"x"), Format::Png, &opts, far, None).expect_err("png is not isolated");
        assert_eq!(e.kind, ErrorKind::Internal);
        assert_eq!(e.detail, "format is not isolated");
    }

    #[test]
    fn a_missing_executable_is_an_internal_error_and_frees_its_slot() {
        let c = WorkerCmd::for_exe(PathBuf::from("/definitely/not/here"));
        let opts = DecodeOptions::default();
        for _ in 0..(MAX_CHILDREN + 2) {
            let far = Instant::now() + Duration::from_secs(5);
            let e = run(&c, input(b"x"), Format::Svg, &opts, far, None).expect_err("no exe");
            assert_eq!(e.kind, ErrorKind::Internal);
            assert!(e.detail.starts_with("decode worker spawn"), "{}", e.detail);
        }
    }

    // ------------------------------------------------------------ 유닉스: `/bin/sh`·`/bin/sleep`을 가짜 자식으로

    #[cfg(unix)]
    mod unix {
        use super::*;
        use std::path::Path;

        /// 자식 자리는 프로세스 전체(전역)에서 둘뿐이라 자식을 실제로 띄우는 시험은 하나씩 돈다(안 그러면 서로 자리를 기다리다 시한이 지난다).
        fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
            static LOCK: Mutex<()> = Mutex::new(());
            LOCK.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn ms(n: u64) -> Duration {
            Duration::from_millis(n)
        }

        fn sh(script: &str, arg: Option<&Path>) -> WorkerCmd {
            let mut args: Vec<OsString> = ["-c", script, "sh"].map(OsString::from).to_vec();
            args.extend(arg.map(|a| a.as_os_str().to_owned()));
            WorkerCmd {
                exe: PathBuf::from("/bin/sh"),
                args,
                extra_env: Vec::new(),
            }
        }

        fn sleeper() -> WorkerCmd {
            WorkerCmd {
                exe: PathBuf::from("/bin/sleep"),
                args: vec![OsString::from("30")],
                extra_env: Vec::new(),
            }
        }

        /// 시험용 임시 폴더: `target/eval-tmp/` 아래, 끝나면 지운다.
        struct Scratch(PathBuf);

        impl Scratch {
            fn new(name: &str) -> Self {
                let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../target/eval-tmp")
                    .join(format!("isolate-unit-{}-{name}", std::process::id()));
                let _ = std::fs::create_dir_all(&dir);
                Self(dir)
            }
        }

        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        fn gone(pid: u32) -> bool {
            Command::new("/bin/ps")
                .args(["-o", "stat=", "-p", &pid.to_string()])
                .output()
                .is_ok_and(|o| o.stdout.iter().all(u8::is_ascii_whitespace))
        }

        fn fast(measure: fn(u32) -> Option<u64>) -> Watching {
            Watching {
                measure,
                every: ms(5),
                blind_after: 3,
                blind_limit: ms(300),
            }
        }

        fn watched(w: &Watching, within: Duration) -> (ViewerError, Duration) {
            let t = Instant::now();
            let e = run_with(
                w,
                &sleeper(),
                input(b"x"),
                Format::Svg,
                &DecodeOptions::default(),
                t + within,
                None,
            )
            .expect_err("a sleeping child never answers");
            (e, t.elapsed())
        }

        // ---- L1

        #[test]
        fn a_grandchild_holding_the_pipes_cannot_stall_run() {
            let _only = one_at_a_time();
            // 자식은 응답 없이 곧 끝나고, 손자(4초 잠)가 stdout을 쥔 채 남는다: 읽기 스레드는 그동안 EOF를 못 받는다.
            let c = sh("cat >/dev/null; (exec sleep 4) & exit 0", None);
            let t = Instant::now();
            let far = t + ms(500);
            let e = run(
                &c,
                input(b"x"),
                Format::Svg,
                &DecodeOptions::default(),
                far,
                None,
            )
            .expect_err("no reply");
            let took = t.elapsed();
            assert!(
                took < ms(1500),
                "run waited for the grandchild: {took:?} ({e})"
            );
        }

        #[test]
        fn killing_the_child_takes_its_process_group_with_it() {
            let _only = one_at_a_time();
            let dir = Scratch::new("group");
            let file = dir.0.join("grandchild.pid");
            // 손자(잠 30초)를 같은 그룹에 두고 자식은 멈춘다. 시한에 죽이면 그룹 전체가 사라져야 한다.
            let c = sh("sleep 30 & echo $! > \"$1\"; exec sleep 30", Some(&file));
            let t = Instant::now();
            let far = t + ms(500);
            let e = run(
                &c,
                input(b"x"),
                Format::Svg,
                &DecodeOptions::default(),
                far,
                None,
            )
            .expect_err("hangs");
            assert_eq!(e.kind, ErrorKind::Timeout, "{e}");
            assert!(t.elapsed() < ms(1500), "{:?}", t.elapsed());
            let pid: u32 = std::fs::read_to_string(&file)
                .expect("the grandchild wrote its pid")
                .trim()
                .parse()
                .expect("a pid");
            let end = Instant::now() + Duration::from_secs(2);
            while !gone(pid) && Instant::now() < end {
                thread::sleep(ms(10));
            }
            let alive = !gone(pid);
            // 시험이 실패해도 고아를 남기지 않는다.
            let _ = Command::new("/bin/kill").arg(pid.to_string()).output();
            assert!(!alive, "the grandchild {pid} outlived the kill");
        }

        // ---- L5

        #[test]
        fn the_child_starts_in_the_root_folder_not_a_temp_folder() {
            let _only = one_at_a_time();
            let dir = Scratch::new("cwd");
            let file = dir.0.join("cwd.txt");
            let c = sh("pwd > \"$1\"; cat >/dev/null", Some(&file));
            let far = Instant::now() + Duration::from_secs(5);
            let _ = run(
                &c,
                input(b"x"),
                Format::Svg,
                &DecodeOptions::default(),
                far,
                None,
            );
            let cwd = std::fs::read_to_string(&file).expect("the child wrote its cwd");
            assert_eq!(cwd.trim(), "/");
        }

        // ---- M2

        #[test]
        fn a_run_whose_measuring_keeps_failing_gets_a_short_limit_and_is_counted() {
            let _only = one_at_a_time();
            let before = diagnostics();
            let (e, took) = watched(&fast(|_| None), Duration::from_secs(3));
            assert_eq!(e.kind, ErrorKind::Timeout, "{e}");
            assert!(
                took >= ms(250) && took < ms(1200),
                "blind limit 300 ms, not the 3 s deadline: {took:?}"
            );
            let after = diagnostics();
            assert!(after.blind_runs > before.blind_runs, "{after:?}");
            assert!(
                after.rss_samples_failed >= before.rss_samples_failed + 3,
                "{before:?} -> {after:?}"
            );
        }

        #[test]
        fn a_healthy_measure_keeps_the_full_deadline() {
            let _only = one_at_a_time();
            let (e, took) = watched(&fast(|_| Some(1)), ms(700));
            assert_eq!(e.kind, ErrorKind::Timeout, "{e}");
            assert!(
                took >= ms(650),
                "cut short although measuring worked: {took:?}"
            );
        }

        #[test]
        fn failures_that_are_not_consecutive_never_go_blind() {
            let _only = one_at_a_time();
            // 3번에 2번 실패: 연속 3회가 한 번도 없다.
            static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            fn flaky(_: u32) -> Option<u64> {
                (CALLS.fetch_add(1, Ordering::Relaxed) % 3 == 2).then_some(1)
            }
            let (_, took) = watched(&fast(flaky), ms(700));
            assert!(
                took >= ms(650),
                "went blind on scattered failures: {took:?}"
            );
        }
    }
}
