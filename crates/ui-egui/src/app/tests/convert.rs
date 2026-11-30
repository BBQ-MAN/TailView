//! 일괄 변환 대화상자(M13b) 시험: 열기·닫기, 안전한 기본값, 실제 변환(출력 생성·원본 불변·진행·요약), 취소(임시 파일 0), 충돌
//! 건너뜀, 오류 항목, 실행 중 닫기 확인, 끌어다 놓기, 설정 기억, 프리셋, 접근성. 임시 파일은 `target/eval-tmp/` 아래에만 둔다.

use super::*;
use crate::app::convert_form::SizeMode;
use crate::app::convert_ui::{Phase, Problem, RowKind};
use crate::app::convert_view::{row_text, summary_lines};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use tailview_core::convert::{ConvertEnv, ConvertOptions, OnExists, OutFormat, Stage, StopReason};
use tailview_core::{Command, Trasher, ViewerError};

const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// `target/eval-tmp/` 아래의 시험 폴더(끝나면 지운다).
struct Eval(PathBuf);

impl Eval {
    fn new(tag: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/eval-tmp");
        let p = root.join(format!("m13b-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }
    fn png(&self, name: &str, w: u32, h: u32) -> PathBuf {
        let mut out = Vec::new();
        RgbaImage::from_fn(w, h, |x, y| {
            image::Rgba([(x * 7) as u8, (y * 5) as u8, 90, 255])
        })
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
        self.write(name, &out)
    }
    /// 압축이 잘 안 되는 큰 그림(변환이 한동안 걸려 취소를 맞출 수 있다).
    fn noise(&self, name: &str, side: u32) -> PathBuf {
        let mut seed = 0x9E37_79B9u32;
        let mut out = Vec::new();
        RgbaImage::from_fn(side, side, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            image::Rgba([
                (seed >> 8) as u8,
                (seed >> 16) as u8,
                (seed >> 24) as u8,
                255,
            ])
        })
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
        self.write(name, &out)
    }
    fn sub(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    /// 폴더 안 파일 이름들(정렬).
    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }
}

impl Drop for Eval {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 휴지통 가짜: 부른 경로를 적고 파일을 지워(옮긴 것처럼) 돌려준다.
#[derive(Debug, Default)]
struct FakeTrash {
    calls: Mutex<Vec<PathBuf>>,
}

impl FakeTrash {
    fn calls(&self) -> Vec<PathBuf> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Trasher for FakeTrash {
    fn trash(&self, path: &Path) -> Result<(), ViewerError> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(path.to_path_buf());
        let _ = std::fs::remove_file(path);
        Ok(())
    }
}

/// `names`를 만들고 첫 파일을 연 뒤 목록이 갖춰질 때까지 돌린 하네스.
fn opened(lang: Lang, d: &Eval, names: &[&str]) -> Harness {
    for n in names {
        d.png(n, 24, 16);
    }
    let mut h = Harness::open(lang, &d.0.join(names[0]));
    let n = names.len();
    h.until("목록", |h| h.app.viewer().list().len() == n);
    h
}

fn open_dialog(h: &mut Harness) {
    h.app.run(Command::ConvertOpen);
    // 창은 첫 프레임에 크기를 재고, 줄 바꿈이 자리를 잡을 때까지 몇 프레임 걸린다.
    for _ in 0..4 {
        h.frame();
    }
}

fn finish(h: &mut Harness) {
    h.until("변환 끝", |h| h.app.convert.phase == Phase::Done);
}

/// 첫 쓰기 단계에서 변환을 붙잡는 문: 임시 파일이 만들어진 채 시험이 `release`할 때까지 멈춘다(시간에 기대지 않고 취소·닫기를
/// "진행 중"에 정확히 맞춘다). 시험이 끝나거나 패닉해도 놓아 준다(`Drop`). 10초는 안전 시한일 뿐이다.
struct Hold {
    open: Arc<AtomicBool>,
    reached: Arc<AtomicUsize>,
}

impl Hold {
    fn install(h: &mut Harness) -> Self {
        let hold = Self {
            open: Arc::new(AtomicBool::new(false)),
            reached: Arc::new(AtomicUsize::new(0)),
        };
        let (open, reached) = (Arc::clone(&hold.open), Arc::clone(&hold.reached));
        h.app.convert.env_hook = Some(Box::new(move |mut env: ConvertEnv| {
            let (open, reached) = (Arc::clone(&open), Arc::clone(&reached));
            env.keep_awake = false;
            env.on_stage = Some(Arc::new(move |_, stage| {
                if stage == Stage::Write {
                    reached.fetch_add(1, Ordering::SeqCst);
                    let end = Instant::now() + Duration::from_secs(10);
                    while !open.load(Ordering::SeqCst) && Instant::now() < end {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                }
            }));
            env
        }));
        hold
    }

    /// 어떤 항목이 쓰기 단계에 닿을 때까지 프레임을 돌린다.
    fn wait_reached(&self, h: &mut Harness) {
        let reached = Arc::clone(&self.reached);
        h.until("쓰기 단계 도달", move |_| {
            reached.load(Ordering::SeqCst) > 0
        });
    }

    fn release(&self) {
        self.open.store(true, Ordering::SeqCst);
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.release();
    }
}

fn temp_files(dir: &Path) -> Vec<String> {
    Eval::names(dir)
        .into_iter()
        .filter(|n| n.starts_with(".tailview-tmp"))
        .collect()
}

fn cmd_shift() -> egui::Modifiers {
    egui::Modifiers {
        command: true,
        shift: true,
        ..NONE
    }
}

#[test]
fn the_dialog_opens_with_its_key_and_closes_with_escape_and_the_close_button() {
    let d = Eval::new("open-close");
    let mut h = opened(Lang::Ko, &d, &["a.png", "b.png"]);
    assert!(!h.has_text(text(Lang::Ko, MsgKey::ConvertTitle)));
    h.frame_events(tap(egui::Key::E, cmd_shift()));
    h.frame();
    assert!(h.app.viewer().convert_open());
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::ConvertTitle)),
        "{:?}",
        h.texts
    );
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(!h.app.viewer().convert_open());
    assert!(!h.has_text(text(Lang::Ko, MsgKey::ConvertTitle)));
    // 닫기 버튼.
    open_dialog(&mut h);
    h.click_text(text(Lang::Ko, MsgKey::ButtonClose));
    h.frame();
    assert!(!h.app.viewer().convert_open());
    // 이미지는 이 사이에 바뀌지 않았다.
    assert_eq!(h.app.viewer().display_name().as_deref(), Some("a.png"));
}

#[test]
fn defaults_are_the_safe_values_and_the_trash_is_named_in_the_text() {
    let d = Eval::new("defaults");
    let mut h = opened(Lang::Ko, &d, &["a.png", "b.png", "c.png"]);
    h.size = egui::vec2(900.0, 1500.0); // 긴 옵션 목록이 잘리지 않게 키운다
    open_dialog(&mut h);
    let f = &h.app.convert.form;
    assert_eq!(f.on_exists, OnExists::Skip, "충돌은 건너뜀");
    assert!(!f.delete_source, "원본 삭제 꺼짐");
    assert!(!f.copy_exif && !f.upscale);
    assert_eq!(f.out_dir, None, "원본 옆");
    let o = f.options().expect("기본 옵션은 올바르다");
    assert_eq!(o, ConvertOptions::new(OutFormat::Png));
    // 삭제 칸 옆에 "휴지통"이라고 알린다.
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::ConvertDeleteNote)),
        "{:?}",
        h.texts
    );
    assert!(text(Lang::Ko, MsgKey::ConvertDeleteNote).contains("휴지통"));
    assert!(text(Lang::En, MsgKey::ConvertDeleteNote).contains("trash"));
    // 목록 전체(3장)가 기본 입력이다.
    assert!(h.app.convert.whole_list);
    assert_eq!(h.app.convert.input_count(), 3);
    assert!(h.has_text(&tr(Lang::Ko, MsgKey::ConvertInputTotal, &[("count", "3")])));
}

