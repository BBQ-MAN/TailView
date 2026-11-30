//! 꼬리보기 명령줄 도구(M13 #L7). 변환 알맹이는 코어(`tailview_core::convert`)이고 여기는 인자·출력·종료 코드뿐이다.
//!
//! 종료 코드: 0 모두 성공(건너뜀 포함), 1 일부 실패, 2 사용법 오류, 3 취소·중단(연속 쓰기 실패로 멈춤 포함).

pub mod args;
mod os_cmd;
mod output;
mod text;
pub mod trash;

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;
use tailview_core::convert::{
    BatchError, BatchReport, ConvertEnv, ConvertJob, ConvertTask, Event, MAX_BATCH_ITEMS,
    PlanAction, StopReason, clean_stale_temps, collect_inputs, plan_batch,
};
use tailview_core::{CancelToken, ErrorKind, Isolation, Lang, Trasher, ViewerError};

/// 종료 코드.
pub const EXIT_OK: i32 = 0;
pub const EXIT_PARTIAL: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_STOPPED: i32 = 3;

/// 환경 변수 조회(시험이 가짜를 넣는다).
pub type EnvFn<'a> = &'a dyn Fn(&str) -> Option<OsString>;

/// 사용법 오류·`--help` 출력에 쓸 언어: `--lang` > `TAILVIEW_LANG` > `LC_ALL`·`LC_MESSAGES`·`LANG` > 한국어. 영어가 아닌 다른 언어
/// 로캘은 영어, `C`·`POSIX`·빈 값·`ko`는 한국어(UI의 규칙과 같다).
fn pick_lang(args: &[OsString], env: EnvFn) -> Lang {
    let mut it = args.iter().map(|a| a.to_string_lossy().into_owned());
    let mut flag = None;
    while let Some(a) = it.next() {
        if a == "--" {
            break;
        }
        if let Some(v) = a.strip_prefix("--lang=") {
            flag = Some(v.to_owned());
        } else if a == "--lang" {
            flag = it.next();
        }
    }
    let tag = flag
        .or_else(|| env("TAILVIEW_LANG").map(|v| v.to_string_lossy().into_owned()))
        .or_else(|| {
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .iter()
                .filter_map(|k| env(k))
                .map(|v| v.to_string_lossy().into_owned())
                .find(|v| !v.trim().is_empty())
        })
        .unwrap_or_default();
    let t = tag.trim().to_ascii_lowercase();
    if t.is_empty() || t == "c" || t == "posix" || t.starts_with("c.") || t.starts_with("ko") {
        Lang::Ko
    } else {
        Lang::En
    }
}

/// 명령줄의 변환 환경. 이 실행 파일은 뷰어처럼 자기를 `--decode-worker`로 다시 띄우는 자식을 모르므로 격리는 `InProcess`다:
/// 기능 `svg`·`avif`를 켠 빌드에서도 SVG·AVIF 입력은 같은 프로세스에서 풀지 않고 "지원 안 함"으로 거부된다(보안 M-3).
/// 도는 동안 화면 보호기·잠자기를 막는다.
pub fn product_env(trasher: Option<Arc<dyn Trasher>>) -> ConvertEnv {
    let mut env = ConvertEnv::new().with_keep_awake(true);
    env.isolation = Isolation::InProcess;
    match trasher {
        Some(t) => env.with_trasher(t),
        None => env,
    }
}

/// 쓰기 오류를 기억하는 stdout 포장(`--json` 문서가 못 나가도 종료 코드가 0이면 안 된다).
struct Tracked<'a> {
    inner: &'a mut dyn Write,
    failed: bool,
}

impl Write for Tracked<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.inner.write(buf).inspect_err(|_| self.failed = true)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush().inspect_err(|_| self.failed = true)
    }
}

/// 인자를 해석하고 실행한다. 반환값이 종료 코드다.
pub fn run(
    args: &[OsString],
    env: EnvFn,
    cancel: &CancelToken,
    trasher: Option<Arc<dyn Trasher>>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    // `TAILVIEW_KEEP_AWAKE=0`이면 화면 보호기를 막지 않는다(이진을 부르는 시험이 진짜 `caffeinate`를 띄우지 않게).
    let keep_awake = !matches!(env("TAILVIEW_KEEP_AWAKE"), Some(v) if v == "0");
    let cenv = product_env(trasher).with_keep_awake(keep_awake);
    run_with_env(args, env, cancel, cenv, out, err)
}

