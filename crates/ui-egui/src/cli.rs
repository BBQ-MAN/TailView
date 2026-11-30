//! 명령줄 인자와 표시 언어 결정. egui를 모르므로 단위 테스트가 쉽다.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{OnceLock, mpsc};
use std::time::Duration;
use tailview_core::{Lang, Settings};

/// 해석한 명령줄.
#[cfg_attr(not(feature = "control"), derive(Default))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Args {
    /// 처음에 열 파일 또는 폴더(첫 위치 인자만 쓴다).
    pub open: Option<PathBuf>,
    /// 알 수 없는 `--` 옵션(stderr에 알리고 무시한다).
    pub unknown: Vec<String>,
    /// 슬라이드쇼·키오스크 옵션(M14).
    pub show: ShowArgs,
    /// 사용법 오류(있으면 창을 열지 않고 종료 코드 2로 끝낸다).
    pub usage_error: Option<UsageError>,
    /// `--export-settings <파일>`·`--import-settings <파일>`: 창 없이 끝내는 설정 작업(M15 #N2).
    pub settings_task: Option<SettingsTask>,
    /// `--pos X,Y`·`--size W,H`: 이번 실행의 창 위치·크기(저장된 값보다 우선, 설정에는 쓰지 않는다, #A2).
    pub pos: Option<(i32, i32)>,
    pub size: Option<(u32, u32)>,
    /// `--renderer auto|metal|dx12|vulkan|gl`: 이번 실행의 렌더러(설정보다 우선, 이 운영체제에 없는 값은 사용법 오류, #D9).
    pub renderer: Option<tailview_core::RendererChoice>,
    /// `--convert`: 첫 이미지가 뜨면 일괄 변환 대화상자를 연다(파일 연결·우클릭 "변환…" 항목이 쓴다, #N3).
    pub convert: bool,
    /// `--control`: 제어 채널을 켠다.
    #[cfg(feature = "control")]
    pub control: bool,
    /// `--bench-open <파일>`: 열기 시간을 JSON 한 줄로 내고 끝낸다.
    #[cfg(feature = "control")]
    pub bench_open: Option<PathBuf>,
    /// `--bench-empty`: 빈 창의 첫 프레임 시간을 JSON 한 줄로 내고 끝낸다.
    #[cfg(feature = "control")]
    pub bench_empty: bool,
    /// `--bench-flip <폴더>`: 폴더를 넘기며 넘김 지연을 JSON 한 줄로 내고 끝낸다(P3·P4).
    #[cfg(feature = "control")]
    pub bench_flip: Option<PathBuf>,
    /// `--count <N>`: 넘김 횟수(기본 100).
    #[cfg(feature = "control")]
    pub flip_count: u32,
    /// `--interval-ms <N>`: 넘김 간격(기본 100 ms).
    #[cfg(feature = "control")]
    pub flip_interval_ms: u64,
    /// `--no-prefetch`: 이웃 미리 디코드를 끈다(P4 미적중 측정).
    #[cfg(feature = "control")]
    pub no_prefetch: bool,
    /// `--bench-scroll <폴더>`: 웹툰으로 연속 스크롤하며 프레임 시간·화면 채움을 JSON 한 줄로 내고 끝낸다(P9).
    #[cfg(feature = "control")]
    pub bench_scroll: Option<PathBuf>,
    /// `--seconds <N>`: 스크롤 시간(기본 30 s).
    #[cfg(feature = "control")]
    pub scroll_seconds: u64,
    /// `--speed <N>`: 스크롤 속도(논리 px/s, 기본 3000).
    #[cfg(feature = "control")]
    pub scroll_speed: u64,
    /// `--bench-thumbs <폴더>`: 썸네일 격자가 보이는 영역을 채우는 시간·스크롤 프레임 시간·디스크 캐시 적중 재열기를 JSON 한 줄로 내고
    /// 끝낸다(P8). 디스크 캐시는 벤치가 임시 폴더에 새로 만든다.
    #[cfg(feature = "control")]
    pub bench_thumbs: Option<PathBuf>,
    /// `--picker`: 폴더가 열리면 파일 선택창(썸네일 격자)을 연다(스크린샷용, 제어 채널 빌드만).
    #[cfg(feature = "control")]
    pub picker: bool,
    /// `--meta-tab <exif|xmp|prompt>`: 시작하면 사진 정보 창을 그 탭으로 연다(스크린샷용, 제어 채널 빌드만).
    #[cfg(feature = "control")]
    pub meta_tab: Option<tailview_core::MetaTab>,
    /// `--ui <rename|delete|bookmarks|settings|convert|…>`: 이미지가 뜨면 그 창·대화를 한 번 연다(스크린샷용, 제어 채널 빌드만).
    /// 파일을 바꾸는 창은 원격 명령이 아니므로(D-43) 시작 인자로만 연다.
    #[cfg(feature = "control")]
    pub ui_shot: Option<String>,
}

#[cfg(feature = "control")]
impl Default for Args {
    fn default() -> Self {
        Self {
            open: None,
            unknown: Vec::new(),
            show: ShowArgs::default(),
            usage_error: None,
            settings_task: None,
            pos: None,
            size: None,
            renderer: None,
            convert: false,
            control: false,
            bench_open: None,
            bench_empty: false,
            bench_flip: None,
            flip_count: 100,
            flip_interval_ms: 100,
            no_prefetch: false,
            bench_scroll: None,
            bench_thumbs: None,
            picker: false,
            scroll_seconds: 30,
            scroll_speed: 3000,
            meta_tab: None,
            ui_shot: None,
        }
    }
}

/// 창 없이 끝내는 설정 작업(M15).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsTask {
    Export(PathBuf),
    Import(PathBuf),
}

/// 슬라이드쇼·키오스크 명령줄 옵션(M14). 설정 파일을 바꾸지 않는 이번 실행만의 값이다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShowArgs {
    /// `--slideshow`: 첫 이미지가 뜨면 슬라이드쇼를 시작한다.
    pub slideshow: bool,
    /// `--kiosk`: 전체 화면·자동 시작·커서 숨김·컨트롤 없음·대부분의 명령 막힘(전시용). 설정 파일은 읽기만 하고 쓰지 않는다.
    pub kiosk: bool,
    /// `--interval <초>`: 0.1초 단위로 반올림한 값(0.1~600).
    pub interval_tenths: Option<u16>,
    /// `--random`: 무작위 순서.
    pub random: bool,
    /// `--no-loop`: 끝에서 멈춘다(반복하지 않는다).
    pub no_loop: bool,
}

impl ShowArgs {
    /// 슬라이드쇼를 시작할 실행인가.
    pub fn autostart(&self) -> bool {
        self.slideshow || self.kiosk
    }

    /// 저장된 설정 위에 이번 실행의 옵션을 얹는다(저장하지 않는다).
    pub fn apply(
        &self,
        base: tailview_core::slideshow::SlideshowSettings,
    ) -> tailview_core::slideshow::SlideshowSettings {
        tailview_core::slideshow::SlideshowSettings {
            interval_tenths: self.interval_tenths.unwrap_or(base.interval_tenths),
            looping: base.looping && !self.no_loop,
            order: if self.random {
                tailview_core::slideshow::Order::Random
            } else {
                base.order
            },
            ..base
        }
    }
}

