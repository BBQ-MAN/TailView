//! 보기 상태와 배치(Single 모드). 배율은 논리 픽셀(점) 단위 "이미지 한 픽셀당 점 수"이고
//! 100%는 물리 픽셀 1:1(= 1 / pixels_per_point)이다.

use crate::cache::{ImageCache, MemoryBudget};
use crate::command::{Command, Effect};
use crate::delete::{ConfirmDelete, Trasher};
use crate::error::{ErrorKind, ViewerError};
use crate::fullscreen::Fullscreen;
use crate::list::FileList;
use crate::notice::Notice;
use crate::orientation::Orientation;
use crate::pixels::{DecodedImage, Level};
use crate::service::Outcome;
use crate::source::{FileStamp, SourceId};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

pub mod adjust;
mod anim;
mod detail;
mod fileops;
mod folders;
mod meta_view;
mod nav;
mod options;
mod random;
mod show;
pub mod spread;
mod spread_view;
mod thumbs;
mod webtoon;
mod webtoon_view;

pub use adjust::{AdjustAxis, AlphaMode, Channel, UpscaleFilter, ViewAdjust};
pub use anim::{AnimStatus, WEBTOON_ANIM_SLOTS};
pub use fileops::{CONFIRM_ARM_FRAMES, RenameDialog, RenameError};
pub use folders::RescanOutcome;
use meta_view::meta_modal_allows;
pub use meta_view::source_label;
pub use options::{
    Anchor, BACKGROUNDS, CHECKER_DARK, CHECKER_LIGHT, ViewOptions, WEBTOON_GAP_MAX,
    WEBTOON_GAP_STEPS, WEBTOON_WIDTH_RANGE, WEBTOON_WIDTH_STEPS, WHEEL_PERCENTS, ZOOM_STEPS,
};
pub use random::RANDOM_HISTORY_MAX;
pub use thumbs::PickerStep;
pub use webtoon_view::{WEBTOON_MAX_PAGES, WebtoonPage};

/// 최소·최대 확대(100% = 원본 픽셀 1:1).
const MIN_PERCENT: f32 = 2.0;
const MAX_PERCENT: f32 = 3200.0;
const KEY_ZOOM_STEP: f32 = 1.25;
/// 방향키 한 번에 보는 쪽이 움직이는 거리(논리 픽셀).
const KEY_PAN_STEP: f32 = 64.0;

/// 논리 픽셀 벡터.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    /// (x, y).
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// 왼쪽 위 `min`과 `size`로 나타낸 사각형(뷰포트 좌표, 논리 픽셀).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub min: Vec2,
    pub size: Vec2,
}

/// UI가 매 프레임 넘기는 창 정보.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub size: Vec2,
    pub pixels_per_point: f32,
}

impl Viewport {
    /// 비정상 값(NaN·음수·무한·0 배율)을 안전한 값으로 바꾼다.
    fn sanitized(self) -> Self {
        let ok = |v: f32| if v.is_finite() && v > 0.0 { v } else { 0.0 };
        Self {
            size: Vec2::new(ok(self.size.x), ok(self.size.y)),
            pixels_per_point: if self.pixels_per_point.is_finite() && self.pixels_per_point > 0.0 {
                self.pixels_per_point
            } else {
                1.0
            },
        }
    }
}

/// 보기 방식: 한 장, 두 쪽 보기, 웹툰(세로 이음). 방향·표지 따로 같은 세부는 `ViewOptions`가 단일 출처다(D-61).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ViewMode {
    #[default]
    Single,
    Spread,
    Webtoon,
}

/// 배율 방식. `Fit`은 큰 이미지만 줄이고 작은 이미지는 100%로 둔다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ZoomMode {
    #[default]
    Fit,
    Actual,
    FitWidth,
    FitHeight,
    Custom,
}

/// 보기 상태.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    pub mode: ViewMode,
    pub zoom: ZoomMode,
    /// `ZoomMode::Custom`일 때의 배율(점/픽셀).
    pub scale: f32,
    /// 이미지 중심이 뷰포트 중심에서 벗어난 정도.
    pub offset: Vec2,
    /// 사용자 회전·뒤집기(화면 기준). EXIF 방향과는 `Placement`에서 합성한다.
    pub rotation: Orientation,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            mode: ViewMode::Single,
            zoom: ZoomMode::Fit,
            scale: 1.0,
            offset: Vec2::default(),
            rotation: Orientation::Normal,
        }
    }
}

/// 렌더러가 그릴 한 장의 자리.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub source: SourceId,
    pub rect: Rect,
    pub level: Level,
    /// EXIF 방향 × 사용자 회전·뒤집기.
    pub orientation: Orientation,
}

