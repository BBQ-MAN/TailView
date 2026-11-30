//! 일괄 변환 대화상자의 입력 칸 모델(M13b). 칸의 글자(숫자는 글자로 쥔다: 지웠다 다시 쓰는 중에도 칸이 안 튄다)를
//! 코어 `ConvertOptions`로 바꾸고 검사한다. egui를 모른다. 디코드·변환 로직은 없다(코어 `ConvertTask`가 한다).

use std::path::PathBuf;
use tailview_core::MsgKey;
use tailview_core::convert::{
    ConvertOptions, MAX_OUT_SIDE, OnExists, OptionProblem, OutFormat, Padding, PresetMode,
    ResizePreset, ResizeSpec,
};

/// 크기 맞춤 방식(대화상자의 라디오).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SizeMode {
    Keep,
    MaxSide,
    Box,
}

/// 칸 값이 틀린 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FormProblem {
    Size,
    Pad,
    Option(OptionProblem),
}

impl FormProblem {
    pub(super) fn msg_key(self) -> MsgKey {
        match self {
            Self::Size => MsgKey::ConvertBadSize,
            Self::Pad => MsgKey::ConvertBadPad,
            Self::Option(p) => option_problem_key(p),
        }
    }
}

pub(super) fn option_problem_key(p: OptionProblem) -> MsgKey {
    match p {
        OptionProblem::Quality => MsgKey::ConvertBadQuality,
        OptionProblem::Jobs | OptionProblem::ResizeValue => MsgKey::ConvertBadSize,
        OptionProblem::PadValue => MsgKey::ConvertBadPad,
        OptionProblem::Prefix => MsgKey::ConvertBadPrefix,
        OptionProblem::Suffix => MsgKey::ConvertBadSuffix,
        OptionProblem::PresetName | OptionProblem::PresetValue => MsgKey::ConvertBadPreset,
        OptionProblem::TooManyPresets => MsgKey::ConvertTooMany,
    }
}

/// 대화상자 입력 칸.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ConvertForm {
    pub format: OutFormat,
    pub quality: u8,
    pub size_mode: SizeMode,
    pub max_side: String,
    pub width: String,
    pub height: String,
    pub upscale: bool,
    pub pad: String,
    pub copy_exif: bool,
    pub prefix: String,
    pub suffix: String,
    pub on_exists: OnExists,
    pub delete_source: bool,
    pub out_dir: Option<PathBuf>,
    pub preset_name: String,
    pub preset_sel: Option<usize>,
}

fn num(v: Option<u32>) -> String {
    v.map_or_else(String::new, |v| v.to_string())
}

/// 빈 칸 = 제한 없음(`Ok(None)`), 숫자 = 1~`MAX_OUT_SIDE`, 그 밖 = 오류.
fn side(s: &str) -> Result<Option<u32>, FormProblem> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    s.parse::<u32>()
        .ok()
        .filter(|v| (1..=MAX_OUT_SIDE).contains(v))
        .map(Some)
        .ok_or(FormProblem::Size)
}

impl ConvertForm {
    /// 설정에 기억해 둔 옵션으로 채운다. 원본 삭제는 늘 꺼져 있고 출력 폴더는 "원본 옆"이다.
    pub(super) fn from_options(o: &ConvertOptions) -> Self {
        let (size_mode, max_side, width, height) = match o.resize {
            ResizeSpec::None => (SizeMode::Keep, String::new(), String::new(), String::new()),
            ResizeSpec::MaxSide(n) => (
                SizeMode::MaxSide,
                n.to_string(),
                String::new(),
                String::new(),
            ),
            ResizeSpec::Fit { width, height } => {
                (SizeMode::Box, String::new(), num(width), num(height))
            }
        };
        Self {
            format: o.format,
            quality: o.quality,
            size_mode,
            max_side,
            width,
            height,
            upscale: o.upscale,
            pad: if o.pad.is_none() {
                String::new()
            } else {
                o.pad.top.to_string()
            },
            copy_exif: o.copy_exif,
            prefix: o.prefix.clone(),
            suffix: o.suffix.clone(),
            on_exists: if o.on_exists == OnExists::Rename {
                OnExists::Rename
            } else {
                OnExists::Skip
            },
            delete_source: false,
            out_dir: None,
            preset_name: String::new(),
            preset_sel: None,
        }
    }

    /// 칸 값을 코어 옵션으로. 틀린 칸이 있으면 이유(어디서도 조용히 고치지 않는다).
    pub(super) fn options(&self) -> Result<ConvertOptions, FormProblem> {
        let mut o = ConvertOptions::new(self.format);
        o.quality = self.quality;
        o.resize = match self.size_mode {
            SizeMode::Keep => ResizeSpec::None,
            SizeMode::MaxSide => {
                ResizeSpec::MaxSide(side(&self.max_side)?.ok_or(FormProblem::Size)?)
            }
            SizeMode::Box => {
                let (width, height) = (side(&self.width)?, side(&self.height)?);
                if width.is_none() && height.is_none() {
                    return Err(FormProblem::Size);
                }
                ResizeSpec::Fit { width, height }
            }
        };
        o.upscale = self.upscale;
        let pad = self.pad.trim();
        if !pad.is_empty() {
            let px = pad.parse::<u32>().map_err(|_| FormProblem::Pad)?;
            if px > MAX_OUT_SIDE {
                return Err(FormProblem::Pad);
            }
            o.pad = Padding::uniform(px);
        }
        o.copy_exif = self.copy_exif;
        o.prefix.clone_from(&self.prefix);
        o.suffix.clone_from(&self.suffix);
        o.on_exists = self.on_exists;
        o.delete_source = self.delete_source;
        o.validate().map_err(FormProblem::Option)?;
        Ok(o)
    }

    /// 프리셋의 크기를 칸에 넣는다.
    pub(super) fn apply_preset(&mut self, p: &ResizePreset) {
        match p.mode {
            PresetMode::MaxSide => {
                self.size_mode = SizeMode::MaxSide;
                self.max_side = p.width.to_string();
            }
            PresetMode::Fit => {
                self.size_mode = SizeMode::Box;
                self.width = p.width.to_string();
                self.height = p.height.to_string();
            }
        }
    }

    /// 지금 크기 칸으로 프리셋을 만든다(이름은 `preset_name`). 크기를 안 줄이는 방식이거나 한쪽이 비면 오류.
    pub(super) fn to_preset(&self) -> Result<ResizePreset, FormProblem> {
        let p = match self.options()?.resize {
            ResizeSpec::MaxSide(n) => ResizePreset {
                name: self.preset_name.trim().to_owned(),
                width: n,
                height: 0,
                mode: PresetMode::MaxSide,
            },
            ResizeSpec::Fit {
                width: Some(width),
                height: Some(height),
            } => ResizePreset {
                name: self.preset_name.trim().to_owned(),
                width,
                height,
                mode: PresetMode::Fit,
            },
            _ => return Err(FormProblem::Size),
        };
        p.validate().map_err(FormProblem::Option)?;
        Ok(p)
    }
}
