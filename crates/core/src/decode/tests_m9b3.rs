//! M9b 2회차 수정 시험: JXL 참조 프레임 사슬·스플라인·컨테이너 보조 박스(brotli 폭탄)·내장 ICC 복원 크기, J2K COD 선검사, JXR 타일 수.
//! 전부 **거부를 단언**한다(거부 자체가 스택·메모리를 쓰지 않는다).

use super::tests_m9b2::{
    Bw, all_prefixes_never_panic, jxl_icc_bits, jxl_with_fields, mutations_never_panic,
};
use super::testvec::*;
use super::*;
use crate::service::HEADER_PEEK;

fn opts() -> DecodeOptions {
    DecodeOptions::default()
}

fn lim() -> Limits {
    Limits::default()
}

fn px(img: &DecodedImage, x: u32, y: u32) -> [u8; 4] {
    img.still().and_then(|p| p.rgba8_at(x, y)).unwrap()
}

#[cfg(feature = "jxr")]
fn dec(bytes: &[u8]) -> DecodedImage {
    decode(bytes, &opts()).unwrap()
}

fn err_of(bytes: &[u8]) -> ViewerError {
    decode(bytes, &opts()).expect_err("거부돼야 한다")
}

// ---- JXL 프레임 사슬·스플라인 ------------------------------------------------------------------

/// `JXL_RGB_8X4`(맨 코드스트림): 머리 6바이트 + 프레임 129바이트(프레임 머리 4 + TOC 2 + 모듈러 자료 123).
const JXL_IMAGE_HEAD: &[u8] = JXL_RGB_8X4.split_at(6).0;
const JXL_FRAME_DATA: &[u8] = JXL_RGB_8X4.split_at(12).1;

#[derive(Clone, Copy, PartialEq)]
enum Fk {
    /// 원본 프레임과 같다(Replace, 마지막).
    Orig,
    /// 키프레임이 아니고 슬롯 1에 저장(Replace).
    First,
    /// 키프레임이 아니고 슬롯 1을 더해(Add) 슬롯 1에 저장: 직전 프레임을 참조한다.
    Mid,
    /// 슬롯 1을 더하는 마지막 프레임(키프레임).
    Last,
    /// 애니메이션 머리가 있는 파일의 키프레임: 지속 시간 1, 마지막 아님, 아무것도 저장하지 않는다.
    Key,
}

/// 프레임 머리 비트를 직접 쓴다(ISO 18181-1 프레임 머리: 모듈러, 업샘플 1, 그룹 하나). `flags`는 0 또는 스플라인(0x10).
fn jxl_frame(kind: Fk, flags: u64, data: &[u8]) -> Vec<u8> {
    let mut b = Bw(Vec::new());
    b.put(0, 1); // all_default 아님
    b.put(0, 2); // 일반 프레임
    b.put(1, 1); // 모듈러
    match flags {
        0 => b.put(0, 2),
        _ => {
            b.put(1, 2); // U64 선택 1: 1 + u(4)
            b.put(flags - 1, 4);
        }
    }
    b.put(0, 1); // do_ycbcr
    b.put(0, 2); // 업샘플 1
    b.put(0, 2); // 그룹 크기 이동 0
    b.put(0, 2); // 패스 1
    b.put(0, 1); // 자르기 없음
    match kind {
        Fk::Orig | Fk::First | Fk::Key => b.put(0, 2), // Replace
        Fk::Mid | Fk::Last => {
            b.put(1, 2); // Add
            b.put(1, 2); // 원천 슬롯 1
        }
    }
    if kind == Fk::Key {
        b.put(1, 2); // 지속 시간 선택 1 = 1틱
    }
    b.put(u64::from(matches!(kind, Fk::Orig | Fk::Last)), 1); // 마지막
    if kind == Fk::Key {
        b.put(0, 2); // 참조로 저장 안 함
    }
    if matches!(kind, Fk::First | Fk::Mid) {
        b.put(1, 2); // 슬롯 1에 저장
    }
    if kind == Fk::First {
        b.put(0, 1); // save_before_ct
    }
    b.put(0, 2); // 이름 길이 0
    b.put(0, 1); // 복원 필터 all_default 아님
    b.put(0, 1); // gab 끔
    b.put(0, 2); // epf 끔
    b.put(0, 2); // 복원 필터 확장 0
    b.put(0, 2); // 확장 0
    pad(&mut b);
    b.put(0, 2); // TOC: 항목 하나(그룹 하나), 크기 칸 선택 0 = u(10)
    b.put(123, 10);
    pad(&mut b);
    let mut out = pack(&b);
    out.extend_from_slice(data);
    out
}

fn pad(b: &mut Bw) {
    while !b.0.len().is_multiple_of(8) {
        b.0.push(false);
    }
}

fn pack(b: &Bw) -> Vec<u8> {
    b.0.chunks(8)
        .map(|c| {
            c.iter()
                .enumerate()
                .fold(0u8, |a, (i, &v)| a | u8::from(v) << i)
        })
        .collect()
}

