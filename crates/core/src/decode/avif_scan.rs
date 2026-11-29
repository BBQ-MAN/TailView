//! 정지 AVIF 컨테이너 선검사(M9c·D-119). `avif-decode`·`avif-parse`가 입력을 읽기 **전에** ISOBMFF 상자를 우리가 훑어 상한을 건다:
//! - 상자는 `meta` → `iprp` → `ipco` 세 단계만 내려가고(깊이 고정, 재귀 없음) 각 단계의 상자 수·항목 수·속성 수에 상한이 있다.
//!   자식 상자는 부모 안에 있어야 하고 길이는 모두 `checked`다(`bmff::box_head`).
//! - 주 항목(`pitm`)의 `ispe` 크기를 `Limits`로 거르고, 주 항목의 AV1 순서 머리(`AV1Metadata`: 최대 프레임 크기)도 같은 상한으로 거른다.
//!   rav1d는 순서 머리의 최대 크기대로 프레임 버퍼를 잡으므로 `ispe`만 믿으면 안 된다(예약은 둘 중 큰 쪽, `avif::scratch_bytes`).
//! - `iloc` 항목은 파일 안이어야 한다(`whole`): `avif-parse`는 `mdat` 전체와 주 항목·알파 항목을 복사해 모으므로 선언 길이가 입력보다 길면 거부한다.
//! - 애니메이션(`avis`)·`grid`·`iovl` 항목은 `UnsupportedFormat`(D-121). 속성 `irot`·`imir`은 방향으로, `colr`는 ICC·전달 함수로 읽는다.
//!
//! 이 파일은 판별과 정보 수집만 한다. 디코드 연결은 `avif.rs`.

use super::bmff::box_head;
use super::bytes::{be16, be32};
use super::err;
use super::precheck::size_within;
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::orientation::Orientation;
use crate::pixels::Transfer;
use avif_parse::AV1Metadata;

const TOP_BOXES_MAX: usize = 64;
const CHILD_BOXES_MAX: usize = 64;
const ITEMS_MAX: usize = 256;
const EXTENTS_MAX: usize = 16;
const PROPS_MAX: usize = 128;
const ASSOC_PER_ITEM_MAX: usize = 64;
/// 주 항목에서 훑는 OBU 수 상한(정상 정지 이미지는 서넛).
const OBUS_MAX: usize = 1024;

/// 선검사로 얻은 정보.
#[derive(Debug)]
pub(super) struct AvifMeta<'a> {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) depth: u8,
    pub(super) mono: bool,
    pub(super) alpha: bool,
    pub(super) orientation: Orientation,
    pub(super) transfer: Transfer,
    /// `colr` nclx의 색 원색 코드(9 = BT.2020).
    pub(super) primaries: u16,
    pub(super) icc: Option<&'a [u8]>,
    /// 항목 자료가 끝나는 파일 위치 가운데 가장 먼 것(avif-parse의 `mdat` 복사 크기 어림).
    pub(super) data_end: u64,
    /// AV1 순서 머리가 선언한 최대 프레임 크기. 머리만 읽은 입력에서 자료가 아직 없으면 `None`.
    pub(super) seq_max: Option<(u32, u32)>,
}

/// 자식 상자 하나: 종류와 내용.
type Child<'a> = ([u8; 4], &'a [u8]);

struct Loc {
    id: u32,
    method: u8,
    extents: Vec<(u64, u64)>,
}

/// `meta` 안에서 모은 조각.
#[derive(Default)]
struct Parts<'a> {
    primary: Option<u32>,
    types: Vec<(u32, [u8; 4])>,
    locs: Vec<Loc>,
    props: Vec<([u8; 4], &'a [u8])>,
    assoc: Vec<(u32, Vec<usize>)>,
    idat: Option<&'a [u8]>,
}

fn corrupt(why: &'static str) -> ViewerError {
    err(ErrorKind::Corrupt, why)
}

