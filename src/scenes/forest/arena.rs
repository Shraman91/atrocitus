use super::*;
use crate::assets::boss_sprites as art;
use crate::engine::audio::{SoundCue, play};

use crate::game::combat::GreatwoodConfig;
const TREE_SCALE: f32 = 0.74;
const SAC_FOOTPRINTS: [(f32, f32); 3] = [(-12., 2.), (12., 2.), (0., -9.)];
const ASH_DURATION: f32 = 2.15;
const WINDUP: f32 = 1.5;
const IMPACT: f32 = 2.4;
const SECOND_WINDUP: f32 = 2.77;
const SECOND_IMPACT: f32 = 3.48;

#[derive(Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Dormant,
    Fighting,
    Fallen,
}

pub(super) struct Encounter {
    pub phase: Phase,
    sacs: [i32; 3],
    core: i32,
    max_hp: f32,
    health_trail: f32,
    elapsed: f32,
    settling: f32,
    cycle: f32,
    target: (f32, f32),
    attack: usize,
    double_root: bool,
}

impl Encounter {
    pub fn new(config: GreatwoodConfig) -> Self {
        let max_hp = (3 * config.sac_health.max(1) + config.core_health.max(1)) as f32;
        Self {
            phase: Phase::Dormant,
            sacs: [config.sac_health.max(1); 3],
            core: config.core_health.max(1),
            max_hp,
            health_trail: max_hp,
            elapsed: 0.,
            settling: 0.,
            cycle: 0.,
            target: (0., 0.),
            attack: 0,
            double_root: false,
        }
    }
}

impl Encounter {
    pub fn restore_fallen(&mut self) {
        self.phase = Phase::Fallen;
        self.sacs = [0; 3];
        self.core = 0;
        self.health_trail = 0.;
        self.settling = 0.;
    }

    pub fn perspective(&self) -> bool {
        self.active() || self.settling > 0.
    }
    pub fn active(&self) -> bool {
        self.phase == Phase::Fighting
    }
    pub(super) fn exposed(&self) -> bool {
        self.sacs == [0; 3]
    }
    pub fn hp(&self) -> i32 {
        self.core + self.sacs.iter().sum::<i32>()
    }

    pub(super) fn health(&self) -> (f32, f32) {
        (
            self.hp() as f32 / self.max_hp,
            self.health_trail / self.max_hp,
        )
    }

    fn ash_progress(&self) -> f32 {
        if self.phase == Phase::Fallen {
            1. - self.settling / ASH_DURATION
        } else {
            0.
        }
    }

    fn warning_radius(&self) -> f32 {
        match self.attack % 3 {
            1 => 15.,
            2 => 18.,
            _ if self.double_root && self.cycle >= SECOND_WINDUP => 16.,
            _ => 14.,
        }
    }

    fn pose_age(&self) -> f32 {
        if self.double_root && self.cycle >= SECOND_WINDUP {
            self.cycle - (SECOND_IMPACT - IMPACT)
        } else {
            self.cycle
        }
    }

    // Melee targets occupy the two flanks and the north side of the root ball.
    pub fn hit(
        &mut self,
        center: (f32, f32),
        damage: i32,
        mut overlaps: impl FnMut((f32, f32), f32) -> bool,
    ) -> bool {
        if !self.active() {
            return false;
        }
        if self.exposed() {
            if !overlaps(center, 13.) {
                return false;
            }
            self.core = (self.core - damage).max(0);
            if self.core == 0 {
                self.phase = Phase::Fallen;
                self.settling = ASH_DURATION;
                play(SoundCue::GreatwoodFalls);
            } else {
                play(SoundCue::EnemyHit);
            }
            return true;
        }
        for (i, (x, y)) in SAC_FOOTPRINTS.into_iter().enumerate() {
            if self.sacs[i] > 0 && overlaps((center.0 + x, center.1 + y), 7.) {
                self.sacs[i] = (self.sacs[i] - damage).max(0);
                if self.sacs[i] == 0 {
                    play(SoundCue::SacRupture);
                } else {
                    play(SoundCue::EnemyHit);
                }
                return true;
            }
        }
        false
    }

