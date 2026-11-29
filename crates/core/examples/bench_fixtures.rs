//! 벤치 입력 생성·코어 디코드 시간 측정(커밋하지 않는 파일은 `target/bench-fixtures/`).
//!   cargo run --release -p tailview-core --example bench_fixtures -- gen
//!   cargo run --release -p tailview-core --example bench_fixtures -- flip   (넘김 벤치용 폴더 둘)
//!   cargo run --release -p tailview-core --example bench_fixtures -- spread (두 쪽 보기 벤치용 세로로 긴 24 MP 12쪽)
//!   cargo run --release -p tailview-core --example bench_fixtures -- webtoon (웹툰 스크롤 벤치용 800×4000 안팎 JPEG 1000장)
//!   cargo run --release -p tailview-core --example bench_fixtures -- thumbs (썸네일 벤치용 2~6 MP JPEG 1000장)
//!   cargo run --release -p tailview-core --example bench_fixtures -- decode <파일> [반복 수]

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use std::path::Path;
use std::time::Instant;
use tailview_core::{DecodeOptions, Level, decode};

/// 고정 시드 노이즈 + 그라디언트(JPEG 품질 90). 같은 입력이 항상 같은 파일을 만든다.
fn make_jpeg(path: &Path, w: u32, h: u32) -> Result<(), Box<dyn std::error::Error>> {
    make_jpeg_seeded(path, w, h, 0)
}

