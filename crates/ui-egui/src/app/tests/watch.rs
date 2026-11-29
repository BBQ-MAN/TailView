//! M6b 헤드리스 시험: 폴더 감시 → 다시 훑기 → 증분 병합 → 썸네일·메인 보기 갱신, 느린 폴더 점진 표시, 감시 끄기.

use super::*;
use std::sync::Arc;
use tailview_core::{Command, Notice, WatchConfig};

/// 조사 주기를 줄인 앱(디바운스는 코어가 300 ms 아래로 못 내린다).
fn watched(tag: &str, n: u32) -> (Dir, Harness) {
    let dir = Dir::new(&format!("watch-{tag}"));
    for i in 1..=n {
        dir.png(&format!("w{i:02}.png"), 30, 20);
    }
    let ctx = egui::Context::default();
    let mut app = ViewerApp::new(
        &ctx,
        Lang::Ko,
        4096,
        Args {
            open: Some(dir.0.join("w01.png")),
            ..Args::default()
        },
        Instant::now(),
    );
    app.watch_config = WatchConfig {
        poll: Duration::from_millis(40),
        ..WatchConfig::default()
    };
    app.rescan_min_gap = Duration::ZERO;
    let mut h = Harness::from_app(ctx, app);
    h.until("목록", |h| {
        h.app.viewer().scanning().is_none() && h.app.viewer().list().len() == n as usize
    });
    (dir, h)
}

#[test]
fn a_new_file_appears_in_the_list_and_a_notice_says_so() {
    let (d, mut h) = watched("add", 3);
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    // 조사 한 번이 처음 서명을 기억한 뒤에 만든다.
    std::thread::sleep(Duration::from_millis(150));
    d.png("w02b.png", 30, 20);
    h.until("새 파일 반영", |h| h.app.viewer().list().len() == 4);
    assert_eq!(
        h.app.viewer().list().entries()[2].display_name,
        "w02b.png",
        "정렬 위치에 들어간다"
    );
    assert_eq!(
        h.app.viewer().display_name().as_deref(),
        Some("w01.png"),
        "보던 파일은 그대로"
    );
    assert!(matches!(
        h.app.viewer().notice(),
        Some(Notice::FolderUpdated {
            added: 1,
            removed: 0
        })
    ));
}

#[test]
fn deleting_the_current_file_moves_to_a_neighbour_and_says_so() {
    let (d, mut h) = watched("del", 3);
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    std::thread::sleep(Duration::from_millis(150));
    std::fs::remove_file(d.0.join("w01.png")).unwrap();
    h.until("이웃으로", |h| {
        h.app.viewer().display_name().as_deref() == Some("w02.png")
    });
    assert_eq!(h.app.viewer().list().len(), 2);
    assert_eq!(
        h.app.viewer().notice().copied(),
        Some(Notice::CurrentFileRemoved)
    );
    h.until("그림", |h| h.app.viewer().image().is_some());
}

#[test]
fn a_replaced_file_is_reloaded_and_its_thumbnail_is_made_again() {
    let (d, mut h) = watched("change", 3);
    h.app.run(Command::ToggleThumbs);
    h.until("썸네일", |h| {
        let s = h.app.thumbs.shown;
        s.open && s.ready == 3
    });
    assert_eq!(h.app.thumbs.service().unwrap().stats().decoded, 3);
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    // 같은 이름·다른 내용(길이가 다르다). 이름·개수가 같아 감시가 못 보는 경우는 30초 강제 훑기 몫이라 새 파일도 함께 만든다.
    std::thread::sleep(Duration::from_millis(150));
    let big = {
        let p = d.png("tmp.png", 90, 60);
        let b = std::fs::read(&p).unwrap();
        std::fs::remove_file(p).unwrap();
        b
    };
    std::fs::write(d.0.join("w02.png"), big).unwrap();
    d.png("w09.png", 30, 20);
    h.until("다시 훑기", |h| h.app.viewer().list().len() == 4);
    // 처음 3장 + 새 파일 1장 + 바뀐 w02 다시 = 5번 만들었다(바뀐 칸을 낡은 그림으로 두지 않는다).
    h.until("바뀐 칸 다시", |h| {
        let s = h.app.thumbs.shown;
        s.ready == 4 && h.app.thumbs.service().unwrap().stats().decoded == 5
    });
}