    fn pose(&self, time: f32, mut put: impl FnMut(i32, i32, Color, bool)) {
        let ash = self.ash_progress();
        let age = self.pose_age();
        if ash >= 1. {
            return;
        }
        for part in art::BOSS_PARTS {
            let frame = match part.name {
                "canopy" => art::CANOPY.frame_at(time),
                "trunk" if self.phase == Phase::Fallen => 4,
                "trunk" if self.exposed() => 3,
                "trunk" if self.active() && age > WINDUP => 2,
                "trunk" => (time / 0.7) as usize % 2,
                "core" if self.exposed() && self.active() => art::CORE.frame_at(time),
                "core" => continue,
                "arm_left" | "arm_right"
                    if self.active() && age >= IMPACT && self.attack % 3 == 2 =>
                {
                    3
                }
                "arm_left" | "arm_right" if self.active() && age >= IMPACT => 2,
                "arm_left" | "arm_right" if self.active() && age >= WINDUP => 1,
                "sac_left" | "sac_right" | "sac_crown" => {
                    let i = if part.name == "sac_left" {
                        0
                    } else if part.name == "sac_right" {
                        1
                    } else {
                        2
                    };
                    if self.sacs[i] == 0 {
                        2
                    } else {
                        (time / 0.45) as usize % 2
                    }
                }
                _ => 0,
            };
            part.draw(frame, 0, 0, |x, y, [r, g, b], glow| {
                let color = Color::rgb(r, g, b);
                if ash == 0. {
                    put(x, y, color, glow);
                    return;
                }
                let grain = ash_grain(x, y);
                let height = (1. + y as f32 / 135.).clamp(0., 1.);
                let crumbles_at = 0.08 + height * 0.65 + grain * 0.24;
                if ash < crumbles_at {
                    let tint = ((ash + 0.18 - crumbles_at) * 3.1 + ash * 0.7).clamp(0.15, 1.);
                    put(x, y, color.lerp(Color::rgb(144, 137, 148), tint), false);
                } else if ash - crumbles_at < 0.17 && grain > 0.9 {
                    let drift = (ash - crumbles_at) * 100.;
                    put(
                        x + drift as i32,
                        y - (drift * 0.8) as i32,
                        Color::rgb(147, 138, 151),
                        false,
                    );
                }
            });
        }
    }
}

// North-facing pinhole camera. The same inverse maps floor texels and mouse aim.
struct View {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    blend: f32,
    samples: f32,
}
impl View {
    fn zoom(&self) -> f32 {
        self.samples * (1. + self.blend * ((self.h / self.samples / 124.).clamp(0.6, 1.08) - 1.))
    }
    fn scale(&self, y: f32) -> f32 {
        self.zoom() / (1. + self.blend * (self.y - y) / 100.).max(0.15)
    }
    fn project(&self, x: f32, y: f32) -> (f32, f32, f32) {
        let k = self.scale(y);
        (
            self.w * 0.5 + (x - self.x) * k,
            self.baseline() + (y - self.y) * k * (1. - 0.48 * self.blend),
            k,
        )
    }
    fn baseline(&self) -> f32 {
        self.h * (0.5 + 0.26 * self.blend)
    }
    fn ground(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let v = y - self.baseline();
        let denom = self.zoom() * (1. - 0.48 * self.blend) + v * self.blend / 100.;
        if denom <= 0.01 {
            return None;
        }
        let wy = self.y + v / denom;
        Some((self.x + (x - self.w * 0.5) / self.scale(wy), wy))
    }
}

