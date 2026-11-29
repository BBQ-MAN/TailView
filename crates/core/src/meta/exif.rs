//! EXIF(TIFF) 파서. `&[u8]` → 결과의 순수 동기 함수(`exif_parse`)라 퍼저가 바로 부른다. 직접 쓴 이유: S7 상한(IFD 방문 수·
//! 깊이·IFD당 태그·값 크기·방문 오프셋 집합·시간)을 파서 안에서 세는 편이 외부 크레이트를 감싸는 것보다 짧고 확실하다
//! (D-74). 모든 읽기는 `get`으로 범위를 확인하고, 헤더의 개수·길이를 믿고 미리 할당하지 않는다.

use super::exif_tags::{
    self as tags, T_IFD, T_LONG, T_SHORT, TAG_MAKER_NOTE, TAG_USER_COMMENT, decode_user_comment,
    format_value, tag_name, type_size,
};
use super::gps::GpsPosition;
use super::text::{sanitize_block, sanitize_line, truncate_bytes};
use super::{MetaClock, MetaError, MetaLimits};
use std::collections::HashSet;

/// 태그가 들어 있는 IFD 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ifd {
    Primary,
    /// IFD1(내장 썸네일).
    Thumbnail,
    Exif,
    Gps,
    Interop,
    /// SubIFD 등 그 밖.
    Other,
}

impl Ifd {
    /// 표시용 이름.
    pub fn label(self) -> &'static str {
        match self {
            Self::Primary => "IFD0",
            Self::Thumbnail => "IFD1",
            Self::Exif => "Exif",
            Self::Gps => "GPS",
            Self::Interop => "Interop",
            Self::Other => "SubIFD",
        }
    }
}

/// 전체 태그 목록의 한 줄.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExifTag {
    pub ifd: Ifd,
    pub tag: u16,
    pub name: String,
    /// 정화·길이 제한을 거친 표시 값.
    pub value: String,
}

/// 내장 썸네일(IFD1의 JPEG).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumbnail {
    /// TIFF 블록 안의 바이트 범위.
    pub offset: usize,
    pub len: usize,
    /// 가로·세로(JPEG 머리를 읽을 수 있으면).
    pub dimensions: Option<(u32, u32)>,
    /// JPEG 바이트(값 상한 64 KiB 이하이고 SOI로 시작할 때만). `read_meta`는 미리보기를 만든 뒤 비운다.
    pub jpeg: Vec<u8>,
    /// 화면용으로 줄인 RGBA(긴 변 ≤ `PREVIEW_MAX_SIDE`). 메타 스레드에서 한 번 만든다(UI는 풀지 않는다).
    pub preview: Option<ThumbPreview>,
}

/// 줄인 썸네일 픽셀(RGBA8, `rgba.len() == width * height * 4`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbPreview {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// 요약에 쓰는 흔한 필드(없으면 `None`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExifSummary {
    pub date_time: Option<String>,
    pub camera: Option<String>,
    pub lens: Option<String>,
    /// `1/250 s  f/2.8  ISO 200  50 mm` 꼴.
    pub exposure: Option<String>,
    pub software: Option<String>,
    pub pixel_size: Option<(u32, u32)>,
}

/// EXIF 파싱 결과.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExifInfo {
    pub tags: Vec<ExifTag>,
    pub orientation: Option<u16>,
    pub gps: Option<GpsPosition>,
    pub thumbnail: Option<Thumbnail>,
    pub has_maker_note: bool,
    /// UserComment 전체(A1111 형식이 여기 있을 수 있다). 값 상한까지.
    pub user_comment: Option<String>,
    /// 상한(IFD 수·태그 수·값 크기·시간) 때문에 일부를 읽지 않았다.
    pub limits_hit: bool,
    /// 범위 밖 오프셋·순환·잘못된 값으로 건너뛴 항목 수.
    pub skipped: u32,
    pub little_endian: bool,
}

