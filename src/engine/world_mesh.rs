//! Height-bearing visual geometry. Grades, anchors and footprints here do not
//! participate in collision, navigation, or persistence.

use super::Color;
use crate::game::camera::encounter::View;
use std::ops::Range;

/// A 52 degree orthographic pitch, compensated to preserve a 1:1 ground map.
pub const HEIGHT_TO_SCREEN: f32 = 0.781_285_64;

pub fn project([x, height, z]: [f32; 3]) -> [f32; 2] {
    [x, z - height * HEIGHT_TO_SCREEN]
}

#[derive(Clone, Copy, Debug)]
pub struct CameraDepth {
    pub far: f32,
    pub span: f32,
}

impl CameraDepth {
    pub fn for_ground(ground_height: u32) -> Self {
        // Padding covers architecture and high sprites on either edge.
        Self {
            far: ground_height as f32 + 128.0,
            span: ground_height as f32 + 256.0,
        }
    }

    pub fn of(self, height: f32, z: f32) -> f32 {
        0.12 + 0.80 * ((self.far - z - height / HEIGHT_TO_SCREEN) / self.span).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Material {
    Ground,
    Limestone,
    BlackOak,
    Bronze,
    Shale,
    Moss,
    InteriorWall,
    Cloth,
    Glass,
    Water,
    Arcane,
}

impl Material {
    /// Roughness, metallic response, emissive strength and coverage.
    pub(crate) const fn surface(self) -> [f32; 4] {
        match self {
            Self::Ground => [0.91, 0.00, 0.00, 1.0],
            Self::Limestone | Self::InteriorWall => [0.84, 0.00, 0.00, 1.0],
            Self::BlackOak => [0.72, 0.00, 0.00, 1.0],
            Self::Bronze => [0.37, 0.68, 0.00, 1.0],
            Self::Shale => [0.71, 0.09, 0.00, 1.0],
            Self::Moss => [0.95, 0.00, 0.00, 1.0],
            Self::Cloth => [0.93, 0.00, 0.00, 1.0],
            Self::Glass => [0.18, 0.00, 0.00, 0.67],
            Self::Water => [0.21, 0.00, 0.00, 1.0],
            Self::Arcane => [0.41, 0.13, 0.65, 1.0],
        }
    }
}

pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub tint: Color,
    pub material: Material,
}

pub struct MeshPiece {
    pub indices: Range<u32>,
    pub projected_bounds: [f32; 4],
    pub front_z: f32,
    pub obstruction: bool,
    bounds: [[f32; 3]; 2],
}

impl MeshPiece {
    pub(crate) fn casts_shadow_near(&self, center: [f32; 2], radius: f32) -> bool {
        let [lo, hi] = self.bounds;
        hi[1] > 0.5
            && lo[0] <= center[0] + radius
            && hi[0] >= center[0] - radius
            && lo[2] <= center[1] + radius
            && hi[2] >= center[1] - radius
    }

    pub fn visible_in_arena(&self, view: View) -> bool {
        let [lo, hi] = self.bounds;
        let mut visible = [false; 4];
        let mut clipped = false;
        let mut in_front = false;
        for x in [lo[0], hi[0]] {
            for elevation in [lo[1], hi[1]] {
                for z in [lo[2], hi[2]] {
                    if view.w_at(view.depth(x, z)) < 0.15 {
                        clipped = true;
                        continue;
                    }
                    in_front = true;
                    let (sx, sy, scale) = view.project(x, z);
                    let sy = sy
                        - (HEIGHT_TO_SCREEN + (1.0 - HEIGHT_TO_SCREEN) * view.blend)
                            * elevation
                            * scale;
                    visible[0] |= sx >= 0.0;
                    visible[1] |= sx <= view.w;
                    visible[2] |= sy >= 0.0;
                    visible[3] |= sy <= view.h;
                }
            }
        }
        in_front && (clipped || visible.into_iter().all(|on_side| on_side))
    }

    pub fn visible(&self, [left, top, w, h]: [f32; 4]) -> bool {
        let [x0, y0, x1, y1] = self.projected_bounds;
        x1 > left && y1 > top && x0 < left + w && y0 < top + h
    }