/// 머리 + 숨은 프레임 `hidden`개(직전 프레임을 참조) + 마지막 키프레임.
fn jxl_chain(hidden: usize) -> Vec<u8> {
    let mut f = JXL_IMAGE_HEAD.to_vec();
    if hidden > 0 {
        f.extend(jxl_frame(Fk::First, 0, JXL_FRAME_DATA));
        for _ in 1..hidden {
            f.extend(jxl_frame(Fk::Mid, 0, JXL_FRAME_DATA));
        }
    }
    f.extend(jxl_frame(Fk::Last, 0, JXL_FRAME_DATA));
    f
}

#[test]
fn jxl_frame_writer_reproduces_the_real_frame_bytes() {
    assert_eq!(
        jxl_frame(Fk::Orig, 0, JXL_FRAME_DATA),
        JXL_RGB_8X4.split_at(6).1,
        "프레임 머리 쓰개가 실제 파일과 같아야 아래 시험이 의미가 있다"
    );
}

#[test]
fn jxl_short_reference_chain_still_opens() {
    let img = decode(&jxl_chain(3), &opts()).expect("정상 범위의 참조 프레임은 열려야 한다");
    assert_eq!((img.width, img.height), (8, 4));
    assert!(img.still().is_some());
}

/// 회귀(보안 리뷰 C1): 앞 프레임을 참조하는 프레임 만 개를 이은 파일(약 1.3 MB)이 렌더 재귀로 스택을 넘겨 프로세스를 죽였다.
/// 거부를 단언한다(스택이 넘치면 이 시험이 아니라 프로세스가 죽는다).
#[test]
fn jxl_reference_frame_chain_is_refused_before_it_is_rendered() {
    let file = jxl_chain(10_000);
    assert!(file.len() < 1_500_000);
    let e = err_of(&file);
    assert_eq!(e.kind, ErrorKind::Corrupt);
    assert!(e.detail.contains("too many frames"), "{}", e.detail);
    // 컨테이너로 감싸도 같다.
    let boxed = jxl_container(&[(*b"jxlc", file)]);
    assert!(err_of(&boxed).detail.contains("too many frames"));
    // 한도 바로 위도 거부한다.
    assert!(err_of(&jxl_chain(40)).detail.contains("too many frames"));
}

/// 애니메이션 머리 + 키프레임 `n`개(프레임마다 `flags`).
fn jxl_animation(n: usize, flags: &[u64]) -> Vec<u8> {
    let mut f = jxl_with_fields(1, true);
    for i in 0..n {
        let fl = flags.get(i).copied().unwrap_or(0);
        f.extend(jxl_frame(Fk::Key, fl, JXL_FRAME_DATA));
    }
    f
}

/// 회귀(평가 H1): 프레임이 모두 키프레임인 애니메이션(작은 움짤은 거의 다)은 33개 이상이어도 첫 장으로 열려야 한다.
/// 한도는 첫 키프레임 **앞** 프레임 수에만 걸린다. 위 두 시험의 사슬(키프레임이 뒤)은 여전히 거부된다.
#[test]
fn jxl_animation_with_many_keyframes_opens_as_its_first_frame() {
    for n in [1usize, 32, 33, 40, 100] {
        let f = jxl_animation(n, &[]);
        let img = decode(&f, &opts()).unwrap_or_else(|e| panic!("{n}개: {e:?}"));
        assert_eq!((img.width, img.height), (8, 4), "{n}개");
        assert_eq!(px(&img, 7, 3), [210, 180, 100, 255], "{n}개");
    }
    // 컨테이너·머리 `probe`도 같다.
    let boxed = jxl_container(&[(*b"jxlc", jxl_animation(100, &[]))]);
    assert!(decode(&boxed, &opts()).is_ok());
    assert!(ImageDecoder.probe(&boxed, &lim()).is_ok());
    // 사슬 거부는 그대로다(키프레임이 뒤에 있어 그리기 전에 앞 프레임이 한도를 넘는다).
    assert!(err_of(&jxl_chain(40)).detail.contains("too many frames"));
}

/// 새 검사(첫 키프레임 색인·프레임 머리 읽기)가 잘리거나 변조된 애니메이션·노이즈 파일에서 패닉하지 않는다.
#[test]
fn jxl_animation_and_noise_headers_survive_truncation_and_mutation() {
    for (i, f) in [
        jxl_animation(3, &[]),
        jxl_animation(3, &[0x10]),
        [JXL_IMAGE_HEAD, &jxl_frame(Fk::Orig, 1, JXL_FRAME_DATA)].concat(),
    ]
    .iter()
    .enumerate()
    {
        all_prefixes_never_panic(f);
        mutations_never_panic(f, 0x7000 + i as u64, 300);
    }
}

/// 스플라인 검사는 첫 키프레임까지의 프레임으로 좁힌다(D-147 한계 해소): 나중 프레임의 스플라인은 정지 첫 장을 막지 않는다.
#[test]
fn jxl_spline_in_a_later_frame_does_not_block_the_first_frame() {
    let later = jxl_animation(3, &[0, 0x10, 0x10]);
    assert!(decode(&later, &opts()).is_ok(), "나중 프레임의 스플라인");
    let first = jxl_animation(3, &[0x10]);
    assert_eq!(err_of(&first).kind, ErrorKind::UnsupportedFormat);
}

