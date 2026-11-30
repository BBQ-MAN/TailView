//! 설정(#A8 포함). 형식은 자체 `키 = 값` 줄 텍스트(JSON 의존성을 일반 빌드에 넣지 않는다). 읽기 실패·손상·버전
//! 불일치는 기본값, 잘못된 값은 항목별 기본값, 상한 항목은 읽을 때 깎는다. 파일 저장·위치는 `store`.
//! 최근 폴더·폴더별 마지막으로 본 이미지는 "끄는 옵션"(`recent_enabled`)이 꺼지면 기록도 저장도 하지 않는다(S10:
//! 경로는 이 파일에만 있고 로그·오류 문구·외부로 나가지 않는다).

mod convert_last;
mod store;
mod transfer;

pub use store::{
    Os, load_from, load_session, save_merged, save_to, settings_dir, settings_dir_for,
    settings_dir_override, thumbs_dir, thumbs_dir_for,
};
pub use transfer::{
    BACKUP_NAME, Imported, MAX_EXPORT_BYTES, TransferError, apply_import, export_settings_file,
    export_text, import_into, import_settings_file, load_for_export, parse_export,
    read_export_file, write_export_file, write_new_file,
};

use crate::collection::{Sort, SortKey};
use crate::color::ColorMode;
use crate::i18n::Lang;
use crate::limits::{ABSOLUTE_BUFFER_CAP, Limits};
use crate::view::adjust::SHARPEN_RANGE;
use crate::view::{
    AlphaMode, Channel, UpscaleFilter, ViewAdjust, ViewOptions, WHEEL_PERCENTS, ZoomMode,
};
use std::path::{Path, PathBuf};

const MIB: u64 = 1024 * 1024;
/// 현재 설정 형식 버전. 다른 버전은 읽지 않고 기본값을 쓴다.
pub const SETTINGS_VERSION: u32 = 1;
const CACHE_RANGE: (u64, u64) = (128 * MIB, 4096 * MIB);
/// 이보다 큰 파일은 읽지 않는다(손상·악의).
pub const MAX_TEXT_BYTES: usize = 64 * 1024;
/// 최근 폴더 수·폴더별 기록 수·경로 길이 상한.
pub const MAX_RECENT: usize = 10;
pub const MAX_LAST_SEEN: usize = 100;
const MAX_PATH_BYTES: usize = 4096;
/// 창 크기 허용 범위(논리 픽셀).
const WINDOW_RANGE: (u32, u32) = (200, 16_384);

