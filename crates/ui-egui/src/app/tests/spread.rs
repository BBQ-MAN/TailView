//! M4b 헤드리스 시험: 두 쪽 보기가 키 → 코어 명령 → 자리 2개 → 그리기 콜백 2개·GPU 예약·상태 줄·설정까지 이어지는지 본다.

use super::archive::{png_bytes, stored_zip};
use super::*;
use tailview_core::{Kind, Settings, ViewMode, ViewOptions, load_settings};

const NONE: egui::Modifiers = egui::Modifiers::NONE;
const SHIFT: egui::Modifiers = egui::Modifiers {
    shift: true,
    ..egui::Modifiers::NONE
};

/// `n`장(`p1.png`…, 30×40 세로로 긴 쪽)의 폴더를 첫 쪽에서 연다.
fn folder(tag: &str, n: u32) -> (Dir, Harness) {
    let dir = Dir::new(&format!("spread-{tag}"));
    for i in 1..=n {
        dir.png(&format!("p{i}.png"), 30, 40);
    }
    let h = Harness::open(Lang::En, &dir.0.join("p1.png"));
    (dir, h)
}

/// 두 쪽이 자리를 잡고(두 장 모두 그려질 수 있고) 일이 끝날 때까지 돌린다.
fn settle_pair(h: &mut Harness) {
    h.until("두 쪽 배치", |h| {
        !h.app.is_busy() && h.app.viewer().layout().len() == 2
    });
    h.frame();
}

fn press(h: &mut Harness, key: egui::Key, mods: egui::Modifiers) {
    h.frame_events(tap(key, mods));
}

#[test]
fn the_t_key_shows_two_pages_as_two_paint_callbacks_and_a_range_in_the_status_line() {
    let (_d, mut h) = folder("basic", 4);
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    h.frame();
    assert_eq!(h.callbacks, 1, "한 장 보기는 그리기 콜백 하나");
    let single_gpu = h.app.budget().used(Kind::Gpu);
    press(&mut h, egui::Key::T, NONE);
    assert_eq!(
        h.app.viewer().state().mode,
        ViewMode::Spread {
            rtl: false,
            cover_alone: false
        }
    );
    settle_pair(&mut h);
    assert_eq!(h.callbacks, 2, "두 쪽은 그리기 콜백 둘");
    assert!(
        h.texts.iter().any(|t| t.contains("1-2 / 4")),
        "상태 줄에 범위: {:?}",
        h.texts
    );
    assert_eq!(
        h.app.budget().used(Kind::Gpu),
        single_gpu * 2,
        "GPU 예약도 두 쪽 몫"
    );
    // 두 자리는 맞닿고 같은 높이다.
    let p = h.app.viewer().layout();
    assert!((p[0].rect.min.x + p[0].rect.size.x - p[1].rect.min.x).abs() < 0.01);
    assert!((p[0].rect.size.y - p[1].rect.size.y).abs() < 0.01);
}

#[test]
fn arrow_keys_turn_one_pair_at_a_time_and_stop_at_the_end() {
    let (_d, mut h) = folder("turn", 5);
    h.until("목록", |h| h.app.viewer().list().len() == 5);
    press(&mut h, egui::Key::T, NONE);
    settle_pair(&mut h);
    press(&mut h, egui::Key::ArrowRight, NONE);
    settle_pair(&mut h);
    assert!(
        h.texts.iter().any(|t| t.contains("3-4 / 5")),
        "{:?}",
        h.texts
    );
    press(&mut h, egui::Key::ArrowRight, NONE);
    h.until("마지막 쪽", |h| {
        !h.app.is_busy() && h.app.viewer().layout().len() == 1
    });
    h.frame();
    assert!(h.texts.iter().any(|t| t.contains("5 / 5")), "{:?}", h.texts);
    assert_eq!(h.callbacks, 1, "혼자 보이는 쪽: 그리기 콜백 하나");
    press(&mut h, egui::Key::ArrowRight, NONE);
    h.frame();
    assert!(h.texts.iter().any(|t| t.contains("5 / 5")), "끝에서 멈춘다");
    press(&mut h, egui::Key::ArrowLeft, NONE);
    settle_pair(&mut h);
    assert!(
        h.texts.iter().any(|t| t.contains("3-4 / 5")),
        "{:?}",
        h.texts
    );
}