#[test]
fn turning_the_watcher_off_stops_updates_and_on_again_resumes() {
    let (d, mut h) = watched("off", 2);
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    h.app.run(Command::ToggleWatch);
    h.frame();
    assert!(h.app.watch.target.is_none(), "끄면 감시자가 없다");
    d.png("w05.png", 30, 20);
    for _ in 0..30 {
        h.frame();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(h.app.viewer().list().len(), 2);
    h.app.run(Command::ToggleWatch);
    h.until("다시 켬", |h| h.app.watch.target.is_some());
}

#[test]
fn a_rescan_that_finds_nothing_new_stays_quiet() {
    let (_d, mut h) = watched("quiet", 3);
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    h.app.run(Command::DismissError);
    for _ in 0..40 {
        h.frame();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(h.app.viewer().notice().is_none());
    assert_eq!(h.app.viewer().list().len(), 3);
}

#[test]
fn a_slow_folder_shows_the_first_files_while_it_is_still_being_read() {
    let d = Dir::new("watch-slow");
    for i in 1..=420 {
        d.png(&format!("s{i:03}.png"), 4, 4);
    }
    let ctx = egui::Context::default();
    let mut app = ViewerApp::new(
        &ctx,
        Lang::Ko,
        4096,
        Args {
            open: Some(d.0.join("s001.png")),
            ..Args::default()
        },
        Instant::now(),
    );
    // 항목마다 3 ms: 읽기 전체 약 1.3 s.
    app.scan_hook = Some(Arc::new(|_| std::thread::sleep(Duration::from_millis(3))));
    let mut h = Harness::from_app(ctx, app);
    let mut worst = Duration::ZERO;
    let mut saw_partial = false;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let t = Instant::now();
        h.frame();
        worst = worst.max(t.elapsed());
        let v = h.app.viewer();
        if v.scanning().is_some() && v.list().len() >= 200 {
            saw_partial = true;
        }
        if v.scanning().is_none() && v.list().len() == 420 {
            break;
        }
        assert!(Instant::now() < deadline, "끝나지 않음: {}", v.list().len());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(saw_partial, "읽는 도중 첫 묶음 목록이 보였다");
    assert!(
        worst < Duration::from_millis(150),
        "UI 스레드가 막힘: {worst:?}"
    );
}

#[test]
fn rescans_keep_a_minimum_gap_so_a_busy_folder_cannot_keep_the_disk_busy() {
    let (d, mut h) = watched("gap", 3);
    h.app.rescan_min_gap = Duration::from_millis(700);
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    std::thread::sleep(Duration::from_millis(150));
    d.png("g1.png", 30, 20);
    h.until("첫 훑기", |h| h.app.viewer().list().len() == 4);
    let first = h.app.watch.last_start.expect("훑기를 시작했다");
    d.png("g2.png", 30, 20);
    h.until("두 번째 훑기", |h| h.app.viewer().list().len() == 5);
    let second = h.app.watch.last_start.expect("훑기를 시작했다");
    assert!(
        second.duration_since(first) >= Duration::from_millis(700),
        "간격 {:?}",
        second.duration_since(first)
    );
}

#[test]
fn the_gap_grows_with_how_long_the_last_scan_took() {
    let (d, mut h) = watched("slowgap", 4);
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    // 훑기가 느려지게 한다(항목마다 15 ms → 약 60 ms 이상).
    h.app.scan_hook = Some(Arc::new(|_| std::thread::sleep(Duration::from_millis(15))));
    std::thread::sleep(Duration::from_millis(150));
    d.png("s1.png", 30, 20);
    h.until("첫 훑기", |h| h.app.viewer().list().len() == 5);
    h.until("끝남", |h| h.app.rescan.is_none());
    let took = h.app.watch.last_took;
    assert!(took >= Duration::from_millis(60), "{took:?}");
    let first = h.app.watch.last_start.expect("훑기를 시작했다");
    d.png("s2.png", 30, 20);
    h.until("두 번째 훑기", |h| h.app.viewer().list().len() == 6);
    let second = h.app.watch.last_start.expect("훑기를 시작했다");
    assert!(
        second.duration_since(first) >= took.saturating_mul(10),
        "간격 {:?} < 10 × {took:?}",
        second.duration_since(first)
    );
}

#[test]
fn closing_or_opening_something_else_cancels_a_pending_sibling_search() {
    let (d, mut h) = watched("sib", 2);
    let other = Dir::new("watch-sib-other");
    other.png("o.png", 8, 8);
    for cmd in [
        Command::Close,
        Command::Open(other.0.join("o.png")),
        Command::Drop {
            entries: Vec::new(),
            append: false,
        },
    ] {
        h.app.run(Command::Open(d.0.join("w01.png")));
        h.app.run(Command::NextFolder);
        assert!(h.app.sibling.is_some(), "찾는 중이다");
        h.app.run(cmd);
        assert!(h.app.sibling.is_none(), "낡은 형제 찾기는 취소된다");
    }
}

#[test]
fn renaming_a_visible_file_makes_the_new_cell_ready_instead_of_loading_forever() {
    let (d, mut h) = watched("rename", 4);
    h.app.run(Command::ToggleThumbs);
    h.until("썸네일", |h| {
        let s = h.app.thumbs.shown;
        s.open && s.ready == 4
    });
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    std::thread::sleep(Duration::from_millis(150));
    // 같은 길이의 목록에서 가운데 파일 하나만 이름이 바뀐다(처음·끝 칸·개수가 그대로다).
    std::fs::rename(d.0.join("w02.png"), d.0.join("w02b.png")).unwrap();
    h.until("목록 반영", |h| {
        h.app
            .viewer()
            .list()
            .entries()
            .iter()
            .any(|e| e.display_name == "w02b.png")
    });
    assert_eq!(h.app.viewer().list().len(), 4);
    h.until("새 칸이 준비됨", |h| {
        let s = h.app.thumbs.shown;
        s.ready == 4 && s.loading == 0
    });
}

#[test]
fn a_rescan_that_cannot_start_says_so_and_is_tried_again() {
    let (d, mut h) = watched("nospawn", 3);
    h.until("감시 시작", |h| h.app.watch.target.is_some());
    std::thread::sleep(Duration::from_millis(150));
    h.app.watch.fail_spawn = true;
    d.png("n1.png", 30, 20);
    h.until("실패 알림", |h| {
        matches!(h.app.viewer().notice(), Some(Notice::ScanFailed(_)))
    });
    assert!(h.app.watch.again_pending(), "다시 시도할 표시가 남는다");
    assert_eq!(h.app.viewer().list().len(), 3);
    h.app.watch.fail_spawn = false;
    h.until("다시 시도해 반영", |h| {
        h.app.viewer().list().len() == 4
    });
}
