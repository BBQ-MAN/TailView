//! M9c SVG(D-120): 판별, 렌더(크기·투명 배경·화면 크기), 외부 참조 차단, 적대적 문서(엔티티·중첩·`use` 팽창·크기 선언·svgz 폭탄), 퍼징 스모크.

use super::testgen::limited;
use super::tests_m9b2::assert_no_panic;
use super::*;
use crate::service::HEADER_PEEK;
use crate::testutil::{Lcg, encode, png_with_size};
use std::io::Write;

const NS: &str =
    "xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"";

fn opts_screen(side: u32) -> DecodeOptions {
    DecodeOptions {
        level: Level::Screen,
        screen_max_side: side,
        ..DecodeOptions::default()
    }
}

fn dec(svg: &str, side: u32) -> DecodedImage {
    decode(svg.as_bytes(), &opts_screen(side)).unwrap()
}

fn px(img: &DecodedImage, x: u32, y: u32) -> [u8; 4] {
    img.still().and_then(|p| p.rgba8_at(x, y)).unwrap()
}

#[track_caller]
fn kind_of(svg: &str) -> ErrorKind {
    decode(svg.as_bytes(), &opts_screen(64))
        .expect_err("거부돼야 한다")
        .kind
}

fn two_rects() -> String {
    format!(
        "<svg {NS} width=\"40\" height=\"20\" viewBox=\"0 0 40 20\">\
         <rect width=\"20\" height=\"20\" fill=\"#ff0000\"/>\
         <rect x=\"20\" width=\"10\" height=\"20\" fill=\"#0000ff\" fill-opacity=\"0.5\"/></svg>"
    )
}

fn png_rgba(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba(c));
    encode(
        &image::DynamicImage::ImageRgba8(img),
        image::ImageFormat::Png,
    )
}

fn gzip(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(b).unwrap();
    e.finish().unwrap()
}

