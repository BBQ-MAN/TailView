use super::*;
use eframe::egui;
use eframe::egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use std::sync::{Arc, OnceLock};
use tailview_core::{DecodedImage, ErrorKind, Rect, Vec2};

fn orientations() -> Vec<Orientation> {
    (1..=8).map(Orientation::from_exif).collect()
}

#[test]
fn uv_matrix_inverts_orientation_for_all_eight() {
    for o in orientations() {
        let [a, b, c, d] = uv_matrix(o);
        // 원본 네 모서리(중심 기준 두 배 좌표)를 방향으로 옮긴 뒤 행렬로 되돌리면 제자리다.
        for (x, y) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (dx, dy) = o.apply((x, y));
            let (dx, dy) = (dx as f32, dy as f32);
            let back = (a * dx + b * dy, c * dx + d * dy);
            assert_eq!(back, (x as f32, y as f32), "{o:?}");
        }
    }
}

#[test]
fn rotate90_puts_source_top_left_at_display_top_right() {
    // EXIF 6(시계 방향 90도): 화면 오른쪽 위 모서리의 텍스처 좌표는 원본 왼쪽 위 (0, 0).
    let [a, b, c, d] = uv_matrix(Orientation::Rotate90);
    let (dx, dy) = (0.5, -0.5);
    assert_eq!((0.5 + a * dx + b * dy, 0.5 + c * dx + d * dy), (0.0, 0.0));
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect {
        min: Vec2::new(x, y),
        size: Vec2::new(w, h),
    }
}

#[test]
fn full_canvas_rect_is_full_ndc() {
    assert_eq!(
        rect_to_ndc(rect(0.0, 0.0, 200.0, 100.0), (200.0, 100.0)),
        [-1.0, 1.0, 1.0, -1.0]
    );
}

#[test]
fn centered_half_rect_is_quarter_of_ndc() {
    assert_eq!(
        rect_to_ndc(rect(50.0, 25.0, 100.0, 50.0), (200.0, 100.0)),
        [-0.5, 0.5, 0.5, -0.5]
    );
}

#[test]
fn rect_may_extend_beyond_canvas() {
    let n = rect_to_ndc(rect(-100.0, 0.0, 400.0, 100.0), (200.0, 100.0));
    assert_eq!(n, [-2.0, 1.0, 2.0, -1.0]);
}

#[test]
fn empty_or_invalid_canvas_gives_zero_rect() {
    assert_eq!(rect_to_ndc(rect(0.0, 0.0, 5.0, 5.0), (0.0, 10.0)), [0.0; 4]);
    assert_eq!(
        rect_to_ndc(rect(0.0, 0.0, 5.0, 5.0), (f32::NAN, 10.0)),
        [0.0; 4]
    );
}

#[test]
fn params_are_six_vec4_in_native_order() {
    let b = params_bytes(
        [1.0, 2.0, 3.0, 4.0],
        [5.0, 6.0, 7.0, 8.0],
        [9.0, 10.0, 11.0, 12.0],
        &Fx::default().uniform(),
    );
    assert_eq!(b.get(..4), Some(&1.0f32.to_ne_bytes()[..]));
    assert_eq!(b.get(28..32), Some(&8.0f32.to_ne_bytes()[..]));
    assert_eq!(b.get(44..48), Some(&12.0f32.to_ne_bytes()[..]));
    // 보기 처리 세 칸(fx0~fx2)이 뒤따른다: 기본 fx2.x = 선형(1.0).
    assert_eq!(b.get(80..84), Some(&1.0f32.to_ne_bytes()[..]));
    assert_eq!(b.len(), 96);
}

// ---- GPU 없이는 건너뛰는 오프스크린 렌더 시험 -------------------------------------------------

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    struct Park(std::thread::Thread);
    impl std::task::Wake for Park {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = std::task::Waker::from(Arc::new(Park(std::thread::current())));
    let mut cx = std::task::Context::from_waker(&waker);
    let mut fut = std::pin::pin!(fut);
    loop {
        if let std::task::Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::park();
    }
}

/// 어댑터가 없을 때: `TAILVIEW_REQUIRE_GPU=1`이면 시험을 실패시키고, 아니면 `None`(시험이 건너뛴다).
fn no_adapter(require: bool) -> Option<Gpu> {
    assert!(!require, "TAILVIEW_REQUIRE_GPU=1 이지만 GPU 어댑터가 없다");
    None
}

/// 건너뛸 때 표지 한 줄을 낸다(`verify.sh`가 `--nocapture`로 이 줄을 세어 건너뛴 시험 수를 보여 준다.
/// GPU 없는 CI는 기본값으로 건너뛴다).
fn skipped(require: bool) -> Option<Gpu> {
    eprintln!("GPU 어댑터 없음: 건너뜀");
    no_adapter(require)
}

fn gpu() -> Option<Gpu> {
    let require = std::env::var("TAILVIEW_REQUIRE_GPU").is_ok_and(|v| v == "1");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        return skipped(require);
    };
    let Ok((device, queue)) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
    else {
        return skipped(require);
    };
    Some(Gpu { device, queue })
}

