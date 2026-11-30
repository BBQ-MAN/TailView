use super::*;
use crate::testutil::TempDir;
use std::ffi::OsString;

fn full() -> Settings {
    Settings {
        lang: Some(Lang::En),
        dark_mode: false,
        background: Some([0x12, 0xab, 0xef]),
        zoom: ZoomMode::FitWidth,
        cache_bytes: 1024 * MIB,
        max_buffer_bytes: 512 * MIB,
        max_pixels: 100_000_000,
        sort: Sort {
            key: SortKey::Date,
            descending: true,
        },
        recent_enabled: true,
        recent: vec!["/p/사진 모음".into(), "/q/b=c".into()],
        last_seen: vec![
            ("/p/사진 모음".into(), "한글 이름 10.png".into()),
            ("/q/b=c".into(), "x.jpg".into()),
        ],
        window: Some((1280, 720)),
        ..Settings::default()
    }
}

#[test]
fn defaults_are_korean_following_the_os_with_512_mib_cache() {
    let s = Settings::default();
    assert_eq!(
        (s.version, s.lang, s.cache_bytes),
        (1, None, 512 * MIB),
        "저장된 언어가 없으면 OS를 따른다"
    );
    assert!(s.dark_mode && s.recent_enabled && s.recent.is_empty());
    assert_eq!(
        (s.zoom, s.sort, s.window, s.background),
        (ZoomMode::Fit, Sort::default(), None, None)
    );
    assert_eq!(s.limits(), Limits::default());
}

#[test]
fn every_field_survives_a_text_round_trip() {
    let s = full();
    assert_eq!(Settings::parse(&s.to_text()), s);
    // 기본값도 왕복한다.
    assert_eq!(
        Settings::parse(&Settings::default().to_text()),
        Settings::default()
    );
}

#[test]
fn a_round_trip_through_a_real_file_keeps_everything_and_replaces_the_old_file() {
    let dir = TempDir::new();
    let target = dir.path().join("tailview");
    assert_eq!(
        load_from(&target),
        Settings::default(),
        "파일이 없으면 기본값"
    );
    save_to(&target, &full()).unwrap();
    assert_eq!(load_from(&target), full());
    let mut second = full();
    second.zoom = ZoomMode::Actual;
    save_to(&target, &second).unwrap();
    assert_eq!(load_from(&target), second);
    // 임시 파일이 남지 않는다.
    let names: Vec<String> = std::fs::read_dir(&target)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["settings.txt".to_owned()]);
}

#[test]
fn concurrent_saves_never_leave_a_torn_file() {
    let dir = TempDir::new();
    let target = dir.path().join("t");
    std::thread::scope(|sc| {
        for i in 0..8u64 {
            let target = &target;
            sc.spawn(move || {
                let mut s = full();
                s.cache_bytes = (128 + i) * MIB;
                for _ in 0..10 {
                    save_to(target, &s).unwrap();
                    let read = load_from(target);
                    assert!(
                        read.cache_bytes >= 128 * MIB && read.recent.len() == 2,
                        "{read:?}"
                    );
                }
            });
        }
    });
    assert_eq!(load_from(&target).recent.len(), 2);
}

#[test]
fn a_leftover_temp_file_from_a_crash_is_ignored_and_the_old_settings_stay() {
    let dir = TempDir::new();
    let target = dir.path().join("t");
    save_to(&target, &full()).unwrap();
    std::fs::write(
        target.join("settings.txt.tmp-1-0"),
        "version = 1\nlang = ko\ncache_bytes = ",
    )
    .unwrap();
    assert_eq!(load_from(&target), full());
}

#[test]
fn corrupt_files_give_defaults() {
    let dir = TempDir::new();
    let target = dir.path().to_path_buf();
    let cases: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"\0\0\0\0".to_vec(),
        vec![0xFF, 0xFE, 0x00, 0x80],
        b"version = 1\nlang".to_vec(),
        b"garbage without any equals sign".to_vec(),
        vec![b'a'; MAX_TEXT_BYTES * 3],
    ];
    for (i, bytes) in cases.iter().enumerate() {
        std::fs::write(target.join("settings.txt"), bytes).unwrap();
        assert_eq!(load_from(&target), Settings::default(), "case {i}");
    }
    // 폴더가 파일 자리에 있어도(읽기 실패) 기본값.
    std::fs::remove_file(target.join("settings.txt")).unwrap();
    std::fs::create_dir(target.join("settings.txt")).unwrap();
    assert_eq!(load_from(&target), Settings::default());
}

#[test]
fn an_unknown_version_or_a_missing_version_gives_defaults_even_with_valid_looking_lines() {
    for t in [
        "version = 2\nlang = en\nzoom = actual",
        "lang = en\nzoom = actual",
        "version = x\nzoom = actual",
        "version = 1\nversion = 9\nzoom = actual",
    ] {
        assert_eq!(Settings::parse(t), Settings::default(), "{t:?}");
    }
    assert_eq!(
        Settings::parse("version = 1\nversion = 1\nlang = en").lang,
        Some(Lang::En),
        "마지막 값이 이긴다"
    );
}

#[test]
fn invalid_values_fall_back_per_field_without_touching_the_rest() {
    let s = Settings::parse(
        "version=1\nlang=fr\ndark_mode=maybe\nbackground=red\nzoom=huge\ncache_bytes=abc\nmax_pixels=-5\nmax_buffer_bytes=\nsort=weird\nsort_descending=2\nrecent_enabled=perhaps\nwindow=axb\nzoom_extra=1\n",
    );
    assert_eq!(s, Settings::default());
    // 한 항목이 틀려도 나머지는 산다.
    let s =
        Settings::parse("version=1\nzoom=actual\nbackground=#zzzzzz\nsort=size\nwindow=640x480");
    assert_eq!(
        (s.zoom, s.sort.key, s.window, s.background),
        (ZoomMode::Actual, SortKey::Size, Some((640, 480)), None)
    );
}