/// 평가 M3: 노이즈 프레임(프레임 머리 `flags.noise()`)은 합성용 격자를 더 잡아 계수만으로는 예약을 1.19배 넘었다. 예약이 화소당 8 B 늘어난다.
#[test]
fn jxl_noise_frames_reserve_more_scratch_memory() {
    use crate::decode::jxl::scratch_bytes;
    let plain = [JXL_IMAGE_HEAD, &jxl_frame(Fk::Orig, 0, JXL_FRAME_DATA)].concat();
    let noisy = [JXL_IMAGE_HEAD, &jxl_frame(Fk::Orig, 1, JXL_FRAME_DATA)].concat();
    let at = |f: &[u8]| scratch_bytes(f, 1000, 2000, ColorType::Rgb8);
    assert_eq!(at(&noisy), at(&plain) + 8 * 1000 * 2000);
    // 컨테이너로 감싸도 같다.
    let boxed = jxl_container(&[(*b"jxlc", noisy.clone())]);
    assert_eq!(at(&boxed), at(&noisy));
    // 머리가 잘렸거나 첫 프레임이 없으면 노이즈가 없는 것으로 본다(패닉 없이).
    for n in 0..noisy.len() {
        let _ = at(&noisy[..n]);
    }
    assert_eq!(at(&noisy[..JXL_IMAGE_HEAD.len()]), at(&plain));
}

/// 스플라인이 켜진 프레임은 렌더 전에 거부한다(보안 리뷰 H2). 자료를 잘라 프레임을 적재 중으로 두어도(머리만 읽힘) 걸린다.
#[test]
fn jxl_frames_with_splines_are_refused_as_unsupported() {
    let mut f = JXL_IMAGE_HEAD.to_vec();
    f.extend(jxl_frame(Fk::Last, 0x10, &JXL_FRAME_DATA[..10]));
    let e = err_of(&f);
    assert_eq!(e.kind, ErrorKind::UnsupportedFormat, "{}", e.detail);
    // 같은 잘린 파일에서 스플라인 비트만 없으면 그냥 잘림(손상)이다: 위 판정이 스플라인 때문임을 가른다.
    let mut g = JXL_IMAGE_HEAD.to_vec();
    g.extend(jxl_frame(Fk::Last, 0, &JXL_FRAME_DATA[..10]));
    assert_eq!(err_of(&g).kind, ErrorKind::Corrupt);
}

// ---- JXL 컨테이너: 보조 박스를 크레이트에 넘기지 않는다 ---------------------------------------------

fn jxl_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut o = u32::try_from(8 + payload.len())
        .unwrap()
        .to_be_bytes()
        .to_vec();
    o.extend_from_slice(kind);
    o.extend_from_slice(payload);
    o
}

fn jxl_container(boxes: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut f = JXL_RGB_CONTAINER_8X4.split_at(12).0.to_vec(); // 서명 박스
    f.extend(jxl_box(b"ftyp", b"jxl \0\0\0\0jxl "));
    for (k, p) in boxes {
        f.extend(jxl_box(k, p));
    }
    f
}

/// 0만 있는 brotli 스트림(메타블록 하나가 16 MiB를 만든다: 모든 접두 부호가 기호 하나라 기호당 0비트).
fn brotli_zero_bomb(blocks: usize) -> Vec<u8> {
    let mut b = Bw(Vec::new());
    b.put(0, 1); // 창 16
    for _ in 0..blocks {
        let mlen = 1u64 << 24;
        b.put(0, 1); // 마지막 아님
        b.put(2, 2); // 6니블
        b.put(mlen - 1, 24);
        b.put(0, 1); // 압축됨
        b.put(0, 3); // 블록 종류 수 셋 모두 1
        b.put(0, 6); // 접미 규칙·직접 거리 0
        b.put(0, 2); // 리터럴 문맥 모드
        b.put(0, 2); // 나무 수 둘 모두 1
        b.put(1, 2);
        b.put(0, 2);
        b.put(0, 8); // 리터럴: 기호 0 하나
        b.put(1, 2);
        b.put(0, 2);
        b.put(504, 10); // 삽입·복사: 삽입 코드 23 + 복사 코드 0
        b.put(1, 2);
        b.put(0, 2);
        b.put(0, 6); // 거리: 기호 하나
        b.put(mlen - 22_594, 24); // 삽입 길이 = 메타블록 전체
    }
    b.put(1, 1); // 마지막
    b.put(1, 1); // 빈 메타블록
    pack(&b)
}

