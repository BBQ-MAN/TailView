//! 스트리밍 디코드(threat-model S6): 프레임을 앞에서부터 순서대로만 풀고, 메모리에는 최근 `cap`개(≤ 8개 또는 캐시/4)만
//! 둔다. 뒤로 가거나 링 밖으로 건너뛰면 처음부터 다시 풀어 따라잡는다. 한 번의 따라잡기(탐색) 디코드 시간은 상한(기본
//! 10초)을 넘기면 실패로 끝낸다. 논리(`Streamer`)는 스레드·실제 디코더와 무관해서 가짜 원본·가짜 시계로 시험한다.

use super::{AnimFormat, MAX_RING};
use crate::decode::{Format, decoder_input, map_image_err};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::pixels::{PixelBuffer, PixelFormat};
use image::AnimationDecoder;
use image::ImageDecoder as _;
use std::collections::VecDeque;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// 합성이 끝난 캔버스 크기 프레임을 순서대로 내는 원본.
pub trait FrameSource {
    /// 다음 프레임. 끝이면 `Ok(None)`.
    fn next_frame(&mut self) -> Result<Option<PixelBuffer>, ViewerError>;
}

/// 메모리에 둔 프레임들(최근 `cap`개, 색인 오름차순). 0번(포스터)은 따로 쥐므로 여기에 없다.
#[derive(Debug, Default)]
pub struct Ring {
    pub(super) frames: VecDeque<(u32, Arc<PixelBuffer>)>,
    pub(super) cap: usize,
}

impl Ring {
    pub fn get(&self, index: u32) -> Option<Arc<PixelBuffer>> {
        self.frames
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, f)| Arc::clone(f))
    }
    pub fn len(&self) -> usize {
        self.frames.len()
    }
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
    fn push(&mut self, index: u32, frame: Arc<PixelBuffer>) {
        self.frames.push_back((index, frame));
        while self.frames.len() > self.cap.min(MAX_RING) {
            self.frames.pop_front();
        }
    }
}

/// `Streamer::work`의 결과.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// 지금 원하는 프레임·앞선 프레임이 모두 있다.
    Idle,
    /// 프레임 하나를 풀었다(더 할 일이 있을 수 있다).
    Progress,
    /// 더는 풀 수 없다(`at`부터 뒤 프레임은 없다).
    Failed { at: u32, error: ViewerError },
}

/// 앞서 풀 프레임 수: 링 크기에서 지금 프레임 하나와(3개 이상이면) 되돌아가기용 한 장을 뺀다.
fn ahead(cap: usize) -> u32 {
    let keep_back = usize::from(cap >= 3);
    u32::try_from(cap.saturating_sub(1 + keep_back)).unwrap_or(0)
}

pub struct Streamer<'a, F> {
    make: F,
    source: Option<Box<dyn FrameSource + 'a>>,
    /// 원본이 다음에 내놓을 프레임 번호.
    next: u32,
    count: u32,
    clock: Box<dyn Fn() -> Instant + 'a>,
    limit: Duration,
    /// 마지막으로 쉰 뒤 지금까지 쓴 디코드 시간.
    spent: Duration,
}

