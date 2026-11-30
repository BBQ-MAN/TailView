use super::*;
use crate::convert::options::{OnExists, OutFormat};
use crate::testutil::TempDir;

fn opts(format: OutFormat, on: OnExists) -> ConvertOptions {
    ConvertOptions {
        on_exists: on,
        ..ConvertOptions::new(format)
    }
}

fn job(inputs: Vec<PathBuf>, out: Option<&Path>, o: ConvertOptions) -> ConvertJob {
    ConvertJob {
        inputs,
        out_dir: out.map(Path::to_path_buf),
        options: o,
    }
}

fn kinds(items: &[PlannedItem]) -> Vec<String> {
    items
        .iter()
        .map(|i| match &i.action {
            PlanAction::Write { name, .. } => format!("write:{name}"),
            PlanAction::Skip { reason, .. } => format!("skip:{reason:?}"),
            PlanAction::Reject(e) => format!("reject:{:?}", e.kind),
        })
        .collect()
}

// ---- 이름 ----

#[test]
fn name_is_prefix_stem_suffix_and_the_new_extension() {
    let o = ConvertOptions {
        prefix: "web_".into(),
        suffix: "_small".into(),
        ..ConvertOptions::new(OutFormat::WebP)
    };
    assert_eq!(
        output_name(Path::new("/x/Photo.PNG"), &o).unwrap(),
        "web_Photo_small.webp"
    );
    assert_eq!(
        output_name(Path::new("a.tar.gz.jpg"), &o).unwrap(),
        "web_a.tar.gz_small.webp"
    );
    assert_eq!(
        output_name(Path::new("noext"), &o).unwrap(),
        "web_noext_small.webp"
    );
}

#[test]
fn unicode_and_spaces_are_kept() {
    let o = opts(OutFormat::Png, OnExists::Skip);
    assert_eq!(
        output_name(Path::new("/x/한글 사진 🐶.jpg"), &o).unwrap(),
        "한글 사진 🐶.png"
    );
}

#[test]
fn a_name_that_cannot_be_a_file_name_is_refused() {
    let o = opts(OutFormat::Png, OnExists::Skip);
    // 예약된 장치 이름.
    for s in ["CON.jpg", "nul.bmp", "COM1.gif"] {
        assert_eq!(
            output_name(Path::new(s), &o).unwrap_err().kind,
            ErrorKind::BadName,
            "{s}"
        );
    }
    // 너무 긴 이름(255바이트 초과).
    let long = format!("{}.jpg", "가".repeat(90));
    assert_eq!(
        output_name(Path::new(&long), &o).unwrap_err().kind,
        ErrorKind::BadName
    );
    // 접두 때문에 길어진다.
    let o2 = ConvertOptions {
        prefix: "x".repeat(60),
        ..o.clone()
    };
    let near = format!("{}.jpg", "a".repeat(200));
    assert_eq!(
        output_name(Path::new(&near), &o2).unwrap_err().kind,
        ErrorKind::BadName
    );
}

#[cfg(unix)]
#[test]
fn a_source_name_that_is_not_text_is_refused_not_mangled() {
    use std::os::unix::ffi::OsStrExt;
    let p = Path::new(OsStr::from_bytes(b"bad\xff\xfename.jpg"));
    assert_eq!(
        output_name(p, &opts(OutFormat::Png, OnExists::Skip))
            .unwrap_err()
            .kind,
        ErrorKind::BadName
    );
}

// ---- 옵션 검증 ----

#[test]
fn affixes_with_separators_or_control_characters_are_invalid_options() {
    for bad in [
        "a/b", "a\\b", "../x", "x/", "a\u{0}b", "a\nb", "CON/", "a:b", "x*",
    ] {
        for field in 0..2 {
            let mut o = ConvertOptions::new(OutFormat::Png);
            if field == 0 {
                o.prefix = bad.into();
            } else {
                o.suffix = bad.into();
            }
            let want = if field == 0 {
                OptionProblem::Prefix
            } else {
                OptionProblem::Suffix
            };
            assert_eq!(o.validate(), Err(want), "{bad:?} field {field}");
        }
    }
    // ".."(점 둘)은 다른 글자와 붙으면 그냥 이름 글자다.
    let ok = ConvertOptions {
        prefix: "..".into(),
        suffix: " v2".into(),
        ..ConvertOptions::new(OutFormat::Png)
    };
    assert_eq!(ok.validate(), Ok(()));
}