/// 회귀(평가 H1): `brob`(brotli) 박스를 크레이트가 상한 없이 풀어 모아 585 KB 파일이 4 GiB를 요청했다. 코드스트림 앞·뒤의 3 GiB급 폭탄이 있어도
/// 우리가 박스를 건너뛰어 크레이트는 코드스트림만 본다(전체 파일·머리 64 KiB `probe` 둘 다).
#[test]
fn jxl_container_boxes_other_than_the_codestream_are_never_given_to_the_crate() {
    let cs = JXL_RGB_8X4.to_vec();
    let mut exif = b"Exif".to_vec();
    exif.extend(brotli_zero_bomb(192)); // 풀면 3 GiB
    assert!(exif.len() < 4_000);
    let file = jxl_container(&[
        (*b"brob", exif.clone()),
        (*b"jxlc", cs.clone()),
        (*b"brob", exif.clone()),
        (*b"xml ", vec![0xFF; 100]),
        (*b"abcd", exif),
    ]);
    assert_eq!(
        jxl::codestream_of(&file, &lim()).unwrap().as_ref(),
        cs.as_slice(),
        "크레이트에 가는 것은 코드스트림뿐이다"
    );
    let plain = decode(JXL_RGB_8X4, &opts()).unwrap();
    let img = decode(&file, &opts()).unwrap();
    for (x, y) in [(0, 0), (3, 2), (7, 3)] {
        assert_eq!(px(&img, x, y), px(&plain, x, y));
    }
    let head = &file[..file.len().min(HEADER_PEEK)];
    let info = ImageDecoder.probe(head, &lim()).unwrap();
    assert_eq!((info.width, info.height), (8, 4));
    // 머리를 코드스트림 앞의 폭탄 한가운데서 자르면 코드스트림이 없어 거부한다(폭탄은 풀지 않는다).
    let mut front = b"Exif".to_vec();
    front.extend(brotli_zero_bomb(192));
    let cut = jxl_container(&[(*b"brob", front), (*b"jxlc", cs)]);
    assert!(ImageDecoder.probe(&cut[..300], &lim()).is_err());
}

#[test]
fn jxl_codestream_split_over_jxlp_boxes_is_joined_even_if_the_head_is_split() {
    let cs = JXL_RGB_8X4;
    for step in [1usize, 5, 50, cs.len()] {
        let parts: Vec<([u8; 4], Vec<u8>)> = cs
            .chunks(step)
            .enumerate()
            .map(|(i, c)| {
                let last = (i + 1) * step >= cs.len();
                let idx = u32::try_from(i).unwrap() | if last { 1 << 31 } else { 0 };
                let mut p = idx.to_be_bytes().to_vec();
                p.extend_from_slice(c);
                (*b"jxlp", p)
            })
            .collect();
        let file = jxl_container(&parts);
        let img = decode(&file, &opts()).unwrap_or_else(|e| panic!("jxlp 조각 {step}바이트: {e}"));
        assert_eq!((img.width, img.height), (8, 4));
    }
}

#[test]
fn jxl_container_with_no_codestream_box_or_too_many_boxes_is_corrupt() {
    assert_eq!(
        err_of(&jxl_container(&[(*b"Exif", vec![0; 8])])).kind,
        ErrorKind::Corrupt
    );
    let many: Vec<([u8; 4], Vec<u8>)> = (0..5_000).map(|_| (*b"abcd", Vec::new())).collect();
    assert_eq!(err_of(&jxl_container(&many)).kind, ErrorKind::Corrupt);
}

// ---- JXL 내장 ICC 복원 크기 -----------------------------------------------------------------------

/// 부호화 ICC 스트림(엔트로피 부호화): 기호 0x7F·0xFF 둘만 쓰는 접두 부호 하나. `bytes`가 복원 크기 LEB128·명령 길이·나머지다.
fn jxl_icc_stream(bytes: &[u8]) -> Vec<u8> {
    let mut b = jxl_icc_bits(bytes.len() as u64);
    b.put(0, 1); // LZ77 없음
    b.put(1, 1); // 군집: 단순
    b.put(0, 2); // 군집 번호 0비트
    b.put(1, 1); // 접두 부호
    b.put(15, 4); // 분할 지수 = 알파벳 로그(15)
    b.put(1, 1); // 기호 수 칸: 1 + (1 << 7) + u(7)
    b.put(7, 4);
    b.put(127, 7); // 256기호
    b.put(1, 2); // 단순 부호
    b.put(1, 2); // 기호 둘
    b.put(0x7F, 8);
    b.put(0xFF, 8);
    for &v in bytes {
        b.put(u64::from(v == 0xFF), 1);
    }
    b.finish()
}

/// 회귀(보안 리뷰 M1): 134바이트 ICC가 복원 크기 2^28을 선언하면 `decode_icc`가 256 MiB를 먼저 요청했다(`with_capacity`).
/// 부호화 크기는 한도 안이라 통과하던 입력이다: 복원 크기 선언이 한도를 넘으면 크레이트가 보기 전에 `TooLarge`.
#[test]
fn jxl_icc_that_declares_a_huge_restored_size_is_refused_before_the_crate_reads_it() {
    let mut huge = vec![0xFF, 0xFF, 0xFF, 0x7F, 0x7F]; // 복원 크기 2^28 - 1, 명령 길이 127
    huge.resize(134, 0x7F);
    let e = err_of(&jxl_icc_stream(&huge));
    assert_eq!(e.kind, ErrorKind::TooLarge, "{}", e.detail);
    // 같은 형식의 스트림이 작은 복원 크기를 선언하면 이 검사는 통과시키고(뒤 크레이트가 거부한다: 손상) 과잉 거부하지 않는다.
    let mut small = vec![0x7F, 0x7F];
    small.resize(134, 0x7F);
    assert_eq!(err_of(&jxl_icc_stream(&small)).kind, ErrorKind::Corrupt);
}

// ---- JXL 메모리 한도 오류의 종류 ------------------------------------------------------------------

