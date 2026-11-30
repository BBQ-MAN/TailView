use super::*;
use std::collections::BTreeSet;

const EXE: &str = r"C:\Program Files\꼬리보기\tailview.exe";
const ID: &str = "kr.tailview.app";

fn sample() -> Vec<String> {
    vec!["jpg".into(), "png".into()]
}

/// 골든 파일 비교. `UPDATE_GOLDEN=1`이면 다시 쓴다(눈으로 확인한 뒤 커밋).
fn golden(name: &str, actual: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/os_integration_golden")
        .join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, actual).expect("골든 쓰기");
    }
    let want = std::fs::read_to_string(&path).expect("골든 읽기");
    assert_eq!(
        actual, want,
        "{name}이 골든과 다르다(의도한 변경이면 UPDATE_GOLDEN=1로 다시 만들고 검토한다)"
    );
}

#[test]
fn the_generated_files_match_the_golden_files() {
    golden(
        "install.reg",
        &windows_install_reg(EXE, &sample()).expect("만듦"),
    );
    golden(
        "uninstall.reg",
        &windows_uninstall_reg(&sample()).expect("만듦"),
    );
    golden(
        "Info.plist",
        &macos_info_plist(ID, "0.1.0", &sample()).expect("만듦"),
    );
    let qa = macos_quick_action(ID).expect("만듦");
    golden("quick-action-Info.plist", &qa[0].1);
    golden("quick-action-document.wflow", &qa[1].1);
}

#[test]
fn hostile_executable_paths_and_ids_are_refused_not_escaped_into_the_files() {
    for bad in [
        "",
        "tailview.exe",
        r"\tailview.exe",
        r"C:tailview.exe",
        r"\\server\share\tailview.exe",
        "C:/x/tailview.exe",
        "C:\\x\\tailview.exe\n[HKEY_CURRENT_USER\\Evil]",
        "C:\\x\\a\"b\\tailview.exe",
        "C:\\x\\%PATH%\\tailview.exe",
        "C:\\x\\a\rb\\tailview.exe",
        "C:\\x\\a\0b\\tailview.exe",
        "C:\\x\\a\tb\\tailview.exe",
        "C:\\x\\\u{202e}exe.gpj\\tailview.exe",
        r"C:\x\..\tailview.exe",
        r"C:\x\\tailview.exe",
        r"C:\x\tailview.exe ",
        r"C:\x\tailview.bat",
        r"C:\x\a<b\tailview.exe",
        r"C:\x\a|b\tailview.exe",
        r"C:\x\a*b\tailview.exe",
        r"C:\x\a?b\tailview.exe",
        r"C:\x\tailview.exe -x",
        r"C:\Apps\a.exe:evil.exe",
        r"C:\CON\x.exe",
        r"C:\x\nul.txt\tailview.exe",
        r"C:\x\COM1\tailview.exe",
        r"C:\Apps \x.exe",
        r"C:\Apps.\x.exe",
        "C:\\x\u{200b}\\tailview.exe",
        "C:\\x\u{2028}y\\tailview.exe",
        "C:\\x\u{061c}\\tailview.exe",
        "C:\\x\u{feff}\\tailview.exe",
    ] {
        assert_eq!(
            windows_install_reg(bad, &sample()),
            Err(IntegrationError::BadExe),
            "{bad:?}"
        );
    }
    assert_eq!(
        windows_install_reg(&format!("C:\\{}.exe", "a".repeat(300)), &sample()),
        Err(IntegrationError::BadExe)
    );
    for bad in [
        "",
        "a",
        "a.",
        ".a",
        "a..b",
        "a b.c",
        "a<b>.c",
        "kr.tailview.app\"><x/>",
        "kr.tailview.ap p",
        "kr.tailview.한글",
        "a.b\n",
    ] {
        assert_eq!(
            macos_info_plist(bad, "1.0", &sample()),
            Err(IntegrationError::BadBundleId),
            "{bad:?}"
        );
        assert!(macos_quick_action(bad).is_err(), "{bad:?}");
    }
    for bad in ["", "1.0<", "1 0", "1.0\n", &"1".repeat(40)] {
        assert_eq!(
            macos_info_plist(ID, bad, &sample()),
            Err(IntegrationError::BadVersion),
            "{bad:?}"
        );
    }
    // 확장자 자리도 같은 규칙: 주입하려는 값은 거부.
    for bad in ["a]", "a\\b", "é", "A", "a b", ""] {
        let e = vec![bad.to_owned()];
        assert!(
            windows_install_reg(EXE, &e).is_err()
                && windows_uninstall_reg(&e).is_err()
                && macos_info_plist(ID, "1", &e).is_err(),
            "{bad:?}"
        );
    }
    // 정상 경로(공백·한글·괄호)는 통과하고 역슬래시가 이스케이프된다.
    let ok =
        windows_install_reg(r"D:\Apps (x86)\꼬리보기 뷰어\tailview.exe", &sample()).expect("정상");
    assert!(
        ok.contains(r#"@="\"D:\\Apps (x86)\\꼬리보기 뷰어\\tailview.exe\" \"%1\"""#),
        "{ok}"
    );
}

/// 아주 작은 `.reg` 해석기: (만든 키 → 값 이름들), (지운 키들), (지운 값 (키, 이름)들).
type Parsed = (
    std::collections::BTreeMap<String, BTreeSet<String>>,
    BTreeSet<String>,
    BTreeSet<(String, String)>,
);

fn parse_reg(text: &str) -> Parsed {
    let mut made: std::collections::BTreeMap<String, BTreeSet<String>> = Default::default();
    let mut dead_keys: BTreeSet<String> = BTreeSet::new();
    let mut dead_values: BTreeSet<(String, String)> = BTreeSet::new();
    let mut cur: Option<String> = None;
    for l in text.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        if let Some(k) = l.strip_prefix("[-").and_then(|k| k.strip_suffix(']')) {
            dead_keys.insert(k.to_owned());
            cur = None;
        } else if let Some(k) = l.strip_prefix('[').and_then(|k| k.strip_suffix(']')) {
            cur = Some(k.to_owned());
            let _: &mut BTreeSet<String> = made.entry(k.to_owned()).or_default();
        } else if let Some(k) = &cur {
            let (name, value) = l.split_once('=').expect("값 줄");
            let name = name.trim_matches('"').to_owned();
            if value == "-" {
                dead_values.insert((k.clone(), name));
            } else {
                made.entry(k.clone()).or_default().insert(name);
            }
        }
    }
    (made, dead_keys, dead_values)
}

