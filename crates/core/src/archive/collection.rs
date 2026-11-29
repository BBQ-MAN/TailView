//! 압축 파일을 탐색 목록(`Collection`)으로: 압축 안의 이미지(와 1단계 안쪽 압축의 이미지)가 `Entry`가 된다.
//! 표시 이름은 NFC + 제어·bidi 제거 + 코드페이지 판정, 파일을 여는 것은 항상 `SourceId`의 원 바이트·위치다.

use super::names::{NameEncoding, clean_display, decode_names};
use super::store;
use super::{
    ArchiveHint, ArchiveKind, MAX_ENTRIES, MAX_NESTED_ARCHIVES, ReadCtx, WORK_TIME, archive_hint,
};
use crate::cancel::CancelToken;
use crate::collection::{Collection, Entry};
use crate::error::{ErrorKind, ViewerError};
use crate::source::{InnerEntry, SourceId, archive_entry_stamp, is_rejected_path};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// 압축 파일의 이미지 목록. 순서는 정해지지 않았다(`FileList`가 정렬한다).
#[derive(Clone, Debug)]
pub struct ArchiveCollection {
    path: PathBuf,
    kind: ArchiveKind,
    entries: Vec<Entry>,
    skipped_unsafe: usize,
    too_deep: usize,
    /// 열지 못해 건너뛴 안쪽 압축 수(손상·암호·256개 초과).
    nested_failed: usize,
}

impl Collection for ArchiveCollection {
    fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

impl ArchiveCollection {
    /// 연 압축 파일 경로.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 형식.
    pub fn kind(&self) -> ArchiveKind {
        self.kind
    }

    /// 위험한 이름(경로 탈출 등)이라 뺀 항목 수.
    pub fn skipped_unsafe(&self) -> usize {
        self.skipped_unsafe
    }

    /// 2단계 이상 중첩이라 열지 않은 압축 항목 수.
    pub fn nested_too_deep(&self) -> usize {
        self.too_deep
    }

    /// 열지 못해 건너뛴 안쪽 압축 수(손상·암호·256개 초과).
    pub fn nested_failed(&self) -> usize {
        self.nested_failed
    }

    /// 목록에서 뺀 항목의 합계(위험한 이름 + 너무 깊은 압축 + 열지 못한 안쪽 압축). 열 때 한 번 알린다.
    pub fn skipped_total(&self) -> usize {
        self.skipped_unsafe
            .saturating_add(self.too_deep)
            .saturating_add(self.nested_failed)
    }

    /// 항목을 꺼낸다.
    pub fn into_entries(self) -> Vec<Entry> {
        self.entries
    }

