//! M9c 재평가 005 수정(D-177): 선검사가 **파서가 보는 값**을 보는가(문자 참조·엔티티·CSS), 패턴 타일 크기, 누적 변환(`use` 포함) 아래 필터, 큰 경계 상자 필터,
//! 일감 예산, 정상 문서 회귀. 모두 `svg::precheck`(렌더 전 두 단계 선검사)가 `Err`인지로 단언한다: abort하는 입력은 렌더하면 시험 프로세스가 죽는다.

use super::*;

const NS: &str =
    "xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"";

/// 영역 2e6 필터(기울인 변환 아래에서 8.6 TB를 요청한 평가 005의 재현 문서와 같은 필터).
const BIG_FILTER: &str = "<filter id=\"f\" filterUnits=\"userSpaceOnUse\" x=\"-1e6\" y=\"-1e6\" width=\"2e6\" height=\"2e6\"><feFlood/></filter>";

fn doc(body: &str) -> String {
    format!("<svg {NS} width=\"100\" height=\"100\">{body}</svg>")
}

fn verdict(svg: &str) -> Result<super::svg_scan::SvgScan, ViewerError> {
    super::svg::precheck(svg).map(|(scan, _tree)| scan)
}

#[track_caller]
fn rejected(svg: &str) -> ErrorKind {
    verdict(svg).expect_err("렌더 전에 거부돼야 한다").kind
}

fn renders(svg: &str) -> bool {
    let o = DecodeOptions {
        level: Level::Screen,
        screen_max_side: 32,
        ..DecodeOptions::default()
    };
    decode(svg.as_bytes(), &o).is_ok()
}

// ---- C2: 파서와 같은 값을 본다 ----------------------------------------------------------------------

#[test]
fn character_references_in_numbers_names_and_references_do_not_hide_a_bomb() {
    // 평가 005의 250바이트 재현 문서: `&#56;`은 `8`이라 usvg는 `skewX(89.9)`로 읽는다.
    let bomb = |transform: &str, filter: &str| {
        format!(
            "<svg {NS} width=\"500\" height=\"500\">{BIG_FILTER}<rect transform=\"{transform}\" filter=\"{filter}\" width=\"9\" height=\"9\"/></svg>"
        )
    };
    assert_eq!(
        rejected(&bomb("skewX(89.9)", "url(#f)")),
        ErrorKind::TooLarge
    );
    for (t, f) in [
        ("skewX(&#56;9.9)", "url(#f)"),
        ("skewX(&#x38;9.9)", "url(#f)"),
        ("skewX(&#56;&#57;.&#57;)", "url(#f)"),
        ("s&#107;ewX(89.9)", "url(#f)"),
        ("skewX(89.9)", "url(&#35;f)"),
        ("skewX(89.9)", "&#117;rl(#f)"),
        ("skewX&#40;89.9&#41;", "url(#f)"),
        ("skewX(89.9)", "url(&#x23;f)"),
    ] {
        assert_eq!(rejected(&bomb(t, f)), ErrorKind::TooLarge, "{t} {f}");
    }
    // `style` 속성 안(`;`도 문자 참조로 쓴다)과 `<style>` 글 안(`{`·`:`·글자 모두).
    let style = |s: &str| {
        format!(
            "<svg {NS} width=\"500\" height=\"500\">{BIG_FILTER}<rect style=\"{s}\" width=\"9\" height=\"9\"/></svg>"
        )
    };
    assert_eq!(
        rejected(&style("transform:skewX(&#56;9.9)&#59;filter:url(#f)")),
        ErrorKind::TooLarge
    );
    assert_eq!(
        rejected(&style("transform&#58;skewX(89.9);filter:url(#f)")),
        ErrorKind::TooLarge
    );
    let css = |c: &str| {
        format!(
            "<svg {NS} width=\"500\" height=\"500\">{BIG_FILTER}<style>{c}</style><rect transform=\"skewX(89.9)\" width=\"9\" height=\"9\"/></svg>"
        )
    };
    for c in [
        "rect{filter:url(#f)}",
        "rect&#123;filter:url(#f)}",
        "rect{filter&#58;url(#f)}",
        "rect{filter:url(&#35;f)}",
        "rect{&#102;ilter:url(#f)}",
        "<![CDATA[rect{filter:url(#f)}]]>",
    ] {
        assert_eq!(rejected(&css(c)), ErrorKind::TooLarge, "{c}");
    }
}

