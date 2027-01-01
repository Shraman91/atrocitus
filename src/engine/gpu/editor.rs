//! Save-free world and asset presentation for the standalone editor.

use super::device::GpuContext;
use super::native::NativeGpu;
use super::pipeline::GpuPipeline;
use super::viewport::ViewportRect;
use crate::assets::SpriteBank;
use crate::engine::render_backend::QualityPreset;
use crate::engine::world_ink::WorldInk;
use crate::engine::world_mesh::WorldMesh;
use crate::engine::world_scene::{
    Atmosphere, Ground, WorldList, WorldView, next_ground_generation,
};
use crate::engine::{Color, Framebuffer};
use crate::game::camera::encounter::View;
use crate::game::combat::CombatData;
use crate::game::enemy::Enemy;
use crate::game::world::authoring::AreaRect;
use crate::game::world::{ForestPartConfig, ForestPartId, PropType, World};
use crate::ui::UiCanvas;
pub use image::RgbaImage as PreviewImage;
use std::sync::{Arc, Mutex};
use winit::window::Window;

pub struct RoomPreview {
    world: World,
    mesh: WorldMesh,
    generation: u64,
    enemies: Vec<Enemy>,
}

#[derive(Clone, Copy, Default)]
pub struct Guides {
    pub collision: bool,
    pub lights: bool,
    pub brush: Option<AreaRect>,
    pub selection: Option<(f32, f32)>,
}

impl RoomPreview {
    pub fn new(part: &ForestPartConfig) -> Result<Self, String> {
        if !(32..=2048).contains(&part.width) || !(32..=2048).contains(&part.height) {
            return Err("Preview requires room dimensions between 32 and 2048 pixels".into());
        }
        let world = World::build_forest_part(part);
        let mesh = crate::scenes::forest::build_native_mesh(part, &world);
        let combat = CombatData::default();
        let enemies = part
            .enemy_spawns
            .iter()
            .enumerate()
            .map(|(id, enemy)| Enemy::new(id, enemy.kind, enemy.x, enemy.y, &combat))
            .collect();
        Ok(Self {
            world,
            mesh,
            enemies,
            generation: next_ground_generation(),
        })
    }

    fn extract<'a>(&'a self, frame: &ScenePreview<'_>, list: &mut WorldList<'_>) -> WorldView<'a> {
        let ScenePreview {
            part,
            bank,
            view,
            time,
            guides,
            ..
        } = *frame;
        let camera = [0.0, 0.0, view.w, view.h];
        list.camera = camera;
        list.arena = Some(view);
        list.draws
            .lights
            .extend_from_slice(&self.world.torch_lights);
        // The preview uses a fixed fill near the authoring camera, as exploration does near the player.
        list.draws.lights.push(crate::engine::lighting::PointLight {
            x: view.x,
            y: view.y - 8.0,
            radius: 100.0,
            intensity: 0.42,
            color: Color::rgb(200, 217, 240),
            flicker_amount: 0.0,
        });
        if let Some(fire) = &part.bonfire {
            list.draws
                .lights
                .push(crate::game::bonfire::Bonfire::new(fire.x, fire.y).get_light());
            list.camera_facing([fire.x, fire.y]);
            list.glow_sprite(
                &bank.bonfire_anim[(time * 7.0) as usize % bank.bonfire_anim.len()],
                -9,
                -18,
                255,
            );
        }

        for prop in self
            .world
            .props
            .iter()
            .filter(|p| !crate::scenes::forest::prop_has_native_mesh(part.id, p.sprite_index))
        {
            let sprite = self
                .world
                .get_prop_sprite(bank, prop, (time * 2.0) as usize);
            if matches!(
                prop.sprite_index,
                PropType::BonePile | PropType::RottingCorpse
            ) {
                list.ground();
                list.sprite(sprite, prop.x, prop.y, false, 255);
            } else {
                list.camera_facing([prop.x as f32, prop.base_y as f32]);
                if matches!(
                    prop.sprite_index,
                    PropType::GlowingMushrooms | PropType::WallTorch | PropType::CastleBrazier
                ) {
                    list.glow_sprite(sprite, 0, prop.y - prop.base_y, 255);
                } else {
                    list.sprite(sprite, 0, prop.y - prop.base_y, false, 255);
                }
            }
        }
        for (x, y) in part.colosseum_gate.into_iter().chain(
            [&part.fog_wall, &part.return_fog_wall]
                .into_iter()
                .flatten()
                .map(|gate| (gate.x, gate.y)),
        ) {
            list.camera_facing([x, y]);
            list.gate_mist([-19, -35, 38, 36]);
            list.sprite(&bank.fog_wall_gate, -19, -35, false, 255);
        }
        for enemy in &self.enemies {
            enemy.extract_arena_world(list, bank);
        }

        list.ground();
        let [gold, coral, teal] = [
            Color::rgb(230, 190, 107),
            Color::rgba(239, 100, 100, 210),
            Color::rgba(100, 222, 208, 185),
        ];
        for item in &part.ground_items {
            list.draw_circle(item.x.round() as i32, item.y.round() as i32, 3, gold, true);
        }
        let (x, y) = part.player_spawn;
        list.draw_circle(x.round() as i32, y.round() as i32, 6, gold, false);
        if let Some((x, y)) = part.stage_center {
            list.draw_circle(
                x.round() as i32,
                y.round() as i32,
                part.stage_radius.unwrap_or(92.0) as i32,
                gold,
                false,
            );
        }
        if guides.collision {
            for col in &self.world.colliders {
                list.draw_rect(
                    col.x as i32,
                    col.y as i32,
                    col.w.ceil() as i32,
                    col.h.ceil() as i32,
                    coral,
                    false,
                );
            }
        }
        if guides.lights {
            for light in &self.world.torch_lights {
                list.draw_circle(
                    light.x.round() as i32,
                    light.y.round() as i32,
                    light.radius.round() as i32,
                    teal,
                    false,
                );
            }
        }
        if let Some(rect) = guides.brush {
            list.draw_rect(
                rect.x as i32,
                rect.y as i32,
                rect.width as i32,
                rect.depth as i32,
                gold,
                false,
            );
        }
        if let Some((x, y)) = guides.selection {
            list.draw_circle(x.round() as i32, y.round() as i32, 9, Color::WHITE, false);
        }

        let (r, g, b) = part.ambient_color;
        WorldView {
            ground: Ground {
                generation: self.generation,
                size: [self.world.width as u32, self.world.height as u32],
                pixels: &self.world.ground_pixels,
            },
            mesh: &self.mesh,
            player_anchor: [-4096.0; 2],
            camera,
            arena: Some(view),
            ambient: Color::rgb(r, g, b),
            atmosphere: match part.id {
                ForestPartId::Chapel => Atmosphere::Chapel,
                ForestPartId::AutumnWoods => Atmosphere::Autumn,
                ForestPartId::DeepForest => Atmosphere::Gloomwood,
                ForestPartId::CastleKeep => Atmosphere::Keep,
            },
            fog: part.details.fog,
            time,
            fade: 0.0,
            corruption: 0.0,
            flash: 0.0,
            damage_flash: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ScenePreview<'a> {
    pub room: &'a RoomPreview,
    pub part: &'a ForestPartConfig,
    pub bank: &'a SpriteBank,
    pub view: View,
    pub time: f32,
    pub guides: Guides,
}