/// 디코드 캐시 기본 상한(performance.md P6). 앱은 `Viewer::with_budget`으로 서비스와 같은 예산을 넘긴다.
const DEFAULT_CACHE_BYTES: u64 = 512 * 1024 * 1024;

/// 창 하나의 보기 상태 기계.
#[derive(Debug)]
pub struct Viewer {
    state: ViewState,
    viewport: Option<Viewport>,
    source: Option<SourceId>,
    image: Option<Arc<DecodedImage>>,
    error: Option<ViewerError>,
    loading: bool,
    /// 열기(`Open`)마다 올라간다. 같은 파일을 다시 열어도 디코드 서비스가 새로 디코드하게 한다.
    open_generation: u64,
    /// 캐시·GPU 바이트를 세는 예산(디코드 서비스와 공유).
    budget: Arc<MemoryBudget>,
    /// 디코드 결과 캐시(현재 위치에서 먼 것부터 내보낸다). 현재 이미지도 여기 들어 있다.
    cache: ImageCache,
    /// 같은 폴더(또는 끌어 놓은 묶음)의 정렬된 목록과 현재 위치.
    list: FileList,
    /// 현재 파일의 지문(목록에 아직 없을 때 캐시 키·삭제 확인에 쓴다).
    current_stamp: Option<FileStamp>,
    /// 서비스는 끝난 것으로 아는데 우리는 갖지 못한 소스(캐시가 거절했거나 실패). 방문할 때 새 세대로 다시 시킨다.
    rejected: HashSet<SourceId>,
    /// 하위 폴더 포함 옵션(#A1).
    recursive: bool,
    /// 목록이 이 폴더(와 재귀 여부)에서 왔거나 오는 중. 끌어 놓은 묶음이면 `None`.
    scan_root: Option<(PathBuf, bool)>,
    pending_delete: Option<ConfirmDelete>,
    /// 마지막 스캔 요청 뒤에 휴지통으로 보낸 경로. 삭제 전에 읽기 시작한 낡은 스캔이 늦게 와도 되살리지 않게 거른다.
    deleted: HashMap<PathBuf, u64>,
    /// 삭제를 확인할 때마다 올린다. 훑기가 시작될 때의 값과 비교해 낡은 훑기를 가려낸다(`deleted`의 값).
    delete_epoch: u64,
    trasher: Option<Arc<dyn Trasher>>,
    notice: Option<Notice>,
    fullscreen: Fullscreen,
    /// 재생 중인 애니메이션 장들(리드·짝·웹툰의 보이는 장; `tick_animation`이 보이는 것에 맞춘다).
    anims: Vec<anim::AnimSlot>,
    /// 현재 소스의 화면 맞춤 축소본과 원본 크기본(`detail.rs`). `image`는 이 둘 중 지금 보여 주는 쪽이다.
    screen_img: Option<Arc<DecodedImage>>,
    full_img: Option<Arc<DecodedImage>>,
    /// 원본 크기를 쓸 수 없다고 판정됐다(예산·GPU·디코드 실패). 다른 파일로 가면 풀린다.
    full_denied: bool,
    /// 마지막으로 계산한 "원본 해상도가 필요한가"(바뀌면 요구가 달라진다).
    last_full_need: bool,
    demand_dirty: bool,
    /// 새 이미지를 열 때의 확대 방식(설정). 이미지마다 보기 명령으로 바꿔도 다음 이미지는 이 값으로 시작한다.
    default_zoom: ZoomMode,
    /// 도움말 화면이 떠 있는가.
    help_open: bool,
    /// 보기 처리 창(M11)이 열려 있는가(세션 값).
    adjust_open: bool,
    /// 일괄 변환 대화상자가 열려 있는가(M13b). 안의 입력·옵션·진행은 UI가 쥔다.
    convert_open: bool,
    /// 사진 정보 창·탭·메타 서비스(`meta_view.rs`).
    meta: meta_view::MetaUi,
    /// 마지막으로 `tick_animation`에 받은 시각(재생 명령이 쓴다).
    anim_now: Option<std::time::Instant>,
    /// 보기 옵션(`options.rs`).
    options: ViewOptions,
    /// "꽉 차게" 배율에서 멈춘 상태: (방향이 확대인가, 그 뒤 모은 배율 곱).
    fit_hold: Option<(bool, f32)>,
    /// 두 쪽 보기의 짝 쪽(`spread_view.rs`).
    partner: Option<spread_view::Partner>,
    /// 웹툰 모드의 배치·앵커·보이는 장(`webtoon_view.rs`).
    web: webtoon_view::WebState,
    /// 지금까지 본 쪽들의 방향 적용 크기(쪽 배치가 이웃이 펼침면인지 아는 근거).
    dims: HashMap<SourceId, (f32, f32)>,
    /// 지금 리드가 "혼자 보이기"로 와 있다(앞 쌍으로 거슬러 와 겹침을 피한 경우). 다른 이동이 풀어 준다.
    lone: bool,
    /// 다음 `show_current`가 `lone`으로 삼을 값(`go_spread`만 켠다).
    next_lone: bool,
    /// 폴더를 뒤에서 읽는 중이면 지금까지 찾은 수(`folders.rs`).
    scanning: Option<usize>,
    /// 무작위 이동의 가방·기록·난수(`random.rs`).
    random: random::RandomNav,
    /// 설정의 기본 정렬("폴더 이동 시 정렬 유지"를 끄면 다음 폴더가 이 정렬로 열린다).
    default_sort: crate::collection::Sort,
    /// 파일 선택창(썸네일 격자)이 열려 있으면 그 커서(`thumbs.rs`, 세션 값).
    picker: Option<thumbs::Picker>,
    /// 파일 관리(M8)의 상태: 설정·이름 바꾸기 창·북마크·돌고 있는 작업(`fileops.rs`).
    fm: fileops::FileState,
    /// 슬라이드쇼(M14)의 타이머·설정(`show.rs`)과 키오스크 모드(세션 한정).
    show: crate::slideshow::Slideshow,
    kiosk: bool,
}

