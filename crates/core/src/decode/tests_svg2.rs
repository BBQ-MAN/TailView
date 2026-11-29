//! M9c 재평가 004 수정(D-175): `style` 선언 수 상한(N3)·기울인 변환 아래 필터(N1)·필터 프리미티브 메모리(N2)·CSS 필터와 비용 매개변수(N4). 문법 기반 무작위 문서(N6)는 `tests_svg_fuzz.rs`.
//! 선검사가 `Err`를 돌려주는지로 단언한다(렌더까지 가면 프로세스가 죽는 입력이 있다: 렌더 전에 거부돼야 한다).

use super::*;

const NS: &str =
    "xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"";

fn doc(body: &str) -> String {
    format!("<svg {NS} width=\"100\" height=\"100\">{body}</svg>")
}

fn screen(side: u32) -> DecodeOptions {
    DecodeOptions {
        level: Level::Screen,
        screen_max_side: side,
        ..DecodeOptions::default()
    }
}

fn kind_of(svg: &str) -> ErrorKind {
    decode(svg.as_bytes(), &screen(64))
        .expect_err("거부돼야 한다")
        .kind
}

/// 두 단계 선검사(`svg::precheck`)의 판정. 렌더하지 않는다: abort하는 입력도 여기서 `Err`여야 한다.
fn precheck(svg: &str) -> Result<super::svg_scan::SvgScan, ViewerError> {
    super::svg::precheck(svg).map(|(scan, _tree)| scan)
}

#[track_caller]
fn scan_kind(svg: &str) -> ErrorKind {
    precheck(svg).expect_err("선검사가 거부해야 한다").kind
}

fn renders(svg: &str) -> bool {
    decode(svg.as_bytes(), &screen(32)).is_ok()
}

// ---- N3: `style` 속성 ---------------------------------------------------------------------------

#[test]
fn a_style_attribute_with_too_many_declarations_is_rejected_by_the_prescan() {
    for decl in ["opacity:1;", "x:y;", "style:style;", "fill:red;"] {
        let s = doc(&format!(
            "<rect width=\"9\" height=\"9\" style=\"{}\"/>",
            decl.repeat(40_000)
        ));
        let start = std::time::Instant::now();
        assert_eq!(scan_kind(&s), ErrorKind::TooLarge, "{decl}");
        assert!(start.elapsed().as_secs() < 5, "선검사가 느리다: {decl}");
    }
    // 경계: 256개는 통과, 257개는 거부.
    let with = |n: usize| {
        doc(&format!(
            "<rect width=\"9\" height=\"9\" style=\"{}\"/>",
            "fill:red;".repeat(n)
        ))
    };
    assert!(precheck(&with(255)).is_ok());
    assert_eq!(scan_kind(&with(300)), ErrorKind::TooLarge);
    assert!(renders(&doc(
        "<rect width=\"9\" height=\"9\" style=\"fill:#0f0;opacity:0.5\"/>"
    )));
}

#[test]
fn style_attribute_bytes_are_capped_over_the_whole_document() {
    // 요소마다 200 선언(요소당 상한 안)을 5,000개: 합계 약 9 MB.
    let one = format!(
        "<rect width=\"1\" height=\"1\" style=\"{}\"/>",
        "fill:red;".repeat(200)
    );
    let s = doc(&one.repeat(5_000));
    assert!(s.len() < 20 * 1024 * 1024);
    assert_eq!(scan_kind(&s), ErrorKind::TooLarge);
    // 같은 모양의 작은 문서는 통과.
    assert!(precheck(&doc(&one.repeat(20))).is_ok());
}

// ---- N1: 기울인 변환 아래 필터 --------------------------------------------------------------------

const BIG_FILTER: &str = "<filter id=\"f\" filterUnits=\"userSpaceOnUse\" x=\"-1e6\" y=\"-1e6\" width=\"2e6\" height=\"2e6\"><feFlood/></filter>";

