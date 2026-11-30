//! 이미지 렌더러(architecture.md C1): egui 텍스처가 아니라 자체 wgpu 파이프라인·WGSL을 egui_wgpu 페인트
//! 콜백으로 그린다. 텍스처는 `Rgba8Unorm`(sRGB 값 그대로), 방향·뒤집기는 정점 셰이더에서, 직선 알파는 픽셀 셰이더에서
//! 곱한다. 보간은 선형(기본). 보기 처리·확대 필터·알파 무시(M11)는 픽셀 셰이더 유니폼(`Fx`)으로 그릴 때 적용한다:
//! 텍스처에는 원본 픽셀이 그대로 있어 필터를 바꿔도 다시 올리지 않는다(D-163).
//!
//! TileGrid(M3, D-40): 이미지는 한 변 `tile_side`(기본 2048, 장치 한도 − 2 이하)의 타일로 나눠 올린다. 화면에
//! 보이는 타일만 올리고(`MAX_RESIDENT_TILES`개까지 남긴다), 한 장에 들어가는 작은 이미지는 타일 하나(덧댐 없음)다.
//! 여러 타일이면 이웃 픽셀 1칸을 덧대 보간이 타일 경계에서도 한 장짜리와 같게 한다.

mod callback;
mod fx;
mod tiles;

pub use callback::{
    ClearCallback, ImageCallback, PaintLog, SLOT_COUNT, SlotPool, Source, UploadFailure, install,
    take_failure, take_prepare_nanos,
};
pub use tiles::{
    MAX_RESIDENT_TILES, TILE_SIDE, TileSpan, max_visible_tiles, rect_to_ndc, reserved_tiles,
    tile_grid, tile_ndc, uv_matrix,
};

use eframe::egui_wgpu::wgpu;
pub use fx::Fx;
use tailview_core::{ErrorKind, Orientation, PixelBuffer, PixelFormat, ViewerError};
use tiles::{PARAMS_SIZE, on_screen, params_bytes, tile_pixels};

const SHADER: &str = r#"
struct Params {
    // NDC 왼쪽·위·오른쪽·아래.
    rect: vec4<f32>,
    // 화면 좌표 → 타일 좌표 2x2 행렬 (a, b, c, d): u = a*dx + b*dy, v = c*dx + d*dy.
    orient: vec4<f32>,
    // 타일 좌표(0~1) → 텍스처 좌표: uv = offset + t * scale (덧댄 타일은 안쪽만 쓴다).
    uvbox: vec4<f32>,
    // 보기 처리(M11): fx0 = (채널 0~3, 반전, 흑백, 세피아), fx1 = (감마 지수, 밝기, 대비, 채도),
    // fx2 = (확대 필터 0 최근접·1 선형·2 선명, 선명도 양, 알파 무시, 보기 처리 켜짐).
    fx0: vec4<f32>,
    fx1: vec4<f32>,
    fx2: vec4<f32>,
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

const LUMA = vec3<f32>(0.2126, 0.7152, 0.0722);

fn sat1(v: vec3<f32>) -> vec3<f32> {
    return clamp(v, vec3<f32>(0.0), vec3<f32>(1.0));
}

// 보기 처리(core `ViewAdjust::apply_rgb`와 같은 식·같은 순서): 직선 알파의 sRGB 값에 적용한다.
fn adjust(c0: vec3<f32>) -> vec3<f32> {
    var c = sat1(c0);
    let ch = i32(p.fx0.x + 0.5);
    if (ch == 1) {
        c = vec3<f32>(c.r);
    } else if (ch == 2) {
        c = vec3<f32>(c.g);
    } else if (ch == 3) {
        c = vec3<f32>(c.b);
    }
    if (p.fx0.z > 0.5) {
        c = vec3<f32>(dot(c, LUMA));
    }
    if (p.fx0.w > 0.5) {
        c = sat1(vec3<f32>(
            dot(c, vec3<f32>(0.393, 0.769, 0.189)),
            dot(c, vec3<f32>(0.349, 0.686, 0.168)),
            dot(c, vec3<f32>(0.272, 0.534, 0.131)),
        ));
    }
    let l = dot(c, LUMA);
    c = sat1(vec3<f32>(l) + (c - vec3<f32>(l)) * p.fx1.w);
    c = sat1(c + vec3<f32>(p.fx1.y));
    c = sat1((c - vec3<f32>(0.5)) * p.fx1.z + vec3<f32>(0.5));
    c = pow(c, vec3<f32>(p.fx1.x));
    if (p.fx0.y > 0.5) {
        c = vec3<f32>(1.0) - c;
    }
    return sat1(c);
}

fn linear_at(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(tex, samp, uv, 0.0);
}

// 확대 필터. 선명하게는 선형 + 언샤프 마스크(±0.5 텍셀 네 탭: 덧댄 타일의 보간 범위 안이라 타일 경계에서도 한 장짜리와 같다).
fn fetch(uv: vec2<f32>) -> vec4<f32> {
    let mode = p.fx2.x;
    if (mode < 0.5) {
        let d = vec2<f32>(textureDimensions(tex));
        let xy = clamp(vec2<i32>(floor(uv * d)), vec2<i32>(0), vec2<i32>(d) - vec2<i32>(1));
        return textureLoad(tex, xy, 0);
    }
    let c = linear_at(uv);
    if (mode < 1.5) {
        return c;
    }
    let h = 0.5 / vec2<f32>(textureDimensions(tex));
    let blur = 0.25 * (
        linear_at(uv + vec2<f32>(h.x, 0.0)) + linear_at(uv - vec2<f32>(h.x, 0.0))
        + linear_at(uv + vec2<f32>(0.0, h.y)) + linear_at(uv - vec2<f32>(0.0, h.y))
    );
    return vec4<f32>(sat1(c.rgb + p.fx2.y * (c.rgb - blur.rgb)), c.a);
}

fn shade(uv: vec2<f32>) -> vec4<f32> {
    var t = fetch(uv);
    if (p.fx2.w > 0.5) {
        t = vec4<f32>(adjust(t.rgb), t.a);
    }
    if (p.fx2.z > 0.5) {
        t.a = 1.0;
    }
    return t;
}

// 직선 알파 → 곱한 알파. 프레임버퍼가 감마(Unorm)인 보통의 경우: sRGB 값을 그대로 쓴다.
@fragment
fn fs_gamma(in: VsOut) -> @location(0) vec4<f32> {
    let t = shade(in.uv);
    return vec4<f32>(t.rgb * t.a, t.a);
}

// 프레임버퍼가 sRGB 형식이면 하드웨어가 인코딩하므로 선형으로 바꿔 쓴다.
@fragment
fn fs_linear(in: VsOut) -> @location(0) vec4<f32> {
    let t = shade(in.uv);
    return vec4<f32>(linear_from_gamma(t.rgb) * t.a, t.a);
}
"#;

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
    /// 보기 처리(그릴 때마다 타일 매개변수에 쓴다).
    fx: Fx,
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
    /// 보기 처리를 바꾼다(다음 `prepare_image`·`set_params`가 타일 매개변수에 쓴다).
    pub fn set_fx(&mut self, fx: Fx) {
        self.fx = fx;
    }

