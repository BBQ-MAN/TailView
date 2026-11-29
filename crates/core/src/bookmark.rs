//! 북마크(M8 #K5): 파일(또는 압축 파일 + 항목 이름)의 위치와 이름·시각. 설정 폴더의 `bookmarks.txt`에 줄 형식으로 둔다
//! (코어는 serde_json을 쓰지 않는다: 설정 파일과 같은 자체 읽기·쓰기). 한 줄 `b = <시각>\t<경로>\t<항목 또는 ->\t<이름>`,
//! 필드 안의 `\`·탭·줄바꿈은 `\\`·`\t`·`\n`·`\r`로 적는다. 상한: 항목 1,000·경로 4 KiB·이름 255바이트·파일 256 KiB.
//! 읽을 수 없는 줄은 건너뛰고, 파일이 손상(버전·크기·UTF-8)이면 `.bak`으로 보존하고 빈 목록으로 시작하며 알린다.

use crate::error::ViewerError;
use crate::fileops::{Collision, write_bytes};
use std::path::{Path, PathBuf};

pub const MAX_BOOKMARKS: usize = 1_000;
pub const MAX_PATH_BYTES: usize = 4_096;
pub const MAX_NAME_BYTES: usize = 255;
pub const MAX_FILE_BYTES: usize = 256 * 1024;
const VERSION: u32 = 1;
/// 파일 이름.
pub const FILE_NAME: &str = "bookmarks.txt";

/// 북마크 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    /// 파일, 또는 압축 파일의 경로.
    pub path: PathBuf,
    /// 압축 안 항목의 표시 이름(압축이 아니면 `None`).
    pub entry: Option<String>,
    pub name: String,
    /// 더한 시각(유닉스 초).
    pub added: u64,
}

/// 더하기 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddResult {
    Added,
    AlreadyThere,
    Full,
}

/// 읽기 실패.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    TooLarge,
    Version,
}

/// 북마크 목록(새것이 앞).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bookmarks {
    items: Vec<Bookmark>,
}

fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '\t' => o.push_str("\\t"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            c => o.push(c),
        }
    }
    o
}

fn unescape(s: &str) -> Option<String> {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            o.push(c);
            continue;
        }
        o.push(match it.next()? {
            '\\' => '\\',
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            _ => return None,
        });
    }
    Some(o)
}

fn parse_line(rest: &str) -> Option<Bookmark> {
    let mut f = rest.split('\t');
    let added = f.next()?.trim().parse::<u64>().ok()?;
    let path = unescape(f.next()?)?;
    let entry = unescape(f.next()?)?;
    let name = unescape(f.next()?)?;
    if f.next().is_some()
        || path.is_empty()
        || path.len() > MAX_PATH_BYTES
        || name.len() > MAX_NAME_BYTES
    {
        return None;
    }
    Some(Bookmark {
        path: PathBuf::from(path),
        entry: (entry != "-").then_some(entry),
        name,
        added,
    })
}

