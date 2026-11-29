//! M7 헤드리스 시험: 키 → 코어 명령 → 메타 서비스(작업 스레드) → 화면 글자. 요약(X)·정보 창(Shift+X)·탭(←→)·검색·복사·지도·두 쪽.

use super::*;
use std::sync::Mutex;
use tailview_core::meta::samples::*;

const NONE: egui::Modifiers = egui::Modifiers::NONE;
const SHIFT: egui::Modifiers = egui::Modifiers {
    shift: true,
    ..egui::Modifiers::NONE
};

fn camera_jpeg(model: &str, gps: bool) -> Vec<u8> {
    let mut ifd = camera_ifd();
    ifd.tags.retain(|(t, _)| *t != 0x0110);
    ifd.tags.push((0x0110, V::ascii(model)));
    if gps {
        ifd.gps = Some(Box::new(gps_ifd("N", [37, 33, 59], "E", [126, 58, 41])));
    }
    jpeg_with_exif(&jpeg_image(40, 30), &ifd, true)
}

fn ai_png() -> Vec<u8> {
    png_with_chunks(
        &png_image(40, 30),
        &[text_chunk("parameters", &webui_parameters())],
    )
}

fn open(dir: &Dir, name: &str, bytes: &[u8]) -> Harness {
    let p = dir.write(name, bytes);
    let mut h = Harness::open(Lang::Ko, &p);
    h.size = egui::vec2(1100.0, 800.0);
    h
}

/// 읽기가 끝나고 글자가 안정될 때까지 돈다(작업 스레드가 Waker를 보낸다).
fn until_text(h: &mut Harness, what: &str, t: &str) {
    h.until(what, |h| h.texts.iter().any(|s| s.contains(t)));
    // egui 창은 크기를 잡는 데 몇 프레임이 걸린다: 자리가 안정된 뒤에 누른다.
    for _ in 0..6 {
        h.frame();
    }
}

#[test]
fn x_toggles_the_corner_summary_with_camera_exposure_and_sizes() {
    let dir = Dir::new("meta-summary");
    let mut h = open(&dir, "a.jpg", &camera_jpeg("X100", false));
    h.frame();
    assert!(!h.app.viewer().meta_summary_on());
    assert!(
        !h.texts.iter().any(|t| t.contains("카메라")),
        "{:?}",
        h.texts
    );
    h.frame_events(tap(egui::Key::X, NONE));
    assert!(h.app.viewer().meta_summary_on());
    until_text(&mut h, "요약", "카메라: ACME X100");
    for want in [
        "촬영 일시: 2026:11:26 14:03:09",
        "노출: 1/250 s  f/2.8  ISO 200  50 mm",
        "크기: 40×30",
        "사진 정보 요약",
    ] {
        assert!(h.has_text(want), "{want} / {:?}", h.texts);
    }
    assert!(h.texts.iter().any(|t| t.starts_with("파일 크기: ")));
    h.frame_events(tap(egui::Key::X, NONE));
    h.frame();
    assert!(
        !h.texts.iter().any(|t| t.contains("카메라")),
        "끄면 사라진다"
    );
}

#[test]
fn summary_says_so_for_a_plain_file_and_the_setting_is_kept() {
    let dir = Dir::new("meta-plain");
    let mut h = open(&dir, "p.png", &png_image(10, 10));
    h.frame_events(tap(egui::Key::X, NONE));
    until_text(
        &mut h,
        "메타 없음",
        "이 파일에는 표시할 메타데이터가 없습니다",
    );
    assert!(
        h.app.settings.view.meta_summary,
        "설정에 반영(저장은 지연 저장 경로)"
    );
}

#[test]
fn shift_x_opens_the_window_with_the_exif_table_and_esc_closes_it() {
    let dir = Dir::new("meta-window");
    let mut h = open(&dir, "a.jpg", &camera_jpeg("X100", true));
    h.frame_events(tap(egui::Key::X, SHIFT));
    assert!(h.app.viewer().meta_open());
    until_text(&mut h, "표", "ISOSpeedRatings");
    for want in [
        "사진 정보",
        "EXIF",
        "XMP",
        "AI 프롬프트",
        "Make",
        "ACME",
        "Model",
        "X100",
        "복사",
        "지도에서 열기",
        "닫기 (Esc)",
    ] {
        assert!(h.has_text(want), "{want} / {:?}", h.texts);
    }
    assert!(
        h.texts.iter().any(|t| t.starts_with("위치: 37.56")),
        "{:?}",
        h.texts
    );
    assert!(h.has_text("제조사 노트: 있음(해석하지 않음)"));
    assert!(
        h.has_text("(해석하지 않음)"),
        "표 안 값도 한국어: {:?}",
        h.texts
    );
    assert!(
        !h.texts.iter().any(|t| t.contains("not interpreted")),
        "{:?}",
        h.texts
    );
    // 열려 있는 동안 이미지 키는 얼어 있다.
    let before = h.app.viewer().state().clone();
    h.frame_events(tap(egui::Key::R, NONE));
    assert_eq!(h.app.viewer().state(), &before);
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(!h.app.viewer().meta_open());
    assert!(!h.has_text("ISOSpeedRatings"));
    h.frame_events(tap(egui::Key::R, NONE));
    assert_ne!(h.app.viewer().state(), &before, "닫으면 다시 받는다");
}

