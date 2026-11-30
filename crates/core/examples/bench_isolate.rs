//! 하위 프로세스 격리 디코드 측정(ISO-4, 설계 6절 P-iso1~3). 기능 `svg`·`avif`를 켠 빌드에서만 일한다.
//! 자식은 **기능을 켠 release 앱 바이너리**(`tailview --decode-worker`)여야 한다(이 예제 파일이 자식이 되지 못한다).
//!   cargo build --release -p tailview-ui --features avif,svg
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> empty [횟수]    (P-iso1: 기동 + 빈 왕복)
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> svg3 [횟수]     (P-iso2: SVG 3종, 같은 프로세스 대비)
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> big [횟수]      (P-iso3: 3840×2160 한 장 왕복 + 파이프 복사 33 MB)
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> avif <파일> [횟수] (P-iso3: AVIF 한 장 왕복)
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> folder [장수]   (P-iso4: SVG 폴더 섬네일 총 시간, 작업자 2)
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> text [장수]     (P-iso5: 텍스트 SVG 연속, 시스템 글꼴 로딩)
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> once <svg 파일>   (문서 한 장을 격리로 한 번: 결과 종류·시간)
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> rss <pid> [횟수]  (`isolate::rss_kib` 값과 호출 시간: 작업 관리자·활성 상태 보기 값과 비교, 실기기용)
//!   cargo run --release -p tailview-core --features avif,svg --example bench_isolate -- <앱 바이너리> noise-png <경로> <가로> <세로> (AVIF 입력용 노이즈 PNG)

#[cfg(not(any(feature = "svg", feature = "avif")))]
fn main() {
    println!("bench_isolate needs the cargo features `svg` or `avif`: skipped");
}

#[cfg(any(feature = "svg", feature = "avif"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    imp::main()
}

#[cfg(any(feature = "svg", feature = "avif"))]
mod imp {
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tailview_core::decode::{DecodeOptions, Format};
    use tailview_core::isolate::{WorkerCmd, run};
    use tailview_core::{Level, decode};

    type R = Result<(), Box<dyn std::error::Error>>;

    pub fn main() -> R {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let arg = |i: usize| args.get(i).map(String::as_str);
        // 자식은 작업 디렉터리를 임시 폴더로 바꿔 기동하므로 상대 경로는 길을 잃는다: 절대 경로로.
        let exe = std::fs::canonicalize(PathBuf::from(
            arg(0).ok_or("usage: bench_isolate <app binary> <mode> ...")?,
        ))?;
        let n = |i: usize, default: usize| arg(i).and_then(|s| s.parse().ok()).unwrap_or(default);
        let cmd = WorkerCmd::for_exe(exe);
        let done = match arg(1) {
            Some("empty") => empty(&cmd, n(2, 100)),
            Some("svg3") => svg3(&cmd, n(2, 10)),
            Some("big") => big(&cmd, n(2, 10)),
            Some("avif") => avif(&cmd, arg(2).ok_or("avif <file>")?, n(3, 5)),
            Some("once") => once(&cmd, arg(2).ok_or("once <svg file>")?),
            Some("folder") => folder(&cmd, n(2, 200)),
            Some("text") => text(&cmd, n(2, 10)),
            Some("rss") => rss(
                arg(2).and_then(|s| s.parse().ok()).ok_or("rss <pid>")?,
                n(3, 20),
            ),
            Some("noise-png") => noise_png(
                arg(2).ok_or("noise-png <path> <w> <h>")?,
                n(3, 4096) as u32,
                n(4, 3072) as u32,
            ),
            _ => Err(
                "modes: empty | svg3 | big | avif <file> | once <svg file> | folder | text | rss <pid> | noise-png <path> <w> <h>"
                    .into(),
            ),
        };
        // 메모리 감시가 꺼졌던 적이 있나(측정 실패가 이어지면 그 작업은 시한이 짧아진다, M2): 0이어야 정상이다.
        println!(
            "isolate diagnostics: {:?}",
            tailview_core::isolate::diagnostics()
        );
        done
    }

