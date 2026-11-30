//! 앱 상태와 프레임 처리. 입력은 코어 `Keymap`/`Command`로만 상태를 바꾸고, 디코드는 코어
//! `DecodeService`가 작업 스레드에서 하며, 이미지는 `ImageRenderer` 페인트 콜백이 그린다.
//! 화면에 보이는 모든 글자는 코어 문구 표(`MsgKey`)에서 온다.

mod adjust;
#[cfg(feature = "control")]
mod bench;
mod canvas;
mod chrome;
#[cfg(feature = "control")]
mod control_glue;
#[cfg(feature = "control")]
mod convert_control;
mod convert_form;
mod convert_ui;
mod convert_view;
mod dialog;
mod effects;
mod files;
mod files_ui;
mod help;
mod meta;
mod pages;
mod prefs;
mod prefs_ui;
mod show;
mod thumbs;
mod watch;
mod webtoon;

use crate::cli::Args;
use crate::clip::{ClipboardPort, SystemClipboard};
use crate::renderer::{self, SLOT_COUNT, UploadFailure, take_failure};
use crate::system::{self, LaunchSpec};
use eframe::egui::{self, Color32};
pub use show::KeepAwakeStarter;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tailview_core::{
    ArchiveCollection, CancelToken, ClipKind, Command, DecodeService, Demand, ErrorKind,
    IMAGE_EXTENSIONS, Keymap, Lang, MemoryBudget, MetaService, MsgKey, NameEncoding, Notice,
    ServiceConfig, Settings, SizeProbe, SourceId, Trasher, Viewer, ViewerError, Waker,
    archive_hint, find_first_image, is_image_path, is_rejected_path, text, tr,
};

/// 대화상자가 보여 줄 압축 확장자(M4: 열면 안의 첫 이미지가 뜬다). `gz`·`xz`는 `.tar.gz`·`.tar.xz`용.
const ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "zipx", "cbz", "7z", "cb7", "tar", "tgz", "txz", "tzst", "zst", "gz", "xz", "lzh",
    "lha", "cab",
];
/// `Level::Screen` 축소본 한 변의 상한. 장치 텍스처 한도에 묶이지 않는다: 큰 이미지는 `TileGrid`가 타일로 올리고
/// (D-40이 D-33의 6144 상한을 대체), 100% 이상 확대는 `Level::Full`이 맡는다. 실제 크기는 창 크기가 정한다
/// (`screen_side_for_view`).
const SCREEN_SIDE_CAP: u32 = 16_384;
/// 축소본 한 변의 바닥(아주 작은 창에서도 이만큼은 연다).
const SCREEN_SIDE_FLOOR: u32 = 2048;
/// 축소본을 창(물리 픽셀 긴 변)보다 이만큼 크게 만든다(창을 키워도 흐려지지 않게 하는 여유).
const SCREEN_SIDE_MARGIN: f32 = 1.5;
/// 설정이 바뀐 뒤 이만큼 기다렸다가 저장한다(연속 이동 중 매번 쓰지 않는다).
const SAVE_DELAY: Duration = Duration::from_millis(1500);

/// 경로 해석 결과: 열 파일, 또는 목록이 만들어진 압축 파일.
enum Target {
    File(PathBuf),
    Archive(ArchiveCollection),
}

/// 경로 해석 결과: 요청한 경로와 열 대상(또는 오류).
type Resolved = (PathBuf, Result<Target, ViewerError>);

/// 진행 중인 경로 해석: 요청 경로, 결과 수신, 취소 표지(새 요청이 오면 이전 것을 취소한다).
struct Resolving {
    path: PathBuf,
    rx: Receiver<Resolved>,
    cancel: CancelToken,
}

/// 경로를 해석하는 함수(시험이 바꿔 끼운다).
type Resolver = fn(&Path, Option<&str>, NameEncoding, &CancelToken) -> Result<Target, ViewerError>;

/// 폴더면 첫 이미지, 압축 파일(확장자 힌트)이면 목록을 만들어 첫 이미지가 뜨게, 아니면 그대로. `is_dir()`·폴더
/// 읽기·압축 열기가 있어 응답 없는 마운트에서 멈출 수 있으므로 UI 스레드가 아니라 해석 스레드에서 부른다.
fn resolve_target(
    path: &Path,
    last_seen: Option<&str>,
    names: NameEncoding,
    cancel: &CancelToken,
) -> Result<Target, ViewerError> {
    if path.is_dir() {
        // 폴더를 열면 마지막으로 본 파일을 복원한다(#A8). 그 파일이 이미 없거나 이미지가 아니면 첫 이미지.
        let remembered = last_seen
            .map(|n| path.join(n))
            .filter(|p| p.is_file() && is_image_path(p));
        remembered
            .map_or_else(|| find_first_image(path), Ok)
            .map(Target::File)
    } else if archive_hint(path).is_some() {
        ArchiveCollection::open(path, names, cancel).map(Target::Archive)
    } else {
        Ok(Target::File(path.to_path_buf()))
    }
}

/// 다른 프로그램을 시작하는 함수(시험이 바꿔 끼운다).
pub type Launcher = Arc<dyn Fn(&LaunchSpec) -> std::io::Result<()> + Send + Sync>;

