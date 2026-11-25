//! 앱 상태와 프레임 처리. 입력은 코어 `Keymap`/`Command`로만 상태를 바꾸고, 디코드는 코어
//! `DecodeService`가 작업 스레드에서 하며, 이미지는 `ImageRenderer` 페인트 콜백이 그린다.
//! 화면에 보이는 모든 글자는 코어 문구 표(`MsgKey`)에서 온다.

#[cfg(feature = "control")]
mod bench;
mod chrome;
#[cfg(feature = "control")]
mod control_glue;
mod dialog;
mod effects;
mod help;
mod prefs;

use crate::cli::Args;
use crate::input::{chord_from_egui, wheel_factor};
use crate::renderer::{
    self, ClearCallback, ClearSecondCallback, ImageCallback, PaintLog, Source, TILE_SIDE,
    UploadFailure, reserved_tiles, take_failure,
};
use crate::system::{self, LaunchSpec, SystemTrash};
use eframe::egui::{self, Color32};
use eframe::egui_wgpu;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tailview_core::{
    ArchiveCollection, CancelToken, Command, DecodeService, DecodedImage, Demand, ErrorKind,
    Keymap, Lang, Level, MemoryBudget, MsgKey, NameEncoding, Notice, Reservation, ServiceConfig,
    Settings, SourceId, Trasher, Vec2, Viewer, ViewerError, Viewport, Waker, archive_hint,
    find_first_image, is_image_path, is_rejected_path, text, tr,
};

/// 대화상자가 보여 줄 확장자(코어 디코더가 읽는 형식).
const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "gif"];
/// 대화상자가 보여 줄 압축 확장자(M4: 열면 안의 첫 이미지가 뜬다). `gz`·`xz`는 `.tar.gz`·`.tar.xz`용.
const ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "cbz", "7z", "cb7", "tar", "tgz", "txz", "tzst", "zst", "gz", "xz",
];
/// `Level::Screen` 축소본 한 변의 상한. 장치 텍스처 한도에 묶이지 않는다: 큰 이미지는 `TileGrid`가 타일로 올리고
/// (D-40이 D-33의 6144 상한을 대체), 100% 이상 확대는 `Level::Full`이 맡는다. 실제 크기는 창 크기가 정한다
/// (`screen_side_for_view`).
const SCREEN_SIDE_CAP: u32 = 16_384;
/// 축소본 한 변의 바닥(아주 작은 창에서도 이만큼은 연다).
const SCREEN_SIDE_FLOOR: u32 = 2048;
/// 축소본을 창(물리 픽셀 긴 변)보다 이만큼 크게 만든다(창을 키워도 흐려지지 않게 하는 여유).
const SCREEN_SIDE_MARGIN: f32 = 1.5;
/// 키를 누르고 있을 때 반복을 허용하는 명령(나머지는 한 번만).
const REPEATABLE: &[&str] = &[
    "view.zoom_in",
    "view.zoom_out",
    "view.pan_up",
    "view.pan_down",
    "view.pan_left",
    "view.pan_right",
    // 이전·다음 키를 누르고 있으면 계속 넘어간다(정렬·삭제·전체 화면 같은 나머지는 한 번만).
    "nav.next",
    "nav.prev",
    // 스페이스를 길게 누르면 계속 스크롤한다(#C7). 미세 확대도 누르고 있으면 계속.
    "view.page_down",
    "view.page_up",
    "view.zoom_in_fine",
    "view.zoom_out_fine",
];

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

/// 둘째 자리의 텍스처 상태. 이미지 번호는 `SECOND_GEN_BASE`부터 세어 첫째 자리와 겹치지 않는다(업로드 실패 알림이 번호로 가른다).
struct SecondSlot {
    shown: Option<Arc<DecodedImage>>,
    shown_frame: Option<u32>,
    image_gen: u64,
    gpu: Option<Reservation>,
    gpu_prev: Option<Reservation>,
    gpu_bytes: u64,
}

const SECOND_GEN_BASE: u64 = 1 << 62;

