//! 이미지 뷰어 코어. UI 크레이트와 분리되어 egui·eframe·winit·wgpu·rfd에 의존하지 않는다
//! (`verify.sh`의 계층 검사가 강제). 기능은 `docs/design/milestones.md` 순서로 채운다.

pub mod animation;
pub mod archive;
pub mod bookmark;
pub mod cache;
pub mod cancel;
pub mod clipboard;
pub mod collection;
pub mod color;
pub mod command;
pub mod convert;
pub mod decode;
pub mod delete;
pub mod editor;
pub mod error;
pub mod fileops;
pub mod fullscreen;
pub mod group;
pub mod help;
pub mod i18n;
#[cfg(any(feature = "svg", feature = "avif"))]
pub mod isolate;
pub mod launch;
pub mod limits;
pub mod list;
pub mod meta;
pub mod notice;
pub mod orientation;
pub mod os_integration;
pub mod pixels;
pub mod placement;
pub mod probe;
pub mod service;
pub mod settings;
pub mod slideshow;
pub mod source;
pub mod thumb;
pub mod tonemap;
pub mod view;
pub mod watch;

#[cfg(test)]
mod testutil;

pub use animation::{AnimFormat, AnimInfo, Loops, Playback};
pub use archive::{
    Archive, ArchiveCollection, ArchiveEntryInfo, ArchiveHint, ArchiveKind, Listing, NameEncoding,
    ReadCtx, archive_hint, archive_list, archive_read, forget_archives, generated_file_name,
    relabel_entries,
};
pub use bookmark::{Bookmark, Bookmarks};
pub use cache::{CacheKey, ImageCache, Kind, MemoryBudget, Reservation, ReserveError};
pub use cancel::CancelToken;
pub use clipboard::{ClipImage, SaveFormat, render_visible, save_image, visible_region};
pub use collection::{
    Collection, Entry, ExtRules, FolderCollection, IMAGE_EXTENSIONS, MAX_LIST_ENTRIES, NaturalKey,
    ScanHook, ScanOptions, ScanTask, SiblingKind, Sort, SortKey, entries_from_paths,
    extension_rules, find_sibling, is_image_path, normalize_exts, set_extension_rules,
    sort_entries,
};
pub use color::{Applied, ColorMode, ColorPolicy, DisplayProfileSource};
pub use command::{
    BindError, COMMANDS, Command, CommandId, Effect, Key, KeyChord, KeyOverrides, Keymap,
    MAX_KEYS_PER_COMMAND, Mods, RemoteError, chord_token, find_command, is_reserved, parse_chord,
    remote_command,
};
pub use decode::{
    DecodeOptions, Decoder, Format, ImageDecoder, ImageInfo, Isolation, Plan, decode, plan,
};
pub use delete::{ConfirmDelete, DeleteTarget, FileIdentity, Trasher};
pub use editor::{
    EditTarget, EditorEntry, Prepared, Staged, TempArea, finish_launch, prepare_launch,
    stage_launch, validate_editor,
};
pub use error::{ErrorKind, ViewerError};
pub use fileops::{
    Collision, FileOpTask, FileSettings, OpKind, Plan as FilePlan, Progress, Report, Step,
    TransferOp, validate_file_name,
};
pub use fullscreen::{CURSOR_HIDE_AFTER, Fullscreen};
pub use group::{GroupConfig, members_on_disk, representatives};
pub use help::{HelpRow, format_chord, help_rows, help_rows_with};
pub use i18n::{Lang, MsgKey, text, tr};
pub use launch::new_window_args;
pub use limits::Limits;
pub use list::{FileList, RescanReport};
pub use meta::{
    AiPrompt, ExifInfo, GpsPosition, MetaEntry, MetaFormat, MetaNote, MetaReport, MetaService,
    MetaState, MetaTab, PromptKind, ThumbPreview, XmpInfo, exif_parse, png_text_parse, xmp_parse,
};
pub use notice::{ClipKind, Notice};
pub use orientation::Orientation;
pub use pixels::{
    AnimationHandle, ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat, Transfer,
};
pub use placement::{Monitor, RendererChoice, fit_on_screens, is_stray, parse_pos, parse_size};
pub use probe::{ProbeResult, SizeProbe};
pub use service::{DecodeService, Demand, DemandItem, Outcome, Priority, ServiceConfig, Waker};
pub use settings::{
    BACKUP_NAME as SETTINGS_BACKUP_NAME, Imported, MAX_EXPORT_BYTES, Os, SETTINGS_VERSION,
    Settings, TransferError, apply_import, export_settings_file, export_text, import_into,
    import_settings_file, load_for_export, load_from as load_settings, load_session, parse_export,
    save_merged as save_settings_merged, save_to as save_settings, settings_dir, settings_dir_for,
    settings_dir_override, thumbs_dir, thumbs_dir_for, write_new_file,
};
pub use source::{
    FileStamp, InnerEntry, SourceId, SourceReader, archive_entry_stamp, find_first_image,
    is_rejected_path,
};
pub use thumb::{
    DiskCache, DiskConfig, MAX_THUMB_SIDE, Thumb, ThumbCache, ThumbConfig, ThumbDemand, ThumbItem,
    ThumbPriority, ThumbService, ThumbStats, ThumbStatus, make_thumb,
};
pub use view::{
    AdjustAxis, AlphaMode, Anchor, AnimStatus, BACKGROUNDS, CONFIRM_ARM_FRAMES, Channel,
    PickerStep, Placement, RANDOM_HISTORY_MAX, Rect, RenameDialog, RenameError, RescanOutcome,
    UpscaleFilter, Vec2, ViewAdjust, ViewMode, ViewOptions, ViewState, Viewer, Viewport,
    WEBTOON_MAX_PAGES, WebtoonPage, ZoomMode, source_label,
};
pub use watch::{FolderWatcher, Probe, Signature, WatchConfig, WatchTarget, fs_signature};

/// 앱 버전(Cargo 패키지 버전).
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_semver_like() {
        assert_eq!(super::version().split('.').count(), 3);
    }
}
