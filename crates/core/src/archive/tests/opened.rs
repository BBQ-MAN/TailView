//! 디스크의 압축을 목록·`SourceReader`·캐시 키로 쓰는 시험: Collection, 코드페이지, 중첩, 솔리드 넘김.

use super::super::testgen::{self as mk, T, Z};
use super::super::*;
use crate::cache::CacheKey;
use crate::cancel::CancelToken;
use crate::collection::{Collection, Entry, Sort};
use crate::error::ErrorKind;
use crate::list::FileList;
use crate::pixels::Level;
use crate::source::SourceReader;
use crate::testutil::TempDir;
use std::collections::HashSet;

fn open(path: &Path) -> Result<ArchiveCollection, ViewerError> {
    ArchiveCollection::open(path, NameEncoding::Auto, &CancelToken::default())
}

fn sorted_names(entries: Vec<Entry>) -> Vec<String> {
    let mut list = FileList::new(Sort::default());
    list.replace(entries, None);
    list.entries()
        .iter()
        .map(|e| e.display_name.clone())
        .collect()
}

fn cp949(s: &str) -> Vec<u8> {
    encoding_rs::EUC_KR.encode(s).0.into_owned()
}

#[test]
fn a_cbz_becomes_a_naturally_sorted_list_of_archive_entries() {
    let d = TempDir::new();
    let z = mk::zip(&[
        Z::new("p10.png", b"ten"),
        Z::new("p2.png", b"two"),
        Z::new("notes.txt", b"n"),
        Z::new("p1.png", b"one"),
    ]);
    let p = d.write("book.cbz", &z);
    let c = open(&p).unwrap();
    assert_eq!(c.kind(), ArchiveKind::Zip);
    assert_eq!(c.entries().len(), 3);
    assert!(
        c.entries()
            .iter()
            .all(|e| matches!(e.id, SourceId::ArchiveEntry { .. }) && e.path().is_none())
    );
    assert_eq!(
        sorted_names(c.into_entries()),
        ["p1.png", "p2.png", "p10.png"]
    );
}

#[test]
fn entry_stamps_carry_the_declared_size_and_the_archive_mtime() {
    let d = TempDir::new();
    let p = d.write("a.zip", &mk::zip(&[Z::new("a.png", b"12345")]));
    let mtime = std::fs::metadata(&p).unwrap().modified().ok();
    let c = open(&p).unwrap();
    assert_eq!(c.entries()[0].stamp.len, 5);
    assert_eq!(c.entries()[0].stamp.mtime, mtime);
}

#[test]
fn zip_names_in_cp949_and_shift_jis_are_restored() {
    let d = TempDir::new();
    let ko = mk::zip(&[
        Z::raw(&cp949("만화/제1화.png"), b"1"),
        Z::raw(&cp949("만화/제2화.png"), b"2"),
    ]);
    let c = open(&d.write("ko.zip", &ko)).unwrap();
    assert_eq!(
        sorted_names(c.into_entries()),
        ["만화/제1화.png", "만화/제2화.png"]
    );

    let sj = encoding_rs::SHIFT_JIS
        .encode("ひらがな/第1話.png")
        .0
        .into_owned();
    let c = open(&d.write("ja.zip", &mk::zip(&[Z::raw(&sj, b"1")]))).unwrap();
    assert_eq!(c.entries()[0].display_name, "ひらがな/第1話.png");
    // 원 바이트는 그대로 `SourceId`에 남는다.
    assert!(
        matches!(&c.entries()[0].id, SourceId::ArchiveEntry { raw_name, .. } if *raw_name == sj)
    );

    // TAR도 같다.
    let t = mk::tar(&[T::raw(&cp949("그림.png"), b"1")]);
    let c = open(&d.write("ko.tar", &t)).unwrap();
    assert_eq!(c.entries()[0].display_name, "그림.png");
}

