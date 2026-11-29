//! 파일 관리 UI(M8b) 시험: 이름 바꾸기 입력창·완전 삭제 확인·보관함·북마크·외부 편집기·클립보드·보이는 그대로 저장·설정 창.
//! 시간에 기대지 않는다: 상태(작업 끝남·창 열림·파일 있음)가 될 때까지 프레임을 돌린다(`until`).

use super::*;
use crate::clip::{ClipboardPort, RawBitmap};
use std::sync::{Arc, Mutex, PoisonError};
use tailview_core::{ClipImage, ClipKind, Command, FileSettings, Notice, Trasher, ViewerError};

const NONE: egui::Modifiers = egui::Modifiers::NONE;

fn open_args(path: &Path) -> Args {
    Args {
        open: Some(path.to_path_buf()),
        ..Args::default()
    }
}

fn shift() -> egui::Modifiers {
    egui::Modifiers {
        shift: true,
        ..NONE
    }
}

fn cmd_shift() -> egui::Modifiers {
    egui::Modifiers {
        command: true,
        shift: true,
        ..NONE
    }
}

/// 파일 작업이 끝날 때까지.
fn wait_op(h: &mut Harness) {
    h.until("파일 작업 끝", |h| {
        h.app.fileop.is_none() && !h.app.viewer().fileop_running()
    });
}

fn notice(h: &Harness) -> Option<Notice> {
    h.app.viewer().notice().copied()
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct ClipLog {
    images: Vec<(u32, u32)>,
    files: Vec<Vec<PathBuf>>,
}

struct FakeClip {
    log: Arc<Mutex<ClipLog>>,
    bitmap: Option<(usize, usize, Vec<u8>)>,
    fail: Option<ErrorKind>,
    panics: bool,
}

impl ClipboardPort for FakeClip {
    fn set_image(&mut self, image: &ClipImage) -> Result<(), ViewerError> {
        if let Some(k) = self.fail {
            return Err(ViewerError::new(k, "fake"));
        }
        lock(&self.log).images.push((image.width, image.height));
        Ok(())
    }
    fn set_files(&mut self, files: &[PathBuf]) -> Result<(), ViewerError> {
        if let Some(k) = self.fail {
            return Err(ViewerError::new(k, "fake"));
        }
        lock(&self.log).files.push(files.to_vec());
        Ok(())
    }
    fn get_image(&mut self) -> Result<RawBitmap, ViewerError> {
        assert!(!self.panics, "OS 클립보드 디코더의 패닉을 흉내 낸다");
        match &self.bitmap {
            Some((w, h, b)) => Ok(RawBitmap {
                width: *w,
                height: *h,
                bytes: b.clone(),
            }),
            None => Err(ViewerError::new(ErrorKind::NotFound, "fake")),
        }
    }
}

fn fake_clip(h: &mut Harness, bitmap: Option<(usize, usize, Vec<u8>)>) -> Arc<Mutex<ClipLog>> {
    let log = Arc::new(Mutex::new(ClipLog::default()));
    h.app.set_clipboard(Box::new(FakeClip {
        log: Arc::clone(&log),
        bitmap,
        fail: None,
        panics: false,
    }));
    log
}

/// 폴더에 a.png·b.png를 만들고 a.png를 연다.
fn two_files(tag: &str) -> (Dir, PathBuf, Harness) {
    let dir = Dir::new(tag);
    let a = dir.png("a.png", 40, 20);
    dir.png("b.png", 40, 20);
    let mut h = Harness::open(Lang::Ko, &a);
    h.until("목록", |h| h.app.viewer().list().len() == 2);
    (dir, a, h)
}

// ---- 이름 바꾸기 ----

#[test]
fn rename_dialog_selects_the_stem_and_typing_then_enter_renames_the_file() {
    let (dir, a, mut h) = two_files("files-rename");
    h.app.run(Command::Rename);
    h.frame();
    h.frame();
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::RenameTitle)),
        "{:?}",
        h.texts
    );
    // 확장자를 뺀 이름 몸통(a)만 선택돼 있어 바로 타이핑하면 이름만 바뀐다.
    h.frame_events(vec![egui::Event::Text("zz".into())]);
    h.frame_events(tap(egui::Key::Enter, NONE));
    wait_op(&mut h);
    assert!(dir.0.join("zz.png").is_file());
    assert!(!a.exists(), "옛 이름은 없어야 한다");
    h.until("새 이름으로 다시 열림", |h| {
        h.app.viewer().display_name().as_deref() == Some("zz.png")
            && h.app.viewer().image().is_some()
    });
    assert_eq!(
        notice(&h),
        Some(Notice::FileOpDone {
            op: tailview_core::OpKind::Rename,
            count: 1
        })
    );
    assert!(
        h.app.seen_list_rev > 0,
        "목록 번호가 올라 파생 상태를 버렸다"
    );
    assert_eq!(h.app.seen_list_rev, h.app.viewer().list_revision());
}

