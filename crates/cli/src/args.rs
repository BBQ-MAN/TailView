//! 명령줄 인자 해석(M13 #L7). 새 의존성 없이 직접 읽는다. 알 수 없는 옵션·값 빠짐·범위 밖은 사용법 오류(종료 코드 2)다.

use std::ffi::OsString;
use std::path::PathBuf;
use tailview_core::Lang;
use tailview_core::convert::{
    ConvertOptions, MAX_JOBS, MAX_OUT_SIDE, OnExists, OptionProblem, OutFormat, Padding, ResizeSpec,
};

/// 해석한 명령.
#[derive(Debug, PartialEq, Eq)]
pub enum Invocation {
    Help,
    Version,
    Convert(Box<ConvertArgs>),
    /// `os-integration print|plist`(M15): 파일 연결·우클릭 메뉴 생성물. 시스템에는 아무것도 등록하지 않는다.
    OsIntegration(OsArgs),
}

/// `os-integration` 명령의 인자.
#[derive(Debug, PartialEq, Eq)]
pub struct OsArgs {
    /// `plist`면 `Info.plist`만 표준 출력으로, `print`면 `out`에 파일들을 쓴다.
    pub plist_only: bool,
    pub platform: Option<OsPlatform>,
    pub exe: Option<String>,
    pub bundle_id: String,
    pub version: String,
    pub extra_ext: String,
    pub ignore_ext: String,
    pub out: Option<PathBuf>,
    pub overwrite: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsPlatform {
    Windows,
    Macos,
}

/// `convert` 명령의 인자.
#[derive(Debug, PartialEq, Eq)]
pub struct ConvertArgs {
    pub inputs: Vec<PathBuf>,
    pub out_dir: Option<PathBuf>,
    pub options: ConvertOptions,
    pub recursive: bool,
    pub dry_run: bool,
    pub json: bool,
    pub lang: Option<Lang>,
}

/// 사용법 오류.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsageError {
    NoCommand,
    UnknownCommand(String),
    UnknownOption(String),
    MissingValue(String),
    /// 옵션 이름.
    BadValue(String),
    MissingFormat,
    NoInputs,
    /// 같이 쓸 수 없는 옵션 쌍.
    Conflict(String, String),
    /// 첫 옵션은 둘째 옵션과 같이만 쓸 수 있다.
    Requires(String, String),
}

fn bad(name: &str) -> UsageError {
    UsageError::BadValue(name.to_owned())
}

/// 값을 받는 옵션의 값: `--name=값`이면 그 값, 아니면 다음 인자(옵션처럼 보이는 `--…`이면 값이 빠진 것이다).
fn take_value(
    rest: &[OsString],
    i: &mut usize,
    name: &str,
    inline: Option<&str>,
) -> Result<OsString, UsageError> {
    if let Some(v) = inline {
        return Ok(OsString::from(v));
    }
    let next = rest
        .get(*i)
        .filter(|a| !a.to_string_lossy().starts_with("--"));
    let v = next.ok_or_else(|| UsageError::MissingValue(name.to_owned()))?;
    *i += 1;
    Ok(v.clone())
}

fn text<'a>(v: &'a OsString, name: &str) -> Result<&'a str, UsageError> {
    v.to_str().ok_or_else(|| bad(name))
}

fn number(v: &OsString, name: &str, lo: u32, hi: u32) -> Result<u32, UsageError> {
    text(v, name)?
        .parse::<u32>()
        .ok()
        .filter(|n| (lo..=hi).contains(n))
        .ok_or_else(|| bad(name))
}

