use super::*;
use crate::command::{COMMANDS, Key, KeyChord, Keymap, Mods};
use crate::view::ViewMode;

const MODES: [ViewMode; 3] = [ViewMode::Single, ViewMode::Spread, ViewMode::Webtoon];

fn plain(c: char) -> KeyChord {
    KeyChord {
        key: Key::Char(c),
        mods: Mods::default(),
    }
}
fn with_key(key: Key, primary: bool, shift: bool, alt: bool) -> KeyChord {
    KeyChord {
        key,
        mods: Mods {
            primary,
            shift,
            alt,
        },
    }
}
fn fk(n: u8) -> KeyChord {
    with_key(Key::F(n), false, false, false)
}
fn cmd(id: &str) -> CommandId {
    find_command(id).map(|d| d.id).expect("표에 있는 id")
}
fn lookup(km: &Keymap, mode: ViewMode, chord: KeyChord) -> Option<&'static str> {
    km.lookup(mode, chord).map(CommandId::as_str)
}

#[test]
fn without_overrides_the_keymap_is_the_default_table_for_every_mode_and_key() {
    let user = KeyOverrides::default().keymap();
    let base = Keymap::default_keymap();
    for d in COMMANDS {
        for &mode in d.modes {
            for &k in d.keys {
                assert_eq!(user.bound(mode, k), base.bound(mode, k), "{:?} {k:?}", d.id);
            }
        }
    }
    for d in COMMANDS {
        assert_eq!(KeyOverrides::default().keys_for(d.id), d.keys, "{:?}", d.id);
    }
}

#[test]
fn rebinding_moves_the_command_and_frees_its_default_keys() {
    let mut o = KeyOverrides::default();
    o.set("view.rotate_cw", vec![fk(6)]).expect("바꿈");
    let km = o.keymap();
    for mode in MODES {
        assert_eq!(lookup(&km, mode, fk(6)), Some("view.rotate_cw"), "{mode:?}");
        assert_eq!(
            lookup(&km, mode, plain('r')),
            None,
            "기본 키는 풀린다 {mode:?}"
        );
    }
    assert!(o.is_custom(cmd("view.rotate_cw")));
    assert!(!o.is_custom(cmd("view.rotate_ccw")));
    // 다른 명령은 그대로.
    assert_eq!(
        lookup(
            &km,
            ViewMode::Single,
            with_key(Key::Char('r'), false, true, false)
        ),
        Some("view.rotate_ccw")
    );
}

#[test]
fn a_command_can_be_turned_off_and_reset() {
    let mut o = KeyOverrides::default();
    o.set("view.flip_h", vec![]).expect("끔");
    assert!(o.keys_for(cmd("view.flip_h")).is_empty());
    assert_eq!(lookup(&o.keymap(), ViewMode::Single, plain('h')), None);
    o.reset("view.flip_h");
    assert_eq!(
        lookup(&o.keymap(), ViewMode::Single, plain('h')),
        Some("view.flip_h")
    );
    o.set("view.flip_h", vec![fk(8)]).expect("바꿈");
    o.set("view.flip_v", vec![fk(9)]).expect("바꿈");
    o.reset_all();
    assert_eq!(o, KeyOverrides::default());
}

#[test]
fn a_key_already_used_by_another_command_is_a_conflict_and_changes_nothing() {
    let mut o = KeyOverrides::default();
    assert_eq!(
        o.set("view.flip_h", vec![plain('r')]),
        Err(BindError::Conflict(cmd("view.rotate_cw")))
    );
    assert_eq!(o, KeyOverrides::default());
    // 비어 있던 키는 된다. 같은 키를 두 번째 명령이 또 노리면 충돌.
    o.set("view.flip_h", vec![fk(6)]).expect("빈 키");
    assert_eq!(
        o.set("view.flip_v", vec![fk(6)]),
        Err(BindError::Conflict(cmd("view.flip_h")))
    );
    // 기본 키가 풀리면 다른 명령이 그 키를 쓸 수 있다.
    o.set("view.rotate_cw", vec![]).expect("끔");
    o.set("view.flip_v", vec![plain('r')]).expect("풀린 키");
}

