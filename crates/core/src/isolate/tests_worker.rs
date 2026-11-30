//! 자식 본체(`serve`)를 같은 프로세스에서 시험한다(Cursor 입출력). 프로세스 경계가 필요한 시험은 `tests/isolate.rs`.

use super::Isolated;
use super::protocol::{ReadErr, Request, read_response};
use super::worker::serve;
use crate::decode::Format;
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::pixels::Level;
use std::io::{self, Cursor, Write};

fn request(format: Format, level: Level, input: &[u8]) -> Vec<u8> {
    let mut v = Request {
        format,
        level,
        screen_max_side: 64,
        limits: Limits::default(),
        input_len: input.len() as u64,
    }
    .to_bytes();
    v.extend(input);
    v
}

/// 요청 바이트로 `serve`를 돌려 (종료 코드, 응답)을 얻는다.
fn serve_bytes(req: &[u8]) -> (i32, Result<Isolated, ViewerError>) {
    let mut out = Vec::new();
    let code = serve(Cursor::new(req.to_vec()), &mut out);
    let r = match read_response(&mut out.as_slice(), &Limits::default(), Level::Full, None) {
        Ok(r) => r,
        Err(ReadErr::Eof) => Err(ViewerError::new(ErrorKind::Internal, "no response")),
        Err(ReadErr::Bad(w)) => Err(ViewerError::new(ErrorKind::Internal, w)),
    };
    (code, r)
}

#[test]
fn garbage_input_comes_back_as_a_failure_response_with_exit_code_zero() {
    for format in [Format::Svg, Format::Avif] {
        let (code, r) = serve_bytes(&request(format, Level::Screen, b"definitely not an image"));
        assert_eq!(code, 0, "an answered failure is a normal exit");
        let e = r.expect_err("garbage");
        assert_ne!(e.kind, ErrorKind::Cancelled);
    }
}

#[test]
fn a_hostile_request_is_answered_not_crashed() {
    // 마법 틀림·빈 입력·길이만 큰 머리: 응답(실패)을 쓰고 정상 종료한다. 입력을 길이만큼 미리 잡지 않는다.
    for bytes in [
        b"".to_vec(),
        b"TVW1".to_vec(),
        b"GET / HTTP/1.1\r\n\r\n".to_vec(),
        vec![0xFF; 200],
    ] {
        let (code, r) = serve_bytes(&bytes);
        assert_eq!(code, 0);
        assert_eq!(r.expect_err("bad request").kind, ErrorKind::Internal);
    }
    let mut v = Request {
        format: Format::Svg,
        level: Level::Screen,
        screen_max_side: 64,
        limits: Limits::default(),
        input_len: 1 << 30,
    }
    .to_bytes();
    v.extend(b"short");
    let (code, r) = serve_bytes(&v);
    assert_eq!(code, 0);
    let e = r.expect_err("announced 1 GiB, sent 5 bytes");
    assert!(e.detail.contains("shorter"), "{}", e.detail);
}

#[test]
fn a_format_the_request_did_not_name_is_refused() {
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'/>";
    let (_, r) = serve_bytes(&request(Format::Avif, Level::Screen, svg));
    let e = r.expect_err("mismatch");
    assert_eq!(e.kind, ErrorKind::Internal);
    assert!(e.detail.contains("mismatch"), "{}", e.detail);
}

#[test]
fn a_closed_output_pipe_is_an_exit_code_not_a_panic() {
    struct Closed;
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let req = request(Format::Svg, Level::Screen, b"x");
    assert_eq!(serve(Cursor::new(req), Closed), 1);
}

#[cfg(feature = "svg")]
mod svg {
    use super::*;
    use crate::decode::{DecodeOptions, decode_for_worker};

    const DOC: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'>\
        <rect width='40' height='20' fill='#3366cc'/><circle cx='10' cy='10' r='6' fill='red' fill-opacity='0.5'/></svg>";

    #[test]
    fn a_valid_svg_returns_the_same_pixels_as_the_same_process_path() {
        let (code, r) = serve_bytes(&request(Format::Svg, Level::Screen, DOC));
        assert_eq!(code, 0);
        let got = r.expect("svg");
        let opts = DecodeOptions {
            screen_max_side: 64,
            level: Level::Screen,
            ..DecodeOptions::default()
        };
        let (direct, channels) = decode_for_worker(DOC, Format::Svg, &opts).expect("direct");
        assert_eq!(got.image, direct);
        assert_eq!(usize::from(got.channels), channels);
        assert_eq!(got.channels, 4);
        assert!(got.image.width <= 64 && got.image.height <= 64);
    }

    #[test]
    fn the_requested_limits_apply_in_the_child() {
        let mut v = Request {
            format: Format::Svg,
            level: Level::Screen,
            screen_max_side: 8192,
            limits: Limits::default().lower_max_side(16),
            input_len: DOC.len() as u64,
        }
        .to_bytes();
        v.extend(DOC);
        let (_, r) = serve_bytes(&v);
        let got = r.expect("svg under a lowered side limit");
        assert!(
            got.image.width <= 16 && got.image.height <= 16,
            "{}x{}",
            got.image.width,
            got.image.height
        );
    }
}

#[cfg(feature = "avif")]
mod avif {
    use super::*;
    use crate::color::{ColorMode, ColorPolicy};
    use crate::decode::testgen_avif::{AvifSpec, colr_icc};
    use crate::decode::testvec_avif::AV1_RGB8_16X8;
    use crate::decode::{DecodeOptions, decode};
    use moxcms::ColorProfile;

    fn file_with(icc: &[u8]) -> Vec<u8> {
        AvifSpec::new(16, 8, &AV1_RGB8_16X8)
            .with_props(vec![colr_icc(icc)])
            .build()
    }

    #[test]
    fn the_child_decodes_without_color_conversion_and_hands_back_the_profile() {
        let p3 = ColorProfile::new_display_p3().encode().expect("p3");
        let file = file_with(&p3);
        let (code, r) = serve_bytes(&request(Format::Avif, Level::Full, &file));
        assert_eq!(code, 0);
        let got = r.expect("avif");
        assert_eq!(got.image.color.icc.as_deref(), Some(p3.as_slice()));
        assert_eq!(got.channels, 3);
        // 같은 파일을 색 변환 없이 같은 프로세스에서 푼 것과 같다 …
        let off = DecodeOptions {
            color: ColorPolicy {
                mode: ColorMode::Off,
                display: None,
            },
            ..DecodeOptions::default()
        };
        let plain = decode(&file, &off).expect("plain");
        assert_eq!(got.image.still(), plain.still());
        // … 그리고 sRGB 변환을 거친 것과는 다르다(변환이 부모 몫으로 남았다는 증거).
        let converted = decode(&file, &DecodeOptions::default()).expect("converted");
        assert_ne!(
            got.image.still(),
            converted.still(),
            "the child must not convert"
        );
    }

    #[test]
    fn a_valid_avif_keeps_size_orientation_and_level() {
        let file = AvifSpec::new(16, 8, &AV1_RGB8_16X8).build();
        let (_, r) = serve_bytes(&request(Format::Avif, Level::Full, &file));
        let got = r.expect("avif");
        assert_eq!((got.image.width, got.image.height), (16, 8));
        assert_eq!((got.image.source_width, got.image.source_height), (16, 8));
        assert_eq!(got.image.level, Level::Full);
    }
}
