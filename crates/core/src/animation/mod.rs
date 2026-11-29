//! 애니메이션(GIF·WebP·APNG, #F1~#F3, threat-model S6).
//! - `scan`: 머리만 훑어 캔버스·프레임 수·지연·반복을 얻고 상한을 검사한다(프레임 ≤ 10,000, 캔버스 ≤ 64 MP,
//!   프레임 ≤ 캔버스, 지연 ≤ 10 ms는 100 ms).
//! - `Playback`: 시간을 인자로 받는 재생 상태기계(가짜 시계로 시험).
//! - `AnimationHandle`: 0번 프레임(포스터)과 파일 바이트를 쥐고, 활성화되면 전용 스레드가 프레임을 앞에서부터
//!   풀어 링(≤ 8개)에 둔다. 합성(disposal·blend)은 image 크레이트 디코더가 한다.

mod playback;
mod scan;
mod stream;
pub(crate) mod ugoira;

pub use playback::Playback;
pub use scan::{may_animate, scan};
pub use stream::{FrameSource, Ring, Step, Streamer, open_frames};
pub use ugoira::scan_ugoira;

use crate::cache::Reservation;
use crate::decode::DecodeOptions;
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::orientation::Orientation;
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// 프레임 수 상한.
pub const MAX_FRAMES: u32 = 10_000;
/// 캔버스 픽셀 수 상한(64 MP).
pub const MAX_CANVAS_PIXELS: u64 = 64 * 1024 * 1024;
/// 메모리에 둘 프레임 수의 절대 상한.
pub const MAX_RING: usize = 8;
/// 이 지연(ms) 이하는 `FALLBACK_DELAY_MS`로 올린다(브라우저와 같은 관례).
pub const MIN_DELAY_MS: u32 = 10;
pub const FALLBACK_DELAY_MS: u32 = 100;
/// 디코더가 캔버스 크기 버퍼를 이만큼 더 쥔다(합성 캔버스·직전 캔버스·돌려주는 프레임).
pub const DECODER_CANVASES: u64 = 3;

/// 지연 보정: 10 ms 이하(0 포함)는 100 ms.
pub fn fix_delay(ms: u32) -> u32 {
    if ms <= MIN_DELAY_MS {
        FALLBACK_DELAY_MS
    } else {
        ms
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimFormat {
    Gif,
    Apng,
    WebP,
    /// ZIP + `animation.json`(M9c). 프레임은 ZIP 안 JPEG·PNG.
    Ugoira,
}

/// 반복. `Times(n)`은 끝까지 n번 재생한다는 뜻이다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loops {
    Infinite,
    Times(u32),
}

/// 머리 훑기 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimInfo {
    pub format: AnimFormat,
    pub width: u32,
    pub height: u32,
    /// 프레임별 지연(ms, 보정 뒤).
    pub delays_ms: Vec<u32>,
    pub loops: Loops,
}

#[derive(Default)]
struct St {
    want: u32,
    active: bool,
    running: bool,
    shutdown: bool,
    error: Option<ViewerError>,
    failed_at: Option<u32>,
    /// 풀기 작업이 쥔 메모리 예약(링 + 디코더 캔버스). 작업 스레드가 디코더·링을 놓은 뒤에 돌려준다.
    lease: Option<Reservation>,
}

struct Shared {
    st: Mutex<St>,
    cv: Condvar,
    ring: Mutex<Ring>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn ring(&self) -> MutexGuard<'_, Ring> {
        self.ring.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Core {
    info: AnimInfo,
    bytes: Arc<Vec<u8>>,
    poster: Arc<PixelBuffer>,
    limits: Limits,
    shared: Arc<Shared>,
    id: u64,
}

impl Drop for Core {
    fn drop(&mut self) {
        // 마지막 사본이 사라졌다: 작업 스레드를 끝낸다.
        self.shared.lock().shutdown = true;
        self.shared.cv.notify_all();
    }
}

/// 애니메이션 한 개(복제는 값싸다). 마지막 사본이 버려지면 작업 스레드가 끝난다.
#[derive(Clone)]
pub struct AnimationHandle {
    core: Arc<Core>,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl std::fmt::Debug for AnimationHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnimationHandle")
            .field("frames", &self.frame_count())
            .field("canvas", &self.canvas())
            .finish()
    }
}

impl PartialEq for AnimationHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.core, &other.core)
    }
}
impl Eq for AnimationHandle {}

impl AnimationHandle {
    fn new(info: AnimInfo, bytes: Vec<u8>, poster: PixelBuffer, limits: Limits) -> Self {
        Self {
            core: Arc::new(Core {
                info,
                bytes: Arc::new(bytes),
                poster: Arc::new(poster),
                limits,
                shared: Arc::new(Shared {
                    st: Mutex::new(St::default()),
                    cv: Condvar::new(),
                    ring: Mutex::new(Ring::default()),
                }),
                id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            }),
        }
    }

