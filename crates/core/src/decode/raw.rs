//! RAW(TIFF 계열) 내장 JPEG 미리보기 추출(M9c·D-11·#G3). DNG·CR2·NEF·NRW·ARW·SR2·PEF(TIFF 머리)와 ORF·RW2(머리 표지가 다른 TIFF 변종)에서
//! IFD를 훑어 **표준 태그만**으로 JPEG 미리보기 바이트 구간을 찾고, 그 바이트를 기존 JPEG 디코드 경로(`decode_inner`)에 넘긴다. 외부 크레이트 없음.
//! - 판별은 확장자가 아니라 내용: CR2 표지, ORF·RW2 머리 표지, IFD0의 `DNGVersion`(DNG), 또는 제작사 `Make` + `SubIFDs`(NEF·ARW·PEF 등).
//!   그냥 TIFF(스캔·사진)는 `Format::Tiff`로 남는다.
//! - 훑기 상한: IFD 방문 ≤ 32, `SubIFDs` 깊이 ≤ 3·값 ≤ 16, IFD당 항목 ≤ 512, 같은 오프셋은 한 번만(순환 거부). 값·오프셋·길이는 모두 `checked`다.
//! - 후보: `JPEGInterchangeFormat`+길이, 또는 `StripOffsets`·`StripByteCounts`가 하나이고 `Compression` 6·7. 구간은 입력 안이고 `FF D8 FF`(JPEG)로 시작하며
//!   첫 SOF가 0·1·2(순차·확장·프로그레시브)여야 한다: RAW 자료 자체인 무손실 JPEG(SOF3)·다른 컨테이너(TIFF·RAW 재귀)는 거른다. 가장 긴 것을 고른다.
//!   MakerNote 안의 미리보기는 보지 않는다(제작사 비공개 구조, D-155). JXL 미리보기(DNG 1.7)는 이월.
//! - 방향은 IFD0의 `Orientation`이 있으면 그것이 이긴다.
//! - TIFF가 아닌 RAF·CR3·CRW는 `raw_other.rs`(같은 구간 검사 `accept`).

use super::bytes::{le16, le32};
use super::raw_other;
use super::{ErrorKind, ViewerError, err};

const IFDS_MAX: usize = 32;
const DEPTH_MAX: u8 = 3;
const SUB_IFDS_MAX: usize = 16;
const ENTRIES_MAX: usize = 512;
const SEGMENTS_MAX: usize = 64;

const TAG_MAKE: u16 = 0x010F;
const TAG_ORIENTATION: u16 = 0x0112;
const TAG_COMPRESSION: u16 = 0x0103;
const TAG_STRIP_OFFSETS: u16 = 0x0111;
const TAG_STRIP_BYTES: u16 = 0x0117;
const TAG_SUB_IFDS: u16 = 0x014A;
const TAG_JPEG_OFFSET: u16 = 0x0201;
const TAG_JPEG_LENGTH: u16 = 0x0202;
const TAG_DNG_VERSION: u16 = 0xC612;

const MAKES: [&str; 14] = [
    "NIKON",
    "SONY",
    "PENTAX",
    "RICOH",
    "OLYMPUS",
    "OM DIGITAL",
    "LEICA",
    "PANASONIC",
    "FUJIFILM",
    "SAMSUNG",
    "CANON",
    "HASSELBLAD",
    "PHASE ONE",
    "MINOLTA",
];

/// TIFF 머리(바이트 순서·IFD0 위치)와 그 위의 읽기.
struct Tiff<'a> {
    b: &'a [u8],
    big: bool,
}

struct Entry {
    tag: u16,
    typ: u16,
    count: u32,
    /// 값 칸(4바이트)의 위치.
    at: usize,
}

impl<'a> Tiff<'a> {
    /// 머리를 읽는다. 표준 `II*\0`·`MM\0*`, ORF(`IIRO`·`IIRS`), RW2(`II` + 0x0055)를 받는다. IFD0 위치도 돌려준다.
    fn open(b: &'a [u8]) -> Option<(Self, u32)> {
        let big = match b.get(..2)? {
            b"II" => false,
            b"MM" => true,
            _ => return None,
        };
        let t = Self { b, big };
        let magic = t.u16(2)?;
        matches!(magic, 42 | 0x4F52 | 0x5352 | 0x55).then_some(())?;
        let ifd0 = t.u32(4)?;
        Some((t, ifd0))
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let v = le16(self.b, at)?;
        Some(if self.big { v.swap_bytes() } else { v })
    }

    fn u32(&self, at: usize) -> Option<u32> {
        let v = le32(self.b, at)?;
        Some(if self.big { v.swap_bytes() } else { v })
    }

