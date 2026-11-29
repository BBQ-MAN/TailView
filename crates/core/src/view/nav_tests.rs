//! 폴더 탐색·프리페치 요구·삭제·놓기·전체 화면 시험(Viewer 수준). 시간·스레드 없이 결정적이다.

use super::*;
use crate::cache::Kind;
use crate::cancel::CancelToken;
use crate::collection::{Entry, FolderCollection, ScanOptions, Sort, SortKey, entries_from_paths};
use crate::delete::Trasher;
use crate::i18n::Lang;
use crate::pixels::{ColorInfo, Frames, PixelBuffer, PixelFormat};
use crate::service::Priority;
use crate::testutil::TempDir;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
struct MockTrasher {
    calls: Mutex<Vec<PathBuf>>,
    fail: Option<ErrorKind>,
}

impl Trasher for MockTrasher {
    fn trash(&self, path: &Path) -> Result<(), ViewerError> {
        self.calls.lock().unwrap().push(path.to_path_buf());
        match self.fail {
            Some(kind) => Err(ViewerError::new(kind, "mock")),
            // 진짜 휴지통처럼 원래 자리에서 사라진다.
            None => std::fs::remove_file(path).map_err(ViewerError::from),
        }
    }
}

struct Fx {
    dir: TempDir,
    v: Viewer,
    trash: Arc<MockTrasher>,
}

/// `names`를 (이름 순서대로 1, 2, 3… 바이트 크기로) 만들고 `open`을 연 뒤 폴더를 스캔해 목록을 채운다.
fn fx_with(names: &[&str], open: &str, trash: MockTrasher) -> Fx {
    let dir = TempDir::new();
    for (i, n) in names.iter().enumerate() {
        dir.write(n, &vec![b'x'; i + 1]);
    }
    let trash = Arc::new(trash);
    let mut v = Viewer::new();
    v.set_trasher(trash.clone());
    v.execute(Command::Open(dir.path().join(open)));
    let mut fx = Fx { dir, v, trash };
    fx.scan(false);
    fx
}

fn fx(names: &[&str], open: &str) -> Fx {
    fx_with(names, open, MockTrasher::default())
}

fn numbered(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("img{i}.png")).collect()
}

impl Fx {
    fn scan(&mut self, recursive: bool) -> Vec<Effect> {
        let opts = ScanOptions {
            recursive,
            ..ScanOptions::default()
        };
        let c = FolderCollection::scan(self.dir.path(), &opts, &CancelToken::default()).unwrap();
        self.v.on_scan(&c)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
    fn id(&self, name: &str) -> SourceId {
        SourceId::File {
            path: self.path(name),
        }
    }
    fn cur(&self) -> String {
        self.v.display_name().unwrap_or_default()
    }
    fn run(&mut self, c: Command) -> Vec<Effect> {
        self.v.execute(c)
    }
    fn calls(&self) -> Vec<PathBuf> {
        self.trash.calls.lock().unwrap().clone()
    }
    /// 목록에 있는 `name`의 디코드 결과(`bytes`바이트)를 서비스가 낸 것처럼 먹인다.
    fn decoded(&mut self, name: &str, bytes: usize) -> Arc<DecodedImage> {
        let image = pic(bytes);
        let stamp = self
            .v
            .list()
            .entries()
            .iter()
            .find(|e| e.id == self.id(name))
            .map(|e| e.stamp.clone());
        self.v.on_outcome(Outcome {
            source: self.id(name),
            level: Level::Screen,
            stamp,
            result: Ok(Arc::clone(&image)),
            hold: None,
        });
        image
    }
}

fn pic(bytes: usize) -> Arc<DecodedImage> {
    Arc::new(DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: 10,
            height: 10,
            bytes: vec![0; bytes],
        }),
        width: 10,
        height: 10,
        source_width: 10,
        source_height: 10,
        color: ColorInfo::default(),
        orientation: Orientation::Normal,
        level: Level::Screen,
    })
}

fn demanded(v: &Viewer) -> Vec<(String, Priority)> {
    v.demand(4096)
        .items
        .iter()
        .map(|i| {
            assert_eq!(i.level, Level::Screen);
            let SourceId::File { path } = &i.source else {
                panic!("파일 소스가 아님")
            };
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                i.priority,
            )
        })
        .collect()
}

fn names(v: &Viewer) -> Vec<String> {
    v.list()
        .entries()
        .iter()
        .map(|e| e.display_name.clone())
        .collect()
}

// ---- P2: 파일 인자를 먼저 디코드하고 목록은 뒤에서 ----

#[test]
fn opening_a_file_demands_it_first_and_lists_the_folder_afterwards() {
    let d = TempDir::new();
    for n in ["img1.png", "img2.png", "img3.png", "img4.png"] {
        d.write(n, b"x");
    }
    let mut v = Viewer::new();
    let eff = v.execute(Command::Open(d.path().join("img2.png")));
    assert_eq!(
        eff,
        vec![
            Effect::DemandChanged, // 디코드 요구가 먼저(UI가 순서대로 처리한다)
            Effect::ScanFolder {
                dir: d.path().to_path_buf(),
                recursive: false
            }
        ]
    );
    assert_eq!(
        demanded(&v),
        vec![("img2.png".into(), Priority::Visible)],
        "목록 없이 현재 파일 하나만"
    );
    assert!(!v.has_next() && !v.has_prev());
    let c =
        FolderCollection::scan(d.path(), &ScanOptions::default(), &CancelToken::default()).unwrap();
    assert_eq!(v.on_scan(&c), vec![Effect::DemandChanged]);
    assert_eq!(v.list().position(), Some((2, 4)), "현재 위치만 맞춘다");
    assert_eq!(
        v.source(),
        Some(&SourceId::File {
            path: d.path().join("img2.png")
        })
    );
}

