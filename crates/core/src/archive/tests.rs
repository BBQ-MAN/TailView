//! 압축 읽기 시험: 형식별 열기·읽기 왕복, 형식 판별, 이름 처리. 적대적 입력은 `hostile.rs`.

use super::testgen::{self as mk, T, Z};
use super::*;
use crate::collection::Collection;
use crate::error::ErrorKind;

mod cab;
mod concurrency;
mod hostile;
mod lzh;
mod m16;
mod opened;
mod zipx;

/// 항목 `i`의 내용: 서로 다르고 길이도 다르다(바뀌어 읽히면 잡힌다).
fn body(i: usize) -> Vec<u8> {
    format!("image-body-{i}-").repeat(10 + i).into_bytes()
}

fn files() -> Vec<(String, Vec<u8>)> {
    (0..5).map(|i| (format!("dir/p{i}.png"), body(i))).collect()
}

fn names(l: &Listing) -> Vec<String> {
    l.entries
        .iter()
        .map(|e| String::from_utf8_lossy(&e.raw_name).into_owned())
        .collect()
}

/// 어떤 형식이든 같은 항목·같은 내용으로 읽혀야 한다.
fn assert_round_trip(data: &[u8], kind: ArchiveKind) {
    let listing = archive_list(data).unwrap();
    assert_eq!(listing.kind, kind);
    let expect = files();
    assert_eq!(
        names(&listing),
        expect.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()
    );
    for (e, (_, content)) in listing.entries.iter().zip(&expect) {
        assert_eq!(e.size, content.len() as u64, "{kind:?}");
        assert_eq!(&archive_read(data, e.index).unwrap(), content, "{kind:?}");
    }
}

#[test]
fn zip_round_trip_with_deflate_and_stored() {
    let mut z: Vec<Z> = files().iter().map(|(n, d)| Z::new(n, d)).collect();
    z[1] = z[1].clone().stored();
    assert_round_trip(&mk::zip(&z), ArchiveKind::Zip);
}

#[test]
fn zip_skips_directories_and_non_images_but_keeps_original_indexes() {
    let z = vec![
        Z::new("dir/", b""),
        Z::new("readme.txt", b"hi"),
        Z::new("dir/a.png", b"AAA"),
        Z::new("thumbs.db", b"x"),
        Z::new("dir/b.JPG", b"BBB"),
    ];
    let data = mk::zip(&z);
    let l = archive_list(&data).unwrap();
    assert_eq!(names(&l), ["dir/a.png", "dir/b.JPG"]);
    assert_eq!(
        l.entries.iter().map(|e| e.index).collect::<Vec<_>>(),
        [2, 4]
    );
    assert_eq!(archive_read(&data, 4).unwrap(), b"BBB");
    // 목록에 없는 위치는 읽지 않는다.
    assert_eq!(
        archive_read(&data, 1).unwrap_err().kind,
        ErrorKind::NotFound
    );
}

#[test]
fn sevenz_non_solid_and_solid_round_trip() {
    let f = files();
    let refs: Vec<(&str, &[u8])> = f.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    assert_round_trip(&mk::sevenz(&refs, false), ArchiveKind::SevenZ);
    assert_round_trip(&mk::sevenz(&refs, true), ArchiveKind::SevenZ);
}

fn tar_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    mk::tar(&files.iter().map(|(n, d)| T::new(n, d)).collect::<Vec<_>>())
}

#[test]
fn tar_family_round_trips() {
    let plain = tar_of(&files());
    assert_round_trip(&plain, ArchiveKind::Tar);
    assert_round_trip(&mk::gzip(&plain), ArchiveKind::TarGz);
    assert_round_trip(&mk::xz(&plain), ArchiveKind::TarXz);
    assert_round_trip(&mk::zstd(&plain), ArchiveKind::TarZst);
}

#[test]
fn tar_skips_links_devices_and_directories() {
    let t = mk::tar(&[
        T::new("d/", b"").kind(b'5'),
        T::new("link.png", b"").kind(b'2'),
        T::new("hard.png", b"").kind(b'1'),
        T::new("dev.png", b"").kind(b'3'),
        T::new("fifo.png", b"").kind(b'6'),
        T::new("real.png", b"RRR"),
    ]);
    let l = archive_list(&t).unwrap();
    assert_eq!(names(&l), ["real.png"]);
    assert_eq!(archive_read(&t, l.entries[0].index).unwrap(), b"RRR");
}