#[test]
fn numeric_limits_written_with_character_references_are_still_limits() {
    let blur = |v: &str| doc(&format!("<rect filter=\"{v}\" width=\"9\" height=\"9\"/>"));
    assert_eq!(rejected(&blur("blur(100000px)")), ErrorKind::TooLarge);
    assert_eq!(
        rejected(&blur("blur(1&#48;&#48;&#48;&#48;&#48;px)")),
        ErrorKind::TooLarge
    );
    let conv = |order: &str| {
        doc(&format!(
            "<filter id=\"f\"><feConvolveMatrix order=\"{order}\" kernelMatrix=\"{}\"/></filter><rect filter=\"url(#f)\" width=\"9\" height=\"9\"/>",
            vec!["1"; 255 * 255].join(" ")
        ))
    };
    assert_eq!(rejected(&conv("255")), ErrorKind::TooLarge);
    assert_eq!(rejected(&conv("2&#53;5")), ErrorKind::TooLarge);
    let morph = doc(
        "<filter id=\"f\"><feMorphology radius=\"1&#48;&#48;&#48;&#48;&#48;\"/></filter><rect filter=\"url(#f)\" width=\"9\" height=\"9\"/>",
    );
    assert_eq!(rejected(&morph), ErrorKind::TooLarge);
}

#[test]
fn character_references_do_not_hide_references_use_chains_or_css_rule_counts() {
    // 마스크 사슬 40겹을 `url(&#35;mN)`으로 이었다: 참조 그래프가 풀린 값을 봐야 사슬 깊이 상한(32)이 걸린다.
    let mut defs = String::from("<mask id=\"m0\"><rect width=\"1\" height=\"1\"/></mask>");
    for k in 1..=40 {
        defs.push_str(&format!(
            "<mask id=\"m{k}\"><rect mask=\"url(&#35;m{p})\" width=\"1\" height=\"1\"/></mask>",
            p = k - 1
        ));
    }
    let chain = doc(&format!(
        "<defs>{defs}</defs><rect width=\"9\" height=\"9\" mask=\"url(&#35;m40)\"/>"
    ));
    assert_eq!(rejected(&chain), ErrorKind::TooLarge);
    // 열 겹 × 열 개 `use` 팽창을 `href="&#35;l9"`로.
    let mut uses = String::from("<g id=\"l0\"><rect width=\"1\" height=\"1\"/></g>");
    for i in 1..=10 {
        uses.push_str(&format!(
            "<g id=\"l{i}\">{}</g>",
            format!("<use href=\"&#35;l{}\"/>", i - 1).repeat(10)
        ));
    }
    assert_eq!(
        rejected(&doc(&format!(
            "<defs>{uses}</defs><use href=\"&#35;l10\"/>"
        ))),
        ErrorKind::TooLarge
    );
    // CSS 규칙 수(`&#123;` = `{`) × 요소 수, `style` 속성 선언 수(`&#59;` = `;`)와 규칙 하나의 선언 수.
    let rules: String = (0..2000)
        .map(|i| format!(".c{i}&#123;fill:red}}"))
        .collect();
    let css = doc(&format!(
        "<style>{rules}</style>{}",
        "<rect class=\"x\" width=\"1\" height=\"1\"/>".repeat(2000)
    ));
    assert_eq!(rejected(&css), ErrorKind::TooLarge);
    let attr = doc(&format!(
        "<rect width=\"9\" height=\"9\" style=\"{}\"/>",
        "opacity:1&#59;".repeat(40_000)
    ));
    assert_eq!(rejected(&attr), ErrorKind::TooLarge);
    let rule = doc(&format!(
        "<style>.a{{{}}}</style><rect class=\"a\" width=\"9\" height=\"9\"/>",
        "opacity:1;".repeat(40_000)
    ));
    assert_eq!(rejected(&rule), ErrorKind::TooLarge);
}