#[test]
fn a_scan_for_another_folder_or_after_closing_is_ignored() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    let other = TempDir::new();
    other.write("z.png", b"x");
    let c = FolderCollection::scan(
        other.path(),
        &ScanOptions::default(),
        &CancelToken::default(),
    )
    .unwrap();
    assert!(f.v.on_scan(&c).is_empty());
    assert_eq!(names(&f.v), ["a.png", "b.png"]);
    // 재귀 여부가 다른 낡은 결과도 무시한다.
    f.run(Command::Open(f.path("b.png")));
    let eff = f.scan(true);
    assert!(eff.is_empty(), "요청한 것은 재귀가 아니었다");
    f.run(Command::Close);
    assert!(f.scan(false).is_empty() && f.v.list().is_empty());
}

#[test]
fn a_current_file_that_is_not_an_image_by_extension_is_still_in_the_list() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.dir.write("odd.dat", b"x");
    f.run(Command::Open(f.path("odd.dat")));
    f.scan(false);
    assert_eq!(names(&f.v), ["a.png", "b.png", "odd.dat"]);
    assert_eq!(f.cur(), "odd.dat");
}

#[test]
fn opening_a_file_that_is_already_in_the_list_only_moves_the_position() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "a.png");
    let eff = f.run(Command::Open(f.path("c.png")));
    assert_eq!(
        eff,
        vec![Effect::DemandChanged],
        "같은 폴더라 다시 스캔하지 않는다"
    );
    assert_eq!(f.v.list().position(), Some((3, 3)));
}

// ---- 탐색 명령 ----

#[test]
fn next_prev_first_last_and_ten_move_through_the_folder() {
    let all = numbered(12);
    let refs: Vec<&str> = all.iter().map(String::as_str).collect();
    let mut f = fx(&refs, "img1.png");
    assert_eq!(f.run(Command::Next), vec![Effect::DemandChanged]);
    assert_eq!(f.cur(), "img2.png");
    assert_eq!(f.run(Command::NextTen), vec![Effect::DemandChanged]);
    assert_eq!(f.cur(), "img12.png", "10장 뒤가 없으면 끝에서 멈춘다");
    assert!(f.run(Command::Next).is_empty(), "순환하지 않는다");
    assert_eq!(f.cur(), "img12.png");
    f.run(Command::PrevTen);
    assert_eq!(f.cur(), "img2.png");
    f.run(Command::Prev);
    assert!(f.run(Command::Prev).is_empty() && f.run(Command::PrevTen).is_empty());
    assert_eq!(f.cur(), "img1.png");
    f.run(Command::Last);
    assert_eq!(f.cur(), "img12.png");
    f.run(Command::First);
    assert_eq!(f.cur(), "img1.png");
    assert_eq!(f.v.list().position(), Some((1, 12)));
}

#[test]
fn every_move_resets_the_view_and_the_error_and_shows_the_new_source() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "a.png");
    f.v.set_viewport(Viewport {
        size: Vec2::new(800.0, 600.0),
        pixels_per_point: 1.0,
    });
    f.decoded("a.png", 100);
    f.run(Command::RotateCw);
    f.run(Command::Next);
    assert_eq!(f.v.state(), &ViewState::default());
    assert_eq!(f.v.source(), Some(&f.id("b.png")));
    assert!(f.v.image().is_none() && f.v.is_loading() && f.v.error().is_none());
}

#[test]
fn navigation_availability_follows_the_position_and_an_empty_list_has_none() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    assert!(f.v.has_next() && f.v.has_prev());
    f.run(Command::Last);
    assert!(!f.v.has_next() && f.v.has_prev());
    f.run(Command::First);
    assert!(f.v.has_next() && !f.v.has_prev());
    let mut empty = Viewer::new();
    assert!(!empty.has_next() && !empty.has_prev());
    for c in [
        Command::Next,
        Command::Prev,
        Command::First,
        Command::Last,
        Command::NextTen,
        Command::PrevTen,
    ] {
        assert!(empty.execute(c).is_empty());
    }
    assert!(
        empty.source().is_none()
            && empty.display_name().is_none()
            && empty.list().position().is_none()
    );
}

#[test]
fn a_one_file_folder_cannot_move() {
    let mut f = fx(&["only.png"], "only.png");
    assert!(!f.v.has_next() && !f.v.has_prev());
    assert!(f.run(Command::Next).is_empty() && f.run(Command::Last).is_empty());
    assert_eq!(f.v.list().position(), Some((1, 1)));
}

// ---- 정렬 ----

