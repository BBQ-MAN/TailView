//! 단축키 사용자 지정(#N1): 기본 표(`COMMANDS`) 위에 사용자 덮어쓰기를 얹는다. 충돌·예약 키·상한 검사와 설정 파일 줄 형식이 여기
//! 한 곳에 있고, 입력 해석(`Keymap`)·도움말(`help_rows_with`)이 같은 결과(`keys_for`)를 쓴다.
//!
//! 규칙: (1) 덮어쓴 명령은 기본 키를 모두 잃고 지정한 키만 갖는다(빈 목록 = 끔). (2) 같은 모드에서 이미 다른 명령이 쓰는 키는
//! 충돌이다. 기본 표가 이미 겹쳐 쓰는 키(방향키: 패닝/이전·다음)를 그 명령이 기본으로 되돌려 받는 것만 예외. (3) 예약 키(Esc,
//! 키오스크 종료 키)는 지정할 수 없고, 예약 키가 걸린 명령은 덮어써도 그 키를 잃지 않으며, `kiosk.quit`는 덮어쓸 수 없다.
//! 키오스크 허용 목록은 `Viewer::execute`가 거부 기본으로 지키므로 키맵이 무엇을 가리켜도 풀리지 않는다.

use super::{COMMANDS, CommandDef, CommandId, Key, KeyChord, Keymap, Mods, find_command};
use crate::view::ViewMode;
use std::collections::HashMap;

/// 한 명령에 지정할 수 있는 키 수.
pub const MAX_KEYS_PER_COMMAND: usize = 4;
/// 설정 파일 한 줄의 상한(이보다 긴 줄은 버린다).
const MAX_LINE: usize = 512;
/// 덮어쓸 수 없는 명령(키오스크 종료).
const LOCKED: &str = "kiosk.quit";

/// 지정을 거부하는 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindError {
    UnknownCommand,
    /// 덮어쓸 수 없는 명령(키오스크 종료).
    Locked,
    /// 예약 키(Esc·키오스크 종료 키).
    Reserved,
    /// 같은 모드에서 이 명령이 이미 쓰고 있다.
    Conflict(CommandId),
    TooMany,
}

/// 예약 키인가: Esc(보조키 없이)와 키오스크 종료 키.
pub fn is_reserved(chord: KeyChord) -> bool {
    let esc = KeyChord {
        key: Key::Escape,
        mods: Mods::default(),
    };
    chord == esc || find_command(LOCKED).is_some_and(|d| d.keys.contains(&chord))
}

/// 사용자가 덮어쓴 키(명령별). 표 순서로 정리돼 있고, 기본과 같은 항목은 담지 않는다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyOverrides {
    entries: Vec<(CommandId, Vec<KeyChord>)>,
}

/// 명령 한 개의 계산 중 상태.
struct Slot {
    def: &'static CommandDef,
    keys: Vec<KeyChord>,
}

type Raw = [(CommandId, Vec<KeyChord>)];

/// 덮어쓰기를 풀어 명령별 실제 키를 만든다. `last`는 맨 마지막에 처리한다(새로 지정하는 명령: 이미 있는 지정이 우선).
/// 거부된 `(명령, 오류)`도 돌려준다.
fn resolve(raw: &Raw, last: Option<CommandId>) -> (Vec<Slot>, Vec<(CommandId, BindError)>) {
    let custom_of = |d: &CommandDef| {
        raw.iter()
            .find(|(id, _)| *id == d.id && d.id.as_str() != LOCKED)
            .map(|(_, k)| k)
    };
    let mut slots: Vec<Slot> = COMMANDS
        .iter()
        .map(|d| Slot {
            def: d,
            keys: match custom_of(d) {
                None => d.keys.to_vec(),
                Some(_) => d.keys.iter().copied().filter(|k| is_reserved(*k)).collect(),
            },
        })
        .collect();
    let mut rejected = Vec::new();
    let is_last = |d: &CommandDef| Some(d.id) == last;
    let order: Vec<&'static CommandDef> = COMMANDS
        .iter()
        .filter(|d| !is_last(d))
        .chain(COMMANDS.iter().filter(|d| is_last(d)))
        .collect();
    for def in order {
        let Some(custom) = custom_of(def) else {
            continue;
        };
        if custom.len() > MAX_KEYS_PER_COMMAND {
            rejected.push((def.id, BindError::TooMany));
            continue;
        }
        for &chord in custom {
            if slots
                .iter()
                .any(|s| s.def.id == def.id && s.keys.contains(&chord))
            {
                continue;
            }
            let verdict = if is_reserved(chord) {
                Err(BindError::Reserved)
            } else {
                // 기본 표가 이미 겹쳐 쓰는 키(방향키)를 되돌려 받는 것만 겹침을 허락한다. 다른 명령이 사용자 지정으로 가진 키는 충돌.
                let other = slots.iter().find(|o| {
                    o.def.id != def.id
                        && o.keys.contains(&chord)
                        && o.def.modes.iter().any(|m| def.modes.contains(m))
                        && !(def.keys.contains(&chord) && o.def.keys.contains(&chord))
                });
                other.map_or(Ok(()), |o| Err(BindError::Conflict(o.def.id)))
            };
            match verdict {
                Ok(()) => {
                    if let Some(s) = slots.iter_mut().find(|s| s.def.id == def.id) {
                        s.keys.push(chord);
                    }
                }
                Err(e) => rejected.push((def.id, e)),
            }
        }
    }
    (slots, rejected)
}

