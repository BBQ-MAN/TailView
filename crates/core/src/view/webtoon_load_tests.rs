//! 웹툰 모드 × `Viewer`(2/2): 가상화·메모리 상한·크기 조회·변경 감지(실제 파일)·애니메이션(#F4)·명령 표·설정·도움말.
//! 도우미는 `webtoon_view_tests.rs`의 것을 쓴다.

use super::webtoon_view_tests::{
    current, demanded, feed, feed_all, feed_image, id, index_of, open_toon, pan_down, pic,
    pic_with, toon,
};
use super::*;
use crate::animation::testgen::{GifFrame, gif};
use crate::cache::Kind;
use crate::collection::Entry;
use crate::decode::{DecodeOptions, decode};
use crate::i18n::Lang;
use crate::service::{Outcome, Priority};
use crate::testutil::TempDir;
use std::time::{Duration, Instant};

// ---- 가상화·메모리 ----

#[test]
fn a_thousand_pages_demand_only_the_visible_pages_and_a_margin() {
    let mut v = toon(1000);
    let first = demanded(&v);
    assert!(
        !first.is_empty() && first.len() <= WEBTOON_MAX_PAGES,
        "{first:?}"
    );
    assert_eq!(first.first(), Some(&(0, Priority::Visible)));
    assert!(first.iter().all(|(i, _)| *i < WEBTOON_MAX_PAGES));
    // 3000 px씩 100번 내려간다(추정 1600 px 장). 요구는 늘 현재 창 안의 장뿐이다.
    for step in 0..100 {
        pan_down(&mut v, 3000.0);
        let items = demanded(&v);
        let cur = current(&v);
        assert!(items.len() <= WEBTOON_MAX_PAGES, "step {step}: {items:?}");
        assert!(
            items
                .iter()
                .any(|(i, p)| *i == cur && *p == Priority::Visible),
            "step {step}"
        );
        let (lo, hi) = (
            cur.saturating_sub(WEBTOON_MAX_PAGES),
            cur + WEBTOON_MAX_PAGES,
        );
        assert!(
            items.iter().all(|(i, _)| (lo..=hi).contains(i)),
            "step {step} cur {cur}: {items:?}"
        );
        assert!(v.layout().len() <= WEBTOON_MAX_PAGES);
    }
    assert!(current(&v) > 100, "충분히 내려왔다: {}", current(&v));
    assert!(
        demanded(&v).iter().all(|(i, _)| *i > 50),
        "벗어난 장은 요구하지 않는다"
    );
}

#[test]
fn visible_pages_are_demanded_first_then_below_then_above() {
    let mut v = toon(1000);
    feed_all(&mut v, 40, 800, 800); // 장당 800 px: 창 1000 px에 2장 걸친다
    for _ in 0..20 {
        v.execute(Command::Next);
    }
    let items = v.demand(2048).items;
    let pri: Vec<Priority> = items.iter().map(|i| i.priority).collect();
    let mut sorted = pri.clone();
    sorted.sort();
    assert_eq!(pri, sorted, "요구는 우선순위 순서로 나열된다");
    assert!(pri.contains(&Priority::Visible) || items.is_empty());
    assert!(items.iter().all(|i| i.level == Level::Screen));
}

#[test]
fn pages_that_scroll_out_are_released_and_memory_stays_inside_the_budget() {
    // 캐시 상한 3 MiB, 장당 100×100 RGBA(40 KB)지만 폭 800에 맞춰 800 px 높이로 배치된다.
    let limit = 3 * 1024 * 1024;
    let budget = MemoryBudget::with_cache_limit(limit);
    let mut v = open_toon(Arc::clone(&budget), 1000, (800.0, 1000.0));
    let page_bytes = 100 * 100 * 4;
    for step in 0..400 {
        // 서비스처럼: 요구에 있고 캐시에 없는 것만 낸다.
        for item in v.demand(2048).items {
            let i = index_of(&item.source);
            feed_image(&mut v, i, pic_with(100, 100, vec![0; page_bytes]));
        }
        assert!(budget.used(Kind::Cache) <= limit, "step {step}");
        assert!(
            v.webtoon_resident() <= WEBTOON_MAX_PAGES,
            "step {step}: {}",
            v.webtoon_resident()
        );
        v.execute(Command::Next);
    }
    assert_eq!(current(&v), 400);
    assert!(v.cache_len() * page_bytes <= limit as usize);
    assert!(v.cache_len() >= 1, "가까운 장은 캐시에 남는다");
    assert!(v.webtoon_resident() >= 1);
}

