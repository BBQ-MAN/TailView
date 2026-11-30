use super::*;
use tailview_core::convert::{OnExists, OutFormat, Padding, ResizeSpec};

fn p(args: &[&str]) -> Result<Invocation, UsageError> {
    let v: Vec<OsString> = args.iter().map(OsString::from).collect();
    parse(&v)
}

fn conv(args: &[&str]) -> ConvertArgs {
    match p(args) {
        Ok(Invocation::Convert(c)) => *c,
        other => panic!("convert가 아니다: {other:?}"),
    }
}

fn bad(args: &[&str]) -> UsageError {
    p(args).unwrap_err()
}

#[test]
fn minimal_convert_uses_the_safe_defaults() {
    let c = conv(&["convert", "a.png", "--to", "webp"]);
    assert_eq!(c.inputs, [PathBuf::from("a.png")]);
    assert_eq!(c.options.format, OutFormat::WebP);
    assert_eq!(c.options.on_exists, OnExists::Skip);
    assert!(!c.options.delete_source && !c.options.copy_exif && !c.options.upscale);
    assert!(c.options.fix_orientation);
    assert_eq!(c.options.resize, ResizeSpec::None);
    assert!(c.options.pad.is_none());
    assert_eq!(c.out_dir, None);
    assert!(!c.recursive && !c.dry_run && !c.json);
}

#[test]
fn every_option_is_read_in_both_spellings() {
    let c = conv(&[
        "convert",
        "a.png",
        "dir",
        "--to",
        "jpg",
        "--out=outdir",
        "--quality",
        "75",
        "--max-side=1200",
        "--upscale",
        "--pad",
        "8",
        "--pad-color",
        "#ff000080",
        "--background",
        "00ff00",
        "--prefix=pre_",
        "--suffix",
        "_post",
        "--on-exists",
        "rename",
        "--delete-source",
        "--copy-exif",
        "--no-fix-orientation",
        "--jobs",
        "3",
        "--recursive",
        "--dry-run",
        "--json",
        "--lang",
        "en",
    ]);
    assert_eq!(c.inputs, [PathBuf::from("a.png"), PathBuf::from("dir")]);
    assert_eq!(c.out_dir, Some(PathBuf::from("outdir")));
    let o = &c.options;
    assert_eq!(o.format, OutFormat::Jpeg);
    assert_eq!(o.quality, 75);
    assert_eq!(o.resize, ResizeSpec::MaxSide(1200));
    assert!(o.upscale);
    assert_eq!(
        o.pad,
        Padding {
            color: [255, 0, 0, 128],
            ..Padding::uniform(8)
        }
    );
    assert_eq!(o.background, [0, 255, 0]);
    assert_eq!((o.prefix.as_str(), o.suffix.as_str()), ("pre_", "_post"));
    assert_eq!(o.on_exists, OnExists::Rename);
    assert!(o.delete_source && o.copy_exif && !o.fix_orientation);
    assert_eq!(o.jobs, 3);
    assert!(c.recursive && c.dry_run && c.json);
    assert_eq!(c.lang, Some(Lang::En));
}

#[test]
fn short_options_work() {
    let c = conv(&["convert", "-r", "-n", "-o", "out", "a.png", "--to", "png"]);
    assert!(c.recursive && c.dry_run);
    assert_eq!(c.out_dir, Some(PathBuf::from("out")));
}

#[test]
fn resize_accepts_both_sides_or_one() {
    let r = |s: &str| {
        conv(&["convert", "a", "--to", "png", "--resize", s])
            .options
            .resize
    };
    assert_eq!(
        r("800x600"),
        ResizeSpec::Fit {
            width: Some(800),
            height: Some(600)
        }
    );
    assert_eq!(
        r("800x"),
        ResizeSpec::Fit {
            width: Some(800),
            height: None
        }
    );
    assert_eq!(
        r("x600"),
        ResizeSpec::Fit {
            width: None,
            height: Some(600)
        }
    );
    assert_eq!(
        r("800X600"),
        ResizeSpec::Fit {
            width: Some(800),
            height: Some(600)
        }
    );
}

#[test]
fn every_format_name_is_accepted() {
    for (name, f) in [
        ("jpeg", OutFormat::Jpeg),
        ("jpg", OutFormat::Jpeg),
        ("PNG", OutFormat::Png),
        ("webp", OutFormat::WebP),
        ("gif", OutFormat::Gif),
        ("bmp", OutFormat::Bmp),
        ("tif", OutFormat::Tiff),
        ("tiff", OutFormat::Tiff),
        ("qoi", OutFormat::Qoi),
    ] {
        assert_eq!(
            conv(&["convert", "a", "--to", name]).options.format,
            f,
            "{name}"
        );
    }
}