impl ForestScene {
    fn view(&self) -> View {
        let blend = if self.boss.phase == Phase::Fallen {
            (self.boss.settling / 1.3).min(1.)
        } else {
            (self.boss.elapsed / 1.1).min(1.)
        };
        let x = self.camera.x + self.camera.screen_w * 0.5;
        let y = self.camera.y + self.camera.screen_h * 0.5;
        let (cx, cy) = self
            .area_config
            .get_part(self.current_part_id)
            .and_then(|p| p.stage_center)
            .unwrap_or((x, y));
        View {
            x: x + (cx - x) * 0.55 * blend,
            y: y + (cy + 18. - y) * 0.55 * blend,
            w: self.camera.screen_w,
            h: self.camera.screen_h,
            blend,
            samples: 1.,
        }
    }
    pub(super) fn arena_aim(&self, mouse: (f32, f32)) -> (f32, f32) {
        let view = self.view();
        if let Some(center) = self
            .area_config
            .get_part(self.current_part_id)
            .and_then(|p| p.stage_center)
        {
            let (sx, sy, k) = view.project(center.0, center.1);
            for (i, (dx, dy)) in art::WEAK_POINTS.into_iter().enumerate() {
                let distance = (mouse.0 - sx - dx as f32 * k * TREE_SCALE)
                    .hypot(mouse.1 - sy - dy as f32 * k * TREE_SCALE);
                if self.boss.sacs[i] > 0 && distance < 6. * k {
                    let (x, y) = SAC_FOOTPRINTS[i];
                    return (center.0 + x, center.1 + y);
                }
            }
            if self.boss.exposed()
                && (mouse.0 - sx).hypot(mouse.1 - sy + 22. * TREE_SCALE * k) < 8. * k
            {
                return center;
            }
        }
        view.ground(mouse.0, mouse.1).unwrap_or((self.player.x, 0.))
    }
    pub(super) fn update_arena(&mut self, dt: f32, center: (f32, f32)) {
        self.boss.settling = (self.boss.settling - dt).max(0.);
        self.boss.health_trail =
            (self.boss.health_trail - dt * self.boss.max_hp * 0.31).max(self.boss.hp() as f32);
        if self.player.is_dead {
            return;
        }
        let dx = self.player.x - center.0;
        let dy = self.player.y - center.1;
        let distance = dx.hypot(dy);
        if self.boss.phase == Phase::Dormant && distance < 65. {
            self.boss.phase = Phase::Fighting;
            play(SoundCue::GreatwoodAwakens);
            self.area_banner_timer = 0.;
        }
        if !self.boss.active() {
            return;
        }
        if distance < 9. {
            let normal = if distance > 0.01 {
                (dx / distance, dy / distance)
            } else {
                (0., 1.)
            };
            self.player.x = center.0 + 9. * normal.0;
            self.player.y = center.1 + 9. * normal.1;
        }
        let boundary = self
            .area_config
            .get_part(self.current_part_id)
            .and_then(|p| p.stage_radius)
            .unwrap_or(68.)
            + 4.;
        if distance > boundary {
            self.player.x = center.0 + dx * boundary / distance;
            self.player.y = center.1 + dy * boundary / distance;
        }
        self.boss.elapsed += dt;
        let old = self.boss.cycle;
        let pressure = if self.boss.exposed() { 1.13 } else { 1. };
        self.boss.cycle += dt * self.combat_data.greatwood.attack_speed.clamp(0.5, 2.0) * pressure;
        let crossed = |at| old < at && self.boss.cycle >= at;
        let windup = crossed(WINDUP);
        let second_windup = crossed(SECOND_WINDUP);
        let hit = crossed(IMPACT);
        let second_hit = crossed(SECOND_IMPACT);
        let spore_burst = crossed(3.3);
        if windup {
            self.boss.double_root = self.boss.exposed() && self.boss.attack % 3 == 0;
            play(SoundCue::GreatwoodWindsUp);
            self.boss.target = if self.boss.attack % 3 == 2 {
                let side = if self.player.x < center.0 { -1. } else { 1. };
                (center.0 + side * 24., center.1 + 3.)
            } else {
                (self.player.x, self.player.y)
            };
        }
        if self.boss.double_root && second_windup {
            self.boss.target = (self.player.x, self.player.y);
            play(SoundCue::GreatwoodWindsUp);
        }
        let pod = self.boss.attack % 3 == 1;
        let impact = hit || (self.boss.double_root && second_hit);
        let spores = pod && spore_burst;
        if impact {
            play(if pod {
                SoundCue::PodBurst
            } else {
                SoundCue::RootImpact
            });
        }
        if impact || spores {
            let (x, y) = self.boss.target;
            if (self.player.x - x).hypot(self.player.y - y) < self.boss.warning_radius() {
                self.player.take_damage(
                    self.combat_data.greatwood.impact_damage,
                    center,
                    HeightBand::Mid,
                    spores.then_some(StatusEffectKind::Poison),
                    &mut self.floating_texts,
                    &mut self.particles,
                );
            }
        }
        let duration = if pod || self.boss.double_root {
            4.1
        } else {
            3.4
        };
        if self.boss.cycle >= duration {
            self.boss.cycle -= duration;
            self.boss.attack += 1;
            self.boss.double_root = false;
        }
    }
    pub(super) fn draw_tree(
        &self,
        fb: &mut Framebuffer,
        x: f32,
        y: f32,
        k: f32,
        glows: &mut Vec<(usize, Color)>,
    ) {
        if self.boss.phase == Phase::Fallen {
            self.draw_ash(fb, x, y, k, 1.);
        }
        self.boss.pose(self.time, |dx, dy, col, glow| {
            let scale = TREE_SCALE * k;
            let left = (x + dx as f32 * scale).round() as i32;
            let top = (y + dy as f32 * scale).round() as i32;
            let right = (x + (dx + 1) as f32 * scale).round() as i32;
            let bottom = (y + (dy + 1) as f32 * scale).round() as i32;
            for yy in top..bottom {
                for xx in left..right {
                    if glow && fb.in_bounds(xx, yy) {
                        glows.push((yy as usize * fb.width + xx as usize, col));
                    }
                    fb.set_pixel(xx, yy, col)
                }
            }
        });
    }