    fn ms(d: Duration) -> f64 {
        d.as_secs_f64() * 1000.0
    }

    /// 중앙값·p95(가장 가까운 순위)·최소·최대.
    fn stats(label: &str, mut v: Vec<Duration>) {
        v.sort();
        let at = |q: f64| {
            let i = ((v.len() as f64 * q).ceil() as usize).saturating_sub(1);
            v.get(i.min(v.len().saturating_sub(1)))
                .copied()
                .unwrap_or_default()
        };
        println!(
            "{label:<44} n={:<4} p50 {:>8.1} ms  p95 {:>8.1} ms  min {:>8.1}  max {:>8.1}",
            v.len(),
            ms(at(0.5)),
            ms(at(0.95)),
            ms(v.first().copied().unwrap_or_default()),
            ms(v.last().copied().unwrap_or_default()),
        );
    }

    fn screen() -> DecodeOptions {
        DecodeOptions {
            level: Level::Screen,
            screen_max_side: 2048,
            ..DecodeOptions::default()
        }
    }

    fn isolated(
        cmd: &WorkerCmd,
        bytes: &[u8],
        format: Format,
        opts: &DecodeOptions,
    ) -> Result<Duration, Box<dyn std::error::Error>> {
        // 입력 복사는 재지 않는다(서비스 경로는 소유한 버퍼를 `Arc`로 넘겨 복사가 없다).
        let input = Arc::new(bytes.to_vec());
        let t = Instant::now();
        run(cmd, input, format, opts, t + Duration::from_secs(120), None)?;
        Ok(t.elapsed())
    }

    fn in_process(
        bytes: &[u8],
        opts: &DecodeOptions,
    ) -> Result<Duration, Box<dyn std::error::Error>> {
        let t = Instant::now();
        decode(bytes, opts)?;
        Ok(t.elapsed())
    }

    fn empty(cmd: &WorkerCmd, n: usize) -> R {
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"/>";
        // 1x1 SVG는 "원본 크기"가 2048로 커지므로(벡터라 흐려지지 않는다) 화면 한 변을 16으로 줄여 결과가 16x16(1 KiB)인 진짜 빈 왕복을 잰다.
        let tiny = DecodeOptions {
            level: Level::Screen,
            screen_max_side: 16,
            ..DecodeOptions::default()
        };
        let wide = screen();
        for _ in 0..3 {
            isolated(cmd, svg, Format::Svg, &tiny)?;
        }
        // 바닥: 프로세스를 띄워 stdin을 곧바로 닫고 끝나길 기다린다(실행 파일 읽기·동적 연결·런타임 시작 + 프로토콜 오류 응답).
        let mut floor = Vec::new();
        for _ in 0..n {
            let t = Instant::now();
            let mut c = Command::new(&cmd.exe);
            c.args(&cmd.args)
                .env_clear()
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            c.status()?;
            floor.push(t.elapsed());
        }
        stats("P-iso1 spawn + exit (stdin closed)", floor);
        // 디코드 없이 파이프라인만: 쓰레기 입력은 자식이 오류 응답을 곧바로 돌려준다(시작·요청 읽기·응답·종료 확인).
        let mut garbage = Vec::new();
        for _ in 0..n {
            let input = Arc::new(b"x".to_vec());
            let t = Instant::now();
            let _ = run(
                cmd,
                input,
                Format::Svg,
                &tiny,
                t + Duration::from_secs(30),
                None,
            );
            garbage.push(t.elapsed());
        }
        stats("P-iso1 run() with garbage (error reply)", garbage);
        for (label, opts) in [
            ("P-iso1 empty round trip (1x1 SVG -> 16x16)", &tiny),
            ("   1x1 SVG -> 2048x2048 (16.7 MB result)", &wide),
        ] {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            for _ in 0..n {
                a.push(isolated(cmd, svg, Format::Svg, opts)?);
                b.push(in_process(svg, opts)?);
            }
            stats(label, a);
            stats("   same document, same process", b);
        }
        Ok(())
    }