/// `RRGGBB` 또는 `RRGGBBAA`(앞의 `#`는 있어도 된다).
fn hex_color(s: &str) -> Option<Vec<u8>> {
    let s = s.strip_prefix('#').unwrap_or(s);
    if !matches!(s.len(), 6 | 8) || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

fn side(s: &str) -> Option<Option<u32>> {
    if s.is_empty() {
        return Some(None);
    }
    s.parse::<u32>()
        .ok()
        .filter(|n| (1..=MAX_OUT_SIDE).contains(n))
        .map(Some)
}

/// `WxH`(`800x`·`x600`도 된다, 둘 다 비면 안 된다).
fn resize_spec(s: &str) -> Option<ResizeSpec> {
    let (w, h) = s.split_once(['x', 'X'])?;
    let (width, height) = (side(w)?, side(h)?);
    (width.is_some() || height.is_some()).then_some(ResizeSpec::Fit { width, height })
}

/// `convert` 뒤의 인자를 읽는다.
fn parse_convert(rest: &[OsString]) -> Result<Invocation, UsageError> {
    let mut o = ConvertOptions::new(OutFormat::Png);
    let mut format = None;
    let mut c = ConvertArgs {
        inputs: Vec::new(),
        out_dir: None,
        options: o.clone(),
        recursive: false,
        dry_run: false,
        json: false,
        lang: None,
    };
    let (mut max_side, mut resize) = (None, None);
    let (mut pad_px, mut pad_color) = (0u32, [255u8; 4]);
    let (mut i, mut only_paths) = (0usize, false);
    while let Some(arg) = rest.get(i) {
        i += 1;
        let Some(t) = arg.to_str().filter(|_| !only_paths) else {
            c.inputs.push(PathBuf::from(arg));
            continue;
        };
        if t == "--" {
            only_paths = true;
            continue;
        }
        if !t.starts_with('-') || t == "-" {
            c.inputs.push(PathBuf::from(arg));
            continue;
        }
        let (name, inline) = match t.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v)),
            _ => (t, None),
        };
        // 플래그(값이 없는 옵션).
        let flag = match name {
            "--upscale" => Some(&mut o.upscale),
            "--delete-source" => Some(&mut o.delete_source),
            "--copy-exif" => Some(&mut o.copy_exif),
            "--recursive" | "-r" => Some(&mut c.recursive),
            "--dry-run" | "-n" => Some(&mut c.dry_run),
            "--json" => Some(&mut c.json),
            _ => None,
        };
        if let Some(f) = flag {
            if inline.is_some() {
                return Err(bad(name));
            }
            *f = true;
            continue;
        }
        if name == "--no-fix-orientation" {
            if inline.is_some() {
                return Err(bad(name));
            }
            o.fix_orientation = false;
            continue;
        }
        let known = [
            "--to",
            "--out",
            "-o",
            "--quality",
            "--max-side",
            "--resize",
            "--pad",
            "--pad-color",
            "--background",
            "--prefix",
            "--suffix",
            "--on-exists",
            "--jobs",
            "--lang",
        ];
        if !known.contains(&name) {
            return Err(UsageError::UnknownOption(name.to_owned()));
        }
        let v = take_value(rest, &mut i, name, inline)?;
        match name {
            "--to" => {
                format = Some(
                    text(&v, name)
                        .ok()
                        .and_then(OutFormat::parse)
                        .ok_or_else(|| bad(name))?,
                )
            }
            "--out" | "-o" => c.out_dir = Some(PathBuf::from(&v)),
            "--quality" => {
                o.quality = u8::try_from(number(&v, name, 1, 100)?).map_err(|_| bad(name))?
            }
            "--max-side" => max_side = Some(number(&v, name, 1, MAX_OUT_SIDE)?),
            "--resize" => {
                resize = Some(
                    text(&v, name)
                        .ok()
                        .and_then(resize_spec)
                        .ok_or_else(|| bad(name))?,
                )
            }
            "--pad" => pad_px = number(&v, name, 0, MAX_OUT_SIDE)?,
            "--pad-color" => {
                let b = text(&v, name)
                    .ok()
                    .and_then(hex_color)
                    .ok_or_else(|| bad(name))?;
                pad_color = [
                    b.first().copied().unwrap_or(255),
                    b.get(1).copied().unwrap_or(255),
                    b.get(2).copied().unwrap_or(255),
                    b.get(3).copied().unwrap_or(255),
                ];
            }
            "--background" => {
                let b = text(&v, name)
                    .ok()
                    .filter(|s| s.trim_start_matches('#').len() == 6)
                    .and_then(hex_color)
                    .ok_or_else(|| bad(name))?;
                o.background = [
                    b.first().copied().unwrap_or(255),
                    b.get(1).copied().unwrap_or(255),
                    b.get(2).copied().unwrap_or(255),
                ];
            }
            "--prefix" => o.prefix = text(&v, name)?.to_owned(),
            "--suffix" => o.suffix = text(&v, name)?.to_owned(),
            "--on-exists" => {
                o.on_exists = text(&v, name)
                    .ok()
                    .and_then(OnExists::parse)
                    .ok_or_else(|| bad(name))?
            }
            "--jobs" => {
                o.jobs =
                    usize::try_from(number(&v, name, 1, MAX_JOBS as u32)?).map_err(|_| bad(name))?
            }
            "--lang" => {
                c.lang = Some(match text(&v, name)? {
                    "ko" => Lang::Ko,
                    "en" => Lang::En,
                    _ => return Err(bad(name)),
                });
            }
            _ => return Err(UsageError::UnknownOption(name.to_owned())),
        }
    }
    if !o.fix_orientation && !o.copy_exif {
        // 방향 정리를 끄는 것은 EXIF를 같이 옮길 때만 뜻이 있다(아니면 방향 정보가 사라진 눕힌 그림이 된다).
        return Err(UsageError::Requires(
            "--no-fix-orientation".into(),
            "--copy-exif".into(),
        ));
    }
    o.format = format.ok_or(UsageError::MissingFormat)?;
    if c.inputs.is_empty() {
        return Err(UsageError::NoInputs);
    }
    o.resize = match (max_side, resize) {
        (Some(_), Some(_)) => {
            return Err(UsageError::Conflict("--max-side".into(), "--resize".into()));
        }
        (Some(n), None) => ResizeSpec::MaxSide(n),
        (None, Some(r)) => r,
        (None, None) => ResizeSpec::None,
    };
    o.pad = Padding {
        color: pad_color,
        ..Padding::uniform(pad_px)
    };
    o.validate().map_err(|p| {
        bad(match p {
            OptionProblem::Prefix => "--prefix",
            OptionProblem::Suffix => "--suffix",
            OptionProblem::Quality => "--quality",
            OptionProblem::Jobs => "--jobs",
            OptionProblem::PadValue => "--pad",
            _ => "--resize",
        })
    })?;
    c.options = o;
    Ok(Invocation::Convert(Box::new(c)))
}

