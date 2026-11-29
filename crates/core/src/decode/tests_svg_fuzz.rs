//! 문법 기반 무작위 SVG 퍼징(M9c N6·D-175·D-177): 유효한 XML에 무작위 도형·그룹·`use` 사슬·텍스트와 `defs`(그라디언트·클립·마스크·필터·**큰 패턴**), 참조, `transform`·`style`·
//! `<style>` 규칙을 짠다. D-177 추가: 숫자·키워드·참조를 **XML 문자 참조**로 쓰기, CSS **주석·이스케이프·대소문자**, 중첩 `use` + 기울임, 큰 경계 상자 필터, `<pattern>` 큰 크기·
//! `patternTransform`. 회귀용 소량은 같은 프로세스에서 돌고, 긴 변형은 **하위 프로세스**로 돌린다(abort는 프로세스를 죽이므로 `grammar_fuzz_isolated`가
//! 이 시험 바이너리를 다시 실행해 묶음마다 자식에게 맡기고, 죽은 문서·30초 멈춤·메모리 2 GB 초과를 문서 번호로 찾아 파일로 남긴다).

use super::testgen::limited;
use super::*;
use crate::testutil::Lcg;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NS: &str =
    "xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"";

fn screen(side: u32) -> DecodeOptions {
    DecodeOptions {
        level: Level::Screen,
        screen_max_side: side,
        ..DecodeOptions::default()
    }
}

/// 생성기 상태: 난수와 "적대적 값이 나올 확률의 역수".
struct G {
    rng: Lcg,
    hostile: usize,
}

impl G {
    fn below(&mut self, n: usize) -> usize {
        self.rng.below(n)
    }
}

fn pick<'a>(rng: &mut G, items: &[&'a str]) -> &'a str {
    items.get(rng.below(items.len())).copied().unwrap_or("")
}

/// 무난한 값 가운데서 고르되 `hostile`분의 1은 적대적인 값(적대적인 값이 흔하면 문서 거의 전부가 선검사에서 거부돼 렌더가 안 시험된다).
fn mostly<'a>(rng: &mut G, common: &[&'a str], hostile: &'a str) -> &'a str {
    if rng.below(rng.hostile) == 0 {
        hostile
    } else {
        pick(rng, common)
    }
}

/// 값의 글자 일부를 XML 문자 참조(`&#56;`·`&#x38;`)로 바꿔 쓴다(파서는 풀어 읽는다). 6분의 1 문서 값만.
fn encode(rng: &mut G, v: &str) -> String {
    if rng.below(6) != 0 {
        return v.to_owned();
    }
    v.chars()
        .map(|c| match (c, rng.below(3), rng.below(2)) {
            ('"' | '&' | '<', _, _) => c.to_string(),
            (_, 0, 0) => format!("&#{};", c as u32),
            (_, 0, _) => format!("&#x{:x};", c as u32),
            _ => c.to_string(),
        })
        .collect()
}

/// CSS 선언에 주석·대문자·이스케이프를 섞는다(usvg는 주석을 무시하고, 대문자·이스케이프 이름은 모르는 속성으로 버린다).
fn css_noise(rng: &mut G, decl: &str) -> String {
    let Some((prop, val)) = decl.split_once(':') else {
        return decl.to_owned();
    };
    match rng.below(8) {
        0 => format!("{prop}/**/:{val}"),
        1 => format!("/* c */{prop} : {val}"),
        2 => format!("{}:{val}", prop.to_ascii_uppercase()),
        3 => {
            let mut cs = prop.chars();
            let first = cs.next().map_or(0, |c| c as u32);
            format!("\\{first:x} {}:{val}", cs.as_str())
        }
        4 => format!("{prop}:/**/{val}"),
        _ => decl.to_owned(),
    }
}

fn number(rng: &mut G) -> String {
    pick(
        rng,
        &[
            "0", "1", "-1", "0.5", "2", "10", "1", "100", "0.5", "3", "-2", "1", "5", "1e3",
            "0.0001", "2",
        ],
    )
    .to_owned()
}

fn angle(rng: &mut G) -> String {
    mostly(
        rng,
        &[
            "0", "15", "30", "45", "-30", "60", "10", "20", "-45", "5", "180", "12",
        ],
        pick_hostile_angle(),
    )
    .to_owned()
}