    fn draw_ash(&self, fb: &mut Framebuffer, x: f32, y: f32, k: f32, depth: f32) {
        let ash = self.boss.ash_progress();
        if ash <= 0. {
            return;
        }
        let spread = 0.45 + ash * 0.55;
        let (rx, ry) = (27. * k * spread, 8. * k * depth * spread);
        fb.draw_ellipse(
            x as i32,
            y as i32,
            rx as i32,
            ry as i32,
            Color::rgba(35, 32, 43, (160. * ash) as u8),
        );
        for iy in -7..=7 {
            for ix in -26..=26 {
                let edge = (ix as f32 / 27.).hypot(iy as f32 / 8.);
                let grain = ash_grain(ix, iy);
                if edge + grain * 0.15 >= 1. || grain < 0.55 {
                    continue;
                }
                let tone =
                    Color::rgb(100, 93, 107).lerp(Color::rgb(194, 183, 190), grain * (1. - edge));
                let sx = (x + ix as f32 * k * spread).round() as i32;
                let sy = (y + iy as f32 * k * depth * spread).round() as i32;
                fb.set_pixel_blend(
                    sx,
                    sy,
                    Color::rgba(tone.r, tone.g, tone.b, (ash * 210.) as u8),
                );
            }
        }
    }

    pub(super) fn light_arena(
        &self,
        fb: &mut Framebuffer,
        lights: &[crate::engine::lighting::PointLight],
        cx: i32,
        cy: i32,
        glows: &mut Vec<(usize, Color)>,
    ) {
        // Keep only emissive samples still visible after the depth-sorted sprites.
        glows.retain(|(index, col)| fb.pixels[*index] == *col);
        self.lighting.apply_lighting(fb, lights, cx, cy, self.time);
        for &(index, col) in glows.iter() {
            fb.pixels[index] = col;
        }
    }

