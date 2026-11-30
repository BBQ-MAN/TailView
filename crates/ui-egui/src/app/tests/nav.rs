//! M2b 헤드리스 시험: 폴더 탐색 표시, 삭제 확인 대화, 놓기, 전체 화면·커서, 파일 관리자·새 창, GPU 예약.
//! 프레임을 직접 돌리므로 창·GPU 없이 "화면에 그려진 글자"와 상태로 단언한다.

use super::*;
use std::io;
use std::sync::Mutex;
use tailview_core::{CURSOR_HIDE_AFTER, Kind, Notice, SortKey, Trasher, new_window_args};

const NONE: egui::Modifiers = egui::Modifiers::NONE;

#[derive(Debug, Default)]
struct MockTrash {
    calls: Mutex<Vec<PathBuf>>,
    fail: Option<ErrorKind>,
}

impl Trasher for MockTrash {
    fn trash(&self, path: &Path) -> Result<(), ViewerError> {
        if let Ok(mut c) = self.calls.lock() {
            c.push(path.to_path_buf());
        }
        match self.fail {
            Some(kind) => Err(ViewerError::new(kind, "mock")),
            None => Ok(()),
        }
    }
}

impl MockTrash {
    fn calls(&self) -> Vec<PathBuf> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }
}

#[derive(Debug)]
struct Dropped(PathBuf);
impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("unused".into())
    }
}

pub(super) fn drop_event(paths: &[PathBuf], mods: egui::Modifiers) -> egui::RawInput {
    egui::RawInput {
        dropped_files: paths
            .iter()
            .map(|p| Arc::new(Dropped(p.clone())) as Arc<dyn egui::DroppedFile + Send + Sync>)
            .collect(),
        // 보조키는 이 이벤트로 전해진다(다음 변경 전까지 유지).
        events: vec![egui::Event::ModifiersChanged(mods)],
        ..Default::default()
    }
}

/// 이름마다 크기가 다른 PNG를 만들고 `open`을 연 뒤 폴더 목록이 다 찰 때까지 돌린 하네스.
fn listed(tag: &str, names: &[&str], open: &str) -> (Dir, Harness, Arc<MockTrash>) {
    let d = Dir::new(tag);
    for (i, n) in names.iter().enumerate() {
        d.png(n, 8 + 4 * i as u32, 8);
    }
    let mut h = Harness::open(Lang::Ko, &d.0.join(open));
    let n = names.len();
    h.until("폴더 목록", |h| h.app.viewer().list().len() == n);
    let trash = Arc::new(MockTrash::default());
    h.app.set_trasher(Arc::clone(&trash) as Arc<dyn Trasher>);
    (d, h, trash)
}

/// 삭제 키를 눌러 확인 대화를 띄운다. 모달은 첫 프레임에 크기를 재므로(egui 크기 재기 패스) 한 프레임 더 돈다.
fn press_delete(h: &mut Harness) {
    h.frame_events(tap(egui::Key::Delete, NONE));
    h.frame();
}

fn status(h: &Harness) -> Option<&String> {
    h.texts.iter().find(|t| t.contains(" / "))
}

#[test]
fn opening_a_file_lists_its_folder_in_the_background_and_shows_name_position_sort_and_title() {
    let (_d, mut h, _) = listed(
        "m2b-status",
        &["a.png", "c.png", "사진 10.png"],
        "사진 10.png",
    );
    h.frame();
    assert!(
        h.has_text("사진 10.png   3 / 3   이름 오름차순"),
        "{:?}",
        h.texts
    );
    // 제목줄에는 이름 뒤에 크기 정보가 붙는다(#D5, 정확한 형식은 options 시험).
    let title = h.last_title.clone().unwrap_or_default();
    assert!(
        title.starts_with("사진 10.png (16×8, ")
            && title.ends_with(&format!(" - 꼬리보기 {}", tailview_core::version())),
        "{title}"
    );
}

#[test]
fn the_status_line_follows_the_language() {
    let d = Dir::new("m2b-status-en");
    let a = d.png("a.png", 8, 8);
    d.png("b.png", 9, 9);
    let mut h = Harness::open(Lang::En, &a);
    h.until("list", |h| h.app.viewer().list().len() == 2);
    h.frame();
    assert!(
        h.has_text("a.png   1 / 2   Name ascending"),
        "{:?}",
        h.texts
    );
}