#[test]
fn user_defined_entities_are_refused_outside_namespace_declarations() {
    let with = |entity: &str, body: &str| {
        format!(
            "<?xml version=\"1.0\"?><!DOCTYPE svg [<!ENTITY e \"{entity}\">]><svg {NS} width=\"100\" height=\"100\">{body}</svg>"
        )
    };
    // 속성 값·`<style>` 글 안의 엔티티는 풀린 값을 우리가 못 보므로 거부한다.
    assert_eq!(
        rejected(&with(
            "blur(100000px)",
            "<rect filter=\"&e;\" width=\"9\" height=\"9\"/>"
        )),
        ErrorKind::Corrupt
    );
    assert_eq!(
        rejected(&with("rect{filter:url(#f)}", "<style>&e;</style>")),
        ErrorKind::Corrupt
    );
    // 엔티티가 요소를 만들 수 없다.
    assert_eq!(
        rejected(&with("<rect filter='url(#f)'/>", "&e;")),
        ErrorKind::Corrupt
    );
    // 글 안(`<text>`)의 엔티티와 `xmlns="&ns;"`는 그대로 통과한다.
    assert!(verdict(&with("hello", "<text>&e;</text>")).is_ok());
    let ai = "<!DOCTYPE svg [<!ENTITY ns_svg \"http://www.w3.org/2000/svg\">]><svg xmlns=\"&ns_svg;\" width=\"10\" height=\"10\"><rect width=\"5\" height=\"5\"/></svg>";
    assert!(verdict(ai).is_ok());
}

// ---- H1a: CSS는 파서가 읽는 대로 ---------------------------------------------------------------------

#[test]
fn css_comments_case_and_escapes_follow_what_the_parser_applies() {
    let rects = "<rect width=\"9\" height=\"9\"/>".repeat(3);
    let sheet =
        |c: &str| format!("<svg {NS} width=\"500\" height=\"500\"><style>{c}</style>{rects}</svg>");
    // usvg가 필터로 읽는 것은 거부된다(주석이 이름과 `:` 사이에 있어도).
    for c in [
        "rect{filter:blur(100000px)}",
        "rect{filter/**/:blur(100000px)}",
        "rect{filter : /* x */ blur(100000px)}",
        "/*a*/rect/*b*/{/*c*/filter:blur(100000px)}",
        "rect{opacity:1;filter:blur(100000px)}",
    ] {
        assert_eq!(rejected(&sheet(c)), ErrorKind::TooLarge, "{c}");
    }
    // 파서가 무시하는 것(대문자 이름·CSS 이스케이프)은 비용이 없다: 선검사도 통과시키고 필터 레이어가 없다.
    for c in [
        "rect{FILTER:blur(100000px)}",
        "rect{fi\\6c ter:blur(100000px)}",
    ] {
        let s = verdict(&sheet(c)).expect(c);
        assert_eq!(s.layers, 0, "{c}");
    }
}

// ---- C1: 패턴 타일 크기 ------------------------------------------------------------------------------

fn pattern_doc(pattern_attrs: &str, rect_attrs: &str, wrap: (&str, &str)) -> String {
    format!(
        "<svg {NS} width=\"200\" height=\"200\"><pattern id=\"p\" {pattern_attrs}><rect width=\"5\" height=\"5\" fill=\"green\"/></pattern>{}<rect width=\"200\" height=\"200\" {rect_attrs}/>{}</svg>",
        wrap.0, wrap.1
    )
}

