//! UGOIRA(M9c·#F1): 프레임 이미지(JPEG·PNG)와 `animation.json`(Pixiv 형식: `frames` 배열의 `file`·`delay`)이 든 ZIP 하나를 애니메이션 한 장으로 재생한다.
//! 기존 재생 틀(`AnimationHandle`·`Streamer`)을 그대로 쓰고 프레임 원본(`FrameSource`)만 ZIP에서 꺼낸다.
//! 안전 규칙:
//! - JSON은 풀린 크기 ≤ 1 MiB, 자체 JSON 읽개(`meta::json`: 깊이 64·노드 20만). 프레임 ≤ `MAX_FRAMES`, 캔버스 ≤ 64 MP(`check_canvas`).
//! - `file`은 ZIP 안 이름 그대로 찾는다(파일 경로로 쓰지 않는다). `..`·절대 경로·드라이브·NUL이 든 이름, 확장자가 jpg·jpeg·png가 아닌 것, ZIP에 없는 것은
//!   **건너뛴다**(무시). 쓸 수 있는 프레임이 둘보다 적으면 UGOIRA가 아니다.
//! - 프레임 항목 하나는 풀린 크기 ≤ 64 MiB, 16 MiB를 넘으면 압축률 1:200 이하(압축 폭탄). 풀린 바이트의 내용은 JPEG·PNG여야 하고(정지 디코드 경로) 크기가 캔버스와 같아야 한다.
//! - `ZipArchive::new`는 중앙 디렉터리를 통째로 메모리에 올리므로 그 전에 파일 끝(EOCD·ZIP64)의 항목 수·디렉터리 크기를 직접 읽어 거른다(`directory_ok`, D-160).
//! - `delay`는 ms, 0~60,000으로 자르고 `fix_delay`(10 ms 이하는 100 ms)를 적용한다. 없으면 100 ms.

use super::scan::check_canvas;
use super::stream::FrameSource;
use super::{AnimFormat, AnimInfo, Loops, MAX_FRAMES, fix_delay};
use crate::archive::names::is_unsafe_name;
use crate::decode::{DecodeOptions, Format, decode_still, guess_format};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::meta::json::{self, Json};
use crate::pixels::{Frames, Level, PixelBuffer};
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::panic::{AssertUnwindSafe, catch_unwind};
use zip::{CompressionMethod, ZipArchive};

pub const JSON_NAME: &str = "animation.json";
const JSON_MAX: u64 = 1 << 20;
const FRAME_MAX: u64 = 64 << 20;
const RATIO_FREE: u64 = 16 << 20;
const MAX_RATIO: u64 = 200;
const DELAY_MAX_MS: f64 = 60_000.0;
const ENTRIES_MAX: usize = 100_000;
/// 중앙 디렉터리 크기 상한(`ZipArchive::new`는 항목마다 약 366바이트를 쥔다: 항목 수만이 아니라 크기도 건다).
const DIRECTORY_MAX: u64 = 16 << 20;

fn bomb(why: &str) -> ViewerError {
    ViewerError::new(ErrorKind::ArchiveBomb, why.to_owned())
}

/// 항목 하나를 `cap`바이트까지 푼다(선언 크기·압축률·실제 읽은 크기를 모두 본다).
fn read_entry<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    index: usize,
    cap: u64,
) -> Result<Vec<u8>, ViewerError> {
    let file = zip
        .by_index(index)
        .map_err(|_| ViewerError::new(ErrorKind::Corrupt, "ugoira entry unreadable"))?;
    // 프레임·JSON은 저장 또는 Deflate뿐이다. ZIPX 방식(PPMd 등)은 선언한 디코더 메모리를 검사 없이 잡으므로 여기서 거른다(M16 M-1).
    if !matches!(
        file.compression(),
        CompressionMethod::Stored | CompressionMethod::Deflated
    ) {
        return Err(ViewerError::new(
            ErrorKind::Corrupt,
            "ugoira entry compression method",
        ));
    }
    let size = file.size();
    if file.is_dir() || size > cap {
        return Err(bomb("ugoira entry exceeds the size limit"));
    }
    if size > RATIO_FREE && size / MAX_RATIO > file.compressed_size().max(1) {
        return Err(bomb("ugoira entry compression ratio"));
    }
    let mut out = Vec::new();
    out.try_reserve_exact(usize::try_from(size).unwrap_or(0))
        .map_err(|_| ViewerError::new(ErrorKind::OutOfMemory, "ugoira entry buffer"))?;
    file.take(cap.saturating_add(1))
        .read_to_end(&mut out)
        .map_err(|_| ViewerError::new(ErrorKind::Corrupt, "ugoira entry unreadable"))?;
    if u64::try_from(out.len()).unwrap_or(u64::MAX) > cap {
        return Err(bomb("ugoira entry exceeds the size limit"));
    }
    Ok(out)
}