#[test]
fn rename_dialog_shows_why_a_name_is_refused_and_stays_open_and_esc_cancels() {
    let (dir, a, mut h) = two_files("files-rename-bad");
    h.app.run(Command::Rename);
    h.frame();
    h.app.run(Command::RenameApply("x/y.png".into()));
    h.frame();
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::NameSeparator)),
        "{:?}",
        h.texts
    );
    // 이미 있는 이름은 덮어쓰지 않는다.
    h.app.run(Command::RenameApply("b.png".into()));
    h.frame();
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::ReasonAlreadyExists)),
        "{:?}",
        h.texts
    );
    assert!(h.app.viewer().rename_dialog().is_some());
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(h.app.viewer().rename_dialog().is_none());
    assert!(a.is_file() && dir.0.join("b.png").is_file());
}

#[test]
fn rename_button_and_cancel_button_work_with_the_mouse() {
    let (dir, a, mut h) = two_files("files-rename-mouse");
    h.app.run(Command::Rename);
    h.frame();
    h.app.files_ui.rename_text = "c.png".into();
    h.click_text(text(Lang::Ko, MsgKey::ButtonRename));
    wait_op(&mut h);
    assert!(dir.0.join("c.png").is_file() && !a.exists());
    h.app.run(Command::Rename);
    h.frame();
    h.click_text(text(Lang::Ko, MsgKey::ButtonCancel));
    assert!(h.app.viewer().rename_dialog().is_none());
}

// ---- 완전 삭제 ----

/// 완전 삭제 확인 창이 충분히 그려지도록(확정을 받기 시작하도록) 프레임을 돌린다.
fn arm_confirm(h: &mut Harness) {
    for _ in 0..=tailview_core::CONFIRM_ARM_FRAMES {
        h.frame();
    }
    assert!(h.app.viewer().confirm_armed());
}

/// 보안 H1: 확인 창을 보지 못한 확정(같은 프레임·그려지기 전·연 키를 쥔 채)은 지우지 않는다.
#[test]
fn a_permanent_confirm_that_arrives_with_or_right_after_the_open_key_deletes_nothing() {
    let (_dir, a, mut h) = two_files("files-erase-h1");
    // 한 프레임에 Shift+Delete, Shift+Enter가 함께.
    let mut events = tap(egui::Key::Delete, shift());
    events.extend(tap(egui::Key::Enter, shift()));
    h.frame_events(events);
    assert!(a.is_file(), "한 프레임 안의 확정은 무시된다");
    // 그려지기 전의 Shift+Enter도 지우지 않는다(초점이 취소 버튼이라 창은 닫힐 수 있다 — 안전한 쪽).
    h.frame_events(tap(egui::Key::Enter, shift()));
    assert!(a.is_file(), "그려지기 전의 확정은 무시된다");
    assert!(!h.app.viewer().confirm_armed());
    // 다시 열면 처음부터: 위험 버튼은 충분히 그려지기 전에는 눌리지 않는다.
    h.app.run(Command::DeletePermanent);
    h.click_text(text(Lang::Ko, MsgKey::ButtonDeletePermanent));
    assert!(a.is_file() && !h.app.viewer().fileop_running());
    h.app.run(Command::DeleteCancel);
    h.app.run(Command::DeletePermanent);
    // 충분히 그려진 뒤에는 안내 줄이 보이고 Shift+Enter가 통한다.
    arm_confirm(&mut h);
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::DeletePermanentKeys)),
        "{:?}",
        h.texts
    );
    h.frame_events(tap(egui::Key::Enter, shift()));
    wait_op(&mut h);
    assert!(!a.exists());
}

#[test]
fn permanent_delete_defaults_to_cancel_and_only_shift_enter_confirms() {
    let (dir, a, mut h) = two_files("files-erase");
    h.app.run(Command::DeletePermanent);
    arm_confirm(&mut h);
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::DeletePermanentTitle)),
        "{:?}",
        h.texts
    );
    // Enter는 취소다.
    h.frame_events(tap(egui::Key::Enter, NONE));
    h.frame();
    assert!(h.app.viewer().pending_delete().is_none());
    assert!(a.is_file(), "Enter로는 지워지지 않는다");
    h.app.run(Command::DeletePermanent);
    arm_confirm(&mut h);
    h.frame_events(tap(egui::Key::Enter, shift()));
    wait_op(&mut h);
    assert!(!a.exists(), "Shift+Enter로 지웠다");
    assert!(dir.0.join("b.png").is_file());
    h.until("다음 사진", |h| {
        h.app.viewer().display_name().as_deref() == Some("b.png")
    });
}

#[test]
fn permanent_delete_button_confirms_with_the_mouse() {
    let (_dir, a, mut h) = two_files("files-erase-mouse");
    h.app.run(Command::DeletePermanent);
    arm_confirm(&mut h);
    h.click_text(text(Lang::Ko, MsgKey::ButtonDeletePermanent));
    wait_op(&mut h);
    assert!(!a.exists());
}

#[derive(Debug)]
struct NoTrashHere;
impl Trasher for NoTrashHere {
    fn trash(&self, _: &Path) -> Result<(), ViewerError> {
        Err(ViewerError::new(ErrorKind::NoTrash, "mock"))
    }
}