    fn icon_svg() -> String {
        // 아이콘 한 장(약 5 KB): 그라디언트 + 곡선 경로 60개.
        let mut s = String::from(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"128\" height=\"128\" viewBox=\"0 0 128 128\"><defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#4a90d9\"/><stop offset=\"1\" stop-color=\"#1c3d6e\"/></linearGradient></defs>",
        );
        for i in 0..60u32 {
            let (x, y) = (8 + (i * 7) % 100, 8 + (i * 13) % 100);
            s.push_str(&format!(
                "<path d=\"M{x} {y}c10 -8 22 4 12 14s-20 6 -12 -14z\" fill=\"url(#g)\" stroke=\"#fff\" stroke-width=\"1\" opacity=\"0.{}\"/>",
                5 + i % 5
            ));
        }
        s.push_str("</svg>");
        s
    }

    fn inkscape_svg(paths: u32) -> String {
        let mut s = String::from(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\" xmlns:sodipodi=\"http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd\" width=\"210mm\" height=\"297mm\" viewBox=\"0 0 210 297\"><sodipodi:namedview id=\"base\" inkscape:zoom=\"1\"/><defs><linearGradient id=\"g\"><stop offset=\"0\" style=\"stop-color:#ff0000;stop-opacity:1\"/><stop offset=\"1\" style=\"stop-color:#0000ff;stop-opacity:1\"/></linearGradient><filter id=\"b\" style=\"color-interpolation-filters:sRGB\" x=\"-0.1\" y=\"-0.1\" width=\"1.2\" height=\"1.2\"><feGaussianBlur stdDeviation=\"1.5\"/></filter></defs><g inkscape:label=\"Layer 1\" inkscape:groupmode=\"layer\" id=\"layer1\">",
        );
        for i in 0..paths {
            let (x, y) = ((i * 37) % 190 + 5, (i * 53) % 270 + 5);
            s.push_str(&format!(
                "<path id=\"p{i}\" style=\"fill:url(#g);fill-opacity:0.8;stroke:#222;stroke-width:0.3\" d=\"M{x} {y} l6 2 l-2 7 l-5 -3 z\"/>"
            ));
        }
        s.push_str("<g style=\"filter:url(#b)\" transform=\"rotate(10 50 50)\"><circle cx=\"50\" cy=\"50\" r=\"20\" fill=\"#0f0\"/></g></g></svg>");
        s
    }

    fn svg3(cmd: &WorkerCmd, n: usize) -> R {
        let docs = [
            ("icon 5 KB", icon_svg(), n),
            ("Inkscape-style 400 paths", inkscape_svg(400), n),
            ("45,000 paths (~4.7 MB)", inkscape_svg(45_000), n.min(5)),
        ];
        let opts = screen();
        for (label, doc, runs) in docs {
            let bytes = doc.as_bytes();
            // 첫 호출은 버린다(코드 페이지·할당기 데움; 격리 쪽은 새 프로세스라 매번 같다).
            in_process(bytes, &opts)?;
            isolated(cmd, bytes, Format::Svg, &opts)?;
            let (mut a, mut b) = (Vec::new(), Vec::new());
            // 번갈아 돌려 기계 부하의 흔들림을 두 쪽이 같이 받는다.
            for _ in 0..runs {
                a.push(in_process(bytes, &opts)?);
                b.push(isolated(cmd, bytes, Format::Svg, &opts)?);
            }
            println!("-- {label} ({} bytes), Screen 2048", bytes.len());
            stats("   same process", a);
            stats("   isolated (run())", b);
        }
        Ok(())
    }