    /// 올라간 텍스처를 놓는다(이미지를 닫았을 때).
    pub fn clear(&mut self) {
        self.image = None;
    }

    /// 같은 파이프라인·샘플러를 나눠 쓰는 빈 렌더러(슬롯 풀이 슬롯을 늘릴 때: 파이프라인을 슬롯마다 다시 만들지 않는다).
    pub fn sibling(&self) -> Self {
        Self {
            pipeline: self.pipeline.clone(),
            layout: self.layout.clone(),
            sampler: self.sampler.clone(),
            max_side: self.max_side,
            tile_side: self.tile_side,
            image: None,
            stamp: 0,
            fx: Fx::default(),
        }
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
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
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
            fx: Fx::default(),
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
            queue.write_buffer(
                &tile.params,
                0,
                &params_bytes(ndc, uv_matrix(o), uvbox, &self.fx.uniform()),
            );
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
        let fx = self.fx;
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
                &params_bytes(ndc, uv_matrix(orientation), uvbox, &fx.uniform()),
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

#[cfg(test)]
mod tests;

/// 렌더러 선택을 wgpu 백엔드로(#D9). `Auto`는 wgpu 기본(`None`).
pub fn wgpu_backends(choice: tailview_core::RendererChoice) -> Option<eframe::wgpu::Backends> {
    use eframe::wgpu::Backends;
    use tailview_core::RendererChoice as R;
    match choice {
        R::Auto => None,
        R::Metal => Some(Backends::METAL),
        R::Dx12 => Some(Backends::DX12),
        R::Vulkan => Some(Backends::VULKAN),
        R::Gl => Some(Backends::GL),
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;
    use eframe::wgpu::Backends;
    use tailview_core::RendererChoice as R;

    #[test]
    fn every_choice_maps_to_exactly_its_own_backend_and_auto_keeps_the_default() {
        assert_eq!(wgpu_backends(R::Auto), None);
        assert_eq!(wgpu_backends(R::Metal), Some(Backends::METAL));
        assert_eq!(wgpu_backends(R::Dx12), Some(Backends::DX12));
        assert_eq!(wgpu_backends(R::Vulkan), Some(Backends::VULKAN));
        assert_eq!(wgpu_backends(R::Gl), Some(Backends::GL));
        let all: Vec<_> = R::ALL.iter().filter_map(|c| wgpu_backends(*c)).collect();
        for (i, a) in all.iter().enumerate() {
            assert_eq!(a.bits().count_ones(), 1, "한 백엔드씩만");
            assert!(all.iter().skip(i + 1).all(|b| b != a));
        }
    }
}
