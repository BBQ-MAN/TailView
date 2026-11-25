//! 압축 벤치(performance.md P7 + 솔리드 넘김). 입력은 코드로 만들고 커밋하지 않는다(`target/bench-fixtures/`).
//!   cargo run --release -p tailview-core --example bench_archive -- gen
//!   cargo run --release -p tailview-core --example bench_archive -- open <파일> [반복=11]   (열기 → 첫 쪽 디코드)
//!   cargo run --release -p tailview-core --example bench_archive -- page <파일>             (앞에서 뒤로 넘기며 쪽마다 읽기)
//! `open`은 반복마다 기억해 둔 압축을 비워 "처음 열기"만 잰다. 중앙값·p95·최대를 ms로 낸다.

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use std::io::{Cursor, Write};
use std::path::Path;
use std::time::Instant;
use tailview_core::{
    ArchiveCollection, CancelToken, DecodeOptions, FileList, Level, NameEncoding, Sort,
    SourceReader, decode, forget_archives,
};

const PAGES: u32 = 200;
/// 쪽 하나가 약 520 KB가 되는 크기(합계 약 100 MB): 노이즈 JPEG.
const W: u32 = 1400;
const H: u32 = 1000;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn jpeg(seed: u64) -> Res<Vec<u8>> {
    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ seed.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    let mut buf = Vec::with_capacity((W * H * 3) as usize);
    for y in 0..H {
        for x in 0..W {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let noise = (rng >> 59) as u8;
            buf.extend_from_slice(&[
                (x * 224 / W) as u8 + noise,
                (y * 224 / H) as u8 + noise,
                ((x + y) * 112 / (W + H)) as u8 + noise,
            ]);
        }
    }
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90).write_image(&buf, W, H, ExtendedColorType::Rgb8)?;
    Ok(out)
}

fn generate() -> Res<()> {
    let dir = Path::new("target/bench-fixtures");
    std::fs::create_dir_all(dir)?;
    let pages: Vec<(String, Vec<u8>)> = (0..PAGES)
        .map(|i| Ok((format!("p{:03}.jpg", i + 1), jpeg(u64::from(i) + 1)?)))
        .collect::<Res<_>>()?;
    let total: usize = pages.iter().map(|(_, d)| d.len()).sum();
    println!("쪽 {PAGES}장, 합계 {:.1} MB", total as f64 / 1e6);

    // CBZ(deflate 없이 저장: JPEG는 어차피 안 줄어든다).
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (n, d) in &pages {
        z.start_file(n, opts)?;
        z.write_all(d)?;
    }
    std::fs::write(dir.join("cbz-200.cbz"), z.finish()?.into_inner())?;

    // TAR.GZ.
    let mut t = tar::Builder::new(Vec::new());
    for (n, d) in &pages {
        let mut h = tar::Header::new_gnu();
        h.set_size(d.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        t.append_data(&mut h, n, d.as_slice())?;
    }
    let tar_bytes = t.into_inner()?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&tar_bytes)?;
    std::fs::write(dir.join("tar-200.tar.gz"), gz.finish()?)?;
    // TAR.XZ·TAR.ZST(목록 만들기가 스트림 전체를 풀어야 하는 형식의 속도 비교용).
    let mut xz = lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1))?;
    xz.write_all(&tar_bytes)?;
    std::fs::write(dir.join("tar-200.tar.xz"), xz.finish()?)?;
    std::fs::write(
        dir.join("tar-200.tar.zst"),
        ruzstd::encoding::compress_to_vec(
            tar_bytes.as_slice(),
            ruzstd::encoding::CompressionLevel::Fastest,
        ),
    )?;

    // 솔리드 7z(블록 하나, LZMA2 빠른 설정).
    use sevenz_rust2::encoder_options::Lzma2Options;
    use sevenz_rust2::{
        ArchiveEntry, ArchiveWriter, EncoderConfiguration, EncoderMethod, SourceReader as Src,
    };
    let mut w = ArchiveWriter::new(Cursor::new(Vec::new()))?;
    w.set_content_methods(vec![
        EncoderConfiguration::new(EncoderMethod::LZMA2)
            .with_options(Lzma2Options::from_level(1).into()),
    ]);
    let metas: Vec<ArchiveEntry> = pages
        .iter()
        .map(|(n, _)| ArchiveEntry::new_file(n))
        .collect();
    let readers: Vec<Src<Cursor<Vec<u8>>>> = pages
        .iter()
        .map(|(_, d)| Src::new(Cursor::new(d.clone())))
        .collect();
    w.push_archive_entries(metas, readers)?;
    std::fs::write(dir.join("solid-200.7z"), w.finish()?.into_inner())?;
    println!(
        "생성: {}/cbz-200.cbz, tar-200.tar.gz·.tar.xz·.tar.zst, solid-200.7z",
        dir.display()
    );
    Ok(())
}

