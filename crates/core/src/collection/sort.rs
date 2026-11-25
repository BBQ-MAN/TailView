//! 정렬: 이름(자연순)·날짜(mtime)·크기, 오름/내림. 같은 키는 이름으로, 그것도 같으면 경로 바이트로 가려
//! 어떤 입력 순서에서도 결과가 같다(안정·결정적).

use super::Entry;
use std::cmp::Ordering;
use unicode_normalization::UnicodeNormalization;

/// 정렬 기준.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Name,
    Date,
    Size,
}

/// 기준과 방향.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Sort {
    pub key: SortKey,
    pub descending: bool,
}

/// 자연순 비교 키: NFC·소문자로 만든 글자열에서 ASCII 숫자 덩어리를 `0x30, 길이(2바이트), 앞의 0을 뺀 숫자`로
/// 바꾼 바이트열. 바이트 사전식 비교가 곧 자연순이다("img2" < "img10"). 숫자 덩어리는 `0x30`으로 시작하므로
/// 그보다 작은 글자(공백·구두점)보다 뒤, 큰 글자(문자)보다 앞에 온다. 정렬 한 번에 이름마다 한 번만 만든다.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NaturalKey(Vec<u8>);

impl NaturalKey {
    /// 이름으로 만든다.
    pub fn new(name: &str) -> Self {
        fn flush(out: &mut Vec<u8>, run: &mut Vec<u8>) {
            if run.is_empty() {
                return;
            }
            let skip = run.iter().take_while(|&&d| d == b'0').count();
            let digits = run.get(skip..).unwrap_or_default();
            let len = u16::try_from(digits.len()).unwrap_or(u16::MAX);
            out.push(b'0');
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(digits);
            run.clear();
        }
        let mut out = Vec::with_capacity(name.len() + 4);
        let mut run = Vec::new();
        for c in name.nfc().flat_map(char::to_lowercase) {
            if c.is_ascii_digit() {
                run.push(c as u8);
            } else {
                flush(&mut out, &mut run);
                out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
        flush(&mut out, &mut run);
        Self(out)
    }
}

/// 이름 순서: 자연순 키 → 표시 이름 바이트 → 경로. 전순서라 입력 순서와 무관하다.
fn name_order(a: &(NaturalKey, Entry), b: &(NaturalKey, Entry)) -> Ordering {
    a.0.cmp(&b.0)
        .then_with(|| a.1.display_name.as_bytes().cmp(b.1.display_name.as_bytes()))
        .then_with(|| a.1.path().cmp(&b.1.path()))
        .then_with(|| archive_position(&a.1.id).cmp(&archive_position(&b.1.id)))
}

/// 압축 항목의 표 위치(바깥, 안쪽). 이름이 같은 항목끼리도 순서를 정한다.
fn archive_position(id: &crate::source::SourceId) -> Option<(u32, Option<u32>)> {
    match id {
        crate::source::SourceId::ArchiveEntry { index, inner, .. } => {
            Some((*index, inner.as_ref().map(|i| i.index)))
        }
        _ => None,
    }
}

fn compare(a: &(NaturalKey, Entry), b: &(NaturalKey, Entry), sort: Sort) -> Ordering {
    let primary = match sort.key {
        SortKey::Name => {
            let o = name_order(a, b);
            return if sort.descending { o.reverse() } else { o };
        }
        SortKey::Date => a.1.stamp.mtime.cmp(&b.1.stamp.mtime),
        SortKey::Size => a.1.stamp.len.cmp(&b.1.stamp.len),
    };
    let primary = if sort.descending {
        primary.reverse()
    } else {
        primary
    };
    primary.then_with(|| name_order(a, b))
}

/// 정렬한다(안정). 날짜·크기 정렬에서 같은 키는 방향과 상관없이 이름 오름차순이다.
pub fn sort_entries(entries: &mut Vec<Entry>, sort: Sort) {
    let mut keyed: Vec<_> = entries
        .drain(..)
        .map(|e| (NaturalKey::new(&e.display_name), e))
        .collect();
    keyed.sort_by(|a, b| compare(a, b, sort));
    entries.extend(keyed.into_iter().map(|(_, e)| e));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::FileStamp;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    fn entry(path: &str, len: u64, secs: Option<u64>) -> Entry {
        Entry::file(
            PathBuf::from(path),
            FileStamp {
                len,
                mtime: secs.map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s)),
            },
        )
    }

    fn names(v: &[Entry]) -> Vec<&str> {
        v.iter().map(|e| e.display_name.as_str()).collect()
    }

    fn sorted(mut v: Vec<Entry>, sort: Sort) -> Vec<Entry> {
        sort_entries(&mut v, sort);
        v
    }

    const BY_NAME: Sort = Sort {
        key: SortKey::Name,
        descending: false,
    };

    #[test]
    fn natural_order_compares_digit_runs_by_value() {
        let v = vec![
            entry("/d/img10.png", 1, None),
            entry("/d/img2.png", 1, None),
            entry("/d/img1.png", 1, None),
            entry("/d/img 3.png", 1, None),
            entry("/d/img02.png", 1, None),
        ];
        // "img 3"은 공백(0x20)이 숫자 앞이라 맨 앞, 같은 값 2는 앞의 0이 있는 쪽이 바이트 순으로 앞.
        assert_eq!(
            names(&sorted(v, BY_NAME)),
            [
                "img 3.png",
                "img1.png",
                "img02.png",
                "img2.png",
                "img10.png"
            ]
        );
    }