/// 데스크톱 앱 상태.
pub struct ViewerApp {
    viewer: Viewer,
    ctx: egui::Context,
    /// 서비스·뷰어와 같은 메모리 예산(텍스처 바이트 포함).
    budget: Arc<MemoryBudget>,
    /// 돌고 있는 폴더 스캔(새 스캔이 오면 이전 것은 취소).
    scan: Option<effects::ScanJob>,
    /// 돌고 있는 형제 폴더·압축 찾기(다음·이전 폴더).
    sibling: Option<effects::SiblingJob>,
    /// 폴더 감시(M6b)와 그 신호로 도는 다시 훑기.
    watch: watch::Watch,
    rescan: Option<watch::RescanJob>,
    /// 감시 조사 주기·디바운스(시험이 짧게 줄인다).
    pub watch_config: tailview_core::WatchConfig,
    /// 다시 훑기 사이 최소 간격(마지막 훑기 시간의 10배와 둘 중 큰 쪽). 바쁜 폴더·느린 디스크를 계속 두드리지 않게 한다.
    pub rescan_min_gap: Duration,
    /// 폴더 스캔의 항목마다 불리는 함수(시험이 느린 폴더를 흉내 낸다).
    pub scan_hook: Option<tailview_core::ScanHook>,
    /// 썸네일 띠·선택창(M6b).
    thumbs: thumbs::ThumbUi,
    /// 놓은 파일들을 항목으로 만드는 중.
    dropping: Option<effects::DropJob>,
    /// 돌고 있는 파일 작업(이름 바꾸기·옮기기·복사·삭제, M8b). 버리면 취소한다.
    fileop: Option<files::FileOpJob>,
    /// 클립보드(시험이 바꿔 끼운다).
    clipboard: Arc<Mutex<Box<dyn ClipboardPort>>>,
    /// 외부 편집기용 압축 풀기·붙여넣은 이미지의 임시 영역(종료·닫기 때 지운다)과 그 뿌리 폴더.
    temp: Arc<Mutex<tailview_core::TempArea>>,
    temp_root: PathBuf,
    /// 임시 폴더 정리를 작업 스레드가 쓰는 중이라 미뤘다.
    temp_cleanup_pending: bool,
    /// 작업 스레드(편집기 준비·저장·붙여넣기 변환)의 결과 채널.
    bg_tx: Sender<files::BgDone>,
    bg_rx: Receiver<files::BgDone>,
    /// 파일 관리 창들의 UI 상태.
    files_ui: files_ui::FilesUi,
    /// 일괄 변환 대화상자(M13b)의 상태와 도는 변환.
    convert: convert_ui::ConvertUi,
    /// 시험 빌드의 기본 휴지통(부르면 센다: 하네스가 끝날 때 0인지 본다).
    #[cfg(test)]
    forbidden_trash: Arc<system::ForbiddenTrash>,
    /// 방금 실행한 복사 명령의 종류(성공 알림 문구를 가른다).
    clip_kind: Option<ClipKind>,
    /// 폴더 대화상자(보관함 칸, 보내던 중이면 true)·저장 대화상자(제안 이름)·편집기 고르기 요청.
    pending_pick: Option<(usize, bool)>,
    pending_save: Option<String>,
    pending_editor_pick: bool,
    /// 마지막으로 본 `Viewer::list_revision`.
    seen_list_rev: u64,
    /// 슬라이드쇼 설정 중 마지막으로 설정(`settings.slideshow`)에 옮긴 값(명령줄이 덮은 값은 바꿀 때까지 저장하지 않는다).
    show_seen: tailview_core::slideshow::SlideshowSettings,
    /// 키오스크 실행 상태(종료 키·재시도 시계). 키오스크인지는 코어 `Viewer::kiosk_active`가 유일한 진실이다.
    kiosk: show::KioskState,
    /// 재생 중 화면 보호기를 막는 함수(제품 경로만 꽂는다)와 막고 있는 동안의 값.
    pub keep_awake_start: Option<KeepAwakeStarter>,
    keep_awake: Option<tailview_core::convert::KeepAwake>,
    /// 시험의 슬라이드쇼 시계는 만든 때(`show_base`)에서 시험이 흘린 만큼(`skew`)만 간다: 실제 시간이 새어 들지 않아 부하에도 결정적이다.
    #[cfg(test)]
    show_base: Instant,
    #[cfg(test)]
    skew: Duration,
    /// `--ui`: 이미지가 뜨면 한 번 열 창(스크린샷용).
    #[cfg(feature = "control")]
    ui_shot: Option<String>,
    /// 파일 관리자·새 창을 시작하는 함수. 기본은 `system::spawn`.
    pub launcher: Launcher,
    /// 마지막으로 창에 요청한 제목.
    title: String,
    /// 삭제 확인 대화가 이전 프레임에 떠 있었는가(처음 뜰 때 초점·닫힌 뒤 초점 복귀).
    dialog_open: bool,
    service: DecodeService,
    keymap: Keymap,
    /// 환경 설정 창(M15).
    prefs: prefs_ui::PrefsUi,
    /// 시작 때 복원한 창 위치를 아직 점검하지 않았다(첫 프레임에 모니터 크기를 알면 한 번 점검). `--pos`·`--size`로 연 실행은 그 값을 저장하지 않는다.
    pos_check: bool,
    /// `--convert`: 이미지가 뜨면 변환 대화상자를 연다.
    pending_convert: bool,
    cli_pos: bool,
    cli_size: bool,
    lang: Lang,
    /// 장치가 허용하는 텍스처 한 변(코어 `demand`에 넘긴다).
    max_side: u32,
    /// 텍스처 슬롯 풀: 한 장 보기 = 슬롯 0, 두 쪽 보기 = 0·1, 웹툰 = 보이는 장 수만큼(렌더러의 같은 번호 슬롯과 짝).
    slots: [pages::TexSlot; SLOT_COUNT],
    /// 이미지 번호 발급기(슬롯 사이에서 유일하게).
    next_gen: u64,
    /// 렌더 스레드가 텍스처 업로드 실패를 알리는 칸.
    upload_failure: UploadFailure,
    /// 웹툰의 머리만 읽는 크기 조회 스레드(먼 장의 높이를 미리 안다).
    probe: SizeProbe,
    /// 해석 스레드가 끝나면 UI를 깨운다.
    wake: Waker,
    /// 진행 중인 경로 해석(더 새 요청이 오면 이전 것은 취소하고 버린다: 동시에 하나만 돈다).
    resolving: Option<Resolving>,
    resolver: Resolver,
    pending_dialog: bool,
    quit_requested: bool,
    /// 지금까지 열기 대화상자를 요청한 횟수(시험용 관찰값).
    dialog_requests: u32,
    /// `false`면 파일 대화상자를 띄우지 않는다(헤드리스 시험).
    pub dialogs: bool,
    focus_requested: bool,
    /// 시작 때 정하지 못한 표시 언어를 OS 조회가 끝나면 받는 채널(UI 스레드는 기다리지 않는다).
    os_lang: Option<Receiver<Lang>>,
    /// 사용자 설정과 그 저장 폴더(없으면 저장하지 않는다). 바뀐 지 `SAVE_DELAY`가 지나면 저장하고 종료 때도 저장한다.
    settings: Settings,
    settings_dir: Option<PathBuf>,
    settings_dirty: Option<Instant>,
    /// 설정이 바뀐 뒤 저장까지 기다리는 시간(시험이 줄인다).
    pub save_delay: Duration,
    /// 지금까지 설정 파일을 쓴 횟수(시험용 관찰값).
    settings_saves: u32,
    /// 저장을 시도한 횟수(성공·실패, 시험용), 연속 실패 횟수(재시도 간격 늘리기), 마지막으로 저장하거나 읽은 설정
    /// (저장 직전에 파일을 다시 읽어 남이 바꾼 필드만 합치는 기준).
    settings_attempts: u32,
    settings_failures: u32,
    settings_base: Settings,
    window_size: Option<(u32, u32)>,
    /// 도움말 목록의 마지막 세로 스크롤 위치(시험용 관찰값).
    help_scroll: f32,
    /// 모니터 프로파일 파일을 마지막으로 확인한 결과(창에서 고를 때만 읽는다. 없으면 아직 확인 안 함).
    display_profile_ok: Option<bool>,
    /// 사진 정보 창(`meta.rs`)의 UI 상태: 검색어, 복사 알림 시각, 내장 썸네일 텍스처, 시작 때 열 탭(스크린샷), 지난 프레임에 열려 있었는가.
    meta: meta::MetaPanel,
    /// 마지막으로 egui에 적용한 다크 모드(옵션이 바뀌면 다시 적용한다).
    applied_dark: bool,
    #[cfg(feature = "control")]
    control: Option<control_glue::Control>,
    #[cfg(feature = "control")]
    bench: Option<bench::Bench>,
    /// `--picker`: 폴더 목록이 갖춰지면 파일 선택창을 한 번 연다(스크린샷).
    #[cfg(feature = "control")]
    open_picker: bool,
    /// 벤치 `--no-prefetch`: 이웃 미리 디코드를 끈다.
    #[cfg(feature = "control")]
    no_prefetch: bool,
    /// 마지막으로 끝난 벤치의 보고(시험이 읽는다. 실행 파일은 stdout에도 낸다).
    #[cfg(feature = "control")]
    bench_report: Option<serde_json::Value>,
}