    /// 프로세스 안에서 유일한 번호(텍스처 갱신 판별용).
    pub fn id(&self) -> u64 {
        self.core.id
    }
    /// 프레임 수(머리 훑기 값).
    pub fn frame_count(&self) -> u32 {
        u32::try_from(self.core.info.delays_ms.len()).unwrap_or(u32::MAX)
    }
    /// 풀 수 있는 프레임 수(뒤쪽을 풀지 못하면 그 앞까지).
    pub fn available_count(&self) -> u32 {
        self.core
            .shared
            .lock()
            .failed_at
            .map_or(self.frame_count(), |at| at.max(1).min(self.frame_count()))
    }
    /// 캔버스 크기.
    pub fn canvas(&self) -> (u32, u32) {
        (self.core.info.width, self.core.info.height)
    }
    /// 프레임별 지연(ms, 보정 뒤).
    pub fn delays_ms(&self) -> &[u32] {
        &self.core.info.delays_ms
    }
    pub fn loops(&self) -> Loops {
        self.core.info.loops
    }
    pub fn format(&self) -> AnimFormat {
        self.core.info.format
    }
    /// 총 재생 시간(ms).
    pub fn total_ms(&self) -> u64 {
        self.core.info.delays_ms.iter().map(|&d| u64::from(d)).sum()
    }
    /// 0번 프레임. 늘 있다.
    pub fn poster(&self) -> &Arc<PixelBuffer> {
        &self.core.poster
    }
    /// 프레임 하나의 바이트(캔버스 × 4).
    pub fn frame_bytes(&self) -> u64 {
        u64::from(self.core.info.width) * u64::from(self.core.info.height) * 4
    }
    /// 캐시에 상주하는 바이트: 파일 바이트 + 포스터.
    pub fn retained_bytes(&self) -> u64 {
        self.core.bytes.len() as u64 + self.frame_bytes()
    }
    /// 활성화되어 링 `cap`개로 풀 때 더 쥐는 바이트(링 + 디코더 내부 캔버스).
    pub fn working_bytes(&self, cap: usize) -> u64 {
        (cap as u64 + DECODER_CANVASES) * self.frame_bytes()
    }
    /// 풀다가 멈춘 이유(없으면 `None`).
    pub fn error(&self) -> Option<ViewerError> {
        self.core.shared.lock().error.clone()
    }
    /// 지금 메모리에 있는 프레임 수(0번 제외).
    pub fn ring_len(&self) -> usize {
        self.core.shared.ring().len()
    }

    /// 프레임 `index`의 픽셀(있을 때). 부르면 그 프레임을 "지금 보는 것"으로 알려 작업 스레드가 앞을 미리 푼다.
    /// 아직 풀리지 않았거나 활성화되지 않았으면 `None`(다음에 다시 부른다).
    pub fn frame(&self, index: u32) -> Option<Arc<PixelBuffer>> {
        if index >= self.available_count() {
            return None;
        }
        {
            let mut st = self.core.shared.lock();
            if st.active && st.want != index {
                st.want = index;
                self.core.shared.cv.notify_all();
            }
        }
        if index == 0 {
            return Some(Arc::clone(&self.core.poster));
        }
        self.core.shared.ring().get(index)
    }

    /// 링 `cap`개(≤ 8)로 풀기를 시작한다. 스레드를 못 만들면 `false`(정지 이미지로 보인다).
    pub fn activate(&self, cap: usize) -> bool {
        self.activate_leased(cap, None)
    }

    /// `activate`와 같되, 풀기 작업의 메모리 예약(`lease`)을 작업 스레드에 넘긴다. 스레드가 디코더와 링을 놓은 뒤에
    /// (보던 곳에서 벗어난 뒤 진행 중이던 디코드가 끝나고서) 돌려준다: 예약이 실제 메모리보다 먼저 풀리지 않는다.
    /// 활성화에 실패하면 예약은 바로 돌려준다.
    pub fn activate_leased(&self, cap: usize, lease: Option<Reservation>) -> bool {
        let cap = cap.min(MAX_RING);
        let mut st = self.core.shared.lock();
        if cap == 0 || st.shutdown {
            return false;
        }
        self.core.shared.ring().cap = cap;
        st.active = true;
        if !st.running {
            let (core, shared) = (Arc::clone(&self.core.bytes), Arc::clone(&self.core.shared));
            let job = (
                self.core.info.format,
                self.canvas(),
                self.frame_count(),
                self.core.limits.clone(),
            );
            let spawned = std::thread::Builder::new()
                .name("tailview-anim".into())
                .stack_size(16 * 1024 * 1024)
                .spawn(move || worker(&shared, &core, job));
            if spawned.is_err() {
                st.active = false;
                return false;
            }
            st.running = true;
        }
        if lease.is_some() {
            st.lease = lease;
        }
        self.core.shared.cv.notify_all();
        true
    }

