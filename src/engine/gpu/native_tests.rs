use super::{
    native::NativeGpu, pipeline::GpuPipeline, viewport::ViewportRect, world_atlas::extent,
};
use crate::assets::SpriteBank;
use crate::engine::{
    DiffRenderer, Framebuffer, InputState, VirtualKey, render_backend::QualityPreset,
};
use crate::game::{classes::ClassKind, world::ForestPartId};
use crate::scenes::{Scene, SceneManager, TitleScene, forest::ForestScene};
use crate::ui::UiCanvas;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

struct TracedChapel {
    scene: ForestScene,
    raster_calls: Rc<Cell<usize>>,
}

impl Scene for TracedChapel {
    fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        bank: &SpriteBank,
    ) -> crate::scenes::SceneTransition {
        self.scene.update(dt, input, bank)
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, bank: &SpriteBank) {
        self.raster_calls.set(self.raster_calls.get() + 1);
        self.scene.render(fb, ui, bank);
    }

    fn on_resize(&mut self, w: usize, h: usize) {
        self.scene.on_resize(w, h);
    }

    fn world_view<'a>(
        &'a self,
        bank: &SpriteBank,
        ui: &mut UiCanvas,
        list: &mut crate::engine::world_scene::WorldList<'_>,
    ) -> Option<crate::engine::world_scene::WorldView<'a>> {
        self.scene.world_view(bank, ui, list)
    }
}