/// `run`과 같되 변환 환경을 받는다(시험이 가짜 파일 시스템·휴지통을 끼운다). stdout 쓰기가 실패하면 성공(0)도 1로 바꾼다.
pub fn run_with_env(
    args: &[OsString],
    env: EnvFn,
    cancel: &CancelToken,
    cenv: ConvertEnv,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut tracked = Tracked {
        inner: out,
        failed: false,
    };
    let code = run_inner(args, env, cancel, cenv, &mut tracked, err);
    if tracked.failed && code == EXIT_OK {
        EXIT_PARTIAL
    } else {
        code
    }
}

fn run_inner(
    args: &[OsString],
    env: EnvFn,
    cancel: &CancelToken,
    cenv: ConvertEnv,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let lang = pick_lang(args, env);
    match args::parse(args) {
        Ok(args::Invocation::Help) => {
            let _ = out.write_all(
                match lang {
                    Lang::Ko => text::HELP_KO,
                    Lang::En => text::HELP_EN,
                }
                .as_bytes(),
            );
            EXIT_OK
        }
        Ok(args::Invocation::Version) => {
            let _ = writeln!(out, "tailview-cli {}", tailview_core::version());
            EXIT_OK
        }
        Ok(args::Invocation::OsIntegration(o)) => os_cmd::run(&o, lang, out, err),
        Ok(args::Invocation::Convert(c)) => {
            let lang = c.lang.unwrap_or(lang);
            execute(*c, lang, cenv, cancel, out, err)
        }
        Err(e) => {
            let _ = writeln!(err, "{}", text::usage_error(lang, &e));
            EXIT_USAGE
        }
    }
}

/// 남은 임시 파일을 이만큼 지나면 치운다(다른 프로세스가 쓰는 중인 것은 최근 수정이라 건드리지 않는다).
const STALE_TEMP_AGE: Duration = Duration::from_secs(600);

/// 이 일감이 파일을 쓸 폴더들(출력 폴더, 없으면 입력들의 폴더).
fn output_dirs(job: &ConvertJob) -> BTreeSet<PathBuf> {
    match &job.out_dir {
        Some(d) => BTreeSet::from([d.clone()]),
        None => job
            .inputs
            .iter()
            .map(|p| match p.parent() {
                Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
                _ => PathBuf::from("."),
            })
            .collect(),
    }
}

fn exit_for(report: &BatchReport, problems: usize, truncated: bool) -> i32 {
    let s = report.summary();
    if report.stopped.is_some() {
        EXIT_STOPPED
    } else if s.failed + s.trash_failed + s.aborted + problems > 0 || truncated {
        EXIT_PARTIAL
    } else {
        EXIT_OK
    }
}

/// 일감을 시작하지 못했을 때(출력 폴더 오류·옵션) 알리고 종료 코드를 돌려준다.
fn batch_error(
    lang: Lang,
    json: bool,
    e: &BatchError,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (code, kind, exit) = match e {
        BatchError::OutDir(v) => ("out_dir", v.clone(), EXIT_PARTIAL),
        BatchError::Options(_) => (
            "options",
            ViewerError::new(ErrorKind::BadName, "option"),
            EXIT_USAGE,
        ),
        BatchError::TooManyItems => (
            "too_many_items",
            ViewerError::new(ErrorKind::TooLarge, "items"),
            EXIT_USAGE,
        ),
        BatchError::Cancelled => (
            "cancelled",
            ViewerError::new(ErrorKind::Cancelled, "cancelled"),
            EXIT_STOPPED,
        ),
        BatchError::Internal => (
            "internal",
            ViewerError::new(ErrorKind::Internal, "batch"),
            EXIT_PARTIAL,
        ),
    };
    if json {
        let _ = writeln!(out, "{}", output::json_error(lang, code, &kind, exit));
    } else {
        let why = text::reason(lang, kind.kind);
        let line = match e {
            BatchError::OutDir(_) => text::bi(
                lang,
                format!("출력 폴더를 쓸 수 없음: {why}"),
                format!("Cannot use the output folder: {why}"),
            ),
            other => text::bi(lang, format!("오류: {other}"), format!("Error: {other}")),
        };
        let _ = writeln!(err, "{line}");
    }
    exit
}

