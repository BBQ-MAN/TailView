//! 렌더러 콜백: egui_wgpu 페인트 콜백(`ImageCallback`·`ClearCallback`)과 텍스처 슬롯 풀(`SlotPool`).
//! 슬롯 하나가 이미지 한 장의 GPU 상태(`ImageRenderer`)를 가진다: 한 장 보기 = 슬롯 1개, 두 쪽 보기 = 2개,
//! 웹툰 = 보이는 장 수만큼(최대 `SLOT_COUNT`). 슬롯은 처음 쓸 때 만든다(파이프라인은 슬롯 0과 나눠 쓴다).

use super::{Fx, ImageRenderer, Place, UploadError, rect_to_ndc};
use eframe::egui;
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;
use tailview_core::{DecodedImage, Orientation, PixelBuffer, Rect, WEBTOON_MAX_PAGES};

/// 텍스처 슬롯 수의 상한 = 웹툰이 한 번에 쥘 수 있는 장 수.
pub const SLOT_COUNT: usize = WEBTOON_MAX_PAGES;

/// 렌더 스레드가 업로드 실패(이미지 번호, 이유)를 앱에 알리는 칸. 앱이 매 프레임 비운다. 두 자리 이상이 같은
/// 프레임에 실패해도 서로 덮어쓰지 않도록 목록이다(`MAX_PENDING_FAILURES`개까지, 앱이 매 프레임 비우므로 넘칠 일은 없다).
pub type UploadFailure = Arc<Mutex<Vec<(u64, UploadError)>>>;

/// 한 번에 쌓아 두는 업로드 실패 수 상한(슬롯 수만큼).
const MAX_PENDING_FAILURES: usize = SLOT_COUNT;

/// 마지막으로 그려진 이미지의 (텍스처 번호, 시각). 넘김 벤치가 "새 이미지가 화면 패스에 그려진 때"를 읽는다.
pub type PaintLog = Arc<Mutex<Option<(u64, Instant)>>>;

/// `ImageCallback::prepare`(텍스처 올리기·그리기 매개변수 쓰기)가 쓴 시간(ns)의 누적. 스크롤 벤치(P9)가 프레임마다 꺼내 UI 프레임
/// 작업 시간에 더한다. 시간 두 번 읽는 비용뿐이라 항상 센다.
static PREPARE_NANOS: AtomicU64 = AtomicU64::new(0);

/// 지금까지 쌓인 `prepare` 시간(ns)을 꺼내고 0으로 되돌린다.
pub fn take_prepare_nanos() -> u64 {
    PREPARE_NANOS.swap(0, Ordering::Relaxed)
}

/// 칸에서 실패를 모두 꺼낸다(비운다).
pub fn take_failure(slot: &UploadFailure) -> Vec<(u64, UploadError)> {
    std::mem::take(&mut *slot.lock().unwrap_or_else(PoisonError::into_inner))
}

/// 슬롯별 렌더러 풀. `CallbackResources`에 하나 들어간다.
pub struct SlotPool {
    slots: Vec<ImageRenderer>,
}

impl SlotPool {
    /// 슬롯 0 하나로 시작한다.
    pub fn new(first: ImageRenderer) -> Self {
        Self { slots: vec![first] }
    }

    /// 슬롯 `i`(없으면 `None`: 아직 안 만들었거나 상한 밖).
    pub fn get(&self, i: usize) -> Option<&ImageRenderer> {
        self.slots.get(i)
    }

    /// 슬롯 `i`를 돌려준다. 아직 없으면 슬롯 0과 파이프라인을 나눠 쓰는 것을 만든다(`SLOT_COUNT` 밖이면 `None`).
    pub fn get_mut(&mut self, i: usize) -> Option<&mut ImageRenderer> {
        if i >= SLOT_COUNT {
            return None;
        }
        while self.slots.len() <= i {
            let next = self.slots.first()?.sibling();
            self.slots.push(next);
        }
        self.slots.get_mut(i)
    }

    /// 만들어진 슬롯 수.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// 슬롯 `i`의 텍스처를 놓는다(만들어지지 않은 슬롯은 그대로 둔다).
    pub fn clear(&mut self, i: usize) {
        if let Some(r) = self.slots.get_mut(i) {
            r.clear();
        }
    }
}

/// 렌더러를 egui_wgpu 콜백 저장소에 넣는다(시작할 때 한 번).
pub fn install(render_state: &egui_wgpu::RenderState) {
    let mut writer = render_state.renderer.write();
    writer
        .callback_resources
        .insert(SlotPool::new(ImageRenderer::new(
            &render_state.device,
            render_state.target_format,
        )));
}