#[test]
fn arrow_keys_home_end_and_shift_arrows_move_through_the_folder_and_stop_at_the_ends() {
    let names: Vec<String> = (1..=25).map(|i| format!("img{i}.png")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let (_d, mut h, _) = listed("m2b-keys", &refs, "img1.png");
    let at = |h: &Harness| h.app.viewer().display_name().unwrap_or_default();
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    assert_eq!(at(&h), "img2.png");
    h.frame_events(tap(egui::Key::ArrowLeft, NONE));
    h.frame_events(tap(egui::Key::ArrowLeft, NONE));
    assert_eq!(at(&h), "img1.png", "처음에서 멈춘다");
    h.frame_events(tap(egui::Key::ArrowRight, egui::Modifiers::SHIFT));
    assert_eq!(at(&h), "img11.png", "10장 단위");
    h.frame_events(tap(egui::Key::End, NONE));
    assert_eq!(at(&h), "img25.png");
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    assert_eq!(at(&h), "img25.png", "끝에서 순환하지 않는다");
    h.frame_events(tap(egui::Key::Home, NONE));
    assert_eq!(at(&h), "img1.png");
    assert!(
        h.has_text("img1.png   1 / 25   이름 오름차순"),
        "{:?}",
        h.texts
    );
    let title = h.last_title.clone().unwrap_or_default();
    assert!(
        title.starts_with("img1.png (")
            && title.ends_with(&format!(" - 꼬리보기 {}", tailview_core::version())),
        "{title}"
    );
}

#[test]
fn flipping_shows_the_next_image_once_it_is_decoded() {
    let (_d, mut h, _) = listed("m2b-flip", &["a.png", "b.png", "c.png"], "a.png");
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    h.until("다음 사진", |h| {
        !h.app.viewer().is_loading() && h.app.viewer().image().is_some_and(|i| i.source_width == 12)
    });
}

#[test]
fn sort_keys_change_the_sort_shown_in_the_status_line() {
    let (_d, mut h, _) = listed("m2b-sort", &["a.png", "b.png", "c.png"], "a.png");
    let alt = egui::Modifiers::ALT;
    h.frame_events(tap(egui::Key::Num3, alt));
    assert!(h.has_text("a.png   1 / 3   크기 오름차순"), "{:?}", h.texts);
    h.frame_events(tap(egui::Key::Num0, alt));
    assert!(h.has_text("a.png   3 / 3   크기 내림차순"), "{:?}", h.texts);
    h.frame_events(tap(egui::Key::Num2, alt));
    assert!(
        status(&h).is_some_and(|s| s.contains("날짜 내림차순")),
        "{:?}",
        h.texts
    );
    h.frame_events(tap(egui::Key::Num1, alt));
    assert!(
        status(&h).is_some_and(|s| s.contains("이름 내림차순")),
        "{:?}",
        h.texts
    );
    assert_eq!(h.app.viewer().list().sort().key, SortKey::Name);
}

#[test]
fn delete_key_opens_a_korean_confirmation_that_names_the_file_and_escape_cancels_it() {
    let (d, mut h, trash) = listed("m2b-del-cancel", &["a.png", "b.png"], "b.png");
    press_delete(&mut h);
    assert!(h.app.viewer().pending_delete().is_some());
    assert!(h.has_text("휴지통으로 보낼까요?"), "{:?}", h.texts);
    assert!(
        h.texts
            .iter()
            .any(|t| t.contains("‘b.png’") && t.contains("휴지통으로 옮깁니다")),
        "{:?}",
        h.texts
    );
    assert!(h.has_text("삭제") && h.has_text("취소"), "{:?}", h.texts);
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(h.app.viewer().pending_delete().is_none());
    assert!(!h.has_text("휴지통으로 보낼까요?"));
    assert!(trash.calls().is_empty(), "취소하면 휴지통을 부르지 않는다");
    assert!(d.0.join("b.png").exists());
}

#[test]
fn enter_confirms_hands_the_exact_path_to_the_trash_and_moves_on() {
    let (d, mut h, trash) = listed("m2b-del-ok", &["a.png", "b.png", "c.png"], "b.png");
    h.frame_events(tap(egui::Key::Delete, NONE));
    h.frame_events(tap(egui::Key::Enter, NONE));
    assert_eq!(trash.calls(), vec![d.0.join("b.png")]);
    assert_eq!(
        h.app.viewer().display_name().as_deref(),
        Some("c.png"),
        "삭제 뒤 다음 파일"
    );
    assert!(h.app.viewer().pending_delete().is_none() && h.app.viewer().notice().is_none());
    h.frame();
    assert!(!h.has_text("휴지통으로 보낼까요?"));
}

#[test]
fn the_delete_button_confirms_and_the_cancel_button_cancels_with_the_mouse() {
    let (d, mut h, trash) = listed("m2b-del-mouse", &["a.png", "b.png"], "a.png");
    press_delete(&mut h);
    h.click_text("취소");
    assert!(h.app.viewer().pending_delete().is_none() && trash.calls().is_empty());
    press_delete(&mut h);
    h.click_text("삭제");
    assert_eq!(trash.calls(), vec![d.0.join("a.png")]);
}

#[test]
fn a_click_outside_the_dialog_cancels_and_never_confirms_the_delete() {
    let (d, mut h, trash) = listed("m2b-del-backdrop", &["a.png", "b.png"], "a.png");
    press_delete(&mut h);
    assert!(h.app.viewer().pending_delete().is_some());
    let outside = egui::pos2(4.0, 4.0);
    let button = |pressed| egui::Event::PointerButton {
        pos: outside,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: NONE,
    };
    h.frame_events(vec![egui::Event::PointerMoved(outside)]);
    h.frame_events(vec![button(true)]);
    h.frame_events(vec![button(false)]);
    h.frame();
    assert!(trash.calls().is_empty(), "바깥 클릭은 삭제가 아니다");
    assert!(d.0.join("a.png").exists());
    assert!(
        h.app.viewer().pending_delete().is_none(),
        "바깥 클릭은 취소"
    );
}

#[test]
fn a_failed_trash_shows_an_error_banner_and_never_falls_back_to_permanent_delete() {
    let d = Dir::new("m2b-del-fail");
    let a = d.png("a.png", 8, 8);
    let mut h = Harness::open(Lang::Ko, &a);
    let trash = Arc::new(MockTrash {
        fail: Some(ErrorKind::Io),
        ..MockTrash::default()
    });
    h.app.set_trasher(Arc::clone(&trash) as Arc<dyn Trasher>);
    h.frame_events(tap(egui::Key::Delete, NONE));
    h.frame_events(tap(egui::Key::Enter, NONE));
    h.frame();
    assert_eq!(trash.calls().len(), 1);
    assert!(a.exists(), "파일은 그대로");
    assert!(h.has_text("삭제하지 못함: 읽기 오류"), "{:?}", h.texts);
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(
        !h.has_text("삭제하지 못함: 읽기 오류"),
        "Esc로 알림을 닫는다"
    );
}

#[test]
fn a_file_changed_behind_the_dialog_cancels_the_delete_with_a_notice() {
    let (d, mut h, trash) = listed("m2b-del-changed", &["a.png", "b.png"], "a.png");
    h.frame_events(tap(egui::Key::Delete, NONE));
    d.write("a.png", b"different size now");
    h.frame_events(tap(egui::Key::Enter, NONE));
    h.frame();
    assert!(trash.calls().is_empty());
    assert!(
        h.has_text("파일이 바뀌어 삭제를 취소했습니다"),
        "{:?}",
        h.texts
    );
}

#[test]
fn the_dialog_does_not_block_the_ui_thread_background_work_keeps_landing_behind_it() {
    let d = Dir::new("m2b-del-nonblock");
    d.png("a.png", 8, 8);
    d.png("b.png", 9, 9);
    let b = d.png("c.png", 10, 10);
    // 파일 하나만 열린 상태(디코드 직후)에서 바로 대화를 띄운다. 폴더 목록 스레드가 끝나도 프레임이 돌아 반영된다.
    let mut h = Harness::new(
        Lang::Ko,
        Args {
            open: Some(b),
            ..Args::default()
        },
    );
    let trash = Arc::new(MockTrash::default());
    h.app.set_trasher(Arc::clone(&trash) as Arc<dyn Trasher>);
    h.until("디코드", |h| h.app.viewer().image().is_some());
    h.frame_events(tap(egui::Key::Delete, NONE));
    assert!(h.app.viewer().pending_delete().is_some());
    h.until("대화가 떠 있는 동안 폴더 목록", |h| {
        h.app.viewer().list().len() == 3
    });
    assert!(h.app.viewer().pending_delete().is_some());
    assert!(h.has_text("휴지통으로 보낼까요?"));
}

#[test]
fn closing_the_dialog_returns_keyboard_focus_to_the_canvas() {
    let (_d, mut h, _) = listed("m2b-focus", &["a.png", "b.png"], "a.png");
    h.frame_events(tap(egui::Key::Delete, NONE));
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    h.frame();
    // 대화가 닫힌 뒤 키가 다시 캔버스(명령)에 닿는다.
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("b.png"));
    let canvas_focused = h.ctx.memory(|m| m.focused().is_some());
    assert!(canvas_focused, "캔버스가 초점을 되찾는다");
}

