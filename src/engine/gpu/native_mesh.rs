use super::native::{COLOR_FORMAT, DEPTH_FORMAT, linear};
use super::native_lighting::FrameLighting;
use super::world_atlas::{extent, upload};
use crate::engine::world_scene::WorldView;
use bytemuck::{Pod, Zeroable};
use std::ops::Range;
use wgpu::util::DeviceExt;

const TILE: u32 = 32;
const MATERIAL_COUNT: u32 = 9;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    tint: [f32; 4],
    material: u32,
    surface: [f32; 4],
}

pub(super) const MESH_VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 4 => Uint32, 5 => Float32x4],
};

struct Buffers {
    generation: u64,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}

pub(super) struct MeshGpu {
    pipeline: wgpu::RenderPipeline,
    buffers: Option<Buffers>,
    batches: Vec<(Range<u32>, bool)>,
    shadow_batches: Vec<Range<u32>>,
    pub atlas_view: wgpu::TextureView,
}

#[derive(Default, Debug)]
pub(super) struct MeshStats {
    pub bytes: usize,
    pub triangles: usize,
    pub pieces: usize,
    pub draws: usize,
    pub shadow_draws: usize,
}

impl MeshGpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
    ) -> Self {
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("chapel-authored-mesh"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_mesh"),
                compilation_options: Default::default(),
                buffers: &[Some(MESH_VERTEX_LAYOUT)],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_mesh"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let width = TILE * MATERIAL_COUNT;
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("chapel-material-atlas"),
            size: extent(width, TILE),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut pixels = Vec::with_capacity((width * TILE * 4) as usize);
        for y in 0..TILE {
            for x in 0..width {
                pixels.extend(material_texel(x / TILE, x % TILE, y));
            }
        }
        upload(queue, &atlas, [0, 0], [width, TILE], 4, &pixels);
        Self {
            pipeline,
            buffers: None,
            batches: Vec::new(),
            shadow_batches: Vec::new(),
            atlas_view: atlas.create_view(&Default::default()),
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        view: &WorldView<'_>,
        lighting: &FrameLighting,
    ) -> Result<MeshStats, &'static str> {
        let mut stats = MeshStats::default();
        let mesh = view.mesh;
        if mesh.indices.is_empty() || mesh.vertices.is_empty() {
            return Err("native world has no mesh geometry");
        }
        if self
            .buffers
            .as_ref()
            .is_none_or(|resident| resident.generation != view.ground.generation)
        {
            let vertices: Vec<_> = mesh
                .vertices
                .iter()
                .map(|v| Vertex {
                    position: v.position,
                    normal: v.normal,
                    uv: v.uv,
                    tint: linear(v.tint),
                    material: v.material as u32,
                    surface: v.material.surface(),
                })
                .collect();
            let vertex_bytes = bytemuck::cast_slice(&vertices);
            let index_bytes = bytemuck::cast_slice(&mesh.indices);
            if (vertex_bytes.len().max(index_bytes.len()) as u64) > device.limits().max_buffer_size
            {
                return Err("native world mesh exceeds device buffer capacity");
            }
            self.buffers = Some(Buffers {
                generation: view.ground.generation,
                vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("chapel-world-vertices"),
                    contents: vertex_bytes,
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("chapel-world-indices"),
                    contents: index_bytes,
                    usage: wgpu::BufferUsages::INDEX,
                }),
            });
            stats.bytes = vertex_bytes.len() + index_bytes.len();
        }
        self.batches.clear();
        for piece in view.mesh.pieces.iter().filter(|piece| {
            view.arena.map_or_else(
                || piece.visible(view.camera),
                |arena| piece.visible_in_arena(arena),
            )
        }) {
            let fades = view.arena.is_none() && piece.obstructs(view.player_anchor);
            stats.pieces += 1;
            stats.triangles += piece.indices.len() / 3;
            if let Some((range, last_fades)) = self.batches.last_mut()
                && range.end == piece.indices.start
                && *last_fades == fades
            {
                range.end = piece.indices.end;
            } else {
                self.batches.push((piece.indices.clone(), fades));
            }
        }
        stats.draws = self.batches.len();
        self.shadow_batches.clear();
        if lighting.shadow_size > 0 {
            for piece in mesh.pieces.iter().filter(|piece| {
                piece.casts_shadow_near(lighting.center, lighting.shadow_radius + 96.0)
            }) {
                if let Some(batch) = self.shadow_batches.last_mut()
                    && batch.end == piece.indices.start
                {
                    batch.end = piece.indices.end;
                } else {
                    self.shadow_batches.push(piece.indices.clone());
                }
            }
        }
        stats.shadow_draws = self.shadow_batches.len();
        Ok(stats)
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let buffers = self.buffers.as_ref().expect("world mesh prepared");
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, buffers.vertices.slice(..));
        pass.set_index_buffer(buffers.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (range, fades) in &self.batches {
            let instance = u32::from(*fades);
            pass.draw_indexed(range.clone(), 0, instance..instance + 1);
        }
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>) {
        let buffers = self.buffers.as_ref().expect("world mesh prepared");
        pass.set_vertex_buffer(0, buffers.vertices.slice(..));
        pass.set_index_buffer(buffers.indices.slice(..), wgpu::IndexFormat::Uint32);
        for range in &self.shadow_batches {
            pass.draw_indexed(range.clone(), 0, 0..1);
        }
    }
}

fn material_texel(material: u32, x: u32, y: u32) -> [u8; 4] {
    let grain = |a: u32, b: u32| -> i32 {
        let seed = a.wrapping_mul(1_548_277) ^ b.wrapping_mul(872_719);
        ((seed ^ (seed >> 9)).wrapping_mul(2_654_435_761) % 31) as i32 - 15
    };
    let noise = grain(x, y);
    let weather = grain(x / 4, y / 4);
    let (base, variation) = match material {
        0 | 3 => {
            let row = y / 8;
            let seam = (x + (row % 2) * 8) % 16;
            let base = if material == 0 {
                [136, 132, 128]
            } else {
                [94, 96, 111]
            };
            let mortar = if y.is_multiple_of(8) || seam == 0 {
                -37
            } else if y % 8 == 1 || seam == 1 {
                15
            } else {
                0
            };
            (
                base,
                mortar + grain((x + (row % 2) * 8) / 16, row) + noise / 3 + weather / 2,
            )
        }
        1 => (
            [101, 64, 42],
            grain(x / 8, y) + noise / 4 - i32::from(y.is_multiple_of(7)) * 19,
        ),
        2 => (
            [149, 106, 56],
            noise / 2 + weather + i32::from(y % 8 == 1) * 17,
        ),
        4 => ([72, 84, 56], weather + noise / 2),
        5 => (
            [104, 44, 57],
            weather + noise / 4 - i32::from(x.is_multiple_of(3)) * 8,
        ),
        6 => (
            [73, 125, 140],
            weather / 2 + i32::from(x + y < TILE / 2) * 23,
        ),
        7 => ([47, 85, 97], weather / 3 + noise / 4),
        _ => ([103, 80, 147], weather + noise / 2),
    };
    let [r, g, b] = base.map(|v| (v + variation).clamp(0, 255) as u8);
    [r, g, b, 255]
}
