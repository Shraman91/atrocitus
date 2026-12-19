use super::*;
use crate::assets::boss_sprites as art;
use crate::engine::audio::{SoundCue, play};

use crate::game::combat::GreatwoodConfig;
const TREE_SCALE: f32 = 0.74;
const SAC_FOOTPRINTS: [(f32, f32); 3] = [(-12., 2.), (12., 2.), (0., -9.)];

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
    elapsed: f32,
    settling: f32,
    cycle: f32,
    target: (f32, f32),
    attack: usize,
}

impl Encounter {
    pub fn new(config: GreatwoodConfig) -> Self {
        Self {
            phase: Phase::Dormant,
            sacs: [config.sac_health.max(1); 3],
            core: config.core_health.max(1),
            elapsed: 0.,
            settling: 0.,
            cycle: 0.,
            target: (0., 0.),
            attack: 0,
        }
    }
}

impl Encounter {
    pub fn restore_fallen(&mut self) {
        self.phase = Phase::Fallen;
        self.sacs = [0; 3];
        self.core = 0;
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
                self.settling = 1.1;
                play(SoundCue::GreatwoodFalls);
            }
            return true;
        }
        for (i, (x, y)) in SAC_FOOTPRINTS.into_iter().enumerate() {
            if self.sacs[i] > 0 && overlaps((center.0 + x, center.1 + y), 7.) {
                self.sacs[i] = (self.sacs[i] - damage).max(0);
                if self.sacs[i] == 0 {
                    play(SoundCue::SacRupture);
                }
                return true;
            }
        }
        false
    }

    fn pose(&self, time: f32, mut put: impl FnMut(i32, i32, Color, bool)) {
        for part in art::BOSS_PARTS {
            let frame = match part.name {
                "canopy" => art::CANOPY.frame_at(time),
                "trunk" if self.phase == Phase::Fallen => 4,
                "trunk" if self.exposed() => 3,
                "trunk" if self.active() && self.cycle > 1.5 => 2,
                "trunk" => (time / 0.7) as usize % 2,
                "core" if self.exposed() && self.active() => art::CORE.frame_at(time),
                "core" => continue,
                "arm_left" | "arm_right"
                    if self.active() && self.cycle >= 2.4 && self.attack % 3 == 2 =>
                {
                    3
                }
                "arm_left" | "arm_right" if self.active() && self.cycle >= 2.4 => 2,
                "arm_left" | "arm_right" if self.active() && self.cycle >= 1.5 => 1,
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
                put(x, y, Color::rgb(r, g, b), glow)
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
}
impl View {
    fn zoom(&self) -> f32 {
        1. + self.blend * ((self.h / 138.).clamp(0.52, 1.) - 1.)
    }
    fn scale(&self, y: f32) -> f32 {
        self.zoom() / (1. + self.blend * (self.y - y) / 100.).max(0.15)
    }
    fn project(&self, x: f32, y: f32) -> (f32, f32, f32) {
        let k = self.scale(y);
        (
            self.w * 0.5 + (x - self.x) * k,
            self.h * (0.5 + 0.23 * self.blend) + (y - self.y) * k * (1. - 0.48 * self.blend),
            k,
        )
    }
    fn ground(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let v = y - self.h * (0.5 + 0.23 * self.blend);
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
            self.boss.settling / 1.1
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
        self.boss.cycle += dt;
        if old < 1.5 && self.boss.cycle >= 1.5 {
            self.boss.target = if self.boss.attack % 3 == 2 {
                let side = if self.player.x < center.0 { -1. } else { 1. };
                (center.0 + side * 24., center.1 + 3.)
            } else {
                (self.player.x, self.player.y)
            };
        }
        let pod = self.boss.attack % 3 == 1;
        let impact = old < 2.4 && self.boss.cycle >= 2.4;
        let spores = pod && old < 3.3 && self.boss.cycle >= 3.3;
        if impact {
            play(if pod {
                SoundCue::PodBurst
            } else {
                SoundCue::RootImpact
            });
        }
        if impact || spores {
            let (x, y) = self.boss.target;
            if (self.player.x - x).hypot(self.player.y - y) < 14. {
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
        if self.boss.cycle >= if pod { 4.1 } else { 3.4 } {
            self.boss.cycle = 0.;
            self.boss.attack += 1;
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
    pub(super) fn render_arena(&self, fb: &mut Framebuffer, bank: &SpriteBank, center: (f32, f32)) {
        let view = self.view();
        let mut glows = Vec::new();
        for y in 0..fb.height {
            for x in 0..fb.width {
                let pixel = view
                    .ground(x as f32, y as f32)
                    .and_then(|(wx, wy)| {
                        if wx >= 0.
                            && wy >= 0.
                            && wx < self.world.width as f32
                            && wy < self.world.height as f32
                        {
                            Some(
                                self.world.ground_pixels
                                    [wy as usize * self.world.width + wx as usize],
                            )
                        } else {
                            None
                        }
                    })
                    .unwrap_or(Color::rgb(26, 20, 36));
                fb.set_pixel(x as i32, y as i32, pixel);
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
        if self.boss.active() && self.boss.cycle >= 1.5 {
            let (x, y, k) = view.project(self.boss.target.0, self.boss.target.1);
            fb.draw_ellipse(
                x as i32,
                y as i32,
                (14. * k) as i32,
                (7. * k) as i32,
                Color::rgb(138, 61, 38),
            );
            let age = self.boss.cycle;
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
            fx.draw_frame(frame, 0, 0, false, |dx, dy, [r, g, b], _| {
                fb.set_pixel(
                    (x + dx as f32 * k * 0.5) as i32,
                    (y - lift * k + dy as f32 * k * 0.5) as i32,
                    Color::rgb(r, g, b),
                )
            });
        }
        let mut order: Vec<_> = self
            .world
            .props
            .iter()
            .enumerate()
            .map(|(i, p)| (p.base_y, i))
            .collect();
        let n = order.len();
        order.extend([(center.1 as i32, n), (self.player.y as i32, n + 1)]);
        order.sort_unstable();
        for (_, i) in order {
            if i == n {
                let (x, y, k) = view.project(center.0, center.1);
                self.draw_tree(fb, x, y, k, &mut glows);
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
                billboard(fb, &tile.pixels, 96, x - 48. * k, y - 64. * k, k);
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
        lights.push(crate::engine::lighting::PointLight {
            x: self.player.x,
            y: self.player.y - 8.,
            radius: 38.,
            intensity: 0.55,
            color: Color::rgb(180, 200, 235),
            flicker_amount: 0.03,
        });
        lights.push(crate::engine::lighting::PointLight {
            x: center.0,
            y: center.1 - 48.,
            radius: 95.,
            intensity: 0.65,
            color: Color::rgb(216, 172, 128),
            flicker_amount: 0.025,
        });
        for light in &mut lights {
            let (x, y, k) = view.project(light.x, light.y);
            light.x = x;
            light.y = y;
            light.radius *= k;
        }
        self.light_arena(fb, &lights, 0, 0, &mut glows);
        self.particles.draw_projected(fb, |x, y| {
            let (sx, sy, _) = view.project(x, y);
            (sx, sy)
        });
        for text in &self.floating_texts {
            let (x, y, _) = view.project(text.x, text.y);
            text.draw(fb, (text.x - x) as i32, (text.y - y) as i32);
        }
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
}

fn billboard(fb: &mut Framebuffer, pixels: &[Color], w: usize, x: f32, y: f32, k: f32) {
    let h = pixels.len() / w;
    for sy in (y.ceil() as i32).max(0)..((y + h as f32 * k).ceil() as i32).min(fb.height as i32) {
        for sx in (x.ceil() as i32).max(0)..((x + w as f32 * k).ceil() as i32).min(fb.width as i32)
        {
            let ix = (((sx as f32 - x) / k) as usize).min(w - 1);
            let iy = (((sy as f32 - y) / k) as usize).min(h - 1);
            let col = pixels[iy * w + ix];
            if col.a > 0 {
                fb.set_pixel_blend(sx, sy, col);
            }
        }
    }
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
        for (w, h) in [(120, 80), (160, 100), (200, 120)] {
            scene.on_resize(w, h);
            let mut fb = Framebuffer::new(w, h);
            scene.render(&mut fb, &mut UiCanvas::new(w, h / 2), &bank);
            assert!(fb.pixels.iter().any(|c| c.r > 150 && c.g > 80));
        }
        scene.player.hp = 1;
        for _ in 0..420 {
            scene.update(1. / 60., &input, &bank);
        }
        assert!(scene.boss.phase == Phase::Dormant);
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