#[test]
fn changing_the_sort_keeps_the_current_file_and_changes_the_neighbours() {
    // 크기는 만든 순서대로 1, 2, 3바이트: a=1, b=2, c=3.
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    assert_eq!(
        f.run(Command::SortBy(SortKey::Size)),
        vec![Effect::DemandChanged]
    );
    assert_eq!(
        (names(&f.v), f.cur()),
        (
            vec!["a.png".into(), "b.png".into(), "c.png".into()],
            "b.png".into()
        )
    );
    f.run(Command::ToggleSortOrder);
    assert_eq!(
        (names(&f.v), f.cur()),
        (
            vec!["c.png".into(), "b.png".into(), "a.png".into()],
            "b.png".into()
        )
    );
    assert_eq!(
        f.v.list().sort(),
        Sort {
            key: SortKey::Size,
            descending: true
        }
    );
    f.run(Command::Next);
    assert_eq!(f.cur(), "a.png");
    f.run(Command::SortBy(SortKey::Name));
    assert_eq!(f.cur(), "a.png");
    assert_eq!(f.v.source(), Some(&f.id("a.png")));
    // 정렬은 다른 파일을 열어도 유지된다.
    f.dir.write("z.png", b"x");
    f.run(Command::Open(f.path("z.png")));
    assert_eq!(
        f.v.list().sort(),
        Sort {
            key: SortKey::Name,
            descending: true
        }
    );
}

// ---- 하위 폴더 ----

#[test]
fn the_subfolder_option_rescans_with_the_flag_and_keeps_the_current_file() {
    let mut f = fx(&["a.png", "b.png"], "b.png");
    let sub = f.dir.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(sub.join("s.png"), b"x").unwrap();
    assert!(!f.v.includes_subfolders() && f.v.has_folder());
    let eff = f.run(Command::ToggleSubfolders);
    assert_eq!(
        eff,
        vec![Effect::ScanFolder {
            dir: f.dir.path().to_path_buf(),
            recursive: true
        }]
    );
    assert!(f.v.includes_subfolders());
    assert_eq!(f.scan(true), vec![Effect::DemandChanged]);
    assert_eq!(names(&f.v), ["a.png", "b.png", "s.png"]);
    assert_eq!(f.cur(), "b.png");
    // 끄면 다시 폴더 바로 아래만.
    f.run(Command::ToggleSubfolders);
    f.scan(false);
    assert_eq!(names(&f.v), ["a.png", "b.png"]);
}

#[test]
fn a_truncated_scan_leaves_a_notice() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "a.png");
    let low = ScanOptions {
        max_entries: 2,
        ..ScanOptions::default()
    };
    let c = FolderCollection::scan(f.dir.path(), &low, &CancelToken::default()).unwrap();
    f.v.on_scan(&c);
    assert_eq!(f.v.notice(), Some(&Notice::ListTruncated));
    assert!(
        f.v.notice()
            .unwrap()
            .message(crate::Lang::Ko)
            .contains("일부")
    );
    f.run(Command::DismissError);
    assert!(f.v.notice().is_none());
}

// ---- 놓기(드롭) ----

#[test]
fn a_plain_drop_replaces_the_list_and_opens_the_first_file() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    let other = TempDir::new();
    let paths = [other.write("z2.png", b"xx"), other.write("z10.png", b"x")];
    let entries = entries_from_paths(&paths);
    let eff = f.run(Command::Drop {
        entries,
        append: false,
    });
    assert_eq!(eff, vec![Effect::DemandChanged]);
    assert_eq!(names(&f.v), ["z2.png", "z10.png"]);
    assert_eq!(f.cur(), "z2.png");
    assert_eq!(
        f.v.source(),
        Some(&SourceId::File {
            path: other.path().join("z2.png")
        })
    );
    assert!(
        !f.v.has_folder(),
        "묶음은 폴더가 아니라서 하위 폴더 옵션이 없다"
    );
    assert!(f.run(Command::ToggleSubfolders).is_empty());
    assert!(
        f.run(Command::Drop {
            entries: vec![],
            append: false
        })
        .is_empty(),
        "빈 놓기는 그대로"
    );
    assert_eq!(names(&f.v).len(), 2);
}

#[test]
fn a_shift_drop_adds_to_the_list_without_duplicates_keeping_sort_and_position() {
    let mut f = fx(&["a.png", "c.png"], "c.png");
    let other = TempDir::new();
    let b = other.write("b.png", b"x");
    let dup = f.path("a.png");
    let entries = entries_from_paths(&[b, dup, other.path().join("b.png")]);
    let eff = f.run(Command::Drop {
        entries,
        append: true,
    });
    assert_eq!(eff, vec![Effect::DemandChanged]);
    assert_eq!(
        names(&f.v),
        ["a.png", "b.png", "c.png"],
        "중복 없이 정렬 유지"
    );
    assert_eq!(f.cur(), "c.png", "보던 파일은 그대로");
    assert_eq!(f.v.source(), Some(&f.id("c.png")));
    f.run(Command::Prev);
    assert_eq!(f.cur(), "b.png", "더한 파일로도 갈 수 있다");
}