impl Default for Viewer {
    fn default() -> Self {
        Self::new()
    }
}

impl Viewer {
    /// 빈 뷰어(기본 캐시 상한).
    pub fn new() -> Self {
        Self::with_budget(MemoryBudget::with_cache_limit(DEFAULT_CACHE_BYTES))
    }

    /// 디코드 서비스와 같은 예산을 쓰는 빈 뷰어.
    pub fn with_budget(budget: Arc<MemoryBudget>) -> Self {
        Self {
            state: ViewState::default(),
            viewport: None,
            source: None,
            image: None,
            error: None,
            loading: false,
            open_generation: 0,
            cache: ImageCache::new(Arc::clone(&budget)),
            budget,
            list: FileList::default(),
            current_stamp: None,
            rejected: HashSet::new(),
            recursive: false,
            scan_root: None,
            pending_delete: None,
            deleted: HashMap::new(),
            delete_epoch: 0,
            trasher: None,
            notice: None,
            fullscreen: Fullscreen::default(),
            anims: Vec::new(),
            anim_now: None,
            screen_img: None,
            full_img: None,
            full_denied: false,
            last_full_need: false,
            demand_dirty: false,
            default_zoom: ZoomMode::Fit,
            help_open: false,
            adjust_open: false,
            convert_open: false,
            meta: meta_view::MetaUi::default(),
            options: ViewOptions::default(),
            fit_hold: None,
            partner: None,
            web: webtoon_view::WebState::default(),
            dims: HashMap::new(),
            lone: false,
            next_lone: false,
            scanning: None,
            random: random::RandomNav::default(),
            default_sort: crate::collection::Sort::default(),
            picker: None,
            fm: fileops::FileState::default(),
            show: crate::slideshow::Slideshow::new(crate::slideshow::SlideshowSettings::default()),
            kiosk: false,
        }
    }

    /// 휴지통 구현을 꽂는다(UI·플랫폼 쪽). 없으면 삭제 명령은 꺼진다.
    pub fn set_trasher(&mut self, trasher: Arc<dyn Trasher>) {
        self.trasher = Some(trasher);
    }

    /// 보기 상태(읽기 전용).
    pub fn state(&self) -> &ViewState {
        &self.state
    }
    /// 열려는/열린 소스.
    pub fn source(&self) -> Option<&SourceId> {
        self.source.as_ref()
    }
    /// 현재 표시할 이미지.
    pub fn image(&self) -> Option<&Arc<DecodedImage>> {
        self.image.as_ref()
    }
    /// 일괄 변환 대화상자가 떠 있는가.
    pub fn convert_open(&self) -> bool {
        self.convert_open
    }
    /// 일괄 변환 대화상자를 지금 열 수 있는가(다른 창·확인이 떠 있지 않다).
    pub fn convert_can_open(&self) -> bool {
        !self.convert_open
            && self.pending_delete.is_none()
            && self.rename_dialog().is_none()
            && !self.file_settings_open()
            && self.bookmark_cursor().is_none()
            && !self.picker_open()
            && !self.help_open
            && !self.meta_open()
    }
    /// 보기 처리 창이 떠 있는가.
    pub fn adjust_open(&self) -> bool {
        self.adjust_open
    }