/// 명령줄 사용법 오류. 사용자가 적은 값은 화면에 낼 때 제어 문자를 이스케이프한다(`usage_message`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageError {
    /// `--interval` 뒤에 값이 없다.
    IntervalMissing,
    /// 숫자가 아니거나 0.1~600초 밖이다(적은 값 그대로).
    IntervalBad(String),
    /// 이 옵션은 `--slideshow`나 `--kiosk`와 함께일 때만 뜻이 있다.
    Requires(&'static str),
    /// `--kiosk`에 보여 줄 경로가 없다.
    KioskNeedsPath,
    /// 값을 받는 옵션 뒤에 값이 없다.
    OptionMissing(&'static str),
    /// 값이 올바르지 않다(적은 값 그대로).
    OptionBad(&'static str, String),
    /// 함께 쓸 수 없는 두 옵션.
    OnlyOne(&'static str, &'static str),
}

/// 화면·터미널에 내도 안전하게: 제어 문자·방향 바꿈 문자를 `\x1b`·`\u{202e}` 꼴로 바꾼다.
pub fn escape_control(text: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control()
                || ('\u{200e}'..='\u{200f}').contains(&c)
                || ('\u{202a}'..='\u{202e}').contains(&c)
                || ('\u{2066}'..='\u{2069}').contains(&c) =>
            {
                if (c as u32) < 0x100 {
                    let _ = write!(out, "\\x{:02x}", c as u32);
                } else {
                    let _ = write!(out, "\\u{{{:x}}}", c as u32);
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// 사용법 오류를 사람이 읽는 두 줄(오류 + 사용법)로.
pub fn usage_message(lang: Lang, error: &UsageError) -> String {
    use tailview_core::{MsgKey, text, tr};
    let first = match error {
        UsageError::IntervalMissing => text(lang, MsgKey::UsageIntervalMissing).to_owned(),
        UsageError::IntervalBad(v) => tr(
            lang,
            MsgKey::UsageIntervalBad,
            &[("value", &escape_control(v))],
        ),
        UsageError::Requires(flag) => tr(lang, MsgKey::UsageRequires, &[("flag", flag)]),
        UsageError::KioskNeedsPath => text(lang, MsgKey::UsageKioskPath).to_owned(),
        UsageError::OptionMissing(flag) => tr(lang, MsgKey::UsageOptionMissing, &[("flag", flag)]),
        UsageError::OptionBad(flag, v) => tr(
            lang,
            MsgKey::UsageOptionBad,
            &[("flag", flag), ("value", &escape_control(v))],
        ),
        UsageError::OnlyOne(a, b) => tr(lang, MsgKey::UsageOnlyOne, &[("a", a), ("b", b)]),
    };
    format!("tailview: {first}\n{}", text(lang, MsgKey::UsageLine))
}

impl Args {
    /// 벤치 실행인가. 벤치는 사용자 설정을 읽지도 쓰지도 않는다(마지막으로 본 이미지 복원이 넘김 횟수를 깎고,
    /// 벤치 폴더가 사용자의 최근 폴더에 남는다).
    pub fn is_bench(&self) -> bool {
        #[cfg(feature = "control")]
        {
            self.bench_open.is_some()
                || self.bench_empty
                || self.bench_flip.is_some()
                || self.bench_scroll.is_some()
                || self.bench_thumbs.is_some()
        }
        #[cfg(not(feature = "control"))]
        {
            false
        }
    }
}

/// 이 실행이 사용자 설정과 떨어져야 하는가: 제어 채널(`--control`)과 벤치. 스크립트·평가가 사용자 설정(마지막 본
/// 이미지·최근 폴더)을 읽거나 더럽히지 않게 한다.
impl Args {
    pub fn is_isolated(&self) -> bool {
        #[cfg(feature = "control")]
        {
            self.control || self.is_bench()
        }
        #[cfg(not(feature = "control"))]
        {
            false
        }
    }
}

/// 시작 때 설정과 저장 폴더를 정한다(`main`이 쓴다). 격리 실행은 사용자 설정 폴더를 읽지도 쓰지도 않고
/// `TAILVIEW_SETTINGS_DIR`가 있으면 그 폴더만 쓴다(없으면 기본값·저장 없음). 일반 실행은 OS 설정 폴더이며, 쓸 수 없는
/// 파일은 `.bak`으로 옮기고 못 옮기면 저장 폴더를 `None`으로 줘 그 세션 저장을 끈다. 경로는 어디에도 찍지 않는다.
pub fn session_settings(
    args: &Args,
    env: &dyn Fn(&str) -> Option<OsString>,
) -> (Settings, Option<PathBuf>) {
    let os = tailview_core::Os::current();
    // 벤치는 같은 폴더를 반복 실행하므로 폴더가 지정돼도 아무것도 읽지 않는다(마지막 본 이미지 복원이 넘김 횟수를 깎는다).
    let dir = if args.is_bench() {
        None
    } else if args.is_isolated() {
        tailview_core::settings_dir_override(os, env)
    } else {
        tailview_core::settings_dir_for(os, env)
    };
    let Some(dir) = dir else {
        return (Settings::default(), None);
    };
    let (settings, can_save) = tailview_core::load_session(&dir);
    (settings, can_save.then_some(dir))
}

/// 값을 받는 벤치 옵션이 다음 인자를 기다리는 중.
#[cfg(feature = "control")]
#[derive(Clone, Copy)]
enum Awaiting {
    BenchOpen,
    BenchFlip,
    BenchScroll,
    BenchThumbs,
    Count,
    Interval,
    Seconds,
    Speed,
    MetaTab,
    UiShot,
}

/// 값을 받는 옵션(M15).
#[derive(Clone, Copy)]
enum Want {
    Export,
    Import,
    Pos,
    Size,
    Renderer,
}

impl Want {
    fn from_flag(flag: &str) -> Option<Self> {
        [
            Self::Export,
            Self::Import,
            Self::Pos,
            Self::Size,
            Self::Renderer,
        ]
        .into_iter()
        .find(|w| w.flag() == flag)
    }

    fn flag(self) -> &'static str {
        match self {
            Self::Export => "--export-settings",
            Self::Import => "--import-settings",
            Self::Pos => "--pos",
            Self::Size => "--size",
            Self::Renderer => "--renderer",
        }
    }

    /// 값 `arg`를 `out`에 넣는다. 틀린 값은 사용법 오류(첫 오류만 남긴다).
    fn apply(self, arg: &OsString, out: &mut Args) {
        let flag = self.flag();
        let text = arg.to_str();
        let bad = |out: &mut Args| {
            out.usage_error.get_or_insert(UsageError::OptionBad(
                flag,
                arg.to_string_lossy().into_owned(),
            ));
        };
        match self {
            Self::Export | Self::Import => {
                if arg.is_empty() {
                    return bad(out);
                }
                let path = PathBuf::from(arg);
                let task = if matches!(self, Self::Export) {
                    SettingsTask::Export(path)
                } else {
                    SettingsTask::Import(path)
                };
                if out.settings_task.is_some() {
                    out.usage_error.get_or_insert(UsageError::OnlyOne(
                        "--export-settings",
                        "--import-settings",
                    ));
                }
                out.settings_task = Some(task);
            }
            Self::Pos => match text.and_then(tailview_core::parse_pos) {
                Some(p) => out.pos = Some(p),
                None => bad(out),
            },
            Self::Size => match text.and_then(tailview_core::parse_size) {
                Some(s) => out.size = Some(s),
                None => bad(out),
            },
            Self::Renderer => {
                let choice = text
                    .and_then(tailview_core::RendererChoice::parse)
                    .filter(|c| c.supported_on(tailview_core::Os::current()));
                match choice {
                    Some(c) => out.renderer = Some(c),
                    None => bad(out),
                }
            }
        }
    }
}

/// 설정 작업을 실행한다(창 없음). `(종료 코드, 출력 문구)`: 0 성공, 1 실패. 문구에는 경로·파일 이름을 넣지 않는다(이름의 제어 문자 걱정이
/// 없다). 내보내기는 이미 있는 파일을 덮어쓰지 않는다. 설정 폴더는 `env`로 주입한다.
pub fn run_settings_task(
    task: &SettingsTask,
    env: &dyn Fn(&str) -> Option<OsString>,
    lang: Lang,
) -> (u8, String) {
    use tailview_core::{MsgKey, text, tr};
    let dir = tailview_core::settings_dir_for(tailview_core::Os::current(), env);
    let ok = |key| Ok(text(lang, key).to_owned());
    // 내보낼 설정은 저장된 설정 파일이다: 없거나 쓸 수 없으면 기본값을 조용히 내보내지 않고 오류로 끝낸다.
    let (result, fail_key) = match task {
        SettingsTask::Export(path) => (
            dir.as_deref()
                .ok_or(tailview_core::TransferError::Io)
                .and_then(tailview_core::load_for_export)
                .and_then(|current| {
                    tailview_core::export_settings_file(&current, path, false, false)
                })
                .and_then(|()| ok(MsgKey::PrefsExported)),
            MsgKey::PrefsExportFailed,
        ),
        SettingsTask::Import(path) => (
            match dir.as_deref() {
                Some(d) => {
                    let current = tailview_core::load_settings(d);
                    tailview_core::import_settings_file(d, &current, path)
                        .map(|done| done.message(lang))
                }
                None => Err(tailview_core::TransferError::Io),
            },
            MsgKey::PrefsImportFailed,
        ),
    };
    match result {
        Ok(message) => (0, message),
        Err(e) => (
            1,
            tr(lang, fail_key, &[("why", text(lang, e.reason_key()))]),
        ),
    }
}

/// 프로그램 이름을 뺀 인자 목록을 해석한다. `--` 뒤는 모두 경로다.
pub fn parse_args<I: IntoIterator<Item = OsString>>(args: I) -> Args {
    let mut out = Args::default();
    let mut only_paths = false;
    // `--interval` 바로 다음 인자가 그 값이다.
    let mut want_interval = false;
    // 값을 받는 M15 옵션(--export-settings 등) 바로 다음 인자가 그 값이다.
    let mut want: Option<Want> = None;
    // 값을 받는 벤치 옵션 바로 다음 인자가 그 값이다(잘못된 숫자는 기본값을 둔다).
    #[cfg(feature = "control")]
    let mut awaiting: Option<Awaiting> = None;
    for arg in args {
        #[cfg(feature = "control")]
        if let Some(what) = awaiting.take() {
            let number = arg.to_str().and_then(|t| t.parse::<u64>().ok());
            match what {
                Awaiting::BenchOpen => out.bench_open = Some(PathBuf::from(arg)),
                Awaiting::BenchFlip => out.bench_flip = Some(PathBuf::from(arg)),
                Awaiting::Count => {
                    out.flip_count = number
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|&n| n > 0)
                        .unwrap_or(out.flip_count);
                }
                Awaiting::Interval => out.flip_interval_ms = number.unwrap_or(out.flip_interval_ms),
                Awaiting::BenchScroll => out.bench_scroll = Some(PathBuf::from(arg)),
                Awaiting::BenchThumbs => out.bench_thumbs = Some(PathBuf::from(arg)),
                Awaiting::Seconds => {
                    out.scroll_seconds = number.filter(|&n| n > 0).unwrap_or(out.scroll_seconds);
                }
                Awaiting::Speed => {
                    out.scroll_speed = number.filter(|&n| n > 0).unwrap_or(out.scroll_speed);
                }
                Awaiting::UiShot => out.ui_shot = arg.to_str().map(str::to_owned),
                Awaiting::MetaTab => {
                    out.meta_tab = match arg.to_str() {
                        Some("xmp") => Some(tailview_core::MetaTab::Xmp),
                        Some("prompt") => Some(tailview_core::MetaTab::Prompt),
                        _ => Some(tailview_core::MetaTab::Exif),
                    };
                }
            }
            continue;
        }
        if let Some(w) = want.take() {
            w.apply(&arg, &mut out);
            continue;
        }
        if std::mem::take(&mut want_interval) {
            // 숫자(0.1~600초)가 아니면 깎지 않고 사용법 오류다.
            let secs = arg
                .to_str()
                .and_then(|t| t.trim().parse::<f64>().ok())
                .filter(|v| tailview_core::slideshow::secs_in_range(*v));
            match secs {
                Some(v) => {
                    out.show.interval_tenths = Some(tailview_core::slideshow::tenths_from_secs(v))
                }
                None => {
                    out.usage_error
                        .get_or_insert(UsageError::IntervalBad(arg.to_string_lossy().into_owned()));
                }
            }
            continue;
        }
        let flag = if only_paths { None } else { arg.to_str() };
        // `--옵션=값` 꼴도 값을 받는 M15 옵션은 같게 읽는다(읽지 않고 창을 열어 설정을 건드리는 일을 막는다).
        if let Some((w, value)) = flag
            .and_then(|f| f.split_once('='))
            .and_then(|(name, value)| Some((Want::from_flag(name)?, value)))
        {
            w.apply(&OsString::from(value), &mut out);
            continue;
        }
        match flag {
            Some("--") => only_paths = true,
            Some("--slideshow") => out.show.slideshow = true,
            Some("--kiosk") => out.show.kiosk = true,
            Some("--random") => out.show.random = true,
            Some("--no-loop") => out.show.no_loop = true,
            Some("--interval") => want_interval = true,
            Some("--convert") => out.convert = true,
            Some("--export-settings") => want = Some(Want::Export),
            Some("--import-settings") => want = Some(Want::Import),
            Some("--pos") => want = Some(Want::Pos),
            Some("--size") => want = Some(Want::Size),
            Some("--renderer") => want = Some(Want::Renderer),
            #[cfg(feature = "control")]
            Some("--control") => out.control = true,
            #[cfg(feature = "control")]
            Some("--bench-empty") => out.bench_empty = true,
            #[cfg(feature = "control")]
            Some("--bench-open") => awaiting = Some(Awaiting::BenchOpen),
            #[cfg(feature = "control")]
            Some("--bench-flip") => awaiting = Some(Awaiting::BenchFlip),
            #[cfg(feature = "control")]
            Some("--bench-scroll") => awaiting = Some(Awaiting::BenchScroll),
            #[cfg(feature = "control")]
            Some("--bench-thumbs") => awaiting = Some(Awaiting::BenchThumbs),
            #[cfg(feature = "control")]
            Some("--picker") => out.picker = true,
            #[cfg(feature = "control")]
            Some("--ui") => awaiting = Some(Awaiting::UiShot),
            #[cfg(feature = "control")]
            Some("--seconds") => awaiting = Some(Awaiting::Seconds),
            #[cfg(feature = "control")]
            Some("--speed") => awaiting = Some(Awaiting::Speed),
            #[cfg(feature = "control")]
            Some("--count") => awaiting = Some(Awaiting::Count),
            #[cfg(feature = "control")]
            Some("--interval-ms") => awaiting = Some(Awaiting::Interval),
            #[cfg(feature = "control")]
            Some("--no-prefetch") => out.no_prefetch = true,
            #[cfg(feature = "control")]
            Some("--meta-tab") => awaiting = Some(Awaiting::MetaTab),
            Some(f) if f.starts_with("--") => out.unknown.push(f.to_owned()),
            _ => {
                if out.open.is_none() {
                    out.open = Some(PathBuf::from(arg));
                }
            }
        }
    }
    if want_interval {
        out.usage_error.get_or_insert(UsageError::IntervalMissing);
    }
    if let Some(w) = want {
        out.usage_error
            .get_or_insert(UsageError::OptionMissing(w.flag()));
    }
    // 옵션끼리의 충돌: 슬라이드쇼 옵션은 `--slideshow`·`--kiosk` 없이는 뜻이 없고, 키오스크는 보여 줄 경로가 있어야 한다.
    if !out.show.autostart() {
        for (given, flag) in [
            (out.show.interval_tenths.is_some(), "--interval"),
            (out.show.random, "--random"),
            (out.show.no_loop, "--no-loop"),
        ] {
            if given {
                out.usage_error.get_or_insert(UsageError::Requires(flag));
            }
        }
    }
    if out.show.kiosk && out.open.is_none() {
        out.usage_error.get_or_insert(UsageError::KioskNeedsPath);
    }
    out
}

/// 로캘 값이 아무 말도 하지 않는가(`C`·`POSIX`·`C.UTF-8` 등). 알 수 없음으로 보아 기본 언어(한국어)로 둔다.
fn locale_says_nothing(tag: &str) -> bool {
    let t = tag.trim();
    t.is_empty()
        || t.eq_ignore_ascii_case("C")
        || t.eq_ignore_ascii_case("POSIX")
        || t.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("C."))
}

/// 표시 언어. `TAILVIEW_LANG=ko|en`이 우선. 아니면 시스템 로캘이 알려진 다른 언어면 영어, `ko`로 시작하거나
/// 조회가 실패(없음·빈 값·`C`·`POSIX`)하면 한국어(기본 언어).
pub fn resolve_lang(override_tag: Option<&str>, locale: Option<&str>) -> Lang {
    match override_tag
        .map(|t| t.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("ko") => Lang::Ko,
        Some("en") => Lang::En,
        _ => match locale.map(str::trim).filter(|l| !locale_says_nothing(l)) {
            Some(l) if !l.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("ko")) => Lang::En,
            _ => Lang::Ko,
        },
    }
}

/// 명령 출력의 마지막 단어("ko_KR", "ko-KR" 등).
fn last_token(output: &str) -> Option<&str> {
    output.split_whitespace().next_back()
}

/// 환경변수에서 로캘 태그를 읽는다. 값이 없거나 아무 말도 안 하는 것(`C.UTF-8` 등)이면 다음 변수로 넘어간다.
fn env_locale(get: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|var| get(var).filter(|v| !locale_says_nothing(v)))
}

