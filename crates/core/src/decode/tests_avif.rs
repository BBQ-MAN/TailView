//! M9c 정지 AVIF(D-119): 정상 경로(실제 인코드 벡터), 방향·색 정보·HDR 표기, 거부(animated·grid·머리 상한), 적대적 컨테이너.
#![cfg(feature = "avif")]

use super::testgen::limited;
use super::testgen_avif::*;
use super::tests_m9b2::{all_prefixes_never_panic, assert_no_panic};
use super::testvec_avif::*;
use super::*;
use crate::service::HEADER_PEEK;
use crate::testutil::Lcg;

fn dec(bytes: &[u8]) -> DecodedImage {
    decode(bytes, &DecodeOptions::default()).unwrap()
}

fn kind_of(bytes: &[u8]) -> ErrorKind {
    decode(bytes, &DecodeOptions::default())
        .expect_err("거부돼야 한다")
        .kind
}

fn px(img: &DecodedImage, x: u32, y: u32) -> [u8; 4] {
    img.still().and_then(|p| p.rgba8_at(x, y)).unwrap()
}

fn near(a: [u8; 4], b: [u8; 4], tol: i32) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| (i32::from(*x) - i32::from(*y)).abs() <= tol)
}

fn rgb8_file() -> Vec<u8> {
    AvifSpec::new(16, 8, &AV1_RGB8_16X8).build()
}

fn spec_with(props: Vec<Vec<u8>>) -> Vec<u8> {
    AvifSpec::new(16, 8, &AV1_RGB8_16X8)
        .with_props(props)
        .build()
}

/// MSB 먼저 쓰는 비트 기록기(AV1).
struct Bits(Vec<u8>, u32);
impl Bits {
    fn put(&mut self, v: u64, n: u32) {
        for i in (0..n).rev() {
            if self.1.is_multiple_of(8) {
                self.0.push(0);
            }
            if let Some(last) = self.0.last_mut() {
                *last |= u8::from((v >> i) & 1 == 1) << (7 - self.1 % 8);
            }
            self.1 += 1;
        }
    }
}

/// 크기만 선언하는 줄인 정지 시퀀스 머리 OBU(프로파일 0, 4:2:0 8비트). 프레임 자료는 없다.
fn seq_header_obu(w: u32, h: u32) -> Vec<u8> {
    let mut b = Bits(Vec::new(), 0);
    b.put(0, 3); // seq_profile
    b.put(1, 1); // still_picture
    b.put(1, 1); // reduced_still_picture_header
    b.put(0, 5); // seq_level_idx
    b.put(15, 4);
    b.put(15, 4);
    b.put(u64::from(w - 1), 16);
    b.put(u64::from(h - 1), 16);
    b.put(0, 40); // 나머지 플래그는 0(색 설정 포함)
    let mut obu = vec![0x0A, u8::try_from(b.0.len()).unwrap()];
    obu.extend(b.0);
    obu
}

// ---- 정상 경로 ------------------------------------------------------------------------------

#[test]
fn eight_bit_avif_decodes_close_to_the_source_gradient() {
    let img = dec(&rgb8_file());
    assert_eq!((img.width, img.height), (16, 8));
    assert_eq!((img.source_width, img.source_height), (16, 8));
    assert!(
        near(px(&img, 0, 0), [8, 0, 128, 255], 30),
        "{:?}",
        px(&img, 0, 0)
    );
    assert!(
        near(px(&img, 15, 7), [239, 223, 128, 255], 30),
        "{:?}",
        px(&img, 15, 7)
    );
    assert_eq!(img.color.transfer, Transfer::Srgb);
    assert_eq!(img.orientation, Orientation::Normal);
}

#[test]
fn avif_with_an_alpha_item_keeps_the_alpha() {
    let img = dec(&AVIF_RGBA8_16X8);
    assert_eq!((img.width, img.height), (16, 8));
    let (left, right) = (px(&img, 0, 4), px(&img, 15, 4));
    assert!(left[3] >= 240, "{left:?}");
    assert!((40..=100).contains(&right[3]), "{right:?}");
}

#[test]
fn ten_bit_avif_is_wide_and_decodes_to_the_same_colors() {
    let mut spec = AvifSpec::new(16, 8, &AV1_RGB10_16X8);
    spec.depth = 10;
    let file = spec.build();
    let info = ImageDecoder.probe(&file, &Limits::default()).unwrap();
    assert_eq!(info.format, Format::Avif);
    assert!(info.wide && !info.float);
    let img = dec(&file);
    assert!(
        near(px(&img, 15, 7), [239, 223, 128, 255], 30),
        "{:?}",
        px(&img, 15, 7)
    );
}