    fn big(cmd: &WorkerCmd, n: usize) -> R {
        // 3840×2160 한 장(RGBA 33,177,600 B)을 Full로: 결과 복사 비용을 같은 프로세스 렌더 시간 위에서 본다.
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"3840\" height=\"2160\"><rect width=\"3840\" height=\"2160\" fill=\"#336699\"/><circle cx=\"1920\" cy=\"1080\" r=\"800\" fill=\"#ffcc00\"/></svg>";
        let opts = DecodeOptions {
            level: Level::Full,
            ..DecodeOptions::default()
        };
        round_trip(
            "P-iso3 3840x2160 SVG, Full (33 MB result)",
            cmd,
            svg.as_bytes(),
            Format::Svg,
            &opts,
            n,
        )?;
        pipe_copy(n)
    }

    fn avif(cmd: &WorkerCmd, file: &str, n: usize) -> R {
        let bytes = std::fs::read(file)?;
        let opts = DecodeOptions {
            level: Level::Full,
            ..DecodeOptions::default()
        };
        round_trip(
            &format!("P-iso3 AVIF {file} ({} bytes), Full", bytes.len()),
            cmd,
            &bytes,
            Format::Avif,
            &opts,
            n,
        )
    }

    fn round_trip(
        label: &str,
        cmd: &WorkerCmd,
        bytes: &[u8],
        format: Format,
        opts: &DecodeOptions,
        n: usize,
    ) -> R {
        let img = decode(bytes, opts)?;
        let (w, h) = (img.width, img.height);
        in_process(bytes, opts)?;
        isolated(cmd, bytes, format, opts)?;
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for _ in 0..n {
            a.push(in_process(bytes, opts)?);
            b.push(isolated(cmd, bytes, format, opts)?);
        }
        println!(
            "-- {label}: result {w}x{h} = {} B",
            u64::from(w) * u64::from(h) * 4
        );
        stats("   same process", a);
        stats("   isolated (run())", b);
        Ok(())
    }

    /// 파이프 복사만: `cat`에 33 MB를 쓰며 동시에 돌려받는다(쓰기·읽기 두 스레드, 자식 처리 없음).
    fn pipe_copy(n: usize) -> R {
        const BYTES: usize = 3840 * 2160 * 4;
        let data = vec![0x5Au8; BYTES];
        let mut v = Vec::new();
        for _ in 0..n {
            let t = Instant::now();
            let mut child = Command::new("/bin/cat")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let (Some(mut stdin), Some(mut stdout)) = (child.stdin.take(), child.stdout.take())
            else {
                return Err("no pipes".into());
            };
            let payload = data.as_slice();
            let got = std::thread::scope(|s| {
                // 다 쓰면 닫아 `cat`이 끝을 알게 한다(안 닫으면 읽기가 영영 끝나지 않는다).
                let w = s.spawn(move || {
                    let done = stdin.write_all(payload);
                    drop(stdin);
                    done
                });
                let r = s.spawn(move || {
                    let mut sink = Vec::with_capacity(BYTES);
                    stdout.read_to_end(&mut sink).map(|_| sink.len())
                });
                let _ = w.join();
                r.join()
            });
            child.wait()?;
            if !matches!(got, Ok(Ok(len)) if len == BYTES) {
                return Err("pipe copy lost bytes".into());
            }
            v.push(t.elapsed());
        }
        stats("   pipe round trip 33 MB through /bin/cat", v);
        Ok(())
    }

    fn once(cmd: &WorkerCmd, file: &str) -> R {
        let bytes = std::fs::read(file)?;
        let opts = DecodeOptions {
            level: Level::Screen,
            screen_max_side: 2048,
            ..DecodeOptions::default()
        };
        let t = Instant::now();
        let r = run(
            cmd,
            Arc::new(bytes),
            Format::Svg,
            &opts,
            t + Duration::from_secs(10),
            None,
        );
        match r {
            Ok(done) => println!(
                "{file}: decoded {}x{} after {:.2} s",
                done.image.width,
                done.image.height,
                t.elapsed().as_secs_f64()
            ),
            Err(e) => println!("{file}: {e} after {:.2} s", t.elapsed().as_secs_f64()),
        }
        Ok(())
    }

