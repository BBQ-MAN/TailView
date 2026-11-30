//! 파일 하나의 메타데이터 보고(`MetaReport`)와 그것을 만드는 `read_meta`, 클립보드용 텍스트. 형식은 머리 표지로 가린다
//! (확장자를 믿지 않는다). #J2(PSD·JXL·TIFF·DNG·DDS·RAW)는 해당 디코더가 들어오는 M9 이후에 `MetaFormat`과
//! `read_meta`의 `match`에 칸을 더해 연결한다(D-77).

use super::container::{Blocks, jpeg_blocks, webp_blocks};
use super::exif::{
    ExifInfo, Ifd, ThumbPreview, Thumbnail, exif_parse_window, exif_parse_with, tiff_ifd_offset,
};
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
    /// TIFF의 IFD는 EXIF 파서가 읽는다. IFD가 앞 구역(`max_exif_block`) 밖이면 그 구역만 받는다(M9a).
    Tiff,
    Tga,
    Pnm,
    Hdr,
    Qoi,
    Ico,
    Exr,
    Dds,
    Pcx,
    /// PSD·PSB. EXIF·XMP 리소스는 읽지 않는다(크기·형식 이름만, M9b·D-142).
    Psd,
    Jpeg2000,
    /// JPEG XL의 `Exif`·`xml ` 박스는 읽지 않는다(크기·형식 이름만, M9b·D-142).
    Jxl,
    Jxr,
    /// AVIF. EXIF·XMP 항목은 읽지 않는다(크기·형식 이름만, M9c).
    Avif,
    /// SVG·SVGZ. 메타데이터는 읽지 않는다(이름·크기만, M9c).
    Svg,
    /// UGOIRA ZIP. 메타데이터는 읽지 않는다(M9c).
    Ugoira,
    /// RAW(TIFF 계열). IFD는 TIFF와 같이 EXIF 파서가 읽는다(M9c).
    Raw,
    Unknown,
}

impl MetaFormat {
    /// 정보 창에 보일 형식 이름(고유 명칭이라 두 언어가 같다). 모르는 형식은 `None`.
    pub fn name(self) -> Option<&'static str> {
        Some(match self {
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::WebP => "WebP",
            Self::Gif => "GIF",
            Self::Bmp => "BMP",
            Self::Tiff => "TIFF",
            Self::Tga => "TGA",
            Self::Pnm => "PNM",
            Self::Hdr => "Radiance HDR",
            Self::Qoi => "QOI",
            Self::Ico => "ICO",
            Self::Exr => "OpenEXR",
            Self::Dds => "DDS",
            Self::Pcx => "PCX",
            Self::Psd => "PSD",
            Self::Jpeg2000 => "JPEG 2000",
            Self::Jxl => "JPEG XL",
            Self::Jxr => "JPEG XR",
            Self::Avif => "AVIF",
            Self::Svg => "SVG",
            Self::Ugoira => "UGOIRA",
            Self::Raw => "RAW",
            Self::Unknown => return None,
        })
    }

    /// 디코더와 같은 판별(내용)을 쓴다. 한 곳에서 판별하므로 형식이 늘면 `From<Format>`이 컴파일 오류로 알려 준다.
    fn sniff(head: &[u8]) -> Self {
        crate::decode::guess_format(head).map_or(Self::Unknown, Self::from)
    }
}

