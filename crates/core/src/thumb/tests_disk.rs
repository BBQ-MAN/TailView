//! 디스크 썸네일 캐시: 왕복·손상·잘림·거대 선언·상한·동시 쓰기·권한 오류·개인정보(압축 항목은 저장 안 함).

use super::disk::{DiskCache, DiskConfig, HEADER_LEN};
use super::make::Thumb;
use crate::error::ErrorKind;
use crate::source::{FileStamp, SourceId};
use crate::testutil::TempDir;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

fn file_id(name: &str) -> SourceId {
    SourceId::File {
        path: PathBuf::from(format!("/photos/{name}")),
    }
}

fn stamp(len: u64, secs: u64) -> FileStamp {
    FileStamp {
        len,
        mtime: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
    }
}

fn thumb(w: u32, h: u32, alpha: u8) -> Thumb {
    let rgba = (0..w * h)
        .flat_map(|i| [i as u8, (i >> 8) as u8, 9, alpha])
        .collect();
    Thumb {
        width: w,
        height: h,
        rgba,
        source_width: w * 10,
        source_height: h * 10,
    }
}

fn cache(d: &Path, max_bytes: u64, max_files: usize) -> DiskCache {
    DiskCache::open(DiskConfig {
        dir: d.join("thumbs"),
        max_bytes,
        max_files,
    })
    .unwrap()
}