#[test]
fn every_default_key_of_another_command_is_a_conflict_in_every_overlapping_mode() {
    // 전수: 모든 명령 A × 다른 명령 B의 기본 키 c. A와 B의 모드가 겹치고 A의 기본 키에도 c가 없으면 충돌이어야 한다.
    for a in COMMANDS {
        for b in COMMANDS {
            if a.id == b.id || a.id.as_str() == "kiosk.quit" {
                continue;
            }
            for &c in b.keys {
                let overlap = a.modes.iter().any(|m| b.modes.contains(m));
                if !overlap || a.keys.contains(&c) || is_reserved(c) {
                    continue;
                }
                let mut o = KeyOverrides::default();
                // 걸려 있는 명령이 여럿이면 표에서 앞선 것이 보고된다: 보고된 명령이 그 키를 기본으로 쓰고 모드가 겹치면 된다.
                let got = o.set(a.id.as_str(), vec![c]);
                let ok = matches!(got, Err(BindError::Conflict(x)) if find_command(x.as_str())
                    .is_some_and(|d| d.keys.contains(&c) && d.modes.iter().any(|m| a.modes.contains(m))));
                assert!(ok, "{:?} <- {c:?} (B={:?}): {got:?}", a.id, b.id);
            }
        }
    }
}

#[test]
fn reserved_keys_and_the_kiosk_quit_command_cannot_be_changed() {
    let esc = with_key(Key::Escape, false, false, false);
    let mut o = KeyOverrides::default();
    assert!(is_reserved(esc));
    for d in COMMANDS {
        if d.id.as_str() == "kiosk.quit" || d.keys.contains(&esc) {
            continue; // Esc가 이미 자기 키인 명령은 그대로 받는다
        }
        assert_eq!(
            o.set(d.id.as_str(), vec![esc]),
            Err(BindError::Reserved),
            "{:?}",
            d.id
        );
    }
    let quit = find_command("kiosk.quit").expect("표");
    for &k in quit.keys {
        assert!(is_reserved(k), "{k:?}");
        assert_eq!(o.set("view.flip_h", vec![k]), Err(BindError::Reserved));
    }
    assert_eq!(
        o.set("kiosk.quit", vec![plain('q')]),
        Err(BindError::Locked)
    );
    assert_eq!(o.set("kiosk.quit", vec![]), Err(BindError::Locked));
    // Esc가 걸린 명령은 다른 키를 줘도 Esc를 잃지 않는다(끄기도 마찬가지).
    o.set("ui.help_close", vec![]).expect("끔");
    assert!(o.keys_for(cmd("ui.help_close")).contains(&esc));
    assert_eq!(
        lookup(&o.keymap(), ViewMode::Single, esc),
        Some("ui.help_close").or(lookup(&Keymap::default_keymap(), ViewMode::Single, esc))
    );
    for &k in quit.keys {
        assert_eq!(o.keys_for(quit.id), quit.keys);
        assert_eq!(lookup(&o.keymap(), ViewMode::Single, k), Some("kiosk.quit"));
    }
}

#[test]
fn bad_requests_are_rejected_without_changing_anything() {
    let mut o = KeyOverrides::default();
    assert_eq!(
        o.set("no.such.command", vec![fk(6)]),
        Err(BindError::UnknownCommand)
    );
    let many: Vec<_> = (6..=10).map(fk).collect();
    assert_eq!(o.set("view.flip_h", many), Err(BindError::TooMany));
    assert_eq!(o, KeyOverrides::default());
    // 같은 키를 두 번 적으면 하나로 친다.
    o.set("view.flip_h", vec![fk(6), fk(6)])
        .expect("중복은 합친다");
    assert_eq!(o.keys_for(cmd("view.flip_h")), vec![fk(6)]);
}

#[test]
fn restoring_a_default_overlap_is_allowed() {
    // 방향키는 기본에서도 패닝과 이전·다음이 같이 쓴다(켜진 첫 명령). 기본 키를 되돌려 받는 것은 충돌이 아니다.
    let right = with_key(Key::Right, false, false, false);
    let mut o = KeyOverrides::default();
    o.set("nav.next", vec![right]).expect("기본 겹침");
    assert!(o.keys_for(cmd("nav.next")).contains(&right));
}