/// 쓸 수 있는 프레임: ZIP 항목 위치와 지연.
struct Plan {
    indices: Vec<usize>,
    delays: Vec<u32>,
}

fn is_frame_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    !is_unsafe_name(name.as_bytes()) && [".jpg", ".jpeg", ".png"].iter().any(|e| lower.ends_with(e))
}

/// 지연(ms) 글자 → 보정된 지연. 숫자가 아니거나 없으면 기본(100 ms).
fn delay_of(v: Option<&Json>) -> u32 {
    let ms = v
        .and_then(Json::scalar)
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|f| f.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, DELAY_MAX_MS);
    fix_delay(ms.round() as u32)
}

/// `animation.json`이 있고 프레임이 둘 이상이면 계획을 돌려준다. 없거나 쓸 프레임이 모자라면 `None`(UGOIRA가 아니다).
fn plan<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Result<Option<Plan>, ViewerError> {
    if zip.len() > ENTRIES_MAX {
        return Ok(None);
    }
    let Some(json_at) = zip.index_for_name(JSON_NAME) else {
        return Ok(None);
    };
    let raw = read_entry(zip, json_at, JSON_MAX)?;
    let text = std::str::from_utf8(raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw));
    let Some(doc) = text.ok().and_then(json::parse) else {
        return Ok(None);
    };
    let list = doc.get("frames").unwrap_or(&doc).as_array();
    let mut plan = Plan {
        indices: Vec::new(),
        delays: Vec::new(),
    };
    for frame in list.unwrap_or_default() {
        let Some(name) = frame
            .get("file")
            .and_then(Json::as_str)
            .filter(|n| is_frame_name(n))
        else {
            continue;
        };
        let Some(index) = zip.index_for_name(name) else {
            continue;
        };
        if plan.indices.len() >= usize::try_from(MAX_FRAMES).unwrap_or(usize::MAX) {
            return Err(ViewerError::new(
                ErrorKind::TooLarge,
                "too many ugoira frames",
            ));
        }
        plan.indices.push(index);
        plan.delays.push(delay_of(frame.get("delay")));
    }
    Ok((plan.indices.len() >= 2).then_some(plan))
}

/// 디스크의 ZIP이 UGOIRA인가(압축 목록을 만들 때 한 번: 목차와 `animation.json`만 읽고 프레임은 풀지 않는다).
/// 열 때 다시 검증하므로 여기의 판정은 목록 모양(항목 하나 또는 쪽 목록)만 정한다.
pub(crate) fn is_ugoira_file(path: &std::path::Path) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return false;
    }
    let mut reader = std::io::BufReader::new(file);
    if directory_ok(&mut reader).is_none() {
        return false;
    }
    let Ok(mut zip) = ZipArchive::new(reader) else {
        return false;
    };
    matches!(plan(&mut zip), Ok(Some(_)))
}

fn open_zip(bytes: &[u8]) -> Option<ZipArchive<Cursor<&[u8]>>> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return None;
    }
    let mut cursor = Cursor::new(bytes);
    directory_ok(&mut cursor)?;
    ZipArchive::new(cursor).ok()
}

/// 리틀 엔디언 정수 `n`바이트(≤ 8).
fn le(b: &[u8], at: usize, n: usize) -> Option<u64> {
    let end = at.checked_add(n)?;
    Some(
        b.get(at..end)?
            .iter()
            .enumerate()
            .fold(0, |acc, (i, &v)| acc | (u64::from(v) << (8 * i))),
    )
}

/// 파일 끝의 EOCD(큰 ZIP이면 ZIP64 레코드)가 말하는 항목 수·중앙 디렉터리 크기가 상한 안인가. 읽기는 끝 64 KiB와 56바이트뿐이다.
/// 구조를 읽지 못해도 `None`(UGOIRA 아님): 어차피 `ZipArchive::new`가 못 열 파일이다.
fn directory_ok<R: Read + Seek>(r: &mut R) -> Option<()> {
    const EOCD: usize = 22;
    const LOCATOR: usize = 20;
    let len = r.seek(SeekFrom::End(0)).ok()?;
    let want = len.min(u64::from(u16::MAX) + (EOCD + LOCATOR) as u64);
    r.seek(SeekFrom::Start(len - want)).ok()?;
    let mut tail = Vec::new();
    r.take(want).read_to_end(&mut tail).ok()?;
    let at = tail.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let (mut count, mut size) = (le(&tail, at + 10, 2)?, le(&tail, at + 12, 4)?);
    if count == 0xFFFF || size == 0xFFFF_FFFF {
        let loc = at.checked_sub(LOCATOR)?;
        (tail.get(loc..loc + 4)? == b"PK\x06\x07").then_some(())?;
        r.seek(SeekFrom::Start(le(&tail, loc + 8, 8)?)).ok()?;
        let mut rec = Vec::new();
        r.take(56).read_to_end(&mut rec).ok()?;
        (rec.get(..4)? == b"PK\x06\x06").then_some(())?;
        (count, size) = (le(&rec, 32, 8)?, le(&rec, 40, 8)?);
    }
    (count <= ENTRIES_MAX as u64 && size <= DIRECTORY_MAX).then_some(())
}