/// 작은 JXL을 `max_inflight_bytes`만 낮춰 `JxlDecoder::new`(머리)와 `read_image`(프레임 적재·그리기)까지 돌린 결과.
fn jxl_with_tracker_limit(max: u64) -> Result<(), ViewerError> {
    use image::ImageDecoder as _;
    let limits = lim().lower_max_inflight_bytes(max);
    let dec = jxl::JxlWithInput {
        dec: jxl::JxlDecoder::new(JXL_RGB_8X4, &limits)?,
        whole: true,
    };
    let mut buf = vec![0u8; usize::try_from(dec.total_bytes()).unwrap()];
    dec.read_image(&mut buf).map_err(map_image_err)
}

/// 회귀(평가 M2·리뷰 M1): 추적기 한도에 걸린 JXL이 "파일이 손상됨"(`Corrupt`)으로 보였다. 직접 만든 오류가 아니라 **크레이트가 실제로 내는
/// 오류 사슬**(`feed_bytes`·`render_frame`의 `Box<dyn Error>`)을 통과시킨다: 한도를 점점 줄이면 어디선가 크레이트의 추적기가 거절하고, 그 결과는
/// 항상 `OutOfMemory`여야 한다(`jxl-grid`의 `OutOfMemory` 형 분류가 깨지면 `Corrupt`로 바뀐다: 크레이트 판이 갈라질 때 이 시험이 잡는다).
#[test]
fn jxl_tracker_limit_errors_from_the_real_crate_chain_are_out_of_memory() {
    assert!(
        jxl_with_tracker_limit(512 << 20).is_ok(),
        "한도가 넉넉하면 열린다"
    );
    let kinds: Vec<_> = (0..16)
        .map(|k| {
            (
                1u64 << k,
                jxl_with_tracker_limit(1 << k).err().map(|e| e.kind),
            )
        })
        .collect();
    assert!(
        kinds
            .iter()
            .any(|(_, k)| *k == Some(ErrorKind::OutOfMemory)),
        "한도를 줄이면 추적기가 거절해야 한다: {kinds:?}"
    );
    assert!(
        kinds
            .iter()
            .all(|(_, k)| matches!(k, None | Some(ErrorKind::OutOfMemory))),
        "추적기 한도가 손상으로 분류됐다: {kinds:?}"
    );
}

/// 형이 같고 문구가 다른 오류·문구만 같은 오류: 분류는 오류 형으로 하고 문구로 하지 않는다.
#[test]
fn jxl_error_kind_follows_the_type_in_the_source_chain_not_the_text() {
    #[derive(Debug)]
    struct Wrapped(jxl_grid::OutOfMemory);
    impl std::fmt::Display for Wrapped {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "frame failed") // "memory"·"alloc" 같은 낱말이 없다
        }
    }
    impl std::error::Error for Wrapped {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }
    let oom = jxl_grid::AllocTracker::with_limit(10)
        .alloc::<u8>(100)
        .expect_err("한도 밖 요청은 거절된다");
    assert_eq!(jxl::map_err(&Wrapped(oom)).kind, ErrorKind::OutOfMemory);
    let text_only = std::io::Error::other("out of memory: failed to alloc");
    assert_eq!(jxl::map_err(&text_only).kind, ErrorKind::Corrupt);
}

/// `ViewerError`는 `read_image`를 지나도 종류와 상세가 그대로다(접두 겹침·`TooLarge` 상세 소실이 없다, 리뷰 M2).
#[test]
fn a_viewer_error_survives_the_image_error_round_trip_unchanged() {
    for k in [
        ErrorKind::OutOfMemory,
        ErrorKind::TooLarge,
        ErrorKind::UnsupportedFormat,
        ErrorKind::Corrupt,
    ] {
        let e = ViewerError::new(k, "상세 x".to_owned());
        assert_eq!(map_image_err(carry(e.clone())), e);
    }
}

// ---- J2K: COD·COC 선검사 --------------------------------------------------------------------------

use super::testgen_m9b::j2k_siz;

/// COD 세그먼트. `pp`가 있으면 모든 해상도의 정밀 구역 바이트(지수 쌍)를 그 값으로 쓴다.
fn j2k_cod(layers: u16, levels: u8, cb: u8, pp: Option<u8>) -> Vec<u8> {
    let n = usize::from(levels) + 1;
    let mut o = vec![0xFF, 0x52];
    let len = 12 + if pp.is_some() { n } else { 0 };
    o.extend_from_slice(&u16::try_from(len).unwrap().to_be_bytes());
    o.push(u8::from(pp.is_some())); // Scod
    o.push(0); // 진행 순서
    o.extend_from_slice(&layers.to_be_bytes());
    o.push(0); // MCT
    o.extend_from_slice(&[levels, cb, cb, 0, 1]); // 분해 수, 코드블록 지수-2, 스타일, 변환(5-3)
    if let Some(p) = pp {
        o.extend(std::iter::repeat_n(p, n));
    }
    o
}

fn j2k_coc(comp: u8, levels: u8, cb: u8, pp: u8) -> Vec<u8> {
    let n = usize::from(levels) + 1;
    let mut o = vec![0xFF, 0x53];
    o.extend_from_slice(&u16::try_from(9 + n).unwrap().to_be_bytes());
    o.extend_from_slice(&[comp, 1]); // 성분, Scoc(정밀 구역 지정)
    o.extend_from_slice(&[levels, cb, cb, 0, 1]);
    o.extend(std::iter::repeat_n(pp, n));
    o
}