#[test]
fn without_an_adapter_the_test_is_skipped_unless_the_gpu_is_required() {
    assert!(no_adapter(false).is_none(), "기본은 건너뜀");
}

#[test]
#[should_panic(expected = "TAILVIEW_REQUIRE_GPU")]
fn without_an_adapter_the_test_fails_when_the_gpu_is_required() {
    let _ = no_adapter(true);
}

fn buffer(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> PixelBuffer {
    let mut bytes = Vec::new();
    for y in 0..h {
        for x in 0..w {
            bytes.extend_from_slice(&f(x, y));
        }
    }
    PixelBuffer {
        format: PixelFormat::Rgba8,
        width: w,
        height: h,
        bytes,
    }
}

/// 이미지를 `o` 방향으로 (w, h) 대상 전체에 그려 RGBA 바이트를 읽는다.
fn render(
    g: &Gpu,
    format: wgpu::TextureFormat,
    pixels: &PixelBuffer,
    o: Orientation,
    (w, h): (u32, u32),
) -> Vec<u8> {
    let mut r = ImageRenderer::new(&g.device, format);
    r.upload(&g.device, &g.queue, 1, pixels).unwrap();
    r.set_params(&g.queue, [-1.0, 1.0, 1.0, -1.0], o);
    read_target(g, &r, format, (w, h))
}

/// 올라간 이미지를 (w, h) 대상에 그려 RGBA 바이트를 읽는다.
fn read_target(
    g: &Gpu,
    r: &ImageRenderer,
    format: wgpu::TextureFormat,
    size: (u32, u32),
) -> Vec<u8> {
    read_target_many(g, &[r], format, size)
}

/// 렌더러 여럿(슬롯들)을 한 패스에 차례로 그려 RGBA 바이트를 읽는다.
fn read_target_many(
    g: &Gpu,
    rs: &[&ImageRenderer],
    format: wgpu::TextureFormat,
    (w, h): (u32, u32),
) -> Vec<u8> {
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let target = g.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let padded = (w * 4).div_ceil(256) * 256;
    let out = g.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(padded * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = g
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        for r in rs {
            assert!(r.draw(&mut pass));
        }
    }
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        size,
    );
    g.queue.submit([enc.finish()]);
    out.slice(..)
        .map_async(wgpu::MapMode::Read, |res| res.unwrap());
    g.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = out.slice(..).get_mapped_range().unwrap();
    let mut rgba = Vec::new();
    for row in 0..h as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&data[start..start + w as usize * 4]);
    }
    rgba
}

const UNORM: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// 원본 (x, y)마다 다른 색. 불투명.
fn id_color(x: u32, y: u32) -> [u8; 4] {
    [(40 + 60 * x) as u8, (40 + 60 * y) as u8, 200, 255]
}

#[test]
fn gpu_draws_every_orientation_pixel_exact() {
    let Some(g) = gpu() else {
        return;
    };
    // 3x2: 가로세로가 달라 5~8번(축 교환)도 검증된다.
    let (w, h) = (3u32, 2u32);
    let src = buffer(w, h, id_color);
    for o in orientations() {
        let (dw, dh) = o.display_size(w, h);
        let out = render(&g, UNORM, &src, o, (dw, dh));
        for y in 0..h {
            for x in 0..w {
                // 중심 기준 두 배 좌표로 방향을 적용해 화면 픽셀을 구한다.
                let (cx, cy) = (2 * x as i32 + 1 - w as i32, 2 * y as i32 + 1 - h as i32);
                let (px, py) = o.apply((cx, cy));
                let (tx, ty) = ((px + dw as i32 - 1) / 2, (py + dh as i32 - 1) / 2);
                let i = (ty as usize * dw as usize + tx as usize) * 4;
                assert_eq!(
                    out.get(i..i + 4),
                    Some(&id_color(x, y)[..]),
                    "{o:?} ({x},{y})"
                );
            }
        }
    }
}

#[test]
fn gpu_multiplies_straight_alpha_in_shader() {
    let Some(g) = gpu() else {
        return;
    };
    // 직선 알파 (200, 100, 0, 128) → 곱한 값 (≈100, ≈50, 0, 128).
    let src = buffer(1, 1, |_, _| [200, 100, 0, 128]);
    let out = render(&g, UNORM, &src, Orientation::Normal, (1, 1));
    let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
    assert!(
        near(out[0], 100) && near(out[1], 50) && out[2] == 0 && out[3] == 128,
        "{out:?}"
    );
}

#[test]
fn gpu_srgb_target_round_trips_gamma_values() {
    let Some(g) = gpu() else {
        return;
    };
    // sRGB 표면에서는 셰이더가 선형으로 바꾸고 하드웨어가 다시 인코딩하므로 값이 보존돼야 한다.
    let src = buffer(1, 1, |_, _| [128, 64, 250, 255]);
    let out = render(
        &g,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        &src,
        Orientation::Normal,
        (1, 1),
    );
    let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
    assert!(
        near(out[0], 128) && near(out[1], 64) && near(out[2], 250),
        "{out:?}"
    );
}

