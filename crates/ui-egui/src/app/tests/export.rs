//! M11b(D-197): `Display` 모드에서 복사·저장은 sRGB 픽셀을 내보내고, 섬네일은 화면에 올릴 때만 모니터 색공간으로 바뀐다.
//! 계산 정확도는 코어 시험(`color_tests`)이 증명한다. 여기는 앱 전체 길(설정 → 서비스 → 캐시 → 복사·저장·섬네일 텍스처)이
//! 연결돼 있는지 본다. 모니터 프로파일은 시험 안에서 손으로 만든다(UI 크레이트는 `moxcms`를 직접 쓰지 않는다).

use super::*;
use crate::clip::{ClipboardPort, RawBitmap};
use std::sync::Mutex;
use tailview_core::{ClipImage, ColorMode, Command, Notice, Settings, ViewerError};

/// 감마 `gamma`의 sRGB 원색 행렬형 RGB 모니터 프로파일(ICC v2 장치 프로파일). TRC가 sRGB 곡선과 달라 변환이 눈에 띈다.
fn gamma_profile(gamma: f64) -> Vec<u8> {
    let fixed = |v: f64| ((v * 65536.0).round() as i32).to_be_bytes();
    let xyz = |x: f64, y: f64, z: f64| {
        let mut t = b"XYZ \0\0\0\0".to_vec();
        for v in [x, y, z] {
            t.extend_from_slice(&fixed(v));
        }
        t
    };
    let mut curv = b"curv\0\0\0\0".to_vec();
    curv.extend_from_slice(&1u32.to_be_bytes());
    curv.extend_from_slice(&((gamma * 256.0).round() as u16).to_be_bytes());
    curv.extend_from_slice(&[0, 0]); // 4바이트 맞춤
    // sRGB 원색(D50 순응)과 D50 백색점.
    let tags: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"wtpt", xyz(0.9642, 1.0, 0.8249)),
        (b"rXYZ", xyz(0.4360, 0.2225, 0.0139)),
        (b"gXYZ", xyz(0.3851, 0.7169, 0.0971)),
        (b"bXYZ", xyz(0.1431, 0.0606, 0.7141)),
        (b"rTRC", curv.clone()),
        (b"gTRC", curv.clone()),
        (b"bTRC", curv),
    ];
    let table_len = 4 + tags.len() * 12;
    let mut body = Vec::new();
    let mut table = (tags.len() as u32).to_be_bytes().to_vec();
    for (sig, data) in &tags {
        table.extend_from_slice(*sig);
        table.extend_from_slice(&((128 + table_len + body.len()) as u32).to_be_bytes());
        table.extend_from_slice(&(data.len() as u32).to_be_bytes());
        body.extend_from_slice(data);
    }
    let mut head = vec![0u8; 128];
    let total = (128 + table_len + body.len()) as u32;
    head[0..4].copy_from_slice(&total.to_be_bytes());
    head[8..12].copy_from_slice(&0x0210_0000u32.to_be_bytes());
    head[12..16].copy_from_slice(b"mntr");
    head[16..20].copy_from_slice(b"RGB ");
    head[20..24].copy_from_slice(b"XYZ ");
    head[36..40].copy_from_slice(b"acsp");
    head[68..72].copy_from_slice(&fixed(0.9642));
    head[72..76].copy_from_slice(&fixed(1.0));
    head[76..80].copy_from_slice(&fixed(0.8249));
    [head, table, body].concat()
}

