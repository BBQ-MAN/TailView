//! M9c UGOIRA: ZIP + `animation.json`을 애니메이션 한 장으로. 정상·JSON 변형·건너뛰는 이름·적대적 입력·퍼징 스모크.

use super::*;
use crate::archive::testgen::{Z, zip};
use crate::decode::{DecodeOptions, decode};
use crate::testutil::{Lcg, encode};
use std::time::Duration;

fn solid_png(w: u32, h: u32, c: [u8; 3]) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(w, h, image::Rgb(c));
    encode(
        &image::DynamicImage::ImageRgb8(img),
        image::ImageFormat::Png,
    )
}

fn json(frames: &[(&str, &str)]) -> String {
    let items: Vec<String> = frames
        .iter()
        .map(|(f, d)| format!("{{\"file\":\"{}\",\"delay\":{d}}}", f.replace('\\', "\\\\")))
        .collect();
    format!(
        "{{\"src\":\"x\",\"mime_type\":\"image/png\",\"frames\":[{}]}}",
        items.join(",")
    )
}

fn three_frame_zip(delays: [&str; 3]) -> Vec<u8> {
    let list = [
        ("000000.png", delays[0]),
        ("000001.png", delays[1]),
        ("000002.png", delays[2]),
    ];
    zip(&[
        Z::new("000000.png", &solid_png(8, 4, [255, 0, 0])),
        Z::new("000001.png", &solid_png(8, 4, [0, 255, 0])),
        Z::new("000002.png", &solid_png(8, 4, [0, 0, 255])),
        Z::new("animation.json", json(&list).as_bytes()),
    ])
}

fn info_of(zip_bytes: &[u8]) -> Option<AnimInfo> {
    scan(zip_bytes).unwrap()
}

