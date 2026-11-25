//! 애니메이션 UI: 재생 상태가 화면 문구·GPU 예약·다시 그리기 예약·명령 키에 이어지는지 본다.

use super::*;
use tailview_core::Kind;

const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// 프레임 `n`개(프레임마다 색이 다른) 20×10 GIF. 지연은 프레임당 `cs`/100초.
fn gif_bytes(n: u8, cs: u16) -> Vec<u8> {
    let frames: Vec<image::Frame> = (0..n)
        .map(|i| {
            let px = image::Rgba([i.wrapping_mul(60), 255 - i.wrapping_mul(40), 90, 255]);
            image::Frame::from_parts(
                RgbaImage::from_pixel(20, 10, px),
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

fn opened(tag: &str, n: u8, cs: u16) -> (Dir, Harness) {
    let dir = Dir::new(&format!("anim-{tag}"));
    let path = dir.write("a.gif", &gif_bytes(n, cs));
    let h = Harness::open(Lang::Ko, &path);
    (dir, h)
}

fn status(h: &Harness) -> Option<tailview_core::AnimStatus> {
    h.app.viewer().animation_status()
}

#[test]
fn an_animated_gif_plays_and_shows_frame_count_total_time_and_current_frame() {
    let (_d, mut h) = opened("info", 4, 10);
    h.frame();
    let s = status(&h).expect("애니메이션");
    assert_eq!((s.count, s.total_ms), (4, 400));
    assert!(s.playing && s.playable);
    assert!(h.callbacks >= 1, "프레임이 그려진다");
    let line = h
        .texts
        .iter()
        .find(|t| t.contains("프레임"))
        .unwrap_or_else(|| panic!("정보 줄 없음: {:?}", h.texts));
    assert!(line.contains(" / 4") && line.contains("0.4초"), "{line}");
    // 시간이 흐르면 프레임이 바뀐다(실제 시계: 지연 100 ms).
    h.until("다음 프레임", |h| {
        status(h).is_some_and(|s| s.frame >= 1)
    });
}

#[test]
fn playback_schedules_the_next_repaint_at_the_next_frame_time() {
    let (_d, mut h) = opened("repaint", 4, 50); // 500 ms
    h.frame();
    assert!(
        h.repaint_after <= Duration::from_millis(500),
        "{:?}: 다음 프레임 시각에 다시 그린다",
        h.repaint_after
    );
    // 일시정지하면 예약이 사라진다.
    h.frame_events(tap(egui::Key::Space, NONE));
    assert!(!status(&h).unwrap().playing);
    // 입력 직후의 즉시 다시 그리기가 지나면 예약이 없다(멈춘 애니메이션은 CPU를 쓰지 않는다).
    for _ in 0..5 {
        h.frame();
    }
    assert!(
        h.repaint_after > Duration::from_secs(5),
        "{:?}",
        h.repaint_after
    );
}

#[test]
fn space_and_frame_keys_drive_the_playback() {
    let (_d, mut h) = opened("keys", 4, 50);
    h.frame();
    h.frame_events(tap(egui::Key::Space, NONE));
    assert!(!status(&h).unwrap().playing);
    let at = status(&h).unwrap().frame;
    h.frame_events(tap(egui::Key::Period, NONE));
    assert_eq!(status(&h).unwrap().frame, (at + 1) % 4);
    h.frame_events(tap(egui::Key::OpenBracket, NONE));
    assert_eq!(status(&h).unwrap().frame, 0);
    h.frame_events(tap(egui::Key::CloseBracket, NONE));
    assert_eq!(status(&h).unwrap().frame, 3);
    h.frame_events(tap(egui::Key::Comma, NONE));
    assert_eq!(status(&h).unwrap().frame, 2);
    h.frame_events(tap(egui::Key::Space, NONE));
    assert!(status(&h).unwrap().playing);
}

#[test]
fn the_gpu_reservation_covers_the_animation_texture_and_working_frames_are_in_the_budget() {
    let (_d, mut h) = opened("budget", 6, 10);
    h.frame();
    let frame_bytes = 20 * 10 * 4;
    assert_eq!(
        h.app.budget().used(Kind::Gpu),
        frame_bytes,
        "애니메이션 텍스처도 GPU 예산에 잡힌다(0이 아니다)"
    );
    let cache = h.app.budget().used(Kind::Cache);
    let working = (6u64 + 3) * frame_bytes;
    assert!(
        cache >= working,
        "캐시 {cache} < 풀어 둔 프레임 몫 {working}"
    );
    // 프레임이 바뀌어도 텍스처 예약은 그대로다(새로 잡지 않는다).
    h.until("다음 프레임", |h| {
        status(h).is_some_and(|s| s.frame >= 1)
    });
    assert_eq!(h.app.budget().used(Kind::Gpu), frame_bytes);
}

#[test]
fn closing_an_animation_releases_every_reservation_and_leaves_no_stale_texture() {
    let (_d, mut h) = opened("close", 5, 10);
    h.frame();
    h.app.run(Command::Close);
    h.frame();
    h.frame();
    assert_eq!(h.app.budget().used(Kind::Gpu), 0);
    // 작업 예약은 스레드가 디코더를 놓은 뒤에 돌아온다.
    h.until("작업 예약 반환", |h| {
        h.app.budget().used(Kind::Cache) == 0
    });
    assert!(status(&h).is_none());
}

#[test]
fn opening_an_animation_after_a_still_image_replaces_the_texture_and_its_reservation() {
    let dir = Dir::new("anim-after-still");
    let still = dir.png("a.png", 40, 40);
    dir.write("b.gif", &gif_bytes(3, 10));
    let mut h = Harness::open(Lang::Ko, &still);
    h.frame();
    assert_eq!(h.app.budget().used(Kind::Gpu), 40 * 40 * 4);
    h.app.open_path(dir.0.join("b.gif"));
    h.until("애니메이션", |h| status(h).is_some());
    h.frame();
    h.frame();
    assert_eq!(
        h.app.budget().used(Kind::Gpu),
        20 * 10 * 4,
        "정지 이미지의 예약이 애니메이션 크기로 바뀐다"
    );
}

#[test]
fn state_json_style_info_is_available_for_the_control_channel() {
    let (_d, mut h) = opened("state", 3, 10);
    h.frame();
    let s = status(&h).unwrap();
    assert_eq!((s.count, s.frame < 3, s.total_ms), (3, true, 300));
}

#[test]
fn the_animation_keys_do_nothing_for_a_still_image() {
    let (_d, mut h) = loaded(20, 20);
    h.frame_events(tap(egui::Key::Space, NONE));
    h.frame_events(tap(egui::Key::Period, NONE));
    assert!(status(&h).is_none());
}