    #[test]
    fn huge_digit_runs_do_not_overflow() {
        let big = "9".repeat(80);
        let bigger = format!("1{}", "0".repeat(80));
        let v = vec![
            entry(&format!("/d/{bigger}.png"), 1, None),
            entry(&format!("/d/{big}.png"), 1, None),
            entry("/d/5.png", 1, None),
        ];
        let out = sorted(v, BY_NAME);
        assert_eq!(
            names(&out),
            [
                "5.png".to_owned(),
                format!("{big}.png"),
                format!("{bigger}.png")
            ]
        );
    }

    #[test]
    fn case_is_ignored_first_and_ties_fall_back_to_bytes() {
        let v = vec![
            entry("/d/b.png", 1, None),
            entry("/d/B.png", 1, None),
            entry("/d/a.png", 1, None),
            entry("/d/A.png", 1, None),
        ];
        assert_eq!(
            names(&sorted(v, BY_NAME)),
            ["A.png", "a.png", "B.png", "b.png"]
        );
    }

    #[test]
    fn hangul_nfc_and_nfd_sort_to_the_same_place_and_display_as_nfc() {
        // "한" = U+D55C(NFC) / U+1112 U+1161 U+11AB(NFD, macOS가 만드는 꼴).
        let nfc = "한글 2.png";
        let nfd = "\u{1112}\u{1161}\u{11AB}글 10.png";
        let other = "가.png";
        let a = sorted(
            vec![
                entry(&format!("/d/{nfd}"), 1, None),
                entry(&format!("/d/{nfc}"), 1, None),
                entry(&format!("/d/{other}"), 1, None),
            ],
            BY_NAME,
        );
        let b = sorted(
            vec![
                entry(&format!("/d/{other}"), 1, None),
                entry(&format!("/d/{nfc}"), 1, None),
                entry(&format!("/d/{nfd}"), 1, None),
            ],
            BY_NAME,
        );
        assert_eq!(names(&a), names(&b), "입력 순서와 무관");
        assert_eq!(names(&a), ["가.png", "한글 2.png", "한글 10.png"]);
        // 원래 경로는 그대로(파일을 여는 것은 NFD 원래 이름).
        assert!(a.iter().any(|e| {
            e.path()
                .is_some_and(|p| p.to_string_lossy().contains('\u{1161}'))
        }));
    }

    #[test]
    fn nfc_and_nfd_twins_get_a_deterministic_order() {
        let nfc = entry("/d/한.png", 1, None);
        let nfd = entry("/d/\u{1112}\u{1161}\u{11AB}.png", 1, None);
        let one = sorted(vec![nfc.clone(), nfd.clone()], BY_NAME);
        let two = sorted(vec![nfd, nfc], BY_NAME);
        assert_eq!(one, two);
    }

    #[test]
    fn date_and_size_sort_both_directions_with_name_as_the_stable_tie_break() {
        let v = vec![
            entry("/d/b.png", 10, Some(300)),
            entry("/d/a.png", 10, Some(100)),
            entry("/d/c.png", 5, Some(100)),
            entry("/d/d.png", 20, None),
        ];
        let date = |d| Sort {
            key: SortKey::Date,
            descending: d,
        };
        let size = |d| Sort {
            key: SortKey::Size,
            descending: d,
        };
        // mtime을 모르는 파일은 가장 오래된 것으로 본다.
        assert_eq!(
            names(&sorted(v.clone(), date(false))),
            ["d.png", "a.png", "c.png", "b.png"]
        );
        assert_eq!(
            names(&sorted(v.clone(), date(true))),
            ["b.png", "a.png", "c.png", "d.png"]
        );
        assert_eq!(
            names(&sorted(v.clone(), size(false))),
            ["c.png", "a.png", "b.png", "d.png"]
        );
        assert_eq!(
            names(&sorted(v.clone(), size(true))),
            ["d.png", "a.png", "b.png", "c.png"]
        );
    }

    #[test]
    fn name_descending_is_the_exact_reverse_of_ascending() {
        let v = vec![
            entry("/d/img10.png", 1, None),
            entry("/d/img2.png", 1, None),
            entry("/d/Img2.png", 1, None),
        ];
        let mut asc = sorted(v.clone(), BY_NAME);
        let desc = sorted(
            v,
            Sort {
                key: SortKey::Name,
                descending: true,
            },
        );
        asc.reverse();
        assert_eq!(asc, desc);
    }

    #[test]
    fn sorting_is_stable_for_any_input_order() {
        // 같은 이름이 다른 폴더에 있어도(하위 폴더 포함) 결과는 경로 바이트로 정해진다.
        let v = vec![
            entry("/d/z/a.png", 1, Some(1)),
            entry("/d/a/a.png", 1, Some(1)),
            entry("/d/m/a.png", 1, Some(1)),
        ];
        let mut rev = v.clone();
        rev.reverse();
        for s in [
            BY_NAME,
            Sort {
                key: SortKey::Date,
                descending: true,
            },
            Sort {
                key: SortKey::Size,
                descending: false,
            },
        ] {
            assert_eq!(sorted(v.clone(), s), sorted(rev.clone(), s));
        }
    }

    #[test]
    fn empty_and_single_lists_are_fine() {
        assert!(sorted(vec![], BY_NAME).is_empty());
        assert_eq!(sorted(vec![entry("/d/a.png", 1, None)], BY_NAME).len(), 1);
    }
}