fn b64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |a, (i, &v)| a | u32::from(v) << (16 - 8 * i));
        for i in 0..4 {
            if i <= c.len() {
                s.push(char::from(T[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                s.push('=');
            }
        }
    }
    s
}

// ---- 판별 ------------------------------------------------------------------------------------

#[test]
fn svg_is_recognized_by_content_after_a_prolog_but_not_other_xml() {
    let plain = two_rects();
    let prolog = format!(
        "\u{FEFF}<?xml version=\"1.0\"?>\n<!-- c -->\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"x.dtd\" [ <!ENTITY a \"b\"> ]>\n{plain}"
    );
    for (name, doc, yes) in [
        ("plain", plain.clone(), true),
        ("prolog", prolog, true),
        (
            "prefixed",
            "<svg:svg xmlns:svg=\"http://www.w3.org/2000/svg\"/>".to_owned(),
            true,
        ),
        ("html", "<html><svg></svg></html>".to_owned(), false),
        ("svgx", "<svgx/>".to_owned(), false),
        ("text", "hello <svg>".to_owned(), false),
        ("empty", String::new(), false),
    ] {
        assert_eq!(
            guess_format(doc.as_bytes()) == Some(Format::Svg),
            yes,
            "{name}"
        );
    }
    assert_eq!(
        guess_format(&gzip(plain.as_bytes())),
        Some(Format::Svg),
        "svgz"
    );
    assert_eq!(guess_format(&gzip(b"not an svg at all")), None, "그냥 gzip");
}

// ---- 렌더 ------------------------------------------------------------------------------------

#[test]
fn an_svg_renders_on_a_transparent_background_at_the_screen_size() {
    let img = dec(&two_rects(), 100);
    assert_eq!(
        (img.width, img.height),
        (100, 50),
        "화면 크기에 맞춰 래스터화한다"
    );
    assert_eq!(
        (img.source_width, img.source_height),
        (2048, 1024),
        "원본 크기는 긴 변 2048"
    );
    assert_eq!(px(&img, 10, 25), [255, 0, 0, 255]);
    let blue = px(&img, 62, 25);
    assert!(
        blue[2] >= 250 && blue[0] <= 2 && (120..=135).contains(&blue[3]),
        "{blue:?}"
    );
    assert_eq!(px(&img, 90, 25)[3], 0, "덮이지 않은 곳은 투명");
    assert_eq!(img.level, Level::Screen);
}

#[test]
fn full_level_renders_at_the_native_raster_size() {
    let o = DecodeOptions {
        level: Level::Full,
        ..DecodeOptions::default()
    };
    let img = decode(two_rects().as_bytes(), &o).unwrap();
    assert_eq!((img.width, img.height), (2048, 1024));
    assert_eq!(px(&img, 100, 100), [255, 0, 0, 255]);
}

#[test]
fn sizes_come_from_width_height_or_view_box_with_units() {
    let size = |attrs: &str| {
        let s = format!("<svg {NS} {attrs}><rect width=\"1\" height=\"1\"/></svg>");
        let i = ImageDecoder
            .probe(s.as_bytes(), &Limits::default())
            .unwrap();
        (i.width, i.height)
    };
    assert_eq!(size("width=\"10\" height=\"5\""), (2048, 1024));
    assert_eq!(size("viewBox=\"0 0 30 30\""), (2048, 2048));
    assert_eq!(size("width=\"1in\" height=\"2in\""), (1024, 2048));
    assert_eq!(size("width=\"50%\" viewBox=\"0 0 4 2\""), (2048, 1024));
    assert_eq!(size(""), (2048, 2048), "크기 없음 = 100x100");
    // 고유 크기가 큰 SVG는 `Limits`와 8192 안으로 줄어든다.
    assert_eq!(size("width=\"20000\" height=\"10000\""), (8192, 4096));
}

#[test]
fn an_svgz_file_decodes_like_the_plain_svg() {
    let img = decode(&gzip(two_rects().as_bytes()), &opts_screen(100)).unwrap();
    assert_eq!((img.width, img.height), (100, 50));
    assert_eq!(px(&img, 10, 25), [255, 0, 0, 255]);
}

#[test]
fn text_renders_without_failing_even_when_no_system_font_matches() {
    let s = format!(
        "<svg {NS} width=\"200\" height=\"60\"><text x=\"5\" y=\"40\" font-size=\"30\" font-family=\"serif\">Aa 한</text></svg>"
    );
    let img = dec(&s, 200);
    assert!(
        img.width == 200 && (59..=60).contains(&img.height),
        "{}x{}",
        img.width,
        img.height
    );
}

// ---- 외부 참조 차단 ------------------------------------------------------------------------------

fn image_svg(href: &str) -> String {
    format!(
        "<svg {NS} width=\"20\" height=\"20\"><image href=\"{href}\" xlink:href=\"{href}\" width=\"20\" height=\"20\"/></svg>"
    )
}

#[test]
fn files_urls_and_data_urls_are_never_resolved_and_the_rest_of_the_document_renders() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/eval-tmp/svg-ext");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("secret.png");
    std::fs::write(&file, png_rgba(4, 4, [255, 0, 0, 255])).unwrap();
    let abs = file.canonicalize().unwrap();
    let rel = "secret.png";
    // 상대 경로·절대 경로·file URL·http URL 어느 쪽도 읽히지 않는다: 그림 자리가 투명하다.
    for href in [
        rel.to_owned(),
        format!("../svg-ext/{rel}"),
        abs.display().to_string(),
        format!("file://{}", abs.display()),
        "http://127.0.0.1:9/x.png".to_owned(),
        "https://example.invalid/x.png".to_owned(),
    ] {
        let img = dec(&image_svg(&href), 40);
        assert_eq!(px(&img, 20, 20)[3], 0, "{href}가 읽혔다");
    }
    // 데이터 URL도 그려지지 않는다(resvg `raster-images` 끔, D-158): 같은 문서의 나머지 도형은 그대로 그려진다.
    let data = format!(
        "data:image/png;base64,{}",
        b64(&png_rgba(4, 4, [255, 0, 0, 255]))
    );
    let doc = format!(
        "<svg {NS} width=\"20\" height=\"20\"><rect width=\"10\" height=\"20\" fill=\"#00ff00\"/>\
         <image href=\"{data}\" x=\"10\" width=\"10\" height=\"20\"/></svg>"
    );
    let img = dec(&doc, 40);
    assert_eq!(
        px(&img, 5, 20),
        [0, 255, 0, 255],
        "문서의 나머지는 그려진다"
    );
    assert_eq!(
        px(&img, 30, 20)[3],
        0,
        "데이터 URL 이미지는 디코드되지 않는다"
    );
}

