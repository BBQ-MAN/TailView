//! 파일 관리(M8) `Viewer` 시험: 이름 바꾸기·완전 삭제·보관함·묶기·북마크·편집기·클립보드. 시간·스레드 없이 결정적이다
//! (계획은 시험이 직접 실행하고 결과를 `on_fileop_done`으로 돌려준다).

use super::fileops::CONFIRM_ARM_FRAMES;
use super::*;
use crate::bookmark::Bookmark;
use crate::cancel::CancelToken;
use crate::collection::{Entry, FolderCollection, ScanOptions};
use crate::command::Keymap;
use crate::editor::{EditTarget, EditorEntry};
use crate::fileops::{FileSettings, Plan as FilePlan, Report};
use crate::pixels::{ColorInfo, Frames, PixelBuffer, PixelFormat};
use crate::testutil::TempDir;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Default)]
struct Mock {
    calls: Mutex<Vec<PathBuf>>,
    fail: Option<ErrorKind>,
}

impl Trasher for Mock {
    fn trash(&self, path: &Path) -> Result<(), ViewerError> {
        self.calls.lock().unwrap().push(path.to_path_buf());
        match self.fail {
            Some(kind) => Err(ViewerError::new(kind, "mock")),
            None => std::fs::remove_file(path).map_err(ViewerError::from),
        }
    }
}

impl Fx {
    /// 확인 창이 충분히 그려졌다고 한다(UI가 프레임마다 하는 일).
    fn arm(&mut self) {
        for _ in 0..CONFIRM_ARM_FRAMES {
            self.v.note_confirm_drawn();
        }
    }
}

struct Fx {
    dir: TempDir,
    v: Viewer,
    trash: Arc<Mock>,
}

fn fx_with(names: &[&str], open: &str, trash: Mock) -> Fx {
    let dir = TempDir::new();
    for (i, n) in names.iter().enumerate() {
        dir.write(n, &vec![b'x'; i + 1]);
    }
    let trash = Arc::new(trash);
    let mut v = Viewer::new();
    v.set_trasher(trash.clone());
    v.execute(Command::Open(dir.path().join(open)));
    let mut f = Fx { dir, v, trash };
    f.scan();
    f
}

fn fx(names: &[&str], open: &str) -> Fx {
    fx_with(names, open, Mock::default())
}

impl Fx {
    fn scan(&mut self) -> Vec<Effect> {
        let c = FolderCollection::scan(
            self.dir.path(),
            &ScanOptions::default(),
            &CancelToken::default(),
        )
        .unwrap();
        self.v.on_scan(&c)
    }
    fn path(&self, n: &str) -> PathBuf {
        self.dir.path().join(n)
    }
    fn id(&self, n: &str) -> SourceId {
        SourceId::File { path: self.path(n) }
    }
    fn cur(&self) -> String {
        self.v.display_name().unwrap_or_default()
    }
    fn names(&self) -> Vec<String> {
        self.v
            .list()
            .entries()
            .iter()
            .map(|e| e.display_name.clone())
            .collect()
    }
    fn run(&mut self, c: Command) -> Vec<Effect> {
        self.v.execute(c)
    }
    /// 효과에서 `RunFileOp`을 찾아 실행하고 결과를 돌려준다(없으면 `None`).
    fn finish(&mut self, effects: &[Effect]) -> Option<(Report, Vec<Effect>)> {
        let (id, plan) = effects.iter().find_map(|e| match e {
            Effect::RunFileOp { id, plan } => Some((*id, plan.clone())),
            _ => None,
        })?;
        let report = plan.run(&CancelToken::default(), &mut |_| {});
        let out = self.v.on_fileop_done(id, &report);
        Some((report, out))
    }
}

fn open_names(d: &TempDir, names: &[&str]) {
    for n in names {
        d.write(n, b"x");
    }
}

fn rgba(w: u32, h: u32) -> Arc<DecodedImage> {
    let mut bytes = Vec::new();
    for y in 0..h {
        for x in 0..w {
            bytes.extend_from_slice(&[x as u8, y as u8, 7, 255]);
        }
    }
    Arc::new(DecodedImage {
        frames: Frames::Still(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: w,
            height: h,
            bytes,
        }),
        width: w,
        height: h,
        source_width: w,
        source_height: h,
        color: ColorInfo::default(),
        orientation: Orientation::Normal,
        level: Level::Screen,
    })
}

fn show(f: &mut Fx, name: &str, w: u32, h: u32, vp: (f32, f32)) {
    f.v.set_viewport(Viewport {
        size: Vec2::new(vp.0, vp.1),
        pixels_per_point: 1.0,
    });
    f.v.on_decoded(&f.id(name), rgba(w, h));
}

// ---- 이름 바꾸기 ----

#[test]
fn rename_opens_a_dialog_with_the_name_and_the_stem_selected_and_blocks_other_commands() {
    let mut f = fx(&["a.png", "b.tar.png", "c.png"], "b.tar.png");
    assert!(f.run(Command::Rename).is_empty());
    let d = f.v.rename_dialog().unwrap();
    assert_eq!((d.original.as_str(), d.stem_end), ("b.tar.png", 5));
    f.run(Command::Next);
    assert_eq!(
        f.cur(),
        "b.tar.png",
        "입력창이 떠 있는 동안 다른 명령은 받지 않는다"
    );
    f.run(Command::RenameCancel);
    assert!(f.v.rename_dialog().is_none());
    f.run(Command::Next);
    assert_eq!(f.cur(), "c.png");
}

#[test]
fn applying_a_name_builds_a_rename_plan_and_the_result_updates_the_list_and_current_file() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    let rev = f.v.list_revision();
    f.run(Command::Rename);
    let eff = f.run(Command::RenameApply("z".into()));
    let Some(Effect::RunFileOp { plan, .. }) = eff.first() else {
        panic!("{eff:?}")
    };
    assert_eq!(
        plan.steps()[0].to().unwrap(),
        f.path("z.png"),
        "확장자는 그대로 둔다"
    );
    assert!(f.v.rename_dialog().is_none() && f.v.fileop_running());
    let stamp = crate::source::stat_stamp(&f.id("b.png")).unwrap();
    let (report, out) = f.finish(&eff).unwrap();
    assert_eq!(report.done.len(), 1);
    assert_eq!(f.names(), ["a.png", "c.png", "z.png"], "정렬이 다시 되고");
    assert_eq!(f.cur(), "z.png", "현재 파일이 따라간다");
    assert_eq!(f.v.source(), Some(&f.id("z.png")));
    assert!(out.contains(&Effect::ForgetThumb {
        id: f.id("b.png"),
        stamp
    }));
    assert!(out.contains(&Effect::ListChanged) && out.contains(&Effect::DemandChanged));
    assert!(f.v.list_revision() > rev);
    assert!(!f.v.fileop_running());
    assert_eq!(
        f.v.notice(),
        Some(&Notice::FileOpDone {
            op: crate::fileops::OpKind::Rename,
            count: 1
        })
    );
    assert!(!f.path("b.png").exists() && f.path("z.png").exists());
}