#[test]
fn a_real_run_writes_outputs_leaves_sources_alone_and_shows_the_summary() {
    let d = Eval::new("run");
    let mut h = opened(Lang::Ko, &d, &["a.png", "b.png", "c.png"]);
    let before: Vec<Vec<u8>> = ["a.png", "b.png", "c.png"]
        .iter()
        .map(|n| std::fs::read(d.sub(n)).unwrap())
        .collect();
    let out = d.sub("out");
    open_dialog(&mut h);
    h.app.convert.form.format = OutFormat::WebP;
    h.app.convert.form.out_dir = Some(out.clone());
    h.click_text(text(Lang::Ko, MsgKey::ConvertStart));
    h.until("진행 표시 또는 끝", |h| {
        h.app.convert.phase != Phase::Setup
    });
    finish(&mut h);
    assert_eq!(Eval::names(&out), ["a.webp", "b.webp", "c.webp"]);
    for (n, want) in ["a.png", "b.png", "c.png"].iter().zip(&before) {
        assert_eq!(&std::fs::read(d.sub(n)).unwrap(), want, "{n} 원본 불변");
    }
    // 출력은 읽힌다.
    let img = image::open(out.join("a.webp")).unwrap();
    assert_eq!((img.width(), img.height()), (24, 16));
    let report = h.app.convert.report.as_ref().unwrap();
    assert_eq!(report.summary().converted, 3);
    assert_eq!((h.app.convert.done, h.app.convert.total), (3, 3));
    h.frame();
    let line = summary_lines(Lang::Ko, &h.app.convert).remove(0);
    assert!(
        line.starts_with("변환 3개 · 건너뜀 0개 · 실패 0개"),
        "{line}"
    );
    assert!(h.has_text(&line), "{:?}", h.texts);
    // 임시 파일이 없다.
    assert!(
        !Eval::names(&out)
            .iter()
            .any(|n| n.starts_with(".tailview-tmp"))
    );
    // 옵션 화면으로 돌아갈 수 있다.
    h.click_text(text(Lang::Ko, MsgKey::ConvertBack));
    assert_eq!(h.app.convert.phase, Phase::Setup);
}

