//! M4a 헤드리스 시험: 압축 파일을 열면(인자·열기·끌어 놓기) 첫 이미지가 뜨고, 안에서 넘기고, 지원 밖·암호는 이유가 보인다.

use super::nav::drop_event;
use super::*;

const NONE: egui::Modifiers = egui::Modifiers::NONE;

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// 압축하지 않는(stored) ZIP. 항목마다 (이름 바이트, 내용, 일반 목적 비트: 암호 = 1).
pub(super) fn stored_zip(entries: &[(&[u8], &[u8], u16)]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    let u16le = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let u32le = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    for (name, data, flags) in entries {
        let off = out.len() as u32;
        let crc = crc32(data);
        out.extend_from_slice(b"PK\x03\x04");
        for x in [20, *flags, 0, 0, 0x21] {
            u16le(&mut out, x);
        }
        u32le(&mut out, crc);
        u32le(&mut out, data.len() as u32);
        u32le(&mut out, data.len() as u32);
        u16le(&mut out, name.len() as u16);
        u16le(&mut out, 0);
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        central.extend_from_slice(b"PK\x01\x02");
        for x in [20, 20, *flags, 0, 0, 0x21] {
            u16le(&mut central, x);
        }
        u32le(&mut central, crc);
        u32le(&mut central, data.len() as u32);
        u32le(&mut central, data.len() as u32);
        for x in [name.len() as u16, 0, 0, 0, 0] {
            u16le(&mut central, x);
        }
        u32le(&mut central, 0);
        u32le(&mut central, off);
        central.extend_from_slice(name);
    }
    let cd = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    for x in [0, 0, entries.len() as u16, entries.len() as u16] {
        u16le(&mut out, x);
    }
    u32le(&mut out, central.len() as u32);
    u32le(&mut out, cd);
    u16le(&mut out, 0);
    out
}

pub(super) fn png_bytes(d: &Dir, w: u32, h: u32) -> Vec<u8> {
    std::fs::read(d.png("tmp.png", w, h)).unwrap()
}

#[test]
fn opening_a_cbz_shows_its_first_image_and_arrows_page_through_it() {
    let d = Dir::new("m4a-open");
    let (p1, p2, p10) = (
        png_bytes(&d, 8, 8),
        png_bytes(&d, 12, 8),
        png_bytes(&d, 16, 8),
    );
    let cbz = d.write(
        "book.cbz",
        &stored_zip(&[
            (b"p10.png", &p10, 0),
            (b"p1.png", &p1, 0),
            (b"p2.png", &p2, 0),
            (b"notes.txt", b"hi", 0),
        ]),
    );
    let mut h = Harness::open(Lang::Ko, &cbz);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    h.frame();
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("p1.png"));
    assert!(h.app.viewer().image().is_some());
    assert!(
        h.has_text("p1.png   1 / 3   이름 오름차순"),
        "{:?}",
        h.texts
    );
    // 자연순: p1 → p2 → p10.
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    h.until("다음", |h| !h.app.viewer().is_loading());
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("p2.png"));
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    h.until("다음", |h| !h.app.viewer().is_loading());
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("p10.png"));
    assert_eq!(h.app.viewer().image().map(|i| i.source_width), Some(16));
}

#[test]
fn a_dropped_archive_opens_like_a_dropped_image() {
    let d = Dir::new("m4a-drop");
    let p = png_bytes(&d, 10, 10);
    let zip = d.write("d.zip", &stored_zip(&[(b"a.png", &p, 0)]));
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.frame();
    h.frame_with(drop_event(&[zip], NONE));
    h.until("압축 열림", |h| h.app.viewer().image().is_some());
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("a.png"));
}

#[test]
fn unsupported_and_locked_archives_show_their_reason() {
    let d = Dir::new("m4a-bad");
    let rar = d.write("x.rar", b"Rar!\x1a\x07\x00");
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.open_path(rar);
    h.until("오류", |h| h.app.viewer().error().is_some());
    assert!(
        h.app
            .viewer()
            .error()
            .is_some_and(|e| e.kind == ErrorKind::UnsupportedArchive),
        "{:?}",
        h.app.viewer().error()
    );
    h.frame();
    assert!(
        h.texts
            .iter()
            .any(|t| t.contains("RAR 형식은 아직 지원하지 않습니다")),
        "{:?}",
        h.texts
    );
    // 암호가 걸린 이미지: 목록에는 있고 열면 이유가 보인다.
    let p = png_bytes(&d, 8, 8);
    let locked = d.write("l.zip", &stored_zip(&[(b"s.png", &p, 1)]));
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.open_path(locked);
    h.until("암호 오류", |h| h.app.viewer().error().is_some());
    assert!(
        h.app
            .viewer()
            .error()
            .is_some_and(|e| e.kind == ErrorKind::EncryptedArchive)
    );
    h.frame();
    assert!(
        h.texts.iter().any(|t| t.contains("암호가 걸려 있음")),
        "{:?}",
        h.texts
    );
}

#[test]
fn an_archive_with_dropped_entries_tells_how_many_were_skipped_once_on_open() {
    let d = Dir::new("m4a-skipped");
    let p = png_bytes(&d, 8, 8);
    let zip = d.write(
        "s.zip",
        &stored_zip(&[
            (b"a.png", &p, 0),
            (b"../esc.png", &p, 0),
            (b"/abs.png", &p, 0),
        ]),
    );
    let mut h = Harness::open(Lang::Ko, &zip);
    h.until("압축 열림", |h| h.app.viewer().image().is_some());
    assert_eq!(h.app.viewer().notice(), Some(&Notice::ArchiveSkipped(2)));
    h.frame();
    assert!(
        h.texts
            .iter()
            .any(|t| t.contains("압축에서 2개 항목을 건너뜀")),
        "{:?}",
        h.texts
    );
    // 빠진 것이 없는 압축은 알림이 없다.
    let clean = d.write("c.zip", &stored_zip(&[(b"a.png", &p, 0)]));
    let mut h = Harness::open(Lang::Ko, &clean);
    h.until("압축 열림", |h| h.app.viewer().image().is_some());
    assert_eq!(h.app.viewer().notice(), None);
}