fn pick_hostile_angle() -> &'static str {
    "89.9"
}

fn scale_factor(rng: &mut G) -> String {
    mostly(rng, &["1", "2", "0.5", "-1", "1.5", "3", "1", "2"], "1000").to_owned()
}

fn transform(rng: &mut G) -> String {
    let mut parts = Vec::new();
    for _ in 0..1 + rng.below(3) {
        let part = match rng.below(6) {
            0 => format!("rotate({})", angle(rng)),
            1 => format!("skewX({})", angle(rng)),
            2 => format!("skewY({})", angle(rng)),
            3 => format!("scale({} {})", scale_factor(rng), scale_factor(rng)),
            4 => format!("translate({} {})", number(rng), number(rng)),
            _ => format!(
                "matrix({} {} {} {} {} {})",
                scale_factor(rng),
                pick(rng, &["0", "0", "0.5"]),
                pick(rng, &["0", "0", "0.5"]),
                scale_factor(rng),
                number(rng),
                number(rng)
            ),
        };
        parts.push(part);
    }
    parts.join(" ")
}

fn reference(rng: &mut G) -> String {
    format!(
        "url(#{}{})",
        pick(rng, &["g", "c", "m", "f", "p"]),
        rng.below(4)
    )
}

fn attrs(rng: &mut G) -> String {
    // 속성 이름이 겹치면 XML이 깨진다: 종류마다 한 번만.
    let mut used = [false; 12];
    let mut a = String::new();
    for _ in 0..rng.below(5) {
        let kind = rng.below(12);
        if used.get(kind).copied().unwrap_or(true) {
            continue;
        }
        if let Some(u) = used.get_mut(kind) {
            *u = true;
        }
        let one = match kind {
            0 => format!(" transform=\"{}\"", {
                let t = transform(rng);
                encode(rng, &t)
            }),
            1 => format!(" fill=\"{}\"", {
                let r = reference(rng);
                encode(rng, &r)
            }),
            2 => format!(" opacity=\"{}\"", pick(rng, &["0.5", "0", "1", "0.01"])),
            3 => format!(" filter=\"{}\"", {
                let r = reference(rng);
                encode(rng, &r)
            }),
            4 => format!(" mask=\"{}\"", reference(rng)),
            5 => format!(" clip-path=\"{}\"", reference(rng)),
            6 => format!(" style=\"{}\"", {
                let d = style_decls(rng);
                encode(rng, &d)
            }),
            7 => " class=\"a\"".to_owned(),
            8 => format!(
                " stroke=\"{}\" stroke-width=\"{}\"",
                reference(rng),
                number(rng)
            ),
            9 => format!(
                " id=\"{}{}\"",
                pick(rng, &["g", "c", "m", "f", "p"]),
                rng.below(4)
            ),
            10 => format!(
                " mix-blend-mode=\"{}\"",
                pick(rng, &["multiply", "screen", "normal"])
            ),
            _ => format!(
                " color-interpolation-filters=\"{}\"",
                pick(rng, &["sRGB", "linearRGB"])
            ),
        };
        a.push_str(&one);
    }
    a
}

