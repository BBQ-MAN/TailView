//! 프로토콜 시험(T4 단위): 요청·응답의 왕복과 적대적 응답. 응답은 우리 인코더와 따로 손으로 짠다(인코더 버그가 시험을 같이 속이지 않게).

use super::Isolated;
use super::protocol::{
    Expect, ReadErr, Request, read_request, read_response, write_failure, write_image,
};
use crate::decode::Format;
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::orientation::Orientation;
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat, Transfer};
use std::io::Read;

/// 손으로 짠 성공 응답.
struct Wire {
    size: (u32, u32),
    source: (u32, u32),
    level: u8,
    orient: u8,
    transfer: u8,
    channels: u8,
    icc: Vec<u8>,
    icc_len: u32,
    pixel_len: u64,
    pixels: Vec<u8>,
    tail: Vec<u8>,
}

impl Wire {
    fn good() -> Self {
        Self {
            size: (2, 3),
            source: (20, 30),
            level: 0,
            orient: 6,
            transfer: 0,
            channels: 4,
            icc: vec![9, 8, 7],
            icc_len: 3,
            pixel_len: 24,
            pixels: (0..24).collect(),
            tail: Vec::new(),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut v = b"TVR1".to_vec();
        v.push(0);
        for n in [self.size.0, self.size.1, self.source.0, self.source.1] {
            v.extend(n.to_le_bytes());
        }
        v.extend([self.level, self.orient, self.transfer, self.channels]);
        v.extend(self.icc_len.to_le_bytes());
        v.extend(self.pixel_len.to_le_bytes());
        v.extend(&self.icc);
        v.extend(&self.pixels);
        v.extend(&self.tail);
        v
    }
}

fn parse_with(bytes: &[u8], limits: &Limits, level: Level) -> Result<Isolated, ViewerError> {
    match read_response(&mut &*bytes, limits, level, None) {
        Ok(r) => r,
        Err(e) => Err(e.into_error()),
    }
}

fn parse(bytes: &[u8]) -> Result<Isolated, ViewerError> {
    parse_with(bytes, &Limits::default(), Level::Screen)
}

fn internal(r: Result<Isolated, ViewerError>) -> String {
    let e = r.expect_err("must be rejected");
    assert_eq!(e.kind, ErrorKind::Internal, "{e}");
    e.detail
}

/// 한 변 크기를 바꾸고 픽셀 길이를 맞춘 응답.
fn sized(w: u32, h: u32) -> Wire {
    let n = u64::from(w) * u64::from(h) * 4;
    Wire {
        size: (w, h),
        pixel_len: n,
        pixels: vec![7; usize::try_from(n).unwrap_or(0)],
        ..Wire::good()
    }
}

#[test]
fn a_well_formed_response_round_trips() {
    let got = parse(&Wire::good().bytes()).expect("valid response");
    let img = got.image;
    assert_eq!((img.width, img.height), (2, 3));
    assert_eq!((img.source_width, img.source_height), (20, 30));
    assert_eq!(img.orientation, Orientation::from_exif(6));
    assert_eq!(img.level, Level::Screen);
    assert_eq!(img.color.transfer, Transfer::Srgb);
    assert_eq!(img.color.icc.as_deref(), Some(&[9u8, 8, 7][..]));
    assert_eq!(got.channels, 4);
    let px = img.still().expect("still");
    assert_eq!(px.format, PixelFormat::Rgba8);
    assert_eq!(px.bytes, (0..24).collect::<Vec<u8>>());
}

#[test]
fn an_empty_icc_means_no_profile() {
    let w = Wire {
        icc: vec![],
        icc_len: 0,
        ..Wire::good()
    };
    assert_eq!(parse(&w.bytes()).expect("valid").image.color.icc, None);
}

#[test]
fn encoder_and_parser_agree() {
    let img = DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: 2,
            height: 1,
            bytes: vec![1, 2, 3, 4, 5, 6, 7, 8],
        }),
        width: 2,
        height: 1,
        source_width: 40,
        source_height: 20,
        color: ColorInfo {
            icc: Some(vec![1, 2, 3, 4].into()),
            transfer: Transfer::Pq,
            gain_map: false,
            display_space: false,
        },
        orientation: Orientation::from_exif(3),
        level: Level::Full,
    };
    let mut out = Vec::new();
    write_image(&mut out, &img, 3).expect("write");
    let got = parse_with(&out, &Limits::default(), Level::Full).expect("parse");
    assert_eq!(got.image, img);
    assert_eq!(got.channels, 3);
}