/// 보고서의 247바이트 재현 입력(`skewX(89.9)` 아래 2e6 크기 필터 영역: 8.6 TB 요청으로 프로세스가 abort한다).
const SKEW_BOMB: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"500\" height=\"500\"><filter id=\"f\" filterUnits=\"userSpaceOnUse\" x=\"-1e6\" y=\"-1e6\" width=\"2e6\" height=\"2e6\"><feFlood/></filter><rect transform=\"skewX(89.9)\" filter=\"url(#f)\" width=\"9\" height=\"9\"/></svg>";

#[test]
fn a_filter_under_a_steep_skew_is_rejected_before_rendering() {
    assert!(SKEW_BOMB.len() < 260);
    assert_eq!(scan_kind(SKEW_BOMB), ErrorKind::TooLarge);
    assert_eq!(kind_of(SKEW_BOMB), ErrorKind::TooLarge);
    // 큰 필터 영역(`userSpaceOnUse` 2e6): 기울인 변환이 레이어 상자를 수백 배로 넓힌다. 선검사는 파서가 푼 트리의 누적 변환으로 재므로 변환을 어디에 어떻게 적든 같다.
    let f = BIG_FILTER;
    let rect = "<rect filter=\"url(#f)\" width=\"9\" height=\"9\"/>";
    let cases = [
        // skewY·큰 matrix·비균일 확대 뒤 회전(열이 거의 평행해진다)
        format!("{f}<rect transform=\"skewY(89.9)\" filter=\"url(#f)\" width=\"9\" height=\"9\"/>"),
        format!(
            "{f}<rect transform=\"matrix(1 0 1000 1 0 0)\" filter=\"url(#f)\" width=\"9\" height=\"9\"/>"
        ),
        format!(
            "{f}<rect transform=\"scale(1 50) rotate(45)\" filter=\"url(#f)\" width=\"9\" height=\"9\"/>"
        ),
        // 조상의 변환
        format!("{f}<g transform=\"skewX(89.9)\">{rect}</g>"),
        format!("<g transform=\"skewX(80)\"><g transform=\"skewX(80)\">{f}{rect}</g></g>"),
        // `style`의 변환
        format!("{f}<g style=\"transform:skewX(89.9)\">{rect}</g>"),
        // 필터는 `defs` 안, 기울임은 `use`
        format!(
            "<defs>{f}<g id=\"a\">{rect}</g></defs><use href=\"#a\" transform=\"skewX(89.9)\"/>"
        ),
        // CSS 규칙으로 거는 변환·필터
        format!(
            "<style>.a{{transform:skewX(89.9)}}</style>{f}<rect class=\"a\" filter=\"url(#f)\" width=\"9\" height=\"9\"/>"
        ),
        format!(
            "<style>rect{{filter:url(#f)}}</style>{f}<rect transform=\"skewX(89.9)\" width=\"9\" height=\"9\"/>"
        ),
        // 구분자 없이 이어 붙인 숫자·지수 표기
        format!(
            "{f}<rect transform=\"matrix(1 0 1e3 1-0 0)\" filter=\"url(#f)\" width=\"9\" height=\"9\"/>"
        ),
    ];
    for (i, body) in cases.iter().enumerate() {
        assert_eq!(
            scan_kind(&doc(body)),
            ErrorKind::TooLarge,
            "사례 {i}: {body}"
        );
    }
}

#[test]
fn ordinary_transforms_with_filters_and_steep_skews_without_filters_still_render() {
    let f = "<filter id=\"f\"><feGaussianBlur stdDeviation=\"2\"/></filter>";
    for t in [
        "rotate(45)",
        "skewX(30)",
        "skewY(-30)",
        "rotate(30 5 5) scale(2 1)",
        "translate(5 5) scale(3)",
        "matrix(1 0 0.5 1 0 0)",
        "rotate(45) skewX(30)",
        "",
    ] {
        let s = doc(&format!(
            "{f}<rect transform=\"{t}\" filter=\"url(#f)\" width=\"9\" height=\"9\"/>"
        ));
        assert!(renders(&s), "{t}");
    }
    // 가파른 기울임도 필터가 없으면 레이어를 만들지 않는다.
    assert!(renders(&doc(
        "<rect transform=\"skewX(89.9)\" opacity=\"0.5\" width=\"9\" height=\"9\"/>"
    )));
}