#[test]
fn probe_reads_the_size_from_the_container_head_alone() {
    let file = rgb8_file();
    let info = ImageDecoder.probe(&file, &Limits::default()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height),
        (Format::Avif, 16, 8)
    );
    assert!(info.native_bytes > 0 && info.scratch_bytes > 0);
    // `mdat`가 머리 밖인 큰 파일을 흉내낸다: 머리만 줘도 크기를 안다.
    let mut padded = rgb8_file();
    padded.resize(HEADER_PEEK * 3, 0);
    let head = ImageDecoder.probe(&padded[..HEADER_PEEK], &Limits::default());
    assert!(head.is_err() || head.is_ok_and(|i| (i.width, i.height) == (16, 8)));
}

#[test]
fn irot_and_imir_become_the_exif_orientation_in_property_order() {
    let o = |props: Vec<Vec<u8>>| dec(&spec_with(props)).orientation;
    assert_eq!(o(vec![irot(1)]), Orientation::Rotate270);
    assert_eq!(o(vec![irot(2)]), Orientation::Rotate180);
    assert_eq!(o(vec![irot(3)]), Orientation::Rotate90);
    // `imir`의 `mode` 0은 상하 뒤집기(D-175: libavif 1.4.2·ffmpeg 대조).
    assert_eq!(o(vec![imir(0)]), Orientation::FlipV);
    assert_eq!(o(vec![imir(1)]), Orientation::FlipH);
    // 기준 값(libavif): irot 1 + imir 0 = EXIF 5, irot 1 + imir 1 = EXIF 7.
    assert_eq!(o(vec![irot(1), imir(0)]), Orientation::Transpose);
    assert_eq!(o(vec![irot(1), imir(1)]), Orientation::Transverse);
    assert_eq!(
        o(vec![imir(0), irot(1)]),
        Orientation::Rotate270.compose(Orientation::FlipV)
    );
}

#[test]
fn an_icc_profile_in_colr_is_returned_and_an_oversized_one_is_ignored() {
    let icc = vec![7u8; 200];
    let img = dec(&spec_with(vec![colr_icc(&icc)]));
    assert_eq!(img.color.icc.as_deref(), Some(icc.as_slice()));
    let big = vec![7u8; usize::try_from(Limits::default().max_icc_bytes()).unwrap() + 1];
    let img = dec(&spec_with(vec![colr_icc(&big)]));
    assert!(img.color.icc.is_none());
}

#[test]
fn pq_and_hlg_sources_are_tone_mapped_and_labelled_with_their_transfer() {
    let sdr = dec(&spec_with(vec![colr_nclx(1, 13, 1)]));
    assert_eq!(sdr.color.transfer, Transfer::Srgb);
    let pq = dec(&spec_with(vec![colr_nclx(9, 16, 9)]));
    assert_eq!(pq.color.transfer, Transfer::Pq);
    let hlg = dec(&spec_with(vec![colr_nclx(9, 18, 9)]));
    assert_eq!(hlg.color.transfer, Transfer::Hlg);
    // PQ 신호는 같은 값이 SDR 해석보다 훨씬 어둡게 나온다(중간 신호 ≈ 수십 니트).
    let (a, b) = (px(&sdr, 15, 7), px(&pq, 15, 7));
    assert_ne!(a, b, "PQ는 같은 신호를 다르게 해석한다");
    assert!(b[0] >= 250, "밝은 PQ 신호는 흰색 쪽으로 포화한다: {b:?}");
    assert_eq!(b[3], 255);
    assert!(
        px(&pq, 0, 0)[0] <= 8,
        "어두운 PQ 신호는 어둡다: {:?}",
        px(&pq, 0, 0)
    );
}

#[test]
fn a_ten_bit_pq_file_is_float_for_the_planner() {
    let mut spec = AvifSpec::new(16, 8, &AV1_RGB10_16X8).with_props(vec![colr_nclx(9, 16, 9)]);
    spec.depth = 10;
    let info = ImageDecoder
        .probe(&spec.build(), &Limits::default())
        .unwrap();
    assert!(info.float && !info.wide);
}

// ---- 판별·거부 ---------------------------------------------------------------------------------

#[test]
fn brands_decide_whether_the_file_is_an_avif() {
    let mut s = AvifSpec::new(16, 8, &AV1_RGB8_16X8);
    s.major = *b"mif1";
    s.compat = vec![*b"avif"];
    assert_eq!(guess_format(&s.build()), Some(Format::Avif));
    s.compat = vec![*b"heic"];
    assert_eq!(guess_format(&s.build()), None);
    s.major = *b"heic";
    s.compat = vec![*b"mif1"];
    assert_eq!(guess_format(&s.build()), None);
    s.major = *b"avif";
    assert_eq!(guess_format(&s.build()), Some(Format::Avif));
}