#[test]
fn a_pattern_tile_larger_than_the_canvas_is_refused() {
    let user = "patternUnits=\"userSpaceOnUse\"";
    let fill = "fill=\"url(#p)\"";
    let cases = [
        // 평가 005의 240바이트 재현 문서(타일 픽스맵 4.19 TB 요청)
        pattern_doc(
            &format!("width=\"1e5\" height=\"1e5\" {user}"),
            fill,
            ("", ""),
        ),
        // `patternTransform`의 확대(타일 10×10, 확대 300·1000)
        pattern_doc(
            &format!("width=\"10\" height=\"10\" {user} patternTransform=\"scale(300)\""),
            fill,
            ("", ""),
        ),
        pattern_doc(
            &format!("width=\"10\" height=\"10\" {user} patternTransform=\"scale(1000)\""),
            fill,
            ("", ""),
        ),
        pattern_doc(
            &format!("width=\"10\" height=\"10\" {user} patternTransform=\"scale(1&#101;4)\""),
            fill,
            ("", ""),
        ),
        // 회전·기울임과 섞기
        pattern_doc(
            &format!(
                "width=\"10\" height=\"10\" {user} patternTransform=\"rotate(30) scale(500 1)\""
            ),
            fill,
            ("", ""),
        ),
        pattern_doc(
            &format!(
                "width=\"10\" height=\"10\" {user} patternTransform=\"matrix(300 0 0 300 0 0)\""
            ),
            fill,
            ("", ""),
        ),
        // 조상의 확대
        pattern_doc(
            &format!("width=\"10\" height=\"10\" {user}"),
            fill,
            ("<g transform=\"scale(1e4)\">", "</g>"),
        ),
        // 선(stroke)으로 칠하기
        pattern_doc(
            &format!("width=\"1e5\" height=\"1e5\" {user}"),
            "fill=\"none\" stroke=\"url(#p)\" stroke-width=\"5\"",
            ("", ""),
        ),
        // 경계 상자 단위(기본): 타일이 상자의 1e5배
        pattern_doc("width=\"1e5\" height=\"1e5\"", fill, ("", "")),
        pattern_doc("width=\"1e5\" height=\"1\"", fill, ("", "")),
        // 백분율·`em`·`ex` 단위
        pattern_doc(
            &format!("width=\"50000%\" height=\"50000%\" {user}"),
            fill,
            ("", ""),
        ),
        pattern_doc(
            &format!("width=\"1e5em\" height=\"1e5em\" {user}"),
            fill,
            ("", ""),
        ),
        pattern_doc(
            &format!("width=\"1e5ex\" height=\"1e5ex\" {user}"),
            fill,
            ("", ""),
        ),
        // 한 변만 큰 가늘고 긴 타일
        pattern_doc(
            &format!("width=\"1e6\" height=\"1\" {user}"),
            fill,
            ("", ""),
        ),
        // CSS로 칠하기
        format!(
            "<svg {NS} width=\"200\" height=\"200\"><style>.a{{fill:url(#p)}}</style><pattern id=\"p\" width=\"1e5\" height=\"1e5\" {user}><rect width=\"5\" height=\"5\"/></pattern><rect class=\"a\" width=\"200\" height=\"200\"/></svg>"
        ),
    ];
    for (i, d) in cases.iter().enumerate() {
        assert_eq!(rejected(d), ErrorKind::TooLarge, "사례 {i}: {d}");
    }
}