#[test]
fn a_data_url_image_with_a_huge_declared_size_or_a_nested_svg_is_dropped() {
    let png = png_with_size(png_rgba(4, 4, [255, 0, 0, 255]), 60_000, 60_000);
    let data = format!("data:image/png;base64,{}", b64(&png));
    let img = dec(&image_svg(&data), 40);
    assert_eq!(px(&img, 20, 20)[3], 0);
    let nested = format!("data:image/svg+xml;base64,{}", b64(two_rects().as_bytes()));
    assert_eq!(
        px(&dec(&image_svg(&nested), 40), 20, 20)[3],
        0,
        "중첩 SVG는 받지 않는다"
    );
}

// ---- 적대적 문서 ---------------------------------------------------------------------------------

#[test]
fn bad_size_declarations_are_rejected() {
    for attrs in [
        "width=\"-5\" height=\"5\"",
        "width=\"0\" height=\"5\"",
        "width=\"NaN\" height=\"5\"",
        "width=\"inf\" height=\"5\"",
        "width=\"1e30\" height=\"5\"",
        "width=\"5\" height=\"2000000\"",
        "viewBox=\"0 0 1e30 1e30\"",
        "viewBox=\"0 0 -4 4\"",
        "viewBox=\"0 0 0 4\"",
        "viewBox=\"0 0 4\"",
        "width=\"5furlong\" height=\"5\"",
    ] {
        let s = format!("<svg {NS} {attrs}/>");
        let k = decode(s.as_bytes(), &opts_screen(64))
            .expect_err(attrs)
            .kind;
        assert!(
            matches!(k, ErrorKind::Corrupt | ErrorKind::TooLarge),
            "{attrs}: {k:?}"
        );
    }
}

#[test]
fn entity_bombs_and_external_entities_are_rejected_quickly() {
    let lol = format!(
        "<?xml version=\"1.0\"?><!DOCTYPE svg [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;\">\
         <!ENTITY c \"&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;\"><!ENTITY d \"&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;\">]>\
         <svg {NS} width=\"10\" height=\"10\"><text>&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;</text></svg>"
    );
    assert_eq!(kind_of(&lol), ErrorKind::Corrupt);
    let ext = format!(
        "<?xml version=\"1.0\"?><!DOCTYPE svg [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><svg {NS} width=\"10\" height=\"10\"><text>&x;</text></svg>"
    );
    assert_eq!(kind_of(&ext), ErrorKind::Corrupt);
    // 짧은 평면 엔티티를 수만 번 부르는 문서(곱셈 팽창)도 참조 수로 막힌다.
    let refs = "&a;".repeat(5000);
    let flat = format!(
        "<!DOCTYPE svg [<!ENTITY a \"{}\">]><svg {NS} width=\"10\" height=\"10\"><text>{refs}</text></svg>",
        "x".repeat(200)
    );
    assert_eq!(kind_of(&flat), ErrorKind::TooLarge);
    // Illustrator 식 짧은 엔티티 선언은 받는다.
    let ai = "<!DOCTYPE svg [<!ENTITY ns_svg \"http://www.w3.org/2000/svg\">]><svg xmlns=\"&ns_svg;\" width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\"/></svg>";
    assert!(decode(ai.as_bytes(), &opts_screen(32)).is_ok());
}

#[test]
fn deep_nesting_and_huge_element_counts_are_rejected() {
    let deep = format!(
        "<svg {NS} width=\"10\" height=\"10\">{}{}</svg>",
        "<g>".repeat(10_000),
        "</g>".repeat(10_000)
    );
    assert_eq!(kind_of(&deep), ErrorKind::TooLarge);
    let wide = format!(
        "<svg {NS} width=\"10\" height=\"10\">{}</svg>",
        "<rect width=\"1\" height=\"1\"/>".repeat(150_000)
    );
    assert_eq!(kind_of(&wide), ErrorKind::TooLarge);
}