    /// P-iso4: 아이콘 SVG `count`장을 섬네일 크기(긴 변 256)로, 작업자 둘이 나눠 푼다(서비스의 섬네일 작업자·전역 자식 상한이 둘). 같은 프로세스 대비 총 시간.
    fn folder(cmd: &WorkerCmd, count: usize) -> R {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let docs: Vec<String> = (0..count)
            .map(|i| icon_svg().replacen("0.5", &format!("0.{}", 1 + i % 9), 1))
            .collect();
        let opts = DecodeOptions {
            level: Level::Screen,
            screen_max_side: 256,
            ..DecodeOptions::default()
        };
        for iso in [false, true] {
            let next = AtomicUsize::new(0);
            let t = Instant::now();
            std::thread::scope(|s| {
                let work = || {
                    while let Some(doc) = docs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let _ = if iso {
                            isolated(cmd, doc.as_bytes(), Format::Svg, &opts).map(drop)
                        } else {
                            in_process(doc.as_bytes(), &opts).map(drop)
                        };
                    }
                };
                for _ in 0..2 {
                    s.spawn(work);
                }
            });
            let total = t.elapsed();
            println!(
                "P-iso4 {count} icon SVGs -> 256 px, 2 workers, {:<13} total {:>8.1} ms  ({:.2} ms/file)",
                if iso { "isolated" } else { "same process" },
                ms(total),
                ms(total) / count as f64
            );
        }
        Ok(())
    }

    /// P-iso5: 텍스트가 든 SVG를 연속으로. 같은 프로세스는 시스템 글꼴을 한 번 불러 모두가 공유하고(`OnceLock`), 격리는 자식마다 새로 불러온다.
    fn text(cmd: &WorkerCmd, n: usize) -> R {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"100\"><text x=\"10\" y=\"60\" font-size=\"40\" font-family=\"sans-serif\">Hello 안녕 tailview</text></svg>";
        let opts = screen();
        let mut a = Vec::new();
        for _ in 0..n {
            a.push(in_process(svg.as_bytes(), &opts)?);
        }
        let mut b = Vec::new();
        for _ in 0..n {
            b.push(isolated(cmd, svg.as_bytes(), Format::Svg, &opts)?);
        }
        let sum = |v: &[Duration]| ms(v.iter().sum());
        println!(
            "P-iso5 text SVG x{n}: same process total {:.0} ms (first {:.0} ms), isolated total {:.0} ms (first {:.0} ms)",
            sum(&a),
            ms(a.first().copied().unwrap_or_default()),
            sum(&b),
            ms(b.first().copied().unwrap_or_default())
        );
        stats("   same process (each)", a);
        stats("   isolated (each)", b);
        Ok(())
    }

    /// `rss_kib`가 돌려주는 값과 호출 한 번의 시간(macOS `ps`·Windows `tasklist`가 외부 프로세스라 느릴 수 있다).
    fn rss(pid: u32, n: usize) -> R {
        let mut v = Vec::new();
        let mut last = None;
        for _ in 0..n {
            let t = Instant::now();
            last = tailview_core::isolate::rss_kib(pid);
            v.push(t.elapsed());
        }
        println!("pid {pid}: rss_kib = {last:?}");
        stats("   rss_kib() call", v);
        Ok(())
    }

    fn noise_png(path: &str, w: u32, h: u32) -> R {
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        let img = image::RgbImage::from_fn(w, h, |x, y| {
            rng = rng
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let noise = (rng >> 59) as u8;
            image::Rgb([
                (x * 224 / w) as u8 + noise,
                (y * 224 / h) as u8 + noise,
                ((x + y) * 112 / (w + h)) as u8 + noise,
            ])
        });
        img.save(path)?;
        println!("wrote {path} ({w}x{h})");
        Ok(())
    }
}