/// 모니터 프로파일 파일을 쓰고 `Display`(또는 `mode`)로 설정한 앱. 열린 이미지는 (10, 200, 30) 단색 PNG와 같은 폴더의 한 장 더.
fn app(tag: &str, mode: ColorMode) -> (Dir, Harness) {
    let dir = Dir::new(tag);
    let icc = dir.write("monitor.icc", &gamma_profile(1.8));
    let a = dir.png("a.png", 40, 20);
    dir.png("b.png", 40, 20);
    let mut settings = Settings::default();
    let mut view = settings.view_options();
    view.color_mode = mode;
    settings.set_view_options(&view);
    settings.display_profile = Some(icc);
    let ctx = egui::Context::default();
    let app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        Args {
            open: Some(a),
            ..Args::default()
        },
        Instant::now(),
        settings,
        None,
    );
    let mut h = Harness::from_app(ctx, app);
    h.until("목록", |h| {
        h.app.viewer().scanning().is_none() && h.app.viewer().list().len() == 2
    });
    h.until("디코드 끝", |h| !h.app.is_busy());
    (dir, h)
}

const ORIGINAL: [u8; 4] = [10, 200, 30, 255];

fn near(a: [u8; 4], b: [u8; 4], tol: u8) -> bool {
    a.iter().zip(&b).all(|(x, y)| x.abs_diff(*y) <= tol)
}

/// 화면에 쓰이는 첫 픽셀(캐시된 이미지 = 모니터 색공간일 수 있다).
fn shown_pixel(h: &Harness) -> [u8; 4] {
    let img = h.app.viewer().image().unwrap();
    img.still().unwrap().rgba8_at(0, 0).unwrap()
}

#[derive(Default)]
struct Log(Vec<ClipImage>);

struct Recorder(Arc<Mutex<Log>>);

impl ClipboardPort for Recorder {
    fn set_image(&mut self, image: &ClipImage) -> Result<(), ViewerError> {
        self.0.lock().unwrap().0.push(image.clone());
        Ok(())
    }
    fn set_files(&mut self, _: &[PathBuf]) -> Result<(), ViewerError> {
        Ok(())
    }
    fn get_image(&mut self) -> Result<RawBitmap, ViewerError> {
        Err(ViewerError::new(ErrorKind::NotFound, "fake"))
    }
}

fn record(h: &mut Harness) -> Arc<Mutex<Log>> {
    let log = Arc::new(Mutex::new(Log::default()));
    h.app.set_clipboard(Box::new(Recorder(Arc::clone(&log))));
    log
}

#[test]
fn display_mode_copy_and_save_export_the_original_srgb_pixels() {
    let (dir, mut h) = app("m11b-display", ColorMode::Display);
    // 시험이 의미 있으려면 화면용 픽셀은 모니터 색공간으로 바뀌어 있어야 한다.
    assert!(!near(shown_pixel(&h), ORIGINAL, 8), "{:?}", shown_pixel(&h));
    let log = record(&mut h);
    h.app.run(Command::CopyImage);
    h.app.run(Command::CopyVisible);
    for img in &log.lock().unwrap().0 {
        let got = img.pixel(0, 0).unwrap();
        assert!(near(got, ORIGINAL, 2), "복사: {got:?}");
    }
    assert_eq!(log.lock().unwrap().0.len(), 2);
    let out = dir.0.join("shot.png");
    h.app.run(Command::SaveVisibleTo {
        path: out.clone(),
        replace: false,
    });
    h.until("저장됨", |h| {
        h.app.viewer().notice().copied() == Some(Notice::ImageSaved)
    });
    let saved = image::open(&out).unwrap().to_rgba8();
    let px = saved.get_pixel(0, 0).0;
    assert!(near(px, ORIGINAL, 2), "저장: {px:?}");
}

#[test]
fn srgb_mode_copy_and_save_are_untouched_even_with_a_monitor_profile_configured() {
    let (dir, mut h) = app("m11b-srgb", ColorMode::Srgb);
    assert_eq!(shown_pixel(&h), ORIGINAL);
    let log = record(&mut h);
    h.app.run(Command::CopyImage);
    assert_eq!(log.lock().unwrap().0[0].pixel(0, 0), Some(ORIGINAL));
    let out = dir.0.join("shot.png");
    h.app.run(Command::SaveVisibleTo {
        path: out.clone(),
        replace: false,
    });
    h.until("저장됨", |h| {
        h.app.viewer().notice().copied() == Some(Notice::ImageSaved)
    });
    assert_eq!(
        image::open(&out).unwrap().to_rgba8().get_pixel(0, 0).0,
        ORIGINAL
    );
}

