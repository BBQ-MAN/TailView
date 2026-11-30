//! 앱 바이너리 자체가 하위 프로세스 디코드 자식으로 동작하는가(ISO-3, 설계 3.1): `tailview --decode-worker`는 창·설정·패닉 훅 없이 stdin/stdout으로만 일한다.
//! 기능 `svg`·`avif`를 켠 빌드에서만 있다(`cargo test -p tailview-ui --features avif,svg`, `./verify.sh`의 avif 단계).
#![cfg(any(feature = "svg", feature = "avif"))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tailview_core::decode::{DecodeOptions, Format};
use tailview_core::error::ErrorKind;
use tailview_core::isolate::{WorkerCmd, run};
use tailview_core::{Level, decode};

// 코어 시험의 AVIF 조립기·AV1 벡터를 그대로 쓴다(저장소에 파일을 더 두지 않는다, docs/assets.md).
#[cfg(feature = "avif")]
#[allow(dead_code)]
#[path = "../../core/src/decode/testgen_avif.rs"]
mod testgen_avif;
#[cfg(feature = "avif")]
#[allow(dead_code)]
#[path = "../../core/src/decode/testvec_avif.rs"]
mod testvec_avif;

fn app() -> WorkerCmd {
    WorkerCmd::for_exe(PathBuf::from(env!("CARGO_BIN_EXE_tailview")))
}

fn opts() -> DecodeOptions {
    DecodeOptions {
        level: Level::Screen,
        screen_max_side: 64,
        ..DecodeOptions::default()
    }
}

fn arc(bytes: &[u8]) -> Arc<Vec<u8>> {
    Arc::new(bytes.to_vec())
}

/// 창이 떠서 입력을 기다리는 바이너리라면 이 시한까지 돌아오지 않는다.
fn within() -> Instant {
    Instant::now() + Duration::from_secs(20)
}

#[cfg(feature = "svg")]
#[test]
fn the_app_binary_decodes_an_svg_like_the_same_process_does() {
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'>\
        <rect width='40' height='20' fill='#3366cc'/><circle cx='10' cy='10' r='6' fill='red'/></svg>";
    let started = Instant::now();
    let got = run(&app(), arc(svg), Format::Svg, &opts(), within(), None).expect("worker");
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(got.image, decode(svg, &opts()).expect("same process"));
}

#[cfg(feature = "svg")]
#[test]
fn the_app_binary_reports_a_bad_document_as_an_error_not_a_crash() {
    let e =
        run(&app(), arc(b"<svg"), Format::Svg, &opts(), within(), None).expect_err("not an svg");
    assert_ne!(e.kind, ErrorKind::Internal, "{e}");
    let direct = decode(b"<svg", &opts()).expect_err("same process");
    assert_eq!(e.kind, direct.kind);
}

#[cfg(feature = "avif")]
#[test]
fn the_app_binary_contains_the_aborting_avif() {
    let mut payload = testvec_avif::AV1_RGB8_16X8;
    payload[14] = 0x5A; // D-152: rav1d가 프로세스를 abort한다.
    let file = testgen_avif::AvifSpec::new(16, 8, &payload).build();
    let e = run(&app(), arc(&file), Format::Avif, &opts(), within(), None).expect_err("abort");
    assert_eq!(e.kind, ErrorKind::Corrupt);
    assert_eq!(e.detail, "decoder process crashed");
    // 정상 파일은 같은 바이너리가 푼다.
    let ok = testgen_avif::AvifSpec::new(16, 8, &testvec_avif::AV1_RGB8_16X8).build();
    let got = run(&app(), arc(&ok), Format::Avif, &opts(), within(), None).expect("worker");
    assert_eq!(got.image, decode(&ok, &opts()).expect("same process"));
}