impl Bookmarks {
    pub fn items(&self) -> &[Bookmark] {
        &self.items
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 같은 대상(경로 + 항목)이 있는가.
    pub fn contains(&self, path: &Path, entry: Option<&str>) -> bool {
        self.items
            .iter()
            .any(|b| b.path == path && b.entry.as_deref() == entry)
    }

    /// 맨 앞에 더한다. 같은 대상이 있거나 가득 차면 더하지 않는다.
    pub fn add(&mut self, b: Bookmark) -> AddResult {
        if self.contains(&b.path, b.entry.as_deref()) {
            AddResult::AlreadyThere
        } else if self.items.len() >= MAX_BOOKMARKS {
            AddResult::Full
        } else {
            self.items.insert(0, b);
            AddResult::Added
        }
    }

    pub fn remove(&mut self, i: usize) -> Option<Bookmark> {
        (i < self.items.len()).then(|| self.items.remove(i))
    }

    /// 대상으로 지운다. 지웠으면 `true`.
    pub fn remove_matching(&mut self, path: &Path, entry: Option<&str>) -> bool {
        let before = self.items.len();
        self.items
            .retain(|b| !(b.path == path && b.entry.as_deref() == entry));
        self.items.len() != before
    }

    /// 파일 이름이 바뀌었을 때 따라간다(압축 파일 이름도). 바뀐 것이 있으면 `true`.
    pub fn rename_path(&mut self, old: &Path, new: &Path) -> bool {
        let mut changed = false;
        for b in self.items.iter_mut().filter(|b| b.path == old) {
            b.path = new.to_path_buf();
            if b.entry.is_none() {
                b.name = new
                    .file_name()
                    .map_or(b.name.clone(), |n| n.to_string_lossy().into_owned());
            }
            changed = true;
        }
        changed
    }

    /// 파일에 적을 텍스트. 적을 수 없는 항목(UTF-8이 아닌 경로)은 건너뛰고, 크기 상한을 넘으면 오래된 것부터 버린다.
    pub fn to_text(&self) -> String {
        let mut out = format!("# tailview bookmarks\nversion = {VERSION}\n");
        for b in self.items.iter().take(MAX_BOOKMARKS) {
            let Some(path) = b.path.to_str() else {
                continue;
            };
            let line = format!(
                "b = {}\t{}\t{}\t{}\n",
                b.added,
                escape(path),
                b.entry.as_deref().map_or_else(|| "-".to_owned(), escape),
                escape(&b.name)
            );
            if out.len() + line.len() > MAX_FILE_BYTES {
                break;
            }
            out.push_str(&line);
        }
        out
    }

    /// 텍스트에서 읽는다. 줄 단위로 건너뛰며, 너무 크거나 버전이 다르면 `Err`.
    pub fn parse(text: &str) -> Result<Self, LoadError> {
        if text.len() > MAX_FILE_BYTES {
            return Err(LoadError::TooLarge);
        }
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut version_ok = false;
        let mut me = Self::default();
        for line in text.lines() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k.trim() {
                "version" => version_ok = v.trim().parse::<u32>().ok() == Some(VERSION),
                "b" if version_ok => {
                    if let Some(b) = parse_line(v.trim_start_matches(' '))
                        && me.items.len() < MAX_BOOKMARKS
                        && !me.contains(&b.path, b.entry.as_deref())
                    {
                        me.items.push(b);
                    }
                }
                _ => {}
            }
        }
        if version_ok {
            Ok(me)
        } else {
            Err(LoadError::Version)
        }
    }
}

/// 폴더에서 읽는다. 없으면 빈 목록. 손상(읽기 실패·UTF-8 아님·너무 큼·버전)이면 원본을 `.bak`으로 옮기고(이미 `.bak`이
/// 있으면 그대로 둔다) 빈 목록과 `true`를 돌려준다.
pub fn load(dir: &Path) -> (Bookmarks, bool) {
    use std::io::Read;
    let path = dir.join(FILE_NAME);
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Bookmarks::default(), false),
        Err(_) => return (Bookmarks::default(), true),
    };
    let mut bytes = Vec::new();
    let read = file
        .take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()
        .and_then(|_| String::from_utf8(bytes).ok())
        .and_then(|t| Bookmarks::parse(&t).ok());
    match read {
        Some(b) => (b, false),
        None => {
            let bak = dir.join(format!("{FILE_NAME}.bak"));
            if std::fs::symlink_metadata(&bak).is_err() {
                let _ = std::fs::rename(&path, &bak);
            }
            (Bookmarks::default(), true)
        }
    }
}

/// 폴더에 원자적으로 저장한다(임시 파일 → 이름 바꿈).
pub fn save(dir: &Path, b: &Bookmarks) -> Result<(), ViewerError> {
    std::fs::create_dir_all(dir)?;
    write_bytes(dir, FILE_NAME, b.to_text().as_bytes(), Collision::Replace).map(|_| ())
}

#[cfg(test)]
#[path = "bookmark_tests.rs"]
mod tests;
