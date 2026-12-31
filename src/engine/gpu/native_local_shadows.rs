//! A small polar visibility cache for floor-level light from bonfires and torches.

use crate::engine::world_scene::WorldView;

use super::native::texture;
use super::world_atlas::upload;

const BINS: u32 = 128;
const ROWS: usize = 12;
const CAST_HEIGHT: f32 = 12.0;
type Segment = [[f32; 2]; 2];

pub(super) struct LocalShadows {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    generation: Option<u64>,
    segments: Vec<Segment>,
    slots: [Option<[f32; 3]>; ROWS],
}

impl LocalShadows {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = texture(
            device,
            "native-local-light-visibility",
            [BINS, ROWS as u32],
            wgpu::TextureFormat::R32Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        Self {
            view: texture.create_view(&Default::default()),
            texture,
            generation: None,
            segments: Vec::new(),
            slots: [None; ROWS],
        }
    }

    pub fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        view: &WorldView<'_>,
        lights: &mut [[[f32; 4]; 2]],
        budget: usize,
    ) -> usize {
        for light in &mut *lights {
            light[1][3] = 0.0;
        }
        if budget == 0 {
            return 0;
        }
        if self.generation != Some(view.ground.generation) {
            self.generation = Some(view.ground.generation);
            self.slots.fill(None);
            self.segments.clear();
            self.segments
                .extend(view.mesh.indices.chunks_exact(3).filter_map(|tri| {
                    let positions =
                        [tri[0], tri[1], tri[2]].map(|i| view.mesh.vertices[i as usize].position);
                    cross_section(positions)
                }));
        }
        let mut used = [false; ROWS];
        let mut writes = 0;
        for light in lights
            .iter_mut()
            .filter(|light| light[0][2] > 55.0)
            .take(budget)
        {
            let [x, z, radius, _] = light[0];
            let key = [x, z, radius];
            let resident = self.slots.iter().position(|slot| *slot == Some(key));
            let row = resident.unwrap_or_else(|| {
                self.slots
                    .iter()
                    .zip(used)
                    .position(|(slot, used)| slot.is_none() && !used)
                    .or_else(|| used.iter().position(|used| !used))
                    .expect("local shadow budget fits the row cache")
            });
            if resident.is_none() {
                let samples: [f32; BINS as usize] = std::array::from_fn(|i| {
                    let angle = (i as f32 + 0.5) * std::f32::consts::TAU / BINS as f32;
                    let (s, c) = angle.sin_cos();
                    self.segments
                        .iter()
                        .filter_map(|&segment| ray_hit([x, z], [c, s], segment))
                        .fold(radius, f32::min)
                });
                upload(
                    queue,
                    &self.texture,
                    [0, row as u32],
                    [BINS, 1],
                    4,
                    bytemuck::cast_slice(&samples),
                );
                self.slots[row] = Some(key);
                writes += 1;
            }
            used[row] = true;
            light[1][3] = row as f32 + 1.0;
        }
        writes
    }
}

fn cross_section(triangle: [[f32; 3]; 3]) -> Option<Segment> {
    let mut points = [[0.0; 2]; 2];
    let mut count = 0;
    for (a, b) in [
        (triangle[0], triangle[1]),
        (triangle[1], triangle[2]),
        (triangle[2], triangle[0]),
    ] {
        if (a[1] < CAST_HEIGHT) == (b[1] < CAST_HEIGHT) {
            continue;
        }
        let t = (CAST_HEIGHT - a[1]) / (b[1] - a[1]);
        points[count] = [a[0] + t * (b[0] - a[0]), a[2] + t * (b[2] - a[2])];
        count += 1;
    }
    (count == 2 && points[0] != points[1]).then_some(points)
}

fn ray_hit(origin: [f32; 2], direction: [f32; 2], [a, b]: Segment) -> Option<f32> {
    let cross = |u: [f32; 2], v: [f32; 2]| u[0] * v[1] - u[1] * v[0];
    let wall = [b[0] - a[0], b[1] - a[1]];
    let offset = [a[0] - origin[0], a[1] - origin[1]];
    let determinant = cross(direction, wall);
    if determinant.abs() < 0.0001 {
        return None;
    }
    let distance = cross(offset, wall) / determinant;
    let edge = cross(offset, direction) / determinant;
    // A mount or wall face immediately adjacent to the flame cannot enclose it.
    (distance >= 2.5 && (0.0..=1.0).contains(&edge)).then_some(distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_section_blocks_floor_light_and_leaves_a_raised_arch_open() {
        let wall = [[10.0, 0.0, -10.0], [10.0, 24.0, -10.0], [10.0, 24.0, 10.0]];
        let section = cross_section(wall).unwrap();
        assert_eq!(ray_hit([0.0, 0.0], [1.0, 0.0], section), Some(10.0));
        assert_eq!(ray_hit([0.0, 2.0], [1.0, 0.0], section), None);
        assert!(cross_section(wall.map(|[x, y, z]| [x, y + 14.0, z])).is_none());
    }
}
