use super::name::*;

#[test]
fn ordinary_names_pass_including_unicode_and_inner_dots() {
    for n in [
        "a.png",
        "사진 1.jpg",
        "a.b.c.webp",
        ".hidden",
        "😀.png",
        "COM10.png",
        "console.png",
        "a (2).png",
        &"a".repeat(255),
    ] {
        assert_eq!(validate_file_name(n), Ok(()), "{n}");
    }
}

#[test]
fn every_kind_of_bad_name_is_rejected_with_its_reason() {
    let cases = [
        ("", NameProblem::Empty),
        ("   ", NameProblem::Empty),
        (".", NameProblem::DotName),
        ("..", NameProblem::DotName),
        ("a/b.png", NameProblem::Separator),
        ("a\\b.png", NameProblem::Separator),
        ("../x.png", NameProblem::Separator),
        ("a\0b.png", NameProblem::ForbiddenChar),
        ("a\nb.png", NameProblem::ForbiddenChar),
        ("a:b.png", NameProblem::ForbiddenChar),
        ("a<b>.png", NameProblem::ForbiddenChar),
        ("a\"b.png", NameProblem::ForbiddenChar),
        ("a|b.png", NameProblem::ForbiddenChar),
        ("a?b.png", NameProblem::ForbiddenChar),
        ("a*b.png", NameProblem::ForbiddenChar),
        ("a\u{202e}gpj.exe", NameProblem::ForbiddenChar),
        ("CON", NameProblem::Reserved),
        ("nul.png", NameProblem::Reserved),
        ("Com1.txt", NameProblem::Reserved),
        ("a.png.", NameProblem::TrailingDotOrSpace),
        ("a.png ", NameProblem::TrailingDotOrSpace),
        ("...", NameProblem::TrailingDotOrSpace),
        (&"a".repeat(256), NameProblem::TooLong),
        (&"한".repeat(86), NameProblem::TooLong), // 258바이트
    ];
    for (n, want) in cases {
        assert_eq!(validate_file_name(n), Err(want), "{n:?}");
    }
}

#[test]
fn every_problem_has_a_message_key_in_both_languages() {
    use crate::i18n::{Lang, text};
    for p in [
        NameProblem::Empty,
        NameProblem::TooLong,
        NameProblem::Separator,
        NameProblem::DotName,
        NameProblem::ForbiddenChar,
        NameProblem::Reserved,
        NameProblem::TrailingDotOrSpace,
    ] {
        for l in [Lang::Ko, Lang::En] {
            assert!(!text(l, p.msg_key()).is_empty());
        }
        assert_eq!(p.to_error().kind, crate::ErrorKind::BadName);
    }
}

#[test]
fn split_name_keeps_dotfiles_and_trailing_dots_whole() {
    assert_eq!(split_name("a.png"), ("a", ".png"));
    assert_eq!(split_name("a.tar.gz"), ("a.tar", ".gz"));
    assert_eq!(split_name(".hidden"), (".hidden", ""));
    assert_eq!(split_name("noext"), ("noext", ""));
    assert_eq!(split_name("a."), ("a.", ""));
    assert_eq!(split_name(""), ("", ""));
}

#[test]
fn suffixed_and_unique_name_insert_the_counter_before_the_extension() {
    assert_eq!(suffixed("a.png", 2), "a (2).png");
    assert_eq!(suffixed("noext", 3), "noext (3)");
    let taken = |n: &str| ["a.png", "a (2).png", "a (3).png"].contains(&n);
    assert_eq!(unique_name("a.png", &taken).as_deref(), Some("a (4).png"));
    assert_eq!(unique_name("b.png", &taken).as_deref(), Some("b.png"));
    // 끝없이 충돌하면 포기한다(무한 반복 없음).
    assert_eq!(unique_name("a.png", &|_| true), None);
}

#[test]
fn unique_name_does_a_bounded_number_of_checks() {
    let calls = std::cell::Cell::new(0u32);
    let _ = unique_name("a.png", &|_| {
        calls.set(calls.get() + 1);
        true
    });
    assert!(calls.get() <= 10_001, "{}", calls.get());
}