impl SecondSlot {
    fn new() -> Self {
        Self {
            shown: None,
            shown_frame: None,
            image_gen: SECOND_GEN_BASE,
            gpu: None,
            gpu_prev: None,
            gpu_bytes: 0,
        }
    }
}

/// 데스크톱 앱 상태.
pub struct ViewerApp {
    viewer: Viewer,
    ctx: egui::Context,
    /// 서비스·뷰어와 같은 메모리 예산(텍스처 바이트 포함).
    budget: Arc<MemoryBudget>,
    /// 지금 올라간 텍스처의 예산 예약(텍스처와 같은 수명).
    gpu: Option<Reservation>,
    /// 방금 바뀐 이전 텍스처의 예약. 새 텍스처 업로드가 끝난 뒤(다음 프레임)에야 놓는다: 업로드 동안
    /// 옛 텍스처·스테이징이 장치에 함께 있으므로 그 몫을 예산에서 미리 빼면 안 된다.
    gpu_prev: Option<Reservation>,
    /// `gpu`가 잡은 바이트(창이 커져 더 필요해졌는지 비교한다).
    gpu_bytes: u64,
    /// 돌고 있는 폴더 스캔(새 스캔이 오면 이전 것은 취소).
    scan: Option<effects::ScanJob>,
    /// 놓은 파일들을 항목으로 만드는 중.
    dropping: Option<effects::DropJob>,
    /// 파일 관리자·새 창을 시작하는 함수. 기본은 `system::spawn`.
    pub launcher: Launcher,
    /// 마지막으로 창에 요청한 제목.
    title: String,
    /// 삭제 확인 대화가 이전 프레임에 떠 있었는가(처음 뜰 때 초점·닫힌 뒤 초점 복귀).
    dialog_open: bool,
    service: DecodeService,
    keymap: Keymap,
    lang: Lang,
    /// 장치가 허용하는 텍스처 한 변(코어 `demand`에 넘긴다).
    max_side: u32,
    /// 두 쪽 보기 둘째 자리(짝 쪽)의 텍스처 상태. 첫째 자리 필드들과 같은 뜻이다(`texture_id_second`가 맞바꿔 쓴다).
    second: SecondSlot,
    /// 렌더러에 마지막으로 준 이미지와 그 세대 번호(같으면 다시 올리지 않는다).
    shown: Option<Arc<DecodedImage>>,
    /// 지금 텍스처에 든 애니메이션 프레임 번호(정지 이미지는 `None`).
    shown_frame: Option<u32>,
    image_gen: u64,
    /// 지금 `image_gen` 이미지를 렌더러에 넘기기로 한 시각(넘김 벤치가 "UI 쪽 준비" 시간을 잰다).
    gen_at: Instant,
    first_paint: Arc<OnceLock<Instant>>,
    /// 마지막으로 그려진 이미지(번호·시각). 넘김 벤치가 읽는다.
    paints: PaintLog,
    /// 렌더 스레드가 텍스처 업로드 실패를 알리는 칸.
    upload_failure: UploadFailure,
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
    /// `texture_id`가 지금 둘째 자리 상태로 일하는 중이다(실패한 쪽을 가린다).
    in_second: bool,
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
    /// 마지막으로 egui에 적용한 다크 모드(옵션이 바뀌면 다시 적용한다).
    applied_dark: bool,
    /// 이번 프레임에 그린 그림의 화면 사각형(캔버스가 끝난 뒤 스크롤바를 얹는다).
    paint_scrollbars_later: Option<egui::Rect>,
    #[cfg(feature = "control")]
    control: Option<control_glue::Control>,
    #[cfg(feature = "control")]
    bench: Option<bench::Bench>,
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
        let wake_ctx = ctx.clone();
        let waker: Waker = Arc::new(move || wake_ctx.request_repaint());
        // 서비스와 뷰어(캐시·GPU 바이트)가 같은 예산을 쓴다.
        let budget = MemoryBudget::with_cache_limit(settings.cache_bytes);
        let service = DecodeService::new(
            ServiceConfig {
                limits: settings.limits(),
                ..ServiceConfig::default()
            },
            Arc::clone(&budget),
            Arc::clone(&waker),
        );
        let mut viewer = Viewer::with_budget(Arc::clone(&budget));
        viewer.set_trasher(Arc::new(SystemTrash::new()));
        viewer.set_default_zoom(settings.zoom);
        viewer.set_sort(settings.sort);
        viewer.set_options(settings.view_options());
        let applied_dark = settings.dark_mode;
        ctx.set_visuals(visuals_for(applied_dark));
        let mut app = Self {
            viewer,
            ctx: ctx.clone(),
            budget,
            gpu: None,
            gpu_prev: None,
            gpu_bytes: 0,
            scan: None,
            dropping: None,
            launcher: Arc::new(system::spawn),
            title: crate::window_title(lang),
            dialog_open: false,
            service,
            keymap: Keymap::default_keymap(),
            lang,
            max_side,
            second: SecondSlot::new(),
            shown: None,
            shown_frame: None,
            image_gen: 0,
            gen_at: Instant::now(),
            first_paint: Arc::new(OnceLock::new()),
            paints: PaintLog::default(),
            upload_failure: UploadFailure::default(),
            wake: waker,
            resolving: None,
            resolver: resolve_target,
            pending_dialog: false,
            quit_requested: false,
            dialog_requests: 0,
            dialogs: true,
            focus_requested: false,
            in_second: false,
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
            applied_dark,
            paint_scrollbars_later: None,
            #[cfg(feature = "control")]
            control: None,
            #[cfg(feature = "control")]
            bench: None,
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
        if let Some(path) = initial {
            app.open_path(path);
        }
        app
    }