    pub fn obstructs(&self, player: [f32; 2]) -> bool {
        let [x, z] = player;
        let [x0, y0, x1, y1] = self.projected_bounds;
        self.obstruction
            && self.front_z > z + 1.0
            && x + 6.0 > x0
            && x - 6.0 < x1
            && z - 26.0 < y1
            && z - 1.0 > y0
    }
}

#[derive(Default)]
pub struct WorldMesh {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
    pub pieces: Vec<MeshPiece>,
}

impl WorldMesh {
    pub fn chunked_floor(width: usize, height: usize) -> Self {
        const SIDE: usize = 64;
        let mut mesh = Self::default();
        for z in (0..height).step_by(SIDE) {
            for x in (0..width).step_by(SIDE) {
                let (a, b) = (x as f32, z as f32);
                let c = (x + SIDE).min(width) as f32;
                let d = (z + SIDE).min(height) as f32;
                let w = width as f32;
                let h = height as f32;
                mesh.piece(false, |mesh| {
                    mesh.face(
                        [[a, 0., b], [a, 0., d], [c, 0., d], [c, 0., b]],
                        [
                            [a / w, b / h],
                            [a / w, d / h],
                            [c / w, d / h],
                            [c / w, b / h],
                        ],
                        Material::Ground,
                        Color::WHITE,
                    )
                });
            }
        }
        mesh
    }

    pub fn piece(&mut self, obstruction: bool, build: impl FnOnce(&mut Self)) {
        let first_vertex = self.vertices.len();
        let first_index = self.indices.len() as u32;
        build(self);
        if first_vertex == self.vertices.len() {
            return;
        }
        let mut bounds = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        let mut front_z = f32::NEG_INFINITY;
        let mut volume = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for vertex in &self.vertices[first_vertex..] {
            let [x, y] = project(vertex.position);
            bounds = [
                bounds[0].min(x),
                bounds[1].min(y),
                bounds[2].max(x),
                bounds[3].max(y),
            ];
            front_z = front_z.max(vertex.position[2]);
            for (axis, v) in vertex.position.into_iter().enumerate() {
                volume[0][axis] = volume[0][axis].min(v);
                volume[1][axis] = volume[1][axis].max(v);
            }
        }
        self.pieces.push(MeshPiece {
            indices: first_index..self.indices.len() as u32,
            projected_bounds: bounds,
            front_z,
            obstruction,
            bounds: volume,
        });
    }

    pub fn face(
        &mut self,
        positions: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
        material: Material,
        tint: Color,
    ) {
        let [a, b, c, _] = positions;
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let cross = [
            d[1] * e[2] - d[2] * e[1],
            d[2] * e[0] - d[0] * e[2],
            d[0] * e[1] - d[1] * e[0],
        ];
        let length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        if length <= f32::EPSILON {
            return;
        }
        let normal = cross.map(|v| v / length);
        let first = self.vertices.len() as u32;
        self.vertices.extend(
            positions
                .into_iter()
                .zip(uv)
                .map(|(position, uv)| MeshVertex {
                    position,
                    normal,
                    uv,
                    tint,
                    material,
                }),
        );
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|index| first + index));
    }

    pub fn surface(&mut self, positions: [[f32; 3]; 4], material: Material, tint: Color) {
        let distance = |a: usize, b: usize| {
            let [x, y, z] = positions[a];
            let [u, v, w] = positions[b];
            ((x - u).powi(2) + (y - v).powi(2) + (z - w).powi(2)).sqrt() / 19.0
        };
        let (s, t) = (distance(0, 1), distance(1, 2));
        self.face(
            positions,
            [[0., 0.], [s, 0.], [s, t], [0., t]],
            material,
            tint,
        );
    }

    pub fn prism(
        &mut self,
        [left, bottom, back]: [f32; 3],
        [right, top, front]: [f32; 3],
        material: Material,
        tint: Color,
    ) {
        let a = [left, bottom, back];
        let b = [right, bottom, back];
        let c = [right, top, back];
        let d = [left, top, back];
        let e = [left, bottom, front];
        let f = [right, bottom, front];
        let g = [right, top, front];
        let h = [left, top, front];
        for positions in [
            [d, h, g, c],
            [e, f, g, h],
            [f, b, c, g],
            [a, e, h, d],
            [b, a, d, c],
        ] {
            self.surface(positions, material, tint);
        }
    }
}
