use super::native_lighting::{FrameLighting, LightingUniforms, MAX_LIGHTS, select_lights};
use super::native_local_shadows::LocalShadows;
use super::native_mesh::MeshGpu;
use super::native_shadow::ShadowMap;
use super::world_atlas::{AtlasWriter, WorldAtlas, extent, upload};
use crate::assets::SpriteBank;
use crate::engine::Color;
use crate::engine::cursor::{CursorRenderer, CursorStyle};
use crate::engine::input::InputState;
use crate::engine::render_backend::QualityPreset;
use crate::engine::world_mesh::{CameraDepth, HEIGHT_TO_SCREEN};
use crate::engine::world_scene::{
    Ground, Placement, Quad, Shape, WorldDraws, WorldList, WorldView,
};
use crate::game::camera::encounter::View;
use crate::scenes::SceneManager;
use crate::ui::UiCanvas;
use bytemuck::{Pod, Zeroable};
use std::ops::Range;

pub(super) const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(super) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rect: [f32; 4],
    uv: [f32; 4],
    tint: [f32; 4],
    mode: [f32; 4],
    shape: [f32; 4],
    placement: [f32; 4],
}

pub(super) const INSTANCE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<Instance>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4
    ],
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    camera: [f32; 4],
    ambient: [f32; 4],
    projection: [f32; 4],
    arena_origin_yaw: [f32; 4],
    arena_lens: [f32; 4],
    time_and_light_count: [f32; 4],
    lighting: LightingUniforms,
    lights: [[[f32; 4]; 2]; MAX_LIGHTS],
}