/// 섬네일 띠를 열고 그려질 때까지 돌린 뒤 올라간 첫 텍스처의 첫 픽셀.
fn uploaded_thumb_pixel(h: &mut Harness) -> [u8; 4] {
    h.app.run(Command::ToggleThumbs);
    h.until("섬네일 올림", |h| !h.thumb_uploads.is_empty());
    h.thumb_uploads[0].pixels[0].to_array()
}

#[test]
fn display_mode_uploads_monitor_colored_thumbnails_but_keeps_the_service_copy_srgb() {
    let (_dir, mut h) = app("m11b-thumb-display", ColorMode::Display);
    let uploaded = uploaded_thumb_pixel(&mut h);
    assert!(
        !near(uploaded, ORIGINAL, 8),
        "화면용 픽셀은 모니터 색공간: {uploaded:?}"
    );
    // 큰 이미지의 화면용 픽셀과 같은 변환이다(띠와 본 화면의 색이 맞는다).
    assert!(
        near(uploaded, shown_pixel(&h), 2),
        "{uploaded:?} vs {:?}",
        shown_pixel(&h)
    );
    // 서비스(메모리 캐시)의 섬네일은 sRGB 그대로다.
    let entry = h.app.viewer().list().entries()[0].clone();
    let tailview_core::ThumbStatus::Ready(t) = h
        .app
        .thumbs
        .service()
        .unwrap()
        .status(&entry.id, &entry.stamp)
    else {
        panic!("섬네일이 준비돼 있어야 한다");
    };
    assert_eq!(t.rgba[..4], ORIGINAL);
}

#[test]
fn srgb_mode_thumbnail_pixels_are_uploaded_bit_for_bit() {
    let (_dir, mut h) = app("m11b-thumb-srgb", ColorMode::Srgb);
    assert_eq!(uploaded_thumb_pixel(&mut h), ORIGINAL);
}

#[test]
fn the_disk_thumbnail_cache_always_holds_srgb_thumbnails() {
    let dir = Dir::new("m11b-thumb-disk");
    let icc = dir.write("monitor.icc", &gamma_profile(1.8));
    let a = dir.png("a.png", 40, 20);
    dir.png("b.png", 40, 20);
    let store = Dir::new("m11b-thumb-disk-store");
    let mut settings = Settings::default();
    let mut view = settings.view_options();
    view.color_mode = ColorMode::Display;
    settings.set_view_options(&view);
    settings.display_profile = Some(icc);
    let ctx = egui::Context::default();
    let app = ViewerApp::with_settings(
        &ctx,
        Lang::Ko,
        4096,
        Args {
            open: Some(a),
            ..Args::default()
        },
        Instant::now(),
        settings,
        Some(store.0.clone()),
    );
    let mut h = Harness::from_app(ctx, app);
    h.until("목록", |h| {
        h.app.viewer().scanning().is_none() && h.app.viewer().list().len() == 2
    });
    let uploaded = uploaded_thumb_pixel(&mut h);
    assert!(
        !near(uploaded, ORIGINAL, 8),
        "화면용은 모니터 색: {uploaded:?}"
    );
    let files = || {
        std::fs::read_dir(store.0.join("thumbs"))
            .map(|d| {
                d.flatten()
                    .filter(|e| e.path().extension().is_some_and(|x| x == "tvt"))
                    .count()
            })
            .unwrap_or(0)
    };
    h.until("디스크에 씀", |_| files() == 2);
    let disk =
        tailview_core::DiskCache::open(tailview_core::DiskConfig::new(store.0.join("thumbs")))
            .unwrap();
    for e in h.app.viewer().list().entries() {
        let t = disk.get(&e.id, &e.stamp).expect("디스크 섬네일");
        assert_eq!(t.rgba[..4], ORIGINAL, "{}: 디스크에는 sRGB", e.display_name);
    }
}