/// SOC·SIZ(한 성분 8비트, 타일 하나)·`main`·QCD·SOT·`tile_head`·SOD·EOC. 타일 자료는 없다(데이터를 읽기 전 거부를 시험한다).
fn j2k_stream(side: u32, main: &[Vec<u8>], tile_head: &[Vec<u8>]) -> Vec<u8> {
    let mut f = j2k_siz(side, side, side, side, &[(7, 1, 1)], 0, 0);
    main.iter().for_each(|m| f.extend_from_slice(m));
    f.extend_from_slice(&[0xFF, 0x5C, 0x00, 0x23, 0x40]); // QCD: 지수 없음, 34 부대역
    f.extend(std::iter::repeat_n(0x48, 32));
    f.extend_from_slice(&[0xFF, 0x90, 0x00, 0x0A, 0, 0, 0, 0, 0, 0, 0, 1]); // SOT: 타일 0, Psot 0
    tile_head.iter().for_each(|t| f.extend_from_slice(t));
    f.extend_from_slice(&[0xFF, 0x93, 0xFF, 0xD9]); // SOD, EOC
    f
}

/// 회귀(보안 리뷰 H1): 정밀 구역 지수 1·코드블록 4x4·계층 32의 4096² 선언(102바이트급 파일)이 수 GiB 구조를 만들어 abort했다.
/// 주 머리·COC·타일 파트 머리 어디에 선언해도 크레이트에 넘기기 전에 거부한다.
#[test]
fn j2k_cod_declarations_that_blow_up_the_structure_are_refused_wherever_they_sit() {
    let benign = j2k_cod(1, 1, 4, None);
    let hostile = j2k_cod(32, 5, 0, Some(0x11)); // 지수 1·1, 코드블록 4x4
    let one_layer = j2k_cod(1, 5, 0, Some(0x11));
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "주 머리 COD 계층 32",
            j2k_stream(4096, std::slice::from_ref(&hostile), &[]),
        ),
        (
            "주 머리 COD 계층 1",
            j2k_stream(4096, std::slice::from_ref(&one_layer), &[]),
        ),
        (
            "COC",
            j2k_stream(4096, &[benign.clone(), j2k_coc(0, 5, 0, 0x11)], &[]),
        ),
        (
            "타일 파트 머리 COD",
            j2k_stream(4096, std::slice::from_ref(&benign), &[hostile]),
        ),
        (
            "타일 파트 머리 COC",
            j2k_stream(
                4096,
                std::slice::from_ref(&benign),
                &[j2k_coc(0, 5, 0, 0x11)],
            ),
        ),
    ];
    for (name, f) in cases {
        assert!(f.len() < 200, "{name}: {}", f.len());
        let e = err_of(&f);
        assert_eq!(e.kind, ErrorKind::TooLarge, "{name}: {}", e.detail);
        assert_eq!(open_kind(&f), ErrorKind::TooLarge, "{name} (probe)");
    }
    // 규격 밖 값(분해 33·계층 33)은 손상.
    for bad in [j2k_cod(1, 33, 4, None), j2k_cod(33, 5, 4, None)] {
        assert_eq!(
            err_of(&j2k_stream(64, &[bad], &[])).kind,
            ErrorKind::Corrupt
        );
    }
}

fn open_kind(bytes: &[u8]) -> ErrorKind {
    ImageDecoder
        .probe(bytes, &lim())
        .expect_err("거부돼야 한다")
        .kind
}

/// 정상 파일은 구조 선검사에 걸리지 않고 예약에 어림이 더해진다(실제 파일은 기존 J2K 시험이 열어 본다).
#[test]
fn j2k_normal_coding_styles_pass_the_structure_check() {
    // 한 변 8192(67 MP 이하)에 기본 정밀 구역·64x64 블록·계층 12, 그리고 256x256 정밀 구역 두 가지.
    for cod in [
        j2k_cod(12, 5, 4, None),
        j2k_cod(1, 5, 4, Some(0x88)),
        j2k_cod(12, 6, 4, Some(0x77)),
    ] {
        let f = j2k_stream(8192, &[cod], &[]);
        jpeg2000_precheck(&f).unwrap_or_else(|e| panic!("정상 스타일이 거부됐다: {}", e.detail));
    }
    // 정상 구조는 예약 증가가 작다(8192² 계층 12에 약 8 MB: 평면 예약 5 GB에 비해 무시할 수준).
    let f = j2k_stream(8192, &[j2k_cod(12, 5, 4, None)], &[]);
    let extra = jpeg2000_scratch(&f, 8192, 8192) - 8192u64 * 8192 * 10;
    assert!(extra < 16 << 20, "{extra}");
}

fn jpeg2000_precheck(f: &[u8]) -> Result<(), ViewerError> {
    super::j2k::precheck(f, &lim())
}

fn jpeg2000_scratch(f: &[u8], w: u32, h: u32) -> u64 {
    super::j2k::scratch_bytes(f, w, h)
}

// ---- JXR: 머리가 선언한 타일 수 --------------------------------------------------------------------