    /// 도움말 화면이 떠 있는가.
    pub fn help_open(&self) -> bool {
        self.help_open
    }
    /// 마지막 열기 실패.
    pub fn error(&self) -> Option<&ViewerError> {
        self.error.as_ref()
    }
    /// 디코드 결과를 기다리는 중인가.
    pub fn is_loading(&self) -> bool {
        self.loading || self.partner_pending()
    }

    /// 매 프레임 창 크기·배율을 넘긴다.
    pub fn set_viewport(&mut self, viewport: Viewport) {
        self.viewport = Some(viewport);
        self.reselect();
        self.webtoon_refresh();
    }

    /// 디코드가 끝났다(지문을 모르는 호출). 현재 소스면 보여 주고, 지문을 알면 캐시에도 넣는다.
    pub fn on_decoded(&mut self, source: &SourceId, image: Arc<DecodedImage>) {
        let level = image.level;
        self.accept(source, None, level, image);
    }

    /// 디코드가 실패했다. 낡은 소스·취소는 무시하고, 이웃의 실패는 화면에 올리지 않는다(방문할 때 다시 시도).
    pub fn on_failed(&mut self, source: &SourceId, error: ViewerError) {
        if error.kind == ErrorKind::Cancelled {
            return;
        }
        // 웹툰: 현재 장이 아니어도 그 장을 내려놓고 실패로 기록한다. 그대로 두면 다음 프레임에 같은 이미지를 다시 올리다
        // 실패하는 일이 프레임마다 되풀이된다. 자리는 회색 칸으로 남고(배너는 현재 장만) 창을 벗어났다 돌아오면 한 번 다시 시도한다.
        if self.webtoon_active() {
            self.webtoon_drop_failed(source);
        }
        if self.source.as_ref() == Some(source) {
            if self.webtoon_active() {
                // 한 장의 실패가 다른 보이는 장의 재생을 끊지 않는다.
                self.image = None;
                self.screen_img = None;
            } else {
                self.forget_images();
            }
            self.error = Some(error);
            self.loading = false;
        } else if self.partner_failed(source) {
            // 짝 쪽의 실패는 배너로 올리지 않고 리드만 보인다(이웃의 실패와 같다).
        }
        self.rejected.insert(source.clone());
    }

    /// 서비스가 낸 결과 하나를 반영한다(성공이면 캐시에 넣고 현재 소스면 보여 준다).
    pub fn on_outcome(&mut self, outcome: Outcome) {
        match outcome.result {
            Ok(image) => self.accept(&outcome.source, outcome.stamp, outcome.level, image),
            // 원본 크기를 못 열었다: 오류로 보이지 않고 축소본을 그대로 보여 준다.
            Err(_) if outcome.level == Level::Full => {
                if self.source.as_ref() == Some(&outcome.source) {
                    self.full_denied = true;
                }
            }
            Err(error) => self.on_failed(&outcome.source, error),
        }
    }

    fn viewport(&self) -> Viewport {
        self.viewport
            .unwrap_or(Viewport {
                size: Vec2::default(),
                pixels_per_point: 1.0,
            })
            .sanitized()
    }

    fn total_orientation(&self, image: &DecodedImage) -> Orientation {
        self.state.rotation.compose(image.orientation)
    }

    /// 방향을 적용한 원본 크기(픽셀).
    fn display_pixels(&self, image: &DecodedImage) -> Vec2 {
        let (w, h) = self
            .total_orientation(image)
            .display_size(image.source_width as f32, image.source_height as f32);
        Vec2::new(w, h)
    }

    fn scale_for(&self, d: Vec2, vp: Viewport) -> f32 {
        let actual = 1.0 / vp.pixels_per_point;
        if self.webtoon_active() {
            // 웹툰: 장은 늘 (창 폭 × 폭 배율)에 맞춘다.
            let s = (self.webtoon_content_width() / f64::from(d.x)) as f32;
            return if s.is_finite() && s > 0.0 { s } else { actual };
        }
        let fit_w = vp.size.x / d.x;
        let fit_h = vp.size.y / d.y;
        let s = match self.state.zoom {
            ZoomMode::Fit if self.options.stretch_small => fit_w.min(fit_h),
            ZoomMode::Fit => fit_w.min(fit_h).min(actual),
            ZoomMode::Actual => actual,
            ZoomMode::FitWidth => fit_w,
            ZoomMode::FitHeight => fit_h,
            ZoomMode::Custom => self.state.scale,
        };
        if s.is_finite() && s > 0.0 { s } else { actual }
    }