#[test]
fn use_expansion_bombs_and_cycles_are_rejected_without_rendering() {
    // 열 겹 × 열 개: 10^10 요소로 펼쳐진다.
    let mut defs = String::from("<g id=\"l0\"><rect width=\"1\" height=\"1\"/></g>");
    for i in 1..=10 {
        let uses: String = (0..10)
            .map(|_| format!("<use href=\"#l{}\"/>", i - 1))
            .collect();
        defs.push_str(&format!("<g id=\"l{i}\">{uses}</g>"));
    }
    let bomb = format!(
        "<svg {NS} width=\"10\" height=\"10\"><defs>{defs}</defs><use href=\"#l10\"/></svg>"
    );
    assert_eq!(kind_of(&bomb), ErrorKind::TooLarge);
    let cycle = format!(
        "<svg {NS} width=\"10\" height=\"10\"><g id=\"a\"><use href=\"#b\"/></g><g id=\"b\"><use href=\"#a\"/></g><use href=\"#a\"/></svg>"
    );
    assert_eq!(kind_of(&cycle), ErrorKind::Corrupt);
    // 정상적인 `use` 몇 개는 그려진다.
    let ok = format!(
        "<svg {NS} width=\"20\" height=\"10\"><defs><rect id=\"r\" width=\"10\" height=\"10\" fill=\"#00ff00\"/></defs><use href=\"#r\"/><use href=\"#r\" x=\"10\"/></svg>"
    );
    let img = dec(&ok, 40);
    assert_eq!(px(&img, 5, 5), [0, 255, 0, 255]);
    assert_eq!(px(&img, 35, 5), [0, 255, 0, 255]);
}

#[test]
fn an_svgz_bomb_is_cut_at_the_size_limit_without_allocating_it() {
    let payload = vec![b' '; 64 * 1024 * 1024];
    let mut body = format!("<svg {NS} width=\"1\" height=\"1\"/><!--").into_bytes();
    body.extend_from_slice(&payload);
    let bomb = gzip(&body);
    assert!(bomb.len() < 200_000, "압축 폭탄이어야 한다: {}", bomb.len());
    assert_eq!(
        decode(&bomb, &opts_screen(32)).expect_err("거부").kind,
        ErrorKind::TooLarge
    );
}

#[test]
fn heavy_filters_and_patterns_end_without_panic_and_stay_inside_the_raster() {
    let s = format!(
        "<svg {NS} width=\"50\" height=\"50\"><defs><filter id=\"f\" x=\"-1000\" y=\"-1000\" width=\"100000\" height=\"100000\">\
         <feGaussianBlur stdDeviation=\"1e9\"/></filter>\
         <pattern id=\"p\" width=\"0.0001\" height=\"0.0001\" patternUnits=\"userSpaceOnUse\"><rect width=\"1\" height=\"1\"/></pattern></defs>\
         <rect width=\"50\" height=\"50\" fill=\"url(#p)\" filter=\"url(#f)\"/></svg>"
    );
    let r = limited(move || decode(s.as_bytes(), &opts_screen(64)));
    assert_no_panic(r, "filter", 0);
}

#[test]
fn input_over_twenty_mib_is_refused_before_parsing() {
    let mut big = format!("<svg {NS} width=\"1\" height=\"1\"><!--").into_bytes();
    big.resize(INPUT_LIMIT_TEST + 1, b'x');
    assert_eq!(
        decode(&big, &opts_screen(32)).expect_err("거부").kind,
        ErrorKind::TooLarge
    );
}

const INPUT_LIMIT_TEST: usize = 20 * 1024 * 1024;

// ---- 퍼징 스모크 ---------------------------------------------------------------------------------

