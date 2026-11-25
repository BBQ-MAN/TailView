//! 파일 하나의 메타데이터 보고(`MetaReport`)와 그것을 만드는 `read_meta`, 클립보드용 텍스트. 형식은 머리 표지로 가린다
//! (확장자를 믿지 않는다). #J2(PSD·JXL·TIFF·DNG·DDS·RAW)는 해당 디코더가 들어오는 M9 이후에 `MetaFormat`과
//! `read_meta`의 `match`에 칸을 더해 연결한다(D-77).

use super::container::{Blocks, jpeg_blocks, webp_blocks};
use super::exif::{ExifInfo, ThumbPreview, Thumbnail, exif_parse_with};
use super::png::{PngText, TextChunk, png_text_walk};
use super::prompt::{AiPrompt, ai_prompt_with};
use super::text::truncate_bytes;
use super::xmp::{XmpInfo, xmp_parse_with};
use super::{ByteSource, MetaClock, MetaError, MetaLimits, probe_dimensions};

/// 복사 텍스트 상한(256 KiB).
pub const MAX_COPY_BYTES: usize = 256 * 1024;
/// 이미지 머리에서 크기를 알아내려고 읽는 바이트.
const DIM_PEEK: usize = 256 * 1024;
/// 내장 썸네일 미리보기의 긴 변 상한과, 선언 크기가 이를 넘으면 풀지 않는 한계(변·픽셀 수).
pub const PREVIEW_MAX_SIDE: u32 = 192;
const THUMB_DECODE_MAX_SIDE: u32 = 2048;
const THUMB_DECODE_MAX_PIXELS: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetaFormat {
    Jpeg,
    Png,
    WebP,
    Gif,
    Bmp,
    Unknown,
}

impl MetaFormat {
    fn sniff(head: &[u8]) -> Self {
        if head.starts_with(&[0xFF, 0xD8]) {
            Self::Jpeg
        } else if head.starts_with(b"\x89PNG\r\n\x1a\n") {
            Self::Png
        } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
            Self::WebP
        } else if head.starts_with(b"GIF8") {
            Self::Gif
        } else if head.starts_with(b"BM") {
            Self::Bmp
        } else {
            Self::Unknown
        }
    }
}

/// 읽는 중 알아낸 사정(화면에는 한 줄 알림).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetaNote {
    /// EXIF 블록이 있으나 읽을 수 없다(손상·상한 초과).
    ExifUnreadable,
    XmpUnreadable,
    /// 상한(IFD 수·태그 수·값 크기·시간) 때문에 EXIF 일부만 보인다.
    ExifLimits,
    /// 텍스트·컨테이너 상한 또는 잘림으로 일부만 보인다.
    Truncated,
    /// CRC가 맞지 않아 건너뛴 PNG 청크가 있다.
    BadChecksum,
}

/// 한 파일의 메타데이터.
#[derive(Clone, Debug, PartialEq)]
pub struct MetaReport {
    pub format: MetaFormat,
    pub file_len: u64,
    pub dimensions: Option<(u32, u32)>,
    pub exif: Option<ExifInfo>,
    pub xmp: Option<XmpInfo>,
    pub texts: Vec<TextChunk>,
    pub prompt: Option<AiPrompt>,
    pub notes: Vec<MetaNote>,
}

/// 정보 창의 탭(복사 대상).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MetaTab {
    #[default]
    Exif,
    Xmp,
    Prompt,
}

impl MetaTab {
    pub const ALL: [Self; 3] = [Self::Exif, Self::Xmp, Self::Prompt];

    pub fn next(self) -> Self {
        match self {
            Self::Exif => Self::Xmp,
            Self::Xmp => Self::Prompt,
            Self::Prompt => Self::Exif,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Exif => Self::Prompt,
            Self::Xmp => Self::Exif,
            Self::Prompt => Self::Xmp,
        }
    }
}