impl ViewerApp {
    /// 앱을 만들고 명령줄이 가리킨 것을 연다. `max_side`는 GPU 텍스처 한 변 한도.
    pub fn new(ctx: &egui::Context, lang: Lang, max_side: u32, args: Args, start: Instant) -> Self {
        Self::with_settings(ctx, lang, max_side, args, start, Settings::default(), None)
    }

    /// 설정(캐시·상한·확대 방식·정렬·배경)을 반영해 앱을 만든다. `settings_dir`가 있으면 거기에 저장한다.
    pub fn with_settings(
        ctx: &egui::Context,
        lang: Lang,
        max_side: u32,
        args: Args,
        start: Instant,
        settings: Settings,
        settings_dir: Option<PathBuf>,
    ) -> Self {
        // 키오스크는 세션 한정: 설정 파일을 쓰지 않는다(저장 폴더 없음 = 설정·북마크·섬네일 디스크 캐시·최근 기록 모두 저장 안 함).
        let show_args = args.show.clone();
        let (cli_pos, cli_size) = (args.pos.is_some(), args.size.is_some());
        let pending_convert = args.convert;
        let pos_check = cli_pos || (settings.remember_window && settings.window_pos.is_some());
        let settings_dir = if show_args.kiosk { None } else { settings_dir };
        let wake_ctx = ctx.clone();
        let waker: Waker = Arc::new(move || wake_ctx.request_repaint());
        // 서비스와 뷰어(캐시·GPU 바이트)가 같은 예산을 쓴다.
        let budget = MemoryBudget::with_cache_limit(settings.cache_bytes);
        let color = color_policy(&settings);
        let service = DecodeService::new(
            ServiceConfig {
                limits: settings.limits(),
                color: color.clone(),
                ..ServiceConfig::default()
            },
            Arc::clone(&budget),
            Arc::clone(&waker),
        );
        let mut viewer = Viewer::with_budget(Arc::clone(&budget));
        // 시험 빌드는 진짜 휴지통을 쓰지 않는다: 시험이 `set_trasher`로 가짜를 꽂아야 하고, 안 꽂고 부르면 하네스가 시험을 실패시킨다.
        #[cfg(not(test))]
        let trash: Arc<dyn Trasher> = Arc::new(system::SystemTrash::new());
        #[cfg(test)]
        let forbidden_trash = Arc::new(system::ForbiddenTrash::default());
        #[cfg(test)]
        let trash: Arc<dyn Trasher> = forbidden_trash.clone();
        viewer.set_trasher(Arc::clone(&trash));
        viewer.set_meta_service(Arc::new(MetaService::new(
            settings.limits(),
            Arc::clone(&waker),
        )));
        viewer.set_default_zoom(settings.zoom);
        viewer.set_sort(settings.sort);
        // "폴더 이동 시 정렬 유지"를 끈 경우 다음 폴더가 이 정렬로 열린다(시작 때의 설정 값; 이후 손으로 고른 정렬이 아니다).
        viewer.set_default_sort(settings.sort);
        let mut options = settings.view_options();
        if show_args.kiosk {
            // 컨트롤 바·섬네일 띠·스크롤바·요약 없음, 웹툰·두 쪽 보기 없음(슬라이드쇼를 못 돌린다), 새 파일이 생기면 반영(폴더 감시).
            options.zoom_controls = false;
            options.thumb_strip = false;
            options.scrollbars = false;
            options.meta_summary = false;
            options.webtoon = false;
            options.spread = false;
            options.watch_folder = true;
            viewer.set_kiosk(true);
        }
        viewer.set_options(options);
        let show_settings = show_args.apply(settings.slideshow);
        viewer.set_slideshow_settings(show_settings);
        if show_args.autostart() {
            viewer.slideshow_arm();
        }
        viewer.set_file_settings(settings.files.clone());
        viewer.set_limits(settings.limits());
        // 복사·저장이 `Display` 모드의 모니터 색공간 픽셀을 sRGB로 되돌리게 한다(D-197).
        viewer.set_color_policy(color.clone());
        if let Some(dir) = &settings_dir {
            let (bookmarks, damaged) = tailview_core::bookmark::load(dir);
            viewer.set_bookmarks(bookmarks);
            if damaged {
                viewer.set_notice(Notice::BookmarksDamaged);
            }
        }
        let (bg_tx, bg_rx) = mpsc::channel();
        let temp_root = std::env::temp_dir();
        let applied_dark = settings.dark_mode;
        ctx.set_visuals(visuals_for(applied_dark));
        let mut app = Self {
            viewer,
            ctx: ctx.clone(),
            budget,
            scan: None,
            sibling: None,
            watch: watch::Watch::default(),
            rescan: None,
            watch_config: tailview_core::WatchConfig::default(),
            rescan_min_gap: Duration::from_secs(2),
            scan_hook: None,
            thumbs: thumbs::ThumbUi::new(
                settings_dir.as_ref().map(|d| d.join("thumbs")),
                settings.view.thumb_disk_cache,
                settings.limits(),
                color,
            ),
            dropping: None,
            fileop: None,
            clipboard: Arc::new(Mutex::new(Box::new(SystemClipboard))),
            temp: Arc::new(Mutex::new(tailview_core::TempArea::new(temp_root.clone()))),
            temp_root,
            temp_cleanup_pending: false,
            bg_tx,
            bg_rx,
            files_ui: files_ui::FilesUi::default(),
            convert: convert_ui::ConvertUi::new(trash),
            #[cfg(test)]
            forbidden_trash,
            clip_kind: None,
            pending_pick: None,
            pending_save: None,
            pending_editor_pick: false,
            seen_list_rev: 0,
            show_seen: show_settings,
            kiosk: show::KioskState::default(),
            keep_awake_start: None,
            keep_awake: None,
            #[cfg(test)]
            show_base: Instant::now(),
            #[cfg(test)]
            skew: Duration::ZERO,
            #[cfg(feature = "control")]
            ui_shot: None,
            launcher: Arc::new(system::spawn),
            title: crate::window_title(lang),
            dialog_open: false,
            service,
            keymap: settings.keys.keymap(),
            prefs: prefs_ui::PrefsUi::default(),
            pos_check,
            pending_convert,
            cli_pos,
            cli_size,
            lang,
            max_side,
            slots: pages::new_slots(),
            next_gen: 0,
            upload_failure: UploadFailure::default(),
            probe: SizeProbe::new(settings.limits(), Arc::clone(&waker)),
            wake: waker,
            resolving: None,
            resolver: resolve_target,
            pending_dialog: false,
            quit_requested: false,
            dialog_requests: 0,
            dialogs: true,
            focus_requested: false,
            os_lang: None,
            settings_base: settings.clone(),
            settings,
            settings_dir,
            settings_dirty: None,
            save_delay: SAVE_DELAY,
            settings_saves: 0,
            settings_attempts: 0,
            settings_failures: 0,
            window_size: None,
            help_scroll: 0.0,
            display_profile_ok: None,
            meta: meta::MetaPanel::default(),
            applied_dark,
            #[cfg(feature = "control")]
            control: None,
            #[cfg(feature = "control")]
            bench: None,
            #[cfg(feature = "control")]
            open_picker: false,
            #[cfg(feature = "control")]
            no_prefetch: false,
            #[cfg(feature = "control")]
            bench_report: None,
        };
        #[cfg(feature = "control")]
        let initial = app.setup_control(ctx, &args, start);
        #[cfg(not(feature = "control"))]
        let initial = {
            let _ = start;
            args.open
        };
        #[cfg(feature = "control")]
        {
            app.meta.pending_tab = args.meta_tab;
            app.open_picker = args.picker;
            app.ui_shot = args.ui_shot.clone();
        }
        if show_args.kiosk {
            // 창이 뜨면 전체 화면·테두리 없음(앱이 스스로 하는 일이라 허용 목록을 거치지 않는다). 커서는 항상 숨긴다.
            let effects = app.viewer.execute_trusted(Command::ToggleFullscreen);
            app.apply(effects);
            app.apply(vec![tailview_core::Effect::SetDecorations(false)]);
            app.kiosk.root.clone_from(&initial);
        }
        // 앱이 스스로 하는 처음 열기: 키오스크 허용 목록을 거치지 않는다.
        if let Some(path) = initial {
            app.open_path_trusted(path);
        }
        app
    }

