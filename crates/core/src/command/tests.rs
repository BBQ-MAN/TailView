use super::*;
use crate::cancel::CancelToken;
use crate::collection::{FolderCollection, ScanOptions, SortKey};
use crate::delete::Trasher;
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat};
use crate::source::SourceId;
use crate::testutil::TempDir;
use crate::view::Viewport;
use std::collections::HashSet;
use std::sync::Arc;

fn viewer_with_image() -> Viewer {
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 600.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open("/x/a.png".into()));
    v.on_decoded(
        &SourceId::File {
            path: "/x/a.png".into(),
        },
        Arc::new(DecodedImage {
            frames: Frames::Still(PixelBuffer {
                format: PixelFormat::Rgba8,
                width: 2000,
                height: 1000,
                bytes: vec![],
            }),
            width: 2000,
            height: 1000,
            source_width: 2000,
            source_height: 1000,
            color: ColorInfo::default(),
            orientation: crate::orientation::Orientation::Normal,
            level: Level::Screen,
        }),
    );
    v
}

fn chord(c: char, primary: bool) -> KeyChord {
    KeyChord {
        key: Key::Char(c),
        mods: Mods {
            primary,
            shift: false,
            alt: false,
        },
    }
}

#[test]
fn ids_are_unique_stable_dotted_strings() {
    let mut seen = HashSet::new();
    for d in COMMANDS {
        assert!(seen.insert(d.id.as_str()), "중복 {}", d.id.as_str());
        assert!(d.id.as_str().contains('.') && d.id.as_str() == d.id.as_str().to_lowercase());
    }
    assert!(find_command("view.zoom_in").is_some());
    assert!(find_command("nope").is_none());
}

#[test]
fn every_command_executes_with_and_without_an_image() {
    for d in COMMANDS {
        let mut empty = Viewer::new();
        let _ = empty.execute((d.build)()); // 이미지 없이도 패닉 없음
        let mut v = viewer_with_image();
        // 지금 상태에서 켜진 명령만 효과를 따진다(끄진 명령은 아래 시험들이 조건을 확인한다).
        if !(d.enabled)(&v) {
            let _ = v.execute((d.build)());
            continue;
        }
        let before = v.state().clone();
        let before_options = *v.options();
        let effects = v.execute((d.build)());
        let changed = v.state() != &before
            || *v.options() != before_options
            || !effects.is_empty()
            || v.source().is_none();
        assert!(
            changed
                // 슬라이드쇼 명령은 보기 상태가 아니라 슬라이드쇼 상태를 바꾼다(전용 시험이 확인한다).
                || d.id.as_str().starts_with("show.")
                || matches!(
                    d.id.as_str(),
                    "view.fit"
                        | "view.reset_view"
                        | "view.pan"
                        | "view.move_center"
                        | "list.sort_name"
                        | "list.sort_date"
                        | "list.sort_size"
                        | "list.sort_file_manager"
                        | "list.sort_reverse"
                        | "file.drop"
                        | "file.settings"
                        | "ui.help"
                        | "ui.help_close"
                        | "meta.window"
                        | "adjust.window"
                        | "adjust.reset"
                        | "adjust.channel_all"
                        | "file.rename"
                        | "file.delete_permanent"
                        | "bookmark.window"
                        | "clip.image"
                        | "clip.visible"
                        | "file.save_visible_to"
                        | "convert.open"
                ),
            "{} 효과 없음",
            d.id.as_str()
        );
    }
}

#[test]
fn view_commands_are_disabled_without_an_image_but_open_is_always_enabled() {
    let empty = Viewer::new();
    let full = viewer_with_image();
    for d in COMMANDS {
        let id = d.id.as_str();
        // 옵션 토글(늘리기·중앙 기준)은 이미지 없이도 켜져 있다.
        // 두 쪽 보기 옵션 토글(보기 방식·방향·표지)도 이미지 없이 켜져 있고, 한 장씩 밀기는 두 쪽 보기에서만 켜진다.
        let toggles = [
            "view.stretch",
            "view.center_large",
            "view.spread",
            "view.spread_rtl",
            "view.spread_cover",
            "view.webtoon",
        ];
        // 간격·폭 배율 명령은 웹툰 모드에서만 켜진다(webtoon_view_tests).
        if id.starts_with("view.") && !toggles.contains(&id) && !id.starts_with("view.webtoon_") {
            assert!(!(d.enabled)(&empty), "{id}");
            // 방향키 패닝·한 페이지 스크롤은 이미지가 창보다 클 때만 켜진다(아래 시험·options_tests).
            if !id.starts_with("view.pan_")
                && !id.starts_with("view.page_")
                && !id.starts_with("view.spread_shift")
            {
                assert!((d.enabled)(&full), "{id}");
            }
        }
    }
    let open = find_command("file.open_dialog").map(|d| d.enabled);
    assert!(open.is_some_and(|f| f(&empty) && f(&full)));
    let close = find_command("file.close").map(|d| d.enabled);
    assert!(close.is_some_and(|f| !f(&empty) && f(&full)));
}