/// 메모리의 바이트에서 읽는다(시험·퍼징).
pub fn read_meta_bytes(bytes: &[u8]) -> MetaReport {
    let mut src = bytes;
    read_meta(&mut src, &MetaLimits::default())
}

/// 소스에서 읽는다. 어떤 입력이든 패닉 없이 끝난다(읽지 못한 부분은 `notes`).
pub fn read_meta(src: &mut dyn ByteSource, lim: &MetaLimits) -> MetaReport {
    read_meta_with(src, lim, &|| false)
}

/// `read_meta`에 중단 조건을 준다. 컨테이너 순회·EXIF·XMP·프롬프트 단계가 시작될 때마다 `stop()`을 확인하고, 참이면
/// 그 단계부터 건너뛰어 지금까지 모은 것만 `Truncated` 알림과 함께 돌려준다(단계별 시계 500 ms의 합과 별개의 전체 상한).
pub fn read_meta_with(
    src: &mut dyn ByteSource,
    lim: &MetaLimits,
    stop: &dyn Fn() -> bool,
) -> MetaReport {
    let head = src.read_at(0, 16).unwrap_or_default();
    let format = MetaFormat::sniff(&head);
    let mut report = MetaReport {
        format,
        file_len: src.size(),
        dimensions: src.read_at(0, DIM_PEEK).and_then(|b| probe_dimensions(&b)),
        exif: None,
        xmp: None,
        texts: Vec::new(),
        prompt: None,
        notes: Vec::new(),
    };
    let mut cut = stop(); // 중단 조건이 참이 되면 이후 단계를 건너뛴다
    let (blocks, png) = match format {
        _ if cut => (Blocks::default(), PngText::default()),
        MetaFormat::Jpeg => (jpeg_blocks(src, lim), PngText::default()),
        MetaFormat::WebP => (webp_blocks(src, lim), PngText::default()),
        MetaFormat::Png => {
            let p = png_text_walk(src, lim);
            (
                Blocks {
                    exif: p.exif.clone(),
                    xmp: p.xmp.clone(),
                    truncated: p.truncated,
                },
                p,
            )
        }
        // GIF·BMP는 EXIF·XMP를 싣지 않는 것이 보통이다(M7은 기본 정보만).
        MetaFormat::Gif | MetaFormat::Bmp | MetaFormat::Unknown => {
            (Blocks::default(), PngText::default())
        }
    };
    if blocks.truncated {
        report.notes.push(MetaNote::Truncated);
    }
    if png.crc_errors > 0 {
        report.notes.push(MetaNote::BadChecksum);
    }
    cut = cut || stop();
    if !cut && let Some(raw) = &blocks.exif {
        match exif_parse_with(raw, lim) {
            // 머리는 맞지만 읽을 수 있는 IFD가 하나도 없다(오프셋이 모두 범위 밖): 읽을 수 없는 EXIF로 본다.
            Ok(info) if info.tags.is_empty() && info.skipped > 0 && !info.limits_hit => {
                report.notes.push(MetaNote::ExifUnreadable);
            }
            Ok(mut info) => {
                if let Some(t) = &mut info.thumbnail {
                    t.preview = thumb_preview(t);
                    t.jpeg = Vec::new(); // 미리보기만 남긴다(캐시 바이트 절약)
                }
                if info.limits_hit {
                    report.notes.push(MetaNote::ExifLimits);
                }
                report.exif = Some(info);
            }
            Err(
                MetaError::Corrupt
                | MetaError::TooLarge
                | MetaError::Rejected
                | MetaError::Unsupported,
            ) => {
                report.notes.push(MetaNote::ExifUnreadable);
            }
        }
    }
    cut = cut || stop();
    if !cut && let Some(raw) = &blocks.xmp {
        match xmp_parse_with(raw, lim) {
            Ok(x) => {
                if x.truncated {
                    report.notes.push(MetaNote::Truncated);
                }
                report.xmp = Some(x);
            }
            Err(_) => report.notes.push(MetaNote::XmpUnreadable),
        }
    }
    cut = cut || stop();
    if cut {
        report.notes.push(MetaNote::Truncated);
    }
    report.texts = png.texts;
    if !cut {
        report.prompt = ai_prompt_with(
            &report.texts,
            report.exif.as_ref().and_then(|e| e.user_comment.as_deref()),
            &MetaClock::new(lim.max_time),
        );
    }
    report.notes.dedup();
    report
}