#[test]
fn arrow_keys_switch_tabs_and_the_prompt_tab_splits_a_webui_png() {
    let dir = Dir::new("meta-prompt");
    let mut h = open(&dir, "ai.png", &ai_png());
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "EXIF 없음", "EXIF 없음");
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    h.frame();
    assert_eq!(h.app.viewer().meta_tab(), tailview_core::MetaTab::Xmp);
    assert!(h.has_text("XMP 없음"), "{:?}", h.texts);
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    h.frame();
    for want in [
        "프롬프트",
        "부정 프롬프트",
        "설정",
        "Steps",
        "28",
        "DPM++ 2M Karras",
        "Seed",
        "1234567890",
        "512x768",
    ] {
        assert!(h.has_text(want), "{want} / {:?}", h.texts);
    }
    assert!(
        h.texts
            .iter()
            .any(|t| t.starts_with("a lighthouse on a cliff"))
    );
    assert!(h.has_text("blurry, low quality, watermark"));
    h.frame_events(tap(egui::Key::ArrowLeft, NONE));
    h.frame_events(tap(egui::Key::ArrowLeft, NONE));
    h.frame();
    assert_eq!(h.app.viewer().meta_tab(), tailview_core::MetaTab::Exif);
}

#[test]
fn clicking_a_tab_selects_it() {
    let dir = Dir::new("meta-click");
    let mut h = open(&dir, "ai.png", &ai_png());
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "탭", "AI 프롬프트");
    // 메타를 읽는 중에는 창이 작다가 읽고 나면 커진다: 다 읽은 뒤에 눌러야 탭 자리가 안 옮겨 간다.
    h.until("메타 읽기 끝", |h| {
        h.app.viewer().meta_states().iter().all(|(_, s)| {
            matches!(
                s,
                Some(tailview_core::MetaState::Ready(_) | tailview_core::MetaState::Failed(_))
            )
        })
    });
    h.click_text("AI 프롬프트");
    h.frame();
    assert_eq!(h.app.viewer().meta_tab(), tailview_core::MetaTab::Prompt);
    // 탭을 바꾼 뒤 레이아웃이 자리 잡을 때까지(release에서 12번에 한 번 빗나갔다) 돌고 누른다.
    for _ in 0..4 {
        h.frame();
    }
    h.click_text("EXIF");
    h.frame();
    assert_eq!(h.app.viewer().meta_tab(), tailview_core::MetaTab::Exif);
}

#[test]
fn the_search_box_filters_tag_rows() {
    let dir = Dir::new("meta-filter");
    let mut h = open(&dir, "a.jpg", &camera_jpeg("X100", false));
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "표", "ISOSpeedRatings");
    let all = h.app.meta.rows_shown;
    assert!(all > 10, "{all}");
    h.app.meta.filter = "iso".into();
    h.frame();
    assert_eq!(h.app.meta.rows_shown, 1);
    assert!(
        h.has_text("ISOSpeedRatings") && !h.has_text("Make"),
        "{:?}",
        h.texts
    );
    h.app.meta.filter = "nothing-matches".into();
    h.frame();
    assert_eq!(h.app.meta.rows_shown, 0);
    // 창을 닫으면 검색어도 비워진다.
    h.frame_events(tap(egui::Key::Escape, NONE));
    h.frame();
    assert!(h.app.meta.filter.is_empty());
}

#[test]
fn typing_in_the_search_box_does_not_trigger_commands() {
    let dir = Dir::new("meta-typing");
    let mut h = open(&dir, "a.jpg", &camera_jpeg("X100", false));
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "표", "ISOSpeedRatings");
    // 검색 칸을 눌러 초점을 준다.
    h.click_text("검색");
    h.frame();
    let at = h
        .text_pos
        .iter()
        .find(|(t, _)| t == "태그 이름·값으로 거르기")
        .map(|(_, p)| *p);
    if let Some(p) = at {
        let click = |pressed| egui::Event::PointerButton {
            pos: p + egui::vec2(4.0, 4.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: NONE,
        };
        h.frame_events(vec![
            egui::Event::PointerMoved(p + egui::vec2(4.0, 4.0)),
            click(true),
        ]);
        h.frame_events(vec![click(false)]);
    }
    assert!(
        h.ctx.text_edit_focused(),
        "검색 칸에 초점이 있어야 이 시험이 의미가 있다"
    );
    // 초점이 있는 동안 Shift+X나 X를 눌러도 창은 닫히지 않는다.
    h.frame_events(tap(egui::Key::X, SHIFT));
    h.frame_events(tap(egui::Key::X, NONE));
    assert!(h.app.viewer().meta_open());
    assert!(!h.app.viewer().meta_summary_on());
}

