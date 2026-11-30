//! 환경 설정 창의 내보내기·가져오기·일반 탭(M15 #N2 #A9 #D7 #D9). 실제 대화상자·사용자 설정 폴더는 쓰지 않는다(폴더 주입).

use super::*;
use tailview_core::{EditorEntry, Settings, ZoomMode, export_text, load_settings, parse_export};

fn app_in(store: &Dir, settings: Settings) -> Harness {
    let ctx = egui::Context::default();
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        Args::default(),
        Instant::now(),
        settings,
        Some(store.0.clone()),
    );
    app.save_delay = Duration::ZERO;
    Harness::from_app(ctx, app)
}

#[test]
fn exporting_writes_a_valid_file_without_machine_specific_items_and_says_so() {
    let store = Dir::new("pt-export-store");
    let out = Dir::new("pt-export-out");
    let mut s = Settings {
        zoom: ZoomMode::Actual,
        recent: vec!["/some/folder".into()],
        ..Settings::default()
    };
    s.files.editors.push(EditorEntry {
        name: "e".into(),
        exe: "/bin/e".into(),
        args: String::new(),
    });
    let mut h = app_in(&store, s);
    let path = out.0.join("settings-out.txt");
    h.app.do_export(&path);
    assert_eq!(
        h.app.prefs.status.as_deref(),
        Some(text(Lang::Ko, MsgKey::PrefsExported))
    );
    let text_out = std::fs::read_to_string(&path).expect("파일");
    let got = parse_export(&text_out).expect("검증을 통과한다");
    assert_eq!(got.zoom, ZoomMode::Actual);
    assert!(got.recent.is_empty() && got.files.editors.is_empty());
    assert!(!text_out.contains("/some/folder") && !text_out.contains("/bin/e"));
    // 선택하면 기록도 함께.
    h.app.prefs.include_history = true;
    h.app.do_export(&path);
    assert!(
        parse_export(&std::fs::read_to_string(&path).expect("파일"))
            .expect("읽힘")
            .recent
            .contains(&PathBuf::from("/some/folder"))
    );
    // 쓸 수 없는 곳은 이유를 말한다.
    h.app.do_export(&out.0.join("없는폴더").join("x.txt"));
    let msg = h.app.prefs.status.clone().expect("오류 문구");
    assert!(
        msg.starts_with("내보내지 못했습니다") && !msg.contains("없는폴더"),
        "{msg}"
    );
}

#[test]
fn a_good_import_is_validated_backed_up_applied_on_restart_and_not_overwritten_by_this_session() {
    let store = Dir::new("pt-import-store");
    let src = Dir::new("pt-import-src");
    let current = Settings {
        zoom: ZoomMode::FitWidth,
        ..Settings::default()
    };
    tailview_core::save_settings(&store.0, &current).expect("저장");
    let incoming = Settings {
        zoom: ZoomMode::Actual,
        ..Settings::default()
    };
    let file = src.write("in.txt", export_text(&incoming, false).as_bytes());
    let mut h = app_in(&store, current.clone());
    h.app.do_import(&file);
    assert_eq!(
        h.app.prefs.status.as_deref(),
        Some(text(Lang::Ko, MsgKey::PrefsImported))
    );
    assert_eq!(
        load_settings(&store.0).zoom,
        ZoomMode::Actual,
        "디스크는 새 설정"
    );
    assert!(
        store.0.join(tailview_core::SETTINGS_BACKUP_NAME).exists(),
        "이전 설정 백업"
    );
    // 이 세션이 나중에 뭔가 바꿔도 가져온 파일을 옛 값으로 덮지 않는다.
    h.app
        .assign_keys(
            tailview_core::find_command("view.flip_h")
                .map(|d| d.id)
                .expect("행"),
            vec![],
        )
        .expect("끔");
    for _ in 0..4 {
        h.frame();
    }
    h.app.save_settings_now();
    assert_eq!(load_settings(&store.0).zoom, ZoomMode::Actual);
    assert!(
        load_settings(&store.0).keys.is_empty(),
        "가져온 뒤에는 저장을 멈춘다"
    );
}