/// `body` 안의 자식 상자(종류, 내용) 목록. 자식은 부모 안에 있어야 하고 `max`개를 넘으면 거부한다.
fn children(body: &[u8], max: usize) -> Result<Vec<Child<'_>>, ViewerError> {
    let (mut out, mut pos) = (Vec::new(), 0usize);
    while pos < body.len() {
        if out.len() >= max {
            return Err(corrupt("AVIF: too many boxes"));
        }
        let h = box_head(body, pos).ok_or_else(|| corrupt("AVIF: bad box header"))?;
        let inner = body
            .get(h.start..h.end)
            .ok_or_else(|| corrupt("AVIF: box beyond its parent"))?;
        out.push((h.kind, inner));
        pos = h.end;
    }
    Ok(out)
}

/// 길이 0·4·8바이트 정수(iloc 필드 폭).
fn uint(b: &[u8], at: usize, size: u8) -> Option<u64> {
    match size {
        0 => Some(0),
        4 => be32(b, at).map(u64::from),
        8 => be32(b, at)
            .zip(be32(b, at.checked_add(4)?))
            .map(|(hi, lo)| u64::from(hi) << 32 | u64::from(lo)),
        _ => None,
    }
}

/// 컨테이너를 훑어 정보를 모은다. `whole`이면 `b`가 파일 전체라 항목 자료가 모두 입력 안에 있어야 한다.
pub(super) fn scan<'a>(
    b: &'a [u8],
    limits: &Limits,
    whole: bool,
) -> Result<AvifMeta<'a>, ViewerError> {
    let (major, _) = super::sniff::brands(b).ok_or_else(|| corrupt("AVIF: ftyp missing"))?;
    if major == *b"avis" {
        return Err(err(
            ErrorKind::UnsupportedFormat,
            "animated AVIF is not supported",
        ));
    }
    let meta = meta_body(b, whole)?;
    let parts = parse_meta(meta)?;
    let primary = parts.primary.ok_or_else(|| corrupt("AVIF: pitm missing"))?;
    check_item_type(&parts, primary)?;
    let data_end = check_extents(&parts.locs, b, whole)?;
    let mut meta = from_properties(&parts, primary, limits)?;
    meta.data_end = data_end;
    meta.seq_max = seq_max(&parts, primary, b, limits, whole)?;
    Ok(meta)
}

/// 최상위에서 `meta` 상자의 내용(FullBox 머리 4바이트 뒤). `whole`이면 최상위 상자 **전부**가 입력 안에서 끝나야 한다
/// (`avif-parse`는 상자 길이가 입력보다 길면 디버그 빌드에서 단언이 실패한다. 어차피 잘린 파일이다).
fn meta_body(b: &[u8], whole: bool) -> Result<&[u8], ViewerError> {
    let (mut pos, mut meta) = (box_head(b, 0).map_or(0, |h| h.end), None);
    for _ in 0..TOP_BOXES_MAX {
        if pos >= b.len() {
            break;
        }
        let h = box_head(b, pos).ok_or_else(|| corrupt("AVIF: bad box header"))?;
        if h.end > b.len() && (whole || h.kind == *b"meta") {
            return Err(corrupt("AVIF: box beyond the input"));
        }
        if h.kind == *b"meta" && meta.is_none() {
            meta = b.get(h.start..h.end);
            if !whole {
                break; // 머리만 읽었으면 `meta`까지만 본다
            }
        }
        pos = h.end;
    }
    if whole && pos < b.len() {
        return Err(corrupt("AVIF: too many top-level boxes"));
    }
    let body = meta.ok_or_else(|| corrupt("AVIF: meta box not found"))?;
    body.get(4..).ok_or_else(|| corrupt("AVIF: meta too short"))
}

fn parse_meta(meta: &[u8]) -> Result<Parts<'_>, ViewerError> {
    let mut p = Parts::default();
    for (kind, body) in children(meta, CHILD_BOXES_MAX)? {
        match &kind {
            b"pitm" => p.primary = parse_pitm(body),
            b"iinf" => p.types = parse_iinf(body)?,
            b"iloc" => p.locs = parse_iloc(body)?,
            b"idat" => p.idat = Some(body),
            b"iprp" => parse_iprp(body, &mut p)?,
            _ => {}
        }
    }
    Ok(p)
}

fn parse_pitm(b: &[u8]) -> Option<u32> {
    match b.first()? {
        0 => be16(b, 4).map(u32::from),
        _ => be32(b, 4),
    }
}