/// 인자가 있는 변형까지 포함한 모든 `Command`의 대표값(키오스크 허용 목록 전수 시험이 같이 쓴다).
pub(crate) fn every_command() -> Vec<Command> {
    vec![
        Command::Open("a".into()),
        Command::OpenDialog,
        Command::Close,
        Command::Quit,
        Command::Fit,
        Command::Actual,
        Command::FitWidth,
        Command::FitHeight,
        Command::ZoomIn,
        Command::ZoomOut,
        Command::ZoomAt {
            factor: 2.0,
            cursor: Vec2::new(0.0, 0.0),
        },
        Command::Pan {
            delta: Vec2::new(1.0, 1.0),
        },
        Command::RotateCw,
        Command::RotateCcw,
        Command::FlipH,
        Command::FlipV,
        Command::ResetView,
        Command::PanUp,
        Command::PanDown,
        Command::PanLeft,
        Command::PanRight,
        Command::DismissError,
        Command::Next,
        Command::Prev,
        Command::First,
        Command::Last,
        Command::NextTen,
        Command::PrevTen,
        Command::NextFolder,
        Command::PrevFolder,
        Command::RandomNext,
        Command::RandomPrev,
        Command::SortBy(SortKey::Name),
        Command::SortBy(SortKey::Date),
        Command::SortBy(SortKey::Size),
        Command::SortBy(SortKey::FileManager),
        Command::ToggleSortOrder,
        Command::ToggleSubfolders,
        Command::CycleNameEncoding,
        Command::Drop {
            entries: vec![],
            append: false,
        },
        Command::Delete,
        Command::DeleteConfirm,
        Command::DeleteCancel,
        Command::ToggleFullscreen,
        Command::ExitFullscreen,
        Command::Reveal,
        Command::NewWindow,
        Command::AnimToggle,
        Command::AnimNext,
        Command::AnimPrev,
        Command::AnimFirst,
        Command::AnimLast,
        Command::HelpToggle,
        Command::HelpClose,
        Command::ToggleStretch,
        Command::ZoomInStep,
        Command::ZoomOutStep,
        Command::ZoomInFine,
        Command::ZoomOutFine,
        Command::ToggleCenterLarge,
        Command::MoveTo(crate::view::Anchor::TopLeft),
        Command::MoveTo(crate::view::Anchor::Top),
        Command::MoveTo(crate::view::Anchor::TopRight),
        Command::MoveTo(crate::view::Anchor::Left),
        Command::MoveTo(crate::view::Anchor::Center),
        Command::MoveTo(crate::view::Anchor::Right),
        Command::MoveTo(crate::view::Anchor::BottomLeft),
        Command::MoveTo(crate::view::Anchor::Bottom),
        Command::MoveTo(crate::view::Anchor::BottomRight),
        Command::PageDown,
        Command::PageUp,
        Command::WheelFaster,
        Command::WheelSlower,
        Command::ToggleBorderless,
        Command::FitWindow,
        Command::ToggleZoomControls,
        Command::ToggleScrollbars,
        Command::ToggleTitleInfo,
        Command::ToggleDark,
        Command::CycleBackground,
        Command::ToggleChecker,
        Command::CycleAlpha,
        Command::CycleUpscale,
        Command::AdjustInvert,
        Command::AdjustGrayscale,
        Command::AdjustSepia,
        Command::AdjustChannel(crate::view::Channel::All),
        Command::AdjustChannel(crate::view::Channel::R),
        Command::AdjustChannel(crate::view::Channel::G),
        Command::AdjustChannel(crate::view::Channel::B),
        Command::AdjustNudge(crate::view::AdjustAxis::Brightness, 1),
        Command::AdjustNudge(crate::view::AdjustAxis::Brightness, -1),
        Command::AdjustNudge(crate::view::AdjustAxis::Contrast, 1),
        Command::AdjustNudge(crate::view::AdjustAxis::Contrast, -1),
        Command::AdjustNudge(crate::view::AdjustAxis::Gamma, 1),
        Command::AdjustNudge(crate::view::AdjustAxis::Gamma, -1),
        Command::AdjustReset,
        Command::AdjustWindowToggle,
        Command::ToggleSpread,
        Command::ToggleSpreadRtl,
        Command::ToggleCoverAlone,
        Command::SpreadShiftForward,
        Command::SpreadShiftBack,
        Command::ToggleWebtoon,
        Command::WebtoonGapUp,
        Command::WebtoonGapDown,
        Command::WebtoonWidthUp,
        Command::WebtoonWidthDown,
        Command::ToggleMetaSummary,
        Command::ToggleMetaWindow,
        Command::MetaClose,
        Command::MetaTabNext,
        Command::MetaTabPrev,
        Command::MetaCopy,
        Command::MetaOpenMap(0),
        Command::ToggleThumbs,
        Command::TogglePicker,
        Command::PickerMove(crate::view::PickerStep::Left),
        Command::PickerMove(crate::view::PickerStep::Right),
        Command::PickerMove(crate::view::PickerStep::Up),
        Command::PickerMove(crate::view::PickerStep::Down),
        Command::PickerMove(crate::view::PickerStep::Home),
        Command::PickerMove(crate::view::PickerStep::End),
        Command::PickerOpen,
        Command::PickerClose,
        Command::GoTo(0),
        Command::ToggleWatch,
        Command::ToggleThumbDiskCache,
        Command::ClearThumbCache,
        Command::Rename,
        Command::RenameApply(String::new()),
        Command::RenameCancel,
        Command::DeletePermanent,
        Command::DeletePermanentConfirm,
        Command::LibrarySend(0),
        Command::LibrarySend(1),
        Command::LibrarySend(2),
        Command::LibrarySend(3),
        Command::ToggleGroupFiles,
        Command::CancelFileOp,
        Command::BookmarkToggle,
        Command::BookmarksToggle,
        Command::BookmarkStep(-1),
        Command::BookmarkStep(1),
        Command::BookmarkOpen(None),
        Command::BookmarkRemove(None),
        Command::BookmarksClose,
        Command::FileSettingsToggle,
        Command::FileSettingsClose,
        Command::OpenEditor(0),
        Command::OpenEditor(1),
        Command::OpenEditor(2),
        Command::OpenEditor(3),
        Command::OpenEditor(4),
        Command::CopyImage,
        Command::CopyVisible,
        Command::CopyFile,
        Command::CopyPath,
        Command::PasteOpen,
        Command::SaveVisible,
        Command::SaveVisibleTo {
            path: "x.png".into(),
            replace: false,
        },
        Command::ConvertOpen,
        Command::PreferencesOpen,
        Command::ConvertClose,
        Command::ToggleSlideshow,
        Command::SlideshowPause,
        Command::SlideshowIntervalUp,
        Command::SlideshowIntervalDown,
        Command::SlideshowInterval(1),
        Command::SlideshowInterval(2),
        Command::SlideshowInterval(3),
        Command::SlideshowInterval(4),
        Command::SlideshowInterval(5),
        Command::SlideshowInterval(6),
        Command::SlideshowInterval(7),
        Command::SlideshowInterval(8),
        Command::SlideshowInterval(9),
        Command::ToggleSlideshowLoop,
        Command::ToggleSlideshowOrder,
        Command::ToggleSlideshowProgress,
        Command::ToggleSlideshowAnimWait,
        Command::KioskQuit,
    ]
}

