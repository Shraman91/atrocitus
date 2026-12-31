use crate::engine::world_scene::{ImageId, ImageSource, WorldImages};
use std::collections::HashMap;

const SIZE: u32 = 2048;
const PAD: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ImageKey {
    BankSprite(usize),
    Glow(usize),
    Mantle(usize),
    GridFrame(&'static str, usize),
    EncounterFrame(&'static str, usize),
}

pub(super) struct AtlasEntry {
    pub uv: [f32; 4],
    pub alpha_edges: bool,
}

pub(super) struct WorldAtlas {
    pub color: wgpu::Texture,
    pub emission: wgpu::Texture,
    pub normal: wgpu::Texture,
    pub entries: Vec<AtlasEntry>,
    keys: HashMap<ImageKey, ImageId>,
    cursor: [u32; 2],
    row_height: u32,
}

impl WorldAtlas {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = |label, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent(SIZE, SIZE),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        Self {
            color: texture("world-sprite-atlas", wgpu::TextureFormat::Rgba8UnormSrgb),
            emission: texture("world-emission-atlas", wgpu::TextureFormat::R8Unorm),
            normal: texture("world-normal-atlas", wgpu::TextureFormat::Rgba8Unorm),
            entries: Vec::new(),
            keys: HashMap::new(),
            cursor: [PAD, PAD],
            row_height: 0,
        }
    }
}

/// The raster keys refer to immutable `SpriteBank` storage for the lifetime of
/// this atlas. A future bank swap or hot reload must create a new residency set.
pub(super) struct AtlasWriter<'a> {
    pub atlas: &'a mut WorldAtlas,
    pub queue: &'a wgpu::Queue,
    pub bytes: usize,
    pub overflow: bool,
}

impl WorldImages for AtlasWriter<'_> {
    fn resolve(&mut self, source: ImageSource<'_>) -> Option<ImageId> {
        let (key, w, h) = match source {
            ImageSource::Sprite(sprite) => (
                ImageKey::BankSprite(sprite.pixels.as_ptr() as usize),
                sprite.width as u32,
                sprite.height as u32,
            ),
            ImageSource::Glow(sprite) => (
                ImageKey::Glow(sprite.pixels.as_ptr() as usize),
                sprite.width as u32,
                sprite.height as u32,
            ),
            ImageSource::Mantle(frame) => (
                ImageKey::Mantle(frame.albedo.pixels.as_ptr() as usize),
                frame.albedo.width as u32,
                frame.albedo.height as u32,
            ),
            ImageSource::Grid(sprite, frame) => {
                let (w, h) = sprite.size();
                (ImageKey::GridFrame(sprite.name, frame), w as u32, h as u32)
            }
            ImageSource::Encounter(sprite, frame) => {
                let (w, h) = sprite.size();
                (
                    ImageKey::EncounterFrame(sprite.name, frame),
                    w as u32,
                    h as u32,
                )
            }
        };
        if let Some(id) = self.atlas.keys.get(&key) {
            return Some(*id);
        }
        if w == 0 || h == 0 {
            return None;
        }
        let atlas = &mut self.atlas;
        if atlas.cursor[0] + w + PAD > SIZE {
            atlas.cursor = [PAD, atlas.cursor[1] + atlas.row_height + PAD];
            atlas.row_height = 0;
        }
        let [x, y] = atlas.cursor;
        if w + 2 * PAD > SIZE || y + h + PAD > SIZE {
            self.overflow = true;
            return None;
        }

        let mut rgba = vec![0; (w * h * 4) as usize];
        let mut emission = vec![0; (w * h) as usize];
        let mut alpha_edges = false;
        let grid_pixel = |x, y, rgb: [u8; 3], emissive| {
            if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                let index = y as usize * w as usize + x as usize;
                rgba[index * 4..index * 4 + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                emission[index] = if emissive { 255 } else { 0 };
            }
        };
        match source {
            ImageSource::Sprite(sprite)
            | ImageSource::Glow(sprite)
            | ImageSource::Mantle(crate::assets::mantles::MantleFrame { albedo: sprite, .. }) => {
                for (pixel, out) in sprite.pixels.iter().zip(rgba.chunks_exact_mut(4)) {
                    out.copy_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
                    alpha_edges |= pixel.a != 0 && pixel.a != 255;
                }
            }
            ImageSource::Grid(sprite, frame) => {
                sprite.draw_frame(frame, w as i32 / 2, h as i32, false, grid_pixel);
            }
            ImageSource::Encounter(sprite, frame) => {
                sprite.draw_cinematic_frame_at(frame, 0, 0, false, grid_pixel);
            }
        }
        if let ImageSource::Glow(sprite) = source {
            for (out, pixel) in emission.iter_mut().zip(&sprite.pixels) {
                let ember = pixel.r > 170 && pixel.g > 75 && pixel.r > pixel.b.saturating_add(55);
                let spore = pixel.g > 146 && pixel.b > 122 && pixel.g > pixel.r.saturating_add(21);
                if ember || spore {
                    *out = pixel.a - pixel.a / 4;
                }
            }
        }
        let normal = if let ImageSource::Mantle(frame) = source {
            for (out, pixel) in emission.iter_mut().zip(&frame.emissive.pixels) {
                *out = (u16::from(pixel.r) * u16::from(pixel.a) / 255) as u8;
            }
            frame
                .normal
                .pixels
                .iter()
                .flat_map(|p| [p.r, p.g, p.b, p.a])
                .collect::<Vec<_>>()
        } else {
            [128, 128, 255, 0].repeat((w * h) as usize)
        };
        upload(self.queue, &atlas.color, [x, y], [w, h], 4, &rgba);
        upload(self.queue, &atlas.emission, [x, y], [w, h], 1, &emission);
        upload(self.queue, &atlas.normal, [x, y], [w, h], 4, &normal);
        self.bytes += rgba.len() + emission.len() + normal.len();
        let id = ImageId(atlas.entries.len() as u32);
        atlas.entries.push(AtlasEntry {
            uv: [x, y, x + w, y + h].map(|v| v as f32 / SIZE as f32),
            alpha_edges,
        });
        atlas.keys.insert(key, id);
        atlas.cursor[0] += w + PAD;
        atlas.row_height = atlas.row_height.max(h);
        Some(id)
    }
}

pub(super) const fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

pub(super) fn upload(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    [x, y]: [u32; 2],
    [w, h]: [u32; 2],
    channels: u32,
    bytes: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * channels),
            rows_per_image: Some(h),
        },
        extent(w, h),
    );
}