#[derive(Clone, Copy)]
struct Tiff<'a> {
    d: &'a [u8],
    le: bool,
    /// `d[0]`의 파일 오프셋. 큰 TIFF에서 IFD 구역만 받았을 때 0이 아니다(TIFF 안의 오프셋은 파일 기준).
    base: usize,
}

impl<'a> Tiff<'a> {
    fn u16(&self, o: usize) -> Option<u16> {
        let a: [u8; 2] = self.slice(o, 2)?.try_into().ok()?;
        Some(if self.le {
            u16::from_le_bytes(a)
        } else {
            u16::from_be_bytes(a)
        })
    }
    fn u32(&self, o: usize) -> Option<u32> {
        let a: [u8; 4] = self.slice(o, 4)?.try_into().ok()?;
        Some(if self.le {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        })
    }
    fn slice(&self, o: usize, n: usize) -> Option<&'a [u8]> {
        let o = o.checked_sub(self.base)?;
        self.d.get(o..o.checked_add(n)?)
    }
}

#[derive(Default)]
struct GpsRaw {
    lat_ref: Option<char>,
    lon_ref: Option<char>,
    lat: Option<[f64; 3]>,
    lon: Option<[f64; 3]>,
    alt: Option<f64>,
    alt_below: bool,
}

struct Walk<'a, 'l> {
    t: Tiff<'a>,
    lim: &'l MetaLimits,
    clock: MetaClock,
    visited: HashSet<usize>,
    info: ExifInfo,
    gps: GpsRaw,
    thumb_off: Option<u32>,
    thumb_len: Option<u32>,
    stop: bool,
}

/// EXIF 블록을 읽는다. `Exif\0\0` 접두가 있어도 없어도 된다(TIFF 헤더 `II*\0`/`MM\0*`부터).
pub fn exif_parse(bytes: &[u8]) -> Result<ExifInfo, MetaError> {
    exif_parse_with(bytes, &MetaLimits::default())
}

/// 상한을 바꿔 읽는다(시험이 시간·개수 상한을 낮춘다).
pub fn exif_parse_with(bytes: &[u8], lim: &MetaLimits) -> Result<ExifInfo, MetaError> {
    let data = bytes.strip_prefix(b"Exif\0\0").unwrap_or(bytes);
    if data.len() > lim.max_exif_block {
        return Err(MetaError::TooLarge);
    }
    let le = byte_order(data)?;
    let t = Tiff {
        d: data,
        le,
        base: 0,
    };
    let first = t.u32(4).ok_or(MetaError::Corrupt)?;
    Ok(walk(t, first, lim))
}

fn byte_order(data: &[u8]) -> Result<bool, MetaError> {
    match data.get(..4) {
        Some(b"II*\0") => Ok(true),
        Some(b"MM\0*") => Ok(false),
        _ => Err(MetaError::Corrupt),
    }
}

/// TIFF 머리(`head`, 앞 8바이트 이상)의 IFD0 오프셋. TIFF가 아니면 `None`.
pub(crate) fn tiff_ifd_offset(head: &[u8]) -> Option<u32> {
    let le = byte_order(head).ok()?;
    Tiff {
        d: head,
        le,
        base: 0,
    }
    .u32(4)
}

/// 큰 TIFF: IFD가 앞 구역 밖일 때 머리 `head`와 파일 오프셋 `base`부터의 구역 `window`만으로 읽는다.
/// 구역 밖을 가리키는 값·하위 IFD는 건너뛴 것으로 센다.
pub(crate) fn exif_parse_window(
    head: &[u8],
    base: usize,
    window: &[u8],
    lim: &MetaLimits,
) -> Result<ExifInfo, MetaError> {
    if window.len() > lim.max_exif_block {
        return Err(MetaError::TooLarge);
    }
    let le = byte_order(head)?;
    let first = tiff_ifd_offset(head).ok_or(MetaError::Corrupt)?;
    Ok(walk(
        Tiff {
            d: window,
            le,
            base,
        },
        first,
        lim,
    ))
}