#[test]
fn every_command_variant_maps_to_a_table_row() {
    let all = every_command();
    for c in &all {
        assert!(find_command(c.id().as_str()).is_some(), "{c:?}");
    }
    // 같은 명령을 다른 키·조건으로 한 번 더 거는 행(웹툰의 PageUp·PageDown, 웹툰에서 재생·정지를 하는 `p`)은 따로 센다.
    let aliases: Vec<&str> = COMMANDS
        .iter()
        .filter(|d| (d.build)().id() != d.id)
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(
        aliases,
        ["webtoon.page_down", "webtoon.page_up", "anim.play_pause"]
    );
    assert_eq!(
        all.len() + aliases.len(),
        COMMANDS.len(),
        "표에 없는 명령이 있거나 남는 행이 있다"
    );
}

#[test]
fn execute_returns_effects_for_ui_owned_work() {
    let mut v = Viewer::new();
    assert_eq!(v.execute(Command::OpenDialog), vec![Effect::ShowOpenDialog]);
    assert_eq!(v.execute(Command::Quit), vec![Effect::Quit]);
}

#[test]
fn default_keymap_has_no_conflicts_and_resolves_defaults() {
    let km = Keymap::default_keymap();
    assert_eq!(
        km.lookup(ViewMode::Single, chord('o', true))
            .map(|i| i.as_str()),
        Some("file.open_dialog")
    );
    assert_eq!(
        km.lookup(ViewMode::Single, chord('r', false))
            .map(|i| i.as_str()),
        Some("view.rotate_cw")
    );
    assert_eq!(
        km.lookup(ViewMode::Single, chord('0', true))
            .map(|i| i.as_str()),
        Some("view.fit")
    );
    assert_eq!(km.lookup(ViewMode::Single, chord('q', false)), None);
    // 표의 모든 기본 키가 실제로 이 명령에 연결된다.
    for d in COMMANDS {
        for k in d.keys {
            assert!(
                km.bound(ViewMode::Single, *k).contains(&d.id),
                "{}",
                d.id.as_str()
            );
        }
    }
}

#[test]
fn keymap_rejects_same_mode_conflicts_and_unknown_ids() {
    let ok = Keymap::new(vec![(ViewMode::Single, chord('a', false), "view.fit")]);
    assert!(ok.is_ok());
    let dup = Keymap::new(vec![
        (ViewMode::Single, chord('a', false), "view.fit"),
        (ViewMode::Single, chord('a', false), "view.rotate_cw"),
    ]);
    assert_eq!(dup.err(), Some(KeymapError::Conflict));
    let unknown = Keymap::new(vec![(ViewMode::Single, chord('a', false), "nope.nothing")]);
    assert_eq!(unknown.err(), Some(KeymapError::UnknownCommand));
}