#[test]
fn dropping_more_than_the_list_limit_keeps_the_limit_and_raises_the_notice() {
    use crate::collection::MAX_LIST_ENTRIES;
    let fake = |n: usize| -> Vec<Entry> {
        (0..n)
            .map(|i| {
                Entry::file(
                    PathBuf::from(format!("/d/{i}.png")),
                    FileStamp {
                        len: 1,
                        mtime: None,
                    },
                )
            })
            .collect()
    };
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries: fake(MAX_LIST_ENTRIES + 1),
        append: false,
    });
    assert_eq!(v.list().len(), MAX_LIST_ENTRIES);
    assert_eq!(v.notice(), Some(&Notice::ListTruncated));
    // 가득 찬 목록에 Shift+놓기로 더 얹어도 상한을 넘지 않고 알린다.
    v.execute(Command::DismissError);
    v.execute(Command::Drop {
        entries: vec![Entry::file(
            PathBuf::from("/e/extra.png"),
            FileStamp {
                len: 1,
                mtime: None,
            },
        )],
        append: true,
    });
    assert_eq!(v.list().len(), MAX_LIST_ENTRIES);
    assert_eq!(v.notice(), Some(&Notice::ListTruncated));
    // 상한 안의 놓기에는 알림이 없다.
    let mut small = Viewer::new();
    small.execute(Command::Drop {
        entries: fake(3),
        append: false,
    });
    assert!(small.notice().is_none());
}

#[test]
fn a_shift_drop_before_the_folder_list_arrived_still_keeps_the_open_file() {
    let d = TempDir::new();
    let a = d.write("a.png", b"x");
    let other = TempDir::new();
    let b = other.write("b.png", b"x");
    let mut v = Viewer::new();
    v.execute(Command::Open(a));
    v.execute(Command::Drop {
        entries: entries_from_paths(&[b]),
        append: true,
    });
    assert_eq!(names(&v), ["a.png", "b.png"]);
    assert_eq!(v.display_name().as_deref(), Some("a.png"));
    // 이제 낡은 폴더 스캔 결과가 와도 묶음을 덮어쓰지 않는다.
    let c =
        FolderCollection::scan(d.path(), &ScanOptions::default(), &CancelToken::default()).unwrap();
    assert!(v.on_scan(&c).is_empty());
    assert_eq!(names(&v).len(), 2);
}

// ---- 프리페치 요구와 캐시 ----

#[test]
fn the_demand_is_current_then_next_then_previous_then_the_one_after() {
    let all = numbered(6);
    let refs: Vec<&str> = all.iter().map(String::as_str).collect();
    let f = fx(&refs, "img3.png");
    assert_eq!(
        demanded(&f.v),
        vec![
            ("img3.png".into(), Priority::Visible),
            ("img4.png".into(), Priority::Next),
            ("img2.png".into(), Priority::Prev),
            ("img5.png".into(), Priority::Other),
        ]
    );
    // 처음·끝에서는 없는 이웃을 건너뛴다.
    let f = fx(&refs, "img1.png");
    assert_eq!(
        demanded(&f.v)
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        ["img1.png", "img2.png", "img3.png"]
    );
    let f = fx(&refs, "img6.png");
    assert_eq!(
        demanded(&f.v)
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        ["img6.png", "img5.png"]
    );
}

#[test]
fn what_is_already_shown_or_cached_is_not_demanded_again() {
    let mut f = fx(&["a.png", "b.png", "c.png", "d.png"], "b.png");
    f.decoded("b.png", 100);
    f.decoded("c.png", 100);
    assert_eq!(
        demanded(&f.v),
        vec![
            ("a.png".into(), Priority::Prev),
            ("d.png".into(), Priority::Other)
        ]
    );
    f.decoded("a.png", 100);
    f.decoded("d.png", 100);
    assert!(f.v.demand(4096).items.is_empty());
}

#[test]
fn moving_to_a_cached_neighbour_shows_it_at_once_and_a_miss_waits_for_the_decode() {
    let mut f = fx(&["a.png", "b.png", "c.png", "d.png"], "b.png");
    let b = f.decoded("b.png", 100);
    let c = f.decoded("c.png", 100);
    assert!(Arc::ptr_eq(f.v.image().unwrap(), &b));
    f.run(Command::Next);
    assert!(
        Arc::ptr_eq(f.v.image().unwrap(), &c),
        "프리페치 적중: 디코드 없이 바로"
    );
    assert!(!f.v.is_loading());
    assert_eq!(
        demanded(&f.v),
        vec![("d.png".into(), Priority::Next)],
        "b는 캐시에 있어 다시 요구하지 않는다"
    );
    f.run(Command::Next); // d: 캐시에 없다
    assert!(f.v.image().is_none() && f.v.is_loading());
    assert_eq!(
        demanded(&f.v).first(),
        Some(&("d.png".into(), Priority::Visible))
    );
    f.decoded("d.png", 100);
    assert!(!f.v.is_loading() && f.v.image().is_some());
    f.run(Command::Prev);
    assert!(
        Arc::ptr_eq(f.v.image().unwrap(), &c),
        "지나온 것도 캐시에 남아 있다"
    );
}