    /// 휴지통 구현을 바꿔 꽂는다(시험용. 앱은 `SystemTrash`로 시작한다).
    pub fn set_trasher(&mut self, trasher: Arc<dyn Trasher>) {
        self.convert.set_trasher(Arc::clone(&trasher));
        self.viewer.set_trasher(trasher);
    }

    /// 클립보드를 바꿔 꽂는다(시험용. 앱은 OS 클립보드로 시작한다).
    pub fn set_clipboard(&mut self, clipboard: Box<dyn ClipboardPort>) {
        self.clipboard = Arc::new(Mutex::new(clipboard));
    }

    /// 메모리 예산(캐시·진행 중 디코드·GPU 텍스처 바이트).
    pub fn budget(&self) -> &Arc<MemoryBudget> {
        &self.budget
    }

    /// 표시 언어가 OS 조회로 나중에 정해질 때 그 채널을 붙인다. 오면 문구와 창 제목을 바꾼다.
    pub fn follow_os_lang(&mut self, rx: Receiver<Lang>) {
        self.os_lang = Some(rx);
    }

    fn poll_lang(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.os_lang else { return };
        match rx.try_recv() {
            Ok(lang) => {
                self.os_lang = None;
                self.lang = lang;
            }
            // 이벤트가 없어도 곧 다시 확인한다.
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(50)),
            Err(TryRecvError::Disconnected) => self.os_lang = None,
        }
    }

    /// 보기 상태 기계(읽기 전용).
    pub fn viewer(&self) -> &Viewer {
        &self.viewer
    }

    /// 지금 일하는 중인가(경로 해석 또는 디코드). "여는 중" 표시·제어 채널 `loading`이 쓴다.
    pub fn is_busy(&self) -> bool {
        self.resolving.is_some() || self.viewer.is_loading()
    }

    /// 파일 또는 폴더를 연다. 폴더면 첫 이미지 하나(코어 `find_first_image`).
    /// 거부 경로(UNC·장치)는 파일 시스템을 만지기 전에 첫 줄에서 막고, 나머지 판별은 해석 스레드가 한다.
    pub fn open_path(&mut self, path: PathBuf) {
        // 사용자 쪽 입구(열기 대화상자·최근 폴더·끌어 놓기·제어 채널)다: 키오스크의 허용 목록(`Command::Open`은 막힘)이 여기서도 막는다.
        if !self.viewer.kiosk_allows(&Command::Open(path.clone())) {
            return;
        }
        self.open_path_trusted(path);
    }

    /// `open_path`에서 키오스크 검사만 뺀 것: 앱이 스스로 여는 것(시작 때 명령줄 경로·키오스크의 빈 폴더 재시도)만 쓴다.
    pub(super) fn open_path_trusted(&mut self, path: PathBuf) {
        if is_rejected_path(&path) {
            let error = ViewerError::new(ErrorKind::BadPath, "path not allowed");
            return self.fail_open(path, error);
        }
        // 새 요청이 오면 이전 해석은 취소한다(압축 열기가 10초·최대 2 GiB를 계속 쓰지 않게).
        if let Some(old) = self.resolving.take() {
            old.cancel.cancel();
        }
        let (tx, rx) = mpsc::channel();
        let wake = Arc::clone(&self.wake);
        let requested = path.clone();
        // 경로 조회만 하고(파일 시스템은 만지지 않는다) 해석 스레드가 그 파일이 아직 있는지 본다.
        let remembered = self.settings.last_seen_in(&path).map(str::to_owned);
        let names = self.viewer.options().name_encoding;
        let cancel = CancelToken::default();
        let (token, resolver) = (cancel.clone(), self.resolver);
        let spawned = std::thread::Builder::new()
            .name("tailview-resolve".into())
            .spawn(move || {
                // 의존 크레이트(zip·7z·tar·디코더)의 패닉은 이 열기만 실패시키고 사용자에게 알린다.
                let resolved = catch_unwind(AssertUnwindSafe(|| {
                    resolver(&requested, remembered.as_deref(), names, &token)
                }))
                .unwrap_or_else(|_| Err(ViewerError::new(ErrorKind::Internal, "open task failed")));
                let _ = tx.send((requested, resolved));
                wake();
            });
        match spawned {
            Ok(_) => self.resolving = Some(Resolving { path, rx, cancel }),
            // 스레드를 못 만들면 파일로 보고 그대로 연다(디코드 워커가 오류를 낸다).
            Err(_) => self.run_trusted(Command::Open(path)),
        }
    }

    /// 끝난 경로 해석을 반영한다.
    fn poll_resolved(&mut self) {
        let Some(job) = &self.resolving else { return };
        let (path, target) = match job.rx.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return,
            // 결과 없이 스레드가 끝났다: 조용히 넘기지 않고 이유를 보인다.
            Err(TryRecvError::Disconnected) => (
                job.path.clone(),
                Err(ViewerError::new(ErrorKind::Internal, "open task ended")),
            ),
        };
        self.resolving = None;
        match target {
            Ok(Target::File(file)) => self.run_trusted(Command::Open(file)),
            // 압축은 놓은 묶음처럼 새 목록으로 연다: 정렬된 첫 이미지가 뜬다.
            Ok(Target::Archive(archive)) => {
                let skipped = archive.skipped_total();
                self.run_trusted(Command::Drop {
                    entries: archive.into_entries(),
                    append: false,
                });
                // 뺀 항목이 있으면 열 때 한 번 알린다(목록이 잘렸다는 알림이 이미 있으면 그것을 남긴다).
                if skipped > 0 && self.viewer.notice().is_none() {
                    self.viewer.set_notice(Notice::ArchiveSkipped(skipped));
                }
            }
            Err(e) => self.fail_open(path, e),
        }
    }

    /// 열기 전에 실패한 경우(예: 이미지 없는 폴더): 배너만 띄우고 낡은 디코드는 취소한다.
    fn fail_open(&mut self, path: PathBuf, error: ViewerError) {
        if let Some(old) = self.resolving.take() {
            old.cancel.cancel();
        }
        let _ = self.viewer.execute_trusted(Command::Open(path.clone()));
        self.viewer.on_failed(&SourceId::File { path }, error);
        self.service.set_demand(Demand::default());
    }

    /// 명령을 실행하고 UI·OS가 할 일을 처리한다. 키·메뉴·제어 채널·끌어 놓기가 모두 이 길이라 키오스크의 허용 목록이 여기서도 먼저
    /// 막는다(막힌 명령은 부수 효과 — 스캔 취소 같은 것 — 도 없다).
    pub fn run(&mut self, command: Command) {
        if !self.viewer.kiosk_allows(&command) {
            return;
        }
        self.run_checked(command, false);
    }

    /// 앱이 스스로 하는 일(경로 해석이 끝나 열기, 처음 열기)을 위한 실행: 키오스크 허용 목록을 거치지 않는다. 사용자 입력에서는 부르지 않는다.
    fn run_trusted(&mut self, command: Command) {
        self.run_checked(command, true);
    }

    fn run_checked(&mut self, command: Command, trusted: bool) {
        // 변환이 도는 중의 닫기는 닫지 않고 취소 확인을 묻는다(M13b).
        if matches!(command, Command::ConvertClose) && self.convert_close_gate() {
            return;
        }
        // 새 목록(놓기)·닫기가 오면 낡은 폴더 스캔은 쓸모없다.
        if matches!(
            command,
            Command::Close | Command::Drop { append: false, .. }
        ) {
            self.scan = None;
            self.rescan = None;
        }
        // 다른 것을 열거나 닫으면 낡은 형제 찾기는 쓸모없다(끝나서 엉뚱한 폴더를 열면 안 된다).
        if matches!(
            command,
            Command::Open(_) | Command::Close | Command::Drop { append: false, .. }
        ) {
            self.sibling = None;
        }
        // 새 목록이면 지난 목록의 크기 조회 기억은 쓸모없다.
        if matches!(
            command,
            Command::Open(_) | Command::Close | Command::Drop { append: false, .. }
        ) {
            self.probe.reset();
        }
        // 복사 명령의 종류(실제 복사는 효과에서 일어나고, 성공 알림 문구는 종류가 가른다).
        self.clip_kind = match &command {
            Command::CopyImage => Some(ClipKind::Image),
            Command::CopyVisible => Some(ClipKind::Visible),
            Command::CopyPath => Some(ClipKind::Path),
            Command::CopyFile => Some(ClipKind::File),
            _ => None,
        };
        let closing = matches!(command, Command::Close);
        let convert_opening = matches!(command, Command::ConvertOpen);
        let convert_closing = matches!(command, Command::ConvertClose);
        let was_convert_open = self.viewer.convert_open();
        let effects = if trusted {
            self.viewer.execute_trusted(command)
        } else {
            self.viewer.execute(command)
        };
        self.apply(effects);
        if convert_opening && !was_convert_open && self.viewer.convert_open() {
            self.convert_on_open();
        }
        if convert_closing && was_convert_open && !self.viewer.convert_open() {
            self.convert_on_close();
        }
        if closing {
            self.cleanup_temp(false);
        }
    }

    /// 디코드 서비스에 지금 원하는 것을 한 번의 호출로 알린다. 열기마다 `Demand`의 세대 번호가 올라가므로
    /// 같은 파일을 다시 열어도 서비스가 새로 디코드한다(비웠다 다시 넣는 두 번 호출이 필요 없다).
    fn sync_demand(&mut self) {
        let demand = self.viewer.demand(self.screen_side_now());
        #[cfg(feature = "control")]
        let demand = self.without_prefetch_if_benching(demand);
        self.service.set_demand(demand);
    }

    /// 지금 창 크기에 맞춘 축소본 한 변(장치 한도·상한·바닥은 `screen_side_for_view`).
    fn screen_side_now(&self) -> u32 {
        let rect = self.ctx.content_rect();
        let physical = rect.width().max(rect.height()) * self.ctx.pixels_per_point();
        screen_side_for_view(self.max_side, physical)
    }

    /// 끝난 디코드를 뷰어에 넘긴다.
    fn poll_decoded(&mut self) {
        for outcome in self.service.poll() {
            self.viewer.on_outcome(outcome);
        }
    }

    /// 렌더 스레드가 알린 업로드 실패를 오류 배너로 바꾼다(실패한 이미지 번호의 슬롯이 보여 주던 장). 이미지는
    /// 내려가므로 같은 이미지를 다시 올리지 않는다. 짝 쪽(두 쪽 보기의 슬롯 1)의 실패는 코어가 배너 없이 리드만 보이게 한다.
    fn poll_upload_failure(&mut self) {
        for (id, why) in take_failure(&self.upload_failure) {
            let source = self
                .slots
                .iter()
                .find(|s| s.image_gen == id)
                .and_then(|s| s.source.clone());
            if let Some(source) = source {
                self.viewer.on_failed(&source, why.to_viewer_error());
            }
        }
    }

    /// 한 프레임을 그린다. 창(eframe)과 헤드리스 테스트가 함께 쓴다.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        #[cfg(feature = "control")]
        let started = Instant::now();
        self.begin_frame(&ctx);
        self.banners(ui);
        self.fileop_banner(ui);
        self.thumb_panel(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(self.background_color()))
            .show(ui, |ui| self.canvas(ui));
        self.overlays(&ctx);
        self.end_frame(&ctx);
        self.schedule_show_repaint(&ctx);
        #[cfg(feature = "control")]
        {
            let took = started.elapsed();
            self.note_draw_time(took);
            self.note_thumb_draw_time(took);
        }
    }

    /// 프레임 앞부분: 끝난 일(디코드·해석·스캔·제어 채널)을 반영하고, 재생·웹툰 시계를 진행하고, 놓은 파일을 받는다.
    fn begin_frame(&mut self, ctx: &egui::Context) {
        // 지난 프레임에 올린 새 텍스처가 장치에 있다: 옛 텍스처 몫을 이제 놓는다.
        self.slots
            .iter_mut()
            .for_each(pages::TexSlot::release_previous);
        // 애니메이션 재생을 진행하고 다음 프레임 시각에 다시 그리게 예약한다.
        let now = Instant::now();
        self.viewer.tick_animation(now);
        if let Some(due) = self.viewer.animation_due() {
            ctx.request_repaint_after(due.saturating_duration_since(now));
        }
        #[cfg(feature = "control")]
        self.poll_control(ctx);
        self.poll_lang(ctx);
        self.poll_upload_failure();
        self.poll_resolved();
        self.poll_decoded();
        self.drive_webtoon(ctx, now);
        // 배율이 100%를 넘나들면 원본 크기(Full) 요구가 달라진다.
        if self.viewer.take_demand_dirty() {
            self.sync_demand();
        }
        self.poll_scan();
        self.drive_watch();
        self.poll_rescan();
        self.poll_sibling();
        self.poll_drop();
        self.poll_fileop();
        self.poll_bg();
        self.poll_convert(ctx);
        self.drive_show(ctx, self.show_now());
        self.retry_temp_cleanup();
        self.sync_list_revision();
        self.meta_begin_frame();
        #[cfg(feature = "control")]
        if self.open_picker
            && self.scan.is_none()
            && self.resolving.is_none()
            && self.viewer.list().len() > 1
        {
            self.open_picker = false;
            self.run(Command::TogglePicker);
        }
        #[cfg(feature = "control")]
        if self.ui_shot.is_some() && !self.is_busy() && self.viewer.image().is_some() {
            let shot = self.ui_shot.take();
            if let Some(name) = shot.as_deref().filter(|n| n.starts_with("prefs")) {
                self.prefs_shot(name);
            }
            let command = match shot.as_deref() {
                Some("rename") => Some(Command::Rename),
                Some("delete") => Some(Command::DeletePermanent),
                Some("bookmarks") => Some(Command::BookmarksToggle),
                Some("settings") => Some(Command::FileSettingsToggle),
                Some("convert") => Some(Command::ConvertOpen),
                Some("adjust") => Some(Command::AdjustWindowToggle),
                Some("error") => Some(Command::LibrarySend(0)),
                _ => None,
            };
            if let Some(command) = command {
                self.run(command);
            }
        }
        let (dropped, shift) = ctx.input(|i| {
            let paths: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect();
            (paths, i.modifiers.shift)
        });
        if !dropped.is_empty() {
            // 일괄 변환 대화상자가 떠 있으면 놓은 파일은 변환 입력에 더한다(열지 않는다).
            if self.viewer.convert_open() {
                self.convert_add_dropped(dropped);
            } else {
                self.handle_drop(dropped, shift);
            }
        }
        #[cfg(feature = "control")]
        self.bench_tick(ctx);
    }

    /// 오류·알림 배너.
    fn banners(&mut self, ui: &mut egui::Ui) {
        // 키오스크는 오류·알림 배너를 띄우지 않는다(오류 대화상자로 멈추지 않고 건너뛰거나 기다린다).
        if self.is_kiosk() {
            return;
        }
        let lang = self.lang;
        if let Some(error) = self.viewer.error().cloned() {
            let message = error.message(lang);
            let red = Color32::from_rgb(120, 28, 28);
            if self.banner(ui, "tailview_error", red, &message, Some(&error.detail)) {
                self.run(Command::DismissError);
            }
        }
        if let Some(notice) = self.viewer.notice().cloned() {
            let amber = Color32::from_rgb(110, 80, 20);
            if self.banner(ui, "tailview_notice", amber, &notice.message(lang), None) {
                self.run(Command::DismissError);
            }
        }
    }

    /// 캔버스 위에 얹는 것들: 삭제 확인(모달)·줌 컨트롤·도움말·창 제목·설정 저장.
    fn overlays(&mut self, ctx: &egui::Context) {
        // 삭제 확인(모달). 닫히면 키보드 초점을 캔버스로 돌려준다.
        if let Some(confirm) = self.viewer.pending_delete().cloned() {
            self.delete_dialog(ctx, &confirm);
        } else if std::mem::take(&mut self.dialog_open) {
            self.focus_requested = false;
        }
        self.zoom_controls(ctx);
        self.help_overlay(ctx);
        self.prefs_overlay(ctx);
        self.adjust_window(ctx);
        self.meta_overlay(ctx);
        self.files_overlays(ctx);
        self.convert_overlay(ctx);
        self.sync_window(ctx);
        self.note_settings(ctx);
    }

    /// 프레임 뒷부분: 캔버스의 입력이 바꾼 요구를 서비스에 알리고, 열기 대화상자·종료 요청을 처리한다.
    fn end_frame(&mut self, ctx: &egui::Context) {
        if self.viewer.take_demand_dirty() {
            self.sync_demand();
        }
        if std::mem::take(&mut self.pending_dialog) {
            self.dialog_requests += 1;
            if let Some(path) = self.dialogs.then(|| self.pick_file()).flatten() {
                self.open_path(path);
            }
        }
        self.run_file_dialogs();
        self.run_prefs_dialogs();
        if self.pending_convert && self.viewer.image().is_some() {
            self.pending_convert = false;
            self.run(Command::ConvertOpen);
        }
        if std::mem::take(&mut self.quit_requested) {
            self.kiosk.exiting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.is_kiosk()
            && !self.kiosk.exiting
            && ctx.input(|i| i.viewport().close_requested())
        {
            // 키오스크: 창 닫기 요청(Alt+F4 등)은 종료 키(Ctrl+Shift+Q·Alt+Shift+Q·Esc 길게)가 아니면 무시한다.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    fn pick_file(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter(text(self.lang, MsgKey::FilterImages), IMAGE_EXTENSIONS)
            .add_filter(text(self.lang, MsgKey::FilterArchives), ARCHIVE_EXTENSIONS)
            .pick_file()
    }

    /// 창 제목(현재 파일 이름)과 전체 화면의 커서 숨김을 맞춘다.
    fn sync_window(&mut self, ctx: &egui::Context) {
        let details = self.viewer.title_info().map(|(w, h, len)| {
            let (w, h) = (w.to_string(), h.to_string());
            match len {
                Some(n) => tr(
                    self.lang,
                    MsgKey::TitleInfo,
                    &[
                        ("width", &w),
                        ("height", &h),
                        ("size", &dialog::format_size(n)),
                    ],
                ),
                None => tr(
                    self.lang,
                    MsgKey::TitleInfoNoSize,
                    &[("width", &w), ("height", &h)],
                ),
            }
        });
        let title = crate::window_title_with(
            self.lang,
            self.viewer.display_name().as_deref(),
            details.as_deref(),
        );
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        let now = Instant::now();
        let moved = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO
                || i.pointer.any_pressed()
                || i.smooth_scroll_delta != egui::Vec2::ZERO
        });
        // 키오스크는 커서를 늘 숨긴다(전시 화면에 남은 마우스 포인터가 없게).
        if self.viewer.update_cursor(now, moved) || self.is_kiosk() {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        if let Some(wait) = self.viewer.time_until_cursor_hide(now) {
            ctx.request_repaint_after(wait);
        }
    }
}