#[test]
fn the_encoder_refuses_what_is_not_a_still_rgba8() {
    let mut img = DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba16,
            width: 1,
            height: 1,
            bytes: vec![0; 8],
        }),
        width: 1,
        height: 1,
        source_width: 1,
        source_height: 1,
        color: ColorInfo::default(),
        orientation: Orientation::Normal,
        level: Level::Screen,
    };
    let e = write_image(&mut Vec::new(), &img, 4).expect_err("rgba16");
    assert_eq!(e.kind, ErrorKind::Internal);
    img.frames = Frames::Still(PixelBuffer {
        format: PixelFormat::Rgba8,
        width: 1,
        height: 1,
        bytes: vec![0; 4],
    });
    assert!(write_image(&mut Vec::new(), &img, 0).is_err(), "channels 0");
    assert!(write_image(&mut Vec::new(), &img, 5).is_err(), "channels 5");
}

#[test]
fn a_giant_claim_is_rejected_before_anything_is_read_or_allocated() {
    // 머리만 준다: 본문을 읽으려 하면 `Eof`가 나온다. `Bad`면 상한 비교에서 먼저 걸렸다는 뜻이다.
    for (w, h, len) in [
        (u32::MAX, u32::MAX, u64::MAX),
        // w×h×4가 u64를 넘는다: 곱셈이 되감겨 맞아 보이면 안 된다.
        (u32::MAX, u32::MAX, u64::MAX / 2),
        (65_535, 65_535, 65_535u64 * 65_535 * 4),
        (16_384, 16_384, 16_384u64 * 16_384 * 4),
        (2, 2, u64::MAX),
        (1, 1, 1 << 40),
    ] {
        let head = Wire {
            size: (w, h),
            pixel_len: len,
            pixels: vec![],
            icc: vec![],
            icc_len: 0,
            ..Wire::good()
        };
        let r = read_response(
            &mut head.bytes().as_slice(),
            &Limits::default(),
            Level::Screen,
            None,
        );
        assert!(matches!(r, Err(ReadErr::Bad(_))), "{w}x{h} len {len}");
    }
}

#[test]
fn the_buffer_cap_depends_on_the_level_and_the_limits() {
    // 8192x8192 RGBA = 256 MiB: Screen 상한(max_buffer_bytes 기본 256 MiB)에는 들고, 한 바이트 모자란 상한에는 못 든다.
    let n = 8192u64 * 8192 * 4;
    let head = |level: u8| Wire {
        size: (8192, 8192),
        pixel_len: n,
        pixels: vec![],
        level,
        icc: vec![],
        icc_len: 0,
        ..Wire::good()
    };
    let tight = Limits::default().lower_max_buffer_bytes(n - 1);
    let r = read_response(&mut head(0).bytes().as_slice(), &tight, Level::Screen, None);
    assert!(matches!(r, Err(ReadErr::Bad(_))), "Screen over cap");
    // 같은 크기라도 Full은 max_full_bytes(기본 512 MiB)를 본다: 상한 비교를 통과하고 본문이 없어서 Eof.
    let r = read_response(&mut head(1).bytes().as_slice(), &tight, Level::Full, None);
    assert!(matches!(r, Err(ReadErr::Eof)), "Full is under its own cap");
    let tight_full = tight.lower_max_full_bytes(n - 1);
    let r = read_response(
        &mut head(1).bytes().as_slice(),
        &tight_full,
        Level::Full,
        None,
    );
    assert!(matches!(r, Err(ReadErr::Bad(_))), "Full over cap");
}

#[test]
fn lengths_must_match_dimensions() {
    for len in [0, 23, 25, 8, 1 << 32] {
        let w = Wire {
            pixel_len: len,
            ..Wire::good()
        };
        internal(parse(&w.bytes()));
    }
}

#[test]
fn zero_or_over_limit_dimensions_are_rejected() {
    internal(parse(&sized(0, 3).bytes()));
    internal(parse(&sized(3, 0).bytes()));
    let l = Limits::default().lower_max_side(4);
    internal(parse_with(&sized(5, 1).bytes(), &l, Level::Screen));
    let l = Limits::default().lower_max_pixels(5);
    internal(parse_with(&sized(3, 2).bytes(), &l, Level::Screen));
    let zero_source = Wire {
        source: (0, 5),
        ..Wire::good()
    };
    internal(parse(&zero_source.bytes()));
    // 원본 크기도 부모의 한 변 한도 밖이면 위반(보기 배치에 쓰이는 값이라 자식이 부풀리지 못하게).
    let l = Limits::default().lower_max_side(25);
    internal(parse_with(&Wire::good().bytes(), &l, Level::Screen));
    let huge = Wire {
        source: (u32::MAX, 5),
        ..Wire::good()
    };
    internal(parse(&huge.bytes()));
}