/// 선언 크기를 믿지 않고(불명이거나 2048 초과면 풀지 않는다) 화면 수준으로 줄여 푼다. 실패는 `None`.
fn thumb_preview(t: &Thumbnail) -> Option<ThumbPreview> {
    use crate::{DecodeOptions, Frames, Level, PixelFormat, decode};
    let (w, h) = t.dimensions?;
    if t.jpeg.is_empty()
        || w.max(h) > THUMB_DECODE_MAX_SIDE
        || u64::from(w) * u64::from(h) > THUMB_DECODE_MAX_PIXELS
    {
        return None;
    }
    let opts = DecodeOptions {
        level: Level::Screen,
        screen_max_side: PREVIEW_MAX_SIDE,
        ..DecodeOptions::default()
    };
    let img = decode(&t.jpeg, &opts).ok()?;
    let Frames::Still(buf) = img.frames else {
        return None;
    };
    let want = usize::try_from(buf.width)
        .ok()?
        .checked_mul(usize::try_from(buf.height).ok()?)?
        .checked_mul(4)?;
    (buf.format == PixelFormat::Rgba8
        && buf.width.max(buf.height) <= PREVIEW_MAX_SIDE
        && buf.width > 0
        && buf.bytes.len() == want)
        .then_some(ThumbPreview {
            width: buf.width,
            height: buf.height,
            rgba: buf.bytes,
        })
}

impl MetaReport {
    /// 보여 줄 것이 하나라도 있는가(EXIF·XMP·프롬프트·텍스트 청크).
    pub fn has_metadata(&self) -> bool {
        self.exif.is_some() || self.xmp.is_some() || self.prompt.is_some() || !self.texts.is_empty()
    }

    /// 캐시 바이트 계산용 대략 크기.
    pub fn approx_bytes(&self) -> usize {
        256 + self.exif.as_ref().map_or(0, ExifInfo::approx_bytes)
            + self.xmp.as_ref().map_or(0, |x| x.raw.len() + 256)
            + self
                .texts
                .iter()
                .map(|t| t.text.len() + t.keyword.len() + 32)
                .sum::<usize>()
            + self.prompt.as_ref().map_or(0, AiPrompt::approx_bytes)
    }

    /// 탭 내용을 텍스트로(클립보드용). 제어·bidi 문자는 이미 정화되어 있고 길이는 256 KiB로 자른다.
    pub fn tab_text(&self, tab: MetaTab) -> String {
        let mut out = String::new();
        match tab {
            MetaTab::Exif => {
                if let Some(e) = &self.exif {
                    for t in &e.tags {
                        out.push_str(&format!("{}: {}\n", t.name, t.value));
                    }
                    if let Some(g) = &e.gps {
                        out.push_str(&format!("GPS: {}\n", g.display()));
                    }
                }
            }
            MetaTab::Xmp => {
                if let Some(x) = &self.xmp {
                    out.push_str(&x.raw);
                }
            }
            MetaTab::Prompt => {
                if let Some(p) = &self.prompt {
                    out.push_str(&format!("Prompt:\n{}\n", p.positive));
                    if !p.negative.is_empty() {
                        out.push_str(&format!("Negative prompt:\n{}\n", p.negative));
                    }
                    for (k, v) in &p.settings {
                        out.push_str(&format!("{k}: {v}\n"));
                    }
                } else {
                    for t in &self.texts {
                        out.push_str(&format!("{}: {}\n", t.keyword, t.text));
                    }
                }
            }
        }
        truncate_bytes(&out, MAX_COPY_BYTES).to_owned()
    }
}
