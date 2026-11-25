//! 이미지 렌더러(architecture.md C1): egui 텍스처가 아니라 자체 wgpu 파이프라인·WGSL을 egui_wgpu 페인트
//! 콜백으로 그린다. 텍스처는 `Rgba8Unorm`(sRGB 값 그대로), 방향·뒤집기는 정점 셰이더에서, 직선 알파는 픽셀 셰이더에서
//! 곱한다. 보간은 선형.
//!
//! TileGrid(M3, D-40): 이미지는 한 변 `tile_side`(기본 2048, 장치 한도 − 2 이하)의 타일로 나눠 올린다. 화면에
//! 보이는 타일만 올리고(`MAX_RESIDENT_TILES`개까지 남긴다), 한 장에 들어가는 작은 이미지는 타일 하나(덧댐 없음)다.
//! 여러 타일이면 이웃 픽셀 1칸을 덧대 보간이 타일 경계에서도 한 장짜리와 같게 한다.

use eframe::egui;
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;
use tailview_core::{
    DecodedImage, ErrorKind, Orientation, PixelBuffer, PixelFormat, Rect, ViewerError,
};

/// 타일 한 변(픽셀). 장치 한도가 더 작으면 그것에 맞춘다.
pub const TILE_SIDE: u32 = 2048;
/// GPU에 남겨 두는 타일 수의 상한(보이는 타일은 늘 올라가 있다).
pub const MAX_RESIDENT_TILES: usize = 8;

const SHADER: &str = r#"
struct Params {
    // NDC 왼쪽·위·오른쪽·아래.
    rect: vec4<f32>,
    // 화면 좌표 → 타일 좌표 2x2 행렬 (a, b, c, d): u = a*dx + b*dy, v = c*dx + d*dy.
    orient: vec4<f32>,
    // 타일 좌표(0~1) → 텍스처 좌표: uv = offset + t * scale (덧댄 타일은 안쪽만 쓴다).
    uvbox: vec4<f32>,
};
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> p: Params;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    // 삼각형 띠 네 꼭짓점: (0,0) (1,0) (0,1) (1,1), 화면 기준(y 아래).
    let c = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let d = c - vec2<f32>(0.5, 0.5);
    var o: VsOut;
    o.pos = vec4<f32>(mix(p.rect.x, p.rect.z, c.x), mix(p.rect.y, p.rect.w, c.y), 0.0, 1.0);
    let t = vec2<f32>(0.5, 0.5) + vec2<f32>(
        p.orient.x * d.x + p.orient.y * d.y,
        p.orient.z * d.x + p.orient.w * d.y,
    );
    o.uv = p.uvbox.xy + t * p.uvbox.zw;
    return o;
}

fn linear_from_gamma(s: vec3<f32>) -> vec3<f32> {
    let cutoff = s < vec3<f32>(0.04045);
    let lower = s / vec3<f32>(12.92);
    let higher = pow((s + vec3<f32>(0.055)) / vec3<f32>(1.055), vec3<f32>(2.4));
    return select(higher, lower, cutoff);
}

// 직선 알파 → 곱한 알파. 프레임버퍼가 감마(Unorm)인 보통의 경우: sRGB 값을 그대로 쓴다.
@fragment
fn fs_gamma(in: VsOut) -> @location(0) vec4<f32> {
    let t = textureSample(tex, samp, in.uv);
    return vec4<f32>(t.rgb * t.a, t.a);
}

// 프레임버퍼가 sRGB 형식이면 하드웨어가 인코딩하므로 선형으로 바꿔 쓴다.
@fragment
fn fs_linear(in: VsOut) -> @location(0) vec4<f32> {
    let t = textureSample(tex, samp, in.uv);
    return vec4<f32>(linear_from_gamma(t.rgb) * t.a, t.a);
}
"#;

const PARAMS_SIZE: u64 = 48;

/// 화면(표시) 점 → 텍스처 좌표 행렬 `[a, b, c, d]`: `uv = 0.5 + (a·dx + b·dy, c·dx + d·dy)`.
/// `Orientation::apply`(원본 → 화면)의 역행렬(직교 행렬이라 전치)이다.
pub fn uv_matrix(o: Orientation) -> [f32; 4] {
    let (a, c) = o.apply((1, 0));
    let (b, d) = o.apply((0, 1));
    [a as f32, c as f32, b as f32, d as f32]
}