#[test]
fn archive_entry_names_become_safe_flat_file_names() {
    let cases = [
        ("a/b/c.png", "c.png"),
        ("..\\..\\evil.png", "evil.png"),
        ("/etc/passwd", "passwd"),
        ("dir/", "image"),
        ("", "image"),
        ("a:b?.png", "a_b_.png"),
        ("con.png", "_con.png"),
        ("name.png...", "name.png"),
        ("x\u{202e}y.png", "x_y.png"),
    ];
    for (raw, want) in cases {
        let got = sanitize_entry_name(raw);
        assert_eq!(got, want, "{raw:?}");
        assert_eq!(validate_file_name(&got), Ok(()), "{raw:?} -> {got:?}");
    }
    // 아주 긴 이름은 확장자를 남기고 잘린다(글자 경계).
    let long = format!("{}.png", "한".repeat(500));
    let got = sanitize_entry_name(&long);
    assert!(got.len() <= 255 && got.ends_with(".png"), "{}", got.len());
    assert_eq!(validate_file_name(&got), Ok(()));
}

#[test]
fn the_namer_claims_unique_names_in_linear_time_even_for_thousands_of_collisions() {
    let calls = std::cell::Cell::new(0u32);
    let taken = |n: &str| {
        calls.set(calls.get() + 1);
        n == "a.png" // 대상 폴더에 이미 있는 이름
    };
    let mut namer = Namer::new(&taken);
    let first = namer.claim("a.png");
    assert_eq!(first.as_deref(), Some("a (2).png"));
    for i in 3..=5_000u32 {
        assert_eq!(namer.claim("a.png"), Some(format!("a ({i}).png")));
    }
    // 이름 하나당 확인 횟수가 상수(제곱이 아님).
    assert!(calls.get() < 3 * 5_000, "{}", calls.get());
}

#[test]
fn the_namer_treats_names_that_differ_only_by_case_as_the_same_name() {
    let none = |_: &str| false;
    let mut namer = Namer::new(&none);
    assert_eq!(namer.claim("IMG.png").as_deref(), Some("IMG.png"));
    assert_eq!(namer.claim("img.PNG").as_deref(), Some("img (2).PNG"));
    assert_eq!(namer.claim("other.png").as_deref(), Some("other.png"));
}

#[test]
fn complete_extension_keeps_the_old_extension_unless_one_is_typed() {
    assert_eq!(complete_extension("a.jpg", "b"), "b.jpg");
    assert_eq!(complete_extension("a.jpg", "b.png"), "b.png");
    assert_eq!(complete_extension("a", "b"), "b");
    assert_eq!(complete_extension("a.tar.gz", "b"), "b.gz");
    assert_eq!(complete_extension("a.jpg", ""), "");
    // 점이 든 새 이름의 끝은 확장자가 아니다(평가 LOW 4a).
    assert_eq!(complete_extension("a.jpg", "2024.01.05"), "2024.01.05.jpg");
    assert_eq!(complete_extension("a.jpg", "v1.2"), "v1.2.jpg");
    assert_eq!(complete_extension("a.jpg", "b.PNG"), "b.PNG");
    assert_eq!(complete_extension("a.xyz", "b.XYZ"), "b.XYZ");
}

#[test]
fn windows_device_names_with_superscript_digits_and_invisible_characters_are_refused() {
    for bad in [
        "COM\u{b9}",
        "lpt\u{b2}.txt",
        "CONIN$",
        "conout$.png",
        "a\u{200b}b.png",
        "a\u{feff}.png",
        "a\u{2028}b",
        "x\u{e0041}.png",
    ] {
        assert!(validate_file_name(bad).is_err(), "{bad:?}");
    }
    assert!(
        validate_file_name("COM10.png").is_ok(),
        "COM10은 장치 이름이 아니다"
    );
}

#[test]
fn a_name_cut_to_the_length_limit_never_ends_with_a_dot_or_space() {
    let long = format!("{} .{}", "a".repeat(MAX_NAME_BYTES - 1), "x".repeat(20));
    let s = sanitize_entry_name(&long);
    assert!(
        !s.ends_with(['.', ' ']) && s.len() <= MAX_NAME_BYTES,
        "{s:?}"
    );
    let dots = format!("{}{}", "a".repeat(MAX_NAME_BYTES - 1), ". . . .");
    assert!(!sanitize_entry_name(&dots).ends_with(['.', ' ']));
}
