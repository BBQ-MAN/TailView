//! 일괄 변환 대화상자의 마지막 옵션(M13b)을 설정 줄(`convert_*`)로 읽고 쓴다. 파일은 신뢰할 수 없는 입력이라 값마다
//! 범위를 다시 보고 틀린 값은 그 항목만 기본값으로 둔다. **원본 삭제와 덮어쓰기는 쓰지도 읽지도 않는다**: 대화상자는
//! 늘 안전한 값(삭제 꺼짐·건너뜀)에서 시작한다.

use super::{MAX_PATH_BYTES, Settings, line_safe, parse_bool};
use crate::convert::{ConvertOptions, MAX_OUT_SIDE, OnExists, OutFormat, Padding, ResizeSpec};

fn side(s: &str) -> Option<u32> {
    s.parse::<u32>()
        .ok()
        .filter(|v| (1..=MAX_OUT_SIDE).contains(v))
}

fn parse_resize(v: &str) -> Option<ResizeSpec> {
    if v == "none" {
        return Some(ResizeSpec::None);
    }
    if let Some(n) = v.strip_prefix("max:") {
        return side(n).map(ResizeSpec::MaxSide);
    }
    let (w, h) = v.strip_prefix("fit:")?.split_once('x')?;
    let one = |t: &str| {
        if t.is_empty() {
            Some(None)
        } else {
            side(t).map(Some)
        }
    };
    let (width, height) = (one(w)?, one(h)?);
    (width.is_some() || height.is_some()).then_some(ResizeSpec::Fit { width, height })
}

fn resize_text(r: ResizeSpec) -> String {
    let n = |v: Option<u32>| v.map_or_else(String::new, |v| v.to_string());
    match r {
        ResizeSpec::None => "none".into(),
        ResizeSpec::MaxSide(v) => format!("max:{v}"),
        ResizeSpec::Fit { width, height } => format!("fit:{}x{}", n(width), n(height)),
    }
}

impl Settings {
    pub(super) fn parse_convert_last(&mut self, pairs: &[(&str, &str)]) {
        let get = |key: &str| pairs.iter().rev().find(|(k, _)| *k == key).map(|(_, v)| *v);
        let o = &mut self.convert_last;
        if let Some(f) = get("convert_format").and_then(OutFormat::parse) {
            o.format = f;
        }
        if let Some(q) = get("convert_quality")
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|q| (1..=100).contains(q))
        {
            o.quality = q;
        }
        if let Some(r) = get("convert_resize").and_then(parse_resize) {
            o.resize = r;
        }
        if let Some(px) = get("convert_pad").and_then(|v| v.parse::<u32>().ok())
            && px <= MAX_OUT_SIDE
        {
            o.pad = Padding::uniform(px);
        }
        for (key, slot) in [
            ("convert_upscale", &mut o.upscale),
            ("convert_copy_exif", &mut o.copy_exif),
        ] {
            if let Some(b) = get(key).and_then(parse_bool) {
                *slot = b;
            }
        }
        // 접두·접미는 옵션 검사(파일 이름으로 쓸 수 있는가)를 통과해야 한다. 틀리면 그 칸만 비운다.
        for (key, is_prefix) in [("convert_prefix", true), ("convert_suffix", false)] {
            let Some(v) = get(key).filter(|v| line_safe(v)) else {
                continue;
            };
            let mut probe = ConvertOptions::new(o.format);
            if is_prefix {
                probe.prefix = v.to_owned();
            } else {
                probe.suffix = v.to_owned();
            }
            if probe.validate().is_ok() {
                if is_prefix {
                    o.prefix = probe.prefix;
                } else {
                    o.suffix = probe.suffix;
                }
            }
        }
        // 덮어쓰기는 읽지 않는다(건너뜀·새 이름만).
        o.on_exists = match get("convert_on_exists").and_then(OnExists::parse) {
            Some(OnExists::Rename) => OnExists::Rename,
            _ => OnExists::Skip,
        };
    }

    pub(super) fn convert_last_text(&self, out: &mut String) {
        let o = &self.convert_last;
        let mut line = |k: &str, v: String| out.push_str(&format!("{k} = {v}\n"));
        line("convert_format", o.format.name().into());
        line("convert_quality", o.quality.to_string());
        line("convert_resize", resize_text(o.resize));
        line("convert_upscale", o.upscale.to_string());
        line("convert_pad", o.pad.top.to_string());
        line("convert_copy_exif", o.copy_exif.to_string());
        if line_safe(&o.prefix) && o.prefix.len() <= MAX_PATH_BYTES {
            line("convert_prefix", o.prefix.clone());
        }
        if line_safe(&o.suffix) && o.suffix.len() <= MAX_PATH_BYTES {
            line("convert_suffix", o.suffix.clone());
        }
        let exists = if o.on_exists == OnExists::Rename {
            "rename"
        } else {
            "skip"
        };
        line("convert_on_exists", exists.into());
    }
}
