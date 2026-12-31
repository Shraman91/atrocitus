//! Orthographic light-space pass for architecture and cutout actor sheets.

use std::ops::Range;

use super::native::{DEPTH_FORMAT, INSTANCE_LAYOUT, texture};
use super::native_mesh::{MESH_VERTEX_LAYOUT, MeshGpu};

pub(super) struct ShadowMap {
    pub size: u32,
    pub view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    mesh: wgpu::RenderPipeline,
    sprite: wgpu::RenderPipeline,
}

impl ShadowMap {
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        uniforms: &wgpu::Buffer,
        albedo: &wgpu::Texture,
        nearest: &wgpu::Sampler,
    ) -> Self {
        // The caster layout has no shadow texture binding, so the receiver's
        // texture can safely be used as the depth attachment here.
        let bindings = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native-shadow-casters"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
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
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("native-shadow-caster-resources"),
            layout: &bindings,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &albedo.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(nearest),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native-shadow-layout"),
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let pipeline =
            |entry: &'static str, vertex: wgpu::VertexBufferLayout<'static>, cutout: bool| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: shader,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        buffers: &[Some(vertex)],
                    },
                    fragment: cutout.then_some(wgpu::FragmentState {
                        module: shader,
                        entry_point: Some("fs_shadow_sprite"),
                        compilation_options: Default::default(),
                        targets: &[],
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState {
                            constant: 2,
                            slope_scale: 0.8,
                            clamp: 0.0,
                        },
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
            };
        Self {
            bind_group,
            size: 0,
            view: shadow_view(device, 1),
            mesh: pipeline("vs_shadow_mesh", MESH_VERTEX_LAYOUT, false),
            sprite: pipeline("vs_shadow_sprite", INSTANCE_LAYOUT, true),
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, size: u32) -> bool {
        if size == self.size {
            return false;
        }
        self.view = shadow_view(device, size.max(1));
        self.size = size;
        true
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        mesh: &MeshGpu,
        sprites: &wgpu::Buffer,
        range: Range<u32>,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        if self.size == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("native-directional-shadow-pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_pipeline(&self.mesh);
        mesh.draw_shadow(&mut pass);
        if !range.is_empty() {
            pass.set_pipeline(&self.sprite);
            pass.set_vertex_buffer(0, sprites.slice(..));
            pass.draw(0..6, range);
        }
    }
}

fn shadow_view(device: &wgpu::Device, size: u32) -> wgpu::TextureView {
    texture(
        device,
        "native-directional-shadow-map",
        [size; 2],
        DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    )
    .create_view(&Default::default())
}
