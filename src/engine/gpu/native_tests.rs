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

struct TracedForest {
    scene: ForestScene,
    raster_calls: Rc<Cell<usize>>,
}

impl Scene for TracedForest {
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

fn gpu_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        ..Default::default()
    })) else {
        eprintln!("Skipping offscreen GPU tests: adapter unavailable");
        return None;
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
    Some((device, queue))
}

#[test]
fn interface_draws_real_game_menus_at_native_output_sizes() {
    use crate::assets::palette::Palette;
    use crate::game::{
        inventory::Inventory,
        map::MapGrid,
        settings::UserSettings,
        world::World,
        world_graph::{ASHEN_COLOSSEUM, WorldGraph, WorldState},
    };
    use crate::scenes::{
        backpack::BackpackScene,
        blacksmith::BlacksmithScene,
        class_select::ClassSelectScene,
        dialogue::DialogueScene,
        lobby::LobbyScene,
        map::{MapScene, WorldChart},
        witch_shop::WitchShopScene,
    };

    let Some((device, queue)) = gpu_device() else {
        return;
    };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut gpu = GpuPipeline::new(&device, &queue, format);
    let bank = SpriteBank::build();
    let settings = UserSettings {
        accessibility: crate::game::settings::AccessibilitySettings {
            reduced_motion: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut title = TitleScene::new();
    let press = |key| {
        let mut input = InputState::new();
        input.press_key_for_test(key);
        input
    };
    title.update(0.0, &press(VirtualKey::Enter), &bank);
    let mut settings_scene =
        SceneManager::with_settings(Box::new(TitleScene::new()), settings.clone());
    for key in [
        VirtualKey::Enter,
        VirtualKey::Down,
        VirtualKey::Down,
        VirtualKey::Enter,
    ] {
        settings_scene.update(1.0 / 60.0, &press(key), &bank);
    }
    let mut lobby = LobbyScene::new(World::build(280, 190));
    lobby.player.set_class(Some(ClassKind::Knight));
    let mut inventory = Inventory::new();
    inventory.add_debug_items();
    let mut map = MapGrid::new(280, 190);
    map.reveal(140.0, 95.0, 73.0);
    let graph = WorldGraph::default();
    let mut state = WorldState::default();
    for region in graph.regions.iter().filter(|region| region.is_playable) {
        state.discover(&region.id);
    }
    state.unlock(crate::game::narrative::GREATWOOD_SLAIN);
    let chart = WorldChart::new(&graph, &state, Default::default(), ASHEN_COLOSSEUM);
    let make_map = |chart| {
        MapScene::new(
            "ASHEN COLOSSEUM".into(),
            map.clone(),
            (140.0, 95.0),
            0.0,
            (145.0, 110.0),
            (140.0, 14.0),
            vec![("F", (155.0, 120.0), Palette::BONFIRE_ORANGE)],
            (280.0, 190.0),
        )
        .with_world_chart(chart)
    };
    let mut world_map = make_map(WorldChart::new(
        &graph,
        &state,
        Default::default(),
        ASHEN_COLOSSEUM,
    ));
    world_map.update(0.0, &press(VirtualKey::Tab), &bank);
    let mut scenes: Vec<(&str, Box<dyn Scene>)> = vec![
        ("title", Box::new(title)),
        ("classes", Box::new(ClassSelectScene::new())),
        (
            "backpack",
            Box::new(BackpackScene::with_class(
                inventory,
                Some(ClassKind::Knight),
            )),
        ),
        ("witch", Box::new(WitchShopScene::with_souls(480))),
        (
            "forge",
            Box::new(BlacksmithScene::with_loadout(
                Some(ClassKind::Knight),
                Default::default(),
                480,
            )),
        ),
        ("dialogue", Box::new(DialogueScene::new())),
        ("map", Box::new(make_map(chart))),
        ("world-routes", Box::new(world_map)),
    ];
    let capture_dir =
        std::env::var_os("ATROCITUS_ASCENSION_UI_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut fb = Framebuffer::new(160, 100);
    let mut ui = UiCanvas::new(160, 50);
    let quality = QualityPreset::High;
    for (width, height) in [(1280, 720), (1920, 1080), (2560, 1440), (1920, 800)] {
        let target = new_target(&device, width, height, format);
        let view = target.create_view(&Default::default());
        let viewport = ViewportRect::fit(width, height, 160.0, 100.0, false);
        for (name, scene) in &mut scenes {
            if width != 1280 && *name != "title" {
                continue;
            }
            fb.clear(crate::engine::color::Color::BLACK);
            ui.clear();
            lobby.on_resize(160, 100);
            if *name != "title" && *name != "classes" {
                lobby.render(&mut fb, &mut ui, &bank);
            }
            scene.on_resize(160, 100);
            scene.set_user_settings(&settings);
            scene.update(0.8, &InputState::new(), &bank);
            scene.render(&mut fb, &mut ui, &bank);
            gpu.render(
                &device,
                &queue,
                &view,
                width,
                height,
                viewport,
                &fb,
                &ui,
                quality.post_process_config(),
                0.0,
                0.0,
                0.0,
            );
            let pixels = capture(&device, &queue, &target, width, height);
            assert!(
                pixels
                    .chunks_exact(4)
                    .filter(|p| p[0] > 130 && p[1] > 110)
                    .count()
                    > 50,
                "{name} {width}x{height}"
            );
            if let Some(dir) = &capture_dir {
                let suffix = if width == 1280 {
                    String::new()
                } else {
                    format!("-{width}x{height}")
                };
                image::save_buffer(
                    dir.join(format!("{name}{suffix}.png")),
                    &pixels,
                    width,
                    height,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                if width == 1280 {
                    let mut ansi = Vec::new();
                    DiffRenderer::new(160, 50)
                        .encode_to(&fb, &ui, &mut ansi)
                        .unwrap();
                    std::fs::write(dir.join(format!("{name}.ansi")), ansi).unwrap();
                }
            }
        }
        if width == 1280 {
            fb.clear(crate::engine::color::Color::BLACK);
            ui.clear();
            settings_scene.on_resize(160, 100);
            settings_scene.render(&mut fb, &mut ui, &bank);
            gpu.render(
                &device,
                &queue,
                &view,
                width,
                height,
                viewport,
                &fb,
                &ui,
                quality.post_process_config(),
                0.0,
                0.0,
                0.0,
            );
            if let Some(dir) = &capture_dir {
                let pixels = capture(&device, &queue, &target, width, height);
                image::save_buffer(
                    dir.join("settings.png"),
                    &pixels,
                    width,
                    height,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
        }
    }
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    assert!(pollster::block_on(scope.pop()).is_none());
}

#[test]
fn combat_effects_render_from_live_encounter_states_in_both_editions() {
    use crate::game::settings::{AccessibilitySettings, UserSettings};
    use crate::scenes::forest::CombatFixture;

    let Some((device, queue)) = gpu_device() else {
        return;
    };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let captures =
        std::env::var_os("ATROCITUS_ASCENSION_COMBAT_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &captures {
        std::fs::create_dir_all(dir).unwrap();
    }
    let bank = SpriteBank::build();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let target = new_target(&device, 1280, 800, format);
    let surface = target.create_view(&Default::default());
    let viewport = ViewportRect::fit(1280, 800, 160.0, 100.0, false);
    let mut presenter = GpuPipeline::new(&device, &queue, format);
    let mut native = NativeGpu::new(&device, &queue);
    let mut fb = Framebuffer::new(160, 100);
    let mut ui = UiCanvas::new(160, 50);
    let settings = UserSettings {
        accessibility: AccessibilitySettings {
            reduced_motion: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut total_combat_motes = 0;
    for (name, frame, particles) in [
        ("entrance", CombatFixture::Entrance, false),
        ("rising-roots", CombatFixture::RootWarning, false),
        ("root-impact", CombatFixture::RootImpact, true),
        ("blighted-spores", CombatFixture::PodImpact, true),
        ("sweeping-bough", CombatFixture::Sweep, true),
        ("root-tremor", CombatFixture::Stomp, true),
        ("exposed-heart", CombatFixture::Exposed, false),
        ("perfect-deflect", CombatFixture::Deflect, true),
        ("dissolution", CombatFixture::Dissolving, true),
    ] {
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        scene.frame_combat_fixture(frame);
        let count = Rc::new(Cell::new(0));
        let scene = SceneManager::with_settings(
            Box::new(TracedForest {
                scene,
                raster_calls: Rc::clone(&count),
            }),
            settings.clone(),
        );
        ui.clear();
        let world = native
            .extract(&queue, &scene, &bank, &mut ui, &InputState::new(), 0.0)
            .unwrap()
            .expect(name);
        for quality in [QualityPreset::Low, QualityPreset::High] {
            presenter
                .render_native(
                    &device,
                    &queue,
                    &surface,
                    (1280, 800),
                    viewport,
                    &world,
                    &mut native,
                    &ui,
                    quality.post_process_config(),
                    0.0,
                    0.0,
                    quality,
                )
                .unwrap();
            assert_eq!((count.get(), presenter.scene_upload_bytes), (0, 0));
            if quality == QualityPreset::Low {
                assert!(native.stats.combat_motes <= 24, "{name}");
            } else if particles {
                assert!(native.stats.combat_motes > 0, "{name}");
                total_combat_motes += native.stats.combat_motes;
            }
        }
        println!(
            "{name}: {} combat motes, {} draws",
            native.stats.combat_motes, native.stats.draw_calls
        );
        if let Some(dir) = &captures {
            image::save_buffer(
                dir.join(format!("{name}-native.png")),
                &capture(&device, &queue, &target, 1280, 800),
                1280,
                800,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        ui.clear();
        fb.clear(crate::engine::Color::BLACK);
        scene.render(&mut fb, &mut ui, &bank);
        assert!(
            fb.pixels.iter().any(|p| p.r.max(p.g).max(p.b) > 105),
            "{name}"
        );
        if let Some(dir) = &captures {
            let mut ansi = Vec::new();
            DiffRenderer::new(160, 50)
                .encode_to(&fb, &ui, &mut ansi)
                .unwrap();
            std::fs::write(dir.join(format!("{name}-terminal.ansi")), ansi).unwrap();
        }
    }
    assert!(total_combat_motes > 24);
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    assert!(pollster::block_on(scope.pop()).is_none());
}

#[test]
fn every_existing_region_submits_native_scenery_and_renders_in_terminal() {
    use crate::engine::world_scene::Atmosphere;
    use crate::game::world::World;
    use crate::scenes::lobby::LobbyScene;

    let Some((device, queue)) = gpu_device() else {
        return;
    };
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let bank = SpriteBank::build();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut presenter = GpuPipeline::new(&device, &queue, format);
    let mut native = NativeGpu::new(&device, &queue);
    let target = new_target(&device, 1280, 800, format);
    let target_view = target.create_view(&Default::default());
    let viewport = ViewportRect::fit(1280, 800, 160.0, 100.0, false);
    let quality = QualityPreset::High;
    let capture_dir =
        std::env::var_os("ATROCITUS_ASCENSION_REGION_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).unwrap();
    }

    let mut lobby = LobbyScene::new(World::build(280, 190));
    lobby.player.set_class(Some(ClassKind::Knight));
    let mut fixtures: Vec<(&str, Atmosphere, Box<dyn Scene>)> =
        vec![("ashen-colosseum", Atmosphere::Colosseum, Box::new(lobby))];
    for (name, part, atm, focus) in [
        (
            "desecrated-chapel",
            ForestPartId::Chapel,
            Atmosphere::Chapel,
            [220.0, 95.0],
        ),
        (
            "autumnal-woods",
            ForestPartId::AutumnWoods,
            Atmosphere::Autumn,
            [119.0, 151.0],
        ),
        (
            "gloomwood-deep",
            ForestPartId::DeepForest,
            Atmosphere::Gloomwood,
            [144.0, 229.0],
        ),
        (
            "dread-keep",
            ForestPartId::CastleKeep,
            Atmosphere::Keep,
            [240.0, 218.0],
        ),
    ] {
        let mut scene = ForestScene::new(Some(ClassKind::Knight), part, 0);
        scene.on_resize(160, 100);
        scene.frame_scenery_fixture(focus[0], focus[1]);
        fixtures.push((name, atm, Box::new(scene)));
    }
    for (name, profile, fixture) in fixtures {
        let mut scene = SceneManager::new(fixture);
        scene.on_resize(160, 100);
        let mut ui = UiCanvas::new(160, 50);
        let mut input = InputState::new();
        input.inject_mouse_move(93.0, 51.0);
        for _ in 0..24 {
            scene.update(crate::engine::timing::FIXED_DT_SECS, &input, &bank);
        }
        for frame in 0..2 {
            ui.clear();
            let world = native
                .extract(&queue, &scene, &bank, &mut ui, &input, 0.4)
                .unwrap()
                .expect(name);
            assert!(world.atmosphere == profile, "{name} profile");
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
                    quality.post_process_config(),
                    0.,
                    0.,
                    quality,
                )
                .unwrap();
            assert_eq!(presenter.scene_upload_bytes, 0);
            assert!(
                native.stats.sprites > 1 && native.stats.mesh_triangles >= 6,
                "{name} scenery"
            );
            if frame == 1 {
                assert_eq!(
                    (
                        native.stats.atlas_bytes,
                        native.stats.terrain_bytes,
                        native.stats.mesh_bytes
                    ),
                    (0, 0, 0)
                );
            }
        }
        println!("Native scenery {name}: {:?}", native.stats);
        if let Some(dir) = &capture_dir {
            let pixels = capture(&device, &queue, &target, 1280, 800);
            image::save_buffer(
                dir.join(format!("{name}-native.png")),
                &pixels,
                1280,
                800,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        ui.clear();
        let mut fb = Framebuffer::new(160, 100);
        scene.render(&mut fb, &mut ui, &bank);
        assert!(
            fb.pixels.iter().any(|p| p.r.max(p.g).max(p.b) > 80),
            "{name} terminal contrast"
        );
        if let Some(dir) = &capture_dir {
            let mut ansi = Vec::new();
            DiffRenderer::new(160, 50)
                .encode_to(&fb, &ui, &mut ansi)
                .unwrap();
            std::fs::write(dir.join(format!("{name}-terminal.ansi")), ansi).unwrap();
        }
    }
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    assert!(pollster::block_on(validation.pop()).is_none());
}

#[test]
fn authored_mantles_render_and_stay_resident() {
    use crate::assets::mantles::CLASSES;
    use crate::scenes::class_select::ClassSelectScene;

    let Some((device, queue)) = gpu_device() else {
        return;
    };
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let bank = SpriteBank::build();
    let mut native = NativeGpu::new(&device, &queue);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut pipeline = GpuPipeline::new(&device, &queue, format);
    let target = new_target(&device, 1280, 800, format);
    let color = target.create_view(&Default::default());
    let viewport = ViewportRect::fit(1280, 800, 160., 100., false);
    let fx = QualityPreset::High.post_process_config();
    let mut ui = UiCanvas::new(160, 50);
    let mut input = InputState::new();
    input.inject_mouse_move(102., 54.);
    let capture_dir =
        std::env::var_os("ATROCITUS_ASCENSION_MANTLE_CAPTURE_DIR").map(std::path::PathBuf::from);
    let save = |name: &str| {
        if let Some(dir) = &capture_dir {
            std::fs::create_dir_all(dir).unwrap();
            let pixels = capture(&device, &queue, &target, 1280, 800);
            image::save_buffer(dir.join(name), &pixels, 1280, 800, image::ColorType::Rgba8)
                .unwrap();
        }
    };
    for class in CLASSES {
        let mut scene = SceneManager::new(Box::new(ForestScene::new(
            Some(class),
            ForestPartId::Chapel,
            0,
        )));
        scene.on_resize(160, 100);
        for _ in 0..45 {
            scene.update(crate::engine::timing::FIXED_DT_SECS, &input, &bank);
        }
        for pass in 0..2 {
            ui.clear();
            let world = native
                .extract(&queue, &scene, &bank, &mut ui, &input, 1.0)
                .unwrap()
                .expect("native Chapel world");
            if pass == 0 {
                assert!(native.stats.atlas_bytes >= 48 * 64 * 9, "new source plate");
            } else {
                assert_eq!(
                    native.stats.atlas_bytes, 0,
                    "stable authored sprite residency"
                );
            }
            pipeline
                .render_native(
                    &device,
                    &queue,
                    &color,
                    (1280, 800),
                    viewport,
                    &world,
                    &mut native,
                    &ui,
                    fx,
                    0.,
                    0.,
                    QualityPreset::High,
                )
                .unwrap();
            assert!(native.stats.sprites > 0);
            assert_eq!(pipeline.scene_upload_bytes, 0);
        }
        save(&format!("chapel-{}-native.png", class.id()));
    }
    if capture_dir.is_some() {
        let mut fb = Framebuffer::new(160, 100);
        ui.clear();
        ClassSelectScene::new().render(&mut fb, &mut ui, &bank);
        pipeline.render(
            &device, &queue, &color, 1280, 800, viewport, &fb, &ui, fx, 0., 0., 0.,
        );
        save("class-selection.png");
    }
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    assert!(pollster::block_on(validation.pop()).is_none());
}

#[test]
fn native_chapel_draws_without_software_raster_and_keeps_resident_assets() {
    let Some((device, queue)) = gpu_device() else {
        return;
    };
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let bank = SpriteBank::build();
    let mut input = InputState::new();
    input.inject_mouse_move(107.0, 54.0);
    let count = Rc::new(Cell::new(0));
    let mut chapel = SceneManager::new(Box::new(TracedForest {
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
                QualityPreset::High,
            )
            .unwrap();
        assert_eq!(count.get(), 0, "native rendered through Scene::render");
        assert_eq!(presenter.scene_upload_bytes, 0);
        let stats = native.stats;
        assert!(stats.sprites > 0 && stats.draw_calls >= 2 && stats.instance_bytes > 0);
        assert!(stats.mesh_pieces > 0 && stats.mesh_triangles >= 24);
        assert!(stats.shadow_draws > 0 && stats.lights > 0);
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
            assert_eq!(stats.local_shadow_rows, 0);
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
            "GPU shadow p50/p95/p99 ms: {:?}",
            percentile_summary(gpu_times.iter().map(|t| t.shadow_ms).collect())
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
            QualityPreset::Low,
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
                QualityPreset::High,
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
        for quality in [QualityPreset::High, QualityPreset::Low] {
            let mut world_times = Vec::new();
            let mut shadow_times = Vec::new();
            for sample in 0..72 {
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
                        quality.post_process_config(),
                        0.,
                        0.,
                        quality,
                    )
                    .unwrap();
                if sample >= 12 && sample % 4 == 0 {
                    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                    if let Some(times) = presenter.pass_times() {
                        world_times.push(times.world_ms);
                        shadow_times.push(times.shadow_ms);
                    }
                }
            }
            if !world_times.is_empty() {
                println!(
                    "Chapel nave {} GPU world {:?}, shadow {:?} ms (p50/p95/p99)",
                    quality.as_str(),
                    percentile_summary(world_times),
                    percentile_summary(shadow_times),
                );
            }
        }
        let low = capture(&device, &queue, &target, 1280, 800);
        image::save_buffer(
            dir.join("chapel-nave-low.png"),
            &low,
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
    verify_keep_transition(&device, &queue, &bank, capture_dir.as_deref());
    assert!(pollster::block_on(validation.pop()).is_none());
}

fn verify_keep_transition(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bank: &SpriteBank,
    capture_dir: Option<&std::path::Path>,
) {
    let center = crate::game::world::ForestAreaConfig::load()
        .get_part(ForestPartId::CastleKeep)
        .unwrap()
        .stage_center
        .unwrap();
    let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
    scene.switch_to_part(ForestPartId::CastleKeep, (center.0, center.1 + 68.0));
    let count = Rc::new(Cell::new(0));
    let mut keep = SceneManager::new(Box::new(TracedForest {
        scene,
        raster_calls: Rc::clone(&count),
    }));
    keep.on_resize(160, 100);
    let mut native = NativeGpu::new(device, queue);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut pipeline = GpuPipeline::new(device, queue, format);
    let target = new_target(device, 1280, 800, format);
    let color = target.create_view(&Default::default());
    let viewport = ViewportRect::fit(1280, 800, 160., 100., false);
    let mut ui = UiCanvas::new(160, 50);
    let mut input = InputState::new();
    input.inject_mouse_move(110.0, 60.0);
    input.inject_key_press(&[VirtualKey::W], Instant::now(), false);
    let mut capture_stage = 0;
    let mut engaged_at = None;
    let fx = QualityPreset::High.post_process_config();
    for tick in 0..159 {
        if tick > 0 {
            keep.update(crate::engine::timing::FIXED_DT_SECS, &input, bank);
            input.consume_edges();
        }
        ui.clear();
        let world = native
            .extract(queue, &keep, bank, &mut ui, &input, 12.0)
            .unwrap()
            .expect("native Keep stays active across the encounter camera timeline");
        let view = world
            .arena
            .expect("Keep uses the shared encounter projection");
        if view.blend > 0.01 && engaged_at.is_none() {
            engaged_at = Some(tick);
            input.inject_key_release(&[VirtualKey::W]);
        }
        let frame = match capture_stage {
            0 => Some("keep-exploration"),
            1 if view.blend > 0.43 && view.blend < 0.8 => Some("greatwood-transition"),
            2 if view.blend == 1.0 => Some("greatwood-perspective"),
            3 if engaged_at.is_some_and(|engaged| tick - engaged > 105) => {
                Some("greatwood-telegraph")
            }
            _ => None,
        };
        let Some(name) = frame else { continue };
        let (sx, sy, _) = view.project(center.0, center.1);
        let picked = view.ground(sx, sy).unwrap();
        assert!((picked.0 - center.0).hypot(picked.1 - center.1) < 0.003);
        pipeline
            .render_native(
                device,
                queue,
                &color,
                (1280, 800),
                viewport,
                &world,
                &mut native,
                &ui,
                fx,
                0.0,
                0.0,
                QualityPreset::High,
            )
            .unwrap();
        assert_eq!((count.get(), pipeline.scene_upload_bytes), (0, 0));
        assert!(native.stats.sprites > 5 && native.stats.mesh_triangles > 0);
        if capture_stage > 0 {
            assert_eq!(
                (native.stats.mesh_bytes, native.stats.terrain_bytes),
                (0, 0)
            );
        }
        let pixels = capture(device, queue, &target, 1280, 800);
        assert!(pixels.chunks_exact(4).any(|p| p[0] > 140 && p[1] > 100));
        if let Some(dir) = capture_dir {
            println!("{name} tilt {:.3}: {:?}", view.blend, native.stats);
            image::save_buffer(
                dir.join(format!("{name}-native.png")),
                &pixels,
                1280,
                800,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        if let Some(dir) = capture_dir {
            let mut fb = Framebuffer::new(160, 100);
            ui.clear();
            keep.render(&mut fb, &mut ui, bank);
            pipeline.render(
                device, queue, &color, 1280, 800, viewport, &fb, &ui, fx, 0.0, 0.0, 0.0,
            );
            let pixels = capture(device, queue, &target, 1280, 800);
            image::save_buffer(
                dir.join(format!("{name}-legacy.png")),
                &pixels,
                1280,
                800,
                image::ColorType::Rgba8,
            )
            .unwrap();
            count.set(0);
        }
        capture_stage += 1;
    }
    assert_eq!(
        capture_stage, 4,
        "fixture should reach encounter telegraph in perspective"
    );
}

pub(crate) fn capture_victory_fixture(
    scene: ForestScene,
    bank: &SpriteBank,
    dir: &std::path::Path,
) {
    let (device, queue) = gpu_device().expect("victory capture requires a GPU adapter");
    let mut scene = SceneManager::new(Box::new(scene));
    scene.on_resize(160, 100);
    let mut native = NativeGpu::new(&device, &queue);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut pipeline = GpuPipeline::new(&device, &queue, format);
    let mut ui = UiCanvas::new(160, 50);
    let target = new_target(&device, 1280, 800, format);
    let color = target.create_view(&Default::default());
    let input = InputState::new();
    let viewport = ViewportRect::fit(1280, 800, 160., 100., false);
    let fx = QualityPreset::High.post_process_config();
    std::fs::create_dir_all(dir).unwrap();
    let mut last = 0;
    for (tick, name) in [
        (18, "greatwood-victory"),
        (88, "greatwood-return"),
        (135, "greatwood-settled"),
    ] {
        for _ in last..tick {
            scene.update(crate::engine::timing::FIXED_DT_SECS, &input, bank);
        }
        last = tick;
        ui.clear();
        let world = native
            .extract(&queue, &scene, bank, &mut ui, &input, 12.0)
            .unwrap()
            .unwrap();
        let view = world.arena.expect("victory remains in the native Keep");
        match tick {
            18 => assert_eq!(view.blend, 1.0),
            88 => assert!((0.1..0.9).contains(&view.blend)),
            _ => assert_eq!(view.blend, 0.0),
        }
        pipeline
            .render_native(
                &device,
                &queue,
                &color,
                (1280, 800),
                viewport,
                &world,
                &mut native,
                &ui,
                fx,
                0.0,
                0.0,
                QualityPreset::High,
            )
            .unwrap();
        let pixels = capture(&device, &queue, &target, 1280, 800);
        image::save_buffer(
            dir.join(format!("{name}-native.png")),
            &pixels,
            1280,
            800,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}

#[derive(Clone)]
struct OcclusionFixture {
    mesh: Rc<crate::engine::world_mesh::WorldMesh>,
    sprite: crate::assets::sprites::Sprite,
    ground: Vec<crate::engine::Color>,
    player_anchor: [f32; 2],
    arena: Option<crate::game::camera::encounter::View>,
    atmosphere: crate::engine::world_scene::Atmosphere,
    point_light: Option<crate::engine::lighting::PointLight>,
    liquid: bool,
    time: f32,
    generation: u64,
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
        list.arena = self.arena;
        if let Some(light) = self.point_light {
            list.draws.lights.push(light);
        }
        if self.liquid {
            list.ground();
            list.liquid(
                110,
                52,
                16,
                10,
                crate::engine::Color::rgba(42, 126, 133, 190),
            );
        }
        if self.arena.is_some() {
            list.camera_facing([80.0, 60.0]);
            list.sprite(&self.sprite, -10, -25, false, 255);
        } else {
            list.billboard(60.0);
            list.sprite(&self.sprite, 70, 35, false, 255);
        }
        Some(WorldView {
            camera: list.camera,
            arena: self.arena,
            mesh: &self.mesh,
            player_anchor: self.player_anchor,
            ground: Ground {
                generation: self.generation - u64::from(self.arena.is_some()),
                size: [160, 100],
                pixels: &self.ground,
            },
            ambient: crate::engine::Color::WHITE,
            atmosphere: self.atmosphere,
            time: self.time,
            fade: 0.0,
            corruption: 0.0,
            flash: 0.0,
            damage_flash: 0.0,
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
        arena: None,
        atmosphere: Default::default(),
        point_light: None,
        liquid: false,
        time: 11.0,
        generation: u64::MAX,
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
                QualityPreset::Low,
            )
            .unwrap();
        capture(device, queue, &target, 256, 160)
    };
    let faded_fixture = OcclusionFixture {
        player_anchor: [80., 60.],
        ..fixture.clone()
    };
    let opaque = draw(fixture.clone(), &mut renderer, &mut presenter);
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
    let floor = Rc::new(WorldMesh::chunked_floor(160, 100));
    for (blend, yaw) in [
        (0., 0.),
        (0.25, -0.8),
        (0.5, 0.75),
        (0.85, -1.6),
        (1.0, 0.4),
    ] {
        let view = crate::game::camera::encounter::View {
            x: 80.,
            y: 62.,
            w: 160.,
            h: 100.,
            blend,
            yaw,
            lens: 0.93,
            frame_offset: 0.0,
            samples: 1.,
        };
        let (x, y, scale) = view.project(80., 60.);
        let middle = offset(x.round() as usize, (y - 14.0 * scale).round() as usize);
        let pixels = draw(
            OcclusionFixture {
                mesh: Rc::clone(&floor),
                arena: Some(view),
                ..fixture.clone()
            },
            &mut renderer,
            &mut presenter,
        );
        assert!(
            pixels[middle] > 180 && pixels[middle + 1] < 30,
            "billboard or floor depth diverged from the shared view at blend {blend}, yaw {yaw}"
        );
    }
}

#[test]
fn native_lighting_casts_shadows_and_scales_effects_with_quality() {
    use crate::engine::Color;
    use crate::engine::lighting::PointLight;
    use crate::engine::world_mesh::{Material, WorldMesh};
    use crate::engine::world_scene::Atmosphere;

    let Some((device, queue)) = gpu_device() else {
        return;
    };
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let bank = SpriteBank::build();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = new_target(&device, 320, 200, format);
    let color = target.create_view(&Default::default());
    let viewport = ViewportRect::fit(320, 200, 160., 100., false);
    let mut renderer = NativeGpu::new(&device, &queue);
    let mut presenter = GpuPipeline::new(&device, &queue, format);
    let mut render = |fixture: &OcclusionFixture, quality: QualityPreset| {
        let scene = SceneManager::new(Box::new(fixture.clone()));
        let mut ui = UiCanvas::new(160, 50);
        let world = renderer
            .extract(
                &queue,
                &scene,
                &bank,
                &mut ui,
                &InputState::new(),
                fixture.time,
            )
            .unwrap()
            .unwrap();
        presenter
            .render_native(
                &device,
                &queue,
                &color,
                (320, 200),
                viewport,
                &world,
                &mut renderer,
                &ui,
                quality.post_process_config(),
                0.,
                0.,
                quality,
            )
            .unwrap();
        assert_eq!(presenter.scene_upload_bytes, 0);
        (capture(&device, &queue, &target, 320, 200), renderer.stats)
    };
    let floor = WorldMesh::chunked_floor(160, 100);
    let mut wall = WorldMesh::chunked_floor(160, 100);
    wall.piece(true, |mesh| {
        mesh.prism(
            [43.0, 0.0, 35.0],
            [56.0, 24.0, 41.0],
            Material::Limestone,
            Color::WHITE,
        );
    });
    let unobstructed = OcclusionFixture {
        mesh: Rc::new(floor),
        sprite: crate::assets::sprites::Sprite::new(1, 1),
        ground: vec![Color::rgb(123, 123, 123); 160 * 100],
        player_anchor: [5.0, 5.0],
        arena: None,
        atmosphere: Atmosphere::Chapel,
        point_light: None,
        liquid: false,
        time: 10.0,
        generation: 701,
    };
    let obstructed = OcclusionFixture {
        mesh: Rc::new(wall),
        generation: 702,
        ..unobstructed.clone()
    };
    let (open, _) = render(&unobstructed, QualityPreset::High);
    let (shadowed, stats) = render(&obstructed, QualityPreset::High);
    let pixel = |x: usize, y: usize| (y * 2 * 320 + x * 2) * 4;
    let contrast = |open: &[u8], blocked: &[u8], x: usize, y: usize| {
        let i = pixel(x, y);
        i32::from(open[i]) - i32::from(blocked[i])
    };
    assert!(
        (57..65).any(|x| (43..48).any(|y| contrast(&open, &shadowed, x, y) > 15)),
        "the directional mesh shadow must darken visible ground behind the wall"
    );
    assert_eq!(stats.shadow_size, 768);
    assert!(stats.shadow_draws > 0 && stats.motes > 0);
    let (_, low) = render(&obstructed, QualityPreset::Low);
    assert_eq!((low.shadow_size, low.shadow_draws, low.motes), (0, 0, 0));
    assert_eq!((low.terrain_bytes, low.mesh_bytes), (0, 0));

    let light = Some(PointLight {
        x: 32.0,
        y: 38.0,
        radius: 85.0,
        intensity: 2.1,
        color: Color::rgb(255, 159, 67),
        flicker_amount: 0.04,
    });
    let local_open = OcclusionFixture {
        atmosphere: Atmosphere::Neutral,
        point_light: light,
        ..unobstructed
    };
    let local_wall = OcclusionFixture {
        atmosphere: Atmosphere::Neutral,
        point_light: light,
        ..obstructed
    };
    let (open, _) = render(&local_open, QualityPreset::High);
    let (blocked, local) = render(&local_wall, QualityPreset::High);
    assert!(
        contrast(&open, &blocked, 65, 38) > 9,
        "the wall must attenuate the nearby point light"
    );
    assert_eq!(local.local_shadow_rows, 1);
    let (_, steady) = render(&local_wall, QualityPreset::High);
    assert_eq!(steady.local_shadow_rows, 0);

    let mut pond = OcclusionFixture {
        atmosphere: Atmosphere::Chapel,
        liquid: true,
        ..local_wall
    };
    let (early, _) = render(&pond, QualityPreset::High);
    pond.time += 2.0;
    let (late, _) = render(&pond, QualityPreset::High);
    assert!(
        (102..118).any(|x| (46..58).any(|y| {
            let i = pixel(x, y);
            early[i..i + 3] != late[i..i + 3]
        })),
        "ripples should change reflective liquid highlights"
    );
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    assert!(pollster::block_on(validation.pop()).is_none());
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