#[test]
fn limits_are_clamped_when_read() {
    let s = Settings::parse(
        "version=1\ncache_bytes=1\nmax_pixels=99999999999999\nmax_buffer_bytes=99999999999999\nwindow=1x99999",
    );
    assert_eq!(s.cache_bytes, 128 * MIB);
    assert_eq!(s.max_pixels, Limits::default().max_pixels());
    assert_eq!(s.max_buffer_bytes, ABSOLUTE_BUFFER_CAP);
    assert_eq!(
        s.window,
        Some((200, 16_384)),
        "창 크기도 허용 범위로 깎는다"
    );
    assert_eq!(
        Settings::parse("version=1\ncache_bytes=99999999999999").cache_bytes,
        4096 * MIB
    );
    // 버퍼 상한은 사용자 설정으로만 1 GiB까지 올라간다.
    assert_eq!(s.limits().max_buffer_bytes(), ABSOLUTE_BUFFER_CAP);
}

#[test]
fn valid_text_is_read_and_unknown_keys_and_comments_are_ignored() {
    let s = Settings::parse(
        "version = 1\nlang = EN\ncache_bytes = 1073741824\nmax_pixels = 1000000\n# note = x\nunknown = 5\ndark_mode = off\nbackground = #1C1C1C\n",
    );
    assert_eq!(s.lang, Some(Lang::En));
    assert_eq!(s.cache_bytes, 1024 * MIB);
    assert_eq!(s.limits().max_pixels(), 1_000_000);
    assert!(!s.dark_mode);
    assert_eq!(s.background, Some([0x1c, 0x1c, 0x1c]));
    // BOM이 붙어도 읽는다.
    assert_eq!(
        Settings::parse("\u{feff}version = 1\nlang = en").lang,
        Some(Lang::En)
    );
}

#[test]
fn garbage_and_huge_text_give_defaults() {
    for t in ["", "\0\0\0", "====\n=\nversion"] {
        assert_eq!(Settings::parse(t), Settings::default(), "{t:?}");
    }
    assert_eq!(
        Settings::parse(&"a=b\n".repeat(100_000)),
        Settings::default()
    );
}

// ---- 최근 폴더·마지막 본 이미지(#A8) ------------------------------------------------------------------

#[test]
fn recent_folders_are_newest_first_deduplicated_and_capped() {
    let mut s = Settings::default();
    for i in 0..15 {
        s.remember_folder(Path::new(&format!("/p/{i}")));
    }
    s.remember_folder(Path::new("/p/10")); // 다시 보면 맨 앞으로
    assert_eq!(s.recent.len(), MAX_RECENT);
    assert_eq!(s.recent.first(), Some(&PathBuf::from("/p/10")));
    assert_eq!(
        s.recent
            .iter()
            .filter(|p| p.as_path() == Path::new("/p/10"))
            .count(),
        1
    );
    assert!(
        !s.recent.contains(&PathBuf::from("/p/0")),
        "오래된 것은 밀려난다"
    );
}

#[test]
fn last_seen_is_per_folder_replaces_in_place_and_is_capped() {
    let mut s = Settings::default();
    s.remember_seen(Path::new("/a"), "1.png");
    s.remember_seen(Path::new("/b"), "2.png");
    s.remember_seen(Path::new("/a"), "3.png");
    assert_eq!(s.last_seen_in(Path::new("/a")), Some("3.png"));
    assert_eq!(s.last_seen_in(Path::new("/b")), Some("2.png"));
    assert_eq!(s.last_seen_in(Path::new("/c")), None);
    assert_eq!(s.last_seen.len(), 2);
    for i in 0..300 {
        s.remember_seen(Path::new(&format!("/d/{i}")), "x.png");
    }
    assert_eq!(s.last_seen.len(), MAX_LAST_SEEN);
}

#[test]
fn turning_history_off_stops_recording_clears_it_and_never_saves_paths() {
    let mut s = full();
    s.set_recent_enabled(false);
    assert!(s.recent.is_empty() && s.last_seen.is_empty());
    s.remember_folder(Path::new("/p/new"));
    s.remember_seen(Path::new("/p/new"), "a.png");
    assert!(s.recent.is_empty() && s.last_seen.is_empty());
    let text = s.to_text();
    assert!(
        !text.contains("/p/") && !text.contains("recent = ") && !text.contains("last_seen"),
        "{text}"
    );
    // 옛 파일에 기록이 남아 있어도 끈 설정으로 읽으면 버린다.
    let old = full()
        .to_text()
        .replace("recent_enabled = true", "recent_enabled = false");
    let read = Settings::parse(&old);
    assert!(!read.recent_enabled && read.recent.is_empty() && read.last_seen.is_empty());
}

#[test]
fn paths_that_cannot_be_written_on_a_line_are_skipped_not_corrupting_the_file() {
    let mut s = Settings::default();
    for bad in ["/a\nversion = 2", "/a\r/b", "/ spaced ", "", "/tab\there"] {
        s.remember_folder(Path::new(bad));
        s.remember_seen(Path::new("/ok"), bad);
        s.remember_seen(Path::new(bad), "a.png");
    }
    s.remember_seen(Path::new("/ok"), "dir/name.png");
    assert!(s.recent.is_empty() && s.last_seen.is_empty(), "{s:?}");
    // 손으로 넣은 나쁜 값도 저장·읽기 때 걸러진다.
    s.recent = vec!["/a\nversion = 2".into(), "/fine".into()];
    let read = Settings::parse(&s.to_text());
    assert_eq!(read.recent, vec![PathBuf::from("/fine")]);
    let hostile = "version = 1\nrecent = /x\nrecent = /x\nlast_seen = /f\t../../etc/passwd\nlast_seen = /g\tn.png\nlast_seen = notab\n";
    let read = Settings::parse(hostile);
    assert_eq!(read.recent, vec![PathBuf::from("/x")], "중복 제거");
    assert_eq!(
        read.last_seen,
        vec![(PathBuf::from("/g"), "n.png".to_owned())],
        "경로 구분자가 든 파일 이름·탭 없는 줄은 버린다"
    );
}