#[test]
fn a_cache_too_small_for_the_window_rejects_pages_without_overshooting() {
    let limit = 100_000; // 장 두 개 남짓
    let budget = MemoryBudget::with_cache_limit(limit);
    let mut v = open_toon(Arc::clone(&budget), 50, (800.0, 1000.0));
    for _ in 0..10 {
        for item in v.demand(2048).items {
            let i = index_of(&item.source);
            feed_image(&mut v, i, pic_with(100, 100, vec![0; 40_000]));
        }
        assert!(budget.used(Kind::Cache) <= limit);
        v.execute(Command::Next);
    }
}

// ---- 크기 조회 ----

#[test]
fn probe_wanted_lists_unknown_file_pages_nearest_first_and_a_probed_size_replaces_the_estimate() {
    let mut v = toon(50);
    feed(&mut v, 0, 800, 400);
    assert_eq!(
        v.probe_wanted(3).iter().map(index_of).collect::<Vec<_>>(),
        vec![1, 2, 3],
        "아는 0번은 뺀다"
    );
    for _ in 0..3 {
        v.execute(Command::NextTen);
    }
    let want: Vec<usize> = v.probe_wanted(5).iter().map(index_of).collect();
    assert_eq!(
        want,
        vec![30, 31, 29, 32, 28],
        "현재 장에서 가까운 순, 같으면 아래쪽 먼저"
    );
    let before = v.webtoon_scroll().map(|s| s.1);
    v.on_probed(&id(30), 800, 4000);
    assert!(!v.probe_wanted(5).contains(&id(30)));
    assert_ne!(
        v.webtoon_scroll().map(|s| s.1),
        before,
        "전체 높이가 바뀐다"
    );
    // 쓸 수 없는 크기는 무시한다.
    v.on_probed(&id(31), 0, 4000);
    assert!(v.probe_wanted(5).contains(&id(31)));
    // 웹툰이 아니면 조회할 것이 없다.
    v.execute(Command::ToggleWebtoon);
    assert!(v.probe_wanted(5).is_empty());
}

// ---- 변경 감지 ----

fn write_png(dir: &TempDir, name: &str, w: u32, h: u32) -> PathBuf {
    dir.write(name, &crate::testutil::png(w, h))
}

fn stamp_of(path: &std::path::Path) -> FileStamp {
    let meta = std::fs::metadata(path).expect("파일");
    FileStamp {
        len: meta.len(),
        mtime: meta.modified().ok(),
    }
}

#[test]
fn a_changed_visible_file_is_decoded_again_once_per_second_and_nothing_else_is() {
    let dir = TempDir::new();
    let paths: Vec<PathBuf> = (0..4)
        .map(|i| write_png(&dir, &format!("p{i}.png"), 8, 16 + i))
        .collect();
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: paths
            .iter()
            .map(|p| Entry::file(p.clone(), stamp_of(p)))
            .collect(),
        append: false,
    });
    v.execute(Command::ToggleWebtoon);
    for (i, p) in paths.iter().enumerate() {
        let source = SourceId::File { path: p.clone() };
        v.on_outcome(Outcome {
            source,
            level: Level::Screen,
            stamp: Some(stamp_of(p)),
            result: Ok(pic(8, 16)),
            hold: None,
        });
        let _ = i;
    }
    let loaded = |v: &Viewer| v.webtoon_pages().iter().filter(|p| p.loaded).count();
    assert!(loaded(&v) >= 1);
    let t0 = Instant::now();
    assert!(!v.tick_webtoon(t0), "바뀐 것이 없다");
    let gen0 = v.demand(2048).generation;
    // 첫 장을 더 큰 내용으로 덮어쓴다(길이가 달라진다).
    std::fs::write(&paths[0], crate::testutil::png(8, 64)).expect("덮어쓰기");
    assert!(
        !v.tick_webtoon(t0 + Duration::from_millis(500)),
        "1초 주기라 아직 확인하지 않는다"
    );
    assert!(
        v.tick_webtoon(t0 + Duration::from_millis(1100)),
        "1초가 지나 확인: 바뀜"
    );
    let d = v.demand(2048);
    assert!(d.generation > gen0, "새 세대로 다시 디코드시킨다");
    let again: Vec<usize> = d
        .items
        .iter()
        .filter_map(|it| {
            paths
                .iter()
                .position(|p| matches!(&it.source, SourceId::File { path } if path == p))
        })
        .collect();
    assert_eq!(
        again,
        vec![0],
        "바뀐 장만 다시 요구한다(나머지는 캐시에 있다)"
    );
    assert!(
        v.webtoon_pages().first().is_some_and(|p| !p.loaded),
        "옛 그림은 내려놓는다"
    );
    assert!(
        v.list().stamp_of(&SourceId::File {
            path: paths[0].clone()
        }) == Some(&stamp_of(&paths[0]))
    );
    assert!(
        !v.tick_webtoon(t0 + Duration::from_millis(2300)),
        "한 번 반영한 변경은 다시 알리지 않는다"
    );
    // 새 결과가 오면 다시 보인다.
    v.on_outcome(Outcome {
        source: SourceId::File {
            path: paths[0].clone(),
        },
        level: Level::Screen,
        stamp: Some(stamp_of(&paths[0])),
        result: Ok(pic(8, 64)),
        hold: None,
    });
    assert!(v.webtoon_pages().first().is_some_and(|p| p.loaded));
    // 지워진 파일은 조용히 둔다.
    std::fs::remove_file(&paths[1]).expect("삭제");
    assert!(!v.tick_webtoon(t0 + Duration::from_millis(3500)));
}

