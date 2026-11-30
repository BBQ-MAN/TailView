use super::transfer::*;
use super::*;
use crate::command::{Key, KeyChord, Mods};
use crate::testutil::TempDir;

fn sample() -> Settings {
    let mut s = Settings {
        lang: Some(Lang::En),
        dark_mode: false,
        zoom: ZoomMode::FitWidth,
        cache_bytes: 1024 * MIB,
        recent: vec!["/p/사진 모음".into()],
        last_seen: vec![("/p/사진 모음".into(), "a.png".into())],
        window: Some((1280, 720)),
        display_profile: Some("/icc/mon.icc".into()),
        ..Settings::default()
    };
    s.view.spread = true;
    s.view.webtoon_gap = 12;
    s.files.library[0] = Some("/lib/one".into());
    s.files.library_move = true;
    s.files.editors.push(crate::editor::EditorEntry {
        name: "ed".into(),
        exe: "/bin/ed".into(),
        args: "{file}".into(),
    });
    s.convert_presets.push(crate::convert::ResizePreset {
        name: "작게".into(),
        width: 800,
        height: 600,
        mode: crate::convert::PresetMode::Fit,
    });
    s.keys
        .set(
            "view.rotate_cw",
            vec![KeyChord {
                key: Key::F(6),
                mods: Mods::default(),
            }],
        )
        .expect("바꿈");
    s
}

/// 머리와 본문을 직접 이어 붙인 (검사값이 맞는) 내보내기 파일.
fn wrap(body: &str) -> String {
    export_with_body(body, false)
}

#[test]
fn export_then_import_round_trips_settings_keys_and_presets_but_not_history_by_default() {
    let s = sample();
    let text = export_text(&s, false);
    assert!(
        !text.contains("/p/사진 모음")
            && !text.contains("\nwindow =")
            && !text.contains("window_pos")
            && !text.contains("last_seen")
    );
    let got = parse_export(&text).expect("읽힌다");
    assert_eq!(got.lang, s.lang);
    assert_eq!(got.zoom, s.zoom);
    assert_eq!(got.cache_bytes, s.cache_bytes);
    assert_eq!(got.view, s.view);
    assert_eq!(got.convert_presets, s.convert_presets);
    assert_eq!(got.keys, s.keys);
    assert!(got.recent.is_empty() && got.last_seen.is_empty() && got.window.is_none());
    // 선택하면 기록·창 위치도 함께 간다.
    let with = parse_export(&export_text(&s, true)).expect("읽힌다");
    assert_eq!(
        (with.recent, with.last_seen, with.window),
        (s.recent.clone(), s.last_seen.clone(), s.window)
    );
}

#[test]
fn machine_specific_and_risky_items_are_never_exported() {
    let text = export_text(&sample(), true);
    for bad in [
        "editor",
        "library_1",
        "display_profile",
        "/bin/ed",
        "/lib/one",
        "/icc/",
    ] {
        assert!(!text.contains(bad), "{bad}");
    }
}

#[test]
fn hostile_files_are_refused_whole() {
    let good = export_text(&sample(), false);
    let no_sep = good.replace("\n---\n", "\n");
    let unknown_header = good.replacen("export_version", "export_surprise = 1\nexport_version", 1);
    let body = good.split("\n---\n").nth(1).expect("본문").to_owned();
    let cases: Vec<(&str, String, TransferError)> = vec![
        ("빈 파일", String::new(), TransferError::Format),
        ("머리 구분선 없음", no_sep, TransferError::Format),
        ("모르는 머리 키", unknown_header, TransferError::Format),
        (
            "다른 버전",
            good.replace("export_version = 1", "export_version = 2"),
            TransferError::Version,
        ),
        (
            "검사값 불일치",
            good.replace(
                &format!("{:016x}", checksum(body.as_bytes())),
                "0000000000000000",
            ),
            TransferError::Checksum,
        ),
        (
            "본문 한 글자 변경",
            good.replacen("dark_mode = false", "dark_mode = true ", 1),
            TransferError::Checksum,
        ),
        (
            "길이 불일치(잘림)",
            good[..good.len() - 5].to_owned(),
            TransferError::Checksum,
        ),
        (
            "거대",
            format!("{good}{}", "#".repeat(MAX_EXPORT_BYTES)),
            TransferError::TooLarge,
        ),
        (
            "제어 문자",
            wrap("version = 1\nlang = \u{1b}[31m\n"),
            TransferError::Format,
        ),
        ("NUL", wrap("version = 1\n\0\n"), TransferError::Format),
        (
            "본문 버전 없음",
            wrap("dark_mode = false\n"),
            TransferError::Content,
        ),
        (
            "본문 버전 다름",
            wrap("version = 9\n"),
            TransferError::Content,
        ),
    ];
    for (name, text, want) in cases {
        assert_eq!(parse_export(&text).map(|_| ()), Err(want), "{name}");
    }
}