#[test]
fn a_normal_drop_of_several_files_replaces_the_list_and_shift_drop_appends() {
    let (_d, mut h, _) = listed("m2b-drop-base", &["a.png", "b.png", "c.png"], "a.png");
    let other = Dir::new("m2b-drop-other");
    let x = other.png("x.png", 20, 20);
    let y = other.png("y.png", 21, 21);
    let z = other.png("z.png", 22, 22);
    // Shift+놓기: 현재 목록에 더한다(현재 파일 유지).
    h.frame_with(drop_event(std::slice::from_ref(&z), egui::Modifiers::SHIFT));
    h.until("추가", |h| h.app.viewer().list().len() == 4);
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("a.png"));
    // 일반 놓기: 새 목록, 첫 파일을 연다.
    h.frame_with(drop_event(&[y.clone(), x.clone()], NONE));
    h.until("교체", |h| h.app.viewer().list().len() == 2);
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("x.png"));
    h.until("디코드", |h| {
        h.app.viewer().image().is_some_and(|i| i.source_width == 20)
    });
    h.frame();
    assert!(h.has_text("x.png   1 / 2   이름 오름차순"), "{:?}", h.texts);
}

#[test]
fn dropping_non_images_or_missing_files_changes_nothing() {
    let (d, mut h, _) = listed("m2b-drop-bad", &["a.png", "b.png"], "a.png");
    let txt = d.write("notes.txt", b"x");
    h.frame_with(drop_event(
        &[txt, PathBuf::from("/no/such/p.png")],
        egui::Modifiers::SHIFT,
    ));
    for _ in 0..20 {
        h.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(h.app.viewer().list().len(), 2);
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("a.png"));
}