/// 캔버스(왼쪽 위 기준 점 단위) 안의 사각형 → NDC `[왼, 위, 오른, 아래]`. 캔버스가 비면 모두 0.
pub fn rect_to_ndc(rect: Rect, canvas: (f32, f32)) -> [f32; 4] {
    let (cw, ch) = canvas;
    if !(cw > 0.0 && ch > 0.0) {
        return [0.0; 4];
    }
    let x = |v: f32| v / cw * 2.0 - 1.0;
    let y = |v: f32| 1.0 - v / ch * 2.0;
    [
        x(rect.min.x),
        y(rect.min.y),
        x(rect.min.x + rect.size.x),
        y(rect.min.y + rect.size.y),
    ]
}

fn params_bytes(rect: [f32; 4], orient: [f32; 4], uvbox: [f32; 4]) -> [u8; PARAMS_SIZE as usize] {
    let mut out = [0u8; PARAMS_SIZE as usize];
    let bytes = rect
        .into_iter()
        .chain(orient)
        .chain(uvbox)
        .flat_map(f32::to_ne_bytes);
    for (dst, b) in out.iter_mut().zip(bytes) {
        *dst = b;
    }
    out
}

/// 격자 한 칸의 원본 픽셀 범위.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileSpan {
    pub col: u32,
    pub row: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// `w`×`h` 이미지를 한 변 `side` 이하 타일로 나눈 격자(왼쪽 위부터 행 우선). 빈 크기·`side == 0`이면 빈 목록.
pub fn tile_grid(w: u32, h: u32, side: u32) -> Vec<TileSpan> {
    if w == 0 || h == 0 || side == 0 {
        return Vec::new();
    }
    let cols = w.div_ceil(side);
    let rows = h.div_ceil(side);
    (0..rows)
        .flat_map(|row| {
            (0..cols).map(move |col| {
                let (x, y) = (col * side, row * side);
                TileSpan {
                    col,
                    row,
                    x,
                    y,
                    w: side.min(w - x),
                    h: side.min(h - y),
                }
            })
        })
        .collect()
}

/// 화면(`view_w`×`view_h` 물리 픽셀)에 동시에 걸칠 수 있는 타일 칸 수의 상한: 한 변마다 `올림(화면 / side) + 1`(칸 경계에
/// 걸치는 한 칸). 화면 크기가 이상하면(NaN·무한·음수)·`side == 0`이면 0.
pub fn max_visible_tiles(view_w: f32, view_h: f32, side: u32) -> usize {
    if side == 0 || ![view_w, view_h].iter().all(|v| v.is_finite() && *v >= 0.0) {
        return 0;
    }
    let per_axis = |v: f32| (v / side as f32).ceil() as usize + 1;
    per_axis(view_w).saturating_mul(per_axis(view_h))
}

/// GPU 예약이 쳐야 하는 동시 상주 타일 수: 격자 칸 수와 `max(MAX_RESIDENT_TILES, 보이는 칸 상한)` 중 작은 쪽.
/// 보이는 타일은 상한을 넘어도 전부 올라가므로(안 보이는 것만 내보낸다) 예약이 그 수를 덮어야 한다.
pub fn reserved_tiles(w: u32, h: u32, side: u32, view_w: f32, view_h: f32) -> usize {
    if w == 0 || h == 0 || side == 0 {
        return 0;
    }
    let grid = (w.div_ceil(side) as usize).saturating_mul(h.div_ceil(side) as usize);
    grid.min(MAX_RESIDENT_TILES.max(max_visible_tiles(view_w, view_h, side)))
}

/// 원본 좌표 → 표시 좌표의 2×2 행렬(`Orientation::apply`와 같은 방향).
fn display_matrix(o: Orientation) -> [f32; 4] {
    let (a, c) = o.apply((1, 0));
    let (b, d) = o.apply((0, 1));
    [a as f32, b as f32, c as f32, d as f32]
}

