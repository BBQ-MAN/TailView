//! 명령 표·키 배치. 단축키·메뉴·제어 채널이 모두 이 표의 id로 같은 명령을 부른다.

use crate::clipboard::ClipImage;
use crate::collection::{Entry, SiblingKind, SortKey};
use crate::editor::{EditTarget, EditorEntry};
use crate::fileops::Plan;
use crate::i18n::MsgKey;
use crate::source::{FileStamp, SourceId};
use crate::view::adjust::{AdjustAxis, Channel};
use crate::view::{Anchor, PickerStep, Vec2, ViewMode, Viewer};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

/// 바뀌지 않는 명령 id(예: `view.zoom_in`). 설정·단축키·제어 채널이 쓴다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CommandId(&'static str);

impl CommandId {
    /// id 문자열.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// 실행할 명령(인자 포함).
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// 경로로 열기(폴더면 첫 이미지는 UI가 `find_first_image`로 고른다).
    Open(PathBuf),
    OpenDialog,
    Close,
    Quit,
    Fit,
    Actual,
    FitWidth,
    FitHeight,
    ZoomIn,
    ZoomOut,
    /// 마우스 위치(뷰포트 왼쪽 위 기준 점) 기준 배율 곱하기.
    ZoomAt {
        factor: f32,
        cursor: Vec2,
    },
    Pan {
        delta: Vec2,
    },
    /// 방향키 이동: 보는 쪽이 위·아래·왼쪽·오른쪽으로 한 걸음(그림은 반대로 밀린다).
    PanUp,
    PanDown,
    PanLeft,
    PanRight,
    /// 오류 배너를 닫는다.
    DismissError,
    RotateCw,
    RotateCcw,
    FlipH,
    FlipV,
    ResetView,
    /// 폴더 안 이동. 끝에서 멈추고 순환하지 않는다.
    Next,
    Prev,
    First,
    Last,
    /// 10장 단위(끝·처음에서 멈춤).
    NextTen,
    PrevTen,
    /// 같은 부모의 다음·이전 폴더(압축 안이면 같은 폴더의 다음·이전 압축 파일). UI가 형제를 찾아 연다(M6 #B2).
    NextFolder,
    PrevFolder,
    /// 무작위 다음(한 바퀴에 한 번씩)·무작위 이전(직전에 본 것, M6 #B3).
    RandomNext,
    RandomPrev,
    SortBy(SortKey),
    ToggleSortOrder,
    ToggleSubfolders,
    /// 압축 안 이름의 문자 부호를 순환한다(자동 → CP949 → Shift_JIS → GBK → Big5 → CP437).
    CycleNameEncoding,
    /// 놓은 파일들(UI가 `entries_from_paths`로 만든다). `append`는 Shift+놓기.
    Drop {
        entries: Vec<Entry>,
        append: bool,
    },
    /// 휴지통 삭제: 먼저 확인을 띄운다.
    Delete,
    DeleteConfirm,
    DeleteCancel,
    ToggleFullscreen,
    ExitFullscreen,
    Reveal,
    NewWindow,
    /// 애니메이션: 재생·일시정지, 프레임 이동(재생은 멈춘다). 원격 불가.
    AnimToggle,
    AnimNext,
    AnimPrev,
    AnimFirst,
    AnimLast,
    /// 도움말 화면을 열고 닫는다. 열려 있는 동안은 닫기·끝내기만 받는다.
    HelpToggle,
    HelpClose,
    /// 보기 옵션(M3 2차, 모두 원격 불가): #C2 늘리기, #C3 단계·미세 확대, #C4 중앙 기준, #C7 위치·페이지 이동,
    /// #C8 휠 속도, #D2 테두리, #D3 창 맞추기, #D4 줌 컨트롤·스크롤바, #D5 제목 정보, #D6 다크 모드·배경·격자.
    ToggleStretch,
    ZoomInStep,
    ZoomOutStep,
    ZoomInFine,
    ZoomOutFine,
    ToggleCenterLarge,
    MoveTo(Anchor),
    PageDown,
    PageUp,
    WheelFaster,
    WheelSlower,
    ToggleBorderless,
    FitWindow,
    ToggleZoomControls,
    ToggleScrollbars,
    ToggleTitleInfo,
    ToggleDark,
    CycleBackground,
    ToggleChecker,
    /// 보기 처리(M11, 모두 원격 불가): 알파 처리·확대 필터 순환, 반전·흑백·세피아, 채널 보기, 밝기·대비·감마 단계(부호는
    /// 올리기 +1·내리기 -1), 초기화, 보기 처리 창.
    CycleAlpha,
    CycleUpscale,
    AdjustInvert,
    AdjustGrayscale,
    AdjustSepia,
    AdjustChannel(crate::view::adjust::Channel),
    AdjustNudge(crate::view::adjust::AdjustAxis, i8),
    AdjustReset,
    AdjustWindowToggle,
    /// 두 쪽 보기(M4b, 모두 원격 불가): 켜고 끄기, 오른쪽→왼쪽, 표지 따로, 한 장씩 밀기(짝 어긋남 보정).
    ToggleSpread,
    ToggleSpreadRtl,
    ToggleCoverAlone,
    SpreadShiftForward,
    SpreadShiftBack,
    /// 웹툰 모드(M5, 모두 원격 불가): 켜고 끄기, 이미지 사이 간격·폭 배율 단계 올리기·내리기.
    ToggleWebtoon,
    WebtoonGapUp,
    WebtoonGapDown,
    WebtoonWidthUp,
    WebtoonWidthDown,
    /// 사진 정보(M7, 모두 원격 불가): 요약 켜기·끄기, 정보 창 열기·닫기, 탭 이동, 현재 탭 복사, 지도에서 열기(`n`번째 파일,
    /// 키로는 0: 위치가 있는 첫 파일).
    ToggleMetaSummary,
    ToggleMetaWindow,
    MetaClose,
    MetaTabNext,
    MetaTabPrev,
    MetaCopy,
    MetaOpenMap(usize),
    /// 썸네일(M6b, 모두 원격 불가): 띠 켜기·끄기, 파일 선택창(큰 격자) 열기·닫기·커서 이동·열기, 목록 `n`번으로 이동(클릭),
    /// 폴더 감시 켜기·끄기, 썸네일 디스크 캐시 켜기·끄기·지우기.
    ToggleThumbs,
    TogglePicker,
    PickerMove(PickerStep),
    PickerOpen,
    PickerClose,
    GoTo(usize),
    ToggleWatch,
    ToggleThumbDiskCache,
    ClearThumbCache,
    /// 파일 관리(M8, 모두 원격 불가): 이름 바꾸기 입력창 열기·확정(입력한 글)·취소, 완전 삭제(확인 필수), 보관함 `n`번(0부터)
    /// 보내기, RAW+JPG 묶기 켜기·끄기, 진행 중인 파일 작업 취소.
    Rename,
    RenameApply(String),
    RenameCancel,
    DeletePermanent,
    DeletePermanentConfirm,
    LibrarySend(u8),
    ToggleGroupFiles,
    CancelFileOp,
    /// 북마크(M8): 지금 사진 더하기·빼기, 목록 창 열기·닫기, 커서 이동, 열기·지우기(`None` = 커서).
    BookmarkToggle,
    BookmarksToggle,
    BookmarkStep(i8),
    BookmarkOpen(Option<usize>),
    BookmarkRemove(Option<usize>),
    BookmarksClose,
    /// 파일 관리 설정 창(보관함 4곳·편집기 등록) 열기·닫기(M8b).
    FileSettingsToggle,
    FileSettingsClose,
    /// 외부 편집기 `n`번(0부터)으로 열기.
    OpenEditor(u8),
    /// 클립보드(M8): 이미지·보이는 그대로·파일·경로 복사, 클립보드 이미지 열기, 보이는 그대로 저장(이름은 대화상자에서 정한
    /// 뒤 `SaveVisibleTo`).
    CopyImage,
    CopyVisible,
    CopyFile,
    CopyPath,
    PasteOpen,
    SaveVisible,
    SaveVisibleTo {
        path: PathBuf,
        replace: bool,
    },
    /// 일괄 변환 대화상자(M13b, 모두 원격 불가): 열기·닫기. 닫기는 도는 변환이 있으면 UI가 취소 확인을 먼저 묻는다.
    ConvertOpen,
    /// 환경 설정 창(단축키·설정 내보내기·가져오기)을 연다(M15). 창 상태는 UI가 쥔다.
    PreferencesOpen,
    ConvertClose,
    /// 슬라이드쇼(M14, 모두 원격 불가): 시작·정지, 일시정지·재개, 간격 올리기·내리기, 간격을 `n`초(1~9)로, 반복·순서(순서대로 ↔
    /// 무작위)·진행 막대·애니메이션 한 바퀴 대기 켜고 끄기.
    ToggleSlideshow,
    SlideshowPause,
    SlideshowIntervalUp,
    SlideshowIntervalDown,
    SlideshowInterval(u8),
    ToggleSlideshowLoop,
    ToggleSlideshowOrder,
    ToggleSlideshowProgress,
    ToggleSlideshowAnimWait,
    /// 키오스크에서만 앱을 끝낸다(Ctrl+Shift+Q·Alt+Shift+Q·Esc 길게; macOS는 Cmd+Shift+Q가 OS 로그아웃 키라 앱에 오지 않는다). 키오스크가 아니면 아무 일도 하지 않는다.
    KioskQuit,
}