#[derive(Clone, Copy)]
pub enum PreviewFrame<'a> {
    Room(ScenePreview<'a>),
    Asset(&'a Framebuffer),
}

#[derive(Clone, Default)]
pub struct PreviewStats {
    pub adapter: String,
    pub viewport: [u32; 2],
    pub internal: [u32; 2],
    pub draws: usize,
    pub shadow_draws: usize,
    pub instances: usize,
    pub mesh_indices: usize,
    pub mesh_vertices: usize,
    pub atlas_entries: usize,
    pub atlas_bytes: usize,
    pub upload_bytes: [usize; 4],
    pub lights: usize,
    pub texture_bytes: usize,
    pub pass_ms: Option<[f64; 4]>,
}

impl PreviewStats {
    fn measure_room(&mut self, native: &NativeGpu, world: &WorldView<'_>) {
        let stats = native.stats;
        let internal = [world.camera[2] as u32 * 3, world.camera[3] as u32 * 3];
        let (atlas_entries, atlas_bytes, instances) = native.editor_residency();
        self.internal = internal;
        self.atlas_entries = atlas_entries;
        self.atlas_bytes = atlas_bytes;
        self.instances = instances;
        self.draws = stats.draw_calls;
        self.shadow_draws = stats.shadow_draws;
        self.mesh_indices = stats.mesh_triangles * 3;
        self.mesh_vertices = world.mesh.vertices.len();
        self.upload_bytes = [
            stats.atlas_bytes,
            stats.terrain_bytes,
            stats.mesh_bytes,
            stats.instance_bytes,
        ];
        self.lights = stats.lights;
        self.texture_bytes = atlas_bytes
            + world.ground.pixels.len() * 4
            + internal[0] as usize * internal[1] as usize * 12
            + stats.shadow_size as usize * stats.shadow_size as usize * 4;
    }
}

pub struct EditorRenderer {
    context: GpuContext,
    pipeline: GpuPipeline,
    native: NativeGpu,
    diagnostics: Arc<Mutex<Option<String>>>,
    stats: PreviewStats,
}

impl EditorRenderer {
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        let context = GpuContext::new(window, true).map_err(|e| e.to_string())?;
        let diagnostics = Arc::new(Mutex::new(None));
        let errors = Arc::clone(&diagnostics);
        context
            .device
            .on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
                let message = error.to_string();
                eprintln!("Editor GPU: {message}");
                if let Ok(mut latest) = errors.lock() {
                    *latest = Some(message);
                }
            }));
        let pipeline = GpuPipeline::new(&context.device, &context.queue, context.config.format);
        let native = NativeGpu::new(&context.device, &context.queue);
        let stats = PreviewStats {
            adapter: format!("{} ({})", context.adapter_name, context.backend_label),
            ..PreviewStats::default()
        };
        Ok(Self {
            context,
            pipeline,
            native,
            diagnostics,
            stats,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.context.resize(width, height);
    }

    pub fn stats(&self) -> &PreviewStats {
        &self.stats
    }

    pub fn diagnostic(&self) -> Option<String> {
        self.diagnostics.lock().ok().and_then(|error| error.clone())
    }

    pub fn render(
        &mut self,
        preview: PreviewFrame<'_>,
        ui: &UiCanvas,
        viewport: ViewportRect,
    ) -> Result<(), String> {
        let gpu = &mut self.context;
        let (width, height) = (gpu.config.width, gpu.config.height);
        let (output, reconfigure) = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, true),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.reconfigure();
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("GPU surface validation failed".into());
            }
        };
        let target = output.texture.create_view(&Default::default());
        self.stats.viewport = [width, height];
        match preview {
            PreviewFrame::Room(frame) => {
                let quality = QualityPreset::Medium;
                let world = self
                    .native
                    .extract_with(&gpu.queue, |list| Some(frame.room.extract(&frame, list)))
                    .map_err(str::to_owned)?
                    .ok_or("No preview room")?;
                self.pipeline
                    .render_native(
                        &gpu.device,
                        &gpu.queue,
                        &target,
                        (width, height),
                        viewport,
                        &world,
                        &mut self.native,
                        ui,
                        quality.post_process_config(),
                        0.0,
                        0.0,
                        quality,
                    )
                    .map_err(str::to_owned)?;
                self.stats.measure_room(&self.native, &world);
            }
            PreviewFrame::Asset(frame) => {
                self.pipeline.render(
                    &gpu.device,
                    &gpu.queue,
                    &target,
                    width,
                    height,
                    viewport,
                    frame,
                    ui,
                    QualityPreset::Low.post_process_config(),
                    0.0,
                    0.0,
                    0.0,
                );
            }
        }
        self.stats.pass_ms = self
            .pipeline
            .pass_times()
            .map(|t| [t.world_ms, t.shadow_ms, t.bloom_ms, t.composite_ms]);
        gpu.queue.present(output);
        if reconfigure {
            gpu.reconfigure();
        }
        Ok(())
    }
}

