//! 메타데이터 샘플 생성·읽기 시간 측정(M7). 커밋하지 않는 파일은 지정한 폴더(`target/meta-fixtures/`)에 둔다.
//!   cargo run --release -p tailview-core --example meta_fixtures -- gen <폴더>
//!   cargo run --release -p tailview-core --example meta_fixtures -- bench [반복 수]   (24 MP JPEG의 EXIF 읽기)
//! 샘플은 전부 코드로 만든다(`docs/assets.md`).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tailview_core::meta::report::read_meta;
use tailview_core::meta::samples::*;
use tailview_core::meta::{ByteSource, MetaLimits};
use tailview_core::{Limits, MetaService, MetaState, SourceId, SourceReader};

type Res = Result<(), Box<dyn std::error::Error>>;

fn camera(model: &str, gps: Option<IfdSpec>, thumb: bool, w: u32, h: u32) -> Vec<u8> {
    let mut ifd = camera_ifd();
    // 방향은 정상(1)으로: 세로 쪽이 가로로 돌아 두 쪽 보기에서 혼자 보이지 않게 한다.
    ifd.tags.retain(|(t, _)| *t != 0x0110 && *t != 0x0112);
    ifd.tags.push((0x0110, V::ascii(model)));
    ifd.tags.push((0x0112, V::Short(vec![1])));
    ifd.gps = gps.map(Box::new);
    if thumb {
        ifd.thumbnail = Some(jpeg_image(160, 107));
    }
    jpeg_with_exif(&jpeg_image(w, h), &ifd, true)
}

fn generate(dir: &Path) -> Res {
    std::fs::create_dir_all(dir.join("pair"))?;
    let seoul = || Some(gps_ifd("N", [37, 33, 59], "E", [126, 58, 41]));
    let buenos_aires = Some(gps_ifd("S", [34, 36, 12], "W", [58, 22, 54]));
    let w = |name: &str, bytes: Vec<u8>| std::fs::write(dir.join(name), bytes);
    w("exif-camera.jpg", camera("X100", None, true, 1200, 800))?;
    w(
        "gps-seoul.jpg",
        camera("X100 GPS", seoul(), true, 1200, 800),
    )?;
    w(
        "gps-buenos-aires.jpg",
        camera("X100 Sur", buenos_aires, false, 1200, 800),
    )?;
    let packet = xmp_packet(
        "가을 산책",
        "홍길동",
        4,
        &["가을", "산책", "tailview"],
        "Sample Editor 2.0",
    );
    w(
        "xmp.jpg",
        jpeg_with_xmp(&camera("X100", None, false, 1200, 800), &packet),
    )?;
    let mut ua = b"UNICODE\0".to_vec();
    ua.extend(
        "긴 한글 코멘트 "
            .repeat(20)
            .encode_utf16()
            .flat_map(u16::to_be_bytes),
    );
    let mut ifd = camera_ifd();
    if let Some(e) = ifd.exif.as_mut() {
        e.tags.push((0x9286, V::Undefined(ua)));
    }
    w(
        "long-korean.jpg",
        jpeg_with_exif(&jpeg_image(1200, 800), &ifd, false),
    )?;
    let base = png_image(1024, 768);
    w(
        "sd-a1111.png",
        png_with_chunks(&base, &[text_chunk("parameters", &webui_parameters())]),
    )?;
    w(
        "comfy.png",
        png_with_chunks(&base, &[text_chunk("prompt", &comfy_prompt_json())]),
    )?;
    w(
        "novelai.png",
        png_with_chunks(
            &base,
            &[
                text_chunk("Comment", &novelai_comment_json()),
                text_chunk("Software", "NovelAI"),
            ],
        ),
    )?;
    w(
        "raw-text.png",
        png_with_chunks(
            &base,
            &[
                text_chunk("Author", "me"),
                ztxt_chunk("Note", "압축된 메모"),
            ],
        ),
    )?;
    // 손상: EXIF 머리는 맞고 IFD 오프셋이 모두 범위 밖 / 잘린 PNG / 거대한 zTXt 폭탄.
    w(
        "broken-exif.jpg",
        jpeg_with_app1(
            &jpeg_image(800, 600),
            b"Exif\0\0II*\0\xff\xff\xff\xffgarbage",
        ),
    )?;
    let bomb = png_with_chunks(&base, &[ztxt_chunk("bomb", &"\0".repeat(32 * 1024 * 1024))]);
    w("ztxt-bomb.png", bomb)?;
    let png = png_with_chunks(&base, &[text_chunk("parameters", &webui_parameters())]);
    w(
        "truncated.png",
        png.get(..png.len() / 2).unwrap_or(&[]).to_vec(),
    )?;
    w("pair/a.jpg", camera("LEFT PAGE", None, false, 900, 1200))?;
    w(
        "pair/b.jpg",
        camera("RIGHT PAGE", seoul(), false, 900, 1200),
    )?;
    println!("완료: {}", dir.display());
    Ok(())
}