impl Command {
    /// 이 명령의 표 id.
    pub fn id(&self) -> CommandId {
        CommandId(match self {
            Self::Open(_) => "file.open",
            Self::OpenDialog => "file.open_dialog",
            Self::Close => "file.close",
            Self::Quit => "app.quit",
            Self::Fit => "view.fit",
            Self::Actual => "view.actual",
            Self::FitWidth => "view.fit_width",
            Self::FitHeight => "view.fit_height",
            Self::ZoomIn => "view.zoom_in",
            Self::ZoomOut => "view.zoom_out",
            Self::ZoomAt { .. } => "view.zoom_at",
            Self::Pan { .. } => "view.pan",
            Self::PanUp => "view.pan_up",
            Self::PanDown => "view.pan_down",
            Self::PanLeft => "view.pan_left",
            Self::PanRight => "view.pan_right",
            Self::DismissError => "ui.dismiss_error",
            Self::RotateCw => "view.rotate_cw",
            Self::RotateCcw => "view.rotate_ccw",
            Self::FlipH => "view.flip_h",
            Self::FlipV => "view.flip_v",
            Self::ResetView => "view.reset_view",
            Self::Next => "nav.next",
            Self::Prev => "nav.prev",
            Self::First => "nav.first",
            Self::Last => "nav.last",
            Self::NextTen => "nav.next10",
            Self::PrevTen => "nav.prev10",
            Self::NextFolder => "nav.next_folder",
            Self::PrevFolder => "nav.prev_folder",
            Self::RandomNext => "nav.random_next",
            Self::RandomPrev => "nav.random_prev",
            Self::SortBy(SortKey::Name) => "list.sort_name",
            Self::SortBy(SortKey::Date) => "list.sort_date",
            Self::SortBy(SortKey::Size) => "list.sort_size",
            Self::SortBy(SortKey::FileManager) => "list.sort_file_manager",
            Self::ToggleSortOrder => "list.sort_reverse",
            Self::ToggleSubfolders => "list.subfolders",
            Self::CycleNameEncoding => "list.name_encoding",
            Self::Drop { .. } => "file.drop",
            Self::Delete => "file.delete",
            Self::DeleteConfirm => "file.delete_confirm",
            Self::DeleteCancel => "file.delete_cancel",
            Self::ToggleFullscreen => "window.fullscreen",
            Self::ExitFullscreen => "window.fullscreen_exit",
            Self::Reveal => "file.reveal",
            Self::NewWindow => "file.new_window",
            Self::AnimToggle => "anim.toggle",
            Self::AnimNext => "anim.next",
            Self::AnimPrev => "anim.prev",
            Self::AnimFirst => "anim.first",
            Self::AnimLast => "anim.last",
            Self::HelpToggle => "ui.help",
            Self::HelpClose => "ui.help_close",
            Self::ToggleStretch => "view.stretch",
            Self::ZoomInStep => "view.zoom_in_step",
            Self::ZoomOutStep => "view.zoom_out_step",
            Self::ZoomInFine => "view.zoom_in_fine",
            Self::ZoomOutFine => "view.zoom_out_fine",
            Self::ToggleCenterLarge => "view.center_large",
            Self::MoveTo(a) => match a {
                Anchor::TopLeft => "view.move_top_left",
                Anchor::Top => "view.move_top",
                Anchor::TopRight => "view.move_top_right",
                Anchor::Left => "view.move_left",
                Anchor::Center => "view.move_center",
                Anchor::Right => "view.move_right",
                Anchor::BottomLeft => "view.move_bottom_left",
                Anchor::Bottom => "view.move_bottom",
                Anchor::BottomRight => "view.move_bottom_right",
            },
            Self::PageDown => "view.page_down",
            Self::PageUp => "view.page_up",
            Self::WheelFaster => "ui.wheel_faster",
            Self::WheelSlower => "ui.wheel_slower",
            Self::ToggleBorderless => "window.borderless",
            Self::FitWindow => "window.fit_to_image",
            Self::ToggleZoomControls => "ui.zoom_controls",
            Self::ToggleScrollbars => "ui.scrollbars",
            Self::ToggleTitleInfo => "ui.title_info",
            Self::ToggleDark => "ui.dark_mode",
            Self::CycleBackground => "ui.background",
            Self::ToggleChecker => "ui.checker",
            Self::CycleAlpha => "ui.alpha",
            Self::CycleUpscale => "ui.upscale",
            Self::AdjustInvert => "adjust.invert",
            Self::AdjustGrayscale => "adjust.grayscale",
            Self::AdjustSepia => "adjust.sepia",
            Self::AdjustChannel(Channel::All) => "adjust.channel_all",
            Self::AdjustChannel(Channel::R) => "adjust.channel_r",
            Self::AdjustChannel(Channel::G) => "adjust.channel_g",
            Self::AdjustChannel(Channel::B) => "adjust.channel_b",
            Self::AdjustNudge(AdjustAxis::Brightness, 1..) => "adjust.brightness_up",
            Self::AdjustNudge(AdjustAxis::Brightness, _) => "adjust.brightness_down",
            Self::AdjustNudge(AdjustAxis::Contrast, 1..) => "adjust.contrast_up",
            Self::AdjustNudge(AdjustAxis::Contrast, _) => "adjust.contrast_down",
            Self::AdjustNudge(AdjustAxis::Gamma, 1..) => "adjust.gamma_up",
            Self::AdjustNudge(AdjustAxis::Gamma, _) => "adjust.gamma_down",
            Self::AdjustReset => "adjust.reset",
            Self::AdjustWindowToggle => "adjust.window",
            Self::ToggleSpread => "view.spread",
            Self::ToggleSpreadRtl => "view.spread_rtl",
            Self::ToggleCoverAlone => "view.spread_cover",
            Self::SpreadShiftForward => "view.spread_shift",
            Self::SpreadShiftBack => "view.spread_shift_back",
            Self::ToggleWebtoon => "view.webtoon",
            Self::WebtoonGapUp => "view.webtoon_gap_up",
            Self::WebtoonGapDown => "view.webtoon_gap_down",
            Self::WebtoonWidthUp => "view.webtoon_width_up",
            Self::WebtoonWidthDown => "view.webtoon_width_down",
            Self::ToggleMetaSummary => "meta.summary",
            Self::ToggleMetaWindow => "meta.window",
            Self::MetaClose => "meta.close",
            Self::MetaTabNext => "meta.tab_next",
            Self::MetaTabPrev => "meta.tab_prev",
            Self::MetaCopy => "meta.copy",
            Self::MetaOpenMap(_) => "meta.map",
            Self::ToggleThumbs => "ui.thumbs",
            Self::TogglePicker => "ui.picker",
            Self::PickerMove(PickerStep::Left) => "picker.left",
            Self::PickerMove(PickerStep::Right) => "picker.right",
            Self::PickerMove(PickerStep::Up) => "picker.up",
            Self::PickerMove(PickerStep::Down) => "picker.down",
            Self::PickerMove(PickerStep::Home) => "picker.home",
            Self::PickerMove(PickerStep::End) => "picker.end",
            Self::PickerOpen => "picker.open",
            Self::PickerClose => "picker.close",
            Self::GoTo(_) => "nav.goto",
            Self::ToggleWatch => "list.watch",
            Self::ToggleThumbDiskCache => "ui.thumb_cache",
            Self::ClearThumbCache => "ui.thumb_cache_clear",
            Self::Rename => "file.rename",
            Self::RenameApply(_) => "file.rename_apply",
            Self::RenameCancel => "file.rename_cancel",
            Self::DeletePermanent => "file.delete_permanent",
            Self::DeletePermanentConfirm => "file.delete_permanent_confirm",
            Self::LibrarySend(0) => "file.library_1",
            Self::LibrarySend(1) => "file.library_2",
            Self::LibrarySend(2) => "file.library_3",
            Self::LibrarySend(_) => "file.library_4",
            Self::ToggleGroupFiles => "list.group_files",
            Self::CancelFileOp => "file.op_cancel",
            Self::BookmarkToggle => "bookmark.toggle",
            Self::BookmarksToggle => "bookmark.window",
            Self::BookmarkStep(d) if *d < 0 => "bookmark.up",
            Self::BookmarkStep(_) => "bookmark.down",
            Self::BookmarkOpen(_) => "bookmark.open",
            Self::BookmarkRemove(_) => "bookmark.remove",
            Self::BookmarksClose => "bookmark.close",
            Self::FileSettingsToggle => "file.settings",
            Self::FileSettingsClose => "file.settings_close",
            Self::OpenEditor(0) => "file.editor_1",
            Self::OpenEditor(1) => "file.editor_2",
            Self::OpenEditor(2) => "file.editor_3",
            Self::OpenEditor(3) => "file.editor_4",
            Self::OpenEditor(_) => "file.editor_5",
            Self::CopyImage => "clip.image",
            Self::CopyVisible => "clip.visible",
            Self::CopyFile => "clip.file",
            Self::CopyPath => "clip.path",
            Self::PasteOpen => "clip.paste_open",
            Self::SaveVisible => "file.save_visible",
            Self::SaveVisibleTo { .. } => "file.save_visible_to",
            Self::ConvertOpen => "convert.open",
            Self::PreferencesOpen => "ui.preferences",
            Self::ConvertClose => "convert.close",
            Self::ToggleSlideshow => "show.toggle",
            Self::SlideshowPause => "show.pause",
            Self::SlideshowIntervalUp => "show.interval_up",
            Self::SlideshowIntervalDown => "show.interval_down",
            Self::SlideshowInterval(1) => "show.interval_1",
            Self::SlideshowInterval(2) => "show.interval_2",
            Self::SlideshowInterval(3) => "show.interval_3",
            Self::SlideshowInterval(4) => "show.interval_4",
            Self::SlideshowInterval(5) => "show.interval_5",
            Self::SlideshowInterval(6) => "show.interval_6",
            Self::SlideshowInterval(7) => "show.interval_7",
            Self::SlideshowInterval(8) => "show.interval_8",
            Self::SlideshowInterval(_) => "show.interval_9",
            Self::ToggleSlideshowLoop => "show.loop",
            Self::ToggleSlideshowOrder => "show.order",
            Self::ToggleSlideshowProgress => "show.progress",
            Self::ToggleSlideshowAnimWait => "show.anim_wait",
            Self::KioskQuit => "kiosk.quit",
        })
    }
}