#[test]
fn a_neighbour_that_the_cache_refused_is_decoded_again_when_visited() {
    // 캐시 150바이트: 현재(100)만 들어가고 이웃(100)은 거절된다. 서비스는 이웃을 끝난 것으로 알고 있어서
    // 그대로 가면 영원히 "여는 중"이 되므로, 방문할 때 새 세대로 다시 시킨다.
    let dir = TempDir::new();
    for n in ["a.png", "b.png"] {
        dir.write(n, b"x");
    }
    let mut v = Viewer::with_budget(MemoryBudget::new(150, 1000));
    v.execute(Command::Open(dir.path().join("a.png")));
    let c = FolderCollection::scan(dir.path(), &ScanOptions::default(), &CancelToken::default())
        .unwrap();
    v.on_scan(&c);
    let mut f = Fx {
        dir,
        v,
        trash: Arc::new(MockTrasher::default()),
    };
    f.decoded("a.png", 100);
    f.decoded("b.png", 100);
    assert_eq!(f.v.cache_len(), 1, "이웃은 거절됨");
    let before = f.v.demand(4096).generation;
    f.run(Command::Next);
    assert!(f.v.is_loading());
    assert_ne!(
        f.v.demand(4096).generation,
        before,
        "새 세대로 다시 디코드시킨다"
    );
    assert_eq!(
        demanded(&f.v).first(),
        Some(&("b.png".into(), Priority::Visible))
    );
    // 한 번 갱신했으니 같은 세대로 계속 간다(반복 갱신 없음).
    let gen_now = f.v.demand(4096).generation;
    f.run(Command::Prev);
    f.run(Command::Next);
    assert_eq!(
        f.v.demand(4096).generation,
        gen_now,
        "다시 거절된 것이 없으니 올리지 않는다"
    );
}

#[test]
fn a_neighbour_that_failed_is_retried_when_visited_and_shows_its_error_again() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.decoded("a.png", 100);
    f.v.on_failed(&f.id("b.png"), ViewerError::new(ErrorKind::Corrupt, "x"));
    assert!(f.v.error().is_none(), "이웃의 실패는 화면에 올리지 않는다");
    let before = f.v.demand(4096).generation;
    f.run(Command::Next);
    assert_ne!(f.v.demand(4096).generation, before);
    f.v.on_failed(&f.id("b.png"), ViewerError::new(ErrorKind::Corrupt, "x"));
    assert_eq!(f.v.error().map(|e| e.kind), Some(ErrorKind::Corrupt));
    // 취소는 실패로 치지 않는다.
    let mut g = fx(&["a.png", "b.png"], "a.png");
    g.v.on_failed(&g.id("b.png"), ViewerError::new(ErrorKind::Cancelled, ""));
    let before = g.v.demand(4096).generation;
    g.run(Command::Next);
    assert_eq!(g.v.demand(4096).generation, before);
}

#[test]
fn cached_decodes_follow_the_file_stamp_so_a_changed_file_is_decoded_again() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.decoded("a.png", 100);
    f.decoded("b.png", 100);
    // 디코드 때 읽은 지문이 목록의 것과 다르면(그 사이 바뀜) 목록 지문을 새것으로 고친다.
    let fresh = FileStamp {
        len: 77,
        mtime: None,
    };
    f.v.on_outcome(Outcome {
        source: f.id("b.png"),
        level: Level::Screen,
        stamp: Some(fresh.clone()),
        result: Ok(pic(50)),
        hold: None,
    });
    assert_eq!(
        f.v.list()
            .entries()
            .iter()
            .find(|e| e.id == f.id("b.png"))
            .map(|e| e.stamp.clone()),
        Some(fresh)
    );
    f.run(Command::Next);
    assert_eq!(
        f.v.image().map(|i| i.byte_size()),
        Some(50),
        "새 지문의 결과를 쓴다"
    );
}

#[test]
fn over_the_byte_limit_the_cache_drops_what_is_farthest_from_the_position_and_keeps_current_and_next()
 {
    let dir = TempDir::new();
    let all = numbered(8);
    for n in &all {
        dir.write(n, b"x");
    }
    // 300바이트: 100바이트짜리 셋만 든다.
    let mut v = Viewer::with_budget(MemoryBudget::new(300, 1000));
    v.execute(Command::Open(dir.path().join("img4.png")));
    let c = FolderCollection::scan(dir.path(), &ScanOptions::default(), &CancelToken::default())
        .unwrap();
    v.on_scan(&c);
    let mut f = Fx {
        dir,
        v,
        trash: Arc::new(MockTrasher::default()),
    };
    let cached = |f: &Fx, n: usize| {
        let e =
            f.v.list()
                .entries()
                .iter()
                .find(|e| e.id == f.id(&format!("img{n}.png")))
                .unwrap();
        f.v.cache.contains(&Viewer::key_of(e))
    };
    for n in ["img4.png", "img5.png", "img3.png"] {
        f.decoded(n, 100);
    }
    assert_eq!(f.v.cache_len(), 3);
    f.run(Command::Next); // 이제 img5가 현재, img3은 두 장 뒤쪽
    f.decoded("img6.png", 100); // 새 다음 이웃이 들어오려면 가장 먼 img3이 나간다
    assert!(
        cached(&f, 4) && cached(&f, 5) && cached(&f, 6),
        "현재·다음·이전은 남는다"
    );
    assert!(!cached(&f, 3), "가장 먼 것이 나갔다");
    assert_eq!(f.v.cache_len(), 3);
    // 뒤쪽 먼 항목은 가까운 것을 밀어내지 못하고 거절된다(요구에는 남아 방문 때 다시 디코드).
    f.decoded("img8.png", 100);
    assert!(!cached(&f, 8) && cached(&f, 5) && cached(&f, 6));
}

