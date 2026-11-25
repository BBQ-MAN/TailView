//! 압축 안 이미지를 보는 `Viewer` 시험: 프리페치 창·합계 상한, 이름 부호 바꾸기.

use super::*;
use crate::archive::PREFETCH_MAX_BYTES;
use crate::collection::{Entry, FolderCollection};
use crate::service::Priority;
use crate::source::FileStamp;

fn entry(i: u32, len: u64) -> Entry {
    Entry {
        id: SourceId::ArchiveEntry {
            archive: PathBuf::from("/books/b.cbz"),
            index: i,
            raw_name: format!("p{i:03}.png").into_bytes(),
            inner: None,
        },
        display_name: format!("p{i:03}.png"),
        stamp: FileStamp { len, mtime: None },
    }
}

/// 항목 `n`개(크기 `len`)의 압축 목록을 놓고 `at`번째를 보는 뷰어.
fn viewer(n: u32, len: u64, at: u32) -> Viewer {
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries: (0..n).map(|i| entry(i, len)).collect(),
        append: false,
    });
    for _ in 0..at {
        v.execute(Command::Next);
    }
    v
}

fn demanded(v: &Viewer) -> Vec<(u32, Priority)> {
    v.demand(4096)
        .items
        .iter()
        .filter_map(|i| match &i.source {
            SourceId::ArchiveEntry { index, .. } => Some((*index, i.priority)),
            _ => None,
        })
        .collect()
}

#[test]
fn archive_prefetch_covers_plus_minus_two_in_priority_order() {
    let v = viewer(20, 1024 * 1024, 10);
    assert_eq!(
        demanded(&v),
        [
            (10, Priority::Visible),
            (11, Priority::Next),
            (9, Priority::Prev),
            (12, Priority::Other),
            (8, Priority::Other)
        ]
    );
}

#[test]
fn archive_prefetch_stops_at_256_mib_of_declared_size() {
    // 100 MiB씩: 앞(100)+뒤(100)까지만, 셋째(300 MiB)부터는 넘는다.
    let v = viewer(20, 100 * 1024 * 1024, 10);
    assert_eq!(
        demanded(&v),
        [
            (10, Priority::Visible),
            (11, Priority::Next),
            (9, Priority::Prev)
        ]
    );
    // 현재 항목 자체는 합계에 넣지 않는다: 상한보다 큰 이웃은 건너뛰지만 현재는 항상 요구한다.
    let v = viewer(5, PREFETCH_MAX_BYTES + 1, 2);
    assert_eq!(demanded(&v), [(2, Priority::Visible)]);
    // 정확히 상한이면 들어간다.
    let v = viewer(5, PREFETCH_MAX_BYTES / 2, 2);
    assert_eq!(demanded(&v).len(), 3);
}

#[test]
fn plain_files_keep_the_old_window_without_the_two_back_slot() {
    let dir = crate::testutil::TempDir::new();
    for i in 0..8 {
        dir.write(&format!("p{i}.png"), b"x");
    }
    let mut v = Viewer::new();
    v.execute(Command::Open(dir.path().join("p4.png")));
    let c = FolderCollection::scan(
        dir.path(),
        &Default::default(),
        &crate::CancelToken::default(),
    )
    .unwrap();
    v.on_scan(&c);
    assert_eq!(v.demand(4096).items.len(), 4);
}

#[test]
fn cycling_the_name_encoding_relabels_the_list_keeps_the_current_entry_and_notices() {
    use crate::archive::NameEncoding;
    let cp949 = |s: &str| encoding_rs::EUC_KR.encode(s).0.into_owned();
    let mk = |i: u32, name: &str| {
        let raw = cp949(name);
        Entry {
            id: SourceId::ArchiveEntry {
                archive: PathBuf::from("/books/k.zip"),
                index: i,
                raw_name: raw,
                inner: None,
            },
            display_name: name.to_owned(),
            stamp: FileStamp {
                len: 10,
                mtime: None,
            },
        }
    };
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries: vec![mk(0, "가.png"), mk(1, "나.png"), mk(2, "다.png")],
        append: false,
    });
    v.execute(Command::Next);
    let current = v.source().cloned();
    assert_eq!(v.display_name().as_deref(), Some("나.png"));
    assert_eq!(v.options().name_encoding, NameEncoding::Auto);
    let eff = v.execute(Command::CycleNameEncoding);
    assert!(eff.contains(&Effect::DemandChanged));
    assert_eq!(v.options().name_encoding, NameEncoding::Cp949);
    assert_eq!(
        v.notice(),
        Some(&crate::notice::Notice::NameEncoding(NameEncoding::Cp949))
    );
    // 같은 항목이 계속 현재이고(식별자 그대로), 표시 이름은 그 부호로 읽은 것.
    assert_eq!(v.source().cloned(), current);
    assert_eq!(v.display_name().as_deref(), Some("나.png"));
    // 다음 부호(Shift_JIS)로 가면 이름이 달라진다: 그래도 현재 항목은 그대로.
    v.execute(Command::CycleNameEncoding);
    assert_eq!(v.options().name_encoding, NameEncoding::ShiftJis);
    assert_ne!(v.display_name().as_deref(), Some("나.png"));
    assert_eq!(v.source().cloned(), current);
    // 여섯 번 더 돌면 처음(자동)으로 온다.
    for _ in 0..4 {
        v.execute(Command::CycleNameEncoding);
    }
    assert_eq!(v.options().name_encoding, NameEncoding::Auto);
}

#[test]
fn the_name_encoding_command_is_only_enabled_inside_archives_and_never_remote() {
    use crate::command::find_command;
    let def = find_command("list.name_encoding").unwrap();
    assert!(!def.remote_allowed);
    assert!(!(def.enabled)(&Viewer::new()));
    assert!((def.enabled)(&viewer(3, 10, 0)));
    // 파일 목록에서는 눌러도 아무 일도 없다.
    let mut v = Viewer::new();
    assert!(v.execute(Command::CycleNameEncoding).is_empty());
}