#[test]
fn animated_and_grid_avif_are_unsupported_with_a_clear_reason() {
    let mut s = AvifSpec::new(16, 8, &AV1_RGB8_16X8);
    s.major = *b"avis";
    let e = decode(&s.build(), &DecodeOptions::default()).unwrap_err();
    assert_eq!(e.kind, ErrorKind::UnsupportedFormat);
    assert!(e.detail.contains("animated"), "{}", e.detail);
    let mut s = AvifSpec::new(16, 8, &AV1_RGB8_16X8);
    s.item_type = *b"grid";
    let e = decode(&s.build(), &DecodeOptions::default()).unwrap_err();
    assert_eq!(e.kind, ErrorKind::UnsupportedFormat);
    assert!(e.detail.contains("grid"), "{}", e.detail);
}

// ---- 머리 상한(디코드 전) -----------------------------------------------------------------------

#[test]
fn declared_sizes_beyond_the_limits_are_rejected_before_any_decode() {
    for (w, h) in [
        (65_536, 2),
        (2, 65_536),
        (30_000, 30_000),
        (u32::MAX, u32::MAX),
    ] {
        let f = AvifSpec::new(w, h, &AV1_RGB8_16X8).build();
        assert_eq!(kind_of(&f), ErrorKind::TooLarge, "{w}x{h}");
    }
    assert_eq!(
        kind_of(&AvifSpec::new(0, 8, &AV1_RGB8_16X8).build()),
        ErrorKind::Corrupt
    );
    let mut s = AvifSpec::new(16, 8, &AV1_RGB8_16X8);
    s.size = None;
    assert_eq!(kind_of(&s.build()), ErrorKind::Corrupt, "ispe 없음");
}

#[test]
fn a_sequence_header_that_claims_a_huge_frame_is_rejected_whatever_ispe_says() {
    let f = AvifSpec::new(16, 8, &seq_header_obu(60_000, 60_000)).build();
    assert_eq!(kind_of(&f), ErrorKind::TooLarge);
    // ispe가 작아도 순서 머리의 큰 값이 예약을 키운다(한도 안이면 받되 예약이 그만큼 커진다).
    let small = ImageDecoder
        .probe(
            &AvifSpec::new(16, 8, &seq_header_obu(16, 8)).build(),
            &Limits::default(),
        )
        .unwrap();
    let big = ImageDecoder
        .probe(
            &AvifSpec::new(16, 8, &seq_header_obu(8000, 8000)).build(),
            &Limits::default(),
        )
        .unwrap();
    assert!(big.scratch_bytes > small.scratch_bytes + 8000 * 8000);
}

#[test]
fn a_big_sequence_header_in_a_later_extent_or_in_the_alpha_item_is_rejected() {
    // 순서 머리가 첫 extent에만 있다고 믿으면 `avif-parse`가 이어 붙인 둘째 extent의 65535x65535가 rav1d까지 간다(D-161).
    let small = seq_header_obu(16, 8);
    let huge = seq_header_obu(60_000, 60_000);
    let mut multi = AvifSpec::new(16, 8, &small);
    multi.second_extent = huge.clone();
    assert_eq!(kind_of(&multi.build()), ErrorKind::UnsupportedFormat);
    let mut alpha = AvifSpec::new(16, 8, &small);
    alpha.alpha = Some(huge.clone());
    assert_eq!(kind_of(&alpha.build()), ErrorKind::TooLarge);
    // 알파 항목이 작은 머리면 선검사는 지나간다(여기서는 자료가 가짜라 디코드에서 실패한다. 선검사 오류가 아니면 된다).
    let mut ok = AvifSpec::new(16, 8, &small);
    ok.alpha = Some(small);
    assert!(ImageDecoder.probe(&ok.build(), &Limits::default()).is_ok());
}

#[test]
fn a_decoded_size_that_differs_from_ispe_is_corrupt() {
    let f = AvifSpec::new(32, 8, &AV1_RGB8_16X8).build();
    assert_eq!(kind_of(&f), ErrorKind::Corrupt);
}

#[test]
fn item_extents_must_lie_inside_the_file() {
    let mut f = rgb8_file();
    f.truncate(f.len() - 10); // mdat 끝이 잘림
    assert_eq!(kind_of(&f), ErrorKind::Corrupt);
}