/// 타일이 화면에 그려질 NDC 사각형 `[왼, 위, 오른, 아래]`. `image`는 이미지 전체의 NDC 사각형(방향 적용 뒤).
pub fn tile_ndc(
    span: &TileSpan,
    (w, h): (u32, u32),
    image: [f32; 4],
    orientation: Orientation,
) -> [f32; 4] {
    let [m00, m01, m10, m11] = display_matrix(orientation);
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let (cx, cy) = ((image[0] + image[2]) / 2.0, (image[1] + image[3]) / 2.0);
    let (sx, sy) = (image[2] - image[0], image[3] - image[1]);
    // 원본의 중심 기준 정규화 좌표 → 표시 정규화 좌표 → NDC.
    let to_ndc = |px: f32, py: f32| {
        let (nx, ny) = (px / w - 0.5, py / h - 0.5);
        (
            cx + (m00 * nx + m01 * ny) * sx,
            cy + (m10 * nx + m11 * ny) * sy,
        )
    };
    let a = to_ndc(span.x as f32, span.y as f32);
    let b = to_ndc((span.x + span.w) as f32, (span.y + span.h) as f32);
    [a.0.min(b.0), a.1.max(b.1), a.0.max(b.0), a.1.min(b.1)]
}

/// NDC 사각형 `[왼, 위, 오른, 아래]`이 화면(`[-1, 1]²`)과 겹치는가.
fn on_screen(r: [f32; 4]) -> bool {
    r[0] < 1.0 && r[2] > -1.0 && r[3] < 1.0 && r[1] > -1.0
}

/// 타일 한 장의 픽셀. 여러 타일일 때는 사방에 이웃 한 칸(가장자리는 복제)을 덧댄다.
fn tile_pixels(p: &PixelBuffer, t: &TileSpan, pad: bool) -> Option<Vec<u8>> {
    let (w, h) = (
        usize::try_from(p.width).ok()?,
        usize::try_from(p.height).ok()?,
    );
    let (x0, y0) = (usize::try_from(t.x).ok()?, usize::try_from(t.y).ok()?);
    let (tw, th) = (usize::try_from(t.w).ok()?, usize::try_from(t.h).ok()?);
    let row = |sy: usize| {
        p.bytes
            .get(sy.checked_mul(w)?.checked_mul(4)?..)?
            .get(..w.checked_mul(4)?)
    };
    fn px(r: &[u8], x: usize) -> Option<&[u8]> {
        r.get(x.checked_mul(4)?..)?.get(..4)
    }
    let mut out = Vec::new();
    let extra = if pad { 2 } else { 0 };
    out.try_reserve_exact(
        tw.checked_add(extra)?
            .checked_mul(th.checked_add(extra)?)?
            .checked_mul(4)?,
    )
    .ok()?;
    for ty in 0..th + extra {
        // 덧댄 줄은 가장자리 줄을 복제한다.
        let sy = if pad {
            (y0 + ty).saturating_sub(1).min(h.checked_sub(1)?)
        } else {
            y0 + ty
        };
        let r = row(sy)?;
        if pad {
            out.extend_from_slice(px(r, x0.saturating_sub(1))?);
        }
        out.extend_from_slice(r.get(x0.checked_mul(4)?..(x0 + tw).checked_mul(4)?)?);
        if pad {
            out.extend_from_slice(px(r, (x0 + tw).min(w.checked_sub(1)?))?);
        }
    }
    Some(out)
}

/// GPU에 올라간 타일 한 장.
struct Tile {
    col: u32,
    row: u32,
    /// 텍스처 크기(덧댐 포함).
    size: (u32, u32),
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    params: wgpu::Buffer,
    /// 이 타일이 든 픽셀의 이미지 번호(다르면 다시 쓴다).
    content: u64,
    /// 마지막으로 보인 호출 번호(오래된 것부터 내보낸다).
    seen: u64,
}

/// 올라간 이미지 한 장(타일 격자).
struct GpuImage {
    id: u64,
    size: (u32, u32),
    tile_side: u32,
    tiles: Vec<Tile>,
    /// 지금 그릴 타일(`tiles` 색인).
    visible: Vec<usize>,
}

/// GPU 쪽 상태. `CallbackResources`에 들어가 콜백이 꺼내 쓴다.
pub struct ImageRenderer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// 장치가 허용하는 텍스처 한 변(타일 한 변의 상한을 정한다).
    max_side: u32,
    /// 타일 한 변.
    tile_side: u32,
    image: Option<GpuImage>,
    /// 호출 번호.
    stamp: u64,
}

/// 올리기를 거절한 이유.
#[derive(Debug, PartialEq, Eq)]
pub enum UploadError {
    /// 픽셀 형식이 `Rgba8`이 아니거나 바이트 수가 크기와 다름.
    BadBuffer,
    /// 장치가 타일 한 장도 못 올린다(한도가 아주 작음).
    TooLarge,
    /// GPU 메모리 부족(오류 범위가 잡았다).
    OutOfMemory,
    /// 그 밖의 GPU 오류(오류 범위가 잡았다).
    Gpu,
}