/// 이번 프레임에 올릴 픽셀의 출처.
pub enum Source {
    /// 정지 이미지의 픽셀(`image.still()`).
    Still,
    /// 애니메이션의 이 프레임. `in_place`면 같은 애니메이션의 다음 프레임(같은 크기 텍스처를 갱신).
    Frame {
        pixels: Arc<PixelBuffer>,
        in_place: bool,
    },
    /// 애니메이션의 다음 프레임이 아직 안 풀렸다: 올라간 텍스처(같은 애니메이션의 앞 프레임)를 그대로 그린다.
    Keep,
}

/// 한 프레임에 그릴 이미지 한 장. 캔버스 사각형(콜백 사각형)과 같은 좌표계의 `rect`를 가진다.
pub struct ImageCallback {
    /// 이 이미지를 올리고 그릴 텍스처 슬롯.
    pub slot: usize,
    /// 같은 이미지면 같은 값(다시 올리지 않는다).
    pub id: u64,
    pub image: Arc<DecodedImage>,
    pub source: Source,
    /// 캔버스 왼쪽 위 기준 점 단위 사각형.
    pub rect: Rect,
    pub canvas: egui::Vec2,
    pub orientation: Orientation,
    /// 보기 처리·확대 필터·알파 무시(그릴 때 적용, 텍스처는 원본 그대로).
    pub fx: Fx,
    /// 처음 그려진 시각(벤치용).
    pub first_paint: Arc<OnceLock<Instant>>,
    /// 그릴 때마다 갱신하는 마지막 그리기 기록(벤치용).
    pub paints: PaintLog,
    /// 업로드 실패를 앱에 알리는 칸.
    pub failure: UploadFailure,
    /// 실패를 알린 뒤 화면을 다시 그리게 깨운다(가만히 있어도 배너가 뜨도록).
    pub ctx: egui::Context,
}

/// 슬롯들의 GPU 텍스처를 놓는다(콜백 한 번): 이미지를 닫았거나, 두 쪽 보기가 끝났거나, 웹툰에서 장이 화면을 벗어났다.
pub struct ClearCallback {
    pub slots: Vec<usize>,
}

impl CallbackTrait for ClearCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(pool) = resources.get_mut::<SlotPool>() {
            for &i in &self.slots {
                pool.clear(i);
            }
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        _pass: &mut wgpu::RenderPass<'static>,
        _resources: &CallbackResources,
    ) {
    }
}

impl ImageCallback {
    fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        resources: &mut CallbackResources,
    ) {
        let Some(r) = resources
            .get_mut::<SlotPool>()
            .and_then(|pool| pool.get_mut(self.slot))
        else {
            return;
        };
        r.set_fx(self.fx);
        let (pixels, in_place) = match &self.source {
            // 올라간 텍스처를 그대로 쓴다(위치만 맞춘다).
            Source::Keep => {
                r.set_params(
                    queue,
                    rect_to_ndc(self.rect, (self.canvas.x, self.canvas.y)),
                    self.orientation,
                );
                return;
            }
            Source::Frame { pixels, in_place } => (Some(pixels.as_ref()), *in_place),
            Source::Still => (self.image.still(), false),
        };
        // 그릴 픽셀이 없으면 직전 이미지의 텍스처가 남아 그려지지 않게 비운다.
        let Some(pixels) = pixels else {
            r.clear();
            return;
        };
        let rect_ndc = rect_to_ndc(self.rect, (self.canvas.x, self.canvas.y));
        match r.prepare_image(
            device,
            queue,
            self.id,
            pixels,
            in_place,
            Place::new(rect_ndc, self.orientation),
        ) {
            Ok(()) => {}
            Err(e) => {
                let mut pending = self.failure.lock().unwrap_or_else(PoisonError::into_inner);
                // 새 실패를 남길 때만 다시 그리게 한다(칸이 찼는데 같은 실패가 되풀이돼도 재그리기를 부르지 않는다).
                let recorded = pending.len() < MAX_PENDING_FAILURES;
                if recorded {
                    pending.push((self.id, e));
                }
                drop(pending);
                if recorded {
                    self.ctx.request_repaint();
                }
            }
        }
    }
}

impl CallbackTrait for ImageCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let started = Instant::now();
        self.upload(device, queue, resources);
        let took = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        PREPARE_NANOS.fetch_add(took, Ordering::Relaxed);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let drawn = resources
            .get::<SlotPool>()
            .and_then(|pool| pool.get(self.slot))
            .is_some_and(|r| r.draw(pass));
        if drawn {
            let now = Instant::now();
            let _ = self.first_paint.set(now);
            *self.paints.lock().unwrap_or_else(PoisonError::into_inner) = Some((self.id, now));
        }
    }
}
