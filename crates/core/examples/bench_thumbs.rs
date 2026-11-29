//! P8(코어 몫): 썸네일 서비스가 "보이는 영역"을 채우는 시간. 입력은 코드로 만든 JPEG(`target/bench-fixtures/thumbs-<장수>/`, 커밋 안 함).
//!   cargo run --release -p tailview-core --example bench_thumbs -- [장수=300] [보이는 칸=30] [가로 px=2400] [세로 px=1600]
//! 측정: (1) 콜드(디스크 캐시 없음·메모리 비움) 보이는 칸이 다 찰 때까지, (2) 이어서 나머지 전체, (3) 디스크 캐시 적중(새 서비스, 같은
//! 캐시 폴더) 보이는 칸이 다 찰 때까지. OS 파일 캐시는 warm이다(처음 한 번 만들 때 읽혔다).

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tailview_core::{
    DiskConfig, FileStamp, SourceId, ThumbConfig, ThumbDemand, ThumbItem, ThumbPriority,
    ThumbService, ThumbStatus,
};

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

fn arg(n: usize, default: u32) -> u32 {
    std::env::args()
        .nth(n)
        .and_then(|a| a.parse().ok())
        .unwrap_or(default)
}

fn items(
    files: &[PathBuf],
    range: std::ops::Range<usize>,
    priority: ThumbPriority,
) -> Vec<ThumbItem> {
    files
        .get(range)
        .unwrap_or_default()
        .iter()
        .map(|p| {
            let m = std::fs::metadata(p).ok();
            ThumbItem {
                source: SourceId::File { path: p.clone() },
                stamp: FileStamp {
                    len: m.as_ref().map_or(0, std::fs::Metadata::len),
                    mtime: m.and_then(|m| m.modified().ok()),
                },
                priority,
            }
        })
        .collect()
}

fn wait_all(svc: &ThumbService, its: &[ThumbItem]) -> Duration {
    let t0 = Instant::now();
    while !its.iter().all(|i| {
        matches!(
            svc.status(&i.source, &i.stamp),
            ThumbStatus::Ready(_) | ThumbStatus::Failed(_)
        )
    }) {
        if t0.elapsed() > Duration::from_secs(300) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    t0.elapsed()
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (count, visible, w, h) = (
        arg(1, 300) as usize,
        arg(2, 30) as usize,
        arg(3, 2400),
        arg(4, 1600),
    );
    let root = PathBuf::from("target/bench-fixtures").join(format!("thumbs-{count}-{w}x{h}"));
    std::fs::create_dir_all(&root)?;
    let mut files = Vec::new();
    for i in 0..count {
        let p = root.join(format!("img{i:05}.jpg"));
        if !p.exists() {
            make_jpeg(&p, w, h, i as u64)?;
        }
        files.push(p);
    }
    let cache = root.join("disk-cache");
    let _ = std::fs::remove_dir_all(&cache);
    let cfg = || ThumbConfig {
        disk: Some(DiskConfig::new(cache.clone())),
        ..ThumbConfig::default()
    };
    let wake: tailview_core::Waker = Arc::new(|| {});
    let vis = items(&files, 0..visible, ThumbPriority::Visible);
    let rest = items(&files, visible..count, ThumbPriority::Near);

    let svc = ThumbService::new(cfg(), Arc::clone(&wake));
    let t0 = Instant::now();
    svc.set_demand(ThumbDemand {
        items: vis.clone(),
        generation: 1,
    });
    let cold_visible = wait_all(&svc, &vis);
    println!(
        "콜드 보이는 {visible}칸 ({w}x{h} JPEG): {:.0} ms ({:.1} ms/장, 작업자 2개)",
        ms(cold_visible),
        ms(cold_visible) / visible as f64
    );
    let mut all = vis.clone();
    all.extend(rest);
    // 서비스가 한 번에 받는 수(capacity)까지만 요구한다.
    all.truncate(svc.capacity());
    svc.set_demand(ThumbDemand {
        items: all.clone(),
        generation: 1,
    });
    let all_done = wait_all(&svc, &all);
    println!(
        "그다음 {}장 전체: 시작부터 {:.0} ms ({:.1} ms/장)",
        all.len(),
        ms(t0.elapsed()),
        ms(all_done + cold_visible) / all.len() as f64
    );
    let s = svc.stats();
    println!(
        "통계: 디코드 {} 실패 {} 디스크 쓰기 {} 메모리 {:.1} MiB 디스크 {:.1} MiB",
        s.decoded,
        s.failed,
        s.disk_writes,
        s.mem_bytes as f64 / 1_048_576.0,
        svc.disk_usage().0 as f64 / 1_048_576.0
    );
    drop(svc);

    let svc2 = ThumbService::new(cfg(), wake);
    svc2.set_demand(ThumbDemand {
        items: vis.clone(),
        generation: 1,
    });
    let warm_visible = wait_all(&svc2, &vis);
    let s2 = svc2.stats();
    println!(
        "디스크 캐시 적중 보이는 {visible}칸: {:.0} ms (디스크 적중 {}, 디코드 {})",
        ms(warm_visible),
        s2.disk_hits,
        s2.decoded
    );
    Ok(())
}