#[test]
fn only_allow_listed_commands_run_remotely() {
    let allowed: HashSet<&str> = COMMANDS
        .iter()
        .filter(|d| d.remote_allowed)
        .map(|d| d.id.as_str())
        .collect();
    for must in [
        "file.open",
        "view.zoom_in",
        "view.zoom_out",
        "view.fit",
        "view.actual",
        "view.fit_width",
        "view.fit_height",
        "view.rotate_cw",
        "view.rotate_ccw",
        "view.flip_h",
        "view.flip_v",
    ] {
        assert!(allowed.contains(must), "{must}");
    }
    for never in ["file.open_dialog", "file.close", "app.quit"] {
        assert!(!allowed.contains(never), "{never}");
        assert_eq!(remote_command(never, None), Err(RemoteError::NotAllowed));
    }
    assert_eq!(remote_command("no.such", None), Err(RemoteError::Unknown));
    assert_eq!(
        remote_command("file.open", None),
        Err(RemoteError::MissingArg)
    );
    assert_eq!(
        remote_command("file.open", Some("")),
        Err(RemoteError::MissingArg)
    );
    assert_eq!(
        remote_command("file.open", Some("/a/b.png")),
        Ok(Command::Open("/a/b.png".into()))
    );
    assert_eq!(remote_command("view.zoom_in", None), Ok(Command::ZoomIn));
}

fn key(k: Key) -> KeyChord {
    KeyChord {
        key: k,
        mods: Mods::default(),
    }
}

#[test]
fn arrow_keys_pan_and_escape_dismisses_the_error_in_the_default_keymap() {
    let km = Keymap::default_keymap();
    let id = |k: Key| km.lookup(ViewMode::Single, key(k)).map(|i| i.as_str());
    // 방향키는 파일 선택창(M6b)이 열려 있을 때만 그 칸 이동이고(`enabled`), 아니면 패닝·이동이다(표 순서).
    assert_eq!(id(Key::Up), Some("picker.up"));
    assert_eq!(id(Key::Down), Some("picker.down"));
    for (k, pan) in [(Key::Up, "view.pan_up"), (Key::Down, "view.pan_down")] {
        assert!(
            km.bound(ViewMode::Single, key(k))
                .iter()
                .any(|i| i.as_str() == pan)
        );
    }
    // ←→는 파일 선택창 → 사진 정보 창이 열려 있을 때만 그쪽 이동이고, 아니면 패닝·이동이다(표 순서).
    assert_eq!(id(Key::Left), Some("picker.left"));
    assert_eq!(id(Key::Right), Some("picker.right"));
    assert!(
        km.bound(ViewMode::Single, key(Key::Left))
            .iter()
            .any(|i| i.as_str() == "meta.tab_prev")
    );
    // Esc는 여러 명령이 나눠 쓴다(열려 있는 도움말이 먼저, 그다음 오류 닫기…). 오류 닫기도 Esc에 걸려 있다.
    assert_eq!(id(Key::Escape), Some("ui.help_close"));
    assert!(
        km.bound(ViewMode::Single, key(Key::Escape))
            .iter()
            .any(|i| i.as_str() == "ui.dismiss_error")
    );
    // 이름·문구가 표에 있고 도움말 문구가 두 언어로 비어 있지 않다.
    for id in [
        "view.pan_up",
        "view.pan_down",
        "view.pan_left",
        "view.pan_right",
        "ui.dismiss_error",
    ] {
        let def = find_command(id).unwrap();
        for lang in [crate::Lang::Ko, crate::Lang::En] {
            assert!(!crate::text(lang, def.label).is_empty(), "{id}");
        }
    }
}

#[test]
fn pan_and_dismiss_commands_are_enabled_only_when_they_can_act_and_never_remote() {
    let empty = Viewer::new();
    let mut zoomed = viewer_with_image(); // 2000x1000 그림, 800x600 창
    let fit = viewer_with_image();
    zoomed.execute(Command::Actual);
    for id in [
        "view.pan_up",
        "view.pan_down",
        "view.pan_left",
        "view.pan_right",
    ] {
        let d = find_command(id).unwrap();
        assert!(
            !(d.enabled)(&empty) && !(d.enabled)(&fit),
            "{id}: 창에 맞출 때는 패닝 없음"
        );
        assert_eq!(
            remote_command(id, None),
            Err(RemoteError::NotAllowed),
            "{id}"
        );
    }
    // 100%: 2000x1000은 800x600보다 가로로만 큼 → 좌우만 켜진다.
    let on = |id: &str, v: &Viewer| (find_command(id).unwrap().enabled)(v);
    assert!(on("view.pan_left", &zoomed) && on("view.pan_right", &zoomed));
    assert!(on("view.pan_up", &zoomed), "세로도 1000 > 600이라 넘친다");
    let dismiss = find_command("ui.dismiss_error").unwrap();
    assert!(!(dismiss.enabled)(&fit));
    let mut failed = Viewer::new();
    failed.execute(Command::Open("/x/bad.png".into()));
    failed.on_failed(
        &SourceId::File {
            path: "/x/bad.png".into(),
        },
        crate::ViewerError::new(crate::ErrorKind::Corrupt, "x"),
    );
    assert!((dismiss.enabled)(&failed));
    assert_eq!(
        remote_command("ui.dismiss_error", None),
        Err(RemoteError::NotAllowed)
    );
}