#[cfg(unix)]
#[test]
fn non_utf8_paths_are_not_saved_lossily() {
    use std::os::unix::ffi::OsStringExt;
    let mut s = Settings::default();
    let weird = PathBuf::from(OsString::from_vec(vec![b'/', b'a', 0xFF, 0xFE]));
    s.remember_folder(&weird);
    assert!(s.recent.is_empty());
    s.recent.push(weird);
    assert!(
        !s.to_text().contains("recent = "),
        "손실 변환한 글자열을 경로로 저장하지 않는다"
    );
}

#[test]
fn history_longer_than_the_caps_in_a_file_is_cut_when_read() {
    let mut text = String::from("version = 1\n");
    for i in 0..50 {
        text.push_str(&format!("recent = /r/{i}\n"));
    }
    for i in 0..500 {
        text.push_str(&format!("last_seen = /l/{i}\tf.png\n"));
    }
    let s = Settings::parse(&text);
    assert_eq!(
        (s.recent.len(), s.last_seen.len()),
        (MAX_RECENT, MAX_LAST_SEEN)
    );
}

// ---- 저장 위치와 경로 유출(S10) -----------------------------------------------------------------------

fn env_of(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
    move |k| {
        pairs
            .iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| OsString::from(*v))
    }
}

#[test]
fn the_thumbnail_cache_lives_in_the_cache_location_not_in_the_roaming_settings_folder() {
    use super::thumbs_dir_for;
    let p = |s: &str| PathBuf::from(s);
    // macOS: ~/Library/Caches(Time Machine 백업·동기화 대상이 아니다).
    let mac = env_of(&[("HOME", "/Users/me")]);
    assert_eq!(
        thumbs_dir_for(Os::MacOs, &mac),
        Some(p("/Users/me/Library/Caches/tailview/thumbs"))
    );
    // Windows: %LOCALAPPDATA%(로밍하지 않는다). %APPDATA%만 있으면 그곳을 쓰지 않고 디스크 캐시 없이 산다.
    let win = env_of(&[
        ("LOCALAPPDATA", "C:\\Users\\me\\AppData\\Local"),
        ("APPDATA", "C:\\Users\\me\\AppData\\Roaming"),
    ]);
    let got = thumbs_dir_for(Os::Windows, &win).unwrap();
    assert!(got.starts_with("C:\\Users\\me\\AppData\\Local"), "{got:?}");
    assert!(got.ends_with("tailview/thumbs") || got.ends_with("tailview\\thumbs"));
    assert_eq!(
        thumbs_dir_for(
            Os::Windows,
            &env_of(&[("APPDATA", "C:\\Users\\me\\AppData\\Roaming")])
        ),
        None
    );
    assert_eq!(
        thumbs_dir_for(Os::Windows, &env_of(&[("LOCALAPPDATA", "Local")])),
        None,
        "상대 경로는 거부"
    );
    // 그 밖: $XDG_CACHE_HOME, 없으면 ~/.cache.
    assert_eq!(
        thumbs_dir_for(
            Os::Other,
            &env_of(&[("XDG_CACHE_HOME", "/x/cache"), ("HOME", "/h")])
        ),
        Some(p("/x/cache/tailview/thumbs"))
    );
    assert_eq!(
        thumbs_dir_for(Os::Other, &env_of(&[("HOME", "/h")])),
        Some(p("/h/.cache/tailview/thumbs"))
    );
    assert_eq!(thumbs_dir_for(Os::MacOs, &env_of(&[])), None);
}

#[test]
fn the_settings_dir_override_also_moves_the_thumbnail_cache_for_isolated_runs() {
    use super::thumbs_dir_for;
    for os in [Os::MacOs, Os::Windows, Os::Other] {
        let env = env_of(&[("TAILVIEW_SETTINGS_DIR", "/tmp/iso"), ("HOME", "/Users/me")]);
        let env = if os == Os::Windows {
            env_of(&[("TAILVIEW_SETTINGS_DIR", "C:\\iso")])
        } else {
            env
        };
        let got = thumbs_dir_for(os, &env).unwrap();
        assert!(
            got.ends_with("thumbs") && !got.to_string_lossy().contains("Caches"),
            "{got:?}"
        );
        assert_eq!(got.parent(), settings_dir_for(os, &env).as_deref());
    }
}

#[test]
fn the_settings_folder_follows_each_operating_system() {
    let mac = settings_dir_for(Os::MacOs, &env_of(&[("HOME", "/Users/me")]));
    assert_eq!(
        mac,
        Some(PathBuf::from(
            "/Users/me/Library/Application Support/tailview"
        ))
    );
    let win = settings_dir_for(
        Os::Windows,
        &env_of(&[("APPDATA", "C:\\Users\\me\\AppData\\Roaming")]),
    )
    .unwrap();
    assert_eq!(win.file_name().and_then(|n| n.to_str()), Some("tailview"));
    assert!(
        win.to_string_lossy()
            .starts_with("C:\\Users\\me\\AppData\\Roaming")
    );
    let xdg = settings_dir_for(
        Os::Other,
        &env_of(&[("XDG_CONFIG_HOME", "/x/cfg"), ("HOME", "/h")]),
    );
    assert_eq!(xdg, Some(PathBuf::from("/x/cfg/tailview")));
    let home = settings_dir_for(Os::Other, &env_of(&[("HOME", "/h")]));
    assert_eq!(home, Some(PathBuf::from("/h/.config/tailview")));
}

#[test]
fn missing_empty_or_relative_environment_gives_no_settings_folder() {
    assert_eq!(settings_dir_for(Os::MacOs, &env_of(&[])), None);
    assert_eq!(settings_dir_for(Os::MacOs, &env_of(&[("HOME", "")])), None);
    assert_eq!(
        settings_dir_for(Os::MacOs, &env_of(&[("HOME", "relative/dir")])),
        None,
        "상대 경로면 작업 폴더에 쓰게 된다"
    );
    assert_eq!(
        settings_dir_for(Os::Windows, &env_of(&[("APPDATA", "Roaming")])),
        None
    );
    assert_eq!(
        settings_dir_for(Os::Windows, &env_of(&[("HOME", "/Users/me")])),
        None,
        "Windows는 APPDATA만"
    );
    assert_eq!(
        settings_dir_for(
            Os::Other,
            &env_of(&[("XDG_CONFIG_HOME", "rel"), ("HOME", "/h")])
        ),
        Some(PathBuf::from("/h/.config/tailview"))
    );
}