#[test]
fn a_location_without_a_trash_asks_again_as_a_permanent_delete_and_never_deletes_by_itself() {
    let (_dir, a, mut h) = two_files("files-notrash");
    h.app.set_trasher(Arc::new(NoTrashHere));
    h.app.run(Command::Delete);
    h.app.run(Command::DeleteConfirm);
    h.frame();
    h.frame();
    assert_eq!(notice(&h), Some(Notice::TrashUnavailable));
    assert!(
        h.app
            .viewer()
            .pending_delete()
            .is_some_and(|c| c.permanent && c.no_trash)
    );
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::DeletePermanentNoTrash)),
        "{:?}",
        h.texts
    );
    assert!(a.is_file(), "휴지통이 없어도 영구 삭제로 대신하지 않는다");
}

// ---- 보관함 ----

#[test]
fn sending_to_a_library_copies_and_moving_goes_to_the_next_picture() {
    let (dir, a, mut h) = two_files("files-lib");
    let lib = Dir::new("files-lib-dest");
    assert!(h.app.viewer.set_library_dir(0, lib.0.clone()));
    h.app.run(Command::LibrarySend(0));
    wait_op(&mut h);
    assert!(
        lib.0.join("a.png").is_file() && a.is_file(),
        "복사: 원본이 남는다"
    );
    // 같은 이름이면 접미사.
    h.app.run(Command::LibrarySend(0));
    wait_op(&mut h);
    assert!(lib.0.join("a (2).png").is_file());
    // 옮기기.
    let mut files = h.app.viewer().file_settings().clone();
    files.library_move = true;
    h.app.viewer.set_file_settings(files);
    h.app.run(Command::LibrarySend(0));
    wait_op(&mut h);
    assert!(!a.exists() && lib.0.join("a (3).png").is_file());
    h.until("다음 사진", |h| {
        h.app.viewer().display_name().as_deref() == Some("b.png")
    });
    assert!(dir.0.join("b.png").is_file());
}

#[test]
fn an_empty_library_slot_asks_for_a_folder_and_the_chosen_folder_finishes_the_send() {
    let (_dir, a, mut h) = two_files("files-lib-empty");
    let lib = Dir::new("files-lib-empty-dest");
    h.app.run(Command::LibrarySend(2));
    assert_eq!(h.app.pending_pick, Some((2, true)), "폴더 대화상자를 요청");
    // 대화상자가 폴더를 고른 것으로 한다.
    h.app.pending_pick = None;
    h.app.set_library(2, lib.0.clone(), true);
    wait_op(&mut h);
    assert!(lib.0.join("a.png").is_file() && a.is_file());
    assert_eq!(
        h.app.viewer().file_settings().library.get(2),
        Some(&Some(lib.0.clone()))
    );
}

#[test]
fn an_unusable_library_folder_is_reported_not_written() {
    let (_dir, _a, mut h) = two_files("files-lib-bad");
    let mut files = FileSettings::default();
    files.library[0] = Some(PathBuf::from("/no/such/tailview-library"));
    h.app.viewer.set_file_settings(files);
    h.app.run(Command::LibrarySend(0));
    h.frame();
    assert_eq!(notice(&h), Some(Notice::LibraryUnavailable(1)));
    assert!(h.has_text(&Notice::LibraryUnavailable(1).message(Lang::Ko)));
    assert!(!h.app.viewer().fileop_running());
    // 고르지 않은 폴더를 UI가 받아도 쓸 수 없으면 저장하지 않는다.
    h.app.set_library(1, PathBuf::from("/no/such/dir"), false);
    assert_eq!(notice(&h), Some(Notice::LibraryUnavailable(2)));
}