#[test]
fn ctrl_c_copies_the_current_tab_and_says_so() {
    let dir = Dir::new("meta-copy");
    let mut h = open(&dir, "a.jpg", &camera_jpeg("X100", true));
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "표", "ISOSpeedRatings");
    assert!(h.app.meta.copied.is_none());
    h.frame_events(tap(egui::Key::C, egui::Modifiers::COMMAND));
    h.frame();
    assert!(h.app.meta.copied.is_some());
    assert!(h.has_text("복사했습니다"), "{:?}", h.texts);
    // XMP 탭은 비어 있어 복사할 것이 없다.
    h.app.meta.copied = None;
    h.frame_events(tap(egui::Key::ArrowRight, NONE));
    h.frame_events(tap(egui::Key::C, egui::Modifiers::COMMAND));
    assert!(h.app.meta.copied.is_none());
}

#[test]
fn the_map_button_launches_the_fixed_template_url_and_never_anything_else() {
    let dir = Dir::new("meta-map");
    let mut h = open(&dir, "a.jpg", &camera_jpeg("X100", true));
    let launched: Arc<Mutex<Vec<crate::system::LaunchSpec>>> = Arc::default();
    let sink = Arc::clone(&launched);
    h.app.launcher = Arc::new(move |spec| {
        sink.lock().unwrap().push(spec.clone());
        Ok(())
    });
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "버튼", "지도에서 열기");
    h.click_text("지도에서 열기");
    h.frame();
    let calls = launched.lock().unwrap().clone();
    if cfg!(any(target_os = "macos", windows)) {
        assert_eq!(calls.len(), 1, "{calls:?}");
        let arg = calls[0].args[0].to_string_lossy().into_owned();
        assert!(
            arg.starts_with("https://www.openstreetmap.org/?mlat=37.56"),
            "{arg}"
        );
        assert_eq!(calls[0].args.len(), 1, "URL 하나만 인자로 간다");
    } else {
        assert!(calls.is_empty(), "이 OS에는 지도 열기가 없다");
        assert!(h.app.viewer().notice().is_some());
    }
}

#[test]
fn the_map_button_is_absent_without_gps() {
    let dir = Dir::new("meta-nomap");
    let mut h = open(&dir, "a.jpg", &camera_jpeg("X100", false));
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "표", "ISOSpeedRatings");
    assert!(!h.has_text("지도에서 열기"));
    h.frame_events(tap(egui::Key::G, SHIFT));
    assert!(
        h.app.viewer().notice().is_none(),
        "위치가 없으면 키도 아무 일 없다"
    );
}

#[test]
fn two_page_spread_shows_both_files_side_by_side() {
    let dir = Dir::new("meta-spread");
    dir.write("a.jpg", &camera_jpeg("LEFTCAM", false));
    dir.write("b.jpg", &camera_jpeg("RIGHTCAM", true));
    let mut h = Harness::open(Lang::Ko, &dir.0.join("a.jpg"));
    h.size = egui::vec2(1300.0, 800.0);
    h.until("목록", |h| h.app.viewer().list().len() == 2);
    h.frame_events(tap(egui::Key::T, NONE));
    h.until("짝", |h| h.app.viewer().meta_sources().len() == 2);
    h.frame_events(tap(egui::Key::X, SHIFT));
    h.until("두 파일", |h| {
        h.has_text("LEFTCAM") && h.has_text("RIGHTCAM")
    });
    assert!(h.has_text("a.jpg") && h.has_text("b.jpg"), "{:?}", h.texts);
    // 위치는 둘째 파일에만 있다: 지도 버튼은 하나.
    assert_eq!(h.texts.iter().filter(|t| *t == "지도에서 열기").count(), 1);
}

