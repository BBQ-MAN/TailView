//! P5: 폴더 목록·정렬 시간(performance.md). 파일은 코드로 만든다(`target/bench-fixtures/list-<개수>/`, 커밋하지 않는다).
//!   cargo run --release -p tailview-core --example bench_list -- [파일 수=10000] [반복=21]
//! 첫 1회는 버리고 나머지의 중앙값·p95·최대를 ms로 낸다. warm(OS 파일 캐시에 있는 상태) 기준이다.

use std::path::Path;
use std::time::{Duration, Instant};
use tailview_core::{CancelToken, FileList, FolderCollection, ScanOptions, Sort, SortKey};

/// 한글·숫자·대소문자가 섞인 이름. 이미지 90%에 이미지가 아닌 파일 10%.
fn name_of(i: usize) -> String {
    const STEMS: [&str; 5] = ["IMG_", "사진 ", "photo", "Scan-", "여행_"];
    let stem = STEMS.get(i % STEMS.len()).copied().unwrap_or("f");
    let ext = match i % 10 {
        0 => "txt",
        1 => "JPG",
        2 => "png",
        3 => "webp",
        _ => "jpg",
    };
    format!("{stem}{:05}.{ext}", (i * 7919) % 100_000)
}

fn make_folder(dir: &Path, count: usize) -> Result<(), Box<dyn std::error::Error>> {
    if std::fs::read_dir(dir).is_ok_and(|d| d.count() == count) {
        return Ok(());
    }
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    for i in 0..count {
        // 이름이 겹치면 덮어쓴다(개수가 줄 수 있으니 접미사로 유일하게).
        std::fs::write(dir.join(format!("{i:05}-{}", name_of(i))), b"")?;
    }
    Ok(())
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn stats(label: &str, mut v: Vec<Duration>) {
    v.sort();
    let at = |q: f64| {
        let i = ((v.len() as f64 * q).ceil() as usize).saturating_sub(1);
        v.get(i).copied().map_or(0.0, ms)
    };
    println!(
        "{label:<28} 중앙값 {:7.1} ms   p95 {:7.1} ms   최대 {:7.1} ms   (n={})",
        at(0.5),
        at(0.95),
        v.last().copied().map_or(0.0, ms),
        v.len()
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let count: usize = args.first().and_then(|s| s.parse().ok()).unwrap_or(10_000);
    let runs: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(21);
    let dir = Path::new("target/bench-fixtures").join(format!("list-{count}"));
    make_folder(&dir, count)?;

    let (mut scan, mut by_name, mut by_date, mut by_size, mut total) =
        (vec![], vec![], vec![], vec![], vec![]);
    let mut listed = 0;
    for run in 0..runs {
        let t0 = Instant::now();
        let c = FolderCollection::scan(&dir, &ScanOptions::default(), &CancelToken::default())?;
        let t1 = Instant::now();
        let mut list = FileList::new(Sort::default());
        list.replace(c.into_entries(), None);
        let t2 = Instant::now();
        listed = list.len();
        let time_sort = |key, list: &mut FileList| {
            let t = Instant::now();
            list.set_sort(Sort {
                key,
                descending: false,
            });
            t.elapsed()
        };
        let date = time_sort(SortKey::Date, &mut list);
        let size = time_sort(SortKey::Size, &mut list);
        if run > 0 {
            scan.push(t1 - t0);
            by_name.push(t2 - t1);
            total.push(t2 - t0);
            by_date.push(date);
            by_size.push(size);
        }
    }
    println!(
        "폴더 {} : 파일 {count}개 중 이미지 {listed}개",
        dir.display()
    );
    stats("순회(scan)", scan);
    stats("이름 자연순 정렬", by_name);
    stats("순회 + 이름 정렬 (P5)", total);
    stats("날짜순 재정렬", by_date);
    stats("크기순 재정렬", by_size);
    Ok(())
}