#[test]
fn cancelling_a_file_operation_leaves_no_half_written_files() {
    let (_dir, _a, mut h) = two_files("files-cancel");
    let lib = Dir::new("files-cancel-dest");
    assert!(h.app.viewer.set_library_dir(0, lib.0.clone()));
    h.app.run(Command::LibrarySend(0));
    h.app.run(Command::CancelFileOp);
    wait_op(&mut h);
    let names: Vec<String> = std::fs::read_dir(&lib.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    // 끝났거나(최종 이름) 취소됐거나(없음): 임시 파일은 남지 않는다.
    assert!(names.iter().all(|n| n == "a.png"), "{names:?}");
}

// ---- 북마크 ----

#[test]
fn bookmarks_are_saved_listed_with_the_keyboard_opened_removed_and_reloaded() {
    let data = Dir::new("files-bm-data");
    let store = Dir::new("files-bm-store");
    let a = data.png("a.png", 20, 20);
    let b = data.png("b.png", 20, 20);
    let ctx = egui::Context::default();
    let app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        open_args(&a),
        Instant::now(),
        tailview_core::Settings::default(),
        Some(store.0.clone()),
    );
    let mut h = Harness::from_app(ctx, app);
    h.until("열림", |h| h.app.viewer().image().is_some());
    h.app.run(Command::BookmarkToggle);
    assert_eq!(h.app.viewer().bookmarks().len(), 1);
    assert!(store.0.join("bookmarks.txt").is_file(), "바로 저장");
    h.app.open_path(b.clone());
    h.until("b", |h| {
        h.app.viewer().display_name().as_deref() == Some("b.png")
            && h.app.viewer().image().is_some()
    });
    h.app.run(Command::BookmarkToggle);
    assert_eq!(h.app.viewer().bookmarks().len(), 2);
    // 다시 시작해도 남아 있다.
    let ctx2 = egui::Context::default();
    let app2 = ViewerApp::with_settings(
        &ctx2,
        Lang::Ko,
        4096,
        Args::default(),
        Instant::now(),
        tailview_core::Settings::default(),
        Some(store.0.clone()),
    );
    assert_eq!(app2.viewer().bookmarks().len(), 2);
    // 목록 창: 열고(Ctrl+Shift+B) 이름이 보이고, ↓ Enter로 두 번째(= a.png)를 연다.
    h.frame_events(tap(egui::Key::B, cmd_shift()));
    h.frame();
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::BookmarksTitle)),
        "{:?}",
        h.texts
    );
    assert!(h.has_text(text(Lang::Ko, MsgKey::BookmarksHint)));
    assert!(
        h.texts.iter().any(|t| t.starts_with("a.png")),
        "{:?}",
        h.texts
    );
    assert_eq!(h.app.viewer().bookmark_cursor(), Some(0));
    h.frame_events(tap(egui::Key::ArrowDown, NONE));
    assert_eq!(h.app.viewer().bookmark_cursor(), Some(1));
    h.frame_events(tap(egui::Key::Enter, NONE));
    h.until("북마크로 열림", |h| {
        h.app.viewer().display_name().as_deref() == Some("a.png")
            && h.app.viewer().image().is_some()
    });
    assert!(
        h.app.viewer().bookmark_cursor().is_none(),
        "열면 창이 닫힌다"
    );
    // Delete로 지운다.
    h.frame_events(tap(egui::Key::B, cmd_shift()));
    h.frame_events(tap(egui::Key::Delete, NONE));
    assert_eq!(h.app.viewer().bookmarks().len(), 1);
    assert_eq!(
        tailview_core::bookmark::load(&store.0).0.len(),
        1,
        "지운 것도 저장"
    );
    // Esc로 닫는다.
    h.frame_events(tap(egui::Key::Escape, NONE));
    assert!(h.app.viewer().bookmark_cursor().is_none());
}

#[test]
fn a_damaged_bookmarks_file_is_set_aside_and_reported_at_start() {
    let store = Dir::new("files-bm-bad");
    store.write("bookmarks.txt", b"\xff\xfe not utf8");
    let ctx = egui::Context::default();
    let app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        Args::default(),
        Instant::now(),
        tailview_core::Settings::default(),
        Some(store.0.clone()),
    );
    assert_eq!(app.viewer().notice(), Some(&Notice::BookmarksDamaged));
    assert!(app.viewer().bookmarks().is_empty());
    assert!(store.0.join("bookmarks.txt.bak").is_file());
}

#[test]
fn a_bookmark_whose_file_is_gone_says_so() {
    let data = Dir::new("files-bm-gone");
    let a = data.png("a.png", 20, 20);
    let mut h = Harness::open(Lang::Ko, &a);
    h.app.run(Command::BookmarkToggle);
    std::fs::remove_file(&a).unwrap();
    h.app.run(Command::BookmarksToggle);
    h.app.run(Command::BookmarkOpen(None));
    assert_eq!(notice(&h), Some(Notice::BookmarkMissing));
}

// ---- 외부 편집기 ----

fn launch_log(h: &mut Harness) -> Arc<Mutex<Vec<crate::system::LaunchSpec>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    h.app.launcher = Arc::new(move |spec| {
        lock(&sink).push(spec.clone());
        Ok(())
    });
    log
}

fn editor_exe() -> PathBuf {
    std::env::current_exe().unwrap()
}

#[test]
fn an_editor_gets_the_file_as_one_argument_and_without_a_shell() {
    let dir = Dir::new("files-editor");
    let odd = dir.png("a; touch pwned $(x).png", 20, 20);
    let mut h = Harness::open(Lang::Ko, &odd);
    let log = launch_log(&mut h);
    h.app.add_editor(editor_exe());
    assert_eq!(h.app.viewer().file_settings().editors.len(), 1);
    h.app.run(Command::OpenEditor(0));
    h.until("편집기 시작", |_| !lock(&log).is_empty());
    let spec = lock(&log)[0].clone();
    assert_eq!(spec.program, editor_exe());
    assert_eq!(spec.args, vec![odd.clone().into_os_string()], "인자 하나");
    assert!(!dir.0.join("pwned").exists());
}