#[test]
fn a_rename_of_another_listed_file_keeps_the_current_file_and_a_same_length_list_still_signals_a_change()
 {
    // 이름만 바뀌어 목록 길이·양끝이 그대로여도 변경 신호가 나가야 한다(M6 H-1).
    let mut f = fx(&["a.png", "b.png", "c.png"], "a.png");
    let before: Vec<_> = f.names();
    let plan = FilePlan::rename(&f.path("b.png"), "bb.png").unwrap();
    f.v.execute(Command::Rename); // 현재(a)의 입력창을 열었다 닫는다
    f.v.execute(Command::RenameCancel);
    // 다른 파일의 이름 바꾸기 결과를 직접 먹인다(예: 다른 창이 바꾼 것이 아니라 같은 작업 경로).
    let id = 99;
    f.v.fm_test_rename_job(id, f.path("b.png"));
    let report = plan.run(&CancelToken::default(), &mut |_| {});
    let rev = f.v.list_revision();
    let out = f.v.on_fileop_done(id, &report);
    assert_eq!(before.len(), f.names().len());
    assert_eq!(f.names(), ["a.png", "bb.png", "c.png"]);
    assert_eq!(f.cur(), "a.png");
    assert!(out.contains(&Effect::ListChanged) && f.v.list_revision() > rev);
}

#[test]
fn a_bad_name_keeps_the_dialog_open_with_the_reason_and_changes_nothing_on_disk() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.run(Command::Rename);
    for (typed, want) in [
        (
            "x/y",
            RenameError::Name(crate::fileops::NameProblem::Separator),
        ),
        ("", RenameError::Name(crate::fileops::NameProblem::Empty)),
        (
            "con",
            RenameError::Name(crate::fileops::NameProblem::Reserved),
        ),
        ("b", RenameError::Exists),
    ] {
        assert!(
            f.run(Command::RenameApply(typed.into())).is_empty(),
            "{typed:?}"
        );
        assert_eq!(
            f.v.rename_dialog().and_then(|d| d.error),
            Some(want),
            "{typed:?}"
        );
    }
    assert_eq!(f.names(), ["a.png", "b.png"]);
    assert!(!f.v.fileop_running());
    // 바뀐 것이 없으면 조용히 닫힌다.
    assert!(f.run(Command::RenameApply("a".into())).is_empty());
    assert!(f.v.rename_dialog().is_none());
}

#[test]
fn a_case_only_rename_goes_through_the_viewer() {
    let mut f = fx(&["b.png"], "b.png");
    f.run(Command::Rename);
    let eff = f.run(Command::RenameApply("B.png".into()));
    f.finish(&eff).unwrap();
    assert_eq!(f.names(), ["B.png"]);
    assert_eq!(
        std::fs::read_dir(f.dir.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .file_name(),
        "B.png"
    );
}

#[test]
fn renaming_updates_bookmarks_and_asks_to_save_them() {
    let mut f = fx(&["a.png"], "a.png");
    f.run(Command::BookmarkToggle);
    f.run(Command::Rename);
    let eff = f.run(Command::RenameApply("n".into()));
    let (_, out) = f.finish(&eff).unwrap();
    assert!(out.contains(&Effect::SaveBookmarks));
    assert!(f.v.bookmarks().contains(&f.path("n.png"), None));
    assert!(!f.v.bookmarks().contains(&f.path("a.png"), None));
}

#[test]
fn a_scan_that_started_before_the_rename_does_not_bring_the_old_name_back() {
    let mut f = fx(&["a.png", "b.png"], "b.png");
    let stale = FolderCollection::scan(
        f.dir.path(),
        &ScanOptions::default(),
        &CancelToken::default(),
    )
    .unwrap();
    f.run(Command::Rename);
    let eff = f.run(Command::RenameApply("c".into()));
    f.finish(&eff).unwrap();
    f.v.on_scan(&stale);
    assert!(!f.names().contains(&"b.png".to_string()), "{:?}", f.names());
    assert_eq!(f.cur(), "c.png");
}

#[test]
fn files_inside_an_archive_cannot_be_renamed() {
    let d = TempDir::new();
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries: archive_entries(&d),
        append: false,
    });
    assert!(v.execute(Command::Rename).is_empty());
    assert!(v.rename_dialog().is_none());
    assert_eq!(v.notice(), Some(&Notice::RenameArchive));
}

fn archive_entries(d: &TempDir) -> Vec<Entry> {
    use crate::archive::testgen::{Z, zip};
    use crate::archive::{ArchiveCollection, NameEncoding};
    let p = d.write(
        "book.cbz",
        &zip(&[
            Z::new("p1.png", &crate::testutil::png(3, 3)),
            Z::new("p2.png", &crate::testutil::png(4, 4)),
        ]),
    );
    ArchiveCollection::open(&p, NameEncoding::Auto, &CancelToken::default())
        .unwrap()
        .into_entries()
}

// ---- 완전 삭제 ----

#[test]
fn permanent_delete_needs_its_own_confirmation_and_the_default_choice_is_cancel() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    assert!(f.run(Command::DeletePermanent).is_empty());
    let c = f.v.pending_delete().unwrap();
    assert!(c.permanent && c.default_is_cancel());
    // 휴지통 확인 명령(Enter)으로는 확정되지 않는다.
    assert!(f.run(Command::DeleteConfirm).is_empty());
    assert!(f.v.pending_delete().is_some() && f.path("b.png").exists());
    // 키 배치: Enter는 취소로, Shift+Enter만 확정으로 간다.
    let km = Keymap::default_keymap();
    let k = |key, shift| crate::command::KeyChord {
        key,
        mods: crate::command::Mods {
            shift,
            ..Default::default()
        },
    };
    let id = |c| km.resolve(ViewMode::Single, c, &f.v).map(|d| d.id.as_str());
    assert_eq!(
        id(k(crate::command::Key::Enter, false)),
        Some("file.delete_cancel")
    );
    assert_eq!(
        id(k(crate::command::Key::Enter, true)),
        Some("file.delete_permanent_confirm")
    );
    f.run(Command::DeleteCancel);
    assert!(f.v.pending_delete().is_none() && f.path("b.png").exists());
    assert!(
        f.trash.calls.lock().unwrap().is_empty(),
        "휴지통도 쓰지 않았다"
    );
}

