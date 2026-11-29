//! M6a 뷰어 시험: 다음/이전 폴더·압축, 무작위 이동(히스토리·시드), 다시 훑기 병합(감시), 읽는 중 상태.

use super::*;
use crate::cancel::CancelToken;
use crate::collection::{
    Collection, Entry, FolderCollection, ScanOptions, SiblingKind, Sort, SortKey,
};
use crate::i18n::Lang;
use crate::testutil::TempDir;
use crate::watch::WatchTarget;
use std::collections::HashSet;
use std::time::{Duration, SystemTime};

fn stamp(len: u64, secs: u64) -> FileStamp {
    FileStamp {
        len,
        mtime: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
    }
}

struct Fx {
    dir: TempDir,
    v: Viewer,
}

fn fx(n: usize) -> Fx {
    let dir = TempDir::new();
    for i in 1..=n {
        dir.write(&format!("img{i:02}.png"), &vec![b'x'; i]);
    }
    let mut v = Viewer::new();
    v.execute(Command::Open(dir.path().join("img01.png")));
    let mut f = Fx { dir, v };
    f.scan();
    f
}

impl Fx {
    fn collection(&self) -> FolderCollection {
        FolderCollection::scan(
            self.dir.path(),
            &ScanOptions::default(),
            &CancelToken::default(),
        )
        .unwrap()
    }
    fn scan(&mut self) -> Vec<Effect> {
        let c = self.collection();
        self.v.on_scan(&c)
    }
    fn rescan(&mut self) -> RescanOutcome {
        let c = self.collection();
        self.v.on_rescan_folder(&c)
    }
    fn cur(&self) -> String {
        self.v.display_name().unwrap_or_default()
    }
    fn id(&self, name: &str) -> SourceId {
        SourceId::File {
            path: self.dir.path().join(name),
        }
    }
}

fn run_n(f: &mut Fx, c: &Command, n: usize) -> Vec<String> {
    (0..n)
        .map(|_| {
            f.v.execute(c.clone());
            f.cur()
        })
        .collect()
}

// ---- 무작위 이동 ----------------------------------------------------------------------------------------------------

#[test]
fn random_next_visits_every_other_image_once_per_cycle_then_reshuffles() {
    let mut f = fx(10);
    f.v.set_random_seed(7);
    let first = run_n(&mut f, &Command::RandomNext, 9);
    let set: HashSet<_> = first.iter().cloned().collect();
    assert_eq!(set.len(), 9, "한 바퀴에 한 번씩: {first:?}");
    assert!(!set.contains("img01.png"), "시작 장은 첫 바퀴에서 빠진다");
    // 열 번째부터는 새 바퀴: 현재와 같은 장이 연달아 나오지 않는다.
    let mut prev = f.cur();
    for _ in 0..30 {
        f.v.execute(Command::RandomNext);
        assert_ne!(f.cur(), prev, "같은 장이 연달아 나오지 않는다");
        prev = f.cur();
    }
}

#[test]
fn the_same_seed_gives_the_same_order_and_another_seed_a_different_one() {
    let order = |seed| {
        let mut f = fx(12);
        f.v.set_random_seed(seed);
        run_n(&mut f, &Command::RandomNext, 11)
    };
    assert_eq!(order(5), order(5));
    assert_ne!(order(5), order(6));
}

#[test]
fn random_prev_retraces_exactly_what_was_seen_and_stops_at_the_first() {
    let mut f = fx(8);
    f.v.set_random_seed(3);
    let mut seen = vec![f.cur()];
    seen.extend(run_n(&mut f, &Command::RandomNext, 5));
    let back = run_n(&mut f, &Command::RandomPrev, 5);
    let want: Vec<String> = seen.iter().rev().skip(1).cloned().collect();
    assert_eq!(back, want, "이전 = 직전에 본 것");
    assert_eq!(
        run_n(&mut f, &Command::RandomPrev, 2),
        [seen[0].clone(), seen[0].clone()]
    );
    // 되짚은 뒤의 다음은 기록을 따라 같은 순서로 다시 간다.
    let again = run_n(&mut f, &Command::RandomNext, 5);
    assert_eq!(again, seen[1..].to_vec());
}

