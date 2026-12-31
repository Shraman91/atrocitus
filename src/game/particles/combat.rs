use crate::engine::{Color, Framebuffer};
use std::f32::consts::{PI, TAU};

const SHARD_LIMIT: usize = 128;
const BAND_LIMIT: usize = 24;

#[derive(Clone, Copy)]
pub(crate) enum CombatTone {
    Steel,
    Deflect,
    GuardBreak,
    Wound,
    Critical,
    Sorcery,
    Spores,
    Bark,
    Heart,
    Ash,
}

impl CombatTone {
    fn color(self) -> Color {
        Color::from_hex(match self {
            Self::Steel => 0xffdca2,
            Self::Deflect => 0xaffff0,
            Self::GuardBreak => 0xff9662,
            Self::Wound => 0xd64b52,
            Self::Critical => 0xee8dbe,
            Self::Sorcery => 0xacb5ff,
            Self::Spores => 0xbdde73,
            Self::Bark => 0xd7a070,
            Self::Heart => 0x78e5b0,
            Self::Ash => 0xc8afbd,
        })
    }
}

struct Shard {
    position: [f32; 3],
    velocity: [f32; 3],
    age: f32,
    life: f32,
    size: f32,
    tone: CombatTone,
}

struct Band {
    origin: (f32, f32),
    height: f32,
    radius: f32,
    angle: f32,
    spread: f32,
    expand: f32,
    age: f32,
    life: f32,
    tone: CombatTone,
}

pub(crate) struct CombatEffects {
    shards: Vec<Shard>,
    bands: Vec<Band>,
    sequence: u32,
}

