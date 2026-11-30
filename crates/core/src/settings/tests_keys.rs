use super::*;
use crate::command::{Key, KeyChord, Mods};

fn fk(n: u8) -> KeyChord {
    KeyChord {
        key: Key::F(n),
        mods: Mods::default(),
    }
}

#[test]
fn key_overrides_survive_a_save_and_read_round_trip() {
    let mut s = Settings::default();
    s.keys.set("view.rotate_cw", vec![fk(6)]).expect("바꿈");
    s.keys.set("view.flip_h", vec![]).expect("끔");
    let back = Settings::parse(&s.to_text());
    assert_eq!(back.keys, s.keys);
    assert_eq!(back, s);
    // 바꾸지 않은 설정은 `bind` 줄을 쓰지 않는다.
    assert!(!Settings::default().to_text().contains("bind"));
}

#[test]
fn damaged_bind_lines_fall_back_per_item_and_never_reject_the_file() {
    let text = "version = 1\nbind = view.rotate_cw\tf6\nbind = nope\tf7\nbind = view.flip_v\tgarbage\n\
                bind = view.flip_h\tprimary+primary+x\nbind = view.zoom_in\tesc\nbind\nbind = \n";
    let s = Settings::try_parse(text).expect("파일은 쓸 수 있다");
    assert_eq!(s.keys.to_lines(), vec!["view.rotate_cw\tf6".to_owned()]);
}

#[test]
fn another_window_changes_to_the_keys_are_merged_unless_we_changed_them_too() {
    let base = Settings::default();
    let mut disk = base.clone();
    disk.keys.set("view.flip_h", vec![fk(7)]).expect("바꿈");
    let mut mine = base.clone();
    mine.merge_external(&base, &disk);
    assert_eq!(mine.keys, disk.keys, "우리가 안 바꿨으면 남의 것");
    let mut mine = base.clone();
    mine.keys.set("view.flip_v", vec![fk(8)]).expect("바꿈");
    let ours = mine.keys.clone();
    mine.merge_external(&base, &disk);
    assert_eq!(mine.keys, ours, "바꿨으면 우리 것");
}

#[test]
fn window_position_renderer_and_extension_rules_round_trip_and_recover_per_item() {
    let mut s = Settings {
        window_pos: Some((-1200, 40)),
        renderer: crate::placement::RendererChoice::Gl,
        exts: crate::collection::ExtRules::parse("tvx,Foo", ".jpg"),
        remember_window: true,
        ..Settings::default()
    };
    let back = Settings::parse(&s.to_text());
    assert_eq!(back, s);
    // 끄면 위치는 저장하지도 읽지도 않는다.
    s.remember_window = false;
    assert!(!s.to_text().contains("window_pos"));
    let off = Settings::parse("version = 1\nremember_window = false\nwindow_pos = 5,5\n");
    assert_eq!((off.remember_window, off.window_pos), (false, None));
    // 항목별 복구: 못 읽는 값은 기본값.
    let bad = Settings::parse(
        "version = 1\nwindow_pos = 1,2,3\nrenderer = Metal2\nextra_ext = a/b,ok,é\nignore_ext = ..\n",
    );
    assert_eq!(bad.window_pos, None);
    assert_eq!(bad.renderer, crate::placement::RendererChoice::Auto);
    assert_eq!(bad.exts.extra(), ["ok"]);
    assert!(bad.exts.ignore().is_empty());
    // 이 운영체제에 없는 렌더러는 자동으로.
    let other = if cfg!(target_os = "macos") {
        "dx12"
    } else {
        "metal"
    };
    assert_eq!(
        Settings::parse(&format!("version = 1\nrenderer = {other}\n")).renderer,
        crate::placement::RendererChoice::Auto
    );
}