    fn draw_projected_tree(
        &self,
        fb: &mut Framebuffer,
        x: f32,
        y: f32,
        k: f32,
        glows: &mut Vec<(usize, Color)>,
    ) {
        const ORIGIN: (i32, i32) = (96, 136);
        let mut pose = Framebuffer::new(192, 168);
        pose.clear(Color::TRANSPARENT);
        let mut emissive = vec![false; pose.pixels.len()];
        self.boss.pose(self.time, |dx, dy, col, glow| {
            let (sx, sy) = (ORIGIN.0 + dx, ORIGIN.1 + dy);
            if pose.in_bounds(sx, sy) {
                let index = sy as usize * pose.width + sx as usize;
                pose.pixels[index] = col;
                emissive[index] = glow;
            }
        });
        let scale = TREE_SCALE * k;
        billboard(
            fb,
            &pose.pixels,
            pose.width,
            x - ORIGIN.0 as f32 * scale,
            y - ORIGIN.1 as f32 * scale,
            scale,
            |source, index, color| {
                if emissive[source] {
                    glows.push((index, color));
                }
            },
        );
    }
    pub(super) fn render_arena(&self, fb: &mut Framebuffer, bank: &SpriteBank, center: (f32, f32)) {
        let mut view = self.view();
        view.samples = fb.width as f32 / view.w;
        view.w = fb.width as f32;
        view.h = fb.height as f32;
        let mut glows = Vec::new();
        let mist = Color::rgb(66, 73, 94);
        let (_, wall_foot, wall_scale) = view.project(0., 17.);
        let raised = view.blend * 64.;
        let telegraph = self.boss.active() && self.boss.cycle >= WINDUP;
        let warning_radius = self.boss.warning_radius();
        for y in 0..fb.height {
            let sy = y as f32 + 0.5;
            let sky = Color::rgb(35, 38, 58).lerp(mist, (sy / view.h * 1.8).min(1.));
            let wall_height = (wall_foot - sy) / wall_scale;
            let row = view.ground(view.w * 0.5, sy).map(|(_, wy)| {
                let scale = view.scale(wy);
                let haze = ((view.y - wy - 12.) / 175.).clamp(0., 0.53) * view.blend;
                (wy, scale, haze)
            });
            for x in 0..fb.width {
                let sx = x as f32 + 0.5 - view.w * 0.5;
                let wall_x = view.x + sx / wall_scale;
                let pixel = if (0. ..raised).contains(&wall_height)
                    && (14. ..self.world.width as f32 - 14.).contains(&wall_x)
                {
                    rampart(wall_x, wall_height, center.0).lerp(mist, 0.4)
                } else if let Some((wy, scale, haze)) = row {
                    let wx = view.x + sx / scale;
                    if (0. ..self.world.width as f32).contains(&wx)
                        && (0. ..self.world.height as f32).contains(&wy)
                    {
                        let mut stone = sample_floor(&self.world, wx, wy, scale);
                        if telegraph {
                            let radius = (wx - self.boss.target.0).hypot(wy - self.boss.target.1);
                            let edge = (1. - (radius - warning_radius + 0.4).abs() / 1.1).max(0.);
                            let fill = ((warning_radius - radius) * 0.55).clamp(0., 1.) * 0.22;
                            let alpha =
                                (edge * 0.64 + fill) * (0.82 + 0.18 * (self.time * 13.).sin());
                            let warn = if self.boss.attack % 3 == 1 {
                                Color::rgb(164, 200, 86)
                            } else {
                                Color::rgb(240, 127, 72)
                            };
                            stone = stone.lerp(warn, alpha);
                        }
                        stone.lerp(mist, haze)
                    } else {
                        sky
                    }
                } else {
                    sky
                };
                fb.pixels[y * fb.width + x] = pixel;
            }
        }
        for p in &self.puddles {
            let (x, y, k) = view.project(p.x, p.y);
            fb.draw_ellipse(
                x as i32,
                y as i32,
                (p.radius * k) as i32,
                (p.radius * k * 0.52) as i32,
                if p.is_acid {
                    Color::rgb(95, 139, 49)
                } else {
                    Color::rgb(85, 99, 133)
                },
            );
        }
        for item in self.ground_items.iter().filter(|it| !it.collected) {
            let (x, y, k) = view.project(item.x, item.y);
            fb.draw_circle(
                x as i32,
                y as i32,
                (2. * k).max(1.) as i32,
                item.item.rarity.color(),
                true,
            );
        }
        if let Some(stain) = self
            .bloodstain
            .as_ref()
            .filter(|_| self.stain_part == Some(self.current_part_id))
        {
            let (x, y, k) = view.project(stain.x, stain.y);
            fb.draw_ellipse(
                x as i32,
                y as i32,
                (5. * k) as i32,
                (2. * k) as i32,
                Color::rgb(165, 44, 45),
            );
        }
        if telegraph {
            let (x, y, k) = view.project(self.boss.target.0, self.boss.target.1);
            let age = self.boss.pose_age();
            let (fx, frame, lift) = if self.boss.attack % 3 != 1 {
                (
                    &art::ROOT_SPIKE,
                    if age < 2.4 {
                        0
                    } else if age < 2.8 {
                        1
                    } else {
                        2
                    },
                    0.,
                )
            } else if age < 2.4 {
                (&art::POD, art::POD.frame_at(age), (2.4 - age) * 45.)
            } else if age < 2.76 {
                (&art::POD_BURST, (((age - 2.4) / 0.12) as usize).min(2), 0.)
            } else {
                (&art::SPORE_CLOUD, art::SPORE_CLOUD.frame_at(age), 0.)
            };
            let (w, h) = fx.size();
            let mut sprite = Framebuffer::new(w, h);
            sprite.clear(Color::TRANSPARENT);
            fx.draw_frame_at(frame, 0, 0, false, |dx, dy, [r, g, b], _| {
                sprite.set_pixel(dx, dy, Color::rgb(r, g, b));
            });
            let scale = k * 0.5;
            billboard(
                fb,
                &sprite.pixels,
                w,
                x - (w / 2) as f32 * scale,
                y - lift * k - h as f32 * scale,
                scale,
                |_, _, _| {},
            );
        }
        let mut order: Vec<_> = self
            .world
            .props
            .iter()
            .enumerate()
            .map(|(i, p)| (p.base_y, i))
            .collect();
        let n = order.len();
        if self.boss.phase == Phase::Fallen {
            let (x, y, k) = view.project(center.0, center.1);
            self.draw_ash(fb, x, y, k, 0.58);
        }
        order.extend([(center.1 as i32, n), (self.player.y as i32, n + 1)]);
        order.sort_unstable();
        for (_, i) in order {
            if i == n {
                let (x, y, k) = view.project(center.0, center.1);
                if self.boss.phase != Phase::Fallen {
                    fb.draw_ellipse(
                        x as i32,
                        y as i32,
                        (38. * k) as i32,
                        (7. * k) as i32,
                        Color::rgba(14, 11, 22, 120),
                    );
                }
                self.draw_projected_tree(fb, x, y, k, &mut glows);
                continue;
            }
            if i == n + 1 {
                let mut tile = Framebuffer::new(96, 96);
                tile.clear(Color::TRANSPARENT);
                self.player.draw(
                    &mut tile,
                    bank,
                    self.player.x.round() as i32 - 48,
                    self.player.y.round() as i32 - 64,
                );
                let (x, y, k) = view.project(self.player.x, self.player.y);
                billboard(
                    fb,
                    &tile.pixels,
                    96,
                    x - 48. * k,
                    y - 64. * k,
                    k,
                    |_, _, _| {},
                );
            } else {
                let p = &self.world.props[i];
                let sprite =
                    self.world
                        .get_prop_sprite(bank, p.sprite_index, (self.time * 2.) as usize);
                let (x, y, k) = view.project(p.x as f32, p.base_y as f32);
                billboard(
                    fb,
                    &sprite.pixels,
                    sprite.width,
                    x,
                    y + (p.y - p.base_y) as f32 * k,
                    k,
                    |_, _, _| {},
                );
            }
        }
        for p in &self.projectiles {
            let (x, y, k) = view.project(p.x, p.y);
            fb.draw_circle(
                x as i32,
                y as i32,
                (p.radius * k).max(1.) as i32,
                p.color,
                true,
            );
        }
        let mut lights = self.world.torch_lights.clone();
        if let Some(bonfire) = &self.bonfire {
            lights.push(bonfire.get_light());
        }
        lights.push(crate::engine::lighting::PointLight {
            x: self.player.x,
            y: self.player.y - 8.,
            radius: 38.,
            intensity: 0.55,
            color: Color::rgb(180, 200, 235),
            flicker_amount: 0.03,
        });
        for light in &mut lights {
            let (x, y, k) = view.project(light.x, light.y);
            light.x = x;
            light.y = y;
            light.radius *= k;
        }
        let (x, y, k) = view.project(center.0, center.1);
        lights.push(crate::engine::lighting::PointLight {
            x: x - 18. * k,
            y: y - 60. * k,
            radius: 90. * k,
            intensity: 0.57,
            color: Color::rgb(235, 203, 163),
            flicker_amount: 0.025,
        });
        let arena_light = LightingEngine {
            ambient: Color::rgb(127, 136, 157),
        };
        glows.retain(|(index, col)| fb.pixels[*index] == *col);
        arena_light.apply_lighting(fb, &lights, 0, 0, self.time);
        for (index, color) in glows {
            fb.pixels[index] = color;
        }
        self.particles.draw_projected(fb, |x, y| {
            let (sx, sy, _) = view.project(x, y);
            (sx, sy)
        });
        if self.debug_hitboxes {
            for (dx, dy) in SAC_FOOTPRINTS {
                let (x, y, k) = view.project(center.0 + dx, center.1 + dy);
                fb.draw_circle(
                    x as i32,
                    y as i32,
                    (7. * k) as i32,
                    Color::rgb(120, 250, 90),
                    false,
                );
            }
        }
    }