#[test]
fn change_detection_only_looks_at_visible_pages_and_only_in_webtoon() {
    let dir = TempDir::new();
    let paths: Vec<PathBuf> = (0..40)
        .map(|i| write_png(&dir, &format!("p{i:02}.png"), 8, 16))
        .collect();
    let mut v = Viewer::new();
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Drop {
        entries: paths
            .iter()
            .map(|p| Entry::file(p.clone(), stamp_of(p)))
            .collect(),
        append: false,
    });
    let t0 = Instant::now();
    std::fs::write(&paths[30], crate::testutil::png(8, 80)).expect("덮어쓰기");
    assert!(
        !v.tick_webtoon(t0 + Duration::from_secs(5)),
        "한 장 보기에서는 하지 않는다"
    );
    v.execute(Command::ToggleWebtoon);
    assert!(
        !v.tick_webtoon(t0 + Duration::from_secs(10)),
        "30번은 화면 밖"
    );
    assert!(v.webtoon_check_due(t0 + Duration::from_secs(10)).is_some());
}

// ---- 애니메이션(#F4) ----

const PALETTE: [[u8; 3]; 4] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];

fn anim_image() -> Arc<DecodedImage> {
    let frames: Vec<GifFrame> = (0..4)
        .map(|i| GifFrame {
            delay_cs: 10,
            ..GifFrame::solid(0, 0, 4, 4, i % 4, 1)
        })
        .collect();
    Arc::new(
        decode(
            &gif(4, 4, PALETTE, Some(0), &frames),
            &DecodeOptions::default(),
        )
        .expect("gif"),
    )
}

fn feed_anims(v: &mut Viewer, n: usize) {
    for i in 0..n {
        feed_image(v, i, anim_image());
    }
}

fn playing(v: &Viewer, n: usize) -> Vec<usize> {
    (0..n)
        .filter(|&i| v.animation_frame_of(&id(i)).is_some())
        .collect()
}

#[test]
fn only_the_animations_on_screen_play_and_scrolling_away_stops_them() {
    let mut v = toon(8);
    feed_anims(&mut v, 8); // 4×4 → 폭 800에 맞춰 800 px 정사각형: 1000 px 창에 0·1번
    let now = Instant::now();
    v.tick_animation(now);
    assert_eq!(playing(&v, 8), vec![0, 1], "보이는 두 장만");
    assert!(v.has_animation());
    assert!(v.tick_animation(now + Duration::from_millis(100)));
    for i in [0, 1] {
        assert_eq!(v.animation_frame_of(&id(i)).map(|f| f.0), Some(1));
    }
    // 아래로 내리면 0번은 멈추고 새로 보이는 장이 시작한다.
    pan_down(&mut v, 1700.0);
    v.tick_animation(now + Duration::from_millis(200));
    let p = playing(&v, 8);
    assert!(!p.contains(&0) && !p.contains(&1), "{p:?}");
    assert_eq!(p, vec![2, 3]);
    assert_eq!(
        v.animation_frame_of(&id(2)).map(|f| f.0),
        Some(0),
        "새로 보인 장은 처음부터"
    );
    // 재생·일시정지 명령은 보이는 장 모두에 걸린다.
    v.execute(Command::AnimToggle);
    let t = now + Duration::from_millis(900);
    v.tick_animation(t);
    for i in [2, 3] {
        assert_eq!(
            v.animation_status_of(&id(i)).map(|s| s.playing),
            Some(false)
        );
    }
}