#[test]
fn upload_rejects_bad_buffers_and_oversize() {
    let Some(g) = gpu() else {
        return;
    };
    let mut r = ImageRenderer::new(&g.device, UNORM);
    let mut short = buffer(2, 2, id_color);
    short.bytes.pop();
    assert_eq!(
        r.upload(&g.device, &g.queue, 1, &short),
        Err(UploadError::BadBuffer)
    );
    let mut wrong_format = buffer(1, 1, id_color);
    wrong_format.format = PixelFormat::Rgba16;
    assert_eq!(
        r.upload(&g.device, &g.queue, 2, &wrong_format),
        Err(UploadError::BadBuffer)
    );
    assert_eq!(
        r.upload(&g.device, &g.queue, 3, &buffer(0, 5, id_color)),
        Err(UploadError::BadBuffer)
    );
    // 크기 곱이 넘쳐도 패닉하지 않고 거절한다.
    let huge = PixelBuffer {
        format: PixelFormat::Rgba8,
        width: u32::MAX,
        height: u32::MAX,
        bytes: Vec::new(),
    };
    assert_eq!(
        r.upload(&g.device, &g.queue, 5, &huge),
        Err(UploadError::BadBuffer)
    );
    // 거절된 뒤에는 낡은 이미지를 그리지 않는다.
    assert!(r.image.is_none());
}

#[test]
fn same_id_is_not_uploaded_twice() {
    let Some(g) = gpu() else {
        return;
    };
    let mut r = ImageRenderer::new(&g.device, UNORM);
    r.upload(&g.device, &g.queue, 7, &buffer(2, 2, id_color))
        .unwrap();
    // 같은 id면 버퍼 내용을 보지 않고 성공(이미 올라간 것을 쓴다).
    let bad = PixelBuffer {
        format: PixelFormat::Rgba16,
        width: 1,
        height: 1,
        bytes: Vec::new(),
    };
    assert_eq!(r.upload(&g.device, &g.queue, 7, &bad), Ok(()));
    assert_eq!(r.image.as_ref().map(|i| i.id), Some(7));
}

// ---- 업로드 오류는 배너로 이어진다 · 닫으면 텍스처를 놓는다 ---------------------------------------

#[test]
fn upload_errors_become_open_failed_errors_without_library_text() {
    for (e, kind) in [
        (UploadError::TooLarge, ErrorKind::TooLarge),
        (UploadError::OutOfMemory, ErrorKind::OutOfMemory),
        (UploadError::BadBuffer, ErrorKind::Internal),
        (UploadError::Gpu, ErrorKind::Internal),
    ] {
        let v = e.to_viewer_error();
        assert_eq!(v.kind, kind, "{e:?}");
        assert!(
            v.message(tailview_core::Lang::Ko)
                .starts_with("열 수 없음: ")
        );
    }
}

fn image_of(pixels: PixelBuffer) -> Arc<DecodedImage> {
    Arc::new(DecodedImage {
        width: pixels.width,
        height: pixels.height,
        source_width: pixels.width,
        source_height: pixels.height,
        frames: tailview_core::Frames::Still(pixels),
        color: tailview_core::ColorInfo::default(),
        orientation: Orientation::Normal,
        level: tailview_core::Level::Screen,
    })
}

fn callback(id: u64, image: Arc<DecodedImage>, failure: &UploadFailure) -> ImageCallback {
    ImageCallback {
        slot: 0,
        source: Source::Still,
        id,
        image,
        rect: rect(0.0, 0.0, 10.0, 10.0),
        canvas: egui::vec2(10.0, 10.0),
        orientation: Orientation::Normal,
        fx: Fx::default(),
        first_paint: Arc::new(OnceLock::new()),
        paints: Arc::default(),
        failure: Arc::clone(failure),
        ctx: egui::Context::default(),
    }
}

/// 콜백의 `prepare`를 오프스크린으로 직접 부른다.
fn prepare(g: &Gpu, resources: &mut CallbackResources, cb: &dyn CallbackTrait) {
    let mut enc = g
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let screen = ScreenDescriptor {
        size_in_pixels: [1, 1],
        pixels_per_point: 1.0,
    };
    cb.prepare(&g.device, &g.queue, &screen, &mut enc, resources);
}

#[test]
fn a_bad_buffer_reaches_the_app_as_a_failure_not_silence() {
    let Some(g) = gpu() else {
        return;
    };
    let mut resources = CallbackResources::default();
    resources.insert(SlotPool::new(ImageRenderer::new(&g.device, UNORM)));
    let failure = UploadFailure::default();
    let mut bad = buffer(4, 4, id_color);
    bad.bytes.pop();
    prepare(&g, &mut resources, &callback(7, image_of(bad), &failure));
    assert_eq!(take_failure(&failure), [(7, UploadError::BadBuffer)]);
    assert!(take_failure(&failure).is_empty(), "한 번 꺼내면 비어 있다");
    // 정상 이미지는 실패를 남기지 않는다.
    prepare(
        &g,
        &mut resources,
        &callback(8, image_of(buffer(2, 2, id_color)), &failure),
    );
    assert!(take_failure(&failure).is_empty());
}

