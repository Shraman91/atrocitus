use atrocitus::assets::manifest::{AnimationClipMeta, AssetRegistry, BoxMeta, LoadedSpriteSheet};
use atrocitus::assets::sprites::Sprite;
use atrocitus::engine::InputState;
use atrocitus::engine::{Color, Framebuffer};
use atrocitus::game::combat::{CombatData, HitboxShape, Hurtbox};
use atrocitus::game::particles::ParticleSystem;
use atrocitus::game::player::Player;
use atrocitus::game::world::World;
use std::path::Path;

pub const DIRECTIONS: [&str; 4] = ["south", "north", "east", "southeast"];
const SHEETS: [&str; 5] = ["knight", "assassin", "mage", "hunter", "alchemist"];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Channel {
    #[default]
    Albedo,
    Emissive,
    Normal,
}

impl Channel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Albedo => "Albedo",
            Self::Emissive => "Emissive",
            Self::Normal => "Normal",
        }
    }
}

pub struct Gallery {
    registry: AssetRegistry,
    pub names: Vec<String>,
    asset: usize,
    pub direction: usize,
    pub clip: usize,
    pub frame: usize,
    pub playing: bool,
    elapsed: f32,
    pub channel: Channel,
    pub layer: usize,
    pub boxes: bool,
    pub pivot: bool,
    combat: CombatData,
    stage: World,
    hurtbox: Hurtbox,
    sample: Option<((f32, f32), HitboxShape)>,
}

impl Gallery {
    pub fn new(root: &Path) -> Self {
        let mut registry = AssetRegistry::new(root);
        let names = SHEETS
            .into_iter()
            .filter_map(|class| {
                match registry.load_optional(&format!("characters/{class}/mantle.ron")) {
                    Ok(Some(sheet)) => Some(sheet.meta.id.clone()),
                    Ok(None) => None,
                    Err(error) => {
                        eprintln!("Editor asset {class}: {error}");
                        None
                    }
                }
            })
            .collect();
        Self {
            registry,
            names,
            asset: 0,
            direction: 0,
            clip: 0,
            frame: 0,
            playing: false,
            elapsed: 0.0,
            channel: Channel::Albedo,
            layer: 0,
            boxes: true,
            pivot: true,
            combat: CombatData::default(),
            stage: World::build(120, 80),
            hurtbox: Player::new(0.0, 0.0).get_hurtbox(),
            sample: None,
        }
    }

    pub fn asset_index(&self) -> usize {
        self.asset
    }
    pub fn sheet(&self) -> Option<&LoadedSpriteSheet> {
        self.names
            .get(self.asset)
            .and_then(|name| self.registry.get(name))
    }

    pub fn change_asset(&mut self, i: usize) {
        if i < self.names.len() {
            self.asset = i;
            self.layer = 0;
            self.track(0);
        }
    }

    pub fn change_direction(&mut self, i: usize) {
        self.direction = i % DIRECTIONS.len();
        self.track(self.clip);
    }

    pub fn track(&mut self, i: usize) {
        let n = self.clips().count();
        self.clip = i.min(n.saturating_sub(1));
        self.step_to(0);
        self.sample = self.sample_attack();
    }

    pub fn clips(&self) -> impl Iterator<Item = &AnimationClipMeta> {
        let direction = DIRECTIONS[self.direction];
        self.sheet()
            .into_iter()
            .flat_map(|sheet| &sheet.meta.clips)
            .filter(move |clip| {
                clip.name
                    .split_once('_')
                    .is_some_and(|(prefix, _)| prefix == direction)
            })
    }

    pub fn animation(&self) -> Option<&AnimationClipMeta> {
        self.clips().nth(self.clip)
    }

    pub fn step_to(&mut self, index: usize) {
        self.frame = index.min(
            self.animation()
                .map_or(0, |clip| clip.frames.len().saturating_sub(1)),
        );
        self.elapsed = 0.0;
        self.playing = false;
    }

    pub fn step(&mut self, delta: isize) {
        let n = self.animation().map_or(1, |clip| clip.frames.len().max(1)) as isize;
        self.step_to((self.frame as isize + delta).rem_euclid(n) as usize);
    }