#[test]
fn the_uninstall_file_is_the_exact_inverse_of_the_install_file() {
    let exts = supported_extensions(&ExtRules::default());
    let (made, _, _) = parse_reg(&windows_install_reg(EXE, &exts).expect("설치"));
    let (_, dead_keys, dead_values) = parse_reg(&windows_uninstall_reg(&exts).expect("제거"));
    let covered = |key: &str| {
        dead_keys
            .iter()
            .any(|d| key == d || key.starts_with(&format!("{d}\\")))
    };
    for (key, names) in &made {
        let all_values_dead = !names.is_empty()
            && names
                .iter()
                .all(|n| dead_values.contains(&(key.clone(), n.clone())));
        assert!(
            covered(key) || all_values_dead,
            "설치가 만든 {key}를 제거가 지우지 않는다"
        );
    }
    // 반대로 제거가 건드리는 것은 모두 설치가 만든 것이다(남의 키를 지우지 않는다).
    let created = |key: &str| {
        made.keys()
            .any(|m| m == key || m.starts_with(&format!("{key}\\")))
    };
    for d in &dead_keys {
        assert!(created(d), "제거가 설치하지 않은 키 {d}를 지운다");
    }
    for (k, n) in &dead_values {
        assert!(
            made.get(k).is_some_and(|names| names.contains(n)),
            "제거가 설치하지 않은 값 {k} {n}을 지운다"
        );
    }
    // 공유 키 OpenWithProgids 자체는 지우지 않고 우리 값만 지운다.
    assert!(dead_keys.iter().all(|k| !k.ends_with("OpenWithProgids")));
    assert!(
        dead_values
            .iter()
            .filter(|(k, _)| k.ends_with("OpenWithProgids"))
            .count()
            == exts.len()
    );
}