#[test]
fn many_visible_animations_are_capped_and_share_the_ring_budget() {
    // 창 높이 4000 → 800 px 장 다섯 개가 보인다.
    let budget = MemoryBudget::with_cache_limit(512 * 1024 * 1024);
    let mut v = open_toon(Arc::clone(&budget), 10, (800.0, 4000.0));
    feed_anims(&mut v, 10);
    v.tick_animation(Instant::now());
    let p = playing(&v, 10);
    assert_eq!(p.len(), WEBTOON_ANIM_SLOTS, "동시 재생 상한: {p:?}");
    assert_eq!(p, vec![0, 1, 2, 3], "위에서부터");
    assert!(budget.used(Kind::Cache) <= budget.cache_limit() / 4 + 10 * 100_000);
}

#[test]
fn animations_stay_still_when_the_budget_cannot_give_each_slot_a_frame() {
    // 캐시 512 바이트: 슬롯당 몫(512/4/4 = 32 B)이 한 프레임(64 B)보다 작아 모두 정지 화면이다.
    let budget = MemoryBudget::with_cache_limit(512);
    let mut v = open_toon(Arc::clone(&budget), 4, (800.0, 1000.0));
    feed_anims(&mut v, 4);
    v.tick_animation(Instant::now());
    assert!(!v.has_animation(), "프레임을 못 잡으면 정지 화면");
    assert!(budget.used(Kind::Cache) <= 512);
    assert_eq!(
        v.animation_status_of(&id(0)).map(|s| s.playable),
        Some(false)
    );
}

#[test]
fn space_scrolls_in_webtoon_and_p_toggles_playback() {
    use crate::command::{Key, KeyChord, Keymap, Mods};
    let km = Keymap::default_keymap();
    let key = |k| KeyChord {
        key: k,
        mods: Mods::default(),
    };
    let mut v = toon(8);
    feed_anims(&mut v, 8);
    v.tick_animation(Instant::now());
    let resolve = |v: &Viewer, k| km.resolve(v.state().mode, key(k), v).map(|d| d.id.as_str());
    assert_eq!(
        resolve(&v, Key::Space),
        Some("view.page_down"),
        "웹툰에서는 스페이스가 스크롤"
    );
    assert_eq!(resolve(&v, Key::Char('p')), Some("anim.play_pause"));
    v.execute(Command::ToggleWebtoon);
    v.tick_animation(Instant::now());
    assert_eq!(
        resolve(&v, Key::Space),
        Some("anim.toggle"),
        "한 장 보기는 그대로"
    );
}

// ---- 명령 표·설정 ----

#[test]
fn webtoon_commands_have_keys_ids_labels_and_are_not_remote() {
    use crate::command::{Key, KeyChord, Keymap, Mods, RemoteError, find_command, remote_command};
    use crate::i18n::{MsgKey, text};
    let km = Keymap::default_keymap();
    let alt = |key| KeyChord {
        key,
        mods: Mods {
            primary: false,
            shift: false,
            alt: true,
        },
    };
    let table = [
        (
            "view.webtoon",
            KeyChord {
                key: Key::Char('m'),
                mods: Mods::default(),
            },
        ),
        ("view.webtoon_gap_up", alt(Key::Char(']'))),
        ("view.webtoon_gap_down", alt(Key::Char('['))),
        ("view.webtoon_width_up", alt(Key::Right)),
        ("view.webtoon_width_down", alt(Key::Left)),
    ];
    for (id, chord) in table {
        let def = find_command(id).unwrap_or_else(|| panic!("{id} 없음"));
        assert_eq!(def.keys, &[chord], "{id}");
        assert!(!def.remote_allowed, "{id}");
        assert_eq!(
            remote_command(id, None),
            Err(RemoteError::NotAllowed),
            "{id}"
        );
        assert_eq!((def.build)().id().as_str(), id);
        for mode in [ViewMode::Single, ViewMode::Spread, ViewMode::Webtoon] {
            assert_eq!(
                km.bound(mode, chord).len(),
                1,
                "{id}: 다른 명령과 키가 겹치지 않는다"
            );
            assert_eq!(km.lookup(mode, chord), Some(def.id), "{id}");
        }
    }
    for key in [
        MsgKey::CmdWebtoon,
        MsgKey::CmdWebtoonGapUp,
        MsgKey::CmdWebtoonWidthDown,
    ] {
        assert!(!text(Lang::Ko, key).is_empty() && !text(Lang::En, key).is_empty());
        assert_ne!(text(Lang::Ko, key), text(Lang::En, key));
    }
    // 간격·폭 명령은 웹툰에서만 켜진다. 모드 토글은 늘 켜져 있다.
    let off = Viewer::new();
    let on = toon(2);
    let enabled = |v: &Viewer, id: &str| find_command(id).is_some_and(|d| (d.enabled)(v));
    for id in [
        "view.webtoon_gap_up",
        "view.webtoon_gap_down",
        "view.webtoon_width_up",
        "view.webtoon_width_down",
    ] {
        assert!(!enabled(&off, id) && enabled(&on, id), "{id}");
    }
    assert!(enabled(&off, "view.webtoon") && enabled(&on, "view.webtoon"));
}