impl UploadError {
    /// 배너로 보일 오류. 라이브러리 원문은 넣지 않는다.
    pub fn to_viewer_error(&self) -> ViewerError {
        match self {
            Self::BadBuffer => {
                ViewerError::new(ErrorKind::Internal, "texture upload: bad pixel buffer")
            }
            Self::TooLarge => {
                ViewerError::new(ErrorKind::TooLarge, "texture upload: over the device limit")
            }
            Self::OutOfMemory => {
                ViewerError::new(ErrorKind::OutOfMemory, "texture upload: gpu out of memory")
            }
            Self::Gpu => ViewerError::new(ErrorKind::Internal, "texture upload: gpu error"),
        }
    }
}

/// 렌더 스레드가 업로드 실패(이미지 번호, 이유)를 앱에 알리는 칸. 앱이 매 프레임 비운다. 두 쪽 보기에서 두 자리가 같은
/// 프레임에 실패해도 서로 덮어쓰지 않도록 목록이다(`MAX_PENDING_FAILURES`개까지, 앱이 매 프레임 비우므로 넘칠 일은 없다).
pub type UploadFailure = Arc<Mutex<Vec<(u64, UploadError)>>>;

/// 한 번에 쌓아 두는 업로드 실패 수 상한.
const MAX_PENDING_FAILURES: usize = 8;

/// 마지막으로 그려진 이미지의 (텍스처 번호, 시각). 넘김 벤치가 "새 이미지가 화면 패스에 그려진 때"를 읽는다.
pub type PaintLog = Arc<Mutex<Option<(u64, Instant)>>>;

/// 칸에서 실패를 모두 꺼낸다(비운다).
pub fn take_failure(slot: &UploadFailure) -> Vec<(u64, UploadError)> {
    std::mem::take(&mut *slot.lock().unwrap_or_else(PoisonError::into_inner))
}

/// 한 번 폴링해 바로 끝나는 미래의 값(오류 범위의 결과는 네이티브에서 이미 정해져 있다). 못 끝나면 `None`.
fn ready_now<T>(fut: impl std::future::Future<Output = T>) -> Option<T> {
    let mut fut = std::pin::pin!(fut);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match fut.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => Some(v),
        std::task::Poll::Pending => None,
    }
}

fn valid_buffer(p: &PixelBuffer) -> bool {
    p.format == PixelFormat::Rgba8
        && p.width != 0
        && p.height != 0
        && u64::from(p.width)
            .checked_mul(u64::from(p.height))
            .and_then(|n| n.checked_mul(4))
            == Some(p.bytes.len() as u64)
}

impl ImageRenderer {
    /// 올라간 텍스처를 놓는다(이미지를 닫았을 때).
    pub fn clear(&mut self) {
        self.image = None;
    }

    /// 이 장치에서 올릴 수 있는 텍스처 한 변의 최대값.
    pub fn max_side(device: &wgpu::Device) -> u32 {
        device.limits().max_texture_dimension_2d
    }

    /// 지금 GPU에 올라간 타일 수.
    pub fn resident_tiles(&self) -> usize {
        self.image.as_ref().map_or(0, |i| i.tiles.len())
    }

    /// 타일 한 변을 바꾼다(시험이 작은 타일로 경계를 만든다).
    #[must_use]
    pub fn with_tile_side(mut self, side: u32) -> Self {
        self.tile_side = side.clamp(1, self.max_side.saturating_sub(2).max(1));
        self
    }