impl CombatEffects {
    pub fn new() -> Self {
        Self {
            shards: Vec::with_capacity(SHARD_LIMIT),
            bands: Vec::with_capacity(BAND_LIMIT),
            sequence: 0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.shards.retain_mut(|shard| {
            shard.age += dt;
            for (p, v) in shard.position.iter_mut().zip(shard.velocity) {
                *p += v * dt;
            }
            shard.position[2] = shard.position[2].max(0.5);
            shard.velocity[2] -= 92.0 * dt;
            shard.age < shard.life
        });
        self.bands.retain_mut(|band| {
            band.age += dt;
            band.age < band.life
        });
    }

    pub fn burst(
        &mut self,
        at: (f32, f32),
        height: f32,
        heading: Option<f32>,
        tone: CombatTone,
        count: usize,
    ) {
        self.sequence = self.sequence.wrapping_add(1);
        let rotation = self.sequence.wrapping_mul(2_654_435_761) as f32 / u32::MAX as f32;
        let count = count.min(SHARD_LIMIT - self.shards.len());
        for i in 0..count {
            let t = (i as f32 * 0.618_034 + rotation).fract();
            let angle = heading.map_or(t * TAU, |heading| heading + (t - 0.5) * 1.95);
            let speed = 19.0 + (i * 13 % 23) as f32 * 1.75;
            self.shards.push(Shard {
                position: [at.0, at.1, height],
                velocity: [angle.cos() * speed, angle.sin() * speed, 14.0 + t * 33.0],
                age: 0.0,
                life: 0.20 + (i * 7 % 17) as f32 * 0.014,
                size: if i.is_multiple_of(5) { 2.1 } else { 1.1 },
                tone,
            });
        }
    }

    pub fn slash(
        &mut self,
        at: (f32, f32),
        radius: f32,
        angle: f32,
        spread: f32,
        tone: CombatTone,
    ) {
        self.push_band(Band {
            origin: at,
            height: 11.0,
            radius,
            angle,
            spread,
            expand: 1.2,
            age: 0.0,
            life: 0.17,
            tone,
        });
    }

    pub fn ring(&mut self, at: (f32, f32), height: f32, radius: f32, tone: CombatTone) {
        self.push_band(Band {
            origin: at,
            height,
            radius: radius * 0.35,
            angle: 0.0,
            spread: PI,
            expand: radius * 0.65,
            age: 0.0,
            life: 0.34,
            tone,
        });
    }

    fn push_band(&mut self, band: Band) {
        if self.bands.len() == BAND_LIMIT {
            self.bands.remove(0);
        }
        self.bands.push(band);
    }

    fn bands(&self) -> impl Iterator<Item = (&Band, f32, Color)> {
        self.bands.iter().map(|band| {
            let t = (band.age / band.life).clamp(0.0, 1.0);
            let mut ink = band.tone.color();
            ink.a = (200.0 * (1.0 - t).powf(1.5)) as u8;
            (band, (band.radius + band.expand * t).max(1.0), ink)
        })
    }

    fn shards(&self) -> impl Iterator<Item = (&Shard, Color)> {
        self.shards.iter().map(|shard| {
            let t = (shard.age / shard.life).clamp(0.0, 1.0);
            let mut ink = shard.tone.color().lerp(Color::WHITE, (1.0 - t) * 0.3);
            ink.a = (216.0 * (1.0 - t)) as u8;
            (shard, ink)
        })
    }

    pub fn draw_terminal(
        &self,
        fb: &mut Framebuffer,
        project: impl Fn(f32, f32, f32) -> Option<(f32, f32)>,
        scale: f32,
        reduced_motion: bool,
    ) {
        let mut line = |a: (f32, f32), b: (f32, f32), ink: Color| {
            let distance = (a.0 - b.0).hypot(a.1 - b.1);
            if !distance.is_finite() || distance > 60.0 * scale {
                return;
            }
            let samples = distance.ceil().max(1.0) as i32;
            for i in 0..=samples {
                let t = i as f32 / samples as f32;
                let x = (a.0 + (b.0 - a.0) * t).round() as i32;
                let y = (a.1 + (b.1 - a.1) * t).round() as i32;
                if let Some(back) = fb.get_pixel(x, y) {
                    fb.set_overlay_quad(x, y, [ink.blend_over(back); 4]);
                }
            }
        };
        for (band, radius, ink) in self.bands() {
            let pieces = if band.spread >= PI { 32 } else { 16 };
            let point = |step: i32| {
                let angle = band.angle + band.spread * (2.0 * step as f32 / pieces as f32 - 1.0);
                project(
                    band.origin.0 + angle.cos() * radius,
                    band.origin.1 + angle.sin() * radius,
                    band.height,
                )
            };
            let mut prev = point(0);
            for i in 1..=pieces {
                let next = point(i);
                if let (Some(a), Some(b)) = (prev, next) {
                    line(a, b, ink);
                }
                prev = next;
            }
        }
        for (shard, ink) in self.shards().step_by(if reduced_motion { 4 } else { 2 }) {
            let [x, y, z] = shard.position;
            if let Some(p) = project(x, y, z) {
                let tail = if reduced_motion {
                    0.0
                } else {
                    shard.size * scale * 0.6
                };
                line(
                    p,
                    (p.0 - shard.velocity[0].signum() * tail, p.1 + tail),
                    ink,
                );
            }
        }
    }

    pub fn draw_exploration(&self, fb: &mut Framebuffer, cam: (i32, i32), reduced_motion: bool) {
        self.draw_terminal(
            fb,
            |x, y, z| Some((x - cam.0 as f32, y - cam.1 as f32 - z * 0.781_285_64)),
            1.0,
            reduced_motion,
        );
    }

    #[cfg(feature = "gpu")]
    pub fn draw_native(
        &self,
        list: &mut crate::engine::world_scene::WorldList<'_>,
        reduced_motion: bool,
    ) {
        for (band, radius, ink) in self.bands() {
            list.combat_sector(
                band.origin,
                band.height,
                radius,
                (band.angle, band.spread),
                ink,
            );
        }
        for (shard, ink) in self.shards().step_by(if reduced_motion { 3 } else { 1 }) {
            list.combat_mote(shard.position, shard.size, ink);
        }
        list.ground();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_particles_bound_storage_and_expire() {
        let mut effects = CombatEffects::new();
        for _ in 0..200 {
            effects.burst((20.0, 20.0), 8.0, Some(0.0), CombatTone::Bark, 25);
            effects.ring((20.0, 20.0), 2.0, 12.0, CombatTone::Deflect);
        }
        assert_eq!(
            (effects.shards.len(), effects.bands.len()),
            (SHARD_LIMIT, BAND_LIMIT)
        );
        let mut fb = Framebuffer::new(80, 50);
        effects.draw_terminal(&mut fb, |x, y, z| Some((x, y - z)), 1.0, false);
        assert!(fb.pixels.iter().any(|&pixel| pixel != Color::BLACK));
        for _ in 0..60 {
            effects.update(1.0 / 60.0);
        }
        assert!(effects.shards.is_empty() && effects.bands.is_empty());
    }
}