#[test]
fn a_confirmed_permanent_delete_removes_the_file_and_moves_on() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    f.run(Command::DeletePermanent);
    f.arm();
    let eff = f.run(Command::DeletePermanentConfirm);
    assert!(matches!(eff.as_slice(), [Effect::RunFileOp { .. }]));
    let (report, out) = f.finish(&eff).unwrap();
    assert_eq!(report.done.len(), 1);
    assert!(!f.path("b.png").exists());
    assert_eq!(f.names(), ["a.png", "c.png"]);
    assert_eq!(f.cur(), "c.png");
    assert!(out.contains(&Effect::ListChanged));
    assert_eq!(
        f.v.notice(),
        Some(&Notice::FileOpDone {
            op: crate::fileops::OpKind::Erase,
            count: 1
        })
    );
}

#[test]
fn a_file_changed_after_the_permanent_confirmation_is_not_deleted() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.run(Command::DeletePermanent);
    f.dir.write("a.png", b"changed after the dialog");
    f.arm();
    let eff = f.run(Command::DeletePermanentConfirm);
    f.finish(&eff).unwrap();
    assert!(f.path("a.png").exists());
    assert_eq!(f.v.notice(), Some(&Notice::DeleteChanged));
}

#[test]
fn a_location_without_a_trash_turns_the_trash_confirmation_into_a_permanent_one_that_defaults_to_cancel()
 {
    let mut f = fx_with(
        &["a.png", "b.png"],
        "a.png",
        Mock {
            fail: Some(ErrorKind::NoTrash),
            ..Mock::default()
        },
    );
    f.run(Command::Delete);
    assert!(f.run(Command::DeleteConfirm).is_empty());
    let c = f.v.pending_delete().expect("다시 묻는다");
    assert!(c.permanent && c.no_trash && c.default_is_cancel());
    assert_eq!(f.v.notice(), Some(&Notice::TrashUnavailable));
    assert!(f.path("a.png").exists(), "아무것도 지우지 않았다");
}

// ---- 묶기(RAW+JPG) ----

#[test]
fn grouping_hides_the_lower_priority_twin_and_toggling_rescans_the_folder() {
    let mut f = fx(&["a.jpg", "a.png", "b.png"], "a.jpg");
    assert_eq!(f.names(), ["a.jpg", "a.png", "b.png"]);
    let rev = f.v.list_revision();
    let eff = f.run(Command::ToggleGroupFiles);
    assert!(f.v.options().group_files);
    assert!(
        eff.contains(&Effect::ListChanged)
            && eff.iter().any(|e| matches!(e, Effect::ScanFolder { .. }))
    );
    assert!(f.v.list_revision() > rev);
    f.scan();
    assert_eq!(f.names(), ["a.jpg", "b.png"], "jpg가 png보다 앞선다");
    f.run(Command::ToggleGroupFiles);
    f.scan();
    assert_eq!(f.names(), ["a.jpg", "a.png", "b.png"]);
}

#[test]
fn deleting_a_grouped_picture_takes_its_hidden_raw_twin_along() {
    let mut f = fx(&["a.jpg", "b.jpg"], "a.jpg");
    f.dir.write("a.CR2", b"raw");
    f.dir.write("a.xmp", b"sidecar");
    f.run(Command::ToggleGroupFiles);
    f.scan();
    f.run(Command::Delete);
    assert_eq!(f.v.pending_delete().unwrap().count(), 2);
    f.run(Command::DeleteConfirm);
    assert!(!f.path("a.jpg").exists() && !f.path("a.CR2").exists());
    assert!(f.path("a.xmp").exists(), "사이드카는 그룹이 아니다");
    assert_eq!(f.trash.calls.lock().unwrap().len(), 2);
    assert_eq!(f.names(), ["b.jpg"]);
}

#[test]
fn without_grouping_only_the_shown_file_is_deleted() {
    let mut f = fx(&["a.jpg", "b.jpg"], "a.jpg");
    f.dir.write("a.CR2", b"raw");
    f.run(Command::Delete);
    assert_eq!(f.v.pending_delete().unwrap().count(), 1);
    f.run(Command::DeleteConfirm);
    assert!(f.path("a.CR2").exists());
}

// ---- 보관함 ----

fn library(f: &mut Fx, moving: bool) -> TempDir {
    let lib = TempDir::new();
    let mut s = FileSettings::default();
    s.library[0] = Some(lib.path().to_path_buf());
    s.library_move = moving;
    f.v.set_file_settings(s);
    lib
}

#[test]
fn an_empty_library_slot_asks_the_ui_for_a_folder_and_only_usable_folders_are_accepted() {
    let mut f = fx(&["a.png"], "a.png");
    assert_eq!(
        f.run(Command::LibrarySend(2)),
        vec![Effect::PickLibraryFolder(2)]
    );
    assert!(
        !f.v.set_library_dir(0, f.path("a.png")),
        "파일은 폴더가 아니다"
    );
    assert!(!f.v.set_library_dir(0, f.path("missing")));
    assert!(!f.v.set_library_dir(9, f.dir.path().to_path_buf()));
    assert!(f.v.set_library_dir(1, f.dir.path().to_path_buf()));
}

#[test]
fn copying_to_a_library_keeps_the_original_and_uses_a_suffix_on_conflict() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    let lib = library(&mut f, false);
    lib.write("a.png", b"already");
    let eff = f.run(Command::LibrarySend(0));
    f.finish(&eff).unwrap();
    assert!(f.path("a.png").exists());
    assert_eq!(std::fs::read(lib.path().join("a.png")).unwrap(), b"already");
    assert_eq!(std::fs::read(lib.path().join("a (2).png")).unwrap(), b"x");
    assert_eq!(f.cur(), "a.png");
    assert_eq!(
        f.v.notice(),
        Some(&Notice::FileOpDone {
            op: crate::fileops::OpKind::Copy,
            count: 1
        })
    );
}

