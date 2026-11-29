//! 보기 옵션과 그 명령(#C2 늘리기·#C3 단계 확대·#C4 중앙 기준·#C7 위치 이동·#C8 휠 속도, #D2 테두리·#D3 창 맞추기·
//! #D4 줌 컨트롤·스크롤바·#D5 제목 정보·#D6 다크 모드·배경·투명 격자). 값은 `ViewOptions`(설정과 오가는 값)이고
//! 계산·명령은 `Viewer`가 한다. 그리는 일은 UI가 한다.

use super::adjust::{
    ADJUST_NUDGE, AdjustAxis, AlphaMode, SHARPEN_RANGE, UpscaleFilter, ViewAdjust,
};
use super::{MAX_PERCENT, MIN_PERCENT, Vec2, ViewState, Viewer, ZoomMode};
use crate::archive::NameEncoding;
use crate::command::Effect;

/// 단계 확대가 거치는 배율(%).
pub const ZOOM_STEPS: &[f32] = &[
    2.0, 5.0, 10.0, 25.0, 33.0, 50.0, 66.0, 75.0, 100.0, 150.0, 200.0, 300.0, 400.0, 600.0, 800.0,
    1200.0, 1600.0, 2400.0, 3200.0,
];
/// 휠 속도(%) 단계. 100이 기본.
pub const WHEEL_PERCENTS: &[u16] = &[25, 50, 75, 100, 150, 200, 300, 400];
/// 배경색 순환: 테마 기본 → 검정 → 회색 → 흰색.
pub const BACKGROUNDS: [Option<[u8; 3]>; 4] = [
    None,
    Some([0, 0, 0]),
    Some([128, 128, 128]),
    Some([255, 255, 255]),
];
/// 웹툰 간격 단계(논리 픽셀). 명령은 이 표를 오르내리고 설정은 `0..=WEBTOON_GAP_MAX` 아무 값이나 받는다.
pub const WEBTOON_GAP_STEPS: &[u16] = &[0, 8, 16, 32, 64, 128, 256, 400];
/// 웹툰 간격 상한.
pub const WEBTOON_GAP_MAX: u16 = 400;
/// 웹툰 폭 배율 단계(%).
pub const WEBTOON_WIDTH_STEPS: &[u16] = &[25, 33, 50, 66, 75, 100, 125, 150, 200, 300, 400];
/// 웹툰 폭 배율 범위(%).
pub const WEBTOON_WIDTH_RANGE: (u16, u16) = (10, 400);
/// 투명 격자 기본색(밝은 칸·어두운 칸).
pub const CHECKER_LIGHT: [u8; 3] = [204, 204, 204];
pub const CHECKER_DARK: [u8; 3] = [153, 153, 153];

/// 키 한 번에 옮기는 단계(감마는 1, 밝기·대비는 `ADJUST_NUDGE`).
fn nudge_step(axis: AdjustAxis) -> i8 {
    if axis == AdjustAxis::Gamma {
        1
    } else {
        ADJUST_NUDGE
    }
}

/// "꽉 차게" 배율에서 멈춘 뒤 같은 방향으로 이만큼(곱) 더 굴려야 지나간다(휠 눈금이 작아도 한 번 걸린다).
const FIT_HOLD_FACTOR: f32 = 1.2;
/// 한 페이지 이동은 창 높이의 이 비율.
const PAGE_FRACTION: f32 = 0.9;
const EDGE_EPS: f32 = 0.5;
/// 창 맞추기가 만들 수 있는 가장 작은·큰 안쪽 크기(논리 픽셀).
const FIT_WINDOW_RANGE: (f32, f32) = (160.0, 16_384.0);