#[test]
fn when_memory_runs_short_the_previous_neighbour_goes_before_the_next_one() {
    let dir = TempDir::new();
    for n in numbered(6) {
        dir.write(&n, b"x");
    }
    let mut v = Viewer::with_budget(MemoryBudget::new(300, 1000));
    v.execute(Command::Open(dir.path().join("img4.png")));
    let c = FolderCollection::scan(dir.path(), &ScanOptions::default(), &CancelToken::default())
        .unwrap();
    v.on_scan(&c);
    let mut f = Fx {
        dir,
        v,
        trash: Arc::new(MockTrasher::default()),
    };
    // 다음(img5)을 가장 먼저 넣어 거리가 같게 취급되면(동률은 오래된 것부터) 다음이 먼저 나가도록 한다.
    for n in ["img5.png", "img3.png", "img4.png"] {
        f.decoded(n, 100);
    }
    let cached = |f: &Fx, n: usize| {
        let e =
            f.v.list()
                .entries()
                .iter()
                .find(|e| e.id == f.id(&format!("img{n}.png")))
                .unwrap();
        f.v.cache.contains(&Viewer::key_of(e))
    };
    assert_eq!(f.v.cache_len(), 3);
    let lease = f.v.reserve_gpu(100).unwrap();
    assert!(
        cached(&f, 4) && cached(&f, 5) && !cached(&f, 3),
        "앞쪽(다음)이 이전보다 가깝다: 이전이 먼저 나간다"
    );
    drop(lease);
}

#[test]
fn gpu_bytes_go_through_the_viewer_into_the_shared_budget() {
    let budget = MemoryBudget::new(1000, 1000);
    let mut v = Viewer::with_budget(Arc::clone(&budget));
    let lease = v.reserve_gpu(300).unwrap();
    assert_eq!(budget.used(Kind::Gpu), 300);
    drop(lease);
    assert_eq!(budget.used(Kind::Gpu), 0);
    assert_eq!(
        v.reserve_gpu(2000).unwrap_err().kind,
        ErrorKind::OutOfMemory
    );
}

// ---- 삭제 ----

#[test]
fn delete_asks_first_and_cancel_deletes_nothing() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    assert!(f.v.can_delete() && f.v.pending_delete().is_none());
    assert!(f.run(Command::Delete).is_empty());
    let pending = f.v.pending_delete().cloned().unwrap();
    assert_eq!(
        (pending.target.path.clone(), pending.target.len),
        (f.path("b.png"), 2)
    );
    assert!(pending.target.mtime.is_some());
    assert!(f.run(Command::DeleteCancel).is_empty());
    assert!(f.v.pending_delete().is_none() && f.calls().is_empty());
    assert!(f.path("b.png").exists());
    assert_eq!(f.cur(), "b.png");
    // 확인할 것이 없는데 확인 명령이 와도 아무 일 없다.
    assert!(f.run(Command::DeleteConfirm).is_empty() && f.calls().is_empty());
}

#[test]
fn confirming_trashes_exactly_the_confirmed_path_and_moves_to_the_next_file() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    let stamp = crate::source::stat_stamp(&f.id("b.png")).unwrap();
    f.run(Command::Delete);
    let eff = f.run(Command::DeleteConfirm);
    // 지운 사진의 디스크 썸네일도 남기지 않는다(M-5): 지운 파일의 지문으로 지울 것을 알린다.
    assert_eq!(
        eff,
        vec![
            Effect::DemandChanged,
            Effect::ForgetThumb {
                id: f.id("b.png"),
                stamp
            },
            // M8: 목록이 바뀌었다는 신호(길이·양끝이 같아도 파생 상태를 버린다, M6 H-1).
            Effect::ListChanged
        ]
    );
    assert_eq!(f.calls(), vec![f.path("b.png")]);
    assert_eq!(names(&f.v), ["a.png", "c.png"]);
    assert_eq!(f.cur(), "c.png", "삭제 뒤 다음 항목");
    assert!(f.v.pending_delete().is_none() && f.v.notice().is_none());
    assert_eq!(f.v.source(), Some(&f.id("c.png")));
    assert!(f.v.is_loading());
}

#[test]
fn a_scan_that_lands_late_does_not_bring_a_just_deleted_file_back() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    // 삭제 전에 읽기 시작해 삭제 뒤에 도착하는 스캔 결과(b가 아직 들어 있다).
    let stale = FolderCollection::scan(
        f.dir.path(),
        &ScanOptions::default(),
        &CancelToken::default(),
    )
    .unwrap();
    f.run(Command::Delete);
    f.run(Command::DeleteConfirm);
    assert_eq!(names(&f.v), ["a.png", "c.png"]);
    f.v.on_scan(&stale);
    assert_eq!(
        names(&f.v),
        ["a.png", "c.png"],
        "삭제한 파일이 되살아나지 않는다"
    );
    assert_eq!(f.cur(), "c.png");
    // 삭제 뒤 새로 시작한 스캔은 믿는다(휴지통에서 되돌린 파일이 다시 보인다).
    std::fs::write(f.path("b.png"), b"back").unwrap();
    f.run(Command::ToggleSubfolders);
    f.scan(true);
    assert_eq!(names(&f.v), ["a.png", "b.png", "c.png"]);
}

