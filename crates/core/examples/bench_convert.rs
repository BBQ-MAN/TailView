//! P11: 일괄 변환 처리량. 입력은 코드로 만든 24 MP JPEG(`target/bench-fixtures/convert-<장수>-<가로>x<세로>/`, 커밋 안 함).
//!   cargo run --release -p tailview-core --example bench_convert -- [장수=20] [형식=jpeg,png,webp] [스레드=1,2,4,N] [가로=6000] [세로=4000]
//! 형식마다·스레드 수마다 같은 입력을(측정 하나당 새 프로세스: 최대 RSS가 앞 측정의 잔여 메모리와 섞이지 않는다) `target/bench-tmp/`에 변환해 장/초와 최대 RSS(0.1초 간격 `ps` 표본, Unix만; Windows는 작업 관리자·
//! `PeakWorkingSet64`로 따로 본다)를 낸다. 출력은 측정마다 지운다. `N`은 `ConvertOptions::worker_count`의 자동 값(코어 수 - 1, 최대 20):
//! 메모리 예산(기본 1 GiB)이 동시 장수를 먼저 막을 수 있다.

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tailview_core::CancelToken;
use tailview_core::convert::{ConvertEnv, ConvertJob, ConvertOptions, OutFormat, run_batch};

fn make_jpeg(path: &Path, w: u32, h: u32, seed: u64) -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ seed.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    let mut buf = Vec::new();
    buf.try_reserve_exact(w as usize * h as usize * 3)?;
    for y in 0..h {
        for x in 0..w {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let noise = (rng >> 59) as u8;
            buf.extend_from_slice(&[
                (x * 224 / w) as u8 + noise,
                (y * 224 / h) as u8 + noise,
                ((x + y) * 112 / (w + h)) as u8 + noise,
            ]);
        }
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    JpegEncoder::new_with_quality(file, 90).write_image(&buf, w, h, ExtendedColorType::Rgb8)?;
    Ok(())
}

/// 이 프로세스의 현재 RSS(KiB). Unix의 `ps`. 못 읽으면 `None`.
fn rss_kib() -> Option<u64> {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// 0.1초마다 RSS를 재서 최댓값(KiB)을 모으는 스레드.
struct RssSampler {
    stop: Arc<AtomicBool>,
    max: Arc<AtomicU64>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl RssSampler {
    fn start() -> Self {
        let (stop, max) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(0)),
        );
        let (s, m) = (Arc::clone(&stop), Arc::clone(&max));
        let handle = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                if let Some(k) = rss_kib() {
                    m.fetch_max(k, Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        Self {
            stop,
            max,
            handle: Some(handle),
        }
    }

    fn finish(mut self) -> u64 {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.max.load(Ordering::Relaxed)
    }
}

fn parse_formats(s: &str) -> Vec<OutFormat> {
    s.split(',').filter_map(OutFormat::parse).collect()
}

fn parse_threads(s: &str, auto: usize) -> Vec<usize> {
    s.split(',')
        .filter_map(|t| {
            if t.eq_ignore_ascii_case("n") {
                Some(auto)
            } else {
                t.parse().ok().filter(|n| (1..=20).contains(n))
            }
        })
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arg = |n: usize| std::env::args().nth(n);
    let count: usize = arg(1).and_then(|a| a.parse().ok()).unwrap_or(20);
    let auto = ConvertOptions::new(OutFormat::Png).worker_count();
    let formats = parse_formats(&arg(2).unwrap_or_else(|| "jpeg,png,webp".into()));
    let threads = parse_threads(&arg(3).unwrap_or_else(|| "1,2,4,N".into()), auto);
    let (w, h): (u32, u32) = (
        arg(4).and_then(|a| a.parse().ok()).unwrap_or(6000),
        arg(5).and_then(|a| a.parse().ok()).unwrap_or(4000),
    );
    let root = PathBuf::from("target/bench-fixtures").join(format!("convert-{count}-{w}x{h}"));
    std::fs::create_dir_all(&root)?;
    let mut inputs = Vec::new();
    for i in 0..count {
        let p = root.join(format!("img{i:03}.jpg"));
        if !p.exists() {
            make_jpeg(&p, w, h, i as u64)?;
        }
        inputs.push(p);
    }
    let total_in: u64 = inputs
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum();
    if std::env::var_os("BENCH_CONVERT_ONE").is_none() {
        println!(
            "입력: {count}장 {w}x{h} JPEG ({:.1} MP, 합계 {:.0} MiB), 자동 스레드 N = {auto}, 코어 {}",
            f64::from(w) * f64::from(h) / 1e6,
            total_in as f64 / 1_048_576.0,
            std::thread::available_parallelism().map_or(0, |n| n.get())
        );
    }
    let out = PathBuf::from("target/bench-tmp").join("convert-out");
    // 측정 하나마다 새 프로세스로 돈다: 앞 측정이 남긴 메모리(할당자가 OS에 안 돌려준 것)가 최대 RSS에 섞이지 않게 한다.
    if let Ok(one) = std::env::var("BENCH_CONVERT_ONE") {
        let (name, jobs) = one.split_once(':').ok_or("BENCH_CONVERT_ONE=형식:스레드")?;
        let fmt = OutFormat::parse(name).ok_or("형식")?;
        let _ = std::fs::remove_dir_all(&out);
        let job = ConvertJob {
            inputs: inputs.clone(),
            out_dir: Some(out.clone()),
            options: ConvertOptions {
                jobs: jobs.parse()?,
                ..ConvertOptions::new(fmt)
            },
        };
        let sampler = RssSampler::start();
        let t0 = Instant::now();
        let report = run_batch(&job, &ConvertEnv::new(), &CancelToken::default(), None)?;
        let secs = t0.elapsed().as_secs_f64();
        let rss = sampler.finish();
        let s = report.summary();
        println!(
            "{:<9} {:>5} {:>9.2} {:>7.2} {:>14.0}   {}/{}",
            fmt.name(),
            jobs,
            secs,
            s.converted as f64 / secs,
            rss as f64 / 1024.0,
            s.converted,
            s.failed
        );
        let _ = std::fs::remove_dir_all(&out);
        return Ok(());
    }
    println!("형식      스레드   시간(s)   장/초    최대 RSS(MiB)   성공/실패");
    let exe = std::env::current_exe()?;
    for &fmt in &formats {
        for &jobs in &threads {
            let status = std::process::Command::new(&exe)
                .args(std::env::args().skip(1))
                .env("BENCH_CONVERT_ONE", format!("{}:{jobs}", fmt.name()))
                .status()?;
            if !status.success() {
                println!("{:<9} {jobs:>5} 실패: {status}", fmt.name());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&out);
    Ok(())
}