fn walk(t: Tiff<'_>, first: u32, lim: &MetaLimits) -> ExifInfo {
    let le = t.le;
    let mut w = Walk {
        t,
        lim,
        clock: MetaClock::new(lim.max_time),
        visited: HashSet::new(),
        info: ExifInfo {
            little_endian: le,
            ..ExifInfo::default()
        },
        gps: GpsRaw::default(),
        thumb_off: None,
        thumb_len: None,
        stop: false,
    };
    w.chain(usize::try_from(first).unwrap_or(usize::MAX), 0);
    w.finish()
}

impl Walk<'_, '_> {
    fn corrupt(&mut self) {
        self.info.skipped = self.info.skipped.saturating_add(1);
    }

    /// IFD 사슬(IFD0 → IFD1 → …)을 따라간다. 방문한 오프셋은 다시 가지 않는다(순환 거부).
    fn chain(&mut self, mut off: usize, depth: usize) {
        let mut index = 0usize;
        while off != 0 && !self.stop {
            let kind = match (depth, index) {
                (0, 0) => Ifd::Primary,
                (0, 1) => Ifd::Thumbnail,
                _ => Ifd::Other,
            };
            match self.ifd(off, kind, depth) {
                Some(next) => off = next,
                None => break,
            }
            index += 1;
        }
    }

    /// IFD 하나를 읽고 다음 IFD 오프셋을 돌려준다(0이면 끝). 방문 불가면 `None`.
    fn ifd(&mut self, off: usize, kind: Ifd, depth: usize) -> Option<usize> {
        if depth > self.lim.max_depth {
            self.info.limits_hit = true;
            return None;
        }
        if self.visited.len() >= self.lim.max_ifds {
            self.info.limits_hit = true;
            self.stop = true;
            return None;
        }
        if self.t.slice(off, 1).is_none() || !self.visited.insert(off) {
            // 범위 밖이거나 이미 방문함(순환).
            self.corrupt();
            return None;
        }
        if self.clock.expired() {
            self.info.limits_hit = true;
            self.stop = true;
            return None;
        }
        let count = usize::from(self.t.u16(off).or_else(|| {
            self.corrupt();
            None
        })?);
        let n = count.min(self.lim.max_tags_per_ifd);
        if count > n {
            self.info.limits_hit = true;
        }
        for i in 0..n {
            if i % 256 == 255 && self.clock.expired() {
                self.info.limits_hit = true;
                self.stop = true;
                return None;
            }
            let e = off.checked_add(2)?.checked_add(i.checked_mul(12)?)?;
            if self.t.slice(e, 12).is_none() {
                self.corrupt();
                break;
            }
            self.entry(e, kind, depth);
            if self.stop {
                return None;
            }
        }
        if count > n {
            return Some(0);
        }
        let next_at = off.checked_add(2)?.checked_add(count.checked_mul(12)?)?;
        // 다음 IFD 오프셋이 잘려 없으면 사슬의 끝으로 본다.
        Some(
            self.t
                .u32(next_at)
                .map_or(0, |v| usize::try_from(v).unwrap_or(0)),
        )
    }

    fn entry(&mut self, e: usize, kind: Ifd, depth: usize) {
        let (Some(tag), Some(typ), Some(cnt)) =
            (self.t.u16(e), self.t.u16(e + 2), self.t.u32(e + 4))
        else {
            self.corrupt();
            return;
        };
        let Some(size) = type_size(typ) else {
            self.corrupt();
            return;
        };
        let le = self.t.le;
        let byte_len = usize::try_from(cnt).ok().and_then(|c| c.checked_mul(size));
        let Some(byte_len) = byte_len else {
            self.corrupt();
            return;
        };
        let value_field = e + 8;
        // 하위 IFD 포인터는 값이 아니라 가지다.
        if matches!(tag, 0x8769 | 0x8825 | 0xA005 | 0x014A)
            && matches!(typ, T_LONG | T_IFD)
            && cnt >= 1
        {
            self.sub_ifds(tag, value_field, byte_len, cnt, depth);
            return;
        }
        if self.info.tags.len() >= self.lim.max_total_tags {
            self.info.limits_hit = true;
            self.stop = true;
            return;
        }
        if byte_len > self.lim.max_value_bytes {
            self.info.limits_hit = true;
            if tag == TAG_MAKER_NOTE {
                self.info.has_maker_note = true;
            }
            self.push(kind, tag, format!("({byte_len} bytes, too large to show)"));
            return;
        }
        let data = if byte_len <= 4 {
            self.t.slice(value_field, byte_len)
        } else {
            self.t
                .u32(value_field)
                .and_then(|o| usize::try_from(o).ok())
                .and_then(|o| self.t.slice(o, byte_len))
        };
        let Some(data) = data else {
            self.corrupt();
            return;
        };
        self.collect(kind, tag, typ, cnt, data, le);
        let value = format_value(kind, tag, typ, cnt, data, le);
        self.push(kind, tag, value);
    }