impl From<crate::decode::Format> for MetaFormat {
    fn from(f: crate::decode::Format) -> Self {
        use crate::decode::Format as F;
        match f {
            F::Jpeg => Self::Jpeg,
            F::Png => Self::Png,
            F::WebP => Self::WebP,
            F::Gif => Self::Gif,
            F::Bmp => Self::Bmp,
            F::Tiff => Self::Tiff,
            F::Tga => Self::Tga,
            F::Pnm => Self::Pnm,
            F::Hdr => Self::Hdr,
            F::Qoi => Self::Qoi,
            F::Ico => Self::Ico,
            F::Exr => Self::Exr,
            F::Dds => Self::Dds,
            F::Pcx => Self::Pcx,
            F::Psd => Self::Psd,
            F::Jpeg2000 => Self::Jpeg2000,
            F::Jxl => Self::Jxl,
            F::Jxr => Self::Jxr,
            F::Avif => Self::Avif,
            F::Svg => Self::Svg,
            F::Ugoira => Self::Ugoira,
            F::Raw => Self::Raw,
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
    // PCX 머리가 128바이트라 그만큼 읽어 판별한다.
    let head = src.read_at(0, 128).unwrap_or_default();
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
    let mut tiff_window: Option<(usize, Vec<u8>)> = None; // IFD가 파일 끝에 있는 큰 TIFF의 IFD 구역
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
        // TIFF 파일은 그 자체가 TIFF 구조라 앞부분(EXIF 상한까지)을 EXIF 파서에 그대로 준다.
        // IFD0가 그 밖(그림 데이터 뒤, 흔한 배치)이면 IFD0부터의 구역을 따로 받는다.
        MetaFormat::Tiff | MetaFormat::Raw => {
            let off = tiff_ifd_offset(&head)
                .filter(|&o| usize::try_from(o).is_ok_and(|o| o >= lim.max_exif_block));
            let exif = match off.and_then(|o| Some((o, usize::try_from(o).ok()?))) {
                Some((o, base)) => {
                    let w = src.read_at(u64::from(o), lim.max_exif_block);
                    tiff_window = Some((base, w.unwrap_or_default()));
                    None
                }
                None => src.read_at(0, lim.max_exif_block),
            };
            (
                Blocks {
                    exif,
                    ..Blocks::default()
                },
                PngText::default(),
            )
        }
        // 그 밖의 형식은 EXIF·XMP를 읽지 않는다(크기·파일 크기만).
        MetaFormat::Gif
        | MetaFormat::Bmp
        | MetaFormat::Tga
        | MetaFormat::Pnm
        | MetaFormat::Hdr
        | MetaFormat::Qoi
        | MetaFormat::Ico
        | MetaFormat::Exr
        | MetaFormat::Dds
        | MetaFormat::Pcx
        | MetaFormat::Psd
        | MetaFormat::Jpeg2000
        | MetaFormat::Jxl
        | MetaFormat::Jxr
        | MetaFormat::Avif
        | MetaFormat::Svg
        | MetaFormat::Ugoira
        | MetaFormat::Unknown => (Blocks::default(), PngText::default()),
    };
    if blocks.truncated {
        report.notes.push(MetaNote::Truncated);
    }
    if png.crc_errors > 0 {
        report.notes.push(MetaNote::BadChecksum);
    }
    cut = cut || stop();
    let exif_result = match (&tiff_window, &blocks.exif) {
        _ if cut => None,
        (Some((base, w)), _) => Some(exif_parse_window(&head, *base, w, lim)),
        (None, Some(raw)) => Some(exif_parse_with(raw, lim)),
        (None, None) => None,
    };
    if let Some(parsed) = exif_result {
        match parsed {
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
                // IFD가 DIM_PEEK 밖인 큰 TIFF는 머리만으로 크기를 못 알아내므로 IFD의 폭·높이 태그로 채운다.
                if report.dimensions.is_none() && format == MetaFormat::Tiff {
                    report.dimensions = tiff_dimensions(&info);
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

fn tiff_dimensions(info: &ExifInfo) -> Option<(u32, u32)> {
    let side = |tag| {
        info.get(Ifd::Primary, tag)?
            .parse::<u32>()
            .ok()
            .filter(|&v| v > 0)
    };
    Some((side(0x0100)?, side(0x0101)?))
}

/// 선언 크기를 믿지 않고(불명이거나 2048 초과면 풀지 않는다) 화면 수준으로 줄여 푼다. 실패는 `None`.
fn thumb_preview(t: &Thumbnail) -> Option<ThumbPreview> {
    use crate::{DecodeOptions, Format, Frames, Level, PixelFormat, decode};
    let (w, h) = t.dimensions?;
    // SOI(`FF D8`) 두 바이트만으로 거른 바이트는 다른 형식으로 읽힐 수 있다(`FF D8 00 00 ftypavif…`는 AVIF로 읽힌다): 진짜 JPEG일 때만 푼다.
    // 이 호출은 `decode`(같은 프로세스)라서 SVG·AVIF가 들어오면 격리를 우회한다(D-186).
    if crate::decode::guess_format(&t.jpeg) != Some(Format::Jpeg)
        || t.jpeg.is_empty()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 회귀(D-186): SOI로 시작하지만 AVIF·SVG로 읽히는 "썸네일"은 같은 프로세스 디코더로 가지 않는다.
    #[test]
    fn a_thumbnail_that_only_starts_like_a_jpeg_is_not_decoded() {
        let mut fake_avif = vec![0xFF, 0xD8, 0x00, 0x00];
        fake_avif.extend_from_slice(b"ftypavif\0\0\0\0mif1miaf");
        let mut fake_svg = vec![0xFF, 0xD8];
        fake_svg
            .extend_from_slice(b"<svg xmlns='http://www.w3.org/2000/svg' width='2' height='2'/>");
        for jpeg in [fake_avif, fake_svg] {
            let t = Thumbnail {
                offset: 0,
                len: jpeg.len(),
                dimensions: Some((2, 2)),
                jpeg,
                preview: None,
            };
            assert!(thumb_preview(&t).is_none());
        }
    }
}