impl eframe::App for ViewerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self) {
        self.convert_shutdown();
        self.save_settings_now();
        self.cleanup_temp(true);
    }
}

/// 다크 모드 여부에 맞는 egui 테마.
fn visuals_for(dark: bool) -> egui::Visuals {
    if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    }
}

/// 장치 텍스처 한도에서 쓸 수 있는 축소본 한 변의 최댓값(한도를 넘지 않고 `SCREEN_SIDE_CAP` 이하).
pub fn screen_side(device_limit: u32) -> u32 {
    device_limit.clamp(1, SCREEN_SIDE_CAP)
}

/// 코어 `demand`에 넘길 축소본 한 변: `min(장치 한도, 6144, max(2048, 뷰포트 물리 픽셀 긴 변 × 1.5))`.
/// 화면보다 크게 디코드해 봐야 GPU·캐시·스테이징 메모리만 3~4배 늘어난다(24 MP: 96 → 39 MiB). 100% 보기용 원본
/// 해상도는 M3 `TileGrid`/`Level::Full`이 맡는다. 뷰포트 값이 이상하면(NaN·무한·음수) 바닥을 쓴다.
pub fn screen_side_for_view(device_limit: u32, viewport_physical_long_side: f32) -> u32 {
    let wanted = viewport_physical_long_side * SCREEN_SIDE_MARGIN;
    let wanted = if wanted.is_finite() && wanted > 0.0 {
        (wanted.ceil() as u32).max(SCREEN_SIDE_FLOOR)
    } else {
        SCREEN_SIDE_FLOOR
    };
    screen_side(device_limit).min(wanted)
}