    /// 휴지통 구현을 바꿔 꽂는다(시험용. 앱은 `SystemTrash`로 시작한다).
    pub fn set_trasher(&mut self, trasher: Arc<dyn Trasher>) {
        self.viewer.set_trasher(trasher);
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
            Err(_) => self.run(Command::Open(path)),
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
            Ok(Target::File(file)) => self.run(Command::Open(file)),
            // 압축은 놓은 묶음처럼 새 목록으로 연다: 정렬된 첫 이미지가 뜬다.
            Ok(Target::Archive(archive)) => {
                let skipped = archive.skipped_total();
                self.run(Command::Drop {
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
        let _ = self.viewer.execute(Command::Open(path.clone()));
        self.viewer.on_failed(&SourceId::File { path }, error);
        self.service.set_demand(Demand::default());
    }

    /// 명령을 실행하고 UI·OS가 할 일을 처리한다.
    pub fn run(&mut self, command: Command) {
        // 새 목록(놓기)·닫기가 오면 낡은 폴더 스캔은 쓸모없다.
        if matches!(
            command,
            Command::Close | Command::Drop { append: false, .. }
        ) {
            self.scan = None;
        }
        let effects = self.viewer.execute(command);
        self.apply(effects);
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

    /// 렌더 스레드가 알린 업로드 실패를 오류 배너로 바꾼다(지금 보이는 이미지의 것만). 이미지는 내려가므로
    /// 같은 이미지를 다시 올리지 않는다.
    fn poll_upload_failure(&mut self) {
        for (id, why) in take_failure(&self.upload_failure) {
            if id == self.image_gen
                && let Some(source) = self.viewer.source().cloned()
            {
                self.viewer.on_failed(&source, why.to_viewer_error());
            } else if id == self.second.image_gen
                && let Some(source) = self.viewer.partner_source().cloned()
            {
                // 짝 쪽 업로드 실패: 배너 없이 리드만 보인다.
                self.viewer.on_failed(&source, why.to_viewer_error());
            }
        }
    }

    /// 이 이미지의 GPU 예약 바이트: 텍스처 전체, 타일로 올리면 동시에 올라가 있을 칸 수(`reserved_tiles`)만큼.
    fn gpu_bytes_for(&self, image: &DecodedImage) -> u64 {
        let rect = self.ctx.content_rect();
        let ppp = self.ctx.pixels_per_point();
        let tiles = reserved_tiles(
            image.width,
            image.height,
            TILE_SIDE,
            rect.width() * ppp,
            rect.height() * ppp,
        );
        let tile_bytes = (u64::from(TILE_SIDE) + 2).pow(2) * 4;
        image.texture_bytes().min(tile_bytes * tiles as u64)
    }

    /// 이 이미지를 올릴 텍스처의 (번호, 같은 크기 텍스처를 제자리 갱신해도 되는가). 새 이미지면 텍스처 바이트를
    /// `Kind::Gpu`로 예산에 잡고(예약은 텍스처와 같은 수명), 모자라 못 잡으면 열기 실패로 올리고 `None`.
    /// 애니메이션은 프레임이 바뀔 때마다 새 번호를 주되(`frame`) 예약은 이미지 단위로 한 번만 잡는다.
    /// 타일로 올리는 큰 이미지는 올라가 있을 타일 수 상한만큼만 잡는다.
    fn texture_id(&mut self, image: &Arc<DecodedImage>, frame: Option<u32>) -> Option<(u64, bool)> {
        if self.shown.as_ref().is_some_and(|s| Arc::ptr_eq(s, image)) {
            if frame.is_some() && frame != self.shown_frame {
                self.shown_frame = frame;
                self.image_gen += 1;
                return Some((self.image_gen, true));
            }
            // 창이 커져 한꺼번에 보이는 칸이 늘면 예약도 늘린다(못 늘리면 그대로 그린다: 그림이 사라지지는 않는다).
            let want = self.gpu_bytes_for(image);
            if want > self.gpu_bytes
                && let Ok(more) = self.viewer.reserve_gpu(want)
            {
                self.gpu_prev = self.gpu.replace(more);
                self.gpu_bytes = want;
            }
            return Some((self.image_gen, false));
        }
        {
            let bytes = self.gpu_bytes_for(image);
            // 원본 크기(Full)로 바꿀 때는 축소본의 텍스처 몫을 먼저 돌려준다: 100 MP급은 둘을 함께 잡으면 예산을 넘는다.
            // 그 밖에는 새 예약을 먼저 잡은 뒤 이전 것을 놓는다(업로드 중에는 둘 다 장치에 있을 수 있다).
            if image.level == Level::Full {
                self.gpu = None;
                self.gpu_prev = None;
            }
            let reserved = if bytes == 0 {
                Ok(None)
            } else {
                self.viewer.reserve_gpu(bytes).map(Some)
            };
            match reserved {
                Ok(reservation) => {
                    // 옛 예약은 놓지 않고 다음 프레임까지 쥔다(`gpu_prev`).
                    self.gpu_prev = std::mem::replace(&mut self.gpu, reservation);
                }
                // 원본 크기의 텍스처 몫을 못 잡으면 오류가 아니라 축소본으로 돌아간다.
                Err(_) if self.viewer.full_in_use() => {
                    self.viewer.deny_full();
                    return None;
                }
                Err(e) => {
                    let source = if self.in_second {
                        self.viewer.partner_source().cloned()
                    } else {
                        self.viewer.source().cloned()
                    };
                    if let Some(source) = source {
                        self.viewer.on_failed(&source, e);
                    }
                    return None;
                }
            }
            self.gpu_bytes = bytes;
            self.shown = Some(Arc::clone(image));
            self.shown_frame = frame;
            self.image_gen += 1;
            self.gen_at = Instant::now();
        }
        Some((self.image_gen, false))
    }

    /// 둘째 자리(짝 쪽)용 `texture_id`: 둘째 자리 상태를 첫째 자리 필드와 맞바꿔 같은 코드를 쓴다.
    fn texture_id_second(
        &mut self,
        image: &Arc<DecodedImage>,
        frame: Option<u32>,
    ) -> Option<(u64, bool)> {
        self.swap_slots();
        self.in_second = true;
        let id = self.texture_id(image, frame);
        self.in_second = false;
        self.swap_slots();
        id
    }

    fn swap_slots(&mut self) {
        std::mem::swap(&mut self.shown, &mut self.second.shown);
        std::mem::swap(&mut self.shown_frame, &mut self.second.shown_frame);
        std::mem::swap(&mut self.image_gen, &mut self.second.image_gen);
        std::mem::swap(&mut self.gpu, &mut self.second.gpu);
        std::mem::swap(&mut self.gpu_prev, &mut self.second.gpu_prev);
        std::mem::swap(&mut self.gpu_bytes, &mut self.second.gpu_bytes);
    }

    /// 한 프레임을 그린다. 창(eframe)과 헤드리스 테스트가 함께 쓴다.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // 지난 프레임에 올린 새 텍스처가 장치에 있다: 옛 텍스처 몫을 이제 놓는다.
        self.gpu_prev = None;
        self.second.gpu_prev = None;
        // 애니메이션 재생을 진행하고 다음 프레임 시각에 다시 그리게 예약한다.
        let now = Instant::now();
        self.viewer.tick_animation(now);
        if let Some(due) = self.viewer.animation_due() {
            ctx.request_repaint_after(due.saturating_duration_since(now));
        }
        #[cfg(feature = "control")]
        self.poll_control(&ctx);
        self.poll_lang(&ctx);
        self.poll_upload_failure();
        self.poll_resolved();
        self.poll_decoded();
        // 배율이 100%를 넘나들면 원본 크기(Full) 요구가 달라진다.
        if self.viewer.take_demand_dirty() {
            self.sync_demand();
        }
        self.poll_scan();
        self.poll_drop();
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
            self.handle_drop(dropped, shift);
        }
        #[cfg(feature = "control")]
        self.bench_tick(&ctx);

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
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(self.background_color()))
            .show(ui, |ui| self.canvas(ui));

        // 삭제 확인(모달). 닫히면 키보드 초점을 캔버스로 돌려준다.
        if let Some(confirm) = self.viewer.pending_delete().cloned() {
            self.delete_dialog(&ctx, &confirm);
        } else if std::mem::take(&mut self.dialog_open) {
            self.focus_requested = false;
        }
        self.zoom_controls(&ctx);
        self.help_overlay(&ctx);
        self.sync_window(&ctx);
        self.note_settings(&ctx);

        if std::mem::take(&mut self.pending_dialog) {
            self.dialog_requests += 1;
            if let Some(path) = self.dialogs.then(|| self.pick_file()).flatten() {
                self.open_path(path);
            }
        }
        if std::mem::take(&mut self.quit_requested) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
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
        if self.viewer.update_cursor(now, moved) {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        if let Some(wait) = self.viewer.time_until_cursor_hide(now) {
            ctx.request_repaint_after(wait);
        }
    }

    /// 키 눌림을 코어 `Keymap`으로 찾아 명령으로 실행한다.
    fn handle_keys(&mut self, ctx: &egui::Context) {
        let presses: Vec<_> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        repeat,
                        ..
                    } => Some((*key, *modifiers, *repeat)),
                    _ => None,
                })
                .collect()
        });
        for (key, mods, repeat) in presses {
            let Some(chord) = chord_from_egui(key, mods) else {
                continue;
            };
            // 같은 키에 명령이 여럿이면(방향키: 패닝/이전·다음) 지금 켜진 첫 명령이다.
            let Some(def) = self
                .keymap
                .resolve(self.viewer.state().mode, chord, &self.viewer)
            else {
                continue;
            };
            if repeat && !REPEATABLE.contains(&def.id.as_str()) {
                continue;
            }
            // 스페이스를 길게 눌러 스크롤하다 끝에 닿아도 다음 사진으로 줄줄이 넘어가지 않는다(처음 누를 때만).
            if repeat
                && chord.key == tailview_core::Key::Space
                && !matches!(def.id.as_str(), "view.page_down" | "view.page_up")
            {
                continue;
            }
            self.run((def.build)());
        }
    }

    /// 이미지 영역: 입력(끌기·휠·키), 이미지 그리기, 빈 화면·진행 중 표시.
    fn canvas(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let resp = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
        let rect = resp.rect;
        // 화면 낭독기가 그림 영역을 "<파일 이름> 3 / 120 …"(없으면 안내 문구)로 읽게 한다.
        let name = self
            .viewer
            .status_line(self.lang)
            .unwrap_or_else(|| text(self.lang, MsgKey::EmptyHint).to_owned());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name.clone()));
        self.viewer.set_viewport(Viewport {
            size: Vec2::new(rect.width(), rect.height()),
            pixels_per_point: ctx.pixels_per_point(),
        });
        if !self.focus_requested {
            // 키보드 초점 표시가 처음부터 보이게 한다.
            resp.request_focus();
            self.focus_requested = true;
        }

        self.handle_keys(&ctx);
        if resp.dragged() {
            let d = resp.drag_delta();
            self.run(Command::Pan {
                delta: Vec2::new(d.x, d.y),
            });
        }
        if resp.hovered() {
            let (scroll, pinch, hover) = ctx.input(|i| {
                (
                    i.smooth_scroll_delta.y,
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                )
            });
            let speed = f32::from(self.viewer.options().wheel_percent) / 100.0;
            let factor = wheel_factor(scroll * speed) * pinch;
            if let (Some(pos), true) = (hover, (factor - 1.0).abs() > 1e-6) {
                let cursor = Vec2::new(pos.x - rect.min.x, pos.y - rect.min.y);
                self.run(Command::ZoomAt { factor, cursor });
            }
        }

        let painter = ui.painter_at(rect);
        // 한 장 보기는 자리 하나, 두 쪽 보기는 둘(왼쪽부터). 리드는 첫째 렌더러, 짝은 둘째 렌더러가 그린다.
        let placements = self.viewer.layout();
        let lead = self.viewer.source().cloned();
        let mut painted: Option<egui::Rect> = None;
        let mut second_used = false;
        for p in &placements {
            let second = Some(&p.source) != lead.as_ref();
            second_used |= second;
            if let Some(image_rect) = self.paint_page(&ctx, &painter, rect, p, second) {
                painted = Some(painted.map_or(image_rect, |u| u.union(image_rect)));
            }
        }
        if !second_used && self.second.shown.take().is_some() {
            // 짝이 없어졌다(한 장 보기로 돌아옴·짝이 펼침면·쌍이 넘어감): 둘째 자리 텍스처와 예약을 놓는다.
            self.second.shown_frame = None;
            self.second.gpu = None;
            self.second.gpu_prev = None;
            self.second.gpu_bytes = 0;
            painter.add(egui_wgpu::Callback::new_paint_callback(
                rect,
                ClearSecondCallback,
            ));
        }
        if let Some(image_rect) = painted {
            self.paint_scrollbars_later = Some(image_rect);
        } else {
            // 이미지를 닫았거나 못 열었다: CPU 사본을 놓고 GPU 텍스처도 한 번 놓는다.
            if self.viewer.image().is_none() && self.shown.take().is_some() {
                self.shown_frame = None;
                self.gpu = None;
                self.gpu_prev = None;
                painter.add(egui_wgpu::Callback::new_paint_callback(rect, ClearCallback));
            }
            self.empty_state(ui, rect);
        }
        if let Some(image_rect) = self.paint_scrollbars_later.take() {
            self.paint_scrollbars(&painter, rect, image_rect);
        }
        // 전체 화면에서 커서가 숨은 동안에는 상태 줄도 숨겨 사진만 보이게 한다.
        if !(self.viewer.fullscreen().is_active()
            && self.viewer.time_until_cursor_hide(Instant::now()).is_none())
        {
            self.status_overlay(&painter, rect);
        }
        if resp.has_focus() {
            self.paint_focus_ring(&painter, rect);
        }
    }

    /// 한 쪽(`p`)을 그린다: 텍스처를 올리고(`second`면 둘째 렌더러) 그리기 콜백을 낸다. 그린 화면 사각형을 돌려준다
    /// (텍스처를 못 올렸으면 `None`).
    fn paint_page(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: egui::Rect,
        p: &tailview_core::Placement,
        second: bool,
    ) -> Option<egui::Rect> {
        let (image, frame) = if second {
            (
                self.viewer.partner_image().cloned(),
                self.viewer.partner_animation_frame(),
            )
        } else {
            (self.viewer.image().cloned(), self.viewer.animation_frame())
        };
        let image = image?;
        // 애니메이션이면 지금 프레임의 픽셀. 아직 안 풀렸으면 올라간 앞 프레임을 그대로 두고 곧 다시 본다.
        let frame_key = frame.as_ref().and_then(|(i, px)| px.as_ref().map(|_| *i));
        if matches!(frame, Some((_, None))) {
            ctx.request_repaint_after(Duration::from_millis(8));
        }
        let (id, in_place) = if second {
            self.texture_id_second(&image, frame_key)?
        } else {
            self.texture_id(&image, frame_key)?
        };
        let source = match frame {
            Some((_, Some(pixels))) => Source::Frame { pixels, in_place },
            Some((_, None)) => Source::Keep,
            None => Source::Still,
        };
        let image_rect = egui::Rect::from_min_size(
            rect.min + egui::vec2(p.rect.min.x, p.rect.min.y),
            egui::vec2(p.rect.size.x, p.rect.size.y),
        );
        self.paint_checker(painter, image_rect);
        // 둘째 자리의 그리기 기록은 따로 둔다(벤치가 읽는 첫째 자리 기록을 덮지 않는다).
        let (first_paint, paints) = if second {
            (Arc::new(OnceLock::new()), PaintLog::default())
        } else {
            (Arc::clone(&self.first_paint), Arc::clone(&self.paints))
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(
            rect,
            ImageCallback {
                second,
                id,
                source,
                image,
                rect: p.rect,
                canvas: rect.size(),
                orientation: p.orientation,
                first_paint,
                paints,
                failure: Arc::clone(&self.upload_failure),
                ctx: ctx.clone(),
            },
        ));
        Some(image_rect)
    }

    /// 이미지가 없을 때: 여는 중 표시, 오류면 빈 화면(배너가 말한다), 처음이면 안내와 열기 버튼.
    fn empty_state(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let lang = self.lang;
        let loading = self.is_busy();
        let idle = self.viewer.source().is_none();
        if loading {
            ui.ctx().request_repaint();
        }
        let mut open = false;
        let mut pick: Option<PathBuf> = None;
        // 최근 폴더(#A8): 기록을 켰고 있을 때만, 처음 화면에서 바로 다시 열 수 있게 한다.
        let recent: Vec<PathBuf> = if idle && self.settings.recent_enabled {
            self.settings.recent.iter().take(5).cloned().collect()
        } else {
            Vec::new()
        };
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::TopDown,
                )),
            |ui| {
                if loading {
                    ui.vertical_centered(|ui| {
                        ui.add_space(rect.height() / 2.0 - 24.0);
                        ui.add(egui::Spinner::new());
                        ui.label(text(lang, MsgKey::Loading));
                    });
                } else if idle {
                    ui.vertical_centered(|ui| {
                        ui.add_space(rect.height() / 2.0 - 36.0);
                        ui.label(text(lang, MsgKey::EmptyHint));
                        open = ui.button(text(lang, MsgKey::CmdOpenDialog)).clicked();
                        if !recent.is_empty() {
                            ui.add_space(16.0);
                            ui.label(text(lang, MsgKey::RecentFolders));
                            for folder in &recent {
                                if ui.button(folder.display().to_string()).clicked() {
                                    pick = Some(folder.clone());
                                }
                            }
                        }
                    });
                }
            },
        );
        if open {
            self.run(Command::OpenDialog);
        }
        if let Some(folder) = pick {
            self.open_path(folder);
        }
    }
}

impl eframe::App for ViewerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self) {
        self.save_settings_now();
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
    let state = cc
        .wgpu_render_state
        .as_ref()
        .ok_or_else(|| "wgpu renderer is not available".to_owned())?;
    renderer::install(state);
    // 장치 텍스처 한도는 더 이상 축소본 크기를 묶지 않는다(타일로 올린다).
    let max_side = screen_side(u32::MAX);
    let mut app = ViewerApp::with_settings(
        &cc.egui_ctx,
        lang,
        max_side,
        args,
        start,
        settings,
        settings_dir,
    );
    if let Some(rx) = os_lang {
        app.follow_os_lang(rx);
    }
    Ok(app)
}

#[cfg(test)]
mod tests;