    pub(super) fn draw_arena_text(&self, fb: &mut Framebuffer) {
        let view = self.view();
        for text in &self.floating_texts {
            let (x, y, _) = view.project(text.x, text.y);
            text.draw(fb, (text.x - x).round() as i32, (text.y - y).round() as i32);
        }
    }
}

fn ash_grain(x: i32, y: i32) -> f32 {
    let n = (x as u32).wrapping_mul(0x45d9_f3b) ^ (y as u32).wrapping_mul(0x27d4_eb2d);
    ((n ^ (n >> 13)).wrapping_mul(0x85eb_ca6b) >> 24) as f32 / 255.
}

fn rampart(x: f32, height: f32, center: f32) -> Color {
    let bay = (x - center + 19.).rem_euclid(38.) - 19.;
    let window = bay.abs() < 5.0 && (18. ..49. - bay.abs() * 1.5).contains(&height);
    if window {
        if bay.abs() > 3.8 || height < 20. {
            return Color::rgb(117, 119, 136);
        }
        return Color::rgb(42, 53, 77);
    }
    let course = (height / 6.).floor();
    let block = (x + course * 7.).rem_euclid(14.);
    if height.rem_euclid(6.) < 0.75 || block < 0.75 {
        Color::rgb(43, 44, 58)
    } else if bay.abs() > 15. || (6. ..9.).contains(&height) {
        Color::rgb(91, 87, 103)
    } else {
        Color::rgb(71, 72, 92).scale(0.92 + 0.14 * (x / 14.).floor().mul_add(13., course).sin())
    }
}