#[test]
fn a_manual_move_between_random_moves_is_part_of_the_history() {
    let mut f = fx(8);
    f.v.set_random_seed(11);
    f.v.execute(Command::RandomNext);
    let x = f.cur();
    f.v.execute(Command::Next); // 손으로 이웃으로
    if f.cur() == x {
        f.v.execute(Command::Prev); // 무작위가 마지막 장에 닿았으면 반대편 이웃
    }
    let y = f.cur();
    assert_ne!(x, y);
    f.v.execute(Command::RandomPrev);
    assert_eq!(f.cur(), x, "직전에 본 것은 손으로 옮기기 전의 장");
    f.v.execute(Command::RandomPrev);
    assert_eq!(f.cur(), "img01.png");
}

#[test]
fn history_is_capped_and_degenerate_lists_do_nothing() {
    let mut f = fx(4);
    f.v.set_random_seed(1);
    for _ in 0..(RANDOM_HISTORY_MAX + 500) {
        f.v.execute(Command::RandomNext);
    }
    assert!(f.v.random_history_len() <= RANDOM_HISTORY_MAX);
    // 한 장짜리·빈 뷰어.
    let one = fx(1);
    let mut v = one.v;
    assert!(v.execute(Command::RandomNext).is_empty());
    assert!(v.execute(Command::RandomPrev).is_empty());
    let mut empty = Viewer::new();
    assert!(empty.execute(Command::RandomNext).is_empty());
}

#[test]
fn removed_files_are_never_picked_and_new_files_join_the_next_cycle() {
    let mut f = fx(6);
    f.v.set_random_seed(2);
    f.v.execute(Command::RandomNext);
    for n in ["img03.png", "img04.png"] {
        std::fs::remove_file(f.dir.path().join(n)).unwrap();
    }
    f.dir.write("img99.png", b"new");
    f.rescan();
    let rest = run_n(&mut f, &Command::RandomNext, 12);
    assert!(
        rest.iter().all(|n| n != "img03.png" && n != "img04.png"),
        "{rest:?}"
    );
    assert!(
        rest.contains(&"img99.png".to_owned()),
        "새 파일은 다음 바퀴에 든다: {rest:?}"
    );
}

#[test]
fn random_moves_work_in_spread_and_webtoon_modes() {
    let mut f = fx(9);
    f.v.set_random_seed(4);
    f.v.execute(Command::ToggleSpread);
    let seen: HashSet<_> = run_n(&mut f, &Command::RandomNext, 12)
        .into_iter()
        .collect();
    assert!(seen.len() > 1);
    f.v.execute(Command::ToggleSpread);
    f.v.execute(Command::ToggleWebtoon);
    assert!(f.v.webtoon_active());
    let before = f.cur();
    let seen: HashSet<_> = run_n(&mut f, &Command::RandomNext, 6).into_iter().collect();
    assert!(seen.len() > 1 || !seen.contains(&before));
}

// ---- 다음·이전 폴더 -------------------------------------------------------------------------------------------------

#[test]
fn next_and_prev_folder_ask_the_ui_to_find_the_sibling_folder() {
    let mut f = fx(3);
    let dir = f.dir.path().to_path_buf();
    assert_eq!(
        f.v.execute(Command::NextFolder),
        vec![Effect::FindSibling {
            from: dir.clone(),
            forward: true,
            kind: SiblingKind::Folder
        }]
    );
    assert_eq!(
        f.v.execute(Command::PrevFolder),
        vec![Effect::FindSibling {
            from: dir,
            forward: false,
            kind: SiblingKind::Folder
        }]
    );
    assert!(Viewer::new().execute(Command::NextFolder).is_empty());
}

#[test]
fn inside_an_archive_the_folder_commands_look_for_sibling_archives() {
    use crate::archive::testgen::{Z, zip};
    use crate::testutil::png;
    let d = TempDir::new();
    let z = d.write("vol1.zip", &zip(&[Z::new("a.png", &png(2, 2)).stored()]));
    let col =
        crate::archive::ArchiveCollection::open(&z, Default::default(), &CancelToken::default())
            .unwrap();
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries: col.into_entries(),
        append: false,
    });
    let eff = v.execute(Command::NextFolder);
    assert_eq!(
        eff,
        vec![Effect::FindSibling {
            from: z.clone(),
            forward: true,
            kind: SiblingKind::Archive
        }]
    );
    assert_eq!(
        v.watch_target(),
        Some(WatchTarget::File {
            path: z,
            known: None
        }),
        "압축 안에서는 압축 파일 자체를 지켜본다"
    );
}