/// UI·OS가 처리할 일.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// 환경 설정 창을 연다.
    ShowPreferences,
    /// 파일 열기 대화상자를 띄운다.
    ShowOpenDialog,
    /// 앱을 끝낸다.
    Quit,
    /// 디코드 요구가 바뀌었다(`Viewer::demand`를 서비스에 다시 넘긴다).
    DemandChanged,
    /// 폴더를 뒤에서 스캔해(`FolderCollection::scan`, 취소 가능) 끝나면 `Viewer::on_scan`에 넘긴다.
    ScanFolder { dir: PathBuf, recursive: bool },
    /// 전체 화면을 켜거나 끈다(커서 숨김 적용은 UI, 타이머는 `Viewer::update_cursor`).
    SetFullscreen(bool),
    /// 파일 관리자에서 이 파일의 위치를 보여 준다.
    Reveal(PathBuf),
    /// 새 프로세스로 `current_exe` + 이 인자로 새 창을 연다(셸 금지).
    NewWindow(Vec<OsString>),
    /// 창 안쪽 크기를 바꾼다(논리 픽셀). 화면보다 크지 않게 줄이는 것은 UI.
    ResizeWindow { width: u32, height: u32 },
    /// 창 테두리·제목줄을 켜거나 끈다.
    SetDecorations(bool),
    /// 텍스트를 클립보드에 넣는다(사진 정보 복사).
    CopyText(String),
    /// 형제 폴더(또는 압축 파일)를 작업 스레드에서 찾아(`find_sibling`, 취소 가능) 결과를 `Viewer::on_sibling`에 넘긴다.
    FindSibling {
        from: PathBuf,
        forward: bool,
        kind: SiblingKind,
    },
    /// 경로(폴더·압축·파일)를 일반 열기 경로 해석을 거쳐 연다.
    OpenPath(PathBuf),
    /// 지도 같은 http(s) 주소를 기본 브라우저로 연다(셸 없이 OS 열기 명령. 코어가 만든 고정 템플릿 주소만 온다).
    OpenUrl(String),
    /// 썸네일 디스크 캐시 파일을 모두 지운다(UI가 `ThumbService::clear_disk`를 부르고 지운 수를 알린다).
    ClearThumbCache,
    /// 앱에서 지운(휴지통으로 보낸) 사진의 썸네일을 메모리·디스크 캐시에서 지운다(지운 파일의 지문으로 찾는다).
    ForgetThumb { id: SourceId, stamp: FileStamp },
    /// 목록의 구성(이름·개수)이 바뀌었다: 목록에서 파생한 상태(썸네일 요구 서명 등)를 버리고 다시 만든다. 이름 바꾸기·옮기기·
    /// 지우기·묶기 전환처럼 길이·양끝이 그대로여도 항목이 달라질 수 있는 변경에서 나온다(M6 H-1). `Viewer::list_revision`도
    /// 같은 때 올라간다.
    ListChanged,
    /// 계획을 작업 스레드에서 실행하고(`FileOpTask`) 끝나면 `Viewer::on_fileop_done(id, 결과)`를 부른다.
    RunFileOp { id: u64, plan: Plan },
    /// 돌고 있는 파일 작업 `id`를 취소한다(결과는 그래도 `on_fileop_done`으로 온다).
    CancelFileOp(u64),
    /// 북마크 목록(`Viewer::bookmarks`)을 설정 폴더에 저장한다.
    SaveBookmarks,
    /// 보관함 `n`번(0부터)이 비어 있다: 폴더 대화상자를 띄우고 고르면 `Viewer::set_library_dir`.
    PickLibraryFolder(usize),
    /// 외부 편집기를 실행한다(`editor::prepare_launch`로 다시 확인·준비한 뒤 `Command::new(exe).args(args)`).
    LaunchEditor {
        editor: EditorEntry,
        target: Option<EditTarget>,
    },
    /// 이미지를 클립보드에 넣는다.
    CopyImage(Arc<ClipImage>),
    /// 파일 목록을 클립보드에 넣는다(OS 파일 복사).
    CopyFiles(Vec<PathBuf>),
    /// 클립보드의 비트맵을 읽어(`ClipImage::from_clipboard`) 임시 파일로 열게 한다(#A4).
    ReadClipboardImage,
    /// 저장 대화상자를 띄운다(`suggested` = 제안 이름). 고르면 `Command::SaveVisibleTo`.
    ShowSaveDialog { suggested: String },
    /// 이미지를 파일로 저장한다(`clipboard::save_image`, 작업 스레드).
    SaveImage {
        image: Arc<ClipImage>,
        path: PathBuf,
        replace: bool,
    },
}

/// 키.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// 소문자 글자·숫자·기호(Shift는 `Mods`로).
    Char(char),
    Escape,
    Enter,
    Space,
    Backspace,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    /// 기능키 F1~F12.
    F(u8),
}

/// 보조키. `primary`는 Windows의 Ctrl, macOS의 Cmd.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Mods {
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
}

/// 키 조합. UI가 egui 키를 이 타입으로 바꿔 넣는다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub key: Key,
    pub mods: Mods,
}

const fn chord(c: char, primary: bool, shift: bool) -> KeyChord {
    KeyChord {
        key: Key::Char(c),
        mods: Mods {
            primary,
            shift,
            alt: false,
        },
    }
}

/// 명령 표의 한 행.
pub struct CommandDef {
    pub id: CommandId,
    pub label: MsgKey,
    /// 기본 단축키.
    pub keys: &'static [KeyChord],
    /// 적용 모드.
    pub modes: &'static [ViewMode],
    pub enabled: fn(&Viewer) -> bool,
    /// 제어 채널에서 실행해도 되는가(허용 목록).
    pub remote_allowed: bool,
    /// 인자 없는 기본 호출.
    pub build: fn() -> Command,
}