fn entries(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d.join("thumbs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    v.sort();
    v
}

#[test]
fn round_trip_keeps_pixels_alpha_and_source_size() {
    let d = TempDir::new();
    let c = cache(d.path(), 1 << 20, 100);
    let (id, st) = (file_id("a.jpg"), stamp(1234, 99));
    assert!(c.get(&id, &st).is_none());
    let opaque = thumb(7, 5, 255);
    let clear = thumb(6, 4, 128);
    c.put(&id, &st, &opaque).unwrap();
    c.put(&file_id("b.png"), &st, &clear).unwrap();
    assert_eq!(c.get(&id, &st), Some(opaque));
    assert_eq!(
        c.get(&file_id("b.png"), &st),
        Some(clear),
        "알파가 있으면 RGBA 그대로"
    );
    assert_eq!(entries(d.path()).len(), 2);
}

#[test]
fn the_key_is_path_length_and_mtime_so_a_changed_file_misses() {
    let d = TempDir::new();
    let c = cache(d.path(), 1 << 20, 100);
    let t = thumb(4, 4, 255);
    c.put(&file_id("a.jpg"), &stamp(10, 5), &t).unwrap();
    assert!(c.get(&file_id("a.jpg"), &stamp(11, 5)).is_none());
    assert!(c.get(&file_id("a.jpg"), &stamp(10, 6)).is_none());
    assert!(c.get(&file_id("b.jpg"), &stamp(10, 5)).is_none());
    assert!(
        c.get(
            &file_id("a.jpg"),
            &FileStamp {
                len: 10,
                mtime: None
            }
        )
        .is_none()
    );
    assert!(c.get(&file_id("a.jpg"), &stamp(10, 5)).is_some());
}

#[test]
fn archive_entries_and_memory_sources_are_never_written_to_disk() {
    let d = TempDir::new();
    let c = cache(d.path(), 1 << 20, 100);
    let ar = SourceId::ArchiveEntry {
        archive: PathBuf::from("/x/a.zip"),
        index: 0,
        raw_name: b"p.png".to_vec(),
        inner: None,
    };
    let mem = SourceId::Memory {
        id: 1,
        label: "m".into(),
    };
    for id in [&ar, &mem] {
        assert_eq!(
            c.put(id, &stamp(1, 1), &thumb(2, 2, 255)).unwrap_err().kind,
            ErrorKind::BadPath
        );
        assert!(c.get(id, &stamp(1, 1)).is_none());
    }
    assert!(entries(d.path()).is_empty());
}

fn only_file(d: &Path) -> PathBuf {
    let v = entries(d);
    assert_eq!(v.len(), 1, "{v:?}");
    v[0].clone()
}

fn put_one(d: &Path) -> (DiskCache, SourceId, FileStamp, PathBuf) {
    let c = cache(d, 1 << 20, 100);
    let (id, st) = (file_id("a.jpg"), stamp(5, 5));
    c.put(&id, &st, &thumb(8, 8, 255)).unwrap();
    let p = only_file(d);
    (c, id, st, p)
}

#[test]
fn truncated_files_are_deleted_and_read_as_a_miss_then_rebuilt() {
    let d = TempDir::new();
    let (c, id, st, p) = put_one(d.path());
    let bytes = std::fs::read(&p).unwrap();
    for cut in [0, 3, HEADER_LEN - 1, HEADER_LEN, bytes.len() - 1] {
        std::fs::write(&p, &bytes[..cut]).unwrap();
        assert!(c.get(&id, &st).is_none(), "cut {cut}");
        assert!(!p.exists(), "손상 파일은 지운다 (cut {cut})");
        c.put(&id, &st, &thumb(8, 8, 255)).unwrap();
        assert_eq!(c.get(&id, &st).map(|t| t.width), Some(8));
    }
}

#[test]
fn flipped_bytes_wrong_magic_and_trailing_garbage_are_misses() {
    let d = TempDir::new();
    let (c, id, st, p) = put_one(d.path());
    let good = std::fs::read(&p).unwrap();
    let mut variants: Vec<Vec<u8>> = Vec::new();
    for i in 0..HEADER_LEN {
        let mut v = good.clone();
        v[i] ^= 0xFF;
        variants.push(v);
    }
    let mut longer = good.clone();
    longer.extend_from_slice(b"junk");
    variants.push(longer);
    for (n, v) in variants.into_iter().enumerate() {
        std::fs::write(&p, &v).unwrap();
        let got = c.get(&id, &st);
        // 헤더 어느 바이트를 뒤집어도 읽기는 성공하면 안 된다(원본과 같은 그림일 수 없다).
        assert!(got.is_none(), "variant {n}");
        c.put(&id, &st, &thumb(8, 8, 255)).unwrap();
    }
}

#[test]
fn a_header_that_declares_a_huge_size_is_rejected_before_allocating() {
    let d = TempDir::new();
    let (c, id, st, p) = put_one(d.path());
    let mut v = std::fs::read(&p).unwrap();
    // 너비·높이·길이를 u32::MAX로(파일 자체는 작다).
    for range in [8..12, 12..16, 24..28] {
        v[range].copy_from_slice(&u32::MAX.to_le_bytes());
    }
    std::fs::write(&p, &v).unwrap();
    assert!(c.get(&id, &st).is_none());
    // 크기가 맞는 척하는 거대 파일(선언 = 실제)도 상한 비교로 거절한다.
    let big_len = 300 * 1024;
    let mut v = std::fs::read(&p).unwrap_or_default();
    v.resize(HEADER_LEN + big_len, 0);
    std::fs::write(&p, &v).unwrap();
    assert!(c.get(&id, &st).is_none());
}

#[test]
fn a_directory_or_symlink_swapped_into_the_slot_is_not_read() {
    let d = TempDir::new();
    let (c, id, st, p) = put_one(d.path());
    std::fs::remove_file(&p).unwrap();
    std::fs::create_dir(&p).unwrap();
    assert!(c.get(&id, &st).is_none());
    std::fs::remove_dir(&p).unwrap();
    c.put(&id, &st, &thumb(8, 8, 255)).unwrap();
    assert!(c.get(&id, &st).is_some());
}

#[test]
fn over_the_byte_cap_the_oldest_files_are_deleted_first() {
    let d = TempDir::new();
    // 한 장은 (8×8×3 + 헤더), 상한은 세 장 조금 넘게.
    let one = (HEADER_LEN + 8 * 8 * 3) as u64;
    let c = cache(d.path(), one * 3 + one / 2, 1000);
    let mut seen = Vec::new();
    for n in 0..3u64 {
        c.put(
            &file_id(&format!("{n}.jpg")),
            &stamp(1, 1),
            &thumb(8, 8, 255),
        )
        .unwrap();
        // 방금 생긴 파일의 시각을 서로 다르게(오래된 것부터 0, 1, 2).
        let now = entries(d.path());
        let fresh = now.iter().find(|p| !seen.contains(*p)).unwrap().clone();
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(&fresh)
            .unwrap();
        f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1000 + n))
            .unwrap();
        seen = now;
    }
    assert_eq!(entries(d.path()).len(), 3);
    c.put(&file_id("3.jpg"), &stamp(1, 1), &thumb(8, 8, 255))
        .unwrap();
    let (bytes, files) = c.usage();
    assert!(bytes <= one * 3 + one / 2, "{bytes}");
    assert!(files <= 3, "{files}");
    assert!(
        c.get(&file_id("3.jpg"), &stamp(1, 1)).is_some(),
        "방금 쓴 것은 남는다"
    );
    assert!(
        c.get(&file_id("0.jpg"), &stamp(1, 1)).is_none(),
        "가장 오래된 것이 먼저"
    );
    assert!(c.get(&file_id("2.jpg"), &stamp(1, 1)).is_some());
}