#[test]
fn enumerations_out_of_range_are_rejected() {
    for (name, w) in [
        (
            "level 2",
            Wire {
                level: 2,
                ..Wire::good()
            },
        ),
        (
            "orientation 0",
            Wire {
                orient: 0,
                ..Wire::good()
            },
        ),
        (
            "orientation 9",
            Wire {
                orient: 9,
                ..Wire::good()
            },
        ),
        (
            "transfer 4",
            Wire {
                transfer: 4,
                ..Wire::good()
            },
        ),
        (
            "channels 0",
            Wire {
                channels: 0,
                ..Wire::good()
            },
        ),
        (
            "channels 5",
            Wire {
                channels: 5,
                ..Wire::good()
            },
        ),
    ] {
        let d = internal(parse(&w.bytes()));
        assert!(d.contains("protocol"), "{name}: {d}");
    }
}

#[test]
fn a_full_level_answer_to_a_screen_request_is_rejected() {
    let w = Wire {
        level: 1,
        ..Wire::good()
    };
    internal(parse_with(&w.bytes(), &Limits::default(), Level::Screen));
    assert!(parse_with(&w.bytes(), &Limits::default(), Level::Full).is_ok());
}

#[test]
fn icc_over_the_limit_is_rejected_without_reading_it() {
    let w = Wire {
        icc: vec![],
        icc_len: u32::MAX,
        ..Wire::good()
    };
    let r = read_response(
        &mut w.bytes().as_slice(),
        &Limits::default(),
        Level::Screen,
        None,
    );
    assert!(matches!(r, Err(ReadErr::Bad(_))));
    let l = Limits::default().lower_max_icc_bytes(2);
    internal(parse_with(&Wire::good().bytes(), &l, Level::Screen));
}

#[test]
fn trailing_bytes_are_rejected() {
    let w = Wire {
        tail: vec![0],
        ..Wire::good()
    };
    let d = internal(parse(&w.bytes()));
    assert!(d.contains("trailing"), "{d}");
}

#[test]
fn every_truncation_is_rejected() {
    let full = Wire::good().bytes();
    for cut in 0..full.len() {
        let part = full.get(..cut).unwrap_or_default();
        let r = read_response(&mut &*part, &Limits::default(), Level::Screen, None);
        assert!(r.is_err(), "prefix of {cut} bytes was accepted");
    }
    assert!(parse(&full).is_ok());
    // 잘림은 `Eof`(자식이 죽었는지는 종료 상태가 가린다), 내용 위반은 `Bad`.
    let r = read_response(
        &mut full.get(..10).unwrap_or_default(),
        &Limits::default(),
        Level::Screen,
        None,
    );
    assert!(matches!(r, Err(ReadErr::Eof)));
}

#[test]
fn wrong_magic_version_or_status_is_rejected() {
    for (i, b) in [(0usize, b'X'), (3, b'2'), (4, 2), (4, 255)] {
        let mut v = Wire::good().bytes();
        if let Some(slot) = v.get_mut(i) {
            *slot = b;
        }
        internal(parse(&v));
    }
    internal(parse(b""));
    internal(parse(b"TVW1\0"));
}

fn failure(kind: u8, len: u16, detail: &[u8]) -> Vec<u8> {
    let mut v = b"TVR1".to_vec();
    v.push(1);
    v.push(kind);
    v.extend(len.to_le_bytes());
    v.extend(detail);
    v
}

#[test]
fn a_failure_response_carries_kind_and_detail() {
    let r = parse(&failure(7, 5, b"hello"));
    let e = r.expect_err("failure");
    assert_eq!(e.kind, ErrorKind::Corrupt);
    assert_eq!(e.detail, "hello");
}

#[test]
fn failure_kinds_round_trip_through_the_encoder() {
    for kind in [
        ErrorKind::Corrupt,
        ErrorKind::TooLarge,
        ErrorKind::OutOfMemory,
        ErrorKind::UnsupportedFormat,
        ErrorKind::Timeout,
        ErrorKind::Internal,
        ErrorKind::FeatureOff,
    ] {
        let mut out = Vec::new();
        write_failure(&mut out, &ViewerError::new(kind, "x")).expect("write");
        assert_eq!(parse(&out).expect_err("failure").kind, kind);
    }
}

