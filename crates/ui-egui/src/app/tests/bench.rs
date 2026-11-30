//! `--bench-flip` 시험(control 기능): 창·GPU 없이 프레임을 돌리고 "그려졌다"는 기록은 시험이 대신 남긴다.

use super::*;
use crate::app::bench::{percentile, summarize};

/// 보고가 나올 때까지 프레임을 돌리며, 이미지가 있으면 방금 올린 텍스처가 그려진 것으로 기록한다.
fn run_bench(h: &mut Harness) -> serde_json::Value {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        h.frame();
        if let Some(report) = h.app.bench_report.clone() {
            return report;
        }
        if h.app.viewer().image().is_some() {
            let id = h.app.slots[0].image_gen;
            if let Ok(mut log) = h.app.slots[0].paints.lock() {
                *log = Some((id, Instant::now()));
            }
        }
        assert!(Instant::now() < deadline, "벤치가 끝나지 않음");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn flip_args(dir: &Path, count: u32, interval_ms: u64, no_prefetch: bool) -> Args {
    Args {
        bench_flip: Some(dir.to_path_buf()),
        flip_count: count,
        flip_interval_ms: interval_ms,
        no_prefetch,
        ..Args::default()
    }
}

fn folder_of(tag: &str, n: u32) -> Dir {
    let d = Dir::new(tag);
    for i in 0..n {
        d.png(&format!("p{i:03}.png"), 8 + i, 8);
    }
    d
}

#[test]
fn the_flip_bench_flips_the_requested_count_and_reports_a_latency_distribution() {
    let d = folder_of("flip-ok", 8);
    let mut h = Harness::new(Lang::Ko, flip_args(&d.0, 4, 120, false));
    let r = run_bench(&mut h);
    assert_eq!(r["bench"], "flip");
    assert_eq!(r["status"], "done");
    assert_eq!(
        (r["flips"].as_u64(), r["count"].as_u64()),
        (Some(4), Some(4))
    );
    assert_eq!(r["prefetch"], true);
    assert_eq!(r["images"].as_u64(), Some(8));
    assert_eq!(r["interval_ms"].as_u64(), Some(120));
    let lat = r["latencies_ms"].as_array().cloned().unwrap_or_default();
    assert_eq!(lat.len(), 4);
    assert_eq!(r["ready_ms"].as_array().map(Vec::len), Some(4));
    assert!(r["ready_median_ms"].as_f64().is_some());
    assert!(r["median_ms"].as_f64().is_some() && r["p95_ms"].as_f64().is_some());
    assert!(
        r["hits"].as_u64().unwrap_or(0) >= 3,
        "작은 이미지는 다음 장이 미리 디코드돼 있다: {r}"
    );
    assert_eq!(
        h.app.viewer().display_name().as_deref(),
        Some("p004.png"),
        "4번 넘겼다"
    );
}

#[test]
fn the_flip_report_carries_the_budget_numbers_that_separate_a_leak_from_missing_accounting() {
    let d = folder_of("flip-budget", 6);
    let mut h = Harness::new(Lang::Ko, flip_args(&d.0, 3, 60, false));
    let r = run_bench(&mut h);
    let peak = r["budget_peak_total_bytes"].as_u64().expect("최대 합계");
    let end = r["budget_end_total_bytes"].as_u64().expect("끝 합계");
    assert!(peak > 0 && peak >= end, "{r}");
    let by = &r["budget_peak_bytes"];
    for kind in ["cache", "gpu", "inflight"] {
        assert!(by[kind].is_u64(), "{kind}: {r}");
    }
    assert!(
        by["gpu"].as_u64().unwrap_or(0) > 0,
        "보이는 텍스처는 센다: {r}"
    );
    assert!(by["cache"].as_u64().unwrap_or(0) > 0, "{r}");
}

#[test]
fn no_prefetch_makes_every_flip_a_miss_because_only_the_visible_image_is_decoded() {
    let d = folder_of("flip-nopf", 8);
    let mut h = Harness::new(Lang::Ko, flip_args(&d.0, 4, 60, true));
    let r = run_bench(&mut h);
    assert_eq!(r["prefetch"], false);
    assert_eq!(r["status"], "done");
    assert_eq!(r["hits"].as_u64(), Some(0), "{r}");
    assert_eq!(r["flips"].as_u64(), Some(4));
}

#[test]
fn a_folder_shorter_than_the_count_ends_early_and_says_so() {
    let d = folder_of("flip-short", 3);
    let mut h = Harness::new(Lang::Ko, flip_args(&d.0, 10, 20, false));
    let r = run_bench(&mut h);
    assert_eq!(r["status"], "end_of_folder");
    assert_eq!(r["flips"].as_u64(), Some(2));
}

#[test]
fn an_empty_folder_reports_the_error_instead_of_hanging() {
    let d = Dir::new("flip-empty");
    let mut h = Harness::new(Lang::Ko, flip_args(&d.0, 5, 20, false));
    let r = run_bench(&mut h);
    assert_eq!(r["status"], "error");
    assert_eq!(r["error"], "NotFound");
}

#[test]
fn percentiles_use_the_nearest_rank_and_the_median_averages_the_middle_pair() {
    let v: Vec<f64> = (1..=100).map(f64::from).collect();
    assert_eq!(percentile(&v, 0.95), 95.0);
    assert_eq!(percentile(&v, 1.0), 100.0);
    assert_eq!(percentile(&[7.0], 0.95), 7.0);
    assert_eq!(percentile(&[], 0.95), 0.0);
    assert_eq!(summarize(&[3.0, 1.0, 2.0]), (2.0, 3.0, 1.0, 3.0));
    assert_eq!(summarize(&[4.0, 1.0, 3.0, 2.0]).0, 2.5);
    assert_eq!(summarize(&[]), (0.0, 0.0, 0.0, 0.0));
}

#[test]
fn the_control_state_reports_file_position_sort_title_and_notice_read_only() {
    let d = folder_of("state-nav", 3);
    let mut h = Harness::open(Lang::Ko, &d.0.join("p001.png"));
    h.until("폴더 목록", |h| h.app.viewer().list().len() == 3);
    h.frame();
    let s = h.app.state_json();
    assert_eq!(s["file"], "p001.png");
    assert_eq!(s["position"], serde_json::json!([2, 3]));
    assert_eq!(
        s["sort"],
        serde_json::json!({"key": "Name", "descending": false})
    );
    // 제목줄에는 크기 정보가 붙는다(#D5): "p001.png (9×8, 151 B) - 꼬리보기 <버전>".
    let title = s["title"].as_str().unwrap_or_default();
    assert!(
        title.starts_with("p001.png (9×8, ")
            && title.ends_with(&format!(" - 꼬리보기 {}", tailview_core::version())),
        "{title}"
    );
    assert!(s["notice"].is_null());
    h.app
        .run(Command::Open(PathBuf::from("/no/such/tailview-dir/x.png")));
    h.until("알림", |h| h.app.state_json()["notice"].is_string());
}

#[test]
fn the_thumbnail_bench_folder_is_new_every_time_and_never_reuses_a_name() {
    let (a, b) = (
        crate::app::bench::thumbs::fresh_bench_dir().unwrap(),
        crate::app::bench::thumbs::fresh_bench_dir().unwrap(),
    );
    assert_ne!(a, b);
    assert!(a.is_dir() && b.is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&a).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    let _ = std::fs::remove_dir(&a);
    let _ = std::fs::remove_dir(&b);
}