/// 회귀(보안 리뷰 M3): 머리 파서(`JxrView::parse`)는 한도를 받지 못하고 타일 열·행(각 12비트)으로 색인 `Vec` 용량을 잡는다(최대 4096x4096 타일).
/// 머리 앞부분(서명 + 비트 필드)을 우리가 읽어 타일 수가 한도(16,384)를 넘으면 크레이트에 넘기기 전에 거부한다.
#[cfg(feature = "jxr")]
#[test]
fn jxr_header_declaring_a_huge_tile_grid_is_refused_before_the_header_parser() {
    use jxr::{ChannelLayout, EncodeRequest, PixelFormat, SourceImage, SourceSamples};
    let samples = vec![100u8; 8 * 8 * 3];
    let img = SourceImage::new(
        8,
        8,
        PixelFormat::U8(ChannelLayout::Rgb),
        SourceSamples::U8(&samples),
    )
    .unwrap();
    let good = jxr::encode(&img, &EncodeRequest::lossless()).unwrap();
    let at = good.windows(8).position(|w| w == b"WMPHOTO\0").unwrap() + 8;
    let flags = &good[at..at + 4];
    // 맨 코드스트림: 서명 + 플래그(타일 켬·짧은 머리) + 크기(16비트 둘) + 타일 열·행(각 12비트) 4095.
    let mut hostile = b"WMPHOTO\0".to_vec();
    hostile.extend_from_slice(&[flags[0], flags[1] | 0x80, flags[2] | 0x80, flags[3]]);
    hostile.extend_from_slice(&[0x1F, 0xFF, 0x1F, 0xFF]); // 8192 x 8192
    hostile.extend_from_slice(&[0xFF, 0xFF, 0xFF]); // 4096 x 4096 타일
    hostile.extend_from_slice(&[0; 64]);
    let e = err_of(&hostile);
    assert_eq!(e.kind, ErrorKind::TooLarge, "{}", e.detail);
    assert_eq!(open_kind(&hostile), ErrorKind::TooLarge);
    // 컨테이너(IFD의 IMAGE_OFFSET)가 가리키는 머리도 같은 길로 읽는다.
    let mut boxed = good[..at - 8].to_vec();
    boxed.extend_from_slice(&hostile);
    boxed.extend_from_slice(&good[at - 8 + 8 + 4..]);
    assert_eq!(err_of(&boxed).kind, ErrorKind::TooLarge);
    // 타일이 없거나 한도 안이면 지나간다(정상 파일).
    assert!(decode(&good, &opts()).is_ok());
}

// ---- JXR 반정밀(half)·회색 부동소수(평가 M2, D-141 정정) --------------------------------------------

#[cfg(feature = "jxr")]
mod jxr_float {
    use super::*;
    use crate::tonemap::{DEFAULT_EXPOSURE, alpha8, to_srgb8};
    use jxr::{ChannelLayout, EncodeRequest, PixelFormat, SourceImage, SourceSamples};

    /// IEEE binary16 비트(1.0 = 0x3C00, 0.5 = 0x3800, 2.0 = 0x4000, 0.25 = 0x3400, 4.0 = 0x4400).
    const HALVES: [(u16, f32); 5] = [
        (0x3400, 0.25),
        (0x3800, 0.5),
        (0x3C00, 1.0),
        (0x4000, 2.0),
        (0x4400, 4.0),
    ];

    fn encode_half(w: u32, h: u32, layout: ChannelLayout, bits: &[u16]) -> Vec<u8> {
        let img =
            SourceImage::new(w, h, PixelFormat::F16(layout), SourceSamples::F16(bits)).unwrap();
        jxr::encode(&img, &EncodeRequest::lossless()).unwrap()
    }

    fn encode_f32(w: u32, h: u32, layout: ChannelLayout, v: &[f32]) -> Vec<u8> {
        let img = SourceImage::new(w, h, PixelFormat::F32(layout), SourceSamples::F32(v)).unwrap();
        jxr::encode(&img, &EncodeRequest::lossless()).unwrap()
    }

    fn t(v: f32) -> u8 {
        to_srgb8(v, DEFAULT_EXPOSURE)
    }

    /// 화소 i의 표본 값(채널마다 다른 값이 되게 돌려 쓴다).
    fn pick(i: usize) -> (u16, f32) {
        HALVES[i % HALVES.len()]
    }

    #[test]
    fn half_to_f32_is_ieee_binary16() {
        use crate::decode::jxr_dec::half_to_f32;
        for (bits, v) in HALVES {
            assert_eq!(half_to_f32(bits), v, "{bits:#06x}");
            assert_eq!(half_to_f32(bits | 0x8000), -v);
        }
        assert_eq!(half_to_f32(0), 0.0);
        assert_eq!(half_to_f32(0x7BFF), 65_504.0); // 최대 유한 값
        assert_eq!(half_to_f32(0x0400), 2f32.powi(-14)); // 최소 정규 값
        assert_eq!(half_to_f32(0x0001), 2f32.powi(-24)); // 최소 비정규 값
        assert_eq!(half_to_f32(0x03FF), 1023.0 * 2f32.powi(-24));
        assert_eq!(half_to_f32(0x7C00), f32::INFINITY);
        assert_eq!(half_to_f32(0xFC00), f32::NEG_INFINITY);
        assert!(half_to_f32(0x7E00).is_nan());
        // 모든 비트 패턴에서 패닉 없이 단조(음이 아닌 유한 값 범위).
        let mut prev = -1.0f32;
        for b in 0..0x7C00u16 {
            let v = half_to_f32(b);
            assert!(v > prev, "{b:#06x}");
            prev = v;
        }
    }

