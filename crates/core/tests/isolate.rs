//! 하위 프로세스 격리 러너 시험(T2~T6, 적대적 입출력). `harness = false`: 이 바이너리가 자기 `main`에서 `--decode-worker`를 보면 가짜 자식이 된다.
//! libtest를 쓰면 자식 stdout에 "running 1 test"가 섞여 운영 프로토콜(머리가 곧바로 `TVR1`)을 느슨하게 만들어야 한다(D-181).
//! 가짜 동작은 환경 변수 `TV_FAKE`로 고르고, 응답은 우리 인코더가 아니라 이 파일이 손으로 짠다(인코더 버그가 시험을 같이 속이지 않게).
//! 시험용 임시 파일은 `target/eval-tmp/isolate-<pid>/` 아래에만 만들고 끝나면 지운다.

// 코어 시험용 AVIF 조립기·AV1 벡터를 그대로 쓴다(저장소에 파일을 더 두지 않는다, docs/assets.md). 안 쓰는 항목이 많아 dead_code를 허용한다.
#[cfg(feature = "avif")]
#[allow(dead_code)]
#[path = "../src/decode/testgen_avif.rs"]
mod testgen_avif;
#[cfg(feature = "avif")]
#[allow(dead_code)]
#[path = "../src/decode/testvec_avif.rs"]
mod testvec_avif;

#[cfg(any(feature = "svg", feature = "avif"))]
fn main() -> std::process::ExitCode {
    imp::main()
}

#[cfg(not(any(feature = "svg", feature = "avif")))]
fn main() {
    println!("isolate tests need feature `svg` or `avif`: skipped");
}