fn parse_iinf(b: &[u8]) -> Result<Vec<(u32, [u8; 4])>, ViewerError> {
    let head = if b.first() == Some(&0) { 6 } else { 8 };
    let entries = children(b.get(head..).unwrap_or_default(), ITEMS_MAX)?;
    Ok(entries
        .into_iter()
        .filter(|(k, _)| k == b"infe")
        .filter_map(|(_, e)| match e.first()? {
            2 => Some((u32::from(be16(e, 4)?), e.get(8..12)?.try_into().ok()?)),
            3 => Some((be32(e, 4)?, e.get(10..14)?.try_into().ok()?)),
            _ => None,
        })
        .collect())
}

/// `iloc`의 필드 폭(0·4·8바이트만 받는다)과 항목 수.
struct IlocFormat {
    version: u8,
    off: u8,
    len: u8,
    base: u8,
    idx: u8,
    count: usize,
}

fn iloc_format(b: &[u8]) -> Result<IlocFormat, ViewerError> {
    let bad = || corrupt("AVIF: bad iloc");
    let version = *b.first().ok_or_else(bad)?;
    let (sizes, base_idx) = (*b.get(4).ok_or_else(bad)?, *b.get(5).ok_or_else(bad)?);
    let f = IlocFormat {
        version,
        off: sizes >> 4,
        len: sizes & 15,
        base: base_idx >> 4,
        idx: base_idx & 15,
        count: 0,
    };
    if version > 2
        || [f.off, f.len, f.base]
            .iter()
            .any(|s| ![0, 4, 8].contains(s))
    {
        return Err(bad());
    }
    let count = if version == 2 {
        be32(b, 6)
    } else {
        be16(b, 6).map(u32::from)
    }
    .ok_or_else(bad)?;
    let count = usize::try_from(count).ok().filter(|c| *c <= ITEMS_MAX);
    Ok(IlocFormat {
        count: count.ok_or_else(|| corrupt("AVIF: too many iloc items"))?,
        ..f
    })
}

/// `iloc`(버전 0~2). 항목 수·범위 수에 상한이 있다.
fn parse_iloc(b: &[u8]) -> Result<Vec<Loc>, ViewerError> {
    let f = iloc_format(b)?;
    let mut at = if f.version == 2 { 10 } else { 8 };
    let mut out = Vec::new();
    for _ in 0..f.count {
        out.push(iloc_item(b, &mut at, &f)?);
    }
    Ok(out)
}

/// 항목 하나: 번호, 구성 방식(v1·2), 자료 참조 번호, 기준 오프셋, 범위들. `at`을 읽은 만큼 옮긴다.
fn iloc_item(b: &[u8], at: &mut usize, f: &IlocFormat) -> Result<Loc, ViewerError> {
    let bad = || corrupt("AVIF: bad iloc");
    let id = if f.version == 2 {
        be32(b, *at)
    } else {
        be16(b, *at).map(u32::from)
    }
    .ok_or_else(bad)?;
    *at += if f.version == 2 { 4 } else { 2 };
    let method = if f.version == 0 {
        0
    } else {
        be16(b, *at).ok_or_else(bad)? & 15
    };
    *at += if f.version == 0 { 2 } else { 4 }; // (구성 방식) + 자료 참조 번호
    let base = uint(b, *at, f.base).ok_or_else(bad)?;
    *at += usize::from(f.base);
    let n = usize::from(be16(b, *at).ok_or_else(bad)?);
    *at += 2;
    if n > EXTENTS_MAX {
        return Err(corrupt("AVIF: too many iloc extents"));
    }
    let mut extents = Vec::new();
    for _ in 0..n {
        *at += if f.version > 0 { usize::from(f.idx) } else { 0 };
        let off = uint(b, *at, f.off).ok_or_else(bad)?;
        let len = uint(b, *at + usize::from(f.off), f.len).ok_or_else(bad)?;
        *at += usize::from(f.off) + usize::from(f.len);
        extents.push((base.checked_add(off).ok_or_else(bad)?, len));
    }
    Ok(Loc {
        id,
        method: u8::try_from(method).unwrap_or(u8::MAX),
        extents,
    })
}

fn parse_iprp<'a>(b: &'a [u8], p: &mut Parts<'a>) -> Result<(), ViewerError> {
    for (kind, body) in children(b, CHILD_BOXES_MAX)? {
        match &kind {
            b"ipco" => p.props = children(body, PROPS_MAX)?,
            b"ipma" => p.assoc = parse_ipma(body)?,
            _ => {}
        }
    }
    Ok(())
}