fn wait_frame(h: &AnimationHandle, i: u32) -> Arc<PixelBuffer> {
    for _ in 0..5_000 {
        if let Some(f) = h.frame(i) {
            return f;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("프레임 {i}가 풀리지 않았다");
}

fn first_px(p: &PixelBuffer) -> [u8; 4] {
    p.rgba8_at(0, 0).unwrap()
}

// ---- 정상 --------------------------------------------------------------------------------------

#[test]
fn a_ugoira_zip_is_scanned_with_canvas_delays_and_infinite_loop() {
    let i = info_of(&three_frame_zip(["50", "70", "5"])).expect("ugoira");
    assert_eq!(i.format, AnimFormat::Ugoira);
    assert_eq!((i.width, i.height), (8, 4));
    assert_eq!(i.delays_ms, vec![50, 70, 100], "10 ms 이하는 100 ms");
    assert_eq!(i.loops, Loops::Infinite);
}

#[test]
fn decode_returns_an_animation_whose_frames_come_from_the_zip_in_order() {
    let img = decode(
        &three_frame_zip(["50", "70", "90"]),
        &DecodeOptions::default(),
    )
    .unwrap();
    let h = img.animation().cloned().expect("애니메이션");
    assert_eq!(h.frame_count(), 3);
    assert_eq!(h.canvas(), (8, 4));
    assert_eq!(first_px(h.poster()), [255, 0, 0, 255]);
    assert!(h.activate(3));
    assert_eq!(first_px(&wait_frame(&h, 1)), [0, 255, 0, 255]);
    assert_eq!(first_px(&wait_frame(&h, 2)), [0, 0, 255, 255]);
    h.deactivate();
}

#[test]
fn json_variants_bare_array_bom_missing_float_and_out_of_range_delays() {
    let frames = |entry: &str| {
        zip(&[
            Z::new("a.png", &solid_png(4, 4, [1, 2, 3])),
            Z::new("b.png", &solid_png(4, 4, [4, 5, 6])),
            Z::new("animation.json", entry.as_bytes()),
        ])
    };
    let bare = frames("[{\"file\":\"a.png\",\"delay\":30},{\"file\":\"b.png\",\"delay\":40}]");
    assert_eq!(info_of(&bare).unwrap().delays_ms, vec![30, 40]);
    let bom = frames(
        "\u{FEFF}{\"frames\":[{\"file\":\"a.png\",\"delay\":30},{\"file\":\"b.png\",\"delay\":40}]}",
    );
    assert_eq!(info_of(&bom).unwrap().delays_ms, vec![30, 40]);
    let odd = frames(
        "{\"frames\":[{\"file\":\"a.png\"},{\"file\":\"b.png\",\"delay\":70.6},{\"file\":\"a.png\",\"delay\":999999999},\
         {\"file\":\"a.png\",\"delay\":-5},{\"file\":\"a.png\",\"delay\":\"60\"}]}",
    );
    assert_eq!(
        info_of(&odd).unwrap().delays_ms,
        vec![100, 71, 60_000, 100, 60]
    );
}

// ---- 건너뛰기·UGOIRA 아님 ---------------------------------------------------------------------------

#[test]
fn unsafe_missing_and_non_image_names_are_skipped_and_fewer_than_two_frames_is_not_a_ugoira() {
    let png = solid_png(4, 4, [9, 9, 9]);
    let list = json(&[
        ("../evil.png", "50"),
        ("/abs.png", "50"),
        ("C:\\x.png", "50"),
        ("a\\..\\b.png", "50"),
        ("missing.png", "50"),
        ("clip.gif", "50"),
        ("ok1.PNG", "20"),
        ("sub/ok2.png", "30"),
    ]);
    let z = zip(&[
        Z::new("ok1.PNG", &png),
        Z::new("sub/ok2.png", &png),
        Z::new("clip.gif", b"GIF89a"),
        Z::new("animation.json", list.as_bytes()),
    ]);
    assert_eq!(info_of(&z).unwrap().delays_ms, vec![20, 30]);
    let one = zip(&[
        Z::new("ok1.png", &png),
        Z::new(
            "animation.json",
            json(&[("ok1.png", "20"), ("../x.png", "20")]).as_bytes(),
        ),
    ]);
    assert!(info_of(&one).is_none());
    // animation.json이 없는 ZIP·JSON이 깨진 ZIP은 UGOIRA가 아니다.
    assert!(info_of(&zip(&[Z::new("a.png", &png), Z::new("b.png", &png)])).is_none());
    let broken = zip(&[
        Z::new("a.png", &png),
        Z::new("animation.json", b"{not json"),
    ]);
    assert!(info_of(&broken).is_none());
    let e = decode(&broken, &DecodeOptions::default()).unwrap_err();
    assert_eq!(e.kind, ErrorKind::UnsupportedFormat);
}

// ---- 적대적 --------------------------------------------------------------------------------------

#[test]
fn a_huge_frame_list_a_huge_json_and_a_json_bomb_are_bounded() {
    let png = solid_png(4, 4, [1, 1, 1]);
    let many: Vec<(&str, &str)> = (0..=MAX_FRAMES).map(|_| ("a.png", "40")).collect();
    let z = zip(&[
        Z::new("a.png", &png),
        Z::new("animation.json", json(&many).as_bytes()),
    ]);
    assert_eq!(scan(&z).unwrap_err().kind, ErrorKind::TooLarge);
    let big = " ".repeat((JSON_MAX_TEST + 1) as usize);
    let z = zip(&[
        Z::new("a.png", &png),
        Z::new("animation.json", big.as_bytes()),
    ]);
    assert_eq!(scan(&z).unwrap_err().kind, ErrorKind::ArchiveBomb);
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    let z = zip(&[
        Z::new("a.png", &png),
        Z::new("animation.json", deep.as_bytes()),
    ]);
    assert!(scan(&z).unwrap().is_none());
}

const JSON_MAX_TEST: u64 = 1 << 20;

#[test]
fn a_frame_that_is_a_zip_bomb_or_not_an_image_or_has_another_size_fails_that_animation_only() {
    let list = json(&[("a.png", "40"), ("b.png", "40")]);
    let bomb = zip(&[
        Z::new("a.png", &vec![0u8; 70 << 20]),
        Z::new("b.png", &solid_png(4, 4, [1, 1, 1])),
        Z::new("animation.json", list.as_bytes()),
    ]);
    assert_eq!(scan(&bomb).unwrap_err().kind, ErrorKind::ArchiveBomb);
    let fake = zip(&[
        Z::new("a.png", b"MZ this is not an image"),
        Z::new("b.png", &solid_png(4, 4, [1, 1, 1])),
        Z::new("animation.json", list.as_bytes()),
    ]);
    assert_eq!(scan(&fake).unwrap_err().kind, ErrorKind::Corrupt);
    // 둘째 프레임의 크기가 다르면 그 프레임에서 실패한다(첫 프레임까지는 열린다).
    let odd = zip(&[
        Z::new("a.png", &solid_png(4, 4, [1, 1, 1])),
        Z::new("b.png", &solid_png(6, 4, [2, 2, 2])),
        Z::new("animation.json", list.as_bytes()),
    ]);
    let info = scan(&odd).unwrap().unwrap();
    let mut src = open_frames(
        &odd,
        info.format,
        (info.width, info.height),
        &crate::limits::Limits::default(),
    )
    .unwrap();
    assert!(src.next_frame().unwrap().is_some());
    assert_eq!(src.next_frame().unwrap_err().kind, ErrorKind::Corrupt);
}

#[test]
fn a_frame_that_is_itself_a_ugoira_zip_is_refused_not_recursed() {
    let inner = three_frame_zip(["50", "50", "50"]);
    let list = json(&[("a.png", "40"), ("b.png", "40")]);
    let z = zip(&[
        Z::new("a.png", &inner),
        Z::new("b.png", &inner),
        Z::new("animation.json", list.as_bytes()),
    ]);
    assert_eq!(scan(&z).unwrap_err().kind, ErrorKind::Corrupt);
}

// ---- 퍼징 스모크 ---------------------------------------------------------------------------------

#[test]
fn ugoira_prefix_truncation_and_random_mutations_never_panic_or_hang() {
    let good = three_frame_zip(["50", "70", "90"]);
    let mut cases: Vec<Vec<u8>> = (0..good.len())
        .map(|n| good.get(..n).unwrap_or_default().to_vec())
        .collect();
    let mut rng = Lcg(0x0A01_0001);
    for _ in 0..1100 {
        let mut m = good.clone();
        for _ in 0..1 + rng.below(4) {
            let i = rng.below(m.len());
            if let Some(b) = m.get_mut(i) {
                *b = rng.next() as u8;
            }
        }
        cases.push(m);
    }
    crate::decode::testgen::limited(move || {
        for (n, m) in cases.iter().enumerate() {
            let r = std::panic::catch_unwind(|| {
                let source = scan(m).ok().flatten().and_then(|info| {
                    open_frames(
                        m,
                        info.format,
                        (info.width, info.height),
                        &crate::limits::Limits::default(),
                    )
                    .ok()
                });
                if let Some(mut src) = source {
                    for _ in 0..4 {
                        if !matches!(src.next_frame(), Ok(Some(_))) {
                            break;
                        }
                    }
                }
                decode(m, &DecodeOptions::default())
            });
            let out = r.unwrap_or_else(|_| panic!("입력 #{n}에서 패닉"));
            if let Err(e) = out {
                assert_ne!(e.kind, ErrorKind::Internal, "입력 #{n}: {}", e.detail);
            }
        }
    });
}

// ---- 압축 목록 --------------------------------------------------------------------------------------

#[test]
fn opening_a_ugoira_zip_lists_one_animation_entry_and_a_plain_zip_still_lists_its_pages() {
    use crate::archive::{ArchiveCollection, NameEncoding};
    use crate::cancel::CancelToken;
    use crate::collection::Collection;
    use crate::source::SourceId;
    let dir = crate::testutil::TempDir::new();
    let ugoira = dir.write("anim.zip", &three_frame_zip(["50", "70", "90"]));
    let c = ArchiveCollection::open(&ugoira, NameEncoding::Auto, &CancelToken::default()).unwrap();
    assert_eq!(c.entries().len(), 1);
    let e = c.entries().first().unwrap();
    assert_eq!(
        e.id,
        SourceId::File {
            path: ugoira.clone()
        }
    );
    assert_eq!(e.display_name, "anim.zip");
    // 같은 프레임이 있어도 animation.json이 없으면 평소처럼 쪽 목록이다.
    let plain = dir.write(
        "plain.zip",
        &zip(&[
            Z::new("000000.png", &solid_png(8, 4, [255, 0, 0])),
            Z::new("000001.png", &solid_png(8, 4, [0, 255, 0])),
        ]),
    );
    let c = ArchiveCollection::open(&plain, NameEncoding::Auto, &CancelToken::default()).unwrap();
    assert_eq!(c.entries().len(), 2);
}

/// ZIP64 꼬리만 있는 가짜 ZIP: 항목 수·디렉터리 크기를 마음대로 적는다(`PK\x03\x04` 머리).
fn zip64_claim(count: u64, dir_size: u64) -> Vec<u8> {
    let mut f = b"PK\x03\x04".to_vec();
    f.resize(64, 0);
    let rec_at = f.len() as u64;
    f.extend_from_slice(b"PK\x06\x06");
    f.extend_from_slice(&44u64.to_le_bytes());
    f.extend_from_slice(&[45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    f.extend_from_slice(&count.to_le_bytes());
    f.extend_from_slice(&count.to_le_bytes());
    f.extend_from_slice(&dir_size.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(b"PK\x06\x07\0\0\0\0");
    f.extend_from_slice(&rec_at.to_le_bytes());
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(b"PK\x05\x06\0\0\0\0\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\0\0");
    f
}

#[test]
fn a_central_directory_claiming_too_many_entries_is_refused_before_the_zip_crate_reads_it() {
    // 500,000항목(보고서의 175 MiB 재현)·디렉터리 크기만 큰 것: 거부. 상한 안의 주장은 통과(그다음은 `ZipArchive::new`가 판단).
    assert!(!ugoira::directory_is_small(&zip64_claim(500_000, 1_000)));
    assert!(!ugoira::directory_is_small(&zip64_claim(10, 64 << 20)));
    assert!(ugoira::directory_is_small(&zip64_claim(10, 1_000)));
    assert_eq!(info_of(&zip64_claim(500_000, 1_000)), None);
    // 꼬리가 없거나 잘린 ZIP, 정상 ZIP.
    assert!(!ugoira::directory_is_small(b"PK\x03\x04"));
    assert!(!ugoira::directory_is_small(&[]));
    let ok = three_frame_zip(["100", "100", "100"]);
    assert!(ugoira::directory_is_small(&ok));
    assert!(info_of(&ok).is_some());
    for n in 0..ok.len() {
        let _ = ugoira::directory_is_small(&ok[..n]);
    }
}

#[test]
fn a_ugoira_json_with_a_zipx_method_is_refused_before_any_decoder_is_made() {
    // PPMd(98) 본문 머리 `F7 0F`: 차수 8·메모리 256 MiB 선언. 읽으면 256 MiB를 잡는 입력이다(M16 보안 리뷰 M-1).
    let frames = [
        Z::new("000000.png", &solid_png(8, 4, [255, 0, 0])),
        Z::new("000001.png", &solid_png(8, 4, [0, 255, 0])),
    ];
    let d = crate::testutil::TempDir::new();
    for (method, body) in [
        (98u16, vec![0xF7, 0x0F, 0, 0, 0, 0]),
        (14, vec![0; 16]),
        (95, vec![0; 16]),
    ] {
        let mut entries = frames.to_vec();
        entries.push(Z::new("animation.json", b"{}").packed(method, body));
        let z = zip(&entries);
        assert!(z.len() < 1024);
        // 디코더가 깨진 본문에 `Corrupt`를 내는 것과 구별하려고 detail까지 본다(방식 검사를 지우면 detail이 달라진다).
        let e = scan(&z).expect_err("ZIPX 방식은 거부");
        assert_eq!(e.kind, ErrorKind::Corrupt, "method {method}");
        assert_eq!(
            e.detail, "ugoira entry compression method",
            "method {method}"
        );
        let p = d.write(&format!("anim{method}.zip"), &z);
        assert!(!ugoira::is_ugoira_file(&p), "method {method}");
    }
}