#[test]
fn tar_with_a_name_longer_than_100_bytes_keeps_it() {
    let long = format!("{}/x.png", "d".repeat(150));
    let t = mk::tar(&[T::new(&long, b"LONG")]);
    let l = archive_list(&t).unwrap();
    assert_eq!(names(&l), [long]);
    assert_eq!(archive_read(&t, l.entries[0].index).unwrap(), b"LONG");
}

#[test]
fn a_single_zstd_file_is_one_entry_named_after_the_file() {
    // 이름 힌트가 없으면(메모리) 이미지 표지(PNG 머리)로 알아본다.
    let png = crate::testutil::png(4, 4);
    let z = mk::zstd(&png);
    let l = archive_list(&z).unwrap();
    assert_eq!(l.kind, ArchiveKind::Zst);
    assert_eq!(l.entries.len(), 1);
    assert_eq!(archive_read(&z, 0).unwrap(), png);
    // 이미지가 아닌 내용의 단일 zstd는 항목이 없다.
    let l = archive_list(&mk::zstd(b"just some text, not an image")).unwrap();
    assert!(l.entries.is_empty());
}

#[test]
fn format_is_decided_by_magic_bytes_not_by_extension() {
    // 이름이 .cbz여도 7z 내용이면 7z로 읽는다(확장자는 힌트).
    let seven = mk::sevenz(&[("a.png", b"AAA")], false);
    let d = crate::testutil::TempDir::new();
    let p = d.write("book.cbz", &seven);
    let c =
        ArchiveCollection::open(&p, NameEncoding::Auto, &crate::CancelToken::default()).unwrap();
    assert_eq!(c.kind(), ArchiveKind::SevenZ);
    assert_eq!(c.entries().len(), 1);
}

#[test]
fn unsupported_formats_end_with_the_unsupported_archive_error() {
    let mut rar = b"Rar!\x1a\x07\x00".to_vec();
    rar.resize(600, 0);
    let mut bz2 = b"BZh91AY&SY".to_vec();
    bz2.resize(600, 1);
    let mut iso = vec![0u8; 600];
    iso[..5].copy_from_slice(b"CD001");
    for (what, data) in [
        ("rar", rar),
        ("bz2", bz2),
        ("iso", iso),
        ("empty", Vec::new()),
        ("text", b"hello world".to_vec()),
        ("png", crate::testutil::png(2, 2)),
    ] {
        assert_eq!(
            archive_list(&data).unwrap_err().kind,
            ErrorKind::UnsupportedArchive,
            "{what}"
        );
    }
    // 압축된 파일이 tar가 아닌 gzip·xz도 지원 밖이다.
    for data in [mk::gzip(b"not a tar"), mk::xz(b"not a tar")] {
        assert_eq!(
            archive_list(&data).unwrap_err().kind,
            ErrorKind::UnsupportedArchive
        );
    }
}

#[test]
fn extension_hints_know_supported_unsupported_and_plain_images() {
    use std::path::Path;
    for ok in [
        "a.zip", "a.CBZ", "a.7z", "a.cb7", "a.tar", "a.tgz", "a.txz", "a.tzst", "a.zst",
        "a.tar.gz", "a.tar.xz", "a.zipx", "a.lzh", "a.LHA", "a.cab",
    ] {
        assert_eq!(
            archive_hint(Path::new(ok)),
            Some(ArchiveHint::Supported),
            "{ok}"
        );
    }
    for bad in ["a.rar", "a.cbr", "a.tbz", "a.tar.bz2", "a.iso", "a.egg"] {
        assert_eq!(
            archive_hint(Path::new(bad)),
            Some(ArchiveHint::Unsupported),
            "{bad}"
        );
    }
    for other in ["a.png", "a.gz", "a.xz", "a", "", "dir/"] {
        assert_eq!(archive_hint(Path::new(other)), None, "{other}");
    }
}