fn billboard(
    fb: &mut Framebuffer,
    pixels: &[Color],
    w: usize,
    x: f32,
    y: f32,
    k: f32,
    mut on_sample: impl FnMut(usize, usize, Color),
) {
    let h = pixels.len() / w;
    let texel = |x: i32, y: i32| {
        if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
            pixels[y as usize * w + x as usize]
        } else {
            Color::TRANSPARENT
        }
    };
    for sy in (y.floor() as i32).max(0)..((y + h as f32 * k).ceil() as i32).min(fb.height as i32) {
        let v = (sy as f32 + 0.5 - y) / k - 0.5;
        let iy = v.floor() as i32;
        let fy = v - iy as f32;
        for sx in (x.floor() as i32).max(0)..((x + w as f32 * k).ceil() as i32).min(fb.width as i32)
        {
            let u = (sx as f32 + 0.5 - x) / k - 0.5;
            let ix = u.floor() as i32;
            let fx = u - ix as f32;
            let a = filtered_edge(texel(ix, iy), texel(ix + 1, iy), fx);
            let b = filtered_edge(texel(ix, iy + 1), texel(ix + 1, iy + 1), fx);
            let col = filtered_edge(a, b, fy);
            if col.a > 0 {
                let index = sy as usize * fb.width + sx as usize;
                let source = (v.round() as usize).min(h - 1) * w + (u.round() as usize).min(w - 1);
                let result = col.blend_over(fb.pixels[index]);
                fb.pixels[index] = result;
                on_sample(source, index, result);
            }
        }
    }
}

fn filtered_edge(a: Color, b: Color, t: f32) -> Color {
    if a.a == b.a {
        return a.lerp(b, t);
    }
    // Interpolate in premultiplied space so transparent texels never darken the silhouette.
    let first = f32::from(a.a) * (1. - t);
    let second = f32::from(b.a) * t;
    let coverage = first + second;
    if coverage < 0.5 {
        return Color::TRANSPARENT;
    }
    let mut color = a.lerp(b, second / coverage);
    color.a = coverage.round() as u8;
    color
}

