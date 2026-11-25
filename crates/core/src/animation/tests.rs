use super::testgen::*;
use super::*;
use crate::decode::{DecodeOptions, decode};
use crate::pixels::PixelBuffer;
use std::time::Duration;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];
const PALETTE: [[u8; 3]; 4] = [RED, GREEN, BLUE, WHITE];

fn opts() -> DecodeOptions {
    DecodeOptions::default()
}

fn rgba(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}

const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn near(a: [u8; 4], b: [u8; 4], tol: i32) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (i32::from(*x) - i32::from(y)).abs() <= tol)
}

fn animated(bytes: &[u8]) -> AnimationHandle {
    let img = decode(bytes, &opts()).unwrap();
    img.animation().cloned().expect("animated image")
}

/// 프레임 `i`가 풀릴 때까지 기다려 꺼낸다(작업 스레드는 별개다).
fn wait_frame(h: &AnimationHandle, i: u32) -> Arc<PixelBuffer> {
    for _ in 0..5_000 {
        if let Some(f) = h.frame(i) {
            return f;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("frame {i} was not decoded in time: {:?}", h.error());
}

fn frames_of(bytes: &[u8]) -> Vec<Arc<PixelBuffer>> {
    let h = animated(bytes);
    assert!(h.activate(3));
    (0..h.frame_count()).map(|i| wait_frame(&h, i)).collect()
}

fn px(f: &PixelBuffer, x: u32, y: u32) -> [u8; 4] {
    f.rgba8_at(x, y).unwrap()
}

// ---- 훑기: 프레임 수·지연·반복 ----------------------------------------------------------------------

fn solid_frames(n: usize, delay_cs: u16) -> Vec<GifFrame> {
    (0..n)
        .map(|i| GifFrame {
            delay_cs,
            ..GifFrame::solid(0, 0, 2, 2, (i % 4) as u8, 1)
        })
        .collect()
}

#[test]
fn gif_scan_reads_canvas_delays_and_loops_with_the_delay_fix() {
    let mut frames = solid_frames(4, 5);
    frames[0].delay_cs = 0; // 0 → 100 ms
    frames[1].delay_cs = 1; // 10 ms → 100 ms
    frames[2].delay_cs = 2; // 20 ms 그대로
    let info = scan(&gif(2, 2, PALETTE, Some(0), &frames))
        .unwrap()
        .unwrap();
    assert_eq!(
        (info.format, info.width, info.height),
        (AnimFormat::Gif, 2, 2)
    );
    assert_eq!(info.delays_ms, vec![100, 100, 20, 50]);
    assert_eq!(info.loops, Loops::Infinite);
    let once = scan(&gif(2, 2, PALETTE, None, &frames)).unwrap().unwrap();
    assert_eq!(
        once.loops,
        Loops::Times(1),
        "NETSCAPE 확장이 없으면 한 번만"
    );
    let twice = scan(&gif(2, 2, PALETTE, Some(2), &frames))
        .unwrap()
        .unwrap();
    assert_eq!(twice.loops, Loops::Times(3), "반복 2회 = 처음 + 2번");
}

#[test]
fn a_single_frame_is_not_an_animation() {
    assert_eq!(
        scan(&gif(2, 2, PALETTE, None, &solid_frames(1, 5))).unwrap(),
        None
    );
    let one = ApFrame::solid(0, 0, 2, 2, [1, 2, 3, 255], 0, 0);
    assert_eq!(scan(&apng(2, 2, 0, &[one])).unwrap(), None);
    assert_eq!(scan(b"").unwrap(), None);
    assert_eq!(scan(b"not an image at all").unwrap(), None);
}

#[test]
fn apng_scan_reads_delays_as_fractions_and_plays() {
    let mk = |num, den| ApFrame {
        delay_num: num,
        delay_den: den,
        ..ApFrame::solid(0, 0, 2, 2, [1, 2, 3, 255], 0, 0)
    };
    let bytes = apng(2, 2, 3, &[mk(1, 10), mk(3, 100), mk(0, 0), mk(5, 0)]);
    let info = scan(&bytes).unwrap().unwrap();
    // 분모 0은 100, 분자 0은 0 ms → 100 ms로 보정, 5/100초 = 50 ms.
    assert_eq!(info.delays_ms, vec![100, 30, 100, 50]);
    assert_eq!(info.loops, Loops::Times(3));
    assert_eq!(
        scan(&apng(2, 2, 0, &[mk(1, 10), mk(1, 10)]))
            .unwrap()
            .unwrap()
            .loops,
        Loops::Infinite
    );
}

#[test]
fn webp_scan_reads_durations_and_loops() {
    let f = |ms| WpFrame {
        duration_ms: ms,
        ..WpFrame::solid(0, 0, 2, 2, [9, 9, 9, 255], false, false)
    };
    let info = scan(&webp(4, 4, 0, &[f(0), f(10), f(11), f(300)]))
        .unwrap()
        .unwrap();
    assert_eq!(info.delays_ms, vec![100, 100, 11, 300]);
    assert_eq!(info.loops, Loops::Infinite);
    assert_eq!(
        scan(&webp(4, 4, 2, &[f(50), f(50)]))
            .unwrap()
            .unwrap()
            .loops,
        Loops::Times(2)
    );
}

// ---- 폭탄 입력 (S6): 결정적 거부 ----------------------------------------------------------------------

#[test]
fn too_many_frames_is_refused_before_any_decoding() {
    let at_limit = tiny_gif(MAX_FRAMES as usize);
    assert_eq!(
        scan(&at_limit).unwrap().unwrap().delays_ms.len(),
        MAX_FRAMES as usize
    );
    let over = tiny_gif(MAX_FRAMES as usize + 1);
    assert_eq!(scan(&over).unwrap_err().kind, ErrorKind::TooLarge);
    assert_eq!(
        decode(&over, &opts()).unwrap_err().kind,
        ErrorKind::TooLarge
    );
}

#[test]
fn apng_and_webp_frame_count_bombs_are_refused() {
    // acTL이 40억 프레임을 선언한다(프레임 데이터는 없다).
    let liar = apng_with(
        2,
        2,
        0,
        4_000_000_000,
        &[ApFrame::solid(0, 0, 2, 2, [0; 4], 0, 0)],
    );
    assert_eq!(
        decode(&liar, &opts()).unwrap_err().kind,
        ErrorKind::TooLarge
    );
    let many = apng_with(
        2,
        2,
        0,
        MAX_FRAMES,
        &vec![ApFrame::solid(0, 0, 1, 1, [0; 4], 0, 0); MAX_FRAMES as usize + 1],
    );
    assert_eq!(scan(&many).unwrap_err().kind, ErrorKind::TooLarge);
    let w = WpFrame::solid(0, 0, 2, 2, [1, 1, 1, 255], false, false);
    let frames = vec![w; MAX_FRAMES as usize + 1];
    assert_eq!(
        scan(&webp(4, 4, 0, &frames)).unwrap_err().kind,
        ErrorKind::TooLarge
    );
}

#[test]
fn a_canvas_over_64_mp_is_refused_and_exactly_64_mp_passes_the_scan() {
    let frames = solid_frames(2, 5);
    let over = gif(9_000, 9_000, PALETTE, None, &frames);
    assert_eq!(
        decode(&over, &opts()).unwrap_err().kind,
        ErrorKind::TooLarge
    );
    let ok = gif(8_192, 8_192, PALETTE, None, &frames);
    assert_eq!(
        scan(&ok).unwrap().unwrap().width,
        8_192,
        "8192² = 64 MP 정확히는 통과"
    );
    let one_more = gif(8_193, 8_192, PALETTE, None, &frames);
    assert_eq!(scan(&one_more).unwrap_err().kind, ErrorKind::TooLarge);
    // APNG·WebP도 같은 상한.
    let ap = apng(
        9_000,
        9_000,
        0,
        &vec![ApFrame::solid(0, 0, 1, 1, [0; 4], 0, 0); 2],
    );
    assert_eq!(scan(&ap).unwrap_err().kind, ErrorKind::TooLarge);
    let wp = webp(
        9_000,
        9_000,
        0,
        &vec![WpFrame::solid(0, 0, 2, 2, [0; 4], false, false); 2],
    );
    assert_eq!(scan(&wp).unwrap_err().kind, ErrorKind::TooLarge);
}

#[test]
fn a_frame_larger_than_the_canvas_is_refused() {
    let mut frames = solid_frames(2, 5);
    frames[1] = GifFrame::solid(0, 0, 40, 40, 1, 1);
    let bomb = gif(16, 16, PALETTE, None, &frames);
    assert_eq!(
        decode(&bomb, &opts()).unwrap_err().kind,
        ErrorKind::TooLarge
    );
    let huge = GifFrame {
        w: 60_000,
        h: 60_000,
        idx: vec![0; 4],
        ..GifFrame::solid(0, 0, 2, 2, 0, 1)
    };
    let bytes = gif(
        16,
        16,
        PALETTE,
        None,
        &[solid_frames(1, 5)[0].clone(), huge],
    );
    assert_eq!(
        decode(&bytes, &opts()).unwrap_err().kind,
        ErrorKind::TooLarge
    );
    let ap = apng(
        4,
        4,
        0,
        &[
            ApFrame::solid(0, 0, 4, 4, [0; 4], 0, 0),
            ApFrame::solid(0, 0, 8, 8, [0; 4], 0, 0),
        ],
    );
    assert_eq!(scan(&ap).unwrap_err().kind, ErrorKind::TooLarge);
    let wp = webp(
        4,
        4,
        0,
        &[
            WpFrame::solid(0, 0, 4, 4, [0; 4], false, false),
            WpFrame::solid(0, 0, 8, 8, [0; 4], false, false),
        ],
    );
    assert_eq!(scan(&wp).unwrap_err().kind, ErrorKind::TooLarge);
}

#[test]
fn a_file_too_big_to_hold_next_to_its_poster_is_refused_for_memory() {
    let bytes = gif(2, 2, PALETTE, Some(0), &solid_frames(3, 5));
    let o = DecodeOptions {
        limits: Limits::default().lower_max_buffer_bytes(bytes.len() as u64),
        ..opts()
    };
    assert_eq!(decode(&bytes, &o).unwrap_err().kind, ErrorKind::OutOfMemory);
}

#[test]
fn truncated_and_garbled_animations_never_panic() {
    let samples = [
        gif(4, 4, PALETTE, Some(0), &solid_frames(5, 5)),
        apng(
            4,
            4,
            0,
            &[
                ApFrame::solid(0, 0, 4, 4, [9, 9, 9, 255], 0, 0),
                ApFrame::solid(1, 1, 2, 2, [1, 9, 9, 255], 1, 1),
                ApFrame::solid(0, 0, 2, 2, [1, 1, 9, 255], 2, 1),
            ],
        ),
        webp(
            4,
            4,
            0,
            &[
                WpFrame::solid(0, 0, 4, 4, [9, 9, 9, 255], false, true),
                WpFrame::solid(2, 2, 2, 2, [1, 9, 9, 255], true, false),
            ],
        ),
    ];
    for s in &samples {
        for cut in (0..s.len()).step_by(3) {
            if let Ok(img) = decode(s.get(..cut).unwrap(), &opts())
                && let Some(h) = img.animation()
            {
                h.activate(2);
                let _ = h.frame(h.frame_count() - 1);
            }
        }
        for at in (0..s.len()).step_by(5) {
            let mut bad = s.clone();
            if let Some(b) = bad.get_mut(at) {
                *b ^= 0xA5;
            }
            let _ = decode(&bad, &opts());
        }
    }
}

// ---- 합성 정확도: disposal·blend ---------------------------------------------------------------------

#[test]
fn gif_composites_keep_background_and_previous_disposal() {
    let frames = [
        GifFrame::solid(0, 0, 4, 4, 0, 1),
        GifFrame::solid(1, 1, 2, 2, 1, 2),
        GifFrame::solid(0, 0, 2, 2, 2, 3),
        GifFrame::solid(3, 3, 1, 1, 3, 1),
    ];
    let f = frames_of(&gif(4, 4, PALETTE, Some(0), &frames));
    let at = |i: usize, x, y| px(f.get(i).unwrap(), x, y);
    // 0: 전부 빨강.
    assert_eq!((at(0, 0, 0), at(0, 3, 3)), (rgba(RED), rgba(RED)));
    // 1: 가운데 2×2가 초록(유지 처분 뒤 덮음).
    assert_eq!(
        (at(1, 1, 1), at(1, 2, 2), at(1, 0, 0)),
        (rgba(GREEN), rgba(GREEN), rgba(RED))
    );
    // 2: 1번의 배경 처분으로 가운데가 투명이 된 위에 왼쪽 위 2×2 파랑.
    assert_eq!(at(2, 0, 0), rgba(BLUE));
    assert_eq!(at(2, 1, 1), rgba(BLUE));
    assert_eq!(at(2, 2, 2), CLEAR, "배경 처분: 지워진 칸");
    assert_eq!(at(2, 3, 0), rgba(RED));
    // 3: 2번의 이전 처분으로 파랑이 사라지고 2번 직전 상태(빨강·가운데 투명)로 돌아간 위에 흰 점.
    assert_eq!(at(3, 0, 0), rgba(RED), "이전 처분: 파랑이 사라짐");
    assert_eq!(at(3, 1, 1), CLEAR, "이전 처분: 2번 직전에도 지워져 있었다");
    assert_eq!(at(3, 3, 3), rgba(WHITE));
}

#[test]
fn gif_transparent_pixels_show_what_is_underneath() {
    let mut f1 = GifFrame::solid(0, 0, 2, 2, 1, 1);
    f1.idx = vec![1, 3, 3, 1]; // 3 = 투명 색인
    f1.transparent = Some(3);
    let f = frames_of(&gif(
        2,
        2,
        PALETTE,
        None,
        &[GifFrame::solid(0, 0, 2, 2, 0, 1), f1],
    ));
    let g = f.get(1).unwrap();
    assert_eq!((px(g, 0, 0), px(g, 1, 0)), (rgba(GREEN), rgba(RED)));
}

#[test]
fn apng_composites_dispose_and_blend_ops() {
    let frames = [
        ApFrame::solid(0, 0, 4, 4, [255, 0, 0, 255], 0, 0),
        ApFrame::solid(1, 1, 2, 2, [0, 255, 0, 255], 1, 0),
        ApFrame::solid(0, 0, 2, 2, [0, 0, 255, 128], 0, 1),
        ApFrame::solid(3, 3, 1, 1, [255, 255, 255, 255], 2, 0),
        ApFrame::solid(0, 3, 1, 1, [255, 255, 0, 255], 0, 0),
    ];
    let f = frames_of(&apng(4, 4, 0, &frames));
    let at = |i: usize, x, y| px(f.get(i).unwrap(), x, y);
    assert_eq!(at(0, 2, 2), [255, 0, 0, 255]);
    assert_eq!(
        (at(1, 1, 1), at(1, 0, 0)),
        ([0, 255, 0, 255], [255, 0, 0, 255])
    );
    // 2: 1번의 배경 처분으로 가운데가 지워진 뒤 반투명 파랑을 오버 혼합. 빨강 위는 섞이고(알파 255),
    // 지워진 칸 위는 그대로 반투명이다.
    assert!(
        near(at(2, 0, 0), [127, 0, 128, 255], 3),
        "{:?}",
        at(2, 0, 0)
    );
    assert!(near(at(2, 1, 1), [0, 0, 255, 128], 3), "{:?}", at(2, 1, 1));
    assert_eq!(at(2, 2, 2), CLEAR, "배경 처분");
    assert_eq!(at(2, 3, 0), [255, 0, 0, 255]);
    // 3: 처분 없음이므로 2번 결과가 남고 흰 점이 더해진다.
    assert!(near(at(3, 0, 0), [127, 0, 128, 255], 3), "처분 없음");
    assert_eq!(at(3, 3, 3), [255, 255, 255, 255]);
    // 4: 3번의 이전 처분으로 흰 점이 3번 직전(빨강)으로 돌아가고, 새 노랑 점이 더해진다.
    assert_eq!(at(4, 3, 3), [255, 0, 0, 255], "이전 처분");
    assert_eq!(at(4, 0, 3), [255, 255, 0, 255]);
    assert!(
        near(at(4, 0, 0), [127, 0, 128, 255], 3),
        "처분 없음: 2번 결과 유지"
    );
}

/// image 0.25.10의 APNG 합성은 "배경으로 처분된 프레임 바로 뒤의 이전 처분"에서 명세와 어긋난다: 이전 내용으로
/// 처분 전(지우기 전) 모습을 쓴다. GIF·WebP 경로는 맞다. 올릴 때 `cargo test -- --ignored`로 고쳐졌는지 본다.
#[test]
#[ignore = "image 0.25.10 APNG: dispose=previous after dispose=background restores the pre-clear canvas"]
fn apng_previous_after_background_follows_the_spec() {
    let frames = [
        ApFrame::solid(0, 0, 4, 4, [255, 0, 0, 255], 0, 0),
        ApFrame::solid(1, 1, 2, 2, [0, 255, 0, 255], 1, 0),
        ApFrame::solid(0, 0, 2, 2, [0, 0, 255, 128], 2, 1),
        ApFrame::solid(3, 3, 1, 1, [255, 255, 255, 255], 0, 0),
    ];
    let f = frames_of(&apng(4, 4, 0, &frames));
    assert_eq!(px(f.get(3).unwrap(), 1, 1), CLEAR);
}

#[test]
fn apng_blend_source_overwrites_and_over_mixes() {
    let base = ApFrame::solid(0, 0, 2, 2, [255, 0, 0, 255], 0, 0);
    let src = ApFrame::solid(0, 0, 2, 2, [0, 0, 255, 100], 0, 0);
    let over = ApFrame::solid(0, 0, 2, 2, [0, 0, 255, 100], 0, 1);
    let s = frames_of(&apng(2, 2, 0, &[base.clone(), src]));
    assert_eq!(
        px(s.get(1).unwrap(), 0, 0),
        [0, 0, 255, 100],
        "소스: 알파째 덮어씀"
    );
    let o = frames_of(&apng(2, 2, 0, &[base, over]));
    assert_eq!(
        px(o.get(1).unwrap(), 0, 0).get(3),
        Some(&255),
        "오버: 불투명 바탕 위는 불투명"
    );
}

#[test]
fn webp_composites_dispose_to_background_and_blend_methods() {
    let frames = [
        WpFrame::solid(0, 0, 4, 4, [255, 0, 0, 255], false, true),
        WpFrame::solid(2, 2, 2, 2, [0, 255, 0, 255], true, true),
        WpFrame::solid(0, 0, 2, 2, [0, 0, 255, 128], false, true),
        WpFrame::solid(2, 0, 2, 2, [0, 0, 255, 128], false, false),
    ];
    let f = frames_of(&webp(4, 4, 0, &frames));
    let at = |i: usize, x, y| px(f.get(i).unwrap(), x, y);
    // image-webp의 혼합은 반올림으로 1 정도 어긋날 수 있다.
    assert!(near(at(0, 3, 3), [255, 0, 0, 255], 1), "{:?}", at(0, 3, 3));
    assert!(near(at(1, 2, 2), [0, 255, 0, 255], 1) && near(at(1, 0, 0), [255, 0, 0, 255], 1));
    assert_eq!(at(2, 3, 3), CLEAR, "배경으로 처분된 칸");
    assert!(
        near(at(2, 0, 0), [127, 0, 128, 255], 3),
        "알파 혼합 {:?}",
        at(2, 0, 0)
    );
    assert!(
        near(at(3, 2, 0), [0, 0, 255, 128], 1),
        "혼합 안 함: 덮어씀 {:?}",
        at(3, 2, 0)
    );
    assert!(
        near(at(3, 0, 0), [127, 0, 128, 255], 3),
        "처분 없음: 이전 결과 유지"
    );
}

// ---- 핸들: 링 상한·활성화·실패·수명 --------------------------------------------------------------------

fn color_frames(n: usize) -> Vec<u8> {
    gif(2, 2, PALETTE, Some(0), &solid_frames(n, 5))
}

fn color_of(f: &PixelBuffer) -> [u8; 4] {
    px(f, 0, 0)
}

#[test]
fn the_ring_holds_at_most_cap_frames_while_every_frame_decodes_correctly_in_order() {
    let h = animated(&color_frames(40));
    assert_eq!(h.frame_count(), 40);
    assert!(h.activate(4));
    for i in 0..40u32 {
        let f = wait_frame(&h, i);
        assert_eq!(
            color_of(&f),
            rgba(*PALETTE.get(i as usize % 4).unwrap()),
            "frame {i}"
        );
        assert!(h.ring_len() <= 4, "frame {i}: ring {}", h.ring_len());
    }
    // 뒤로 한참 가면 처음부터 다시 풀어 따라잡는다.
    let back = wait_frame(&h, 2);
    assert_eq!(color_of(&back), rgba(BLUE));
    assert!(h.ring_len() <= 4);
}

#[test]
fn asking_for_more_than_eight_frames_of_ring_still_keeps_eight() {
    let h = animated(&color_frames(40));
    assert!(h.activate(1_000));
    wait_frame(&h, 30);
    assert!(h.ring_len() <= MAX_RING, "{}", h.ring_len());
}

#[test]
fn an_inactive_animation_only_has_its_poster_and_deactivate_frees_the_ring() {
    let h = animated(&color_frames(10));
    assert!(h.frame(0).is_some());
    assert!(h.frame(1).is_none(), "활성화 전에는 풀지 않는다");
    assert_eq!(h.ring_len(), 0);
    assert!(!h.activate(0), "링 0개면 활성화하지 않는다");
    assert!(h.activate(3));
    wait_frame(&h, 5);
    assert!(h.ring_len() > 0);
    h.deactivate();
    assert_eq!(h.ring_len(), 0);
    assert!(h.frame(5).is_none());
    assert!(h.frame(0).is_some());
}

#[test]
fn retained_and_working_bytes_follow_the_budget_rules() {
    let bytes = color_frames(10);
    let img = decode(&bytes, &opts()).unwrap();
    let h = img.animation().unwrap();
    assert_eq!(h.frame_bytes(), 2 * 2 * 4);
    assert_eq!(
        img.byte_size(),
        bytes.len() as u64 + 16,
        "파일 바이트 + 포스터"
    );
    assert_eq!(h.working_bytes(8), (8 + DECODER_CANVASES) * 16);
    assert_eq!(img.texture_bytes(), 16);
}

#[test]
fn a_decode_failure_mid_stream_keeps_the_good_frames_and_reports_the_error() {
    let mut bytes = color_frames(6);
    // 3번째 프레임(색인 3)의 LZW 데이터를 망가뜨린다: 프레임 구조는 그대로라 머리 훑기는 통과한다.
    let marker = [0x2C, 0, 0, 0, 0, 2, 0, 2, 0, 0, 2];
    let starts: Vec<usize> = bytes
        .windows(marker.len())
        .enumerate()
        .filter(|(_, w)| *w == marker)
        .map(|(i, _)| i)
        .collect();
    let start = *starts.get(3).unwrap() + marker.len() + 1;
    for b in bytes.iter_mut().skip(start).take(4) {
        *b = 0xFF;
    }
    let h = animated(&bytes);
    assert_eq!(h.frame_count(), 6);
    assert!(h.activate(3));
    assert!(wait_frame(&h, 2).bytes.len() == 16);
    for _ in 0..2_000 {
        let _ = h.frame(5);
        if h.error().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(h.error().is_some(), "깨진 프레임은 오류로 끝난다");
    assert_eq!(h.available_count(), 3);
    assert!(h.frame(2).is_some() && h.frame(3).is_none());
}

#[test]
fn the_worker_thread_ends_when_the_last_handle_is_dropped() {
    let h = animated(&color_frames(10));
    assert!(h.activate(3));
    wait_frame(&h, 4);
    let shared = Arc::clone(&h.core.shared);
    let copy = h.clone();
    drop(h);
    assert!(shared.lock().running, "사본이 남아 있으면 계속 돈다");
    drop(copy);
    for _ in 0..2_000 {
        if !shared.lock().running {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("worker thread did not stop");
}

#[test]
fn a_still_gif_stays_a_still_image_and_a_multi_frame_one_becomes_animated() {
    let still = decode(&gif(2, 2, PALETTE, None, &solid_frames(1, 5)), &opts()).unwrap();
    assert!(still.still().is_some() && still.animation().is_none());
    let anim = decode(&color_frames(3), &opts()).unwrap();
    assert!(anim.still().is_none());
    let h = anim.animation().unwrap();
    assert_eq!(
        (h.frame_count(), h.canvas(), h.total_ms()),
        (3, (2, 2), 150)
    );
    assert_eq!(anim.level, Level::Full);
    assert_eq!((anim.source_width, anim.source_height), (2, 2));
}

// ---- 작업 예약은 스레드가 메모리를 놓은 뒤에 풀린다(M3 수정 2회차 #5) -----------------------------------------

use crate::animation::stream::FrameSource;
use crate::cache::{Kind, MemoryBudget};
use std::sync::atomic::AtomicBool;

/// 열릴 때까지 `next_frame`에서 기다리는 가짜 원본(스레드가 디코드 중인 순간을 붙잡아 둔다).
struct Gate {
    entered: AtomicBool,
    open: Mutex<bool>,
    cv: Condvar,
    dropped: AtomicBool,
}

impl Gate {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            entered: AtomicBool::new(false),
            open: Mutex::new(false),
            cv: Condvar::new(),
            dropped: AtomicBool::new(false),
        })
    }
    fn open(&self) {
        *self.open.lock().unwrap() = true;
        self.cv.notify_all();
    }
    fn wait_entered(&self) {
        for _ in 0..2_000 {
            if self.entered.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the worker never started decoding");
    }
}

struct Blocking(Arc<Gate>);

impl FrameSource for Blocking {
    fn next_frame(&mut self) -> Result<Option<PixelBuffer>, ViewerError> {
        self.0.entered.store(true, Ordering::SeqCst);
        let mut open = self.0.open.lock().unwrap();
        while !*open {
            open = self.0.cv.wait(open).unwrap();
        }
        Ok(Some(PixelBuffer {
            format: crate::pixels::PixelFormat::Rgba8,
            width: 2,
            height: 2,
            bytes: vec![0; 16],
        }))
    }
}

impl Drop for Blocking {
    fn drop(&mut self) {
        self.0.dropped.store(true, Ordering::SeqCst);
    }
}

fn shared_with_lease(budget: &Arc<MemoryBudget>, bytes: u64) -> Arc<Shared> {
    let shared = Arc::new(Shared {
        st: Mutex::new(St::default()),
        cv: Condvar::new(),
        ring: Mutex::new(Ring::default()),
    });
    {
        let mut st = shared.lock();
        st.active = true;
        st.running = true;
        st.lease = Some(budget.try_reserve(Kind::Cache, bytes).unwrap());
    }
    {
        let mut ring = shared.ring();
        ring.cap = 4;
        ring.frames.push_back((
            3,
            Arc::new(PixelBuffer {
                format: crate::pixels::PixelFormat::Rgba8,
                width: 2,
                height: 2,
                bytes: vec![0; 16],
            }),
        ));
    }
    shared
}

fn spawn_worker(shared: &Arc<Shared>, gate: &Arc<Gate>) -> std::thread::JoinHandle<()> {
    let (shared, gate) = (Arc::clone(shared), Arc::clone(gate));
    std::thread::spawn(move || {
        worker_with(
            &shared,
            || Ok(Box::new(Blocking(Arc::clone(&gate))) as Box<dyn FrameSource>),
            50,
            Duration::from_secs(30),
        );
    })
}

#[test]
fn the_working_reservation_is_held_while_the_worker_still_holds_its_decoder_and_ring() {
    let budget = MemoryBudget::with_cache_limit(1024 * 1024);
    let shared = shared_with_lease(&budget, 1_000);
    let gate = Gate::new();
    let t = spawn_worker(&shared, &gate);
    gate.wait_entered();
    // 보던 곳에서 벗어났다(디코드는 아직 한창이다): 예약은 그대로여야 한다.
    {
        let mut st = shared.lock();
        st.active = false;
        st.want = 0;
    }
    shared.cv.notify_all();
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(
        budget.used(Kind::Cache),
        1_000,
        "디코더가 아직 메모리를 쥐고 있다"
    );
    assert!(!gate.dropped.load(Ordering::SeqCst));
    // 디코드가 끝나면 스레드가 디코더·링을 놓고 나서야 예약을 돌려준다.
    gate.open();
    t.join().unwrap();
    assert!(gate.dropped.load(Ordering::SeqCst), "디코더를 먼저 놓았다");
    assert_eq!(shared.ring().len(), 0, "끝나는 길에서 링도 비운다");
    assert_eq!(budget.used(Kind::Cache), 0, "그 뒤에 예약을 돌려줬다");
    assert!(!shared.lock().running);
}

#[test]
fn reactivating_while_the_worker_winds_down_keeps_it_running_with_the_new_lease() {
    let budget = MemoryBudget::with_cache_limit(1024 * 1024);
    let shared = shared_with_lease(&budget, 1_000);
    let gate = Gate::new();
    let t = spawn_worker(&shared, &gate);
    gate.wait_entered();
    shared.lock().active = false;
    // 정리 중에 다시 보게 됐다(새 예약으로 교체).
    {
        let mut st = shared.lock();
        st.active = true;
        st.lease = Some(budget.try_reserve(Kind::Cache, 2_000).unwrap());
    }
    gate.open();
    std::thread::sleep(Duration::from_millis(50));
    assert!(shared.lock().running, "다시 활성화되어 스레드는 계속 돈다");
    assert_eq!(
        budget.used(Kind::Cache),
        2_000,
        "옛 예약은 교체되어 풀렸고 새 예약은 쥔다"
    );
    // 마지막 사본이 사라지는 것과 같은 신호로 끝낸다.
    shared.lock().shutdown = true;
    shared.cv.notify_all();
    t.join().unwrap();
    assert_eq!(budget.used(Kind::Cache), 0);
}

#[test]
fn a_leased_activation_hands_the_reservation_to_the_worker_and_it_comes_back_after_exit() {
    let budget = MemoryBudget::with_cache_limit(1024 * 1024);
    let h = animated(&color_frames(10));
    let lease = budget.try_reserve(Kind::Cache, h.working_bytes(3)).unwrap();
    assert!(h.activate_leased(3, Some(lease)));
    wait_frame(&h, 4);
    assert_eq!(budget.used(Kind::Cache), h.working_bytes(3));
    h.deactivate();
    let shared = Arc::clone(&h.core.shared);
    for _ in 0..2_000 {
        if !shared.lock().running {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(budget.used(Kind::Cache), 0);
    // 활성화에 실패하면(링 0개) 받은 예약도 바로 돌려준다.
    let lease = budget.try_reserve(Kind::Cache, 500).unwrap();
    assert!(!h.activate_leased(0, Some(lease)));
    assert_eq!(budget.used(Kind::Cache), 0);
}