#[test]
fn moving_to_a_library_removes_the_file_from_the_list_and_shows_the_next_one() {
    let mut f = fx(&["a.png", "b.png", "c.png"], "b.png");
    let lib = library(&mut f, true);
    f.dir.write("b.CR2", b"raw");
    f.run(Command::ToggleGroupFiles); // 묶기: 숨은 RAW도 같이 간다
    f.scan();
    let eff = f.run(Command::LibrarySend(0));
    let (report, out) = f.finish(&eff).unwrap();
    assert_eq!(report.done.len(), 2, "{report:?}");
    assert!(!f.path("b.png").exists() && !f.path("b.CR2").exists());
    assert!(lib.path().join("b.png").exists() && lib.path().join("b.CR2").exists());
    assert_eq!(f.names(), ["a.png", "c.png"]);
    assert_eq!(f.cur(), "c.png", "이동하면 다음 장");
    assert!(out.contains(&Effect::ListChanged));
}

#[test]
fn an_unusable_library_folder_or_the_same_folder_is_reported_not_attempted() {
    let mut f = fx(&["a.png"], "a.png");
    let mut s = FileSettings::default();
    s.library[0] = Some(f.path("gone"));
    s.library[1] = Some(f.dir.path().to_path_buf());
    f.v.set_file_settings(s);
    assert!(f.run(Command::LibrarySend(0)).is_empty());
    assert_eq!(f.v.notice(), Some(&Notice::LibraryUnavailable(1)));
    assert!(f.run(Command::LibrarySend(1)).is_empty());
    assert_eq!(
        f.v.notice(),
        Some(&Notice::FileOpFailed(ErrorKind::SameFile))
    );
    assert!(!f.v.fileop_running());
}

#[test]
fn only_one_file_operation_runs_at_a_time_and_a_stale_result_is_ignored() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    let _lib = library(&mut f, false);
    let eff = f.run(Command::LibrarySend(0));
    assert!(f.v.fileop_running());
    assert!(f.run(Command::LibrarySend(0)).is_empty());
    assert_eq!(f.v.notice(), Some(&Notice::FileOpBusy));
    let id = match eff.first() {
        Some(Effect::RunFileOp { id, .. }) => *id,
        _ => panic!(),
    };
    assert_eq!(f.run(Command::CancelFileOp), vec![Effect::CancelFileOp(id)]);
    assert!(f.v.on_fileop_done(id + 1, &Report::default()).is_empty());
    assert!(
        f.v.fileop_running(),
        "다른 번호의 결과는 작업을 끝내지 않는다"
    );
    f.v.on_fileop_done(
        id,
        &Report {
            cancelled: true,
            ..Report::default()
        },
    );
    assert!(!f.v.fileop_running());
    assert_eq!(f.v.notice(), Some(&Notice::FileOpCancelled));
}

#[test]
fn a_job_the_ui_could_not_start_is_cleared_with_a_visible_failure() {
    let mut f = fx(&["a.png"], "a.png");
    let _lib = library(&mut f, false);
    let eff = f.run(Command::LibrarySend(0));
    let id = match eff.first() {
        Some(Effect::RunFileOp { id, .. }) => *id,
        _ => panic!(),
    };
    f.v.fileop_failed_to_start(id, ErrorKind::Internal);
    assert!(!f.v.fileop_running());
    assert_eq!(
        f.v.notice(),
        Some(&Notice::FileOpFailed(ErrorKind::Internal))
    );
}

#[test]
fn an_archive_entry_is_extracted_into_the_library_even_in_move_mode() {
    let d = TempDir::new();
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries: archive_entries(&d),
        append: false,
    });
    let lib = TempDir::new();
    let mut s = FileSettings::default();
    s.library[0] = Some(lib.path().to_path_buf());
    s.library_move = true;
    v.set_file_settings(s);
    let eff = v.execute(Command::LibrarySend(0));
    let Some(Effect::RunFileOp { id, plan }) = eff.first() else {
        panic!("{eff:?}")
    };
    assert!(matches!(
        plan.steps()[0],
        crate::fileops::Step::Extract { .. }
    ));
    assert_eq!(v.notice(), Some(&Notice::SentFromArchive));
    let report = plan.run(&CancelToken::default(), &mut |_| {});
    v.on_fileop_done(*id, &report);
    assert!(lib.path().join("p1.png").exists());
    assert!(d.path().join("book.cbz").exists());
    assert_eq!(v.list().len(), 2, "압축 항목은 목록에서 빠지지 않는다");
}

// ---- 북마크 ----

#[test]
fn bookmark_toggle_adds_then_removes_and_asks_to_save_each_time() {
    let mut f = fx(&["a.png"], "a.png");
    assert_eq!(f.run(Command::BookmarkToggle), vec![Effect::SaveBookmarks]);
    assert_eq!(f.v.notice(), Some(&Notice::BookmarkAdded));
    assert!(f.v.bookmarks().contains(&f.path("a.png"), None));
    assert_eq!(f.run(Command::BookmarkToggle), vec![Effect::SaveBookmarks]);
    assert_eq!(f.v.notice(), Some(&Notice::BookmarkRemoved));
    assert!(f.v.bookmarks().is_empty());
}

#[test]
fn the_bookmark_window_moves_a_cursor_blocks_other_commands_and_opens_the_choice() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    let mut b = crate::bookmark::Bookmarks::default();
    for (i, n) in ["a.png", "b.png"].iter().enumerate() {
        b.add(Bookmark {
            path: f.path(n),
            entry: None,
            name: (*n).into(),
            added: i as u64,
        });
    }
    f.v.set_bookmarks(b); // 새것(b)이 앞
    f.run(Command::BookmarksToggle);
    assert_eq!(f.v.bookmark_cursor(), Some(0));
    f.run(Command::Next);
    assert_eq!(
        f.cur(),
        "a.png",
        "창이 떠 있는 동안 이미지는 움직이지 않는다"
    );
    f.run(Command::BookmarkStep(1));
    f.run(Command::BookmarkStep(1));
    assert_eq!(f.v.bookmark_cursor(), Some(1), "끝에서 멈춘다");
    f.run(Command::BookmarkStep(-1));
    assert_eq!(
        f.run(Command::BookmarkOpen(None)),
        vec![Effect::OpenPath(f.path("b.png"))]
    );
    assert!(f.v.bookmark_cursor().is_none());
    f.run(Command::BookmarksToggle);
    f.run(Command::BookmarksClose);
    assert!(f.v.bookmark_cursor().is_none());
}