    /// 파이프라인을 만든다. `target_format`은 그릴 대상(창 표면)의 형식.
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tailview_image_shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tailview_image_layout"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        multisampled: false,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(
                    2,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(PARAMS_SIZE),
                    },
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tailview_image_pipeline_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tailview_image_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(if target_format.is_srgb() {
                    "fs_linear"
                } else {
                    "fs_gamma"
                }),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    // 셰이더가 알파를 이미 곱했다.
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("tailview_image_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let max_side = Self::max_side(device);
        Self {
            pipeline,
            layout,
            sampler,
            max_side,
            tile_side: TILE_SIDE.min(max_side.saturating_sub(2)),
            image: None,
            stamp: 0,
        }
    }

    /// 이미지를 통째로 올린다(보이는지와 상관없이 모든 타일). `id`가 같으면 아무것도 하지 않는다. 시험·작은 이미지용이고,
    /// 앱은 보이는 타일만 올리는 `prepare_image`를 쓴다.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        pixels: &PixelBuffer,
    ) -> Result<(), UploadError> {
        self.prepare_image(
            device,
            queue,
            id,
            pixels,
            false,
            Place::new(ALL_VISIBLE, Orientation::Normal),
        )
    }

    /// 이미지 `id`의 픽셀을 준비한다: 새 이미지(또는 `in_place`가 아닌 번호 변경)면 타일을 새로 만들고, 같은 크기의
    /// 다음 프레임(`in_place`)이면 텍스처를 그대로 두고 내용만 바꾼다. 화면(`rect_ndc`, 방향 `o`)에 보이는 타일만 올리고
    /// 그 타일들의 그리기 매개변수를 쓴다. 이미 올라간 같은 번호는 다시 올리지 않는다.
    pub fn prepare_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        pixels: &PixelBuffer,
        in_place: bool,
        place: Place,
    ) -> Result<(), UploadError> {
        let Place { rect_ndc, o } = place;
        if !valid_buffer(pixels) {
            // 이미 올라간 같은 번호는 다시 올릴 것이 없으니 버퍼를 보지 않는다(처음 올릴 때 검사했다).
            if self.image.as_ref().is_some_and(|g| g.id == id) {
                return Ok(());
            }
            self.image = None;
            return Err(UploadError::BadBuffer);
        }
        if self.tile_side < 2 {
            self.image = None;
            return Err(UploadError::TooLarge);
        }
        let size = (pixels.width, pixels.height);
        let keep = self.image.as_ref().is_some_and(|g| {
            g.size == size && g.tile_side == self.tile_side && (g.id == id || in_place)
        });
        if !keep {
            self.image = None;
        }
        // 장치 메모리 부족·검증 오류는 패닉이 아니라 오류로 돌려받는다(이 범위 안의 GPU 작업만).
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        self.stamp += 1;
        let ok = self.fill_tiles(device, queue, id, pixels, rect_ndc, o);
        let oom_hit = ready_now(oom.pop()).flatten().is_some();
        let other_hit = ready_now(validation.pop()).flatten().is_some();
        if oom_hit || other_hit || !ok {
            self.image = None;
            return Err(if oom_hit {
                UploadError::OutOfMemory
            } else if other_hit {
                UploadError::Gpu
            } else {
                UploadError::BadBuffer
            });
        }
        Ok(())
    }

    /// 보이는 타일을 올리고 매개변수를 쓴다. 픽셀을 잘라 낼 수 없으면 `false`.
    fn fill_tiles(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        pixels: &PixelBuffer,
        rect_ndc: [f32; 4],
        o: Orientation,
    ) -> bool {
        let size = (pixels.width, pixels.height);
        let side = self.tile_side;
        let grid = tile_grid(size.0, size.1, side);
        let pad = grid.len() > 1;
        let stamp = self.stamp;
        let mut g = self.image.take().unwrap_or_else(|| GpuImage {
            id,
            size,
            tile_side: side,
            tiles: Vec::new(),
            visible: Vec::new(),
        });
        g.id = id;
        g.visible.clear();
        for span in &grid {
            let ndc = tile_ndc(span, size, rect_ndc, o);
            if !on_screen(ndc) {
                continue;
            }
            let at = g
                .tiles
                .iter()
                .position(|t| t.col == span.col && t.row == span.row);
            let idx = match at {
                Some(i) => i,
                None => {
                    let Some(t) = self.new_tile(device, span, pad) else {
                        return false;
                    };
                    g.tiles.push(t);
                    g.tiles.len() - 1
                }
            };
            let Some(tile) = g.tiles.get_mut(idx) else {
                return false;
            };
            if tile.content != id {
                // 한 장짜리는 복사 없이 그대로, 여러 타일이면 타일만 잘라 낸다.
                let cut;
                let data: &[u8] = if grid.len() > 1 {
                    let Some(c) = tile_pixels(pixels, span, pad) else {
                        return false;
                    };
                    cut = c;
                    &cut
                } else {
                    &pixels.bytes
                };
                Self::write_tile(queue, tile, data);
                tile.content = id;
            }
            tile.seen = stamp;
            let uvbox = if pad {
                let (tw, th) = (tile.size.0 as f32, tile.size.1 as f32);
                [1.0 / tw, 1.0 / th, (tw - 2.0) / tw, (th - 2.0) / th]
            } else {
                [0.0, 0.0, 1.0, 1.0]
            };
            queue.write_buffer(&tile.params, 0, &params_bytes(ndc, uv_matrix(o), uvbox));
            g.visible.push(idx);
        }
        // 안 보이는 타일은 상한을 넘으면 오래된 것부터 내보낸다(보이는 것은 남긴다).
        if g.tiles.len() > MAX_RESIDENT_TILES {
            let mut order: Vec<usize> = (0..g.tiles.len())
                .filter(|i| !g.visible.contains(i))
                .collect();
            order.sort_by_key(|&i| g.tiles.get(i).map_or(0, |t| t.seen));
            let drop_n = (g.tiles.len() - MAX_RESIDENT_TILES).min(order.len());
            let mut gone: Vec<usize> = order.into_iter().take(drop_n).collect();
            gone.sort_unstable_by(|a, b| b.cmp(a));
            for i in gone {
                g.tiles.remove(i);
                g.visible.iter_mut().for_each(|v| {
                    if *v > i {
                        *v -= 1;
                    }
                });
            }
        }
        self.image = Some(g);
        true
    }

    fn new_tile(&self, device: &wgpu::Device, span: &TileSpan, pad: bool) -> Option<Tile> {
        let extra = if pad { 2 } else { 0 };
        let size = (span.w.checked_add(extra)?, span.h.checked_add(extra)?);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tailview_image_tile"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tailview_image_params"),
            size: PARAMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tailview_image_bind_group"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        Some(Tile {
            col: span.col,
            row: span.row,
            size,
            texture,
            bind_group,
            params,
            content: 0,
            seen: 0,
        })
    }

    fn write_tile(queue: &wgpu::Queue, tile: &Tile, data: &[u8]) {
        queue.write_texture(
            tile.texture.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(tile.size.0.saturating_mul(4)),
                rows_per_image: Some(tile.size.1),
            },
            wgpu::Extent3d {
                width: tile.size.0,
                height: tile.size.1,
                depth_or_array_layers: 1,
            },
        );
    }

    /// 올라간 타일들의 사각형·방향을 갱신한다(`upload`로 올린 이미지를 시험이 다른 자리에 그릴 때).
    /// 안 보이게 된 타일은 그리지 않는다.
    pub fn set_params(
        &mut self,
        queue: &wgpu::Queue,
        rect_ndc: [f32; 4],
        orientation: Orientation,
    ) {
        let Some(g) = self.image.as_mut() else { return };
        let size = g.size;
        let grid = tile_grid(size.0, size.1, g.tile_side);
        let pad = grid.len() > 1;
        g.visible.clear();
        for (i, tile) in g.tiles.iter().enumerate() {
            let Some(span) = grid.iter().find(|s| s.col == tile.col && s.row == tile.row) else {
                continue;
            };
            let ndc = tile_ndc(span, size, rect_ndc, orientation);
            if !on_screen(ndc) {
                continue;
            }
            let uvbox = if pad {
                let (tw, th) = (tile.size.0 as f32, tile.size.1 as f32);
                [1.0 / tw, 1.0 / th, (tw - 2.0) / tw, (th - 2.0) / th]
            } else {
                [0.0, 0.0, 1.0, 1.0]
            };
            queue.write_buffer(
                &tile.params,
                0,
                &params_bytes(ndc, uv_matrix(orientation), uvbox),
            );
            g.visible.push(i);
        }
    }

    /// 보이는 타일을 그리고, 그린 것이 있으면 `true`.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(img) = &self.image else {
            return false;
        };
        pass.set_pipeline(&self.pipeline);
        let mut any = false;
        for tile in img.visible.iter().filter_map(|&i| img.tiles.get(i)) {
            pass.set_bind_group(0, &tile.bind_group, &[]);
            pass.draw(0..4, 0..1);
            any = true;
        }
        any
    }
}