// ---- N2: 필터 프리미티브 결과의 메모리 ----------------------------------------------------------------

/// 프리미티브 `n`개 필터. 캔버스는 `side` 픽셀(사용자 단위는 100), 필터 영역은 `region` 사용자 단위 정사각형(100 = 캔버스).
fn flood_doc(n: usize, side: u32, region: u32) -> String {
    let prims: String = (0..n)
        .map(|i| format!("<feFlood result=\"r{i}\"/>"))
        .collect();
    format!(
        "<svg {NS} width=\"{side}\" height=\"{side}\" viewBox=\"0 0 100 100\"><filter id=\"f\" filterUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"{region}\" height=\"{region}\">{prims}</filter><rect filter=\"url(#f)\" width=\"9\" height=\"9\"/></svg>"
    )
}

/// 래스터가 (레이어 + 1)장 × 캔버스 ≤ 256 MiB로 줄어 디코드되는지 본다.
fn assert_budget(svg: &str) -> u32 {
    let layers = precheck(svg).unwrap().layers;
    let o = DecodeOptions {
        level: Level::Full,
        ..DecodeOptions::default()
    };
    let img = decode(svg.as_bytes(), &o).unwrap();
    assert!(
        u64::from(img.width) * u64::from(img.height) * 4 * (u64::from(layers) + 1) <= 256 << 20,
        "{}x{} layers {layers}",
        img.width,
        img.height
    );
    img.width
}

#[test]
fn filter_primitive_results_are_reserved_in_the_layer_budget() {
    // 보고서: 30 KB 문서(프리미티브 500개)가 캔버스 500장을 잡았다. 한 필터의 프리미티브 상한을 넘으면 거부한다.
    assert_eq!(scan_kind(&flood_doc(500, 8192, 100)), ErrorKind::TooLarge);
    // 상한 안(60개), 영역 = 캔버스: 결과마다 캔버스 한 장이 들어 (프리미티브 + 필터 레이어 + 1)장이 예산 안에 든다.
    let exact = flood_doc(60, 8192, 100);
    let layers = |s: &str| precheck(s).unwrap().layers;
    assert!(layers(&exact) >= 61, "layers = {}", layers(&exact));
    assert!(assert_budget(&exact) < 2048);
    // 영역이 캔버스보다 훨씬 크면(resvg는 캔버스의 5×5배까지 만든다) 그 배수만큼 더 센다.
    let huge = flood_doc(5, 8192, 10_000);
    assert!(layers(&huge) >= 6 * 25 - 1, "layers = {}", layers(&huge));
    assert_budget(&huge);
    // 평범한 필터 체인(프리미티브 5개, 영역 = 캔버스)은 줄지 않는다: 2048 그대로.
    assert_eq!(assert_budget(&flood_doc(5, 100, 100)), 2048);
    // 기울임은 필터 레이어의 경계 상자를 넓힌다.
    let steep = flood_doc(5, 100, 100).replace("<rect ", "<rect transform=\"skewX(70)\" ");
    assert!(layers(&steep) > layers(&flood_doc(5, 100, 100)));
    assert_budget(&steep);
}

// ---- N4: CSS로 거는 필터·필터 함수·`feConvolveMatrix`·필터 체인 -------------------------------------------