/// 실제 실행의 썸네일 디스크 캐시 폴더. 저장이 허용된 실행(`persist`: 설정 폴더가 있다)에서만 쓰고, 캐시 위치(로밍·백업이
/// 아닌 곳, `tailview_core::thumbs_dir_for`)에 둔다. 시험은 이 함수를 거치지 않아 사용자 캐시를 건드리지 않는다.
pub(crate) fn thumb_cache_dir(
    persist: bool,
    env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if persist {
        tailview_core::thumbs_dir_for(tailview_core::Os::current(), env)
    } else {
        None
    }
}

/// 창이 만들어진 뒤(GPU 준비 완료) 앱을 만든다. GPU 렌더러가 없으면 오류.
pub fn from_creation(
    cc: &eframe::CreationContext<'_>,
    lang: Lang,
    os_lang: Option<Receiver<Lang>>,
    args: Args,
    start: Instant,
    settings: Settings,
    settings_dir: Option<PathBuf>,
) -> Result<ViewerApp, String> {
    // 키오스크는 설정 파일을 쓰지 않으므로 썸네일 디스크 캐시 같은 저장도 하지 않는다.
    let settings_dir = settings_dir.filter(|_| !args.show.kiosk);
    let state = cc
        .wgpu_render_state
        .as_ref()
        .ok_or_else(|| "wgpu renderer is not available".to_owned())?;
    renderer::install(state);
    // 장치 텍스처 한도는 더 이상 축소본 크기를 묶지 않는다(타일로 올린다).
    let max_side = screen_side(u32::MAX);
    let persist = settings_dir.is_some();
    // 확장자 규칙은 프로세스 전역이다: 제품 경로(창을 만들 때)에서만 설정을 따라 켠다.
    tailview_core::set_extension_rules(settings.exts.clone());
    let mut app = ViewerApp::with_settings(
        &cc.egui_ctx,
        lang,
        max_side,
        args,
        start,
        settings,
        settings_dir,
    );
    app.thumbs
        .set_disk_dir(thumb_cache_dir(persist, &|k| std::env::var_os(k)));
    // 제품 경로만 슬라이드쇼 중 화면 보호기를 막는다(`TAILVIEW_KEEP_AWAKE=0`이면 끈다).
    if std::env::var("TAILVIEW_KEEP_AWAKE").as_deref() != Ok("0") {
        app.keep_awake_start = Some(tailview_core::convert::KeepAwake::start_display);
    }
    if let Some(rx) = os_lang {
        app.follow_os_lang(rx);
    }
    Ok(app)
}

#[cfg(test)]
mod tests;

/// 설정에서 디코드 색 정책을 만든다(`Display`일 때만 프로파일 파일을 읽는다. 못 쓰는 파일이면 프로파일 없음 = sRGB로).
fn color_policy(settings: &Settings) -> tailview_core::ColorPolicy {
    let mode = settings.view.color_mode;
    let display = (mode == tailview_core::ColorMode::Display)
        .then_some(settings.display_profile.as_deref())
        .flatten()
        .and_then(tailview_core::color::load_display_profile);
    tailview_core::ColorPolicy { mode, display }
}