fn sample_floor(world: &World, x: f32, y: f32, scale: f32) -> Color {
    let sample = |y: f32| {
        let ix = x as usize;
        let y = y.clamp(0., (world.height - 1) as f32);
        let iy = y as usize;
        let next_x = (ix + 1).min(world.width - 1);
        let next_y = (iy + 1).min(world.height - 1);
        let fx = x - ix as f32;
        let a = world.ground_pixels[iy * world.width + ix]
            .lerp(world.ground_pixels[iy * world.width + next_x], fx);
        let b = world.ground_pixels[next_y * world.width + ix]
            .lerp(world.ground_pixels[next_y * world.width + next_x], fx);
        a.lerp(b, y - iy as f32)
    };
    let footprint = (0.7 / (scale * scale) - 0.2).clamp(0., 5.);
    sample(y - footprint).lerp(sample(y + footprint), 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_picking_inverts_the_transition_at_all_supported_sizes() {
        for (w, h) in [(120., 80.), (160., 100.), (200., 120.)] {
            for blend in [0., 0.25, 0.75, 1.] {
                let view = View {
                    x: 240.,
                    y: 165.,
                    w,
                    h,
                    blend,
                    samples: 1.,
                };
                for point in [(199., 180.), (260., 105.), (241., 214.)] {
                    let (x, y, _) = view.project(point.0, point.1);
                    let picked = view.ground(x, y).unwrap();
                    assert!((picked.0 - point.0).hypot(picked.1 - point.1) < 0.001);
                }
            }
        }
    }

    #[test]
    fn greatwood_lands_its_first_hit_sooner_with_the_same_damage() {
        let mut fast = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        let mut original_tempo =
            ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        original_tempo.combat_data.greatwood.attack_speed = 1.0;
        for scene in [&mut fast, &mut original_tempo] {
            scene.player.y = 210.;
            for _ in 0..132 {
                scene.update_arena(1. / 60., (240., 150.));
            }
        }
        assert_eq!(original_tempo.player.hp, original_tempo.player.max_hp);
        assert_eq!(fast.player.max_hp - fast.player.hp, 3);
        assert_eq!(fast.boss.hp(), 112);
    }

    #[test]
    fn exposed_greatwood_retargets_the_second_root_and_falls_to_ash() {
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        let center = (240., 150.);
        scene.player.y = 210.;
        scene.boss.sacs = [0; 3];
        for _ in 0..84 {
            scene.update_arena(1. / 60., center);
        }
        assert_eq!(scene.boss.target, (240., 210.));
        scene.player.x = 260.;
        scene.player.y = 192.;
        for _ in 0..54 {
            scene.update_arena(1. / 60., center);
        }
        assert_eq!(scene.player.hp, scene.player.max_hp);
        assert_eq!(scene.boss.target, (260., 192.));
        for _ in 0..36 {
            scene.update_arena(1. / 60., center);
        }
        assert_eq!(scene.player.hp, scene.player.max_hp - 3);
        let mut ui = UiCanvas::new(120, 40);
        scene.draw_greatwood_health(&mut ui);
        assert!((0..120).any(|x| {
            ui.get_cell(x, 36)
                .is_some_and(|cell| "▏▎▍▌▋▊▉".contains(cell.ch))
        }));
        assert!(scene.boss.hit(center, 100, |_, _| true));
        for _ in 0..150 {
            scene.update_arena(1. / 60., center);
        }
        assert_eq!(scene.boss.ash_progress(), 1.);
        scene.boss.pose(2.5, |_, _, _, _| {
            panic!("Felled Greatwood still draws its body")
        });
        let mut fb = Framebuffer::new(120, 80);
        scene.draw_tree(&mut fb, 60., 40., 1., &mut Vec::new());
        assert!(fb.pixels.iter().any(|&col| col != Color::BLACK));
    }

    #[test]
    fn dormant_approach_attack_death_and_retry() {
        let bank = SpriteBank::build();
        let input = InputState::new();
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::DeepForest, 60);
        scene.on_resize(160, 100);
        scene.switch_to_part(ForestPartId::CastleKeep, (240., 270.));
        assert!(scene.enemies.is_empty());
        assert_eq!(scene.camera.screen_w, 160.);
        for _ in 0..90 {
            scene.update(1. / 60., &input, &bank);
        }
        assert!(scene.boss.phase == Phase::Dormant);
        scene.player.y = 210.;
        for _ in 0..150 {
            scene.update(1. / 60., &input, &bank);
        }
        assert!(scene.boss.active());
        assert!(scene.player.hp < scene.player.max_hp);
        let mut fb = Framebuffer::new(120, 80);
        for (w, h) in [(120, 80), (160, 100), (200, 120), (120, 80)] {
            scene.on_resize(w, h);
            fb.resize(w, h);
            scene.render(&mut fb, &mut UiCanvas::new(w, h / 2), &bank);
            assert!(fb.pixels.iter().any(|c| c.r > 150 && c.g > 80));
            let detail = fb.detail().unwrap();
            assert_eq!((detail.width, detail.height), (w * 2, h * 2));
            assert!((0..h / 2).any(|row| (0..w).any(|col| {
                let [left, right, _, _] = fb.quadrants(col, row).unwrap();
                left != right
            })));
        }
        scene.player.hp = 1;
        for _ in 0..420 {
            scene.update(1. / 60., &input, &bank);
        }
        assert!(scene.boss.phase == Phase::Dormant);
        fb.clear(Color::BLACK);
        scene.render(&mut fb, &mut UiCanvas::new(120, 40), &bank);
        assert!(fb.detail().is_none());
        assert_eq!(scene.player.hp, scene.player.max_hp);
        assert!(scene.enemies.is_empty());
        assert_eq!(scene.bloodstain.as_ref().unwrap().souls, 60);
        scene.player.y = 210.;
        scene.update(1. / 60., &input, &bank);
        assert!(scene.boss.active());
    }

    #[test]
    fn every_mantle_can_damage_a_sac_through_normal_controls() {
        let bank = SpriteBank::build();
        for class in [
            ClassKind::Mage,
            ClassKind::Knight,
            ClassKind::Hunter,
            ClassKind::Assassin,
            ClassKind::Alchemist,
        ] {
            let mut scene = ForestScene::new(Some(class), ForestPartId::CastleKeep, 0);
            scene.player.x = 228.;
            scene.player.y = 175.;
            let mut input = InputState::new();
            for _ in 0..72 {
                scene.update(1. / 60., &input, &bank);
            }
            let initial = scene.boss.hp();
            let view = scene.view();
            let (x, y, k) = view.project(240., 150.);
            let (dx, dy) = art::WEAK_POINTS[0];
            input.mouse_pos = (
                x + dx as f32 * TREE_SCALE * k,
                y + dy as f32 * TREE_SCALE * k,
            );
            input.mouse_ever_detected = true;
            input.mouse_left_just_pressed = true;
            scene.update(1. / 60., &input, &bank);
            input.consume_edges();
            for _ in 0..48 {
                scene.update(1. / 60., &input, &bank);
            }
            assert!(
                scene.boss.hp() < initial,
                "{class:?} missed the selected sac"
            );
        }
    }

    #[test]
    fn core_opens_after_three_distinct_sacs_and_death_is_final() {
        let mut boss = Encounter::new(GreatwoodConfig::default());
        assert!(!boss.hit((0., 0.), 100, |_, _| true));
        boss.phase = Phase::Fighting;
        for position in SAC_FOOTPRINTS {
            assert!(boss.hit((0., 0.), 100, |p, _| p == position));
            assert!(!boss.hit((0., 0.), 100, |p, _| p == position));
        }
        assert!(boss.exposed());
        assert!(boss.hit((0., 0.), 100, |p, _| p == (0., 0.)));
        assert!(boss.phase == Phase::Fallen);
        assert!(!boss.hit((0., 0.), 100, |_, _| true));
    }
}