#[test]
fn a_single_dropped_file_opens_and_its_folder_becomes_the_list() {
    let (_d, mut h, _) = listed("m2b-drop-one", &["a.png", "b.png"], "a.png");
    let other = Dir::new("m2b-drop-one-other");
    other.png("p.png", 30, 30);
    let q = other.png("q.png", 31, 31);
    h.frame_with(drop_event(&[q], NONE));
    h.until("새 폴더", |h| {
        h.app.viewer().display_name().as_deref() == Some("q.png")
            && h.app.viewer().list().len() == 2
    });
}

#[test]
fn subfolder_key_rescans_with_the_option_in_the_background() {
    let d = Dir::new("m2b-sub");
    let a = d.png("a.png", 8, 8);
    std::fs::create_dir_all(d.0.join("sub")).unwrap();
    d.png("sub/b.png", 9, 9);
    let mut h = Harness::open(Lang::Ko, &a);
    h.until("목록", |h| h.app.viewer().list().len() == 1);
    h.frame_events(tap(egui::Key::S, NONE));
    h.until("하위 폴더 포함", |h| h.app.viewer().list().len() == 2);
    assert!(h.app.viewer().includes_subfolders());
}

#[test]
fn an_unreadable_folder_shows_a_scan_failed_notice() {
    let mut h = Harness::new(Lang::Ko, Args::default());
    h.app
        .run(Command::Open(PathBuf::from("/no/such/tailview-dir/x.png")));
    h.until("알림", |h| {
        matches!(h.app.viewer().notice(), Some(Notice::ScanFailed(_)))
    });
    assert!(
        h.texts.iter().any(|t| t.starts_with("폴더를 읽지 못함: ")),
        "{:?}",
        h.texts
    );
}