/// 보기 옵션. 설정 파일과 오가고(`Settings::view_options`) 명령이 바꾼다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewOptions {
    /// #C2 `Fit`이 작은 그림도 창을 꽉 채우게 늘린다(배율은 그때그때 맞춤 값으로 고정).
    pub stretch_small: bool,
    /// #C3 "꽉 차게" 배율을 지나칠 때 잠깐 멈춘다.
    pub pause_at_fit: bool,
    /// #C4 창보다 큰 그림을 열 때 중앙 기준(끄면 왼쪽 위 기준).
    pub center_large: bool,
    /// #D6 다크 모드.
    pub dark_mode: bool,
    /// #D6 배경색(없으면 다크 모드 기본색).
    pub background: Option<[u8; 3]>,
    /// #D6·E5 투명 이미지 뒤 처리(배경이 비침·격자·단색·알파 무시).
    pub alpha: AlphaMode,
    /// `AlphaMode::Solid`의 색.
    pub alpha_solid: [u8; 3],
    /// M11 보기 처리(E2·E3, 세션 값: `remember_adjust`가 켜져 있을 때만 설정 파일에 저장).
    pub adjust: ViewAdjust,
    /// 보기 처리를 다음 실행에도 기억한다(기본 꺼짐: 다음 실행에서 이미지가 이상하게 보이는 일 방지).
    pub remember_adjust: bool,
    /// E1 확대 필터와 선명도 단계(`SHARPEN_RANGE`).
    pub upscale: UpscaleFilter,
    pub sharpen: u8,
    /// 색 관리(M11 B): 디코드할 때 ICC를 어디로 바꿀지.
    pub color_mode: crate::color::ColorMode,
    pub checker_light: [u8; 3],
    pub checker_dark: [u8; 3],
    /// #D4 줌 컨트롤(버튼과 배율)과 스크롤바 표시.
    pub zoom_controls: bool,
    pub scrollbars: bool,
    /// #D5 제목줄에 너비·높이·파일 크기를 붙인다.
    pub title_details: bool,
    /// #C8 휠 확대 속도(%).
    pub wheel_percent: u16,
    /// #D2 창 테두리를 숨겼다(저장하지 않는다: 세션 동안만).
    pub borderless: bool,
    /// #A5 압축 안 이름의 문자 부호(UTF-8이 아닐 때). 압축 파일마다가 아니라 전역 기본 하나(D-47).
    pub name_encoding: NameEncoding,
    /// 두 쪽 보기(D-53). 켜면 목록의 두 쪽을 나란히 보인다.
    pub spread: bool,
    /// 두 쪽 보기에서 오른쪽→왼쪽으로 읽는다(만화).
    pub rtl: bool,
    /// 두 쪽 보기에서 첫 쪽(표지)은 혼자 보이고 둘째 쪽부터 짝을 짓는다.
    pub cover_alone: bool,
    /// 웹툰 모드(D-61): 목록의 이미지를 세로 한 줄로 이어 붙여 스크롤한다. 두 쪽 보기보다 앞선다.
    pub webtoon: bool,
    /// 웹툰 모드에서 이미지 사이 간격(논리 픽셀, 0 ~ `WEBTOON_GAP_MAX`).
    pub webtoon_gap: u16,
    /// 웹툰 모드의 폭 배율(%, 창 폭 대비). 100이면 창 폭에 맞춘다.
    pub webtoon_width: u16,
    /// 사진 정보 요약(M7)을 화면 모서리에 보인다.
    pub meta_summary: bool,
    /// 다음·이전 폴더로 옮겨도 지금 정렬을 유지한다(끄면 기본 정렬로 돌아간다, M6 #B5).
    pub keep_sort: bool,
    /// 폴더 변화를 지켜보고 목록을 갱신한다(M6 #A7, 기본 켜짐).
    pub watch_folder: bool,
    /// 썸네일을 디스크 캐시에 남긴다(M6 #A11, 기본 켜짐). 끄면 읽지도 쓰지도 않는다.
    pub thumb_disk_cache: bool,
    /// 창 아래 썸네일 띠를 보인다(M6b, 기본 꺼짐).
    pub thumb_strip: bool,
    /// RAW+JPG 같은 짝을 묶어 대표 한 장만 목록에 보인다(M8 #K4, 기본 꺼짐).
    pub group_files: bool,
}