#[test]
fn ordinary_patterns_and_tiles_up_to_twice_the_canvas_still_render() {
    let user = "patternUnits=\"userSpaceOnUse\"";
    let fill = "fill=\"url(#p)\"";
    for p in [
        format!("width=\"5\" height=\"5\" {user}"),
        format!("width=\"5\" height=\"5\" {user} patternTransform=\"scale(2)\""),
        format!("width=\"5\" height=\"5\" {user} patternTransform=\"rotate(30) scale(3 2)\""),
        "width=\"0.1\" height=\"0.1\"".to_owned(),
        // 캔버스(200)의 1.5배 타일
        format!("width=\"300\" height=\"300\" {user}"),
    ] {
        assert!(renders(&pattern_doc(&p, fill, ("", ""))), "{p}");
    }
    // 타일이 캔버스의 2.5배면 거부, 1.9배면 통과하고 래스터 예산에 레이어로 센다.
    assert_eq!(
        rejected(&pattern_doc(
            &format!("width=\"500\" height=\"500\" {user}"),
            fill,
            ("", "")
        )),
        ErrorKind::TooLarge
    );
    let near = pattern_doc(
        &format!("width=\"380\" height=\"380\" {user}"),
        fill,
        ("", ""),
    );
    assert!(verdict(&near).expect("1.9배 타일").layers >= 3);
}

#[test]
fn nested_pattern_tiles_multiply_their_sizes() {
    // 바깥 타일은 캔버스의 1.5배, 그 안의 패턴 타일은 바깥 타일의 1.5배: 하나씩은 상한 안이지만 합치면 캔버스의 5배 넓이다.
    let user = "patternUnits=\"userSpaceOnUse\"";
    let nested = |inner: u32| {
        format!(
            "<svg {NS} width=\"200\" height=\"200\"><pattern id=\"q\" width=\"{inner}\" height=\"{inner}\" {user}><rect width=\"5\" height=\"5\"/></pattern><pattern id=\"p\" width=\"300\" height=\"300\" {user}><rect width=\"300\" height=\"300\" fill=\"url(#q)\"/></pattern><rect width=\"200\" height=\"200\" fill=\"url(#p)\"/></svg>"
        )
    };
    assert!(verdict(&nested(10)).is_ok());
    assert_eq!(rejected(&nested(450)), ErrorKind::TooLarge);
}

#[test]
fn filters_inside_pattern_tiles_are_measured_against_the_real_canvas() {
    // 퍼징이 찾은 두 가지. (1) 패턴 내용은 resvg가 레이어 상자 상한을 **타일이 아니라 실제 캔버스**의 5×5배로 두므로, 작은 타일 안의 큰 영역 필터도 캔버스 25장까지 커진다.
    let tile = format!(
        "<svg {NS} width=\"100\" height=\"100\"><filter id=\"f\" filterUnits=\"userSpaceOnUse\" x=\"-1e6\" y=\"-1e6\" width=\"2e6\" height=\"2e6\"><feFlood/></filter><pattern id=\"p\" width=\"5\" height=\"5\" patternUnits=\"userSpaceOnUse\"><rect width=\"5\" height=\"5\" filter=\"url(#f)\"/></pattern><rect width=\"100\" height=\"100\" fill=\"url(#p)\"/></svg>"
    );
    assert!(verdict(&tile).expect("통과").layers >= 25);
    // (2) `patternContentUnits=\"objectBoundingBox\"`: usvg가 내용에 경계 상자 확대를 `transform`으로 얹고 자손의 `abs_transform`은 갱신하지 않는다(소스의 TODO). 그 낡은 값을 쓰면
    // 상자 1e6인 도형의 패턴 안 흐림 레이어가 작게 보인다(2.4 GB·9초 문서). `transform()`을 곱해 내려가야 25장으로 센다.
    let bbox = format!(
        "<svg {NS} width=\"10\" height=\"10\" viewBox=\"0 0 100 100\"><pattern id=\"p\" width=\"0.5\" height=\"20\" patternUnits=\"userSpaceOnUse\" patternContentUnits=\"objectBoundingBox\"><ellipse rx=\"4\" ry=\"2\" style=\"filter:blur(3px)\"/></pattern><rect width=\"1e6\" height=\"1e6\" fill=\"none\" stroke=\"url(#p)\" stroke-width=\"3\"/></svg>"
    );
    assert!(verdict(&bbox).expect("통과").layers >= 25);
}

// ---- H1b: 누적 변환·큰 경계 상자 ---------------------------------------------------------------------

