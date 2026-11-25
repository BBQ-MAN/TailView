//! 사진 정보 × `Viewer`: 열기·닫기·탭·모달, 읽을 장(한 장·두 쪽·웹툰), 복사·지도 효과, 설정 저장.

use super::*;
use crate::collection::Entry;
use crate::command::{COMMANDS, Key, KeyChord, Keymap, Mods};
use crate::limits::Limits;
use crate::meta::samples::*;
use crate::meta::{MetaService, MetaState, MetaTab};
use crate::testutil::TempDir;
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn jpeg(model: &str, gps: bool) -> Vec<u8> {
    let mut ifd = camera_ifd();
    ifd.tags.retain(|(t, _)| *t != 0x0110);
    ifd.tags.push((0x0110, V::ascii(model)));
    if gps {
        ifd.gps = Some(Box::new(gps_ifd("N", [37, 33, 59], "E", [126, 58, 41])));
    }
    jpeg_with_exif(&jpeg_image(24, 16), &ifd, true)
}

/// 서비스를 꽂은 뷰어와 깨움 수신기. 파일 `names`를 만들어 목록으로 놓는다.
fn viewer(dir: &TempDir, files: &[(&str, Vec<u8>)]) -> (Viewer, mpsc::Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let waker: crate::Waker = Arc::new(move || {
        if let Ok(t) = tx.lock() {
            let _ = t.send(());
        }
    });
    let mut v = Viewer::new();
    v.set_meta_service(Arc::new(MetaService::new(Limits::default(), waker)));
    v.set_viewport(Viewport {
        size: Vec2::new(1200.0, 900.0),
        pixels_per_point: 1.0,
    });
    let entries = files
        .iter()
        .map(|(n, b)| {
            let p = dir.write(n, b);
            Entry::file(
                p,
                FileStamp {
                    len: b.len() as u64,
                    mtime: None,
                },
            )
        })
        .collect();
    v.execute(Command::Drop {
        entries,
        append: false,
    });
    (v, rx)
}

fn wait_ready(v: &Viewer, rx: &mpsc::Receiver<()>, n: usize) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        v.meta_sync();
        let states = v.meta_states();
        if states.len() >= n
            && states
                .iter()
                .all(|(_, s)| matches!(s, Some(MetaState::Ready(_))))
        {
            return;
        }
        assert!(Instant::now() < end, "시간 초과 {states:?}");
        let _ = rx.recv_timeout(Duration::from_millis(50));
    }
}

#[test]
fn nothing_is_read_until_the_window_or_summary_is_on() {
    let d = TempDir::new();
    let (mut v, _rx) = viewer(&d, &[("a.jpg", jpeg("A", false))]);
    v.meta_sync();
    assert!(
        v.meta_states().iter().all(|(_, s)| s.is_none()),
        "꺼져 있으면 읽지 않는다"
    );
    v.execute(Command::ToggleMetaSummary);
    assert!(v.meta_summary_on() && v.options().meta_summary);
    v.meta_sync();
    assert!(v.meta_states().iter().all(|(_, s)| s.is_some()));
    v.execute(Command::ToggleMetaSummary);
    v.meta_sync();
    assert!(
        v.meta_states().iter().all(|(_, s)| s.is_none()),
        "끄면 읽을 목록이 빈다"
    );
}

#[test]
fn window_opens_with_a_source_closes_with_esc_and_blocks_other_commands() {
    let d = TempDir::new();
    let (mut v, _rx) = viewer(
        &d,
        &[("a.jpg", jpeg("A", false)), ("b.jpg", jpeg("B", false))],
    );
    let km = Keymap::default_keymap();
    let key = |k| KeyChord {
        key: k,
        mods: Mods::default(),
    };
    assert!(!v.meta_open());
    assert_eq!(
        km.resolve(ViewMode::Single, key(Key::Escape), &v)
            .map(|d| d.id.as_str()),
        None
    );
    v.execute(Command::ToggleMetaWindow);
    assert!(v.meta_open() && v.meta_tab() == MetaTab::Exif);
    assert_eq!(
        km.resolve(ViewMode::Single, key(Key::Escape), &v)
            .map(|d| d.id.as_str()),
        Some("meta.close")
    );
    assert_eq!(
        km.resolve(ViewMode::Single, key(Key::Right), &v)
            .map(|d| d.id.as_str()),
        Some("meta.tab_next")
    );
    // 열려 있는 동안 이미지 이동·확대 등은 받지 않는다.
    let at = v.source().cloned();
    v.execute(Command::Next);
    v.execute(Command::ZoomIn);
    assert_eq!(v.source().cloned(), at);
    v.execute(Command::MetaTabNext);
    assert_eq!(v.meta_tab(), MetaTab::Xmp);
    v.execute(Command::MetaTabPrev);
    v.execute(Command::MetaTabPrev);
    assert_eq!(v.meta_tab(), MetaTab::Prompt);
    v.execute(Command::MetaClose);
    assert!(!v.meta_open());
    v.execute(Command::Next);
    assert_ne!(v.source().cloned(), at, "닫으면 다시 움직인다");
    // 같은 키 토글.
    v.execute(Command::ToggleMetaWindow);
    v.execute(Command::ToggleMetaWindow);
    assert!(!v.meta_open());
    // 끝내기·열기는 열린 채로도 통한다.
    v.execute(Command::ToggleMetaWindow);
    assert_eq!(v.execute(Command::Quit), vec![Effect::Quit]);
}