#[test]
fn an_image_wider_than_the_device_limit_is_tiled_instead_of_refused() {
    let Some(g) = gpu() else {
        return;
    };
    let mut r = ImageRenderer::new(&g.device, UNORM);
    let wide = buffer(ImageRenderer::max_side(&g.device) + 1, 1, id_color);
    // 화면 전체를 덮는 자리: 보이는 타일만 올라가고, 어느 타일도 장치 한도를 넘지 않는다.
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &wide,
        false,
        Place::new([-1.0, 1.0, 1.0, -1.0], Orientation::Normal),
    )
    .unwrap();
    assert!(r.resident_tiles() >= 2, "{}", r.resident_tiles());
    assert!(r.resident_tiles() <= MAX_RESIDENT_TILES);
}

#[test]
fn a_gpu_error_while_creating_the_texture_is_caught_by_the_error_scope() {
    let Some(g) = gpu() else {
        return;
    };
    let mut r = ImageRenderer::new(&g.device, UNORM);
    // 타일 한 변을 일부러 장치 한도보다 크게 해 한도 초과 텍스처를 GPU에 만들게 한다: 오류 범위가 없으면 wgpu가 패닉한다.
    r.tile_side = u32::MAX;
    let wide = buffer(ImageRenderer::max_side(&g.device) + 1, 1, id_color);
    assert_eq!(
        r.upload(&g.device, &g.queue, 1, &wide),
        Err(UploadError::Gpu)
    );
    assert!(r.image.is_none());
    // 오류 뒤에도 정상 업로드가 된다.
    r.upload(&g.device, &g.queue, 2, &buffer(2, 2, id_color))
        .unwrap();
    assert!(r.image.is_some());
}

#[test]
fn clear_releases_the_texture_and_the_clear_callback_does_it_once_in_prepare() {
    let Some(g) = gpu() else {
        return;
    };
    let mut r = ImageRenderer::new(&g.device, UNORM);
    r.upload(&g.device, &g.queue, 1, &buffer(2, 2, id_color))
        .unwrap();
    r.clear();
    assert!(r.image.is_none());
    // 같은 id를 다시 올리면 새로 올라간다(비운 뒤 낡은 id가 남아 있지 않다).
    r.upload(&g.device, &g.queue, 1, &buffer(2, 2, id_color))
        .unwrap();
    assert_eq!(r.image.as_ref().map(|i| i.id), Some(1));
    let mut resources = CallbackResources::default();
    resources.insert(SlotPool::new(r));
    prepare(&g, &mut resources, &ClearCallback { slots: vec![0] });
    assert!(
        resources
            .get::<SlotPool>()
            .unwrap()
            .get(0)
            .unwrap()
            .image
            .is_none()
    );
}

// ---- TileGrid: 순수 계산 ---------------------------------------------------------------------------

#[test]
fn tile_grid_covers_every_pixel_exactly_once_with_smaller_edge_tiles() {
    for (w, h, side) in [
        (150u32, 100u32, 64u32),
        (64, 64, 64),
        (65, 1, 64),
        (1, 1, 2048),
        (4097, 3, 2048),
    ] {
        let grid = tile_grid(w, h, side);
        let area: u64 = grid.iter().map(|t| u64::from(t.w) * u64::from(t.h)).sum();
        assert_eq!(area, u64::from(w) * u64::from(h), "{w}x{h}/{side}");
        assert!(
            grid.iter()
                .all(|t| t.w <= side && t.h <= side && t.w > 0 && t.h > 0)
        );
        assert_eq!(grid.len() as u32, w.div_ceil(side) * h.div_ceil(side));
        // 이웃 타일은 빈틈·겹침 없이 맞닿는다.
        for t in &grid {
            if let Some(n) = grid.iter().find(|n| n.row == t.row && n.col == t.col + 1) {
                assert_eq!(n.x, t.x + t.w);
            }
        }
    }
    assert!(tile_grid(0, 5, 64).is_empty() && tile_grid(5, 5, 0).is_empty());
}

#[test]
fn tile_rects_tile_the_displayed_image_for_every_orientation() {
    let image = [-0.5, 0.75, 0.5, -0.25];
    let (w, h) = (150u32, 100u32);
    for o in orientations() {
        let grid = tile_grid(w, h, 64);
        let (mut area, mut min_x, mut max_x, mut min_y, mut max_y) =
            (0.0f32, 9.0f32, -9.0f32, 9.0f32, -9.0f32);
        for t in &grid {
            let r = tile_ndc(t, (w, h), image, o);
            assert!(r[0] < r[2] && r[3] < r[1], "{o:?} {r:?}");
            area += (r[2] - r[0]) * (r[1] - r[3]);
            min_x = min_x.min(r[0]);
            max_x = max_x.max(r[2]);
            min_y = min_y.min(r[3]);
            max_y = max_y.max(r[1]);
        }
        let whole = (image[2] - image[0]) * (image[1] - image[3]);
        assert!((area - whole).abs() < 1e-4, "{o:?}: {area} vs {whole}");
        assert!(
            (min_x - image[0]).abs() < 1e-5 && (max_x - image[2]).abs() < 1e-5,
            "{o:?}"
        );
        assert!(
            (min_y - image[3]).abs() < 1e-5 && (max_y - image[1]).abs() < 1e-5,
            "{o:?}"
        );
    }
}