fn always(_: &Viewer) -> bool {
    true
}
fn has_image(v: &Viewer) -> bool {
    v.image().is_some()
}
fn has_source(v: &Viewer) -> bool {
    v.source().is_some()
}
fn can_dismiss(v: &Viewer) -> bool {
    // 삭제 확인이 떠 있으면 Esc는 확인 취소의 몫이다.
    (v.error().is_some() || v.notice().is_some()) && v.pending_delete().is_none()
}
fn has_next(v: &Viewer) -> bool {
    v.has_next()
}
fn has_prev(v: &Viewer) -> bool {
    v.has_prev()
}
// 방향키 규칙: 이미지가 창보다 크게 보일 때만 그 방향으로 패닝, 아니면 같은 키가 이전·다음이다.
fn pan_x(v: &Viewer) -> bool {
    v.pannable_x()
}
fn pan_y(v: &Viewer) -> bool {
    v.pannable_y()
}
fn can_delete(v: &Viewer) -> bool {
    v.can_delete()
}
fn delete_pending(v: &Viewer) -> bool {
    v.pending_delete().is_some()
}
// 완전 삭제 확인이 떠 있으면 Enter는 취소다(기본 선택 = 취소): 휴지통 확인(Enter)만 `trash_pending`이다.
fn trash_pending(v: &Viewer) -> bool {
    v.pending_delete().is_some_and(|c| !c.permanent)
}
fn permanent_pending(v: &Viewer) -> bool {
    v.pending_delete().is_some_and(|c| c.permanent)
}
fn can_delete_permanent(v: &Viewer) -> bool {
    v.can_delete_permanent()
}
fn can_rename(v: &Viewer) -> bool {
    v.can_rename()
}
fn rename_is_open(v: &Viewer) -> bool {
    v.rename_dialog().is_some()
}
fn can_send(v: &Viewer) -> bool {
    v.can_send_file()
}
fn fileop_running(v: &Viewer) -> bool {
    v.fileop_running()
}
fn can_bookmark(v: &Viewer) -> bool {
    v.can_bookmark()
}
fn bookmarks_toggle_ok(v: &Viewer) -> bool {
    !v.picker_open() && !v.help_open() && !v.meta_open()
}
fn file_settings_is_open(v: &Viewer) -> bool {
    v.file_settings_open()
}
fn file_settings_toggle_ok(v: &Viewer) -> bool {
    !v.picker_open() && !v.help_open() && !v.meta_open() && v.bookmark_cursor().is_none()
}
fn convert_open_ok(v: &Viewer) -> bool {
    v.convert_can_open()
}
fn convert_is_open(v: &Viewer) -> bool {
    v.convert_open()
}
fn show_active(v: &Viewer) -> bool {
    v.slideshow().is_active()
}
fn kiosk_on(v: &Viewer) -> bool {
    v.kiosk_active()
}
fn bookmarks_open(v: &Viewer) -> bool {
    v.bookmark_cursor().is_some()
}
fn bookmarks_have_items(v: &Viewer) -> bool {
    v.bookmark_cursor().is_some() && !v.bookmarks().is_empty()
}
fn editor_slot_0(v: &Viewer) -> bool {
    v.editor_configured(0)
}
fn editor_slot_1(v: &Viewer) -> bool {
    v.editor_configured(1)
}
fn editor_slot_2(v: &Viewer) -> bool {
    v.editor_configured(2)
}
fn editor_slot_3(v: &Viewer) -> bool {
    v.editor_configured(3)
}
fn editor_slot_4(v: &Viewer) -> bool {
    v.editor_configured(4)
}
fn can_copy_visible(v: &Viewer) -> bool {
    v.image().is_some() && !v.webtoon_active() && !v.spread_active()
}
fn in_fullscreen(v: &Viewer) -> bool {
    v.fullscreen().is_active() && v.pending_delete().is_none()
}
fn has_file(v: &Viewer) -> bool {
    matches!(v.source(), Some(crate::source::SourceId::File { .. }))
}
fn can_step_folder(v: &Viewer) -> bool {
    matches!(
        v.source(),
        Some(crate::source::SourceId::File { .. } | crate::source::SourceId::ArchiveEntry { .. })
    )
}
fn can_random(v: &Viewer) -> bool {
    v.list().len() > 1
}
fn has_folder(v: &Viewer) -> bool {
    v.has_folder()
}
fn in_archive(v: &Viewer) -> bool {
    v.in_archive()
}
fn has_animation(v: &Viewer) -> bool {
    v.has_animation()
}
fn can_shift_forward(v: &Viewer) -> bool {
    v.can_shift_spread(true)
}
fn can_shift_back(v: &Viewer) -> bool {
    v.can_shift_spread(false)
}
fn in_webtoon(v: &Viewer) -> bool {
    v.webtoon_active()
}
// 웹툰에서는 스페이스가 스크롤이라 재생·정지는 따로 `p`로 한다(웹툰이 아닐 때만 스페이스가 재생·정지를 먼저 받는다).
fn has_animation_outside_webtoon(v: &Viewer) -> bool {
    v.has_animation() && !v.webtoon_active()
}
fn webtoon_can_page_down(v: &Viewer) -> bool {
    v.webtoon_active() && v.can_scroll_down()
}
fn webtoon_can_page_up(v: &Viewer) -> bool {
    v.webtoon_active() && v.can_scroll_up()
}
fn help_is_open(v: &Viewer) -> bool {
    v.help_open()
}
fn picker_is_open(v: &Viewer) -> bool {
    v.picker_open()
}
fn can_pick(v: &Viewer) -> bool {
    !v.list().is_empty()
}
fn meta_is_open(v: &Viewer) -> bool {
    v.meta_open()
}
fn meta_map_ready(v: &Viewer) -> bool {
    v.meta_open() && v.meta_gps(0).is_some()
}
fn can_page_down(v: &Viewer) -> bool {
    v.can_scroll_down()
}
fn can_page_up(v: &Viewer) -> bool {
    v.can_scroll_up()
}

const fn with(key: Key, primary: bool, shift: bool, alt: bool) -> KeyChord {
    KeyChord {
        key,
        mods: Mods {
            primary,
            shift,
            alt,
        },
    }
}

const fn plain(key: Key) -> KeyChord {
    KeyChord {
        key,
        mods: Mods {
            primary: false,
            shift: false,
            alt: false,
        },
    }
}

/// 모든 명령은 모든 보기 방식에서 같은 키를 쓴다(웹툰 전용 동작은 `enabled`가 가른다).
const ALL_MODES: &[ViewMode] = &[ViewMode::Single, ViewMode::Spread, ViewMode::Webtoon];

macro_rules! row {
    ($id:literal, $label:ident, $keys:expr, $enabled:ident, $remote:expr, $build:expr) => {
        CommandDef {
            id: CommandId($id),
            label: MsgKey::$label,
            keys: $keys,
            modes: ALL_MODES,
            enabled: $enabled,
            remote_allowed: $remote,
            build: || $build,
        }
    };
}