/// OS 로캘 조회 명령을 기다리는 최대 시간. 넘으면 죽이고 기본 언어로 시작한다.
const LOCALE_TIMEOUT: Duration = Duration::from_secs(1);

/// OS 설정에서 로캘을 읽는 명령(절대 경로: PATH에 심어 둔 같은 이름의 실행 파일을 부르지 않는다).
fn locale_query() -> Option<(PathBuf, &'static [&'static str])> {
    if cfg!(target_os = "macos") {
        Some((
            PathBuf::from("/usr/bin/defaults"),
            &["read", "-g", "AppleLocale"],
        ))
    } else if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Some((
            PathBuf::from(root).join("System32").join("reg.exe"),
            &[
                "query",
                r"HKCU\Control Panel\International",
                "/v",
                "LocaleName",
            ],
        ))
    } else {
        None
    }
}

/// 프로그램을 돌려 표준 출력(최대 64 KiB)을 받는다. `timeout` 안에 안 끝나면 죽이고 `None`.
/// 읽기는 별도 스레드에서 하고 호출한 쪽은 채널로 시한까지만 기다린다.
fn run_with_timeout(program: &Path, args: &[&str], timeout: Duration) -> Option<String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        // 콘솔 앱이 새 창을 띄우지 않게 한다(CREATE_NO_WINDOW).
        std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    }
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    let reader = std::thread::Builder::new()
        .name("tailview-locale".into())
        .spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.take(64 * 1024).read_to_end(&mut buf);
            let _ = tx.send(buf);
        });
    let output = reader.ok().and_then(|_| rx.recv_timeout(timeout).ok());
    // 끝났든 시한이 지났든 정리한다(죽이면 파이프가 닫혀 읽기 스레드도 끝난다).
    let _ = child.kill();
    let _ = child.wait();
    output.map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// OS 설정에서 로캘 태그를 읽는다(조회 명령이 없는 OS면 `None`). 프로세스 안에서 한 번만 돌리고 기억한다.