#[test]
fn only_tiles_touching_the_screen_count_as_visible() {
    assert!(on_screen([-0.5, 0.5, 0.5, -0.5]));
    assert!(on_screen([0.9, 0.5, 3.0, -0.5]));
    assert!(!on_screen([1.0, 0.5, 3.0, -0.5]), "맞닿기만 하면 안 보인다");
    assert!(!on_screen([-3.0, 0.5, -1.0, -0.5]));
    assert!(!on_screen([-0.5, 3.0, 0.5, 1.0]));
}

#[test]
fn padded_tiles_replicate_edges_and_copy_neighbours() {
    let src = buffer(4, 3, |x, y| [x as u8, y as u8, 7, 255]);
    let at = |data: &[u8], w: usize, x: usize, y: usize| -> [u8; 2] {
        let i = (y * w + x) * 4;
        [data[i], data[i + 1]]
    };
    // 왼쪽 위 타일(0,0)~(1,1): 바깥 한 칸은 가장자리 복제.
    let t = TileSpan {
        col: 0,
        row: 0,
        x: 0,
        y: 0,
        w: 2,
        h: 2,
    };
    let d = tile_pixels(&src, &t, true).unwrap();
    assert_eq!(d.len(), 4 * 4 * 4);
    assert_eq!(at(&d, 4, 0, 0), [0, 0], "왼쪽 위 덧댐 = (0,0)");
    assert_eq!(at(&d, 4, 1, 1), [0, 0], "안쪽 시작 = 원본 (0,0)");
    assert_eq!(at(&d, 4, 3, 3), [2, 2], "오른쪽 아래 덧댐 = 이웃 (2,2)");
    // 오른쪽 아래 타일은 가장자리를 복제한다.
    let t = TileSpan {
        col: 1,
        row: 1,
        x: 2,
        y: 2,
        w: 2,
        h: 1,
    };
    let d = tile_pixels(&src, &t, true).unwrap();
    assert_eq!(at(&d, 4, 0, 0), [1, 1], "왼쪽 위 덧댐 = 이웃 (1,1)");
    assert_eq!(at(&d, 4, 3, 2), [3, 2], "오른쪽 덧댐 = 가장자리 복제(3,2)");
    assert_eq!(
        tile_pixels(
            &src,
            &TileSpan {
                col: 9,
                row: 9,
                x: 90,
                y: 90,
                w: 2,
                h: 2
            },
            true
        ),
        None,
        "범위 밖은 None"
    );
}

// ---- TileGrid: GPU ---------------------------------------------------------------------------------

/// 위치마다 다른 불투명 색(타일 경계가 어디든 구분된다).
fn noisy(x: u32, y: u32) -> [u8; 4] {
    let h = x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503).wrapping_add(x >> 3);
    [(h >> 3) as u8, (h >> 11) as u8, (h >> 19) as u8, 255]
}

fn draw_with(
    g: &Gpu,
    r: &mut ImageRenderer,
    src: &PixelBuffer,
    o: Orientation,
    target: (u32, u32),
    rect: [f32; 4],
) -> Vec<u8> {
    r.prepare_image(&g.device, &g.queue, 1, src, false, Place::new(rect, o))
        .unwrap();
    read_target(g, r, UNORM, target)
}

#[test]
fn a_tiled_render_equals_the_single_texture_render_for_every_orientation() {
    let Some(g) = gpu() else {
        return;
    };
    let src = buffer(150, 100, noisy);
    for o in orientations() {
        let (dw, dh) = o.display_size(150u32, 100u32);
        let mut tiled = ImageRenderer::new(&g.device, UNORM).with_tile_side(64);
        let mut whole = ImageRenderer::new(&g.device, UNORM);
        let a = draw_with(&g, &mut tiled, &src, o, (dw, dh), [-1.0, 1.0, 1.0, -1.0]);
        let b = draw_with(&g, &mut whole, &src, o, (dw, dh), [-1.0, 1.0, 1.0, -1.0]);
        assert_eq!(tiled.resident_tiles(), 6, "{o:?}");
        assert_eq!(whole.resident_tiles(), 1);
        assert_eq!(a, b, "{o:?}: 타일 경계 픽셀이 한 장짜리와 같아야 한다");
    }
}

#[test]
fn tile_boundary_pixels_match_the_source_at_one_to_one() {
    let Some(g) = gpu() else {
        return;
    };
    let src = buffer(150, 100, noisy);
    let mut r = ImageRenderer::new(&g.device, UNORM).with_tile_side(64);
    let out = draw_with(
        &g,
        &mut r,
        &src,
        Orientation::Normal,
        (150, 100),
        [-1.0, 1.0, 1.0, -1.0],
    );
    assert_eq!(out, src.bytes, "1:1이면 모든 픽셀이 원본과 정확히 같다");
    // 경계 열(63|64, 127|128)·행(63|64)을 따로 확인한다.
    for (x, y) in [
        (63u32, 10u32),
        (64, 10),
        (127, 99),
        (128, 99),
        (10, 63),
        (10, 64),
    ] {
        let i = ((y * 150 + x) * 4) as usize;
        assert_eq!(out.get(i..i + 4), src.bytes.get(i..i + 4), "({x},{y})");
    }
}