#[derive(Default, Clone, Copy, Debug)]
pub(super) struct NativeStats {
    pub sprites: usize,
    pub draw_calls: usize,
    pub instance_bytes: usize,
    pub atlas_bytes: usize,
    pub terrain_bytes: usize,
    pub mesh_bytes: usize,
    pub mesh_triangles: usize,
    pub mesh_pieces: usize,
    pub target_rebuilds: usize,
    pub lights: usize,
    pub shadow_size: u32,
    pub shadow_draws: usize,
    pub motes: usize,
    pub combat_motes: usize,
    pub local_shadow_rows: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum DrawMode {
    Cutout,
    Transparent,
    Additive,
}

struct Target {
    size: [u32; 2],
    view: wgpu::TextureView,
}

struct GroundTexture {
    generation: u64,
    view: wgpu::TextureView,
}

pub(super) struct NativeGpu {
    atlas: WorldAtlas,
    mesh: MeshGpu,
    draws: WorldDraws,
    uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    bind_group: Option<wgpu::BindGroup>,
    ground: Option<GroundTexture>,
    sampler: wgpu::Sampler,
    cutout: wgpu::RenderPipeline,
    transparent: wgpu::RenderPipeline,
    additive: wgpu::RenderPipeline,
    depth: Option<Target>,
    shadow: ShadowMap,
    local_shadows: LocalShadows,
    shadow_instances: Vec<Instance>,
    shadow_range: Range<u32>,
    light_candidates: Vec<(f32, usize)>,
    instances: Vec<Instance>,
    alpha: Vec<(Instance, DrawMode)>,
    batches: Vec<(DrawMode, Range<u32>)>,
    buffer: wgpu::Buffer,
    capacity: usize,
    pub stats: NativeStats,
}

impl NativeGpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let atlas = WorldAtlas::new(device);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("native-world-wgsl"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../../shaders/native_world.wgsl").into(),
            ),
        });
        let texture_slot = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native-world-bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_slot(1),
                texture_slot(2),
                texture_slot(3),
                texture_slot(4),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
                texture_slot(6),
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                texture_slot(8),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native-world-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_world"),
                    compilation_options: Default::default(),
                    buffers: &[Some(INSTANCE_LAYOUT)],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(if blend.is_none() {
                        "fs_cutout"
                    } else {
                        "fs_transparent"
                    }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(blend.is_none()),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let blend_add = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("native-world-uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let shadow = ShadowMap::new(device, &shader, &uniform, &atlas.color, &sampler);
        Self {
            atlas,
            mesh: MeshGpu::new(device, queue, &pipeline_layout, &shader),
            draws: WorldDraws::default(),
            uniform,
            bind_group: None,
            ground: None,
            sampler,
            cutout: pipeline("native-cutout", None),
            transparent: pipeline("native-transparent", Some(wgpu::BlendState::ALPHA_BLENDING)),
            additive: pipeline("native-additive", Some(blend_add)),
            layout,
            depth: None,
            shadow,
            local_shadows: LocalShadows::new(device),
            shadow_instances: Vec::new(),
            shadow_range: 0..0,
            light_candidates: Vec::new(),
            instances: Vec::new(),
            alpha: Vec::new(),
            batches: Vec::new(),
            buffer: instance_buffer(device, 256),
            capacity: 256,
            stats: NativeStats::default(),
        }
    }

    pub fn extract<'a>(
        &mut self,
        queue: &wgpu::Queue,
        manager: &'a SceneManager,
        bank: &SpriteBank,
        ui: &mut UiCanvas,
        input: &InputState,
        time: f32,
    ) -> Result<Option<WorldView<'a>>, &'static str> {
        self.extract_with(queue, |list| {
            let world = manager.world_view(bank, ui, list)?;
            let [x, y, w, h] = world.camera.map(|v| v as i32);
            list.overlay(0.02);
            CursorRenderer::draw_world(
                list,
                (w, h),
                (x, y),
                input.mouse_pos,
                CursorStyle::Default,
                time,
                input.mouse_ever_detected,
            );
            Some(world)
        })
    }

    pub(super) fn extract_with<'a>(
        &mut self,
        queue: &wgpu::Queue,
        build: impl FnOnce(&mut WorldList<'_>) -> Option<WorldView<'a>>,
    ) -> Result<Option<WorldView<'a>>, &'static str> {
        self.stats = NativeStats::default();
        let mut images = AtlasWriter {
            atlas: &mut self.atlas,
            queue,
            bytes: 0,
            overflow: false,
        };
        let mut list = WorldList::new(&mut self.draws, &mut images);
        let Some(world) = build(&mut list) else {
            return Ok(None);
        };
        if images.overflow {
            return Err("sprite atlas capacity exceeded");
        }
        self.stats.atlas_bytes = images.bytes;
        Ok(Some(world))
    }

    #[cfg(feature = "editor-preview")]
    pub(super) fn editor_residency(&self) -> (usize, usize, usize) {
        let size = self.atlas.color.size();
        let bytes = size.width as usize * size.height as usize * 9;
        (self.atlas.entries.len(), bytes, self.instances.len())
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &WorldView<'_>,
        size: [u32; 2],
        quality: QualityPreset,
    ) -> Result<(), &'static str> {
        let lighting = FrameLighting::new(view, quality);
        if self.shadow.resize(device, lighting.shadow_size) {
            self.bind_group = None;
        }
        self.ensure_ground(device, queue, &view.ground)?;
        let mesh_stats = self.mesh.prepare(device, view, &lighting)?;
        self.stats.mesh_bytes = mesh_stats.bytes;
        self.stats.mesh_triangles = mesh_stats.triangles;
        self.stats.mesh_pieces = mesh_stats.pieces;
        if self.depth.as_ref().is_none_or(|depth| depth.size != size) {
            let texture = texture(
                device,
                "native-depth",
                size,
                DEPTH_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            );
            self.depth = Some(Target {
                size,
                view: texture.create_view(&Default::default()),
            });
            self.stats.target_rebuilds += 1;
        }

        let mut uniforms = Uniforms::zeroed();
        uniforms.camera = view.camera;
        let depth = CameraDepth::for_ground(view.ground.size[1]);
        uniforms.projection = [HEIGHT_TO_SCREEN, depth.far, depth.span, 0.0];
        if let Some(arena) = view.arena {
            let (s, c) = arena.yaw.sin_cos();
            uniforms.arena_origin_yaw = [arena.x, arena.y, s, c];
            uniforms.arena_lens = [arena.blend, arena.zoom(), arena.baseline(), 1.0];
        }
        // The lighting values here are multipliers, independent of display transfer.
        uniforms.ambient = [
            view.ambient.r.max(76) as f32 / 255.0,
            view.ambient.g.max(82) as f32 / 255.0,
            view.ambient.b.max(102) as f32 / 255.0,
            0.0,
        ];
        uniforms.lighting = lighting.uniforms;
        let count = select_lights(
            &mut uniforms.lights,
            &mut self.light_candidates,
            &self.draws.lights,
            view,
            &lighting,
        );
        uniforms.time_and_light_count = [view.time, count as f32, 0.0, 0.0];
        self.stats.lights = count;
        let local_budget = match quality {
            QualityPreset::Low => 0,
            QualityPreset::Medium => 4,
            QualityPreset::High => 8,
            QualityPreset::Ultra => 12,
        };
        self.stats.local_shadow_rows =
            self.local_shadows
                .prepare(queue, view, &mut uniforms.lights[..count], local_budget);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniforms));

        self.instances.clear();
        self.alpha.clear();
        self.batches.clear();
        self.shadow_instances.clear();
        self.stats.combat_motes = 0;
        let combat_budget = match quality {
            QualityPreset::Low => 24,
            QualityPreset::Medium => 48,
            QualityPreset::High => 80,
            QualityPreset::Ultra => 128,
        };
        for quad in self.draws.quads.iter().copied().chain(lighting.motes(view)) {
            if matches!(quad.shape, Shape::CombatMote) {
                if self.stats.combat_motes >= combat_budget {
                    continue;
                }
                self.stats.combat_motes += 1;
            }
            let (mut instance, edge) = instance(&quad, &self.atlas, depth, view.arena);
            if matches!(quad.shape, Shape::Image(..)) {
                self.stats.sprites += 1;
                if lighting.shadow_size > 0
                    && !quad.transparent
                    && matches!(
                        quad.placement,
                        Placement::Billboard { .. } | Placement::CameraFacing { .. }
                    )
                {
                    self.shadow_instances.push(instance);
                }
            }
            if matches!(quad.shape, Shape::DissolvingRig { .. }) {
                self.stats.sprites += 1;
            }
            if matches!(quad.shape, Shape::Mote) {
                self.stats.motes += 1;
            }
            if !quad.transparent {
                self.instances.push(instance);
            }
            if quad.transparent || edge {
                instance.mode[3] = if quad.transparent { 0.0 } else { 1.0 };
                self.alpha.push((
                    instance,
                    if quad.additive {
                        DrawMode::Additive
                    } else {
                        DrawMode::Transparent
                    },
                ));
            }
        }
        if !self.instances.is_empty() {
            self.batches
                .push((DrawMode::Cutout, 0..self.instances.len() as u32));
        }
        self.alpha
            .sort_by(|a, b| b.0.mode[1].total_cmp(&a.0.mode[1]));
        for &(instance, mode) in &self.alpha {
            let index = self.instances.len() as u32;
            if let Some((last_mode, range)) = self.batches.last_mut()
                && *last_mode == mode
            {
                range.end += 1;
            } else {
                self.batches.push((mode, index..index + 1));
            }
            self.instances.push(instance);
        }
        let shadow_start = self.instances.len() as u32;
        self.instances.extend_from_slice(&self.shadow_instances);
        self.shadow_range = shadow_start..self.instances.len() as u32;
        self.stats.shadow_size = lighting.shadow_size;
        self.stats.shadow_draws =
            mesh_stats.shadow_draws + usize::from(!self.shadow_range.is_empty());
        if self.instances.len() > self.capacity {
            self.capacity = self.instances.len().next_power_of_two();
            self.buffer = instance_buffer(device, self.capacity);
        }
        let bytes = bytemuck::cast_slice(&self.instances);
        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytes);
        }
        self.stats.instance_bytes = bytes.len();
        self.stats.draw_calls = mesh_stats.draws + self.batches.len();
        Ok(())
    }

    fn ensure_ground(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ground: &Ground<'_>,
    ) -> Result<(), &'static str> {
        if self
            .ground
            .as_ref()
            .is_none_or(|resident| resident.generation != ground.generation)
        {
            let max = device.limits().max_texture_dimension_2d;
            let [w, h] = ground.size;
            if w == 0
                || h == 0
                || w > max
                || h > max
                || w as usize * h as usize != ground.pixels.len()
            {
                return Err("terrain texture dimensions exceed the native renderer's limits");
            }
            let ground_texture = texture(
                device,
                "native-ground",
                ground.size,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            );
            let rgba: Vec<_> = ground
                .pixels
                .iter()
                .flat_map(|c| [c.r, c.g, c.b, 255])
                .collect();
            upload(queue, &ground_texture, [0, 0], ground.size, 4, &rgba);
            self.stats.terrain_bytes = rgba.len();
            self.ground = Some(GroundTexture {
                generation: ground.generation,
                view: ground_texture.create_view(&Default::default()),
            });
            self.bind_group = None;
        }
        if self.bind_group.is_some() {
            return Ok(());
        }
        let color = self.atlas.color.create_view(&Default::default());
        let emissive = self.atlas.emission.create_view(&Default::default());
        let normal = self.atlas.normal.create_view(&Default::default());
        let ground_view = &self.ground.as_ref().expect("terrain validated").view;
        let tex = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        self.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("native-world-textures"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                tex(1, &color),
                tex(2, &emissive),
                tex(3, &normal),
                tex(4, ground_view),
                tex(6, &self.mesh.atlas_view),
                tex(7, &self.shadow.view),
                tex(8, &self.local_shadows.view),
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        }));
        Ok(())
    }

    pub fn encode_shadows(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        self.shadow.encode(
            encoder,
            &self.mesh,
            &self.buffer,
            self.shadow_range.clone(),
            timestamps,
        );
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("native-world-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.014,
                        g: 0.015,
                        b: 0.026,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self
                    .depth
                    .as_ref()
                    .expect("native depth target prepared")
                    .view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(
            0,
            self.bind_group
                .as_ref()
                .expect("native terrain binding prepared"),
            &[],
        );
        self.mesh.draw(&mut pass);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        for (mode, range) in &self.batches {
            pass.set_pipeline(match mode {
                DrawMode::Cutout => &self.cutout,
                DrawMode::Transparent => &self.transparent,
                DrawMode::Additive => &self.additive,
            });
            pass.draw(0..6, range.clone());
        }
    }
}