fn os_locale() -> Option<String> {
    static CACHE: OnceLock<Option<String>> = OnceLock::new();
    cached(&CACHE, || {
        let (program, args) = locale_query()?;
        run_with_timeout(&program, args, LOCALE_TIMEOUT)
            .as_deref()
            .and_then(last_token)
            .map(str::to_owned)
    })
}

fn cached(
    cell: &OnceLock<Option<String>>,
    query: impl FnOnce() -> Option<String>,
) -> Option<String> {
    cell.get_or_init(query).clone()
}

/// 표시 언어를 정하는 방법.
#[derive(Debug, PartialEq, Eq)]
pub enum LangPlan {
    /// 바로 정해졌다.
    Now(Lang),
    /// 환경변수만으로는 모른다: 기본 언어로 시작하고 OS 조회(프로세스 실행)를 UI 스레드 밖에서 한다.
    AskOs,
}

/// `TAILVIEW_LANG`(`forced`)과 환경변수 로캘(`env`)로 정한다. 둘 다 알 수 없을 때 OS를 조회할 수 있으면
/// (`can_ask_os`) `AskOs`, 없으면 기본 언어(한국어)다. 올바른 `forced`가 있으면 OS는 부르지 않는다.
pub fn plan_lang(forced: Option<&str>, env: Option<&str>, can_ask_os: bool) -> LangPlan {
    let valid =
        forced.is_some_and(|t| matches!(t.trim().to_ascii_lowercase().as_str(), "ko" | "en"));
    if valid || env.is_some() || !can_ask_os {
        LangPlan::Now(resolve_lang(forced, env))
    } else {
        LangPlan::AskOs
    }
}

/// `query`를 별도 스레드에서 한 번 돌려 얻은 로캘로 언어를 정해 채널로 보낸다. 부른 쪽은 기다리지 않는다.
/// 스레드를 못 만들면 `None`(기본 언어로 남는다).
fn ask_os_off_thread(
    forced: Option<String>,
    query: impl FnOnce() -> Option<String> + Send + 'static,
) -> Option<mpsc::Receiver<Lang>> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("tailview-lang".into())
        .spawn(move || {
            let _ = tx.send(resolve_lang(forced.as_deref(), query().as_deref()));
        })
        .ok()?;
    Some(rx)
}

/// 이 프로세스의 시작 언어와, 나중에 OS 조회로 정해질 언어를 받을 채널(필요할 때만).
/// 시작 시간에 프로세스 실행(macOS `defaults` 등)을 붙이지 않는다.
pub fn start_lang() -> (Lang, Option<mpsc::Receiver<Lang>>) {
    start_lang_with(None)
}