#[test]
fn a_bad_import_reports_the_reason_and_changes_nothing() {
    let store = Dir::new("pt-bad-store");
    let src = Dir::new("pt-bad-src");
    let current = Settings {
        zoom: ZoomMode::FitWidth,
        ..Settings::default()
    };
    tailview_core::save_settings(&store.0, &current).expect("저장");
    let before = std::fs::read(store.0.join("settings.txt")).expect("읽기");
    let mut h = app_in(&store, current);
    let good = export_text(&Settings::default(), false);
    for (name, body, reason) in [
        ("garbage.txt", "hello".to_owned(), MsgKey::PrefsWhyFormat),
        (
            "sum.txt",
            good.replace("dark_mode = true", "dark_mode = fals"),
            MsgKey::PrefsWhyChecksum,
        ),
        (
            "ver.txt",
            good.replace("export_version = 1", "export_version = 9"),
            MsgKey::PrefsWhyVersion,
        ),
    ] {
        let f = src.write(name, body.as_bytes());
        h.app.do_import(&f);
        let msg = h.app.prefs.status.clone().expect("오류 문구");
        assert!(msg.contains(text(Lang::Ko, reason)), "{name}: {msg}");
        assert!(
            !msg.contains(name) && !msg.contains("pt-bad-src"),
            "경로가 새지 않는다"
        );
        assert_eq!(
            std::fs::read(store.0.join("settings.txt")).expect("읽기"),
            before
        );
        assert!(!store.0.join(tailview_core::SETTINGS_BACKUP_NAME).exists());
    }
    assert!(!h.app.prefs.import_applied, "실패하면 저장은 계속된다");
    let big = src.write("big.txt", &vec![b'a'; tailview_core::MAX_EXPORT_BYTES + 1]);
    h.app.do_import(&big);
    assert!(
        h.app
            .prefs
            .status
            .clone()
            .expect("문구")
            .contains(text(Lang::Ko, MsgKey::PrefsWhyTooLarge))
    );
}

#[test]
fn extension_rules_apply_to_the_list_get_saved_and_ask_for_a_rescan() {
    let store = Dir::new("pt-ext-store");
    let mut h = app_in(&store, Settings::default());
    // 전역 규칙: 다른 시험과 겹치지 않는 확장자만 쓰고 끝나면 되돌린다.
    h.app
        .apply_ext_rules(tailview_core::ExtRules::parse("zzq9", "zzq8"));
    assert!(tailview_core::is_image_path(Path::new("a.zzq9")));
    assert!(!tailview_core::is_image_path(Path::new("a.zzq8")));
    h.frame();
    h.frame();
    assert_eq!(load_settings(&store.0).exts.extra(), ["zzq9"]);
    assert_eq!(load_settings(&store.0).exts.ignore(), ["zzq8"]);
    tailview_core::set_extension_rules(tailview_core::ExtRules::default());
}

#[test]
fn the_general_tab_toggles_window_memory_and_picks_only_renderers_of_this_platform() {
    let store = Dir::new("pt-general-store");
    let mut h = app_in(&store, Settings::default());
    h.frame_events(tap(egui::Key::Comma, egui::Modifiers::COMMAND));
    h.app.prefs.tab = super::super::prefs_ui::Tab::General;
    h.size = egui::vec2(1000.0, 900.0);
    for _ in 0..6 {
        h.frame();
    }
    assert!(h.has_text(text(Lang::Ko, MsgKey::PrefsRememberWindow)));
    let os = tailview_core::Os::current();
    for c in tailview_core::RendererChoice::ALL {
        let shown = if c == tailview_core::RendererChoice::Auto {
            h.has_text(text(Lang::Ko, MsgKey::PrefsRendererAuto))
        } else {
            h.has_text(c.as_str())
        };
        assert_eq!(shown, c.supported_on(os), "{c:?}");
    }
    h.click_text(text(Lang::Ko, MsgKey::PrefsRememberWindow));
    assert!(!h.app.settings().remember_window);
    assert!(h.app.settings().window_pos.is_none());
}