impl ViewOptions {
    /// 화면에 보기 처리(색 조정·확대 필터·알파 무시)가 걸려 있는가(상태 줄 표식용). 투명 배경 선택은 포함하지 않는다.
    pub fn adjust_active(&self) -> bool {
        !self.adjust.is_identity()
            || self.upscale != UpscaleFilter::Linear
            || self.alpha == AlphaMode::Ignore
    }

    /// 옵션이 가리키는 보기 방식(웹툰이 두 쪽 보기보다 앞선다).
    pub fn view_mode(&self) -> super::ViewMode {
        if self.webtoon {
            super::ViewMode::Webtoon
        } else if self.spread {
            super::ViewMode::Spread
        } else {
            super::ViewMode::Single
        }
    }
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            stretch_small: false,
            pause_at_fit: true,
            center_large: true,
            dark_mode: true,
            background: None,
            alpha: AlphaMode::Background,
            alpha_solid: [255, 255, 255],
            adjust: ViewAdjust::default(),
            remember_adjust: false,
            upscale: UpscaleFilter::Linear,
            sharpen: 2,
            color_mode: crate::color::ColorMode::Srgb,
            checker_light: CHECKER_LIGHT,
            checker_dark: CHECKER_DARK,
            zoom_controls: false,
            scrollbars: false,
            title_details: true,
            wheel_percent: 100,
            borderless: false,
            name_encoding: NameEncoding::Auto,
            spread: false,
            rtl: false,
            cover_alone: false,
            webtoon: false,
            webtoon_gap: 0,
            webtoon_width: 100,
            meta_summary: false,
            keep_sort: true,
            watch_folder: true,
            thumb_disk_cache: true,
            thumb_strip: false,
            group_files: false,
        }
    }
}

/// 그림을 창 안 아홉 자리 중 한 곳에 붙인다(#C7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    /// (가로, 세로): -1 왼쪽·위, 0 가운데, 1 오른쪽·아래.
    pub const fn dir(self) -> (i8, i8) {
        match self {
            Self::TopLeft => (-1, -1),
            Self::Top => (0, -1),
            Self::TopRight => (1, -1),
            Self::Left => (-1, 0),
            Self::Center => (0, 0),
            Self::Right => (1, 0),
            Self::BottomLeft => (-1, 1),
            Self::Bottom => (0, 1),
            Self::BottomRight => (1, 1),
        }
    }
}

/// 방향(-1·0·1)을 오프셋 표지로: 왼쪽·위에 붙이려면 +무한(`clamp_offset`이 가장자리로 풀어 준다).
pub(super) fn edge(d: i8) -> f32 {
    match d {
        d if d < 0 => f32::INFINITY,
        d if d > 0 => f32::NEG_INFINITY,
        _ => 0.0,
    }
}

/// 단계 표에서 `current`보다 큰(`up`) 또는 작은 첫 값(없으면 끝 값).
fn step_u16(current: u16, steps: &[u16], up: bool) -> u16 {
    let next = if up {
        steps.iter().copied().find(|&s| s > current)
    } else {
        steps.iter().rev().copied().find(|&s| s < current)
    };
    next.or_else(|| if up { steps.last() } else { steps.first() }.copied())
        .unwrap_or(current)
}

/// 목록에서 `current`보다 큰(`up`) 또는 작은 첫 값.
fn next_step(current: f32, up: bool) -> Option<f32> {
    let eps = current.abs() * 1e-3;
    if up {
        ZOOM_STEPS.iter().copied().find(|&s| s > current + eps)
    } else {
        ZOOM_STEPS
            .iter()
            .rev()
            .copied()
            .find(|&s| s < current - eps)
    }
}

impl Viewer {
    /// 보기 옵션(읽기 전용).
    pub fn options(&self) -> &ViewOptions {
        &self.options
    }