#[test]
fn the_sibling_result_opens_the_path_or_tells_the_user_where_it_ended() {
    let mut f = fx(2);
    let p = PathBuf::from("/x/next");
    assert_eq!(
        f.v.on_sibling(SiblingKind::Folder, Ok(Some(p.clone()))),
        vec![Effect::OpenPath(p)]
    );
    assert!(f.v.on_sibling(SiblingKind::Folder, Ok(None)).is_empty());
    assert_eq!(f.v.notice(), Some(&Notice::NoMoreFolders));
    f.v.on_sibling(SiblingKind::Archive, Ok(None));
    assert_eq!(f.v.notice(), Some(&Notice::NoMoreArchives));
    f.v.on_sibling(
        SiblingKind::Folder,
        Err(ViewerError::new(ErrorKind::Cancelled, "x")),
    );
    assert_eq!(
        f.v.notice(),
        Some(&Notice::NoMoreArchives),
        "취소는 조용히 무시"
    );
    f.v.on_sibling(
        SiblingKind::Folder,
        Err(ViewerError::new(ErrorKind::PermissionDenied, "x")),
    );
    assert_eq!(
        f.v.notice(),
        Some(&Notice::ScanFailed(ErrorKind::PermissionDenied))
    );
}

#[test]
fn moving_to_another_folder_keeps_or_resets_the_sort_by_option() {
    let mut f = fx(2);
    f.v.execute(Command::SortBy(SortKey::Size));
    f.v.on_sibling(SiblingKind::Folder, Ok(Some("/x".into())));
    assert_eq!(f.v.list().sort().key, SortKey::Size, "기본은 유지");
    let mut o = *f.v.options();
    o.keep_sort = false;
    f.v.set_options(o);
    f.v.set_default_sort(Sort::default());
    f.v.on_sibling(SiblingKind::Folder, Ok(Some("/x".into())));
    assert_eq!(f.v.list().sort(), Sort::default(), "끄면 기본 정렬로");
}

// ---- 다시 훑기(감시) ------------------------------------------------------------------------------------------------

#[test]
fn watch_target_follows_the_scanned_folder_and_the_subfolder_option() {
    let mut f = fx(2);
    assert_eq!(
        f.v.watch_target(),
        Some(WatchTarget::Folder {
            dir: f.dir.path().to_path_buf(),
            recursive: false
        })
    );
    f.v.execute(Command::ToggleSubfolders);
    assert!(matches!(
        f.v.watch_target(),
        Some(WatchTarget::Folder {
            recursive: true,
            ..
        })
    ));
    assert_eq!(Viewer::new().watch_target(), None);
}

#[test]
fn a_rescan_merges_new_and_removed_files_and_keeps_the_current_one() {
    let mut f = fx(5);
    f.v.execute(Command::Next);
    f.v.execute(Command::Next);
    assert_eq!(f.cur(), "img03.png");
    f.dir.write("img025.png", b"between");
    std::fs::remove_file(f.dir.path().join("img05.png")).unwrap();
    let out = f.rescan();
    assert_eq!((out.report.added, out.report.removed), (1, 1));
    assert_eq!(f.cur(), "img03.png", "보던 파일은 그대로");
    assert!(out.effects.contains(&Effect::DemandChanged));
    assert_eq!(f.v.list().len(), 5);
    assert_eq!(
        f.v.notice(),
        Some(&Notice::FolderUpdated {
            added: 1,
            removed: 1
        })
    );
    // 바뀐 것이 없으면 효과도 없다.
    f.v.execute(Command::DismissError);
    let out = f.rescan();
    assert!(out.report.is_noop() && out.effects.is_empty());
    assert_eq!(f.v.notice(), None);
}

#[test]
fn when_the_current_file_vanishes_the_viewer_moves_to_a_neighbour_and_says_so() {
    let mut f = fx(4);
    f.v.execute(Command::Next);
    assert_eq!(f.cur(), "img02.png");
    std::fs::remove_file(f.dir.path().join("img02.png")).unwrap();
    let out = f.rescan();
    assert!(out.report.current_removed);
    assert_eq!(f.cur(), "img03.png");
    assert_eq!(f.v.notice(), Some(&Notice::CurrentFileRemoved));
    assert!(out.effects.contains(&Effect::DemandChanged));
    assert!(f.v.is_loading() || f.v.image().is_some());
}