// ---- M2: 탐색·삭제·전체 화면 명령과 방향키 충돌 규칙 ----

#[derive(Debug)]
struct NoopTrasher;
impl Trasher for NoopTrasher {
    fn trash(&self, _: &std::path::Path) -> Result<(), crate::ViewerError> {
        Ok(())
    }
}

/// a, b, c 중 b를 연 폴더 뷰어(800x600 창, 2000x1000 그림은 창에 맞춤 상태).
fn listed(dir: &TempDir) -> Viewer {
    for n in ["a.png", "b.png", "c.png"] {
        dir.write(n, b"x");
    }
    let mut v = Viewer::new();
    v.set_trasher(std::sync::Arc::new(NoopTrasher));
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 600.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open(dir.path().join("b.png")));
    let c = FolderCollection::scan(dir.path(), &ScanOptions::default(), &CancelToken::default())
        .unwrap();
    v.on_scan(&c);
    v.on_decoded(
        &SourceId::File {
            path: dir.path().join("b.png"),
        },
        viewer_with_image().image().unwrap().clone(),
    );
    v
}

fn resolved(km: &Keymap, v: &Viewer, k: KeyChord) -> Option<&'static str> {
    km.resolve(ViewMode::Single, k, v).map(|d| d.id.as_str())
}

#[test]
fn arrow_keys_pan_only_when_the_image_is_bigger_than_the_window_otherwise_they_navigate() {
    let d = TempDir::new();
    let mut v = listed(&d);
    let km = Keymap::default_keymap();
    // 창에 맞춘 상태: 좌우는 이전·다음, 위아래는 할 일이 없다.
    assert_eq!(resolved(&km, &v, key(Key::Right)), Some("nav.next"));
    assert_eq!(resolved(&km, &v, key(Key::Left)), Some("nav.prev"));
    assert_eq!(resolved(&km, &v, key(Key::Up)), None);
    // 크게 확대: 같은 키가 패닝이 된다.
    v.execute(Command::Actual);
    assert_eq!(resolved(&km, &v, key(Key::Right)), Some("view.pan_right"));
    assert_eq!(resolved(&km, &v, key(Key::Left)), Some("view.pan_left"));
    assert_eq!(resolved(&km, &v, key(Key::Up)), Some("view.pan_up"));
    assert_eq!(resolved(&km, &v, key(Key::Down)), Some("view.pan_down"));
    // 다시 맞추면 이전·다음으로 돌아온다.
    v.execute(Command::Fit);
    assert_eq!(resolved(&km, &v, key(Key::Right)), Some("nav.next"));
    // PageUp/Down·Home/End는 확대와 상관없이 이동이다.
    v.execute(Command::Actual);
    assert_eq!(resolved(&km, &v, key(Key::PageDown)), Some("nav.next"));
    assert_eq!(resolved(&km, &v, key(Key::PageUp)), Some("nav.prev"));
    assert_eq!(resolved(&km, &v, key(Key::Home)), Some("nav.first"));
    assert_eq!(resolved(&km, &v, key(Key::End)), Some("nav.last"));
}

#[test]
fn navigation_commands_are_disabled_at_the_ends_and_in_an_empty_viewer() {
    let d = TempDir::new();
    let mut v = listed(&d);
    let on = |v: &Viewer, id: &str| (find_command(id).unwrap().enabled)(v);
    for id in [
        "nav.next",
        "nav.prev",
        "nav.first",
        "nav.last",
        "nav.next10",
        "nav.prev10",
    ] {
        assert!(on(&v, id), "{id}");
        assert!(!on(&Viewer::new(), id), "{id}");
    }
    v.execute(Command::Last);
    assert!(!on(&v, "nav.next") && !on(&v, "nav.last") && !on(&v, "nav.next10"));
    assert!(on(&v, "nav.prev") && on(&v, "nav.first"));
    v.execute(Command::First);
    assert!(!on(&v, "nav.prev") && !on(&v, "nav.first") && !on(&v, "nav.prev10"));
}