    fn push(&mut self, kind: Ifd, tag: u16, value: String) {
        self.info.tags.push(ExifTag {
            ifd: kind,
            tag,
            name: tag_name(kind, tag),
            value,
        });
    }

    /// 요약·GPS·썸네일·방향에 쓰는 원시 값을 모은다.
    fn collect(&mut self, kind: Ifd, tag: u16, typ: u16, cnt: u32, data: &[u8], le: bool) {
        match (kind, tag) {
            (Ifd::Primary, 0x0112) if typ == T_SHORT => {
                self.info.orientation =
                    tags::uint(typ, data, le, 0).and_then(|v| u16::try_from(v).ok());
            }
            (Ifd::Thumbnail, 0x0201) => {
                self.thumb_off = tags::uint(typ, data, le, 0).and_then(|v| u32::try_from(v).ok())
            }
            (Ifd::Thumbnail, 0x0202) => {
                self.thumb_len = tags::uint(typ, data, le, 0).and_then(|v| u32::try_from(v).ok())
            }
            (_, TAG_MAKER_NOTE) => self.info.has_maker_note = true,
            (_, TAG_USER_COMMENT) => {
                let text = sanitize_block(&decode_user_comment(data, le));
                if !text.is_empty() {
                    self.info.user_comment = Some(text);
                }
            }
            (Ifd::Gps, 1) => self.gps.lat_ref = first_char(data),
            (Ifd::Gps, 3) => self.gps.lon_ref = first_char(data),
            (Ifd::Gps, 2) => self.gps.lat = three_rationals(typ, cnt, data, le),
            (Ifd::Gps, 4) => self.gps.lon = three_rationals(typ, cnt, data, le),
            (Ifd::Gps, 5) => self.gps.alt_below = data.first() == Some(&1),
            (Ifd::Gps, 6) => self.gps.alt = tags::rational_value(typ, data, le, 0),
            _ => {}
        }
    }

    fn sub_ifds(&mut self, tag: u16, value_field: usize, byte_len: usize, cnt: u32, depth: usize) {
        let kind = match tag {
            0x8769 => Ifd::Exif,
            0x8825 => Ifd::Gps,
            0xA005 => Ifd::Interop,
            _ => Ifd::Other,
        };
        // SubIFDs(0x014A)는 오프셋 배열일 수 있다(개수는 방문 상한이 막는다).
        let offsets: Vec<usize> = if byte_len <= 4 {
            self.t
                .u32(value_field)
                .into_iter()
                .filter_map(|v| usize::try_from(v).ok())
                .collect()
        } else {
            let wanted = usize::try_from(cnt).unwrap_or(0).min(self.lim.max_ifds);
            let at = self
                .t
                .u32(value_field)
                .and_then(|o| usize::try_from(o).ok());
            (0..wanted)
                .filter_map(|i| {
                    let o = at?.checked_add(i.checked_mul(4)?)?;
                    usize::try_from(self.t.u32(o)?).ok()
                })
                .collect()
        };
        for off in offsets {
            if self.stop {
                return;
            }
            if self.visited.len() >= self.lim.max_ifds {
                self.info.limits_hit = true;
                self.stop = true;
                return;
            }
            // 하위 IFD는 사슬 없이 한 개만 읽고 그 안에서 또 가지가 뻗는다.
            let _ = self.ifd(off, kind, depth + 1);
        }
    }