/// 사용자 설정.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub version: u32,
    /// 저장된 표시 언어(없으면 `TAILVIEW_LANG`·시스템 로캘을 따른다).
    pub lang: Option<Lang>,
    /// 어두운 배경(기본 켜짐).
    pub dark_mode: bool,
    /// 배경색 지정(없으면 다크 모드의 기본색).
    pub background: Option<[u8; 3]>,
    /// 새 이미지를 열 때의 확대 방식(`Custom`은 저장하지 않는다).
    pub zoom: ZoomMode,
    /// 디코드 캐시 바이트 상한(128 MiB ~ 4 GiB).
    pub cache_bytes: u64,
    /// 캐시에 남는 디코드 결과 한 장 상한(기본 256 MiB, 설정으로만 최대 1 GiB).
    pub max_buffer_bytes: u64,
    /// 이미지 픽셀 수 상한(기본이 최대).
    pub max_pixels: u64,
    /// 폴더 안 정렬 방식.
    pub sort: Sort,
    /// 최근 폴더·마지막으로 본 이미지를 기록하는가(끄면 기록·저장하지 않는다).
    pub recent_enabled: bool,
    /// 최근 폴더(새것이 앞).
    pub recent: Vec<PathBuf>,
    /// 폴더별 마지막으로 본 파일 이름(새것이 앞).
    pub last_seen: Vec<(PathBuf, String)>,
    /// 창 안쪽 크기(논리 픽셀).
    pub window: Option<(u32, u32)>,
    /// 보기 옵션(M3 2차). `dark_mode`·`background`는 위 필드가 맡고 여기 같은 이름의 값은 항상 기본값이다
    /// (`view_options`·`set_view_options`가 합친다).
    pub view: ViewOptions,
    /// 파일 관리(M8): 보관함·묶기 우선순위·외부 편집기.
    pub files: crate::fileops::FileSettings,
    /// 모니터 색공간 변환(`ColorMode::Display`)에 쓸 ICC 파일(M11 B3). 읽을 때는 모양만 본다. 내용 검증은 쓰는 곳(`color::load_display_profile`).
    pub display_profile: Option<PathBuf>,
    /// 일괄 변환의 크기 프리셋(M13 #L2, 최대 `MAX_PRESETS`개). 읽을 때 개수·이름·값을 다시 검사한다.
    pub convert_presets: Vec<crate::convert::ResizePreset>,
    /// 일괄 변환 대화상자의 마지막 옵션(M13b). 원본 삭제·덮어쓰기는 기억하지 않는다(늘 안전한 값에서 시작).
    pub convert_last: crate::convert::ConvertOptions,
    /// 슬라이드쇼 기본값(M14): 간격·반복·순서·애니메이션 대기·진행 막대. 읽을 때 간격은 범위로 깎는다.
    pub slideshow: crate::slideshow::SlideshowSettings,
    /// 단축키 사용자 지정(M15 #N1). 읽을 때 모르는 명령·충돌·예약 키는 버린다(`KeyOverrides::from_lines`).
    pub keys: crate::command::KeyOverrides,
    /// 종료 때 창 위치를 기억하는가(M15 #D7, 기본 켜짐). 끄면 위치를 저장하지도 복원하지도 않는다.
    pub remember_window: bool,
    /// 마지막 창 위치(논리 좌표, 음수 가능). 복원 때 `placement::fit_on_screens`로 화면 밖을 고친다.
    pub window_pos: Option<(i32, i32)>,
    /// 렌더러 선택(#D9). 바꾸면 다시 시작해야 적용된다. 이 운영체제에 없는 값은 읽을 때 자동으로.
    pub renderer: crate::placement::RendererChoice,
    /// 사용자가 추가한 이미지 확장자·무시할 확장자(#A9, 정규화·상한 적용).
    pub exts: crate::collection::ExtRules,
}

impl Default for Settings {
    fn default() -> Self {
        let l = Limits::default();
        Self {
            version: SETTINGS_VERSION,
            lang: None,
            dark_mode: true,
            background: None,
            zoom: ZoomMode::Fit,
            cache_bytes: 512 * MIB,
            max_buffer_bytes: l.max_buffer_bytes(),
            max_pixels: l.max_pixels(),
            sort: Sort::default(),
            recent_enabled: true,
            recent: Vec::new(),
            last_seen: Vec::new(),
            window: None,
            view: ViewOptions::default(),
            files: crate::fileops::FileSettings::default(),
            display_profile: None,
            convert_presets: Vec::new(),
            convert_last: crate::convert::ConvertOptions::new(crate::convert::OutFormat::Png),
            slideshow: crate::slideshow::SlideshowSettings::default(),
            keys: crate::command::KeyOverrides::default(),
            remember_window: true,
            window_pos: None,
            renderer: crate::placement::RendererChoice::Auto,
            exts: crate::collection::ExtRules::default(),
        }
    }
}

/// 정수 설정 값(음수 가능). 범위는 `ViewAdjust::clamp`가 깎는다.
fn parse_step(v: Option<&str>) -> i8 {
    let n = v.and_then(|t| t.parse::<i64>().ok()).unwrap_or(0);
    n.clamp(i64::from(i8::MIN), i64::from(i8::MAX)) as i8
}

fn parse_adjust<'a>(get: &impl Fn(&str) -> Option<&'a str>) -> ViewAdjust {
    let flag = |key: &str| get(key).and_then(parse_bool).unwrap_or(false);
    ViewAdjust {
        invert: flag("adjust_invert"),
        grayscale: flag("adjust_grayscale"),
        sepia: flag("adjust_sepia"),
        gamma_step: parse_step(get("adjust_gamma")),
        brightness: parse_step(get("adjust_brightness")),
        contrast: parse_step(get("adjust_contrast")),
        saturation: parse_step(get("adjust_saturation")),
        channel: get("adjust_channel")
            .and_then(Channel::parse)
            .unwrap_or_default(),
    }
    .clamp()
}

fn zoom_name(z: ZoomMode) -> &'static str {
    match z {
        ZoomMode::Actual => "actual",
        ZoomMode::FitWidth => "fit_width",
        ZoomMode::FitHeight => "fit_height",
        ZoomMode::Fit | ZoomMode::Custom => "fit",
    }
}