#[test]
fn opening_a_bookmark_whose_file_is_gone_only_says_so() {
    let mut f = fx(&["a.png"], "a.png");
    let mut b = crate::bookmark::Bookmarks::default();
    b.add(Bookmark {
        path: f.path("gone.png"),
        entry: None,
        name: "gone".into(),
        added: 1,
    });
    b.add(Bookmark {
        path: f.dir.path().to_path_buf(),
        entry: None,
        name: "a folder".into(),
        added: 2,
    });
    f.v.set_bookmarks(b);
    assert!(
        f.run(Command::BookmarkOpen(Some(0))).is_empty(),
        "폴더는 파일이 아니다"
    );
    assert_eq!(f.v.notice(), Some(&Notice::BookmarkMissing));
    f.v.execute(Command::DismissError);
    assert!(f.run(Command::BookmarkOpen(Some(1))).is_empty());
    assert_eq!(f.v.notice(), Some(&Notice::BookmarkMissing));
    assert!(f.run(Command::BookmarkOpen(Some(9))).is_empty());
}

#[test]
fn a_comic_bookmark_reopens_the_archive_at_the_bookmarked_entry() {
    let d = TempDir::new();
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries: archive_entries(&d),
        append: false,
    });
    v.execute(Command::Next); // p2.png
    assert_eq!(
        v.execute(Command::BookmarkToggle),
        vec![Effect::SaveBookmarks]
    );
    let b = v.bookmarks().items()[0].clone();
    assert_eq!(
        (b.path.clone(), b.entry.as_deref()),
        (d.path().join("book.cbz"), Some("p2.png"))
    );
    assert!(b.name.contains("book.cbz") && b.name.contains("p2.png"));
    // 다시 열기: 효과가 압축을 열게 하고, 열린 목록(Drop)은 북마크한 항목에서 시작한다.
    let eff = v.execute(Command::BookmarkOpen(Some(0)));
    assert_eq!(eff, vec![Effect::OpenPath(d.path().join("book.cbz"))]);
    let mut v2 = Viewer::new();
    v2.set_bookmarks(v.bookmarks().clone());
    assert_eq!(v2.execute(Command::BookmarkOpen(Some(0))), eff);
    v2.execute(Command::Drop {
        entries: archive_entries(&TempDir::new()),
        append: false,
    });
    assert_eq!(v2.display_name().as_deref(), Some("p2.png"));
}

#[test]
fn bookmarks_have_a_cap_and_memory_sources_cannot_be_bookmarked() {
    let mut f = fx(&["a.png"], "a.png");
    let mut b = crate::bookmark::Bookmarks::default();
    for i in 0..crate::bookmark::MAX_BOOKMARKS {
        b.add(Bookmark {
            path: format!("/x/{i}.png").into(),
            entry: None,
            name: "n".into(),
            added: 0,
        });
    }
    f.v.set_bookmarks(b);
    assert!(f.run(Command::BookmarkToggle).is_empty());
    assert_eq!(f.v.notice(), Some(&Notice::BookmarksFull));
    assert!(
        f.run(Command::BookmarkRemove(None)).is_empty(),
        "창이 닫혀 있고 커서가 없으면 아무것도 지우지 않는다"
    );
    assert_eq!(
        f.run(Command::BookmarkRemove(Some(0))),
        vec![Effect::SaveBookmarks]
    );
    assert_eq!(f.v.bookmarks().len(), crate::bookmark::MAX_BOOKMARKS - 1);
    let mut empty = Viewer::new();
    assert!(empty.execute(Command::BookmarkToggle).is_empty());
    assert_eq!(empty.notice(), Some(&Notice::BookmarkUnavailable));
}

// ---- 외부 편집기 ----

fn editor(n: &str) -> EditorEntry {
    EditorEntry {
        name: n.into(),
        exe: "/bin/ed".into(),
        args: "{file}".into(),
    }
}

#[test]
fn an_editor_command_hands_the_ui_the_editor_and_the_file_or_archive_entry() {
    let mut f = fx(&["a.png"], "a.png");
    assert!(f.run(Command::OpenEditor(0)).is_empty());
    assert_eq!(f.v.notice(), Some(&Notice::EditorNotSet));
    let s = FileSettings {
        editors: vec![editor("ed")],
        ..FileSettings::default()
    };
    f.v.set_file_settings(s.clone());
    assert_eq!(
        f.run(Command::OpenEditor(0)),
        vec![Effect::LaunchEditor {
            editor: editor("ed"),
            target: Some(EditTarget::File(f.path("a.png")))
        }]
    );
    // 이미지 없이도 편집기만 연다.
    let mut empty = Viewer::new();
    empty.set_file_settings(s.clone());
    assert_eq!(
        empty.execute(Command::OpenEditor(0)),
        vec![Effect::LaunchEditor {
            editor: editor("ed"),
            target: None
        }]
    );
    // 압축 안 항목.
    let d = TempDir::new();
    let mut v = Viewer::new();
    v.set_file_settings(s);
    v.execute(Command::Drop {
        entries: archive_entries(&d),
        append: false,
    });
    let eff = v.execute(Command::OpenEditor(0));
    let [
        Effect::LaunchEditor {
            target: Some(EditTarget::Entry { name, .. }),
            ..
        },
    ] = eff.as_slice()
    else {
        panic!("{eff:?}")
    };
    assert_eq!(name, "p1.png");
}

#[test]
fn editor_commands_are_enabled_only_for_registered_slots() {
    let mut v = Viewer::new();
    let on =
        |v: &Viewer, id: &str| crate::command::find_command(id).is_some_and(|d| (d.enabled)(v));
    assert!(!on(&v, "file.editor_1") && !on(&v, "file.editor_2"));
    let s = FileSettings {
        editors: vec![editor("one"), editor("two")],
        ..FileSettings::default()
    };
    v.set_file_settings(s);
    assert!(on(&v, "file.editor_1") && on(&v, "file.editor_2") && !on(&v, "file.editor_3"));
}

// ---- 클립보드·저장 ----

#[test]
fn copy_image_applies_the_rotation_and_copy_path_and_file_use_the_source() {
    let mut f = fx(&["a.png"], "a.png");
    show(&mut f, "a.png", 4, 2, (400.0, 300.0));
    let eff = f.run(Command::CopyImage);
    let [Effect::CopyImage(img)] = eff.as_slice() else {
        panic!()
    };
    assert_eq!((img.width, img.height), (4, 2));
    assert_eq!(img.pixel(3, 1), Some([3, 1, 7, 255]));
    f.run(Command::RotateCw);
    let eff = f.run(Command::CopyImage);
    let [Effect::CopyImage(img)] = eff.as_slice() else {
        panic!()
    };
    assert_eq!((img.width, img.height), (2, 4), "회전이 반영된다");
    assert_eq!(
        f.run(Command::CopyFile),
        vec![Effect::CopyFiles(vec![f.path("a.png")])]
    );
    assert_eq!(
        f.run(Command::CopyPath),
        vec![Effect::CopyText(
            f.path("a.png").to_string_lossy().into_owned()
        )]
    );
    assert_eq!(f.run(Command::PasteOpen), vec![Effect::ReadClipboardImage]);
}