/// 정리된 덮어쓰기 목록(표 순서, 기본과 같으면 제외, 받아들여진 키만 지정한 순서대로, 중복 제거).
fn canonical(raw: &Raw, slots: &[Slot]) -> Vec<(CommandId, Vec<KeyChord>)> {
    slots
        .iter()
        .filter_map(|s| {
            if s.def.id.as_str() == LOCKED {
                return None;
            }
            let (_, custom) = raw.iter().find(|(id, _)| *id == s.def.id)?;
            let mut kept: Vec<KeyChord> = Vec::new();
            for &k in custom {
                if s.keys.contains(&k) && !kept.contains(&k) {
                    kept.push(k);
                }
            }
            // 지정한 키가 모두 거부되면 끈 것이 아니라 바꾸지 않은 것이다(빈 목록을 직접 준 경우만 "끔").
            if kept.is_empty() && !custom.is_empty() {
                return None;
            }
            (kept != s.def.keys).then_some((s.def.id, kept))
        })
        .collect()
}

impl KeyOverrides {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 이 명령이 사용자가 바꾼 상태인가.
    pub fn is_custom(&self, id: CommandId) -> bool {
        self.entries.iter().any(|(c, _)| *c == id)
    }

    /// 이 명령의 지금 키(예약 키 포함). 입력 해석과 도움말이 같은 값을 쓴다.
    pub fn keys_for(&self, id: CommandId) -> Vec<KeyChord> {
        let (slots, _) = resolve(&self.entries, None);
        slots
            .into_iter()
            .find(|s| s.def.id == id)
            .map(|s| s.keys)
            .unwrap_or_default()
    }

    /// 명령의 키를 `keys`로 바꾼다(빈 목록 = 끔). 오류면 아무것도 바꾸지 않는다.
    pub fn set(&mut self, id: &str, keys: Vec<KeyChord>) -> Result<(), BindError> {
        let def = find_command(id).ok_or(BindError::UnknownCommand)?;
        if id == LOCKED {
            return Err(BindError::Locked);
        }
        let mut raw: Vec<_> = self
            .entries
            .iter()
            .filter(|(c, _)| *c != def.id)
            .cloned()
            .collect();
        raw.push((def.id, keys));
        let (slots, rejected) = resolve(&raw, Some(def.id));
        if let Some((_, e)) = rejected.into_iter().find(|(c, _)| *c == def.id) {
            return Err(e);
        }
        self.entries = canonical(&raw, &slots);
        Ok(())
    }

    /// 한 명령을 기본으로 되돌린다.
    pub fn reset(&mut self, id: &str) {
        self.entries.retain(|(c, _)| c.as_str() != id);
    }

    pub fn reset_all(&mut self) {
        self.entries.clear();
    }

    /// 입력 해석용 키맵.
    pub fn keymap(&self) -> Keymap {
        let (slots, _) = resolve(&self.entries, None);
        let mut map: HashMap<(ViewMode, KeyChord), Vec<CommandId>> = HashMap::new();
        for s in &slots {
            for &mode in s.def.modes {
                for &k in &s.keys {
                    map.entry((mode, k)).or_default().push(s.def.id);
                }
            }
        }
        Keymap::from_map(map)
    }