#[cfg(any(feature = "svg", feature = "avif"))]
mod imp {
    use std::ffi::OsString;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};
    use tailview_core::cancel::CancelToken;
    use tailview_core::decode::{DecodeOptions, Format};
    use tailview_core::error::{ErrorKind, ViewerError};
    use tailview_core::isolate::{
        Expect, Isolated, MAX_CHILDREN, WorkerCmd, rss_kib, run, worker_main,
        worker_main_with_timeout,
    };
    use tailview_core::{
        DecodeService, Demand, DemandItem, Isolation, Level, Limits, MemoryBudget, Outcome,
        Priority, ServiceConfig, SourceId,
    };

    type T = Result<(), String>;
    type Case = (&'static str, fn(&Path) -> T);

    macro_rules! ensure {
        ($c:expr, $($m:tt)+) => {
            if !$c {
                return Err(format!($($m)+));
            }
        };
    }

    pub fn main() -> ExitCode {
        if std::env::args_os()
            .nth(1)
            .is_some_and(|a| a == "--decode-worker")
        {
            return fake_worker();
        }
        let filter = std::env::args().skip(1).find(|a| !a.starts_with('-'));
        let root = scratch_root();
        let tests: &[Case] = &[
            ("t2_a_hung_child_times_out_and_is_reaped", t2_hang),
            (
                "t2_a_child_that_read_everything_and_hangs_times_out",
                t2_hang_after_read,
            ),
            ("t2_slots_are_returned_after_kills", t2_slots_returned),
            (
                "t3_a_child_growing_past_one_gib_is_killed_as_too_large",
                t3_fill,
            ),
            ("t4_lying_children_become_internal_errors", t4_lies),
            (
                "t4_a_child_that_dies_mid_response_is_a_crash",
                t4_mid_response_death,
            ),
            ("t4_an_infinite_stream_is_cut_off_quickly", t4_streams),
            ("t4_stdout_noise_breaks_the_protocol_on_purpose", t4_noise),
            (
                "t4_a_failure_the_child_reports_passes_through",
                t4_reported_failure,
            ),
            (
                "t4_input_side_a_big_input_never_wedges_the_parent",
                t4_big_input,
            ),
            (
                "t4_exit_status_decides_between_crash_and_protocol",
                t4_exit_status,
            ),
            ("t5_cancel_kills_the_child_fast", t5_cancel),
            (
                "t5_cancelled_before_start_spawns_nothing",
                t5_cancel_before_start,
            ),
            (
                "t6_eight_requests_never_run_more_than_two_children",
                t6_concurrency,
            ),
            (
                "t6_waiting_for_a_slot_obeys_deadline_and_cancel",
                t6_slot_wait,
            ),
            ("env_and_cwd_are_cleaned", env_cleaned),
            ("l7_a_worker_process_cannot_start_workers", l7_no_recursion),
            (
                "l2_a_result_beyond_the_expected_output_is_rejected",
                l2_expected_output,
            ),
            #[cfg(feature = "svg")]
            (
                "l2_the_service_derives_the_expected_output_from_the_plan",
                l2_service_plan,
            ),
            (
                "m1_background_runs_cannot_take_every_child_slot",
                m1_background_slots,
            ),
            #[cfg(feature = "svg")]
            (
                "m1_time_bomb_thumbnails_do_not_delay_the_main_view",
                m1_thumbnail_bombs,
            ),
            #[cfg(feature = "svg")]
            (
                "m1_prefetch_work_cannot_starve_the_visible_image",
                m1_prefetch,
            ),
            #[cfg(feature = "svg")]
            (
                "m1_a_thumbnail_service_cuts_its_children_short",
                m1_isolated_timeout,
            ),
            ("the_child_has_its_own_deadline", child_self_deadline),
            ("a_success_round_trips_through_a_real_process", round_trip),
            #[cfg(feature = "svg")]
            ("real_worker_svg_matches_the_same_process_result", real_svg),
            #[cfg(feature = "svg")]
            ("real_worker_garbage_is_a_failure_not_a_crash", real_garbage),
            ("iso3_only_svg_and_avif_go_through_the_worker", iso3_routing),
            (
                "iso3_a_hung_child_times_out_in_the_service_without_a_stuck_worker",
                iso3_timeout,
            ),
            (
                "iso3_cancelling_in_the_service_kills_the_child",
                iso3_cancel,
            ),
            #[cfg(feature = "svg")]
            (
                "iso3_svg_through_the_service_matches_the_same_process",
                iso3_svg_identical,
            ),
            #[cfg(feature = "avif")]
            (
                "iso3_avif_through_the_service_matches_the_same_process",
                iso3_avif_identical,
            ),
            #[cfg(feature = "svg")]
            (
                "t1_a_702_byte_nested_filter_svg_cannot_hurt_the_app",
                t1_nested_filter_svg,
            ),
            #[cfg(feature = "avif")]
            (
                "t1_a_one_byte_corrupted_avif_cannot_hurt_the_app",
                t1_corrupted_avif,
            ),
        ];
        let mut failed = 0;
        let mut ran = 0;
        for (name, f) in tests {
            if filter.as_deref().is_some_and(|f2| !name.contains(f2)) {
                continue;
            }
            ran += 1;
            let dir = root.join(name);
            let made = std::fs::create_dir_all(&dir);
            let started = Instant::now();
            let r = made.map_err(|e| e.to_string()).and_then(|()| f(&dir));
            match r {
                Ok(()) => println!("test {name} ... ok ({} ms)", started.elapsed().as_millis()),
                Err(why) => {
                    failed += 1;
                    println!("test {name} ... FAILED\n    {why}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&root);
        println!(
            "\ntest result: {}. {} run; {failed} failed",
            if failed == 0 { "ok" } else { "FAILED" },
            ran
        );
        if failed == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }

    fn scratch_root() -> PathBuf {
        // CARGO_MANIFEST_DIR = crates/core → 저장소 루트의 target/eval-tmp.
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/eval-tmp")
            .join(format!("isolate-{}", std::process::id()))
    }

    // ------------------------------------------------------------------ 가짜 자식

    /// 손으로 짠 성공 응답(2x2): 마법 + 상태 + w h sw sh + 수준·방향·전달·채널 + icc 길이 + 픽셀 길이 + 픽셀.
    fn good_response() -> Vec<u8> {
        let mut v = b"TVR1".to_vec();
        v.push(0);
        for n in [2u32, 2, 2, 2] {
            v.extend(n.to_le_bytes());
        }
        v.extend([0, 1, 0, 4]);
        v.extend(0u32.to_le_bytes());
        v.extend(16u64.to_le_bytes());
        v.extend((0..16u8).map(|i| i * 3));
        v
    }

    fn failure_response(kind: u8, detail: &[u8]) -> Vec<u8> {
        let mut v = b"TVR1".to_vec();
        v.push(1);
        v.push(kind);
        v.extend(u16::try_from(detail.len()).unwrap_or(0).to_le_bytes());
        v.extend(detail);
        v
    }

    /// 머리만(본문 없음): 크기·길이 주장을 바꿔 적대적 응답을 만든다.
    fn header(w: u32, h: u32, pixel_len: u64, icc_len: u32) -> Vec<u8> {
        let mut v = b"TVR1".to_vec();
        v.push(0);
        for n in [w, h, w, h] {
            v.extend(n.to_le_bytes());
        }
        v.extend([0, 1, 0, 4]);
        v.extend(icc_len.to_le_bytes());
        v.extend(pixel_len.to_le_bytes());
        v
    }

    fn drain_stdin() {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
    }

    fn sleep_forever() -> ! {
        loop {
            thread::sleep(Duration::from_secs(1));
        }
    }

    fn send(bytes: &[u8]) {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(bytes);
        let _ = out.flush();
    }

    /// 읽기가 영영 끝나지 않는 stdin(자체 시한 시험).
    struct Stuck;
    impl Read for Stuck {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            sleep_forever()
        }
    }

    fn fake_worker() -> ExitCode {
        // 시험이 죽어도 고아가 남지 않게: 어떤 가짜 자식도 60초 뒤에는 끝난다.
        thread::spawn(|| {
            thread::sleep(Duration::from_secs(60));
            std::process::exit(9);
        });
        let mode = std::env::var("TV_FAKE").unwrap_or_default();
        let dir = std::env::var_os("TV_DIR").map(PathBuf::from);
        let pid = std::process::id();
        if let Some(d) = &dir {
            let _ = std::fs::write(d.join(format!("{pid}.pid")), b"");
        }
        match mode.as_str() {
            "ok" => {
                drain_stdin();
                send(&good_response());
            }
            "real" => {
                return exit_code(worker_main(
                    std::io::stdin().lock(),
                    std::io::stdout().lock(),
                ));
            }
            "real_short" => {
                return exit_code(worker_main_with_timeout(
                    Stuck,
                    std::io::stdout().lock(),
                    Duration::from_millis(300),
                ));
            }
            "abort" => std::process::abort(),
            "abort_after_read" => {
                drain_stdin();
                std::process::abort();
            }
            "hang" => sleep_forever(),
            "hang_after_read" => {
                drain_stdin();
                sleep_forever();
            }
            "fill" => {
                drain_stdin();
                // 압축 가능한 페이지(0으로 찬 것)는 macOS 메모리 압축기가 줄여 RSS에 안 잡힌다(측정: 부하 있는 기계에서 상한을 못 넘음). 무작위 1 MiB를 복사해 채운다.
                let mut seed = 0x9E37_79B9_7F4A_7C15u64;
                let random: Vec<u8> = (0..1 << 20)
                    .map(|_| {
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        (seed >> 24) as u8
                    })
                    .collect();
                let mut keep: Vec<Vec<u8>> = Vec::new();
                for _ in 0..32 {
                    let mut chunk = Vec::with_capacity(64 << 20);
                    for _ in 0..64 {
                        chunk.extend_from_slice(&random);
                    }
                    keep.push(chunk);
                    thread::sleep(Duration::from_millis(20));
                }
                // 다 채운 뒤에도 페이지를 계속 읽어 뜨겁게 둔다(시스템이 메모리를 아쉬워해도 RSS가 내려가지 않게).
                loop {
                    let touched: u64 = keep
                        .iter()
                        .map(|c| c.iter().step_by(4096).map(|b| u64::from(*b)).sum::<u64>())
                        .sum();
                    std::hint::black_box(touched);
                    thread::sleep(Duration::from_millis(50));
                }
            }
            "slow_ok" => {
                drain_stdin();
                if let Some(d) = &dir {
                    let run = d.join(format!("{pid}.run"));
                    let _ = std::fs::write(&run, b"");
                    thread::sleep(Duration::from_millis(400));
                    let _ = std::fs::remove_file(run);
                }
                send(&good_response());
            }
            "big" => {
                // 한도 안(64x64)이지만 작은 계획보다 큰 결과(L2).
                drain_stdin();
                let mut v = header(64, 64, 64 * 64 * 4, 0);
                v.extend(std::iter::repeat_n(7u8, 64 * 64 * 4));
                send(&v);
            }
            "by_input" => {
                // 입력에 `HANG`이 들어 있으면 멈추고, 아니면 정상 응답(한 서비스 안에서 문서마다 다르게 굴게).
                let mut all = Vec::new();
                let _ = std::io::stdin().lock().read_to_end(&mut all);
                if all.windows(4).any(|w| w == b"HANG") {
                    sleep_forever();
                }
                send(&good_response());
            }
            "recurse" => {
                // 자식이 자식을 띄우려 하면 거부되어야 한다(L7). 결과는 파일에 적는다.
                drain_stdin();
                let exe = std::env::current_exe().unwrap_or_default();
                let r = run(
                    &WorkerCmd::for_exe(exe),
                    Arc::new(b"x".to_vec()),
                    Format::Svg,
                    &DecodeOptions::default(),
                    Instant::now() + Duration::from_secs(5),
                    None,
                );
                if let Some(d) = &dir {
                    let line = match r {
                        Ok(_) => "ok".to_owned(),
                        Err(e) => format!("{:?}|{}", e.kind, e.detail),
                    };
                    let _ = std::fs::write(d.join("recurse.txt"), line);
                }
                send(&good_response());
            }
            "silent0" => drain_stdin(),
            "silent7" => {
                drain_stdin();
                return ExitCode::from(7);
            }
            "fail_corrupt" => {
                drain_stdin();
                send(&failure_response(7, b"bad pixels"));
            }
            "fail_cancelled" => {
                drain_stdin();
                send(&failure_response(11, b"pretend the parent cancelled"));
            }
            "fail_unknown_kind" => {
                drain_stdin();
                send(&failure_response(250, b"x"));
            }
            "noise_then_ok" => {
                drain_stdin();
                send(b"\nrunning 1 test\n");
                send(&good_response());
            }
            "giant" => {
                drain_stdin();
                send(&header(u32::MAX, u32::MAX, u64::MAX, 0));
            }
            "giant_in_cap" => {
                // 한 변 상한 안이지만 픽셀 수·버퍼 상한을 넘는다(16384² × 4 = 1 GiB).
                drain_stdin();
                send(&header(16_384, 16_384, 16_384 * 16_384 * 4, 0));
            }
            "giant_icc" => {
                drain_stdin();
                send(&header(2, 2, 16, u32::MAX));
            }
            "wrong_len" => {
                drain_stdin();
                send(&header(2, 2, 15, 0));
            }
            "trailing" => {
                drain_stdin();
                let mut v = good_response();
                v.push(0);
                send(&v);
            }
            "truncated" => {
                drain_stdin();
                let v = good_response();
                send(v.get(..v.len() - 1).unwrap_or_default());
            }
            "bad_magic" => {
                drain_stdin();
                let mut v = good_response();
                if let Some(b) = v.get_mut(0) {
                    *b = b'X';
                }
                send(&v);
            }
            "half_then_abort" => {
                drain_stdin();
                let v = good_response();
                send(v.get(..v.len() / 2).unwrap_or_default());
                std::process::abort();
            }
            "half_then_exit0" => {
                drain_stdin();
                let v = good_response();
                send(v.get(..v.len() / 2).unwrap_or_default());
            }
            "flood_after_ok" => {
                drain_stdin();
                send(&good_response());
                let zeros = [0u8; 65_536];
                loop {
                    send(&zeros);
                }
            }
            "giant_then_stream" => {
                drain_stdin();
                send(&header(u32::MAX, u32::MAX, u64::MAX, 0));
                let zeros = [0u8; 65_536];
                loop {
                    send(&zeros);
                }
            }
            "env" => {
                drain_stdin();
                if let Some(d) = &dir {
                    let names: Vec<String> = std::env::vars_os()
                        .map(|(k, _)| k.to_string_lossy().into_owned())
                        .collect();
                    let cwd = std::env::current_dir()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let _ =
                        std::fs::write(d.join("env.txt"), format!("{}\n{cwd}", names.join(",")));
                }
                send(&good_response());
            }
            _ => return ExitCode::from(64),
        }
        ExitCode::SUCCESS
    }

    fn exit_code(code: i32) -> ExitCode {
        ExitCode::from(u8::try_from(code).unwrap_or(1))
    }

    // ------------------------------------------------------------------ 도우미

    fn cmd(mode: &str, dir: &Path) -> WorkerCmd {
        let exe = std::env::current_exe().unwrap_or_default();
        let mut c = WorkerCmd::for_exe(exe);
        c.extra_env
            .push((OsString::from("TV_FAKE"), OsString::from(mode)));
        c.extra_env
            .push((OsString::from("TV_DIR"), dir.as_os_str().to_owned()));
        c
    }

    fn go(
        mode: &str,
        dir: &Path,
        input: &[u8],
        within: Duration,
    ) -> (Result<Isolated, ViewerError>, Duration) {
        go_with(&cmd(mode, dir), input, &DecodeOptions::default(), within)
    }

    fn go_with(
        c: &WorkerCmd,
        input: &[u8],
        opts: &DecodeOptions,
        within: Duration,
    ) -> (Result<Isolated, ViewerError>, Duration) {
        let t = Instant::now();
        let r = run(
            c,
            Arc::new(input.to_vec()),
            Format::Svg,
            opts,
            t + within,
            None,
        );
        (r, t.elapsed())
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn want_kind(r: Result<Isolated, ViewerError>, kind: ErrorKind) -> Result<ViewerError, String> {
        match r {
            Ok(_) => Err(format!("expected {kind:?}, got Ok")),
            Err(e) if e.kind == kind => Ok(e),
            Err(e) => Err(format!("expected {kind:?}, got {e}")),
        }
    }

    /// 우리 프로토콜 검사가 낸 `Internal`(기동 실패 같은 다른 `Internal`이 시험을 우연히 통과시키지 않게).
    fn want_protocol_error(r: Result<Isolated, ViewerError>) -> Result<ViewerError, String> {
        let e = want_kind(r, ErrorKind::Internal)?;
        if e.detail.starts_with("decode worker protocol") {
            Ok(e)
        } else {
            Err(format!(
                "Internal, but not from the protocol check: {}",
                e.detail
            ))
        }
    }

    /// 가짜 자식이 쓴 pid 파일들(시작한 자식 수만큼). 시작이 늦을 수 있어 잠깐 기다린다.
    fn pids(dir: &Path, at_least: usize) -> Vec<u32> {
        let t = Instant::now();
        loop {
            let found: Vec<u32> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .strip_suffix(".pid")
                        .and_then(|n| n.parse().ok())
                })
                .collect();
            if found.len() >= at_least || t.elapsed() > secs(2) {
                return found;
            }
            thread::sleep(ms(5));
        }
    }

    /// 프로세스가 아예 없다(좀비도 아님): `ps`가 아무것도 찍지 않는다. Windows는 실기기 항목.
    fn gone(pid: u32) -> bool {
        #[cfg(unix)]
        {
            std::process::Command::new("ps")
                .args(["-o", "stat=", "-p", &pid.to_string()])
                .output()
                .is_ok_and(|o| o.stdout.iter().all(u8::is_ascii_whitespace))
        }
        #[cfg(not(unix))]
        {
            let _ = pid;
            true
        }
    }

    fn all_gone(dir: &Path, at_least: usize) -> T {
        let ids = pids(dir, at_least);
        ensure!(
            ids.len() >= at_least,
            "expected {at_least} child pid files, found {}",
            ids.len()
        );
        for pid in ids {
            ensure!(gone(pid), "child {pid} is still there (or a zombie)");
        }
        Ok(())
    }

    // ------------------------------------------------------------------ T2 시간

    fn t2_hang(dir: &Path) -> T {
        let (r, took) = go("hang", dir, b"<svg/>", ms(300));
        let e = want_kind(r, ErrorKind::Timeout)?;
        ensure!(e.detail == "decode time limit", "detail {}", e.detail);
        ensure!(took >= ms(300) && took < ms(800), "took {took:?}");
        all_gone(dir, 1)
    }

    fn t2_hang_after_read(dir: &Path) -> T {
        let (r, took) = go("hang_after_read", dir, b"<svg/>", ms(300));
        want_kind(r, ErrorKind::Timeout)?;
        ensure!(took < ms(800), "took {took:?}");
        all_gone(dir, 1)
    }

    fn t2_slots_returned(dir: &Path) -> T {
        // 시한·취소로 끝난 자식이 자리를 돌려주지 않으면 세 번째부터 영영 막힌다.
        for _ in 0..(MAX_CHILDREN + 2) {
            let (r, _) = go("hang", dir, b"x", ms(100));
            want_kind(r, ErrorKind::Timeout)?;
        }
        let (r, took) = go("ok", dir, b"x", secs(5));
        r.map_err(|e| format!("slot leaked: {e}"))?;
        ensure!(took < secs(2), "took {took:?}");
        Ok(())
    }

    // ------------------------------------------------------------------ T3 메모리

    fn t3_fill(dir: &Path) -> T {
        if !cfg!(unix) {
            println!("    (skipped: Windows RSS is a device-checklist item)");
            return Ok(());
        }
        let (r, took) = go("fill", dir, b"x", secs(25));
        let e = want_kind(r, ErrorKind::TooLarge)?;
        ensure!(e.detail.contains("memory"), "detail {}", e.detail);
        // 시한(25초)이 아니라 메모리 상한이 죽였다: 시한이었다면 `Timeout`이다. 부하 있는 기계에서 2~5초를 쟀다.
        ensure!(took < secs(15), "took {took:?}");
        all_gone(dir, 1)
    }

    // ------------------------------------------------------------------ T4 적대적 출력·입력

    fn t4_lies(dir: &Path) -> T {
        for mode in [
            "giant",
            "giant_in_cap",
            "giant_icc",
            "wrong_len",
            "trailing",
            "truncated",
            "bad_magic",
            "half_then_exit0",
            "silent0",
            "fail_cancelled",
            "fail_unknown_kind",
        ] {
            let (r, took) = go(mode, dir, b"x", secs(5));
            ensure!(took < secs(2), "{mode} took {took:?}");
            // 프로토콜 위반은 "decode worker protocol", 자식이 말한 종류(`fail_*`)는 그 문구를 그대로 가진다.
            if mode.starts_with("fail_") {
                want_kind(r, ErrorKind::Internal).map_err(|m| format!("{mode}: {m}"))?;
            } else {
                want_protocol_error(r).map_err(|m| format!("{mode}: {m}"))?;
            }
        }
        Ok(())
    }

    fn t4_mid_response_death(dir: &Path) -> T {
        // 응답 도중 abort: 비정상 종료라 원인은 입력이다.
        let (r, _) = go("half_then_abort", dir, b"x", secs(5));
        let e = want_kind(r, ErrorKind::Corrupt)?;
        ensure!(e.detail == "decoder process crashed", "{}", e.detail);
        let (r, _) = go("abort", dir, b"x", secs(5));
        want_kind(r, ErrorKind::Corrupt)?;
        let (r, _) = go("abort_after_read", dir, b"x", secs(5));
        want_kind(r, ErrorKind::Corrupt)?;
        Ok(())
    }

    fn t4_streams(dir: &Path) -> T {
        // 위반을 본 즉시 죽인다: 자식이 끝없이 써도(파이프가 가득 차 막히는 경우 포함) 시한까지 끌지 않는다.
        for mode in ["giant_then_stream", "flood_after_ok"] {
            let (r, took) = go(mode, dir, b"x", secs(10));
            want_protocol_error(r).map_err(|m| format!("{mode}: {m}"))?;
            ensure!(took < secs(2), "{mode} took {took:?}");
        }
        all_gone(dir, 2)
    }

    fn t4_noise(dir: &Path) -> T {
        // libtest 자기 재실행이 찍는 한 줄만으로도 응답은 거부된다: 시험 편의로 프로토콜을 느슨하게 하지 않았다는 증거.
        let (r, _) = go("noise_then_ok", dir, b"x", secs(5));
        want_protocol_error(r)?;
        Ok(())
    }

    fn t4_reported_failure(dir: &Path) -> T {
        let (r, _) = go("fail_corrupt", dir, b"x", secs(5));
        let e = want_kind(r, ErrorKind::Corrupt)?;
        ensure!(e.detail == "bad pixels", "{}", e.detail);
        Ok(())
    }

    fn t4_big_input(dir: &Path) -> T {
        // 25 MiB(SVG 입력 상한 20 MiB 이상)를 읽지 않는 자식에게: 쓰기 스레드가 막혀도 시한에 끝나고 kill이 쓰기를 푼다.
        let big = vec![b'a'; 25 << 20];
        let (r, took) = go("hang", dir, &big, ms(400));
        want_kind(r, ErrorKind::Timeout)?;
        ensure!(took < secs(2), "hang took {took:?}");
        // 입력을 읽기도 전에 죽는 자식: 쓰기는 EPIPE로 실패하고 결과는 비정상 종료다.
        let (r, took) = go("abort", dir, &big, secs(10));
        want_kind(r, ErrorKind::Corrupt)?;
        ensure!(took < secs(2), "abort took {took:?}");
        // 빈 입력도 요청은 간다(디코더가 거부할 일).
        let (r, _) = go("ok", dir, b"", secs(5));
        r.map_err(|e| format!("empty input: {e}"))?;
        all_gone(dir, 3)
    }

    fn t4_exit_status(dir: &Path) -> T {
        // 응답이 없고 종료 코드 0: 프로토콜 위반. 응답이 없고 0이 아님: 비정상 종료.
        let (r, _) = go("silent0", dir, b"x", secs(5));
        want_protocol_error(r)?;
        let (r, _) = go("silent7", dir, b"x", secs(5));
        want_kind(r, ErrorKind::Corrupt)?;
        Ok(())
    }

    // ------------------------------------------------------------------ T5 취소

    fn t5_cancel(dir: &Path) -> T {
        // 취소 → `run`이 돌아올 때까지(kill + wait 포함). 목표 50 ms. 대기 루프 주기는 5 ms, kill·wait는 1 ms 미만이지만 OS 타이머가 늦게 깨워 부하 3에서 중앙값 20~27 ms·최대 45 ms를 쟀다.
        // 시험은 **중앙값 ≤ 50 ms, 최댓값 ≤ 250 ms**로 건다: 중앙값이 설계 목표, 최댓값은 부하 있는 개발 기계의 스케줄러 지연 여유(측정 최대의 5배)이고 실제 값은 출력한다.
        let mut samples = Vec::new();
        for _ in 0..10 {
            let token = CancelToken::default();
            let opts = DecodeOptions {
                cancel: token.clone(),
                ..DecodeOptions::default()
            };
            let c = cmd("hang_after_read", dir);
            let (got, cancelled_at) = thread::scope(|s| {
                let h = s.spawn(|| go_with(&c, b"x", &opts, secs(20)));
                // 자식이 뜨고 입력을 읽는 중일 때까지 둔다.
                thread::sleep(ms(150));
                let at = Instant::now();
                token.cancel();
                (h.join(), at)
            });
            let (r, _) = got.map_err(|_| "runner thread panicked".to_owned())?;
            let lag = cancelled_at.elapsed();
            want_kind(r, ErrorKind::Cancelled)?;
            samples.push(lag);
        }
        samples.sort();
        let median = samples.get(samples.len() / 2).copied().unwrap_or_default();
        let max = samples.last().copied().unwrap_or_default();
        println!("    cancel to return: median {median:?}, max {max:?} (target 50 ms)");
        ensure!(median <= ms(50), "median {median:?}");
        ensure!(max <= ms(250), "max {max:?}");
        all_gone(dir, 10)
    }

    fn t5_cancel_before_start(dir: &Path) -> T {
        let token = CancelToken::default();
        token.cancel();
        let opts = DecodeOptions {
            cancel: token,
            ..DecodeOptions::default()
        };
        let (r, took) = go_with(&cmd("hang", dir), b"x", &opts, secs(5));
        want_kind(r, ErrorKind::Cancelled)?;
        ensure!(took < ms(100), "took {took:?}");
        ensure!(
            pids(dir, 0).is_empty(),
            "a child was started for an already cancelled job"
        );
        Ok(())
    }

    // ------------------------------------------------------------------ T6 자식 수

    fn t6_concurrency(dir: &Path) -> T {
        let done = AtomicUsize::new(0);
        let mut peak = 0;
        let outcomes = thread::scope(|s| {
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        let r = go("slow_ok", dir, b"x", secs(30)).0;
                        done.fetch_add(1, Ordering::SeqCst);
                        r
                    })
                })
                .collect();
            // 가짜 자식은 400 ms 동안 `<pid>.run` 파일을 둔다: 그 수가 동시에 살아 있는 자식 수다.
            // 시험 보호: 러너 스레드가 패닉해 `done`이 8에 못 닿아도 무한히 돌지 않는다.
            let guard = std::time::Instant::now();
            while done.load(Ordering::SeqCst) < 8 && guard.elapsed() < secs(120) {
                let live = std::fs::read_dir(dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|e| e.file_name().to_string_lossy().ends_with(".run"))
                    .count();
                peak = peak.max(live);
                thread::sleep(ms(3));
            }
            handles.into_iter().map(|h| h.join()).collect::<Vec<_>>()
        });
        for o in outcomes {
            o.map_err(|_| "runner thread panicked".to_owned())?
                .map_err(|e| format!("a queued request failed: {e}"))?;
        }
        println!("    peak concurrent children: {peak} (max {MAX_CHILDREN})");
        // 설계 3.7의 값 2를 시험이 따로 쥔다(상수를 바꿔도 시험이 같이 따라가 통과하지 않게).
        ensure!(
            MAX_CHILDREN == 2,
            "MAX_CHILDREN is {MAX_CHILDREN}, the design says 2"
        );
        ensure!(peak <= 2, "peak {peak} > 2");
        ensure!(
            peak == 2,
            "never reached 2 concurrent children (peak {peak}): the check proves nothing"
        );
        all_gone(dir, 8)
    }

    fn t6_slot_wait(dir: &Path) -> T {
        let hold_dir = dir.join("hold");
        std::fs::create_dir_all(&hold_dir).map_err(|e| e.to_string())?;
        thread::scope(|s| -> T {
            // 자리를 모두 쥔다.
            let holders: Vec<_> = (0..MAX_CHILDREN)
                .map(|_| s.spawn(|| go("hang", &hold_dir, b"x", ms(1500)).0))
                .collect();
            ensure!(
                pids(&hold_dir, MAX_CHILDREN).len() == MAX_CHILDREN,
                "holders did not start"
            );
            // 시한 안에 자리가 안 난다.
            let (r, took) = go("ok", dir, b"x", ms(300));
            let e = want_kind(r, ErrorKind::Timeout)?;
            ensure!(e.detail == "waiting for decode worker", "{}", e.detail);
            ensure!(took >= ms(300) && took < ms(700), "took {took:?}");
            // 기다리는 중 취소.
            let token = CancelToken::default();
            let opts = DecodeOptions {
                cancel: token.clone(),
                ..DecodeOptions::default()
            };
            let c = cmd("ok", dir);
            let (r, lag) = thread::scope(|s2| {
                let h = s2.spawn(|| go_with(&c, b"x", &opts, secs(20)).0);
                thread::sleep(ms(100));
                let at = Instant::now();
                token.cancel();
                (h.join(), at.elapsed())
            });
            want_kind(r.map_err(|_| "panicked".to_owned())?, ErrorKind::Cancelled)?;
            ensure!(lag < ms(250), "cancel while waiting took {lag:?}");
            // 기다린 요청은 자식을 시작하지도 않았다.
            ensure!(pids(dir, 0).is_empty(), "a waiting request started a child");
            for h in holders {
                let r = h.join().map_err(|_| "holder panicked".to_owned())?;
                want_kind(r, ErrorKind::Timeout)?;
            }
            Ok(())
        })?;
        // 자리가 모두 돌아왔다.
        let (r, _) = go("ok", dir, b"x", secs(5));
        r.map(|_| ())
            .map_err(|e| format!("slots not returned: {e}"))
    }

    // ------------------------------------------------------------------ 환경·시한·성공

    fn env_cleaned(dir: &Path) -> T {
        // 시험 프로세스의 환경을 바꾸지 않고(`set_var`은 unsafe), 부모에 이미 있는 변수가 자식에 새지 않는지 본다.
        ensure!(
            std::env::var_os("PATH").is_some(),
            "test needs PATH set in the parent"
        );
        let (r, _) = go("env", dir, b"x", secs(5));
        r.map_err(|e| e.to_string())?;
        let text = std::fs::read_to_string(dir.join("env.txt")).map_err(|e| e.to_string())?;
        let mut lines = text.lines();
        let names = lines.next().unwrap_or_default();
        let cwd = lines.next().unwrap_or_default();
        for leaked in ["PATH", "USER", "SHELL", "TMPDIR"] {
            ensure!(
                !names.split(',').any(|n| n == leaked),
                "{leaked} leaked into the child: {names}"
            );
        }
        // 허용 목록(OS별, L6) + 시험이 일부러 넘긴 둘 + 재귀 방지 표지(L7) 밖의 변수는 하나도 없다.
        // macOS: 이 시험 바이너리가 CoreFoundation을 링크하면(M16: delharc → chrono `clock` → iana-time-zone) CoreFoundation이
        // 자식 프로세스 안에서 스스로 `__CF_USER_TEXT_ENCODING`을 설정한다. 부모가 넘긴 것이 아니다(부모에서 지워도 나온다).
        let os: &[&str] = if cfg!(windows) {
            &["SystemRoot", "USERPROFILE"]
        } else if cfg!(target_os = "macos") {
            &["HOME", "__CF_USER_TEXT_ENCODING"]
        } else {
            &["HOME"]
        };
        for n in names.split(',').filter(|n| !n.is_empty()) {
            ensure!(
                os.contains(&n) || ["TV_FAKE", "TV_DIR", "TAILVIEW_DECODE_WORKER"].contains(&n),
                "unexpected variable {n} in the child: {names}"
            );
        }
        for must in ["TV_FAKE", "TAILVIEW_DECODE_WORKER"] {
            ensure!(
                names.split(',').any(|n| n == must),
                "{must} missing: {names}"
            );
        }
        // 작업 디렉터리는 항상 있고 남이 쓰지 못하는 곳(L5): 임시 폴더가 아니다. 유닉스는 `/`.
        let got = std::fs::canonicalize(cwd).map_err(|e| e.to_string())?;
        let temp = std::fs::canonicalize(std::env::temp_dir()).map_err(|e| e.to_string())?;
        ensure!(got != temp, "cwd {got:?} is the temp dir");
        if cfg!(unix) {
            let root = std::fs::canonicalize("/").map_err(|e| e.to_string())?;
            ensure!(got == root, "cwd {got:?} != /");
        }
        Ok(())
    }

    fn child_self_deadline(dir: &Path) -> T {
        // 부모 시한은 10초지만 자식이 300 ms에 스스로 끝난다(고아 대비): 종료 코드 3 = 비정상 종료.
        let (r, took) = go("real_short", dir, b"x", secs(10));
        want_kind(r, ErrorKind::Corrupt)?;
        ensure!(took < secs(3), "took {took:?}");
        Ok(())
    }

    fn round_trip(dir: &Path) -> T {
        let (r, _) = go("ok", dir, b"payload", secs(5));
        let got = r.map_err(|e| e.to_string())?;
        ensure!(got.channels == 4, "channels {}", got.channels);
        let px = got.image.still().ok_or("not still")?;
        ensure!(
            (px.width, px.height) == (2, 2),
            "{}x{}",
            px.width,
            px.height
        );
        ensure!(
            px.bytes == (0..16u8).map(|i| i * 3).collect::<Vec<u8>>(),
            "pixels differ"
        );
        ensure!(got.image.color.icc.is_none(), "unexpected icc");
        Ok(())
    }

    #[cfg(feature = "svg")]
    const SVG: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'>\
        <rect width='40' height='20' fill='#3366cc'/><circle cx='10' cy='10' r='6' fill='red' fill-opacity='0.5'/></svg>";

    #[cfg(feature = "svg")]
    fn real_svg(dir: &Path) -> T {
        use tailview_core::pixels::Level;
        let opts = DecodeOptions {
            level: Level::Screen,
            screen_max_side: 64,
            ..DecodeOptions::default()
        };
        let (r, _) = go_with(&cmd("real", dir), SVG, &opts, secs(20));
        let got = r.map_err(|e| e.to_string())?;
        // 같은 프로세스 경로(`decode`)와 비교한다(색 변환은 SVG에 ICC가 없어 일어나지 않는다).
        let direct = tailview_core::decode(SVG, &opts).map_err(|e| e.to_string())?;
        ensure!(
            got.image == direct,
            "isolated result differs from the same-process result"
        );
        ensure!(got.channels == 4, "channels {}", got.channels);
        Ok(())
    }

    #[cfg(feature = "svg")]
    fn real_garbage(dir: &Path) -> T {
        let (r, took) = go_with(
            &cmd("real", dir),
            b"not an svg at all",
            &DecodeOptions::default(),
            secs(20),
        );
        let e = r.err().ok_or("garbage decoded?")?;
        let direct = tailview_core::decode(b"not an svg at all", &DecodeOptions::default())
            .err()
            .ok_or("same-process decoded garbage?")?;
        ensure!(
            e.kind == direct.kind,
            "{:?} vs same-process {:?}",
            e.kind,
            direct.kind
        );
        ensure!(took < secs(5), "took {took:?}");
        Ok(())
    }

    // ------------------------------------------------------------------ ISO-3 서비스 경유(T1)

    /// 시험 프로세스 자신의 거주 메모리 최댓값(KiB): 격리가 폭탄을 자식에 가뒀다면 수 GB가 이 프로세스에 오르지 않는다.
    struct Peak {
        stop: Arc<AtomicBool>,
        top: Arc<AtomicU64>,
        join: Option<thread::JoinHandle<()>>,
    }

    impl Peak {
        fn start() -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let top = Arc::new(AtomicU64::new(0));
            let (s, t) = (Arc::clone(&stop), Arc::clone(&top));
            let join = thread::Builder::new()
                .name("peak-rss".into())
                .spawn(move || {
                    let me = std::process::id();
                    loop {
                        if let Some(k) = rss_kib(me) {
                            t.fetch_max(k, Ordering::Relaxed);
                        }
                        if s.load(Ordering::Relaxed) {
                            return;
                        }
                        thread::sleep(ms(50));
                    }
                })
                .ok();
            Self { stop, top, join }
        }

        fn finish(mut self) -> u64 {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(j) = self.join.take() {
                let _ = j.join();
            }
            self.top.load(Ordering::Relaxed)
        }
    }

    fn service(isolation: Isolation, timeout: Duration) -> DecodeService {
        let cfg = ServiceConfig {
            workers: 1,
            limits: Limits::default().lower_decode_timeout(timeout),
            // 감시자를 촘촘히 돌려 "시한 때 서비스 시한이 감시자보다 먼저인가"를 엄격하게 본다(기본 50 ms).
            watchdog_tick: ms(5),
            isolation,
            ..ServiceConfig::default()
        };
        DecodeService::new(
            cfg,
            MemoryBudget::with_cache_limit(256 << 20),
            Arc::new(|| {}),
        )
    }

    fn worker(mode: &str, dir: &Path) -> Isolation {
        Isolation::Worker(Arc::new(cmd(mode, dir)))
    }

    fn source(dir: &Path, name: &str, bytes: &[u8]) -> Result<SourceId, String> {
        let path = dir.join(name);
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(SourceId::File { path })
    }

    fn demand(source: &SourceId, level: Level, side: u32) -> Demand {
        Demand {
            items: vec![DemandItem {
                source: source.clone(),
                level,
                priority: Priority::Visible,
            }],
            screen_max_side: side,
            generation: 0,
        }
    }

    /// 결과 하나가 나올 때까지 기다린다. 기다리는 동안 `stuck_workers()`가 본 최댓값도 돌려준다.
    fn await_outcome(svc: &DecodeService, within: Duration) -> (Option<Outcome>, usize) {
        let end = Instant::now() + within;
        let mut worst = 0;
        while Instant::now() < end {
            worst = worst.max(svc.stuck_workers());
            if let Some(o) = svc.poll().into_iter().next() {
                return (Some(o), worst);
            }
            thread::sleep(ms(1));
        }
        (None, worst)
    }

    fn outcome_of(
        svc: &DecodeService,
        src: &SourceId,
        level: Level,
        side: u32,
        within: Duration,
    ) -> Result<Outcome, String> {
        svc.set_demand(demand(src, level, side));
        await_outcome(svc, within)
            .0
            .ok_or_else(|| format!("no outcome within {within:?}"))
    }

    /// 서비스가 쉬는 동안 `stuck_workers()`가 늘지 않는다(감시자는 5 ms마다 본다).
    fn stuck_stays_zero(svc: &DecodeService, worst_before: usize) -> T {
        let mut worst = worst_before;
        for _ in 0..60 {
            worst = worst.max(svc.stuck_workers());
            thread::sleep(ms(5));
        }
        ensure!(worst == 0, "stuck_workers() reached {worst}");
        Ok(())
    }

    fn png_2x2() -> Result<Vec<u8>, String> {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }

    #[cfg(feature = "svg")]
    const SVG_OK: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'>\
        <rect width='40' height='20' fill='#3366cc'/><circle cx='10' cy='10' r='6' fill='red' fill-opacity='0.5'/></svg>";

    /// D-178 평가 006 C1의 702 B 문서: 필터 그룹 안의 필터(안쪽 프리미티브 16개). 같은 프로세스에서는 7.8~17 GB를 요청하고 abort한다.
    #[cfg(feature = "svg")]
    fn nested_filter_svg() -> Vec<u8> {
        let flood: String = (0..16)
            .map(|i| format!("<feFlood result=\"r{i}\"/>"))
            .collect();
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"8192\">\
             <filter id=\"a\" filterUnits=\"userSpaceOnUse\" x=\"-1e3\" y=\"-1e3\" width=\"1e3\" height=\"1e3\"><feFlood/></filter>\
             <filter id=\"b\">{flood}</filter>\
             <g transform=\"rotate(45) scale(1 10)\" filter=\"url(#a)\">\
             <rect width=\"1e5\" height=\"1e5\" transform=\"matrix(1 0 10 1 0 0)\" filter=\"url(#b)\"/></g></svg>"
        )
        .into_bytes()
    }

    #[cfg(feature = "avif")]
    fn avif_file(payload: [u8; 59]) -> Vec<u8> {
        crate::testgen_avif::AvifSpec::new(16, 8, &payload).build()
    }

    /// 연결이 갈라지는 지점: SVG·AVIF만 자식으로 간다. 자식을 못 띄우는 명령을 주고 어느 입력이 그 명령을 건드리는지 본다.
    fn iso3_routing(dir: &Path) -> T {
        let broken = Isolation::Worker(Arc::new(WorkerCmd::for_exe(PathBuf::from(
            "/definitely/not/here",
        ))));
        let svc = service(broken, secs(10));
        // PNG는 자식 없이 같은 프로세스에서 풀린다.
        let png = source(dir, "a.png", &png_2x2()?)?;
        let o = outcome_of(&svc, &png, Level::Screen, 64, secs(10))?;
        ensure!(
            o.result.is_ok(),
            "png should not need a worker: {:?}",
            o.result.err()
        );
        #[cfg(feature = "svg")]
        {
            let src = source(dir, "a.svg", SVG_OK)?;
            let o = outcome_of(&svc, &src, Level::Screen, 64, secs(10))?;
            let e = o.result.err().ok_or("svg decoded without the worker")?;
            ensure!(
                e.kind == ErrorKind::Internal && e.detail.starts_with("decode worker spawn"),
                "svg: {e}"
            );
        }
        #[cfg(feature = "avif")]
        {
            let file = avif_file(crate::testvec_avif::AV1_RGB8_16X8);
            let src = source(dir, "a.avif", &file)?;
            let o = outcome_of(&svc, &src, Level::Screen, 64, secs(10))?;
            let e = o.result.err().ok_or("avif decoded without the worker")?;
            ensure!(
                e.kind == ErrorKind::Internal && e.detail.starts_with("decode worker spawn"),
                "avif: {e}"
            );
        }
        Ok(())
    }

    /// 시한: 서비스가 `Timeout`을 내고 감시자는 작업자를 "멈춘 것"으로 세지 않는다(`isolate::run`의 시한이 서비스의 감시 기준보다 이르다).
    fn iso3_timeout(dir: &Path) -> T {
        let svc = service(worker("hang", dir), secs(2));
        let src = source(
            dir,
            "hang.svg",
            b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'/>",
        )?;
        let t = Instant::now();
        svc.set_demand(demand(&src, Level::Screen, 64));
        let (o, worst) = await_outcome(&svc, secs(8));
        let took = t.elapsed();
        let e = o
            .ok_or("no outcome")?
            .result
            .err()
            .ok_or("hung child decoded?")?;
        ensure!(e.kind == ErrorKind::Timeout, "{e}");
        // 한도 2 s − 여유 0.2 s 부근에서 끝난다(너무 이르면 한도를 무시한 것).
        ensure!(took >= ms(1500) && took < secs(3), "took {took:?}");
        println!("    service timeout after {took:?} (limit 2 s)");
        stuck_stays_zero(&svc, worst)?;
        all_gone(dir, 1)
    }

    /// 취소: 수요에서 빠지면 서비스가 자식을 곧 죽인다. 결과는 낡은 것이라 나오지 않는다.
    fn iso3_cancel(dir: &Path) -> T {
        let svc = service(worker("hang_after_read", dir), secs(10));
        let src = source(
            dir,
            "c.svg",
            b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'/>",
        )?;
        svc.set_demand(demand(&src, Level::Screen, 64));
        let ids = pids(dir, 1);
        ensure!(ids.len() == 1, "child pids {ids:?}");
        thread::sleep(ms(150));
        let at = Instant::now();
        svc.set_demand(Demand::default());
        let mut gone_after = None;
        while at.elapsed() < secs(2) {
            if ids.iter().all(|p| gone(*p)) {
                gone_after = Some(at.elapsed());
                break;
            }
            thread::sleep(ms(5));
        }
        let lag = gone_after.ok_or("the child is still there 2 s after the cancel")?;
        println!("    cancel via the service to child gone: {lag:?}");
        ensure!(lag < ms(600), "cancel took {lag:?}");
        let (o, worst) = await_outcome(&svc, ms(300));
        ensure!(o.is_none(), "a cancelled job produced an outcome: {o:?}");
        stuck_stays_zero(&svc, worst)
    }

    #[cfg(feature = "svg")]
    fn iso3_svg_identical(dir: &Path) -> T {
        let svc = service(worker("real", dir), secs(10));
        let src = source(dir, "a.svg", SVG_OK)?;
        let o = outcome_of(&svc, &src, Level::Screen, 64, secs(20))?;
        let got = o.result.map_err(|e| e.to_string())?;
        let opts = DecodeOptions {
            level: Level::Screen,
            screen_max_side: 64,
            ..DecodeOptions::default()
        };
        let direct = tailview_core::decode(SVG_OK, &opts).map_err(|e| e.to_string())?;
        ensure!(
            *got == direct,
            "isolated pixels, level or orientation differ"
        );
        ensure!(
            o.level == Level::Screen && got.level == direct.level,
            "level differs"
        );
        all_gone(dir, 1)
    }

    #[cfg(feature = "avif")]
    fn iso3_avif_identical(dir: &Path) -> T {
        use crate::testgen_avif::{AvifSpec, colr_icc};
        use crate::testvec_avif::{AV1_RGB8_16X8, AVIF_RGBA8_16X8};
        let p3 = moxcms::ColorProfile::new_display_p3()
            .encode()
            .map_err(|e| format!("{e:?}"))?;
        let files = [
            ("plain.avif", avif_file(AV1_RGB8_16X8)),
            ("alpha.avif", AVIF_RGBA8_16X8.to_vec()),
            // ICC가 있는 파일: 색 변환은 부모가 한다(자식은 프로파일만 돌려준다). 같은 프로세스 결과와 같아야 한다.
            (
                "p3.avif",
                AvifSpec::new(16, 8, &AV1_RGB8_16X8)
                    .with_props(vec![colr_icc(&p3)])
                    .build(),
            ),
        ];
        let svc = service(worker("real", dir), secs(10));
        let opts = DecodeOptions {
            level: Level::Screen,
            screen_max_side: 64,
            ..DecodeOptions::default()
        };
        for (name, bytes) in &files {
            let src = source(dir, name, bytes)?;
            let o = outcome_of(&svc, &src, Level::Screen, 64, secs(20))?;
            let got = o.result.map_err(|e| format!("{name}: {e}"))?;
            let direct = tailview_core::decode(bytes, &opts).map_err(|e| format!("{name}: {e}"))?;
            ensure!(
                *got == direct,
                "{name}: isolated result differs from the same process"
            );
        }
        // 변환이 실제로 일어났는지(같은 프로세스 결과가 ICC를 지웠다 = 부모도 지웠다).
        let src = source(dir, "p3b.avif", &files[2].1)?;
        let o = outcome_of(&svc, &src, Level::Screen, 64, secs(20))?;
        let got = o.result.map_err(|e| e.to_string())?;
        ensure!(
            got.color.icc.is_none(),
            "the profile was not applied by the parent"
        );
        all_gone(dir, 4)
    }

    #[cfg(feature = "svg")]
    fn t1_nested_filter_svg(dir: &Path) -> T {
        let doc = nested_filter_svg();
        println!("    document: {} bytes", doc.len());
        ensure!(
            (690..=720).contains(&doc.len()),
            "document is {} bytes",
            doc.len()
        );
        let peak = Peak::start();
        let svc = service(worker("real", dir), secs(10));
        let src = source(dir, "nested.svg", &doc)?;
        let t = Instant::now();
        let o = outcome_of(&svc, &src, Level::Screen, 2048, secs(30));
        let took = t.elapsed();
        let top_mib = peak.finish() / 1024;
        println!("    test process peak RSS: {top_mib} MiB; outcome after {took:?}");
        // 이 문서가 자식에서 어떻게 끝나는지는 그 순간 기계의 메모리 압박에 달렸다(16 GB Mac에서 같은 시험이 성공(최대 점유 8.2 GB)과 폴링의 `TooLarge`로 갈렸고,
        // 메모리가 모자란 기계는 할당 실패 abort → `Corrupt`). 격리가 보장하는 것은 결과 종류가 아니라 "앱이 멀쩡하다"이므로 시험은 그것을 본다(D-186).
        let outcome = o?.result;
        match &outcome {
            Ok(img) => println!(
                "    outcome: decoded {}x{} (the child survived on this machine)",
                img.width, img.height
            ),
            Err(e) => println!("    outcome: {e}"),
        }
        ensure!(
            outcome.as_ref().err().is_none_or(|e| matches!(
                e.kind,
                ErrorKind::Corrupt | ErrorKind::TooLarge | ErrorKind::Timeout
            )),
            "unexpected failure {:?}",
            outcome.as_ref().err()
        );
        // 폭탄이 이 프로세스에 오르지 않았다(같은 프로세스로 풀면 거주 1.2 GB를 쟀다).
        ensure!(top_mib < 256, "the test process grew to {top_mib} MiB");
        stuck_stays_zero(&svc, 0)?;
        all_gone(dir, 1)
    }

    #[cfg(feature = "avif")]
    fn t1_corrupted_avif(dir: &Path) -> T {
        let mut payload = crate::testvec_avif::AV1_RGB8_16X8;
        payload[14] = 0x5A; // D-152: rav1d가 `extern "C"` 안에서 패닉해 프로세스가 abort한다.
        let peak = Peak::start();
        let svc = service(worker("real", dir), secs(10));
        let bad = source(dir, "bad.avif", &avif_file(payload))?;
        let o = outcome_of(&svc, &bad, Level::Screen, 64, secs(20))?;
        let e = o.result.err().ok_or("the corrupted AVIF decoded?")?;
        ensure!(
            e.kind == ErrorKind::Corrupt && e.detail == "decoder process crashed",
            "{e}"
        );
        // 서비스는 살아 있고 다음 파일을 푼다.
        let good = source(
            dir,
            "good.avif",
            &avif_file(crate::testvec_avif::AV1_RGB8_16X8),
        )?;
        let o = outcome_of(&svc, &good, Level::Screen, 64, secs(20))?;
        o.result.map_err(|e| format!("after the crash: {e}"))?;
        let top_mib = peak.finish() / 1024;
        println!("    test process peak RSS: {top_mib} MiB");
        ensure!(top_mib < 256, "the test process grew to {top_mib} MiB");
        all_gone(dir, 2)
    }

    // ------------------------------------------------------------------ L7·L2

    fn l7_no_recursion(dir: &Path) -> T {
        // 부모가 표지 환경 변수를 넘기고, 표지가 있는 프로세스의 `run`은 자식을 띄우지 않는다.
        let (r, _) = go("recurse", dir, b"x", secs(10));
        r.map_err(|e| e.to_string())?;
        let line = std::fs::read_to_string(dir.join("recurse.txt")).map_err(|e| e.to_string())?;
        ensure!(
            line.starts_with("Internal|") && line.contains("another worker"),
            "the child's own run() was not refused: {line}"
        );
        ensure!(
            pids(dir, 0).len() == 1,
            "a grandchild worker was started: {:?}",
            pids(dir, 0)
        );
        all_gone(dir, 1)
    }

    fn l2_expected_output(dir: &Path) -> T {
        // "ok"는 2x2(16 B)를 돌려준다.
        let plan = |w, h, bytes| {
            Some(Expect {
                width: w,
                height: h,
                bytes,
            })
        };
        for (expect, accepted) in [
            (plan(2, 2, 16), true),
            (plan(9, 9, 999), true),
            (None, true),
            (plan(1, 2, 16), false),
            (plan(2, 1, 16), false),
            (plan(2, 2, 15), false),
        ] {
            let r = run(
                &cmd("ok", dir),
                Arc::new(b"x".to_vec()),
                Format::Svg,
                &DecodeOptions::default(),
                Instant::now() + secs(5),
                expect,
            );
            if accepted {
                r.map_err(|e| format!("{expect:?} should pass: {e}"))?;
            } else {
                want_protocol_error(r).map_err(|m| format!("{expect:?}: {m}"))?;
            }
        }
        // 한도(64x64는 기본 한도 안) 안이어도 작은 계획보다 크면 위반. 계획이 없으면 한도만 본다.
        let small = plan(8, 8, 256);
        let r = run(
            &cmd("big", dir),
            Arc::new(b"x".to_vec()),
            Format::Svg,
            &DecodeOptions::default(),
            Instant::now() + secs(5),
            small,
        );
        want_protocol_error(r)?;
        let (r, _) = go("big", dir, b"x", secs(5));
        r.map_err(|e| format!("within the limits and no plan: {e}"))?;
        Ok(())
    }

    #[cfg(feature = "svg")]
    fn l2_service_plan(dir: &Path) -> T {
        // 서비스 경로가 부모의 `probe`+`plan`으로 상한을 만든다: 화면 한 변 8이면 64x64 결과는 계획 밖이다.
        let svc = service(worker("big", dir), secs(10));
        let src = source(dir, "a.svg", SVG_OK)?;
        let o = outcome_of(&svc, &src, Level::Screen, 8, secs(10))?;
        let e = o
            .result
            .err()
            .ok_or("a 64x64 answer to an 8 px request passed")?;
        ensure!(
            e.kind == ErrorKind::Internal && e.detail.contains("plan"),
            "{e}"
        );
        // 같은 문서를 화면 한 변 128로 요청하면 64x64는 계획 안이다.
        let svc = service(worker("big", dir), secs(10));
        let o = outcome_of(&svc, &src, Level::Screen, 128, secs(10))?;
        o.result.map_err(|e| format!("inside the plan: {e}"))?;
        Ok(())
    }

    // ------------------------------------------------------------------ M1 자리 우선순위

    fn m1_background_slots(dir: &Path) -> T {
        let hold = dir.join("hold");
        std::fs::create_dir_all(&hold).map_err(|e| e.to_string())?;
        let background = DecodeOptions {
            background: true,
            ..DecodeOptions::default()
        };
        thread::scope(|s| -> T {
            // 시간 폭탄 둘이 낮은 우선순위로 자리를 달라고 한다: 한 번에 하나만 가진다.
            let bombs: Vec<_> = (0..2)
                .map(|_| {
                    let c = cmd("hang", &hold);
                    let o = background.clone();
                    s.spawn(move || go_with(&c, b"x", &o, ms(1200)).0)
                })
                .collect();
            ensure!(!pids(&hold, 1).is_empty(), "no bomb started");
            thread::sleep(ms(150));
            ensure!(
                pids(&hold, 0).len() == 1,
                "two background children ran at once: {:?}",
                pids(&hold, 0)
            );
            // 주 화면(기본 = 높은 우선순위)은 남은 자리를 곧 얻는다.
            let (r, took) = go("ok", dir, b"x", ms(800));
            r.map_err(|e| format!("the main view was starved: {e}"))?;
            ensure!(took < ms(500), "took {took:?}");
            for b in bombs {
                let r = b.join().map_err(|_| "bomb thread panicked".to_owned())?;
                want_kind(r, ErrorKind::Timeout)?;
            }
            Ok(())
        })?;
        // 자리는 모두 돌아왔다.
        let (r, _) = go("ok", dir, b"x", secs(5));
        r.map(|_| ())
            .map_err(|e| format!("slots not returned: {e}"))
    }

    /// 입력에 `HANG`이 든 문서는 자식이 멈춘다(`by_input`).
    #[cfg(feature = "svg")]
    fn hang_svg(n: u32) -> Vec<u8> {
        format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><!-- HANG {n} --></svg>"
        )
        .into_bytes()
    }

    #[cfg(feature = "svg")]
    fn service_with(
        isolation: Isolation,
        timeout: Duration,
        tweak: impl FnOnce(&mut ServiceConfig),
    ) -> DecodeService {
        let mut cfg = ServiceConfig {
            workers: 1,
            limits: Limits::default().lower_decode_timeout(timeout),
            watchdog_tick: ms(5),
            isolation,
            ..ServiceConfig::default()
        };
        tweak(&mut cfg);
        DecodeService::new(
            cfg,
            MemoryBudget::with_cache_limit(256 << 20),
            Arc::new(|| {}),
        )
    }

    #[cfg(feature = "svg")]
    fn items(sources: &[(&SourceId, Priority)], side: u32) -> Demand {
        Demand {
            items: sources
                .iter()
                .map(|(source, priority)| DemandItem {
                    source: (*source).clone(),
                    level: Level::Screen,
                    priority: *priority,
                })
                .collect(),
            screen_max_side: side,
            generation: 0,
        }
    }

    /// 폴더에 시간 폭탄 SVG 둘 + 정상 SVG 하나: 섬네일 서비스(낮은 우선순위)가 폭탄 둘을 도는 동안에도 주 화면의 정상 SVG는 제때 열린다.
    #[cfg(feature = "svg")]
    fn m1_thumbnail_bombs(dir: &Path) -> T {
        let thumbs = service_with(worker("by_input", dir), secs(10), |c| {
            c.workers = 2;
            c.background = true;
        });
        let bomb_a = source(dir, "a.svg", &hang_svg(1))?;
        let bomb_b = source(dir, "b.svg", &hang_svg(2))?;
        thumbs.set_demand(items(
            &[(&bomb_a, Priority::Visible), (&bomb_b, Priority::Visible)],
            64,
        ));
        ensure!(!pids(dir, 1).is_empty(), "the bombs did not start");
        thread::sleep(ms(200));
        let main = service_with(worker("by_input", dir), secs(10), |_| {});
        let good = source(dir, "good.svg", SVG_OK)?;
        let t = Instant::now();
        let o = outcome_of(&main, &good, Level::Screen, 64, secs(5))?;
        let took = t.elapsed();
        o.result
            .map_err(|e| format!("the main view lost its child slot to thumbnails: {e}"))?;
        println!("    main view opened {took:?} after two time bombs took the thumbnail slots");
        ensure!(took < secs(2), "took {took:?}");
        Ok(())
    }

    /// 주 서비스의 `Visible`이 아닌 작업(이웃 미리 읽기)도 낮은 우선순위다.
    #[cfg(feature = "svg")]
    fn m1_prefetch(dir: &Path) -> T {
        let svc = service_with(worker("by_input", dir), secs(10), |c| c.workers = 3);
        let (a, b) = (
            source(dir, "a.svg", &hang_svg(1))?,
            source(dir, "b.svg", &hang_svg(2))?,
        );
        svc.set_demand(items(&[(&a, Priority::Next), (&b, Priority::Prev)], 64));
        ensure!(!pids(dir, 1).is_empty(), "the prefetch bombs did not start");
        thread::sleep(ms(200));
        // 이제 사용자가 정상 문서로 넘어왔다.
        let good = source(dir, "good.svg", SVG_OK)?;
        svc.set_demand(items(
            &[
                (&a, Priority::Next),
                (&b, Priority::Prev),
                (&good, Priority::Visible),
            ],
            64,
        ));
        let t = Instant::now();
        let (o, _) = await_outcome(&svc, secs(4));
        let took = t.elapsed();
        let o = o.ok_or("the visible image never came out: its child slot was taken")?;
        ensure!(
            o.source == good,
            "an unexpected outcome first: {:?}",
            o.source
        );
        o.result.map_err(|e| format!("visible: {e}"))?;
        ensure!(took < secs(2), "took {took:?}");
        Ok(())
    }

    /// 섬네일 서비스는 격리 자식을 `decode_timeout`보다 짧게 둔다.
    #[cfg(feature = "svg")]
    fn m1_isolated_timeout(dir: &Path) -> T {
        let svc = service_with(worker("hang", dir), secs(10), |c| {
            c.isolated_timeout = Some(ms(600));
        });
        let src = source(dir, "bomb.svg", &hang_svg(1))?;
        let t = Instant::now();
        svc.set_demand(demand(&src, Level::Screen, 64));
        let (o, worst) = await_outcome(&svc, secs(4));
        let took = t.elapsed();
        let e = o
            .ok_or("no outcome: the child was not cut short")?
            .result
            .err()
            .ok_or("a hung child decoded?")?;
        ensure!(e.kind == ErrorKind::Timeout, "{e}");
        ensure!(took >= ms(450) && took < ms(1500), "took {took:?}");
        stuck_stays_zero(&svc, worst)?;
        all_gone(dir, 1)
    }
}