fn varied() -> String {
    format!(
        "<?xml version=\"1.0\"?><svg {NS} width=\"60\" height=\"40\" viewBox=\"0 0 60 40\">\
         <defs><linearGradient id=\"g\" x1=\"0\" x2=\"1\"><stop offset=\"0\" stop-color=\"#f00\"/><stop offset=\"1\" stop-color=\"#00f\"/></linearGradient>\
         <clipPath id=\"c\"><circle cx=\"30\" cy=\"20\" r=\"15\"/></clipPath></defs>\
         <rect width=\"60\" height=\"40\" fill=\"url(#g)\" clip-path=\"url(#c)\"/>\
         <path d=\"M5 5 L55 5 Q30 20 5 35 Z\" stroke=\"#000\" stroke-width=\"2\" fill=\"none\"/>\
         <g transform=\"rotate(10 30 20)\"><ellipse cx=\"30\" cy=\"20\" rx=\"10\" ry=\"5\" opacity=\"0.5\"/></g></svg>"
    )
}

#[test]
fn svg_prefix_truncation_and_random_mutations_never_panic_or_hang() {
    let good = varied();
    assert!(decode(good.as_bytes(), &opts_screen(32)).is_ok());
    let bytes = good.into_bytes();
    let mut rng = Lcg(0x5E6_0001);
    let mut cases: Vec<Vec<u8>> = (0..bytes.len())
        .map(|n| bytes.get(..n).unwrap_or_default().to_vec())
        .collect();
    for _ in 0..1100 {
        let mut m = bytes.clone();
        for _ in 0..1 + rng.below(4) {
            let i = rng.below(m.len());
            if let Some(b) = m.get_mut(i) {
                *b = rng.next() as u8;
            }
        }
        cases.push(m);
    }
    limited(move || {
        for (n, m) in cases.iter().enumerate() {
            assert_no_panic(decode(m, &opts_screen(24)), "decode", n);
            assert_no_panic(
                ImageDecoder.probe(
                    m.get(..m.len().min(HEADER_PEEK)).unwrap_or_default(),
                    &Limits::default(),
                ),
                "probe",
                n,
            );
        }
    });
}

// ---- M9c 수정 2회차(D-158): 참조 사슬·레이어·필터·CSS·`use` 우회 ---------------------------------------

fn doc(body: &str) -> String {
    format!("<svg {NS} width=\"100\" height=\"100\">{body}</svg>")
}

/// `mask`·`clip`·`pattern`·`filter`(feImage) 참조가 `n`개 이어진 문서(마지막이 도형에 걸린다).
fn chain_doc(kind: &str, n: usize) -> String {
    let mut defs = String::new();
    for k in 0..n {
        let next = if k == 0 {
            "<rect width=\"1\" height=\"1\"/>".to_owned()
        } else {
            match kind {
                "mask" => format!("<rect width=\"1\" height=\"1\" mask=\"url(#m{})\"/>", k - 1),
                "clip" => format!(
                    "<rect width=\"1\" height=\"1\" clip-path=\"url(#m{})\"/>",
                    k - 1
                ),
                "pattern" => format!("<rect width=\"1\" height=\"1\" fill=\"url(#m{})\"/>", k - 1),
                _ => format!(
                    "<g filter=\"url(#m{})\"><rect width=\"1\" height=\"1\"/></g>",
                    k - 1
                ),
            }
        };
        defs.push_str(&match kind {
            "mask" => format!("<mask id=\"m{k}\">{next}</mask>"),
            "clip" => format!("<clipPath id=\"m{k}\">{next}</clipPath>"),
            "pattern" => format!(
                "<pattern id=\"m{k}\" width=\"1\" height=\"1\" patternUnits=\"userSpaceOnUse\">{next}</pattern>"
            ),
            _ => format!(
                "<filter id=\"m{k}\"><feImage href=\"#i{k}\"/></filter><g id=\"i{k}\">{next}</g>"
            ),
        });
    }
    let last = n.saturating_sub(1);
    let attr = match kind {
        "mask" => "mask",
        "clip" => "clip-path",
        "pattern" => "fill",
        _ => "filter",
    };
    doc(&format!(
        "<defs>{defs}</defs><rect width=\"10\" height=\"10\" {attr}=\"url(#m{last})\"/>"
    ))
}