#[test]
fn native_chapel_draws_without_software_raster_and_keeps_resident_assets() {
    let instance = wgpu::Instance::default();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        ..Default::default()
    })) else {
        eprintln!("Skipping native Chapel offscreen test: adapter unavailable");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("native-offscreen-test"),
        required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        required_limits:
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .expect("create offscreen device");
    println!("Adapter: {:?}", adapter.get_info());
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let bank = SpriteBank::build();
    let mut input = InputState::new();
    input.inject_mouse_move(107.0, 54.0);
    let count = Rc::new(Cell::new(0));
    let mut chapel = SceneManager::new(Box::new(TracedChapel {
        scene: ForestScene::new(Some(ClassKind::Knight), ForestPartId::Chapel, 0),
        raster_calls: Rc::clone(&count),
    }));
    chapel.on_resize(160, 100);
    for _ in 0..45 {
        chapel.update(crate::engine::timing::FIXED_DT_SECS, &input, &bank);
    }

    let mut native = NativeGpu::new(&device, &queue);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut presenter = GpuPipeline::new(&device, &queue, format);
    let mut ui = UiCanvas::new(160, 50);
    let target = new_target(&device, 1280, 800, format);
    let target_view = target.create_view(&Default::default());
    let fx = QualityPreset::High.post_process_config();
    let viewport = ViewportRect::fit(1280, 800, 160.0, 100.0, false);
    let title = SceneManager::new(Box::new(TitleScene::new()));
    assert!(
        native
            .extract(&queue, &title, &bank, &mut ui, &input, 0.0)
            .unwrap()
            .is_none()
    );
    let mut cpu_ms = Vec::new();
    let mut gpu_times = Vec::new();
    for frame in 0..301 {
        ui.clear();
        let start = Instant::now();
        let world = native
            .extract(&queue, &chapel, &bank, &mut ui, &input, 1.0)
            .unwrap()
            .expect("native Chapel world");
        let extraction = start.elapsed().as_secs_f64() * 1_000.0;
        assert_eq!(world.camera[2..], [160.0, 100.0]);
        presenter
            .render_native(
                &device,
                &queue,
                &target_view,
                (1280, 800),
                viewport,
                &world,
                &mut native,
                &ui,
                fx,
                0.0,
                0.0,
                3,
            )
            .unwrap();
        assert_eq!(count.get(), 0, "native rendered through Scene::render");
        assert_eq!(presenter.scene_upload_bytes, 0);
        let stats = native.stats;
        assert!(stats.sprites > 0 && stats.draw_calls >= 2 && stats.instance_bytes > 0);
        assert!(stats.mesh_pieces > 0 && stats.mesh_triangles >= 24);
        if frame == 0 {
            assert!(
                stats.atlas_bytes > 0
                    && stats.terrain_bytes > 0
                    && stats.mesh_bytes > 0
                    && stats.target_rebuilds == 1
            );
            println!("Initial native resources: {stats:?}");
        } else {
            assert_eq!(
                (
                    stats.atlas_bytes,
                    stats.terrain_bytes,
                    stats.mesh_bytes,
                    stats.target_rebuilds
                ),
                (0, 0, 0, 0)
            );
            cpu_ms.push(extraction);
        }
        if frame % 12 == 0 {
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            if let Some(times) = presenter.pass_times() {
                gpu_times.push(times);
            }
        }
    }
    println!("Steady native resources: {:?}", native.stats);
    println!(
        "CPU extraction p50/p95/p99 ms: {:?}",
        percentile_summary(cpu_ms)
    );
    if !gpu_times.is_empty() {
        println!(
            "GPU world p50/p95/p99 ms: {:?}",
            percentile_summary(gpu_times.iter().map(|t| t.world_ms).collect())
        );
        println!(
            "GPU bloom p50/p95/p99 ms: {:?}",
            percentile_summary(gpu_times.iter().map(|t| t.bloom_ms).collect())
        );
        println!(
            "GPU composite p50/p95/p99 ms: {:?}",
            percentile_summary(gpu_times.iter().map(|t| t.composite_ms).collect())
        );
    }

    let captured = capture(&device, &queue, &target, 1280, 800);
    assert!(
        captured
            .chunks_exact(4)
            .any(|pixel| pixel[0] > 155 && pixel[1] > 100)
    );
    let mut fb = Framebuffer::new(160, 100);
    ui.clear();
    chapel.render(&mut fb, &mut ui, &bank);
    assert_eq!(count.get(), 1);
    crate::engine::CursorRenderer::draw(
        &mut fb,
        107.0,
        54.0,
        crate::engine::CursorStyle::Default,
        1.0,
        true,
    );
    presenter.render(
        &device,
        &queue,
        &target_view,
        1280,
        800,
        viewport,
        &fb,
        &ui,
        fx,
        0.0,
        1.0,
        0.0,
    );
    assert_eq!(
        presenter.scene_upload_bytes,
        fb.detail().unwrap_or(&fb).pixels.len() * 4
    );
    let legacy = capture(&device, &queue, &target, 1280, 800);
    assert_ne!(
        captured, legacy,
        "legacy and native render paths produced identical bytes"
    );
    let capture_dir =
        std::env::var_os("ATROCITUS_ASCENSION_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).unwrap();
        for (name, bytes) in [
            ("chapel-native.png", &captured),
            ("chapel-legacy.png", &legacy),
        ] {
            image::save_buffer(dir.join(name), bytes, 1280, 800, image::ColorType::Rgba8).unwrap();
        }
        let mut ansi = Vec::new();
        DiffRenderer::new(160, 50)
            .encode_to(&fb, &ui, &mut ansi)
            .unwrap();
        std::fs::write(dir.join("chapel-terminal.ansi"), ansi).unwrap();
    }

    // Resizing changes the physical viewport. Scaling the color/depth buffers
    // independently leaves the logical camera and projected pointer invariant.
    let target = new_target(&device, 1024, 720, format);
    let view = target.create_view(&Default::default());
    ui.clear();
    let world = native
        .extract(&queue, &chapel, &bank, &mut ui, &input, 1.0)
        .unwrap()
        .unwrap();
    let vp = ViewportRect::fit(1024, 720, world.camera[2], world.camera[3], true);
    let (sx, sy) = vp.logical_to_screen(input.mouse_pos.0, input.mouse_pos.1, 160.0, 100.0);
    let (lx, ly) = vp.screen_to_logical(sx, sy, 160.0, 100.0);
    assert!((lx - input.mouse_pos.0).hypot(ly - input.mouse_pos.1) < 0.0001);
    assert_eq!(vp.screen_to_logical(0.0, 0.0, 160.0, 100.0), (0.0, 0.0));
    presenter
        .render_native(
            &device,
            &queue,
            &view,
            (1024, 720),
            vp,
            &world,
            &mut native,
            &ui,
            QualityPreset::Low.post_process_config(),
            0.0,
            0.0,
            4,
        )
        .unwrap();
    assert_eq!(
        (
            native.stats.target_rebuilds,
            native.stats.terrain_bytes,
            native.stats.atlas_bytes
        ),
        (1, 0, 0)
    );
    let scaled = capture(&device, &queue, &target, 1024, 720);
    assert!(
        scaled
            .chunks_exact(4)
            .any(|pixel| pixel[0] > 155 && pixel[1] > 100)
    );
    assert_eq!(count.get(), 1);

    if let Some(dir) = &capture_dir {
        input.inject_key_press(&[VirtualKey::W], Instant::now(), false);
        for _ in 0..101 {
            chapel.update(crate::engine::timing::FIXED_DT_SECS, &input, &bank);
            input.consume_edges();
        }
        input.inject_key_release(&[VirtualKey::W]);
        input.inject_mouse_move(87.0, 28.0);
        let target = new_target(&device, 1280, 800, format);
        let target_view = target.create_view(&Default::default());
        ui.clear();
        let world = native
            .extract(&queue, &chapel, &bank, &mut ui, &input, 2.0)
            .unwrap()
            .unwrap();
        presenter
            .render_native(
                &device,
                &queue,
                &target_view,
                (1280, 800),
                viewport,
                &world,
                &mut native,
                &ui,
                fx,
                0.0,
                0.0,
                3,
            )
            .unwrap();
        let nave = capture(&device, &queue, &target, 1280, 800);
        image::save_buffer(
            dir.join("chapel-nave-native.png"),
            &nave,
            1280,
            800,
            image::ColorType::Rgba8,
        )
        .unwrap();
        ui.clear();
        fb.clear(crate::engine::Color::BLACK);
        chapel.render(&mut fb, &mut ui, &bank);
        presenter.render(
            &device,
            &queue,
            &target_view,
            1280,
            800,
            viewport,
            &fb,
            &ui,
            fx,
            0.0,
            2.0,
            0.0,
        );
        let nave = capture(&device, &queue, &target, 1280, 800);
        image::save_buffer(
            dir.join("chapel-nave-legacy.png"),
            &nave,
            1280,
            800,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
    verify_mesh_occlusion(&device, &queue, &bank);
    assert!(pollster::block_on(validation.pop()).is_none());
}

#[derive(Clone)]
struct OcclusionFixture {
    mesh: Rc<crate::engine::world_mesh::WorldMesh>,
    sprite: crate::assets::sprites::Sprite,
    ground: Vec<crate::engine::Color>,
    player_anchor: [f32; 2],
}

impl Scene for OcclusionFixture {
    fn update(&mut self, _: f32, _: &InputState, _: &SpriteBank) -> crate::scenes::SceneTransition {
        crate::scenes::SceneTransition::None
    }

    fn render(&self, _: &mut Framebuffer, _: &mut UiCanvas, _: &SpriteBank) {
        panic!("mesh fixture attempted software world rasterization");
    }

    fn world_view<'a>(
        &'a self,
        _: &SpriteBank,
        _: &mut UiCanvas,
        list: &mut crate::engine::world_scene::WorldList<'_>,
    ) -> Option<crate::engine::world_scene::WorldView<'a>> {
        use crate::engine::world_ink::WorldInk;
        use crate::engine::world_scene::{Ground, WorldView};
        list.camera = [0.0, 0.0, 160.0, 100.0];
        list.billboard(60.0);
        list.sprite(&self.sprite, 70, 35, false, 255);
        Some(WorldView {
            camera: list.camera,
            mesh: &self.mesh,
            player_anchor: self.player_anchor,
            ground: Ground {
                generation: u64::MAX,
                size: [160, 100],
                pixels: &self.ground,
            },
            ambient: crate::engine::Color::WHITE,
            time: 11.0,
            fade: 0.0,
            corruption: 0.0,
            flash: 0.0,
        })
    }
}