#[test]
fn an_archive_entry_is_extracted_to_a_private_temp_file_that_close_deletes() {
    let dir = Dir::new("files-editor-zip");
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]))
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    let zip = dir.write(
        "book.zip",
        &super::archive::stored_zip(&[(b"p1.png", &png, 0)]),
    );
    let mut h = Harness::open(Lang::Ko, &zip);
    h.until("압축 안 사진", |h| h.app.viewer().image().is_some());
    let log = launch_log(&mut h);
    h.app.add_editor(editor_exe());
    h.app.run(Command::OpenEditor(0));
    h.until("편집기 시작", |_| !lock(&log).is_empty());
    let spec = lock(&log)[0].clone();
    let temp = PathBuf::from(spec.args.first().unwrap());
    let name = temp.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with("tailview-") && name.ends_with(".png"),
        "{name}"
    );
    assert!(temp.is_file());
    assert!(h.app.is_temp_path(temp.parent().unwrap()));
    h.app.run(Command::Close);
    assert!(!temp.exists(), "닫으면 임시 파일을 지운다");
}

#[test]
fn a_bad_editor_is_refused_when_registered_and_an_unset_slot_says_so() {
    let (dir, _a, mut h) = two_files("files-editor-bad");
    let bat = dir.write("run.bat", b"echo hi");
    h.app.add_editor(bat);
    assert!(
        h.app.viewer().file_settings().editors.is_empty(),
        "셸 스크립트는 등록되지 않는다"
    );
    assert!(matches!(notice(&h), Some(Notice::EditorFailed(_))));
    h.app.run(Command::OpenEditor(0));
    assert_eq!(notice(&h), Some(Notice::EditorNotSet));
}

// ---- 클립보드 ----

#[test]
fn copy_commands_reach_the_clipboard_with_the_right_notice() {
    let (_dir, a, mut h) = two_files("files-clip");
    let log = fake_clip(&mut h, None);
    h.app.run(Command::CopyImage);
    assert_eq!(lock(&log).images, vec![(40, 20)]);
    assert_eq!(notice(&h), Some(Notice::ClipboardCopied(ClipKind::Image)));
    h.app.run(Command::CopyVisible);
    assert_eq!(lock(&log).images.len(), 2);
    assert_eq!(notice(&h), Some(Notice::ClipboardCopied(ClipKind::Visible)));
    h.app.run(Command::CopyFile);
    assert_eq!(lock(&log).files, vec![vec![a.clone()]]);
    assert_eq!(notice(&h), Some(Notice::ClipboardCopied(ClipKind::File)));
    h.app.run(Command::CopyPath);
    assert_eq!(notice(&h), Some(Notice::ClipboardCopied(ClipKind::Path)));
}

#[test]
fn a_failing_clipboard_is_reported_not_swallowed() {
    let (_dir, _a, mut h) = two_files("files-clip-fail");
    h.app.set_clipboard(Box::new(FakeClip {
        log: Arc::default(),
        bitmap: None,
        fail: Some(ErrorKind::Busy),
        panics: false,
    }));
    h.app.run(Command::CopyImage);
    assert_eq!(notice(&h), Some(Notice::ClipboardFailed(ErrorKind::Busy)));
}

#[test]
fn pasting_a_bitmap_opens_it_from_a_private_temp_file_that_exit_deletes() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    let mut rgba = Vec::new();
    for i in 0..(6 * 4) {
        rgba.extend_from_slice(&[i as u8 * 9, 40, 200, 255]);
    }
    fake_clip(&mut h, Some((6, 4, rgba)));
    h.app.run(Command::PasteOpen);
    h.until("붙여넣은 이미지가 열림", |h| {
        h.app.viewer().image().is_some() && !h.app.is_busy()
    });
    let img = h.app.viewer().image().unwrap();
    assert_eq!((img.source_width, img.source_height), (6, 4));
    let Some(tailview_core::SourceId::File { path }) = h.app.viewer().source().cloned() else {
        panic!("임시 파일을 연 것이어야 한다");
    };
    assert!(h.app.is_temp_path(&path), "{path:?}");
    // 기록(최근 폴더)에는 임시 폴더를 남기지 않는다.
    h.frame();
    h.frame();
    assert!(
        !h.app
            .settings()
            .recent
            .iter()
            .any(|p| h.app.is_temp_path(p))
    );
    eframe::App::on_exit(&mut h.app);
    assert!(!path.exists(), "종료하면 임시 파일을 지운다");
}

#[test]
fn hostile_clipboard_bitmaps_are_refused_without_a_huge_allocation() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    for (w, hh, bytes, kind) in [
        (0usize, 4usize, vec![0u8; 16], ErrorKind::Corrupt),
        (70_000, 70_000, vec![0u8; 16], ErrorKind::TooLarge),
        (usize::MAX, 2, vec![0u8; 16], ErrorKind::TooLarge),
        (4, 4, vec![0u8; 8], ErrorKind::Corrupt),
    ] {
        fake_clip(&mut h, Some((w, hh, bytes)));
        h.app.run(Command::PasteOpen);
        h.until("거부 알림", |h| {
            matches!(notice(h), Some(Notice::ClipboardFailed(_)))
        });
        assert_eq!(notice(&h), Some(Notice::ClipboardFailed(kind)), "{w}x{hh}");
        h.app.run(Command::DismissError);
    }
    assert!(h.app.viewer().image().is_none());
}