#[test]
fn the_file_count_cap_is_enforced_too() {
    let d = TempDir::new();
    let c = cache(d.path(), 1 << 30, 5);
    for n in 0..12 {
        c.put(
            &file_id(&format!("{n}.jpg")),
            &stamp(1, 1),
            &thumb(4, 4, 255),
        )
        .unwrap();
    }
    assert!(entries(d.path()).len() <= 5);
    assert!(c.usage().1 <= 5);
    assert!(c.get(&file_id("11.jpg"), &stamp(1, 1)).is_some());
}

#[test]
fn writes_go_through_a_temp_file_and_rename_so_no_partial_file_is_ever_readable() {
    let d = TempDir::new();
    let c = Arc::new(cache(d.path(), 1 << 24, 1000));
    let id = file_id("race.jpg");
    let st = stamp(7, 7);
    let a = thumb(32, 32, 255);
    let writers: Vec<_> = (0..4)
        .map(|_| {
            let (c, id, st, a) = (Arc::clone(&c), id.clone(), st.clone(), a.clone());
            std::thread::spawn(move || {
                for _ in 0..40 {
                    c.put(&id, &st, &a).unwrap();
                }
            })
        })
        .collect();
    let reader = {
        let (c, id, st, a) = (Arc::clone(&c), id.clone(), st.clone(), a.clone());
        std::thread::spawn(move || {
            for _ in 0..400 {
                // 읽히면 항상 완전한 같은 그림이다(찢어진 파일이 읽히지 않는다).
                if let Some(t) = c.get(&id, &st) {
                    assert_eq!(t, a);
                }
            }
        })
    };
    for w in writers {
        w.join().unwrap();
    }
    reader.join().unwrap();
    assert_eq!(c.get(&id, &st), Some(a));
    let names: Vec<String> = entries(d.path())
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 1, "임시 파일이 남지 않는다: {names:?}");
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_reports_the_error_instead_of_panicking() {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new();
    let c = cache(d.path(), 1 << 20, 100);
    let dir = d.path().join("thumbs");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let root = std::fs::write(dir.join("probe"), b"x").is_ok(); // root면 막히지 않는다
    let r = c.put(&file_id("a.jpg"), &stamp(1, 1), &thumb(4, 4, 255));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !root {
        assert!(r.is_err());
        assert!(c.get(&file_id("a.jpg"), &stamp(1, 1)).is_none());
    }
}

#[test]
fn clear_removes_only_thumbnail_files_and_leaves_the_folder_usable() {
    let d = TempDir::new();
    let c = cache(d.path(), 1 << 20, 100);
    c.put(&file_id("a.jpg"), &stamp(1, 1), &thumb(4, 4, 255))
        .unwrap();
    c.put(&file_id("b.jpg"), &stamp(1, 1), &thumb(4, 4, 255))
        .unwrap();
    let other = d.path().join("thumbs").join("keep.txt");
    std::fs::write(&other, b"mine").unwrap();
    assert_eq!(c.clear(), 2);
    assert!(other.exists(), "우리 파일이 아닌 것은 지우지 않는다");
    assert_eq!(c.usage(), (0, 0));
    c.put(&file_id("a.jpg"), &stamp(1, 1), &thumb(4, 4, 255))
        .unwrap();
    assert!(c.get(&file_id("a.jpg"), &stamp(1, 1)).is_some());
}