#[test]
fn scaled_tiled_render_has_no_seams_at_tile_boundaries() {
    let Some(g) = gpu() else {
        return;
    };
    let src = buffer(150, 100, noisy);
    // 2.5배 확대(보간이 타일 경계를 넘는다)와 0.6배 축소.
    for target in [(375u32, 250u32), (90, 60)] {
        let mut tiled = ImageRenderer::new(&g.device, UNORM).with_tile_side(64);
        let mut whole = ImageRenderer::new(&g.device, UNORM);
        let rect = [-1.0, 1.0, 1.0, -1.0];
        let a = draw_with(&g, &mut tiled, &src, Orientation::Normal, target, rect);
        let b = draw_with(&g, &mut whole, &src, Orientation::Normal, target, rect);
        let worst = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
        assert!(worst <= 2, "{target:?}: 최대 차이 {worst}");
    }
}

#[test]
fn only_visible_tiles_are_uploaded_and_hidden_ones_are_capped() {
    let Some(g) = gpu() else {
        return;
    };
    // 256×64 이미지, 타일 64 → 4칸. 4배로 크게 놓아 오른쪽 한 칸만 화면에 걸친다.
    let src = buffer(256, 64, noisy);
    let mut r = ImageRenderer::new(&g.device, UNORM).with_tile_side(64);
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &src,
        false,
        Place::new([-7.0, 1.0, 1.0, -1.0], Orientation::Normal),
    )
    .unwrap();
    assert_eq!(r.resident_tiles(), 1, "화면에 보이는 타일만 올린다");
    // 왼쪽으로 밀어 앞쪽 두 칸이 보이게: 새 타일만 더 올라간다.
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &src,
        false,
        Place::new([-1.0, 1.0, 7.0, -1.0], Orientation::Normal),
    )
    .unwrap();
    assert_eq!(r.resident_tiles(), 2);
    // 아주 많은 타일(240칸)을 훑어도 GPU에 남는 수는 상한 이하.
    let long = buffer(1920, 8, noisy);
    let mut r = ImageRenderer::new(&g.device, UNORM).with_tile_side(8);
    for k in 0..240 {
        // 타일 하나가 NDC 0.5 폭: k번째 칸이 화면 가운데 오게 민다.
        let left = -0.5 * k as f32;
        r.prepare_image(
            &g.device,
            &g.queue,
            1,
            &long,
            false,
            Place::new([left, 1.0, left + 120.0, -1.0], Orientation::Normal),
        )
        .unwrap();
        assert!(
            r.resident_tiles() <= MAX_RESIDENT_TILES,
            "k={k}: {}",
            r.resident_tiles()
        );
    }
}

#[test]
fn the_next_animation_frame_updates_the_texture_in_place() {
    let Some(g) = gpu() else {
        return;
    };
    let a = buffer(8, 8, |_, _| [255, 0, 0, 255]);
    let b = buffer(8, 8, |_, _| [0, 0, 255, 255]);
    let mut r = ImageRenderer::new(&g.device, UNORM);
    let all = [-1.0, 1.0, 1.0, -1.0];
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &a,
        false,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    let before = r.image.as_ref().unwrap().tiles[0].texture.clone();
    r.prepare_image(
        &g.device,
        &g.queue,
        2,
        &b,
        true,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    let after = r.image.as_ref().unwrap().tiles[0].texture.clone();
    assert!(before == after, "같은 크기면 텍스처를 새로 만들지 않는다");
    assert_eq!(
        read_target(&g, &r, UNORM, (8, 8)).get(..4),
        Some(&[0, 0, 255, 255][..])
    );
    // 크기가 달라지면(다른 이미지) 새로 만든다.
    let c = buffer(4, 4, |_, _| [0, 255, 0, 255]);
    r.prepare_image(
        &g.device,
        &g.queue,
        3,
        &c,
        true,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    assert!(r.image.as_ref().unwrap().tiles[0].texture != after);
    // 같은 번호는 다시 올리지 않는다.
    let other = buffer(4, 4, |_, _| [255, 0, 0, 255]);
    r.prepare_image(
        &g.device,
        &g.queue,
        3,
        &other,
        false,
        Place::new(all, Orientation::Normal),
    )
    .unwrap();
    assert_eq!(
        read_target(&g, &r, UNORM, (4, 4)).get(..4),
        Some(&[0, 255, 0, 255][..])
    );
}

fn animated_image() -> Arc<DecodedImage> {
    let red = image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 255]));
    let blue = image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 255, 255]));
    let mut out = Vec::new();
    image::codecs::gif::GifEncoder::new(&mut out)
        .encode_frames([image::Frame::new(red), image::Frame::new(blue)])
        .unwrap();
    let img = tailview_core::decode(&out, &tailview_core::DecodeOptions::default()).unwrap();
    assert!(img.animation().is_some());
    Arc::new(img)
}