#[test]
fn progress_events_reach_the_dialog_while_it_runs() {
    let d = Eval::new("progress");
    for i in 0..6 {
        d.noise(&format!("n{i}.png"), 400);
    }
    let mut h = Harness::open(Lang::Ko, &d.sub("n0.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 6);
    open_dialog(&mut h);
    h.app.convert.form.out_dir = Some(d.sub("out"));
    h.app.convert.form.format = OutFormat::Bmp;
    h.app.convert_start();
    assert_eq!(h.app.convert.phase, Phase::Running);
    h.frame();
    assert!(
        h.texts.iter().any(|t| t.starts_with("변환 중… ")) || h.app.convert.phase == Phase::Done,
        "{:?}",
        h.texts
    );
    finish(&mut h);
    assert_eq!((h.app.convert.done, h.app.convert.total), (6, 6));
}

#[test]
fn an_existing_output_is_skipped_by_default_and_the_reason_is_listed() {
    let d = Eval::new("skip");
    let mut h = opened(Lang::Ko, &d, &["a.png", "b.png"]);
    let out = d.sub("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("a.webp"), b"mine, do not touch").unwrap();
    open_dialog(&mut h);
    h.app.convert.form.format = OutFormat::WebP;
    h.app.convert.form.out_dir = Some(out.clone());
    h.app.convert_start();
    finish(&mut h);
    assert_eq!(
        std::fs::read(out.join("a.webp")).unwrap(),
        b"mine, do not touch"
    );
    assert!(out.join("b.webp").exists());
    let s = h.app.convert.report.as_ref().unwrap().summary();
    assert_eq!((s.converted, s.skipped), (1, 1));
    h.frame();
    let want = tr(
        Lang::Ko,
        MsgKey::ConvertRowSkipped,
        &[
            ("name", "a.png"),
            ("reason", text(Lang::Ko, MsgKey::SkipExists)),
        ],
    );
    assert!(h.has_text(&want), "{want} / {:?}", h.texts);
}

#[test]
fn rename_policy_keeps_both_files() {
    let d = Eval::new("rename");
    let mut h = opened(Lang::Ko, &d, &["a.png"]);
    let out = d.sub("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("a.webp"), b"mine").unwrap();
    open_dialog(&mut h);
    h.app.convert.form.format = OutFormat::WebP;
    h.app.convert.form.out_dir = Some(out.clone());
    h.app.convert.form.on_exists = OnExists::Rename;
    h.app.convert_start();
    finish(&mut h);
    assert_eq!(std::fs::read(out.join("a.webp")).unwrap(), b"mine");
    assert_eq!(Eval::names(&out).len(), 2, "{:?}", Eval::names(&out));
}

#[test]
fn a_broken_file_is_listed_with_its_reason_and_the_others_still_convert() {
    let d = Eval::new("broken");
    let mut h = opened(Lang::Ko, &d, &["a.png", "c.png"]);
    d.write("b.png", b"\x89PNG\r\n\x1a\nnot really a png");
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    open_dialog(&mut h);
    h.app.convert.form.format = OutFormat::Bmp;
    h.app.convert.form.out_dir = Some(d.sub("out"));
    h.app.convert_start();
    finish(&mut h);
    let s = h.app.convert.report.as_ref().unwrap().summary();
    assert_eq!((s.converted, s.failed), (2, 1));
    h.frame();
    let want = tr(
        Lang::Ko,
        MsgKey::ConvertRowFailed,
        &[
            ("name", "b.png"),
            ("reason", text(Lang::Ko, MsgKey::ReasonCorrupt)),
        ],
    );
    assert!(h.has_text(&want), "{want} / {:?}", h.texts);
    assert_eq!(Eval::names(&d.sub("out")), ["a.bmp", "c.bmp"]);
    // 같은 줄이 영어로도 나온다.
    let rows = &h.app.convert.rows;
    assert_eq!(rows.len(), 1);
    let (idx, kind) = rows[0];
    assert_eq!(kind, RowKind::Failed);
    let (en, bad) = row_text(Lang::En, &h.app.convert, idx, kind).unwrap();
    assert_eq!(en, "Failed: b.png — Damaged file");
    assert!(bad);
}

#[test]
fn cancel_stops_the_run_and_leaves_no_temp_files() {
    let d = Eval::new("cancel");
    for i in 0..4 {
        d.png(&format!("n{i:02}.png"), 16, 12);
    }
    let mut h = Harness::open(Lang::Ko, &d.sub("n00.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    let originals: Vec<Vec<u8>> = (0..4)
        .map(|i| std::fs::read(d.sub(&format!("n{i:02}.png"))).unwrap())
        .collect();
    open_dialog(&mut h);
    let out = d.sub("out");
    h.app.convert.form.out_dir = Some(out.clone());
    h.app.convert.form.format = OutFormat::Tiff;
    let hold = Hold::install(&mut h);
    h.app.convert_start();
    hold.wait_reached(&mut h);
    assert!(
        !temp_files(&out).is_empty(),
        "쓰는 도중에 맞췄다: 임시 파일이 있다"
    );
    h.click_text(text(Lang::Ko, MsgKey::ButtonCancel));
    assert!(h.app.convert.cancelling);
    hold.release();
    finish(&mut h);
    let report = h.app.convert.report.as_ref().unwrap();
    assert_eq!(report.stopped, Some(StopReason::Cancelled));
    assert_eq!(report.summary().cancelled, 4, "모두 쓰기 직전에 멈췄다");
    assert!(temp_files(&out).is_empty(), "{:?}", Eval::names(&out));
    assert!(Eval::names(&out).is_empty(), "끝낸 출력이 없다");
    for (i, want) in originals.iter().enumerate() {
        assert_eq!(
            &std::fs::read(d.sub(&format!("n{i:02}.png"))).unwrap(),
            want
        );
    }
    h.frame();
    assert!(
        summary_lines(Lang::Ko, &h.app.convert)
            .iter()
            .any(|l| l.starts_with("취소했습니다")),
        "{:?}",
        summary_lines(Lang::Ko, &h.app.convert)
    );
}

#[test]
fn closing_while_running_asks_first_and_keep_running_keeps_the_run() {
    let d = Eval::new("close-confirm");
    for i in 0..4 {
        d.png(&format!("n{i}.png"), 16, 12);
    }
    let mut h = Harness::open(Lang::Ko, &d.sub("n0.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    open_dialog(&mut h);
    h.app.convert.form.out_dir = Some(d.sub("out"));
    h.app.convert.form.format = OutFormat::Tiff;
    let hold = Hold::install(&mut h);
    h.app.convert_start();
    hold.wait_reached(&mut h);
    // Esc는 닫지 않고 묻는다.
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(h.app.viewer().convert_open(), "아직 열려 있다");
    assert!(h.app.convert.confirm_close);
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::ConvertCloseTitle)),
        "{:?}",
        h.texts
    );
    assert!(h.has_text(text(Lang::Ko, MsgKey::ConvertCloseBody)));
    // 계속 변환.
    h.click_text(text(Lang::Ko, MsgKey::ConvertKeepRunning));
    h.frame();
    assert!(!h.app.convert.confirm_close);
    assert!(h.app.viewer().convert_open());
    assert_eq!(h.app.convert.phase, Phase::Running, "계속 돈다");
    hold.release();
    finish(&mut h);
    assert_eq!(
        h.app.convert.report.as_ref().unwrap().summary().converted,
        4
    );
}

#[test]
fn cancel_and_close_stops_the_run_closes_the_dialog_and_leaves_no_temp_files() {
    let d = Eval::new("close-cancel");
    for i in 0..4 {
        d.png(&format!("n{i:02}.png"), 16, 12);
    }
    let mut h = Harness::open(Lang::Ko, &d.sub("n00.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    open_dialog(&mut h);
    let out = d.sub("out");
    h.app.convert.form.out_dir = Some(out.clone());
    h.app.convert.form.format = OutFormat::Tiff;
    let hold = Hold::install(&mut h);
    h.app.convert_start();
    hold.wait_reached(&mut h);
    h.app.run(Command::ConvertClose);
    h.frame();
    assert!(h.app.convert.confirm_close && h.app.viewer().convert_open());
    h.click_text(text(Lang::Ko, MsgKey::ConvertCancelAndClose));
    h.frame();
    assert!(!h.app.viewer().convert_open(), "닫혔다");
    // 닫힌 뒤에도 취소가 끝날 때까지 결과를 받는다.
    hold.release();
    finish(&mut h);
    assert!(temp_files(&out).is_empty(), "{:?}", Eval::names(&out));
    assert_eq!(
        h.app.convert.report.as_ref().unwrap().stopped,
        Some(StopReason::Cancelled)
    );
}

#[test]
fn quitting_the_app_cancels_a_running_conversion_and_clears_its_temp_files() {
    let d = Eval::new("shutdown");
    for i in 0..4 {
        d.png(&format!("n{i:02}.png"), 16, 12);
    }
    let mut h = Harness::open(Lang::Ko, &d.sub("n00.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    open_dialog(&mut h);
    let out = d.sub("out");
    h.app.convert.form.out_dir = Some(out.clone());
    h.app.convert.form.format = OutFormat::Tiff;
    let hold = Hold::install(&mut h);
    h.app.convert_start();
    hold.wait_reached(&mut h);
    assert!(!temp_files(&out).is_empty(), "쓰는 도중이다");
    // 종료가 취소를 건 뒤에(200 ms 여유) 문을 연다: 항목들은 쓰기를 마치지 않고 임시 파일을 지운다.
    let open = Arc::clone(&hold.open);
    let opener = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        open.store(true, Ordering::SeqCst);
    });
    h.app.convert_shutdown();
    let _ = opener.join();
    assert!(!h.app.convert.running());
    assert!(temp_files(&out).is_empty(), "{:?}", Eval::names(&out));
    assert!(Eval::names(&out).is_empty(), "끝낸 출력도 없다");
}

#[test]
fn delete_source_goes_to_the_trash_only_when_ticked_and_only_for_converted_files() {
    let d = Eval::new("trash");
    let mut h = opened(Lang::Ko, &d, &["a.png", "b.png"]);
    let trash = Arc::new(FakeTrash::default());
    h.app.set_trasher(Arc::clone(&trash) as Arc<dyn Trasher>);
    // 꺼져 있으면 휴지통을 부르지 않는다.
    open_dialog(&mut h);
    h.app.convert.form.out_dir = Some(d.sub("out1"));
    h.app.convert_start();
    finish(&mut h);
    assert!(trash.calls().is_empty());
    assert!(d.sub("a.png").exists() && d.sub("b.png").exists());
    // 켜면 검증한 항목만 휴지통으로. 출력은 이미 있는 이름이라 건너뛴 항목의 원본은 남는다.
    h.app.run(Command::ConvertClose);
    h.frame();
    open_dialog(&mut h);
    std::fs::create_dir_all(d.sub("out2")).unwrap();
    std::fs::write(d.sub("out2/b.png"), b"mine").unwrap();
    h.app.convert.form.out_dir = Some(d.sub("out2"));
    h.app.convert.form.delete_source = true;
    h.app.convert_start();
    finish(&mut h);
    assert_eq!(trash.calls(), vec![d.sub("a.png")]);
    assert!(d.sub("b.png").exists(), "건너뛴 항목의 원본은 남는다");
    assert_eq!(std::fs::read(d.sub("out2/b.png")).unwrap(), b"mine");
    h.frame();
    assert!(
        summary_lines(Lang::Ko, &h.app.convert)
            .iter()
            .any(|l| l == "원본 1개를 휴지통으로 보냈습니다"),
        "{:?}",
        summary_lines(Lang::Ko, &h.app.convert)
    );
    // 다음에 열면 삭제는 다시 꺼져 있고, 설정에도 남지 않는다.
    h.app.run(Command::ConvertClose);
    h.frame();
    assert!(!h.app.settings().to_text().contains("delete"));
    open_dialog(&mut h);
    assert!(!h.app.convert.form.delete_source);
}

#[test]
fn dropping_files_on_the_open_dialog_adds_inputs_and_does_not_open_them() {
    let d = Eval::new("drop");
    let mut h = opened(Lang::Ko, &d, &["a.png", "b.png"]);
    let other = Eval::new("drop-other");
    let x = other.png("x.png", 10, 10);
    other.png("y.png", 10, 10);
    other.write("notes.txt", b"not an image");
    open_dialog(&mut h);
    assert_eq!(h.app.convert.input_count(), 2);
    let shown = h.app.viewer().display_name();
    // 파일 하나 + 폴더 하나(폴더 안 이미지만 모인다).
    let input = super::nav::drop_event(&[x.clone(), other.0.clone()], NONE);
    h.frame_with(input);
    h.until("모으기 끝", |h| h.app.convert.added.len() == 2);
    assert_eq!(h.app.convert.input_count(), 4, "x.png는 두 번 세지 않는다");
    assert_eq!(h.app.viewer().display_name(), shown, "열지 않았다");
    assert!(h.has_text(&tr(Lang::Ko, MsgKey::ConvertInputAdded, &[("count", "2")])));
    // 비우기.
    h.click_text(text(Lang::Ko, MsgKey::ConvertInputClear));
    assert!(h.app.convert.added.is_empty());
    // 대화상자가 닫혀 있으면 놓은 파일은 평소처럼 열린다.
    h.app.run(Command::ConvertClose);
    h.frame_with(super::nav::drop_event(&[x], NONE));
    h.until("열림", |h| {
        h.app.viewer().display_name().as_deref() == Some("x.png")
    });
}

#[test]
fn only_the_current_file_can_be_chosen_and_an_empty_dialog_cannot_start() {
    let d = Eval::new("current");
    let mut h = opened(Lang::Ko, &d, &["a.png", "b.png"]);
    open_dialog(&mut h);
    h.click_text(text(Lang::Ko, MsgKey::ConvertInputFile));
    assert_eq!(h.app.convert.input_count(), 1);
    h.app.convert.form.out_dir = Some(d.sub("out"));
    h.app.convert_start();
    finish(&mut h);
    assert_eq!(Eval::names(&d.sub("out")), ["a.png"]);
    // 앱에 아무것도 열려 있지 않으면 시작할 수 없다.
    let mut empty = Harness::new(Lang::Ko, Args::default());
    open_dialog(&mut empty);
    assert_eq!(empty.app.convert.input_count(), 0);
    assert!(empty.has_text(text(Lang::Ko, MsgKey::ConvertInputNone)));
    empty.app.convert_start();
    assert_eq!(empty.app.convert.problem, Some(Problem::NoInputs));
    assert_eq!(empty.app.convert.phase, Phase::Setup);
}

#[test]
fn bad_values_are_refused_with_a_reason_and_nothing_starts() {
    let d = Eval::new("bad");
    let mut h = opened(Lang::Ko, &d, &["a.png"]);
    open_dialog(&mut h);
    let f = &mut h.app.convert.form;
    f.size_mode = SizeMode::MaxSide;
    f.max_side = "abc".into();
    h.app.convert_start();
    assert_eq!(h.app.convert.phase, Phase::Setup);
    h.frame();
    assert!(
        h.has_text(text(Lang::Ko, MsgKey::ConvertBadSize)),
        "{:?}",
        h.texts
    );
    let f = &mut h.app.convert.form;
    f.max_side = "100".into();
    f.pad = "-4".into();
    h.app.convert_start();
    h.frame();
    assert!(h.has_text(text(Lang::Ko, MsgKey::ConvertBadPad)));
    let f = &mut h.app.convert.form;
    f.pad.clear();
    f.prefix = "a/b".into();
    h.app.convert_start();
    h.frame();
    assert!(h.has_text(text(Lang::Ko, MsgKey::ConvertBadPrefix)));
    assert!(
        Eval::names(&d.0).iter().all(|n| n.ends_with(".png")),
        "아무것도 쓰지 않았다"
    );
}

#[test]
fn a_missing_parent_of_the_output_folder_is_reported_not_created() {
    let d = Eval::new("outdir");
    let mut h = opened(Lang::Ko, &d, &["a.png"]);
    open_dialog(&mut h);
    h.app.convert.form.out_dir = Some(d.sub("no/such/parent"));
    h.app.convert_start();
    h.until("거부", |h| h.app.convert.problem.is_some());
    assert!(matches!(h.app.convert.problem, Some(Problem::Batch(_))));
    assert_eq!(h.app.convert.phase, Phase::Setup);
    h.frame();
    assert!(
        h.texts
            .iter()
            .any(|t| t.starts_with("변환을 시작하지 못함: ")),
        "{:?}",
        h.texts
    );
    assert!(!d.sub("no").exists());
}

#[test]
fn the_dialog_builds_the_product_environment_with_the_viewers_isolation_and_keep_awake() {
    let d = Eval::new("env");
    let mut h = opened(Lang::Ko, &d, &["a.png"]);
    // 시험 기본 훅을 걷어 내면 제품 환경이 그대로 나온다.
    h.app.convert.env_hook = None;
    let env = h.app.convert_env();
    assert!(env.keep_awake, "도는 동안 화면 보호기를 막는다");
    assert!(env.trasher.is_some());
    #[cfg(any(feature = "svg", feature = "avif"))]
    assert!(matches!(env.isolation, tailview_core::Isolation::Worker(_)));
    #[cfg(not(any(feature = "svg", feature = "avif")))]
    assert!(matches!(env.isolation, tailview_core::Isolation::InProcess));
    // 시험 기본은 화면 보호기를 막지 않는다(진짜 caffeinate를 띄우지 않는다).
    let h2 = opened(Lang::Ko, &Eval::new("env2"), &["a.png"]);
    assert!(!h2.app.convert_env().keep_awake);
}

fn two_frame_gif() -> Vec<u8> {
    use image::codecs::gif::GifEncoder;
    let mut bytes = Vec::new();
    {
        let mut enc = GifEncoder::new(&mut bytes);
        let frames = (0..2u8).map(|i| {
            image::Frame::new(RgbaImage::from_pixel(
                8,
                8,
                image::Rgba([i * 90, 0, 0, 255]),
            ))
        });
        enc.encode_frames(frames).unwrap();
    }
    bytes
}

#[test]
fn deleting_the_source_of_an_animation_is_refused_and_the_reason_is_listed() {
    let d = Eval::new("info-lost");
    let gif = d.write("anim.gif", &two_frame_gif());
    let mut h = Harness::open(Lang::Ko, &gif);
    let trash = Arc::new(FakeTrash::default());
    h.app.set_trasher(Arc::clone(&trash) as Arc<dyn Trasher>);
    open_dialog(&mut h);
    h.app.convert.form.out_dir = Some(d.sub("out"));
    h.app.convert.form.delete_source = true;
    h.app.convert_start();
    finish(&mut h);
    assert!(trash.calls().is_empty(), "휴지통 호출 0회");
    assert!(gif.exists(), "원본 그대로");
    let s = h.app.convert.report.as_ref().unwrap().summary();
    assert_eq!((s.converted, s.trash_failed), (1, 1));
    h.frame();
    for lang in [Lang::Ko, Lang::En] {
        let want = tr(
            lang,
            MsgKey::ConvertRowKept,
            &[
                ("name", "anim.gif"),
                ("reason", text(lang, MsgKey::ReasonInfoLost)),
            ],
        );
        assert!(
            summary_lines(Lang::Ko, &h.app.convert).len() > 1,
            "요약이 있다"
        );
        let rows: Vec<String> = h
            .app
            .convert
            .rows
            .iter()
            .filter_map(|&(i, k)| row_text(lang, &h.app.convert, i, k).map(|r| r.0))
            .collect();
        assert!(rows.contains(&want), "{want} / {rows:?}");
    }
    assert!(h.has_text(&tr(
        Lang::Ko,
        MsgKey::ConvertRowKept,
        &[
            ("name", "anim.gif"),
            ("reason", "변환에서 정보가 사라져 원본을 남김")
        ]
    )));
}

#[cfg(unix)]
#[test]
fn a_write_permission_failure_says_write_permission_not_read_permission() {
    use std::os::unix::fs::PermissionsExt;
    let d = Eval::new("write-denied");
    let mut h = opened(Lang::Ko, &d, &["a.png"]);
    let ro = d.sub("ro");
    std::fs::create_dir_all(&ro).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
    let can_write = std::fs::write(ro.join(".probe"), b"x").is_ok();
    open_dialog(&mut h);
    h.app.convert.form.out_dir = Some(ro.clone());
    h.app.convert_start();
    finish(&mut h);
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
    if can_write {
        return; // 루트로 돌면 권한이 막지 못한다
    }
    h.frame();
    let want = tr(
        Lang::Ko,
        MsgKey::ConvertRowFailed,
        &[
            ("name", "a.png"),
            ("reason", text(Lang::Ko, MsgKey::ReasonWriteDenied)),
        ],
    );
    assert!(h.has_text(&want), "{want} / {:?}", h.texts);
    assert_eq!(text(Lang::Ko, MsgKey::ReasonWriteDenied), "쓸 권한이 없음");
    assert!(text(Lang::En, MsgKey::ReasonWriteDenied).contains("write"));
}

#[test]
fn an_internal_batch_failure_is_shown_as_an_error_not_as_an_empty_success() {
    use crate::app::convert_view::problem_text;
    use tailview_core::convert::BatchError;
    for lang in [Lang::Ko, Lang::En] {
        let t = problem_text(lang, &Problem::Batch(BatchError::Internal));
        assert!(t.contains(text(lang, MsgKey::ReasonInternal)), "{t}");
    }
}

#[test]
fn the_last_options_are_remembered_but_not_the_dangerous_ones() {
    let d = Eval::new("remember");
    let mut h = opened(Lang::Ko, &d, &["a.png"]);
    // 원본 삭제를 켜고 돌리므로 가짜 휴지통을 꽂는다(진짜 사용자 휴지통을 쓰지 않는다).
    let trash = Arc::new(FakeTrash::default());
    h.app.set_trasher(Arc::clone(&trash) as Arc<dyn Trasher>);
    open_dialog(&mut h);
    let f = &mut h.app.convert.form;
    f.format = OutFormat::Jpeg;
    f.quality = 63;
    f.size_mode = SizeMode::MaxSide;
    f.max_side = "20".into();
    f.suffix = "_s".into();
    f.on_exists = OnExists::Overwrite;
    f.delete_source = true;
    f.out_dir = Some(d.sub("out"));
    h.app.convert_start();
    finish(&mut h);
    assert_eq!(
        trash.calls(),
        vec![d.sub("a.png")],
        "켜 둔 삭제는 이번 실행에서만 했다"
    );
    let last = &h.app.settings().convert_last;
    assert_eq!(last.format, OutFormat::Jpeg);
    assert_eq!(last.quality, 63);
    assert_eq!(last.suffix, "_s");
    assert_eq!(last.on_exists, OnExists::Skip, "덮어쓰기는 기억하지 않는다");
    assert!(!last.delete_source);
    // 다시 열면 그 값에서 시작한다(출력 폴더는 매번 원본 옆).
    h.app.run(Command::ConvertClose);
    h.frame();
    open_dialog(&mut h);
    let f = &h.app.convert.form;
    assert_eq!(
        (f.format, f.quality, f.suffix.as_str()),
        (OutFormat::Jpeg, 63, "_s")
    );
    assert_eq!(f.size_mode, SizeMode::MaxSide);
    assert_eq!(f.out_dir, None);
}

#[test]
fn size_presets_are_saved_applied_and_deleted_through_the_settings() {
    let d = Eval::new("preset");
    let mut h = opened(Lang::Ko, &d, &["a.png"]);
    open_dialog(&mut h);
    let f = &mut h.app.convert.form;
    f.size_mode = SizeMode::Box;
    f.width = "800".into();
    f.height = "600".into();
    f.preset_name = "웹용".into();
    h.app.convert_save_preset();
    assert_eq!(h.app.settings().convert_presets.len(), 1);
    assert_eq!(h.app.settings().convert_presets[0].name, "웹용");
    // 같은 이름은 바꾼다(겹치지 않는다).
    let f = &mut h.app.convert.form;
    f.width = "640".into();
    f.preset_name = "웹용".into();
    h.app.convert_save_preset();
    assert_eq!(h.app.settings().convert_presets.len(), 1);
    assert_eq!(h.app.settings().convert_presets[0].width, 640);
    // 적용.
    let f = &mut h.app.convert.form;
    f.size_mode = SizeMode::Keep;
    f.width.clear();
    h.app.convert_apply_preset(0);
    let f = &h.app.convert.form;
    assert_eq!(
        (f.size_mode, f.width.as_str(), f.height.as_str()),
        (SizeMode::Box, "640", "600")
    );
    h.frame();
    assert!(h.has_text("웹용"), "{:?}", h.texts);
    // 크기를 안 줄이는 방식에서는 저장할 수 없다.
    h.app.convert.form.size_mode = SizeMode::Keep;
    h.app.convert.form.preset_name = "x".into();
    h.app.convert_save_preset();
    assert_eq!(h.app.settings().convert_presets.len(), 1);
    assert!(h.app.convert.problem.is_some());
    // 지우기.
    h.app.convert.form.preset_sel = Some(0);
    h.app.convert_delete_preset();
    assert!(h.app.settings().convert_presets.is_empty());
}

#[test]
fn a_preset_actually_resizes_the_output() {
    let d = Eval::new("preset-run");
    d.png("a.png", 40, 20);
    let mut h = Harness::open(Lang::Ko, &d.sub("a.png"));
    h.until("목록", |h| h.app.viewer().list().len() == 1);
    open_dialog(&mut h);
    let f = &mut h.app.convert.form;
    f.size_mode = SizeMode::MaxSide;
    f.max_side = "10".into();
    f.out_dir = Some(d.sub("out"));
    h.app.convert_start();
    finish(&mut h);
    let img = image::open(d.sub("out/a.png")).unwrap();
    assert_eq!((img.width(), img.height()), (10, 5));
}

#[test]
fn english_text_is_used_and_every_dialog_string_comes_from_the_table() {
    let d = Eval::new("english");
    let mut h = opened(Lang::En, &d, &["a.png", "b.png"]);
    h.size = egui::vec2(900.0, 1500.0);
    open_dialog(&mut h);
    assert!(h.has_text(text(Lang::En, MsgKey::ConvertTitle)));
    assert!(h.has_text(text(Lang::En, MsgKey::ConvertStart)));
    assert!(h.has_text(text(Lang::En, MsgKey::ConvertOverwrite)));
    let korean: Vec<_> = h
        .texts
        .iter()
        .filter(|t| t.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c)))
        .collect();
    assert!(korean.is_empty(), "영어 화면에 한글: {korean:?}");
}

#[test]
fn the_dialog_controls_are_named_for_screen_readers_and_reachable_by_keyboard() {
    let d = Eval::new("a11y");
    let mut h = opened(Lang::Ko, &d, &["a.png", "b.png"]);
    // 키보드로 열린다(Ctrl/Cmd+Shift+E).
    h.frame_events(tap(egui::Key::E, cmd_shift()));
    h.frame();
    h.app.convert.form.size_mode = SizeMode::Box;
    h.frame();
    let nodes = super::a11y::tree(&mut h);
    let named = |key: MsgKey| {
        let name = text(Lang::Ko, key);
        nodes.iter().any(|(_, l)| l == name)
    };
    for key in [
        MsgKey::ConvertStart,
        MsgKey::ButtonClose,
        MsgKey::ConvertOutPick,
        MsgKey::ConvertDeleteSource,
        MsgKey::ConvertSkip,
        MsgKey::ConvertRename,
        MsgKey::ConvertUpscale,
        MsgKey::ConvertInputFile,
    ] {
        assert!(named(key), "{key:?}: {nodes:?}");
    }
    for key in [
        MsgKey::ConvertPrefix,
        MsgKey::ConvertSuffix,
        MsgKey::ConvertPad,
        MsgKey::ConvertWidth,
        MsgKey::ConvertHeight,
        MsgKey::ConvertPresetName,
    ] {
        let name = text(Lang::Ko, key);
        assert!(
            nodes
                .iter()
                .any(|(r, l)| *r == egui::Role::TextInput && l == name),
            "{name}: {nodes:?}"
        );
    }
    // 첫 초점은 대화상자 안(입력 라디오)에 있다: 키 입력이 뒤의 그림을 움직이지 않는다.
    let before = h.app.viewer().state().clone();
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    h.frame_events(tap(egui::Key::Plus, NONE));
    assert_eq!(h.app.viewer().state(), &before);
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(!h.app.viewer().convert_open());
}

#[test]
fn the_window_state_is_visible_to_the_overlay_only_while_open() {
    let d = Eval::new("shown");
    let mut h = opened(Lang::Ko, &d, &["a.png"]);
    open_dialog(&mut h);
    assert!(h.app.convert.shown);
    h.app.run(Command::ConvertClose);
    h.frame();
    assert!(!h.app.convert.shown);
}

// ---- 제어 채널(`control` 기능 빌드만) ----

#[cfg(feature = "control")]
mod control {
    use super::*;
    use crate::control::Reply;
    use crate::control::protocol::Request;

    fn set(h: &mut Harness, lines: &str) -> Reply {
        h.app.control_convert(Request::ConvertSet(lines.into()))
    }

    #[test]
    fn requests_are_refused_while_the_dialog_is_closed() {
        let d = Eval::new("ctl-closed");
        let mut h = opened(Lang::Ko, &d, &["a.png"]);
        assert_eq!(set(&mut h, "format=png"), Reply::Rejected("convert_closed"));
        assert_eq!(
            h.app.control_convert(Request::ConvertStart),
            Reply::Rejected("convert_closed")
        );
        assert_eq!(h.app.convert_state_json()["open"], false);
    }

    #[test]
    fn the_state_shows_the_dialog_and_an_end_to_end_run_can_be_driven_remotely() {
        let d = Eval::new("ctl-run");
        let mut h = opened(Lang::Ko, &d, &["a.png", "b.png"]);
        open_dialog(&mut h);
        let st = h.app.convert_state_json();
        assert_eq!(st["open"], true);
        assert_eq!(st["phase"], "setup");
        assert_eq!(st["inputs"], 2);
        assert_eq!(st["form"]["on_exists"], "skip");
        assert_eq!(st["form"]["delete_source"], false);
        let out = d.sub("out");
        let lines = format!(
            "format=webp\nresize=max:12\nsuffix=_s\nout={}",
            out.display()
        );
        assert_eq!(set(&mut h, &lines), Reply::Done);
        assert_eq!(h.app.control_convert(Request::ConvertStart), Reply::Done);
        finish(&mut h);
        let st = h.app.convert_state_json();
        assert_eq!(st["phase"], "done");
        assert_eq!(st["summary"]["converted"], 2);
        assert_eq!(st["items"][0]["name"], "a.png");
        assert_eq!(st["items"][0]["status"], "converted");
        assert_eq!(Eval::names(&out), ["a_s.webp", "b_s.webp"]);
        // 상태에는 경로가 없다.
        let text = st.to_string();
        assert!(!text.contains(d.0.to_string_lossy().as_ref()), "{text}");
    }

    #[test]
    fn a_rejected_set_changes_nothing_not_even_the_lines_before_it() {
        let d = Eval::new("ctl-atomic");
        let mut h = opened(Lang::Ko, &d, &["a.png"]);
        open_dialog(&mut h);
        let before = h.app.convert_state_json();
        for bad in [
            "format=jpeg\nquality=40\nmode=list\nadd=/no/such/x.png\non_exists=overwrite",
            "format=jpeg\nbogus=1",
            "suffix=_x\ndelete_source=true",
            "quality=40\nformat=exe",
        ] {
            assert!(matches!(set(&mut h, bad), Reply::Rejected(_)), "{bad}");
            assert_eq!(h.app.convert_state_json(), before, "{bad}");
            assert!(h.app.convert.added.is_empty(), "{bad}");
        }
        // 모두 통과하면 모두 적용된다.
        assert_eq!(
            set(&mut h, "format=jpeg\nquality=40\nsuffix=_x"),
            Reply::Done
        );
        let st = h.app.convert_state_json();
        assert_eq!(st["form"]["format"], "jpeg");
        assert_eq!(st["form"]["suffix"], "_x");
    }

    #[test]
    fn dangerous_values_cannot_be_switched_on_remotely_and_bad_ones_are_named() {
        let d = Eval::new("ctl-refuse");
        let mut h = opened(Lang::Ko, &d, &["a.png"]);
        open_dialog(&mut h);
        assert_eq!(
            set(&mut h, "delete_source=true"),
            Reply::Rejected("not_allowed")
        );
        assert_eq!(
            set(&mut h, "on_exists=overwrite"),
            Reply::Rejected("not_allowed")
        );
        assert_eq!(set(&mut h, "on_exists=rename"), Reply::Done);
        assert_eq!(set(&mut h, "bogus=1"), Reply::Rejected("unknown_key"));
        assert_eq!(set(&mut h, "format=exe"), Reply::Rejected("bad_value"));
        assert_eq!(set(&mut h, "resize=huge"), Reply::Rejected("bad_value"));
        assert_eq!(
            set(&mut h, "no equals sign"),
            Reply::Rejected("unknown_key")
        );
        let st = h.app.convert_state_json();
        assert_eq!(st["form"]["delete_source"], false);
        assert_eq!(st["form"]["on_exists"], "rename");
    }

    #[test]
    fn a_remote_cancel_stops_the_run_like_the_button() {
        let d = Eval::new("ctl-cancel");
        for i in 0..12 {
            d.noise(&format!("n{i:02}.png"), 700);
        }
        let mut h = Harness::open(Lang::Ko, &d.sub("n00.png"));
        h.until("목록", |h| h.app.viewer().list().len() == 12);
        open_dialog(&mut h);
        let out = d.sub("out");
        let lines = format!("format=tiff\nout={}", out.display());
        assert_eq!(set(&mut h, &lines), Reply::Done);
        h.app.control_convert(Request::ConvertStart);
        assert_eq!(h.app.convert_state_json()["phase"], "running");
        h.app.control_convert(Request::ConvertCancel);
        finish(&mut h);
        let st = h.app.convert_state_json();
        assert_eq!(st["stopped"], "cancelled");
        assert!(
            !Eval::names(&out)
                .iter()
                .any(|n| n.starts_with(".tailview-tmp"))
        );
    }

    #[test]
    fn a_remote_add_goes_through_the_same_collecting_as_a_drop() {
        let d = Eval::new("ctl-add");
        let mut h = opened(Lang::Ko, &d, &["a.png"]);
        let other = Eval::new("ctl-add-other");
        other.png("x.png", 8, 8);
        open_dialog(&mut h);
        assert_eq!(
            set(&mut h, &format!("add={}", other.0.display())),
            Reply::Done
        );
        h.until("모으기", |h| h.app.convert_state_json()["added"] == 1);
        assert_eq!(h.app.convert_state_json()["inputs"], 2);
        assert_eq!(set(&mut h, "clear_added"), Reply::Done);
        assert_eq!(h.app.convert_state_json()["added"], 0);
    }
}