#[test]
fn any_single_character_change_or_cut_of_a_valid_file_is_detected() {
    let good = export_text(&sample(), true);
    assert!(parse_export(&good).is_ok());
    let chars: Vec<(usize, char)> = good.char_indices().collect();
    for &(i, c) in chars.iter().step_by(7) {
        let swapped = if c == 'x' { 'y' } else { 'x' };
        let mut bad = good.clone();
        bad.replace_range(i..i + c.len_utf8(), &swapped.to_string());
        assert!(parse_export(&bad).is_err(), "{i}에서 바꿈");
    }
    for &(i, _) in chars.iter().step_by(11) {
        assert!(parse_export(&good[..i]).is_err(), "{i}에서 잘림");
    }
}

#[test]
fn an_import_never_turns_on_deletion_overwrite_editors_libraries_or_raised_limits() {
    let current = sample();
    let body = "version = 1\nconvert_delete_source = true\nconvert_on_exists = overwrite\nconvert_exists = overwrite\n\
                editor = x\t/bin/evil\t{file}\nlibrary_1 = /evil\nlibrary_mode = move\ndisplay_profile = /evil.icc\n\
                max_buffer_bytes = 1073741824\nmax_pixels = 1\ndark_mode = false\n";
    let imported = parse_export(&wrap(body)).expect("읽힌다");
    let (applied, _) = apply_import(&current, &imported);
    assert!(!applied.convert_last.delete_source);
    assert_ne!(
        applied.convert_last.on_exists,
        crate::convert::OnExists::Overwrite
    );
    assert_eq!(applied.files.editors, current.files.editors);
    assert_eq!(applied.files.library, current.files.library);
    assert_eq!(applied.files.library_move, current.files.library_move);
    assert_eq!(applied.display_profile, current.display_profile);
    assert_eq!(applied.max_buffer_bytes, current.max_buffer_bytes);
    assert_eq!(applied.max_pixels, current.max_pixels);
    assert!(!applied.dark_mode, "일반 설정은 가져온다");
    // 파일에 기록이 없으면 지금 기록을 그대로 둔다.
    assert_eq!(applied.recent, current.recent);
    assert_eq!(applied.window, current.window);
}