/// `seed`가 다르면 내용이 다른 파일이 된다(0이 기본 시드).
fn make_jpeg_seeded(
    path: &Path,
    w: u32,
    h: u32,
    seed: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ seed.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    let mut buf = Vec::new();
    buf.try_reserve_exact(w as usize * h as usize * 3)?;
    for y in 0..h {
        for x in 0..w {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let noise = (rng >> 59) as u8; // 0..31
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

/// 넘김 벤치 입력(P3·P4). 폴더마다 `FLIP_FILES`장(넘김 100번 + 첫 장).
///  - `flip-small/`: 서로 다른 1280×960 JPEG(작은 해상도 다수).
///  - `flip-24mp/`: 서로 다른 24 MP(6000×4000) JPEG `FLIP_24MP_DISTINCT`장을 만들고 나머지는 그 파일의 하드 링크
///    (디스크를 아끼려는 것이다. 경로가 다르니 목록·캐시에서는 다른 항목이고 디코드 비용은 같다).
const FLIP_FILES: u32 = 105;
const FLIP_24MP_DISTINCT: u32 = 4;

fn gen_flip(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let small = root.join("flip-small");
    let big = root.join("flip-24mp");
    std::fs::create_dir_all(&small)?;
    std::fs::create_dir_all(&big)?;
    for i in 0..FLIP_FILES {
        let p = small.join(format!("s{i:03}.jpg"));
        if !p.exists() {
            make_jpeg_seeded(&p, 1280, 960, u64::from(i) + 1)?;
        }
    }
    for i in 0..FLIP_FILES {
        let p = big.join(format!("b{i:03}.jpg"));
        if p.exists() {
            continue;
        }
        if i < FLIP_24MP_DISTINCT {
            make_jpeg_seeded(&p, 6000, 4000, u64::from(i) + 1)?;
        } else {
            let base = big.join(format!("b{:03}.jpg", i % FLIP_24MP_DISTINCT));
            std::fs::hard_link(base, &p)?;
        }
    }
    Ok(())
}

/// 두 쪽 보기 벤치 입력: 세로로 긴(4000×6000 = 24 MP) JPEG 12쪽. 서로 다른 4장 + 하드 링크(경로가 다르니 목록·캐시에서는 다른 쪽이다).
/// 가로로 긴 쪽은 혼자 보이므로 세로로 만든다.
fn gen_spread(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let dir = root.join("spread-24mp");
    std::fs::create_dir_all(&dir)?;
    for i in 0..12u32 {
        let p = dir.join(format!("p{i:02}.jpg"));
        if p.exists() {
            continue;
        }
        if i < 4 {
            make_jpeg_seeded(&p, 4000, 6000, u64::from(i) + 1)?;
        } else {
            std::fs::hard_link(dir.join(format!("p{:02}.jpg", i % 4)), &p)?;
        }
    }
    Ok(())
}

/// 웹툰 스크롤 벤치 입력(P9): 폭 800, 높이 3600~4400(5종)인 JPEG 1000장. 서로 다른 5장을 만들고 나머지는 하드 링크
/// (경로가 다르니 목록·캐시에서는 다른 쪽이고 디코드 비용은 같다. 높이가 섞여 있어 추정 → 확정 보정도 일어난다).
const WEBTOON_PAGES: u32 = 1000;
const WEBTOON_HEIGHTS: [u32; 5] = [3600, 3800, 4000, 4200, 4400];

fn gen_webtoon(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let dir = root.join("webtoon-1000");
    std::fs::create_dir_all(&dir)?;
    for i in 0..WEBTOON_PAGES {
        let p = dir.join(format!("w{i:04}.jpg"));
        if p.exists() {
            continue;
        }
        let kind = (i as usize) % WEBTOON_HEIGHTS.len();
        if i < WEBTOON_HEIGHTS.len() as u32 {
            let h = WEBTOON_HEIGHTS.get(kind).copied().unwrap_or(4000);
            make_jpeg_seeded(&p, 800, h, u64::from(i) + 1)?;
        } else {
            std::fs::hard_link(dir.join(format!("w{kind:04}.jpg")), &p)?;
        }
    }
    Ok(())
}

/// 썸네일 벤치 입력(P8): 2~6 MP JPEG 1000장. 서로 다른 5종(1600×1200·2000×1500·2400×1600·2400×2000·2800×2100)을 만들고
/// 나머지는 하드 링크(경로가 다르니 썸네일 요청·디스크 캐시 키는 따로이고 디코드 비용은 같다).
const THUMB_FILES: u32 = 1000;
const THUMB_SIZES: [(u32, u32); 5] = [
    (1600, 1200),
    (2000, 1500),
    (2400, 1600),
    (2400, 2000),
    (2800, 2100),
];

fn gen_thumbs(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let dir = root.join("thumbs-1000");
    std::fs::create_dir_all(&dir)?;
    for i in 0..THUMB_FILES {
        let p = dir.join(format!("t{i:04}.jpg"));
        if p.exists() {
            continue;
        }
        let kind = (i as usize) % THUMB_SIZES.len();
        if i < THUMB_SIZES.len() as u32 {
            let (w, h) = THUMB_SIZES.get(kind).copied().unwrap_or((2000, 1500));
            make_jpeg_seeded(&p, w, h, u64::from(i) + 1)?;
        } else {
            std::fs::hard_link(dir.join(format!("t{kind:04}.jpg")), &p)?;
        }
    }
    Ok(())
}

/// 애니메이션 GIF(재생 중 프레임 시간 표본용): 800×600, 60프레임, 프레임마다 40 ms(25 fps), 무한 반복.
/// 프레임마다 다른 그라디언트 + 움직이는 띠라 인코더가 프레임을 합치지 못한다.
fn make_anim_gif(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame, RgbaImage};
    let mut enc = GifEncoder::new(std::fs::File::create(path)?);
    enc.set_repeat(Repeat::Infinite)?;
    for n in 0..60u32 {
        let img = RgbaImage::from_fn(800, 600, |x, y| {
            let band = (x + n * 13) % 200 < 40;
            let base = ((x * 255 / 800) as u8, (y * 255 / 600) as u8, (n * 4) as u8);
            if band {
                image::Rgba([255 - base.0, 255 - base.1, base.2, 255])
            } else {
                image::Rgba([base.0, base.1, base.2, 255])
            }
        });
        enc.encode_frame(Frame::from_parts(
            img,
            0,
            0,
            Delay::from_numer_denom_ms(40, 1),
        ))?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("gen") => {
            let dir = Path::new("target/bench-fixtures");
            std::fs::create_dir_all(dir)?;
            make_jpeg(&dir.join("24mp.jpg"), 6000, 4000)?;
            make_jpeg(&dir.join("100mp.jpg"), 10000, 10000)?;
            println!("생성: {}", dir.display());
        }
        Some("flip") => {
            let dir = Path::new("target/bench-fixtures");
            gen_flip(dir)?;
            println!("생성: {}/flip-small, flip-24mp", dir.display());
        }
        Some("spread") => {
            let dir = Path::new("target/bench-fixtures");
            gen_spread(dir)?;
            println!("생성: {}/spread-24mp", dir.display());
        }
        Some("webtoon") => {
            let dir = Path::new("target/bench-fixtures");
            gen_webtoon(dir)?;
            println!("생성: {}/webtoon-1000", dir.display());
        }
        Some("thumbs") => {
            let dir = Path::new("target/bench-fixtures");
            gen_thumbs(dir)?;
            println!("생성: {}/thumbs-1000", dir.display());
        }
        Some("anim") => {
            let dir = Path::new("target/bench-fixtures");
            std::fs::create_dir_all(dir)?;
            make_anim_gif(&dir.join("anim-60x40ms.gif"))?;
            println!("생성: {}/anim-60x40ms.gif", dir.display());
        }
        Some("decode") => {
            let path = args.get(1).ok_or("파일 경로가 필요하다")?;
            let runs: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
            let bytes = std::fs::read(path)?;
            let opts = DecodeOptions {
                level: Level::Screen,
                screen_max_side: 4096,
                ..DecodeOptions::default()
            };
            for i in 0..runs {
                let t = Instant::now();
                let img = decode(&bytes, &opts)?;
                println!(
                    "run {i}: {:.1} ms -> {}x{} (원본 {}x{})",
                    t.elapsed().as_secs_f64() * 1000.0,
                    img.width,
                    img.height,
                    img.source_width,
                    img.source_height
                );
            }
        }
        _ => println!("사용: gen | flip | spread | webtoon | anim | decode <파일> [반복 수]"),
    }
    Ok(())
}