fn style_decls(rng: &mut G) -> String {
    (0..1 + rng.below(4))
        .map(|_| {
            let decl = match rng.below(7) {
                0 => format!("opacity:{}", pick(rng, &["0.5", "1", "0"])),
                1 => format!("filter:{}", reference(rng)),
                2 => format!("transform:{}", transform(rng)),
                3 => format!("fill:{}", pick(rng, &["red", "#00f", "none", "url(#g0)"])),
                4 => format!("mask:{}", reference(rng)),
                5 => format!(
                    "filter:blur({}px)",
                    mostly(rng, &["1", "3", "10", "2"], "100000")
                ),
                _ => "stroke:#000".to_owned(),
            };
            css_noise(rng, &decl)
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn primitive(rng: &mut G) -> String {
    match rng.below(10) {
        0 => "<feFlood flood-color=\"#f00\" flood-opacity=\"0.5\"/>".to_owned(),
        1 => format!("<feGaussianBlur stdDeviation=\"{}\"/>", {
            let v = mostly(rng, &["0", "2", "20", "1", "3", "5", "2"], "300");
            encode(rng, v)
        }),
        2 => "<feOffset dx=\"3\" dy=\"-2\"/>".to_owned(),
        3 => "<feColorMatrix type=\"saturate\" values=\"0.3\"/>".to_owned(),
        4 => format!("<feMorphology radius=\"{}\"/>", {
            let v = mostly(rng, &["0", "3", "1", "2", "4", "1", "5"], "100");
            encode(rng, v)
        }),
        5 => format!(
            "<feTurbulence baseFrequency=\"0.05\" numOctaves=\"{}\"/>",
            1 + rng.below(4)
        ),
        6 => "<feComposite in=\"SourceGraphic\" in2=\"SourceAlpha\" operator=\"xor\"/>".to_owned(),
        7 => "<feMerge><feMergeNode in=\"SourceGraphic\"/><feMergeNode/></feMerge>".to_owned(),
        8 => "<feDropShadow dx=\"2\" dy=\"2\" stdDeviation=\"3\"/>".to_owned(),
        _ => "<feTile/>".to_owned(),
    }
}

fn shape(rng: &mut G) -> String {
    let a = attrs(rng);
    match rng.below(7) {
        0 => format!(
            "<rect width=\"{}\" height=\"{}\"{a}/>",
            number(rng),
            number(rng)
        ),
        1 => format!("<circle r=\"{}\" cx=\"5\"{a}/>", number(rng)),
        2 => format!(
            "<path d=\"M0 0 L{} {} Q5 5 9 0 Z\"{a}/>",
            number(rng),
            number(rng)
        ),
        3 => format!(
            "<use href=\"#{}{}\"{a}/>",
            pick(rng, &["g", "c", "m", "f", "p"]),
            rng.below(4)
        ),
        4 => format!("<text x=\"1\" y=\"9\"{a}>x</text>"),
        5 => {
            // 경계 상자가 캔버스보다 큰 도형(필터·패턴이 걸리면 레이어가 캔버스의 수십 배가 될 수 있다).
            let side = mostly(rng, &["20", "100", "400"], "1e6");
            format!("<rect width=\"{side}\" height=\"{side}\"{a}/>")
        }
        _ => format!("<ellipse rx=\"4\" ry=\"2\"{a}/>"),
    }
}

fn group(rng: &mut G, depth: u32) -> String {
    let inner: String = (0..1 + rng.below(3))
        .map(|_| {
            if depth > 0 && rng.below(3) == 0 {
                group(rng, depth - 1)
            } else {
                shape(rng)
            }
        })
        .collect();
    format!("<g{}>{inner}</g>", attrs(rng))
}

/// 중첩 `use`: 안쪽 도형에 필터를 걸고 `use`마다 기울임을 얹는다(평가 005: 각각은 완만해도 곱이 큰 경우).
fn use_chain(rng: &mut G) -> String {
    let n = 2 + rng.below(5);
    let skew = mostly(rng, &["10", "20", "30", "45"], "70");
    let mut s = format!(
        "<g id=\"u0\"><rect width=\"9\" height=\"9\" filter=\"url(#f{})\"/></g>",
        rng.below(4)
    );
    for i in 1..n {
        s.push_str(&format!(
            "<use id=\"u{i}\" href=\"#u{}\" transform=\"skewX({skew})\"/>",
            i - 1
        ));
    }
    s.push_str(&format!(
        "<use href=\"#u{}\" transform=\"skewX({skew})\"/>",
        n - 1
    ));
    s
}

fn pattern(rng: &mut G, i: usize) -> String {
    let size = |rng: &mut G| mostly(rng, &["5", "0.001", "20", "10", "0.5"], "1e5").to_owned();
    let transform = match rng.below(4) {
        0 => format!(
            " patternTransform=\"scale({})\"",
            mostly(rng, &["1", "2", "0.5"], "300")
        ),
        1 => format!(
            " patternTransform=\"rotate(30) scale({} 1)\"",
            mostly(rng, &["1", "3"], "500")
        ),
        _ => String::new(),
    };
    let (w, h) = (size(rng), size(rng));
    format!(
        "<pattern id=\"p{i}\" width=\"{w}\" height=\"{h}\" patternUnits=\"{}\" patternContentUnits=\"{}\"{transform}>{}</pattern>",
        pick(rng, &["userSpaceOnUse", "objectBoundingBox"]),
        pick(rng, &["userSpaceOnUse", "objectBoundingBox"]),
        shape(rng)
    )
}

/// 무작위 요소·참조·필터·CSS를 문법에 맞게 짠 유효한 XML 문서.
fn random_svg(rng: &mut G) -> String {
    let side = pick(rng, &["10", "50", "200", "500", "3000", "8192"]);
    let mut defs = String::new();
    for i in 0..4 {
        defs.push_str(&format!(
            "<linearGradient id=\"g{i}\"><stop offset=\"0\" stop-color=\"#f00\"/><stop offset=\"1\" stop-color=\"#00f\"/></linearGradient>"
        ));
        defs.push_str(&format!("<clipPath id=\"c{i}\">{}</clipPath>", shape(rng)));
        defs.push_str(&format!("<mask id=\"m{i}\">{}</mask>", shape(rng)));
        let prims: String = (0..1 + rng.below(5)).map(|_| primitive(rng)).collect();
        defs.push_str(&format!(
            "<filter id=\"f{i}\" filterUnits=\"{}\" x=\"{}\" y=\"-5\" width=\"{}\" height=\"2e4\">{prims}</filter>",
            pick(rng, &["userSpaceOnUse", "objectBoundingBox"]),
            pick(rng, &["-1", "0", "-1e6"]),
            pick(rng, &["1.2", "100", "2e6"]),
        ));
        defs.push_str(&pattern(rng, i));
    }
    let css = if rng.below(2) == 0 {
        let selector = pick(rng, &[".a", "rect", "g", "#g0", "circle"]);
        let decls = style_decls(rng);
        format!("<style>{selector}{{{decls}}}</style>")
    } else {
        String::new()
    };
    let body: String = (0..2 + rng.below(8))
        .map(|_| match rng.below(6) {
            0 | 1 => group(rng, 3),
            2 if rng.below(3) == 0 => use_chain(rng),
            _ => shape(rng),
        })
        .collect();
    format!(
        "<svg {NS} width=\"{side}\" height=\"{side}\" viewBox=\"0 0 100 100\">{css}<defs>{defs}</defs>{body}</svg>"
    )
}

/// 문서 `start..end`(시드·적대 비율이 정하는 열에서)를 공개 경로 `ImageDecoder::decode`로 처리하고 (통과, 거부, `Internal`)을 센다.
/// `progress`면 문서마다 표준 오류에 `DOC <번호>`를 찍는다(부모가 멈춘·죽은 문서를 안다). 의존 크레이트의 패닉은 `Internal`로 끝난다(허용).
fn run_range(
    seed: u64,
    hostile: usize,
    screen_side: u32,
    start: usize,
    end: usize,
    progress: bool,
) -> (usize, usize, usize) {
    let mut g = G {
        rng: Lcg(seed),
        hostile,
    };
    let mut total = (0, 0, 0);
    for i in 0..end {
        let d = random_svg(&mut g);
        if i < start {
            continue;
        }
        if progress {
            eprintln!("DOC {i}");
        }
        match ImageDecoder.decode(d.as_bytes(), &screen(screen_side)) {
            Ok(_) => total.0 += 1,
            Err(e) if e.kind == ErrorKind::Internal => total.2 += 1,
            Err(_) => total.1 += 1,
        }
    }
    total
}

fn doc_at(seed: u64, hostile: usize, index: usize) -> String {
    let mut g = G {
        rng: Lcg(seed),
        hostile,
    };
    let mut last = String::new();
    for _ in 0..=index {
        last = random_svg(&mut g);
    }
    last
}

/// 회귀용 소량(시드 고정). `Internal`(포착된 패닉)은 허용하지만 프로세스 abort·멈춤은 안 된다. 시드·건수는 abort 재현 입력이 들어 있지 않음을 확인한 것이다.
/// 두 번째는 적대적 값을 8분의 1로 올린다(대부분 선검사에서 거부된다).
#[test]
fn grammar_based_random_documents_end_without_abort_or_hang() {
    for (seed, hostile, floor) in [(0x5EED_0177, 40, 100), (0x5EED_0178, 8, 20)] {
        let (ok, rejected, internal) = limited(move || run_range(seed, hostile, 48, 0, 300, false));
        eprintln!(
            "문법 퍼징 300건(적대 1/{hostile}): 통과 {ok}, 거부 {rejected}, Internal(포착된 패닉) {internal}"
        );
        assert!(
            ok >= floor,
            "생성기가 유효한 문서를 충분히 만들지 못한다: {ok}"
        );
        assert!(internal <= 30, "패닉이 너무 많다: {internal}");
    }
}

fn env_num<T: std::str::FromStr>(key: &str, default: T) -> T {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// 자식 프로세스 몫: `TAILVIEW_SVG_SEED`·`HOSTILE`·`SCREEN`·`START`·`END`의 범위를 처리하고 `FUZZ_DONE 통과 거부 Internal`을 찍는다.
/// 부모(`grammar_fuzz_isolated`)가 부른다. 서비스 작업자와 같은 16 MiB 스택 스레드에서 돈다.
#[test]
#[ignore = "자식 프로세스용: grammar_fuzz_isolated가 부른다"]
fn grammar_fuzz_child() {
    let Some(end) = std::env::var("TAILVIEW_SVG_END")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    else {
        return;
    };
    let (seed, hostile, side) = (
        env_num("TAILVIEW_SVG_SEED", 1u64),
        env_num("TAILVIEW_SVG_HOSTILE", 40usize),
        env_num("TAILVIEW_SVG_SCREEN", 1024u32),
    );
    let start = env_num("TAILVIEW_SVG_START", 0usize);
    let worker = std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(move || run_range(seed, hostile, side, start, end, true));
    if let Some((ok, rejected, internal)) = worker.ok().and_then(|h| h.join().ok()) {
        eprintln!("FUZZ_DONE {ok} {rejected} {internal}");
    }
}

/// 자식 하나의 끝: 정상 종료(결과), 또는 문서 번호와 이유.
enum Ended {
    Done((usize, usize, usize)),
    Failed(usize, &'static str),
}

/// 자식의 최대 거주 메모리(KiB)를 `ps`로 본다. 못 읽으면 0.
fn rss_kib(pid: u32) -> u64 {
    Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// 자식 프로세스 하나를 `from..end` 범위로 돌린다. 문서 하나가 30초 넘게 걸리거나 메모리가 2 GB를 넘으면 죽이고, 비정상 종료(abort·SIGKILL)면 마지막으로 찍힌 문서 번호를 돌려준다.
fn run_child(seed: u64, hostile: usize, side: u32, from: usize, end: usize) -> Ended {
    const RSS_MAX_KIB: u64 = 2 << 20;
    let Ok(exe) = std::env::current_exe() else {
        return Ended::Failed(from, "current_exe");
    };
    let spawned = Command::new(exe)
        .args([
            "decode::tests_svg_fuzz::grammar_fuzz_child",
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("TAILVIEW_SVG_SEED", seed.to_string())
        .env("TAILVIEW_SVG_HOSTILE", hostile.to_string())
        .env("TAILVIEW_SVG_SCREEN", side.to_string())
        .env("TAILVIEW_SVG_START", from.to_string())
        .env("TAILVIEW_SVG_END", end.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let Ok(mut child) = spawned else {
        return Ended::Failed(from, "spawn");
    };
    let Some(stderr) = child.stderr.take() else {
        return Ended::Failed(from, "stderr");
    };
    // (마지막으로 시작한 문서, 그때 시각, 끝 결과)
    let state = Arc::new(Mutex::new((
        from,
        Instant::now(),
        None::<(usize, usize, usize)>,
    )));
    let writer = Arc::clone(&state);
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let Ok(mut s) = writer.lock() else { return };
            if let Some(n) = line.strip_prefix("DOC ") {
                s.0 = n.parse().unwrap_or(s.0);
                s.1 = Instant::now();
            } else if let Some(r) = line.strip_prefix("FUZZ_DONE ") {
                let v: Vec<usize> = r.split(' ').filter_map(|x| x.parse().ok()).collect();
                if let [a, b, c] = v[..] {
                    s.2 = Some((a, b, c));
                }
            }
        }
    });
    let mut reason = "";
    let mut last_rss_check = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {}
            Err(_) => break None,
        }
        let (since, _) = state
            .lock()
            .map(|s| (s.1.elapsed(), s.0))
            .unwrap_or((Duration::ZERO, 0));
        if since > Duration::from_secs(30) {
            reason = "30 s 초과";
        } else if last_rss_check.elapsed() > Duration::from_millis(500) {
            last_rss_check = Instant::now();
            if rss_kib(child.id()) > RSS_MAX_KIB {
                reason = "메모리 2 GB 초과";
            }
        }
        if !reason.is_empty() {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let _ = reader.join();
    let Ok(s) = state.lock() else {
        return Ended::Failed(from, "lock");
    };
    match (status, s.2, reason) {
        (Some(st), Some(done), _) if st.success() => Ended::Done(done),
        (_, _, "") => Ended::Failed(s.0, "abort·비정상 종료"),
        (_, _, why) => Ended::Failed(s.0, why),
    }
}

/// 긴 퍼징(건수 `TAILVIEW_SVG_FUZZ`, 기본 20,000): 묶음(`TAILVIEW_SVG_BATCH`, 기본 1,000)마다 자식 프로세스를 띄운다. 죽거나 멈춘 문서는 `target/eval-tmp/`에 저장하고
/// 그 다음 문서부터 이어 돌린다. 하나라도 있으면 실패한다.
/// `TAILVIEW_SVG_FUZZ=20000 TAILVIEW_SVG_SEED=1 cargo test -p tailview-core --features svg --lib --release grammar_fuzz_isolated -- --ignored --nocapture`
#[test]
#[ignore = "긴 퍼징(하위 프로세스): 건수는 환경 변수 TAILVIEW_SVG_FUZZ"]
fn grammar_fuzz_isolated() {
    let total: usize = env_num("TAILVIEW_SVG_FUZZ", 20_000);
    let batch: usize = env_num("TAILVIEW_SVG_BATCH", 1_000).max(1);
    let (seed, hostile, side) = (
        env_num("TAILVIEW_SVG_SEED", 1u64),
        env_num("TAILVIEW_SVG_HOSTILE", 40usize),
        env_num("TAILVIEW_SVG_SCREEN", 1024u32),
    );
    let (mut ok, mut rejected, mut internal) = (0, 0, 0);
    let mut failures: Vec<(usize, &str)> = Vec::new();
    let mut batch_start = 0;
    while batch_start < total {
        let end = (batch_start + batch).min(total);
        let mut from = batch_start;
        while from < end {
            match run_child(seed, hostile, side, from, end) {
                Ended::Done((a, b, c)) => {
                    (ok, rejected, internal) = (ok + a, rejected + b, internal + c);
                    break;
                }
                Ended::Failed(index, why) => {
                    failures.push((index, why));
                    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/eval-tmp");
                    let _ = std::fs::create_dir_all(dir);
                    let _ = std::fs::write(
                        format!("{dir}/fuzz-{seed}-{hostile}-{index}.svg"),
                        doc_at(seed, hostile, index),
                    );
                    from = index + 1;
                }
            }
        }
        batch_start = end;
    }
    eprintln!(
        "격리 문법 퍼징 {total}건(시드 {seed}, 적대 1/{hostile}, 화면 {side}): 통과 {ok}, 거부 {rejected}, Internal {internal}, 실패 {} {failures:?}",
        failures.len()
    );
    assert!(
        failures.is_empty(),
        "abort·30 s 초과·메모리 초과: {failures:?}"
    );
}

/// 재현·측정용: `TAILVIEW_SVG_FILE=경로`의 SVG를 `Level::Full`로 디코드하고 결과를 찍는다(`/usr/bin/time -l`로 최고 메모리를 잰다).
#[test]
#[ignore = "수동 측정: 환경 변수 TAILVIEW_SVG_FILE"]
fn decode_file_from_env() {
    let Some(path) = std::env::var_os("TAILVIEW_SVG_FILE") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let o = DecodeOptions {
        level: Level::Full,
        ..DecodeOptions::default()
    };
    let r = ImageDecoder.decode(&bytes, &o);
    eprintln!(
        "RESULT {:?}",
        r.map(|i| (i.width, i.height))
            .map_err(|e| (e.kind, e.detail))
    );
}
