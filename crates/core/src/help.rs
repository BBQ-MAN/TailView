//! 도움말 표(#단축키 표·도움말 화면). 화면은 `COMMANDS` 표에서 그대로 만든다: 행 하나가 명령 하나이고, 순서·문구·
//! 단축키가 모두 표에서 나오므로 도움말이 단축키 표와 어긋날 수 없다(시험이 개수·내용을 표와 대조한다).

use crate::command::{COMMANDS, CommandId, Key, KeyChord, KeyOverrides};
use crate::i18n::{Lang, text};

/// 도움말 한 줄.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpRow {
    pub id: CommandId,
    pub label: &'static str,
    /// 기본 단축키들("Cmd+O", "Space" …). 키가 없는 명령(마우스·끌어 놓기 전용)은 빈 목록.
    pub keys: Vec<String>,
}

/// 키 하나의 표시 이름.
fn key_name(key: Key) -> String {
    match key {
        Key::Char(c) => c.to_uppercase().collect(),
        Key::Escape => "Esc".into(),
        Key::Enter => "Enter".into(),
        Key::Space => "Space".into(),
        Key::Backspace => "Backspace".into(),
        Key::Left => "←".into(),
        Key::Right => "→".into(),
        Key::Up => "↑".into(),
        Key::Down => "↓".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PgUp".into(),
        Key::PageDown => "PgDn".into(),
        Key::Delete => "Del".into(),
        Key::F(n) => format!("F{n}"),
    }
}

/// 키 조합의 표시: "Cmd+Shift+R". `primary`는 macOS면 "Cmd", 아니면 "Ctrl"로 호출자가 정한다.
pub fn format_chord(chord: &KeyChord, primary: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if chord.mods.primary {
        parts.push(primary.to_owned());
    }
    if chord.mods.alt {
        parts.push("Alt".into());
    }
    if chord.mods.shift {
        parts.push("Shift".into());
    }
    parts.push(key_name(chord.key));
    parts.join("+")
}

/// `COMMANDS` 표의 모든 행(표 순서)을 도움말 줄로(기본 단축키).
pub fn help_rows(lang: Lang, primary: &str) -> Vec<HelpRow> {
    help_rows_with(lang, primary, &KeyOverrides::default())
}