fn first_entry(path: &Path) -> Res<tailview_core::Entry> {
    let c = ArchiveCollection::open(path, NameEncoding::Auto, &CancelToken::default())?;
    let mut list = FileList::new(Sort::default());
    list.replace(c.into_entries(), None);
    list.first();
    Ok(list.current().ok_or("빈 목록")?.clone())
}

fn stats(label: &str, mut v: Vec<f64>) {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let p = |q: f64| {
        let rank = ((q * n as f64).ceil() as usize).clamp(1, n.max(1));
        v.get(rank - 1).copied().unwrap_or(0.0)
    };
    println!(
        "{label}: 중앙값 {:.1} ms, p95 {:.1} ms, 최대 {:.1} ms (n={n})",
        p(0.5),
        p(0.95),
        p(1.0),
    );
}

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("gen") => generate(),
        Some("open") => {
            let path = Path::new(args.get(1).ok_or("파일 경로가 필요하다")?);
            let runs: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(11);
            let (mut list_ms, mut first_ms, mut total_ms) = (vec![], vec![], vec![]);
            for i in 0..runs {
                forget_archives();
                let t0 = Instant::now();
                let entry = first_entry(path)?;
                let t1 = Instant::now();
                let (bytes, _) = SourceReader.read(&entry.id, 1 << 30)?;
                let img = decode(
                    &bytes,
                    &DecodeOptions {
                        level: Level::Screen,
                        screen_max_side: 4096,
                        ..DecodeOptions::default()
                    },
                )?;
                let t2 = Instant::now();
                let ms = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.0;
                if i > 0 {
                    list_ms.push(ms(t0, t1));
                    first_ms.push(ms(t1, t2));
                    total_ms.push(ms(t0, t2));
                }
                if i == 0 {
                    println!("첫 쪽 {}x{} {}", img.width, img.height, entry.display_name);
                }
            }
            stats("목록 만들기", list_ms);
            stats("첫 쪽 읽기+디코드", first_ms);
            stats("열기 → 첫 쪽(코어)", total_ms);
            Ok(())
        }
        Some("page") => {
            let path = Path::new(args.get(1).ok_or("파일 경로가 필요하다")?);
            forget_archives();
            let c = ArchiveCollection::open(path, NameEncoding::Auto, &CancelToken::default())?;
            let mut list = FileList::new(Sort::default());
            list.replace(c.into_entries(), None);
            let ids: Vec<_> = list.entries().iter().map(|e| e.id.clone()).collect();
            let mut per_page = Vec::new();
            let t = Instant::now();
            for id in &ids {
                let s = Instant::now();
                let (b, _) = SourceReader.read(id, 1 << 30)?;
                std::hint::black_box(&b);
                per_page.push(s.elapsed().as_secs_f64() * 1000.0);
            }
            println!(
                "{}쪽 전체 {:.0} ms",
                ids.len(),
                t.elapsed().as_secs_f64() * 1000.0
            );
            stats("쪽 읽기(앞에서 뒤로)", per_page);
            Ok(())
        }
        _ => {
            println!("사용: gen | open <파일> [반복] | page <파일>");
            Ok(())
        }
    }
}