/// `ipma`: 항목 번호 → 속성 번호들(1부터, 0은 "없음"이라 건너뛴다). 항목 수·항목당 연결 수에 상한.
fn parse_ipma(b: &[u8]) -> Result<Vec<(u32, Vec<usize>)>, ViewerError> {
    let bad = || corrupt("AVIF: bad ipma");
    let version = *b.first().ok_or_else(bad)?;
    let wide_index = b.get(3).is_some_and(|f| f & 1 == 1);
    let count = usize::try_from(be32(b, 4).ok_or_else(bad)?).map_err(|_| bad())?;
    if count > ITEMS_MAX {
        return Err(corrupt("AVIF: too many ipma entries"));
    }
    let (mut at, mut out) = (8usize, Vec::new());
    for _ in 0..count {
        let id = if version == 0 {
            be16(b, at).map(u32::from)
        } else {
            be32(b, at)
        }
        .ok_or_else(bad)?;
        at += if version == 0 { 2 } else { 4 };
        let n = usize::from(*b.get(at).ok_or_else(bad)?);
        at += 1;
        if n > ASSOC_PER_ITEM_MAX {
            return Err(corrupt("AVIF: too many property associations"));
        }
        let mut idx = Vec::new();
        for _ in 0..n {
            let v = if wide_index {
                be16(b, at).map(usize::from).map(|v| v & 0x7FFF)
            } else {
                b.get(at).map(|v| usize::from(v & 0x7F))
            };
            at += if wide_index { 2 } else { 1 };
            idx.push(v.ok_or_else(bad)?);
        }
        out.push((id, idx));
    }
    Ok(out)
}

/// 주 항목은 `av01`이어야 한다. `grid`·`iovl`은 안내 문구가 있는 `UnsupportedFormat`.
fn check_item_type(p: &Parts<'_>, primary: u32) -> Result<(), ViewerError> {
    let kind = p
        .types
        .iter()
        .find(|(id, _)| *id == primary)
        .map(|(_, k)| k);
    match kind {
        Some(b"av01") => Ok(()),
        Some(b"grid") => Err(err(
            ErrorKind::UnsupportedFormat,
            "grid AVIF is not supported",
        )),
        Some(_) => Err(err(
            ErrorKind::UnsupportedFormat,
            "AVIF primary item is not AV1",
        )),
        None => Err(corrupt("AVIF: primary item not described")),
    }
}

/// 파일 위치 범위(`iloc` 구성 방식 0)의 끝 가운데 가장 먼 값. `whole`이면 모든 범위가 입력 안이어야 한다.
fn check_extents(locs: &[Loc], b: &[u8], whole: bool) -> Result<u64, ViewerError> {
    let file_len = u64::try_from(b.len()).unwrap_or(u64::MAX);
    let mut far = 0u64;
    for loc in locs.iter().filter(|l| l.method == 0) {
        for &(off, len) in &loc.extents {
            let end = if len == 0 {
                file_len
            } else {
                off.checked_add(len)
                    .ok_or_else(|| corrupt("AVIF: extent overflow"))?
            };
            if whole && end > file_len {
                return Err(corrupt("AVIF: item data beyond the file"));
            }
            far = far.max(end);
        }
    }
    Ok(far)
}

/// 주 항목에 연결된 속성에서 크기·깊이·방향·색 정보를 읽는다(연결 순서대로 방향을 합성한다).
fn from_properties<'a>(
    p: &Parts<'a>,
    primary: u32,
    limits: &Limits,
) -> Result<AvifMeta<'a>, ViewerError> {
    let mut m = AvifMeta {
        width: 0,
        height: 0,
        depth: 0,
        mono: false,
        alpha: !alpha_items(p, primary).is_empty(),
        orientation: Orientation::Normal,
        transfer: Transfer::Srgb,
        primaries: 1,
        icc: None,
        data_end: 0,
        seq_max: None,
    };
    let idx = p
        .assoc
        .iter()
        .filter(|(id, _)| *id == primary)
        .flat_map(|(_, v)| v);
    for &i in idx.filter(|&&i| i > 0) {
        if let Some(&(kind, body)) = p.props.get(i - 1) {
            apply_property(&mut m, &kind, body, limits);
        }
    }
    if m.depth == 0 {
        return Err(corrupt("AVIF: av1C missing"));
    }
    size_within(u64::from(m.width), u64::from(m.height), limits, "AVIF")?;
    Ok(m)
}