/// 사용자가 바꾼 단축키(`overrides`)를 반영한 도움말 줄: 키 입력을 해석하는 키맵과 같은 `keys_for`에서 나온다.
pub fn help_rows_with(lang: Lang, primary: &str, overrides: &KeyOverrides) -> Vec<HelpRow> {
    COMMANDS
        .iter()
        .map(|d| HelpRow {
            id: d.id,
            label: text(lang, d.label),
            keys: overrides
                .keys_for(d.id)
                .iter()
                .map(|k| format_chord(k, primary))
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Mods;

    #[test]
    fn the_help_has_exactly_one_row_per_table_command_in_table_order_in_both_languages() {
        for lang in [Lang::Ko, Lang::En] {
            let rows = help_rows(lang, "Ctrl");
            assert_eq!(rows.len(), COMMANDS.len(), "도움말 항목 수 = 표 행 수");
            for (row, def) in rows.iter().zip(COMMANDS) {
                assert_eq!(row.id, def.id);
                assert_eq!(row.label, text(lang, def.label), "{:?}", def.id);
                assert!(!row.label.trim().is_empty());
                assert_eq!(row.keys.len(), def.keys.len(), "{:?}", def.id);
            }
        }
    }

    #[test]
    fn every_default_key_of_the_table_is_shown_exactly_as_formatted() {
        let rows = help_rows(Lang::Ko, "Cmd");
        for (row, def) in rows.iter().zip(COMMANDS) {
            for (shown, chord) in row.keys.iter().zip(def.keys) {
                assert_eq!(shown, &format_chord(chord, "Cmd"));
                assert!(!shown.is_empty(), "{shown}");
            }
        }
        // 표에 키가 있는 명령은 도움말에도 키가 있다.
        let with_keys = COMMANDS.iter().filter(|d| !d.keys.is_empty()).count();
        assert_eq!(
            rows.iter().filter(|r| !r.keys.is_empty()).count(),
            with_keys
        );
    }

    #[test]
    fn chords_are_written_with_the_platform_primary_key_and_ordered_modifiers() {
        let chord = |key, primary, shift, alt| KeyChord {
            key,
            mods: Mods {
                primary,
                shift,
                alt,
            },
        };
        assert_eq!(
            format_chord(&chord(Key::Char('o'), true, false, false), "Cmd"),
            "Cmd+O"
        );
        assert_eq!(
            format_chord(&chord(Key::Char('r'), true, true, false), "Ctrl"),
            "Ctrl+Shift+R"
        );
        assert_eq!(
            format_chord(&chord(Key::Char('1'), false, false, true), "Ctrl"),
            "Alt+1"
        );
        assert_eq!(
            format_chord(&chord(Key::Right, false, true, false), "Ctrl"),
            "Shift+→"
        );
        assert_eq!(
            format_chord(&chord(Key::F(11), false, false, false), "Ctrl"),
            "F11"
        );
        assert_eq!(
            format_chord(&chord(Key::PageDown, false, false, false), "Ctrl"),
            "PgDn"
        );
        assert_eq!(
            format_chord(&chord(Key::Space, false, false, false), "Ctrl"),
            "Space"
        );
    }

    #[test]
    fn the_help_commands_have_keys_and_are_listed_in_the_help_itself() {
        let rows = help_rows(Lang::En, "Ctrl");
        let help = rows.iter().find(|r| r.id.as_str() == "ui.help").unwrap();
        assert!(
            help.keys.contains(&"F1".to_owned()) && help.keys.contains(&"?".to_owned()),
            "{:?}",
            help.keys
        );
        let close = rows
            .iter()
            .find(|r| r.id.as_str() == "ui.help_close")
            .unwrap();
        assert_eq!(close.keys, vec!["Esc".to_owned()]);
    }

    #[test]
    fn the_slideshow_and_kiosk_keys_are_in_the_help_table_with_their_labels_in_both_languages() {
        let find = |rows: &[HelpRow], id: &str| {
            rows.iter()
                .find(|r| r.id.as_str() == id)
                .map(|r| (r.label, r.keys.clone()))
                .unwrap_or_else(|| panic!("도움말에 {id}가 없다"))
        };
        let ko = help_rows(Lang::Ko, "Ctrl");
        let en = help_rows(Lang::En, "Ctrl");
        let keys = |id: &str| find(&ko, id).1;
        assert_eq!(keys("show.toggle"), ["F5"]);
        assert_eq!(keys("show.pause"), ["Space"]);
        assert_eq!(keys("show.interval_up"), ["Shift+↑"]);
        assert_eq!(keys("show.interval_down"), ["Shift+↓"]);
        assert_eq!(keys("show.loop"), ["Shift+L"]);
        assert_eq!(keys("show.order"), ["Shift+O"]);
        assert_eq!(keys("show.progress"), ["Shift+B"]);
        assert_eq!(keys("show.anim_wait"), ["Shift+W"]);
        assert_eq!(keys("kiosk.quit"), ["Ctrl+Shift+Q", "Alt+Shift+Q"]);
        for n in 1..=9 {
            assert_eq!(keys(&format!("show.interval_{n}")), [n.to_string()]);
            assert!(
                find(&ko, &format!("show.interval_{n}"))
                    .0
                    .contains(&format!("{n}초"))
            );
            assert!(
                find(&en, &format!("show.interval_{n}"))
                    .0
                    .contains(&n.to_string())
            );
        }
        assert!(
            find(&ko, "kiosk.quit").0.contains("Esc"),
            "Esc 길게 누르기도 안내한다"
        );
        for label in [find(&ko, "kiosk.quit").0, find(&en, "kiosk.quit").0] {
            assert!(
                label.contains("macOS") && label.contains("Alt+Shift+Q"),
                "macOS는 Cmd+Shift+Q가 앱에 오지 않는다고 안내한다: {label}"
            );
        }
        assert_ne!(find(&ko, "show.toggle").0, find(&en, "show.toggle").0);
    }
}