    pub fn tick(&mut self, dt: f32) {
        if self.playing
            && let Some(clip) = self.animation()
        {
            let (duration, count, looping) = (clip.frame_duration, clip.frames.len(), clip.looping);
            self.elapsed += dt;
            if self.elapsed >= duration {
                self.elapsed -= duration;
                if self.frame + 1 < count {
                    self.frame += 1;
                } else if looping {
                    self.frame = 0;
                } else {
                    self.playing = false;
                }
            }
        }
    }

    fn sample_attack(&self) -> Option<((f32, f32), HitboxShape)> {
        let sheet = self.sheet()?;
        let class = *atrocitus::assets::mantles::CLASSES
            .iter()
            .find(|class| class.id() == sheet.meta.id)?;
        let (_, pose) = self.animation()?.name.split_once('_')?;
        let primary = match pose {
            "strike" => true,
            "cast" => false,
            _ => return None,
        };
        let mut player = Player::with_stats(100.0, 100.0, &self.combat);
        player.set_class(Some(class));
        let mut input = InputState::new();
        let direction = [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (0.707, 0.707)][self.direction];
        let aim = (100.0 + direction.0 * 36.0, 100.0 + direction.1 * 36.0);
        input.inject_mouse_move(aim.0, aim.1);
        input.inject_mouse_button(primary, true);
        let (mut shots, mut puddles, mut hits, mut text) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut particles = ParticleSystem::new(16);
        for _ in 0..110 {
            player.update(
                1.0 / 60.0,
                &input,
                aim,
                &self.stage,
                &mut shots,
                &mut puddles,
                &mut hits,
                &mut text,
                &mut particles,
                &self.combat,
            );
            input.consume_edges();
            if let Some(hit) = hits.first() {
                return Some((
                    (hit.origin.0 - 100.0, hit.origin.1 - 100.0),
                    hit.shape.clone(),
                ));
            }
            if let Some(shot) = shots.first() {
                return Some((
                    (shot.x - 100.0, shot.y - 100.0),
                    HitboxShape::Circle {
                        radius: shot.radius,
                    },
                ));
            }
            if let Some(puddle) = puddles.first() {
                return Some((
                    (puddle.x - 100.0, puddle.y - 100.0),
                    HitboxShape::Circle {
                        radius: puddle.radius,
                    },
                ));
            }
        }
        None
    }

    pub fn attack_sample_available(&self) -> bool {
        self.sample.is_some()
    }