#[test]
fn the_name_encoding_key_only_works_inside_an_archive_and_tells_the_new_encoding() {
    let d = Dir::new("m4a-enc");
    let p = png_bytes(&d, 8, 8);
    // CP949 "가나다라마바.png"(가 B0A1, 나 B3AA, 다 B4D9, 라 B6F3, 마 B8B6, 바 B9D9).
    let mut name = Vec::new();
    for pair in [
        [0xB0u8, 0xA1],
        [0xB3, 0xAA],
        [0xB4, 0xD9],
        [0xB6, 0xF3],
        [0xB8, 0xB6],
        [0xB9, 0xD9],
    ] {
        name.extend_from_slice(&pair);
    }
    name.extend_from_slice(b".png");
    let cbz = d.write("k.cbz", &stored_zip(&[(&name, &p, 0)]));
    let mut h = Harness::open(Lang::Ko, &cbz);
    h.until("목록", |h| h.app.viewer().list().len() == 1);
    assert_eq!(
        h.app.viewer().display_name().as_deref(),
        Some("가나다라마바.png")
    );
    h.frame_events(tap(egui::Key::K, NONE));
    h.frame();
    assert_eq!(
        h.app.viewer().options().name_encoding,
        tailview_core::NameEncoding::Cp949
    );
    assert!(
        h.texts.iter().any(|t| t == "압축 이름 문자 부호: CP949"),
        "{:?}",
        h.texts
    );
    // 일반 파일에서는 이 키가 아무 일도 하지 않는다.
    let png = d.png("a.png", 8, 8);
    let mut h = Harness::open(Lang::Ko, &png);
    h.frame_events(tap(egui::Key::K, NONE));
    assert_eq!(
        h.app.viewer().options().name_encoding,
        tailview_core::NameEncoding::Auto
    );
}

// ---- 경로 해석 스레드: 패닉·취소·끊김 ----

fn panicking_resolver(
    _: &Path,
    _: Option<&str>,
    _: NameEncoding,
    _: &CancelToken,
) -> Result<Target, ViewerError> {
    panic!("resolver boom");
}

#[test]
fn a_panic_while_opening_is_shown_as_an_error_instead_of_a_silent_nothing() {
    let d = Dir::new("m4a-panic");
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.resolver = panicking_resolver;
    h.app.open_path(d.write("x.zip", b"PK"));
    h.until("오류", |h| h.app.viewer().error().is_some());
    assert!(
        h.app
            .viewer()
            .error()
            .is_some_and(|e| e.kind == ErrorKind::Internal),
        "{:?}",
        h.app.viewer().error()
    );
    assert!(!h.app.is_busy() || h.app.resolving.is_none());
}

#[test]
fn a_resolver_that_ends_without_a_result_is_reported_too() {
    let d = Dir::new("m4a-gone");
    let mut h = Harness::new(Lang::Ko, Args::default());
    let (tx, rx) = mpsc::channel();
    drop(tx);
    h.app.resolving = Some(Resolving {
        path: d.write("y.zip", b"PK"),
        rx,
        cancel: CancelToken::default(),
    });
    h.until("오류", |h| h.app.viewer().error().is_some());
    assert!(
        h.app
            .viewer()
            .error()
            .is_some_and(|e| e.kind == ErrorKind::Internal)
    );
    assert!(h.app.resolving.is_none());
}

static SLOW_SAW_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 이름이 `slow`로 끝나는 경로는 취소될 때까지 기다린다(취소를 봤다고 기록). 나머지는 곧바로 파일로 연다.
fn slow_or_instant_resolver(
    path: &Path,
    _: Option<&str>,
    _: NameEncoding,
    cancel: &CancelToken,
) -> Result<Target, ViewerError> {
    if path.file_name().is_some_and(|n| n == "slow") {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            if cancel.is_cancelled() {
                SLOW_SAW_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
                return Err(ViewerError::new(ErrorKind::Cancelled, "cancelled"));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        return Err(ViewerError::new(ErrorKind::Timeout, "never cancelled"));
    }
    Ok(Target::File(path.to_path_buf()))
}

#[test]
fn a_newer_open_cancels_the_older_resolution_and_only_the_newer_result_is_used() {
    let d = Dir::new("m4a-cancel");
    let png = d.png("a.png", 8, 8);
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.resolver = slow_or_instant_resolver;
    h.app.open_path(d.0.join("slow"));
    assert!(h.app.is_busy());
    h.app.open_path(png);
    h.until("새 이미지", |h| h.app.viewer().image().is_some());
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("a.png"));
    // 느린 쪽은 취소 표지를 보고 끝났다(10초를 다 쓰지 않았다).
    let started = Instant::now();
    while !SLOW_SAW_CANCEL.load(std::sync::atomic::Ordering::SeqCst)
        && started.elapsed() < Duration::from_secs(3)
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(SLOW_SAW_CANCEL.load(std::sync::atomic::Ordering::SeqCst));
    assert!(h.app.viewer().error().is_none());
}