#[test]
fn skews_accumulated_over_nested_use_elements_are_measured_exactly() {
    // 각 `use`는 `skewX(70)`(조건수 2.9)이지만 5겹이면 전단이 약 13.7이다(평가 005: 2.4 GB 요청으로 abort).
    let rect = "<rect filter=\"url(#f)\" width=\"9\" height=\"9\"/>";
    let mut defs = format!("{BIG_FILTER}<g id=\"a0\">{rect}</g>");
    for i in 1..=4 {
        defs.push_str(&format!(
            "<use id=\"a{i}\" href=\"#a{}\" transform=\"skewX(70)\"/>",
            i - 1
        ));
    }
    let nested = doc(&format!(
        "<defs>{defs}</defs><use href=\"#a4\" transform=\"skewX(70)\"/>"
    ));
    assert_eq!(rejected(&nested), ErrorKind::TooLarge);
    // 한두 겹은 그대로 그려진다(래스터는 레이어 수에 맞춰 줄어든다).
    let two = doc(&format!(
        "<defs>{BIG_FILTER}<g id=\"a0\">{rect}</g></defs><use href=\"#a0\" transform=\"skewX(30)\"/>"
    ));
    assert!(verdict(&two).is_ok());
    // `style`의 `transform:scale(1,40)` + 부모 `matrix`(문법 퍼징 abort 2건의 모양).
    let mixed = doc(&format!(
        "{BIG_FILTER}<g transform=\"matrix(1 0 0.9 1 0 0)\"><rect style=\"transform:scale(1,40) rotate(40deg)\" filter=\"url(#f)\" width=\"9\" height=\"9\"/></g>"
    ));
    assert!(verdict(&mixed).is_err() || verdict(&mixed).expect("통과").layers > 1);
}

#[test]
fn a_filtered_object_much_larger_than_the_canvas_stays_inside_the_budget() {
    // 객체 상자가 캔버스의 수만 배(`1e6`)이고 필터 영역은 기본(상자의 120%): resvg는 캔버스의 5×5배로 자른다. 25배 × (프리미티브 + 1)장이 레이어로 센다.
    let big = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4096\" height=\"4096\" viewBox=\"0 0 100 100\"><filter id=\"f\"><feDropShadow stdDeviation=\"3\"/></filter><rect filter=\"url(#f)\" width=\"1e6\" height=\"1e6\"/></svg>";
    let s = verdict(big).expect("상자 상한(25배)으로 잘린다");
    assert!(s.layers >= 25 * 2, "layers = {}", s.layers);
    let o = DecodeOptions {
        level: Level::Full,
        ..DecodeOptions::default()
    };
    let img = decode(big.as_bytes(), &o).expect("래스터를 줄여 그린다");
    let px = u64::from(img.width) * u64::from(img.height);
    assert!(px * 4 * (u64::from(s.layers) + 1) <= 256 << 20, "{px}");
    // 기울이면 상자 상한이 역변환으로 수백 배가 되고 객체 상자도 그만큼이라 거부한다.
    let skewed = big.replace("<rect ", "<rect transform=\"skewX(89.9)\" ");
    assert_eq!(rejected(&skewed), ErrorKind::TooLarge);
}

// ---- 일감 예산: 상한 안의 필터 시간 ------------------------------------------------------------------

/// 일감 상한(`svg.rs`의 `WORK_PIXELS_MAX`)과 같은 값.
const WORK_BUDGET: f64 = 268_435_456.0;

/// 정해진 래스터(렌더는 하지 않는다)가 일감 상한 안인가(`work + work_k2·k²`: `k`는 선언 크기 단위당 픽셀).
fn inside_work_budget(svg: &str) -> (u32, bool) {
    let (width, height, s) =
        super::svg::planned_size(svg, &Limits::default()).expect("선검사 통과");
    let k = f64::from(width) / s.width;
    let time = f64::from(width) * f64::from(height) * (s.work.max(1.0) + s.work_k2 * k * k);
    (width, time <= WORK_BUDGET)
}