#[test]
fn only_the_documented_keys_are_shared_and_the_table_order_is_the_priority() {
    let km = Keymap::default_keymap();
    let mut shared: Vec<(String, Vec<&str>)> = Vec::new();
    for d in COMMANDS {
        for &k in d.keys {
            let bound = km.bound(ViewMode::Single, k);
            let key = format!("{k:?}");
            if bound.len() > 1 && !shared.iter().any(|(n, _)| *n == key) {
                shared.push((key, bound.iter().map(|i| i.as_str()).collect()));
            }
        }
    }
    shared.sort();
    let names: Vec<_> = shared.iter().map(|(_, v)| v.clone()).collect();
    // 방향키(패닝이 먼저, 아니면 이동)와 Esc(도움말 → 오류 배너 → 삭제 확인 → 전체 화면) 말고는 공유 키가 없다.
    // 스페이스는 재생·정지 → 한 페이지 스크롤 → 다음 사진(Shift는 이전 방향) 순서다.
    // M5: PageUp·PageDown은 웹툰에서만 스크롤이고(`webtoon.page_*`가 `nav.*`보다 앞) 한 장 보기에서는 이전·다음 사진 그대로다.
    // M6b: 파일 선택창이 열려 있을 때만 켜지는 행(`picker.*`)이 방향키·Home/End·Enter·Esc 앞에 붙어 공유 키가 5개 늘었다.
    // M8: Ctrl+C(사진 정보 창이 열려 있을 때만 `meta.copy`, 아니면 이미지 복사), Delete(북마크 창이 열려 있을 때만 북마크 지우기),
    // 북마크 목록·이름 바꾸기·작업 취소가 Esc·Enter·방향키 공유 목록에 붙어 14개가 되었다.
    // M14: 슬라이드쇼가 재생 중일 때만 켜지는 `show.pause`가 Space 앞에, `show.interval_1~9`가 숫자 키 1~9(보기 처리 단계 키) 앞에 붙어
    // 공유 키가 9개 늘었다(14 → 23).
    assert_eq!(shared.len(), 23, "{shared:?}");
    for (n, adjust) in [
        ('1', "adjust.brightness_down"),
        ('2', "adjust.brightness_up"),
        ('3', "adjust.contrast_down"),
        ('4', "adjust.contrast_up"),
        ('5', "adjust.gamma_down"),
        ('6', "adjust.gamma_up"),
        ('7', "adjust.channel_r"),
        ('8', "adjust.channel_g"),
        ('9', "adjust.channel_b"),
    ] {
        let interval = format!("show.interval_{n}");
        assert!(
            names.iter().any(|v| *v == vec![interval.as_str(), adjust]),
            "{n}"
        );
    }
    assert!(names.contains(&vec!["meta.copy", "clip.image"]));
    assert!(names.contains(&vec!["bookmark.remove", "file.delete"]));
    assert!(names.contains(&vec!["picker.up", "bookmark.up", "view.pan_up"]));
    assert!(names.contains(&vec!["picker.down", "bookmark.down", "view.pan_down"]));
    assert!(names.contains(&vec!["picker.home", "nav.first"]));
    assert!(names.contains(&vec!["picker.end", "nav.last"]));
    // 완전 삭제 확인에서는 `file.delete_confirm`이 꺼져 Enter가 취소로 간다(기본 선택 = 취소).
    assert!(names.contains(&vec![
        "picker.open",
        "bookmark.open",
        "file.delete_confirm",
        "file.delete_cancel"
    ]));
    assert!(names.contains(&vec!["webtoon.page_down", "nav.next"]));
    assert!(names.contains(&vec!["webtoon.page_up", "nav.prev"]));
    assert!(names.contains(&vec![
        "show.pause",
        "anim.toggle",
        "view.page_down",
        "nav.next"
    ]));
    assert!(names.contains(&vec!["view.page_up", "nav.prev"]));
    assert!(names.contains(&vec![
        "picker.left",
        "meta.tab_prev",
        "view.pan_left",
        "nav.prev"
    ]));
    assert!(names.contains(&vec![
        "picker.right",
        "meta.tab_next",
        "view.pan_right",
        "nav.next"
    ]));
    assert!(names.contains(&vec![
        "ui.help_close",
        "picker.close",
        "file.rename_cancel",
        "bookmark.close",
        "file.settings_close",
        "convert.close",
        "file.op_cancel",
        "meta.close",
        "ui.dismiss_error",
        "file.delete_cancel",
        "window.fullscreen_exit"
    ]));
}

#[test]
fn escape_closes_one_thing_at_a_time_dialog_then_banner_then_fullscreen() {
    let d = TempDir::new();
    let mut v = listed(&d);
    let km = Keymap::default_keymap();
    let esc = key(Key::Escape);
    assert_eq!(resolved(&km, &v, esc), None);
    v.execute(Command::ToggleFullscreen);
    assert_eq!(resolved(&km, &v, esc), Some("window.fullscreen_exit"));
    v.execute(Command::Delete);
    assert_eq!(resolved(&km, &v, esc), Some("file.delete_cancel"));
    assert_eq!(
        resolved(&km, &v, key(Key::Enter)),
        Some("file.delete_confirm")
    );
    v.execute(Command::DeleteCancel);
    v.on_failed(
        &SourceId::File {
            path: d.path().join("b.png"),
        },
        crate::ViewerError::new(crate::ErrorKind::Corrupt, "x"),
    );
    assert_eq!(resolved(&km, &v, esc), Some("ui.dismiss_error"));
    v.execute(Command::DismissError);
    assert_eq!(resolved(&km, &v, esc), Some("window.fullscreen_exit"));
}