#[test]
fn nothing_loaded_means_nothing_to_copy() {
    let mut v = Viewer::new();
    for c in [
        Command::CopyImage,
        Command::CopyVisible,
        Command::CopyFile,
        Command::CopyPath,
    ] {
        assert!(v.execute(c).is_empty());
        assert_eq!(v.notice(), Some(&Notice::NothingToCopy));
        v.execute(Command::DismissError);
    }
}

#[test]
fn copy_visible_is_the_part_on_screen_at_screen_resolution() {
    let mut f = fx(&["a.png"], "a.png");
    show(&mut f, "a.png", 100, 50, (40.0, 30.0));
    f.run(Command::Actual); // 100% 배율: 창(40×30)보다 큰 그림의 한가운데만 보인다
    let eff = f.run(Command::CopyVisible);
    let [Effect::CopyImage(img)] = eff.as_slice() else {
        panic!()
    };
    assert_eq!((img.width, img.height), (40, 30));
    // 가운데 조각: 원본 (30..70, 10..40).
    assert_eq!(img.pixel(0, 0), Some([30, 10, 7, 255]));
    assert_eq!(img.pixel(39, 29), Some([69, 39, 7, 255]));
}

#[test]
fn saving_what_is_shown_asks_for_a_name_refuses_the_source_file_and_writes_a_metadata_free_image() {
    let mut f = fx(&["pic.png"], "pic.png");
    show(&mut f, "pic.png", 8, 6, (80.0, 60.0));
    assert_eq!(
        f.run(Command::SaveVisible),
        vec![Effect::ShowSaveDialog {
            suggested: "pic-view.png".into()
        }]
    );
    f.run(Command::SaveVisibleTo {
        path: f.path("pic.png"),
        replace: true,
    });
    assert_eq!(
        f.v.notice(),
        Some(&Notice::SaveFailed(ErrorKind::SameFile)),
        "원본을 덮어쓰지 않는다"
    );
    let out = f.path("out.png");
    let eff = f.run(Command::SaveVisibleTo {
        path: out.clone(),
        replace: false,
    });
    let [
        Effect::SaveImage {
            image,
            path,
            replace,
        },
    ] = eff.as_slice()
    else {
        panic!("{eff:?}")
    };
    assert_eq!((path, *replace), (&out, false));
    crate::clipboard::save_image(image, path, *replace).unwrap();
    // 작은 그림은 100%로 보이므로 보이는 그대로는 그림 크기다.
    assert_eq!(image::open(&out).unwrap().to_rgba8().dimensions(), (8, 6));
}

#[test]
fn the_new_commands_are_never_remote_and_have_both_language_labels() {
    for id in [
        "file.rename",
        "file.delete_permanent",
        "file.delete_permanent_confirm",
        "file.library_1",
        "file.library_4",
        "list.group_files",
        "bookmark.toggle",
        "bookmark.window",
        "file.editor_1",
        "clip.image",
        "clip.visible",
        "clip.file",
        "clip.path",
        "clip.paste_open",
        "file.save_visible",
        "file.save_visible_to",
        "file.op_cancel",
    ] {
        let d = crate::command::find_command(id).expect(id);
        assert!(!d.remote_allowed, "{id}");
        assert_eq!(
            crate::command::remote_command(id, None),
            Err(crate::command::RemoteError::NotAllowed)
        );
        for lang in [crate::Lang::Ko, crate::Lang::En] {
            assert!(!crate::text(lang, d.label).is_empty(), "{id}");
        }
    }
}

#[test]
fn the_list_revision_moves_with_every_kind_of_list_change() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    let r0 = f.v.list_revision();
    f.scan();
    let r1 = f.v.list_revision();
    assert!(r1 > r0, "스캔");
    f.run(Command::Drop {
        entries: vec![],
        append: false,
    });
    assert_eq!(f.v.list_revision(), r1, "빈 놓기는 목록을 바꾸지 않는다");
    open_names(&f.dir, &["c.png"]);
    let c = FolderCollection::scan(
        f.dir.path(),
        &ScanOptions::default(),
        &CancelToken::default(),
    )
    .unwrap();
    f.v.on_rescan_folder(&c);
    assert!(f.v.list_revision() > r1, "다시 훑기에서 항목이 늘면 오른다");
    let r2 = f.v.list_revision();
    f.v.on_rescan_folder(&c);
    assert_eq!(f.v.list_revision(), r2, "바뀐 것이 없으면 오르지 않는다");
    f.run(Command::Delete);
    f.run(Command::DeleteConfirm);
    assert!(f.v.list_revision() > r2, "휴지통 삭제");
}

#[test]
fn the_file_settings_window_is_modal_except_for_the_group_toggle_and_closes_with_esc() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    let km = Keymap::default_keymap();
    f.run(Command::FileSettingsToggle);
    assert!(f.v.file_settings_open());
    // 뒤의 사진·삭제는 창이 떠 있는 동안 움직이지 않는다.
    f.run(Command::Next);
    assert_eq!(f.cur(), "a.png");
    assert!(f.run(Command::Delete).is_empty() && f.v.pending_delete().is_none());
    assert!(f.run(Command::Rename).is_empty() && f.v.rename_dialog().is_none());
    // 묶기 켜기·끄기는 창 안의 체크박스라 허용된다.
    assert!(!f.v.options().group_files);
    f.run(Command::ToggleGroupFiles);
    assert!(f.v.options().group_files);
    // Esc는 창을 닫는다(표의 첫 Esc 명령).
    let esc = crate::command::KeyChord {
        key: crate::command::Key::Escape,
        mods: crate::command::Mods::default(),
    };
    let def = km.resolve(f.v.state().mode, esc, &f.v).unwrap();
    assert_eq!(def.id.as_str(), "file.settings_close");
    f.run(Command::FileSettingsClose);
    assert!(!f.v.file_settings_open());
    f.run(Command::Next);
    assert_eq!(f.cur(), "b.png");
}