/// 이미지가 화면에 놓이는 자리: 이미지 전체의 NDC 사각형 `[왼, 위, 오른, 아래]`과 방향.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub rect_ndc: [f32; 4],
    pub o: Orientation,
}

impl Place {
    pub fn new(rect_ndc: [f32; 4], o: Orientation) -> Self {
        Self { rect_ndc, o }
    }
}

/// 이미지 전체가 화면을 덮는다고 보는 사각형(모든 타일을 올린다).
const ALL_VISIBLE: [f32; 4] = [-1.0, 1.0, 1.0, -1.0];

/// 두 쪽 보기의 둘째 자리(짝 쪽) 렌더러: 첫째와 같은 구조를 따로 하나 더 둔다(텍스처·타일 상한도 따로 센다).
pub struct SecondRenderer(pub ImageRenderer);

/// 렌더러를 egui_wgpu 콜백 저장소에 넣는다(시작할 때 한 번). 두 쪽 보기를 위해 하나 더 둔다.
pub fn install(render_state: &egui_wgpu::RenderState) {
    let mut writer = render_state.renderer.write();
    writer.callback_resources.insert(ImageRenderer::new(
        &render_state.device,
        render_state.target_format,
    ));
    writer
        .callback_resources
        .insert(SecondRenderer(ImageRenderer::new(
            &render_state.device,
            render_state.target_format,
        )));
}