#[test]
fn pasting_with_nothing_on_the_clipboard_says_so() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    fake_clip(&mut h, None);
    h.app.run(Command::PasteOpen);
    h.until("알림", |h| notice(h).is_some());
    assert_eq!(notice(&h), Some(Notice::ClipboardNoImage));
}

/// 보안 M3: 클립보드 디코더가 패닉해도 앱은 살아 있고 알림이 뜬다(작업 스레드 + catch_unwind).
#[test]
fn a_panicking_clipboard_reader_becomes_a_notice_and_the_app_keeps_running() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app.set_clipboard(Box::new(FakeClip {
        log: Arc::default(),
        bitmap: None,
        fail: None,
        panics: true,
    }));
    h.app.run(Command::PasteOpen);
    h.until("알림", |h| notice(h).is_some());
    assert_eq!(
        notice(&h),
        Some(Notice::ClipboardFailed(ErrorKind::Internal))
    );
    // 다시 붙여넣어도(자물쇠가 오염됐어도) 같은 알림으로 끝난다.
    h.app.run(Command::DismissError);
    h.app.run(Command::PasteOpen);
    h.until("알림", |h| notice(h).is_some());
    assert_eq!(
        notice(&h),
        Some(Notice::ClipboardFailed(ErrorKind::Internal))
    );
    h.frame();
}

/// 붙여넣기는 설정에서 낮춘 한도를 따른다.
#[test]
fn pasting_respects_the_configured_limits() {
    let ctx = egui::Context::default();
    let settings = tailview_core::Settings {
        max_pixels: 16,
        ..tailview_core::Settings::default()
    };
    let app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        Args::default(),
        Instant::now(),
        settings,
        None,
    );
    let mut h = Harness::from_app(ctx, app);
    fake_clip(&mut h, Some((8, 8, vec![9u8; 8 * 8 * 4])));
    h.app.run(Command::PasteOpen);
    h.until("거부", |h| notice(h).is_some());
    assert_eq!(
        notice(&h),
        Some(Notice::ClipboardFailed(ErrorKind::TooLarge))
    );
}

// ---- 보이는 그대로 저장 ----

#[test]
fn save_visible_asks_for_a_name_then_writes_a_png_and_asks_before_replacing() {
    let (dir, a, mut h) = two_files("files-save");
    h.app.run(Command::SaveVisible);
    assert_eq!(h.app.pending_save.as_deref(), Some("a-view.png"));
    h.app.pending_save = None;
    let out = dir.0.join("shot.png");
    h.app.run(Command::SaveVisibleTo {
        path: out.clone(),
        replace: false,
    });
    h.until("저장됨", |h| notice(h) == Some(Notice::ImageSaved));
    let first = std::fs::read(&out).unwrap();
    let decoded = image::load_from_memory(&first).unwrap();
    assert!(decoded.width() > 0 && decoded.height() > 0);
    // 같은 이름: 덮어쓸지 묻고 기본은 취소(Esc도 취소).
    h.app.run(Command::SaveVisibleTo {
        path: out.clone(),
        replace: false,
    });
    h.until("덮어쓰기 확인", |h| h.app.replace_pending());
    h.frame();
    h.frame();
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::ReplaceTitle)),
        "{:?}",
        h.texts
    );
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(!h.app.replace_pending());
    assert_eq!(std::fs::read(&out).unwrap(), first, "취소하면 그대로");
    // 덮어쓰기 버튼.
    h.app.run(Command::SaveVisibleTo {
        path: out.clone(),
        replace: false,
    });
    h.until("덮어쓰기 확인", |h| h.app.replace_pending());
    h.frame();
    h.click_text(text(Lang::Ko, MsgKey::ButtonOverwrite));
    h.until("덮어쓴 뒤", |h| {
        !h.app.replace_pending() && notice(h) == Some(Notice::ImageSaved)
    });
    assert!(image::load_from_memory(&std::fs::read(&out).unwrap()).is_ok());
    // 원본 파일 자리에는 저장하지 않는다.
    let before = std::fs::read(&a).unwrap();
    h.app.run(Command::SaveVisibleTo {
        path: a.clone(),
        replace: true,
    });
    h.frame();
    assert_eq!(notice(&h), Some(Notice::SaveFailed(ErrorKind::SameFile)));
    assert_eq!(std::fs::read(&a).unwrap(), before);
}

// ---- 파일 관리 설정 창 ----