#[test]
fn unknown_kinds_and_kinds_the_child_may_not_claim_become_internal() {
    // 번호 범위 밖, 그리고 부모만 낼 수 있는 `Cancelled`·`Busy`(자식이 말하면 서비스가 같은 일을 끝없이 되풀이한다).
    for kind in [200u8, 255] {
        assert_eq!(
            parse(&failure(kind, 1, b"x")).expect_err("f").kind,
            ErrorKind::Internal
        );
    }
    for kind in [ErrorKind::Cancelled, ErrorKind::Busy] {
        let mut out = Vec::new();
        write_failure(&mut out, &ViewerError::new(kind, "x")).expect("write");
        assert_eq!(
            parse(&out).expect_err("f").kind,
            ErrorKind::Internal,
            "{kind:?}"
        );
    }
}

#[test]
fn failure_details_are_bounded_and_utf8() {
    let long = "가".repeat(300);
    let mut out = Vec::new();
    write_failure(&mut out, &ViewerError::new(ErrorKind::Corrupt, long)).expect("write");
    let e = parse(&out).expect_err("failure");
    assert!(
        e.detail.len() <= 200 && !e.detail.is_empty(),
        "{}",
        e.detail.len()
    );
    assert!(
        e.detail.chars().all(|c| c == '가'),
        "cut on a char boundary"
    );
    // 상한 밖 길이 주장은 위반, UTF-8이 아닌 상세는 버린다.
    internal(parse(&failure(7, 201, &[b'a'; 201])));
    assert_eq!(
        parse(&failure(7, 2, &[0xFF, 0xFE])).expect_err("f").detail,
        ""
    );
    // 상세 뒤 남는 바이트도 위반.
    let mut v = failure(7, 1, b"a");
    v.push(0);
    internal(parse(&v));
}

fn request() -> Request {
    Request {
        format: Format::Avif,
        level: Level::Full,
        screen_max_side: 4096,
        limits: Limits::default()
            .lower_max_side(1000)
            .lower_max_pixels(5000)
            .lower_max_buffer_bytes(6000)
            .lower_max_full_bytes(7000)
            .lower_max_inflight_bytes(8000)
            .lower_max_icc_bytes(9000),
        input_len: 12,
    }
}

#[test]
fn a_request_round_trips() {
    let bytes = request().to_bytes();
    let got = read_request(&mut bytes.as_slice()).expect("request");
    assert_eq!(got.format, Format::Avif);
    assert_eq!(got.level, Level::Full);
    assert_eq!(got.screen_max_side, 4096);
    assert_eq!(got.limits, request().limits);
    assert_eq!(got.input_len, 12);
    let svg = Request {
        format: Format::Svg,
        level: Level::Screen,
        ..request()
    };
    let got = read_request(&mut svg.to_bytes().as_slice()).expect("request");
    assert_eq!((got.format, got.level), (Format::Svg, Level::Screen));
}

#[test]
fn hostile_requests_are_rejected() {
    let good = request().to_bytes();
    // (위치, 값): 마법·버전·형식·수준.
    for (i, b) in [(0usize, b'Z'), (4, 9), (6, 0), (6, 3), (7, 2)] {
        let mut v = good.clone();
        if let Some(slot) = v.get_mut(i) {
            *slot = b;
        }
        assert!(read_request(&mut v.as_slice()).is_err(), "byte {i} = {b}");
    }
    for cut in 0..good.len() {
        assert!(
            read_request(&mut good.get(..cut).unwrap_or_default()).is_err(),
            "cut {cut}"
        );
    }
    // 입력 길이가 입력 상한(1 GiB)을 넘는다.
    let big = Request {
        input_len: (1 << 30) + 1,
        ..request()
    };
    assert!(read_request(&mut big.to_bytes().as_slice()).is_err());
    let max = Request {
        input_len: u64::MAX,
        ..request()
    };
    assert!(read_request(&mut max.to_bytes().as_slice()).is_err());
}

#[test]
fn a_request_cannot_raise_the_default_limits() {
    // 한도는 낮추기만 한다: 기본보다 큰 값을 보내도 기본에 막힌다.
    let mut v = request().to_bytes();
    let mut limits = Vec::new();
    for _ in 0..6 {
        limits.extend(u64::MAX.to_le_bytes());
    }
    // 머리: 마법 4 + 버전 2 + 형식 1 + 수준 1 + screen 4 = 12 바이트 뒤가 한도 6개.
    v.splice(12..60, limits);
    let got = read_request(&mut v.as_slice()).expect("request");
    assert_eq!(got.limits, Limits::default());
}

/// 읽기 횟수를 세는 리더: 상한 검사 전에 본문을 읽지 않았음을 본다.
struct Counting<'a>(&'a [u8], usize);

impl Read for Counting<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(buf)?;
        self.1 += n;
        Ok(n)
    }
}