#[test]
fn option_ranges_are_checked() {
    let base = ConvertOptions::new(OutFormat::Jpeg);
    assert_eq!(base.validate(), Ok(()));
    for q in [0u8, 101, 255] {
        assert_eq!(
            ConvertOptions {
                quality: q,
                ..base.clone()
            }
            .validate(),
            Err(OptionProblem::Quality)
        );
    }
    assert_eq!(
        ConvertOptions {
            jobs: 21,
            ..base.clone()
        }
        .validate(),
        Err(OptionProblem::Jobs)
    );
    assert_eq!(
        ConvertOptions {
            jobs: 20,
            ..base.clone()
        }
        .validate(),
        Ok(())
    );
    use crate::convert::options::ResizeSpec as R;
    for bad in [
        R::MaxSide(0),
        R::MaxSide(32_769),
        R::Fit {
            width: None,
            height: None,
        },
        R::Fit {
            width: Some(0),
            height: Some(10),
        },
        R::Fit {
            width: Some(10),
            height: Some(40_000),
        },
    ] {
        assert_eq!(
            ConvertOptions {
                resize: bad,
                ..base.clone()
            }
            .validate(),
            Err(OptionProblem::ResizeValue),
            "{bad:?}"
        );
    }
    let pad = crate::convert::options::Padding::uniform(40_000);
    assert_eq!(
        ConvertOptions {
            pad,
            ..base.clone()
        }
        .validate(),
        Err(OptionProblem::PadValue)
    );
}

#[test]
fn worker_count_is_clamped() {
    let mut o = ConvertOptions::new(OutFormat::Png);
    assert!((1..=20).contains(&o.worker_count()));
    o.jobs = 3;
    assert_eq!(o.worker_count(), 3);
}

// ---- 덮어쓰기 안전 ----

#[test]
fn output_equal_to_the_input_is_refused_under_every_policy() {
    let d = TempDir::new();
    let a = d.write("a.png", b"original");
    for on in [OnExists::Skip, OnExists::Rename, OnExists::Overwrite] {
        let items = plan_batch(&job(vec![a.clone()], None, opts(OutFormat::Png, on))).unwrap();
        assert_eq!(kinds(&items), ["reject:SameFile"], "{on:?}");
    }
    // 출력 폴더를 같은 폴더로 지정해도 같다.
    let items = plan_batch(&job(
        vec![a],
        Some(d.path()),
        opts(OutFormat::Png, OnExists::Overwrite),
    ))
    .unwrap();
    assert_eq!(kinds(&items), ["reject:SameFile"]);
    assert_eq!(std::fs::read(d.path().join("a.png")).unwrap(), b"original");
}

#[test]
fn a_dot_dot_path_to_the_same_file_is_refused() {
    let d = TempDir::new();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    d.write("a.png", b"original");
    let sneaky = d.path().join("sub").join("..").join("a.png");
    let items = plan_batch(&job(
        vec![sneaky],
        Some(&d.path().join("sub").join("..")),
        opts(OutFormat::Png, OnExists::Overwrite),
    ))
    .unwrap();
    assert_eq!(kinds(&items), ["reject:SameFile"]);
}