/// Offscreen output uses the same scene and interface passes as the editor window.
pub fn capture_preview(
    frame: PreviewFrame<'_>,
    ui: &UiCanvas,
    size: (u32, u32),
) -> Result<(PreviewImage, PreviewStats), String> {
    let (width, height) = size;
    if width == 0 || height == 0 || !width.is_multiple_of(64) {
        return Err("Capture width must be a positive multiple of 64".into());
    }
    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|error| format!("Capture adapter unavailable: {error}"))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits:
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .map_err(|error| error.to_string())?;
    let info = adapter.get_info();
    let mut stats = PreviewStats {
        adapter: format!("{} ({:?})", info.name, info.backend),
        viewport: [width, height],
        ..PreviewStats::default()
    };
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let texture = super::readback::new_target(&device, width, height, format);
    let target = texture.create_view(&Default::default());
    let mut pipeline = GpuPipeline::new(&device, &queue, format);
    let viewport = ViewportRect::fit(width, height, ui.cols as f32, (ui.rows * 2) as f32, false);
    match frame {
        PreviewFrame::Room(frame) => {
            let mut native = NativeGpu::new(&device, &queue);
            let world = native
                .extract_with(&queue, |list| Some(frame.room.extract(&frame, list)))
                .map_err(str::to_owned)?
                .ok_or("No capture room")?;
            let quality = QualityPreset::Medium;
            pipeline
                .render_native(
                    &device,
                    &queue,
                    &target,
                    size,
                    viewport,
                    &world,
                    &mut native,
                    ui,
                    quality.post_process_config(),
                    0.0,
                    0.0,
                    quality,
                )
                .map_err(str::to_owned)?;
            stats.measure_room(&native, &world);
        }
        PreviewFrame::Asset(frame) => {
            pipeline.render(
                &device,
                &queue,
                &target,
                width,
                height,
                viewport,
                frame,
                ui,
                QualityPreset::Low.post_process_config(),
                0.0,
                0.0,
                0.0,
            );
        }
    }
    if let Some(error) = pollster::block_on(validation.pop()) {
        return Err(error.to_string());
    }
    let bytes = super::readback::capture(&device, &queue, &texture, width, height);
    PreviewImage::from_raw(width, height, bytes)
        .map(|image| (image, stats))
        .ok_or_else(|| "Capture byte count is invalid".into())
}