#[test]
fn delete_and_fullscreen_keys() {
    let d = TempDir::new();
    let v = listed(&d);
    let km = Keymap::default_keymap();
    assert_eq!(resolved(&km, &v, key(Key::Delete)), Some("file.delete"));
    assert_eq!(
        resolved(&km, &v, key(Key::F(11))),
        Some("window.fullscreen")
    );
    assert_eq!(
        resolved(&km, &v, chord('f', false)),
        Some("window.fullscreen")
    );
    // 휴지통 구현이 없는 뷰어에서는 삭제 키가 아무것도 하지 않는다.
    let mut no_trash = Viewer::new();
    no_trash.execute(Command::Open(d.path().join("a.png")));
    assert_eq!(resolved(&km, &no_trash, key(Key::Delete)), None);
}

#[test]
fn sort_subfolder_and_ten_step_keys_do_not_collide_with_existing_ones() {
    let km = Keymap::default_keymap();
    let alt = |c: char| KeyChord {
        key: Key::Char(c),
        mods: Mods {
            primary: false,
            shift: false,
            alt: true,
        },
    };
    let id = |k: KeyChord| km.lookup(ViewMode::Single, k).map(|i| i.as_str());
    assert_eq!(id(alt('1')), Some("list.sort_name"));
    assert_eq!(id(alt('2')), Some("list.sort_date"));
    assert_eq!(id(alt('3')), Some("list.sort_size"));
    assert_eq!(id(alt('0')), Some("list.sort_reverse"));
    assert_eq!(id(chord('s', false)), Some("list.subfolders"));
    let shift = |k| KeyChord {
        key: k,
        mods: Mods {
            primary: false,
            shift: true,
            alt: false,
        },
    };
    assert_eq!(id(shift(Key::Right)), Some("nav.next10"));
    assert_eq!(id(shift(Key::PageUp)), Some("nav.prev10"));
    assert_eq!(id(chord('n', true)), Some("file.new_window"));
    // 기존 키는 그대로.
    assert_eq!(id(chord('0', true)), Some("view.fit"));
    assert_eq!(id(chord('r', false)), Some("view.rotate_cw"));
    let _ = SortKey::Name;
}

#[test]
fn navigation_is_remote_allowed_but_deleting_and_the_rest_of_m2_are_not() {
    for ok in [
        "nav.next",
        "nav.prev",
        "nav.first",
        "nav.last",
        "nav.next10",
        "nav.prev10",
    ] {
        assert!(remote_command(ok, None).is_ok(), "{ok}");
    }
    assert_eq!(remote_command("nav.next", None), Ok(Command::Next));
    for never in [
        "file.delete",
        "file.delete_confirm",
        "file.delete_cancel",
        "file.drop",
        "file.reveal",
        "file.new_window",
        "window.fullscreen",
        "window.fullscreen_exit",
        "list.subfolders",
        "list.sort_name",
        "list.sort_date",
        "list.sort_size",
        "list.sort_reverse",
    ] {
        assert_eq!(
            remote_command(never, None),
            Err(RemoteError::NotAllowed),
            "{never}"
        );
    }
}

#[test]
fn the_help_opens_with_f1_or_question_mark_closes_with_esc_first_and_freezes_the_rest() {
    let d = TempDir::new();
    let mut v = listed(&d);
    let km = Keymap::default_keymap();
    for k in [key(Key::F(1)), key(Key::Char('?'))] {
        assert_eq!(resolved(&km, &v, k), Some("ui.help"));
    }
    assert_eq!(
        resolved(&km, &v, key(Key::Escape)),
        None,
        "닫을 것이 없으면 Esc는 아무것도 안 한다"
    );
    v.execute(Command::HelpToggle);
    assert!(v.help_open());
    // 열려 있으면 Esc는 먼저 도움말을 닫는다(오류 닫기·전체 화면보다 앞).
    v.execute(Command::ToggleFullscreen);
    assert!(
        !v.fullscreen().is_active(),
        "도움말이 떠 있는 동안 다른 명령은 무시된다"
    );
    assert!(v.execute(Command::Next).is_empty());
    assert!(v.execute(Command::Delete).is_empty() && v.pending_delete().is_none());
    assert_eq!(resolved(&km, &v, key(Key::Escape)), Some("ui.help_close"));
    v.execute(Command::HelpClose);
    assert!(!v.help_open());
    // 같은 키로 다시 열고 닫을 수 있다. 끝내기는 열려 있어도 통한다.
    v.execute(Command::HelpToggle);
    v.execute(Command::HelpToggle);
    assert!(!v.help_open());
    v.execute(Command::HelpToggle);
    assert_eq!(v.execute(Command::Quit), vec![Effect::Quit]);
    // 도움말 명령은 원격으로 부를 수 없다.
    assert!(
        remote_command("ui.help", None).is_err() && remote_command("ui.help_close", None).is_err()
    );
}