#[test]
fn a_rejected_header_consumes_no_more_than_the_header() {
    let head = Wire {
        size: (u32::MAX, u32::MAX),
        pixel_len: u64::MAX,
        pixels: vec![0; 4096],
        ..Wire::good()
    };
    let bytes = head.bytes();
    let mut r = Counting(&bytes, 0);
    let out = read_response(&mut r, &Limits::default(), Level::Screen, None);
    assert!(matches!(out, Err(ReadErr::Bad(_))));
    assert_eq!(r.1, 5 + 32, "only the fixed header was read");
}

// ---------------------------------------------------------------- L2: 응답은 부모의 계획 안이어야 한다

fn within(width: u32, height: u32, bytes: u64) -> Option<Expect> {
    Some(Expect {
        width,
        height,
        bytes,
    })
}

#[test]
fn an_answer_larger_than_the_plan_is_rejected_before_its_pixels_are_read() {
    // `Wire::good()`는 2x3·24 B. 계획이 한 변·바이트 하나라도 모자라면 머리(37 B)만 읽고 거절한다.
    for plan in [within(1, 3, 24), within(2, 2, 24), within(2, 3, 23)] {
        let bytes = Wire::good().bytes();
        let mut r = Counting(&bytes, 0);
        let out = read_response(&mut r, &Limits::default(), Level::Screen, plan);
        assert!(matches!(out, Err(ReadErr::Bad(_))), "{plan:?}");
        assert_eq!(r.1, 5 + 32, "{plan:?}: only the fixed header was read");
    }
    let bytes = Wire::good().bytes();
    let out = read_response(
        &mut bytes.as_slice(),
        &Limits::default(),
        Level::Screen,
        within(2, 3, 23),
    );
    let Err(e) = out else {
        panic!("must be rejected")
    };
    assert!(e.into_error().detail.contains("plan"), "names the plan");
}

#[test]
fn an_answer_inside_the_plan_passes() {
    // 같거나 작은 결과는 통과(SVG는 부모의 머리만 본 계획이 위 상한이다), 계획이 없으면 한도만 본다.
    for plan in [within(2, 3, 24), within(100, 100, 40_000), None] {
        let bytes = Wire::good().bytes();
        let out = read_response(
            &mut bytes.as_slice(),
            &Limits::default(),
            Level::Screen,
            plan,
        );
        assert!(matches!(out, Ok(Ok(_))), "{plan:?}");
    }
}

// ---------------------------------------------------------------- L3: 오류 종류 허용 목록·상세 정화

#[test]
fn only_the_kinds_a_decoder_can_honestly_report_pass_through() {
    // 허용 목록 밖은 모두 `Internal`: 자식이 "파일 없음"·"권한 없음" 같은 거짓 안내를 띄우지 못한다.
    for kind in [
        ErrorKind::NotFound,
        ErrorKind::PermissionDenied,
        ErrorKind::NotRegularFile,
        ErrorKind::FileTooLarge,
        ErrorKind::BadPath,
        ErrorKind::Io,
        ErrorKind::UnsupportedArchive,
        ErrorKind::EncryptedArchive,
        ErrorKind::TooManyEntries,
        ErrorKind::NestedTooDeep,
        ErrorKind::ArchiveBomb,
        ErrorKind::DiskFull,
        ErrorKind::AlreadyExists,
        ErrorKind::BadName,
        ErrorKind::SameFile,
        ErrorKind::SourceChanged,
        ErrorKind::NoTrash,
    ] {
        let mut out = Vec::new();
        write_failure(&mut out, &ViewerError::new(kind, "x")).expect("write");
        assert_eq!(
            parse(&out).expect_err("f").kind,
            ErrorKind::Internal,
            "{kind:?} must not pass"
        );
    }
}

#[test]
fn control_and_bidirectional_characters_are_stripped_from_a_childs_detail() {
    // 제어 문자(이스케이프 시퀀스·줄바꿈)와 방향 바꿈 문자(U+202E 등)는 배너에서 글을 뒤집거나 꾸밀 수 있다.
    let nasty = "ab\u{1b}[0mc\u{202E}d\ne\u{2066}f\u{200F}g\u{7f}h\u{85}i";
    let e = parse(&failure(
        7,
        u16::try_from(nasty.len()).expect("short"),
        nasty.as_bytes(),
    ))
    .expect_err("f");
    assert_eq!(e.detail, "ab[0mcdefghi");
    // 평범한 한글·기호·공백은 그대로.
    let fine = "SVG 오류: 가나다 (x=1, y=2)";
    let e = parse(&failure(
        7,
        u16::try_from(fine.len()).expect("short"),
        fine.as_bytes(),
    ))
    .expect_err("f");
    assert_eq!(e.detail, fine);
}