#[test]
fn the_settings_window_opens_with_the_keyboard_closes_with_esc_and_edits_persist() {
    let data = Dir::new("files-set-data");
    let store = Dir::new("files-set-store");
    let a = data.png("a.png", 20, 20);
    let ctx = egui::Context::default();
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        open_args(&a),
        Instant::now(),
        tailview_core::Settings::default(),
        Some(store.0.clone()),
    );
    app.save_delay = Duration::ZERO;
    let mut h = Harness::from_app(ctx, app);
    h.until("열림", |h| h.app.viewer().image().is_some());
    h.frame_events(tap(egui::Key::F, cmd_shift()));
    h.frame();
    h.frame();
    assert!(h.app.viewer().file_settings_open());
    for key in [
        MsgKey::FileSettingsTitle,
        MsgKey::LibrarySection,
        MsgKey::EditorsSection,
        MsgKey::CmdGroupFiles,
    ] {
        assert!(h.has_text(text(Lang::Ko, key)), "{key:?} {:?}", h.texts);
    }
    // 보관함 지정·편집기 등록(대화상자가 고른 값을 넣는다).
    let lib = Dir::new("files-set-lib");
    h.app.set_library(1, lib.0.clone(), false);
    h.app.add_editor(editor_exe());
    h.frame();
    h.frame();
    let saved = tailview_core::load_settings(&store.0);
    assert_eq!(saved.files.library.get(1), Some(&Some(lib.0.clone())));
    assert_eq!(saved.files.editors.len(), 1);
    // 묶기 체크박스는 같은 명령이다.
    assert!(!h.app.viewer().options().group_files);
    h.click_text(text(Lang::Ko, MsgKey::CmdGroupFiles));
    assert!(h.app.viewer().options().group_files);
    // 창이 열려 있는 동안 뒤의 사진은 키로 움직이지 않는다.
    h.frame_events(tap(egui::Key::Delete, NONE));
    assert!(h.app.viewer().pending_delete().is_none());
    h.frame_events(tap(egui::Key::Escape, NONE));
    assert!(!h.app.viewer().file_settings_open());
}

#[test]
fn removing_an_editor_and_clearing_a_library_from_the_window() {
    let (_dir, _a, mut h) = two_files("files-set-remove");
    let lib = Dir::new("files-set-remove-lib");
    h.app.set_library(0, lib.0.clone(), false);
    h.app.add_editor(editor_exe());
    h.app.run(Command::FileSettingsToggle);
    h.frame();
    h.click_text(text(Lang::Ko, MsgKey::LibraryClear));
    assert_eq!(h.app.viewer().file_settings().library.first(), Some(&None));
    h.click_text(text(Lang::Ko, MsgKey::EditorRemove));
    assert!(h.app.viewer().file_settings().editors.is_empty());
}

// ---- 제어 채널 ----

#[cfg(feature = "control")]
#[test]
fn the_control_state_reports_file_management_read_only_and_never_a_path() {
    let (_dir, _a, mut h) = two_files("files-state");
    h.app.run(Command::BookmarkToggle);
    h.app.run(Command::Rename);
    let st = h.app.state_json();
    assert_eq!(st["files"]["window"], "rename");
    assert_eq!(st["files"]["bookmarks"], 1);
    assert_eq!(st["files"]["pending_op"], false);
    assert_eq!(st["files"]["editors"], 0);
    let text = st["files"].to_string();
    assert!(
        !text.contains("tailview-ui-test"),
        "경로가 새어 나간다: {text}"
    );
    // 파일을 바꾸는 명령은 원격에서 거부된다.
    for id in [
        "file.rename",
        "file.rename_apply",
        "file.delete_permanent",
        "file.delete_permanent_confirm",
        "file.library_1",
        "file.op_cancel",
        "bookmark.toggle",
        "bookmark.window",
        "bookmark.remove",
        "file.editor_1",
        "clip.image",
        "clip.paste_open",
        "file.save_visible",
        "file.save_visible_to",
        "file.settings",
        "list.group_files",
    ] {
        let def = tailview_core::command::find_command(id).unwrap_or_else(|| panic!("{id}"));
        assert!(!def.remote_allowed, "{id}는 원격 불가여야 한다");
    }
}

#[test]
fn progress_fraction_is_bounded_and_survives_zero_totals() {
    use crate::app::files::progress_fraction;
    use tailview_core::Progress;
    let p = |bd, bt, sd, st| Progress {
        bytes_done: bd,
        bytes_total: bt,
        steps_done: sd,
        steps_total: st,
    };
    assert_eq!(progress_fraction(&p(0, 0, 0, 0)), 0.0);
    assert!((progress_fraction(&p(50, 100, 0, 3)) - 0.5).abs() < 1e-6);
    assert!((progress_fraction(&p(0, 0, 1, 4)) - 0.25).abs() < 1e-6);
    assert!(progress_fraction(&p(900, 100, 0, 0)) <= 1.0);
}

/// 평가 MED 3: 썸네일 띠를 켠 채 가운데 파일의 이름을 바꾸면(길이·양 끝이 그대로) 새 경로의 썸네일이 요구되어 그려진다.
/// `ListChanged` 효과와 `list_revision` 동기화를 모두 지우면 요구 서명이 그대로라 새 이름은 영영 요구되지 않는다.
#[test]
fn renaming_a_middle_file_with_the_strip_on_requests_the_new_path() {
    let dir = Dir::new("files-thumb-rename");
    dir.png("a.png", 40, 20);
    let b = dir.png("b.png", 40, 20);
    dir.png("c.png", 40, 20);
    let mut h = Harness::open(Lang::Ko, &b);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    h.app.run(Command::ToggleThumbs);
    let id_of = |name: &str| tailview_core::SourceId::File {
        path: dir.0.join(name),
    };
    h.until("옛 이름의 썸네일", |h| {
        h.app.thumbs.has_texture(&id_of("b.png"))
    });
    h.app.run(Command::Rename);
    h.frame();
    h.app.run(Command::RenameApply("bb.png".into()));
    wait_op(&mut h);
    h.until("새 이름의 썸네일이 요구되어 그려짐", |h| {
        h.app.thumbs.has_texture(&id_of("bb.png"))
    });
}

