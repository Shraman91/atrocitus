//! WGSL render pipeline: scene upload (nearest-neighbor pixel-art), half-res
//! separable bloom, atmospheric post-process composite, and instanced `UiCanvas` overlay.

use super::glyph_atlas::{self, INTERFACE_ATLAS_H, INTERFACE_ATLAS_W};
use super::native::{self, NativeGpu};
use super::timestamps::{PassTimes, Timestamps};
use super::viewport::ViewportRect;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::render_backend::{PostProcessConfig, QualityPreset};
use crate::engine::world_scene::{Atmosphere, WorldView};
use crate::ui::{UiCanvas, canvas::Paint};
use bytemuck::{Pod, Zeroable};
use std::borrow::Cow;
use wgpu::util::DeviceExt;

const SHADER_SRC: &str = include_str!("../../../shaders/atrocitus.wgsl");

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct SceneUniforms {
    pub viewport_rect: [f32; 4],
    pub texel_and_grid: [f32; 4],
    pub fx_params: [f32; 4],
    pub mood_params: [f32; 4],
    pub native_params: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GlyphInstance {
    cell_data: [u32; 4],
    fg_color: [f32; 4],
    bg_color: [f32; 4],
    rect: [f32; 4],
}

pub struct GpuPipeline {
    bloom_h_pipeline: wgpu::RenderPipeline,
    bloom_v_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    ui_pipeline: wgpu::RenderPipeline,

    scene_bgl: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    s_nearest: wgpu::Sampler,
    s_linear: wgpu::Sampler,
    dummy_view: wgpu::TextureView,

    scene_tex: wgpu::Texture,
    scene_view: wgpu::TextureView,
    scene_size: (u32, u32),
    scene_format: wgpu::TextureFormat,
    surface_format: wgpu::TextureFormat,
    timestamps: Option<Timestamps>,
    bloom_a_tex: wgpu::Texture,
    bloom_a_view: wgpu::TextureView,
    bloom_b_tex: wgpu::Texture,
    bloom_b_view: wgpu::TextureView,
    bloom_size: (u32, u32),

    bg_bloom_h: wgpu::BindGroup,
    bg_bloom_v: wgpu::BindGroup,
    bg_composite: wgpu::BindGroup,
    ui_bg: wgpu::BindGroup,

    rgba_scratch: Vec<u8>,
    pub(super) scene_upload_bytes: usize,
    glyph_scratch: Vec<GlyphInstance>,
    glyph_buf: wgpu::Buffer,
    glyph_capacity: usize,
}

fn pack_interface(ui: &UiCanvas, srgb_target: bool, instances: &mut Vec<GlyphInstance>) {
    let color =
        |ink: Color| [ink.r, ink.g, ink.b, ink.a].map(|component| f32::from(component) / 255.0);
    let transfer = if srgb_target { 8 } else { 0 };
    instances.clear();
    for (i, cell) in ui.cells.iter().enumerate() {
        let Some(cell) = cell else { continue };
        if matches!(cell.paint, Paint::WordmarkFallback | Paint::Continuation)
            || (cell.ch == ' ' && cell.bg.is_none())
        {
            continue;
        }
        let (shape, glyph) = match cell.paint {
            Paint::Edge(bits) => (16, u32::from(bits)),
            Paint::Meter(fill) => (32, u32::from(fill)),
            _ => (
                0,
                glyph_atlas::interface_glyph(cell.ch, cell.paint == Paint::Display),
            ),
        };
        let display = if cell.paint == Paint::Display { 64 } else { 0 };
        let empty = if shape == 0 && cell.ch == ' ' { 128 } else { 0 };
        let flags =
            transfer | shape | display | empty | u32::from(cell.bold) | (u32::from(cell.dim) << 1);
        let row = i / ui.cols;
        let col = i % ui.cols;
        let wide = col + 1 < ui.cols
            && ui.cells[i + 1].is_some_and(|next| next.paint == Paint::Continuation);
        instances.push(GlyphInstance {
            cell_data: [0, 0, glyph, flags],
            fg_color: color(cell.fg),
            bg_color: cell.bg.map_or([0.; 4], color),
            rect: [col as f32, row as f32, if wide { 2.0 } else { 1.0 }, 1.0],
        });
    }
    if let Some(mark) = ui.wordmark {
        let width = (ui.cols as f32 * 0.063).clamp(5.0, 9.0);
        let start = (ui.cols as f32 - mark.text.chars().count() as f32 * width) * 0.5;
        for (i, ch) in mark.text.chars().enumerate() {
            instances.push(GlyphInstance {
                cell_data: [0, 0, glyph_atlas::interface_glyph(ch, true), transfer],
                fg_color: color(mark.color),
                bg_color: [0.; 4],
                rect: [
                    start + i as f32 * width,
                    mark.row as f32 - 0.9,
                    width,
                    width * 0.55,
                ],
            });
        }
    }
}

impl GpuPipeline {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atrocitus-wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(SHADER_SRC)),
        });

        let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene-bgl"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let ui_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bloom_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom-layout"),
            bind_group_layouts: &[Some(&scene_bgl)],
            immediate_size: 0,
        });
        let ui_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui-layout"),
            bind_group_layouts: &[Some(&scene_bgl), Some(&ui_bgl)],
            immediate_size: 0,
        });

        let bloom_h_pipeline = make_fs_pipeline(
            device,
            "bloom-h",
            &bloom_layout,
            &shader,
            "vs_fullscreen",
            "fs_bloom_h",
            wgpu::TextureFormat::Rgba8Unorm,
            None,
        );
        let bloom_v_pipeline = make_fs_pipeline(
            device,
            "bloom-v",
            &bloom_layout,
            &shader,
            "vs_fullscreen",
            "fs_bloom_v",
            wgpu::TextureFormat::Rgba8Unorm,
            None,
        );
        let composite_pipeline = make_fs_pipeline(
            device,
            "composite",
            &bloom_layout,
            &shader,
            "vs_viewport",
            "fs_composite",
            surface_format,
            None,
        );

        let ui_vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GlyphInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Uint32x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        };
        let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui-glyph-pipeline"),
            layout: Some(&ui_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_ui_glyph"),
                compilation_options: Default::default(),
                buffers: &[Some(ui_vertex_layout)],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_ui_glyph"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let uniforms = SceneUniforms {
            native_params: [0.0; 4],
            viewport_rect: [0.0, 0.0, 1.0, 1.0],
            texel_and_grid: [1.0 / 120.0, 1.0 / 80.0, 120.0, 40.0],
            fx_params: [0.72, 0.32, 0.35, 0.0],
            mood_params: [0.0, 0.0, 0.0, 1.0],
        };
        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene-uniforms"),
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let s_nearest = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nearest-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let s_linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let (dummy_tex, dummy_view) = create_rgba_tex(device, "dummy-bloom", 1, 1);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &dummy_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0, 0, 0, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );

        let scene_size = (240u32, 160u32);
        let bloom_size = (120u32, 80u32);
        let (scene_tex, scene_view) =
            create_rgba_tex(device, "scene-tex", scene_size.0, scene_size.1);
        let (bloom_a_tex, bloom_a_view) =
            create_rgba_tex(device, "bloom-a", bloom_size.0, bloom_size.1);
        let (bloom_b_tex, bloom_b_view) =
            create_rgba_tex(device, "bloom-b", bloom_size.0, bloom_size.1);

        let bg_bloom_h = create_scene_bg(
            device,
            &scene_bgl,
            &uniform_buf,
            &scene_view,
            &s_nearest,
            &s_linear,
            &dummy_view,
        );
        let bg_bloom_v = create_scene_bg(
            device,
            &scene_bgl,
            &uniform_buf,
            &scene_view,
            &s_nearest,
            &s_linear,
            &bloom_a_view,
        );
        let bg_composite = create_scene_bg(
            device,
            &scene_bgl,
            &uniform_buf,
            &scene_view,
            &s_nearest,
            &s_linear,
            &bloom_b_view,
        );

        let atlas_bytes = glyph_atlas::build_interface_atlas();
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui-glyph-atlas"),
            size: wgpu::Extent3d {
                width: INTERFACE_ATLAS_W as u32,
                height: INTERFACE_ATLAS_H as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas_bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(INTERFACE_ATLAS_W as u32),
                rows_per_image: Some(INTERFACE_ATLAS_H as u32),
            },
            wgpu::Extent3d {
                width: INTERFACE_ATLAS_W as u32,
                height: INTERFACE_ATLAS_H as u32,
                depth_or_array_layers: 1,
            },
        );
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let ui_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui-bg"),
            layout: &ui_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&s_linear),
                },
            ],
        });

        let glyph_capacity = 120 * 40;
        let glyph_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui-glyph-instances"),
            size: (glyph_capacity * std::mem::size_of::<GlyphInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            bloom_h_pipeline,
            bloom_v_pipeline,
            composite_pipeline,
            ui_pipeline,
            scene_bgl,
            uniform_buf,
            s_nearest,
            s_linear,
            dummy_view,
            scene_tex,
            scene_view,
            scene_size,
            scene_format: wgpu::TextureFormat::Rgba8Unorm,
            surface_format,
            timestamps: Timestamps::new(device),
            bloom_a_tex,
            bloom_a_view,
            bloom_b_tex,
            bloom_b_view,
            bloom_size,
            bg_bloom_h,
            bg_bloom_v,
            bg_composite,
            ui_bg,
            rgba_scratch: Vec::with_capacity(240 * 160 * 4),
            scene_upload_bytes: 0,
            glyph_scratch: Vec::with_capacity(glyph_capacity),
            glyph_buf,
            glyph_capacity,
        }
    }

    pub(super) fn pass_times(&self) -> Option<PassTimes> {
        self.timestamps.as_ref()?.latest
    }

    fn ensure_scene_textures(
        &mut self,
        device: &wgpu::Device,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
    ) {
        let bw = (w / 2).max(1);
        let bh = (h / 2).max(1);
        if self.scene_size == (w, h) && self.scene_format == format {
            return;
        }
        self.scene_size = (w, h);
        self.scene_format = format;
        self.bloom_size = (bw, bh);
        let (st, sv) = create_color_tex(device, "scene-tex", w, h, format);
        let (bat, bav) = create_rgba_tex(device, "bloom-a", bw, bh);
        let (bbt, bbv) = create_rgba_tex(device, "bloom-b", bw, bh);
        self.scene_tex = st;
        self.scene_view = sv;
        self.bloom_a_tex = bat;
        self.bloom_a_view = bav;
        self.bloom_b_tex = bbt;
        self.bloom_b_view = bbv;
        self.bg_bloom_h = create_scene_bg(
            device,
            &self.scene_bgl,
            &self.uniform_buf,
            &self.scene_view,
            &self.s_nearest,
            &self.s_linear,
            &self.dummy_view,
        );
        self.bg_bloom_v = create_scene_bg(
            device,
            &self.scene_bgl,
            &self.uniform_buf,
            &self.scene_view,
            &self.s_nearest,
            &self.s_linear,
            &self.bloom_a_view,
        );
        self.bg_composite = create_scene_bg(
            device,
            &self.scene_bgl,
            &self.uniform_buf,
            &self.scene_view,
            &self.s_nearest,
            &self.s_linear,
            &self.bloom_b_view,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_view: &wgpu::TextureView,
        win_w: u32,
        win_h: u32,
        viewport: ViewportRect,
        fb: &Framebuffer,
        ui: &UiCanvas,
        fx: PostProcessConfig,
        crt_strength: f32,
        time_secs: f32,
        corruption_intensity: f32,
    ) {
        // Upload crisp 2x2 detail framebuffer when active, otherwise logical framebuffer.
        let src = fb.detail().unwrap_or(fb);
        let sw = src.width.max(1) as u32;
        let sh = src.height.max(1) as u32;
        self.ensure_scene_textures(device, sw, sh, wgpu::TextureFormat::Rgba8Unorm);

        self.rgba_scratch.clear();
        self.rgba_scratch.reserve(src.pixels.len() * 4);
        for p in &src.pixels {
            self.rgba_scratch.extend_from_slice(&[p.r, p.g, p.b, 255]);
        }
        self.scene_upload_bytes = self.rgba_scratch.len();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.scene_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.rgba_scratch,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(sw * 4),
                rows_per_image: Some(sh),
            },
            wgpu::Extent3d {
                width: sw,
                height: sh,
                depth_or_array_layers: 1,
            },
        );

        self.compose(
            device,
            queue,
            surface_view,
            (win_w, win_h),
            viewport,
            ui,
            fx,
            crt_strength,
            time_secs,
            corruption_intensity,
            None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_native(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface: &wgpu::TextureView,
        window_size: (u32, u32),
        viewport: ViewportRect,
        world: &WorldView<'_>,
        native_gpu: &mut NativeGpu,
        ui: &UiCanvas,
        fx: PostProcessConfig,
        crt_strength: f32,
        distortion: f32,
        quality: QualityPreset,
    ) -> Result<(), &'static str> {
        let scale = match quality {
            QualityPreset::Low => 2,
            QualityPreset::Medium | QualityPreset::High => 3,
            QualityPreset::Ultra => 4,
        };
        let sw = world.camera[2] as u32 * scale;
        let sh = world.camera[3] as u32 * scale;
        native_gpu.prepare(device, queue, world, [sw, sh], quality)?;
        self.scene_upload_bytes = 0;
        self.ensure_scene_textures(device, sw, sh, native::COLOR_FORMAT);
        self.compose(
            device,
            queue,
            surface,
            window_size,
            viewport,
            ui,
            fx,
            crt_strength,
            world.time,
            distortion,
            Some((native_gpu, world)),
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn compose(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_view: &wgpu::TextureView,
        (win_w, win_h): (u32, u32),
        viewport: ViewportRect,
        ui: &UiCanvas,
        fx: PostProcessConfig,
        crt_strength: f32,
        time_secs: f32,
        corruption_intensity: f32,
        native: Option<(&NativeGpu, &WorldView<'_>)>,
    ) {
        let (sw, sh) = self.scene_size;
        let bloom_strength = if fx.enable_bloom { 0.24 } else { 0.0 };
        let uniforms = SceneUniforms {
            viewport_rect: viewport.normalized(win_w, win_h),
            texel_and_grid: [
                1.0 / sw as f32,
                1.0 / sh as f32,
                ui.cols as f32,
                ui.rows as f32,
            ],
            fx_params: [
                0.74,
                bloom_strength,
                fx.vignette_strength * 0.45,
                crt_strength,
            ],
            mood_params: [
                time_secs,
                native.map_or(0.0, |(_, world)| world.damage_flash),
                corruption_intensity,
                native.map_or(0.0, |(_, world)| match world.atmosphere {
                    Atmosphere::Neutral => 0.0,
                    Atmosphere::Chapel => 1.0,
                    Atmosphere::Keep => 2.0,
                    Atmosphere::Colosseum => 3.0,
                    Atmosphere::Autumn => 4.0,
                    Atmosphere::Gloomwood => 5.0,
                }),
            ],
            native_params: native.map_or(
                [
                    if self.surface_format.is_srgb() {
                        -1.0
                    } else {
                        0.0
                    },
                    0.0,
                    0.0,
                    0.0,
                ],
                |(_, world)| {
                    [
                        if self.surface_format.is_srgb() {
                            2.0
                        } else {
                            1.0
                        },
                        world.fade,
                        world.flash,
                        if world.corruption >= 0.25 {
                            world.corruption * 0.10
                        } else {
                            0.0
                        },
                    ]
                },
            ),
        };
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        pack_interface(ui, self.surface_format.is_srgb(), &mut self.glyph_scratch);
        if self.glyph_scratch.len() > self.glyph_capacity {
            self.glyph_capacity = self.glyph_scratch.len().next_power_of_two();
            self.glyph_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ui-glyph-instances"),
                size: (self.glyph_capacity * std::mem::size_of::<GlyphInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !self.glyph_scratch.is_empty() {
            queue.write_buffer(
                &self.glyph_buf,
                0,
                bytemuck::cast_slice(&self.glyph_scratch),
            );
        }

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("atrocitus-frame-encoder"),
        });

        if let Some(timestamps) = &mut self.timestamps {
            timestamps.poll(device, queue);
        }
        let measure = self
            .timestamps
            .as_ref()
            .filter(|times| native.is_some() && times.ready());
        let shadow = native.is_some_and(|(renderer, _)| renderer.stats.shadow_size > 0);
        if let Some((renderer, _)) = native {
            renderer.encode_shadows(&mut encoder, measure.map(|t| t.writes(8)));
            renderer.encode(&mut encoder, &self.scene_view, measure.map(|t| t.writes(0)));
        }

        // 1. Half-res separable emissive bloom passes (skipped on Low/Medium presets).
        if fx.enable_bloom {
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom-h-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.bloom_a_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: measure.map(|t| t.writes(2)),
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.bloom_h_pipeline);
                pass.set_bind_group(0, &self.bg_bloom_h, &[]);
                pass.draw(0..3, 0..1);
            }
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom-v-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.bloom_b_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: measure.map(|t| t.writes(4)),
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.bloom_v_pipeline);
                pass.set_bind_group(0, &self.bg_bloom_v, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        // 2. Final composite + instanced UI overlay onto swapchain surface.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("composite-and-ui-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: surface_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.02,
                            b: 0.03,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: measure.map(|t| t.writes(6)),
                multiview_mask: None,
            });
            pass.set_pipeline(&self.composite_pipeline);
            pass.set_bind_group(0, &self.bg_composite, &[]);
            pass.draw(0..6, 0..1);

            if !self.glyph_scratch.is_empty() {
                pass.set_pipeline(&self.ui_pipeline);
                pass.set_bind_group(0, &self.bg_composite, &[]);
                pass.set_bind_group(1, &self.ui_bg, &[]);
                pass.set_vertex_buffer(0, self.glyph_buf.slice(..));
                pass.draw(0..6, 0..self.glyph_scratch.len() as u32);
            }
        }

        if let Some(timestamps) = measure {
            timestamps.resolve(&mut encoder);
        }
        queue.submit(std::iter::once(encoder.finish()));
        if measure.is_some()
            && let Some(timestamps) = &mut self.timestamps
        {
            timestamps.map(fx.enable_bloom, shadow);
        }
    }
}

fn create_rgba_tex(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    create_color_tex(
        device,
        label,
        width,
        height,
        wgpu::TextureFormat::Rgba8Unorm,
    )
}

fn create_color_tex(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn create_scene_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    scene_view: &wgpu::TextureView,
    s_nearest: &wgpu::Sampler,
    s_linear: &wgpu::Sampler,
    bloom_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(scene_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(s_nearest),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(s_linear),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(bloom_view),
            },
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn make_fs_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vs_entry: &str,
    fs_entry: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vs_entry),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs_entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