fn dry_run(
    job: &ConvertJob,
    problems: &[(PathBuf, ViewerError)],
    truncated: bool,
    c: &args::ConvertArgs,
    lang: Lang,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let plan = match plan_batch(job) {
        Ok(p) => p,
        Err(e) => return batch_error(lang, c.json, &e, out, err),
    };
    let rejects = plan
        .iter()
        .filter(|i| matches!(i.action, PlanAction::Reject(_)))
        .count();
    let code = if rejects + problems.len() > 0 || truncated {
        EXIT_PARTIAL
    } else {
        EXIT_OK
    };
    if c.json {
        let _ = writeln!(
            out,
            "{}",
            output::json_plan(lang, &plan, problems, truncated, code)
        );
        return code;
    }
    for p in problems {
        output::human_problem(lang, &p.0, &p.1, err);
    }
    for it in &plan {
        output::human_plan(lang, it, out, err);
    }
    let writes = plan
        .iter()
        .filter(|i| matches!(i.action, PlanAction::Write { .. }))
        .count();
    let skips = plan
        .iter()
        .filter(|i| matches!(i.action, PlanAction::Skip { .. }))
        .count();
    output::human_plan_summary(lang, (writes, skips, rejects), out);
    code
}

/// 해석을 마친 `convert`를 주어진 환경으로 실행한다(시험이 가짜 파일 시스템·휴지통을 끼운다).
pub fn execute(
    c: args::ConvertArgs,
    lang: Lang,
    env: ConvertEnv,
    cancel: &CancelToken,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let found = collect_inputs(&c.inputs, c.recursive, MAX_BATCH_ITEMS, cancel);
    let (problems, truncated) = (found.problems, found.truncated);
    let job = ConvertJob {
        inputs: found.files,
        out_dir: c.out_dir.clone(),
        options: c.options.clone(),
    };
    if c.dry_run {
        return dry_run(&job, &problems, truncated, &c, lang, out, err);
    }
    // 비정상 종료가 남긴 낡은 임시 파일을 치운다(신호 처리 없이 취소를 대신한다).
    for dir in output_dirs(&job) {
        clean_stale_temps(&dir, STALE_TEMP_AGE);
    }
    let Ok(task) = ConvertTask::spawn_with(job, env, Arc::new(|| {}), cancel.clone()) else {
        let _ = writeln!(
            err,
            "{}",
            text::bi(
                lang,
                "작업 스레드를 만들지 못함".into(),
                "Could not start a worker thread".into()
            )
        );
        return EXIT_PARTIAL;
    };
    if !c.json {
        for p in &problems {
            output::human_problem(lang, &p.0, &p.1, err);
        }
    }
    // 끝난 항목마다 바로 보여 준다(채널은 일감이 끝나 보내는 쪽이 닫히면 끝난다).
    loop {
        match task.events().recv_timeout(Duration::from_millis(25)) {
            Ok(Event::Item { report, .. }) if !c.json => {
                output::human_item(lang, &report, out, err)
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let mut report = match task.take_report() {
        Some(Ok(r)) => r,
        Some(Err(e)) => return batch_error(lang, c.json, &e, out, err),
        None => {
            let _ = writeln!(
                err,
                "{}",
                text::bi(lang, "내부 오류".into(), "Internal error".into())
            );
            return EXIT_PARTIAL;
        }
    };
    // 취소됐는데 모은 파일이 없다(폴더 훑기가 멈췄다): 빈 성공이 아니라 취소다.
    if report.stopped.is_none() && cancel.is_cancelled() && report.items.is_empty() {
        report.stopped = Some(StopReason::Cancelled);
    }
    let code = exit_for(&report, problems.len(), truncated);
    if c.json {
        let _ = writeln!(
            out,
            "{}",
            output::json_report(lang, &report, &problems, truncated, code)
        );
        return code;
    }
    if report.items.is_empty() && problems.is_empty() {
        let _ = writeln!(
            out,
            "{}",
            text::bi(
                lang,
                "변환할 파일이 없습니다".into(),
                "Nothing to convert".into()
            )
        );
        return code;
    }
    output::human_summary(lang, &report.summary(), problems.len(), report.stopped, out);
    code
}

#[cfg(test)]
mod tests_run;
