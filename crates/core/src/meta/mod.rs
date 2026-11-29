//! 메타데이터 읽기(M7): EXIF·XMP·PNG 텍스트(AI 프롬프트)·GPS. 파서는 `&[u8]`(또는 `ByteSource`) → 결과의 순수 동기
//! 함수라 퍼저가 직접 부른다. 모든 입력은 적대적이다(threat-model S7): IFD 방문 ≤ 64·깊이 ≤ 4·IFD당 태그 ≤ 4,096·값
//! ≤ 64 KiB·방문 오프셋 집합, XMP ≤ 1 MiB, PNG 텍스트 풀림 합계 ≤ 1 MiB, 파싱 시간 상한. 표시 문자열은 정화한다.
//! 파일 전체를 올리지 않는다: 컨테이너 순회기는 `ByteSource`로 필요한 구간만 읽는다.

pub mod container;
pub mod exif;
pub mod exif_tags;
pub mod gps;
pub mod json;
pub mod png;
pub mod prompt;
pub mod report;
pub mod samples;
pub mod service;
pub mod text;
pub mod xmp;

pub use container::{jpeg_blocks, webp_blocks};
pub use exif::{
    ExifInfo, ExifSummary, ExifTag, Ifd, ThumbPreview, Thumbnail, exif_parse, exif_parse_with,
};
pub use gps::GpsPosition;
pub use png::{PngText, TextChunk, TextKind, png_text_parse};
pub use prompt::{AiPrompt, PromptKind, ai_prompt, ai_prompt_with};
pub use report::{
    MetaFormat, MetaNote, MetaReport, MetaTab, read_meta, read_meta_bytes, read_meta_with,
};
pub use service::{Loader, MetaEntry, MetaService, MetaState};
pub use xmp::{XmpInfo, xmp_parse};

use std::time::{Duration, Instant};

/// 읽기 상한(S7). 시험이 낮출 수 있다.
#[derive(Clone, Debug)]
pub struct MetaLimits {
    pub max_ifds: usize,
    pub max_depth: usize,
    pub max_tags_per_ifd: usize,
    pub max_value_bytes: usize,
    /// 모든 IFD를 합친 태그 수(표시 목록·메모리 상한).
    pub max_total_tags: usize,
    pub max_exif_block: usize,
    pub max_xmp: usize,
    /// PNG 텍스트 청크들의 풀린 크기 합계.
    pub max_text_total: usize,
    pub max_png_chunks: usize,
    /// 보고에 담는 PNG 텍스트 청크 수(빈 청크 수만 개로 보고서·화면이 불어나는 것을 막는다; 풀림 합계 상한과 별개).
    pub max_text_chunks: usize,
    pub max_png_crc_errors: usize,
    /// 풀린 크기가 64 KiB를 넘는 zTXt/iTXt의 압축률 상한(풀림 ÷ 압축). deflate의 이론 최대가 약 1032:1이라 1000은 의미가 없고,
    /// 글 텍스트는 보통 2~20배라 100으로 둔다.
    pub max_zlib_ratio: usize,
    pub max_segments: usize,
    pub max_time: Duration,
}

impl Default for MetaLimits {
    fn default() -> Self {
        Self {
            max_ifds: 64,
            max_depth: 4,
            max_tags_per_ifd: 4096,
            max_value_bytes: 64 * 1024,
            max_total_tags: 8192,
            max_exif_block: 1024 * 1024,
            max_xmp: 1024 * 1024,
            max_text_total: 1024 * 1024,
            max_png_chunks: 100_000,
            max_text_chunks: 64,
            max_png_crc_errors: 16,
            max_zlib_ratio: 100,
            max_segments: 4096,
            max_time: Duration::from_millis(500),
        }
    }
}

/// 읽기 실패 이유(화면에는 "읽을 수 없음" 수준으로만 나간다).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetaError {
    /// 머리 표지·길이·오프셋이 규격에 맞지 않는다.
    Corrupt,
    /// 블록이 상한보다 크다.
    TooLarge,
    /// 압축 폭탄·DTD 등 거부한 구조.
    Rejected,
    /// 이 형식은 읽지 않는다.
    Unsupported,
}

/// 파싱 시간 상한을 재는 시계.
#[derive(Clone, Copy, Debug)]
pub struct MetaClock {
    deadline: Instant,
}

impl MetaClock {
    pub fn new(budget: Duration) -> Self {
        // 더할 수 없을 만큼 큰 값이면 한 시간 뒤(사실상 무제한)로 둔다.
        let now = Instant::now();
        Self {
            deadline: now
                .checked_add(budget)
                .unwrap_or(now + Duration::from_secs(3600)),
        }
    }

    pub fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }
}

/// 읽을 바이트의 출처. 파일은 필요한 구간만, 메모리는 조각을 돌려준다. 입출력 실패와 범위 밖은 `None`/짧은 결과.
pub trait ByteSource {
    /// 전체 바이트 수.
    fn size(&self) -> u64;
    /// `offset`부터 최대 `len` 바이트(끝을 넘으면 짧게). 읽을 수 없으면 `None`.
    fn read_at(&mut self, offset: u64, len: usize) -> Option<Vec<u8>>;
}

impl ByteSource for &[u8] {
    fn size(&self) -> u64 {
        self.len() as u64
    }

    fn read_at(&mut self, offset: u64, len: usize) -> Option<Vec<u8>> {
        let start = usize::try_from(offset).ok()?;
        let rest = self.get(start..)?;
        Some(rest.get(..len.min(rest.len()))?.to_vec())
    }
}

/// 이미지 머리(`bytes`)에서 가로·세로를 읽는다(픽셀은 만들지 않는다).
pub(crate) fn probe_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    use crate::decode::{Decoder, ImageDecoder};
    let info = ImageDecoder
        .probe(bytes, &crate::limits::Limits::default())
        .ok()?;
    (info.width > 0 && info.height > 0).then_some((info.width, info.height))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_fix2;
#[cfg(test)]
mod tests_hostile;
#[cfg(test)]
mod tests_m9;
#[cfg(test)]
mod tests_service;