fn sort_name(k: SortKey) -> &'static str {
    match k {
        SortKey::Name => "name",
        SortKey::Date => "date",
        SortKey::Size => "size",
        SortKey::FileManager => "file_manager",
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" | "1" => Some(true),
        "false" | "off" | "no" | "0" => Some(false),
        _ => None,
    }
}

fn parse_color(v: &str) -> Option<[u8; 3]> {
    let hex = v.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// 줄 형식에 안전한 글자열인가(줄바꿈·탭·NUL 없음, 앞뒤 공백 없음, 길이 상한).
fn line_safe(s: &str) -> bool {
    // 방향 바꿈·제로폭 글자도 거부한다(표시 이름 위장).
    !s.is_empty()
        && !s.chars().any(crate::os_integration::unsafe_char)
        && s.len() <= MAX_PATH_BYTES
        && s.trim() == s
        && !s.contains(['\n', '\r', '\t', '\0'])
}

/// 경로를 설정 파일에 적을 수 있는가: UTF-8이고 줄 형식에 안전하다(손실 변환한 글자열을 경로로 되돌리지 않는다, S3).
fn path_text(p: &Path) -> Option<&str> {
    p.to_str().filter(|s| line_safe(s))
}

fn name_safe(s: &str) -> bool {
    line_safe(s) && !s.contains(['/', '\\'])
}

impl Settings {
    /// 텍스트에서 읽는다. 어떤 입력도 실패하지 않고 항목별로 기본값으로 복구한다.
    pub fn parse(text: &str) -> Self {
        Self::try_parse(text).unwrap_or_default()
    }

    /// 쓸 수 있는 파일이면 읽은 설정, 64 KiB 초과·버전 없음·불일치면 `None`(덮어쓰면 안 되는 파일).
    pub fn try_parse(text: &str) -> Option<Self> {
        let mut s = Self::default();
        if text.len() > MAX_TEXT_BYTES {
            return None;
        }
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let pairs: Vec<(&str, &str)> = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim(), v.trim()))
            .collect();
        let get = |key: &str| pairs.iter().rev().find(|(k, _)| *k == key).map(|(_, v)| *v);
        if get("version").and_then(|v| v.parse::<u32>().ok()) != Some(SETTINGS_VERSION) {
            return None; // 모르는 형식은 통째로 기본값
        }
        let num = |key: &str| get(key).and_then(|v| v.parse::<u64>().ok());
        if let Some(l) = get("lang") {
            s.lang = if l.eq_ignore_ascii_case("en") {
                Some(Lang::En)
            } else if l.eq_ignore_ascii_case("ko") {
                Some(Lang::Ko)
            } else {
                None
            };
        }
        if let Some(b) = get("dark_mode").and_then(parse_bool) {
            s.dark_mode = b;
        }
        s.background = get("background").and_then(parse_color);
        if let Some(z) = get("zoom") {
            s.zoom = match z {
                "actual" => ZoomMode::Actual,
                "fit_width" => ZoomMode::FitWidth,
                "fit_height" => ZoomMode::FitHeight,
                _ => ZoomMode::Fit,
            };
        }
        if let Some(v) = num("cache_bytes") {
            s.cache_bytes = v.clamp(CACHE_RANGE.0, CACHE_RANGE.1);
        }
        if let Some(v) = num("max_buffer_bytes") {
            s.max_buffer_bytes = v.clamp(1, ABSOLUTE_BUFFER_CAP);
        }
        if let Some(v) = num("max_pixels") {
            s.max_pixels = v.clamp(1, Limits::default().max_pixels());
        }
        if let Some(k) = get("sort") {
            s.sort.key = match k {
                "date" => SortKey::Date,
                "size" => SortKey::Size,
                "file_manager" => SortKey::FileManager,
                _ => SortKey::Name,
            };
        }
        if let Some(b) = get("sort_descending").and_then(parse_bool) {
            s.sort.descending = b;
        }
        if let Some(b) = get("recent_enabled").and_then(parse_bool) {
            s.recent_enabled = b;
        }
        if let Some((w, h)) = get("window").and_then(|v| v.split_once('x'))
            && let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>())
        {
            s.window = Some((
                w.clamp(WINDOW_RANGE.0, WINDOW_RANGE.1),
                h.clamp(WINDOW_RANGE.0, WINDOW_RANGE.1),
            ));
        }
        for (key, slot) in [
            ("stretch_small", &mut s.view.stretch_small),
            ("pause_at_fit", &mut s.view.pause_at_fit),
            ("center_large", &mut s.view.center_large),
            ("zoom_controls", &mut s.view.zoom_controls),
            ("scrollbars", &mut s.view.scrollbars),
            ("title_details", &mut s.view.title_details),
            ("spread", &mut s.view.spread),
            ("spread_rtl", &mut s.view.rtl),
            ("spread_cover_alone", &mut s.view.cover_alone),
            ("webtoon", &mut s.view.webtoon),
            ("meta_summary", &mut s.view.meta_summary),
            ("keep_sort", &mut s.view.keep_sort),
            ("watch_folder", &mut s.view.watch_folder),
            ("thumb_disk_cache", &mut s.view.thumb_disk_cache),
            ("thumb_strip", &mut s.view.thumb_strip),
            ("group_files", &mut s.view.group_files),
            ("remember_adjust", &mut s.view.remember_adjust),
        ] {
            if let Some(b) = get(key).and_then(parse_bool) {
                *slot = b;
            }
        }
        // 투명 처리: 옛 파일의 `checker = true`는 격자, 새 `alpha_mode`가 있으면 그것이 이긴다.
        if get("checker").and_then(parse_bool) == Some(true) {
            s.view.alpha = AlphaMode::Checker;
        }
        if let Some(m) = get("alpha_mode").and_then(AlphaMode::parse) {
            s.view.alpha = m;
        }
        if let Some(c) = get("alpha_solid").and_then(parse_color) {
            s.view.alpha_solid = c;
        }
        if let Some(f) = get("upscale").and_then(UpscaleFilter::parse) {
            s.view.upscale = f;
        }
        if let Some(v) = num("sharpen") {
            let (lo, hi) = SHARPEN_RANGE;
            s.view.sharpen = u8::try_from(v).unwrap_or(u8::MAX).clamp(lo, hi);
        }
        if let Some(m) = get("color_mode").and_then(ColorMode::parse) {
            s.view.color_mode = m;
        }
        // 보기 처리는 "기억" 옵션이 켜진 파일에서만 읽는다(꺼져 있으면 파일에 값이 있어도 무시: 세션 값).
        if s.view.remember_adjust {
            s.view.adjust = parse_adjust(&get);
        }
        if let Some(c) = get("checker_light").and_then(parse_color) {
            s.view.checker_light = c;
        }
        if let Some(c) = get("checker_dark").and_then(parse_color) {
            s.view.checker_dark = c;
        }
        if let Some(e) = get("name_encoding").and_then(crate::archive::NameEncoding::parse) {
            s.view.name_encoding = e;
        }
        // 웹툰 간격·폭 배율은 범위 안으로 맞춘다(범위 밖·잘못된 값은 기본값 그대로).
        if let Some(v) = num("webtoon_gap") {
            s.view.webtoon_gap = u16::try_from(v)
                .unwrap_or(u16::MAX)
                .min(crate::view::WEBTOON_GAP_MAX);
        }
        if let Some(v) = num("webtoon_width") {
            let (lo, hi) = crate::view::WEBTOON_WIDTH_RANGE;
            s.view.webtoon_width = u16::try_from(v).unwrap_or(u16::MAX).clamp(lo, hi);
        }
        // 휠 속도는 허용 단계 중 가장 가까운 값으로.
        if let Some(v) = num("wheel_percent") {
            let v = u16::try_from(v).unwrap_or(u16::MAX);
            s.view.wheel_percent = WHEEL_PERCENTS
                .iter()
                .copied()
                .min_by_key(|p| p.abs_diff(v))
                .unwrap_or(100);
        }
        s.display_profile = get("display_profile")
            .filter(|v| line_safe(v) && Path::new(v).is_absolute())
            .map(PathBuf::from);
        s.slideshow = crate::slideshow::SlideshowSettings::parse(&get);
        s.keys = crate::command::KeyOverrides::from_lines(
            pairs.iter().filter(|(k, _)| *k == "bind").map(|(_, v)| *v),
        );
        if let Some(b) = get("remember_window").and_then(parse_bool) {
            s.remember_window = b;
        }
        s.window_pos = get("window_pos")
            .and_then(crate::placement::parse_pos)
            .filter(|_| s.remember_window);
        s.renderer = get("renderer")
            .and_then(crate::placement::RendererChoice::parse)
            .filter(|r| r.supported_on(Os::current()))
            .unwrap_or_default();
        s.exts = crate::collection::ExtRules::parse(
            get("extra_ext").unwrap_or(""),
            get("ignore_ext").unwrap_or(""),
        );
        s.parse_files(&pairs);
        s.parse_presets(&pairs);
        s.parse_convert_last(&pairs);
        // 기록은 끄면 읽어도 버린다(끈 사용자의 낡은 파일에서도 경로가 되살아나지 않는다).
        if s.recent_enabled {
            for (k, v) in &pairs {
                match *k {
                    "recent" if line_safe(v) && s.recent.len() < MAX_RECENT => {
                        let p = PathBuf::from(v);
                        if !s.recent.contains(&p) {
                            s.recent.push(p);
                        }
                    }
                    "last_seen" if s.last_seen.len() < MAX_LAST_SEEN => {
                        if let Some((dir, name)) = v.split_once('\t') {
                            let folder = PathBuf::from(dir);
                            if line_safe(dir)
                                && name_safe(name)
                                && !s.last_seen.iter().any(|(d, _)| *d == folder)
                            {
                                s.last_seen.push((folder, name.to_owned()));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(s)
    }

    /// 읽은 뒤(`base`) 다른 프로세스가 파일(`disk`)에서 바꾼 필드를, 우리가 안 바꿨을 때만 가져온다.
    /// 기록 목록은 우리가 안 바꿨으면 남의 것, 바꿨으면 우리 것 뒤에 남의 항목을 합친다.
    pub fn merge_external(&mut self, base: &Self, disk: &Self) {
        fn take<T: PartialEq + Clone>(mine: &mut T, base: &T, disk: &T) {
            if mine == base && disk != base {
                *mine = disk.clone();
            }
        }
        take(&mut self.lang, &base.lang, &disk.lang);
        take(&mut self.dark_mode, &base.dark_mode, &disk.dark_mode);
        take(&mut self.background, &base.background, &disk.background);
        take(&mut self.zoom, &base.zoom, &disk.zoom);
        take(&mut self.cache_bytes, &base.cache_bytes, &disk.cache_bytes);
        take(
            &mut self.max_buffer_bytes,
            &base.max_buffer_bytes,
            &disk.max_buffer_bytes,
        );
        take(&mut self.max_pixels, &base.max_pixels, &disk.max_pixels);
        take(&mut self.sort, &base.sort, &disk.sort);
        take(
            &mut self.recent_enabled,
            &base.recent_enabled,
            &disk.recent_enabled,
        );
        take(&mut self.window, &base.window, &disk.window);
        take(&mut self.view, &base.view, &disk.view);
        take(&mut self.slideshow, &base.slideshow, &disk.slideshow);
        take(&mut self.keys, &base.keys, &disk.keys);
        take(
            &mut self.remember_window,
            &base.remember_window,
            &disk.remember_window,
        );
        take(&mut self.window_pos, &base.window_pos, &disk.window_pos);
        take(&mut self.renderer, &base.renderer, &disk.renderer);
        take(&mut self.exts, &base.exts, &disk.exts);
        take(&mut self.files, &base.files, &disk.files);
        take(
            &mut self.convert_last,
            &base.convert_last,
            &disk.convert_last,
        );
        take(
            &mut self.convert_presets,
            &base.convert_presets,
            &disk.convert_presets,
        );
        take(
            &mut self.display_profile,
            &base.display_profile,
            &disk.display_profile,
        );
        if self.recent == base.recent {
            self.recent.clone_from(&disk.recent);
        } else {
            let extra: Vec<_> = disk
                .recent
                .iter()
                .filter(|p| !self.recent.contains(p))
                .cloned()
                .collect();
            self.recent.extend(extra);
            self.recent.truncate(MAX_RECENT);
        }
        if self.last_seen == base.last_seen {
            self.last_seen.clone_from(&disk.last_seen);
        } else {
            let extra: Vec<_> = disk
                .last_seen
                .iter()
                .filter(|(d, _)| !self.last_seen.iter().any(|(m, _)| m == d))
                .cloned()
                .collect();
            self.last_seen.extend(extra);
            self.last_seen.truncate(MAX_LAST_SEEN);
        }
    }

    /// 파일에 적을 텍스트. 적을 수 없는 경로(비 UTF-8·줄바꿈 포함)는 건너뛰고, 전체가 `MAX_TEXT_BYTES`를 넘지 않게
    /// 최근 폴더·마지막 본 파일 목록을 뒤(오래된 것)부터 줄인다(설정 값은 줄이지 않는다).
    pub fn to_text(&self) -> String {
        let mut out = format!("# tailview settings\nversion = {SETTINGS_VERSION}\n");
        let mut line = |k: &str, v: String| out.push_str(&format!("{k} = {v}\n"));
        match self.lang {
            Some(Lang::En) => line("lang", "en".into()),
            Some(Lang::Ko) => line("lang", "ko".into()),
            None => {}
        }
        line("dark_mode", self.dark_mode.to_string());
        if let Some([r, g, b]) = self.background {
            line("background", format!("#{r:02x}{g:02x}{b:02x}"));
        }
        line("zoom", zoom_name(self.zoom).into());
        line("cache_bytes", self.cache_bytes.to_string());
        line("max_buffer_bytes", self.max_buffer_bytes.to_string());
        line("max_pixels", self.max_pixels.to_string());
        line("sort", sort_name(self.sort.key).into());
        line("sort_descending", self.sort.descending.to_string());
        line("recent_enabled", self.recent_enabled.to_string());
        if let Some((w, h)) = self.window {
            line("window", format!("{w}x{h}"));
        }
        let v = &self.view;
        for (key, on) in [
            ("stretch_small", v.stretch_small),
            ("pause_at_fit", v.pause_at_fit),
            ("center_large", v.center_large),
            ("zoom_controls", v.zoom_controls),
            ("scrollbars", v.scrollbars),
            ("title_details", v.title_details),
            ("spread", v.spread),
            ("spread_rtl", v.rtl),
            ("spread_cover_alone", v.cover_alone),
            ("webtoon", v.webtoon),
            ("meta_summary", v.meta_summary),
            ("keep_sort", v.keep_sort),
            ("watch_folder", v.watch_folder),
            ("thumb_disk_cache", v.thumb_disk_cache),
            ("thumb_strip", v.thumb_strip),
            ("group_files", v.group_files),
            ("remember_adjust", v.remember_adjust),
        ] {
            line(key, on.to_string());
        }
        for (key, [r, g, b]) in [
            ("checker_light", v.checker_light),
            ("checker_dark", v.checker_dark),
        ] {
            line(key, format!("#{r:02x}{g:02x}{b:02x}"));
        }
        line("alpha_mode", v.alpha.as_str().to_owned());
        let [r, g, b] = v.alpha_solid;
        line("alpha_solid", format!("#{r:02x}{g:02x}{b:02x}"));
        line("upscale", v.upscale.as_str().to_owned());
        line("sharpen", v.sharpen.to_string());
        line("color_mode", v.color_mode.as_str().to_owned());
        if v.remember_adjust {
            let a = &v.adjust;
            line("adjust_invert", a.invert.to_string());
            line("adjust_grayscale", a.grayscale.to_string());
            line("adjust_sepia", a.sepia.to_string());
            line("adjust_gamma", a.gamma_step.to_string());
            line("adjust_brightness", a.brightness.to_string());
            line("adjust_contrast", a.contrast.to_string());
            line("adjust_saturation", a.saturation.to_string());
            line("adjust_channel", a.channel.as_str().to_owned());
        }
        line("wheel_percent", v.wheel_percent.to_string());
        line("webtoon_gap", v.webtoon_gap.to_string());
        line("webtoon_width", v.webtoon_width.to_string());
        line("name_encoding", v.name_encoding.as_str().to_owned());
        if let Some(t) = self.display_profile.as_deref().and_then(path_text) {
            line("display_profile", t.to_owned());
        }
        line("remember_window", self.remember_window.to_string());
        if let Some((x, y)) = self.window_pos.filter(|_| self.remember_window) {
            line("window_pos", format!("{x},{y}"));
        }
        line("renderer", self.renderer.as_str().to_owned());
        if !self.exts.extra().is_empty() {
            line("extra_ext", self.exts.extra_text());
        }
        if !self.exts.ignore().is_empty() {
            line("ignore_ext", self.exts.ignore_text());
        }
        self.slideshow
            .write(&mut |k, v| out.push_str(&format!("{k} = {v}\n")));
        for l in self.keys.to_lines() {
            out.push_str(&format!("bind = {l}\n"));
        }
        self.files_text(&mut out);
        self.presets_text(&mut out);
        self.convert_last_text(&mut out);
        if self.recent_enabled {
            let history = self
                .recent
                .iter()
                .take(MAX_RECENT)
                .filter_map(|p| path_text(p).map(|t| ("recent", t.to_owned())))
                .chain(
                    self.last_seen
                        .iter()
                        .take(MAX_LAST_SEEN)
                        .filter_map(|(dir, name)| {
                            let d = path_text(dir).filter(|_| name_safe(name))?;
                            Some(("last_seen", format!("{d}\t{name}")))
                        }),
                );
            for (k, v) in history {
                // 한 줄이라도 넘치면 그 목록의 나머지는 건너뛴다(뒤쪽이 더 오래된 것).
                if out.len() + k.len() + v.len() + 4 > MAX_TEXT_BYTES {
                    break;
                }
                out.push_str(&format!("{k} = {v}\n"));
            }
        }
        out
    }

    /// 파일 관리 설정을 읽는다. 값은 쓰기 전에 다시 확인하므로 여기서는 모양만 본다(절대 경로·길이·줄 안전).
    fn parse_files(&mut self, pairs: &[(&str, &str)]) {
        use crate::editor::{EditorEntry, MAX_EDITORS};
        let f = &mut self.files;
        for (i, slot) in f.library.iter_mut().enumerate() {
            let key = format!("library_{}", i + 1);
            let dir = pairs.iter().rev().find(|(k, _)| *k == key).map(|(_, v)| *v);
            *slot = dir
                .filter(|v| line_safe(v) && Path::new(v).is_absolute())
                .map(PathBuf::from);
        }
        let get = |key: &str| pairs.iter().rev().find(|(k, _)| *k == key).map(|(_, v)| *v);
        f.library_move = get("library_mode") == Some("move");
        let prio = get("group_priority").map(crate::group::parse_priority);
        if let Some(p) = prio.filter(|p| !p.is_empty()) {
            f.group_priority = p;
        }
        for (k, v) in pairs {
            if *k != "editor" || f.editors.len() >= MAX_EDITORS {
                continue;
            }
            let mut it = v.splitn(3, '\t');
            // 끝의 빈 인자는 값 다듬기(`trim`)에서 사라질 수 있다.
            if let (Some(name), Some(exe)) = (it.next(), it.next())
                && line_safe(name)
                && line_safe(exe)
            {
                f.editors.push(EditorEntry {
                    name: name.to_owned(),
                    exe: PathBuf::from(exe),
                    args: it.next().unwrap_or("").to_owned(),
                });
            }
        }
    }

    /// 파일 관리 설정 줄들(적을 수 없는 값은 건너뛴다).
    fn files_text(&self, out: &mut String) {
        let f = &self.files;
        for (i, dir) in f.library.iter().enumerate() {
            if let Some(t) = dir.as_deref().and_then(path_text) {
                out.push_str(&format!("library_{} = {t}\n", i + 1));
            }
        }
        out.push_str(&format!(
            "library_mode = {}\n",
            if f.library_move { "move" } else { "copy" }
        ));
        out.push_str(&format!(
            "group_priority = {}\n",
            f.group_priority.join(",")
        ));
        for e in f.editors.iter().take(crate::editor::MAX_EDITORS) {
            let exe = path_text(&e.exe);
            let args_ok = !e.args.chars().any(char::is_control);
            if let Some(exe) = exe.filter(|_| line_safe(&e.name) && args_ok) {
                out.push_str(&format!("editor = {}\t{exe}\t{}\n", e.name, e.args));
            }
        }
    }

    /// 크기 프리셋 줄(`resize_preset = 이름<TAB>폭<TAB>높이<TAB>fit|max`)을 읽는다. 검사를 통과하지 못한 줄·같은 이름(대소문자
    /// 무시)·상한을 넘는 줄은 버린다.
    fn parse_presets(&mut self, pairs: &[(&str, &str)]) {
        use crate::convert::{MAX_PRESETS, PresetMode, ResizePreset};
        for (k, v) in pairs {
            if *k != "resize_preset" || self.convert_presets.len() >= MAX_PRESETS {
                continue;
            }
            let f: Vec<&str> = v.split('\t').collect();
            let Ok([name, w, h, mode]) = <[&str; 4]>::try_from(f) else {
                continue;
            };
            let mode = match mode {
                "fit" => PresetMode::Fit,
                "max" => PresetMode::MaxSide,
                _ => continue,
            };
            let (Ok(width), Ok(height)) = (w.parse::<u32>(), h.parse::<u32>()) else {
                continue;
            };
            let p = ResizePreset {
                name: name.to_owned(),
                width,
                height,
                mode,
            };
            let dup = self
                .convert_presets
                .iter()
                .any(|q| q.name.trim().to_lowercase() == p.name.trim().to_lowercase());
            if line_safe(name) && p.validate().is_ok() && !dup {
                self.convert_presets.push(p);
            }
        }
    }

    /// 크기 프리셋 줄들(줄 형식을 깨는 이름·검사를 통과 못 하는 값은 적지 않는다).
    fn presets_text(&self, out: &mut String) {
        use crate::convert::{MAX_PRESETS, PresetMode};
        for p in self.convert_presets.iter().take(MAX_PRESETS) {
            if line_safe(&p.name) && p.validate().is_ok() {
                let mode = if p.mode == PresetMode::Fit {
                    "fit"
                } else {
                    "max"
                };
                out.push_str(&format!(
                    "resize_preset = {}\t{}\t{}\t{mode}\n",
                    p.name, p.width, p.height
                ));
            }
        }
    }

    /// 뷰어에 꽂을 보기 옵션(다크 모드·배경은 이 구조체의 필드에서).
    pub fn view_options(&self) -> ViewOptions {
        ViewOptions {
            dark_mode: self.dark_mode,
            background: self.background,
            borderless: false,
            ..self.view
        }
    }

    /// 뷰어의 보기 옵션을 설정에 옮긴다(바뀌었으면 `true`). 테두리 숨김은 저장하지 않는다.
    pub fn set_view_options(&mut self, o: &ViewOptions) -> bool {
        let before = (self.dark_mode, self.background, self.view);
        self.dark_mode = o.dark_mode;
        self.background = o.background;
        // `view`의 다크 모드·배경은 쓰지 않는 자리라 기본값으로 둔다(위 필드가 맡는다: 같은 값이 둘로 갈리지 않게).
        let unused = ViewOptions::default();
        self.view = ViewOptions {
            dark_mode: unused.dark_mode,
            background: unused.background,
            borderless: false,
            // 보기 처리는 세션 값: "기억"을 켠 때만 저장한다(D-164).
            adjust: if o.remember_adjust {
                o.adjust
            } else {
                ViewAdjust::default()
            },
            ..*o
        };
        before != (self.dark_mode, self.background, self.view)
    }

    /// 이 설정이 만드는 입력 상한.
    pub fn limits(&self) -> Limits {
        Limits::default()
            .lower_max_pixels(self.max_pixels)
            .with_user_buffer_cap(self.max_buffer_bytes)
    }

    /// 폴더를 최근 폴더 맨 앞에 올린다(중복 제거, 상한 적용). 기록을 끄면 아무것도 하지 않는다.
    pub fn remember_folder(&mut self, folder: &Path) {
        if !self.recent_enabled || path_text(folder).is_none() {
            return;
        }
        self.recent.retain(|p| p != folder);
        self.recent.insert(0, folder.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }

    /// 폴더에서 마지막으로 본 파일 이름을 기록한다(새것이 앞, 상한 적용). 기록을 끄면 아무것도 하지 않는다.
    pub fn remember_seen(&mut self, folder: &Path, file_name: &str) {
        if !self.recent_enabled || path_text(folder).is_none() || !name_safe(file_name) {
            return;
        }
        self.last_seen.retain(|(d, _)| d != folder);
        self.last_seen
            .insert(0, (folder.to_path_buf(), file_name.to_owned()));
        self.last_seen.truncate(MAX_LAST_SEEN);
    }

    /// 폴더에서 마지막으로 본 파일 이름.
    pub fn last_seen_in(&self, folder: &Path) -> Option<&str> {
        self.last_seen
            .iter()
            .find(|(d, _)| d == folder)
            .map(|(_, n)| n.as_str())
    }

    /// 기록 끄기/켜기. 끄면 지금까지의 기록도 지운다.
    pub fn set_recent_enabled(&mut self, on: bool) {
        self.recent_enabled = on;
        if !on {
            self.recent.clear();
            self.last_seen.clear();
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_convert;
#[cfg(test)]
mod tests_keys;
#[cfg(test)]
mod tests_transfer;