#[test]
fn css_filters_and_filter_functions_go_through_the_same_prescan_limits() {
    let rects = |n: usize| "<rect class=\"a\" width=\"1\" height=\"1\"/>".repeat(n);
    // 규칙의 필터 함수 반경.
    for radius in ["100000px", "1e5px", "9999"] {
        let s = doc(&format!(
            "<style>rect{{filter:blur({radius})}}</style>{}",
            rects(5)
        ));
        assert_eq!(scan_kind(&s), ErrorKind::TooLarge, "{radius}");
    }
    // 속성·`style` 속성의 `blur()`·`drop-shadow()` 반경.
    let blur = |v: &str| doc(&format!("<rect filter=\"{v}\" width=\"9\" height=\"9\"/>"));
    assert_eq!(scan_kind(&blur("blur(100000px)")), ErrorKind::TooLarge);
    assert_eq!(
        scan_kind(&blur("drop-shadow(5px 5px 1e5px red)")),
        ErrorKind::TooLarge
    );
    assert_eq!(
        scan_kind(&doc(
            "<rect style=\"filter:blur(100000px)\" width=\"9\" height=\"9\"/>"
        )),
        ErrorKind::TooLarge
    );
    assert!(renders(&blur("blur(5px) drop-shadow(2px 2px 3px red)")));
    // 규칙으로 거는 필터는 선택자를 해석하지 않으므로 문서의 모든 요소가 후보다.
    let css = |n: usize| {
        doc(&format!(
            "<style>.a{{filter:blur(2px)}}</style>{}",
            rects(n)
        ))
    };
    assert!(renders(&css(5)));
    assert_eq!(scan_kind(&css(600)), ErrorKind::TooLarge);
    // 필터를 거는 요소 600개(상한 512)는 함수로 걸어도 거부한다.
    let each = "<rect filter=\"blur(2px) drop-shadow(1px 1px 2px red)\" width=\"1\" height=\"1\"/>";
    assert_eq!(scan_kind(&doc(&each.repeat(600))), ErrorKind::TooLarge);
    // 한 속성의 긴 함수 사슬.
    let chain = "blur(1px) ".repeat(100);
    assert_eq!(scan_kind(&blur(&chain)), ErrorKind::TooLarge);
    assert!(renders(&blur(&"blur(1px) ".repeat(5))));
}

#[test]
fn convolve_matrix_order_and_filter_chain_length_are_capped() {
    let conv = |order: &str, kernel: &str| {
        doc(&format!(
            "<filter id=\"f\"><feConvolveMatrix order=\"{order}\" kernelMatrix=\"{kernel}\"/></filter><rect filter=\"url(#f)\" width=\"9\" height=\"9\"/>"
        ))
    };
    // 파서는 커널 수가 `order`와 맞을 때만 합성곱을 만든다: 맞춰서 낸다.
    let ones = |n: usize| vec!["1"; n].join(" ");
    assert_eq!(
        scan_kind(&conv("255", &ones(255 * 255))),
        ErrorKind::TooLarge
    );
    assert_eq!(scan_kind(&conv("8 8", &ones(64))), ErrorKind::TooLarge);
    assert!(renders(&conv("7", &ones(49))));
    assert!(renders(&conv("3", "1 0 0 0 1 0 0 0 1")));
    // 필터 하나에 프리미티브 255쌍: 한 필터 상한(64)을 넘는다.
    let long = doc(&format!(
        "<filter id=\"f\">{}</filter><rect filter=\"url(#f)\" width=\"9\" height=\"9\"/>",
        "<feOffset/><feGaussianBlur stdDeviation=\"1\"/>".repeat(255)
    ));
    assert_eq!(scan_kind(&long), ErrorKind::TooLarge);
    // 필터가 여러 개면 각각 따로 센다(합계 512 이하).
    let many = doc(&format!(
        "{}<rect filter=\"url(#f0)\" width=\"9\" height=\"9\"/>",
        (0..10)
            .map(|i| format!("<filter id=\"f{i}\">{}</filter>", "<feOffset/>".repeat(30)))
            .collect::<String>()
    ));
    assert!(renders(&many));
}