    /// IFD 하나의 항목들과 다음 IFD 오프셋. 입력을 벗어나는 IFD는 `None`.
    fn ifd(&self, off: u32) -> Option<(Vec<Entry>, u32)> {
        let off = usize::try_from(off).ok()?;
        let n = usize::from(self.u16(off)?);
        if n > ENTRIES_MAX {
            return None;
        }
        let first = off.checked_add(2)?;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let at = first.checked_add(i.checked_mul(12)?)?;
            out.push(Entry {
                tag: self.u16(at)?,
                typ: self.u16(at.checked_add(2)?)?,
                count: self.u32(at.checked_add(4)?)?,
                at: at.checked_add(8)?,
            });
        }
        let next = self
            .u32(first.checked_add(n.checked_mul(12)?)?)
            .unwrap_or(0);
        Some((out, next))
    }

    /// SHORT·LONG 값 최대 `cap`개(범위 밖이면 빈 목록).
    fn numbers(&self, e: &Entry, cap: usize) -> Vec<u32> {
        let size = match e.typ {
            3 => 2usize,
            4 => 4,
            _ => return Vec::new(),
        };
        let count = usize::try_from(e.count).unwrap_or(usize::MAX);
        let n = count.min(cap);
        // 값 칸에 들어가는지는 선언된 `count`로 가른다(읽는 개수 `cap`이 아니라).
        let base = if count.saturating_mul(size) <= 4 {
            Some(e.at)
        } else {
            self.u32(e.at).and_then(|o| usize::try_from(o).ok())
        };
        let Some(base) = base else { return Vec::new() };
        (0..n)
            .map_while(|i| {
                let at = base.checked_add(i.checked_mul(size)?)?;
                if size == 2 {
                    self.u16(at).map(u32::from)
                } else {
                    self.u32(at)
                }
            })
            .collect()
    }

    /// ASCII 값(앞 64바이트).
    fn ascii(&self, e: &Entry) -> String {
        let n = usize::try_from(e.count).unwrap_or(usize::MAX).min(64);
        let base = if n <= 4 {
            Some(e.at)
        } else {
            self.u32(e.at).and_then(|o| usize::try_from(o).ok())
        };
        let bytes = base
            .and_then(|s| self.b.get(s..s.checked_add(n)?))
            .unwrap_or_default();
        String::from_utf8_lossy(bytes)
            .trim_end_matches('\0')
            .trim()
            .to_ascii_uppercase()
    }
}

fn find(entries: &[Entry], tag: u16) -> Option<&Entry> {
    entries.iter().find(|e| e.tag == tag)
}

/// RAW 파일인가(위 판별 규칙). 입력이 짧거나 IFD0가 입력 밖이면 `false`(그냥 TIFF 경로가 알아서 한다).
pub(super) fn is_raw(b: &[u8]) -> bool {
    if raw_other::is_other(b) {
        return true;
    }
    let Some((t, ifd0)) = Tiff::open(b) else {
        return false;
    };
    if t.u16(2) != Some(42) {
        return true; // ORF·RW2 머리 표지(`IIRO`·`IIRS`·`II` + 0x0055)
    }
    if b.get(8..10) == Some(b"CR") {
        return true; // CR2
    }
    let Some((entries, _)) = t.ifd(ifd0) else {
        return false;
    };
    if find(&entries, TAG_DNG_VERSION).is_some() {
        return true;
    }
    let make = find(&entries, TAG_MAKE)
        .map(|e| t.ascii(e))
        .unwrap_or_default();
    find(&entries, TAG_SUB_IFDS).is_some() && MAKES.iter().any(|m| make.starts_with(m))
}

/// 구간 `start..end`가 입력 안의 baseline JPEG이면 그 구간.
pub(super) fn accept(b: &[u8], start: usize, end: usize) -> Option<(usize, usize)> {
    let j = b.get(start..end)?;
    is_baseline_jpeg(j).then_some((start, end))
}

/// 찾은 미리보기.
#[derive(Debug, Clone, Copy)]
pub(super) struct Preview {
    pub(super) start: usize,
    pub(super) end: usize,
    /// IFD0의 `Orientation`(1~8).
    pub(super) orientation: Option<u16>,
}