/// `start_lang`에 저장된 설정 언어를 더한다: `TAILVIEW_LANG`이 가장 먼저, 그다음 저장된 언어, 그다음 시스템 로캘.
pub fn start_lang_with(saved: Option<Lang>) -> (Lang, Option<mpsc::Receiver<Lang>>) {
    let forced = std::env::var("TAILVIEW_LANG").ok();
    if let (None, Some(lang)) = (&forced, saved) {
        return (lang, None);
    }
    let env = env_locale(|k| std::env::var(k).ok());
    match plan_lang(forced.as_deref(), env.as_deref(), locale_query().is_some()) {
        LangPlan::Now(lang) => (lang, None),
        LangPlan::AskOs => (Lang::Ko, ask_os_off_thread(forced, os_locale)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Args {
        parse_args(list.iter().map(OsString::from))
    }

    #[test]
    fn no_args_opens_nothing() {
        assert_eq!(args(&[]), Args::default());
    }

    #[test]
    fn first_positional_is_the_path() {
        let a = args(&["a.png", "b.png"]);
        assert_eq!(a.open, Some(PathBuf::from("a.png")));
    }

    #[test]
    fn double_dash_makes_dash_names_paths() {
        let a = args(&["--", "--weird.png"]);
        assert_eq!(a.open, Some(PathBuf::from("--weird.png")));
        assert!(a.unknown.is_empty());
    }

    #[test]
    fn unknown_options_are_collected_not_opened() {
        let a = args(&["--nope", "x.png"]);
        assert_eq!(a.unknown, vec!["--nope".to_owned()]);
        assert_eq!(a.open, Some(PathBuf::from("x.png")));
    }

    #[test]
    fn non_utf8_paths_survive() {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let raw = OsString::from_vec(vec![b'a', 0xFF, b'.', b'p']);
            let a = parse_args([raw.clone()]);
            assert_eq!(a.open, Some(PathBuf::from(raw)));
        }
    }

    #[cfg(feature = "control")]
    #[test]
    fn bench_runs_are_flagged_so_they_skip_user_settings() {
        assert!(args(&["--bench-flip", "dir"]).is_bench());
        assert!(args(&["--bench-open", "a.jpg"]).is_bench());
        assert!(args(&["--bench-empty"]).is_bench());
        assert!(args(&["--bench-scroll", "dir"]).is_bench());
        assert!(args(&["--bench-thumbs", "dir"]).is_bench());
        assert!(!args(&["--control", "a.jpg"]).is_bench());
        assert!(!args(&[]).is_bench());
    }

    // ---- 설정 격리 배선(main이 쓰는 `session_settings`) -------------------------------------------------

    /// 가짜 HOME(시험 폴더) 아래 "사용자 설정" 파일을 만들고, 그 환경을 주는 시험 도구. 진짜 홈은 읽지도 쓰지도 않는다.
    struct FakeHome {
        root: PathBuf,
    }

    impl FakeHome {
        fn new(tag: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("tailview-cli-test-{}-{tag}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Self { root }
        }
        fn env(&self, iso: Option<&Path>) -> impl Fn(&str) -> Option<OsString> + use<> {
            let home = self.root.clone().into_os_string();
            let iso = iso.map(|p| p.as_os_str().to_owned());
            move |k| match k {
                "HOME" | "APPDATA" | "XDG_CONFIG_HOME" => Some(home.clone()),
                "TAILVIEW_SETTINGS_DIR" => iso.clone(),
                _ => None,
            }
        }
        /// 사용자 설정 위치의 `settings.txt`(마지막 본 이미지·최근 폴더가 든 가짜 기록).
        fn user_file(&self) -> PathBuf {
            let dir =
                tailview_core::settings_dir_for(tailview_core::Os::current(), &self.env(None))
                    .unwrap();
            std::fs::create_dir_all(&dir).unwrap();
            dir.join("settings.txt")
        }
    }

    impl Drop for FakeHome {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    const USER_TEXT: &str = "version = 1\nlang = en\nrecent = /users/real/photos\n";

    #[test]
    fn a_normal_run_reads_and_writes_the_user_settings_folder() {
        let home = FakeHome::new("normal");
        std::fs::write(home.user_file(), USER_TEXT).unwrap();
        let (s, dir) = session_settings(&args(&[]), &home.env(None));
        assert_eq!(s.lang, Some(Lang::En));
        assert_eq!(s.recent.len(), 1);
        assert_eq!(dir, home.user_file().parent().map(Path::to_path_buf));
    }

    #[cfg(feature = "control")]
    #[test]
    fn control_and_bench_runs_never_read_or_write_the_user_settings() {
        for list in [
            &["--control"][..],
            &["--control", "a.jpg"],
            &["--bench-empty"],
            &["--bench-open", "a.jpg"],
            &["--bench-flip", "d"],
            &["--bench-scroll", "d"],
            &["--bench-thumbs", "d"],
        ] {
            let home = FakeHome::new("iso");
            let file = home.user_file();
            std::fs::write(&file, USER_TEXT).unwrap();
            let before = std::fs::metadata(&file).unwrap().modified().unwrap();
            let (s, dir) = session_settings(&args(list), &home.env(None));
            assert_eq!(
                s,
                Settings::default(),
                "{list:?}: 사용자 설정을 읽지 않았다"
            );
            assert_eq!(dir, None, "{list:?}: 저장 위치가 없다");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), USER_TEXT);
            assert_eq!(
                std::fs::metadata(&file).unwrap().modified().unwrap(),
                before
            );
        }
    }

    #[cfg(feature = "control")]
    #[test]
    fn isolated_runs_use_the_settings_dir_variable_and_still_never_touch_the_user_folder() {
        let home = FakeHome::new("iso-env");
        let file = home.user_file();
        std::fs::write(&file, USER_TEXT).unwrap();
        let iso = home.root.join("iso-dir");
        std::fs::create_dir_all(&iso).unwrap();
        std::fs::write(iso.join("settings.txt"), "version = 1\ndark_mode = false\n").unwrap();
        let (s, dir) = session_settings(&args(&["--control"]), &home.env(Some(&iso)));
        assert!(!s.dark_mode, "지정한 폴더의 설정을 읽는다");
        assert_eq!(dir.as_deref(), Some(iso.as_path()));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), USER_TEXT);
        // 벤치는 폴더가 지정돼도 읽지 않는다.
        let (s, dir) = session_settings(&args(&["--bench-empty"]), &home.env(Some(&iso)));
        assert_eq!((s, dir), (Settings::default(), None));
    }

    #[test]
    fn an_unusable_user_file_is_backed_up_and_when_that_fails_saving_is_off() {
        let home = FakeHome::new("bad");
        let file = home.user_file();
        std::fs::write(&file, b"version = 9\nprecious = yes\n").unwrap();
        let (s, dir) = session_settings(&args(&[]), &home.env(None));
        assert_eq!(s, Settings::default());
        assert!(dir.is_some(), "백업을 만들었으니 저장해도 된다");
        assert_eq!(
            std::fs::read(file.with_file_name("settings.txt.bak")).unwrap(),
            b"version = 9\nprecious = yes\n"
        );
        // 이미 .bak이 있어 또 옮길 수 없으면 저장을 끈다(원본 보존).
        std::fs::write(&file, b"version = 9\nsecond = yes\n").unwrap();
        let (_, dir) = session_settings(&args(&[]), &home.env(None));
        assert_eq!(dir, None);
        assert_eq!(
            std::fs::read(&file).unwrap(),
            b"version = 9\nsecond = yes\n"
        );
    }

    #[cfg(feature = "control")]
    #[test]
    fn control_and_bench_flags_parse() {
        let a = args(&["--control", "--bench-open", "big.jpg"]);
        assert!(a.control);
        assert_eq!(a.bench_open, Some(PathBuf::from("big.jpg")));
        assert_eq!(a.open, None);
        assert!(args(&["--bench-empty"]).bench_empty);
        // 값이 없는 --bench-open은 벤치를 켜지 않는다.
        assert_eq!(args(&["--bench-open"]).bench_open, None);
    }

    #[cfg(feature = "control")]
    #[test]
    fn scroll_bench_flags_parse_with_defaults_and_ignore_bad_numbers() {
        let a = args(&["--bench-scroll", "dir"]);
        assert_eq!(a.bench_scroll, Some(PathBuf::from("dir")));
        assert_eq!((a.scroll_seconds, a.scroll_speed), (30, 3000));
        let a = args(&["--bench-scroll", "d", "--seconds", "5", "--speed", "1500"]);
        assert_eq!((a.scroll_seconds, a.scroll_speed), (5, 1500));
        let a = args(&["--seconds", "x", "--speed", "0"]);
        assert_eq!((a.scroll_seconds, a.scroll_speed), (30, 3000));
        assert_eq!(args(&["--bench-scroll"]).bench_scroll, None);
    }

    #[cfg(feature = "control")]
    #[test]
    fn thumbs_bench_and_picker_flags_parse() {
        let a = args(&["--bench-thumbs", "dir", "--seconds", "4"]);
        assert_eq!(a.bench_thumbs, Some(PathBuf::from("dir")));
        assert_eq!(a.scroll_seconds, 4);
        assert_eq!(args(&["--bench-thumbs"]).bench_thumbs, None);
        assert!(args(&["--picker", "d"]).picker);
        assert!(!args(&["d"]).picker);
        assert!(!args(&["--picker"]).is_bench());
    }

    #[cfg(feature = "control")]
    #[test]
    fn flip_bench_flags_parse_with_defaults_and_ignore_bad_numbers() {
        let a = args(&["--bench-flip", "dir"]);
        assert_eq!(a.bench_flip, Some(PathBuf::from("dir")));
        assert_eq!(
            (a.flip_count, a.flip_interval_ms, a.no_prefetch),
            (100, 100, false)
        );
        let a = args(&[
            "--bench-flip",
            "d",
            "--count",
            "40",
            "--interval-ms",
            "250",
            "--no-prefetch",
        ]);
        assert_eq!(
            (a.flip_count, a.flip_interval_ms, a.no_prefetch),
            (40, 250, true)
        );
        let a = args(&["--count", "zero", "--interval-ms", "-5"]);
        assert_eq!((a.flip_count, a.flip_interval_ms), (100, 100));
        assert_eq!(args(&["--count", "0"]).flip_count, 100, "0장은 의미 없다");
        assert_eq!(args(&["--bench-flip"]).bench_flip, None);
        assert!(a.unknown.is_empty() && a.open.is_none());
    }

    #[cfg(not(feature = "control"))]
    #[test]
    fn control_flags_are_unknown_without_the_feature() {
        let a = args(&["--control", "--bench-open", "big.jpg"]);
        assert_eq!(
            a.unknown,
            vec!["--control".to_owned(), "--bench-open".to_owned()]
        );
        // 값이었던 big.jpg는 위치 인자가 된다(열기 시도).
        assert_eq!(a.open, Some(PathBuf::from("big.jpg")));
    }

    #[test]
    fn lang_override_wins_over_locale() {
        assert_eq!(resolve_lang(Some("en"), Some("ko_KR")), Lang::En);
        assert_eq!(resolve_lang(Some(" KO "), Some("en_US")), Lang::Ko);
    }

    #[test]
    fn lang_from_locale_ko_prefix_else_en() {
        assert_eq!(resolve_lang(None, Some("ko_KR.UTF-8")), Lang::Ko);
        assert_eq!(resolve_lang(None, Some("ko-KR")), Lang::Ko);
        assert_eq!(resolve_lang(None, Some("en_US")), Lang::En);
        assert_eq!(resolve_lang(None, Some("ja_JP")), Lang::En);
    }

    #[test]
    fn unknown_locale_falls_back_to_korean() {
        // 조회가 실패했거나 비어 있으면 기본 언어(한국어)다. 알려진 다른 언어만 영어.
        assert_eq!(resolve_lang(None, None), Lang::Ko);
        assert_eq!(resolve_lang(None, Some("")), Lang::Ko);
        assert_eq!(resolve_lang(None, Some("  \n")), Lang::Ko);
        assert_eq!(resolve_lang(Some("fr"), None), Lang::Ko);
        assert_eq!(resolve_lang(None, Some("en_US")), Lang::En);
    }

    #[test]
    fn locale_values_that_say_nothing_are_unknown_and_stay_korean() {
        for none in ["C", "POSIX", "C.UTF-8", "c.utf8", " C.UTF-8\n", "posix"] {
            assert_eq!(resolve_lang(None, Some(none)), Lang::Ko, "{none:?}");
        }
        // 이름이 C로 시작할 뿐인 진짜 로캘은 그대로 영어(알려진 다른 언어).
        assert_eq!(resolve_lang(None, Some("cs_CZ.UTF-8")), Lang::En);
        assert_eq!(resolve_lang(None, Some("C_x")), Lang::En);
    }

    #[test]
    fn env_lookup_skips_values_that_say_nothing_and_takes_the_next_one() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(name, _)| *name == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        let got = env_locale(env(&[("LC_ALL", "C.UTF-8"), ("LANG", "ko_KR.UTF-8")]));
        assert_eq!(got.as_deref(), Some("ko_KR.UTF-8"));
        assert_eq!(env_locale(env(&[("LANG", "POSIX")])), None);
        assert_eq!(env_locale(env(&[("LC_ALL", ""), ("LANG", "C")])), None);
        let got = env_locale(env(&[("LC_MESSAGES", "en_US.UTF-8"), ("LANG", "ko_KR")]));
        assert_eq!(got.as_deref(), Some("en_US.UTF-8"), "앞선 변수가 우선");
    }

    #[test]
    fn the_os_is_asked_only_when_nothing_else_decides_the_language() {
        use LangPlan::{AskOs, Now};
        assert_eq!(plan_lang(None, None, true), AskOs);
        assert_eq!(plan_lang(None, None, false), Now(Lang::Ko));
        assert_eq!(plan_lang(None, Some("en_US"), true), Now(Lang::En));
        assert_eq!(plan_lang(None, Some("ko_KR"), true), Now(Lang::Ko));
        // 올바른 TAILVIEW_LANG이 있으면 OS를 부르지 않는다. 잘못된 값이면 다음 단계로 넘어간다.
        assert_eq!(plan_lang(Some("en"), None, true), Now(Lang::En));
        assert_eq!(plan_lang(Some("fr"), None, true), AskOs);
        assert_eq!(plan_lang(Some("fr"), Some("en_GB"), true), Now(Lang::En));
    }

    #[test]
    fn the_os_query_runs_off_the_calling_thread_and_never_blocks_it() {
        let (open, gate) = mpsc::channel::<()>();
        let caller = std::thread::current().id();
        let (ran_on, saw) = mpsc::channel();
        let rx = ask_os_off_thread(None, move || {
            let _ = ran_on.send(std::thread::current().id());
            let _ = gate.recv_timeout(Duration::from_secs(10));
            Some("en_US".to_owned())
        })
        .expect("스레드");
        // 조회가 아직 끝나지 않았어도 호출은 돌아왔다.
        assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Empty));
        open.send(()).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Lang::En));
        assert_ne!(saw.recv().unwrap(), caller);
        // 조회가 아무것도 못 얻으면 한국어.
        let rx = ask_os_off_thread(None, || None).expect("스레드");
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Lang::Ko));
    }

    #[test]
    fn the_os_answer_is_remembered_for_the_whole_process() {
        let cell = OnceLock::new();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let query = || {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some("ko_KR".to_owned())
        };
        assert_eq!(cached(&cell, query).as_deref(), Some("ko_KR"));
        assert_eq!(cached(&cell, query).as_deref(), Some("ko_KR"));
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        // 못 얻은 결과(None)도 기억한다(실패한 명령을 매번 다시 돌리지 않는다).
        let none = OnceLock::new();
        assert_eq!(cached(&none, || None), None);
        assert_eq!(cached(&none, || Some("x".to_owned())), None);
    }

    #[test]
    fn invalid_override_falls_back_to_locale() {
        assert_eq!(resolve_lang(Some("fr"), Some("ko_KR")), Lang::Ko);
        assert_eq!(resolve_lang(Some("fr"), Some("en_GB")), Lang::En);
    }

    #[test]
    fn locale_tag_is_last_word_of_command_output() {
        assert_eq!(last_token("ko_KR\n"), Some("ko_KR"));
        assert_eq!(
            last_token("\nHKEY_CURRENT_USER\\x\n    LocaleName    REG_SZ    ko-KR\n\n"),
            Some("ko-KR")
        );
        assert_eq!(last_token(""), None);
    }

    #[test]
    fn os_locale_query_uses_an_absolute_program_path() {
        let query = locale_query();
        #[cfg(any(target_os = "macos", windows))]
        {
            let (program, args) = query.expect("이 OS에는 조회 명령이 있다");
            assert!(
                program.is_absolute(),
                "PATH 탐색에 맡기지 않는다: {program:?}"
            );
            assert!(!args.is_empty());
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        assert!(query.is_none());
        #[cfg(target_os = "macos")]
        assert_eq!(
            locale_query().map(|(p, _)| p),
            Some(PathBuf::from("/usr/bin/defaults"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_hung_locale_command_is_killed_at_the_timeout_and_startup_continues() {
        let t = std::time::Instant::now();
        let out = run_with_timeout(
            Path::new("/bin/sleep"),
            &["5"],
            std::time::Duration::from_millis(200),
        );
        assert_eq!(out, None);
        assert!(
            t.elapsed() < std::time::Duration::from_secs(2),
            "{:?}",
            t.elapsed()
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_fast_locale_command_returns_its_output_and_a_missing_one_returns_none() {
        let timeout = std::time::Duration::from_secs(5);
        assert_eq!(
            run_with_timeout(Path::new("/bin/echo"), &["ko_KR"], timeout).as_deref(),
            Some("ko_KR\n")
        );
        assert_eq!(
            run_with_timeout(Path::new("/definitely/not/here"), &[], timeout),
            None
        );
    }

    // ---- 슬라이드쇼·키오스크(M14) ----

    #[test]
    fn slideshow_options_combine_and_the_interval_snaps_to_tenths() {
        let a = args(&[
            "--slideshow",
            "--interval",
            "2.54",
            "--random",
            "--no-loop",
            "/pics",
        ]);
        assert_eq!(a.usage_error, None);
        assert_eq!(a.open, Some(PathBuf::from("/pics")));
        assert_eq!(
            a.show,
            ShowArgs {
                slideshow: true,
                kiosk: false,
                interval_tenths: Some(25),
                random: true,
                no_loop: true,
            }
        );
        let k = args(&["--kiosk", "/pics"]);
        assert_eq!(k.usage_error, None);
        assert!(k.show.kiosk && k.show.autostart());
        // 옵션 순서와 경로 위치는 상관없다. `--interval` 값 0.1과 600은 경계로 통과한다.
        let b = args(&["/pics", "--interval", "0.1", "--kiosk"]);
        assert_eq!(
            (b.usage_error.clone(), b.show.interval_tenths),
            (None, Some(1))
        );
        assert_eq!(
            args(&["--slideshow", "--interval", "600"])
                .show
                .interval_tenths,
            Some(6000)
        );
        // `--interval`을 두 번 적으면 오류 없이 마지막 값을 쓴다(셸 별칭 위에 덧붙이는 흔한 관례. D-221에 기록). 뒤쪽이 틀리면 오류다.
        let twice = args(&["--slideshow", "--interval", "3", "--interval", "4"]);
        assert_eq!(
            (twice.usage_error, twice.show.interval_tenths),
            (None, Some(40))
        );
        let bad_last = args(&["--slideshow", "--interval", "3", "--interval", "0"]);
        assert_eq!(
            bad_last.usage_error,
            Some(UsageError::IntervalBad("0".to_owned()))
        );
        // 슬라이드쇼 옵션이 없으면 기본 동작 그대로다.
        let none = args(&["/pics"]);
        assert_eq!(none.show, ShowArgs::default());
        assert!(!none.show.autostart() && none.usage_error.is_none());
    }

    #[test]
    fn out_of_range_or_unparsable_intervals_are_usage_errors_not_clamped() {
        for bad in [
            "0", "0.05", "-1", "600.1", "1e9", "abc", "", "NaN", "inf", "3초",
        ] {
            let a = args(&["--slideshow", "--interval", bad]);
            assert_eq!(
                a.usage_error,
                Some(UsageError::IntervalBad(bad.to_owned())),
                "{bad:?}"
            );
            assert_eq!(a.show.interval_tenths, None);
        }
        assert_eq!(
            args(&["--slideshow", "--interval"]).usage_error,
            Some(UsageError::IntervalMissing)
        );
        // 값 자리에 옵션이 오면 그것은 값으로 읽혀 오류다(조용히 삼키지 않는다).
        assert_eq!(
            args(&["--slideshow", "--interval", "--kiosk", "/p"]).usage_error,
            Some(UsageError::IntervalBad("--kiosk".to_owned()))
        );
    }

    #[test]
    fn options_that_need_a_slideshow_conflict_without_one_and_the_kiosk_needs_a_path() {
        assert_eq!(
            args(&["--interval", "5"]).usage_error,
            Some(UsageError::Requires("--interval"))
        );
        assert_eq!(
            args(&["--random"]).usage_error,
            Some(UsageError::Requires("--random"))
        );
        assert_eq!(
            args(&["--no-loop", "/p"]).usage_error,
            Some(UsageError::Requires("--no-loop"))
        );
        assert_eq!(
            args(&["--kiosk"]).usage_error,
            Some(UsageError::KioskNeedsPath)
        );
        assert_eq!(
            args(&["--kiosk", "--random"]).usage_error,
            Some(UsageError::KioskNeedsPath)
        );
        // `--` 뒤는 모두 경로다: 옵션처럼 보여도 옵션이 아니다.
        let a = args(&["--", "--kiosk"]);
        assert_eq!(a.usage_error, None);
        assert_eq!(a.open, Some(PathBuf::from("--kiosk")));
        assert!(!a.show.kiosk);
    }

    #[test]
    fn the_run_options_ride_on_top_of_the_saved_settings_without_changing_them() {
        use tailview_core::slideshow::{Order, SlideshowSettings};
        let saved = SlideshowSettings {
            interval_tenths: 50,
            looping: true,
            order: Order::Sequential,
            wait_anim: false,
            show_progress: false,
        };
        let none = ShowArgs::default().apply(saved);
        assert_eq!(none, saved);
        let a = args(&["--slideshow", "--interval", "1.5", "--random", "--no-loop"]).show;
        let got = a.apply(saved);
        assert_eq!(
            got,
            SlideshowSettings {
                interval_tenths: 15,
                looping: false,
                order: Order::Random,
                ..saved
            }
        );
        // 저장된 반복 끄기를 명령줄이 켜지는 않는다(`--no-loop`만 있고 `--loop`는 없다).
        let off = SlideshowSettings {
            looping: false,
            ..saved
        };
        assert!(!ShowArgs::default().apply(off).looping);
    }

    #[test]
    fn usage_messages_are_translated_escape_control_characters_and_end_with_the_usage_line() {
        let e = UsageError::IntervalBad("\u{1b}[31m\u{202e}x\u{7}\n".to_owned());
        for lang in [Lang::Ko, Lang::En] {
            let m = usage_message(lang, &e);
            assert!(!m.chars().any(|c| c.is_control() && c != '\n'), "{m:?}");
            assert_eq!(m.matches('\n').count(), 1, "오류 줄 + 사용법 줄: {m:?}");
            assert!(m.contains("\\x1b[31m\\u{202e}x\\x07\\n"), "{m:?}");
            assert!(m.contains("--interval"));
        }
        assert!(usage_message(Lang::Ko, &UsageError::KioskNeedsPath).contains("사용법:"));
        assert!(
            usage_message(Lang::En, &UsageError::Requires("--random"))
                .contains("--random must be used with")
        );
        assert_eq!(escape_control("a\tb"), "a\\tb");
        assert_eq!(escape_control("평범한 이름.png"), "평범한 이름.png");
    }
}

#[cfg(test)]
mod m15_tests {
    use super::*;
    use std::ffi::OsString;

    fn args(list: &[&str]) -> Args {
        parse_args(list.iter().map(OsString::from))
    }

    fn env_in(dir: &Path) -> impl Fn(&str) -> Option<OsString> + '_ {
        move |k| (k == "TAILVIEW_SETTINGS_DIR").then(|| dir.as_os_str().to_owned())
    }

    fn temp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("tailview-cli-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("폴더");
        p
    }

    #[test]
    fn placement_and_renderer_options_parse_and_reject_bad_values_with_a_usage_error() {
        let a = args(&[
            "--pos",
            "-100,20",
            "--size",
            "800,600",
            "--renderer",
            "gl",
            "x.png",
        ]);
        assert_eq!(a.pos, Some((-100, 20)));
        assert_eq!(a.size, Some((800, 600)));
        assert_eq!(a.renderer, Some(tailview_core::RendererChoice::Gl));
        assert!(a.usage_error.is_none() && a.open.is_some());
        for (list, flag) in [
            (&["--pos", "1"][..], "--pos"),
            (&["--pos", "200000,0"], "--pos"),
            (&["--size", "100,600"], "--size"),
            (&["--size", "800,99999"], "--size"),
            (&["--renderer", "directx"], "--renderer"),
            (&["--renderer", "METAL"], "--renderer"),
        ] {
            let a = args(list);
            assert!(
                matches!(&a.usage_error, Some(UsageError::OptionBad(f, _)) if *f == flag),
                "{list:?}: {:?}",
                a.usage_error
            );
        }
        for flag in [
            "--pos",
            "--size",
            "--renderer",
            "--export-settings",
            "--import-settings",
        ] {
            assert!(
                matches!(args(&[flag]).usage_error, Some(UsageError::OptionMissing(f)) if f == flag),
                "{flag}"
            );
        }
    }

    #[test]
    fn the_convert_flag_is_a_plain_switch_and_opens_nothing_by_itself() {
        let a = args(&["--convert", "x.png"]);
        assert!(a.convert && a.usage_error.is_none() && a.open == Some("x.png".into()));
        assert!(!args(&["x.png"]).convert);
    }

    #[test]
    fn a_renderer_that_does_not_exist_on_this_platform_is_refused() {
        let os = tailview_core::Os::current();
        for c in tailview_core::RendererChoice::ALL {
            let a = args(&["--renderer", c.as_str()]);
            assert_eq!(a.usage_error.is_none(), c.supported_on(os), "{c:?}");
        }
    }

    #[test]
    fn the_usage_message_escapes_control_characters_of_the_bad_value() {
        let a = args(&["--pos", "\u{1b}[31mred\n"]);
        let msg = usage_message(Lang::Ko, a.usage_error.as_ref().expect("오류"));
        assert!(!msg.contains('\u{1b}') && msg.contains("\\x1b"), "{msg:?}");
        assert!(
            !msg.lines()
                .any(|l| l.contains("red") && !l.starts_with("tailview:"))
        );
    }

    #[test]
    fn export_and_import_options_make_a_settings_task_and_exclude_each_other() {
        assert_eq!(
            args(&["--export-settings", "out.txt"]).settings_task,
            Some(SettingsTask::Export("out.txt".into()))
        );
        assert_eq!(
            args(&["--import-settings", "in.txt"]).settings_task,
            Some(SettingsTask::Import("in.txt".into()))
        );
        assert!(matches!(
            args(&["--export-settings", "a", "--import-settings", "b"]).usage_error,
            Some(UsageError::OnlyOne(..))
        ));
        assert!(matches!(
            args(&["--export-settings", ""]).usage_error,
            Some(UsageError::OptionBad(..))
        ));
    }

    #[test]
    fn exporting_then_importing_through_the_command_line_round_trips_with_exit_codes() {
        let store = temp("rt-store");
        let out = temp("rt-out");
        let s = Settings {
            zoom: tailview_core::ZoomMode::Actual,
            ..Settings::default()
        };
        tailview_core::save_settings(&store, &s).expect("저장");
        let file = out.join("exported.txt");
        let (code, msg) = run_settings_task(
            &SettingsTask::Export(file.clone()),
            &env_in(&store),
            Lang::En,
        );
        assert_eq!((code, msg.as_str()), (0, "Settings exported"));
        // 이미 있는 파일은 덮어쓰지 않는다.
        let (code, msg) = run_settings_task(
            &SettingsTask::Export(file.clone()),
            &env_in(&store),
            Lang::En,
        );
        assert_eq!(code, 1);
        assert!(
            msg.contains("already exists") && !msg.contains("exported.txt"),
            "{msg}"
        );
        // 다른 설정 폴더로 가져오면 그 값이 된다. 백업이 생긴다.
        let other = temp("rt-other");
        let (code, msg) = run_settings_task(
            &SettingsTask::Import(file.clone()),
            &env_in(&other),
            Lang::En,
        );
        assert_eq!(code, 0);
        assert_eq!(
            tailview_core::load_settings(&other).zoom,
            tailview_core::ZoomMode::Actual
        );
        // 원본이 없었으니 백업하지 않았고, 그렇게 말한다.
        assert!(!other.join(tailview_core::SETTINGS_BACKUP_NAME).exists());
        assert!(!msg.contains("were backed up"), "{msg}");
        // 깨진 파일: 코드 1, 설정은 그대로.
        let bad = out.join("bad.txt");
        std::fs::write(&bad, "nonsense").expect("쓰기");
        let before = std::fs::read(other.join("settings.txt")).expect("읽기");
        let (code, msg) = run_settings_task(&SettingsTask::Import(bad), &env_in(&other), Lang::En);
        assert_eq!(code, 1);
        assert!(!msg.contains("bad.txt"));
        assert_eq!(
            std::fs::read(other.join("settings.txt")).expect("읽기"),
            before
        );
        // 설정 폴더를 알 수 없으면 가져오기는 실패한다(상대 경로 환경변수는 무시된다).
        let (code, _) = run_settings_task(&SettingsTask::Import(file), &|_| None, Lang::En);
        assert_eq!(code, 1);
        for d in [store, out, other] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn the_command_line_import_backs_up_the_original_bytes_and_never_claims_a_missing_backup() {
        let out = temp("bk-out");
        let good = {
            let src = temp("bk-src");
            let s = Settings {
                zoom: tailview_core::ZoomMode::Actual,
                ..Settings::default()
            };
            tailview_core::save_settings(&src, &s).expect("저장");
            let file = out.join("in.txt");
            let (code, _) =
                run_settings_task(&SettingsTask::Export(file.clone()), &env_in(&src), Lang::En);
            assert_eq!(code, 0);
            let _ = std::fs::remove_dir_all(src);
            file
        };
        // 다른 버전이라 읽히지 않는 원본: 바이트 그대로 백업하고 그렇게 말한다.
        let store = temp("bk-store");
        let original = b"version = 2\nmy_precious = 1\n";
        std::fs::write(store.join("settings.txt"), original).expect("쓰기");
        let (code, msg) = run_settings_task(
            &SettingsTask::Import(good.clone()),
            &env_in(&store),
            Lang::En,
        );
        assert_eq!(code, 0, "{msg}");
        assert!(msg.contains("were backed up"), "{msg}");
        assert_eq!(
            std::fs::read(store.join(tailview_core::SETTINGS_BACKUP_NAME)).expect("백업"),
            original
        );
        // 원본을 읽을 수 없으면(폴더) 중단: 아무것도 바뀌지 않는다.
        let blocked = temp("bk-blocked");
        std::fs::create_dir(blocked.join("settings.txt")).expect("폴더");
        let (code, msg) =
            run_settings_task(&SettingsTask::Import(good), &env_in(&blocked), Lang::En);
        assert_eq!(code, 1, "{msg}");
        assert!(
            !msg.contains("backed up") || msg.starts_with("Cannot import"),
            "{msg}"
        );
        assert!(!blocked.join(tailview_core::SETTINGS_BACKUP_NAME).exists());
        for d in [out, store, blocked] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn exporting_without_usable_saved_settings_is_an_error_not_a_file_of_defaults() {
        let out = temp("ex-out");
        let store = temp("ex-store");
        let file = out.join("x.txt");
        let run = |env: &dyn Fn(&str) -> Option<OsString>| {
            run_settings_task(&SettingsTask::Export(file.clone()), env, Lang::En)
        };
        let (code, msg) = run(&env_in(&store));
        assert_eq!(code, 1);
        assert!(msg.contains("no saved settings"), "{msg}");
        std::fs::write(store.join("settings.txt"), "version = 2\n").expect("쓰기");
        let (code, msg) = run(&env_in(&store));
        assert_eq!(code, 1);
        assert!(msg.contains("cannot be read"), "{msg}");
        let (code, _) = run(&|_| None);
        assert_eq!(code, 1, "설정 폴더를 모르면 실패");
        assert!(!file.exists(), "아무것도 쓰지 않는다");
        for d in [out, store] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn the_equals_form_of_the_value_options_is_read_like_the_two_argument_form() {
        let a = args(&[
            "--pos=-100,20",
            "--size=800,600",
            "--renderer=auto",
            "x.png",
        ]);
        assert_eq!((a.pos, a.size), (Some((-100, 20)), Some((800, 600))));
        assert!(a.usage_error.is_none() && a.unknown.is_empty());
        assert_eq!(a.open, Some(PathBuf::from("x.png")));
        assert!(matches!(
            args(&["--import-settings=a.txt"]).settings_task,
            Some(SettingsTask::Import(p)) if p == Path::new("a.txt")
        ));
        assert!(matches!(
            args(&["--export-settings=out.txt"]).settings_task,
            Some(SettingsTask::Export(p)) if p == Path::new("out.txt")
        ));
        // 범위 밖·빈 값은 사용법 오류(창을 열지 않는다). i32::MIN도 패닉 없이 오류.
        for bad in [
            "--pos=-2147483648,0",
            "--pos=",
            "--size=1,1",
            "--renderer=nope",
            "--export-settings=",
        ] {
            assert!(
                matches!(args(&[bad]).usage_error, Some(UsageError::OptionBad(..))),
                "{bad}"
            );
        }
        assert!(matches!(
            args(&["--pos", "-2147483648,0"]).usage_error,
            Some(UsageError::OptionBad(..))
        ));
        // `--` 뒤의 `=` 꼴은 경로다.
        assert_eq!(
            args(&["--", "--pos=1,2"]).open,
            Some(PathBuf::from("--pos=1,2"))
        );
    }
}