#[test]
fn the_settings_window_does_not_open_over_other_windows() {
    let mut f = fx(&["a.png"], "a.png");
    let km = Keymap::default_keymap();
    f.run(Command::BookmarksToggle);
    let chord = crate::command::KeyChord {
        key: crate::command::Key::Char('f'),
        mods: crate::command::Mods {
            primary: true,
            shift: true,
            alt: false,
        },
    };
    assert!(
        km.resolve(f.v.state().mode, chord, &f.v).is_none(),
        "북마크 창 위에는 열리지 않는다"
    );
    f.run(Command::FileSettingsToggle);
    assert!(!f.v.file_settings_open(), "모달 창 위에서는 명령도 막힌다");
}

#[test]
fn a_permanent_confirm_before_the_dialog_was_drawn_is_ignored_and_the_file_stays() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    // 같은 프레임에 열기와 확정이 함께 온 경우(그려지기 전).
    f.run(Command::DeletePermanent);
    assert!(f.run(Command::DeletePermanentConfirm).is_empty());
    assert!(f.v.pending_delete().is_some() && f.path("a.png").exists());
    // 덜 그려졌다.
    for _ in 0..CONFIRM_ARM_FRAMES - 1 {
        f.v.note_confirm_drawn();
    }
    assert!(!f.v.confirm_armed());
    assert!(f.run(Command::DeletePermanentConfirm).is_empty());
    f.v.note_confirm_drawn();
    assert!(f.v.confirm_armed());
    assert!(matches!(
        f.run(Command::DeletePermanentConfirm).as_slice(),
        [Effect::RunFileOp { .. }]
    ));
}

#[test]
fn a_new_permanent_confirmation_starts_unarmed_again() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.run(Command::DeletePermanent);
    f.arm();
    f.run(Command::DeleteCancel);
    f.run(Command::DeletePermanent);
    assert!(!f.v.confirm_armed(), "다시 열면 다시 그려져야 한다");
}

#[test]
fn a_rename_confirm_applies_only_to_the_file_the_dialog_was_opened_for() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    f.run(Command::Rename);
    assert_eq!(f.v.rename_dialog().unwrap().path, f.path("a.png"));
    // 입력 중에 보던 파일이 바뀌어도(열기는 창이 막지 않는다) 엉뚱한 파일을 바꾸지 않는다.
    f.run(Command::Open(f.path("b.png")));
    let eff = f.run(Command::RenameApply("z.png".into()));
    assert!(eff.is_empty() && f.v.rename_dialog().is_none());
    assert!(f.path("a.png").exists() && f.path("b.png").exists() && !f.path("z.png").exists());
}

#[test]
fn saving_what_is_shown_never_targets_the_archive_being_viewed() {
    let d = TempDir::new();
    let entries = archive_entries(&d);
    let archive = d.path().join("book.cbz");
    let mut v = Viewer::new();
    v.execute(Command::Drop {
        entries,
        append: false,
    });
    assert!(matches!(v.source(), Some(SourceId::ArchiveEntry { .. })));
    v.execute(Command::SaveVisibleTo {
        path: archive.clone(),
        replace: true,
    });
    assert_eq!(v.notice(), Some(&Notice::SaveFailed(ErrorKind::SameFile)));
}

#[test]
fn opening_a_bookmark_with_a_rejected_path_never_touches_the_file_system() {
    let mut f = fx(&["a.png"], "a.png");
    let mut b = crate::bookmark::Bookmarks::default();
    b.add(Bookmark {
        path: PathBuf::from("//server/share/x.png"),
        entry: None,
        name: "unc".into(),
        added: 1,
    });
    f.v.set_bookmarks(b);
    f.run(Command::BookmarksToggle);
    assert!(f.run(Command::BookmarkOpen(None)).is_empty());
    assert_eq!(f.v.notice(), Some(&Notice::BookmarkMissing));
}

/// Rust 리뷰 M-1: 이동이 끝난 뒤 `ForgetThumb`의 지문은 이동 전 목록의 지문과 같다(원본이 사라진 뒤에는 mtime을 못 읽는다).
#[test]
fn after_a_move_the_forgotten_thumbnail_stamp_is_the_one_from_before_the_move() {
    let mut f = fx(&["a.png", "b.png"], "a.png");
    let lib = TempDir::new();
    let mut s = FileSettings::default();
    s.library[0] = Some(lib.path().to_path_buf());
    s.library_move = true;
    f.v.set_file_settings(s);
    let before = crate::source::stat_stamp(&f.id("a.png")).unwrap();
    assert!(before.mtime.is_some());
    let eff = f.run(Command::LibrarySend(0));
    let (_, out) = f.finish(&eff).unwrap();
    assert!(!f.path("a.png").exists());
    assert!(
        out.contains(&Effect::ForgetThumb {
            id: f.id("a.png"),
            stamp: before
        }),
        "{out:?}"
    );
}

/// Rust 리뷰 M-2: 보던 파일이 바뀌면(열기·닫기·놓기) 이름 입력창은 닫힌다.
#[test]
fn the_rename_dialog_closes_when_the_shown_file_changes() {
    for how in 0..3 {
        let mut f = fx(&["a.png", "b.png"], "a.png");
        f.run(Command::Rename);
        assert!(f.v.rename_dialog().is_some());
        match how {
            0 => f.run(Command::Open(f.path("b.png"))),
            1 => f.run(Command::Close),
            _ => f.run(Command::Drop {
                entries: vec![Entry::file(
                    f.path("b.png"),
                    crate::source::stat_stamp(&f.id("b.png")).unwrap(),
                )],
                append: false,
            }),
        };
        assert!(f.v.rename_dialog().is_none(), "경우 {how}");
    }
}

/// 확인이 없으면(또는 휴지통 확인이면) 무장 상태가 아니다(확정은 완전 삭제 확인에서만).
#[test]
fn confirm_armed_is_false_unless_a_permanent_confirmation_is_open() {
    let mut f = fx(&["a.png"], "a.png");
    for _ in 0..CONFIRM_ARM_FRAMES {
        f.v.note_confirm_drawn();
    }
    assert!(!f.v.confirm_armed(), "확인이 없다");
    f.run(Command::Delete);
    f.arm();
    assert!(!f.v.confirm_armed(), "휴지통 확인은 무장 대상이 아니다");
}

// ---- 보기 처리는 파일·섬네일·복사·저장에 반영하지 않는다(M11, D-162) ----