#[test]
fn an_animated_image_without_a_frame_never_draws_the_previous_images_texture() {
    let Some(g) = gpu() else {
        return;
    };
    let mut resources = CallbackResources::default();
    resources.insert(SlotPool::new(ImageRenderer::new(&g.device, UNORM)));
    let failure = UploadFailure::default();
    prepare(
        &g,
        &mut resources,
        &callback(1, image_of(buffer(2, 2, id_color)), &failure),
    );
    assert_eq!(
        resources
            .get::<SlotPool>()
            .unwrap()
            .get(0)
            .unwrap()
            .resident_tiles(),
        1
    );
    // 애니메이션 이미지가 오는데 `Source::Still`로는 픽셀이 없다: 옛 텍스처가 남지 않아야 한다.
    prepare(&g, &mut resources, &callback(2, animated_image(), &failure));
    assert_eq!(
        resources
            .get::<SlotPool>()
            .unwrap()
            .get(0)
            .unwrap()
            .resident_tiles(),
        0,
        "잔상 없음"
    );
    // 프레임 픽셀을 주면 그것을 올린다.
    let anim = animated_image();
    let poster = Arc::clone(anim.animation().unwrap().poster());
    let mut cb = callback(3, anim, &failure);
    cb.source = Source::Frame {
        pixels: poster,
        in_place: false,
    };
    prepare(&g, &mut resources, &cb);
    assert_eq!(
        resources
            .get::<SlotPool>()
            .unwrap()
            .get(0)
            .unwrap()
            .resident_tiles(),
        1
    );
    // 다음 프레임이 아직 없으면(`Keep`) 올라간 것을 그대로 둔다.
    let mut keep = callback(4, animated_image(), &failure);
    keep.source = Source::Keep;
    prepare(&g, &mut resources, &keep);
    assert_eq!(
        resources
            .get::<SlotPool>()
            .unwrap()
            .get(0)
            .unwrap()
            .resident_tiles(),
        1
    );
    assert!(take_failure(&failure).is_empty());
}

// ---- GPU 예약은 실제로 올라갈 타일 수를 덮는다(M3 수정 2회차 #3) --------------------------------------------

#[test]
fn the_visible_tile_bound_counts_cells_straddled_by_edges() {
    // 2048 한 칸이면 화면 한 변에 최대 둘(경계에 걸쳐), 4K 화면(3840×2160)은 3×3.
    assert_eq!(max_visible_tiles(100.0, 100.0, 2048), 4);
    assert_eq!(max_visible_tiles(2048.0, 2048.0, 2048), 4);
    assert_eq!(max_visible_tiles(3840.0, 2160.0, 2048), 3 * 3);
    assert_eq!(max_visible_tiles(0.0, 0.0, 2048), 1);
    for bad in [f32::NAN, f32::INFINITY, -5.0] {
        assert_eq!(max_visible_tiles(bad, 600.0, 2048), 0, "{bad}");
    }
    assert_eq!(max_visible_tiles(100.0, 100.0, 0), 0);
}

#[test]
fn the_reservation_covers_a_twelve_tile_grid_when_the_view_can_show_all_of_it() {
    // 8192×6144를 2048 칸으로 나누면 4×3 = 12칸. 예전 예약(8칸)은 큰 화면에서 모자랐다.
    assert_eq!(tile_grid(8192, 6144, 2048).len(), 12);
    assert_eq!(
        reserved_tiles(8192, 6144, 2048, 7680.0, 4320.0),
        12,
        "8K 화면: 12칸 전부"
    );
    assert_eq!(
        reserved_tiles(8192, 6144, 2048, 3840.0, 2160.0),
        9,
        "4K 화면: 걸친 칸 3×3"
    );
    assert_eq!(
        reserved_tiles(8192, 6144, 2048, 1600.0, 1200.0),
        MAX_RESIDENT_TILES,
        "작은 화면: 기본 상주 수"
    );
    // 격자가 더 작으면 그만큼만(작은 이미지는 타일 하나).
    assert_eq!(reserved_tiles(1000, 800, 2048, 7680.0, 4320.0), 1);
    assert_eq!(reserved_tiles(0, 0, 2048, 7680.0, 4320.0), 0);
    // 화면 크기를 모르면(NaN) 기본 상주 수까지.
    assert_eq!(
        reserved_tiles(8192, 6144, 2048, f32::NAN, 600.0),
        MAX_RESIDENT_TILES
    );
}

#[test]
fn a_twelve_tile_view_uploads_no_more_tiles_than_the_reservation_counts() {
    let Some(g) = gpu() else {
        return;
    };
    // 256×192를 64 칸으로: 4×3 = 12칸을 전부 덮는 화면.
    let src = buffer(256, 192, id_color);
    let mut r = ImageRenderer::new(&g.device, UNORM).with_tile_side(64);
    r.prepare_image(
        &g.device,
        &g.queue,
        1,
        &src,
        false,
        Place::new([-1.0, 1.0, 1.0, -1.0], Orientation::Normal),
    )
    .unwrap();
    let resident = r.resident_tiles();
    assert_eq!(resident, 12, "보이는 칸은 전부 올라간다");
    assert!(resident > MAX_RESIDENT_TILES);
    assert!(
        resident <= reserved_tiles(256, 192, 64, 256.0, 192.0),
        "예약이 실제 상주 수를 덮는다"
    );
}