/// `os-integration` 뒤의 인자를 읽는다.
fn parse_os_integration(rest: &[OsString]) -> Result<Invocation, UsageError> {
    let sub = rest.first().and_then(|a| a.to_str());
    let plist_only = match sub {
        Some("print") => false,
        Some("plist") => true,
        Some(other) => {
            return Err(UsageError::UnknownCommand(format!(
                "os-integration {other}"
            )));
        }
        None => return Err(UsageError::NoCommand),
    };
    let mut o = OsArgs {
        plist_only,
        platform: None,
        exe: None,
        bundle_id: "kr.tailview.app".to_owned(),
        version: tailview_core::version().to_owned(),
        extra_ext: String::new(),
        ignore_ext: String::new(),
        out: None,
        overwrite: false,
    };
    let rest = rest.get(1..).unwrap_or_default();
    let mut i = 0usize;
    while let Some(arg) = rest.get(i) {
        i += 1;
        let t = arg.to_str().ok_or_else(|| bad("os-integration"))?;
        let (name, inline) = match t.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v)),
            _ => (t, None),
        };
        if name == "--overwrite" {
            if inline.is_some() {
                return Err(bad(name));
            }
            o.overwrite = true;
            continue;
        }
        if !matches!(
            name,
            "--platform"
                | "--exe"
                | "--out"
                | "--bundle-id"
                | "--version"
                | "--extra-ext"
                | "--ignore-ext"
        ) {
            return Err(UsageError::UnknownOption(name.to_owned()));
        }
        let v = take_value(rest, &mut i, name, inline)?;
        let s = text(&v, name)?.to_owned();
        match name {
            "--platform" => {
                o.platform = Some(match s.as_str() {
                    "windows" => OsPlatform::Windows,
                    "macos" => OsPlatform::Macos,
                    _ => return Err(bad(name)),
                });
            }
            "--exe" => o.exe = Some(s),
            "--out" => o.out = Some(PathBuf::from(v)),
            "--bundle-id" => o.bundle_id = s,
            "--version" => o.version = s,
            "--extra-ext" => o.extra_ext = s,
            _ => o.ignore_ext = s,
        }
    }
    if !plist_only {
        let platform = o
            .platform
            .ok_or_else(|| UsageError::MissingValue("--platform".into()))?;
        if o.out.is_none() {
            return Err(UsageError::MissingValue("--out".into()));
        }
        if platform == OsPlatform::Windows && o.exe.is_none() {
            return Err(UsageError::MissingValue("--exe".into()));
        }
    }
    Ok(Invocation::OsIntegration(o))
}

/// 프로그램 이름을 뺀 인자를 해석한다. `--help`·`-h`는 다른 오류보다 먼저다.
pub fn parse(args: &[OsString]) -> Result<Invocation, UsageError> {
    let before_dashes = args.iter().take_while(|a| a.to_str() != Some("--"));
    if before_dashes
        .clone()
        .any(|a| matches!(a.to_str(), Some("-h" | "--help")))
    {
        return Ok(Invocation::Help);
    }
    let first = args.first().ok_or(UsageError::NoCommand)?;
    match first.to_str() {
        Some("help") => Ok(Invocation::Help),
        Some("--version" | "-V") => Ok(Invocation::Version),
        Some("convert") => parse_convert(args.get(1..).unwrap_or_default()),
        Some("os-integration") => parse_os_integration(args.get(1..).unwrap_or_default()),
        _ => Err(UsageError::UnknownCommand(
            first.to_string_lossy().into_owned(),
        )),
    }
}

#[cfg(test)]
#[path = "tests_args.rs"]
mod tests;