/// 속성 하나를 `m`에 반영한다(`ispe` 크기·`av1C` 깊이와 단색·`irot`·`imir` 방향 합성·`colr`). 모르는 속성은 무시.
fn apply_property<'a>(m: &mut AvifMeta<'a>, kind: &[u8; 4], body: &'a [u8], limits: &Limits) {
    let first = body.first().copied().unwrap_or(0);
    match kind {
        b"ispe" => (m.width, m.height) = (be32(body, 4).unwrap_or(0), be32(body, 8).unwrap_or(0)),
        b"av1C" => {
            let f = body.get(2).copied().unwrap_or(0);
            m.depth = match (f & 0x40 != 0, f & 0x20 != 0) {
                (false, _) => 8,
                (true, false) => 10,
                (true, true) => 12,
            };
            m.mono = f & 0x10 != 0;
        }
        b"irot" => m.orientation = rot(first).compose(m.orientation),
        b"imir" => m.orientation = mirror(first).compose(m.orientation),
        b"colr" => read_colr(body, m, limits),
        _ => {}
    }
}

/// 주 항목이 아닌 항목 가운데 알파 보조 항목(`auxC`의 형식 문자열에 `alpha`)의 `id`들.
fn alpha_items(p: &Parts<'_>, primary: u32) -> Vec<u32> {
    p.assoc
        .iter()
        .filter(|(id, _)| *id != primary)
        .filter(|(_, idx)| {
            idx.iter()
                .filter(|&&i| i > 0)
                .filter_map(|&i| p.props.get(i - 1))
                .any(|(k, body)| {
                    k == b"auxC"
                        && body
                            .get(4..)
                            .is_some_and(|s| s.windows(5).any(|w| w == b"alpha"))
                })
        })
        .map(|(id, _)| *id)
        .collect()
}

/// `irot`: 반시계 방향 90도 단위. `Orientation`은 시계 방향이다.
fn rot(angle: u8) -> Orientation {
    match angle & 3 {
        1 => Orientation::Rotate270,
        2 => Orientation::Rotate180,
        3 => Orientation::Rotate90,
        _ => Orientation::Normal,
    }
}

/// `imir`의 `mode`: 0 = 상하 뒤집기, 1 = 좌우 뒤집기(HEIF 개정판·libavif·ffmpeg의 해석, D-175).
fn mirror(mode: u8) -> Orientation {
    if mode & 1 == 0 {
        Orientation::FlipV
    } else {
        Orientation::FlipH
    }
}

fn read_colr<'a>(body: &'a [u8], m: &mut AvifMeta<'a>, limits: &Limits) {
    match body.get(..4) {
        Some(b"nclx") => {
            m.primaries = be16(body, 4).unwrap_or(1);
            m.transfer = match be16(body, 6) {
                Some(16) => Transfer::Pq,
                Some(18) => Transfer::Hlg,
                _ => Transfer::Srgb,
            };
        }
        Some(b"prof" | b"rICC") => {
            let icc = body.get(4..).filter(|s| !s.is_empty());
            // 상한을 넘는 프로파일은 무시하고 sRGB로 본다(S7).
            m.icc =
                icc.filter(|s| u64::try_from(s.len()).is_ok_and(|n| n <= limits.max_icc_bytes()));
        }
        _ => {}
    }
}

/// 주 항목과 알파 보조 항목의 AV1 OBU를 처음부터 끝까지 훑어 **모든** 순서 머리의 최대 프레임 크기를 `Limits`로 거른다(항목 안에 순서 머리가 여럿이면 뒤의 것이
/// 더 클 수 있다). 돌려주는 값은 가장 큰 것. 머리만 읽은 입력(`!whole`)에서 항목 자료가 아직 입력 밖이면 `None`(디코드 때 전체로 다시 검사한다).
/// 여러 extent로 쪼갠 항목은 거부한다(`avif-parse`는 이어 붙여 디코더에 주므로 첫 extent만 보면 뒤의 순서 머리를 놓친다, D-161).
fn seq_max(
    p: &Parts<'_>,
    primary: u32,
    b: &[u8],
    limits: &Limits,
    whole: bool,
) -> Result<Option<(u32, u32)>, ViewerError> {
    let mut best = item_seq(p, primary, b, limits, whole)?;
    for id in alpha_items(p, primary) {
        let size = item_seq(p, id, b, limits, whole)?;
        let area = |s: Option<(u32, u32)>| s.map_or(0, |(w, h)| u64::from(w) * u64::from(h));
        if area(size) > area(best) {
            best = size;
        }
    }
    Ok(best)
}