#[test]
fn when_everything_vanishes_the_viewer_closes_with_a_notice() {
    let mut f = fx(2);
    for n in ["img01.png", "img02.png"] {
        std::fs::remove_file(f.dir.path().join(n)).unwrap();
    }
    let out = f.rescan();
    assert!(out.report.current_removed);
    assert!(f.v.source().is_none() && f.v.list().is_empty());
    assert_eq!(f.v.notice(), Some(&Notice::CurrentFileRemoved));
    assert!(out.effects.contains(&Effect::DemandChanged));
}

#[test]
fn a_changed_stamp_drops_the_cached_decode_and_redecodes_the_current_file() {
    let mut f = fx(3);
    let gen_before = f.v.demand(1024).generation;
    // 지금 파일의 내용이 바뀐다(길이·mtime).
    f.dir.write("img01.png", b"a much longer body than before");
    let out = f.rescan();
    assert_eq!(out.report.changed, vec![f.id("img01.png")]);
    assert!(
        f.v.is_loading() && f.v.image().is_none(),
        "새 내용을 다시 읽는다"
    );
    assert!(
        f.v.demand(1024).generation > gen_before,
        "서비스가 같은 파일을 다시 디코드하도록 새 세대"
    );
    assert!(out.effects.contains(&Effect::DemandChanged));
}

#[test]
fn a_changed_stamp_of_a_neighbour_removes_its_cache_entry_only() {
    let mut f = fx(3);
    let img = Arc::new(crate::pixels::DecodedImage {
        frames: crate::pixels::Frames::Still(crate::pixels::PixelBuffer {
            format: crate::pixels::PixelFormat::Rgba8,
            width: 1,
            height: 1,
            bytes: vec![0; 4],
        }),
        width: 1,
        height: 1,
        source_width: 1,
        source_height: 1,
        color: Default::default(),
        orientation: Orientation::Normal,
        level: Level::Screen,
    });
    for n in ["img01.png", "img02.png"] {
        let id = f.id(n);
        let st = f.v.list().stamp_of(&id).cloned();
        f.v.accept(&id, st, Level::Screen, Arc::clone(&img));
    }
    assert_eq!(f.v.cache_len(), 2);
    f.dir.write("img02.png", b"changed neighbour content!!");
    f.rescan();
    assert_eq!(f.v.cache_len(), 1, "바뀐 이웃의 캐시만 버린다");
    assert!(f.v.image().is_some(), "보던 파일은 그대로");
}

#[test]
fn a_rescan_of_another_folder_or_option_is_ignored() {
    let mut f = fx(2);
    let other = fx(3);
    let c = other.collection();
    let out = f.v.on_rescan_folder(&c);
    assert!(out.effects.is_empty() && out.report.is_noop());
    assert_eq!(f.v.list().len(), 2);
    // 하위 폴더 옵션이 다른 결과도 무시한다.
    let rec = FolderCollection::scan(
        f.dir.path(),
        &ScanOptions {
            recursive: true,
            ..ScanOptions::default()
        },
        &CancelToken::default(),
    )
    .unwrap();
    assert!(f.v.on_rescan_folder(&rec).report.is_noop());
}

#[test]
fn a_truncated_rescan_never_removes_the_current_file() {
    let mut f = fx(3);
    let c = f.collection();
    let mut entries: Vec<Entry> = c.entries().to_vec();
    entries.retain(|e| e.display_name != "img01.png");
    let out = f.v.on_rescan_entries(entries, true);
    assert!(!out.report.current_removed);
    assert_eq!(f.cur(), "img01.png");
}

#[test]
fn files_the_viewer_trashed_itself_are_not_resurrected_by_a_stale_rescan() {
    let mut f = fx(3);
    let stale = f.collection(); // 삭제 전에 읽은 낡은 결과
    f.v.set_trasher(Arc::new(RemovingTrasher));
    f.v.execute(Command::Delete);
    f.v.execute(Command::DeleteConfirm);
    assert_eq!(f.v.list().len(), 2);
    let out = f.v.on_rescan_folder(&stale);
    assert_eq!(out.report.added, 0);
    assert_eq!(f.v.list().len(), 2);
}