#[test]
fn a_save_failure_reports_no_path_and_does_not_panic() {
    let dir = TempDir::new();
    // 부모 자리에 파일이 있어 폴더를 만들 수 없다.
    let blocker = dir.write("blocker", b"x");
    let target = blocker.join("sub");
    let err = save_to(&target, &Settings::default()).unwrap_err();
    assert_eq!(err.kind, crate::error::ErrorKind::Io);
    let shown = format!("{err:?} {}", err.message(Lang::Ko));
    assert!(
        !shown.contains(dir.path().to_string_lossy().as_ref()),
        "경로가 새지 않는다: {shown}"
    );
    assert!(!shown.contains("blocker"), "{shown}");
}

#[test]
fn saved_text_contains_only_known_keys_and_the_users_own_history() {
    let text = full().to_text();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let key = line.split('=').next().unwrap().trim();
        assert!(
            [
                "version",
                "bind",
                "remember_window",
                "window_pos",
                "renderer",
                "extra_ext",
                "ignore_ext",
                "slideshow_interval",
                "slideshow_loop",
                "slideshow_order",
                "slideshow_wait_anim",
                "slideshow_progress",
                "group_files",
                "library_1",
                "library_2",
                "library_3",
                "library_4",
                "library_mode",
                "group_priority",
                "editor",
                "stretch_small",
                "pause_at_fit",
                "center_large",
                "alpha_mode",
                "display_profile",
                "alpha_solid",
                "upscale",
                "sharpen",
                "color_mode",
                "remember_adjust",
                "adjust_invert",
                "adjust_grayscale",
                "adjust_sepia",
                "adjust_gamma",
                "adjust_brightness",
                "adjust_contrast",
                "adjust_saturation",
                "adjust_channel",
                "checker_light",
                "checker_dark",
                "zoom_controls",
                "scrollbars",
                "title_details",
                "spread",
                "spread_rtl",
                "spread_cover_alone",
                "webtoon",
                "webtoon_gap",
                "webtoon_width",
                "meta_summary",
                "keep_sort",
                "watch_folder",
                "thumb_disk_cache",
                "thumb_strip",
                "wheel_percent",
                "name_encoding",
                "lang",
                "dark_mode",
                "background",
                "zoom",
                "cache_bytes",
                "max_buffer_bytes",
                "max_pixels",
                "sort",
                "sort_descending",
                "recent_enabled",
                "window",
                "recent",
                "last_seen",
                "convert_format",
                "convert_quality",
                "convert_resize",
                "convert_upscale",
                "convert_pad",
                "convert_copy_exif",
                "convert_prefix",
                "convert_suffix",
                "convert_on_exists"
            ]
            .contains(&key),
            "{line}"
        );
    }
    assert!(text.len() < MAX_TEXT_BYTES, "{}", text.len());
    // 기본 설정에는 경로가 전혀 없다.
    assert!(!Settings::default().to_text().contains('/'));
}

#[test]
fn view_options_round_trip_through_the_text_form() {
    let mut s = Settings {
        dark_mode: false,
        background: Some([1, 2, 3]),
        ..Settings::default()
    };
    let changed = crate::view::ViewOptions {
        stretch_small: true,
        pause_at_fit: false,
        center_large: false,
        alpha: crate::view::AlphaMode::Checker,
        checker_light: [250, 251, 252],
        checker_dark: [10, 11, 12],
        zoom_controls: true,
        scrollbars: true,
        title_details: false,
        wheel_percent: 200,
        meta_summary: true,
        keep_sort: false,
        watch_folder: false,
        thumb_disk_cache: false,
        thumb_strip: true,
        ..s.view_options()
    };
    assert!(s.set_view_options(&changed));
    assert!(!s.set_view_options(&changed), "같은 값이면 바뀌지 않음");
    let back = Settings::parse(&s.to_text());
    assert_eq!(back.view_options(), changed);
    assert_eq!(back, s);
}

#[test]
fn borderless_is_a_session_value_and_never_saved() {
    let mut s = Settings::default();
    let o = crate::view::ViewOptions {
        borderless: true,
        ..s.view_options()
    };
    s.set_view_options(&o);
    assert!(!s.view_options().borderless);
    assert!(!s.to_text().contains("borderless"));
}

#[test]
fn broken_view_option_values_fall_back_item_by_item() {
    let s = Settings::parse(
        "version = 1\nstretch_small = maybe\ncheckers = on\nchecker_light = #12\n\
         wheel_percent = 99999\ncenter_large = off\npause_at_fit = 0\n",
    );
    let d = Settings::default().view_options();
    assert_eq!(
        s.view.stretch_small, d.stretch_small,
        "잘못된 불리언은 기본값"
    );
    assert_eq!(s.view.checker_light, d.checker_light, "잘못된 색은 기본값");
    assert_eq!(
        s.view.wheel_percent, 400,
        "휠 속도는 가장 가까운 허용 단계로"
    );
    assert!(!s.view.center_large && !s.view.pause_at_fit);
    let low = Settings::parse("version = 1\nwheel_percent = 60\n");
    assert_eq!(low.view.wheel_percent, 50);
}

// ---- 읽기 실패가 사용자 파일을 덮어쓰지 않는다(M3 수정 2회차 #2) --------------------------------------------

fn file_of(dir: &Path) -> PathBuf {
    dir.join("settings.txt")
}

fn bak_of(dir: &Path) -> PathBuf {
    dir.join("settings.txt.bak")
}

fn unusable_files() -> Vec<(&'static str, Vec<u8>)> {
    let mut big = b"version = 1\nlang = en\n".to_vec();
    big.resize(MAX_TEXT_BYTES + 1, b'#');
    vec![
        ("비 UTF-8", vec![b'v', 0xFF, 0xFE, 0x80]),
        ("64 KiB 초과", big),
        ("낯선 버전", b"version = 2\nlang = en\n".to_vec()),
        ("버전 없음", b"lang = en\nzoom = actual\n".to_vec()),
        ("빈 파일", Vec::new()),
    ]
}