#[test]
fn chord_text_round_trips_for_every_key_kind_and_modifier() {
    let mut keys = vec![
        Key::Escape,
        Key::Enter,
        Key::Space,
        Key::Backspace,
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Delete,
        Key::Char('a'),
        Key::Char('0'),
        Key::Char('+'),
        Key::Char('-'),
        Key::Char(','),
        Key::Char('['),
        Key::Char('?'),
    ];
    keys.extend((1..=12).map(Key::F));
    for key in keys {
        for bits in 0..8u8 {
            let c = with_key(key, bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
            let t = chord_token(&c);
            assert_eq!(parse_chord(&t), Some(c), "{t}");
        }
    }
}

#[test]
fn garbage_chord_text_is_rejected() {
    for t in [
        "",
        "+",
        "primary+",
        "shift+shift",
        "primary+primary+r",
        "ctrl+r",
        "f0",
        "f13",
        "ab",
        "A",
        "primary+shift+alt+",
        "r r",
        "\u{0}",
        "é",
        "r\n",
        "primary+\t",
        "pageup2",
        "😀",
    ] {
        assert_eq!(parse_chord(t), None, "{t:?}");
    }
}

#[test]
fn saved_lines_read_back_the_same_and_defaults_are_not_written() {
    let mut o = KeyOverrides::default();
    o.set(
        "view.rotate_cw",
        vec![fk(6), with_key(Key::F(9), true, false, false)],
    )
    .expect("바꿈");
    o.set("view.flip_h", vec![]).expect("끔");
    let lines = o.to_lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    let back = KeyOverrides::from_lines(lines.iter().map(String::as_str));
    assert_eq!(back, o);
    assert_eq!(KeyOverrides::default().to_lines(), Vec::<String>::new());
    // 기본과 같은 목록은 바뀌지 않은 것으로 센다.
    let same = format!("view.flip_h\t{}", chord_token(&plain('h')));
    assert_eq!(
        KeyOverrides::from_lines([same.as_str()]),
        KeyOverrides::default()
    );
}

#[test]
fn damaged_lines_fall_back_to_the_defaults_item_by_item() {
    let long = "x".repeat(100_000);
    let lines = [
        "no.such.command\tj",         // 모르는 명령: 무시
        "view.flip_v\tzzz",           // 못 읽는 키: 그 항목만 무시
        "view.rotate_ccw\tf6\tf6",    // 중복: 하나로
        "view.flip_h\tf6",            // 위 항목과 같은 키: 충돌이라 뒤의 것이 버려진다
        "view.fit\tescape",           // 예약 키: 버린다
        "kiosk.quit\tq",              // 잠긴 명령: 무시
        "view.actual\tr\ts\tt\tu\tv", // 키 5개: 항목 통째로 무시
        "\t\t",                       // 빈 id
        long.as_str(),                // 거대한 줄
    ];
    let o = KeyOverrides::from_lines(lines);
    assert_eq!(o.keys_for(cmd("view.rotate_ccw")), vec![fk(6)]);
    assert_eq!(
        o.keys_for(cmd("view.flip_h")),
        find_command("view.flip_h").expect("표").keys
    );
    assert_eq!(
        o.keys_for(cmd("view.flip_v")),
        find_command("view.flip_v").expect("표").keys
    );
    assert_eq!(
        o.keys_for(cmd("view.actual")),
        find_command("view.actual").expect("표").keys
    );
    assert_eq!(
        o.keys_for(cmd("kiosk.quit")),
        find_command("kiosk.quit").expect("표").keys
    );
    // 같은 명령이 두 줄이면 뒤의 것이 이긴다.
    let o = KeyOverrides::from_lines(["view.flip_h\tf6", "view.flip_h\tf7"]);
    assert_eq!(o.keys_for(cmd("view.flip_h")), vec![fk(7)]);
    // 읽은 결과는 항상 충돌이 없다: 어떤 키도 같은 모드에서 두 명령에 겹쳐 걸리지 않는다(기본 겹침 제외).
    let km = KeyOverrides::from_lines(["view.flip_h\tf6", "view.flip_v\tf6", "view.rotate_cw\tf6"])
        .keymap();
    assert_eq!(km.bound(ViewMode::Single, fk(6)).len(), 1);
}

#[test]
fn the_help_shows_exactly_the_keys_that_work() {
    let mut o = KeyOverrides::default();
    o.set("view.rotate_cw", vec![fk(6)]).expect("바꿈");
    o.set("view.flip_h", vec![]).expect("끔");
    let km = o.keymap();
    for d in COMMANDS {
        let shown = o.keys_for(d.id);
        for &mode in d.modes {
            for &k in &shown {
                assert!(
                    km.bound(mode, k).contains(&d.id),
                    "표시된 키가 동작하지 않는다 {:?} {k:?}",
                    d.id
                );
            }
        }
        // 반대로 키맵이 이 명령에 걸어 둔 키는 모두 표시된다.
        for &mode in &MODES {
            for c in all_chords() {
                if km.bound(mode, c).contains(&d.id) {
                    assert!(
                        shown.contains(&c),
                        "동작하는 키가 도움말에 없다 {:?} {c:?}",
                        d.id
                    );
                }
            }
        }
    }
    let rows = crate::help::help_rows_with(crate::i18n::Lang::En, "Ctrl", &o);
    let row = |id: &str| rows.iter().find(|r| r.id.as_str() == id).expect("행");
    assert_eq!(row("view.rotate_cw").keys, vec!["F6".to_owned()]);
    assert!(row("view.flip_h").keys.is_empty());
    assert_eq!(row("view.flip_v").keys, vec!["V".to_owned()]);
}

fn all_chords() -> Vec<KeyChord> {
    let mut v: Vec<KeyChord> = COMMANDS
        .iter()
        .flat_map(|d| d.keys.iter().copied())
        .collect();
    v.extend((6..=12).map(fk));
    v
}

#[test]
fn a_custom_keymap_cannot_loosen_the_kiosk_allow_list() {
    use crate::view::Viewer;
    let mut o = KeyOverrides::default();
    o.set("view.flip_h", vec![fk(7)]).expect("바꿈");
    o.set("file.open_dialog", vec![fk(6)]).expect("바꿈");
    let km = o.keymap();
    let mut v = Viewer::new();
    v.set_kiosk(true);
    for n in [7, 6] {
        let id = km.lookup(ViewMode::Single, fk(n)).expect("키에 걸린 명령");
        let def = find_command(id.as_str()).expect("표");
        let before = v.state().clone();
        assert!(v.execute((def.build)()).is_empty(), "{:?}", def.id);
        assert_eq!(v.state(), &before, "{:?}", def.id);
    }
    // 종료 키는 풀 수 없다.
    let quit = find_command("kiosk.quit").expect("표");
    let mut o2 = KeyOverrides::default();
    for d in COMMANDS {
        let _ = o2.set(d.id.as_str(), vec![]);
    }
    for &k in quit.keys {
        assert_eq!(
            lookup(&o2.keymap(), ViewMode::Single, k),
            Some("kiosk.quit")
        );
    }
}

#[test]
fn giving_a_default_key_back_is_checked_for_conflicts_too_across_the_whole_table() {
    // 회전 끔 → 뒤집기에 R → 회전을 R로 되돌리기는 충돌이다(뒤집기가 조용히 키를 잃지 않는다).
    let mut ov = KeyOverrides::default();
    let (rot, flip) = ("view.rotate_cw", "view.flip_h");
    ov.set(rot, vec![]).expect("끔");
    ov.set(flip, vec![plain('r')]).expect("지정");
    assert_eq!(
        ov.set(rot, vec![plain('r')]),
        Err(BindError::Conflict(cmd(flip)))
    );
    assert_eq!(
        ov.keys_for(cmd(flip)),
        [plain('r')],
        "아무것도 바뀌지 않는다"
    );
    assert!(ov.keys_for(cmd(rot)).is_empty());

    // 표 전체: A의 기본 키 k마다, 그 키를 쓸 수 있는 다른 모든 명령 B에 대해 A 끔 → B=k → A=k.
    let mut cases = 0;
    for a in COMMANDS.iter().filter(|d| d.id.as_str() != "kiosk.quit") {
        for &k in a.keys.iter().filter(|k| !is_reserved(**k)) {
            for b in COMMANDS.iter().filter(|b| {
                b.id != a.id
                    && b.id.as_str() != "kiosk.quit"
                    && !b.keys.contains(&k)
                    && b.modes.iter().any(|m| a.modes.contains(m))
            }) {
                let mut ov = KeyOverrides::default();
                ov.set(a.id.as_str(), vec![]).expect("끔");
                if ov.set(b.id.as_str(), vec![k]).is_err() {
                    continue; // 이 단계에서 이미 거부(다른 명령이 가진 키)
                }
                cases += 1;
                let before = ov.clone();
                assert_eq!(
                    ov.set(a.id.as_str(), vec![k]),
                    Err(BindError::Conflict(b.id)),
                    "{} 끔 → {}={k:?} → {} 되돌림",
                    a.id.as_str(),
                    b.id.as_str(),
                    a.id.as_str()
                );
                assert_eq!(ov, before, "거부되면 아무것도 바뀌지 않는다");
            }
        }
    }
    assert!(cases > 100, "{cases}");
    // 기본 겹침(방향키)을 그대로 되돌려 받는 것은 여전히 허용된다.
    let mut ov = KeyOverrides::default();
    for d in COMMANDS {
        ov.set(d.id.as_str(), d.keys.to_vec()).ok();
    }
    assert_eq!(ov, KeyOverrides::default());
}