fn median_p95(mut v: Vec<Duration>) -> (Duration, Duration) {
    v.sort();
    let at = |q: f64| {
        v.get(((v.len() as f64 - 1.0) * q).round() as usize)
            .copied()
            .unwrap_or_default()
    };
    (at(0.5), at(0.95))
}

struct File(tailview_core::source::OpenSource);

impl ByteSource for File {
    fn size(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&mut self, offset: u64, len: usize) -> Option<Vec<u8>> {
        self.0.read_range(offset, len).ok()
    }
}

fn bench(reps: usize) -> Res {
    let dir = std::env::temp_dir().join(format!("tailview-meta-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let t = Instant::now();
    let big = camera(
        "X100 24MP",
        Some(gps_ifd("N", [37, 33, 59], "E", [126, 58, 41])),
        true,
        6000,
        4000,
    );
    // 그라디언트 JPEG는 아주 작게 압축된다: 실제 사진 크기(약 12 MiB)가 되도록 끝에 노이즈를 덧붙인다(읽지 않는 구간).
    let mut big = big;
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    big.extend((0..12 * 1024 * 1024).map(|_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x as u8
    }));
    let path = dir.join("24mp.jpg");
    std::fs::write(&path, &big)?;
    println!(
        "24 MP JPEG(EXIF·GPS·썸네일 포함) {} MiB 생성 {:?}",
        big.len() / (1024 * 1024),
        t.elapsed()
    );
    let id = SourceId::File { path: path.clone() };
    // (1) 어댑터 + read_meta(스레드 전환 없음): 파일 열기 → 필요한 구간만 읽기 → 파싱.
    let mut times = Vec::new();
    for _ in 0..reps + 1 {
        let t = Instant::now();
        let open = SourceReader.open(&id, 1 << 30)?;
        let mut f = File(open);
        let r = read_meta(&mut f, &MetaLimits::default());
        let dt = t.elapsed();
        assert!(r.exif.is_some());
        times.push(dt);
    }
    times.remove(0); // 첫 회(파일 캐시) 버림
    let (m, p) = median_p95(times);
    println!("read_meta(열기+구간 읽기+파싱) 중앙값 {m:?} p95 {p:?} (n={reps})");
    // (2) 서비스 왕복: set_wanted → 작업 스레드 → Ready(정보 창을 연 뒤 표시까지에 가까운 값).
    let mut times = Vec::new();
    for _ in 0..reps + 1 {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let waker: tailview_core::Waker = Arc::new(move || {
            if let Ok(t) = tx.lock() {
                let _ = t.send(());
            }
        });
        let s = MetaService::new(Limits::default(), waker);
        let t = Instant::now();
        s.set_wanted(vec![id.clone()]);
        loop {
            if matches!(s.get(&id), Some(MetaState::Ready(_))) {
                break;
            }
            let _ = rx.recv_timeout(Duration::from_millis(50));
        }
        times.push(t.elapsed());
    }
    times.remove(0);
    let (m, p) = median_p95(times);
    println!("서비스 왕복(set_wanted → Ready) 중앙값 {m:?} p95 {p:?} (n={reps})");
    // (3) 파일을 통째로 읽는 경우와 비교(구간 읽기의 이득).
    let t = Instant::now();
    let all = std::fs::read(&path)?;
    println!(
        "참고: 파일 전체 읽기 {:?} ({} MiB)",
        t.elapsed(),
        all.len() / (1024 * 1024)
    );
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}

fn main() -> Res {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("gen") => generate(Path::new(
            args.get(1).map_or("target/meta-fixtures", String::as_str),
        )),
        Some("bench") => bench(args.get(1).and_then(|n| n.parse().ok()).unwrap_or(20)),
        _ => {
            eprintln!("사용: meta_fixtures gen <폴더> | bench [반복 수]");
            Ok(())
        }
    }
}