fn instance(
    quad: &Quad,
    atlas: &WorldAtlas,
    depth: CameraDepth,
    arena: Option<View>,
) -> (Instance, bool) {
    let mut uv = [0.0, 0.0, 1.0, 1.0];
    let mut shape = [0.0; 4];
    let mut edge = false;
    let kind = match quad.shape {
        Shape::Image(id, flip) => {
            let entry = &atlas.entries[id.0 as usize];
            uv = entry.uv;
            edge = entry.alpha_edges;
            if flip {
                uv.swap(0, 2);
                shape[0] = 1.0;
            }
            0.0
        }
        Shape::DissolvingRig {
            image,
            flip,
            ash,
            scale,
        } => {
            uv = atlas.entries[image.0 as usize].uv;
            if flip {
                uv.swap(0, 2);
            }
            shape = [u8::from(flip) as f32, ash, scale, 0.0];
            10.0
        }
        Shape::Solid => 2.0,
        Shape::Ellipse => 3.0,
        Shape::Ring => {
            shape[0] = 2.0 / quad.rect[2].max(1.0);
            4.0
        }
        Shape::Line(points) => {
            shape = points;
            5.0
        }
        Shape::GateMist => 6.0,
        Shape::Liquid => 8.0,
        Shape::Mote => 9.0,
        Shape::CombatMote => 11.0,
        Shape::Sector { inner, angle, half } => {
            shape = [inner, angle.cos(), angle.sin(), half.cos()];
            7.0
        }
    };
    // Alpha batches sort by projected center. Opaque pixels use exact vertex depth.
    let center = quad.rect[1] + quad.rect[3] * 0.5;
    let (placement, sort_depth) = match quad.placement {
        Placement::Ground => (
            [0.0, 0.0, quad.bias, 0.0],
            arena.map_or_else(
                || depth.of(0.0, center),
                |view| view.normalized_depth(view.depth(quad.rect[0] + quad.rect[2] * 0.5, center)),
            ),
        ),
        Placement::Elevated { height } => (
            [4.0, height, quad.bias, 0.0],
            arena.map_or_else(
                || depth.of(height, center),
                |view| view.normalized_depth(view.depth(quad.rect[0] + quad.rect[2] * 0.5, center)),
            ),
        ),
        Placement::Billboard { z } => (
            [1.0, z, quad.bias, 0.0],
            depth.of(((z - center) / HEIGHT_TO_SCREEN).max(0.0), z.max(center)),
        ),
        Placement::Overlay { depth } => ([2.0, depth, quad.bias, 0.0], depth),
        Placement::CameraFacing { anchor } => (
            [3.0, anchor[0], anchor[1], quad.bias],
            arena.map_or(0.5, |view| {
                view.normalized_depth(view.depth(anchor[0], anchor[1]))
            }),
        ),
    };
    (
        Instance {
            rect: quad.rect,
            uv,
            tint: linear(quad.color),
            mode: [
                kind,
                sort_depth - quad.bias,
                if quad.unlit || quad.additive {
                    1.0
                } else {
                    0.0
                },
                0.0,
            ],
            shape,
            placement,
        },
        edge,
    )
}

pub(super) fn linear(color: Color) -> [f32; 4] {
    let convert = |v: u8| {
        let c = v as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [
        convert(color.r),
        convert(color.g),
        convert(color.b),
        color.a as f32 / 255.0,
    ]
}

pub(super) fn texture(
    device: &wgpu::Device,
    label: &str,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(width, height),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("native-world-instances"),
        size: (capacity * std::mem::size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX,
        mapped_at_creation: false,
    })
}
