pub mod authoring;
pub(crate) mod scenery;
pub(crate) mod terrain;

use crate::assets::palette::Palette;
use crate::assets::sprites::{Sprite, SpriteBank};
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::lighting::{PointLight, ShadowCaster};
use crate::engine::pathfinding::NavGrid;

#[derive(Debug, Clone, Copy)]
pub struct Collider {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Collider {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn intersects(&self, other: &Collider) -> bool {
        self.x < other.x + other.w
            && self.x + self.w > other.x
            && self.y < other.y + other.h
            && self.y + self.h > other.y
    }
}

pub struct PropInstance {
    pub x: i32,
    pub y: i32,
    pub base_y: i32,
    pub sprite_index: PropType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PropType {
    // Colosseum Props
    ColosseumArch,
    BrokenColumn,
    GateOfTrials,
    WeaponRack,
    TrainingDummy,
    SpectatorStand,
    TatteredBanner,
    BonePile,
    HeadlessGladiator,
    HangingCage,
    WallTorch,
    FallenArchRubble,

    // First Area Props (Part 1: Chapel)
    ChapelAltar,
    ChapelPew,
    GraveStone,
    RottingCorpse,
    ChapelArch,

    // First Area Props (Part 2: Autumn Woods)
    AutumnTree,
    FallenLog,
    BrokenCart,
    WoodenFence,

    // First Area Props (Part 3: Deep Forest)
    GnarledTree,
    GlowingMushrooms,
    RootBriar,
    RottenStump,

    // First Area Props (Part 4: Castle Boss Area)
    CastlePillar,
    GargoyleStatue,
    CastleBrazier,
    CastleBanner,

    // Fog Wall
    FogWallGate,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TorchConfig {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub intensity: f32,
    pub color: (u8, u8, u8),
    pub flicker: f32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LightShaftConfig {
    pub start_x: f32,
    pub start_y: f32,
    pub end_x: f32,
    pub end_y: f32,
    pub width: f32,
    pub alpha: u8,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PropConfig {
    pub x: i32,
    pub y: i32,
    pub prop_type: PropType,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ColosseumConfig {
    pub width: usize,
    pub height: usize,
    pub ambient_color: (u8, u8, u8),
    pub dais_radius_x: f32,
    pub dais_radius_y: f32,
    pub step_count: usize,
    pub gate_x: f32,
    pub gate_y: f32,
    pub torches: Vec<TorchConfig>,
    pub light_shafts: Vec<LightShaftConfig>,
    pub props: Vec<PropConfig>,
}

impl ColosseumConfig {
    pub fn load() -> Self {
        if let Some(cfg) = std::fs::read_to_string("data/colosseum.ron")
            .ok()
            .and_then(|content| ron::from_str::<ColosseumConfig>(&content).ok())
        {
            return cfg;
        }
        Self::fallback_default()
    }

    pub fn fallback_default() -> Self {
        ron::from_str(include_str!("../../data/colosseum.ron"))
            .expect("bundled colosseum configuration must be valid RON")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ForestPartId {
    Chapel,
    AutumnWoods,
    DeepForest,
    CastleKeep,
}

impl ForestPartId {
    pub fn display_title(&self) -> &'static str {
        match self {
            ForestPartId::Chapel => "THE DESECRATED CHAPEL",
            ForestPartId::AutumnWoods => "THE AUTUMNAL WOODS",
            ForestPartId::DeepForest => "THE GLOOMWOOD DEEP",
            ForestPartId::CastleKeep => "THE DREAD KEEP",
        }
    }

    pub fn next(&self) -> Option<ForestPartId> {
        match self {
            ForestPartId::Chapel => Some(ForestPartId::AutumnWoods),
            ForestPartId::AutumnWoods => Some(ForestPartId::DeepForest),
            ForestPartId::DeepForest => Some(ForestPartId::CastleKeep),
            ForestPartId::CastleKeep => None,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FogWallConfig {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub target_part: ForestPartId,
    pub target_spawn: (f32, f32),
    pub prompt: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EnemySpawnConfig {
    pub kind: crate::game::enemy::EnemyKind,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ForestPartConfig {
    pub id: ForestPartId,
    pub name: String,
    pub subtitle: String,
    pub width: usize,
    pub height: usize,
    pub ambient_color: (u8, u8, u8),
    pub bonfire: Option<BonfireConfig>,
    pub player_spawn: (f32, f32),
    pub colosseum_gate: Option<(f32, f32)>,
    pub fog_wall: Option<FogWallConfig>,
    pub return_fog_wall: Option<FogWallConfig>,
    pub stage_center: Option<(f32, f32)>,
    pub stage_radius: Option<f32>,
    pub torches: Vec<TorchConfig>,
    pub props: Vec<PropConfig>,
    pub enemy_spawns: Vec<EnemySpawnConfig>,
    #[serde(default)]
    pub ground_items: Vec<crate::game::inventory::GroundItemConfig>,
    #[serde(default)]
    pub trails: Vec<Vec<(f32, f32)>>,
    #[serde(default)]
    pub landmarks: Vec<ForestLandmark>,
    #[serde(default, skip_serializing_if = "authoring::RoomDetails::is_empty")]
    pub details: authoring::RoomDetails,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ForestLandmark {
    pub name: String,
    pub position: (f32, f32),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BonfireConfig {
    pub x: f32,
    pub y: f32,
    pub name: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ForestAreaConfig {
    pub title: String,
    pub parts: Vec<ForestPartConfig>,
}

impl ForestAreaConfig {
    pub fn load() -> Self {
        if let Some(modded) = crate::game::mods::active_forest_area() {
            return modded.clone();
        }
        if let Some(cfg) = std::fs::read_to_string("data/areas/forest.ron")
            .ok()
            .and_then(|content| ron::from_str::<ForestAreaConfig>(&content).ok())
        {
            return cfg;
        }
        Self::fallback_default()
    }

    pub fn get_part(&self, id: ForestPartId) -> Option<&ForestPartConfig> {
        self.parts.iter().find(|p| p.id == id)
    }

    /// Validates part uniqueness, bounds for spawns/bonfires/loot, and fog-wall gateway links.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.title.trim().is_empty() {
            errors.push("area title must not be empty".into());
        }
        if self.parts.is_empty() {
            errors.push("area must contain at least one part".into());
            return Err(errors);
        }

        let mut seen = std::collections::HashSet::new();
        for part in &self.parts {
            let key = format!("{:?}", part.id);
            if !seen.insert(key.clone()) {
                errors.push(format!("duplicate part id {key}"));
            }
            if part.width == 0 || part.height == 0 {
                errors.push(format!("part {key} must have positive width and height"));
                continue;
            }
            authoring::RoomDetails::validate(part, &mut errors);
            let w = part.width as f32;
            let h = part.height as f32;
            let in_bounds = |x: f32, y: f32| x >= 0.0 && x <= w && y >= 0.0 && y <= h;
            if !in_bounds(part.player_spawn.0, part.player_spawn.1) {
                errors.push(format!(
                    "part {key} player_spawn {:?} outside {w}x{h}",
                    part.player_spawn
                ));
            }
            if let Some(bf) = &part.bonfire
                && !in_bounds(bf.x, bf.y)
            {
                errors.push(format!(
                    "part {key} bonfire '{}' at ({}, {}) outside {w}x{h}",
                    bf.name, bf.x, bf.y
                ));
            }
            for (i, sp) in part.enemy_spawns.iter().enumerate() {
                if !in_bounds(sp.x, sp.y) {
                    errors.push(format!(
                        "part {key} enemy_spawn[{i}] ({}, {}) outside {w}x{h}",
                        sp.x, sp.y
                    ));
                }
            }
            for (i, item) in part.ground_items.iter().enumerate() {
                if !in_bounds(item.x, item.y) {
                    errors.push(format!(
                        "part {key} ground_item[{i}] '{}' ({}, {}) outside {w}x{h}",
                        item.name, item.x, item.y
                    ));
                }
                if item.count == 0 {
                    errors.push(format!(
                        "part {key} ground_item[{i}] '{}' must have count >= 1",
                        item.name
                    ));
                }
            }
            for (label, gate) in [
                ("fog_wall", part.fog_wall.as_ref()),
                ("return_fog_wall", part.return_fog_wall.as_ref()),
            ] {
                if let Some(gw) = gate {
                    if !gw.width.is_finite() || gw.width <= 0.0 {
                        errors.push(format!("part {key} {label} width must be > 0"));
                    }
                    if !in_bounds(gw.x, gw.y) {
                        errors.push(format!(
                            "part {key} {label} ({}, {}) outside {w}x{h}",
                            gw.x, gw.y
                        ));
                    }
                    if let Some(target) = self.get_part(gw.target_part) {
                        let tw = target.width as f32;
                        let th = target.height as f32;
                        if !gw.target_spawn.0.is_finite() || !gw.target_spawn.1.is_finite() || gw.target_spawn.0 < 0.0
                            || gw.target_spawn.0 > tw
                            || gw.target_spawn.1 < 0.0
                            || gw.target_spawn.1 > th
                        {
                            errors.push(format!(
                                "part {key} {label} target_spawn {:?} outside target {:?} ({tw}x{th})",
                                gw.target_spawn, gw.target_part
                            ));
                        }
                    } else {
                        errors.push(format!(
                            "part {key} {label} targets missing part {:?}",
                            gw.target_part
                        ));
                    }
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn fallback_default() -> Self {
        ron::from_str(include_str!("../../data/areas/forest.ron"))
            .expect("bundled areas/forest configuration must be valid RON")
    }
}

pub struct World {
    pub width: usize,
    pub height: usize,
    pub ground_pixels: Vec<Color>,
    pub props: Vec<PropInstance>,
    pub colliders: Vec<Collider>,
    pub nav_grid: NavGrid,
    pub torch_lights: Vec<PointLight>,
    pub light_shafts: Vec<LightShaftConfig>,
}

impl World {
    pub fn build(width: usize, height: usize) -> Self {
        let config = ColosseumConfig::load();
        let eff_w = config.width.max(width);
        let eff_h = config.height.max(height);

        let mut ground_pixels = vec![Palette::VOID_BLACK; eff_w * eff_h];
        let mut props = Vec::with_capacity(config.props.len() + 16);
        let mut colliders = Vec::with_capacity(config.props.len() + 32);
        let mut nav_grid = NavGrid::new(eff_w as f32, eff_h as f32, 4.0);

        let cx = eff_w as f32 * 0.5;
        let cy = eff_h as f32 * 0.5;
        let arena_rx = eff_w as f32 * 0.44;
        let arena_ry = eff_h as f32 * 0.38;

        // 1. Generate Smooth Painterly Elliptical Colosseum Floor with multi-tone shading
        for y in 0..eff_h {
            let dy = (y as f32 - cy) / arena_ry;
            let row_offset = y * eff_w;
            let fy = y as f32;

            for x in 0..eff_w {
                let dx = (x as f32 - cx) / arena_rx;
                let dist2 = dx * dx + dy * dy;
                let fx = x as f32;

                let col = if dist2 < 0.85 {
                    let drift = (fx * 0.045 + fy * 0.068).sin() * 0.5
                        + (fx * 0.022 - fy * 0.052).cos() * 0.5;
                    let grit = terrain::grain(x, y);
                    let macro_tone = terrain::grain(x / 6, y / 4);
                    // Softly weathered warm sand drifts
                    let sand = Palette::ARENA_SAND_DARK
                        .lerp(Palette::ARENA_SAND_MID, (0.42 + drift * 0.35 + macro_tone * 0.25).clamp(0., 1.))
                        .lerp(Palette::ARENA_SAND_LIGHT, ((drift - 0.15) * 0.45 + macro_tone * 0.18).clamp(0., 0.55))
                        .scale(0.92 + grit * 0.12);

                    // Soft curved flagstone courses embedded in the sand
                    let row_i = y / 10;
                    let sx = if row_i % 2 == 0 { x } else { x + 7 };
                    let stone_mask = ((fx * 0.032 - fy * 0.028).cos() * (fx * 0.019 + fy * 0.041).sin() + 0.15).clamp(0., 1.);
                    let mut c = sand;
                    if stone_mask > 0.35 {
                        let stone_t = ((stone_mask - 0.35) / 0.45).clamp(0., 1.);
                        let seam = sx % 14 == 0 || y % 10 == 0;
                        let bevel = sx % 14 == 1 || y % 10 == 1;
                        let slab = if seam {
                            Palette::STONE_CRACK.lerp(Palette::CAVEA_STONE_DARK, 0.35)
                        } else if bevel {
                            Palette::STONE_WARM_MID.lerp(Palette::CAVEA_STONE_LIGHT, 0.4)
                        } else {
                            Palette::CAVEA_STONE_DARK
                                .lerp(Palette::CAVEA_STONE_MID, 0.35 + terrain::grain(sx / 14, row_i) * 0.45)
                        };
                        c = c.lerp(slab, stone_t * 0.72);
                    }

                    // Soft weathered blood stains
                    let blood_d1 = (fx - (cx - 26.)).hypot((fy - (cy + 14.)) * 1.4);
                    let blood_d2 = (fx - (cx + 34.)).hypot((fy - (cy - 10.)) * 1.5);
                    if blood_d1 < 8. || blood_d2 < 6. {
                        let bd = (blood_d1 / 8.).min(blood_d2 / 6.);
                        let stain = ((1. - bd) * 0.65 + (drift * 0.15)).clamp(0., 0.68);
                        c = c.lerp(Palette::BLOOD_STAIN, stain);
                    }

                    // Softly reflective rain puddles catching warm firelight
                    let pd1 = (fx - (cx - 45.)).hypot((fy - (cy + 25.)) * 1.45);
                    let pd2 = (fx - (cx + 52.)).hypot((fy - (cy - 18.)) * 1.45);
                    let p_edge = (pd1 - 6.2).min(pd2 - 5.4) + (fx * 0.28 + fy * 0.21).sin() * 0.7;
                    if p_edge < 0. {
                        let ripple = ((fx * 0.35 + fy * 0.25).sin() * 0.5 + 0.5).powi(3);
                        let water = Palette::PUDDLE_WATER.lerp(Palette::PUDDLE_REFLECT, ripple * 0.55);
                        c = c.lerp(water, ((-p_edge) / 1.8).clamp(0.35, 0.92));
                    } else if p_edge < 1.8 {
                        c = c.scale(0.84 + (p_edge / 1.8) * 0.16);
                    }
                    c
                } else if dist2 < 0.95 {
                    // Smooth chiseled Roman stone rim with soft creeping moss
                    let t = ((dist2 - 0.85) / 0.10).clamp(0., 1.);
                    let block = (x / 10) + (y / 8);
                    let seam = x % 10 == 0 || y % 8 == 0;
                    let rim = if seam {
                        Palette::STONE_CRACK.lerp(Palette::CAVEA_STONE_DARK, 0.4)
                    } else {
                        Palette::CAVEA_STONE_MID
                            .lerp(Palette::CAVEA_STONE_LIGHT, 0.35 + terrain::grain(block, y / 8) * 0.38)
                            .lerp(Palette::STONE_COOL_DARK, t * 0.45)
                    };
                    let moss_wave = ((fx * 0.08 + fy * 0.11).sin() * (fx * 0.05 - fy * 0.09).cos()).max(0.);
                    rim.lerp(Palette::MOSS_GREEN_MID, moss_wave * 0.48)
                } else if dist2 < 1.05 {
                    let t = ((dist2 - 0.95) / 0.10).clamp(0., 1.);
                    Palette::STONE_COOL_DARK.lerp(Palette::VOID_BLACK, t)
                } else {
                    Palette::VOID_BLACK
                };

                ground_pixels[row_offset + x] = col;
            }
        }

        // 2. Smooth Paved Cobblestone Path from Bonfire North to Gate of Trials
        let path_half_w = 7.0f32;
        let gate_top_y = config.gate_y as usize;
        let bonfire_y = cy as usize;
        for y in gate_top_y..=bonfire_y {
            let row_offset = y * eff_w;
            let row_i = y / 5;
            for x in (cx - path_half_w - 2.0).max(0.0) as usize
                ..=(cx + path_half_w + 2.0).min(eff_w as f32 - 1.0) as usize
            {
                let dist = (x as f32 - cx).abs();
                let curb_edge = path_half_w - dist;
                if curb_edge < -1.5 {
                    continue;
                }
                let sx = if row_i % 2 == 0 { x } else { x + 4 };
                let seam = sx % 8 == 0 || y % 5 == 0;
                let stone_col = if (-0.4..0.8).contains(&curb_edge) {
                    Palette::STONE_WARM_MID.lerp(Palette::STONE_WARM_LIGHT, 0.55)
                } else if seam {
                    Palette::STONE_CRACK.lerp(Palette::CAVEA_STONE_DARK, 0.4)
                } else {
                    Palette::CAVEA_STONE_DARK
                        .lerp(Palette::CAVEA_STONE_MID, 0.45 + terrain::grain(sx / 8, row_i) * 0.4)
                };
                let blend = ((curb_edge + 1.5) / 2.2).clamp(0., 1.);
                ground_pixels[row_offset + x] = ground_pixels[row_offset + x].lerp(stone_col, blend);
            }
        }

        // 3. Smooth Central Raised Stone Dais with 3 Beveled Concentric Steps
        let dais_rx = config.dais_radius_x;
        let dais_ry = config.dais_radius_y;
        let dais_min_y = (cy - dais_ry - 4.0).max(0.0) as usize;
        let dais_max_y = (cy + dais_ry + 4.0).min(eff_h as f32 - 1.0) as usize;
        let dais_min_x = (cx - dais_rx - 4.0).max(0.0) as usize;
        let dais_max_x = (cx + dais_rx + 4.0).min(eff_w as f32 - 1.0) as usize;

        for y in dais_min_y..=dais_max_y {
            let dy = (y as f32 - cy) / dais_ry;
            let row_offset = y * eff_w;
            for x in dais_min_x..=dais_max_x {
                let dx = (x as f32 - cx) / dais_rx;
                let r = dx.hypot(dy);
                if r > 1.08 {
                    continue;
                }
                let grit = terrain::grain(x, y);
                let angle = dy.atan2(dx);
                let joint = (angle * 10.).sin().abs();
                let mut col = if r > 1.0 {
                    // Soft ambient contact shadow ring under dais
                    ground_pixels[row_offset + x].scale(0.68 + ((r - 1.0) / 0.08) * 0.32)
                } else if r > 0.86 {
                    // Outer step riser with bevel
                    let lit = (1. - dy * 0.4).clamp(0.65, 1.15);
                    Palette::STONE_WARM_MID.lerp(Palette::STONE_WARM_LIGHT, (1. - (r - 0.86) / 0.14) * 0.6).scale(lit)
                } else if r > 0.62 {
                    // Middle step tread with carved stone radial seams
                    let base = Palette::CAVEA_STONE_MID.lerp(Palette::STONE_WARM_MID, 0.32);
                    if joint < 0.09 { base.scale(0.62) } else { base.scale(0.92 + grit * 0.12) }
                } else if r > 0.32 {
                    // Inner platform stone
                    let base = Palette::CAVEA_STONE_MID.lerp(Palette::CAVEA_STONE_LIGHT, 0.48);
                    let lip = (1. - (r - 0.60).abs() / 0.04).clamp(0., 1.);
                    base.lerp(Palette::STONE_WARM_LIGHT, lip * 0.45).scale(0.92 + grit * 0.1)
                } else {
                    // Soft ember-dusted bonfire hearth ash (no harsh salt-and-pepper!)
                    let ash_t = (1. - r / 0.32).clamp(0., 1.);
                    Palette::STONE_DARK
                        .lerp(Color::rgb(96, 92, 102), ash_t * 0.65)
                        .lerp(Color::rgb(138, 126, 120), (ash_t * 0.5 + grit * 0.18).clamp(0., 0.7))
                        .lerp(Color::rgb(142, 74, 34), (ash_t * ash_t * 0.42).clamp(0., 0.45))
                };
                if r <= 1.0 {
                    col = col.scale(0.94 + grit * 0.09);
                }
                ground_pixels[row_offset + x] = col;
            }
        }

        // 4. Perimeter Rim Colliders
        let num_rim_colliders = 28;
        for i in 0..num_rim_colliders {
            let angle = (i as f32 / num_rim_colliders as f32) * std::f32::consts::TAU;
            let rx = cx + angle.cos() * (arena_rx * 0.96);
            let ry = cy + angle.sin() * (arena_ry * 0.96);
            let col = Collider::new(rx - 8.0, ry - 6.0, 16.0, 12.0);
            colliders.push(col);
        }

        // 5. Instantiate Props from Config with non-trapping footprints
        for p in &config.props {
            let (w, _h, base_off, col_w, col_h, has_col) = match p.prop_type {
                PropType::GateOfTrials => (32, 34, 32, 28.0, 12.0, true),
                PropType::ColosseumArch => (32, 36, 34, 24.0, 12.0, true),
                PropType::BrokenColumn => (12, 26, 24, 8.0, 6.0, true),
                PropType::WeaponRack => (18, 20, 18, 14.0, 8.0, true),
                PropType::TrainingDummy => (12, 20, 18, 8.0, 8.0, true),
                PropType::SpectatorStand => (28, 18, 16, 24.0, 10.0, true),
                PropType::TatteredBanner => (14, 30, 28, 4.0, 6.0, true),
                PropType::BonePile => (12, 10, 8, 0.0, 0.0, false), // Walkable!
                PropType::HeadlessGladiator => (16, 28, 26, 10.0, 8.0, true),
                PropType::HangingCage => (14, 24, 20, 8.0, 6.0, true),
                PropType::WallTorch => (8, 14, 12, 0.0, 0.0, false), // Mounted on wall!
                PropType::FallenArchRubble => (20, 12, 10, 16.0, 8.0, true),
                // First Area (Chapel)
                PropType::ChapelAltar => (30, 22, 20, 24.0, 10.0, true),
                PropType::ChapelPew => (24, 16, 14, 20.0, 8.0, true),
                PropType::GraveStone => (16, 22, 20, 12.0, 6.0, true),
                PropType::RottingCorpse => (24, 14, 12, 0.0, 0.0, false), // Walkable!
                PropType::ChapelArch => (32, 38, 36, 26.0, 10.0, true),
                // First Area (Autumn Woods)
                PropType::AutumnTree => (34, 42, 40, 10.0, 8.0, true),
                PropType::FallenLog => (26, 14, 12, 22.0, 8.0, true),
                PropType::BrokenCart => (26, 20, 18, 20.0, 10.0, true),
                PropType::WoodenFence => (22, 16, 14, 20.0, 4.0, true),
                // First Area (Deep Forest)
                PropType::GnarledTree => (38, 46, 44, 14.0, 10.0, true),
                PropType::GlowingMushrooms => (20, 18, 16, 0.0, 0.0, false), // Walkable!
                PropType::RootBriar => (24, 18, 16, 18.0, 8.0, true),
                PropType::RottenStump => (18, 16, 14, 14.0, 8.0, true),
                // First Area (Castle Boss Area)
                PropType::CastlePillar => (20, 40, 38, 16.0, 10.0, true),
                PropType::GargoyleStatue => (20, 28, 26, 14.0, 8.0, true),
                PropType::CastleBrazier => (16, 26, 24, 10.0, 8.0, true),
                PropType::CastleBanner => (14, 34, 32, 0.0, 0.0, false),
                PropType::FogWallGate => (38, 36, 34, 0.0, 0.0, false),
            };

            let base_y = p.y + base_off;
            props.push(PropInstance {
                x: p.x,
                y: p.y,
                base_y,
                sprite_index: p.prop_type,
            });

            if has_col {
                let cx_box = p.x as f32 + (w as f32 - col_w) * 0.5;
                let cy_box = (base_y as f32) - col_h * 0.5;
                colliders.push(Collider::new(cx_box, cy_box, col_w, col_h));
            }
        }

        // Build NavGrid blocked cells from all colliders and arena perimeter
        for c in &colliders {
            nav_grid.set_blocked_rect(c.x, c.y, c.x + c.w, c.y + c.h);
        }

        for r in 0..nav_grid.rows {
            let wy = (r as f32 + 0.5) * nav_grid.cell_size;
            let dy = (wy - cy) / arena_ry;
            for c in 0..nav_grid.cols {
                let wx = (c as f32 + 0.5) * nav_grid.cell_size;
                let dx = (wx - cx) / arena_rx;
                if dx * dx + dy * dy >= 0.88 {
                    nav_grid.walkable[r * nav_grid.cols + c] = false;
                }
            }
        }

        // 6. Convert Torch Config to PointLights
        let mut torch_lights = Vec::with_capacity(config.torches.len());
        for t in &config.torches {
            torch_lights.push(PointLight {
                x: t.x,
                y: t.y,
                radius: t.radius,
                intensity: t.intensity,
                color: Color::rgb(t.color.0, t.color.1, t.color.2),
                flicker_amount: t.flicker,
            });
        }

        scenery::paint_colosseum(eff_w, eff_h, &mut ground_pixels);
        terrain::bake_contact_ao(
            eff_w,
            eff_h,
            &mut ground_pixels,
            &props,
            Some((cx, cy, arena_rx, arena_ry)),
        );
        Self {
            width: eff_w,
            height: eff_h,
            ground_pixels,
            props,
            colliders,
            nav_grid,
            torch_lights,
            light_shafts: config.light_shafts,
        }
    }

    /// Builds a world area for one of the 4 parts of the Dilapidated Forest / Dread Keep.
    pub fn build_forest_part(part_cfg: &ForestPartConfig) -> Self {
        let eff_w = part_cfg.width;
        let eff_h = part_cfg.height;

        let mut ground_pixels = vec![Palette::VOID_BLACK; eff_w * eff_h];
        let mut props = Vec::with_capacity(part_cfg.props.len() + 16);
        let mut colliders = Vec::with_capacity(part_cfg.props.len() + 32);
        let mut nav_grid = NavGrid::new(eff_w as f32, eff_h as f32, 4.0);

        let cx = part_cfg.player_spawn.0;
        let cy = part_cfg.player_spawn.1 * (2.0 / 3.0);

        // Ground generation per part
        match part_cfg.id {
            ForestPartId::Chapel => {
                // Smooth Desecrated Chapel: beveled gothic flagstones, mossy churchyard drifts, weathered nave aisle
                let nave_half_w = (cx * 0.56).clamp(50.0, 125.0);
                let nave_half_h = (cy * 0.84).clamp(60.0, 140.0);
                for y in 0..eff_h {
                    let row = y * eff_w;
                    let fy = y as f32;
                    for x in 0..eff_w {
                        let fx = x as f32;
                        let dx = (fx - cx).abs();
                        let dy = (fy - cy).abs();
                        let in_bounds = x >= 14 && x < eff_w - 14 && y >= 14 && y < eff_h - 14;

                        let col = if in_bounds {
                            let grit = terrain::grain(x, y);
                            let drift = (fx * 0.042 + fy * 0.064).sin() * 0.5
                                + (fx * 0.025 - fy * 0.048).cos() * 0.5;
                            let moss_patch = ((fx * 0.055 - fy * 0.038).sin()
                                + (fx * 0.028 + fy * 0.062).cos())
                            .max(0.)
                                * 0.5;

                            let edge_x = (nave_half_w - dx) / 8.0;
                            let edge_y = (nave_half_h - dy) / 8.0;
                            let nave_blend = edge_x.min(edge_y).clamp(0., 1.);

                            // Overgrown churchyard loam & creeping moss
                            let yard = Palette::ARENA_SAND_DARK
                                .lerp(Palette::WEED_DARK, (0.35 + drift * 0.38).clamp(0., 1.))
                                .lerp(Palette::MOSS_GREEN_DARK, (moss_patch * 0.72).clamp(0., 0.75))
                                .lerp(Palette::MOSS_GREEN_MID, ((moss_patch - 0.38) * 0.9).clamp(0., 0.55))
                                .scale(0.90 + grit * 0.14);

                            if nave_blend <= 0.0 {
                                yard
                            } else {
                                // Smooth beveled nave flagstones
                                let row_i = y / 9;
                                let sx = if row_i % 2 == 0 { x } else { x + 7 };
                                let slab = if sx % 14 == 0 || y % 9 == 0 {
                                    Palette::STONE_CRACK.lerp(Palette::CAVEA_STONE_DARK, 0.35)
                                } else if sx % 14 == 1 || y % 9 == 1 {
                                    Palette::CAVEA_STONE_MID.lerp(Palette::STONE_WARM_MID, 0.38)
                                } else {
                                    Palette::CAVEA_STONE_DARK
                                        .lerp(
                                            Palette::CAVEA_STONE_MID,
                                            0.38 + terrain::grain(sx / 14, row_i) * 0.42,
                                        )
                                        .lerp(Palette::STONE_WARM_DARK, (drift * 0.25 + 0.1).clamp(0., 0.28))
                                };
                                let weathered = slab
                                    .lerp(Palette::MOSS_GREEN_DARK, (moss_patch * 0.45).clamp(0., 0.4))
                                    .scale(0.93 + grit * 0.10);
                                yard.lerp(weathered, nave_blend * 0.92)
                            }
                        } else {
                            Palette::VOID_BLACK
                        };

                        ground_pixels[row + x] = col;
                    }
                }

                // Smooth Desecrated Nave Central Aisle Runner
                for y in 24..((cy + nave_half_h) as usize).min(eff_h.saturating_sub(14)) {
                    let row = y * eff_w;
                    let row_i = y / 6;
                    for x in (cx as usize).saturating_sub(10)..=(cx as usize + 10).min(eff_w - 1) {
                        let dist = (x as f32 - cx).abs();
                        if dist > 9.5 {
                            continue;
                        }
                        let sx = if row_i % 2 == 0 { x } else { x + 5 };
                        let aisle = if dist > 8.2 {
                            Palette::STONE_WARM_MID.lerp(Palette::STONE_WARM_LIGHT, 0.65)
                        } else if sx % 10 == 0 || y % 6 == 0 {
                            Palette::STONE_CRACK.lerp(Palette::CAVEA_STONE_DARK, 0.45)
                        } else {
                            Palette::CAVEA_STONE_MID
                                .lerp(Palette::CAVEA_STONE_LIGHT, 0.36 + terrain::grain(sx / 10, row_i) * 0.32)
                        };
                        let t = ((9.5 - dist) / 1.4).clamp(0., 1.);
                        ground_pixels[row + x] = ground_pixels[row + x].lerp(aisle, t * 0.9);
                    }
                }
            }

            ForestPartId::AutumnWoods => {
                // Autumnal Woods: golden rust, burnt orange leaves carpeted over dark loam, winding trail
                for y in 0..eff_h {
                    let row = y * eff_w;
                    for x in 0..eff_w {
                        let in_bounds = x >= 14 && x < eff_w - 14 && y >= 14 && y < eff_h - 14;

                        let col = if in_bounds {
                            let drift = (x as f32 * 0.057 + y as f32 * 0.092).sin()
                                * (x as f32 * 0.038 - y as f32 * 0.013).cos();
                            let soil = Color::rgb(57, 39, 34).lerp(Color::rgb(125, 70, 40), 0.44 + drift * 0.44);
                            let leaf = terrain::grain(x / 2, y) + drift * 0.2;
                            if leaf > 0.94 {
                                soil.lerp(Color::rgb(205, 133, 56), 0.75)
                            } else if leaf > 0.76 {
                                soil.lerp(Color::rgb(148, 73, 36), 0.54)
                            } else {
                                soil.scale(0.88 + terrain::grain(x, y) * 0.24)
                            }
                        } else {
                            Palette::VOID_BLACK
                        };

                        ground_pixels[row + x] = col;
                    }
                }
            }

            ForestPartId::DeepForest => {
                // Gloomwood Deep: dark teal-black peat bog, murky stagnant water pools, glowing lichen
                for y in 0..eff_h {
                    let row = y * eff_w;
                    for x in 0..eff_w {
                        let in_bounds = x >= 14 && x < eff_w - 14 && y >= 14 && y < eff_h - 14;

                        let col = if in_bounds {
                            let (u, v) = (x as f32, y as f32);
                            let shore = scenery::GLOOMWOOD_POOLS
                                .iter()
                                .map(|&(px, py, radius)| {
                                    (u - eff_w as f32 * px).hypot((v - eff_h as f32 * py) * 1.65)
                                        - radius
                                })
                                .fold(f32::INFINITY, f32::min)
                                + (u * 0.16 + v * 0.25).sin() * 2.4;
                            let grit = terrain::grain(x, y);
                            if shore < 0. {
                                let ripple = (v * 0.82 + (u * 0.14).sin() * 0.5).sin().max(0.).powi(6);
                                Color::rgb(28, 48, 57).lerp(Color::rgb(58, 98, 107), ripple * 0.45 + (1. + shore / 9.).max(0.) * 0.28)
                            } else if shore < 4. {
                                Color::rgb(55, 77, 67).scale(0.83 + grit * 0.28)
                            } else if grit > 0.98 {
                                Color::rgb(56, 115, 90)
                            } else {
                                Color::rgb(34, 51, 45).scale(0.78 + grit * 0.25 + (u * 0.19 + v * 0.11).sin() * 0.1)
                            }
                        } else {
                            Palette::VOID_BLACK
                        };

                        ground_pixels[row + x] = col;
                    }
                }
            }

            ForestPartId::CastleKeep => {
                terrain::paint_keep(part_cfg, &mut ground_pixels);
            }
        }
        scenery::paint_forest(part_cfg, &mut ground_pixels);
        terrain::paint_trails(part_cfg, &mut ground_pixels);

        // Interior fog doors are traversed by interaction, so the perimeter stays closed.
        let margin = 14.0;
        let (w, h) = (eff_w as f32, eff_h as f32);
        colliders.extend([
            Collider::new(0.0, 0.0, margin, h),
            Collider::new(w - margin, 0.0, margin, h),
            Collider::new(margin, 0.0, w - 2.0 * margin, margin),
            Collider::new(margin, h - margin, w - 2.0 * margin, margin),
        ]);

        // Instantiate Props
        for p in &part_cfg.props {
            let (w, _h, base_off, col_w, col_h, has_col) = match p.prop_type {
                PropType::GateOfTrials => (32, 34, 32, 28.0, 12.0, true),
                PropType::ColosseumArch => (32, 36, 34, 24.0, 12.0, true),
                PropType::BrokenColumn => (12, 26, 24, 8.0, 6.0, true),
                PropType::WeaponRack => (18, 20, 18, 14.0, 8.0, true),
                PropType::TrainingDummy => (12, 20, 18, 8.0, 8.0, true),
                PropType::SpectatorStand => (28, 18, 16, 24.0, 10.0, true),
                PropType::TatteredBanner => (14, 30, 28, 4.0, 6.0, true),
                PropType::BonePile => (12, 10, 8, 0.0, 0.0, false),
                PropType::HeadlessGladiator => (16, 28, 26, 10.0, 8.0, true),
                PropType::HangingCage => (14, 24, 20, 8.0, 6.0, true),
                PropType::WallTorch => (8, 14, 12, 0.0, 0.0, false),
                PropType::FallenArchRubble => (20, 12, 10, 16.0, 8.0, true),
                PropType::ChapelAltar => (30, 22, 20, 24.0, 10.0, true),
                PropType::ChapelPew => (24, 16, 14, 20.0, 8.0, true),
                PropType::GraveStone => (16, 22, 20, 12.0, 6.0, true),
                PropType::RottingCorpse => (24, 14, 12, 0.0, 0.0, false),
                PropType::ChapelArch => (32, 38, 36, 26.0, 10.0, true),
                PropType::AutumnTree => (34, 42, 40, 10.0, 8.0, true),
                PropType::FallenLog => (26, 14, 12, 22.0, 8.0, true),
                PropType::BrokenCart => (26, 20, 18, 20.0, 10.0, true),
                PropType::WoodenFence => (22, 16, 14, 20.0, 4.0, true),
                PropType::GnarledTree => (38, 46, 44, 14.0, 10.0, true),
                PropType::GlowingMushrooms => (20, 18, 16, 0.0, 0.0, false),
                PropType::RootBriar => (24, 18, 16, 18.0, 8.0, true),
                PropType::RottenStump => (18, 16, 14, 14.0, 8.0, true),
                PropType::CastlePillar => (20, 40, 38, 16.0, 10.0, true),
                PropType::GargoyleStatue => (20, 28, 26, 14.0, 8.0, true),
                PropType::CastleBrazier => (16, 26, 24, 10.0, 8.0, true),
                PropType::CastleBanner => (14, 34, 32, 0.0, 0.0, false),
                PropType::FogWallGate => (38, 36, 34, 0.0, 0.0, false),
            };

            let base_y = p.y + base_off;
            props.push(PropInstance {
                x: p.x,
                y: p.y,
                base_y,
                sprite_index: p.prop_type,
            });

            if has_col {
                let cx_box = p.x as f32 + (w as f32 - col_w) * 0.5;
                let cy_box = (base_y as f32) - col_h * 0.5;
                colliders.push(Collider::new(cx_box, cy_box, col_w, col_h));
            }
        }

        colliders.extend(part_cfg.details.collision.iter().copied().map(authoring::AreaRect::collider));
        part_cfg.details.paint(eff_w, eff_h, &mut ground_pixels);

        // Build NavGrid from colliders
        for c in &colliders {
            nav_grid.set_blocked_rect(c.x, c.y, c.x + c.w, c.y + c.h);
        }

        // Bake static contact AO around walls, pillars, trees, and prop feet before border paint.
        terrain::bake_contact_ao(eff_w, eff_h, &mut ground_pixels, &props, None);
        terrain::paint_next_area_border(part_cfg, &mut ground_pixels);

        // Convert Torches to PointLights
        let mut torch_lights = Vec::with_capacity(part_cfg.torches.len() + 2);
        for t in &part_cfg.torches {
            torch_lights.push(PointLight {
                x: t.x,
                y: t.y,
                radius: t.radius,
                intensity: t.intensity,
                color: Color::rgb(t.color.0, t.color.1, t.color.2),
                flicker_amount: t.flicker,
            });
        }

        Self {
            width: eff_w,
            height: eff_h,
            ground_pixels,
            props,
            colliders,
            nav_grid,
            torch_lights,
            light_shafts: vec![],
        }
    }

    /// Checks if a bounding box collides with any world barrier or prop.
    pub fn check_collision(&self, box_collider: &Collider) -> bool {
        if box_collider.x < 10.0
            || box_collider.x + box_collider.w > self.width as f32 - 10.0
            || box_collider.y < 10.0
            || box_collider.y + box_collider.h > self.height as f32 - 10.0
        {
            return true;
        }

        for c in &self.colliders {
            if box_collider.intersects(c) {
                return true;
            }
        }
        false
    }

    /// Draws volumetric light shafts streaming down through the broken colosseum ceiling.
    pub fn draw_light_shafts(&self, fb: &mut Framebuffer, cam_x: i32, cam_y: i32, time_secs: f32) {
        let pulse = (time_secs * 1.5).sin() * 0.15 + 0.85;
        let shaft_color = Color::rgb(180, 205, 245);

        for shaft in &self.light_shafts {
            let start_scr_x = shaft.start_x - cam_x as f32;
            let start_scr_y = shaft.start_y - cam_y as f32;
            let end_scr_x = shaft.end_x - cam_x as f32;
            let end_scr_y = shaft.end_y - cam_y as f32;

            let dy = end_scr_y - start_scr_y;
            if dy <= 0.0 {
                continue;
            }

            let y_start = (start_scr_y.max(0.0)).round() as i32;
            let y_end = (end_scr_y.min(fb.height as f32)).round() as i32;

            for y in y_start..y_end {
                let t = (y as f32 - start_scr_y) / dy;
                let center_x = start_scr_x + (end_scr_x - start_scr_x) * t;
                let half_w = (shaft.width * (0.6 + t * 0.4)) * 0.5;
                let alpha_base = (shaft.alpha as f32 * pulse * (1.0 - t * 0.35)) as u8;

                let x_min = ((center_x - half_w).max(0.0)).round() as i32;
                let x_max = ((center_x + half_w).min(fb.width as f32)).round() as i32;

                for x in x_min..x_max {
                    let dist_norm = ((x as f32 - center_x) / half_w).abs().min(1.0);
                    let edge_falloff = (1.0 - dist_norm * dist_norm).max(0.0);
                    let a = (alpha_base as f32 * edge_falloff) as u8;
                    if a > 0 {
                        fb.set_pixel_add(x, y, shaft_color.scale(a as f32 / 255.0));
                    }
                }
            }
        }
    }

    /// Draws the parallax background sky, distant red moon, and Colosseum ruins silhouette.
    pub fn draw_parallax_sky(&self, fb: &mut Framebuffer, cam_x: f32, _cam_y: f32) {
        let sky_top = Palette::VOID_BLACK;
        let sky_bot = Palette::DEEP_NIGHT;
        let horizon_y = fb.height as i32 / 2;

        // Gradient sky
        fb.draw_gradient_v(0, 0, fb.width as i32, horizon_y, sky_top, sky_bot);

        // Distant Ashen Moon (Blood-tinged)
        let moon_x = (fb.width as f32 * 0.75 - cam_x * 0.05).round() as i32;
        let moon_y = 12;
        fb.draw_circle(moon_x, moon_y, 7, Palette::MOON_PALE, true);
        fb.draw_circle(moon_x, moon_y, 10, Palette::MOON_HAZE, false);

        // Layer 1: Distant Colosseum outer ring & ruined arches silhouette (slow parallax)
        let ring_col = Palette::ABYSS;
        for col in 0..fb.width {
            let world_u = col as f32 + cam_x * 0.1;
            let arch_pattern = ((world_u * 0.12).sin() * 5.0).max(0.0);
            let wall_base = (world_u * 0.03).sin() * 3.0;
            let peak_y = (horizon_y as f32 - 16.0 - arch_pattern + wall_base).round() as i32;
            for y in peak_y..horizon_y {
                fb.set_pixel_blend(col as i32, y, ring_col);
            }
        }

        // Layer 2: Mid-distance Cavea arches & spectator pillars silhouette
        let cavea_col = Color::rgb(16, 18, 26);
        for col in 0..fb.width {
            let world_u = col as f32 + cam_x * 0.25;
            let col_rib = if (col + (cam_x * 0.25) as usize) % 18 < 3 { 6.0 } else { 0.0 };
            let peak2 = (world_u * 0.05).sin() * 4.0 + col_rib;
            let peak_y = (horizon_y as f32 - 10.0 + peak2).round() as i32;
            for y in peak_y..horizon_y {
                fb.set_pixel_blend(col as i32, y, cavea_col);
            }
        }
    }

    /// Draws the ground plane visible within the camera view.
    pub fn draw_ground(&self, fb: &mut Framebuffer, cam_x: i32, cam_y: i32) {
        let min_x = cam_x.max(0);
        let max_x = (cam_x + fb.width as i32).min(self.width as i32);
        let min_y = cam_y.max(0);
        let max_y = (cam_y + fb.height as i32).min(self.height as i32);

        for y in min_y..max_y {
            let fb_y = y - cam_y;
            let world_row_offset = y as usize * self.width;
            let fb_row_offset = fb_y as usize * fb.width;

            for x in min_x..max_x {
                let fb_x = (x - cam_x) as usize;
                fb.pixels[fb_row_offset + fb_x] = self.ground_pixels[world_row_offset + x as usize];
            }
        }
    }

    /// Collects shadow casters from world props for the lighting pass.
    pub fn get_shadow_casters(&self) -> Vec<ShadowCaster> {
        let mut casters = Vec::with_capacity(self.props.len() + 4);
        for p in &self.props {
            let (w, h) = match p.sprite_index {
                PropType::ColosseumArch => (30.0, 32.0),
                PropType::BrokenColumn => (10.0, 22.0),
                PropType::GateOfTrials => (30.0, 32.0),
                PropType::WeaponRack => (16.0, 18.0),
                PropType::TrainingDummy => (12.0, 20.0),
                PropType::SpectatorStand => (26.0, 16.0),
                PropType::TatteredBanner => (6.0, 24.0),
                PropType::BonePile => (10.0, 8.0),
                PropType::HeadlessGladiator => (14.0, 22.0),
                PropType::HangingCage => (12.0, 18.0),
                PropType::WallTorch => (6.0, 10.0),
                PropType::FallenArchRubble => (18.0, 10.0),
                PropType::ChapelAltar => (28.0, 18.0),
                PropType::ChapelPew => (22.0, 14.0),
                PropType::GraveStone => (14.0, 18.0),
                PropType::RottingCorpse => (18.0, 8.0),
                PropType::ChapelArch => (28.0, 34.0),
                PropType::AutumnTree => (26.0, 38.0),
                PropType::FallenLog => (24.0, 10.0),
                PropType::BrokenCart => (22.0, 16.0),
                PropType::WoodenFence => (20.0, 12.0),
                PropType::GnarledTree => (32.0, 40.0),
                PropType::GlowingMushrooms => (16.0, 12.0),
                PropType::RootBriar => (20.0, 14.0),
                PropType::RottenStump => (16.0, 12.0),
                PropType::CastlePillar => (18.0, 36.0),
                PropType::GargoyleStatue => (18.0, 24.0),
                PropType::CastleBrazier => (14.0, 22.0),
                PropType::CastleBanner => (10.0, 28.0),
                PropType::FogWallGate => (34.0, 32.0),
            };
            casters.push(ShadowCaster {
                x: p.x as f32 + w * 0.5,
                y: p.base_y as f32,
                width: w,
                height: h,
            });
        }
        casters
    }

    /// Returns the sprite corresponding to a prop type.
    pub fn get_prop_sprite<'a>(
        &self,
        bank: &'a SpriteBank,
        prop: &PropInstance,
        banner_frame: usize,
    ) -> &'a Sprite {
        let variant =
            (prop.x as u32).wrapping_mul(0x85eb_ca6b) ^ (prop.y as u32).wrapping_mul(0x9e37_79b9);
        let variant = ((variant ^ (variant >> 16)) % 3) as usize;
        match prop.sprite_index {
            PropType::ColosseumArch => &bank.colosseum_arch,
            PropType::BrokenColumn => &bank.broken_column,
            PropType::GateOfTrials => &bank.gate_of_trials,
            PropType::WeaponRack => &bank.weapon_rack,
            PropType::TrainingDummy => &bank.training_dummy,
            PropType::SpectatorStand => &bank.spectator_stand,
            PropType::TatteredBanner => &bank.tattered_banner[banner_frame % 2],
            PropType::BonePile => &bank.bone_pile,
            PropType::HeadlessGladiator => &bank.headless_gladiator,
            PropType::HangingCage => &bank.hanging_cage,
            PropType::WallTorch => &bank.wall_torch[banner_frame % 2],
            PropType::FallenArchRubble => &bank.fallen_arch_rubble,
            PropType::ChapelAltar => &bank.chapel_altar,
            PropType::ChapelPew => &bank.chapel_pew,
            PropType::GraveStone => &bank.grave_stone,
            PropType::RottingCorpse => &bank.rotting_corpse,
            PropType::ChapelArch => &bank.chapel_arch,
            PropType::AutumnTree => &bank.autumn_trees[variant][(banner_frame + variant) % 4],
            PropType::FallenLog => &bank.fallen_log,
            PropType::BrokenCart => &bank.broken_cart,
            PropType::WoodenFence => &bank.wooden_fence,
            PropType::GnarledTree => &bank.gnarled_trees[variant],
            PropType::GlowingMushrooms => &bank.glowing_mushrooms[banner_frame % 2],
            PropType::RootBriar => &bank.root_briar,
            PropType::RottenStump => &bank.rotten_stump,
            PropType::CastlePillar => &bank.castle_pillar,
            PropType::GargoyleStatue => &bank.gargoyle_statue,
            PropType::CastleBrazier => &bank.castle_brazier[banner_frame % 2],
            PropType::CastleBanner => &bank.castle_banner[banner_frame % 2],
            PropType::FogWallGate => &bank.fog_wall_gate,
        }
    }
}