#[test]
fn y_reverses_the_reading_direction_and_u_shows_the_cover_alone() {
    let (_d, mut h) = folder("rtl", 4);
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    press(&mut h, egui::Key::T, NONE);
    settle_pair(&mut h);
    let name = |h: &Harness, i: usize| match &h.app.viewer().layout()[i].source {
        SourceId::File { path } => path.file_name().unwrap().to_string_lossy().into_owned(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        (name(&h, 0), name(&h, 1)),
        ("p1.png".into(), "p2.png".into())
    );
    press(&mut h, egui::Key::Y, NONE);
    settle_pair(&mut h);
    assert_eq!(
        (name(&h, 0), name(&h, 1)),
        ("p2.png".into(), "p1.png".into()),
        "오른쪽→왼쪽: 첫 쪽이 오른쪽"
    );
    press(&mut h, egui::Key::U, NONE);
    h.until("표지 혼자", |h| {
        !h.app.is_busy() && h.app.viewer().layout().len() == 1
    });
    assert!(h.app.viewer().options().cover_alone);
    press(&mut h, egui::Key::ArrowRight, NONE);
    settle_pair(&mut h);
    assert!(
        h.texts.iter().any(|t| t.contains("2-3 / 4")),
        "{:?}",
        h.texts
    );
}

#[test]
fn j_and_shift_j_slide_the_pairing_by_one_page() {
    let (_d, mut h) = folder("shift", 6);
    h.until("목록", |h| h.app.viewer().list().len() == 6);
    press(&mut h, egui::Key::T, NONE);
    settle_pair(&mut h);
    press(&mut h, egui::Key::J, NONE);
    settle_pair(&mut h);
    assert!(
        h.texts.iter().any(|t| t.contains("2-3 / 6")),
        "{:?}",
        h.texts
    );
    press(&mut h, egui::Key::J, SHIFT);
    settle_pair(&mut h);
    assert!(
        h.texts.iter().any(|t| t.contains("1-2 / 6")),
        "{:?}",
        h.texts
    );
}

#[test]
fn the_help_lists_the_new_keys_with_their_labels() {
    let (_d, mut h) = folder("help", 3);
    h.until("목록", |h| h.app.viewer().list().len() == 3);
    h.size = egui::vec2(1400.0, 3000.0); // 표 전체가 한 화면에 그려지게
    press(&mut h, egui::Key::F1, NONE);
    let mut last = usize::MAX;
    for _ in 0..120 {
        h.frame();
        if h.texts.len() == last && h.texts.len() > 150 {
            break;
        }
        last = h.texts.len();
    }
    for (label, keys) in [
        ("Two-page view", "T"),
        ("Read right to left", "Y"),
        ("Show the cover alone", "U"),
        ("Shift pairing forward one page", "J"),
        ("Shift pairing back one page", "Shift+J"),
    ] {
        assert!(h.has_text(label), "{label} / {:?}", h.texts);
        assert!(h.has_text(keys), "{keys}");
    }
}

#[test]
fn toggling_the_options_saves_them_and_a_new_app_starts_in_spread_view() {
    let store = Dir::new("spread-store");
    let data = Dir::new("spread-data");
    for i in 1..=3 {
        data.png(&format!("p{i}.png"), 30, 40);
    }
    let ctx = egui::Context::default();
    let mut app = ViewerApp::with_settings(
        &ctx,
        Lang::En,
        4096,
        Args {
            open: Some(data.0.join("p1.png")),
            ..Args::default()
        },
        Instant::now(),
        Settings::default(),
        Some(store.0.clone()),
    );
    app.save_delay = Duration::ZERO;
    let mut h = Harness::from_app(ctx, app);
    h.until("열림", |h| h.app.viewer().image().is_some());
    for k in [egui::Key::T, egui::Key::Y, egui::Key::U] {
        press(&mut h, k, NONE);
    }
    h.frame();
    h.frame();
    let s = load_settings(&store.0);
    assert!(
        s.view.spread && s.view.rtl && s.view.cover_alone,
        "{:?}",
        s.view
    );
    // 새 앱은 저장된 설정으로 두 쪽 보기로 시작한다.
    let ctx = egui::Context::default();
    let app = ViewerApp::with_settings(
        &ctx,
        Lang::En,
        4096,
        Args {
            open: Some(data.0.join("p1.png")),
            ..Args::default()
        },
        Instant::now(),
        s,
        None,
    );
    let mut h2 = Harness::from_app(ctx, app);
    h2.until("열림", |h| h.app.viewer().image().is_some());
    assert_eq!(
        h2.app.viewer().state().mode,
        ViewMode::Spread {
            rtl: true,
            cover_alone: true
        }
    );
    let o: ViewOptions = *h2.app.viewer().options();
    assert!(o.spread && o.rtl && o.cover_alone);
}

#[test]
fn two_pages_open_from_a_cbz_and_page_through_the_archive_in_pairs() {
    let d = Dir::new("spread-cbz");
    let page = png_bytes(&d, 30, 40);
    let names = ["a1.png", "a2.png", "a3.png", "a4.png", "a5.png"];
    let entries: Vec<(&[u8], &[u8], u16)> =
        names.iter().map(|n| (n.as_bytes(), &page[..], 0)).collect();
    let cbz = d.write("book.cbz", &stored_zip(&entries));
    let mut h = Harness::new(Lang::En, Args::default());
    h.app.open_path(cbz);
    h.until("압축 목록", |h| h.app.viewer().list().len() == 5);
    press(&mut h, egui::Key::T, NONE);
    settle_pair(&mut h);
    assert!(h.app.viewer().in_archive());
    assert!(
        h.texts.iter().any(|t| t.contains("1-2 / 5")),
        "{:?}",
        h.texts
    );
    assert_eq!(h.callbacks, 2);
    press(&mut h, egui::Key::ArrowRight, NONE);
    settle_pair(&mut h);
    assert!(
        h.texts.iter().any(|t| t.contains("3-4 / 5")),
        "{:?}",
        h.texts
    );
}

#[test]
fn two_animated_gifs_both_play_and_both_are_painted() {
    let d = Dir::new("spread-gif");
    d.write("a.gif", &portrait_gif(4, 10));
    d.write("b.gif", &portrait_gif(4, 10));
    let mut h = Harness::open(Lang::En, &d.0.join("a.gif"));
    h.until("목록", |h| h.app.viewer().list().len() == 2);
    press(&mut h, egui::Key::T, NONE);
    settle_pair(&mut h);
    h.until("두 장 재생", |h| {
        let v = h.app.viewer();
        v.animation_status().is_some_and(|s| s.frame >= 1)
            && v.partner_animation_status().is_some_and(|s| s.frame >= 1)
    });
    assert_eq!(h.callbacks, 2);
    let v = h.app.viewer();
    assert!(v.animation_status().unwrap().playing && v.partner_animation_status().unwrap().playing);
    // 합산 예산: 링 몫은 캐시 상한(기본 512 MiB)의 1/4 이내.
    assert!(h.app.budget().used(Kind::Cache) <= 128 * 1024 * 1024);
}

#[test]
fn going_back_to_one_page_releases_the_second_texture_and_its_gpu_bytes() {
    let (_d, mut h) = folder("release", 4);
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    h.frame();
    let single = h.app.budget().used(Kind::Gpu);
    press(&mut h, egui::Key::T, NONE);
    settle_pair(&mut h);
    assert_eq!(h.app.budget().used(Kind::Gpu), single * 2);
    press(&mut h, egui::Key::T, NONE);
    h.until("한 장", |h| h.app.viewer().layout().len() == 1);
    h.frame();
    h.frame();
    assert_eq!(
        h.app.budget().used(Kind::Gpu),
        single,
        "둘째 자리 몫을 돌려줬다"
    );
}

#[test]
fn upload_failures_of_both_slots_in_one_frame_are_both_handled() {
    let (_d, mut h) = folder("fail2", 4);
    h.until("목록", |h| h.app.viewer().list().len() == 4);
    press(&mut h, egui::Key::T, NONE);
    settle_pair(&mut h);
    let (lead, partner) = (h.app.image_gen, h.app.second.image_gen);
    assert_ne!(lead, partner);
    // 한 프레임에 두 자리가 모두 실패했다: 뒤에 온 짝의 실패가 리드의 실패(배너)를 덮어쓰면 안 된다.
    *h.app.upload_failure.lock().unwrap() = vec![
        (lead, UploadError::OutOfMemory),
        (partner, UploadError::TooLarge),
    ];
    h.frame();
    assert_eq!(
        h.app.viewer().error().map(|e| e.kind),
        Some(ErrorKind::OutOfMemory),
        "리드 실패는 배너로 남는다"
    );
    assert!(h.app.upload_failure.lock().unwrap().is_empty());
}

/// 프레임 `n`개의 세로로 긴(10×20) GIF(가로로 긴 20×10은 펼침면이라 혼자 보인다).
fn portrait_gif(n: u8, cs: u16) -> Vec<u8> {
    let frames: Vec<image::Frame> = (0..n)
        .map(|i| {
            let px = image::Rgba([i.wrapping_mul(60), 255 - i.wrapping_mul(40), 90, 255]);
            image::Frame::from_parts(
                image::RgbaImage::from_pixel(10, 20, px),
                0,
                0,
                image::Delay::from_numer_denom_ms(u32::from(cs) * 10, 1),
            )
        })
        .collect();
    let mut out = Vec::new();
    {
        let mut enc = image::codecs::gif::GifEncoder::new(&mut out);
        enc.set_repeat(image::codecs::gif::Repeat::Infinite)
            .unwrap();
        enc.encode_frames(frames).unwrap();
    }
    out
}