    fn clamp_offset(offset: Vec2, shown: Vec2, vp: Viewport) -> Vec2 {
        let axis = |o: f32, shown: f32, view: f32| {
            let room = (shown - view) / 2.0;
            // ±무한은 "이 가장자리에 붙이기" 표지(위치 이동 명령): 그림이 작으면 반대로 밀려 그쪽 끝에 붙는다.
            if o.is_infinite() {
                return if o > 0.0 { room } else { -room };
            }
            if room > 0.0 && o.is_finite() {
                o.clamp(-room, room)
            } else {
                0.0
            }
        };
        Vec2::new(
            axis(offset.x, shown.x, vp.size.x),
            axis(offset.y, shown.y, vp.size.y),
        )
    }

    /// 지금 배율(점/픽셀)과 화면에 보이는 크기(두 쪽이면 묶음 전체). 이미지가 없으면 `None`.
    fn geometry(&self) -> Option<(f32, Vec2)> {
        let d = self.bundle()?.size;
        let s = self.scale_for(d, self.viewport());
        Some((s, Vec2::new(d.x * s, d.y * s)))
    }

    /// 지금 배율(%). 이미지가 없으면 100.
    pub fn zoom_percent(&self) -> f32 {
        self.geometry()
            .map_or(100.0, |(s, _)| s * self.viewport().pixels_per_point * 100.0)
    }

    /// 보이는 `Placement`: 한 장이면 0개 또는 1개, 두 쪽 보기면 왼쪽부터 0~2개. 짝을 기다리는 동안은 0개다
    /// (한쪽만 그렸다가 짝이 오면 자리가 튀지 않게).
    pub fn layout(&self) -> Vec<Placement> {
        if self.webtoon_active() {
            return self.webtoon_layout();
        }
        if self.partner_pending() {
            return Vec::new();
        }
        let Some(bundle) = self.bundle() else {
            return Vec::new();
        };
        let Some((s, shown)) = self.geometry() else {
            return Vec::new();
        };
        let vp = self.viewport();
        let o = Self::clamp_offset(self.state.offset, shown, vp);
        let top = vp.size.y / 2.0 + o.y - shown.y / 2.0;
        let mut x = vp.size.x / 2.0 + o.x - shown.x / 2.0;
        bundle
            .pages
            .iter()
            .map(|page| {
                let width = page.width * s;
                let placement = Placement {
                    source: page.source.clone(),
                    rect: Rect {
                        min: Vec2::new(x, top),
                        size: Vec2::new(width, shown.y),
                    },
                    level: page.image.level,
                    orientation: self.total_orientation(page.image),
                };
                x += width;
                placement
            })
            .collect()
    }

    fn set_mode(&mut self, zoom: ZoomMode) {
        self.state.zoom = zoom;
        self.state.offset = self.anchor_offset();
    }

    /// 열 때·이동할 때 시작하는 보기 상태(설정의 확대 방식).
    pub(super) fn fresh_state(&self) -> ViewState {
        self.fresh_view_state()
    }

    /// 새 이미지를 열 때의 확대 방식(설정에서 읽은 값을 꽂는다). `Custom`은 맞춤으로 본다.
    pub fn set_default_zoom(&mut self, zoom: ZoomMode) {
        self.default_zoom = if zoom == ZoomMode::Custom {
            ZoomMode::Fit
        } else {
            zoom
        };
        if self.image.is_none() {
            self.state.zoom = self.default_zoom;
        }
    }

    /// 새 이미지를 열 때의 확대 방식.
    pub fn default_zoom(&self) -> ZoomMode {
        self.default_zoom
    }

    /// 폴더 정렬 방식(설정에서 읽은 값을 꽂는다).
    pub fn set_sort(&mut self, sort: crate::collection::Sort) {
        self.list.set_sort(sort);
    }

    fn zoom_at(&mut self, factor: f32, cursor: Vec2) {
        self.zoom_apply(factor, cursor, true);
    }

    fn zoom_center(&mut self, factor: f32) {
        let vp = self.viewport();
        self.zoom_at(factor, Vec2::new(vp.size.x / 2.0, vp.size.y / 2.0));
    }

    /// 그림을 `delta`만큼 민다(경계에서 멈춘다).
    fn pan_by(&mut self, delta: Vec2) {
        if let Some((_, shown)) = self.geometry().filter(|_| delta.finite()) {
            let vp = self.viewport();
            let o = Self::clamp_offset(self.state.offset, shown, vp);
            self.state.offset =
                Self::clamp_offset(Vec2::new(o.x + delta.x, o.y + delta.y), shown, vp);
        }
    }