#[cfg(unix)]
#[test]
fn a_rescan_that_could_not_read_a_subfolder_does_not_remove_its_files() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new();
    dir.write("a.png", b"x");
    let sub = dir.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(sub.join("b.png"), b"x").unwrap();
    let mut v = Viewer::new();
    v.execute(Command::Open(dir.path().join("a.png")));
    v.execute(Command::ToggleSubfolders);
    let opts = ScanOptions {
        recursive: true,
        ..ScanOptions::default()
    };
    let scan = || FolderCollection::scan(dir.path(), &opts, &CancelToken::default()).unwrap();
    v.on_scan(&scan());
    assert_eq!(v.list().len(), 2);
    let set = |m| std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(m)).unwrap();
    set(0o000);
    let readable = std::fs::read_dir(&sub).is_ok(); // 관리자 권한이면 막히지 않는다
    let out = v.on_rescan_folder(&scan());
    set(0o755);
    if !readable {
        assert_eq!(
            out.report.removed, 0,
            "일시 오류를 '사라짐'으로 병합하지 않는다"
        );
        assert_eq!(v.list().len(), 2);
    }
}

#[test]
fn a_file_put_back_after_it_was_trashed_comes_back_with_a_rescan_that_started_later() {
    let mut f = fx(3);
    f.v.set_trasher(Arc::new(RemovingTrasher));
    let before = f.v.delete_epoch();
    f.v.execute(Command::Delete);
    f.v.execute(Command::DeleteConfirm);
    assert_eq!(f.v.list().len(), 2);
    // 휴지통에서 되돌림(같은 이름·크기).
    f.dir.write("img01.png", b"x");
    // 삭제 전에 시작한 훑기가 늦게 도착: 되살리지 않는다.
    let out = f.v.on_rescan_folder_started_at(&f.collection(), before);
    assert_eq!((out.report.added, f.v.list().len()), (0, 2));
    // 삭제 뒤에 시작한 훑기는 믿는다.
    let after = f.v.delete_epoch();
    let out = f.v.on_rescan_folder_started_at(&f.collection(), after);
    assert_eq!((out.report.added, f.v.list().len()), (1, 3));
    // 믿은 뒤에는 지운 기록이 없다: 낡은 훑기가 또 와도 되돌린 파일을 다시 지우지 않는다.
    let out = f.v.on_rescan_folder_started_at(&f.collection(), before);
    assert_eq!((out.report.removed, f.v.list().len()), (0, 3));
}

#[derive(Debug)]
struct RemovingTrasher;
impl crate::delete::Trasher for RemovingTrasher {
    fn trash(&self, path: &std::path::Path) -> Result<(), ViewerError> {
        std::fs::remove_file(path).map_err(ViewerError::from)
    }
}

// ---- 읽는 중 상태 ---------------------------------------------------------------------------------------------------

#[test]
fn opening_a_file_marks_the_folder_as_being_read_until_the_scan_ends() {
    let dir = TempDir::new();
    for i in 1..=5 {
        dir.write(&format!("img{i:02}.png"), b"x");
    }
    let mut v = Viewer::new();
    assert_eq!(v.scanning(), None);
    v.execute(Command::Open(dir.path().join("img03.png")));
    assert_eq!(v.scanning(), Some(0));
    let ko = v.status_line(Lang::Ko).unwrap();
    assert!(ko.contains("읽는 중"), "{ko}");
    // 첫 묶음(점진 표시): 그 파일 둘이 목록에 오고 현재는 유지된다.
    let first: Vec<Entry> = (1..=2)
        .map(|i| Entry::file(dir.path().join(format!("img{i:02}.png")), stamp(1, 1)))
        .collect();
    let eff = v.on_scan_progress(dir.path(), false, 2, Some(&first));
    assert!(eff.contains(&Effect::DemandChanged));
    assert_eq!(v.scanning(), Some(2));
    assert_eq!(v.list().len(), 3, "첫 묶음 + 열린 파일");
    assert_eq!(v.display_name().as_deref(), Some("img03.png"));
    // 다른 폴더의 진행은 무시한다.
    v.on_scan_progress(Path::new("/elsewhere"), false, 99, None);
    assert_eq!(v.scanning(), Some(2));
    // 끝.
    let c = FolderCollection::scan(dir.path(), &ScanOptions::default(), &CancelToken::default())
        .unwrap();
    v.on_scan(&c);
    assert_eq!(v.scanning(), None);
    assert_eq!(v.list().len(), 5);
    assert!(!v.status_line(Lang::Ko).unwrap().contains("읽는 중"));
}