    /// 풀기를 멈추고 링을 비운다(보던 것에서 벗어났다). 포스터는 남는다.
    pub fn deactivate(&self) {
        let mut st = self.core.shared.lock();
        st.active = false;
        st.want = 0;
        self.core.shared.ring().frames.clear();
        self.core.shared.cv.notify_all();
    }
}

type Job = (AnimFormat, (u32, u32), u32, Limits);

/// 작업 스레드 본체. 활성화 중에만 돈다.
fn worker(shared: &Shared, bytes: &[u8], (format, canvas, count, limits): Job) {
    worker_with(
        shared,
        || open_frames(bytes, format, canvas, &limits),
        count,
        limits.decode_timeout(),
    );
}

/// 원본을 여는 방법(`make`)을 받는 작업 스레드 본체(시험이 가짜 원본을 꽂는다). 활성화가 끝나면 디코더를 놓고, 링을
/// 비우고, 그 뒤에 메모리 예약을 돌려주고 끝난다. 정리 중에 다시 활성화됐으면 원본을 새로 열어 계속 돈다.
fn worker_with<'a, F>(shared: &Shared, mut make: F, count: u32, timeout: Duration)
where
    F: FnMut() -> Result<Box<dyn FrameSource + 'a>, ViewerError>,
{
    loop {
        decode_while_active(shared, &mut make, count, timeout); // 끝나면 디코더(Streamer)가 버려진다
        let mut st = shared.lock();
        if st.active && !st.shutdown {
            continue;
        }
        shared.ring().frames.clear();
        st.lease = None;
        st.running = false;
        return;
    }
}

fn decode_while_active<'a, F>(shared: &Shared, make: &mut F, count: u32, timeout: Duration)
where
    F: FnMut() -> Result<Box<dyn FrameSource + 'a>, ViewerError>,
{
    let mut streamer = Streamer::new(make, count, Box::new(Instant::now), timeout);
    let mut failed = false;
    loop {
        let want = {
            let st = shared.lock();
            if st.shutdown || !st.active {
                return;
            }
            st.want
        };
        let step = if failed {
            Step::Idle
        } else {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                streamer.work(want, &shared.ring)
            }))
            .unwrap_or_else(|_| Step::Failed {
                at: streamer.next_index(),
                error: ViewerError::new(ErrorKind::Internal, "animation worker panicked"),
            })
        };
        match step {
            Step::Progress => continue,
            Step::Idle => {}
            Step::Failed { at, error } => {
                failed = true;
                let mut st = shared.lock();
                st.error = Some(error);
                st.failed_at = Some(at);
            }
        }
        let mut st = shared.lock();
        while st.want == want && st.active && !st.shutdown {
            st = shared.cv.wait(st).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// 애니메이션으로 판명된 파일을 연다: 0번 프레임을 풀어 포스터로 두고 바이트를 쥔다(프레임은 활성화될 때 푼다).
pub fn decode_animated(
    bytes: Vec<u8>,
    info: AnimInfo,
    opts: &DecodeOptions,
) -> Result<DecodedImage, ViewerError> {
    let (w, h) = (info.width, info.height);
    let l = &opts.limits;
    if w > l.max_side() || h > l.max_side() || u64::from(w) * u64::from(h) > l.max_pixels() {
        return Err(ViewerError::new(
            ErrorKind::TooLarge,
            "animation canvas exceeds limit",
        ));
    }
    let frame_bytes = u64::from(w) * u64::from(h) * 4;
    // 상주 바이트(파일 + 포스터)가 한 장 상한을 넘으면 열지 않는다.
    if (bytes.len() as u64).saturating_add(frame_bytes) > l.max_buffer_bytes() {
        return Err(ViewerError::new(
            ErrorKind::OutOfMemory,
            "animation exceeds buffer limit",
        ));
    }
    opts.cancel.check()?;
    let poster = {
        let mut source = open_frames(&bytes, info.format, (w, h), l)?;
        source
            .next_frame()?
            .ok_or_else(|| ViewerError::new(ErrorKind::Corrupt, "animation has no frames"))?
    };
    opts.cancel.check()?;
    Ok(DecodedImage {
        frames: Frames::Animated(AnimationHandle::new(info, bytes, poster, l.clone())),
        width: w,
        height: h,
        source_width: w,
        source_height: h,
        color: ColorInfo::default(),
        orientation: Orientation::Normal,
        level: Level::Full,
    })
}

#[cfg(test)]
pub(crate) mod testgen;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_ugoira;