#[test]
fn long_reference_chains_are_rejected_before_usvg_recurses() {
    // 보고서의 재현은 마스크 7,000개에서 스택이 넘쳤다. 선검사가 거부하므로 usvg·resvg는 이 문서를 보지 못한다.
    for kind in ["mask", "clip", "pattern", "filter"] {
        for n in [40, 7_000] {
            assert_eq!(
                kind_of(&chain_doc(kind, n)),
                ErrorKind::TooLarge,
                "{kind} {n}"
            );
        }
    }
    // 정상적인 짧은 사슬은 그려진다.
    for kind in ["mask", "clip", "pattern", "filter"] {
        assert!(
            decode(chain_doc(kind, 4).as_bytes(), &opts_screen(32)).is_ok(),
            "{kind}"
        );
    }
}

/// 요소가 자기 `id`를 달고 속성으로 앞 요소를 곧바로 참조하는 평평한 사슬(자식 `rect`를 거치지 않는다).
fn flat_chain_doc(kind: &str, n: usize) -> String {
    let mut defs = String::from("<rect id=\"m0\" width=\"1\" height=\"1\"/>");
    for k in 1..n {
        let p = k - 1;
        defs.push_str(&match kind {
            "mask" => format!("<mask id=\"m{k}\" mask=\"url(#m{p})\"><rect width=\"1\" height=\"1\"/></mask>"),
            "clip" => format!("<clipPath id=\"m{k}\" clip-path=\"url(#m{p})\"><rect width=\"1\" height=\"1\"/></clipPath>"),
            "pattern" => format!("<pattern id=\"m{k}\" href=\"#m{p}\" width=\"1\" height=\"1\"/>"),
            "filter" => format!("<filter id=\"m{k}\" filter=\"url(#m{p})\"/>"),
            _ => format!("<use id=\"m{k}\" href=\"#m{p}\"/>"),
        });
    }
    doc(&format!(
        "<defs>{defs}</defs><use href=\"#m{}\"/>",
        n.saturating_sub(1)
    ))
}

#[test]
fn flat_reference_chains_on_elements_with_their_own_id_are_rejected() {
    // 자기 `id`를 가진 요소의 참조는 그 요소에서 출발하는 간선이다(예전에는 바깥 조상에 붙어 사슬이 끊겼다).
    for kind in ["mask", "clip", "pattern", "filter", "use"] {
        for n in [40, 7_000] {
            let d = flat_chain_doc(kind, n);
            assert_eq!(
                limited(move || kind_of(&d)),
                ErrorKind::TooLarge,
                "{kind} {n}"
            );
        }
    }
    for kind in ["mask", "clip", "pattern", "filter", "use"] {
        let d = flat_chain_doc(kind, 4);
        assert!(limited(move || super::svg::precheck(&d).is_ok()), "{kind}");
    }
}

#[test]
fn a_style_attribute_of_nested_style_keys_does_not_recurse() {
    // `style="style:style:…"`: 키마다 재귀하면 스택이 넘쳐 프로세스가 죽는다(3 MB = release에서 50만 번).
    for n in [50_000, 500_000] {
        let d = format!(
            "<svg {NS} width=\"9\" height=\"9\" style=\"{}\"/>",
            "style:".repeat(n)
        );
        // 크래시·멈춤 없이 끝나면 된다(문서 자체는 올바른 SVG라 통과한다).
        assert!(limited(move || super::svg::precheck(&d).is_ok()), "{n}");
    }
}

#[test]
fn a_branching_reference_chain_is_rejected_for_its_exponential_expansion() {
    // 마스크 k가 k-1을 두 번 참조한다: 사슬 깊이는 25지만 펼치면 2^25.
    let mut defs = String::from("<mask id=\"m0\"><rect width=\"1\" height=\"1\"/></mask>");
    for k in 1..=25 {
        defs.push_str(&format!(
            "<mask id=\"m{k}\"><rect mask=\"url(#m{p})\" width=\"1\" height=\"1\"/><rect mask=\"url(#m{p})\" width=\"1\" height=\"1\"/></mask>",
            p = k - 1
        ));
    }
    let bomb = doc(&format!(
        "<defs>{defs}</defs><rect width=\"9\" height=\"9\" mask=\"url(#m25)\"/>"
    ));
    assert_eq!(kind_of(&bomb), ErrorKind::TooLarge);
}

