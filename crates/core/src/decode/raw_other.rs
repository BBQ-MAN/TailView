//! TIFF 계열이 아닌 RAW 셋의 내장 JPEG 미리보기(M9c·#G3): Fujifilm RAF, Canon CR3(ISOBMFF), Canon CRW(CIFF). 각각 머리 표지를 확인한 뒤 JPEG 바이트 구간만
//! 찾아 `raw::Preview`로 돌려준다. 구간 검사(입력 안·`FF D8 FF`·순차 허프만 SOF)는 TIFF 계열과 같은 `raw::accept`다. 외부 크레이트 없음.
//! - RAF: 머리 84·88바이트의 큰 엔디언 (JPEG 위치, 길이).
//! - CR3: `ftyp` 주 브랜드 `crx `. 최상위·`moov`·`uuid`(앞 16바이트 사용자 형식 뒤) 안을 깊이 3·상자 수 256까지 훑어 `PRVW`·`THMB` 상자를 찾고,
//!   그 내용 앞 64바이트 안의 JPEG 시작 표지부터 상자 끝까지를 후보로 한다(상자 앞의 크기·시간 칸은 읽지 않는다). 위치는 모두 파일 기준이다.
//! - CRW(CIFF): `II` + 힙 위치 + `HEAPCCDR`. 힙 끝 4바이트가 레코드 표 위치. 레코드(10바이트)의 `0x2005`·`0x2007`·`0x2008`(저장 방식 비트 제외)이 힙 안 데이터이고,
//!   하위 디렉터리(`0x2800`·`0x3000` 형식)는 부모 범위 안에 **엄격히** 들어갈 때만, 깊이 3까지·표 ≤ 64개·방문한 레코드 총수 ≤ `RECORD_BUDGET`까지 따라간다
//!   (CR3의 상자 예산처럼; 자기 참조 하위 디렉터리가 256^4걸음을 돌던 시간 폭탄의 수정, D-159). 표당 레코드 ≤ 256.
//!
//! 이 세 형식은 실제 카메라 파일 시험 벡터가 없다(합성 파일만 시험했다): 실기기 확인은 device-checklist M9-04.

use super::bmff::box_head;
use super::bytes::{be32, le16, le32};
use super::raw::{Preview, accept};
use super::sniff::brands;
use super::{ErrorKind, ViewerError, err};

const BOXES_MAX: usize = 256;
const BOX_DEPTH_MAX: u8 = 3;
const SOI_WINDOW: usize = 64;
const RECORDS_MAX: usize = 256;
const HEAP_DEPTH_MAX: u8 = 3;
/// CRW 전체에서 훑는 레코드 수와 표 수의 상한.
const RECORD_BUDGET: usize = 1024;
const TABLES_MAX: usize = 64;
const RAF_MAGIC: &[u8] = b"FUJIFILMCCD-RAW ";

fn is_raf(b: &[u8]) -> bool {
    b.starts_with(RAF_MAGIC)
}

fn is_crw(b: &[u8]) -> bool {
    b.starts_with(b"II") && b.get(6..14) == Some(b"HEAPCCDR")
}

fn is_cr3(b: &[u8]) -> bool {
    brands(b).is_some_and(|(major, _)| major == *b"crx ")
}

/// RAF·CR3·CRW 머리 표지인가.
pub(super) fn is_other(b: &[u8]) -> bool {
    is_raf(b) || is_crw(b) || is_cr3(b)
}

/// 미리보기를 찾는다. 후보가 입력 밖뿐이고 머리만 읽은 입력이면 `Corrupt`(서비스가 전체를 읽고 다시 본다), 아예 없으면 `UnsupportedFormat`.
pub(super) fn find(b: &[u8], whole: bool) -> Result<Preview, ViewerError> {
    // 가장 긴 후보 하나만 쥔다(후보 수에 비례해 메모리가 늘지 않는다).
    let mut best: Option<(usize, usize)> = None;
    let mut beyond = false;
    let mut add = |range: Option<(usize, usize)>, in_range: bool| {
        match range {
            Some(r) if in_range => {
                if best.is_none_or(|(s, e)| r.1 - r.0 > e - s) {
                    best = Some(r);
                }
            }
            _ => beyond = true,
        };
    };
    if is_raf(b) {
        raf(b, &mut add);
    } else if is_crw(b) {
        crw(b, &mut add);
    } else {
        cr3(b, &mut add);
    }
    match best {
        Some((start, end)) => Ok(Preview {
            start,
            end,
            orientation: None,
        }),
        None if beyond && !whole => {
            Err(err(ErrorKind::Corrupt, "RAW preview lies beyond the head"))
        }
        None => Err(err(
            ErrorKind::UnsupportedFormat,
            "RAW file has no embedded JPEG preview",
        )),
    }
}

type Add<'a> = dyn FnMut(Option<(usize, usize)>, bool) + 'a;

/// 후보 구간을 검사해 `add`에 넘긴다(입력 밖이면 `false`, JPEG가 아니면 아무것도 하지 않는다).
fn offer(b: &[u8], start: Option<usize>, len: Option<usize>, add: &mut Add<'_>) {
    let end = start.zip(len).and_then(|(s, l)| s.checked_add(l));
    match start.zip(end) {
        Some((s, e)) if e <= b.len() => {
            if let Some(r) = accept(b, s, e) {
                add(Some(r), true);
            }
        }
        _ => add(None, false),
    }
}