#[test]
fn a_missing_file_is_a_normal_first_run_and_makes_no_backup() {
    let dir = TempDir::new();
    let (s, can_save) = load_session(dir.path());
    assert_eq!((s, can_save), (Settings::default(), true));
    assert!(!bak_of(dir.path()).exists());
    // 폴더 자체가 없어도 같다.
    let (s, can_save) = load_session(&dir.path().join("none"));
    assert_eq!((s, can_save), (Settings::default(), true));
}

#[test]
fn a_good_file_is_loaded_and_left_alone() {
    let dir = TempDir::new();
    save_to(dir.path(), &full()).unwrap();
    let (s, can_save) = load_session(dir.path());
    assert_eq!((s, can_save), (full(), true));
    assert!(!bak_of(dir.path()).exists());
}

#[test]
fn every_kind_of_unusable_file_is_moved_to_bak_with_its_bytes_before_any_save() {
    for (what, bytes) in unusable_files() {
        let dir = TempDir::new();
        std::fs::write(file_of(dir.path()), &bytes).unwrap();
        let (s, can_save) = load_session(dir.path());
        assert_eq!((s, can_save), (Settings::default(), true), "{what}");
        assert_eq!(std::fs::read(bak_of(dir.path())).unwrap(), bytes, "{what}");
        assert!(!file_of(dir.path()).exists(), "{what}: 원본 자리는 비었다");
        // 이제 저장해도 사용자 원본은 .bak에 그대로다.
        save_to(dir.path(), &Settings::default()).unwrap();
        assert_eq!(std::fs::read(bak_of(dir.path())).unwrap(), bytes, "{what}");
    }
}

#[test]
fn when_the_backup_cannot_be_made_saving_is_off_and_the_original_stays() {
    for (what, bytes) in unusable_files() {
        let dir = TempDir::new();
        std::fs::write(file_of(dir.path()), &bytes).unwrap();
        // 이미 .bak이 있으면(이전 원본 보호) 덮어쓰지 않고 이 세션 저장을 끈다.
        std::fs::write(bak_of(dir.path()), b"older backup").unwrap();
        let (s, can_save) = load_session(dir.path());
        assert_eq!((s, can_save), (Settings::default(), false), "{what}");
        assert_eq!(std::fs::read(file_of(dir.path())).unwrap(), bytes, "{what}");
        assert_eq!(std::fs::read(bak_of(dir.path())).unwrap(), b"older backup");
    }
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_for_permission_is_preserved_not_replaced() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new();
    save_to(dir.path(), &full()).unwrap();
    let f = file_of(dir.path());
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::File::open(&f).is_ok() {
        // root 등 권한을 무시하는 환경에서는 이 실패 종류를 만들 수 없다.
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
        return;
    }
    let (s, can_save) = load_session(dir.path());
    assert_eq!((s, can_save), (Settings::default(), true));
    std::fs::set_permissions(bak_of(dir.path()), std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        Settings::parse(&std::fs::read_to_string(bak_of(dir.path())).unwrap()),
        full(),
        "읽을 수 없던 원본이 .bak에 그대로 있다"
    );
}

#[test]
fn a_file_replaced_by_a_directory_is_unusable_and_never_overwritten() {
    let dir = TempDir::new();
    std::fs::create_dir(file_of(dir.path())).unwrap();
    std::fs::create_dir(bak_of(dir.path())).unwrap();
    let (s, can_save) = load_session(dir.path());
    assert_eq!((s, can_save), (Settings::default(), false));
    assert!(file_of(dir.path()).is_dir());
}

#[test]
fn text_over_the_cap_is_rejected_at_exactly_one_byte_over_and_read_at_the_cap() {
    let head = "version = 1\nlang = en\n";
    let pad = |n: usize| format!("{head}{}", "#".repeat(n - head.len()));
    assert_eq!(Settings::parse(&pad(MAX_TEXT_BYTES)).lang, Some(Lang::En));
    assert_eq!(
        Settings::parse(&pad(MAX_TEXT_BYTES + 1)),
        Settings::default()
    );
    assert!(Settings::try_parse(&pad(MAX_TEXT_BYTES + 1)).is_none());
    // 파일에서도 한 바이트 넘으면 읽지 않는다(`take(MAX + 1)`이 그 한 바이트를 보게 한다).
    let dir = TempDir::new();
    std::fs::write(file_of(dir.path()), pad(MAX_TEXT_BYTES)).unwrap();
    assert_eq!(load_from(dir.path()).lang, Some(Lang::En));
    std::fs::write(file_of(dir.path()), pad(MAX_TEXT_BYTES + 1)).unwrap();
    assert_eq!(load_from(dir.path()), Settings::default());
}

#[test]
fn written_text_never_exceeds_the_cap_and_keeps_every_scalar_while_history_is_trimmed() {
    let long = |c: char| format!("/{}", c.to_string().repeat(MAX_PATH_BYTES - 2));
    let s = Settings {
        recent: ('a'..='j').map(|c| PathBuf::from(long(c))).collect(),
        last_seen: ('a'..='z')
            .cycle()
            .take(MAX_LAST_SEEN)
            .enumerate()
            .map(|(i, c)| (PathBuf::from(format!("{}{i}", long(c))), "n.png".to_owned()))
            .collect(),
        ..full()
    };
    let text = s.to_text();
    assert!(text.len() <= MAX_TEXT_BYTES, "{} bytes", text.len());
    let back = Settings::parse(&text);
    assert_ne!(back, Settings::default(), "읽을 수 있는 파일이어야 한다");
    let scalars = |s: &Settings| {
        (
            s.lang,
            s.dark_mode,
            s.background,
            s.zoom,
            s.cache_bytes,
            s.sort,
            s.window,
            s.view,
        )
    };
    assert_eq!(scalars(&back), scalars(&s), "설정 값은 줄이지 않는다");
    assert_eq!(back.recent, s.recent, "최근 폴더(41 KB)는 먼저 들어간다");
    assert!(!back.last_seen.is_empty() && back.last_seen.len() < s.last_seen.len());
    assert_eq!(
        back.last_seen.first(),
        s.last_seen.first(),
        "새것이 먼저 남는다"
    );
    // 줄인 파일도 다시 읽고 다시 쓰면 같은 글이다(안정).
    assert_eq!(back.to_text(), text);
}