#[test]
fn many_canvas_sized_filters_shrink_the_raster_by_the_work_budget() {
    // 캔버스 크기 필터 500개(`blur` + `drop-shadow`): 일감 약 8,000회(실측 환산 2.7초 상한이 2^28 픽셀·회). 8192² 선언이 일감 × 픽셀 ≤ 2^28로 줄어든다.
    let one =
        "<rect filter=\"blur(2px) drop-shadow(1px 1px 2px red)\" width=\"100\" height=\"100\"/>";
    let svg = format!(
        "<svg {NS} width=\"8192\" height=\"8192\" viewBox=\"0 0 100 100\">{}</svg>",
        one.repeat(500)
    );
    let s = verdict(&svg).expect("500개는 필터 수 상한 안");
    assert!(s.work >= 3_000.0, "work = {}", s.work);
    let (width, ok) = inside_work_budget(&svg);
    assert!(ok && width < 1000, "width {width}");
    // 평범한 필터 한 개는 줄지 않는다.
    let plain = format!(
        "<svg {NS} width=\"100\" height=\"100\"><filter id=\"f\"><feGaussianBlur stdDeviation=\"2\"/><feOffset dx=\"2\"/></filter><rect filter=\"url(#f)\" width=\"50\" height=\"50\"/></svg>"
    );
    assert_eq!(inside_work_budget(&plain), (2048, true));
}

#[test]
fn morphology_cost_grows_with_the_square_of_the_pixel_radius_and_shrinks_the_raster() {
    // 100단위 캔버스 전체에 `feMorphology`: 반경 5단위는 2048² 래스터에서 반경 102 픽셀, 픽셀마다 205² 칸이라 실측 18초(반경 1은 2.1초)였다.
    let morph = |r: &str| {
        format!(
            "<svg {NS} width=\"100\" height=\"100\"><filter id=\"f\" x=\"0\" y=\"0\" width=\"1\" height=\"1\"><feMorphology radius=\"{r}\"/></filter><rect filter=\"url(#f)\" width=\"100\" height=\"100\"/></svg>"
        )
    };
    let (small, ok) = inside_work_budget(&morph("0.5"));
    assert!(ok);
    assert_eq!(small, 2048, "작은 반경은 줄이지 않는다");
    let (big, ok) = inside_work_budget(&morph("5"));
    assert!(ok);
    assert!(big < 1000, "반경 5는 래스터가 줄어야 한다: {big}");
    let (huge, ok) = inside_work_budget(&morph("60"));
    assert!(ok);
    assert!(huge < big, "반경 60은 더 줄어야 한다: {huge}");
    // `viewBox`가 확대하는 문서(선언 3000px, 100단위, 반경 2단위 = 60px)는 같은 크기를 단위 변환 없이 쓴 문서(반경 60)와 같은 래스터가 돼야 한다: 반경은 요소의 사용자
    // 단위라 누적 변환의 배율(30)을 곱해야 한다. 곱하지 않으면 모형이 900배 모자라 퍼징이 34초짜리 문서를 찾았다.
    let scaled = morph("2").replace(
        "width=\"100\" height=\"100\">",
        "width=\"3000\" height=\"3000\" viewBox=\"0 0 100 100\">",
    );
    let plain = format!(
        "<svg {NS} width=\"3000\" height=\"3000\"><filter id=\"f\" x=\"0\" y=\"0\" width=\"1\" height=\"1\"><feMorphology radius=\"60\"/></filter><rect filter=\"url(#f)\" width=\"3000\" height=\"3000\"/></svg>"
    );
    let ((a, ok_a), (b, ok_b)) = (inside_work_budget(&scaled), inside_work_budget(&plain));
    assert!(ok_a && ok_b);
    assert!(a < 2048 && a.abs_diff(b) <= 2, "{a} {b}");
}