    /// 압축 파일을 열어 목록을 만든다(작업 스레드에서). 지원하지 않는 확장자(RAR 등)는 파일을 만지지 않고
    /// `UnsupportedArchive`. 이미지가 하나도 없으면 `NotFound`(2단계 중첩만 있으면 `NestedTooDeep`).
    pub fn open(path: &Path, enc: NameEncoding, cancel: &CancelToken) -> Result<Self, ViewerError> {
        if archive_hint(path) == Some(ArchiveHint::Unsupported) {
            return Err(ViewerError::new(
                ErrorKind::UnsupportedArchive,
                "unsupported archive type",
            ));
        }
        if is_rejected_path(path) {
            return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
        }
        let ctx = ReadCtx::with_timeout(cancel.clone(), WORK_TIME);
        let (outer, stamp) = store::open_file(path, &ctx)?;
        // UGOIRA(`animation.json`과 JPEG·PNG 프레임이 든 ZIP)는 쪽 목록이 아니라 애니메이션 한 장이다(M9c): 항목은 ZIP 파일 자체다.
        if outer.kind() == ArchiveKind::Zip && crate::animation::ugoira::is_ugoira_file(path) {
            return Ok(Self {
                path: path.to_path_buf(),
                kind: outer.kind(),
                entries: vec![Entry::file(path.to_path_buf(), stamp)],
                skipped_unsafe: 0,
                too_deep: 0,
                nested_failed: 0,
            });
        }
        let infos = outer.entries();
        let raws: Vec<&[u8]> = infos.iter().map(|e| e.raw_name.as_slice()).collect();
        let names = decode_names(&raws, enc);
        let mut entries = Vec::new();
        let (mut too_deep, mut skipped_unsafe, mut nested_seen, mut nested_failed) =
            (0, outer.skipped_unsafe(), 0, 0);
        for (info, name) in infos.iter().zip(&names) {
            ctx.check()?;
            let display = clean_display(name);
            if !info.is_archive {
                entries.push(Entry {
                    id: SourceId::ArchiveEntry {
                        archive: path.to_path_buf(),
                        index: info.index,
                        raw_name: info.raw_name.clone(),
                        inner: None,
                    },
                    display_name: display,
                    stamp: archive_entry_stamp(&stamp, info.size),
                });
            } else if nested_seen < MAX_NESTED_ARCHIVES && !info.encrypted {
                nested_seen += 1;
                let nested = match store::open_nested_cached(
                    &outer,
                    path,
                    &stamp,
                    info.index,
                    &info.raw_name,
                    &ctx,
                ) {
                    Ok(n) => n,
                    // 취소·시간 초과는 전체 중단. 그 밖의 안쪽 압축 실패(손상·미지원)는 그 압축만 건너뛴다.
                    Err(e) if matches!(e.kind, ErrorKind::Cancelled | ErrorKind::Timeout) => {
                        return Err(e);
                    }
                    Err(_) => {
                        nested_failed += 1;
                        continue;
                    }
                };
                skipped_unsafe += nested.skipped_unsafe();
                let inner_raws: Vec<&[u8]> = nested
                    .entries()
                    .iter()
                    .map(|e| e.raw_name.as_slice())
                    .collect();
                let inner_names = decode_names(&inner_raws, enc);
                for (inner, iname) in nested.entries().iter().zip(&inner_names) {
                    if inner.is_archive {
                        too_deep += 1;
                        continue;
                    }
                    entries.push(Entry {
                        id: SourceId::ArchiveEntry {
                            archive: path.to_path_buf(),
                            index: info.index,
                            raw_name: info.raw_name.clone(),
                            inner: Some(Box::new(InnerEntry {
                                index: inner.index,
                                raw_name: inner.raw_name.clone(),
                            })),
                        },
                        display_name: format!("{display}/{}", clean_display(iname)),
                        stamp: archive_entry_stamp(&stamp, inner.size),
                    });
                }
            } else {
                // 256개를 넘었거나 암호가 걸린 안쪽 압축: 열지 않고 센다.
                nested_failed += 1;
            }
            if entries.len() > MAX_ENTRIES {
                return Err(ViewerError::new(
                    ErrorKind::TooManyEntries,
                    "more than the entry limit",
                ));
            }
        }
        if entries.is_empty() {
            return Err(if too_deep > 0 {
                ViewerError::new(ErrorKind::NestedTooDeep, "only deeply nested archives")
            } else {
                ViewerError::new(ErrorKind::NotFound, "no image in archive")
            });
        }
        Ok(Self {
            path: path.to_path_buf(),
            kind: outer.kind(),
            entries,
            skipped_unsafe,
            too_deep,
            nested_failed,
        })
    }
}

/// 같은 압축의 이름들끼리 부호를 판정하는 묶음 열쇠: (압축 파일, 바깥 항목 위치 또는 바깥 자신).
type Group = (PathBuf, Option<u32>);

/// 목록의 압축 항목들의 표시 이름을 `enc`로 다시 만든다(원 바이트·`SourceId`·지문은 그대로). 이름 부호를 바꾸는
/// 명령이 쓴다. 압축 항목이 아닌 것은 그대로 둔다.
pub fn relabel_entries(entries: &[Entry], enc: NameEncoding) -> Vec<Entry> {
    // 묶음마다 이름 바이트를 모은다: 바깥 이름은 (압축, None), 안쪽 이름은 (압축, Some(바깥 위치)).
    let mut groups: HashMap<Group, BTreeMap<u32, &[u8]>> = HashMap::new();
    for e in entries {
        let SourceId::ArchiveEntry {
            archive,
            index,
            raw_name,
            inner,
        } = &e.id
        else {
            continue;
        };
        groups
            .entry((archive.clone(), None))
            .or_default()
            .entry(*index)
            .or_insert(raw_name.as_slice());
        if let Some(inner) = inner {
            groups
                .entry((archive.clone(), Some(*index)))
                .or_default()
                .entry(inner.index)
                .or_insert(inner.raw_name.as_slice());
        }
    }
    let decoded: HashMap<Group, HashMap<u32, String>> = groups
        .into_iter()
        .map(|(group, list)| {
            let raws: Vec<&[u8]> = list.values().copied().collect();
            let names = decode_names(&raws, enc);
            let by_index = list
                .keys()
                .copied()
                .zip(names.iter().map(|n| clean_display(n)))
                .collect();
            (group, by_index)
        })
        .collect();
    entries
        .iter()
        .map(|e| {
            let SourceId::ArchiveEntry {
                archive,
                index,
                inner,
                ..
            } = &e.id
            else {
                return e.clone();
            };
            let name_of = |key: Group, i: u32| -> Option<&String> {
                decoded.get(&key).and_then(|m| m.get(&i))
            };
            let display_name = match inner {
                None => name_of((archive.clone(), None), *index).cloned(),
                Some(inner) => {
                    let outer = name_of((archive.clone(), None), *index);
                    let leaf = name_of((archive.clone(), Some(*index)), inner.index);
                    outer.zip(leaf).map(|(o, l)| format!("{o}/{l}"))
                }
            };
            Entry {
                display_name: display_name.unwrap_or_else(|| e.display_name.clone()),
                ..e.clone()
            }
        })
        .collect()
}