/// 시험용: `directory_ok`를 바이트에 직접 부른다.
#[cfg(test)]
pub(super) fn directory_is_small(bytes: &[u8]) -> bool {
    directory_ok(&mut Cursor::new(bytes)).is_some()
}

/// 머리 훑기: ZIP 안 `animation.json`으로 프레임 수·지연을, 0번 프레임으로 캔버스를 얻는다. UGOIRA가 아니면 `None`.
pub fn scan_ugoira(bytes: &[u8]) -> Result<Option<AnimInfo>, ViewerError> {
    let Some(mut zip) = open_zip(bytes) else {
        return Ok(None);
    };
    let Some(plan) = plan(&mut zip)? else {
        return Ok(None);
    };
    let first = plan.indices.first().copied().unwrap_or(0);
    let head = read_entry(&mut zip, first, FRAME_MAX)?;
    let (w, h) = frame_size(&head)?;
    if !check_canvas(w, h)? {
        return Err(ViewerError::new(
            ErrorKind::Corrupt,
            "ugoira canvas is empty",
        ));
    }
    Ok(Some(AnimInfo {
        format: AnimFormat::Ugoira,
        width: w,
        height: h,
        delays_ms: plan.delays,
        loops: Loops::Infinite,
    }))
}

/// 프레임 이미지의 크기(머리만 읽는다). JPEG·PNG가 아니면 손상.
fn frame_size(bytes: &[u8]) -> Result<(u32, u32), ViewerError> {
    if !matches!(guess_format(bytes), Some(Format::Jpeg | Format::Png)) {
        return Err(ViewerError::new(
            ErrorKind::Corrupt,
            "ugoira frame is not a JPEG or PNG",
        ));
    }
    image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_dimensions().ok())
        .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "ugoira frame header"))
}

struct UgoiraFrames<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    indices: Vec<usize>,
    next: usize,
    canvas: (u32, u32),
    limits: Limits,
}

/// ZIP에서 프레임을 하나씩 꺼내 푸는 원본(열 때마다 0번부터).
pub fn open<'a>(
    bytes: &'a [u8],
    canvas: (u32, u32),
    limits: &Limits,
) -> Result<Box<dyn FrameSource + 'a>, ViewerError> {
    let mut zip = open_zip(bytes)
        .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "ugoira zip unreadable"))?;
    let plan = plan(&mut zip)?
        .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "ugoira frames not found"))?;
    Ok(Box::new(UgoiraFrames {
        zip,
        indices: plan.indices,
        next: 0,
        canvas,
        limits: limits.clone(),
    }))
}

impl FrameSource for UgoiraFrames<'_> {
    fn next_frame(&mut self) -> Result<Option<PixelBuffer>, ViewerError> {
        let Some(&index) = self.indices.get(self.next) else {
            return Ok(None);
        };
        self.next += 1;
        let (zip, limits, canvas) = (&mut self.zip, &self.limits, self.canvas);
        // 의존 크레이트(zip·JPEG·PNG)의 패닉도 이 애니메이션만의 실패로 끝낸다.
        catch_unwind(AssertUnwindSafe(|| {
            decode_frame(zip, index, limits, canvas)
        }))
        .map_err(|_| ViewerError::new(ErrorKind::Internal, "ugoira decoder panicked"))?
        .map(Some)
    }
}

fn decode_frame<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    index: usize,
    limits: &Limits,
    canvas: (u32, u32),
) -> Result<PixelBuffer, ViewerError> {
    let bytes = read_entry(zip, index, FRAME_MAX)?;
    frame_size(&bytes)?;
    let opts = DecodeOptions {
        limits: limits.clone(),
        level: Level::Full,
        ..DecodeOptions::default()
    };
    match decode_still(&bytes, &opts)?.frames {
        Frames::Still(p) if (p.width, p.height) == canvas => Ok(p),
        Frames::Still(_) => Err(ViewerError::new(
            ErrorKind::Corrupt,
            "frame size differs from the canvas",
        )),
        Frames::Animated(_) => Err(ViewerError::new(
            ErrorKind::Corrupt,
            "ugoira frame is animated",
        )),
    }
}