fn raf(b: &[u8], add: &mut Add<'_>) {
    let at = |o: usize| be32(b, o).and_then(|v| usize::try_from(v).ok());
    offer(b, at(84), at(88), add);
}

fn cr3(b: &[u8], add: &mut Add<'_>) {
    let mut budget = BOXES_MAX;
    walk_boxes(b, 0, b.len(), 0, &mut budget, add);
}

/// 파일 `b`의 위치 `lo..hi` 안 상자들을 훑는다(`depth`는 `moov`·`uuid` 안으로 내려간 횟수). 위치는 모두 파일 기준이다.
fn walk_boxes(b: &[u8], lo: usize, hi: usize, depth: u8, budget: &mut usize, add: &mut Add<'_>) {
    let mut pos = lo;
    while pos < hi && *budget > 0 {
        *budget -= 1;
        let Some(h) = box_head(b, pos).filter(|h| h.end <= hi) else {
            return;
        };
        match &h.kind {
            b"PRVW" | b"THMB" => preview_box(b, h.start, h.end, add),
            b"moov" if depth < BOX_DEPTH_MAX => {
                walk_boxes(b, h.start, h.end, depth + 1, budget, add)
            }
            // `uuid`: 앞 16바이트가 사용자 형식, 그 뒤가 자식 상자들(앞에 8바이트 머리가 더 붙은 변종도 있어 둘 다 훑는다).
            b"uuid" if depth < BOX_DEPTH_MAX => {
                for skip in [16usize, 24] {
                    if let Some(from) = h.start.checked_add(skip).filter(|f| *f < h.end) {
                        walk_boxes(b, from, h.end, depth + 1, budget, add);
                    }
                }
            }
            _ => {}
        }
        pos = h.end;
    }
}

/// `PRVW`·`THMB` 상자 내용(`start..end`): 앞 `SOI_WINDOW`바이트 안의 JPEG 시작 표지부터 상자 끝까지.
fn preview_box(b: &[u8], start: usize, end: usize, add: &mut Add<'_>) {
    let window = b
        .get(start..end.min(start.saturating_add(SOI_WINDOW)))
        .unwrap_or_default();
    let Some(rel) = window.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF]) else {
        return;
    };
    let from = start.checked_add(rel);
    offer(b, from, (end - start).checked_sub(rel), add);
}

/// CRW 훑기 상태: 방문한 레코드 수와 이미 훑은 표(힙 시작, 길이).
#[derive(Default)]
struct CrwWalk {
    visits: usize,
    seen: Vec<(usize, usize)>,
}

/// CRW: 힙 시작(머리 길이)·끝 4바이트의 레코드 표 위치.
fn crw(b: &[u8], add: &mut Add<'_>) {
    crw_walk(b, add);
}

fn crw_walk(b: &[u8], add: &mut Add<'_>) -> CrwWalk {
    let mut walk = CrwWalk::default();
    let heap = le32(b, 2).and_then(|v| usize::try_from(v).ok());
    if let Some(heap) = heap.filter(|h| *h < b.len()) {
        records(b, heap, b.len() - heap, 0, &mut walk, add);
    }
    walk
}

/// 시험용: CRW 하나를 훑으며 방문한 레코드 수.
#[cfg(test)]
pub(super) fn crw_visits(b: &[u8]) -> usize {
    crw_walk(b, &mut |_, _| {}).visits
}

fn records(b: &[u8], heap: usize, len: usize, depth: u8, walk: &mut CrwWalk, add: &mut Add<'_>) {
    if walk.seen.len() >= TABLES_MAX || walk.seen.contains(&(heap, len)) {
        return;
    }
    walk.seen.push((heap, len));
    let table = len
        .checked_sub(4)
        .and_then(|t| le32(b, heap.checked_add(t)?))
        .and_then(|o| usize::try_from(o).ok())
        .and_then(|o| heap.checked_add(o));
    let Some(table) = table else { return };
    let count = le16(b, table).map_or(0, usize::from).min(RECORDS_MAX);
    for i in 0..count {
        if walk.visits >= RECORD_BUDGET {
            return;
        }
        walk.visits += 1;
        let at = table.saturating_add(2).saturating_add(i * 10);
        let (Some(typ), Some(rlen), Some(off)) = (
            le16(b, at),
            le32(b, at.saturating_add(2)).and_then(|v| usize::try_from(v).ok()),
            le32(b, at.saturating_add(6)).and_then(|v| usize::try_from(v).ok()),
        ) else {
            return;
        };
        if typ & 0xC000 != 0 {
            continue; // 값이 레코드 안에 들어 있는 레코드는 JPEG이 아니다
        }
        let start = heap.checked_add(off);
        if matches!(typ & 0x3800, 0x2800 | 0x3000) {
            // 하위 디렉터리는 부모 힙 안에 엄격히 들어가야 한다(자기 자신·부모를 가리키는 순환 거부).
            let inside = start.filter(|s| {
                depth < HEAP_DEPTH_MAX
                    && rlen < len
                    && s.checked_add(rlen)
                        .is_some_and(|e| e <= heap.saturating_add(len))
            });
            if let Some(sub) = inside {
                records(b, sub, rlen, depth + 1, walk, add);
            }
        } else if matches!(typ & 0x3FFF, 0x2005 | 0x2007 | 0x2008) {
            offer(b, start, Some(rlen), add);
        }
    }
}