#[test]
fn usage_errors_are_specific() {
    assert_eq!(bad(&[]), UsageError::NoCommand);
    assert_eq!(
        bad(&["frobnicate"]),
        UsageError::UnknownCommand("frobnicate".into())
    );
    assert_eq!(
        bad(&["convert", "a", "--to", "png", "--bogus"]),
        UsageError::UnknownOption("--bogus".into())
    );
    assert_eq!(
        bad(&["convert", "a", "--to", "png", "-x"]),
        UsageError::UnknownOption("-x".into())
    );
    assert_eq!(bad(&["convert", "a"]), UsageError::MissingFormat);
    assert_eq!(bad(&["convert", "--to", "png"]), UsageError::NoInputs);
    assert_eq!(
        bad(&["convert", "a", "--to"]),
        UsageError::MissingValue("--to".into())
    );
    assert_eq!(
        bad(&["convert", "a", "--to", "png", "--out"]),
        UsageError::MissingValue("--out".into())
    );
    // 값 자리에 다른 옵션이 오면 값이 빠진 것이다(옵션을 삼키지 않는다).
    assert_eq!(
        bad(&["convert", "a", "--to", "png", "--out", "--json"]),
        UsageError::MissingValue("--out".into())
    );
    // 플래그에 값을 붙였다.
    assert_eq!(
        bad(&["convert", "a", "--to", "png", "--json=1"]),
        UsageError::BadValue("--json".into())
    );
}

#[test]
fn out_of_range_and_malformed_values_are_refused() {
    let base = ["convert", "a", "--to", "jpg"];
    let with = |extra: &[&str]| {
        let mut v = base.to_vec();
        v.extend_from_slice(extra);
        bad(&v)
    };
    for (opt, val) in [
        ("--quality", "0"),
        ("--quality", "101"),
        ("--quality", "abc"),
        ("--quality", "-5"),
        ("--quality", ""),
        ("--max-side", "0"),
        ("--max-side", "40000"),
        ("--max-side", "1.5"),
        ("--resize", "800"),
        ("--resize", "x"),
        ("--resize", "0x10"),
        ("--resize", "10x40000"),
        ("--resize", "axb"),
        ("--pad", "40000"),
        ("--pad", "-1"),
        ("--pad-color", "red"),
        ("--pad-color", "12345"),
        ("--pad-color", "gg0000"),
        ("--background", "ff00"),
        ("--background", "ff0000ff"),
        ("--jobs", "0"),
        ("--jobs", "21"),
        ("--jobs", "many"),
        ("--on-exists", "ask"),
        ("--to", "avif"),
        ("--to", "heic"),
        ("--lang", "fr"),
    ] {
        assert_eq!(
            with(&[opt, val]),
            UsageError::BadValue(opt.into()),
            "{opt} {val}"
        );
    }
}

#[test]
fn names_that_cannot_be_file_names_are_usage_errors() {
    for (opt, val) in [
        ("--prefix", "a/b"),
        ("--prefix", "..\\x"),
        ("--suffix", "a/b"),
        ("--suffix", "x\u{0}y"),
        ("--prefix", "CON/"),
    ] {
        assert_eq!(
            bad(&["convert", "a", "--to", "png", opt, val]),
            UsageError::BadValue(opt.into()),
            "{opt} {val:?}"
        );
    }
}

#[test]
fn resize_and_max_side_cannot_be_combined() {
    assert_eq!(
        bad(&[
            "convert",
            "a",
            "--to",
            "png",
            "--max-side",
            "100",
            "--resize",
            "10x10"
        ]),
        UsageError::Conflict("--max-side".into(), "--resize".into())
    );
}

#[test]
fn double_dash_ends_options_so_odd_file_names_are_paths() {
    let c = conv(&["convert", "--to", "png", "--", "--weird.png", "-x.jpg"]);
    assert_eq!(
        c.inputs,
        [PathBuf::from("--weird.png"), PathBuf::from("-x.jpg")]
    );
}

#[test]
fn help_and_version_win_over_everything_else() {
    assert_eq!(p(&["--help"]), Ok(Invocation::Help));
    assert_eq!(p(&["-h"]), Ok(Invocation::Help));
    assert_eq!(p(&["convert", "--help"]), Ok(Invocation::Help));
    assert_eq!(p(&["convert", "--bogus", "-h"]), Ok(Invocation::Help));
    assert_eq!(p(&["help"]), Ok(Invocation::Help));
    assert_eq!(p(&["--version"]), Ok(Invocation::Version));
    assert_eq!(p(&["-V"]), Ok(Invocation::Version));
}

#[cfg(unix)]
#[test]
fn paths_that_are_not_text_are_kept_but_text_options_must_be_text() {
    use std::os::unix::ffi::OsStringExt;
    let raw = OsString::from_vec(b"bad\xff.png".to_vec());
    let args = vec![
        OsString::from("convert"),
        raw.clone(),
        OsString::from("--to"),
        OsString::from("png"),
    ];
    let Ok(Invocation::Convert(c)) = parse(&args) else {
        panic!()
    };
    assert_eq!(c.inputs, [PathBuf::from(raw.clone())]);
    let args = vec![
        OsString::from("convert"),
        OsString::from("a"),
        OsString::from("--to"),
        OsString::from("png"),
        OsString::from("--prefix"),
        raw,
    ];
    assert_eq!(parse(&args), Err(UsageError::BadValue("--prefix".into())));
}

#[test]
fn no_fix_orientation_needs_copy_exif() {
    assert_eq!(
        bad(&["convert", "a", "--to", "png", "--no-fix-orientation"]),
        UsageError::Requires("--no-fix-orientation".into(), "--copy-exif".into())
    );
    let c = conv(&[
        "convert",
        "a",
        "--to",
        "png",
        "--copy-exif",
        "--no-fix-orientation",
    ]);
    assert!(!c.options.fix_orientation);
}
