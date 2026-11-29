//! 썸네일(M6, D-83): 소스(`SourceId` + `FileStamp`)별 작은 그림(긴 변 ≤ 256 px, RGBA8)을 별도 작업자 2개로 만들어
//! 바이트 상한 LRU에 두고, 일반 파일은 디스크 캐시(`disk`)에도 남긴다. 디코드는 `DecodeService`(`Level::Screen` 축소·
//! `catch_unwind`·시간 상한·취소·`MemoryBudget`)를 그대로 재사용한다.

mod disk;
pub(crate) mod make;
mod mem;
mod service;

pub use disk::{DiskCache, DiskConfig};
pub use make::{MAX_THUMB_SIDE, Thumb, make_thumb};
pub use mem::ThumbCache;
pub use service::{
    ThumbConfig, ThumbDemand, ThumbItem, ThumbPriority, ThumbService, ThumbStats, ThumbStatus,
};

#[cfg(test)]
mod tests_disk;
#[cfg(test)]
mod tests_image;
#[cfg(test)]
mod tests_service;
