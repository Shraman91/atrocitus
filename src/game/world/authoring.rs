//! Optional map authoring data shared by the runtime and the standalone editor.

use super::{Collider, ForestPartConfig};
use crate::engine::Color;
use serde::{Deserialize, Serialize};

pub const TILE_SIZE: usize = 16;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomDetails {
    pub tiles: Vec<PaintedTile>,
    pub collision: Vec<AreaRect>,
    pub geometry: Vec<RoomGeometry>,
    pub fog: Option<RoomFog>,
    pub camera: Option<RoomCamera>,
}

impl RoomDetails {
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
            && self.collision.is_empty()
            && self.geometry.is_empty()
            && self.fog.is_none()
            && self.camera.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomMaterial {
    Limestone,
    Shale,
    Moss,
    BlackOak,
    Bronze,
    Cloth,
    Glass,
    Water,
    Arcane,
}

impl RoomMaterial {
    pub const ALL: [Self; 9] = [
        Self::Limestone,
        Self::Shale,
        Self::Moss,
        Self::BlackOak,
        Self::Bronze,
        Self::Cloth,
        Self::Glass,
        Self::Water,
        Self::Arcane,
    ];

    pub const fn color(self) -> Color {
        match self {
            Self::Limestone => Color::rgb(108, 105, 111),
            Self::Shale => Color::rgb(59, 66, 82),
            Self::Moss => Color::rgb(66, 89, 61),
            Self::BlackOak => Color::rgb(80, 55, 39),
            Self::Bronze => Color::rgb(163, 120, 66),
            Self::Cloth => Color::rgb(130, 48, 65),
            Self::Glass => Color::rgb(97, 152, 152),
            Self::Water => Color::rgb(39, 81, 91),
            Self::Arcane => Color::rgb(106, 75, 149),
        }
    }

    #[cfg(feature = "gpu")]
    fn mesh_material(self) -> crate::engine::world_mesh::Material {
        use crate::engine::world_mesh::Material;
        match self {
            Self::Limestone => Material::Limestone,
            Self::Shale => Material::Shale,
            Self::Moss => Material::Moss,
            Self::BlackOak => Material::BlackOak,
            Self::Bronze => Material::Bronze,
            Self::Cloth => Material::Cloth,
            Self::Glass => Material::Glass,
            Self::Water => Material::Water,
            Self::Arcane => Material::Arcane,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PaintedTile {
    pub column: usize,
    pub row: usize,
    pub material: RoomMaterial,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AreaRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub depth: f32,
}

impl AreaRect {
    pub fn collider(self) -> Collider {
        Collider::new(self.x, self.y, self.width, self.depth)
    }

    fn contains(self, x: f32, y: f32) -> bool {
        (self.x..=self.x + self.width).contains(&x) && (self.y..=self.y + self.depth).contains(&y)
    }

    fn fits(self, part: &ForestPartConfig) -> bool {
        self.x >= 0.0
            && self.y >= 0.0
            && self.width > 0.0
            && self.depth > 0.0
            && self.x + self.width <= part.width as f32
            && self.y + self.depth <= part.height as f32
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RoomGeometry {
    pub footprint: AreaRect,
    pub height: f32,
    pub material: RoomMaterial,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RoomFog {
    pub color: (u8, u8, u8),
    pub density: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RoomCamera {
    pub focus: (f32, f32),
    pub yaw: f32,
    pub zoom: f32,
}

impl RoomDetails {
    pub(super) fn validate(part: &ForestPartConfig, errors: &mut Vec<String>) {
        let details = &part.details;
        let key = part.id;
        let point = |(x, y): (f32, f32)| {
            (0.0..=part.width as f32).contains(&x) && (0.0..=part.height as f32).contains(&y)
        };
        let mut painted = std::collections::HashSet::new();
        for tile in &details.tiles {
            if tile.column >= part.width.div_ceil(TILE_SIZE)
                || tile.row >= part.height.div_ceil(TILE_SIZE)
                || !painted.insert((tile.column, tile.row))
            {
                errors.push(format!(
                    "{key:?} invalid or repeated tile ({}, {})",
                    tile.column, tile.row
                ));
            }
        }
        for (index, rect) in details.collision.iter().copied().enumerate() {
            if !rect.fits(part)
                || rect.contains(part.player_spawn.0, part.player_spawn.1)
                || part
                    .bonfire
                    .as_ref()
                    .is_some_and(|fire| rect.contains(fire.x, fire.y))
                || part.stage_center.is_some_and(|(x, y)| {
                    let dx = x - x.clamp(rect.x, rect.x + rect.width);
                    let dy = y - y.clamp(rect.y, rect.y + rect.depth);
                    dx.hypot(dy) < part.stage_radius.unwrap_or(60.0)
                })
            {
                errors.push(format!("{key:?} collision {index} is outside the room or covers a spawn, checkpoint, or arena"));
            }
        }
        for (index, object) in details.geometry.iter().enumerate() {
            if !object.footprint.fits(part) || !(1.0..=160.0).contains(&object.height) {
                errors.push(format!(
                    "{key:?} geometry {index} has an invalid footprint or height"
                ));
            }
        }
        if let Some(fog) = details.fog
            && !(0.0..=1.0).contains(&fog.density)
        {
            errors.push(format!("{key:?} fog density must be in 0..=1"));
        }
        if let Some(camera) = details.camera
            && (!point(camera.focus)
                || !camera.yaw.is_finite()
                || !(0.03..=4.0).contains(&camera.zoom))
        {
            errors.push(format!("{key:?} invalid editor camera"));
        }
        if part.stage_center.is_some_and(|center| !point(center))
            || part.stage_radius.is_some_and(|radius| {
                !radius.is_finite() || radius <= 0.0 || radius > part.width.min(part.height) as f32
            })
        {
            errors.push(format!("{key:?} invalid arena center or radius"));
        }
        for (index, light) in part.torches.iter().enumerate() {
            if !point((light.x, light.y))
                || !(1.0..=1024.0).contains(&light.radius)
                || !(0.0..=8.0).contains(&light.intensity)
                || !(0.0..=1.0).contains(&light.flicker)
            {
                errors.push(format!("{key:?} invalid light {index}"));
            }
        }
    }

    pub(super) fn paint(&self, width: usize, height: usize, pixels: &mut [Color]) {
        for tile in &self.tiles {
            let x = tile.column.saturating_mul(TILE_SIZE);
            let y = tile.row.saturating_mul(TILE_SIZE);
            for row in y..y.saturating_add(TILE_SIZE).min(height) {
                for col in x..x.saturating_add(TILE_SIZE).min(width) {
                    let grain = super::terrain::grain(col, row);
                    let seam = if col.is_multiple_of(TILE_SIZE) || row.is_multiple_of(TILE_SIZE) {
                        0.75
                    } else {
                        1.0
                    };
                    pixels[row * width + col] =
                        tile.material.color().scale(seam * (0.9 + grain * 0.2));
                }
            }
        }
    }

    #[cfg(feature = "gpu")]
    pub(crate) fn append_geometry(&self, mesh: &mut crate::engine::world_mesh::WorldMesh) {
        for object in &self.geometry {
            let AreaRect { x, y, width, depth } = object.footprint;
            mesh.piece(true, |mesh| {
                mesh.prism(
                    [x, 0.0, y],
                    [x + width, object.height, y + depth],
                    object.material.mesh_material(),
                    object.material.color(),
                );
            });
        }
    }
}