/// 콜백이 쓸 렌더러(`second`면 둘째 자리).
fn slot_mut(resources: &mut CallbackResources, second: bool) -> Option<&mut ImageRenderer> {
    if second {
        resources.get_mut::<SecondRenderer>().map(|r| &mut r.0)
    } else {
        resources.get_mut::<ImageRenderer>()
    }
}

fn slot(resources: &CallbackResources, second: bool) -> Option<&ImageRenderer> {
    if second {
        resources.get::<SecondRenderer>().map(|r| &r.0)
    } else {
        resources.get::<ImageRenderer>()
    }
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
    /// 두 쪽 보기의 둘째 자리(짝 쪽)에 그린다.
    pub second: bool,
    /// 같은 이미지면 같은 값(다시 올리지 않는다).
    pub id: u64,
    pub image: Arc<DecodedImage>,
    pub source: Source,
    /// 캔버스 왼쪽 위 기준 점 단위 사각형.
    pub rect: Rect,
    pub canvas: egui::Vec2,
    pub orientation: Orientation,
    /// 처음 그려진 시각(벤치용).
    pub first_paint: Arc<OnceLock<Instant>>,
    /// 그릴 때마다 갱신하는 마지막 그리기 기록(벤치용).
    pub paints: PaintLog,
    /// 업로드 실패를 앱에 알리는 칸.
    pub failure: UploadFailure,
    /// 실패를 알린 뒤 화면을 다시 그리게 깨운다(가만히 있어도 배너가 뜨도록).
    pub ctx: egui::Context,
}

/// 두 쪽 보기가 끝났다: 둘째 자리의 GPU 텍스처를 놓는다(콜백 한 번).
pub struct ClearSecondCallback;

impl CallbackTrait for ClearSecondCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(r) = slot_mut(resources, true) {
            r.clear();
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

/// 이미지를 닫았다: GPU 텍스처를 놓는다(콜백 한 번). 둘째 자리도 함께 비운다.
pub struct ClearCallback;

impl CallbackTrait for ClearCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        for second in [false, true] {
            if let Some(r) = slot_mut(resources, second) {
                r.clear();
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

impl CallbackTrait for ImageCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(r) = slot_mut(resources, self.second) else {
            return Vec::new();
        };
        let (pixels, in_place) = match &self.source {
            // 올라간 텍스처를 그대로 쓴다(위치만 맞춘다).
            Source::Keep => {
                r.set_params(
                    queue,
                    rect_to_ndc(self.rect, (self.canvas.x, self.canvas.y)),
                    self.orientation,
                );
                return Vec::new();
            }
            Source::Frame { pixels, in_place } => (Some(pixels.as_ref()), *in_place),
            Source::Still => (self.image.still(), false),
        };
        // 그릴 픽셀이 없으면 직전 이미지의 텍스처가 남아 그려지지 않게 비운다.
        let Some(pixels) = pixels else {
            r.clear();
            return Vec::new();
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
                if pending.len() < MAX_PENDING_FAILURES {
                    pending.push((self.id, e));
                }
                drop(pending);
                self.ctx.request_repaint();
            }
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if slot(resources, self.second).is_some_and(|r| r.draw(pass)) {
            let now = Instant::now();
            let _ = self.first_paint.set(now);
            *self.paints.lock().unwrap_or_else(PoisonError::into_inner) = Some((self.id, now));
        }
    }
}

#[cfg(test)]
mod tests;