// ---- 다른 프로세스가 바꾼 필드는 합쳐 쓴다 -------------------------------------------------------------------

#[test]
fn saving_merges_fields_another_process_changed_and_keeps_ours() {
    let dir = TempDir::new();
    let base = Settings::default();
    // 다른 창이 다크 모드·확대 방식을 바꿔 저장했다.
    let other = Settings {
        dark_mode: false,
        zoom: ZoomMode::Actual,
        ..Settings::default()
    };
    save_to(dir.path(), &other).unwrap();
    // 우리는 정렬만 바꿨다.
    let mine = Settings {
        sort: Sort {
            key: SortKey::Size,
            descending: false,
        },
        ..base.clone()
    };
    save_merged(dir.path(), &mine, &base).unwrap();
    let got = load_from(dir.path());
    assert!(
        !got.dark_mode && got.zoom == ZoomMode::Actual,
        "남이 바꾼 것"
    );
    assert_eq!(got.sort.key, SortKey::Size, "우리가 바꾼 것");
}

#[test]
fn when_both_changed_the_same_field_ours_wins() {
    let dir = TempDir::new();
    let base = Settings::default();
    save_to(
        dir.path(),
        &Settings {
            dark_mode: false,
            ..base.clone()
        },
    )
    .unwrap();
    let mine = Settings {
        background: Some([1, 2, 3]),
        dark_mode: true,
        ..base.clone()
    };
    // dark_mode는 우리가 base와 같으니 남의 값이, background는 우리 값이.
    save_merged(dir.path(), &mine, &base).unwrap();
    let got = load_from(dir.path());
    assert_eq!((got.dark_mode, got.background), (false, Some([1, 2, 3])));
    let base2 = Settings {
        dark_mode: false,
        ..base.clone()
    };
    let mine2 = Settings {
        dark_mode: true,
        ..base2.clone()
    };
    save_merged(dir.path(), &mine2, &base2).unwrap();
    assert!(
        load_from(dir.path()).dark_mode,
        "base와 다르게 바꾼 우리 값"
    );
}

#[test]
fn histories_are_united_with_ours_first_and_adopted_when_we_changed_nothing() {
    let dir = TempDir::new();
    let base = Settings::default();
    let mut other = base.clone();
    other.remember_folder(Path::new("/other"));
    other.remember_seen(Path::new("/other"), "o.png");
    other.remember_seen(Path::new("/mine"), "theirs.png");
    save_to(dir.path(), &other).unwrap();
    // 우리가 안 바꿨으면 남의 기록을 그대로 쓴다.
    save_merged(dir.path(), &base, &base).unwrap();
    assert_eq!(load_from(dir.path()).recent, vec![PathBuf::from("/other")]);
    // 우리도 바꿨으면 합친다(우리 것이 먼저, 같은 폴더는 우리 이름).
    let base = Settings::default();
    let mut mine = base.clone();
    mine.remember_folder(Path::new("/mine"));
    mine.remember_seen(Path::new("/mine"), "ours.png");
    save_to(dir.path(), &other).unwrap();
    save_merged(dir.path(), &mine, &base).unwrap();
    let got = load_from(dir.path());
    assert_eq!(
        got.recent,
        vec![PathBuf::from("/mine"), PathBuf::from("/other")]
    );
    assert_eq!(got.last_seen_in(Path::new("/mine")), Some("ours.png"));
    assert_eq!(got.last_seen_in(Path::new("/other")), Some("o.png"));
}

#[test]
fn saving_over_a_file_that_became_unusable_backs_it_up_first() {
    let dir = TempDir::new();
    std::fs::write(file_of(dir.path()), b"version = 7\nsomething = precious\n").unwrap();
    save_merged(dir.path(), &Settings::default(), &Settings::default()).unwrap();
    assert_eq!(
        std::fs::read(bak_of(dir.path())).unwrap(),
        b"version = 7\nsomething = precious\n"
    );
    assert_eq!(load_from(dir.path()), Settings::default());
    // 백업을 못 만들면 저장하지 않고 오류(원본 보존).
    std::fs::write(file_of(dir.path()), b"version = 7\nsecond = precious\n").unwrap();
    assert!(save_merged(dir.path(), &Settings::default(), &Settings::default()).is_err());
    assert_eq!(
        std::fs::read(file_of(dir.path())).unwrap(),
        b"version = 7\nsecond = precious\n"
    );
}

#[test]
fn the_settings_dir_variable_wins_on_every_os_and_must_be_absolute() {
    static SET: &[(&str, &str)] = &[
        ("TAILVIEW_SETTINGS_DIR", "/tmp/iso"),
        ("HOME", "/Users/u"),
        ("APPDATA", "C:\\Users\\u\\AppData\\Roaming"),
    ];
    let env = env_of(SET);
    for os in [Os::MacOs, Os::Other] {
        assert_eq!(
            settings_dir_for(os, &env),
            Some(PathBuf::from("/tmp/iso")),
            "{os:?}"
        );
        assert_eq!(
            settings_dir_override(os, &env),
            Some(PathBuf::from("/tmp/iso"))
        );
    }
    static WIN: &[(&str, &str)] = &[("TAILVIEW_SETTINGS_DIR", "D:\\iso"), ("APPDATA", "C:\\a")];
    assert_eq!(
        settings_dir_for(Os::Windows, &env_of(WIN)),
        Some(PathBuf::from("D:\\iso"))
    );
    // 상대 경로·빈 값은 무시한다(작업 폴더에 쓰지 않는다): 우선 지정이 없는 것으로 보고 OS 위치로 돌아간다.
    static REL: &[(&str, &str)] = &[("TAILVIEW_SETTINGS_DIR", "iso"), ("HOME", "/Users/u")];
    assert_eq!(settings_dir_override(Os::MacOs, &env_of(REL)), None);
    assert_eq!(
        settings_dir_for(Os::MacOs, &env_of(REL)),
        Some(PathBuf::from(
            "/Users/u/Library/Application Support/tailview"
        ))
    );
    static NONE: &[(&str, &str)] = &[("HOME", "/Users/u")];
    assert_eq!(settings_dir_override(Os::MacOs, &env_of(NONE)), None);
}