/// 지원하지 않는 형식은 그 이름을 안내에 넣는다("RAR 형식은 아직 지원하지 않습니다").
fn unsupported_name_of(data: &[u8]) -> Option<String> {
    let e = archive_list(data).unwrap_err();
    assert_eq!(e.kind, ErrorKind::UnsupportedArchive);
    e.detail
        .strip_prefix(crate::error::UNSUPPORTED_FORMAT_PREFIX)
        .map(str::to_owned)
}

#[test]
fn unsupported_formats_are_named_by_their_magic_bytes() {
    let pad = |mut v: Vec<u8>| {
        v.resize(600, 0x11);
        v
    };
    let mut ace = vec![0u8; 7];
    ace.extend_from_slice(b"**ACE**");
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("RAR", pad(b"Rar!\x1a\x07\x00".to_vec())),
        ("RAR", pad(b"Rar!\x1a\x07\x01\x00".to_vec())),
        ("bz2", pad(b"BZh91AY&SY".to_vec())),
        ("ACE", pad(ace)),
        ("ARJ", pad(vec![0x60, 0xEA, 0x2C, 0x00])),
        ("ALZ", pad(b"ALZ\x01".to_vec())),
        ("EGG", pad(b"EGGA".to_vec())),
        ("ZPAQ", pad(b"7kSt".to_vec())),
    ];
    for (name, data) in cases {
        assert_eq!(unsupported_name_of(&data).as_deref(), Some(name), "{name}");
    }
    // 이름을 모르는 형식은 이름 없는 안내(기존 문구)다.
    assert_eq!(unsupported_name_of(b"hello world, plain text"), None);
    assert_eq!(unsupported_name_of(&crate::testutil::png(2, 2)), None);
}

#[test]
fn unsupported_formats_without_a_magic_are_named_by_the_file_extension() {
    // ISO·UDF는 머리 512바이트에 표지가 없다(표지가 0x8001). 확장자로 이름을 안다.
    let d = crate::testutil::TempDir::new();
    for (file, name) in [
        ("disc.iso", "ISO"),
        ("disc.udf", "UDF"),
        ("book.cbr", "RAR"),
        ("x.tbz2", "bz2"),
        ("x.cba", "ACE"),
        ("old.arj", "ARJ"),
        ("a.egg", "EGG"),
        ("a.alz", "ALZ"),
        ("a.zpaq", "ZPAQ"),
    ] {
        let p = d.write(file, &[0x42; 700]);
        let e = ArchiveCollection::open(&p, NameEncoding::Auto, &crate::CancelToken::default())
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::UnsupportedArchive, "{file}");
        assert_eq!(
            e.detail,
            format!("{}{name}", crate::error::UNSUPPORTED_FORMAT_PREFIX),
            "{file}"
        );
    }
    // 확장자가 압축이 아니거나 모르면 이름이 없다.
    let p = d.write("notes.zip", &[0x42; 700]);
    let e = ArchiveCollection::open(&p, NameEncoding::Auto, &crate::CancelToken::default())
        .unwrap_err();
    assert!(
        !e.detail
            .starts_with(crate::error::UNSUPPORTED_FORMAT_PREFIX)
    );
    // 확장자만으로 지원 밖이라 알면 파일을 열지 않는다(.rar인데 ZIP이어도 안내로 끝난다).
    let z = d.write("really.rar", &mk::zip(&[Z::new("a.png", b"AAA")]));
    let e = ArchiveCollection::open(&z, NameEncoding::Auto, &crate::CancelToken::default())
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::UnsupportedArchive);
    // 반대로 이름이 .zip인 RAR은 내용(매직)으로 이름을 안다.
    let r = d.write(
        "fake.zip",
        &[b"Rar!\x1a\x07\x00".as_slice(), &[0u8; 100]].concat(),
    );
    let e = ArchiveCollection::open(&r, NameEncoding::Auto, &crate::CancelToken::default())
        .unwrap_err();
    assert_eq!(
        e.detail,
        format!("{}RAR", crate::error::UNSUPPORTED_FORMAT_PREFIX)
    );
}