#[test]
fn the_english_ui_uses_the_message_table() {
    let dir = Dir::new("meta-en");
    let p = dir.write("a.jpg", &camera_jpeg("X100", false));
    let mut h = Harness::open(Lang::En, &p);
    h.size = egui::vec2(1100.0, 800.0);
    h.frame_events(tap(egui::Key::X, SHIFT));
    h.until("영어", |h| {
        h.has_text("Photo info") && h.has_text("ISOSpeedRatings")
    });
    for want in [
        "AI prompt",
        "Copy",
        "Close (Esc)",
        "Search",
        "(not interpreted)",
    ] {
        assert!(h.has_text(want), "{want} / {:?}", h.texts);
    }
    assert!(
        !h.texts.iter().any(|t| t.contains("MakerNote,")),
        "{:?}",
        h.texts
    );
}

#[test]
fn a_hostile_file_shows_a_note_instead_of_crashing() {
    let dir = Dir::new("meta-hostile");
    let bad = jpeg_with_app1(&jpeg_image(40, 30), b"Exif\0\0II*\0\xff\xff\xff\xffgarbage");
    let mut h = open(&dir, "bad.jpg", &bad);
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "알림", "EXIF 블록이 있으나 읽을 수 없습니다");
    assert!(
        !h.has_text("EXIF 없음"),
        "읽을 수 없다는 알림과 모순되는 '없음' 줄은 숨긴다: {:?}",
        h.texts
    );
}

#[test]
fn closing_the_file_while_the_window_is_open_keeps_the_app_alive() {
    let dir = Dir::new("meta-close");
    let mut h = open(&dir, "a.jpg", &camera_jpeg("X100", false));
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "표", "ISOSpeedRatings");
    h.frame_events(tap(egui::Key::W, egui::Modifiers::COMMAND));
    h.frame();
    h.frame();
    assert!(h.app.viewer().source().is_none());
}

fn jpeg_with_thumbnail(thumb: Vec<u8>) -> Vec<u8> {
    let mut ifd = camera_ifd();
    ifd.thumbnail = Some(thumb);
    jpeg_with_exif(&jpeg_image(40, 30), &ifd, true)
}

#[test]
fn the_embedded_thumbnail_becomes_a_small_texture_and_an_absurd_one_does_not() {
    let dir = Dir::new("meta-thumb");
    let mut h = open(&dir, "ok.jpg", &jpeg_with_thumbnail(jpeg_image(400, 300)));
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "표", "ISOSpeedRatings");
    let tex: Vec<_> = h.app.meta.thumbs.values().flatten().collect();
    assert_eq!(tex.len(), 1, "작은 썸네일은 텍스처가 된다");
    let side = tex[0].size()[0].max(tex[0].size()[1]);
    assert!(side <= 192, "미리보기는 줄어 있다: {side}");

    // 16384x16 선언 썸네일: 풀지도 텍스처를 만들지도 않고 창은 정상.
    let mut h = open(
        &dir,
        "big.jpg",
        &jpeg_with_thumbnail(jpeg_solid(16_384, 16)),
    );
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "표", "ISOSpeedRatings");
    assert!(
        h.texts.iter().any(|t| t.starts_with("내장 썸네일")),
        "{:?}",
        h.texts
    );
    assert!(h.app.meta.thumbs.values().all(Option::is_none));
}

#[test]
fn a_start_tab_request_selects_that_tab_in_a_bounded_number_of_steps() {
    let dir = Dir::new("meta-pending-tab");
    let mut h = open(&dir, "ai.png", &ai_png());
    h.app.meta.pending_tab = Some(tailview_core::MetaTab::Prompt);
    h.frame();
    assert!(h.app.viewer().meta_open());
    assert_eq!(h.app.viewer().meta_tab(), tailview_core::MetaTab::Prompt);
    assert!(h.app.meta.pending_tab.is_none());
}

#[test]
fn the_info_window_names_the_format_of_a_tiff_and_a_png() {
    let dir = Dir::new("meta-format");
    // image 인코더로 만든 TIFF(IFD가 그림 뒤에 있다)를 연다: "형식: TIFF"가 크기 줄과 함께 보인다.
    let tiff = {
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            40,
            30,
            image::Rgb([9, 9, 9]),
        ));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Tiff).unwrap();
        out.into_inner()
    };
    let mut h = open(&dir, "a.tif", &tiff);
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "정보 창", "형식: TIFF");
    assert!(h.has_text("크기: 40×30"), "{:?}", h.texts);
    let dir = Dir::new("meta-format-png");
    let mut h = open(&dir, "b.png", &ai_png());
    h.frame_events(tap(egui::Key::X, SHIFT));
    until_text(&mut h, "정보 창", "형식: PNG");
}

#[test]
fn the_open_dialog_filter_lists_every_core_extension() {
    // 대화상자 필터는 코어의 확장자 목록을 그대로 쓴다(한 곳에서만 정의).
    assert!(tailview_core::IMAGE_EXTENSIONS.contains(&"tif"));
    assert!(tailview_core::IMAGE_EXTENSIONS.contains(&"exr"));
}