#[test]
fn the_archive_name_encoding_is_saved_loaded_and_bad_values_fall_back_to_auto() {
    use crate::archive::NameEncoding;
    let mut s = Settings::default();
    assert_eq!(s.view.name_encoding, NameEncoding::Auto);
    for e in NameEncoding::ALL {
        s.view.name_encoding = e;
        let back = Settings::parse(&s.to_text());
        assert_eq!(back.view.name_encoding, e);
        // 뷰어로 오가도 보존된다.
        assert_eq!(back.view_options().name_encoding, e);
    }
    for bad in [
        "name_encoding = utf-16",
        "name_encoding =",
        "name_encoding = CP949 ",
    ] {
        let t = format!("version = {SETTINGS_VERSION}\n{bad}\n");
        let got = Settings::parse(&t).view.name_encoding;
        assert!(
            matches!(got, NameEncoding::Auto | NameEncoding::Cp949),
            "{bad}"
        );
    }
    let t = format!("version = {SETTINGS_VERSION}\nname_encoding = utf-16\n");
    assert_eq!(Settings::parse(&t).view.name_encoding, NameEncoding::Auto);
}

#[test]
fn the_spread_options_are_saved_loaded_default_off_and_bad_values_fall_back_item_by_item() {
    let mut s = Settings::default();
    assert!(!s.view.spread && !s.view.rtl && !s.view.cover_alone);
    s.view.spread = true;
    s.view.rtl = true;
    let back = Settings::parse(&s.to_text());
    assert!(back.view.spread && back.view.rtl && !back.view.cover_alone);
    let o = back.view_options();
    assert!(
        o.spread && o.rtl && !o.cover_alone,
        "뷰어로 오가도 보존된다"
    );
    // 잘못된 값은 항목별로 기본값(꺼짐), 다른 항목은 영향이 없다.
    let t = format!(
        "version = {SETTINGS_VERSION}\nspread = maybe\nspread_rtl = true\nspread_cover_alone = 7\n"
    );
    let got = Settings::parse(&t).view;
    assert!(!got.spread && got.rtl && !got.cover_alone, "{got:?}");
}

#[test]
fn file_management_settings_round_trip_and_default_to_safe_values() {
    use crate::editor::EditorEntry;
    let d = Settings::default();
    assert!(!d.view.group_files && !d.files.library_move);
    assert!(d.files.library.iter().all(Option::is_none) && d.files.editors.is_empty());
    let mut s = Settings::default();
    s.files.library = [
        Some("/사진/보관 1".into()),
        None,
        Some("/b".into()),
        Some("/d d".into()),
    ];
    s.files.library_move = true;
    s.files.group_priority = vec!["png".into(), "jpg".into(), "cr2".into()];
    s.files.editors = vec![
        EditorEntry {
            name: "그림판 Pro".into(),
            exe: "/usr/bin/ed".into(),
            args: "--open {file}".into(),
        },
        EditorEntry {
            name: "인자 없음".into(),
            exe: "/usr/bin/ed2".into(),
            args: String::new(),
        },
    ];
    s.view.group_files = true;
    let back = Settings::parse(&s.to_text());
    assert_eq!(back.files, s.files);
    assert!(back.view.group_files);
    assert_eq!(back, s);
}

#[test]
fn hostile_file_management_values_are_dropped_or_capped() {
    let mut t = format!("version = {SETTINGS_VERSION}\n");
    t.push_str("library_1 = relative/dir\nlibrary_2 = /ok\nlibrary_3 =\nlibrary_9 = /x\n");
    t.push_str("library_mode = sideways\ngroup_priority = ../x, /y\n");
    for i in 0..20 {
        t.push_str(&format!("editor = e{i}\t/bin/e{i}\t{{file}}\n"));
    }
    t.push_str("editor = no-tab-fields\neditor = \t/bin/x\t\n");
    let s = Settings::parse(&t);
    assert_eq!(s.files.library[0], None, "상대 경로는 버린다");
    assert_eq!(
        s.files.library[1].as_deref(),
        Some(std::path::Path::new("/ok"))
    );
    assert!(!s.files.library_move);
    assert_eq!(
        s.files.group_priority,
        Settings::default().files.group_priority,
        "쓸 수 없는 우선순위는 기본값"
    );
    assert_eq!(s.files.editors.len(), crate::editor::MAX_EDITORS);
}

#[test]
fn another_windows_change_of_the_file_settings_is_merged_when_we_did_not_touch_them() {
    let base = Settings::default();
    let mut disk = base.clone();
    disk.files.library[0] = Some("/lib".into());
    let mut mine = base.clone();
    mine.merge_external(&base, &disk);
    assert_eq!(
        mine.files.library[0].as_deref(),
        Some(std::path::Path::new("/lib"))
    );
}

#[test]
fn old_settings_files_with_checker_still_open_as_the_checker_alpha_mode() {
    let on = Settings::parse("version = 1\nchecker = true\n");
    assert_eq!(on.view.alpha, crate::view::AlphaMode::Checker);
    let off = Settings::parse("version = 1\nchecker = false\n");
    assert_eq!(off.view.alpha, crate::view::AlphaMode::Background);
    // 새 키가 있으면 그것이 이긴다. 모르는 값은 무시.
    let both = Settings::parse("version = 1\nchecker = true\nalpha_mode = ignore\n");
    assert_eq!(both.view.alpha, crate::view::AlphaMode::Ignore);
    let bad = Settings::parse("version = 1\nalpha_mode = ???\n");
    assert_eq!(bad.view.alpha, crate::view::AlphaMode::Background);
}