#[test]
fn windows_files_touch_only_the_current_user_and_never_take_over_default_associations() {
    let exts = supported_extensions(&ExtRules::default());
    let install = windows_install_reg(EXE, &exts).expect("설치");
    let uninstall = windows_uninstall_reg(&exts).expect("제거");
    for text in [&install, &uninstall] {
        assert!(text.starts_with("Windows Registry Editor Version 5.00\n"));
        for l in text.lines().filter(|l| l.starts_with('[')) {
            assert!(
                l.starts_with("[HKEY_CURRENT_USER\\") || l.starts_with("[-HKEY_CURRENT_USER\\"),
                "{l}"
            );
        }
        for bad in [
            "HKEY_LOCAL_MACHINE",
            "HKEY_CLASSES_ROOT",
            "UserChoice",
            "\r",
        ] {
            assert!(!text.contains(bad), "{bad}");
        }
    }
    // 확장자 키(`.jpg`) 자체에 기본 값(@)을 쓰지 않는다: 후보 목록(OpenWithProgids)만.
    let (made, _, _) = parse_reg(&install);
    for (key, names) in &made {
        if let Some(last) = key.rsplit('\\').next()
            && last.starts_with('.')
            && !key.contains("SystemFileAssociations")
        {
            assert!(!names.contains("@"), "{key}는 기본 연결을 바꾼다");
        }
    }
    assert!(made.keys().any(|k| k.ends_with("OpenWithProgids")));
    // 우클릭: 열기와 변환 두 항목이 모든 확장자에 있다.
    for e in &exts {
        for verb in ["tailview.open", "tailview.convert"] {
            assert!(
                install.contains(&format!(
                    "SystemFileAssociations\\.{e}\\shell\\{verb}\\command]"
                )),
                "{e} {verb}"
            );
        }
    }
}

#[test]
fn extensions_come_from_the_decoder_table_and_the_user_rules() {
    let plain = supported_extensions(&ExtRules::default());
    assert_eq!(
        plain,
        IMAGE_EXTENSIONS
            .iter()
            .map(|e| (*e).to_owned())
            .collect::<Vec<_>>()
    );
    let user = supported_extensions(&ExtRules::parse("tvx,png", "jpg,jpeg"));
    assert!(
        user.contains(&"tvx".to_owned())
            && !user.contains(&"jpg".to_owned())
            && !user.contains(&"jpeg".to_owned())
    );
    assert_eq!(user.iter().filter(|e| *e == "png").count(), 1);
    // 생성물에 표의 모든 확장자가 들어간다(빠짐·덤 없음).
    let install = windows_install_reg(EXE, &plain).expect("설치");
    let plist = macos_info_plist(ID, "0.1.0", &plain).expect("plist");
    let in_plist: Vec<String> = plist
        .lines()
        .skip_while(|l| !l.contains("CFBundleTypeExtensions"))
        .filter_map(|l| {
            l.trim()
                .strip_prefix("<string>")?
                .strip_suffix("</string>")
                .map(str::to_owned)
        })
        .collect();
    assert_eq!(in_plist, plain);
    for e in &plain {
        assert!(
            install.contains(&format!("\\.{e}\\OpenWithProgids]")),
            "{e}"
        );
    }
}

#[test]
fn the_plist_is_well_formed_keeps_the_bundle_keys_and_does_not_claim_default_handling() {
    let plist =
        macos_info_plist(ID, "0.1.0", &supported_extensions(&ExtRules::default())).expect("plist");
    for key in [
        "CFBundleName",
        "CFBundleDisplayName",
        "CFBundleIdentifier",
        "CFBundleExecutable",
        "CFBundleIconFile",
        "CFBundlePackageType",
        "CFBundleInfoDictionaryVersion",
        "CFBundleShortVersionString",
        "CFBundleVersion",
        "LSMinimumSystemVersion",
        "NSHighResolutionCapable",
        "CFBundleDocumentTypes",
    ] {
        assert_eq!(
            plist.matches(&format!("<key>{key}</key>")).count(),
            1,
            "{key}"
        );
    }
    assert!(
        plist.contains("<key>LSHandlerRank</key><string>Alternate</string>")
            && !plist.contains("Owner")
            && !plist.contains("Default<")
    );
    // 태그가 맞물린다(간이 검사).
    for tag in ["dict", "array", "plist"] {
        assert_eq!(
            plist.matches(&format!("<{tag}")).count(),
            plist.matches(&format!("</{tag}>")).count(),
            "{tag}"
        );
    }
    assert!(plist.starts_with("<?xml") && plist.ends_with("</plist>\n"));
    // 값은 XML로 이스케이프되어 들어간다(검증을 통과한 값만 오지만 이중 안전).
    assert_eq!(xml("a&b<c>\"d"), "a&amp;b&lt;c&gt;&quot;d");
}