#[test]
fn fullscreen_toggles_the_window_and_the_cursor_hides_after_the_idle_time() {
    let (_d, mut h, _) = listed("m2b-full", &["a.png", "b.png"], "a.png");
    h.frame_events(tap(egui::Key::F11, NONE));
    assert_eq!(h.fullscreen_cmd, Some(true));
    assert!(h.app.viewer().fullscreen().is_active());
    h.frame();
    assert_ne!(h.cursor, egui::CursorIcon::None, "들어온 직후엔 보인다");
    assert!(
        h.repaint_after <= CURSOR_HIDE_AFTER,
        "{:?}: 숨길 때를 위해 다시 그리기를 예약",
        h.repaint_after
    );
    std::thread::sleep(CURSOR_HIDE_AFTER + Duration::from_millis(150));
    h.frame();
    assert_eq!(h.cursor, egui::CursorIcon::None, "움직임이 없으면 숨는다");
    h.frame_events(vec![pointer(egui::pos2(100.0, 100.0))]);
    h.frame_events(vec![pointer(egui::pos2(120.0, 110.0))]);
    assert_ne!(h.cursor, egui::CursorIcon::None, "움직이면 다시 보인다");
    h.frame_events(tap(egui::Key::Escape, NONE));
    assert_eq!(h.fullscreen_cmd, Some(false), "Esc로 나온다");
    assert!(!h.app.viewer().fullscreen().is_active());
}

#[test]
fn the_cursor_is_never_hidden_outside_fullscreen() {
    let (_d, mut h, _) = listed("m2b-nofull", &["a.png", "b.png"], "a.png");
    // 디코드·스캔이 끝나며 작업 스레드가 UI를 깨우면(repaint 0) 그 프레임은 지나가길 기다린다. 커서 숨김용 예약이
    // 전체 화면 밖에서도 남아 있다면 예약 시간이 계속 유한이라 여기서 시간 초과로 실패한다.
    h.until("깨움이 가라앉음", |h| {
        h.repaint_after == Duration::MAX
    });
    assert_ne!(h.cursor, egui::CursorIcon::None);
    assert!(
        h.app
            .viewer()
            .time_until_cursor_hide(Instant::now())
            .is_none()
    );
}

type Recorded = Arc<Mutex<Vec<crate::system::LaunchSpec>>>;

fn recording_launcher(h: &mut Harness, result: fn() -> io::Result<()>) -> Recorded {
    let rec: Recorded = Arc::default();
    let sink = Arc::clone(&rec);
    h.app.launcher = Arc::new(move |spec| {
        if let Ok(mut v) = sink.lock() {
            v.push(spec.clone());
        }
        result()
    });
    rec
}

#[test]
fn reveal_and_new_window_launch_other_programs_without_a_shell_using_the_core_arguments() {
    let (d, mut h, _) = listed("m2b-launch", &["-a.png", "b.png"], "-a.png");
    let rec = recording_launcher(&mut h, || Ok(()));
    let cmd_shift = egui::Modifiers {
        command: true,
        shift: true,
        ..NONE
    };
    h.frame_events(tap(egui::Key::R, cmd_shift));
    h.frame_events(tap(egui::Key::N, egui::Modifiers::COMMAND));
    let got = rec.lock().map(|v| v.clone()).unwrap_or_default();
    let path = d.0.join("-a.png");
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got.first().cloned(), crate::system::reveal_spec(&path));
    let exe = std::env::current_exe().unwrap();
    assert_eq!(
        got.get(1).cloned(),
        Some(crate::system::new_window_spec(exe, new_window_args(&path)))
    );
    assert!(h.app.viewer().notice().is_none());
}

#[test]
fn a_launch_failure_becomes_a_notice_banner() {
    let (_d, mut h, _) = listed("m2b-launch-fail", &["a.png", "b.png"], "a.png");
    recording_launcher(&mut h, || Err(io::Error::from(io::ErrorKind::NotFound)));
    h.frame_events(tap(egui::Key::N, egui::Modifiers::COMMAND));
    h.frame();
    assert!(
        h.has_text("다른 프로그램을 시작하지 못함: 파일을 찾을 수 없음"),
        "{:?}",
        h.texts
    );
}

#[test]
fn the_texture_bytes_are_reserved_as_gpu_memory_for_the_shown_image_and_released_on_close() {
    let d = Dir::new("m2b-gpu");
    let p = d.png("a.png", 40, 20);
    let mut h = Harness::open(Lang::Ko, &p);
    h.frame();
    let budget = Arc::clone(h.app.budget());
    assert_eq!(budget.used(Kind::Gpu), 40 * 20 * 4);
    h.frame_events(tap(egui::Key::W, egui::Modifiers::COMMAND));
    h.frame();
    assert_eq!(budget.used(Kind::Gpu), 0, "닫으면 놓는다");
}