    fn transform(&mut self, f: impl FnOnce(Orientation) -> Orientation) {
        self.state.rotation = f(self.state.rotation);
        self.state.offset = self.anchor_offset();
    }

    /// 명령을 실행하고 UI·OS가 할 일을 돌려준다. 보기 명령은 이미지가 없으면 아무 일도 하지 않는다.
    /// 삭제 확인이 떠 있는 동안에는 확인·취소(와 열기·닫기·끝내기)만 받는다.
    /// 키오스크면 허용 목록(`slideshow::kiosk::allows`) 밖의 명령은 아무 일도 하지 않는다: 키·메뉴·제어 채널·끌어 놓기가 모두
    /// 이 지점을 지나므로 UI에서 숨기기만 하는 것이 아니다. 앱 안에서 스스로 시작하는 일(처음 열기·재시도)은 `execute_trusted`.
    pub fn execute(&mut self, command: Command) -> Vec<Effect> {
        if !self.kiosk_allows(&command) {
            return Vec::new();
        }
        self.run_command(command)
    }

    /// 앱이 스스로 하는 일(명령줄이 가리킨 것 열기·빈 폴더 재시도·시작 때 전체 화면)을 위한 실행: 키오스크 허용 목록을 거치지 않는다.
    /// 사용자 입력 경로에서는 부르지 않는다. 임의의 명령을 우회시키지 못하게 `Open`·`Drop`·`ToggleFullscreen`만 받는다.
    pub fn execute_trusted(&mut self, command: Command) -> Vec<Effect> {
        if !matches!(
            command,
            Command::Open(_) | Command::Drop { .. } | Command::ToggleFullscreen
        ) {
            return Vec::new();
        }
        self.run_command(command)
    }

    fn run_command(&mut self, command: Command) -> Vec<Effect> {
        let effects = self.execute_command(command);
        self.webtoon_refresh();
        effects
    }