impl<'a, F> Streamer<'a, F>
where
    F: FnMut() -> Result<Box<dyn FrameSource + 'a>, ViewerError>,
{
    pub fn new(make: F, count: u32, clock: Box<dyn Fn() -> Instant + 'a>, limit: Duration) -> Self {
        Self {
            make,
            source: None,
            next: 0,
            count,
            clock,
            limit,
            spent: Duration::ZERO,
        }
    }

    /// 지금 `want` 프레임을 보고 있다: 필요한 프레임이 링에 없으면 하나를 푼다(한 번에 하나).
    pub fn work(&mut self, want: u32, ring: &Mutex<Ring>) -> Step {
        let (cap, missing) = {
            let r = ring.lock().unwrap_or_else(PoisonError::into_inner);
            // 링은 `MAX_RING`을 넘겨 담지 않으므로 앞서 풀 수도 그 크기를 기준으로 한다(아니면 영영 못 채운다).
            let cap = r.cap.min(MAX_RING);
            let last = want
                .saturating_add(ahead(cap))
                .min(self.count.saturating_sub(1));
            // 0번은 포스터라 링에 없다. 링에 없는 가장 앞 프레임이 지금 필요한 것.
            let missing = (want.max(1)..=last).find(|&i| r.get(i).is_none());
            (cap, missing)
        };
        let Some(missing) = missing else {
            self.spent = Duration::ZERO;
            return Step::Idle;
        };
        if cap == 0 {
            return Step::Idle;
        }
        if missing < self.next || self.source.is_none() {
            // 되돌아갔다(또는 처음): 원본을 새로 열어 0번부터 다시 푼다.
            match (self.make)() {
                Ok(s) => self.source = Some(s),
                Err(error) => return Step::Failed { at: missing, error },
            }
            self.next = 0;
            ring.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .frames
                .clear();
        }
        let Some(source) = self.source.as_mut() else {
            return Step::Idle;
        };
        let started = (self.clock)();
        let frame = source.next_frame();
        self.spent += (self.clock)().saturating_duration_since(started);
        let index = self.next;
        let fail = |error| Step::Failed { at: index, error };
        match frame {
            Err(e) => return fail(e),
            Ok(None) => {
                return fail(ViewerError::new(
                    ErrorKind::Corrupt,
                    "fewer frames than declared",
                ));
            }
            Ok(Some(buf)) => {
                self.next = index.saturating_add(1);
                if index > 0 {
                    ring.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(index, Arc::new(buf));
                }
            }
        }
        if self.spent > self.limit {
            return fail(ViewerError::new(
                ErrorKind::Timeout,
                "animation decode time limit",
            ));
        }
        // 보는 프레임이 링에 들어왔다: 느리지만 따라가는 재생은 쉴 틈 없이 계속 풀어도 한도를 새로 시작한다.
        // 한도는 "보는 프레임에 닿지 못하는 따라잡기"와 "프레임 하나가 한도보다 오래 걸림"을 막는다.
        if index == want {
            self.spent = Duration::ZERO;
        }
        Step::Progress
    }

    /// 원본이 다음에 내놓을 프레임 번호(시험·실패 위치 보고용).
    pub fn next_index(&self) -> u32 {
        self.next
    }
}

// ---- image 크레이트 원본 ------------------------------------------------------------------------

struct ImageFrames<'a> {
    frames: image::Frames<'a>,
    canvas: (u32, u32),
}

impl FrameSource for ImageFrames<'_> {
    fn next_frame(&mut self) -> Result<Option<PixelBuffer>, ViewerError> {
        // 의존 크레이트(특히 APNG)의 패닉도 이 애니메이션만의 실패로 끝낸다.
        let next = catch_unwind(AssertUnwindSafe(|| self.frames.next()))
            .map_err(|_| ViewerError::new(ErrorKind::Internal, "animation decoder panicked"))?;
        let Some(frame) = next else { return Ok(None) };
        let buf = frame.map_err(map_image_err)?.into_buffer();
        if buf.dimensions() != self.canvas {
            return Err(ViewerError::new(
                ErrorKind::Corrupt,
                "frame size differs from the canvas",
            ));
        }
        Ok(Some(PixelBuffer {
            format: PixelFormat::Rgba8,
            width: buf.width(),
            height: buf.height(),
            bytes: buf.into_raw(),
        }))
    }
}

fn image_limits(limits: &Limits) -> image::Limits {
    let mut il = image::Limits::default();
    il.max_image_width = Some(limits.max_side());
    il.max_image_height = Some(limits.max_side());
    il.max_alloc = Some(limits.max_inflight_bytes());
    il
}