#[test]
fn the_convert_flag_opens_the_convert_dialog_once_the_image_is_up() {
    let d = Dir::new("pt-convert-flag");
    let p = d.png("a.png", 40, 30);
    let mut h = Harness::new(
        Lang::Ko,
        Args {
            open: Some(p),
            convert: true,
            ..Args::default()
        },
    );
    assert!(
        !h.app.viewer().convert_open(),
        "이미지가 뜨기 전에는 열리지 않는다"
    );
    h.until("변환 대화상자", |h| h.app.viewer().convert_open());
    // 닫으면 다시 열리지 않는다.
    h.app.run(tailview_core::Command::ConvertClose);
    for _ in 0..5 {
        h.frame();
    }
    assert!(!h.app.viewer().convert_open());
}

/// #A2: 바로가기 따라가기 — 심볼릭 링크로 지정한 파일은 열린다(macOS 별칭·Windows `.lnk`는 이월: decisions.md).
#[cfg(unix)]
#[test]
fn a_symlink_to_an_image_opens_like_the_image_itself() {
    let d = Dir::new("pt-symlink");
    let real = d.png("real.png", 33, 22);
    let link = d.0.join("link.png");
    std::os::unix::fs::symlink(&real, &link).expect("링크");
    let h = Harness::open(Lang::Ko, &link);
    assert!(h.app.viewer().image().is_some(), "링크로 열렸다");
    assert!(
        h.app.viewer().error().is_none(),
        "{:?}",
        h.app.viewer().error()
    );
}

#[test]
fn dropped_extensions_are_reported_not_silently_lost_and_executables_are_refused() {
    let store = Dir::new("pt-extdrop-store");
    let mut h = app_in(&store, Settings::default());
    h.app.prefs.ext_extra = "zzq7, exe, a-b, \u{202e}x".to_owned();
    h.app.prefs.ext_ignore = String::new();
    h.app.apply_ext_text();
    let msg = h.app.prefs.status.clone().expect("알림");
    assert!(msg.contains("exe") && msg.contains("a-b"), "{msg}");
    assert!(!msg.contains('\u{202e}'), "제어 글자는 이스케이프: {msg}");
    assert_eq!(h.app.settings().exts.extra(), ["zzq7"]);
    assert!(!tailview_core::is_image_path(Path::new("a.exe")));
    h.app.prefs.ext_extra = "zzq7".to_owned();
    h.app.apply_ext_text();
    assert!(h.app.prefs.status.is_none(), "문제가 없으면 알림도 없다");
    tailview_core::set_extension_rules(tailview_core::ExtRules::default());
}

#[test]
fn an_import_reports_what_it_ignored_and_does_not_turn_privacy_settings_on() {
    let store = Dir::new("pt-ignored-store");
    let src = Dir::new("pt-ignored-src");
    let current = Settings {
        recent_enabled: false,
        ..Settings::default()
    };
    tailview_core::save_settings(&store.0, &current).expect("저장");
    let incoming = Settings {
        recent_enabled: true,
        ..Settings::default()
    };
    let file = src.write("in.txt", export_text(&incoming, false).as_bytes());
    let mut h = app_in(&store, current);
    h.app.do_import(&file);
    let msg = h.app.prefs.status.clone().expect("알림");
    assert!(
        msg.contains("recent_enabled") && msg.contains("무시한 항목"),
        "{msg}"
    );
    assert!(
        !load_settings(&store.0).recent_enabled,
        "개인정보 설정은 켜지지 않는다"
    );
}