#[test]
fn the_packaging_script_builds_the_plist_with_this_generator_and_has_no_hand_written_copy() {
    let script = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/package-macos.sh"),
    )
    .expect("스크립트");
    assert!(
        script.contains("os-integration plist"),
        "번들 plist는 생성기가 만든다"
    );
    for hand_written in [
        "<key>CFBundleName",
        "CFBundleDocumentTypes",
        "<plist version",
    ] {
        assert!(
            !script.contains(hand_written),
            "스크립트에 손으로 쓴 plist가 남아 있다: {hand_written}"
        );
    }
}

#[test]
fn the_quick_action_is_a_fixed_template_that_only_passes_files_as_arguments() {
    let a = macos_quick_action("kr.tailview.app").expect("만듦");
    let b = macos_quick_action("kr.example.other").expect("만듦");
    assert_eq!(
        a.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(),
        ["Contents/Info.plist", "Contents/document.wflow"]
    );
    assert_eq!(a[0].1, b[0].1, "Info.plist는 고정");
    assert_eq!(
        a[1].1.replace("kr.tailview.app", "X"),
        b[1].1.replace("kr.example.other", "X"),
        "번들 id 말고는 같다"
    );
    let flow = &a[1].1;
    assert!(
        flow.contains("open -b kr.tailview.app --args --convert -- &quot;$@&quot;"),
        "{flow}"
    );
    for path_like in ["/Users", "/Applications", "C:\\"] {
        assert!(!flow.contains(path_like), "{path_like}");
    }
}

#[test]
fn reg_bytes_are_utf16_le_with_a_bom_and_crlf() {
    let bytes = reg_file_bytes("a꼬\nb\n");
    assert_eq!(&bytes[..2], &[0xff, 0xfe]);
    let units: Vec<u16> = bytes[2..]
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    assert_eq!(String::from_utf16(&units).expect("UTF-16"), "a꼬\r\nb\r\n");
    assert!(
        !bytes
            .windows(2)
            .any(|w| w == [b'\n', 0] && !bytes.windows(4).any(|x| x == [b'\r', 0, b'\n', 0]))
    );
}

#[test]
fn executable_extensions_never_reach_the_generated_files_and_dropped_items_are_reported() {
    let rules = ExtRules::parse("exe,lnk,bat,reg,tvx,ps1,COMMAND", "");
    let exts = supported_extensions(&rules);
    for e in ["exe", "lnk", "bat", "reg", "ps1", "command"] {
        assert!(!exts.contains(&e.to_owned()), "{e}");
    }
    assert!(exts.contains(&"tvx".to_owned()));
    let install = windows_install_reg(EXE, &exts).expect("만듦");
    for dead in [".exe", ".lnk", ".bat", ".reg", ".ps1", ".command"] {
        assert!(
            !install.contains(&format!("Classes\\{dead}\\"))
                && !install.contains(&format!("SystemFileAssociations\\{dead}\\"))
                && !install.contains(&format!("\"{dead}\"=")),
            "{dead}"
        );
    }
    // 버린 항목은 이유와 함께 돌려준다(조용히 사라지지 않는다).
    let (_, dropped) = ExtRules::parse_report("exe, x\"y, a.b, tvx, é", "");
    assert_eq!(dropped, ["exe", "x\"y", "a.b", "é"]);
    assert!(
        ExtRules::parse_report("png,jpg", "exe").1.is_empty(),
        "무시 목록에는 실행 확장자도 괜찮다"
    );
}

#[test]
fn the_uninstall_list_covers_the_whole_builtin_table_plus_the_extra_list_whatever_is_ignored() {
    let ignoring = ExtRules::parse("tvx", "png,tvx");
    let install = supported_extensions(&ignoring);
    let remove = removal_extensions(&ignoring);
    assert!(!install.contains(&"png".to_owned()));
    for e in crate::collection::IMAGE_EXTENSIONS {
        assert!(remove.contains(&(*e).to_owned()), "{e}");
    }
    assert!(remove.contains(&"tvx".to_owned()));
    // 설치 때보다 규칙이 바뀌어도(무시 목록이 달라도) 설치한 키는 제거 목록에 든다.
    let before = supported_extensions(&ExtRules::default());
    let later = removal_extensions(&ExtRules::parse("", "jpg,png"));
    assert!(before.iter().all(|e| later.contains(e)));
    let (_, dead, _) = parse_reg(&windows_uninstall_reg(&later).expect("제거"));
    assert!(dead.iter().any(|k| k.contains(".png")));
}