#[test]
fn a_failed_scan_clears_the_reading_state_and_tells_why() {
    let dir = TempDir::new();
    dir.write("a.png", b"x");
    let mut v = Viewer::new();
    v.execute(Command::Open(dir.path().join("a.png")));
    assert!(v.scanning().is_some());
    v.on_scan_failed(&ViewerError::new(ErrorKind::PermissionDenied, "x"));
    assert_eq!(v.scanning(), None);
    assert_eq!(
        v.notice(),
        Some(&Notice::ScanFailed(ErrorKind::PermissionDenied))
    );
    // 취소는 조용히(새 스캔이 이어받는다).
    v.execute(Command::Open(dir.path().join("a.png")));
    v.on_scan_failed(&ViewerError::new(ErrorKind::Cancelled, "x"));
    assert!(
        v.scanning().is_some(),
        "취소된 스캔이 새 스캔의 표시를 지우지 않는다"
    );
}

// ---- 웹툰 비현재 장 실패(D-72) --------------------------------------------------------------------------------------

#[test]
fn failed_pages_in_webtoon_mode_are_counted_in_the_status_line() {
    let mut f = fx(5);
    f.v.execute(Command::ToggleWebtoon);
    assert!(f.v.webtoon_active());
    assert_eq!(f.v.webtoon_failed_pages(), 0);
    assert!(!f.v.status_line(Lang::Ko).unwrap().contains("열지 못한"));
    let other = f.id("img02.png");
    f.v.set_viewport(Viewport {
        size: Vec2::new(800.0, 600.0),
        pixels_per_point: 1.0,
    });
    let img = Arc::new(crate::pixels::DecodedImage {
        frames: crate::pixels::Frames::Still(crate::pixels::PixelBuffer {
            format: crate::pixels::PixelFormat::Rgba8,
            width: 2,
            height: 2,
            bytes: vec![0; 16],
        }),
        width: 2,
        height: 2,
        source_width: 2,
        source_height: 2,
        color: Default::default(),
        orientation: Orientation::Normal,
        level: Level::Screen,
    });
    let st = f.v.list().stamp_of(&other).cloned();
    f.v.accept(&other, st, Level::Screen, img);
    f.v.on_failed(&other, ViewerError::new(ErrorKind::Corrupt, "x"));
    assert_eq!(f.v.webtoon_failed_pages(), 1);
    let ko = f.v.status_line(Lang::Ko).unwrap();
    assert!(ko.contains("열지 못한 장 1개"), "{ko}");
    let en = f.v.status_line(Lang::En).unwrap();
    assert!(en.contains("1 page(s) could not be opened"), "{en}");
}

use std::path::{Path, PathBuf};

// ---- 압축 파일 자체의 변경(D-65·D-76 이월) ---------------------------------------------------------------------------------

#[test]
fn a_rewritten_archive_is_merged_like_a_folder_and_reloads_the_current_entry() {
    use crate::archive::testgen::{Z, zip};
    use crate::testutil::png;
    let d = TempDir::new();
    let path = d.write(
        "vol.zip",
        &zip(&[
            Z::new("a.png", &png(2, 2)).stored(),
            Z::new("b.png", &png(3, 3)).stored(),
        ]),
    );
    let open = |p: &Path| {
        crate::archive::ArchiveCollection::open(p, Default::default(), &CancelToken::default())
            .unwrap()
            .into_entries()
    };
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries: open(&path),
        append: false,
    });
    assert_eq!(v.list().len(), 2);
    let gen_before = v.demand(1024).generation;
    // 압축 파일이 다시 쓰여 항목이 하나 더 생기고 시각이 달라졌다.
    d.write(
        "vol.zip",
        &zip(&[
            Z::new("a.png", &png(2, 2)).stored(),
            Z::new("b.png", &png(3, 3)).stored(),
            Z::new("c.png", &png(4, 4)).stored(),
        ]),
    );
    let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.set_modified(SystemTime::now() + Duration::from_secs(60))
        .unwrap();
    drop(f);
    let out = v.on_rescan_entries(open(&path), false);
    assert_eq!(out.report.added, 1);
    assert_eq!(
        out.report.changed.len(),
        2,
        "남은 항목은 압축 파일의 시각이 달라져 모두 바뀐 것으로 본다"
    );
    assert_eq!(v.list().len(), 3);
    assert!(
        v.is_loading() && v.image().is_none(),
        "보던 항목을 새 압축에서 다시 읽는다"
    );
    assert!(v.demand(1024).generation > gen_before);
}