    pub fn draw(&self, fb: &mut Framebuffer, center: i32, top: i32, bottom: i32) {
        fb.clear(Color::rgb(13, 16, 24));
        let Some(sheet) = self.sheet() else { return };
        let meta = &sheet.meta;
        let Some(clip) = self.animation() else { return };
        let Some(&index) = clip.frames.get(self.frame) else {
            return;
        };
        let Some(frame) = sheet.frames.get(index) else {
            return;
        };
        let area = super::SCENE;
        let mut bounds = [0.0, 0.0, meta.frame_width as f32, meta.frame_height as f32];
        if self.boxes
            && clip.hitbox.is_none()
            && let Some(((ox, oy), shape)) = &self.sample
        {
            // Include the runtime shape in the fit. The source plate and guides
            // share the same transform so their relative distances stay exact.
            let radius = shape.query_radius() * 2.0;
            let (cx, cy) = (meta.pivot.0 + ox * 2.0, meta.pivot.1 + oy * 2.0);
            bounds = [
                bounds[0].min(cx - radius),
                bounds[1].min(cy - radius),
                bounds[2].max(cx + radius),
                bounds[3].max(cy + radius),
            ];
        }
        let scale = ((area.w - 6) as f32 / (bounds[2] - bounds[0]))
            .min((bottom - top - 4) as f32 / (bounds[3] - bounds[1]))
            .min(1.0);
        let x = (center as f32 - (bounds[0] + bounds[2]) * scale * 0.5).round() as i32;
        let y =
            ((top + bottom) as f32 * 0.5 - (bounds[1] + bounds[3]) * scale * 0.5).round() as i32;
        let sx = index % meta.columns * meta.frame_width;
        let sy = index / meta.columns * meta.frame_height;
        let mask = |source: Option<&Sprite>, col: usize, row: usize| {
            source.map_or(Color::TRANSPARENT, |sprite| {
                sprite.get_pixel(sx + col, sy + row)
            })
        };
        let composite = self.layer == 0;
        let layer = |col: usize, row: usize| {
            let sample = |layer: &atrocitus::assets::manifest::LoadedEquipmentLayer| {
                let albedo = mask(Some(&layer.image), col, row);
                if albedo.a == 0 {
                    return Color::TRANSPARENT;
                }
                let source = match self.channel {
                    Channel::Albedo => Some(&layer.image),
                    Channel::Emissive => layer.emissive.as_ref(),
                    Channel::Normal => layer.normal.as_ref(),
                };
                source.map_or_else(
                    || match self.channel {
                        Channel::Normal => Color::rgb(128, 128, 255),
                        _ => Color::BLACK,
                    },
                    |image| mask(Some(image), col, row),
                )
            };
            if composite {
                let body = match self.channel {
                    Channel::Albedo => frame.get_pixel(col, row),
                    Channel::Emissive => mask(sheet.emissive.as_ref(), col, row),
                    Channel::Normal => mask(sheet.normal.as_ref(), col, row),
                };
                sheet
                    .equipment_layers
                    .iter()
                    .fold(body, |pixel, layer| sample(layer).blend_over(pixel))
            } else if self.layer == 1 {
                match self.channel {
                    Channel::Albedo => frame.get_pixel(col, row),
                    Channel::Emissive => mask(sheet.emissive.as_ref(), col, row),
                    Channel::Normal => mask(sheet.normal.as_ref(), col, row),
                }
            } else {
                sheet
                    .equipment_layers
                    .get(self.layer - 2)
                    .map_or(Color::TRANSPARENT, sample)
            }
        };
        for dy in 0..(meta.frame_height as f32 * scale).ceil() as i32 {
            for dx in 0..(meta.frame_width as f32 * scale).ceil() as i32 {
                let row = (dy as f32 / scale) as usize;
                let col = (dx as f32 / scale) as usize;
                let background = if (col / 4 + row / 4).is_multiple_of(2) {
                    Color::rgb(28, 33, 44)
                } else {
                    Color::rgb(36, 41, 51)
                };
                fb.set_pixel(x + dx, y + dy, layer(col, row).blend_over(background));
            }
        }
        let (px, py) = (
            x + (meta.pivot.0 * scale).round() as i32,
            y + (meta.pivot.1 * scale).round() as i32,
        );
        if self.boxes {
            let outline = |fb: &mut Framebuffer, rect: &BoxMeta, color| {
                fb.draw_rect(
                    x + (rect.x * scale).round() as i32,
                    y + (rect.y * scale).round() as i32,
                    (rect.w * scale).round().max(1.0) as i32,
                    (rect.h * scale).round().max(1.0) as i32,
                    color,
                    false,
                );
            };
            let coral = Color::rgb(244, 124, 107);
            let teal = Color::rgb(100, 220, 198);
            if let Some(hitbox) = &clip.hitbox {
                outline(fb, hitbox, coral);
            } else if let Some((origin, shape)) = &self.sample {
                let hit = |x: i32, y: i32| {
                    shape.contains_point(
                        *origin,
                        ((x - px) as f32 * 0.5 / scale, (y - py) as f32 * 0.5 / scale),
                        0.0,
                    )
                };
                for sy in (top + 1)..bottom {
                    for sx in (area.x + 1)..(area.right() - 1) {
                        if hit(sx, sy)
                            && [(-1, 0), (1, 0), (0, -1), (0, 1)]
                                .into_iter()
                                .any(|(dx, dy)| !hit(sx + dx, sy + dy))
                        {
                            fb.set_pixel(sx, sy, coral);
                        }
                    }
                }
            }
            if let Some(hurtbox) = &clip.hurtbox {
                outline(fb, hurtbox, teal);
            } else {
                let hurtbox = self.hurtbox;
                fb.draw_circle(
                    px + (hurtbox.center.0 * 2.0 * scale).round() as i32,
                    py + (hurtbox.center.1 * 2.0 * scale).round() as i32,
                    (hurtbox.radius * 2.0 * scale).round() as i32,
                    teal,
                    false,
                );
            }
        }
        if self.pivot {
            let ink = Color::rgb(251, 209, 120);
            fb.draw_line(px - 4, py, px + 4, py, ink);
            fb.draw_line(px, py - 4, px, py + 4, ink);
        }
    }
}