#[test]
fn view_adjust_is_a_session_value_unless_remembered() {
    let mut s = Settings::default();
    let o = crate::view::ViewOptions {
        adjust: crate::view::ViewAdjust {
            invert: true,
            brightness: 30,
            ..Default::default()
        },
        ..s.view_options()
    };
    s.set_view_options(&o);
    assert!(!s.set_view_options(&o));
    assert!(
        s.view_options().adjust.is_identity(),
        "기본은 저장하지 않는다"
    );
    assert!(!s.to_text().contains("adjust_"));
    // "기억"을 켜면 저장되고 왕복한다.
    let kept = crate::view::ViewOptions {
        remember_adjust: true,
        ..o
    };
    s.set_view_options(&kept);
    let back = Settings::parse(&s.to_text());
    assert_eq!(back.view_options(), kept);
}

#[test]
fn adjust_values_in_a_file_are_ignored_unless_remember_is_on_and_always_clamped() {
    let ignored = Settings::parse("version = 1\nadjust_invert = true\nadjust_brightness = 50\n");
    assert!(ignored.view.adjust.is_identity());
    let wild = Settings::parse(
        "version = 1\nremember_adjust = true\nadjust_brightness = 99999999999999\n\
         adjust_contrast = -500\nadjust_gamma = nan\nadjust_saturation = 1e9\nadjust_channel = purple\n\
         adjust_invert = maybe\nadjust_sepia = on\n",
    );
    let a = wild.view.adjust;
    assert_eq!(
        (a.brightness, a.contrast, a.gamma_step, a.saturation),
        (100, -100, 0, 0)
    );
    assert_eq!(a.channel, crate::view::Channel::All);
    assert!(!a.invert && a.sepia);
}

#[test]
fn upscale_sharpen_and_color_mode_round_trip_and_clamp() {
    let mut s = Settings::default();
    let o = crate::view::ViewOptions {
        upscale: crate::view::UpscaleFilter::Sharp,
        sharpen: 4,
        alpha_solid: [1, 2, 3],
        color_mode: crate::color::ColorMode::Display,
        ..s.view_options()
    };
    s.set_view_options(&o);
    assert_eq!(Settings::parse(&s.to_text()).view_options(), o);
    let wild = Settings::parse("version = 1\nsharpen = 9999\nupscale = x\ncolor_mode = ?\n");
    assert_eq!(wild.view.sharpen, 5);
    assert_eq!(wild.view.upscale, crate::view::UpscaleFilter::Linear);
    assert_eq!(wild.view.color_mode, crate::color::ColorMode::Srgb);
    assert_eq!(
        Settings::parse("version = 1\nsharpen = 0\n").view.sharpen,
        1
    );
}

#[test]
fn the_display_profile_path_round_trips_only_when_absolute_and_line_safe() {
    let s = Settings {
        display_profile: Some(PathBuf::from("/icc/my monitor.icc")),
        ..Settings::default()
    };
    assert_eq!(
        Settings::parse(&s.to_text()).display_profile,
        s.display_profile
    );
    for bad in [
        "display_profile = relative.icc",
        "display_profile = ",
        "display_profile = /a\u{0}b",
    ] {
        let p = Settings::parse(&format!("version = 1\n{bad}\n"));
        assert_eq!(p.display_profile, None, "{bad}");
    }
    assert!(!Settings::default().to_text().contains("display_profile"));
}

// ---- 슬라이드쇼(M14) ----

#[test]
fn slideshow_settings_survive_a_text_round_trip_and_default_when_absent() {
    use crate::slideshow::{Order, SlideshowSettings};
    let s = Settings {
        slideshow: SlideshowSettings {
            interval_tenths: 45,
            looping: false,
            order: Order::Random,
            wait_anim: false,
            show_progress: false,
        },
        ..Settings::default()
    };
    let text = s.to_text();
    assert!(text.contains("slideshow_interval = 4.5\n"), "{text}");
    assert_eq!(Settings::parse(&text).slideshow, s.slideshow);
    // 옛 설정 파일(슬라이드쇼 줄 없음)은 기본값.
    assert_eq!(
        Settings::parse("version = 1\n").slideshow,
        SlideshowSettings::default()
    );
}

#[test]
fn slideshow_settings_are_clamped_on_read_and_damage_means_defaults() {
    use crate::slideshow::{DEFAULT_TENTHS, MAX_TENTHS, MIN_TENTHS, Order};
    let read = |lines: &str| Settings::parse(&format!("version = 1\n{lines}")).slideshow;
    assert_eq!(read("slideshow_interval = 1e9").interval_tenths, MAX_TENTHS);
    assert_eq!(
        read("slideshow_interval = 0.01").interval_tenths,
        MIN_TENTHS
    );
    assert_eq!(read("slideshow_interval = -3").interval_tenths, MIN_TENTHS);
    assert_eq!(read("slideshow_interval = 2.46").interval_tenths, 25);
    for bad in ["", "abc", "NaN", "3,5", "3s"] {
        assert_eq!(
            read(&format!("slideshow_interval = {bad}")).interval_tenths,
            DEFAULT_TENTHS,
            "{bad:?}"
        );
    }
    let d = read("slideshow_order = zigzag\nslideshow_loop = ???\nslideshow_progress = 2");
    assert_eq!(d, crate::slideshow::SlideshowSettings::default());
    assert_eq!(read("slideshow_order = random").order, Order::Random);
}

#[test]
fn another_window_changing_only_the_slideshow_is_merged_and_ours_wins_when_we_changed_it() {
    let base = Settings::default();
    let mut disk = base.clone();
    disk.slideshow.interval_tenths = 99;
    let mut mine = base.clone();
    mine.merge_external(&base, &disk);
    assert_eq!(mine.slideshow.interval_tenths, 99);
    let mut mine = base.clone();
    mine.slideshow.interval_tenths = 11;
    mine.merge_external(&base, &disk);
    assert_eq!(mine.slideshow.interval_tenths, 11);
}