#[test]
fn the_previous_texture_stays_reserved_until_the_frame_after_the_new_one_is_uploaded() {
    // listed가 만드는 크기: a.png 8x8, b.png 12x8.
    let (_d, mut h, _) = listed("m2b-gpu-prev", &["a.png", "b.png"], "a.png");
    h.until("다음 장 미리 디코드", |h| {
        h.app.viewer().cache_len() >= 2
    });
    let budget = Arc::clone(h.app.budget());
    let a_bytes = budget.used(Kind::Gpu);
    assert!(a_bytes > 0);
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    let b_bytes = h.app.slots[0].gpu.as_ref().map_or(0, |r| r.bytes());
    assert!(b_bytes > 0 && b_bytes != a_bytes, "{a_bytes} {b_bytes}");
    assert_eq!(
        budget.used(Kind::Gpu),
        a_bytes + b_bytes,
        "업로드가 도는 프레임에는 옛 텍스처 몫도 아직 장치에 있다"
    );
    h.frame();
    assert_eq!(
        budget.used(Kind::Gpu),
        b_bytes,
        "다음 프레임에 옛 몫을 놓는다"
    );
}

#[test]
fn closing_releases_the_cpu_copy_of_the_shown_image_as_well() {
    let d = Dir::new("m2b-cpu-copy");
    let p = d.png("a.png", 40, 20);
    let mut h = Harness::open(Lang::Ko, &p);
    h.frame();
    let weak = h.app.slots[0]
        .shown
        .as_ref()
        .map(Arc::downgrade)
        .expect("보이는 이미지");
    h.frame_events(tap(egui::Key::W, egui::Modifiers::COMMAND));
    h.frame();
    assert!(weak.upgrade().is_none(), "닫으면 CPU 사본도 남지 않는다");
}

#[test]
fn the_screen_side_follows_the_viewport_with_a_floor_a_cap_and_the_device_limit() {
    use crate::app::screen_side_for_view;
    // min(장치 한도·16384, max(2048, 뷰포트 물리 픽셀 긴 변 × 1.5)) — D-40: 6144 상한은 없어졌다(TileGrid).
    assert_eq!(screen_side_for_view(16384, 2560.0), 3840);
    assert_eq!(screen_side_for_view(16384, 6000.0), 9000, "6144 상한 없음");
    assert_eq!(screen_side_for_view(u32::MAX, 20_000.0), 16384, "상한");
    assert_eq!(screen_side_for_view(16384, 100.0), 2048, "바닥");
    assert_eq!(screen_side_for_view(3000, 6000.0), 3000, "장치 한도");
    assert_eq!(screen_side_for_view(1000, 100.0), 1000);
    assert_eq!(screen_side_for_view(0, 100.0), 1, "한도 0이어도 0은 아니다");
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0] {
        assert_eq!(screen_side_for_view(16384, bad), 2048, "{bad}");
    }
}

#[test]
fn a_big_image_is_decoded_at_the_window_size_not_at_the_device_limit() {
    // 하네스 창은 800x600 점(배율 1): 목표 한 변 = max(2048, 1200) = 2048(장치 한도 4096보다 작다).
    let d = Dir::new("m2b-screen-side");
    let p = d.png("big.png", 3000, 1500);
    let h = Harness::open(Lang::Ko, &p);
    let image = h.app.viewer().image().expect("열렸다");
    assert_eq!(
        (image.width, image.source_width),
        (2048, 3000),
        "화면 크기로 줄여 연다"
    );
}

#[test]
fn human_sizes_use_binary_units_with_one_decimal() {
    use crate::app::dialog::format_size;
    assert_eq!(format_size(0), "0 B");
    assert_eq!(format_size(1023), "1023 B");
    assert_eq!(format_size(1024), "1.0 KB");
    assert_eq!(format_size(1536), "1.5 KB");
    assert_eq!(format_size(1_258_291), "1.2 MB");
    assert_eq!(format_size(5 * 1024 * 1024 * 1024), "5.0 GB");
    assert_eq!(format_size(u64::MAX).split(' ').next_back(), Some("GB"));
}