/// 평가 MED 3(기계 수준): 목록이 바뀌었다는 신호는 같은 서명이어도 썸네일 요구를 다시 보내게 한다. 두 경로 — `ListChanged` 효과,
/// 그리고 효과를 놓쳤을 때를 위한 `list_revision` 동기화 — 를 각각 지우면 이 시험이 실패한다.
#[test]
fn a_list_change_signal_makes_the_strip_send_its_demand_again_even_with_the_same_signature() {
    let dir = Dir::new("files-thumb-signal");
    for n in ["a.png", "b.png", "c.png"] {
        dir.png(n, 40, 20);
    }
    let mut h = Harness::open(Lang::Ko, &dir.0.join("b.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    h.app.run(Command::ToggleThumbs);
    h.until("요구를 보냄", |h| h.app.thumbs.sends > 0);
    for _ in 0..3 {
        h.frame();
    }
    let settled = h.app.thumbs.sends;
    h.frame();
    assert_eq!(
        h.app.thumbs.sends, settled,
        "신호가 없으면 같은 서명은 다시 보내지 않는다"
    );
    // (1) 효과 경로.
    h.app.apply(vec![tailview_core::Effect::ListChanged]);
    h.frame();
    assert_eq!(h.app.thumbs.sends, settled + 1, "ListChanged 효과");
    // (2) 효과를 놓친 경로: 코어를 직접 불러 효과를 버린다(`list_revision`만 오른다).
    let rev = h.app.viewer().list_revision();
    let _dropped = h.app.viewer.execute(Command::ToggleGroupFiles);
    assert!(h.app.viewer().list_revision() > rev);
    h.frame();
    assert_eq!(h.app.thumbs.sends, settled + 2, "list_revision 동기화");
}

/// Rust 리뷰 M-5: 붙여넣기 스레드가 클립보드를 쥐고 있으면 UI는 기다리지 않고 "사용 중" 알림을 낸다.
#[test]
fn copying_while_another_thread_holds_the_clipboard_reports_busy_instead_of_blocking() {
    let (_dir, _a, mut h) = two_files("files-clip-busy");
    fake_clip(&mut h, None);
    let shared = Arc::clone(&h.app.clipboard);
    let held = shared.lock().unwrap();
    h.app.run(Command::CopyImage);
    assert_eq!(notice(&h), Some(Notice::ClipboardFailed(ErrorKind::Busy)));
    drop(held);
    h.app.run(Command::CopyImage);
    assert_eq!(notice(&h), Some(Notice::ClipboardCopied(ClipKind::Image)));
}

/// Rust 리뷰 M-7: 클립보드에 쓰다 패닉해도 앱은 살아 있고 알림이 뜬다.
#[test]
fn a_panic_while_writing_the_clipboard_becomes_a_notice() {
    struct PanicsOnSet;
    impl ClipboardPort for PanicsOnSet {
        fn set_image(&mut self, _: &ClipImage) -> Result<(), ViewerError> {
            panic!("OS 클립보드 쓰기 패닉을 흉내 낸다")
        }
        fn set_files(&mut self, _: &[PathBuf]) -> Result<(), ViewerError> {
            panic!("OS 클립보드 쓰기 패닉을 흉내 낸다")
        }
        fn get_image(&mut self) -> Result<RawBitmap, ViewerError> {
            Err(ViewerError::new(ErrorKind::NotFound, "x"))
        }
    }
    let (_dir, _a, mut h) = two_files("files-clip-set-panic");
    h.app.set_clipboard(Box::new(PanicsOnSet));
    h.app.run(Command::CopyImage);
    assert_eq!(
        notice(&h),
        Some(Notice::ClipboardFailed(ErrorKind::Internal))
    );
    h.app.run(Command::CopyFile);
    assert_eq!(
        notice(&h),
        Some(Notice::ClipboardFailed(ErrorKind::Internal))
    );
    h.frame();
}

/// Rust 리뷰 M-3: 작업 스레드가 임시 영역을 쥐고 있으면 닫기는 기다리지 않고 정리를 미룬다가 풀리면 지운다.
#[test]
fn closing_while_the_temp_area_is_busy_defers_the_cleanup_instead_of_blocking() {
    let (_dir, _a, mut h) = two_files("files-temp-busy");
    let temp = Arc::clone(&h.app.temp);
    let file = lock(&temp).write("png", b"x").unwrap();
    {
        let held = lock(&temp);
        h.app.run(Command::Close);
        assert!(h.app.temp_cleanup_pending, "미뤘다");
        assert!(file.exists());
        drop(held);
    }
    h.frame();
    assert!(!h.app.temp_cleanup_pending);
    assert!(!file.exists(), "풀린 뒤 지웠다");
}