fn verify_mesh_occlusion(device: &wgpu::Device, queue: &wgpu::Queue, bank: &SpriteBank) {
    use crate::engine::Color;
    use crate::engine::world_mesh::{Material, WorldMesh};

    let mut mesh = WorldMesh::default();
    mesh.piece(false, |mesh| {
        mesh.face(
            [
                [0., 0., 0.],
                [0., 0., 100.],
                [160., 0., 100.],
                [160., 0., 0.],
            ],
            [[0., 0.], [0., 1.], [1., 1.], [1., 0.]],
            Material::Ground,
            Color::WHITE,
        )
    });
    mesh.piece(true, |mesh| {
        mesh.prism(
            [72.0, 0.0, 64.0],
            [88.0, 18.0, 66.0],
            Material::Limestone,
            Color::rgb(0, 255, 0),
        )
    });
    let mut sprite = crate::assets::sprites::Sprite::new(20, 25);
    sprite.pixels.fill(Color::rgb(255, 0, 0));
    let fixture = OcclusionFixture {
        mesh: Rc::new(mesh),
        sprite,
        ground: vec![Color::rgb(0, 0, 100); 160 * 100],
        player_anchor: [5.0, 5.0],
    };
    let target = new_target(device, 256, 160, wgpu::TextureFormat::Rgba8Unorm);
    let color = target.create_view(&Default::default());
    let mut presenter = GpuPipeline::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    let mut renderer = NativeGpu::new(device, queue);
    let viewport = ViewportRect::fit(256, 160, 160., 100., false);
    let fx = QualityPreset::Low.post_process_config();
    let draw = |fixture, renderer: &mut NativeGpu, presenter: &mut GpuPipeline| {
        let scenes = SceneManager::new(Box::new(fixture));
        let mut ui = UiCanvas::new(160, 50);
        let world = renderer
            .extract(queue, &scenes, bank, &mut ui, &InputState::new(), 11.0)
            .unwrap()
            .unwrap();
        presenter
            .render_native(
                device,
                queue,
                &color,
                (256, 160),
                viewport,
                &world,
                renderer,
                &ui,
                fx,
                0.,
                0.,
                2,
            )
            .unwrap();
        capture(device, queue, &target, 256, 160)
    };
    let faded_fixture = OcclusionFixture {
        player_anchor: [80., 60.],
        ..fixture.clone()
    };
    let opaque = draw(fixture, &mut renderer, &mut presenter);
    let offset = |x: usize, y: usize| 4 * ((y * 16 / 10) * 256 + x * 16 / 10);
    let head = offset(80, 40);
    let hidden_feet = offset(80, 54);
    assert!(
        opaque[head] > 180 && opaque[head + 1] < 30,
        "upright sprite head should be above wall"
    );
    assert!(
        opaque[hidden_feet] < 30 && opaque[hidden_feet + 1] > 55,
        "mesh must occlude sprite feet"
    );
    assert!(faded_fixture.mesh.pieces[1].obstructs(faded_fixture.player_anchor));
    let faded = draw(faded_fixture, &mut renderer, &mut presenter);
    assert!(
        (74..86).any(|x| (53..58).any(|y| faded[offset(x, y)] > 180)),
        "foreground obstruction fade must reveal the sprite"
    );
}

fn percentile_summary(mut values: Vec<f64>) -> [f64; 3] {
    values.sort_by(f64::total_cmp);
    [0.50, 0.95, 0.99].map(|p| values[((values.len() - 1) as f64 * p).ceil() as usize])
}

fn new_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("native-offscreen-output"),
        size: extent(width, height),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn capture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    assert_eq!(width * 4 % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT, 0);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("offscreen-readback"),
        size: u64::from(width * height * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
        },
        extent(width, height),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    let bytes = slice.get_mapped_range().unwrap().to_vec();
    buffer.unmap();
    bytes
}