    fn execute_command(&mut self, command: Command) -> Vec<Effect> {
        let modal_ok = matches!(
            command,
            Command::DeleteConfirm
                | Command::DeletePermanentConfirm
                | Command::DeleteCancel
                | Command::Quit
                | Command::Open(_)
                | Command::Close
                | Command::Drop { .. }
        );
        if self.pending_delete.is_some() && !modal_ok {
            return Vec::new();
        }
        // 이름 바꾸기 입력창·북마크 목록이 떠 있는 동안은 그 창의 명령과 열기·닫기·끝내기만 받는다.
        let shell = matches!(
            command,
            Command::Quit | Command::Open(_) | Command::Close | Command::Drop { .. }
        );
        if self.rename_dialog().is_some()
            && !shell
            && !matches!(command, Command::RenameApply(_) | Command::RenameCancel)
        {
            return Vec::new();
        }
        // 일괄 변환 대화상자가 떠 있는 동안은 닫기와 열기·닫기·끝내기만 받는다.
        if self.convert_open
            && !shell
            && !matches!(command, Command::ConvertClose | Command::ConvertOpen)
        {
            return Vec::new();
        }
        if self.file_settings_open()
            && !shell
            && !matches!(
                command,
                Command::FileSettingsToggle
                    | Command::FileSettingsClose
                    | Command::ToggleGroupFiles
            )
        {
            return Vec::new();
        }
        if self.bookmark_cursor().is_some()
            && !shell
            && !matches!(
                command,
                Command::BookmarksToggle
                    | Command::BookmarksClose
                    | Command::BookmarkStep(_)
                    | Command::BookmarkOpen(_)
                    | Command::BookmarkRemove(_)
            )
        {
            return Vec::new();
        }
        // 사진 정보 창이 떠 있는 동안은 정보 명령과 끝내기만 받는다(뒤의 이미지가 키 입력에 움직이지 않는다).
        if self.meta_open() && !meta_modal_allows(&command) {
            return Vec::new();
        }
        // 도움말이 떠 있는 동안은 닫기·끝내기만 받는다(뒤의 이미지가 키 입력에 움직이지 않는다).
        if self.help_open
            && !matches!(
                command,
                Command::HelpToggle | Command::HelpClose | Command::Quit
            )
        {
            return Vec::new();
        }
        if self.webtoon_active()
            && let Some(effects) = self.webtoon_execute(&command)
        {
            return effects;
        }
        match command {
            Command::Open(path) => return self.open(path),
            c @ (Command::ToggleMetaSummary
            | Command::ToggleMetaWindow
            | Command::MetaClose
            | Command::MetaTabNext
            | Command::MetaTabPrev
            | Command::MetaCopy
            | Command::MetaOpenMap(_)) => return self.meta_execute(c),
            c @ (Command::ToggleThumbs
            | Command::TogglePicker
            | Command::PickerMove(_)
            | Command::PickerOpen
            | Command::PickerClose
            | Command::GoTo(_)
            | Command::ToggleWatch
            | Command::ToggleThumbDiskCache
            | Command::ClearThumbCache) => return self.thumbs_execute(c),
            c @ (Command::Rename
            | Command::RenameApply(_)
            | Command::RenameCancel
            | Command::DeletePermanent
            | Command::DeletePermanentConfirm
            | Command::LibrarySend(_)
            | Command::ToggleGroupFiles
            | Command::CancelFileOp
            | Command::BookmarkToggle
            | Command::BookmarksToggle
            | Command::BookmarkStep(_)
            | Command::BookmarkOpen(_)
            | Command::BookmarkRemove(_)
            | Command::BookmarksClose
            | Command::FileSettingsToggle
            | Command::FileSettingsClose
            | Command::OpenEditor(_)
            | Command::CopyImage
            | Command::CopyVisible
            | Command::CopyFile
            | Command::CopyPath
            | Command::PasteOpen
            | Command::SaveVisible
            | Command::SaveVisibleTo { .. }) => return self.files_execute(c),
            c @ (Command::ToggleSlideshow
            | Command::SlideshowPause
            | Command::SlideshowIntervalUp
            | Command::SlideshowIntervalDown
            | Command::SlideshowInterval(_)
            | Command::ToggleSlideshowLoop
            | Command::ToggleSlideshowOrder
            | Command::ToggleSlideshowProgress
            | Command::ToggleSlideshowAnimWait
            | Command::KioskQuit) => return self.show_execute(c),
            Command::HelpToggle => self.help_open = !self.help_open,
            Command::HelpClose => self.help_open = false,
            Command::PreferencesOpen => return vec![Effect::ShowPreferences],
            Command::ConvertOpen => self.convert_open = true,
            Command::ConvertClose => self.convert_open = false,
            Command::AdjustWindowToggle => self.adjust_open = !self.adjust_open,
            Command::OpenDialog => return vec![Effect::ShowOpenDialog],
            Command::Quit => return vec![Effect::Quit],
            Command::Close => return self.close(),
            c @ (Command::ToggleStretch
            | Command::ToggleCenterLarge
            | Command::ToggleDark
            | Command::CycleBackground
            | Command::ToggleChecker
            | Command::CycleAlpha
            | Command::CycleUpscale
            | Command::AdjustInvert
            | Command::AdjustGrayscale
            | Command::AdjustSepia
            | Command::AdjustChannel(_)
            | Command::AdjustNudge(..)
            | Command::AdjustReset
            | Command::ToggleZoomControls
            | Command::ToggleScrollbars
            | Command::ToggleTitleInfo
            | Command::WheelFaster
            | Command::WheelSlower
            | Command::ToggleBorderless
            | Command::ToggleSpread
            | Command::ToggleSpreadRtl
            | Command::ToggleCoverAlone
            | Command::ToggleWebtoon
            | Command::WebtoonGapUp
            | Command::WebtoonGapDown
            | Command::WebtoonWidthUp
            | Command::WebtoonWidthDown) => return self.execute_option(c),
            Command::DismissError => {
                // 알림과 오류만 닫는다. 이미지 없이 오류만 있던 화면은 처음 화면(안내)으로 돌아간다.
                self.notice = None;
                if self.error.take().is_some() && self.image.is_none() {
                    self.forget_images();
                    self.state = self.fresh_state();
                    self.source = None;
                    self.loading = false;
                    return vec![Effect::DemandChanged];
                }
            }
            Command::Next if self.spread_active() => return self.spread_next(),
            Command::Prev if self.spread_active() => return self.spread_prev(),
            Command::First if self.spread_active() => return self.spread_jump(0),
            Command::Last if self.spread_active() => return self.spread_jump(usize::MAX),
            Command::NextTen if self.spread_active() => return self.spread_ten(true),
            Command::PrevTen if self.spread_active() => return self.spread_ten(false),
            Command::SpreadShiftForward => return self.spread_shift(true),
            Command::SpreadShiftBack => return self.spread_shift(false),
            Command::Next => return self.go(|l| l.step(1)),
            Command::Prev => return self.go(|l| l.step(-1)),
            Command::First => return self.go(FileList::first),
            Command::Last => return self.go(FileList::last),
            Command::NextFolder => return self.folder_step(true),
            Command::PrevFolder => return self.folder_step(false),
            Command::RandomNext => return self.random_step(true),
            Command::RandomPrev => return self.random_step(false),
            Command::NextTen => return self.go(|l| l.step(nav::TEN)),
            Command::PrevTen => return self.go(|l| l.step(-nav::TEN)),
            Command::SortBy(key) => return self.sort_by(key),
            Command::ToggleSortOrder => return self.toggle_sort_order(),
            Command::ToggleSubfolders => return self.toggle_subfolders(),
            Command::CycleNameEncoding => return self.cycle_name_encoding(),
            Command::Drop { entries, append } => return self.drop_files(entries, append),
            Command::Delete => self.ask_delete(),
            Command::DeleteConfirm => return self.confirm_delete(),
            Command::DeleteCancel => self.pending_delete = None,
            Command::ToggleFullscreen => {
                return vec![Effect::SetFullscreen(self.fullscreen.toggle())];
            }
            Command::ExitFullscreen => {
                if self.fullscreen.is_active() {
                    return vec![Effect::SetFullscreen(self.fullscreen.toggle())];
                }
            }
            Command::Reveal => return self.file_effect(Effect::Reveal),
            Command::NewWindow => {
                return self.file_effect(|p| Effect::NewWindow(crate::launch::new_window_args(&p)));
            }
            _ if self.image.is_none() => {}
            Command::AnimToggle => self.anim_toggle(),
            Command::AnimNext => self.anim_step(1),
            Command::AnimPrev => self.anim_step(-1),
            Command::AnimFirst => self.anim_edge(true),
            Command::AnimLast => self.anim_edge(false),
            Command::Fit => self.set_mode(ZoomMode::Fit),
            Command::Actual => self.set_mode(ZoomMode::Actual),
            Command::FitWidth => self.set_mode(ZoomMode::FitWidth),
            Command::FitHeight => self.set_mode(ZoomMode::FitHeight),
            Command::ZoomIn => self.zoom_center(KEY_ZOOM_STEP),
            Command::ZoomOut => self.zoom_center(1.0 / KEY_ZOOM_STEP),
            Command::ZoomInStep => self.zoom_step(true),
            Command::ZoomOutStep => self.zoom_step(false),
            Command::ZoomInFine => self.zoom_fine(1.0),
            Command::ZoomOutFine => self.zoom_fine(-1.0),
            Command::MoveTo(anchor) => self.move_to(anchor),
            Command::PageDown => self.page(true),
            Command::PageUp => self.page(false),
            Command::FitWindow => return self.fit_window(),
            Command::ZoomAt { factor, cursor } => self.zoom_at(factor, cursor),
            Command::Pan { delta } => self.pan_by(delta),
            // 보는 쪽이 움직이는 방향이라 그림은 반대로 밀린다.
            Command::PanUp => self.pan_by(Vec2::new(0.0, KEY_PAN_STEP)),
            Command::PanDown => self.pan_by(Vec2::new(0.0, -KEY_PAN_STEP)),
            Command::PanLeft => self.pan_by(Vec2::new(KEY_PAN_STEP, 0.0)),
            Command::PanRight => self.pan_by(Vec2::new(-KEY_PAN_STEP, 0.0)),
            Command::RotateCw => self.transform(Orientation::rotate_cw),
            Command::RotateCcw => self.transform(Orientation::rotate_ccw),
            Command::FlipH => self.transform(Orientation::flip_h),
            Command::FlipV => self.transform(Orientation::flip_v),
            Command::ResetView => {
                self.state = ViewState {
                    mode: self.state.mode,
                    ..self.fresh_state()
                }
            }
        }
        // 배율이 바뀌었을 수 있다: 원본 크기가 필요한지 다시 따진다.
        self.reselect();
        Vec::new()
    }
}

#[cfg(test)]
mod adjust_tests;
#[cfg(test)]
mod anim_tests;
#[cfg(test)]
mod archive_tests;
#[cfg(test)]
mod detail_tests;
#[cfg(test)]
mod fileops_tests;
#[cfg(test)]
mod flip_tests;
#[cfg(test)]
mod folder_tests;
#[cfg(test)]
mod meta_tests;
#[cfg(test)]
mod nav_tests;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
mod show_tests;
#[cfg(test)]
mod spread_anim_tests;
#[cfg(test)]
mod spread_view_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod thumbs_tests;
#[cfg(test)]
mod webtoon_fix_tests;
#[cfg(test)]
mod webtoon_load_tests;
#[cfg(test)]
mod webtoon_tests;
#[cfg(test)]
mod webtoon_view_tests;