#[test]
fn absurd_box_lengths_and_counts_end_quickly_without_big_allocations() {
    let good = rgb8_file();
    let at = |kind: &[u8; 4]| good.windows(4).position(|w| w == kind).unwrap();
    // 상자 길이를 거대하게(meta·iprp·ipco·mdat). `mdat` 길이가 입력보다 길면 잘린 파일이다.
    for kind in [b"meta", b"iprp", b"ipco", b"mdat", b"iloc", b"iinf"] {
        for v in [u32::MAX, 0x7FFF_FFF0, 0, 1, 7] {
            let mut f = good.clone();
            let p = at(kind) - 4;
            f[p..p + 4].copy_from_slice(&v.to_be_bytes());
            let k = limited(move || decode(&f, &DecodeOptions::default()));
            assert_no_panic(k, "box length", 0);
        }
    }
    // iloc 항목 수·확장 길이.
    let mut f = good.clone();
    let p = at(b"iloc") + 4 + 4 + 2;
    f[p..p + 2].copy_from_slice(&u16::MAX.to_be_bytes());
    assert!(matches!(
        kind_of(&f),
        ErrorKind::Corrupt | ErrorKind::TooLarge
    ));
}

#[test]
fn deeply_nested_boxes_are_not_followed() {
    // 알 수 없는 상자 안에 같은 상자를 10만 겹: 중첩을 따라가지 않으므로 스택·시간이 들지 않는다.
    let mut inner = Vec::new();
    for _ in 0..100_000 {
        inner = bx(b"free", &inner);
    }
    let mut f = rgb8_file();
    f.extend(inner);
    let r = limited(move || decode(&f, &DecodeOptions::default()));
    assert!(
        r.is_ok(),
        "정상 항목 뒤의 무시할 상자는 받는다: {:?}",
        r.err()
    );
    // 속성 상자 하나가 5만 겹 중첩 상자여도 속성 안으로는 내려가지 않는다.
    let mut bomb = Vec::new();
    for _ in 0..50_000 {
        bomb = bx(b"ipco", &bomb);
    }
    let g = spec_with(vec![bomb]);
    let k = limited(move || decode(&g, &DecodeOptions::default()));
    assert_no_panic(k, "nested", 0);
}

#[test]
fn many_properties_and_items_are_capped() {
    let props: Vec<Vec<u8>> = (0..100).map(|_| irot(0)).collect();
    let f = spec_with(props);
    assert_eq!(kind_of(&f), ErrorKind::Corrupt, "속성이 너무 많다");
}

// ---- 퍼징 스모크 ---------------------------------------------------------------------------------

#[test]
fn avif_prefix_truncation_never_panics() {
    all_prefixes_never_panic(&rgb8_file());
    all_prefixes_never_panic(&AVIF_RGBA8_16X8);
}

#[test]
fn avif_random_mutations_never_panic_or_hang() {
    // AV1 자료(`mdat`) 안을 흔들면 rav1d가 abort한다(아래 시험): 컨테이너 머리 쪽만 흔든다.
    let good = rgb8_file();
    let mut rng = Lcg(0xA71F_0004);
    let muts: Vec<Vec<u8>> = (0..1200)
        .map(|_| {
            let mut m = good.clone();
            let i = rng.below(good.len() - AV1_RGB8_16X8.len() - 8);
            m[i] = rng.next() as u8;
            m
        })
        .collect();
    limited(move || {
        for (n, m) in muts.iter().enumerate() {
            assert_no_panic(decode(m, &DecodeOptions::default()), "head", n);
            assert_no_panic(ImageDecoder.probe(m, &Limits::default()), "probe", n);
        }
    });
}

/// rav1d 1.1.0 + avif-decode 3.0.0: 프레임 머리 한 바이트(오프셋 14: 0x66 → 0x5A)가 깨지면 `dav1d_send_data`(`extern "C"`) 안에서 `unwrap()`이
/// 패닉하고, 풀 수 없는 경계라 `catch_unwind`로 못 잡고 **프로세스가 abort**한다(D-152). 그래서 AVIF는 기본 꺼진 기능이다.
/// 이 시험은 그 사실의 재현 자료다: 돌리면 시험 프로세스 전체가 SIGABRT로 죽는다.
#[test]
#[ignore = "rav1d가 프로세스를 abort한다(D-152). 직접 돌리면 SIGABRT"]
fn rav1d_aborts_the_process_on_a_one_byte_corruption_of_the_frame_header() {
    let mut payload = AV1_RGB8_16X8;
    payload[14] = 0x5A;
    let f = AvifSpec::new(16, 8, &payload).build();
    let _ = decode(&f, &DecodeOptions::default());
}