#[test]
fn the_webtoon_options_survive_the_settings_text_and_bad_values_are_clamped() {
    use crate::settings::Settings;
    let mut s = Settings::default();
    s.view = ViewOptions {
        webtoon: true,
        webtoon_gap: 64,
        webtoon_width: 150,
        ..s.view
    };
    let back = Settings::parse(&s.to_text());
    assert!(back.view.webtoon);
    assert_eq!((back.view.webtoon_gap, back.view.webtoon_width), (64, 150));
    let base = "version = 1\n";
    let parsed = |extra: &str| Settings::parse(&format!("{base}{extra}")).view;
    let big = parsed("webtoon_gap = 99999\nwebtoon_width = 99999\n");
    assert_eq!(
        (big.webtoon_gap, big.webtoon_width),
        (WEBTOON_GAP_MAX, WEBTOON_WIDTH_RANGE.1)
    );
    let small = parsed("webtoon_width = 1\n");
    assert_eq!(small.webtoon_width, WEBTOON_WIDTH_RANGE.0);
    let junk = parsed("webtoon = maybe\nwebtoon_gap = -3\nwebtoon_width = abc\n");
    assert_eq!(
        (junk.webtoon, junk.webtoon_gap, junk.webtoon_width),
        (false, 0, 100),
        "잘못된 값은 항목별로 기본값"
    );
    // 저장한 옵션으로 시작하면 웹툰 모드다.
    let mut v = Viewer::new();
    v.set_options(back.view);
    assert_eq!(v.state().mode, ViewMode::Webtoon);
}

#[test]
fn the_help_table_lists_the_webtoon_commands_with_their_keys_in_both_languages() {
    use crate::help::help_rows;
    for lang in [Lang::Ko, Lang::En] {
        let rows = help_rows(lang, "Cmd");
        let keys_of = |id: &str| {
            rows.iter()
                .find(|r| r.id.as_str() == id)
                .map(|r| r.keys.clone())
        };
        assert_eq!(keys_of("view.webtoon"), Some(vec!["M".to_owned()]));
        assert_eq!(
            keys_of("view.webtoon_gap_up"),
            Some(vec!["Alt+]".to_owned()])
        );
        assert_eq!(
            keys_of("view.webtoon_width_down"),
            Some(vec!["Alt+←".to_owned()])
        );
        assert_eq!(keys_of("webtoon.page_down"), Some(vec!["PgDn".to_owned()]));
        assert_eq!(keys_of("anim.play_pause"), Some(vec!["P".to_owned()]));
    }
}

#[test]
fn opening_a_file_scans_its_folder_and_the_strip_starts_at_that_file_and_follows_sorting() {
    use crate::cancel::CancelToken;
    use crate::collection::{FolderCollection, ScanOptions, SortKey};
    let d = TempDir::new();
    for i in 1..=6 {
        d.write(&format!("img{i}.png"), &crate::testutil::png(8, 16));
    }
    let mut v = Viewer::new();
    v.set_options(ViewOptions {
        webtoon: true,
        ..ViewOptions::default()
    });
    v.set_viewport(Viewport {
        size: Vec2::new(800.0, 1000.0),
        pixels_per_point: 1.0,
    });
    v.execute(Command::Open(d.path().join("img3.png")));
    let c = FolderCollection::scan(d.path(), &ScanOptions::default(), &CancelToken::default())
        .expect("스캔");
    v.on_scan(&c);
    assert_eq!(v.list().position(), Some((3, 6)));
    assert_eq!(
        v.webtoon_pages().first().map(|p| (p.index, p.rect.min.y)),
        Some((2, 0.0)),
        "열린 파일이 화면 맨 위"
    );
    assert_eq!(v.webtoon_scroll().map(|s| s.0), Some(2.0 * 1600.0));
    // 이름 역순으로 바꿔도 같은 파일이 맨 위에 남는다.
    v.execute(Command::ToggleSortOrder);
    assert_eq!(v.display_name().as_deref(), Some("img3.png"));
    assert_eq!(
        v.webtoon_pages().first().map(|p| p.index),
        v.list().current_index()
    );
    v.execute(Command::SortBy(SortKey::Date));
    assert_eq!(v.display_name().as_deref(), Some("img3.png"));
}