/// 원격으로 부를 수 있는 명령의 집합이 **정확히** 이것이어야 한다: 새 명령이 실수로 원격 허용이 되면(파일을 바꾸는 M8 명령 포함)
/// 이 시험이 깨진다(보안 리뷰: `contains` 대신 `assert_eq`).
#[test]
fn the_remote_allowed_set_is_exactly_open_navigation_and_view_commands() {
    let mut got: Vec<&str> = COMMANDS
        .iter()
        .filter(|d| d.remote_allowed)
        .map(|d| d.id.as_str())
        .collect();
    got.sort_unstable();
    assert_eq!(
        got,
        [
            "file.open",
            "nav.first",
            "nav.last",
            "nav.next",
            "nav.next10",
            "nav.prev",
            "nav.prev10",
            "view.actual",
            "view.fit",
            "view.fit_height",
            "view.fit_width",
            "view.flip_h",
            "view.flip_v",
            "view.reset_view",
            "view.rotate_ccw",
            "view.rotate_cw",
            "view.zoom_in",
            "view.zoom_out",
        ]
    );
}

#[test]
fn display_adjustment_keys_do_not_share_a_chord_with_any_other_command() {
    let km = Keymap::default_keymap();
    let mine: Vec<_> = COMMANDS
        .iter()
        .filter(|d| {
            d.id.as_str().starts_with("adjust.")
                || matches!(d.id.as_str(), "ui.alpha" | "ui.upscale")
        })
        .collect();
    assert_eq!(mine.len(), 17, "보기 처리 명령 수");
    for d in mine {
        assert!(!d.keys.is_empty(), "{}", d.id.as_str());
        assert!(
            !d.remote_allowed,
            "{}: 보기 처리는 원격 불가",
            d.id.as_str()
        );
        for k in d.keys {
            for mode in [ViewMode::Single, ViewMode::Spread, ViewMode::Webtoon] {
                // 숫자 키는 슬라이드쇼가 재생 중일 때만 간격(초) 선택이 먼저 가져간다(M14, `show.interval_*`는 재생 중에만 켜진다).
                let rest: Vec<_> = km
                    .bound(mode, *k)
                    .iter()
                    .copied()
                    .filter(|id| !id.as_str().starts_with("show.interval_"))
                    .collect();
                assert_eq!(rest, vec![d.id], "{} {k:?} {mode:?}", d.id.as_str());
            }
        }
    }
}

#[test]
fn display_adjustment_commands_are_found_by_id_and_refused_by_the_control_channel() {
    for id in [
        "adjust.invert",
        "adjust.window",
        "adjust.reset",
        "ui.alpha",
        "ui.upscale",
        "adjust.channel_b",
        "adjust.gamma_down",
    ] {
        assert!(find_command(id).is_some(), "{id}");
        assert_eq!(
            remote_command(id, None),
            Err(RemoteError::NotAllowed),
            "{id}"
        );
    }
}

// ---- 일괄 변환 대화상자(M13b) ----

#[test]
fn the_convert_dialog_opens_with_its_key_and_escape_closes_it_first() {
    let mut v = viewer_with_image();
    let km = Keymap::default_keymap();
    let open = KeyChord {
        key: Key::Char('e'),
        mods: Mods {
            primary: true,
            shift: true,
            alt: false,
        },
    };
    let def = km.resolve(ViewMode::Single, open, &v).expect("열기 키");
    assert_eq!(def.id.as_str(), "convert.open");
    assert!(!def.remote_allowed, "파일을 바꾸는 대화상자는 원격 불가");
    v.execute(Command::ConvertOpen);
    assert!(v.convert_open());
    // 떠 있는 동안 Esc는 이 대화상자를 닫는다(오류 띠·전체 화면보다 먼저).
    let esc = km
        .resolve(ViewMode::Single, plain(Key::Escape), &v)
        .expect("Esc");
    assert_eq!(esc.id.as_str(), "convert.close");
    v.execute(Command::ConvertClose);
    assert!(!v.convert_open());
}

#[test]
fn the_convert_dialog_is_modal_for_view_commands_and_only_opens_when_nothing_else_is_open() {
    let mut v = viewer_with_image();
    v.execute(Command::ConvertOpen);
    let before = v.state().clone();
    for c in [
        Command::ZoomIn,
        Command::RotateCw,
        Command::Next,
        Command::Rename,
        Command::HelpToggle,
        Command::BookmarksToggle,
    ] {
        v.execute(c);
    }
    assert_eq!(v.state(), &before, "뒤의 그림이 움직이지 않는다");
    assert!(!v.help_open() && v.rename_dialog().is_none() && v.bookmark_cursor().is_none());
    v.execute(Command::ConvertClose);
    // 도움말이 떠 있으면 열리지 않는다.
    v.execute(Command::HelpToggle);
    assert!(!v.convert_can_open());
    v.execute(Command::ConvertOpen);
    assert!(!v.convert_open());
    v.execute(Command::HelpClose);
    assert!(v.convert_can_open());
}

#[test]
fn the_convert_dialog_opens_even_without_an_image_so_files_can_be_dropped_in() {
    let mut v = Viewer::new();
    assert!(v.convert_can_open());
    v.execute(Command::ConvertOpen);
    assert!(v.convert_open());
}