    fn finish(mut self) -> ExifInfo {
        let g = &self.gps;
        if let (Some(lat), Some(lon)) = (g.lat, g.lon) {
            let alt = g.alt.map(|a| if g.alt_below { -a } else { a });
            self.info.gps = GpsPosition::from_exif(g.lat_ref, lat, g.lon_ref, lon, alt);
        }
        if let (Some(off), Some(len)) = (self.thumb_off, self.thumb_len)
            && let (Ok(off), Ok(len)) = (usize::try_from(off), usize::try_from(len))
            && len > 0
            && let Some(bytes) = self.t.slice(off, len)
        {
            let keep = len <= self.lim.max_value_bytes && bytes.starts_with(&[0xFF, 0xD8]);
            let dimensions = keep.then(|| super::probe_dimensions(bytes)).flatten();
            self.info.thumbnail = Some(Thumbnail {
                offset: off,
                len,
                dimensions,
                jpeg: if keep { bytes.to_vec() } else { Vec::new() },
                preview: None,
            });
        }
        self.info
    }
}

fn first_char(data: &[u8]) -> Option<char> {
    data.first()
        .copied()
        .filter(u8::is_ascii_alphabetic)
        .map(char::from)
}

fn three_rationals(typ: u16, cnt: u32, data: &[u8], le: bool) -> Option<[f64; 3]> {
    if cnt != 3 {
        return None;
    }
    Some([
        tags::rational_value(typ, data, le, 0)?,
        tags::rational_value(typ, data, le, 1)?,
        tags::rational_value(typ, data, le, 2)?,
    ])
}

impl ExifInfo {
    /// 첫 번째로 맞는 태그의 표시 값.
    pub fn get(&self, ifd: Ifd, tag: u16) -> Option<&str> {
        self.tags
            .iter()
            .find(|t| t.ifd == ifd && t.tag == tag)
            .map(|t| t.value.as_str())
    }

    /// 요약 필드.
    pub fn summary(&self) -> ExifSummary {
        let s = |ifd, tag| {
            self.get(ifd, tag)
                .map(str::to_owned)
                .filter(|v| !v.is_empty())
        };
        let make = s(Ifd::Primary, 0x010F);
        let model = s(Ifd::Primary, 0x0110);
        let camera = match (make, model) {
            (Some(a), Some(b)) if b.starts_with(&a) => Some(b),
            (Some(a), Some(b)) => Some(format!("{a} {b}")),
            (a, b) => a.or(b),
        };
        let mut parts: Vec<String> = Vec::new();
        for (tag, prefix) in [(0x829A, ""), (0x829D, ""), (0x8827, "ISO "), (0x920A, "")] {
            if let Some(v) = s(Ifd::Exif, tag) {
                parts.push(format!("{prefix}{v}"));
            }
        }
        let num = |tag| self.get(Ifd::Exif, tag).and_then(|v| v.parse::<u32>().ok());
        ExifSummary {
            date_time: s(Ifd::Exif, 0x9003).or_else(|| s(Ifd::Primary, 0x0132)),
            camera,
            lens: s(Ifd::Exif, 0xA434),
            exposure: (!parts.is_empty()).then(|| parts.join("  ")),
            software: s(Ifd::Primary, 0x0131),
            pixel_size: num(0xA002).zip(num(0xA003)),
        }
    }

    /// 대략의 메모리 크기(캐시 상한 계산용).
    pub fn approx_bytes(&self) -> usize {
        let tags: usize = self
            .tags
            .iter()
            .map(|t| 48 + t.name.len() + t.value.len())
            .sum();
        tags + self.thumbnail.as_ref().map_or(0, |t| {
            t.jpeg.len() + t.preview.as_ref().map_or(0, |p| p.rgba.len())
        }) + self.user_comment.as_ref().map_or(0, String::len)
            + 64
    }
}

/// 문자열 하나를 표시용으로 정화(복사 텍스트 등).
pub fn clean_value(s: &str) -> String {
    truncate_bytes(&sanitize_line(s), 64 * 1024).to_owned()
}