    /// 설정 파일 줄(`<id>\t<키>\t<키>…`, 키 없음 = 끔). 키는 `chord_token` 형식.
    pub fn to_lines(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|(id, keys)| {
                let mut line = id.as_str().to_owned();
                for k in keys {
                    line.push('\t');
                    line.push_str(&chord_token(k));
                }
                line
            })
            .collect()
    }

    /// 설정 파일 줄에서 읽는다. 항목별로 복구한다: 모르는 명령·못 읽는 키·키 수 초과 항목은 무시, 같은 명령이 여러 줄이면
    /// 뒤의 것, 충돌·예약 키는 버린다. 결과에는 충돌이 없다.
    pub fn from_lines<'a>(lines: impl IntoIterator<Item = &'a str>) -> Self {
        let mut raw: Vec<(CommandId, Vec<KeyChord>)> = Vec::new();
        for line in lines {
            if line.len() > MAX_LINE {
                continue;
            }
            let mut parts = line.split('\t');
            let Some(def) = parts.next().and_then(find_command) else {
                continue;
            };
            let keys: Option<Vec<KeyChord>> = parts.map(parse_chord).collect();
            let Some(keys) = keys.filter(|k| k.len() <= MAX_KEYS_PER_COMMAND) else {
                continue;
            };
            raw.retain(|(c, _)| *c != def.id);
            raw.push((def.id, keys));
        }
        let (slots, _) = resolve(&raw, None);
        Self {
            entries: canonical(&raw, &slots),
        }
    }
}

/// 키 조합의 저장 이름: `primary+shift+alt+<키>`(보조키는 있는 것만). 키는 소문자·숫자·기호 한 글자, `plus`, `esc` …, `f1`~`f12`.
pub fn chord_token(chord: &KeyChord) -> String {
    let mut out = String::new();
    for (on, name) in [
        (chord.mods.primary, "primary+"),
        (chord.mods.shift, "shift+"),
        (chord.mods.alt, "alt+"),
    ] {
        if on {
            out.push_str(name);
        }
    }
    match chord.key {
        Key::Char('+') => out.push_str("plus"),
        Key::Char(c) => out.push(c),
        Key::Escape => out.push_str("esc"),
        Key::Enter => out.push_str("enter"),
        Key::Space => out.push_str("space"),
        Key::Backspace => out.push_str("backspace"),
        Key::Left => out.push_str("left"),
        Key::Right => out.push_str("right"),
        Key::Up => out.push_str("up"),
        Key::Down => out.push_str("down"),
        Key::Home => out.push_str("home"),
        Key::End => out.push_str("end"),
        Key::PageUp => out.push_str("pageup"),
        Key::PageDown => out.push_str("pagedown"),
        Key::Delete => out.push_str("delete"),
        Key::F(n) => out.push_str(&format!("f{n}")),
    }
    out
}

fn parse_key(t: &str) -> Option<Key> {
    Some(match t {
        "plus" => Key::Char('+'),
        "esc" => Key::Escape,
        "enter" => Key::Enter,
        "space" => Key::Space,
        "backspace" => Key::Backspace,
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "delete" => Key::Delete,
        _ => {
            let mut cs = t.chars();
            if let (Some(c), None) = (cs.next(), cs.next()) {
                let ok = c.is_ascii_graphic() && !c.is_ascii_uppercase() && c != '+';
                return ok.then_some(Key::Char(c));
            }
            let n: u8 = t.strip_prefix('f')?.parse().ok()?;
            // 앞에 0이 붙은 이름("f01")은 저장 형식이 아니다.
            return ((1..=12).contains(&n) && t == format!("f{n}")).then_some(Key::F(n));
        }
    })
}

/// `chord_token`의 역. 못 읽으면 `None`.
pub fn parse_chord(text: &str) -> Option<KeyChord> {
    let mut mods = Mods::default();
    let mut parts: Vec<&str> = text.split('+').collect();
    // 마지막 조각이 키('+' 글자는 "plus"로만 적는다).
    let key = parse_key(parts.pop()?)?;
    for p in parts {
        let slot = match p {
            "primary" => &mut mods.primary,
            "shift" => &mut mods.shift,
            "alt" => &mut mods.alt,
            _ => return None,
        };
        if std::mem::replace(slot, true) {
            return None;
        }
    }
    Some(KeyChord { key, mods })
}

#[cfg(test)]
#[path = "keybind_tests.rs"]
mod tests;
