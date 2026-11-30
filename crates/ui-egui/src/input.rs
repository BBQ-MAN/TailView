//! egui 입력 → 코어 입력 변환. 어떤 명령이 걸리는지는 코어 `Keymap`이 정한다(여기는 번역만).

use eframe::egui;
use tailview_core::{Key, KeyChord, Mods};

/// 눈금 하나(약 50 pt)당 이만큼 곱한다. 1 눈금 ≈ 1.1배.
const WHEEL_ZOOM_PER_POINT: f32 = 0.002;
/// 한 프레임에 곱할 수 있는 한도(터치패드 튀는 값 방지).
const MAX_FRAME_FACTOR: f32 = 4.0;

/// egui 키를 코어 키로 바꾼다. 코어가 모르는 키는 `None`.
pub fn key_from_egui(key: egui::Key) -> Option<Key> {
    use egui::Key as K;
    Some(match key {
        K::Escape => Key::Escape,
        K::Enter => Key::Enter,
        K::Space => Key::Space,
        K::Backspace => Key::Backspace,
        K::ArrowLeft => Key::Left,
        K::ArrowRight => Key::Right,
        K::ArrowUp => Key::Up,
        K::ArrowDown => Key::Down,
        K::Home => Key::Home,
        K::End => Key::End,
        K::PageUp => Key::PageUp,
        K::PageDown => Key::PageDown,
        K::Delete => Key::Delete,
        K::Plus => Key::Char('+'),
        K::Minus => Key::Char('-'),
        K::Equals => Key::Char('='),
        K::Comma => Key::Char(','),
        K::Period => Key::Char('.'),
        K::OpenBracket => Key::Char('['),
        K::CloseBracket => Key::Char(']'),
        K::Questionmark => Key::Char('?'),
        K::F1 => Key::F(1),
        K::F2 => Key::F(2),
        K::F3 => Key::F(3),
        K::F4 => Key::F(4),
        K::F5 => Key::F(5),
        K::F6 => Key::F(6),
        K::F7 => Key::F(7),
        K::F8 => Key::F(8),
        K::F9 => Key::F(9),
        K::F10 => Key::F(10),
        K::F11 => Key::F(11),
        K::F12 => Key::F(12),
        other => {
            let mut chars = other.name().chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphanumeric() => Key::Char(c.to_ascii_lowercase()),
                _ => return None,
            }
        }
    })
}

/// 키 조합으로 바꾼다. `primary`는 Windows Ctrl·macOS Cmd(`Modifiers::command`).
pub fn chord_from_egui(key: egui::Key, mods: egui::Modifiers) -> Option<KeyChord> {
    let key = key_from_egui(key)?;
    // '+'·'?'는 자판에 따라 Shift를 눌러야 나오므로 Shift는 무시한다.
    let shift = mods.shift && !matches!(key, Key::Char('+' | '?'));
    Some(KeyChord {
        key,
        mods: Mods {
            primary: mods.command,
            shift,
            alt: mods.alt,
        },
    })
}

/// 휠(점 단위 세로 이동량, 위로 굴리면 +) → 이번 프레임 배율 곱. NaN·무한은 1배.
pub fn wheel_factor(scroll_y: f32) -> f32 {
    if !scroll_y.is_finite() {
        return 1.0;
    }
    (scroll_y * WHEEL_ZOOM_PER_POINT)
        .exp()
        .clamp(1.0 / MAX_FRAME_FACTOR, MAX_FRAME_FACTOR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tailview_core::{COMMANDS, Keymap, ViewMode};

    const NONE: egui::Modifiers = egui::Modifiers::NONE;

    fn shift() -> egui::Modifiers {
        egui::Modifiers {
            shift: true,
            ..NONE
        }
    }

    fn lookup(key: egui::Key, mods: egui::Modifiers) -> Option<&'static str> {
        let chord = chord_from_egui(key, mods)?;
        Keymap::default_keymap()
            .lookup(ViewMode::Single, chord)
            .map(|id| id.as_str())
    }

    #[test]
    fn letters_and_digits_become_lowercase_chars() {
        assert_eq!(key_from_egui(egui::Key::R), Some(Key::Char('r')));
        assert_eq!(key_from_egui(egui::Key::Num0), Some(Key::Char('0')));
        assert_eq!(key_from_egui(egui::Key::Num3), Some(Key::Char('3')));
    }

    #[test]
    fn unknown_keys_are_ignored() {
        assert_eq!(key_from_egui(egui::Key::F13), None);
        assert_eq!(key_from_egui(egui::Key::Tab), None);
    }

    #[test]
    fn default_shortcuts_map_to_commands() {
        assert_eq!(lookup(egui::Key::R, NONE), Some("view.rotate_cw"));
        assert_eq!(lookup(egui::Key::R, shift()), Some("view.rotate_ccw"));
        assert_eq!(lookup(egui::Key::H, NONE), Some("view.flip_h"));
        assert_eq!(lookup(egui::Key::V, NONE), Some("view.flip_v"));
        assert_eq!(lookup(egui::Key::Plus, NONE), Some("view.zoom_in"));
        assert_eq!(lookup(egui::Key::Plus, shift()), Some("view.zoom_in"));
        assert_eq!(lookup(egui::Key::Minus, NONE), Some("view.zoom_out"));
        let cmd = egui::Modifiers::COMMAND;
        assert_eq!(lookup(egui::Key::O, cmd), Some("file.open_dialog"));
        assert_eq!(lookup(egui::Key::Num0, cmd), Some("view.fit"));
        assert_eq!(lookup(egui::Key::Num1, cmd), Some("view.actual"));
        assert_eq!(lookup(egui::Key::Num2, cmd), Some("view.fit_width"));
        assert_eq!(lookup(egui::Key::Num3, cmd), Some("view.fit_height"));
        assert_eq!(lookup(egui::Key::Backspace, cmd), Some("view.reset_view"));
    }

    #[test]
    fn plain_key_does_not_trigger_command_shortcut() {
        assert_eq!(lookup(egui::Key::O, NONE), None);
        assert_eq!(lookup(egui::Key::Num0, NONE), None);
    }

    #[test]
    fn every_default_shortcut_is_reachable_from_egui() {
        // 표의 모든 기본 단축키가 egui 키 하나에서 나올 수 있어야 키보드만으로 모든 명령에 닿는다.
        let reachable = |k: Key| egui::Key::ALL.iter().any(|&e| key_from_egui(e) == Some(k));
        for def in COMMANDS {
            for chord in def.keys {
                assert!(reachable(chord.key), "{:?}", def.id);
            }
        }
    }

    #[test]
    fn wheel_up_zooms_in_down_zooms_out() {
        assert!(wheel_factor(50.0) > 1.0);
        assert!(wheel_factor(-50.0) < 1.0);
        assert!((wheel_factor(0.0) - 1.0).abs() < f32::EPSILON);
        let up_then_down = wheel_factor(30.0) * wheel_factor(-30.0);
        assert!((up_then_down - 1.0).abs() < 1e-5);
    }

    #[test]
    fn wheel_factor_is_bounded_and_survives_garbage() {
        assert!(wheel_factor(1.0e9) <= MAX_FRAME_FACTOR);
        assert!(wheel_factor(-1.0e9) >= 1.0 / MAX_FRAME_FACTOR);
        assert!((wheel_factor(f32::NAN) - 1.0).abs() < f32::EPSILON);
        assert!((wheel_factor(f32::INFINITY) - 1.0).abs() < f32::EPSILON);
    }
}
