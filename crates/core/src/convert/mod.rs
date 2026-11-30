//! 일괄 변환(M13 #L1~#L8). 코어는 egui를 모른다: 옵션 구조체·진행 채널·결과 타입·취소 표지를 이 모듈이 내놓고
//! UI 대화상자(M13b)와 명령줄(`tailview-cli`)이 같은 것을 쓴다.

mod awake;
mod collect;
mod encode;
mod exif;
mod item;
mod options;
mod plan;
mod raster;
mod report;
mod run;
mod task;

pub use awake::KeepAwake;
pub use collect::{Collected, MAX_DEPTH, collect_inputs};
pub use encode::{Encoded, MAX_JPEG_EXIF, MetaCopy, MetaWhy, encode};
pub use exif::set_exif_orientation;
pub use options::*;
pub use plan::{
    BatchError, ConvertJob, PlanAction, PlannedItem, SkipReason, output_name, plan_batch,
    plan_batch_with,
};
pub use raster::{
    add_padding, check_output_size, fit_size, flatten, has_translucent, padded_size, resize_rgba,
};
pub use report::{
    BatchReport, Converted, Event, ItemOutcome, ItemReport, Note, SourceFate, Stage, StopReason,
    Summary,
};
pub use run::{
    ConvertEnv, DEFAULT_MEMORY_BYTES, MAX_WRITE_FAILURES, StageHook, clean_stale_temps, run_batch,
};
pub use task::ConvertTask;

#[cfg(test)]
mod tests_exif_helpers {
    pub(crate) use super::exif::tests::exif_with_orientation;
}
