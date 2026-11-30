//! 파일 쓰기·이동·이름 바꾸기·삭제(M8, threat-model "M8·M13 쓰기"). 모든 작업은 `Plan`(무엇을 어디로)을 먼저 만들고
//! (파일 시스템을 바꾸지 않는다) 실행한다. 쓰기는 같은 폴더의 임시 파일(`create_new`) → 전부 쓰기 → `sync_all` →
//! 덮어쓰지 않는 확정(하드 링크 또는 존재 확인 뒤 rename)이다. 실패·취소하면 임시 파일을 지우고 원본은 그대로다.

mod atomic;
mod name;
mod path;
mod plan;
mod settings;
mod task;
mod transfer;

#[cfg(test)]
pub(crate) use atomic::temp_name;
pub use atomic::{
    Collision, Fs, Io, RealFs, TEMP_PREFIX, Written, is_temp_name, write_bytes, write_new,
};
pub use name::*;
pub use path::{extended_path_text, long_path, same_file, usable_dir};
pub use plan::{Done, MAX_EXTRACT_BYTES, OpKind, Plan, Progress, Report, Step, TransferOp};
pub use settings::{FileSettings, LIBRARY_SLOTS};
pub use task::FileOpTask;
pub use transfer::{copy_file, erase_file, move_file, rename_file};

#[cfg(test)]
mod tests_name;
#[cfg(test)]
mod tests_path;
#[cfg(test)]
mod tests_plan;
#[cfg(test)]
mod tests_write;
