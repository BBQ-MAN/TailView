//! 크기 프리셋(M13 #L2)의 설정 저장·읽기. 설정 파일은 신뢰할 수 없는 입력이다: 읽을 때 값·개수·이름을 다시 검사한다.

use super::*;
use crate::convert::{MAX_PRESETS, PresetMode, ResizePreset};

fn preset(name: &str, w: u32, h: u32, mode: PresetMode) -> ResizePreset {
    ResizePreset {
        name: name.into(),
        width: w,
        height: h,
        mode,
    }
}

#[test]
fn presets_default_to_none_and_round_trip() {
    assert!(Settings::default().convert_presets.is_empty());
    let s = Settings {
        convert_presets: vec![
            preset("웹용 (Full HD)", 1920, 1080, PresetMode::Fit),
            preset("썸네일", 300, 300, PresetMode::MaxSide),
        ],
        ..Settings::default()
    };
    let back = Settings::parse(&s.to_text());
    assert_eq!(back.convert_presets, s.convert_presets);
    assert_eq!(back, s);
}

#[test]
fn invalid_preset_lines_are_dropped_one_by_one() {
    let text = "version = 1\n\
        resize_preset = ok\t800\t600\tfit\n\
        resize_preset = zero\t0\t600\tfit\n\
        resize_preset = huge\t999999\t600\tfit\n\
        resize_preset = \t10\t10\tfit\n\
        resize_preset = noheight\t10\n\
        resize_preset = badmode\t10\t10\tstretch\n\
        resize_preset = text\tabc\t10\tfit\n\
        resize_preset = OK\t100\t100\tfit\n\
        resize_preset = last\t400\t0\tmax\n";
    let s = Settings::parse(text);
    // "OK"는 "ok"와 이름이 같아(대소문자 무시) 버린다. 높이 0은 max 방식에서만 허용(값을 쓰지 않는다).
    let names: Vec<&str> = s.convert_presets.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["ok", "last"]);
}

#[test]
fn too_many_preset_lines_are_cut_at_the_limit() {
    let mut text = String::from("version = 1\n");
    for i in 0..(MAX_PRESETS + 10) {
        text.push_str(&format!("resize_preset = p{i}\t10\t10\tfit\n"));
    }
    assert_eq!(Settings::parse(&text).convert_presets.len(), MAX_PRESETS);
}

#[test]
fn a_preset_name_that_would_break_the_line_format_is_not_written() {
    let s = Settings {
        convert_presets: vec![
            preset("tab\there", 10, 10, PresetMode::Fit),
            preset("new\nline", 10, 10, PresetMode::Fit),
            preset("fine", 10, 10, PresetMode::Fit),
        ],
        ..Settings::default()
    };
    let back = Settings::parse(&s.to_text());
    let names: Vec<&str> = back
        .convert_presets
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["fine"]);
}

#[test]
fn an_external_change_to_presets_is_merged_only_when_we_did_not_change_them() {
    let base = Settings::default();
    let disk = Settings {
        convert_presets: vec![preset("from disk", 100, 100, PresetMode::Fit)],
        ..Settings::default()
    };
    let mut mine = base.clone();
    mine.merge_external(&base, &disk);
    assert_eq!(mine.convert_presets, disk.convert_presets);
    let mut mine = base.clone();
    mine.convert_presets = vec![preset("mine", 50, 50, PresetMode::Fit)];
    mine.merge_external(&base, &disk);
    assert_eq!(mine.convert_presets[0].name, "mine");
}

// ---- 마지막 변환 옵션(M13b) ----

use crate::convert::{ConvertOptions, OnExists, OutFormat, ResizeSpec};

fn last(f: impl FnOnce(&mut ConvertOptions)) -> Settings {
    let mut s = Settings::default();
    f(&mut s.convert_last);
    s
}

#[test]
fn the_default_last_options_are_the_safe_ones() {
    let o = Settings::default().convert_last;
    assert_eq!(o, ConvertOptions::new(OutFormat::Png));
    assert_eq!(o.on_exists, OnExists::Skip);
    assert!(!o.delete_source && !o.copy_exif && !o.upscale);
}

#[test]
fn last_options_round_trip() {
    let s = last(|o| {
        o.format = OutFormat::Jpeg;
        o.quality = 72;
        o.resize = ResizeSpec::Fit {
            width: Some(1920),
            height: None,
        };
        o.upscale = true;
        o.pad = crate::convert::Padding::uniform(12);
        o.prefix = "web_".into();
        o.suffix = "_small".into();
        o.on_exists = OnExists::Rename;
        o.copy_exif = true;
    });
    assert_eq!(Settings::parse(&s.to_text()), s);
    for spec in [
        ResizeSpec::None,
        ResizeSpec::MaxSide(640),
        ResizeSpec::Fit {
            width: None,
            height: Some(480),
        },
        ResizeSpec::Fit {
            width: Some(800),
            height: Some(600),
        },
    ] {
        let s = last(|o| o.resize = spec);
        assert_eq!(Settings::parse(&s.to_text()).convert_last.resize, spec);
    }
}

#[test]
fn delete_source_and_overwrite_are_never_remembered() {
    let s = last(|o| {
        o.delete_source = true;
        o.on_exists = OnExists::Overwrite;
    });
    let text = s.to_text();
    assert!(!text.contains("delete"), "{text}");
    let back = Settings::parse(&text).convert_last;
    assert!(!back.delete_source);
    assert_eq!(back.on_exists, OnExists::Skip);
    // 손으로 적어 넣어도 읽지 않는다.
    let back = Settings::parse(
        "version = 1\nconvert_delete_source = true\nconvert_on_exists = overwrite\nconvert_format = webp\n",
    )
    .convert_last;
    assert!(!back.delete_source);
    assert_eq!(back.on_exists, OnExists::Skip);
    assert_eq!(back.format, OutFormat::WebP);
}

#[test]
fn bad_last_option_values_fall_back_one_by_one() {
    let text = "version = 1\n\
        convert_format = tiff\n\
        convert_quality = 0\n\
        convert_resize = fit:0x10\n\
        convert_pad = 99999999\n\
        convert_prefix = a/b\n\
        convert_suffix = _ok\n\
        convert_upscale = maybe\n";
    let o = Settings::parse(text).convert_last;
    let d = ConvertOptions::new(OutFormat::Png);
    assert_eq!(o.format, OutFormat::Tiff);
    assert_eq!(o.quality, d.quality, "범위 밖 화질");
    assert_eq!(o.resize, ResizeSpec::None, "값 0");
    assert!(o.pad.is_none(), "큰 여백");
    assert_eq!(o.prefix, "", "구분자가 든 접두");
    assert_eq!(o.suffix, "_ok");
    assert!(!o.upscale);
    for r in [
        "max:",
        "max:abc",
        "fit:",
        "fit:x",
        "fit:10",
        "bogus",
        "max:99999",
    ] {
        let t = format!("version = 1\nconvert_resize = {r}\n");
        assert_eq!(
            Settings::parse(&t).convert_last.resize,
            ResizeSpec::None,
            "{r}"
        );
    }
}

#[test]
fn an_external_change_to_last_options_is_merged_only_when_we_did_not_change_them() {
    let base = Settings::default();
    let disk = last(|o| o.format = OutFormat::WebP);
    let mut mine = base.clone();
    mine.merge_external(&base, &disk);
    assert_eq!(mine.convert_last.format, OutFormat::WebP);
    let mut mine = last(|o| o.format = OutFormat::Bmp);
    mine.merge_external(&base, &disk);
    assert_eq!(mine.convert_last.format, OutFormat::Bmp);
}