// ---- 텍스처 슬롯 풀(M5b): 슬롯마다 따로 올리고 비운다 ---------------------------------------------------------

fn tiles_in(resources: &CallbackResources, slot: usize) -> Option<usize> {
    resources
        .get::<SlotPool>()?
        .get(slot)
        .map(ImageRenderer::resident_tiles)
}

#[test]
fn each_slot_keeps_its_own_image_and_clearing_one_leaves_the_others() {
    let Some(g) = gpu() else {
        return;
    };
    let mut resources = CallbackResources::default();
    resources.insert(SlotPool::new(ImageRenderer::new(&g.device, UNORM)));
    let failure = UploadFailure::default();
    for slot in [0, 1, 5] {
        let mut cb = callback(10 + slot as u64, image_of(buffer(2, 2, id_color)), &failure);
        cb.slot = slot;
        prepare(&g, &mut resources, &cb);
    }
    assert_eq!(
        resources.get::<SlotPool>().unwrap().len(),
        6,
        "쓴 번호까지 만든다"
    );
    for slot in [0, 1, 5] {
        assert_eq!(tiles_in(&resources, slot), Some(1), "슬롯 {slot}");
    }
    assert_eq!(tiles_in(&resources, 3), Some(0), "건너뛴 슬롯은 비어 있다");
    prepare(&g, &mut resources, &ClearCallback { slots: vec![1, 40] });
    assert_eq!(tiles_in(&resources, 1), Some(0));
    assert_eq!(tiles_in(&resources, 0), Some(1), "다른 슬롯은 그대로");
    assert_eq!(tiles_in(&resources, 5), Some(1));
    assert!(take_failure(&failure).is_empty());
}

#[test]
fn a_slot_beyond_the_pool_limit_is_ignored_instead_of_growing_without_bound() {
    let Some(g) = gpu() else {
        return;
    };
    let mut resources = CallbackResources::default();
    resources.insert(SlotPool::new(ImageRenderer::new(&g.device, UNORM)));
    let failure = UploadFailure::default();
    let mut cb = callback(1, image_of(buffer(2, 2, id_color)), &failure);
    cb.slot = SLOT_COUNT;
    prepare(&g, &mut resources, &cb);
    assert_eq!(resources.get::<SlotPool>().unwrap().len(), 1);
    assert!(
        resources
            .get_mut::<SlotPool>()
            .unwrap()
            .get_mut(usize::MAX)
            .is_none()
    );
}

#[test]
fn a_failure_in_one_slot_reports_that_images_id_and_spares_the_other_slot() {
    let Some(g) = gpu() else {
        return;
    };
    let mut resources = CallbackResources::default();
    resources.insert(SlotPool::new(ImageRenderer::new(&g.device, UNORM)));
    let failure = UploadFailure::default();
    let mut ok = callback(1, image_of(buffer(2, 2, id_color)), &failure);
    ok.slot = 0;
    let mut bad_pixels = buffer(4, 4, id_color);
    bad_pixels.bytes.pop();
    let mut bad = callback(2, image_of(bad_pixels), &failure);
    bad.slot = 1;
    prepare(&g, &mut resources, &ok);
    prepare(&g, &mut resources, &bad);
    assert_eq!(take_failure(&failure), [(2, UploadError::BadBuffer)]);
    assert_eq!(tiles_in(&resources, 0), Some(1), "정상 슬롯은 남는다");
    assert_eq!(tiles_in(&resources, 1), Some(0));
}

#[test]
fn many_slots_draw_in_one_pass_each_at_its_own_rect() {
    let Some(g) = gpu() else {
        return;
    };
    // 슬롯 둘이 세로로 나란히(위 절반·아래 절반) 서로 다른 색으로 그려진다.
    let mut r0 = ImageRenderer::new(&g.device, UNORM);
    let mut r1 = r0.sibling();
    let top = buffer(2, 2, |_, _| [255, 0, 0, 255]);
    let bottom = buffer(2, 2, |_, _| [0, 0, 255, 255]);
    r0.prepare_image(
        &g.device,
        &g.queue,
        1,
        &top,
        false,
        Place::new([-1.0, 1.0, 1.0, 0.0], Orientation::Normal),
    )
    .unwrap();
    r1.prepare_image(
        &g.device,
        &g.queue,
        2,
        &bottom,
        false,
        Place::new([-1.0, 0.0, 1.0, -1.0], Orientation::Normal),
    )
    .unwrap();
    let pixels = read_target_many(&g, &[&r0, &r1], UNORM, (4, 4));
    let at = |x: usize, y: usize| {
        pixels
            .get((y * 4 + x) * 4..(y * 4 + x) * 4 + 3)
            .map(<[u8]>::to_vec)
    };
    assert_eq!(at(1, 0), Some(vec![255, 0, 0]));
    assert_eq!(at(1, 3), Some(vec![0, 0, 255]));
}

mod fx_tests;