#[cfg(unix)]
#[test]
fn a_symlink_that_leads_to_the_input_is_the_same_file() {
    let d = TempDir::new();
    let a = d.write("a.png", b"original");
    let out = d.path().join("out");
    std::fs::create_dir(&out).unwrap();
    std::os::unix::fs::symlink(&a, out.join("a.png")).unwrap();
    for on in [OnExists::Skip, OnExists::Rename, OnExists::Overwrite] {
        let items =
            plan_batch(&job(vec![a.clone()], Some(&out), opts(OutFormat::Png, on))).unwrap();
        assert_eq!(kinds(&items), ["reject:SameFile"], "{on:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_hard_link_to_the_input_is_the_same_file() {
    let d = TempDir::new();
    let a = d.write("a.png", b"original");
    let out = d.path().join("out");
    std::fs::create_dir(&out).unwrap();
    std::fs::hard_link(&a, out.join("a.png")).unwrap();
    let items = plan_batch(&job(
        vec![a],
        Some(&out),
        opts(OutFormat::Png, OnExists::Overwrite),
    ))
    .unwrap();
    assert_eq!(kinds(&items), ["reject:SameFile"]);
}

#[test]
fn a_case_variant_of_the_input_name_is_refused_on_case_insensitive_volumes() {
    let d = TempDir::new();
    let a = d.write("Photo.png", b"original");
    // 이 볼륨이 대소문자를 구분하지 않을 때만 의미가 있다.
    if !d.path().join("photo.PNG").exists() {
        return;
    }
    let mut o = opts(OutFormat::Png, OnExists::Overwrite);
    o.suffix = String::new();
    // 입력은 다른 철자로 적는다.
    let spelled = d.path().join("PHOTO.png");
    let items = plan_batch(&job(vec![spelled], None, o)).unwrap();
    assert_eq!(kinds(&items), ["reject:SameFile"]);
    assert_eq!(std::fs::read(a).unwrap(), b"original");
}

#[test]
fn skip_is_the_default_and_leaves_existing_outputs_alone() {
    let d = TempDir::new();
    let a = d.write("a.jpg", b"src");
    d.write("a.png", b"existing");
    let o = ConvertOptions::new(OutFormat::Png);
    assert_eq!(o.on_exists, OnExists::Skip);
    let items = plan_batch(&job(vec![a], None, o)).unwrap();
    assert_eq!(kinds(&items), ["skip:Exists"]);
    assert_eq!(items[0].dest().unwrap(), d.path().join("a.png"));
}

#[test]
fn rename_picks_a_free_name_and_counts_up() {
    let d = TempDir::new();
    let a = d.write("a.jpg", b"src");
    d.write("a.png", b"1");
    d.write("a (2).png", b"2");
    let items = plan_batch(&job(vec![a], None, opts(OutFormat::Png, OnExists::Rename))).unwrap();
    assert_eq!(kinds(&items), ["write:a (3).png"]);
}

#[test]
fn overwrite_replaces_other_files_but_never_another_input() {
    let d = TempDir::new();
    let jpg = d.write("x.jpg", b"jpg");
    let png = d.write("x.png", b"png-is-also-an-input");
    d.write("y.png", b"old output");
    let y = d.write("y.jpg", b"y");
    // y.jpg -> y.png: 있는 y.png는 입력이 아니라서 덮는다.
    let items = plan_batch(&job(
        vec![y],
        None,
        opts(OutFormat::Png, OnExists::Overwrite),
    ))
    .unwrap();
    assert_eq!(kinds(&items), ["write:y.png"]);
    // x.jpg -> x.png: x.png는 같은 일감의 다른 입력이라 거부(x.png -> x.png는 같은 파일).
    let items = plan_batch(&job(
        vec![jpg, png],
        None,
        opts(OutFormat::Png, OnExists::Overwrite),
    ))
    .unwrap();
    assert_eq!(kinds(&items), ["reject:SameFile", "reject:SameFile"]);
}

#[test]
fn two_inputs_with_the_same_output_name_never_share_it() {
    let d = TempDir::new();
    let png = d.write("a.png", b"1");
    let jpg = d.write("a.jpg", b"2");
    let inputs = vec![png, jpg];
    let skip = plan_batch(&job(
        inputs.clone(),
        None,
        opts(OutFormat::WebP, OnExists::Skip),
    ))
    .unwrap();
    assert_eq!(kinds(&skip), ["write:a.webp", "skip:DuplicateTarget"]);
    for on in [OnExists::Rename, OnExists::Overwrite] {
        let items = plan_batch(&job(inputs.clone(), None, opts(OutFormat::WebP, on))).unwrap();
        assert_eq!(
            kinds(&items),
            ["write:a.webp", "write:a (2).webp"],
            "{on:?}"
        );
    }
}

#[test]
fn names_that_differ_only_by_case_or_normalization_collide_in_one_batch() {
    let d = TempDir::new();
    let upper = d.write("PHOTO.jpg", b"1");
    let lower = d.write("photo.bmp", b"2");
    let items = plan_batch(&job(
        vec![upper, lower],
        Some(d.path()),
        opts(OutFormat::Png, OnExists::Rename),
    ))
    .unwrap();
    assert_eq!(kinds(&items), ["write:PHOTO.png", "write:photo (2).png"]);
    // NFC·NFD로 적은 같은 한글 이름.
    let nfc = d.write("\u{ac00}.jpg", b"3");
    let nfd = d.write("\u{1100}\u{1161}.gif", b"4");
    let items = plan_batch(&job(
        vec![nfc, nfd],
        Some(d.path()),
        opts(OutFormat::Png, OnExists::Skip),
    ))
    .unwrap();
    assert_eq!(
        items
            .iter()
            .filter(|i| matches!(i.action, PlanAction::Write { .. }))
            .count(),
        1,
        "{:?}",
        kinds(&items)
    );
}

#[test]
fn the_same_input_listed_twice_is_converted_once() {
    let d = TempDir::new();
    let a = d.write("a.jpg", b"1");
    let items = plan_batch(&job(
        vec![a.clone(), a],
        None,
        opts(OutFormat::Png, OnExists::Rename),
    ))
    .unwrap();
    assert_eq!(kinds(&items), ["write:a.png", "skip:DuplicateInput"]);
}

#[test]
fn a_bad_name_rejects_only_that_item() {
    let d = TempDir::new();
    let ok = d.write("ok.jpg", b"1");
    let bad = d.write("CON.jpg", b"2");
    let ok2 = d.write("ok2.jpg", b"3");
    let items = plan_batch(&job(
        vec![ok, bad, ok2],
        None,
        opts(OutFormat::Png, OnExists::Skip),
    ))
    .unwrap();
    assert_eq!(
        kinds(&items),
        ["write:ok.png", "reject:BadName", "write:ok2.png"]
    );
}

#[test]
fn planning_does_not_touch_the_disk() {
    let d = TempDir::new();
    let a = d.write("a.jpg", b"1");
    let out = d.path().join("newdir");
    let items = plan_batch(&job(
        vec![a],
        Some(&out),
        opts(OutFormat::Png, OnExists::Skip),
    ))
    .unwrap();
    assert_eq!(kinds(&items), ["write:a.png"]);
    assert!(!out.exists(), "계획 단계는 출력 폴더도 만들지 않는다");
}

// ---- 출력 폴더 ----

#[test]
fn out_dir_rules() {
    let d = TempDir::new();
    let a = d.write("a.jpg", b"1");
    let file = d.write("afile", b"x");
    let o = || opts(OutFormat::Png, OnExists::Skip);
    // 폴더가 파일이다.
    let e = plan_batch(&job(vec![a.clone()], Some(&file), o())).unwrap_err();
    assert!(
        matches!(e, BatchError::OutDir(ref v) if v.kind == ErrorKind::BadPath),
        "{e:?}"
    );
    // 상위 폴더도 없다.
    let deep = d.path().join("no").join("such").join("dir");
    let e = plan_batch(&job(vec![a.clone()], Some(&deep), o())).unwrap_err();
    assert!(
        matches!(e, BatchError::OutDir(ref v) if v.kind == ErrorKind::NotFound),
        "{e:?}"
    );
    // 빈 경로, Windows에서는 UNC·장치 경로(Unix에서 `\`는 그냥 이름 글자다).
    let mut bads = vec![""];
    if cfg!(windows) {
        bads.extend(["\\\\server\\share\\out", "\\\\.\\COM1"]);
    }
    for bad in bads {
        let e = plan_batch(&job(vec![a.clone()], Some(Path::new(bad)), o())).unwrap_err();
        assert!(matches!(e, BatchError::OutDir(_)), "{bad:?}");
    }
    // 한 단계만 없으면 괜찮다(실행 때 만든다).
    assert!(plan_batch(&job(vec![a], Some(&d.path().join("fresh")), o())).is_ok());
}

#[test]
fn invalid_options_and_too_many_inputs_stop_the_whole_batch() {
    let d = TempDir::new();
    let a = d.write("a.jpg", b"1");
    let mut o = opts(OutFormat::Png, OnExists::Skip);
    o.prefix = "a/b".into();
    assert_eq!(
        plan_batch(&job(vec![a.clone()], None, o)).unwrap_err(),
        BatchError::Options(OptionProblem::Prefix)
    );
    let many = vec![a; MAX_BATCH_ITEMS + 1];
    assert_eq!(
        plan_batch(&job(many, None, opts(OutFormat::Png, OnExists::Skip))).unwrap_err(),
        BatchError::TooManyItems
    );
}

#[test]
fn presets_are_validated() {
    use crate::convert::options::{MAX_PRESETS, PresetMode, ResizePreset, validate_presets};
    let p = |name: &str, w: u32, h: u32, mode| ResizePreset {
        name: name.into(),
        width: w,
        height: h,
        mode,
    };
    assert_eq!(
        validate_presets(&[
            p("웹용", 1920, 1080, PresetMode::Fit),
            p("썸네일", 300, 0, PresetMode::MaxSide)
        ]),
        Ok(())
    );
    assert_eq!(
        validate_presets(&[p("", 10, 10, PresetMode::Fit)]),
        Err(OptionProblem::PresetName)
    );
    assert_eq!(
        validate_presets(&[p("a\nb", 10, 10, PresetMode::Fit)]),
        Err(OptionProblem::PresetName)
    );
    assert_eq!(
        validate_presets(&[p(&"x".repeat(65), 10, 10, PresetMode::Fit)]),
        Err(OptionProblem::PresetName)
    );
    assert_eq!(
        validate_presets(&[p("a", 0, 10, PresetMode::Fit)]),
        Err(OptionProblem::PresetValue)
    );
    assert_eq!(
        validate_presets(&[p("a", 10, 40_000, PresetMode::Fit)]),
        Err(OptionProblem::PresetValue)
    );
    assert_eq!(
        validate_presets(&[
            p("A", 10, 10, PresetMode::Fit),
            p("a ", 10, 10, PresetMode::Fit)
        ]),
        Err(OptionProblem::PresetName)
    );
    let many: Vec<_> = (0..=MAX_PRESETS)
        .map(|i| p(&format!("p{i}"), 10, 10, PresetMode::Fit))
        .collect();
    assert_eq!(validate_presets(&many), Err(OptionProblem::TooManyPresets));
    assert_eq!(
        p("a", 300, 0, PresetMode::MaxSide).spec(),
        crate::convert::options::ResizeSpec::MaxSide(300)
    );
}

// ---- 보안 M-2: 같은 이름 수천 개의 Rename 계획은 상수 시간·취소 가능 ----

#[test]
fn six_thousand_inputs_with_the_same_name_plan_in_linear_time_and_get_distinct_names() {
    let d = TempDir::new();
    let out = d.path().join("out");
    std::fs::create_dir(&out).unwrap();
    // 입력 파일이 실제로 있을 필요는 없다(계획은 읽기만 한다).
    let inputs: Vec<PathBuf> = (0..6000)
        .map(|i| d.path().join(format!("cam{i}")).join("IMG_0001.png"))
        .collect();
    let j = job(inputs, Some(&out), opts(OutFormat::Png, OnExists::Rename));
    let t = std::time::Instant::now();
    let items = plan_batch(&j).unwrap();
    assert!(
        t.elapsed() < std::time::Duration::from_secs(2), // 제곱이면 수십 초(느슨한 상한)
        "계획이 너무 느림: {:?}",
        t.elapsed()
    );
    let names: Vec<&str> = items
        .iter()
        .filter_map(|i| match &i.action {
            PlanAction::Write { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names.len(), 6000);
    assert_eq!(names[0], "IMG_0001.png");
    assert_eq!(names[1], "IMG_0001 (2).png");
    assert_eq!(names[5999], "IMG_0001 (6000).png");
    let unique: std::collections::HashSet<&&str> = names.iter().collect();
    assert_eq!(unique.len(), 6000);
}

#[test]
fn a_name_already_on_disk_is_still_skipped_over_with_the_remembered_counter() {
    let d = TempDir::new();
    let out = d.path().join("out");
    std::fs::create_dir(&out).unwrap();
    std::fs::write(out.join("a.png"), b"x").unwrap();
    std::fs::write(out.join("a (3).png"), b"x").unwrap();
    let inputs: Vec<PathBuf> = (0..4)
        .map(|i| d.path().join(format!("s{i}")).join("a.png"))
        .collect();
    let j = job(inputs, Some(&out), opts(OutFormat::Png, OnExists::Rename));
    let items = plan_batch(&j).unwrap();
    assert_eq!(
        kinds(&items),
        [
            "write:a (2).png",
            "write:a (4).png",
            "write:a (5).png",
            "write:a (6).png"
        ]
    );
}

#[test]
fn planning_stops_when_cancelled() {
    let d = TempDir::new();
    let inputs: Vec<PathBuf> = (0..10)
        .map(|i| d.path().join(format!("p{i}.png")))
        .collect();
    let j = job(inputs, None, opts(OutFormat::Jpeg, OnExists::Rename));
    let cancel = crate::CancelToken::default();
    cancel.cancel();
    assert_eq!(
        plan_batch_with(&j, &cancel).unwrap_err(),
        BatchError::Cancelled
    );
    assert!(plan_batch_with(&j, &crate::CancelToken::default()).is_ok());
}