#[test]
fn reopening_counts_existing_files_and_removes_stale_temp_files() {
    let d = TempDir::new();
    {
        let c = cache(d.path(), 1 << 20, 100);
        c.put(&file_id("a.jpg"), &stamp(1, 1), &thumb(4, 4, 255))
            .unwrap();
    }
    let stale = d.path().join("thumbs").join("tmp-1-1.part");
    std::fs::write(&stale, b"half").unwrap();
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(&stale)
        .unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(7200))
        .unwrap();
    drop(f);
    let c = cache(d.path(), 1 << 20, 100);
    assert!(!stale.exists());
    assert_eq!(c.usage().1, 1);
    assert!(c.get(&file_id("a.jpg"), &stamp(1, 1)).is_some());
}

#[test]
fn a_dir_that_cannot_be_created_is_an_error_at_open() {
    let d = TempDir::new();
    let blocker = d.write("thumbs", b"i am a file");
    assert!(blocker.is_file());
    assert!(
        DiskCache::open(DiskConfig {
            dir: d.path().join("thumbs"),
            max_bytes: 1,
            max_files: 1
        })
        .is_err()
    );
}

#[cfg(unix)]
#[test]
fn a_symlink_in_the_slot_is_not_followed_even_when_it_points_at_a_valid_entry() {
    let d = TempDir::new();
    let (c, id, st, p) = put_one(d.path());
    let elsewhere = d.path().join("copy.tvt");
    std::fs::rename(&p, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &p).unwrap();
    assert!(c.get(&id, &st).is_none(), "링크는 따라가지 않는다");
    assert!(elsewhere.exists(), "링크 대상은 지우지 않는다");
}

#[cfg(unix)]
#[test]
fn a_fifo_in_the_slot_does_not_block_the_reader() {
    let d = TempDir::new();
    let (c, id, st, p) = put_one(d.path());
    std::fs::remove_file(&p).unwrap();
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&p)
            .status()
            .unwrap()
            .success()
    );
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(c.get(&id, &st).is_none());
    });
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5)),
        Ok(true),
        "FIFO를 열다가 멈추면 안 된다"
    );
}

#[cfg(unix)]
#[test]
fn files_and_a_pre_existing_folder_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new();
    let dir = d.path().join("thumbs");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let c = cache(d.path(), 1 << 20, 100);
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        mode(&dir),
        0o700,
        "남이 읽을 수 있는 기존 폴더는 소유자 전용으로 조인다"
    );
    c.put(&file_id("a.jpg"), &stamp(5, 5), &thumb(8, 8, 255))
        .unwrap();
    assert_eq!(mode(&only_file(d.path())), 0o600);
}

#[test]
fn remove_deletes_exactly_that_entry_and_updates_the_usage() {
    let d = TempDir::new();
    let c = cache(d.path(), 1 << 20, 100);
    let (a, b) = (file_id("a.jpg"), file_id("b.jpg"));
    c.put(&a, &stamp(5, 5), &thumb(8, 8, 255)).unwrap();
    c.put(&b, &stamp(5, 5), &thumb(8, 8, 255)).unwrap();
    assert!(!c.remove(&a, &stamp(6, 5)), "다른 지문은 다른 항목이다");
    assert!(c.remove(&a, &stamp(5, 5)));
    assert!(!c.remove(&a, &stamp(5, 5)), "이미 없다");
    assert!(c.get(&a, &stamp(5, 5)).is_none() && c.get(&b, &stamp(5, 5)).is_some());
    assert_eq!(c.usage().1, 1);
    assert!(
        DiskCache::remove_in(&d.path().join("thumbs"), &b, &stamp(5, 5)),
        "열지 않고도 지운다"
    );
    assert!(entries(d.path()).is_empty());
    assert!(
        !c.remove(
            &SourceId::Memory {
                id: 1,
                label: "m".into()
            },
            &stamp(1, 1)
        ),
        "일반 파일이 아니면 할 일이 없다"
    );
}