    /// 설정에서 읽은 옵션을 꽂는다. 값이 이상하면 안전한 값으로 바꾼다.
    pub fn set_options(&mut self, mut options: ViewOptions) {
        if !WHEEL_PERCENTS.contains(&options.wheel_percent) {
            options.wheel_percent = 100;
        }
        options.borderless = false; // 테두리 숨김은 저장하지 않는다
        options.adjust = options.adjust.clamp();
        options.sharpen = options.sharpen.clamp(SHARPEN_RANGE.0, SHARPEN_RANGE.1);
        options.webtoon_gap = options.webtoon_gap.min(WEBTOON_GAP_MAX);
        options.webtoon_width = options
            .webtoon_width
            .clamp(WEBTOON_WIDTH_RANGE.0, WEBTOON_WIDTH_RANGE.1);
        self.options = options;
        self.state.mode = self.options.view_mode();
        self.lone = false;
        self.sync_partner();
        if self.image.is_none() {
            self.state.offset = self.anchor_offset();
        }
        self.webtoon_sync_mode();
        self.webtoon_refresh();
    }

    /// 열 때·모드를 바꿀 때의 오프셋: 중앙 기준이면 0, 아니면 왼쪽 위(`clamp_offset`이 창보다 작은 축은 가운데로 되돌린다).
    pub(super) fn anchor_offset(&self) -> Vec2 {
        if self.options.center_large {
            Vec2::default()
        } else {
            Vec2::new(f32::MAX, f32::MAX)
        }
    }

    /// 다시 열 때의 보기 상태(설정의 확대 방식 + 중앙/왼쪽 위 기준).
    pub(super) fn fresh_view_state(&self) -> ViewState {
        ViewState {
            mode: self.options.view_mode(),
            zoom: self.default_zoom,
            offset: self.anchor_offset(),
            ..ViewState::default()
        }
    }

    /// 옵션 토글류 명령(이미지가 없어도 동작한다).
    pub(super) fn execute_option(&mut self, command: crate::command::Command) -> Vec<Effect> {
        use crate::command::Command as C;
        let o = &mut self.options;
        match command {
            C::ToggleStretch => o.stretch_small = !o.stretch_small,
            C::ToggleCenterLarge => o.center_large = !o.center_large,
            C::ToggleDark => o.dark_mode = !o.dark_mode,
            C::CycleBackground => {
                let at = BACKGROUNDS.iter().position(|b| *b == o.background);
                let next = at.map_or(0, |i| (i + 1) % BACKGROUNDS.len());
                o.background = BACKGROUNDS.get(next).copied().flatten();
            }
            C::ToggleChecker => {
                o.alpha = if o.alpha == AlphaMode::Checker {
                    AlphaMode::Background
                } else {
                    AlphaMode::Checker
                };
            }
            C::CycleAlpha => o.alpha = o.alpha.next(),
            C::CycleUpscale => o.upscale = o.upscale.next(),
            C::AdjustInvert => o.adjust.invert = !o.adjust.invert,
            C::AdjustGrayscale => o.adjust.grayscale = !o.adjust.grayscale,
            C::AdjustSepia => o.adjust.sepia = !o.adjust.sepia,
            C::AdjustChannel(c) => o.adjust.channel = c,
            C::AdjustNudge(axis, sign) => {
                o.adjust.nudge(axis, sign.saturating_mul(nudge_step(axis)))
            }
            C::AdjustReset => o.adjust = ViewAdjust::default(),
            C::ToggleZoomControls => o.zoom_controls = !o.zoom_controls,
            C::ToggleScrollbars => o.scrollbars = !o.scrollbars,
            C::ToggleTitleInfo => o.title_details = !o.title_details,
            C::WheelFaster | C::WheelSlower => {
                let at = WHEEL_PERCENTS
                    .iter()
                    .position(|p| *p == o.wheel_percent)
                    .unwrap_or(3);
                let to = if matches!(command, C::WheelFaster) {
                    (at + 1).min(WHEEL_PERCENTS.len() - 1)
                } else {
                    at.saturating_sub(1)
                };
                o.wheel_percent = WHEEL_PERCENTS.get(to).copied().unwrap_or(100);
            }
            C::ToggleBorderless => {
                o.borderless = !o.borderless;
                return vec![Effect::SetDecorations(!o.borderless)];
            }
            C::ToggleSpread => {
                o.spread = !o.spread;
                return self.apply_spread_options();
            }
            C::ToggleSpreadRtl => {
                o.rtl = !o.rtl;
                return self.apply_spread_options();
            }
            C::ToggleCoverAlone => {
                o.cover_alone = !o.cover_alone;
                return self.apply_spread_options();
            }
            C::ToggleWebtoon => {
                o.webtoon = !o.webtoon;
                return self.apply_spread_options();
            }
            C::WebtoonGapUp | C::WebtoonGapDown => {
                o.webtoon_gap = step_u16(
                    o.webtoon_gap,
                    WEBTOON_GAP_STEPS,
                    matches!(command, C::WebtoonGapUp),
                );
            }
            C::WebtoonWidthUp | C::WebtoonWidthDown => {
                let up = matches!(command, C::WebtoonWidthUp);
                o.webtoon_width = step_u16(o.webtoon_width, WEBTOON_WIDTH_STEPS, up);
            }
            _ => {}
        }
        // 배율·기준이 바뀌므로 원본 크기 요구를 다시 따진다.
        self.reselect();
        Vec::new()
    }