/// 항목 하나의 순서 머리 최대 크기(위 `seq_max` 참고). 항목에 자료가 없으면 오류.
fn item_seq(
    p: &Parts<'_>,
    id: u32,
    b: &[u8],
    limits: &Limits,
    whole: bool,
) -> Result<Option<(u32, u32)>, ViewerError> {
    let loc = p.locs.iter().find(|l| l.id == id);
    let Some(&(off, len)) = loc.and_then(|l| l.extents.first()) else {
        return Err(corrupt("AVIF: item has no data"));
    };
    if loc.is_some_and(|l| l.extents.len() > 1) {
        return Err(err(
            ErrorKind::UnsupportedFormat,
            "AVIF: items in several extents are not supported",
        ));
    }
    let source = if loc.is_some_and(|l| l.method == 1) {
        p.idat
    } else {
        Some(b)
    };
    let window = usize::try_from(off).ok().zip(source).and_then(|(s, src)| {
        let end = if len == 0 {
            src.len()
        } else {
            s.checked_add(usize::try_from(len).ok()?)?
        };
        src.get(s..end.min(src.len())).filter(|w| !w.is_empty())
    });
    let Some(window) = window else {
        return if whole {
            Err(corrupt("AVIF: item data missing"))
        } else {
            Ok(None)
        };
    };
    let best = max_sequence_size(window, limits)?;
    if best.is_none() && whole {
        return Err(corrupt("AVIF: AV1 sequence header not found"));
    }
    Ok(best)
}

/// `window`의 OBU를 처음부터 훑어 모든 순서 머리의 최대 프레임 크기를 `Limits`로 거르고 가장 큰 것을 돌려준다.
fn max_sequence_size(window: &[u8], limits: &Limits) -> Result<Option<(u32, u32)>, ViewerError> {
    let (mut best, mut pos) = (None::<(u32, u32)>, 0usize);
    for _ in 0..OBUS_MAX {
        let Some((kind, next)) = obu_at(window, pos) else {
            break;
        };
        if kind == 1 {
            let tail = window.get(pos..).unwrap_or_default();
            let m = AV1Metadata::parse_av1_bitstream(tail)
                .map_err(|_| corrupt("AVIF: AV1 sequence header unreadable"))?;
            let (w, h) = (m.max_frame_width.get(), m.max_frame_height.get());
            size_within(u64::from(w), u64::from(h), limits, "AV1 frame")?;
            if best
                .is_none_or(|(bw, bh)| u64::from(w) * u64::from(h) > u64::from(bw) * u64::from(bh))
            {
                best = Some((w, h));
            }
        }
        pos = next;
    }
    Ok(best)
}

/// `pos`의 OBU 하나: (종류, 다음 OBU 위치). 머리 형식이 틀리거나 입력 밖이면 `None`. 크기 칸이 없는 OBU는 입력 끝까지다.
fn obu_at(w: &[u8], pos: usize) -> Option<(u8, usize)> {
    let head = *w.get(pos)?;
    if head & 0x80 != 0 {
        return None; // forbidden bit
    }
    let mut at = pos.checked_add(if head & 4 != 0 { 2 } else { 1 })?;
    let size = if head & 2 == 0 {
        w.len().checked_sub(at)?
    } else {
        let (mut v, mut shift) = (0usize, 0u32);
        loop {
            let byte = *w.get(at)?;
            at += 1;
            v |= usize::from(byte & 0x7F).checked_shl(shift)?;
            if byte & 0x80 == 0 {
                break v;
            }
            shift += 7;
            if shift >= 56 {
                return None;
            }
        }
    };
    Some((
        (head >> 3) & 15,
        at.checked_add(size).filter(|&e| e <= w.len())?,
    ))
}