#[test]
fn a_reference_cycle_is_not_a_chain_and_the_scan_ends() {
    let cyc = doc(
        "<defs><mask id=\"a\"><rect mask=\"url(#b)\" width=\"1\" height=\"1\"/></mask><mask id=\"b\"><rect mask=\"url(#a)\" width=\"1\" height=\"1\"/></mask></defs><rect width=\"5\" height=\"5\" mask=\"url(#a)\"/>",
    );
    assert!(limited(move || decode(cyc.as_bytes(), &opts_screen(32))).is_ok());
}

#[test]
fn layer_nesting_shrinks_the_raster_so_layers_times_canvas_stays_inside_the_budget() {
    // 280바이트짜리 8겹 `opacity` 8192² 문서: 예전에는 캔버스 9장 = 2 GB를 썼다.
    let layers = "<g opacity=\"0.9\">".repeat(8);
    let s = format!(
        "<svg {NS} width=\"8192\" height=\"8192\">{layers}<rect width=\"9\" height=\"9\"/>{}</svg>",
        "</g>".repeat(8)
    );
    assert!(s.len() < 400);
    let o = DecodeOptions {
        level: Level::Full,
        ..DecodeOptions::default()
    };
    let img = decode(s.as_bytes(), &o).unwrap();
    let canvases = 9;
    assert!(
        u64::from(img.width) * u64::from(img.height) * 4 * canvases <= 256 << 20,
        "{}x{}",
        img.width,
        img.height
    );
    assert!(
        img.width >= 2048,
        "필요 이상으로 줄이지 않는다: {}",
        img.width
    );
    // 레이어가 없는 같은 크기 문서는 그대로 8192다.
    let flat =
        format!("<svg {NS} width=\"8192\" height=\"8192\"><rect width=\"9\" height=\"9\"/></svg>");
    let i = ImageDecoder
        .probe(flat.as_bytes(), &Limits::default())
        .unwrap();
    assert_eq!((i.width, i.height), (8192, 8192));
}

#[test]
fn style_attribute_layers_and_scratch_reserve_the_layer_canvases() {
    let s = doc(&format!(
        "{}<rect width=\"9\" height=\"9\"/>{}",
        "<g style=\"mix-blend-mode:multiply;fill-opacity:0.5\">".repeat(3),
        "</g>".repeat(3)
    ));
    let scan = super::svg::precheck(&s).unwrap().0;
    assert_eq!(scan.layers, 3, "fill-opacity는 레이어가 아니다");
    let flat = super::svg::precheck(&doc(
        "<rect width=\"9\" height=\"9\" fill-opacity=\"0.5\"/>",
    ))
    .unwrap()
    .0;
    assert_eq!(flat.layers, 0);
}