#[test]
fn view_adjustments_never_reach_copy_save_or_thumbnails() {
    use crate::view::{AdjustAxis, AlphaMode, Channel, UpscaleFilter};
    let mut f = fx(&["pic.png"], "pic.png");
    show(&mut f, "pic.png", 8, 6, (80.0, 60.0));
    let image = f.v.image().cloned().unwrap();
    let thumb_before = crate::make_thumb(&image, 64).unwrap();
    let copy = |f: &mut Fx, c: Command| -> Vec<u8> {
        let eff = f.run(c);
        let [Effect::CopyImage(img)] = eff.as_slice() else {
            panic!("{eff:?}")
        };
        (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .flat_map(|(x, y)| img.pixel(x, y).unwrap())
            .collect()
    };
    let plain_copy = copy(&mut f, Command::CopyImage);
    let plain_visible = copy(&mut f, Command::CopyVisible);
    // 가능한 모든 보기 처리를 켠다.
    for c in [
        Command::AdjustInvert,
        Command::AdjustGrayscale,
        Command::AdjustSepia,
        Command::AdjustChannel(Channel::R),
        Command::AdjustNudge(AdjustAxis::Brightness, 1),
        Command::AdjustNudge(AdjustAxis::Contrast, 1),
        Command::AdjustNudge(AdjustAxis::Gamma, -1),
        Command::CycleUpscale,
        Command::CycleUpscale,
    ] {
        f.run(c);
    }
    let o = f.v.options();
    assert!(o.adjust_active() && o.upscale == UpscaleFilter::Nearest);
    for _ in 0..3 {
        f.run(Command::CycleAlpha);
    }
    assert_eq!(f.v.options().alpha, AlphaMode::Ignore);
    assert_eq!(
        copy(&mut f, Command::CopyImage),
        plain_copy,
        "복사는 원본 픽셀"
    );
    assert_eq!(
        copy(&mut f, Command::CopyVisible),
        plain_visible,
        "보이는 대로 복사도 원본 픽셀"
    );
    // 저장도 원본 픽셀이다.
    let out = f.path("out.png");
    let eff = f.run(Command::SaveVisibleTo {
        path: out.clone(),
        replace: false,
    });
    let [
        Effect::SaveImage {
            image: saved,
            path,
            replace,
        },
    ] = eff.as_slice()
    else {
        panic!("{eff:?}")
    };
    crate::clipboard::save_image(saved, path, *replace).unwrap();
    let written = image::open(&out).unwrap().to_rgba8();
    let want: Vec<u8> = plain_visible.clone();
    assert_eq!(written.as_raw(), &want);
    // 섬네일은 디코드 결과만으로 만들어진다(보기 옵션을 받지 않는다).
    assert_eq!(crate::make_thumb(&image, 64).unwrap(), thumb_before);
    // 디코드 결과의 픽셀 자체도 그대로.
    assert_eq!(f.v.image().unwrap().still(), image.still());
}

// ---- Display 모드의 복사·저장은 sRGB 픽셀을 내보낸다(M11b, D-197) ----

fn p3_policy(mode: crate::ColorMode) -> crate::ColorPolicy {
    crate::ColorPolicy {
        mode,
        display: Some(Arc::from(
            moxcms::ColorProfile::new_display_p3().encode().unwrap(),
        )),
    }
}

/// 모든 픽셀이 (200, 100, 50, 255)인 `w`×`h` 그림. `monitor`는 "픽셀이 모니터 색공간"이라는 표지.
fn flat(w: u32, h: u32, monitor: bool) -> Arc<DecodedImage> {
    let mut img = (*rgba(w, h)).clone();
    img.frames = Frames::Still(PixelBuffer {
        format: PixelFormat::Rgba8,
        width: w,
        height: h,
        bytes: [200, 100, 50, 255].repeat((w * h) as usize),
    });
    img.color.display_space = monitor;
    Arc::new(img)
}

/// 내보내는 길(복사·보이는 대로 복사·보이는 대로 저장).
#[derive(Clone, Copy, Debug)]
enum Way {
    Copy,
    CopyVisible,
    Save,
}

/// 정책·표지·길을 주고 내보낸 첫 픽셀.
fn exported(policy: crate::ColorPolicy, monitor: bool, way: Way) -> [u8; 4] {
    let mut f = fx(&["a.png"], "a.png");
    f.v.set_color_policy(policy);
    f.v.set_viewport(Viewport {
        size: Vec2::new(80.0, 60.0),
        pixels_per_point: 1.0,
    });
    f.v.on_decoded(&f.id("a.png"), flat(8, 6, monitor));
    let c = match way {
        Way::Copy => Command::CopyImage,
        Way::CopyVisible => Command::CopyVisible,
        Way::Save => Command::SaveVisibleTo {
            path: f.path("out.png"),
            replace: false,
        },
    };
    let eff = f.run(c);
    match eff.as_slice() {
        [Effect::CopyImage(img)] => img.pixel(0, 0).unwrap(),
        [Effect::SaveImage { image, .. }] => image.pixel(0, 0).unwrap(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn display_mode_exports_srgb_pixels_from_copy_visible_and_save() {
    let raw = [200, 100, 50, 255];
    let policy = p3_policy(crate::ColorMode::Display);
    let px = crate::color::display_to_srgb(&raw, 1, &policy, &CancelToken::default()).unwrap();
    let want = [px[0], px[1], px[2], px[3]];
    assert_ne!(want, raw, "모니터(P3)→sRGB 변환이 걸려야 시험이 의미 있다");
    for way in [Way::Copy, Way::CopyVisible, Way::Save] {
        assert_eq!(exported(policy.clone(), true, way), want, "{way:?}");
    }
}

#[test]
fn srgb_off_and_unmarked_pixels_are_exported_unchanged() {
    let raw = [200, 100, 50, 255];
    for way in [Way::Copy, Way::CopyVisible, Way::Save] {
        // 기본·끔 모드, 그리고 Display여도 모니터 색공간이 아닌 그림(애니메이션 포스터·SVG·변환 못 한 이미지)은 그대로.
        for (policy, monitor) in [
            (crate::ColorPolicy::default(), false),
            (p3_policy(crate::ColorMode::Srgb), true),
            (p3_policy(crate::ColorMode::Off), true),
            (p3_policy(crate::ColorMode::Display), false),
            (
                crate::ColorPolicy {
                    mode: crate::ColorMode::Display,
                    display: None,
                },
                true,
            ),
        ] {
            assert_eq!(exported(policy, monitor, way), raw, "{way:?}");
        }
    }
}