    /// "꽉 차게" 배율(작은 그림도 늘려 창에 들어가는 값). 이미지가 없으면 `None`.
    fn fit_scale(&self) -> Option<f32> {
        let d = self.bundle()?.size;
        let vp = self.viewport();
        let f = (vp.size.x / d.x).min(vp.size.y / d.y);
        (f.is_finite() && f > 0.0).then_some(f)
    }

    /// 확대·축소 한 번. `pausing`이면 "꽉 차게" 배율을 지날 때 거기서 멈춘다(`pause_at_fit`).
    pub(super) fn zoom_apply(&mut self, mut factor: f32, cursor: Vec2, pausing: bool) {
        let Some((s0, _)) = self.geometry() else {
            return;
        };
        if !factor.is_finite() || factor <= 0.0 || !cursor.finite() {
            return;
        }
        let fit = self
            .fit_scale()
            .filter(|_| pausing && self.options.pause_at_fit);
        match fit {
            Some(fit) => {
                let at_fit = (s0 / fit - 1.0).abs() < 1e-3;
                let up = factor > 1.0;
                match self.fit_hold {
                    // 멈춘 자리에서 같은 방향으로 더 굴리는 중: 모아 두었다가 충분히 쌓이면 지나간다.
                    Some((dir, acc)) if at_fit && dir == up => {
                        let acc = acc * factor;
                        if acc.ln().abs() < FIT_HOLD_FACTOR.ln() {
                            self.fit_hold = Some((dir, acc));
                            return;
                        }
                        self.fit_hold = None;
                        factor = acc;
                    }
                    _ => self.fit_hold = None,
                }
                let s1 = s0 * factor;
                if !at_fit && (s0 < fit) != (s1 < fit) {
                    factor = fit / s0;
                    self.fit_hold = Some((up, 1.0));
                }
            }
            None => self.fit_hold = None,
        }
        let vp = self.viewport();
        let ppp = vp.pixels_per_point;
        let s1 = (s0 * factor).clamp(MIN_PERCENT / 100.0 / ppp, MAX_PERCENT / 100.0 / ppp);
        let Some(d) = self.bundle().map(|b| b.size) else {
            return;
        };
        let c = Vec2::new(cursor.x - vp.size.x / 2.0, cursor.y - vp.size.y / 2.0);
        let o = Self::clamp_offset(self.state.offset, Vec2::new(d.x * s0, d.y * s0), vp);
        let k = s1 / s0;
        let o1 = Vec2::new(c.x - (c.x - o.x) * k, c.y - (c.y - o.y) * k);
        self.state.zoom = ZoomMode::Custom;
        self.state.scale = s1;
        self.state.offset = Self::clamp_offset(o1, Vec2::new(d.x * s1, d.y * s1), vp);
    }

    /// 단계 확대(#C3): 목록의 다음·이전 배율로. 멈춤은 걸지 않는다(사용자가 고른 단계다).
    pub(super) fn zoom_step(&mut self, up: bool) {
        let now = self.zoom_percent();
        if let Some(target) = next_step(now, up) {
            self.zoom_to_percent(target);
        }
    }