#[test]
fn filter_and_css_time_bombs_are_rejected_by_the_prescan() {
    let blur = |v: &str| {
        doc(&format!(
            "<filter id=\"f\"><feGaussianBlur stdDeviation=\"{v}\"/></filter><rect width=\"9\" height=\"9\" filter=\"url(#f)\"/>"
        ))
    };
    assert_eq!(kind_of(&blur("100000")), ErrorKind::TooLarge);
    assert_eq!(kind_of(&blur("1e9 5")), ErrorKind::TooLarge);
    // 파서가 숫자로 읽지 못하는 값은 비용이 없다(검사는 파서가 푼 값을 본다, D-177).
    assert!(decode(blur("NaN").as_bytes(), &opts_screen(32)).is_ok());
    assert!(decode(blur("5").as_bytes(), &opts_screen(32)).is_ok());
    let morph = doc(
        "<filter id=\"f\"><feMorphology radius=\"100000\"/></filter><rect width=\"9\" height=\"9\" filter=\"url(#f)\"/>",
    );
    assert_eq!(kind_of(&morph), ErrorKind::TooLarge);
    let turb = |n: u32| {
        doc(&format!(
            "<filter id=\"f\"><feTurbulence numOctaves=\"{n}\"/></filter><rect width=\"9\" height=\"9\" filter=\"url(#f)\"/>"
        ))
    };
    assert_eq!(kind_of(&turb(1000)), ErrorKind::TooLarge);
    assert!(decode(turb(4).as_bytes(), &opts_screen(32)).is_ok());
    // 프리미티브 총수·필터를 거는 요소 수.
    let prims = doc(&format!(
        "<filter id=\"f\">{}</filter><rect width=\"9\" height=\"9\" filter=\"url(#f)\"/>",
        "<feOffset/>".repeat(600)
    ));
    assert_eq!(kind_of(&prims), ErrorKind::TooLarge);
    let many = doc(&format!(
        "<filter id=\"f\"><feOffset/></filter>{}",
        "<rect width=\"1\" height=\"1\" filter=\"url(#f)\"/>".repeat(600)
    ));
    assert_eq!(kind_of(&many), ErrorKind::TooLarge);
    // CSS: 규칙 수 × 요소 수가 이차로 크다.
    let rules: String = (0..2000).map(|i| format!(".c{i}{{fill:red}}")).collect();
    let css = doc(&format!(
        "<style>{rules}</style>{}",
        "<rect class=\"x\" width=\"1\" height=\"1\"/>".repeat(2000)
    ));
    assert_eq!(kind_of(&css), ErrorKind::TooLarge);
    let huge_style = doc(&format!("<style>{}</style>", " ".repeat(300 * 1024)));
    assert_eq!(kind_of(&huge_style), ErrorKind::TooLarge);
    let small_css = doc("<style>.a{fill:#0f0}</style><rect class=\"a\" width=\"9\" height=\"9\"/>");
    assert!(decode(small_css.as_bytes(), &opts_screen(32)).is_ok());
}

/// 열 겹 × 열 개 `use` 사슬(10^10). `variant`가 선검사 우회 모양을 고른다.
fn use_bomb(variant: &str) -> String {
    let mut defs = String::from("<g id=\"l0\"><rect width=\"1\" height=\"1\"/></g>");
    for i in 1..=10 {
        let one = match variant {
            // 접두사 없는 `href`가 큰 쪽, `xlink:href`는 작은 쪽(앞에 있어도 usvg는 접두사 없는 쪽을 쓴다).
            "prefix" => format!("<use xlink:href=\"#l0\" href=\"#l{}\"/>", i - 1),
            "space" => format!("<use href=\" #l{}\"/>", i - 1),
            _ => format!("<use href=\"#l{}\"/>", i - 1),
        };
        let uses = one.repeat(10);
        defs.push_str(&if variant == "nested" {
            // `use`가 가장 가까운 `id`인 안쪽 `w{i}`에 속한다.
            format!("<g id=\"l{i}\"><g id=\"w{i}\">{uses}</g></g>")
        } else {
            format!("<g id=\"l{i}\">{uses}</g>")
        });
    }
    doc(&format!("<defs>{defs}</defs><use href=\"#l10\"/>"))
}

#[test]
fn use_expansion_prescan_matches_usvg_for_prefix_nesting_and_whitespace() {
    for v in ["plain", "prefix", "nested", "space"] {
        assert_eq!(kind_of(&use_bomb(v)), ErrorKind::TooLarge, "{v}");
    }
    // 대조: 정상적인 `use` 하나는 그려진다.
    let dup =
        doc("<defs><g id=\"a\"><rect width=\"1\" height=\"1\"/></g></defs><use href=\"#a\"/>");
    assert!(decode(dup.as_bytes(), &opts_screen(32)).is_ok());
}

#[test]
fn em_and_ex_units_parse_and_exponents_still_do() {
    let size = |attrs: &str| {
        let s = format!("<svg {NS} {attrs}><rect width=\"1\" height=\"1\"/></svg>");
        let i = ImageDecoder
            .probe(s.as_bytes(), &Limits::default())
            .unwrap();
        (i.width, i.height)
    };
    assert_eq!(size("width=\"5em\" height=\"2.5em\""), (2048, 1024));
    assert_eq!(size("width=\"4ex\" height=\"2ex\""), (2048, 1024));
    assert_eq!(size("width=\"1e1\" height=\"5\""), (2048, 1024));
    assert_eq!(size("width=\"1E1px\" height=\"5\""), (2048, 1024));
}