/// 가장 긴 JPEG 미리보기. 입력 밖 후보만 있고 머리만 읽은 입력(`!whole`)이면 `Corrupt`(서비스가 전체를 읽고 다시 본다),
/// 아예 없으면 `UnsupportedFormat`.
pub(super) fn find_preview(b: &[u8], whole: bool) -> Result<Preview, ViewerError> {
    if raw_other::is_other(b) {
        return raw_other::find(b, whole);
    }
    let (t, ifd0) = Tiff::open(b).ok_or_else(|| err(ErrorKind::Corrupt, "RAW: TIFF header"))?;
    let mut st = Walk::default();
    st.queue.push((ifd0, 0));
    while let Some((off, depth)) = st.queue.pop() {
        if st.seen.len() >= IFDS_MAX || st.seen.contains(&off) {
            continue; // 상한 또는 순환
        }
        st.seen.push(off);
        let Some((entries, next)) = t.ifd(off) else {
            continue;
        };
        if off == ifd0 {
            st.orientation = find(&entries, TAG_ORIENTATION)
                .and_then(|e| t.numbers(e, 1).first().copied())
                .and_then(|v| u16::try_from(v).ok());
        }
        st.candidates(&t, &entries, b);
        if next != 0 {
            st.queue.push((next, depth));
        }
        if let Some(e) = find(&entries, TAG_SUB_IFDS).filter(|_| depth < DEPTH_MAX) {
            st.queue.extend(
                t.numbers(e, SUB_IFDS_MAX)
                    .into_iter()
                    .map(|o| (o, depth + 1)),
            );
        }
    }
    match st.best {
        Some((start, end)) => Ok(Preview {
            start,
            end,
            orientation: st.orientation.filter(|o| (1..=8).contains(o)),
        }),
        None if st.beyond && !whole => {
            Err(err(ErrorKind::Corrupt, "RAW preview lies beyond the head"))
        }
        None => Err(err(
            ErrorKind::UnsupportedFormat,
            "RAW file has no embedded JPEG preview",
        )),
    }
}

#[derive(Default)]
struct Walk {
    queue: Vec<(u32, u8)>,
    seen: Vec<u32>,
    best: Option<(usize, usize)>,
    orientation: Option<u16>,
    /// 구간이 입력 밖이라 건너뛴 후보가 있었다.
    beyond: bool,
}

impl Walk {
    /// IFD 하나의 미리보기 후보를 평가해 가장 긴 것을 남긴다.
    fn candidates(&mut self, t: &Tiff<'_>, entries: &[Entry], b: &[u8]) {
        let num = |tag| {
            find(entries, tag)
                .map(|e| t.numbers(e, 2))
                .unwrap_or_default()
        };
        let (jo, jl) = (num(TAG_JPEG_OFFSET), num(TAG_JPEG_LENGTH));
        let (so, sl, comp) = (
            num(TAG_STRIP_OFFSETS),
            num(TAG_STRIP_BYTES),
            num(TAG_COMPRESSION),
        );
        let strips = matches!((so.len(), sl.len()), (1, 1)) && matches!(comp.first(), Some(6 | 7));
        let pairs = [
            jo.first().copied().zip(jl.first().copied()),
            strips
                .then(|| so.first().copied().zip(sl.first().copied()))
                .flatten(),
        ];
        for (off, len) in pairs.into_iter().flatten() {
            let range = usize::try_from(off)
                .ok()
                .and_then(|s| Some((s, s.checked_add(usize::try_from(len).ok()?)?)));
            match range {
                Some((s, e)) if e <= b.len() && len > 0 => {
                    if is_baseline_jpeg(b.get(s..e).unwrap_or_default())
                        && self.best.is_none_or(|(bs, be)| e - s > be - bs)
                    {
                        self.best = Some((s, e));
                    }
                }
                _ => self.beyond = true,
            }
        }
    }
}

/// `FF D8 FF`로 시작하고 첫 SOF가 순차(0)·확장(1)·프로그레시브(2) 허프만인 JPEG인가(무손실 SOF3 등은 `false`).
pub(super) fn is_baseline_jpeg(j: &[u8]) -> bool {
    if !j.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return false;
    }
    let mut at = 2usize;
    for _ in 0..SEGMENTS_MAX {
        let (Some(&0xFF), Some(&m)) = (j.get(at), j.get(at.saturating_add(1))) else {
            return false;
        };
        match m {
            0xC0..=0xC2 => return true,
            // 다른 SOF(무손실·계층·산술), EOI, 주사 시작: 순차 허프만 SOF가 앞에 없다.
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF | 0xD9 | 0xDA => return false,
            // 길이 칸이 없는 표지와 채움 바이트.
            0x00 | 0x01 | 0xD0..=0xD8 | 0xFF => {
                at = at.saturating_add(if m == 0xFF { 1 } else { 2 })
            }
            _ => {
                let len = at
                    .checked_add(2)
                    .and_then(|l| j.get(l..l.checked_add(2)?))
                    .and_then(|l| <[u8; 2]>::try_from(l).ok())
                    .map(u16::from_be_bytes);
                let Some(len) = len else { return false };
                at = at.saturating_add(2).saturating_add(usize::from(len));
            }
        }
    }
    false
}