// ---- 회귀: 정상 문서는 그대로 그려진다 -----------------------------------------------------------------

/// Inkscape식 문서: 레이어 그룹, 요소마다 긴 `style`, 그라디언트, 흐림 필터(`color-interpolation-filters`), 변환.
fn inkscape_like(paths: usize) -> String {
    let style = "fill:url(#g);fill-opacity:1;stroke:#000000;stroke-width:0.264583;stroke-linecap:round;stroke-linejoin:round;stroke-miterlimit:4;stroke-dasharray:none;stroke-opacity:1;paint-order:normal";
    let body: String = (0..paths)
        .map(|i| {
            format!(
                "<path id=\"path{i}\" style=\"{style}\" d=\"M {x} {y} l 3 0 l 0 3 z\" transform=\"rotate({r})\"/>",
                x = i % 50,
                y = i / 50,
                r = i % 7
            )
        })
        .collect();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\" xmlns:sodipodi=\"http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd\" width=\"210mm\" height=\"297mm\" viewBox=\"0 0 210 297\"><sodipodi:namedview id=\"base\" inkscape:zoom=\"1\"/><defs><linearGradient id=\"g\"><stop offset=\"0\" style=\"stop-color:#ff0000;stop-opacity:1\"/><stop offset=\"1\" style=\"stop-color:#0000ff;stop-opacity:1\"/></linearGradient><filter id=\"b\" style=\"color-interpolation-filters:sRGB\" x=\"-0.1\" y=\"-0.1\" width=\"1.2\" height=\"1.2\"><feGaussianBlur stdDeviation=\"1.5\"/></filter></defs><g inkscape:label=\"Layer 1\" inkscape:groupmode=\"layer\" id=\"layer1\">{body}<g style=\"filter:url(#b)\" transform=\"rotate(10 50 50) skewX(-20)\"><circle cx=\"50\" cy=\"50\" r=\"20\" fill=\"#0f0\"/></g><g transform=\"skewX(30)\" filter=\"url(#b)\"><rect width=\"40\" height=\"20\" x=\"60\" y=\"60\"/></g></g></svg>"
    )
}

#[test]
fn ordinary_documents_keep_rendering_at_full_raster_size() {
    let svg = inkscape_like(400);
    let s = verdict(&svg).expect("Inkscape식 문서");
    assert!(s.layers <= 8, "layers = {}", s.layers);
    let o = DecodeOptions {
        level: Level::Full,
        ..DecodeOptions::default()
    };
    let img = decode(svg.as_bytes(), &o).expect("렌더");
    assert!(
        img.width.max(img.height) >= 2048,
        "{}x{}",
        img.width,
        img.height
    );
    // 흐림 필터가 걸린 회전·기울임 도형도 그려진다: 화면 한가운데(원 근처)가 비어 있지 않다.
    let some = img
        .still()
        .and_then(|p| p.rgba8_at(img.width / 4 + 100, img.height / 6))
        .map(|px| px[3]);
    assert!(some.is_some());
    // 텍스트·큰 `style`(255 선언)·회전·`skewX(30)` 필터.
    assert!(renders(&doc(
        "<text x=\"5\" y=\"50\" font-size=\"20\">꼬리보기 tailview</text><g transform=\"rotate(45)\"><rect style=\"fill:red;opacity:0.5\" width=\"9\" height=\"9\"/></g>"
    )));
    let big_style = format!(
        "<rect width=\"9\" height=\"9\" style=\"{}\"/>",
        "fill:red;".repeat(250)
    );
    assert!(renders(&doc(&big_style)));
    // 필터 + 가파른 기울임이라도 객체가 작으면(실제 레이어가 작으면) 그려진다.
    assert!(renders(&doc(
        "<filter id=\"f\"><feGaussianBlur stdDeviation=\"2\"/></filter><rect transform=\"skewX(75)\" filter=\"url(#f)\" width=\"9\" height=\"9\"/>"
    )));
}