#[test]
fn a_bad_import_changes_nothing_on_disk_and_a_good_one_backs_up_the_old_settings_once() {
    let dir = TempDir::new();
    let current = sample();
    save_to(dir.path(), &current).expect("저장");
    let before = std::fs::read(dir.path().join("settings.txt")).expect("읽기");
    for bad in [
        "",
        "garbage",
        &export_text(&sample(), false).replace("= 1", "= 7"),
    ] {
        assert!(import_into(dir.path(), &current, bad).is_err());
        assert_eq!(
            std::fs::read(dir.path().join("settings.txt")).expect("읽기"),
            before
        );
        assert!(
            !dir.path().join(BACKUP_NAME).exists(),
            "실패한 가져오기는 백업도 안 만든다"
        );
    }
    let mut incoming = Settings {
        zoom: ZoomMode::Actual,
        ..Settings::default()
    };
    let applied = import_into(dir.path(), &current, &export_text(&incoming, false))
        .expect("가져옴")
        .settings;
    assert_eq!(applied.zoom, ZoomMode::Actual);
    assert_eq!(load_from(dir.path()), applied);
    assert_eq!(
        std::fs::read(dir.path().join(BACKUP_NAME)).expect("백업"),
        current.to_text().into_bytes()
    );
    // 두 번째 가져오기는 백업을 하나만 유지한다(지금 설정으로 교체).
    incoming.zoom = ZoomMode::FitHeight;
    import_into(dir.path(), &applied, &export_text(&incoming, false)).expect("가져옴");
    assert_eq!(
        std::fs::read(dir.path().join(BACKUP_NAME)).expect("백업"),
        applied.to_text().into_bytes(),
        "두 번째 백업은 첫 가져오기가 쓴 디스크 파일"
    );
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .expect("목록")
        .map(|e| e.expect("항목").file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.iter().all(|n| !n.contains(".tmp-")),
        "임시 파일이 남지 않는다: {names:?}"
    );
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn writing_an_export_file_is_atomic_and_never_replaces_unless_asked() {
    let dir = TempDir::new();
    let path = dir.path().join("out.txt");
    let text = export_text(&sample(), false);
    write_export_file(&path, &text, false).expect("새 파일");
    assert_eq!(std::fs::read_to_string(&path).expect("읽기"), text);
    std::fs::write(&path, "소중한 파일").expect("쓰기");
    assert_eq!(
        write_export_file(&path, &text, false),
        Err(TransferError::Exists)
    );
    assert_eq!(std::fs::read_to_string(&path).expect("읽기"), "소중한 파일");
    write_export_file(&path, &text, true).expect("덮어쓰기");
    assert_eq!(std::fs::read_to_string(&path).expect("읽기"), text);
    assert!(std::fs::read_dir(dir.path()).expect("목록").all(|e| {
        !e.expect("항목")
            .file_name()
            .to_string_lossy()
            .contains(".tmp-")
    }));
    assert_eq!(
        write_export_file(&dir.path().join("없는폴더").join("x.txt"), &text, false),
        Err(TransferError::Io)
    );
    assert_eq!(
        write_export_file(Path::new("/"), &text, true),
        Err(TransferError::Io)
    );
}

#[test]
fn reading_an_export_file_is_bounded_and_refuses_non_files_and_bad_encodings() {
    let dir = TempDir::new();
    let big = dir.write("big.txt", &vec![b'a'; MAX_EXPORT_BYTES + 10]);
    assert_eq!(read_export_file(&big), Err(TransferError::TooLarge));
    let bin = dir.write("bin.txt", &[0xff, 0xfe, 0x00]);
    assert_eq!(read_export_file(&bin), Err(TransferError::Format));
    assert_eq!(
        read_export_file(dir.path()),
        Err(TransferError::Io),
        "폴더는 파일이 아니다"
    );
    assert_eq!(
        read_export_file(&dir.path().join("none")),
        Err(TransferError::Io)
    );
    let ok = dir.write("ok.txt", export_text(&sample(), false).as_bytes());
    assert!(read_export_file(&ok).is_ok());
}

fn settings_file(dir: &TempDir) -> std::path::PathBuf {
    dir.path().join("settings.txt")
}

fn good_export() -> String {
    export_text(
        &Settings {
            zoom: ZoomMode::Actual,
            ..Settings::default()
        },
        false,
    )
}

#[test]
fn the_backup_is_the_original_file_byte_for_byte_even_when_it_is_damaged_or_from_another_version() {
    for original in [
        b"version = 2\nmy_precious = 1\n".to_vec(),
        b"\xff\xfe not utf8 \x00 precious".to_vec(),
        b"version = 1\ndark_mode = false\nmy_precious = 1\n".to_vec(),
        vec![b'#'; MAX_TEXT_BYTES * 3],
    ] {
        let dir = TempDir::new();
        std::fs::write(settings_file(&dir), &original).expect("원본");
        let done = import_into(dir.path(), &load_from(dir.path()), &good_export()).expect("가져옴");
        assert!(done.backed_up);
        assert_eq!(
            std::fs::read(dir.path().join(BACKUP_NAME)).expect("백업"),
            original
        );
        assert_eq!(load_from(dir.path()).zoom, ZoomMode::Actual);
        // 같은 이름의 이전 백업은 원본으로 원자적으로 교체된다(임시 파일이 남지 않는다).
        std::fs::write(dir.path().join(BACKUP_NAME), "old backup").expect("이전 백업");
        std::fs::write(settings_file(&dir), &original).expect("원본");
        import_into(dir.path(), &Settings::default(), &good_export()).expect("가져옴");
        assert_eq!(
            std::fs::read(dir.path().join(BACKUP_NAME)).expect("백업"),
            original
        );
        assert!(std::fs::read_dir(dir.path()).expect("목록").all(|e| {
            !e.expect("항목")
                .file_name()
                .to_string_lossy()
                .contains(".tmp-")
        }));
    }
}

#[test]
fn without_an_original_nothing_is_backed_up_and_the_message_does_not_claim_it() {
    let dir = TempDir::new();
    let done = import_into(dir.path(), &Settings::default(), &good_export()).expect("가져옴");
    assert!(!done.backed_up);
    assert!(!dir.path().join(BACKUP_NAME).exists());
    let ko = done.message(Lang::Ko);
    assert!(!ko.contains("백업해 두었습니다"), "{ko}");
    assert!(!done.message(Lang::En).contains("were backed up"));
    // 원본이 있으면 백업했다고 말한다.
    std::fs::write(settings_file(&dir), "version = 1\n").expect("원본");
    let done = import_into(dir.path(), &Settings::default(), &good_export()).expect("가져옴");
    assert!(done.backed_up && done.message(Lang::Ko).contains("백업해 두었습니다"));
}

#[test]
fn an_unreadable_original_or_a_failing_backup_stops_the_import_and_changes_nothing() {
    // 원본이 폴더라 읽을 수 없다.
    let dir = TempDir::new();
    std::fs::create_dir(settings_file(&dir)).expect("폴더");
    assert_eq!(
        import_into(dir.path(), &Settings::default(), &good_export()).map(|_| ()),
        Err(TransferError::Io)
    );
    assert!(settings_file(&dir).is_dir() && !dir.path().join(BACKUP_NAME).exists());
    // 백업 이름이 폴더라 쓸 수 없다: 원본은 그대로다.
    let dir = TempDir::new();
    std::fs::write(settings_file(&dir), "version = 1\nmy_precious = 1\n").expect("원본");
    std::fs::create_dir(dir.path().join(BACKUP_NAME)).expect("폴더");
    assert_eq!(
        import_into(dir.path(), &Settings::default(), &good_export()).map(|_| ()),
        Err(TransferError::Io)
    );
    assert_eq!(
        std::fs::read_to_string(settings_file(&dir)).expect("읽기"),
        "version = 1\nmy_precious = 1\n"
    );
    // 가져올 파일이 틀렸으면 백업도 안 만든다(위 시험과 같은 규칙).
    assert!(import_into(dir.path(), &Settings::default(), "x").is_err());
}

#[cfg(unix)]
#[test]
fn a_fifo_never_hangs_the_import_neither_as_the_import_file_nor_as_the_settings_file() {
    let dir = TempDir::new();
    let fifo = dir.path().join("fifo");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    if !made.is_ok_and(|s| s.success()) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let f2 = fifo.clone();
    let d2 = dir.path().to_path_buf();
    std::thread::spawn(move || {
        let a = read_export_file(&f2);
        // FIFO가 settings.txt 자리에 있으면 백업을 읽다 멈추지 않고 중단한다.
        std::fs::rename(&f2, d2.join("settings.txt")).expect("옮기기");
        let b = import_into(&d2, &Settings::default(), &good_export()).map(|_| ());
        let _ = tx.send((a, b));
    });
    let (a, b) = rx
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("FIFO 앞에서 멈추면 안 된다");
    assert_eq!(a, Err(TransferError::Io));
    assert_eq!(b, Err(TransferError::Io));
}

#[cfg(unix)]
#[test]
fn a_fifo_in_place_of_the_settings_file_never_hangs_loading_or_exporting() {
    let dir = TempDir::new();
    let made = std::process::Command::new("mkfifo")
        .arg(settings_file(&dir))
        .status();
    if !made.is_ok_and(|s| s.success()) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let d = dir.path().to_path_buf();
    std::thread::spawn(move || {
        let loaded = load_from(&d);
        let exported = load_for_export(&d).map(|_| ());
        let _ = tx.send((loaded, exported));
    });
    let (loaded, exported) = rx
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("FIFO 앞에서 멈추면 안 된다");
    assert_eq!(loaded, Settings::default());
    assert_eq!(exported, Err(TransferError::OwnUnusable));
}

#[test]
fn exporting_needs_a_usable_settings_file_instead_of_silently_exporting_defaults() {
    let dir = TempDir::new();
    assert_eq!(
        load_for_export(dir.path()).map(|_| ()),
        Err(TransferError::NoSettings)
    );
    std::fs::write(settings_file(&dir), "version = 2\nx = 1\n").expect("쓰기");
    assert_eq!(
        load_for_export(dir.path()).map(|_| ()),
        Err(TransferError::OwnUnusable)
    );
    std::fs::write(settings_file(&dir), [0xff, 0xfe]).expect("쓰기");
    assert_eq!(
        load_for_export(dir.path()).map(|_| ()),
        Err(TransferError::OwnUnusable)
    );
    save_to(dir.path(), &sample()).expect("저장");
    assert_eq!(
        load_for_export(dir.path()).expect("읽힘").zoom,
        ZoomMode::FitWidth
    );
    for e in [TransferError::NoSettings, TransferError::OwnUnusable] {
        assert!(!crate::i18n::text(Lang::Ko, e.reason_key()).is_empty());
    }
}

#[test]
fn history_items_are_ignored_when_the_file_says_it_has_none() {
    let current = sample();
    let body = "version = 1\nrecent = /secret/dir\nlast_seen = /secret/dir\tx.png\nwindow = 900,700\nwindow_pos = 5,6\n";
    let imported = parse_export(&export_with_body(body, false)).expect("읽힘");
    assert!(
        imported.recent.is_empty() && imported.window.is_none() && imported.window_pos.is_none()
    );
    let (applied, _) = apply_import(&current, &imported);
    assert_eq!(applied.recent, current.recent);
    assert_eq!(applied.last_seen, current.last_seen);
    assert_eq!(applied.window, current.window);
    assert_eq!(applied.window_pos, current.window_pos);
    // 기록을 포함한다고 한 파일은 가져온다.
    let with = parse_export(&export_with_body(body, true)).expect("읽힘");
    assert_eq!(with.recent, [std::path::PathBuf::from("/secret/dir")]);
    assert_eq!(with.window_pos, Some((5, 6)));
}

#[test]
fn an_import_cannot_turn_on_privacy_affecting_settings_and_lists_what_it_ignored() {
    let mut current = Settings {
        recent_enabled: false,
        ..Settings::default()
    };
    current.view.thumb_disk_cache = false;
    current.convert_last.copy_exif = false;
    let body = "version = 1\nrecent_enabled = true\nthumb_disk_cache = true\nconvert_copy_exif = true\n\
                editor = x\t/bin/evil\t{file}\nmax_pixels = 1000\ndisplay_profile = /evil.icc\n";
    let imported = parse_export(&wrap(body)).expect("읽힘");
    let (applied, ignored) = apply_import(&current, &imported);
    assert!(
        !applied.recent_enabled
            && !applied.view.thumb_disk_cache
            && !applied.convert_last.copy_exif
    );
    for k in [
        "recent_enabled",
        "thumb_disk_cache",
        "convert_copy_exif",
        "editor",
        "max_pixels",
        "display_profile",
    ] {
        assert!(ignored.contains(&k), "{k}: {ignored:?}");
    }
    // 끄는 쪽은 가져온다.
    let on = Settings::default();
    let off = parse_export(&wrap("version = 1\nrecent_enabled = false\nthumb_disk_cache = false\nconvert_copy_exif = false\n"))
        .expect("읽힘");
    let (applied, ignored) = apply_import(&on, &off);
    assert!(
        !applied.recent_enabled && !applied.convert_last.copy_exif && ignored.is_empty(),
        "{ignored:?}"
    );
    // 평범한 가져오기는 무시한 항목이 없다.
    let (_, ignored) = apply_import(&sample(), &parse_export(&good_export()).expect("읽힘"));
    assert!(ignored.is_empty(), "{ignored:?}");
    // 요약 문구가 항목을 보여 준다.
    let done = Imported {
        settings: applied,
        backed_up: true,
        ignored: vec!["editor", "max_pixels"],
    };
    assert!(
        done.message(Lang::Ko).contains("editor") && done.message(Lang::En).contains("max_pixels")
    );
}

#[test]
fn bidi_and_zero_width_characters_are_refused_in_import_files_and_in_stored_values() {
    for c in [
        '\u{202e}', '\u{200b}', '\u{2066}', '\u{200f}', '\u{feff}', '\u{2028}', '\u{061c}',
        '\u{2060}',
    ] {
        for body in [
            format!("version = 1\nrecent = /a/{c}gnp.exe\n"),
            format!("version = 1\nconvert_prefix = a{c}b\n"),
        ] {
            assert_eq!(
                parse_export(&wrap(&body)).map(|_| ()),
                Err(TransferError::Format),
                "{c:?}"
            );
            // 설정 파일 읽기도 그 값을 받지 않는다.
            let s = Settings::parse(&body);
            assert!(
                s.recent.is_empty() && s.convert_last.prefix != format!("a{c}b"),
                "{c:?}"
            );
        }
    }
}

#[test]
fn an_extreme_window_position_is_refused_without_a_panic() {
    for body in [
        "version = 1\nwindow_pos = -2147483648,0\n",
        "version = 1\nwindow_pos = 0,-2147483648\n",
        "version = 1\nwindow_pos = 2147483647,2147483647\n",
    ] {
        let imported = parse_export(&export_with_body(body, true)).expect("읽힘");
        assert_eq!(imported.window_pos, None, "{body}");
        assert_eq!(Settings::parse(body).window_pos, None);
    }
}