#[test]
fn deleting_the_last_file_moves_to_the_previous_and_the_only_file_empties_the_view() {
    let mut f = fx(&["a.png", "b.png"], "b.png");
    f.run(Command::Delete);
    f.run(Command::DeleteConfirm);
    assert_eq!(f.cur(), "a.png", "다음이 없으면 이전");
    f.run(Command::Delete);
    let eff = f.run(Command::DeleteConfirm);
    assert!(matches!(
        eff.as_slice(),
        [
            Effect::DemandChanged,
            Effect::ForgetThumb { .. },
            Effect::ListChanged
        ]
    ));
    assert!(f.v.source().is_none() && f.v.list().is_empty() && f.v.image().is_none());
    assert!(!f.v.has_next() && !f.v.has_prev() && !f.v.can_delete());
    assert!(f.v.demand(4096).items.is_empty());
    assert_eq!(f.calls().len(), 2);
}

#[test]
fn a_file_that_changed_since_the_dialog_is_not_deleted() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.run(Command::Delete);
    f.dir.write("a.png", b"someone wrote something else"); // 크기가 달라짐
    f.run(Command::DeleteConfirm);
    assert!(f.calls().is_empty(), "휴지통을 부르지 않는다");
    assert!(f.path("a.png").exists());
    assert_eq!(f.v.notice(), Some(&Notice::DeleteChanged));
    assert!(f.v.pending_delete().is_none());
    assert_eq!(f.cur(), "a.png");
    // 크기는 같고 mtime만 다른 경우도 취소.
    f.run(Command::DismissError);
    f.run(Command::Delete);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(f.path("a.png"))
        .unwrap();
    file.set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(5))
        .unwrap();
    drop(file);
    f.run(Command::DeleteConfirm);
    assert!(f.calls().is_empty() && f.v.notice() == Some(&Notice::DeleteChanged));
    // 사라졌거나 링크로 바뀐 경우도.
    f.run(Command::DismissError);
    f.run(Command::Delete);
    std::fs::remove_file(f.path("a.png")).unwrap();
    f.run(Command::DeleteConfirm);
    assert!(f.calls().is_empty() && f.v.notice() == Some(&Notice::DeleteChanged));
}

#[test]
fn a_failed_trash_call_reports_the_error_and_never_falls_back_to_permanent_deletion() {
    let mut f = fx_with(
        &["a.png", "b.png"],
        "a.png",
        MockTrasher {
            fail: Some(ErrorKind::PermissionDenied),
            ..MockTrasher::default()
        },
    );
    f.run(Command::Delete);
    let eff = f.run(Command::DeleteConfirm);
    assert!(eff.is_empty());
    assert_eq!(f.calls(), vec![f.path("a.png")], "한 번만 시도");
    assert!(f.path("a.png").exists(), "파일은 그대로");
    assert_eq!(
        f.v.notice(),
        Some(&Notice::DeleteFailed(ErrorKind::PermissionDenied))
    );
    assert!(
        f.v.notice()
            .unwrap()
            .message(crate::Lang::Ko)
            .starts_with("삭제하지 못함")
    );
    assert_eq!(
        (names(&f.v).len(), f.cur()),
        (2, "a.png".to_owned()),
        "목록·현재 위치도 그대로"
    );
}

#[test]
fn delete_needs_a_trasher_a_regular_file_and_asks_nothing_otherwise() {
    let d = TempDir::new();
    let p = d.write("a.png", b"x");
    let mut v = Viewer::new(); // 휴지통 구현이 없다
    v.execute(Command::Open(p.clone()));
    assert!(!v.can_delete());
    v.execute(Command::Delete);
    assert!(v.pending_delete().is_none());
    v.set_trasher(Arc::new(MockTrasher::default()));
    assert!(v.can_delete());
    // 사라진 파일은 확인창 없이 오류 알림.
    std::fs::remove_file(&p).unwrap();
    v.execute(Command::Delete);
    assert!(v.pending_delete().is_none());
    assert_eq!(v.notice(), Some(&Notice::DeleteFailed(ErrorKind::NotFound)));
    let mut none = Viewer::new();
    none.set_trasher(Arc::new(MockTrasher::default()));
    assert!(!none.can_delete() && none.execute(Command::Delete).is_empty());
}

#[test]
fn while_the_confirm_dialog_is_open_other_commands_are_ignored_and_other_opens_cancel_it() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.run(Command::Delete);
    assert!(f.run(Command::Next).is_empty() && f.run(Command::Delete).is_empty());
    assert!(f.run(Command::ToggleFullscreen).is_empty());
    assert_eq!(f.cur(), "a.png");
    assert!(f.v.pending_delete().is_some());
    f.run(Command::Open(f.path("b.png")));
    assert!(f.v.pending_delete().is_none() && f.calls().is_empty());
    f.run(Command::Delete);
    f.run(Command::Close);
    assert!(f.v.pending_delete().is_none());
    f.run(Command::Delete);
    assert_eq!(
        f.run(Command::Quit),
        vec![Effect::Quit],
        "끝내기는 막지 않는다"
    );
}