    /// 1% 미세 확대(#C3).
    pub(super) fn zoom_fine(&mut self, delta: f32) {
        let now = self.zoom_percent();
        self.zoom_to_percent((now + delta).clamp(MIN_PERCENT, MAX_PERCENT));
    }

    fn zoom_to_percent(&mut self, percent: f32) {
        let now = self.zoom_percent();
        if now > 0.0 && percent.is_finite() {
            let vp = self.viewport();
            let center = Vec2::new(vp.size.x / 2.0, vp.size.y / 2.0);
            self.zoom_apply(percent / now, center, false);
        }
    }

    /// 현재 오프셋(경계에 맞춘 값)과 가장자리까지 남는 여유(축마다 `(보이는 크기 - 창)/2`).
    fn scroll_state(&self) -> Option<(Vec2, Vec2)> {
        let (_, shown) = self.geometry()?;
        let vp = self.viewport();
        let o = Self::clamp_offset(self.state.offset, shown, vp);
        let room = Vec2::new((shown.x - vp.size.x) / 2.0, (shown.y - vp.size.y) / 2.0);
        Some((o, room))
    }

    /// 아래쪽에 아직 볼 부분이 있는가(스페이스 한 페이지 스크롤이 켜지는 조건. 끝이면 스페이스는 다음 사진이다).
    pub fn can_scroll_down(&self) -> bool {
        if self.webtoon_active() {
            return self.webtoon_can_scroll(true);
        }
        self.scroll_state()
            .is_some_and(|(o, room)| room.y > EDGE_EPS && o.y > -room.y + EDGE_EPS)
    }

    /// 위쪽에 아직 볼 부분이 있는가.
    pub fn can_scroll_up(&self) -> bool {
        if self.webtoon_active() {
            return self.webtoon_can_scroll(false);
        }
        self.scroll_state()
            .is_some_and(|(o, room)| room.y > EDGE_EPS && o.y < room.y - EDGE_EPS)
    }

    /// 한 페이지(창 높이의 90%) 아래·위로.
    pub(super) fn page(&mut self, down: bool) {
        let h = self.viewport().size.y * PAGE_FRACTION;
        self.pan_by(Vec2::new(0.0, if down { -h } else { h }));
    }

    /// 그림을 창 안 아홉 자리 중 한 곳에 붙인다(#C7). 그림이 창보다 작은 축에서도 그쪽 가장자리에 붙는다.
    pub(super) fn move_to(&mut self, anchor: Anchor) {
        let (dx, dy) = anchor.dir();
        self.state.offset = Vec2::new(edge(dx), edge(dy));
    }

    /// 창 안쪽 크기를 그림에 맞춘다(#D3): 지금 배율(맞춤류는 원본 크기)로 그린 그림 크기.
    pub(super) fn fit_window(&self) -> Vec<Effect> {
        let Some(d) = self.bundle().map(|b| b.size) else {
            return Vec::new();
        };
        let s = match self.state.zoom {
            ZoomMode::Custom => self.state.scale,
            _ => 1.0 / self.viewport().pixels_per_point,
        };
        let (w, h) = (d.x * s, d.y * s);
        if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
            return Vec::new();
        }
        let (lo, hi) = FIT_WINDOW_RANGE;
        vec![Effect::ResizeWindow {
            width: w.round().clamp(lo, hi) as u32,
            height: h.round().clamp(lo, hi) as u32,
        }]
    }

    /// 제목줄에 붙일 "너비×높이, 파일 크기"의 재료(#D5): EXIF 방향을 적용한 원본 크기와 파일 바이트.
    /// 옵션이 꺼졌거나 이미지가 없으면 `None`.
    pub fn title_info(&self) -> Option<(u32, u32, Option<u64>)> {
        if !self.options.title_details {
            return None;
        }
        let image = self.image.as_ref()?;
        let (w, h) = image
            .orientation
            .display_size(image.source_width as f32, image.source_height as f32);
        let len = self.current_entry().map(|e| e.stamp.len).filter(|n| *n > 0);
        Some((w as u32, h as u32, len))
    }
}