#[test]
fn window_cannot_open_without_a_source_and_help_blocks_it() {
    let mut v = Viewer::new();
    v.execute(Command::ToggleMetaWindow);
    assert!(!v.meta_open());
    let d = TempDir::new();
    let (mut v, _rx) = viewer(&d, &[("a.jpg", jpeg("A", false))]);
    v.execute(Command::HelpToggle);
    v.execute(Command::ToggleMetaWindow);
    assert!(
        !v.meta_open(),
        "도움말이 열려 있으면 다른 명령은 받지 않는다"
    );
}

#[test]
fn copy_gives_the_current_tab_text_and_nothing_when_unread() {
    let d = TempDir::new();
    let (mut v, rx) = viewer(&d, &[("a.jpg", jpeg("COPYME", true))]);
    v.execute(Command::ToggleMetaWindow);
    assert!(v.execute(Command::MetaCopy).is_empty(), "아직 읽는 중");
    wait_ready(&v, &rx, 1);
    let effects = v.execute(Command::MetaCopy);
    let [Effect::CopyText(t)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert!(
        t.contains("Model: COPYME") && t.contains("GPS: 37.56"),
        "{t}"
    );
    assert!(!t.contains("# "), "한 장이면 머리줄이 없다");
    v.execute(Command::MetaTabNext);
    assert!(
        v.execute(Command::MetaCopy).is_empty(),
        "XMP 탭은 비어 있다"
    );
}

#[test]
fn map_effect_carries_only_the_fixed_template_url() {
    let d = TempDir::new();
    let (mut v, rx) = viewer(&d, &[("a.jpg", jpeg("G", true))]);
    v.execute(Command::ToggleMetaWindow);
    wait_ready(&v, &rx, 1);
    let Some(Effect::OpenUrl(url)) = v.execute(Command::MetaOpenMap(0)).pop() else {
        panic!("지도 효과가 없다");
    };
    assert!(
        url.starts_with("https://www.openstreetmap.org/?mlat=37.56"),
        "{url}"
    );
    assert!(url.is_ascii() && !url.contains(char::is_whitespace));
    // 키 행은 위치가 있을 때만 켜진다.
    let row = COMMANDS
        .iter()
        .find(|c| c.id.as_str() == "meta.map")
        .unwrap();
    assert!((row.enabled)(&v));
    let d2 = TempDir::new();
    let (mut v2, rx2) = viewer(&d2, &[("n.jpg", jpeg("N", false))]);
    v2.execute(Command::ToggleMetaWindow);
    wait_ready(&v2, &rx2, 1);
    assert!(!(row.enabled)(&v2));
    assert!(v2.execute(Command::MetaOpenMap(0)).is_empty());
}

#[test]
fn spread_reads_both_pages_and_the_map_button_picks_its_own_file() {
    let d = TempDir::new();
    let (mut v, rx) = viewer(
        &d,
        &[
            ("a.jpg", jpeg("LEFT", false)),
            ("b.jpg", jpeg("RIGHT", true)),
            ("c.jpg", jpeg("C", false)),
        ],
    );
    v.execute(Command::ToggleSpread);
    assert_eq!(v.meta_sources().len(), 2, "리드와 짝");
    v.execute(Command::ToggleMetaWindow);
    wait_ready(&v, &rx, 2);
    let t = v.meta_copy_text();
    assert!(t.starts_with("# a.jpg\n") && t.contains("# b.jpg\n"), "{t}");
    assert!(t.contains("Model: LEFT") && t.contains("Model: RIGHT"));
    assert!(v.meta_gps(0).is_none() && v.meta_gps(1).is_some());
    assert!(matches!(
        v.execute(Command::MetaOpenMap(1)).as_slice(),
        [Effect::OpenUrl(_)]
    ));
    // 키(0)는 위치가 있는 첫 파일로 간다.
    assert!(matches!(
        v.execute(Command::MetaOpenMap(0)).as_slice(),
        [Effect::OpenUrl(_)]
    ));
}

#[test]
fn single_and_webtoon_read_only_the_current_page() {
    let d = TempDir::new();
    let (mut v, _rx) = viewer(
        &d,
        &[("a.jpg", jpeg("A", false)), ("b.jpg", jpeg("B", false))],
    );
    assert_eq!(v.meta_sources().len(), 1);
    v.execute(Command::ToggleWebtoon);
    assert_eq!(v.meta_sources().len(), 1);
    assert_eq!(source_label(&v.meta_sources()[0]), "a.jpg");
}

#[test]
fn labels_are_file_names_without_directories() {
    assert_eq!(
        source_label(&SourceId::ArchiveEntry {
            archive: PathBuf::from("/x/y.cbz"),
            index: 1,
            raw_name: "dir/sub/한글.jpg".as_bytes().to_vec(),
            inner: None,
        }),
        "한글.jpg"
    );
    assert_eq!(
        source_label(&SourceId::Memory {
            id: 1,
            label: "mem".into()
        }),
        "mem"
    );
}