// ---- 전체 화면·파일 위치·새 창 ----

#[test]
fn fullscreen_toggles_through_an_effect_and_hides_the_cursor_after_idle_time() {
    let mut f = fx(&["a.png"], "a.png");
    let t0 = Instant::now();
    assert!(!f.v.fullscreen().is_active());
    assert!(!f.v.update_cursor(t0, false));
    assert_eq!(
        f.run(Command::ToggleFullscreen),
        vec![Effect::SetFullscreen(true)]
    );
    assert!(f.v.fullscreen().is_active());
    assert!(!f.v.update_cursor(t0, false));
    assert!(
        f.v.update_cursor(t0 + Duration::from_secs(3), false),
        "움직임 없이 지나면 숨김"
    );
    assert!(
        !f.v.update_cursor(t0 + Duration::from_secs(4), true),
        "움직이면 보임"
    );
    assert_eq!(
        f.v.time_until_cursor_hide(t0 + Duration::from_secs(4)),
        Some(crate::fullscreen::CURSOR_HIDE_AFTER)
    );
    assert_eq!(
        f.run(Command::ExitFullscreen),
        vec![Effect::SetFullscreen(false)]
    );
    assert!(
        f.run(Command::ExitFullscreen).is_empty(),
        "이미 아니면 아무 일 없다"
    );
    assert_eq!(
        f.run(Command::ToggleFullscreen),
        vec![Effect::SetFullscreen(true)]
    );
    assert_eq!(
        f.run(Command::ToggleFullscreen),
        vec![Effect::SetFullscreen(false)]
    );
}

#[test]
fn reveal_and_new_window_effects_carry_the_current_file_path() {
    let mut f = fx(&["a.png", "-b.png"], "-b.png");
    assert_eq!(
        f.run(Command::Reveal),
        vec![Effect::Reveal(f.path("-b.png"))]
    );
    let eff = f.run(Command::NewWindow);
    assert_eq!(
        eff,
        vec![Effect::NewWindow(crate::launch::new_window_args(
            &f.path("-b.png")
        ))]
    );
    let mut empty = Viewer::new();
    assert!(
        empty.execute(Command::Reveal).is_empty() && empty.execute(Command::NewWindow).is_empty()
    );
}

#[test]
fn closing_clears_the_list_the_cache_and_the_dialog() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.decoded("a.png", 100);
    f.run(Command::Close);
    assert!(f.v.list().is_empty() && f.v.source().is_none() && f.v.cache_len() == 0);
    assert!(!f.v.has_folder() && f.v.display_name().is_none());
}

#[test]
fn pannable_only_when_the_image_is_larger_than_the_window_on_that_axis() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.v.set_viewport(Viewport {
        size: Vec2::new(800.0, 600.0),
        pixels_per_point: 1.0,
    });
    let wide = Arc::new(DecodedImage {
        source_width: 2000,
        source_height: 400,
        width: 2000,
        height: 400,
        ..(*pic(0)).clone()
    });
    f.v.on_decoded(&f.id("a.png"), Arc::clone(&wide));
    assert!(!f.v.pannable_x() && !f.v.pannable_y(), "창에 맞춘 상태");
    f.run(Command::Actual);
    assert!(f.v.pannable_x() && !f.v.pannable_y(), "가로로만 넘침");
    f.run(Command::Fit);
    assert!(!f.v.pannable_x());
    assert!(!Viewer::new().pannable_x());
}

#[test]
fn status_line_names_the_file_its_position_and_the_sort_in_both_languages() {
    let mut f = fx(&["a.png", "사진 10.png", "b.png"], "사진 10.png");
    assert_eq!(
        f.v.status_line(Lang::Ko).unwrap(),
        "사진 10.png   3 / 3   이름 오름차순"
    );
    assert_eq!(
        f.v.status_line(Lang::En).unwrap(),
        "사진 10.png   3 / 3   Name ascending"
    );
    f.run(Command::SortBy(SortKey::Size));
    f.run(Command::ToggleSortOrder);
    let s = f.v.status_line(Lang::Ko).unwrap();
    assert!(
        s.starts_with("사진 10.png") && s.ends_with("크기 내림차순"),
        "{s}"
    );
    f.run(Command::SortBy(SortKey::Date));
    assert!(f.v.status_line(Lang::Ko).unwrap().contains("날짜 내림차순"));
}

#[test]
fn status_line_is_absent_without_a_file_and_has_only_the_name_before_the_scan_lands() {
    assert_eq!(Viewer::new().status_line(Lang::Ko), None);
    let d = TempDir::new();
    let p = d.write("a.png", b"x");
    let mut v = Viewer::new();
    v.execute(Command::Open(p));
    let s = v.status_line(Lang::Ko).unwrap();
    assert!(
        s.starts_with("a.png") && !s.contains('/') && !s.contains('{'),
        "{s}"
    );
}

#[test]
fn the_ui_can_raise_a_notice_and_escape_dismisses_it() {
    let mut f = fx(&["a.png"], "a.png");
    f.v.set_notice(Notice::LaunchFailed(ErrorKind::Io));
    assert_eq!(f.v.notice(), Some(&Notice::LaunchFailed(ErrorKind::Io)));
    f.run(Command::DismissError);
    assert_eq!(f.v.notice(), None);
}