/// 모든 명령. 메뉴·도움말·단축키 표는 여기서 만든다.
pub static COMMANDS: &[CommandDef] = &[
    // 도움말은 맨 앞: 열려 있으면 Esc가 다른 Esc 명령(오류 닫기·전체 화면 끝내기)보다 먼저 이 창을 닫는다.
    row!(
        "ui.help_close",
        CmdHelpClose,
        &[plain(Key::Escape)],
        help_is_open,
        false,
        Command::HelpClose
    ),
    row!(
        "ui.help",
        CmdHelp,
        &[plain(Key::F(1)), chord('?', false, false)],
        always,
        false,
        Command::HelpToggle
    ),
    // 슬라이드쇼(M14): 재생 중일 때만 Space(일시정지)·숫자 1~9(간격 초)·Shift+↑↓(간격)가 이 행들로 간다. 그 앞쪽에 있어야 같은 키의
    // 애니메이션 재생·스크롤·위치 이동보다 먼저 걸리고, 재생이 아니면 꺼져 있어 기존 키가 그대로 동작한다.
    row!(
        "show.pause",
        CmdSlideshowPause,
        &[plain(Key::Space)],
        show_active,
        false,
        Command::SlideshowPause
    ),
    row!(
        "show.interval_up",
        CmdSlideshowIntervalUp,
        &[with(Key::Up, false, true, false)],
        show_active,
        false,
        Command::SlideshowIntervalUp
    ),
    row!(
        "show.interval_down",
        CmdSlideshowIntervalDown,
        &[with(Key::Down, false, true, false)],
        show_active,
        false,
        Command::SlideshowIntervalDown
    ),
    row!(
        "show.interval_1",
        CmdSlideshowInterval1,
        &[chord('1', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(1)
    ),
    row!(
        "show.interval_2",
        CmdSlideshowInterval2,
        &[chord('2', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(2)
    ),
    row!(
        "show.interval_3",
        CmdSlideshowInterval3,
        &[chord('3', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(3)
    ),
    row!(
        "show.interval_4",
        CmdSlideshowInterval4,
        &[chord('4', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(4)
    ),
    row!(
        "show.interval_5",
        CmdSlideshowInterval5,
        &[chord('5', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(5)
    ),
    row!(
        "show.interval_6",
        CmdSlideshowInterval6,
        &[chord('6', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(6)
    ),
    row!(
        "show.interval_7",
        CmdSlideshowInterval7,
        &[chord('7', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(7)
    ),
    row!(
        "show.interval_8",
        CmdSlideshowInterval8,
        &[chord('8', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(8)
    ),
    row!(
        "show.interval_9",
        CmdSlideshowInterval9,
        &[chord('9', false, false)],
        show_active,
        false,
        Command::SlideshowInterval(9)
    ),
    row!(
        "kiosk.quit",
        CmdKioskQuit,
        // macOS는 Cmd+Shift+Q를 OS가 로그아웃에 쓰므로 앱에 오지 않는다: 어디서나 되는 Alt+Shift+Q를 함께 둔다(Esc 길게도 있다).
        &[
            chord('q', true, true),
            with(Key::Char('q'), false, true, true)
        ],
        kiosk_on,
        false,
        Command::KioskQuit
    ),
    // 파일 선택창(M6b)은 열려 있는 동안 방향·Home/End·Enter·Esc를 먼저 받는다(표 앞쪽).
    row!(
        "picker.close",
        CmdPickerClose,
        &[plain(Key::Escape)],
        picker_is_open,
        false,
        Command::PickerClose
    ),
    row!(
        "picker.open",
        CmdPickerOpen,
        &[plain(Key::Enter)],
        picker_is_open,
        false,
        Command::PickerOpen
    ),
    row!(
        "picker.left",
        CmdPickerLeft,
        &[plain(Key::Left)],
        picker_is_open,
        false,
        Command::PickerMove(PickerStep::Left)
    ),
    row!(
        "picker.right",
        CmdPickerRight,
        &[plain(Key::Right)],
        picker_is_open,
        false,
        Command::PickerMove(PickerStep::Right)
    ),
    row!(
        "picker.up",
        CmdPickerUp,
        &[plain(Key::Up)],
        picker_is_open,
        false,
        Command::PickerMove(PickerStep::Up)
    ),
    row!(
        "picker.down",
        CmdPickerDown,
        &[plain(Key::Down)],
        picker_is_open,
        false,
        Command::PickerMove(PickerStep::Down)
    ),
    row!(
        "picker.home",
        CmdPickerHome,
        &[plain(Key::Home)],
        picker_is_open,
        false,
        Command::PickerMove(PickerStep::Home)
    ),
    row!(
        "picker.end",
        CmdPickerEnd,
        &[plain(Key::End)],
        picker_is_open,
        false,
        Command::PickerMove(PickerStep::End)
    ),
    row!(
        "file.rename_cancel",
        CmdRenameCancel,
        &[plain(Key::Escape)],
        rename_is_open,
        false,
        Command::RenameCancel
    ),
    row!(
        "file.rename_apply",
        CmdRenameApply,
        &[],
        rename_is_open,
        false,
        Command::RenameApply(String::new())
    ),
    row!(
        "bookmark.close",
        CmdBookmarksClose,
        &[plain(Key::Escape)],
        bookmarks_open,
        false,
        Command::BookmarksClose
    ),
    row!(
        "file.settings_close",
        CmdFileSettingsClose,
        &[plain(Key::Escape)],
        file_settings_is_open,
        false,
        Command::FileSettingsClose
    ),
    row!(
        "convert.close",
        CmdConvertClose,
        &[plain(Key::Escape)],
        convert_is_open,
        false,
        Command::ConvertClose
    ),
    row!(
        "bookmark.open",
        CmdBookmarkOpen,
        &[plain(Key::Enter)],
        bookmarks_have_items,
        false,
        Command::BookmarkOpen(None)
    ),
    row!(
        "bookmark.up",
        CmdBookmarkUp,
        &[plain(Key::Up)],
        bookmarks_open,
        false,
        Command::BookmarkStep(-1)
    ),
    row!(
        "bookmark.down",
        CmdBookmarkDown,
        &[plain(Key::Down)],
        bookmarks_open,
        false,
        Command::BookmarkStep(1)
    ),
    row!(
        "bookmark.remove",
        CmdBookmarkRemove,
        &[plain(Key::Delete)],
        bookmarks_have_items,
        false,
        Command::BookmarkRemove(None)
    ),
    row!(
        "file.op_cancel",
        CmdCancelFileOp,
        &[plain(Key::Escape)],
        fileop_running,
        false,
        Command::CancelFileOp
    ),
    row!(
        "ui.picker",
        CmdPicker,
        &[chord('l', true, false)],
        can_pick,
        false,
        Command::TogglePicker
    ),
    row!(
        "ui.thumbs",
        CmdThumbs,
        &[chord('l', false, false)],
        always,
        false,
        Command::ToggleThumbs
    ),
    row!("nav.goto", CmdGoTo, &[], can_pick, false, Command::GoTo(0)),
    row!(
        "list.watch",
        CmdWatch,
        &[with(Key::Char('f'), false, false, true)],
        always,
        false,
        Command::ToggleWatch
    ),
    row!(
        "ui.thumb_cache",
        CmdThumbCache,
        &[with(Key::Char('t'), false, false, true)],
        always,
        false,
        Command::ToggleThumbDiskCache
    ),
    row!(
        "ui.thumb_cache_clear",
        CmdThumbCacheClear,
        &[with(Key::Char('t'), false, true, true)],
        always,
        false,
        Command::ClearThumbCache
    ),
    // 사진 정보 창(M7)은 열려 있는 동안 Esc·←→·복사를 먼저 받는다(표 앞쪽).
    row!(
        "meta.close",
        CmdMetaClose,
        &[plain(Key::Escape)],
        meta_is_open,
        false,
        Command::MetaClose
    ),
    row!(
        "meta.tab_next",
        CmdMetaTabNext,
        &[plain(Key::Right)],
        meta_is_open,
        false,
        Command::MetaTabNext
    ),
    row!(
        "meta.tab_prev",
        CmdMetaTabPrev,
        &[plain(Key::Left)],
        meta_is_open,
        false,
        Command::MetaTabPrev
    ),
    row!(
        "meta.copy",
        CmdMetaCopy,
        &[chord('c', true, false)],
        meta_is_open,
        false,
        Command::MetaCopy
    ),
    row!(
        "meta.map",
        CmdMetaMap,
        &[chord('g', false, true)],
        meta_map_ready,
        false,
        Command::MetaOpenMap(0)
    ),
    row!(
        "meta.window",
        CmdMetaWindow,
        &[chord('x', false, true)],
        has_source,
        false,
        Command::ToggleMetaWindow
    ),
    row!(
        "meta.summary",
        CmdMetaSummary,
        &[chord('x', false, false)],
        has_source,
        false,
        Command::ToggleMetaSummary
    ),
    row!(
        "file.open",
        CmdOpenPath,
        &[],
        always,
        true,
        Command::Open(PathBuf::new())
    ),
    row!(
        "file.open_dialog",
        CmdOpenDialog,
        &[chord('o', true, false)],
        always,
        false,
        Command::OpenDialog
    ),
    row!(
        "file.close",
        CmdClose,
        &[chord('w', true, false)],
        has_source,
        false,
        Command::Close
    ),
    row!(
        "app.quit",
        CmdQuit,
        &[chord('q', true, false)],
        always,
        false,
        Command::Quit
    ),
    row!(
        "view.fit",
        CmdFit,
        &[chord('0', true, false)],
        has_image,
        true,
        Command::Fit
    ),
    row!(
        "view.actual",
        CmdActual,
        &[chord('1', true, false)],
        has_image,
        true,
        Command::Actual
    ),
    row!(
        "view.fit_width",
        CmdFitWidth,
        &[chord('2', true, false)],
        has_image,
        true,
        Command::FitWidth
    ),
    row!(
        "view.fit_height",
        CmdFitHeight,
        &[chord('3', true, false)],
        has_image,
        true,
        Command::FitHeight
    ),
    row!(
        "view.zoom_in",
        CmdZoomIn,
        &[chord('+', false, false), chord('=', true, false)],
        has_image,
        true,
        Command::ZoomIn
    ),
    row!(
        "view.zoom_out",
        CmdZoomOut,
        &[chord('-', false, false), chord('-', true, false)],
        has_image,
        true,
        Command::ZoomOut
    ),
    row!(
        "view.zoom_at",
        CmdZoomAt,
        &[],
        has_image,
        false,
        Command::ZoomAt {
            factor: 1.25,
            cursor: Vec2::new(0.0, 0.0)
        }
    ),
    row!(
        "view.pan",
        CmdPan,
        &[],
        has_image,
        false,
        Command::Pan {
            delta: Vec2::new(16.0, 0.0)
        }
    ),
    row!(
        "view.pan_up",
        CmdPanUp,
        &[plain(Key::Up)],
        pan_y,
        false,
        Command::PanUp
    ),
    row!(
        "view.pan_down",
        CmdPanDown,
        &[plain(Key::Down)],
        pan_y,
        false,
        Command::PanDown
    ),
    row!(
        "view.pan_left",
        CmdPanLeft,
        &[plain(Key::Left)],
        pan_x,
        false,
        Command::PanLeft
    ),
    row!(
        "view.pan_right",
        CmdPanRight,
        &[plain(Key::Right)],
        pan_x,
        false,
        Command::PanRight
    ),
    row!(
        "ui.dismiss_error",
        CmdDismissError,
        &[plain(Key::Escape)],
        can_dismiss,
        false,
        Command::DismissError
    ),
    row!(
        "view.rotate_cw",
        CmdRotateCw,
        &[chord('r', false, false)],
        has_image,
        true,
        Command::RotateCw
    ),
    row!(
        "view.rotate_ccw",
        CmdRotateCcw,
        &[chord('r', false, true)],
        has_image,
        true,
        Command::RotateCcw
    ),
    row!(
        "view.flip_h",
        CmdFlipH,
        &[chord('h', false, false)],
        has_image,
        true,
        Command::FlipH
    ),
    row!(
        "view.flip_v",
        CmdFlipV,
        &[chord('v', false, false)],
        has_image,
        true,
        Command::FlipV
    ),
    row!(
        "view.reset_view",
        CmdResetView,
        &[KeyChord {
            key: Key::Backspace,
            mods: Mods {
                primary: true,
                shift: false,
                alt: false
            }
        }],
        has_image,
        true,
        Command::ResetView
    ),
    row!(
        "anim.toggle",
        CmdAnimToggle,
        &[plain(Key::Space)],
        has_animation_outside_webtoon,
        false,
        Command::AnimToggle
    ),
    row!(
        "view.page_down",
        CmdPageDown,
        &[plain(Key::Space)],
        can_page_down,
        false,
        Command::PageDown
    ),
    row!(
        "view.page_up",
        CmdPageUp,
        &[with(Key::Space, false, true, false)],
        can_page_up,
        false,
        Command::PageUp
    ),
    // 웹툰의 PageUp·PageDown은 한 쪽 스크롤이다(한 장 보기에서는 아래 `nav.next`·`nav.prev`가 이전·다음 사진).
    row!(
        "webtoon.page_down",
        CmdPageDown,
        &[plain(Key::PageDown)],
        webtoon_can_page_down,
        false,
        Command::PageDown
    ),
    row!(
        "webtoon.page_up",
        CmdPageUp,
        &[plain(Key::PageUp)],
        webtoon_can_page_up,
        false,
        Command::PageUp
    ),
    row!(
        "view.stretch",
        CmdStretch,
        &[chord('e', false, false)],
        always,
        false,
        Command::ToggleStretch
    ),
    row!(
        "view.zoom_in_step",
        CmdZoomInStep,
        &[
            with(Key::Char('='), false, false, true),
            with(Key::Char('+'), false, false, true)
        ],
        has_image,
        false,
        Command::ZoomInStep
    ),
    row!(
        "view.zoom_out_step",
        CmdZoomOutStep,
        &[with(Key::Char('-'), false, false, true)],
        has_image,
        false,
        Command::ZoomOutStep
    ),
    row!(
        "view.zoom_in_fine",
        CmdZoomInFine,
        &[with(Key::Up, false, false, true)],
        has_image,
        false,
        Command::ZoomInFine
    ),
    row!(
        "view.zoom_out_fine",
        CmdZoomOutFine,
        &[with(Key::Down, false, false, true)],
        has_image,
        false,
        Command::ZoomOutFine
    ),
    row!(
        "view.center_large",
        CmdCenterLarge,
        &[chord('c', false, false)],
        always,
        false,
        Command::ToggleCenterLarge
    ),
    row!(
        "view.move_top_left",
        CmdMoveTopLeft,
        &[with(Key::Char('q'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::TopLeft)
    ),
    row!(
        "view.move_top",
        CmdMoveTop,
        &[with(Key::Char('w'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::Top)
    ),
    row!(
        "view.move_top_right",
        CmdMoveTopRight,
        &[with(Key::Char('e'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::TopRight)
    ),
    row!(
        "view.move_left",
        CmdMoveLeft,
        &[with(Key::Char('a'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::Left)
    ),
    row!(
        "view.move_center",
        CmdMoveCenter,
        &[with(Key::Char('s'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::Center)
    ),
    row!(
        "view.move_right",
        CmdMoveRight,
        &[with(Key::Char('d'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::Right)
    ),
    row!(
        "view.move_bottom_left",
        CmdMoveBottomLeft,
        &[with(Key::Char('z'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::BottomLeft)
    ),
    row!(
        "view.move_bottom",
        CmdMoveBottom,
        &[with(Key::Char('x'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::Bottom)
    ),
    row!(
        "view.move_bottom_right",
        CmdMoveBottomRight,
        &[with(Key::Char('c'), false, false, true)],
        has_image,
        false,
        Command::MoveTo(Anchor::BottomRight)
    ),
    row!(
        "ui.wheel_faster",
        CmdWheelFaster,
        &[with(Key::Char('.'), false, false, true)],
        always,
        false,
        Command::WheelFaster
    ),
    row!(
        "ui.wheel_slower",
        CmdWheelSlower,
        &[with(Key::Char(','), false, false, true)],
        always,
        false,
        Command::WheelSlower
    ),
    row!(
        "window.borderless",
        CmdBorderless,
        &[chord('b', true, false)],
        always,
        false,
        Command::ToggleBorderless
    ),
    row!(
        "window.fit_to_image",
        CmdFitWindow,
        &[chord('w', false, false)],
        has_image,
        false,
        Command::FitWindow
    ),
    row!(
        "ui.zoom_controls",
        CmdZoomControls,
        &[chord('z', false, false)],
        always,
        false,
        Command::ToggleZoomControls
    ),
    row!(
        "ui.scrollbars",
        CmdScrollbars,
        &[with(Key::Char('b'), false, false, true)],
        always,
        false,
        Command::ToggleScrollbars
    ),
    row!(
        "ui.title_info",
        CmdTitleInfo,
        &[chord('i', false, false)],
        always,
        false,
        Command::ToggleTitleInfo
    ),
    row!(
        "ui.dark_mode",
        CmdDarkMode,
        &[chord('d', false, false)],
        always,
        false,
        Command::ToggleDark
    ),
    row!(
        "ui.background",
        CmdBackground,
        &[chord('b', false, false)],
        always,
        false,
        Command::CycleBackground
    ),
    row!(
        "ui.checker",
        CmdChecker,
        &[chord('g', false, false)],
        always,
        false,
        Command::ToggleChecker
    ),
    row!(
        "ui.alpha",
        CmdAlpha,
        &[chord('k', false, true)],
        always,
        false,
        Command::CycleAlpha
    ),
    row!(
        "ui.upscale",
        CmdUpscale,
        &[chord('u', false, true)],
        always,
        false,
        Command::CycleUpscale
    ),
    row!(
        "adjust.window",
        CmdAdjustWindow,
        &[chord('a', false, false)],
        always,
        false,
        Command::AdjustWindowToggle
    ),
    row!(
        "adjust.invert",
        CmdAdjustInvert,
        &[chord('a', false, true)],
        always,
        false,
        Command::AdjustInvert
    ),
    row!(
        "adjust.grayscale",
        CmdAdjustGrayscale,
        &[chord('y', false, true)],
        always,
        false,
        Command::AdjustGrayscale
    ),
    row!(
        "adjust.sepia",
        CmdAdjustSepia,
        &[chord('e', false, true)],
        always,
        false,
        Command::AdjustSepia
    ),
    row!(
        "adjust.channel_all",
        CmdChannelAll,
        &[chord('0', false, true)],
        always,
        false,
        Command::AdjustChannel(Channel::All)
    ),
    row!(
        "adjust.channel_r",
        CmdChannelR,
        &[chord('7', false, false)],
        always,
        false,
        Command::AdjustChannel(Channel::R)
    ),
    row!(
        "adjust.channel_g",
        CmdChannelG,
        &[chord('8', false, false)],
        always,
        false,
        Command::AdjustChannel(Channel::G)
    ),
    row!(
        "adjust.channel_b",
        CmdChannelB,
        &[chord('9', false, false)],
        always,
        false,
        Command::AdjustChannel(Channel::B)
    ),
    row!(
        "adjust.brightness_up",
        CmdBrightnessUp,
        &[chord('2', false, false)],
        always,
        false,
        Command::AdjustNudge(AdjustAxis::Brightness, 1)
    ),
    row!(
        "adjust.brightness_down",
        CmdBrightnessDown,
        &[chord('1', false, false)],
        always,
        false,
        Command::AdjustNudge(AdjustAxis::Brightness, -1)
    ),
    row!(
        "adjust.contrast_up",
        CmdContrastUp,
        &[chord('4', false, false)],
        always,
        false,
        Command::AdjustNudge(AdjustAxis::Contrast, 1)
    ),
    row!(
        "adjust.contrast_down",
        CmdContrastDown,
        &[chord('3', false, false)],
        always,
        false,
        Command::AdjustNudge(AdjustAxis::Contrast, -1)
    ),
    row!(
        "adjust.gamma_up",
        CmdGammaUp,
        &[chord('6', false, false)],
        always,
        false,
        Command::AdjustNudge(AdjustAxis::Gamma, 1)
    ),
    row!(
        "adjust.gamma_down",
        CmdGammaDown,
        &[chord('5', false, false)],
        always,
        false,
        Command::AdjustNudge(AdjustAxis::Gamma, -1)
    ),
    row!(
        "adjust.reset",
        CmdAdjustReset,
        &[chord('a', true, true)],
        always,
        false,
        Command::AdjustReset
    ),
    row!(
        "nav.next",
        CmdNext,
        &[plain(Key::Right), plain(Key::PageDown), plain(Key::Space)],
        has_next,
        true,
        Command::Next
    ),
    row!(
        "nav.prev",
        CmdPrev,
        &[
            plain(Key::Left),
            plain(Key::PageUp),
            with(Key::Space, false, true, false)
        ],
        has_prev,
        true,
        Command::Prev
    ),
    row!(
        "nav.first",
        CmdFirst,
        &[plain(Key::Home)],
        has_prev,
        true,
        Command::First
    ),
    row!(
        "nav.last",
        CmdLast,
        &[plain(Key::End)],
        has_next,
        true,
        Command::Last
    ),
    row!(
        "nav.next10",
        CmdNextTen,
        &[
            with(Key::Right, false, true, false),
            with(Key::PageDown, false, true, false)
        ],
        has_next,
        true,
        Command::NextTen
    ),
    row!(
        "nav.prev10",
        CmdPrevTen,
        &[
            with(Key::Left, false, true, false),
            with(Key::PageUp, false, true, false)
        ],
        has_prev,
        true,
        Command::PrevTen
    ),
    row!(
        "nav.next_folder",
        CmdNextFolder,
        &[with(Key::Down, true, false, false)],
        can_step_folder,
        false,
        Command::NextFolder
    ),
    row!(
        "nav.prev_folder",
        CmdPrevFolder,
        &[with(Key::Up, true, false, false)],
        can_step_folder,
        false,
        Command::PrevFolder
    ),
    row!(
        "nav.random_next",
        CmdRandomNext,
        &[chord('n', false, false)],
        can_random,
        false,
        Command::RandomNext
    ),
    row!(
        "nav.random_prev",
        CmdRandomPrev,
        &[chord('n', false, true)],
        can_random,
        false,
        Command::RandomPrev
    ),
    row!(
        "list.sort_name",
        CmdSortName,
        &[with(Key::Char('1'), false, false, true)],
        always,
        false,
        Command::SortBy(SortKey::Name)
    ),
    row!(
        "list.sort_date",
        CmdSortDate,
        &[with(Key::Char('2'), false, false, true)],
        always,
        false,
        Command::SortBy(SortKey::Date)
    ),
    row!(
        "list.sort_size",
        CmdSortSize,
        &[with(Key::Char('3'), false, false, true)],
        always,
        false,
        Command::SortBy(SortKey::Size)
    ),
    row!(
        "list.sort_file_manager",
        CmdSortFileManager,
        &[with(Key::Char('4'), false, false, true)],
        always,
        false,
        Command::SortBy(SortKey::FileManager)
    ),
    row!(
        "list.sort_reverse",
        CmdSortReverse,
        &[with(Key::Char('0'), false, false, true)],
        always,
        false,
        Command::ToggleSortOrder
    ),
    row!(
        "list.subfolders",
        CmdSubfolders,
        &[chord('s', false, false)],
        has_folder,
        false,
        Command::ToggleSubfolders
    ),
    row!(
        "list.name_encoding",
        CmdNameEncoding,
        &[chord('k', false, false)],
        in_archive,
        false,
        Command::CycleNameEncoding
    ),
    row!(
        "file.drop",
        CmdDrop,
        &[],
        always,
        false,
        Command::Drop {
            entries: Vec::new(),
            append: false
        }
    ),
    row!(
        "file.delete",
        CmdDelete,
        &[plain(Key::Delete), plain(Key::Backspace)],
        can_delete,
        false,
        Command::Delete
    ),
    row!(
        "file.delete_confirm",
        CmdDeleteConfirm,
        &[plain(Key::Enter)],
        trash_pending,
        false,
        Command::DeleteConfirm
    ),
    row!(
        "file.delete_cancel",
        CmdDeleteCancel,
        &[plain(Key::Escape), plain(Key::Enter)],
        delete_pending,
        false,
        Command::DeleteCancel
    ),
    row!(
        "window.fullscreen",
        CmdFullscreen,
        &[plain(Key::F(11)), chord('f', false, false)],
        always,
        false,
        Command::ToggleFullscreen
    ),
    row!(
        "window.fullscreen_exit",
        CmdFullscreenExit,
        &[plain(Key::Escape)],
        in_fullscreen,
        false,
        Command::ExitFullscreen
    ),
    row!(
        "file.reveal",
        CmdReveal,
        &[chord('r', true, true)],
        has_file,
        false,
        Command::Reveal
    ),
    row!(
        "file.new_window",
        CmdNewWindow,
        &[chord('n', true, false)],
        has_file,
        false,
        Command::NewWindow
    ),
    row!(
        "view.spread",
        CmdSpread,
        &[chord('t', false, false)],
        always,
        false,
        Command::ToggleSpread
    ),
    row!(
        "view.spread_rtl",
        CmdSpreadRtl,
        &[chord('y', false, false)],
        always,
        false,
        Command::ToggleSpreadRtl
    ),
    row!(
        "view.spread_cover",
        CmdSpreadCover,
        &[chord('u', false, false)],
        always,
        false,
        Command::ToggleCoverAlone
    ),
    row!(
        "view.spread_shift",
        CmdSpreadShift,
        &[chord('j', false, false)],
        can_shift_forward,
        false,
        Command::SpreadShiftForward
    ),
    row!(
        "view.spread_shift_back",
        CmdSpreadShiftBack,
        &[chord('j', false, true)],
        can_shift_back,
        false,
        Command::SpreadShiftBack
    ),
    row!(
        "view.webtoon",
        CmdWebtoon,
        &[chord('m', false, false)],
        always,
        false,
        Command::ToggleWebtoon
    ),
    row!(
        "view.webtoon_gap_up",
        CmdWebtoonGapUp,
        &[with(Key::Char(']'), false, false, true)],
        in_webtoon,
        false,
        Command::WebtoonGapUp
    ),
    row!(
        "view.webtoon_gap_down",
        CmdWebtoonGapDown,
        &[with(Key::Char('['), false, false, true)],
        in_webtoon,
        false,
        Command::WebtoonGapDown
    ),
    row!(
        "view.webtoon_width_up",
        CmdWebtoonWidthUp,
        &[with(Key::Right, false, false, true)],
        in_webtoon,
        false,
        Command::WebtoonWidthUp
    ),
    row!(
        "view.webtoon_width_down",
        CmdWebtoonWidthDown,
        &[with(Key::Left, false, false, true)],
        in_webtoon,
        false,
        Command::WebtoonWidthDown
    ),
    row!(
        "anim.play_pause",
        CmdAnimToggle,
        &[chord('p', false, false)],
        has_animation,
        false,
        Command::AnimToggle
    ),
    row!(
        "anim.next",
        CmdAnimNext,
        &[chord('.', false, false)],
        has_animation,
        false,
        Command::AnimNext
    ),
    row!(
        "anim.prev",
        CmdAnimPrev,
        &[chord(',', false, false)],
        has_animation,
        false,
        Command::AnimPrev
    ),
    row!(
        "anim.first",
        CmdAnimFirst,
        &[chord('[', false, false)],
        has_animation,
        false,
        Command::AnimFirst
    ),
    row!(
        "anim.last",
        CmdAnimLast,
        &[chord(']', false, false)],
        has_animation,
        false,
        Command::AnimLast
    ),
    row!(
        "file.rename",
        CmdRename,
        &[plain(Key::F(2))],
        can_rename,
        false,
        Command::Rename
    ),
    row!(
        "file.delete_permanent",
        CmdDeletePermanent,
        &[with(Key::Delete, false, true, false)],
        can_delete_permanent,
        false,
        Command::DeletePermanent
    ),
    row!(
        "file.delete_permanent_confirm",
        CmdDeletePermanentConfirm,
        &[with(Key::Enter, false, true, false)],
        permanent_pending,
        false,
        Command::DeletePermanentConfirm
    ),
    row!(
        "file.library_1",
        CmdLibrary1,
        &[with(Key::Char('1'), true, true, false)],
        can_send,
        false,
        Command::LibrarySend(0)
    ),
    row!(
        "file.library_2",
        CmdLibrary2,
        &[with(Key::Char('2'), true, true, false)],
        can_send,
        false,
        Command::LibrarySend(1)
    ),
    row!(
        "file.library_3",
        CmdLibrary3,
        &[with(Key::Char('3'), true, true, false)],
        can_send,
        false,
        Command::LibrarySend(2)
    ),
    row!(
        "file.library_4",
        CmdLibrary4,
        &[with(Key::Char('4'), true, true, false)],
        can_send,
        false,
        Command::LibrarySend(3)
    ),
    row!(
        "list.group_files",
        CmdGroupFiles,
        &[with(Key::Char('g'), false, true, true)],
        always,
        false,
        Command::ToggleGroupFiles
    ),
    row!(
        "bookmark.toggle",
        CmdBookmarkToggle,
        &[chord('d', true, false)],
        can_bookmark,
        false,
        Command::BookmarkToggle
    ),
    row!(
        "bookmark.window",
        CmdBookmarks,
        &[chord('b', true, true)],
        bookmarks_toggle_ok,
        false,
        Command::BookmarksToggle
    ),
    row!(
        "file.settings",
        CmdFileSettings,
        &[chord('f', true, true)],
        file_settings_toggle_ok,
        false,
        Command::FileSettingsToggle
    ),
    row!(
        "file.editor_1",
        CmdEditor1,
        &[with(Key::Char('1'), false, true, true)],
        editor_slot_0,
        false,
        Command::OpenEditor(0)
    ),
    row!(
        "file.editor_2",
        CmdEditor2,
        &[with(Key::Char('2'), false, true, true)],
        editor_slot_1,
        false,
        Command::OpenEditor(1)
    ),
    row!(
        "file.editor_3",
        CmdEditor3,
        &[with(Key::Char('3'), false, true, true)],
        editor_slot_2,
        false,
        Command::OpenEditor(2)
    ),
    row!(
        "file.editor_4",
        CmdEditor4,
        &[with(Key::Char('4'), false, true, true)],
        editor_slot_3,
        false,
        Command::OpenEditor(3)
    ),
    row!(
        "file.editor_5",
        CmdEditor5,
        &[with(Key::Char('5'), false, true, true)],
        editor_slot_4,
        false,
        Command::OpenEditor(4)
    ),
    row!(
        "clip.image",
        CmdCopyImage,
        &[chord('c', true, false)],
        has_image,
        false,
        Command::CopyImage
    ),
    row!(
        "clip.visible",
        CmdCopyVisible,
        &[chord('c', true, true)],
        can_copy_visible,
        false,
        Command::CopyVisible
    ),
    row!(
        "clip.file",
        CmdCopyFile,
        &[with(Key::Char('c'), false, true, true)],
        has_file,
        false,
        Command::CopyFile
    ),
    row!(
        "clip.path",
        CmdCopyPath,
        &[with(Key::Char('c'), true, false, true)],
        can_bookmark,
        false,
        Command::CopyPath
    ),
    row!(
        "clip.paste_open",
        CmdPasteOpen,
        &[chord('v', true, false)],
        always,
        false,
        Command::PasteOpen
    ),
    row!(
        "file.save_visible",
        CmdSaveVisible,
        &[chord('s', true, true)],
        can_copy_visible,
        false,
        Command::SaveVisible
    ),
    row!(
        "file.save_visible_to",
        CmdSaveVisibleTo,
        &[],
        can_copy_visible,
        false,
        Command::SaveVisibleTo {
            path: PathBuf::new(),
            replace: false
        }
    ),
    row!(
        "ui.preferences",
        CmdPreferences,
        &[chord(',', true, false)],
        always,
        false,
        Command::PreferencesOpen
    ),
    row!(
        "convert.open",
        CmdConvert,
        &[chord('e', true, true)],
        convert_open_ok,
        false,
        Command::ConvertOpen
    ),
    row!(
        "show.toggle",
        CmdSlideshow,
        &[plain(Key::F(5))],
        always,
        false,
        Command::ToggleSlideshow
    ),
    row!(
        "show.loop",
        CmdSlideshowLoop,
        &[chord('l', false, true)],
        always,
        false,
        Command::ToggleSlideshowLoop
    ),
    row!(
        "show.order",
        CmdSlideshowOrder,
        &[chord('o', false, true)],
        always,
        false,
        Command::ToggleSlideshowOrder
    ),
    row!(
        "show.progress",
        CmdSlideshowProgress,
        &[chord('b', false, true)],
        always,
        false,
        Command::ToggleSlideshowProgress
    ),
    row!(
        "show.anim_wait",
        CmdSlideshowAnimWait,
        &[chord('w', false, true)],
        always,
        false,
        Command::ToggleSlideshowAnimWait
    ),
];

/// id로 표의 행을 찾는다.
pub fn find_command(id: &str) -> Option<&'static CommandDef> {
    COMMANDS.iter().find(|d| d.id.as_str() == id)
}

/// 제어 채널 요청을 거부하는 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteError {
    Unknown,
    NotAllowed,
    MissingArg,
}

/// 제어 채널이 id로 명령을 만든다. 허용 목록 밖이면 거부한다. `file.open`만 경로 인자가 필요하다.
pub fn remote_command(id: &str, arg: Option<&str>) -> Result<Command, RemoteError> {
    let def = find_command(id).ok_or(RemoteError::Unknown)?;
    if !def.remote_allowed {
        return Err(RemoteError::NotAllowed);
    }
    match (def.id.as_str(), arg) {
        ("file.open", Some(p)) if !p.is_empty() => Ok(Command::Open(PathBuf::from(p))),
        ("file.open", _) => Err(RemoteError::MissingArg),
        _ => Ok((def.build)()),
    }
}

/// 키 배치 오류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeymapError {
    /// 같은 모드에서 같은 키가 두 명령에 걸림.
    Conflict,
    UnknownCommand,
}

/// `(모드, 키 조합) → 명령` 데이터. 기본 배치에서는 한 키에 명령이 여럿일 수 있다(예: 방향키는 패닝과 이전·다음).
/// 그때는 표 순서대로 `enabled`가 참인 첫 명령이 실행된다(`resolve`). 사용자 배치(`new`)는 충돌을 오류로 막는다.
#[derive(Clone, Debug, Default)]
pub struct Keymap {
    map: HashMap<(ViewMode, KeyChord), Vec<CommandId>>,
}

impl Keymap {
    /// 항목에서 만든다. 같은 모드 안 충돌과 모르는 id는 오류.
    pub fn new(entries: Vec<(ViewMode, KeyChord, &str)>) -> Result<Self, KeymapError> {
        let mut map = HashMap::new();
        for (mode, chord, id) in entries {
            let def = find_command(id).ok_or(KeymapError::UnknownCommand)?;
            if map.insert((mode, chord), vec![def.id]).is_some() {
                return Err(KeymapError::Conflict);
            }
        }
        Ok(Self { map })
    }

    /// 명령 표의 기본 단축키(표 순서 유지).
    pub fn default_keymap() -> Self {
        let mut map: HashMap<(ViewMode, KeyChord), Vec<CommandId>> = HashMap::new();
        for d in COMMANDS {
            for &mode in d.modes {
                for &k in d.keys {
                    map.entry((mode, k)).or_default().push(d.id);
                }
            }
        }
        Self { map }
    }

    /// 계산된 배치에서 만든다(`KeyOverrides::keymap`).
    pub(crate) fn from_map(map: HashMap<(ViewMode, KeyChord), Vec<CommandId>>) -> Self {
        Self { map }
    }

    /// 키에 걸린 첫 명령(여럿이면 표 순서상 앞).
    pub fn lookup(&self, mode: ViewMode, chord: KeyChord) -> Option<CommandId> {
        self.map.get(&(mode, chord))?.first().copied()
    }

    /// 키에 걸린 명령 중 지금 `enabled`인 첫 것(방향키 충돌 규칙: 패닝이 가능할 때만 패닝, 아니면 이전·다음).
    pub fn resolve(
        &self,
        mode: ViewMode,
        chord: KeyChord,
        viewer: &Viewer,
    ) -> Option<&'static CommandDef> {
        self.map
            .get(&(mode, chord))?
            .iter()
            .filter_map(|id| COMMANDS.iter().find(|d| d.id == *id))
            .find(|d| (d.enabled)(viewer))
    }

    /// 키에 걸린 모든 명령(도움말용).
    pub fn bound(&self, mode: ViewMode, chord: KeyChord) -> &[CommandId] {
        self.map.get(&(mode, chord)).map_or(&[], Vec::as_slice)
    }
}

mod keybind;
pub use keybind::{
    BindError, KeyOverrides, MAX_KEYS_PER_COMMAND, chord_token, is_reserved, parse_chord,
};

#[cfg(test)]
pub(crate) mod tests;