    #[test]
    fn half_rgb_rgba_and_gray_decode_through_the_tone_mapper() {
        let (w, h) = (16u32, 16u32);
        // RGB
        let rgb: Vec<u16> = (0..(w * h * 3) as usize).map(|i| pick(i).0).collect();
        let img = dec(&encode_half(w, h, ChannelLayout::Rgb, &rgb));
        assert_eq!((img.width, img.height), (w, h));
        // 화소 (1, 0)의 표본은 i = 3, 4, 5.
        let p = px(&img, 1, 0);
        assert_eq!(p, [t(pick(3).1), t(pick(4).1), t(pick(5).1), 255]);
        // RGBA(알파는 직선 값 그대로)
        let rgba: Vec<u16> = (0..(w * h * 4) as usize).map(|i| pick(i).0).collect();
        let img = dec(&encode_half(w, h, ChannelLayout::Rgba, &rgba));
        let p = px(&img, 1, 0); // 표본 4..8
        assert_eq!(
            p,
            [t(pick(4).1), t(pick(5).1), t(pick(6).1), alpha8(pick(7).1)]
        );
        // 회색: R = G = B
        let gray: Vec<u16> = (0..(w * h) as usize).map(|i| pick(i).0).collect();
        let img = dec(&encode_half(w, h, ChannelLayout::Luma, &gray));
        let g = t(pick(1).1);
        assert_eq!(px(&img, 1, 0), [g, g, g, 255]);
        // 1.0을 넘는 값(HDR)도 잘리지 않는다: 4.0이 1.0과 다르게 톤 매핑된다.
        let hi = t(4.0);
        assert_eq!(px(&img, 4, 0), [hi, hi, hi, 255]);
        assert_ne!(t(4.0), t(1.0));
    }

    #[test]
    fn gray_float32_expands_to_rgb_and_keeps_values_above_one() {
        let (w, h) = (16u32, 16u32);
        let gray: Vec<f32> = (0..(w * h) as usize).map(|i| pick(i).1).collect();
        let img = dec(&encode_f32(w, h, ChannelLayout::Luma, &gray));
        for (x, i) in [(0u32, 0usize), (2, 2), (4, 4), (7, 2)] {
            let g = t(pick(i).1);
            assert_eq!(px(&img, x, 0), [g, g, g, 255], "x = {x}");
        }
    }

    /// 인코더가 회색+알파 부동소수를 못 만들어서(`Unsupported`) 복제 함수를 직접 시험한다.
    #[test]
    fn gray_alpha_float_is_replicated_with_alpha_last() {
        use crate::decode::jxr_dec::store_f32;
        let f = |v: f32| v.to_ne_bytes();
        let mut out = vec![0u8; 2 * 4 * 4];
        store_f32([0.5f32, 0.25, 2.0, 1.0].into_iter(), true, true, &mut out);
        let want: Vec<u8> = [0.5f32, 0.5, 0.5, 0.25, 2.0, 2.0, 2.0, 1.0]
            .into_iter()
            .flat_map(f)
            .collect();
        assert_eq!(out, want);
        // 알파 없는 회색은 한 표본이 세 칸. 입력이 모자라도(잘린 임시 버퍼) 패닉 없이 끝난다.
        let mut out = vec![0u8; 2 * 3 * 4];
        store_f32([0.5f32].into_iter(), true, false, &mut out);
        assert_eq!(
            &out[..12],
            &[0.5f32, 0.5, 0.5]
                .into_iter()
                .flat_map(f)
                .collect::<Vec<u8>>()[..]
        );
        assert!(out[12..].iter().all(|&b| b == 0));
        // 색 이미지는 그대로 옮긴다.
        let mut out = vec![0u8; 3 * 4];
        store_f32([1.0f32, 2.0, 3.0].into_iter(), false, false, &mut out);
        assert_eq!(
            out,
            [1.0f32, 2.0, 3.0]
                .into_iter()
                .flat_map(f)
                .collect::<Vec<u8>>()
        );
    }

    #[test]
    fn half_infinity_nan_and_subnormals_never_panic() {
        let bits = [
            0x7C00u16, 0xFC00, 0x7E00, 0xFFFF, 0x0001, 0x8001, 0x03FF, 0x0000,
        ];
        let rgb: Vec<u16> = (0..16 * 16 * 3).map(|i| bits[i % bits.len()]).collect();
        let img = dec(&encode_half(16, 16, ChannelLayout::Rgb, &rgb));
        assert_eq!((img.width, img.height), (16, 16));
    }

    #[test]
    fn half_files_reserve_a_typed_buffer_like_other_float_output() {
        let bits: Vec<u16> = (0..16 * 16 * 3).map(|i| pick(i).0).collect();
        let f = encode_half(16, 16, ChannelLayout::Rgb, &bits);
        let info = ImageDecoder.probe(&f, &lim()).unwrap();
        assert!(info.float, "반정밀은 부동소수 경로(톤 매핑)");
        let gray: Vec<f32> = vec![1.0; 16 * 16];
        let info = ImageDecoder
            .probe(&encode_f32(16, 16, ChannelLayout::Luma, &gray), &lim())
            .unwrap();
        assert!(info.float, "회색 부동소수도 부동소수 경로");
    }
}