/// 바이트에서 합성된 프레임을 내는 원본을 연다(GIF·APNG·WebP·UGOIRA). 열 때마다 0번부터 시작한다.
pub fn open_frames<'a>(
    bytes: &'a [u8],
    format: AnimFormat,
    canvas: (u32, u32),
    limits: &Limits,
) -> Result<Box<dyn FrameSource + 'a>, ViewerError> {
    if format == AnimFormat::Ugoira {
        // `zip`·JSON 파서(의존 크레이트)의 패닉도 그 파일만 실패시킨다.
        return catch_unwind(AssertUnwindSafe(|| {
            super::ugoira::open(bytes, canvas, limits)
        }))
        .map_err(|_| ViewerError::new(ErrorKind::Internal, "ugoira opener panicked"))?;
    }
    let opened = catch_unwind(AssertUnwindSafe(
        || -> Result<image::Frames<'a>, ViewerError> {
            match format {
                AnimFormat::Gif => {
                    let mut d = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
                        .map_err(map_image_err)?;
                    d.set_limits(image_limits(limits)).map_err(map_image_err)?;
                    Ok(d.into_frames())
                }
                AnimFormat::Apng => {
                    let input = decoder_input(bytes, Format::Png, limits)?;
                    let d =
                        image::codecs::png::PngDecoder::with_limits(input, image_limits(limits))
                            .map_err(map_image_err)?;
                    Ok(d.apng().map_err(map_image_err)?.into_frames())
                }
                AnimFormat::WebP => {
                    let mut d = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))
                        .map_err(map_image_err)?;
                    d.set_limits(image_limits(limits)).map_err(map_image_err)?;
                    // 배경 처분이 실제로 지우게 한다(기본은 아무것도 안 지운다). 배경은 투명(GIF·APNG·브라우저와 같게).
                    d.set_background_color(image::Rgba([0, 0, 0, 0]))
                        .map_err(map_image_err)?;
                    Ok(d.into_frames())
                }
                AnimFormat::Ugoira => Err(ViewerError::new(
                    ErrorKind::Internal,
                    "ugoira is opened before this match",
                )),
            }
        },
    ))
    .map_err(|_| ViewerError::new(ErrorKind::Internal, "animation decoder panicked"))??;
    Ok(Box::new(ImageFrames {
        frames: opened,
        canvas,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn buf(tag: u8) -> PixelBuffer {
        PixelBuffer {
            format: PixelFormat::Rgba8,
            width: 1,
            height: 1,
            bytes: vec![tag, 0, 0, 255],
        }
    }

    /// 프레임 `n`개를 내는 가짜 원본. 한 프레임을 풀 때마다 가짜 시계가 `cost`만큼 간다.
    struct Fake {
        n: u32,
        at: u32,
        cost: Duration,
        now: Rc<Cell<Instant>>,
    }
    impl FrameSource for Fake {
        fn next_frame(&mut self) -> Result<Option<PixelBuffer>, ViewerError> {
            self.now.set(self.now.get() + self.cost);
            if self.at >= self.n {
                return Ok(None);
            }
            self.at += 1;
            Ok(Some(buf(u8::try_from(self.at - 1).unwrap_or(255))))
        }
    }

    struct Rig {
        ring: Mutex<Ring>,
        now: Rc<Cell<Instant>>,
        opened: Rc<Cell<u32>>,
    }

    impl Rig {
        fn new(cap: usize) -> Self {
            Self {
                ring: Mutex::new(Ring {
                    frames: VecDeque::new(),
                    cap,
                }),
                now: Rc::new(Cell::new(Instant::now())),
                opened: Rc::new(Cell::new(0)),
            }
        }
        fn streamer<'a>(
            &'a self,
            frames: u32,
            declared: u32,
            cost: Duration,
            limit: Duration,
        ) -> Streamer<'a, impl FnMut() -> Result<Box<dyn FrameSource + 'a>, ViewerError>> {
            let (now, opened) = (Rc::clone(&self.now), Rc::clone(&self.opened));
            let clock_now = Rc::clone(&self.now);
            Streamer::new(
                move || {
                    opened.set(opened.get() + 1);
                    Ok(Box::new(Fake {
                        n: frames,
                        at: 0,
                        cost,
                        now: Rc::clone(&now),
                    }) as Box<dyn FrameSource>)
                },
                declared,
                Box::new(move || clock_now.get()),
                limit,
            )
        }
        fn indices(&self) -> Vec<u32> {
            let r = self.ring.lock().unwrap();
            r.frames.iter().map(|(i, _)| *i).collect()
        }
    }

    fn run_to_idle<'a, F>(s: &mut Streamer<'a, F>, want: u32, ring: &Mutex<Ring>) -> Step
    where
        F: FnMut() -> Result<Box<dyn FrameSource + 'a>, ViewerError>,
    {
        for _ in 0..100_000 {
            match s.work(want, ring) {
                Step::Progress => {}
                other => return other,
            }
        }
        panic!("work never became idle");
    }

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn the_ring_never_holds_more_than_cap_frames_however_far_it_runs() {
        let rig = Rig::new(4);
        let mut s = rig.streamer(500, 500, MS, Duration::from_secs(60));
        for want in [1u32, 5, 100, 499] {
            assert_eq!(run_to_idle(&mut s, want, &rig.ring), Step::Idle);
            assert!(rig.ring.lock().unwrap().len() <= 4, "want {want}");
            assert!(rig.ring.lock().unwrap().get(want).is_some(), "want {want}");
        }
        assert_eq!(rig.opened.get(), 1, "앞으로만 가면 원본은 한 번만 연다");
    }

    #[test]
    fn at_most_eight_frames_even_when_a_bigger_cap_is_asked() {
        let rig = Rig::new(64);
        let mut s = rig.streamer(100, 100, MS, Duration::from_secs(60));
        assert_eq!(
            run_to_idle(&mut s, 50, &rig.ring),
            Step::Idle,
            "큰 상한을 물어도 8개로 채우고 쉰다"
        );
        assert!(rig.ring.lock().unwrap().len() <= MAX_RING);
    }

    #[test]
    fn it_prefetches_ahead_and_keeps_one_frame_behind_for_stepping_back() {
        let rig = Rig::new(8);
        let mut s = rig.streamer(50, 50, MS, Duration::from_secs(60));
        run_to_idle(&mut s, 10, &rig.ring);
        let have = rig.indices();
        assert!(have.contains(&10) && have.contains(&16), "{have:?}");
        run_to_idle(&mut s, 11, &rig.ring);
        let opened = rig.opened.get();
        // 한 장 뒤로: 링에 아직 있다 → 다시 열지 않는다.
        run_to_idle(&mut s, 10, &rig.ring);
        assert_eq!(rig.opened.get(), opened, "{:?}", rig.indices());
    }

    #[test]
    fn going_back_past_the_ring_reopens_from_the_start_and_catches_up() {
        let rig = Rig::new(4);
        let mut s = rig.streamer(100, 100, MS, Duration::from_secs(60));
        run_to_idle(&mut s, 60, &rig.ring);
        assert_eq!(rig.opened.get(), 1);
        run_to_idle(&mut s, 5, &rig.ring);
        assert_eq!(rig.opened.get(), 2);
        assert!(rig.ring.lock().unwrap().get(5).is_some());
    }

    #[test]
    fn frame_zero_is_the_poster_so_the_ring_never_stores_it() {
        let rig = Rig::new(4);
        let mut s = rig.streamer(10, 10, MS, Duration::from_secs(60));
        run_to_idle(&mut s, 0, &rig.ring);
        assert!(!rig.indices().contains(&0));
        assert!(rig.indices().contains(&1), "다음 프레임은 미리 푼다");
    }

    #[test]
    fn a_single_frame_ring_decodes_only_the_wanted_frame() {
        let rig = Rig::new(1);
        let mut s = rig.streamer(10, 10, MS, Duration::from_secs(60));
        run_to_idle(&mut s, 3, &rig.ring);
        assert_eq!(rig.indices(), vec![3]);
    }

    #[test]
    fn a_zero_sized_ring_does_nothing() {
        let rig = Rig::new(0);
        let mut s = rig.streamer(10, 10, MS, Duration::from_secs(60));
        assert_eq!(s.work(3, &rig.ring), Step::Idle);
        assert_eq!(rig.opened.get(), 0);
    }

    #[test]
    fn total_decode_time_over_the_limit_fails_with_timeout_and_keeps_what_was_decoded() {
        // 프레임 하나에 1초: 10초 한도는 11번째 프레임에서 넘는다(가짜 시계, 실제 시간은 안 흐른다).
        let rig = Rig::new(4);
        let mut s = rig.streamer(
            10_000,
            10_000,
            Duration::from_secs(1),
            Duration::from_secs(10),
        );
        let step = run_to_idle(&mut s, 9_999, &rig.ring);
        let Step::Failed { at, error } = step else {
            panic!("expected failure, got {step:?}");
        };
        assert_eq!(error.kind, ErrorKind::Timeout);
        assert_eq!(at, 10, "11번째 프레임(색인 10)에서 한도를 넘었다");
    }

    #[test]
    fn the_time_budget_restarts_after_the_decoder_catches_up() {
        // 프레임당 300ms, 한도 1초, 링 2개(앞 1장): 5번을 보려면 7프레임을 풀어야 해서(2.1초) 실패하지만,
        // 한 장씩 따라가면 쉴 때마다 한도가 새로 시작해 끝까지 간다.
        let rig = Rig::new(2);
        let mut s = rig.streamer(100, 100, Duration::from_millis(300), Duration::from_secs(1));
        assert!(matches!(
            run_to_idle(&mut s, 5, &rig.ring),
            Step::Failed { .. }
        ));
        let rig = Rig::new(2);
        let mut s = rig.streamer(100, 100, Duration::from_millis(300), Duration::from_secs(1));
        for want in 1..=30 {
            assert_eq!(
                run_to_idle(&mut s, want, &rig.ring),
                Step::Idle,
                "want {want}"
            );
        }
    }

    #[test]
    fn slow_but_steady_playback_never_times_out_because_each_wanted_frame_restarts_the_budget() {
        // 프레임당 800ms, 한도 2초: 보는 쪽이 디코드가 끝나자마자 다음 프레임을 원하면(쉴 틈이 없다) 예전에는 3프레임째에
        // 누적 시간이 한도를 넘어 영구 실패했다. 보는 프레임이 링에 들어올 때마다 한도가 새로 시작해야 한다.
        let rig = Rig::new(2);
        let mut s = rig.streamer(200, 200, Duration::from_millis(800), Duration::from_secs(2));
        let mut decoded_after_wanted = 0;
        for want in 1..=150u32 {
            while rig.ring.lock().unwrap().get(want).is_none() {
                match s.work(want, &rig.ring) {
                    Step::Progress => decoded_after_wanted += 1,
                    other => panic!("want {want}: {other:?}"),
                }
            }
        }
        assert!(decoded_after_wanted >= 150, "쉬지 않고 계속 풀었다");
    }

    #[test]
    fn a_catch_up_decode_that_never_reaches_the_wanted_frame_still_times_out() {
        // 되돌아가 처음부터 따라잡는 디코드는 보는 프레임에 닿기 전까지 시간이 쌓여 한도를 넘는다(위 시험과 반대 경계).
        let rig = Rig::new(2);
        let mut s = rig.streamer(200, 200, Duration::from_millis(800), Duration::from_secs(2));
        let step = run_to_idle(&mut s, 100, &rig.ring);
        assert!(matches!(step, Step::Failed { error, .. } if error.kind == ErrorKind::Timeout));
    }

    #[test]
    fn one_frame_slower_than_the_whole_limit_still_times_out() {
        let rig = Rig::new(2);
        let mut s = rig.streamer(10, 10, Duration::from_secs(3), Duration::from_secs(2));
        let step = run_to_idle(&mut s, 1, &rig.ring);
        assert!(matches!(step, Step::Failed { error, .. } if error.kind == ErrorKind::Timeout));
    }

    #[test]
    fn a_source_that_ends_early_fails_at_the_first_missing_frame() {
        let rig = Rig::new(4);
        let mut s = rig.streamer(3, 10, MS, Duration::from_secs(60));
        let step = run_to_idle(&mut s, 8, &rig.ring);
        let Step::Failed { at, error } = step else {
            panic!("{step:?}");
        };
        assert_eq!((at, error.kind), (3, ErrorKind::Corrupt));
    }

    #[test]
    fn open_errors_become_a_failure_not_a_panic() {
        let ring = Mutex::new(Ring {
            frames: VecDeque::new(),
            cap: 4,
        });
        let mut s = Streamer::new(
            || Err(ViewerError::new(ErrorKind::Corrupt, "x")),
            5,
            Box::new(Instant::now),
            Duration::from_secs(1),
        );
        assert!(matches!(s.work(2, &ring), Step::Failed { at: 2, .. }));
    }
}