#[test]
fn changing_the_encoding_relabels_and_resorts_but_keeps_ids_and_cache_keys() {
    let d = TempDir::new();
    let z = mk::zip(&[
        Z::raw(&cp949("나.png"), b"b"),
        Z::raw(&cp949("가.png"), b"a"),
        Z::raw(&cp949("다.png"), b"c"),
    ]);
    let c = open(&d.write("k.zip", &z)).unwrap();
    let entries = c.into_entries();
    let key = |e: &Entry| CacheKey {
        source: e.id.clone(),
        stamp: e.stamp.clone(),
        level: Level::Screen,
    };
    let before: HashSet<CacheKey> = entries.iter().map(key).collect();
    assert_eq!(
        sorted_names(entries.clone()),
        ["가.png", "나.png", "다.png"]
    );
    // 다른 부호로 바꾸면 이름이 달라지고 순서도 달라질 수 있지만 식별자·키는 그대로다.
    let relabeled = relabel_entries(&entries, NameEncoding::ShiftJis);
    assert_ne!(
        relabeled
            .iter()
            .map(|e| e.display_name.clone())
            .collect::<Vec<_>>(),
        entries
            .iter()
            .map(|e| e.display_name.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(relabeled.iter().map(key).collect::<HashSet<_>>(), before);
    assert_eq!(
        relabeled.iter().map(|e| e.id.clone()).collect::<Vec<_>>(),
        entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>()
    );
    // 되돌리면 원래 이름.
    let back = relabel_entries(&relabeled, NameEncoding::Cp949);
    assert_eq!(sorted_names(back), ["가.png", "나.png", "다.png"]);
    // 압축이 아닌 항목은 건드리지 않는다.
    let plain = Entry::file(
        "/tmp/x.png".into(),
        FileStamp {
            len: 1,
            mtime: None,
        },
    );
    assert_eq!(
        relabel_entries(std::slice::from_ref(&plain), NameEncoding::Gbk),
        vec![plain]
    );
}

#[test]
fn relabeling_a_huge_list_is_linear_not_quadratic() {
    let n: u32 = 100_000;
    let stamp = FileStamp {
        len: 1,
        mtime: None,
    };
    let entries: Vec<Entry> = (0..n)
        .map(|i| Entry {
            id: SourceId::ArchiveEntry {
                archive: "/tmp/big.zip".into(),
                index: i,
                raw_name: format!("{i}.png").into_bytes(),
                inner: None,
            },
            display_name: format!("{i}.png"),
            stamp: stamp.clone(),
        })
        .collect();
    let started = std::time::Instant::now();
    let out = relabel_entries(&entries, NameEncoding::Cp949);
    assert_eq!(out.len(), n as usize);
    assert_eq!(
        out.last().map(|e| e.display_name.as_str()),
        Some("99999.png")
    );
    // 항목마다 묶음 전체를 훑으면 수십 초가 걸린다. 선형이면 디버그 빌드에서도 몇 초 안이다.
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn display_names_are_sanitised_in_the_list() {
    let d = TempDir::new();
    let z = mk::zip(&[Z::new("a\u{202E}gnp.exe\u{7}.png", b"x")]);
    let c = open(&d.write("evil.zip", &z)).unwrap();
    assert_eq!(c.entries()[0].display_name, "agnp.exe.png");
    assert!(
        matches!(&c.entries()[0].id, SourceId::ArchiveEntry { raw_name, .. } if raw_name.contains(&7))
    );
}

#[test]
fn unsupported_empty_and_missing_archives_fail_with_the_right_reason() {
    let d = TempDir::new();
    let kind = |p: &Path| open(p).unwrap_err().kind;
    // 지원 밖 확장자는 파일을 만지지 않고 거부.
    assert_eq!(
        kind(&d.path().join("never-created.rar")),
        ErrorKind::UnsupportedArchive
    );
    assert_eq!(kind(&d.path().join("x.cbr")), ErrorKind::UnsupportedArchive);
    // 확장자는 zip인데 내용이 RAR.
    assert_eq!(
        kind(&d.write(
            "fake.zip",
            &[b"Rar!\x1a\x07\x00".as_slice(), &[0u8; 600]].concat()
        )),
        ErrorKind::UnsupportedArchive
    );
    assert_eq!(kind(&d.path().join("missing.zip")), ErrorKind::NotFound);
    assert_eq!(
        kind(&d.write("none.zip", &mk::zip(&[Z::new("readme.txt", b"x")]))),
        ErrorKind::NotFound
    );
    assert_eq!(
        kind(&d.write("empty.zip", &mk::zip(&[]))),
        ErrorKind::NotFound
    );
}

#[test]
fn an_archive_of_only_encrypted_images_still_lists_them_and_each_refuses_to_read() {
    let d = TempDir::new();
    let z = mk::zip(&[Z {
        flags: 1,
        ..Z::new("s.png", b"cipher")
    }]);
    let c = open(&d.write("enc.zip", &z)).unwrap();
    let e = SourceReader.open(&c.entries()[0].id, 1 << 30).unwrap_err();
    assert_eq!(e.kind, ErrorKind::EncryptedArchive);
}

#[test]
fn source_reader_reads_archive_entries_with_prefix_and_rest() {
    let d = TempDir::new();
    let content: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let z = mk::zip(&[Z::new("a.png", &content), Z::new("b.png", b"BBB")]);
    let c = open(&d.write("r.zip", &z)).unwrap();
    let a = c
        .entries()
        .iter()
        .find(|e| e.display_name == "a.png")
        .unwrap();
    let mut open_src = SourceReader.open(&a.id, 1 << 30).unwrap();
    assert_eq!(open_src.len(), content.len() as u64);
    assert_eq!(open_src.stamp, a.stamp);
    let head = open_src.read_prefix(4096).unwrap();
    assert_eq!(head, content[..4096]);
    assert_eq!(open_src.read_rest(head).unwrap(), content);
    // 한도보다 크면 거부.
    assert_eq!(
        SourceReader.open(&a.id, 1000).unwrap_err().kind,
        ErrorKind::FileTooLarge
    );
    let (all, stamp) = SourceReader.read(&a.id, 1 << 30).unwrap();
    assert_eq!((all, stamp), (content, a.stamp.clone()));
}

#[test]
fn a_changed_archive_is_noticed_instead_of_returning_the_wrong_entry() {
    let d = TempDir::new();
    let p = d.write("c.zip", &mk::zip(&[Z::new("a.png", b"AAAA")]));
    let c = open(&p).unwrap();
    let id = c.entries()[0].id.clone();
    assert_eq!(SourceReader.read(&id, 1 << 20).unwrap().0, b"AAAA");
    // 같은 자리에 다른 이름의 항목이 오도록 다시 쓴다(지문이 달라 새로 열고, 이름이 달라 거부).
    std::fs::write(&p, mk::zip(&[Z::new("zzz.png", b"ZZZZZZ")])).unwrap();
    assert_eq!(
        SourceReader.read(&id, 1 << 20).unwrap_err().kind,
        ErrorKind::NotFound
    );
}

#[test]
fn nested_archives_list_one_level_deep_with_collision_free_ids() {
    let d = TempDir::new();
    let v1 = mk::zip(&[Z::new("001.png", b"v1-1"), Z::new("002.png", b"v1-2")]);
    let v2 = mk::zip(&[Z::new("001.png", b"v2-1")]);
    let outer = mk::zip(&[
        Z::new("vol1.zip", &v1),
        Z::new("vol2.zip", &v2),
        Z::new("cover.png", b"COVER"),
    ]);
    let c = open(&d.write("series.zip", &outer)).unwrap();
    assert_eq!(c.entries().len(), 4);
    let ids: HashSet<&SourceId> = c.entries().iter().map(|e| &e.id).collect();
    assert_eq!(ids.len(), 4, "같은 안쪽 이름·위치라도 키가 다르다");
    let keys: HashSet<CacheKey> = c
        .entries()
        .iter()
        .map(|e| CacheKey {
            source: e.id.clone(),
            stamp: e.stamp.clone(),
            level: Level::Screen,
        })
        .collect();
    assert_eq!(keys.len(), 4);
    assert_eq!(
        sorted_names(c.clone().into_entries()),
        [
            "cover.png",
            "vol1.zip/001.png",
            "vol1.zip/002.png",
            "vol2.zip/001.png"
        ]
    );
    for e in c.entries() {
        let (bytes, _) = SourceReader.read(&e.id, 1 << 20).unwrap();
        let want: &[u8] = match e.display_name.as_str() {
            "cover.png" => b"COVER",
            "vol1.zip/001.png" => b"v1-1",
            "vol1.zip/002.png" => b"v1-2",
            _ => b"v2-1",
        };
        assert_eq!(bytes, want, "{}", e.display_name);
    }
}

#[test]
fn at_most_256_nested_archives_are_opened_per_listing() {
    let d = TempDir::new();
    let inner = mk::zip(&[Z::new("i.png", b"I")]);
    let names: Vec<String> = (0..=MAX_NESTED_ARCHIVES)
        .map(|i| format!("v{i:03}.zip"))
        .collect();
    let outer = |n: usize| {
        mk::zip(
            &names
                .iter()
                .take(n)
                .map(|nm| Z::new(nm, &inner))
                .collect::<Vec<_>>(),
        )
    };
    // 정확히 256개: 모두 열린다. 257개: 앞의 256개만 열리고 나머지는 조용히 건너뛴다(안쪽 이미지가 없다).
    let exact = open(&d.write("n256.zip", &outer(MAX_NESTED_ARCHIVES))).unwrap();
    assert_eq!(exact.entries().len(), MAX_NESTED_ARCHIVES);
    assert_eq!(exact.skipped_total(), 0);
    let over = open(&d.write("n257.zip", &outer(MAX_NESTED_ARCHIVES + 1))).unwrap();
    assert_eq!(over.entries().len(), MAX_NESTED_ARCHIVES);
    assert_eq!(over.skipped_total(), 1, "257번째 중첩 압축은 건너뛰고 센다");
    assert!(
        over.entries()
            .iter()
            .all(|e| !e.display_name.starts_with("v256.zip/"))
    );
}

#[test]
fn everything_left_out_of_the_list_is_counted_for_the_notice() {
    let d = TempDir::new();
    let z = mk::zip(&[
        Z::new("good.png", b"G"),
        Z::raw(b"../x.png", b"E"),
        Z::new("broken.zip", b"not an archive at all"),
    ]);
    let c = open(&d.write("left-out.zip", &z)).unwrap();
    assert_eq!(c.skipped_unsafe(), 1);
    assert_eq!(c.nested_failed(), 1);
    assert_eq!(c.skipped_total(), 2);
    let clean = open(&d.write("clean.zip", &mk::zip(&[Z::new("a.png", b"A")]))).unwrap();
    assert_eq!(clean.skipped_total(), 0);
}

#[test]
fn a_second_nesting_level_is_not_opened_and_is_reported() {
    let d = TempDir::new();
    let level3 = mk::zip(&[Z::new("deep.png", b"D")]);
    let level2 = mk::zip(&[Z::new("c.zip", &level3), Z::new("two.png", b"2")]);
    let level1 = mk::zip(&[Z::new("b.zip", &level2), Z::new("one.png", b"1")]);
    let c = open(&d.write("n.zip", &level1)).unwrap();
    assert_eq!(c.nested_too_deep(), 1);
    assert_eq!(c.skipped_total(), 1, "너무 깊은 압축도 건너뛴 것으로 센다");
    assert_eq!(sorted_names(c.into_entries()), ["b.zip/two.png", "one.png"]);
    // 너무 깊은 압축만 있으면 그 사실이 이유로 나온다.
    let only = mk::zip(&[Z::new("b.zip", &mk::zip(&[Z::new("c.zip", &level3)]))]);
    assert_eq!(
        open(&d.write("only.zip", &only)).unwrap_err().kind,
        ErrorKind::NestedTooDeep
    );
}

#[test]
fn every_listed_format_opens_as_a_collection_from_disk() {
    let d = TempDir::new();
    let f: Vec<(String, Vec<u8>)> = (0..3)
        .map(|i| (format!("p{i}.png"), vec![i as u8; 40]))
        .collect();
    let refs: Vec<(&str, &[u8])> = f.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    let tar = mk::tar(&f.iter().map(|(n, b)| T::new(n, b)).collect::<Vec<_>>());
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "a.cbz",
            mk::zip(&f.iter().map(|(n, b)| Z::new(n, b)).collect::<Vec<_>>()),
        ),
        ("a.cb7", mk::sevenz(&refs, false)),
        ("a.7z", mk::sevenz(&refs, true)),
        ("a.tar", tar.clone()),
        ("a.tgz", mk::gzip(&tar)),
        ("a.tar.gz", mk::gzip(&tar)),
        ("a.txz", mk::xz(&tar)),
        ("a.tzst", mk::zstd(&tar)),
    ];
    for (name, data) in cases {
        let c = open(&d.write(name, &data)).unwrap();
        assert_eq!(c.entries().len(), 3, "{name}");
        for e in c.entries() {
            let (bytes, stamp) = SourceReader.read(&e.id, 1 << 20).unwrap();
            assert_eq!(stamp, e.stamp, "{name}");
            assert_eq!(bytes.len(), 40, "{name}");
        }
    }
    // 단일 zstd: 이름의 `.zst`를 떼면 이미지 이름.
    let c = open(&d.write("photo.png.zst", &mk::zstd(&crate::testutil::png(4, 4)))).unwrap();
    assert_eq!(c.entries()[0].display_name, "photo.png");
    assert_eq!(
        SourceReader.read(&c.entries()[0].id, 1 << 20).unwrap().0,
        crate::testutil::png(4, 4)
    );
}

#[test]
fn solid_7z_paging_does_not_redecode_the_block_for_every_page() {
    let d = TempDir::new();
    let n = 60;
    let f: Vec<(String, Vec<u8>)> = (0..n)
        .map(|i| (format!("p{i:03}.png"), vec![(i % 251) as u8; 5_000]))
        .collect();
    let refs: Vec<(&str, &[u8])> = f.iter().map(|(a, b)| (a.as_str(), b.as_slice())).collect();
    let p = d.write("solid.7z", &mk::sevenz(&refs, true));
    let ctx = ReadCtx::default();
    let (a, _) = store::open_file(&p, &ctx).unwrap();
    assert!(a.backend.is_solid());
    // 앞에서 뒤로 넘기기: 블록을 한 번 풀면 이웃이 캐시에 있어 한 번이면 끝난다.
    for e in a.entries() {
        let want = &f[e.index as usize].1;
        assert_eq!(&a.read_entry(e.index, None, &ctx).unwrap(), want);
    }
    assert_eq!(a.solid_passes(), 1);
    // 뒤에서 앞으로: 캐시가 다 들고 있다.
    for e in a.entries().iter().rev() {
        assert_eq!(a.read_entry(e.index, Some(10), &ctx).unwrap().len(), 10);
    }
    assert_eq!(a.solid_passes(), 1);
}

#[test]
fn solid_tar_gz_paging_decodes_once_and_random_access_is_still_correct() {
    let d = TempDir::new();
    let f: Vec<(String, Vec<u8>)> = (0..40)
        .map(|i| (format!("p{i:03}.png"), vec![(i % 251) as u8; 3_000]))
        .collect();
    let tgz = mk::gzip(&mk::tar(
        &f.iter().map(|(n, b)| T::new(n, b)).collect::<Vec<_>>(),
    ));
    let p = d.write("s.tar.gz", &tgz);
    let (a, _) = store::open_file(&p, &ReadCtx::default()).unwrap();
    let ctx = ReadCtx::default();
    // 아무 순서로 읽어도 맞는 내용이다.
    for i in [17usize, 3, 39, 0, 22, 21, 23, 5] {
        assert_eq!(a.read_entry(i as u32, None, &ctx).unwrap(), f[i].1, "{i}");
    }
    // 처음 풀 때 대상 뒤 이웃을 모두(예산 안에서) 담으므로 뒤쪽으로 가는 읽기는 다시 풀지 않는다: 17에서 시작하면 39까지
    // 있고, 3에서 다시 시작하면 4 이후가 담긴다.
    assert!(a.solid_passes() <= 2, "{}", a.solid_passes());
}

#[test]
fn a_solid_entry_bigger_than_the_cache_is_not_cached_and_prefix_reads_stop_early() {
    // 캐시보다 큰 항목은 담지 않고 매번 순차로 푼다(가장 단순한 방식). 정확해야 하고 앞쪽만 볼 때는 다 풀지 않는다.
    let big: Vec<u8> = (0..3_000_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let data = mk::sevenz(&[("a.png", &big[..]), ("b.png", b"BBB")], true);
    let ctx = ReadCtx::default();
    let a = Archive::open_with(Origin::Memory(Arc::new(data)), 0, &ctx, 1024 * 1024).unwrap();
    assert_eq!(a.read_entry(1, None, &ctx).unwrap(), b"BBB");
    let used = ctx.used();
    assert_eq!(a.read_entry(0, Some(100), &ctx).unwrap(), big[..100]);
    assert!(
        ctx.used() - used < 1024 * 1024,
        "큰 항목의 앞쪽만 풀었다: {}",
        ctx.used() - used
    );
    assert_eq!(a.read_entry(0, None, &ctx).unwrap(), big);
    assert_eq!(a.read_entry(0, None, &ctx).unwrap(), big);
}

/// 쪽 `n`장(각 5,000바이트)의 솔리드 7z와 압축 tar들. 캐시를 작게(6장 분량) 열어 이어 풀기를 시험한다.
fn solid_samples(n: usize) -> Vec<(&'static str, Vec<u8>)> {
    let f: Vec<(String, Vec<u8>)> = (0..n)
        .map(|i| (format!("p{i:03}.png"), vec![(i % 251) as u8; 5_000]))
        .collect();
    let refs: Vec<(&str, &[u8])> = f.iter().map(|(a, b)| (a.as_str(), b.as_slice())).collect();
    let tar = mk::tar(&f.iter().map(|(a, b)| T::new(a, b)).collect::<Vec<_>>());
    vec![
        ("7z solid", mk::sevenz(&refs, true)),
        ("tgz", mk::gzip(&tar)),
        ("txz", mk::xz(&tar)),
        ("tzst", mk::zstd(&tar)),
    ]
}

#[test]
fn a_tiny_cache_still_pages_forward_with_one_pass_because_the_decoder_pauses_and_resumes() {
    const SMALL: u64 = 6 * 5_000;
    for (what, data) in solid_samples(40) {
        let ctx = ReadCtx::default();
        let a = Archive::open_with(Origin::Memory(Arc::new(data)), 0, &ctx, SMALL).unwrap();
        for e in a.entries() {
            let got = a.read_entry(e.index, None, &ctx).unwrap();
            assert_eq!(
                got,
                vec![(e.index % 251) as u8; 5_000],
                "{what} {}",
                e.index
            );
        }
        assert_eq!(
            a.solid_passes(),
            1,
            "{what}: 캐시가 작아도 앞으로 넘기는 동안은 다시 풀지 않는다"
        );
    }
}

#[test]
fn jumping_back_or_far_ahead_starts_a_new_pass_and_stays_correct() {
    for (what, data) in solid_samples(40) {
        let ctx = ReadCtx::default();
        let a = Archive::open_with(Origin::Memory(Arc::new(data)), 0, &ctx, 6 * 5_000).unwrap();
        let read = |i: u32| a.read_entry(i, None, &ctx).unwrap();
        assert_eq!(read(30)[0], 30, "{what}");
        // 한참 앞(30)에서 처음(1)으로: 패스가 이미 지나간 곳이라 새로 시작한다.
        assert_eq!(read(1)[0], 1, "{what}");
        assert!(a.solid_passes() >= 2, "{what}");
        // 처음 근처에서 끝으로 건너뛰기: 이어 풀기가 거기까지 풀어 간다.
        assert_eq!(read(39)[0], 39, "{what}");
        assert_eq!(read(38)[0], 38, "{what}");
    }
}

#[test]
fn the_solid_cache_never_exceeds_its_limit_whatever_the_jump_pattern() {
    // 한도는 5,000바이트 항목 6장 분량. 앞으로 한참 건너뛴 뒤 처음으로 돌아가도(캐시는 앞쪽 항목으로 차 있다) 한도를 넘지
    // 않아야 한다.
    const LIMIT: u64 = 6 * 5_000;
    for (what, data) in solid_samples(40) {
        let ctx = ReadCtx::default();
        let a = Archive::open_with(Origin::Memory(Arc::new(data)), 0, &ctx, LIMIT).unwrap();
        for i in [30u32, 1, 39, 10, 25, 2, 38, 0, 20, 19, 18, 17] {
            let got = a.read_entry(i, None, &ctx).unwrap();
            assert_eq!(got, vec![(i % 251) as u8; 5_000], "{what} {i}");
        }
        assert!(
            a.solid_cache_peak() <= LIMIT,
            "{what}: 캐시 최대 {} > 한도 {LIMIT}",
            a.solid_cache_peak()
        );
        assert!(a.solid_cache_peak() > 0);
    }
}

#[test]
fn the_solid_cache_budget_across_remembered_archives_is_bounded() {
    // 기억하는 압축은 최대 `STORE_MAX`개이고 압축마다 `SOLID_CACHE_BYTES`이므로 합계 상한은 둘의 곱이다.
    assert!(SOLID_CACHE_BYTES * store::STORE_MAX as u64 <= 256 * 1024 * 1024);
}

#[test]
fn a_resting_pass_ends_when_nobody_asks_and_the_next_request_starts_a_new_one() {
    let (what, data) = solid_samples(40).into_iter().next().unwrap();
    let ctx = ReadCtx::default();
    let shared = solid::SolidShared::with_idle(6 * 5_000, std::time::Duration::from_millis(30));
    let a = Archive::open_tuned(Origin::Memory(Arc::new(data)), 0, &ctx, shared).unwrap();
    assert_eq!(a.read_entry(0, None, &ctx).unwrap()[0], 0, "{what}");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(a.solid_passes(), 1);
    // 쉬던 패스는 끝났다: 먼 항목은 새 패스로 얻는다.
    assert_eq!(a.read_entry(35, None, &ctx).unwrap()[0], 35);
    assert_eq!(a.solid_passes(), 2);
}

#[test]
fn a_solid_stream_that_breaks_midway_fails_the_entries_after_it_and_does_not_hang() {
    let f: Vec<(String, Vec<u8>)> = (0..30)
        .map(|i| {
            (
                format!("p{i:03}.png"),
                (0..20_000u32)
                    .map(|j| (j.wrapping_mul(2_654_435_761 ^ i) >> 24) as u8)
                    .collect(),
            )
        })
        .collect();
    let refs: Vec<(&str, &[u8])> = f.iter().map(|(a, b)| (a.as_str(), b.as_slice())).collect();
    let mut data = mk::sevenz(&refs, true);
    // 압축된 본문 한가운데를 깬다(헤더는 끝에 있어 그대로다).
    let mid = data.len() / 2;
    for b in &mut data[mid..mid + 64] {
        *b ^= 0xA5;
    }
    let ctx = ReadCtx::default();
    let a = Archive::open_with(Origin::Memory(Arc::new(data)), 0, &ctx, 96 * 1024 * 1024).unwrap();
    let started = std::time::Instant::now();
    let late = a.read_entry(29, None, &ctx);
    assert!(late.is_err(), "깨진 뒤 항목은 읽히면 안 된다");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    // 깨지기 전 항목은 읽힌다(이미 캐시에 있거나 새 패스로).
    assert_eq!(a.read_entry(0, None, &ctx).unwrap(), f[0].1);
}

#[test]
fn dropping_an_archive_with_a_resting_pass_neither_hangs_nor_leaks_into_the_next_open() {
    for (_, data) in solid_samples(40) {
        let ctx = ReadCtx::default();
        let a =
            Archive::open_with(Origin::Memory(Arc::new(data.clone())), 0, &ctx, 6 * 5_000).unwrap();
        assert_eq!(a.read_entry(0, None, &ctx).unwrap()[0], 0);
        drop(a);
        let b = Archive::open(Origin::Memory(Arc::new(data)), 0, &ctx).unwrap();
        assert_eq!(b.read_entry(7, None, &ctx).unwrap()[0], 7);
    }
}

#[test]
fn entries_with_the_same_display_name_sort_by_archive_position_whatever_the_input_order() {
    let d = TempDir::new();
    let z = mk::zip(&[
        Z::new("a.png", b"first"),
        Z::new("a.png", b"second"),
        Z::new("a.png", b"third"),
    ]);
    let c = open(&d.write("dup.zip", &z)).unwrap();
    let order = |mut v: Vec<Entry>| {
        let mut list = FileList::new(Sort::default());
        list.replace(std::mem::take(&mut v), None);
        list.entries()
            .iter()
            .map(|e| match &e.id {
                SourceId::ArchiveEntry { index, .. } => *index,
                _ => u32::MAX,
            })
            .collect::<Vec<_>>()
    };
    let forward = c.entries().to_vec();
    let mut backward = forward.clone();
    backward.reverse();
    assert_eq!(order(forward), [0, 1, 2]);
    assert_eq!(order(backward), [0, 1, 2]);
}