#[test]
fn an_entry_copied_to_another_keys_file_name_is_a_miss() {
    let d = TempDir::new();
    let c = cache(d.path(), 1 << 20, 100);
    let (a, b) = (file_id("a.jpg"), file_id("b.jpg"));
    c.put(&a, &stamp(5, 5), &thumb(8, 8, 255)).unwrap();
    let pa = only_file(d.path());
    c.put(&b, &stamp(5, 5), &thumb(8, 8, 255)).unwrap();
    let pb = entries(d.path()).into_iter().find(|p| *p != pa).unwrap();
    std::fs::copy(&pa, &pb).unwrap(); // b의 자리에 a의 내용(머리 안 키가 다르다)
    assert!(c.get(&b, &stamp(5, 5)).is_none());
}

#[test]
fn a_hit_on_an_old_entry_refreshes_its_mtime_but_a_fresh_one_is_left_alone() {
    let d = TempDir::new();
    let (c, id, st, p) = put_one(d.path());
    let set = |t: SystemTime| {
        std::fs::OpenOptions::new()
            .write(true)
            .open(&p)
            .unwrap()
            .set_modified(t)
            .unwrap();
    };
    let mtime = || std::fs::metadata(&p).unwrap().modified().unwrap();
    let old = SystemTime::now() - Duration::from_secs(7200);
    set(old);
    assert!(c.get(&id, &st).is_some());
    assert!(
        mtime() > old + Duration::from_secs(3600),
        "한 시간 넘은 것은 최근 사용으로 올린다"
    );
    let recent = SystemTime::now() - Duration::from_secs(600);
    set(recent);
    assert!(c.get(&id, &st).is_some());
    assert!(
        mtime() <= recent + Duration::from_secs(1),
        "새것은 쓰기 I/O를 하지 않는다"
    );
}

// ---- 색 정책 도입(M11, D-197) 전에 만든 섬네일은 버린다 ----

/// 파일의 버전 바이트를 `version`으로 바꾸고 검사값(머리 앞부분 + 픽셀의 FNV-1a 64)을 다시 계산해, 그 버전이 쓰던 온전한 파일을 흉내 낸다.
fn forged_with_version(good: &[u8], version: u16) -> Vec<u8> {
    let mut v = good.to_vec();
    v[4..6].copy_from_slice(&version.to_le_bytes());
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for &b in v[..HEADER_LEN - 8].iter().chain(&v[HEADER_LEN..]) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    v[HEADER_LEN - 8..HEADER_LEN].copy_from_slice(&h.to_le_bytes());
    v
}

#[test]
fn a_thumbnail_from_before_the_color_policy_is_silently_dropped_and_rebuilt() {
    let d = TempDir::new();
    let (c, id, st, p) = put_one(d.path());
    let good = std::fs::read(&p).unwrap();
    let current = u16::from_le_bytes([good[4], good[5]]);
    assert_eq!(
        current, 2,
        "M11 이전(변환 전 색) 섬네일은 버전 1이었다: 올렸어야 한다"
    );
    // 대조: 같은 방식으로 만든 현재 버전 파일은 읽힌다(그러니 아래의 실패는 버전 때문이다).
    std::fs::write(&p, forged_with_version(&good, current)).unwrap();
    assert_eq!(c.get(&id, &st).map(|t| (t.width, t.height)), Some((8, 8)));
    // 옛 버전의 온전한 파일: 오류 없이 없는 것으로 보고 지운다.
    std::fs::write(&p, forged_with_version(&good, 1)).unwrap();
    assert!(c.get(&id, &st).is_none());
    assert!(!p.exists(), "옛 버전 파일은 지운다");
    // 같은 자리에 다시 만들고 읽을 수 있다.
    c.put(&id, &st, &thumb(8, 8, 255)).unwrap();
    assert_eq!(c.get(&id, &st).map(|t| t.width), Some(8));
}
