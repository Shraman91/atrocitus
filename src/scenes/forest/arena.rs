use super::*;
use super::arena_view::{View, WallHit};
use crate::assets::boss_sprites as art;
use crate::engine::audio::{SoundCue, play};
use crate::engine::FontSize;
use crate::game::combat::GreatwoodConfig;
use crate::game::boss::presentation::{BossCue, BossPresentation};
use crate::game::particles::CombatTone;
use crate::game::player::wrap_angle;
use std::f32::consts::FRAC_PI_2;

#[cfg(feature = "gpu")]
#[path = "arena_native.rs"]
pub(super) mod native;

const TREE_SCALE: f32 = 0.74;
const SAC_FOOTPRINTS: [(f32, f32); 3] = [(-12., 2.), (12., 2.), (0., -9.)];
const ASH_DURATION: f32 = 2.15;
const WINDUP: f32 = 1.5;
const IMPACT: f32 = 2.4;
const SECOND_WINDUP: f32 = 2.77;
const SECOND_IMPACT: f32 = 3.48;
const SWEEP_ACTIVE_END: f32 = 2.78;
const STOMP_RADIUS: f32 = 46.0;
const STOMP_RING_DURATION: f32 = 0.65;
const SWEEP_INNER_RADIUS: f32 = 12.0;
const SWEEP_OUTER_RADIUS: f32 = 54.0;
const SWEEP_OUTER_EXPOSED: f32 = 58.0;
const SWEEP_HALF_ANGLE: f32 = 1.13; // ~65 deg each side (~130 deg total arc)
const SWEEP_CONTACT_ANGLE: f32 = 0.44;
const DEFAULT_STAGE_RADIUS: f32 = 92.0;

#[derive(Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Dormant,
    Fighting,
    Fallen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BossAttack {
    RootSpike,
    HandSweep,
    SeedPod,
    AoEStomp,
}

impl BossAttack {
    fn from_index(index: usize) -> Self {
        match index % 4 {
            0 => Self::RootSpike,
            1 => Self::SeedPod,
            2 => Self::HandSweep,
            _ => Self::AoEStomp,
        }
    }

    pub(super) fn callout(self) -> &'static str {
        match self {
            Self::RootSpike => "RISING ROOTS",
            Self::HandSweep => "SWEEPING BOUGH",
            Self::SeedPod => "BLIGHTED SPORES",
            Self::AoEStomp => "ROOT TREMOR",
        }
    }
}

pub(super) struct Encounter {
    pub phase: Phase,
    sacs: [i32; 3],
    core: i32,
    max_hp: f32,
    health_trail: f32,
    settling: f32,
    cycle: f32,
    target: (f32, f32),
    attack: usize,
    double_root: bool,
    sweep_angle: f32,
    sweep_side: f32,
    sweep_hit_landed: bool,
    stomp_ring_timer: f32,
    presentation: BossPresentation,
    impact: Option<BossImpact>,
}

pub(super) struct BossImpact {
    pub position: (f32, f32),
    pub height: f32,
    pub broken: bool,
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
            settling: 0.,
            cycle: 0.,
            target: (0., 0.),
            attack: 0,
            double_root: false,
            sweep_angle: FRAC_PI_2,
            sweep_side: 1.,
            sweep_hit_landed: false,
            stomp_ring_timer: 0.,
            presentation: BossPresentation::default(),
            impact: None,
        }
    }

    pub fn restore_fallen(&mut self) {
        self.phase = Phase::Fallen;
        self.sacs = [0; 3];
        self.core = 0;
        self.health_trail = 0.;
        self.settling = 0.;
        self.presentation = BossPresentation::default();
        self.impact = None;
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

    pub(super) fn current_attack(&self) -> BossAttack {
        BossAttack::from_index(self.attack)
    }

    fn attack_duration(&self) -> f32 {
        match self.current_attack() {
            BossAttack::SeedPod => 4.1,
            BossAttack::RootSpike if self.double_root => 4.1,
            BossAttack::AoEStomp => 3.55,
            BossAttack::HandSweep => 3.5,
            BossAttack::RootSpike => 3.4,
        }
    }

    pub(super) fn telegraph_callout(&self) -> Option<&'static str> {
        if self.active() && self.cycle >= WINDUP && self.cycle < self.attack_duration() {
            Some(self.current_attack().callout())
        } else {
            None
        }
    }

    fn ash_progress(&self) -> f32 {
        if self.phase == Phase::Fallen {
            1. - self.settling / ASH_DURATION
        } else {
            0.
        }
    }

    fn sweep_outer_radius(&self) -> f32 {
        if self.exposed() {
            SWEEP_OUTER_EXPOSED
        } else {
            SWEEP_OUTER_RADIUS
        }
    }

    fn warning_radius(&self) -> f32 {
        match self.current_attack() {
            BossAttack::SeedPod => 15.,
            BossAttack::HandSweep => self.sweep_outer_radius(),
            BossAttack::AoEStomp => STOMP_RADIUS,
            BossAttack::RootSpike if self.double_root && self.cycle >= SECOND_WINDUP => 16.,
            BossAttack::RootSpike => 14.,
        }
    }

    fn pose_age(&self) -> f32 {
        if self.double_root && self.cycle >= SECOND_WINDUP {
            self.cycle - (SECOND_IMPACT - IMPACT)
        } else {
            self.cycle
        }
    }

    fn target_countdown_radius(&self) -> Option<f32> {
        let age = self.pose_age();
        (age < IMPACT).then(|| {
            let start = if self.double_root && self.cycle >= SECOND_WINDUP {
                SECOND_WINDUP - (SECOND_IMPACT - IMPACT)
            } else {
                WINDUP
            };
            let remaining = ((IMPACT - age) / (IMPACT - start)).clamp(0.0, 1.0);
            self.warning_radius() * remaining
        })
    }

    fn attack_sprite(&self) -> (&'static art::CharSprite, usize, f32) {
        let age = self.pose_age();
        if self.current_attack() == BossAttack::RootSpike {
            (&art::ROOT_SPIKE, if age < IMPACT { 0 } else if age < 2.8 { 1 } else { 2 }, 0.)
        } else if age < IMPACT {
            (&art::POD, art::POD.frame_at(age), (IMPACT - age) * 45.)
        } else if age < 2.76 {
            (&art::POD_BURST, (((age - IMPACT) / 0.12) as usize).min(2), 0.)
        } else {
            (&art::SPORE_CLOUD, art::SPORE_CLOUD.frame_at(age), 0.)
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
            self.impact = Some(BossImpact {
                position: center,
                height: -art::CORE_CENTER.1 as f32 * TREE_SCALE,
                broken: self.core == 0,
            });
            if self.core == 0 {
                self.phase = Phase::Fallen;
                self.settling = ASH_DURATION;
                self.presentation.start(BossCue::Defeat, ASH_DURATION);
                play(SoundCue::GreatwoodFalls);
            } else {
                play(SoundCue::EnemyHit);
            }
            return true;
        }
        for (i, (x, y)) in SAC_FOOTPRINTS.into_iter().enumerate() {
            if self.sacs[i] > 0 && overlaps((center.0 + x, center.1 + y), 7.) {
                self.sacs[i] = (self.sacs[i] - damage).max(0);
                self.impact = Some(BossImpact {
                    position: (center.0 + x, center.1 + y),
                    height: -art::WEAK_POINTS[i].1 as f32 * TREE_SCALE,
                    broken: self.sacs[i] == 0,
                });
                if self.sacs[i] == 0 {
                    play(SoundCue::SacRupture);
                    if self.exposed() {
                        self.presentation.start(BossCue::Opening, 1.10);
                    }
                } else {
                    play(SoundCue::EnemyHit);
                }
                return true;
            }
        }
        false
    }

    pub(super) fn take_impact(&mut self) -> Option<BossImpact> {
        self.impact.take()
    }

    pub(super) fn presentation_callout(&self) -> Option<(&'static str, Color)> {
        match self.presentation.cue() {
            BossCue::Entrance => Some(("The Blighted Greatwood", Color::rgb(234, 184, 124))),
            BossCue::Opening => Some(("The heart is exposed", Color::rgb(158, 240, 200))),
            BossCue::Quiet | BossCue::Defeat => None,
        }
    }

    pub(super) fn weak_point_label(&self, locked: bool) -> String {
        let mut label = if self.exposed() {
            String::from("EXPOSED HEART")
        } else {
            let [left, right, crown] = self.sacs.map(|hp| if hp > 0 { '◆' } else { '◇' });
            format!("ROT SACS  {left} {crown} {right}")
        };
        if locked {
            label.push_str("  ·  TARGET LOCKED");
        }
        label
    }

    fn presentation_light(&self, center: (f32, f32)) -> Option<crate::engine::lighting::PointLight> {
        let color = match self.presentation.cue() {
            BossCue::Opening => Color::rgb(112, 232, 183),
            BossCue::Defeat => Color::rgb(202, 148, 133),
            BossCue::Entrance | BossCue::Quiet => Color::rgb(235, 166, 104),
        };
        self.presentation.light(center, color)
    }

    fn pose_parts(&self, time: f32, mut draw: impl FnMut(art::BossPart, usize, i32, i32)) {
        let age = self.pose_age();
        let attack = self.current_attack();

        // Body lift/slam offset for the AoE stomp attack.
        let body_y_off = if self.active() && attack == BossAttack::AoEStomp {
            if (WINDUP..IMPACT).contains(&age) {
                let t = ((age - WINDUP) / (IMPACT - WINDUP)).clamp(0., 1.);
                -(t * t * 14.).round() as i32
            } else if (IMPACT..IMPACT + 0.34).contains(&age) {
                let t = ((age - IMPACT) / 0.34).clamp(0., 1.);
                (4. * (1. - t)).round() as i32
            } else {
                0
            }
        } else {
            0
        };

        for part in art::BOSS_PARTS {
            let mut part_dx = 0i32;
            let mut part_dy = body_y_off;
            let is_left_arm = part.name == "arm_left";
            let is_right_arm = part.name == "arm_right";
            let frame = match part.name {
                "canopy" => art::CANOPY.frame_at(time),
                "trunk" if self.phase == Phase::Fallen => 4,
                "trunk" if self.exposed() => 3,
                "trunk" if self.presentation.cue() == BossCue::Entrance => 2,
                "trunk" if self.active() && age > WINDUP => 2,
                "trunk" => (time / 0.7) as usize % 2,
                "core" if self.exposed() && self.active() => art::CORE.frame_at(time),
                "core" => continue,
                "arm_left" | "arm_right" if self.active() && attack == BossAttack::HandSweep => {
                    let is_active_arm = (self.sweep_side < 0. && is_left_arm)
                        || (self.sweep_side >= 0. && is_right_arm);
                    if !is_active_arm {
                        0
                    } else if (WINDUP..IMPACT).contains(&age) {
                        let t = ((age - WINDUP) / (IMPACT - WINDUP)).clamp(0., 1.);
                        part_dx = (self.sweep_side * 12. * t).round() as i32;
                        part_dy -= (5. * t).round() as i32;
                        1
                    } else if (IMPACT..SWEEP_ACTIVE_END).contains(&age) {
                        let t = ((age - IMPACT) / (SWEEP_ACTIVE_END - IMPACT)).clamp(0., 1.);
                        part_dx = (self.sweep_side * (14. - 34. * t)).round() as i32;
                        part_dy += 4;
                        3
                    } else {
                        0
                    }
                }
                "arm_left" | "arm_right"
                    if self.active() && attack == BossAttack::AoEStomp && age >= IMPACT =>
                {
                    2
                }
                "arm_left" | "arm_right"
                    if self.active() && attack == BossAttack::AoEStomp && age >= WINDUP =>
                {
                    1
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
            draw(part, frame, part_dx, part_dy);
        }
    }

    fn pose(&self, time: f32, mut put: impl FnMut(i32, i32, Color, bool)) {
        let ash = self.ash_progress();
        if ash >= 1.0 {
            return;
        }
        self.pose_parts(time, |part, frame, part_dx, part_dy| {
            part.draw_cinematic(frame, (part_dx, part_dy), |x, y, [r, g, b], glow| {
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
        });
    }
}

impl ForestScene {
    pub(super) fn present_greatwood_fall(&mut self, center: (f32, f32)) {
        for (height, count) in [(13.0, 22), (33.0, 18), (58.0, 15)] {
            self.particles.combat.burst(center, height, None, CombatTone::Ash, count);
        }
        self.particles.combat.ring(center, 0.3, 32.0, CombatTone::Ash);
    }

    fn warning_pulse(&self) -> f32 {
        0.88 + 0.12 * (self.time * 10.0).sin() * self.player.accessibility().flash_scale()
    }

    pub(super) fn arena_yaw(&self) -> f32 {
        self.encounter_camera.projected_yaw()
    }

    pub(super) fn view(&self) -> View {
        let target = self.area_config.get_part(self.current_part_id)
            .and_then(|part| part.stage_center).unwrap_or((self.player.x, self.player.y));
        self.encounter_camera.snapshot(
            &self.camera, (self.player.x, self.player.y), target, self.player.shake_offset(self.time),
        )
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
        view.ground(mouse.0, mouse.1).unwrap_or((
            self.player.x + self.player.facing_angle.cos() * 24.,
            self.player.y + self.player.facing_angle.sin() * 24.,
        ))
    }

    pub(super) fn arena_lock_target(&self, center: (f32, f32)) -> (f32, f32) {
        SAC_FOOTPRINTS.into_iter().zip(self.boss.sacs)
            .filter(|(_, health)| *health > 0)
            .map(|((x, y), _)| (center.0 + x, center.1 + y))
            .min_by(|a, b| {
                let distance = |(x, y): (f32, f32)| (self.player.x - x).hypot(self.player.y - y);
                distance(*a).total_cmp(&distance(*b))
            })
            .unwrap_or(center)
    }

    pub(super) fn update_arena(&mut self, dt: f32, center: (f32, f32)) {
        self.boss.presentation.update(dt);
        let old_ash = self.boss.ash_progress();
        self.boss.settling = (self.boss.settling - dt).max(0.);
        let ash = self.boss.ash_progress();
        if self.boss.phase == Phase::Fallen {
            for (beat, height) in [(0.12, 42.0), (0.28, 34.0), (0.46, 18.0), (0.66, 8.0)] {
                if old_ash < beat && ash >= beat {
                    self.particles.combat.burst(center, height, None, CombatTone::Ash, 19);
                }
            }
        }
        let reduced_motion = self.player.accessibility().reduced_motion;
        self.encounter_camera.settle(dt, reduced_motion);
        self.boss.stomp_ring_timer = (self.boss.stomp_ring_timer - dt).max(0.);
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
            self.boss.presentation.start(BossCue::Entrance, 1.2);
            // Face the player toward the Greatwood on engagement so the camera frames it cleanly.
            self.player.facing_angle = (center.1 - self.player.y).atan2(center.0 - self.player.x);
            self.encounter_camera.engage(wrap_angle(self.player.facing_angle + FRAC_PI_2), reduced_motion);
            play(SoundCue::GreatwoodAwakens);
            self.area_banner_timer = 0.;
        }
        if !self.boss.active() {
            return;
        }

        let steering = if self.encounter_camera.lock_on() && distance > 0.01 {
            (-dy).atan2(-dx)
        } else {
            self.player.facing_angle
        };
        self.encounter_camera.track(dt, wrap_angle(steering + FRAC_PI_2), self.player.is_rolling, reduced_motion);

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
            .unwrap_or(DEFAULT_STAGE_RADIUS)
            + 4.;
        if distance > boundary {
            self.player.x = center.0 + dx * boundary / distance;
            self.player.y = center.1 + dy * boundary / distance;
        }

        let old = self.boss.cycle;
        let pressure = if self.boss.exposed() { 1.13 } else { 1. };
        self.boss.cycle += dt * self.combat_data.greatwood.attack_speed.clamp(0.5, 2.0) * pressure;
        let crossed = |at| old < at && self.boss.cycle >= at;
        let windup = crossed(WINDUP);
        let second_windup = crossed(SECOND_WINDUP);
        let hit = crossed(IMPACT);
        let second_hit = crossed(SECOND_IMPACT);
        let spore_burst = crossed(3.3);
        let attack = self.boss.current_attack();

        if windup {
            self.boss.double_root = self.boss.exposed() && attack == BossAttack::RootSpike;
            self.boss.sweep_hit_landed = false;
            play(SoundCue::GreatwoodWindsUp);
            match attack {
                BossAttack::HandSweep => {
                    self.boss.sweep_angle = dy.atan2(dx);
                    self.boss.sweep_side = if dx < 0. { -1. } else { 1. };
                    self.boss.target = (self.player.x, self.player.y);
                }
                BossAttack::AoEStomp => {
                    self.boss.target = center;
                }
                BossAttack::RootSpike | BossAttack::SeedPod => {
                    self.boss.target = (self.player.x, self.player.y);
                }
            }
        }
        if self.boss.double_root && second_windup {
            self.boss.target = (self.player.x, self.player.y);
            play(SoundCue::GreatwoodWindsUp);
        }

        match attack {
            BossAttack::RootSpike => {
                if hit || (self.boss.double_root && second_hit) {
                    play(SoundCue::RootImpact);
                    self.player.screen_shake.add(0.42);
                    let (x, y) = self.boss.target;
                    self.particles.combat.burst((x, y), 3.0, None, CombatTone::Bark, 18);
                    self.particles.combat.ring((x, y), 0.2, self.boss.warning_radius(), CombatTone::Bark);
                    if (self.player.x - x).hypot(self.player.y - y) < self.boss.warning_radius() {
                        self.player.take_damage(
                            self.combat_data.greatwood.impact_damage,
                            center,
                            HeightBand::Mid,
                            None,
                            &mut self.floating_texts,
                            &mut self.particles,
                        );
                    }
                }
            }
            BossAttack::SeedPod => {
                if hit {
                    play(SoundCue::PodBurst);
                    self.player.screen_shake.add(0.32);
                    self.particles.combat.burst(self.boss.target, 5.0, None, CombatTone::Spores, 22);
                    self.particles.combat.ring(self.boss.target, 0.2, self.boss.warning_radius(), CombatTone::Spores);
                }
                if spore_burst {
                    self.particles.combat.burst(self.boss.target, 4.0, None, CombatTone::Spores, 10);
                }
                if hit || spore_burst {
                    let (x, y) = self.boss.target;
                    if (self.player.x - x).hypot(self.player.y - y) < self.boss.warning_radius() {
                        self.player.take_damage(
                            self.combat_data.greatwood.impact_damage,
                            center,
                            HeightBand::Mid,
                            spore_burst.then_some(StatusEffectKind::Poison),
                            &mut self.floating_texts,
                            &mut self.particles,
                        );
                    }
                }
            }
            BossAttack::HandSweep => {
                if hit {
                    play(SoundCue::GreatwoodSweep);
                    self.player.screen_shake.add(0.5);
                    for i in 0..10 {
                        let frac = i as f32 / 9. - 0.5;
                        let a = self.boss.sweep_angle + frac * SWEEP_HALF_ANGLE * 1.8;
                        let r = 24. + (i % 3) as f32 * 9.;
                        self.particles.combat.burst((center.0 + a.cos() * r, center.1 + a.sin() * r),
                            5.0, Some(a + self.boss.sweep_side * FRAC_PI_2), CombatTone::Bark, 3);
                    }
                }
                if self.boss.cycle >= IMPACT
                    && self.boss.cycle <= SWEEP_ACTIVE_END
                    && !self.boss.sweep_hit_landed
                {
                    let sweep_t =
                        ((self.boss.cycle - IMPACT) / (SWEEP_ACTIVE_END - IMPACT)).clamp(0., 1.);
                    let arm_angle = self.boss.sweep_angle
                        + self.boss.sweep_side * (1. - 2. * sweep_t) * SWEEP_HALF_ANGLE;
                    let p_angle = dy.atan2(dx);
                    let ang_diff = wrap_angle(p_angle - arm_angle).abs();
                    let outer_r = self.boss.sweep_outer_radius();
                    if distance >= SWEEP_INNER_RADIUS && distance <= outer_r && ang_diff <= SWEEP_CONTACT_ANGLE {
                        self.boss.sweep_hit_landed = true;
                        let damaged = self.player.take_damage(
                            self.combat_data.greatwood.impact_damage,
                            center,
                            HeightBand::Mid,
                            None,
                            &mut self.floating_texts,
                            &mut self.particles,
                        );
                        if damaged {
                            // Tangential knockback in the sweep's motion direction.
                            let tx = -p_angle.sin() * -self.boss.sweep_side;
                            let ty = p_angle.cos() * -self.boss.sweep_side;
                            self.push_player_within_arena(center, boundary, tx * 10., ty * 10.);
                        }
                    }
                }
            }
            BossAttack::AoEStomp => {
                if hit {
                    play(SoundCue::GreatwoodStomp);
                    self.boss.stomp_ring_timer = STOMP_RING_DURATION;
                    self.player.screen_shake.add(0.75);
                    self.particles.combat.burst(center, 4.0, None, CombatTone::Bark, 24);
                    if distance < STOMP_RADIUS {
                        let damaged = self.player.take_damage(
                            self.combat_data.greatwood.impact_damage,
                            center,
                            HeightBand::Mid,
                            None,
                            &mut self.floating_texts,
                            &mut self.particles,
                        );
                        if damaged {
                            let (nx, ny) = if distance > 0.01 {
                                (dx / distance, dy / distance)
                            } else {
                                (0., 1.)
                            };
                            self.push_player_within_arena(center, boundary, nx * 13., ny * 13.);
                        }
                    }
                }
            }
        }

        let duration = self.boss.attack_duration();
        if self.boss.cycle >= duration {
            self.boss.cycle -= duration;
            self.boss.attack += 1;
            self.boss.double_root = false;
            self.boss.sweep_hit_landed = false;
        }
    }

    fn push_player_within_arena(
        &mut self,
        center: (f32, f32),
        boundary: f32,
        ox: f32,
        oy: f32,
    ) {
        let nx = self.player.x + ox;
        let ny = self.player.y + oy;
        let dx = nx - center.0;
        let dy = ny - center.1;
        let dist = dx.hypot(dy);
        if dist > boundary {
            self.player.x = center.0 + dx * boundary / dist;
            self.player.y = center.1 + dy * boundary / dist;
        } else {
            self.player.x = nx;
            self.player.y = ny;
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
}

#[cfg(all(test, feature = "gpu"))]
impl ForestScene {
    pub(crate) fn frame_combat_fixture(&mut self, frame: CombatFixture) {
        let center = self.area_config.get_part(self.current_part_id).unwrap().stage_center.unwrap();
        self.switch_to_part(ForestPartId::CastleKeep, (center.0, center.1 + 53.0));
        self.on_resize(160, 100);
        self.player.set_class(Some(ClassKind::Knight));
        let dt = crate::engine::timing::FIXED_DT_SECS;
        let tick = |scene: &mut Self| {
            scene.time += dt;
            scene.update_arena(dt, center);
            scene.particles.update(dt);
        };
        if matches!(frame, CombatFixture::Entrance) {
            for _ in 0..35 { tick(self); }
            return;
        }
        self.player.set_accessibility(crate::game::settings::AccessibilitySettings {
            screen_shake_scale: 0.0,
            ..Default::default()
        });
        for _ in 0..79 { tick(self); }
        if matches!(frame, CombatFixture::Exposed | CombatFixture::Dissolving) {
            for _ in 0..3 {
                assert!(self.boss.hit(center, 999, |_, _| true));
            }
            if matches!(frame, CombatFixture::Dissolving) {
                assert!(self.boss.hit(center, 999, |_, _| true));
                self.encounter_camera.celebrate(false);
                self.present_greatwood_fall(center);
                for _ in 0..47 { tick(self); }
            }
            return;
        }
        if matches!(frame, CombatFixture::Deflect) {
            self.player.is_blocking = true;
            self.player.parry_window_timer = 0.1;
            self.player.take_damage(
                5, center, HeightBand::Mid, None, &mut self.floating_texts, &mut self.particles,
            );
            for _ in 0..4 { tick(self); }
            return;
        }
        self.boss.attack = match frame {
            CombatFixture::RootWarning | CombatFixture::RootImpact => 0,
            CombatFixture::PodImpact => 1,
            CombatFixture::Sweep => 2,
            CombatFixture::Stomp => 3,
            _ => unreachable!("fixture handles non-attack frames before selecting an attack"),
        };
        self.boss.cycle = WINDUP - 0.02;
        for _ in 0..12 {
            if self.boss.cycle >= WINDUP { break; }
            tick(self);
        }
        if matches!(frame, CombatFixture::Stomp | CombatFixture::Sweep) {
            (self.player.x, self.player.y) = (center.0 + 2.0, center.1 + 58.0);
        } else {
            self.player.x += 22.0;
        }
        let age = if matches!(frame, CombatFixture::RootWarning) { 2.04 } else { IMPACT + 0.12 };
        for _ in 0..120 {
            if self.boss.cycle >= age || !self.boss.active() { break; }
            tick(self);
        }
    }
}

/// Reusable scratch buffers for the 3D boss arena renderer (zero per-frame heap churn).
pub(super) struct ArenaRenderScratch {
    pose_fb: Framebuffer,
    emissive: Vec<bool>,
    player_tile: Framebuffer,
    player_emissive: Vec<bool>,
    fx_sprite: Framebuffer,
    col_walls: Vec<Option<WallHit>>,
    skyline: Vec<crate::game::world::terrain::HorizonColumn>,
    order: Vec<(i32, usize)>,
    lights: Vec<crate::engine::lighting::PointLight>,
    glows: Vec<(usize, Color)>,
    lighting: crate::engine::lighting::LightingScratch,
    pub(super) post: crate::engine::postprocess::PostProcessScratch,
}

impl ArenaRenderScratch {
    pub(super) fn new() -> Self {
        Self {
            pose_fb: Framebuffer::new(224, 184),
            emissive: vec![false; 224 * 184],
            player_tile: Framebuffer::new(96, 96),
            player_emissive: vec![false; 96 * 96],
            fx_sprite: Framebuffer::new(1, 1),
            col_walls: Vec::with_capacity(400),
            skyline: Vec::with_capacity(400),
            order: Vec::with_capacity(64),
            lights: Vec::with_capacity(24),
            glows: Vec::with_capacity(128),
            lighting: crate::engine::lighting::LightingScratch::default(),
            post: crate::engine::postprocess::PostProcessScratch::new(),
        }
    }
}

fn draw_projected_tree_with_scratch(
    boss: &Encounter,
    time: f32,
    fb: &mut Framebuffer,
    (x, y, k): (f32, f32, f32),
    pose: &mut Framebuffer,
    emissive: &mut [bool],
    glows: &mut Vec<(usize, Color)>,
) {
    const ORIGIN: (i32, i32) = (112, 152);
    pose.clear(Color::TRANSPARENT);
    emissive.fill(false);
    boss.pose(time, |dx, dy, col, glow| {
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

impl ForestScene {
    pub(super) fn render_arena(
        &self,
        fb: &mut Framebuffer,
        bank: &SpriteBank,
        center: (f32, f32),
        scratch: &mut ArenaRenderScratch,
    ) {
        let mut view = self.view();
        view.samples = fb.width as f32 / view.w;
        view.w = fb.width as f32;
        view.h = fb.height as f32;
        let world_w = self.world.width as f32;
        let world_h = self.world.height as f32;
        scratch.glows.clear();
        let mist = Color::rgb(66, 73, 94);
        let attack = self.boss.current_attack();
        let telegraph = self.boss.active() && self.boss.cycle >= WINDUP;
        let warning_radius = self.boss.warning_radius();
        let sweep_outer = self.boss.sweep_outer_radius();
        let pulse = self.warning_pulse();
        let target_countdown = if telegraph { self.boss.target_countdown_radius() } else { None };
        let stomp_progress = if attack == BossAttack::AoEStomp && telegraph {
            ((self.boss.cycle - WINDUP) / (IMPACT - WINDUP)).clamp(0., 1.)
        } else {
            0.
        };
        let shock_r = if self.boss.stomp_ring_timer > 0. {
            let p = 1. - self.boss.stomp_ring_timer / STOMP_RING_DURATION;
            Some((10. + p * 44., (1. - p).clamp(0., 1.)))
        } else {
            None
        };
        let active_sweep_angle = if attack == BossAttack::HandSweep
            && self.boss.cycle >= IMPACT
            && self.boss.cycle <= SWEEP_ACTIVE_END
        {
            let t = ((self.boss.cycle - IMPACT) / (SWEEP_ACTIVE_END - IMPACT)).clamp(0., 1.);
            Some(self.boss.sweep_angle + self.boss.sweep_side * (1. - 2. * t) * SWEEP_HALF_ANGLE)
        } else {
            None
        };

        // Precompute per-column wall raycasts and per-row ground scanlines for smooth 360-degree rendering.
        let half_w = view.w * 0.5;
        scratch.col_walls.clear();
        scratch.skyline.clear();
        let (sin_y, cos_y) = view.yaw.sin_cos();
        let baseline = view.baseline();
        let zoom = view.zoom();
        let vert_scale = 1. - 0.48 * view.blend;
        for x in 0..fb.width {
            let xf = x as f32 + 0.5 - half_w;
            scratch
                .col_walls
                .push(view.raycast_keep_wall(xf, world_w, world_h));
            let slope = xf * view.blend / (100.0 * zoom);
            let angle = (view.yaw + slope.atan()).to_degrees();
            scratch
                .skyline
                .push(crate::game::world::terrain::horizon_column(
                    self.current_part_id,
                    angle,
                ));
        }
        let col_walls = &scratch.col_walls;
        let skyline = &scratch.skyline;
        let skyline_baseline = view.h * 0.40;
        let skyline_scale = 44.0 / view.h;

        for y in 0..fb.height {
            let sy = y as f32 + 0.5;
            let sky = Color::rgb(35, 38, 58).lerp(mist, (sy / view.h * 1.8).min(1.));
            let v = sy - baseline;
            let denom = zoom * vert_scale + v * view.blend / 100.;
            let row_info = (denom > 0.01).then(|| {
                let ry = v / denom;
                let scale = view.scale_ry(ry);
                let haze = ((-ry - 12.) / 175.).clamp(0., 0.53) * view.blend;
                let footprint = (0.7 / (scale * scale) - 0.2).clamp(0., 5.);
                let inv_scale = 1. / scale;
                let rx0 = (0.5 - half_w) * inv_scale;
                let wx0 = view.x + rx0 * cos_y - ry * sin_y;
                let wy0 = view.y + rx0 * sin_y + ry * cos_y;
                let dwx = inv_scale * cos_y;
                let dwy = inv_scale * sin_y;
                (footprint, haze, wx0, wy0, dwx, dwy)
            });

            let row_offset = y * fb.width;
            for (x, wall_hit) in col_walls.iter().copied().enumerate() {
                let background = || {
                    let height = (skyline_baseline - sy) * skyline_scale;
                    sky.lerp(skyline[x].sample(height, skyline_scale), view.blend * 0.82)
                };
                let wall_pixel = wall_hit.and_then(|hit| {
                    let coverage = (sy - hit.top_sy + 0.5)
                        .min(hit.foot_sy - sy + 0.5)
                        .clamp(0.0, 1.0);
                    (coverage > 0.0).then(|| {
                        let wall_h = ((hit.foot_sy - sy) / hit.scale).max(0.0);
                        let color = rampart(hit.wall_u, wall_h, center.0).lerp(mist, 0.4);
                        (color, coverage)
                    })
                });

                if let Some((wall, 1.0)) = wall_pixel {
                    fb.pixels[row_offset + x] = wall;
                    continue;
                }
                let pixel = if let Some((footprint, haze, wx0, wy0, dwx, dwy)) = row_info {
                    let xf = x as f32;
                    let wx = wx0 + xf * dwx;
                    let wy = wy0 + xf * dwy;
                    if (0. ..world_w).contains(&wx) && (0. ..world_h).contains(&wy) {
                        let mut stone = sample_floor_fast(&self.world, wx, wy, footprint);
                        if telegraph {
                            match attack {
                                BossAttack::HandSweep => {
                                    let ox = wx - center.0;
                                    let oy = wy - center.1;
                                    let r2 = ox * ox + oy * oy;
                                    let outer_r2 = sweep_outer * sweep_outer;
                                    if r2 >= SWEEP_INNER_RADIUS * SWEEP_INNER_RADIUS && r2 <= outer_r2 {
                                        let r = r2.sqrt();
                                        let ang = oy.atan2(ox);
                                        let diff = wrap_angle(ang - self.boss.sweep_angle).abs();
                                        if diff <= SWEEP_HALF_ANGLE {
                                            let edge_r = (1. - (r - sweep_outer + 0.6).abs() / 1.4).max(0.);
                                            let edge_a = (1. - (diff - SWEEP_HALF_ANGLE).abs() / 0.12).max(0.);
                                            let alpha = ((edge_r.max(edge_a) * 0.68) + 0.24) * pulse;
                                            stone = stone.lerp(Color::rgb(245, 118, 58), alpha);
                                        }
                                        if let Some(arm_ang) = active_sweep_angle {
                                            let diff = wrap_angle(ang - arm_ang).abs();
                                            if diff < SWEEP_CONTACT_ANGLE {
                                                let bright = (1. - diff / SWEEP_CONTACT_ANGLE).powi(2);
                                                stone = stone.lerp(Color::rgb(255, 224, 148), bright * 0.66);
                                            }
                                        }
                                    }
                                }
                                BossAttack::AoEStomp => {
                                    let ox = wx - center.0;
                                    let oy = wy - center.1;
                                    let r2 = ox * ox + oy * oy;
                                    let max_r = STOMP_RADIUS + 2.0;
                                    if r2 <= max_r * max_r {
                                        let r = r2.sqrt();
                                        let outer_edge = (1. - (r - STOMP_RADIUS + 0.5).abs() / 1.6).max(0.);
                                        let inner_target = STOMP_RADIUS * (1. - stomp_progress);
                                        let timing_ring = if self.boss.cycle < IMPACT {
                                            (1. - (r - inner_target).abs() / 2.2).max(0.) * 0.85
                                        } else {
                                            0.
                                        };
                                        let fill = if r < STOMP_RADIUS { 0.16 + 0.14 * stomp_progress } else { 0. };
                                        let alpha = (outer_edge * 0.72 + timing_ring + fill) * pulse;
                                        if alpha > 0.01 {
                                            stone = stone.lerp(Color::rgb(242, 92, 62), alpha.min(0.9));
                                        }
                                    }
                                }
                                BossAttack::RootSpike | BossAttack::SeedPod => {
                                    let ox = wx - self.boss.target.0;
                                    let oy = wy - self.boss.target.1;
                                    let r2 = ox * ox + oy * oy;
                                    let max_r = warning_radius + 1.6;
                                    if r2 <= max_r * max_r {
                                        let radius = r2.sqrt();
                                        let edge = (1. - (radius - warning_radius + 0.4).abs() / 1.1).max(0.);
                                        let fill = ((warning_radius - radius) * 0.55).clamp(0., 1.) * 0.22;
                                        let alpha = (edge * 0.64 + fill) * pulse;
                                        let warn = if attack == BossAttack::SeedPod {
                                            Color::rgb(164, 200, 86)
                                        } else {
                                            Color::rgb(240, 127, 72)
                                        };
                                        stone = stone.lerp(warn, alpha);
                                        if let Some(countdown) = target_countdown {
                                            let mark = (1.0 - (radius - countdown).abs()).max(0.0);
                                            stone = stone.lerp(warn.lerp(Color::WHITE, 0.65), mark * 0.55);
                                        }
                                    }
                                }
                            }
                        }
                        if let Some((sr, fade)) = shock_r {
                            let ox = wx - center.0;
                            let oy = wy - center.1;
                            let min_r = (sr - 3.4).max(0.0);
                            let max_r = sr + 3.4;
                            let r2 = ox * ox + oy * oy;
                            if r2 >= min_r * min_r && r2 <= max_r * max_r {
                                let r = r2.sqrt();
                                let band = (1. - (r - sr).abs() / 3.4).max(0.);
                                if band > 0. {
                                    stone = stone.lerp(Color::rgb(255, 214, 138), band * fade * 0.92);
                                }
                            }
                        }
                        if haze > 0.001 {
                            stone.lerp(mist, haze)
                        } else {
                            stone
                        }
                    } else {
                        background()
                    }
                } else {
                    background()
                };
                fb.pixels[row_offset + x] =
                    wall_pixel.map_or(pixel, |(wall, coverage)| pixel.lerp(wall, coverage));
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

        if telegraph && matches!(attack, BossAttack::RootSpike | BossAttack::SeedPod) {
            let (x, y, k) = view.project(self.boss.target.0, self.boss.target.1);
            let (fx, frame, lift) = self.boss.attack_sprite();
            let (w, h) = fx.size();
            let sprite = &mut scratch.fx_sprite;
            if (sprite.width, sprite.height) != (w, h) {
                sprite.resize(w, h);
            }
            sprite.clear(Color::TRANSPARENT);
            fx.draw_cinematic_frame_at(frame, 0, 0, false, |dx, dy, [r, g, b], _| {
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

        // Depth-sort all props, the boss, and the player by camera-space depth (ry).
        scratch.order.clear();
        for (i, p) in self.world.props.iter().enumerate() {
            scratch
                .order
                .push(((view.depth(p.x as f32, p.base_y as f32) * 100.) as i32, i));
        }
        let n = scratch.order.len();
        if self.boss.phase == Phase::Fallen {
            let (x, y, k) = view.project(center.0, center.1);
            self.draw_ash(fb, x, y, k, 0.58);
        }
        scratch
            .order
            .push(((view.depth(center.0, center.1) * 100.) as i32, n));
        scratch
            .order
            .push(((view.depth(self.player.x, self.player.y) * 100.) as i32, n + 1));
        scratch.order.sort_unstable();

        for &(_, i) in &scratch.order {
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
                draw_projected_tree_with_scratch(
                    &self.boss,
                    self.time,
                    fb,
                    (x, y, k),
                    &mut scratch.pose_fb,
                    &mut scratch.emissive,
                    &mut scratch.glows,
                );
                continue;
            }
            if i == n + 1 {
                let tile = &mut scratch.player_tile;
                tile.clear(Color::TRANSPARENT);
                self.player.draw_in_view(
                    tile,
                    bank,
                    self.player.x.round() as i32 - 48,
                    self.player.y.round() as i32 - 64,
                    view.yaw,
                );
                scratch.player_emissive.fill(false);
                for &(texel, marked) in &tile.emissive_marks {
                    scratch.player_emissive[texel] = tile.pixels[texel] == marked;
                }
                let (x, y, k) = view.project(self.player.x, self.player.y);
                billboard(
                    fb,
                    &tile.pixels,
                    96,
                    x - 48. * k,
                    y - 64. * k,
                    k,
                    |source, index, color| {
                        if scratch.player_emissive[source] {
                            scratch.glows.push((index, color));
                        }
                    },
                );
            } else {
                let p = &self.world.props[i];
                let sprite = self
                    .world
                    .get_prop_sprite(bank, p, (self.time * 2.) as usize);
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

        scratch.lights.clear();
        scratch.lights.extend_from_slice(&self.world.torch_lights);
        if let Some(bonfire) = &self.bonfire {
            scratch.lights.push(bonfire.get_light());
        }
        scratch.lights.push(crate::engine::lighting::PointLight {
            x: self.player.x,
            y: self.player.y - 8.,
            radius: 48.,
            intensity: 0.68,
            color: Color::rgb(205, 222, 245),
            flicker_amount: 0.02,
        });
        for light in &mut scratch.lights {
            let (x, y, k) = view.project(light.x, light.y);
            light.x = x;
            light.y = y;
            light.radius *= k;
        }
        let (x, y, k) = view.project(center.0, center.1);
        if let Some(mut light) = self.boss.presentation_light(center) {
            light.x = x;
            light.y = y - 31.0 * k;
            light.radius *= k;
            scratch.lights.push(light);
        }
        scratch.lights.push(crate::engine::lighting::PointLight {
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
        scratch
            .glows
            .retain(|(index, col)| fb.pixels[*index] == *col);
        arena_light.apply_lighting_cached(
            fb,
            &scratch.lights,
            0,
            0,
            self.time,
            &mut scratch.lighting,
        );
        for &(index, color) in &scratch.glows {
            fb.pixels[index] = color;
        }
        if self.post_process.enable_bloom && self.post_process.bloom_radius > 0 {
            PostProcessor::apply_emissive_bloom_cached(
                fb,
                185,
                0.46,
                self.post_process.bloom_radius,
                &mut scratch.post,
            );
        }
        self.particles.draw_projected(fb, |x, y| {
            let (sx, sy, _) = view.project(x, y);
            (sx, sy)
        });
        self.particles.combat.draw_terminal(fb, |x, y, z| {
            if view.w_at(view.depth(x, y)) < 0.15 {
                return None;
            }
            let (px, py, k) = view.project(x, y);
            Some((px, py - z * k))
        }, 2.0, self.player.accessibility().reduced_motion);
        if self.debug_overlay.hitboxes {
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
        if self.debug_overlay.light_bounds {
            for light in &self.world.torch_lights {
                let (lx, ly, k) = view.project(light.x, light.y);
                fb.draw_circle(
                    lx as i32,
                    ly as i32,
                    (light.radius * k * 0.45).max(2.0) as i32,
                    Color::rgba(245, 200, 95, 145),
                    false,
                );
            }
        }
        if self.debug_overlay.entity_ids || self.debug_overlay.ai_states {
            let (bx, by, _) = view.project(center.0, center.1);
            let tag = if self.boss.exposed() {
                "BOSS#GREATWOOD EXPOSED"
            } else {
                "BOSS#GREATWOOD"
            };
            TextRenderer::draw_text(
                fb,
                bx as i32 - 36,
                (by as i32 - 42).max(2),
                tag,
                FontSize::Tiny3x5,
                Color::rgb(245, 205, 120),
            );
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
    let n = (x as u32).wrapping_mul(0x045d_9f3b) ^ (y as u32).wrapping_mul(0x27d4_eb2d);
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
    if (51. ..52.3).contains(&height) || (14. ..15.).contains(&height) {
        return Color::rgb(117, 104, 120);
    }
    if bay.abs() > 13.0 && bay.abs() < 16.0 && (19. ..43.).contains(&height) {
        return Color::rgb(75, 64, 84);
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
    let wi = w as i32;
    let hi = h as i32;
    let inv_k = 1.0 / k;
    let y0 = (y.floor() as i32).max(0);
    let y1 = ((y + h as f32 * k).ceil() as i32).min(fb.height as i32);
    let x0 = (x.floor() as i32).max(0);
    let x1 = ((x + w as f32 * k).ceil() as i32).min(fb.width as i32);
    let texel = |tx: i32, ty: i32| {
        if tx >= 0 && tx < wi && ty >= 0 && ty < hi {
            pixels[ty as usize * w + tx as usize]
        } else {
            Color::TRANSPARENT
        }
    };
    for sy in y0..y1 {
        let v = (sy as f32 + 0.5 - y) * inv_k - 0.5;
        let iy = v.floor() as i32;
        let fy = v - iy as f32;
        let src_row = (v.round().max(0.) as usize).min(h - 1) * w;
        let row_offset = sy as usize * fb.width;
        let mut u = (x0 as f32 + 0.5 - x) * inv_k - 0.5;
        for sx in x0..x1 {
            let u_curr = u;
            let ix = u_curr.floor() as i32;
            let fx = u_curr - ix as f32;
            u += inv_k;
            let p00 = texel(ix, iy);
            let p10 = texel(ix + 1, iy);
            let p01 = texel(ix, iy + 1);
            let p11 = texel(ix + 1, iy + 1);
            // Fast skip completely empty tiles.
            if (p00.a | p10.a | p01.a | p11.a) == 0 {
                continue;
            }
            let src_col = (u_curr.round().max(0.) as usize).min(w - 1);
            let source = src_row + src_col;
            // Preserve razor-sharp interior outlines/eyes while anti-aliasing alpha boundaries.
            let col = if (p00.a & p10.a & p01.a & p11.a) == 255 {
                pixels[source]
            } else {
                let a = filtered_edge(p00, p10, fx);
                let b = filtered_edge(p01, p11, fx);
                filtered_edge(a, b, fy)
            };
            if col.a > 0 {
                let index = row_offset + sx as usize;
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

#[inline]
fn lerp_rgb_u8(a: Color, b: Color, t256: u32) -> Color {
    let inv = 256 - t256;
    Color {
        r: ((a.r as u32 * inv + b.r as u32 * t256 + 128) >> 8) as u8,
        g: ((a.g as u32 * inv + b.g as u32 * t256 + 128) >> 8) as u8,
        b: ((a.b as u32 * inv + b.b as u32 * t256 + 128) >> 8) as u8,
        a: 255,
    }
}

#[inline]
fn sample_floor_fast(world: &World, x: f32, y: f32, footprint: f32) -> Color {
    let w = world.width;
    let h_max = (world.height - 1) as f32;
    let ix = x as usize;
    let next_x = (ix + 1).min(w - 1);
    let fx = ((x - ix as f32) * 256.0) as u32;
    let ground = &world.ground_pixels;
    let sample_y = |sy: f32| {
        let cy = sy.clamp(0., h_max);
        let iy = cy as usize;
        let next_y = (iy + 1).min(world.height - 1);
        let fy = ((cy - iy as f32) * 256.0) as u32;
        let row0 = iy * w;
        let row1 = next_y * w;
        let a = lerp_rgb_u8(ground[row0 + ix], ground[row0 + next_x], fx);
        let b = lerp_rgb_u8(ground[row1 + ix], ground[row1 + next_x], fx);
        lerp_rgb_u8(a, b, fy)
    };
    let center = sample_y(y);
    if footprint < 0.15 {
        return center;
    }
    let outer = lerp_rgb_u8(sample_y(y - footprint), sample_y(y + footprint), 128);
    lerp_rgb_u8(center, outer, 169)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_picking_inverts_the_transition_at_all_supported_sizes() {
        for (w, h) in [(120., 80.), (160., 100.), (200., 120.)] {
            for blend in [0., 0.25, 0.75, 1.] {
                for yaw in [0., -0.7, 1.2, -2.1, std::f32::consts::PI] {
                    let view = View {
                        x: 240.,
                        y: 165.,
                        w,
                        h,
                        blend,
                        yaw,
                        lens: 1.,
                        frame_offset: 0.0,
                        samples: 1.,
                    };
                    for point in [(199., 180.), (260., 105.), (241., 214.)] {
                        let (x, y, _) = view.project(point.0, point.1);
                        let picked = view.ground(x, y).unwrap();
                        assert!(
                            (picked.0 - point.0).hypot(picked.1 - point.1) < 0.005,
                            "mismatch at ({w},{h}) blend={blend} yaw={yaw} point={point:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn camera_turns_continuously_across_the_yaw_seam_during_tilt() {
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        let center = (240., 150.);
        scene.player.x = 240.;
        scene.player.y = 200.;
        scene.update_arena(0.55, center);
        scene.encounter_camera.yaw = std::f32::consts::PI - 0.005;
        scene.player.facing_angle = -std::f32::consts::PI - FRAC_PI_2 + 0.75;
        let before = scene.arena_yaw();
        scene.update_arena(1. / 60., center);
        assert!(scene.encounter_camera.yaw > std::f32::consts::PI);
        assert!((0. ..0.11).contains(&(scene.arena_yaw() - before)));
    }

    #[test]
    fn player_oriented_camera_turns_with_player_and_steers_forward() {
        let bank = SpriteBank::build();
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        scene.player.x = 240.;
        scene.player.y = 200.;
        scene.update_arena(1. / 60., (240., 150.));
        let start_yaw = scene.encounter_camera.yaw;

        // Hold A (turn left) in keyboard-only mode.
        let mut left = InputState::new();
        left.press_key_for_test(VirtualKey::A);
        let mut prev_yaw = scene.encounter_camera.yaw;
        let max_step = crate::game::camera::encounter::TURN_CAP * (1. / 60.) + 1e-4;
        for _ in 0..45 {
            scene.update(1. / 60., &left, &bank);
            let step = wrap_angle(scene.encounter_camera.yaw - prev_yaw).abs();
            assert!(step <= max_step, "camera yaw step {step} exceeded max {max_step}");
            prev_yaw = scene.encounter_camera.yaw;
        }
        assert!(
            wrap_angle(scene.encounter_camera.yaw - start_yaw) < -0.20,
            "camera must turn left when player turns left"
        );

        // Hold D (turn right) past the original angle.
        let left_yaw = scene.encounter_camera.yaw;
        let mut right = InputState::new();
        right.press_key_for_test(VirtualKey::D);
        for _ in 0..90 {
            scene.update(1. / 60., &right, &bank);
            let step = wrap_angle(scene.encounter_camera.yaw - prev_yaw).abs();
            assert!(step <= max_step, "camera yaw step {step} exceeded max {max_step}");
            prev_yaw = scene.encounter_camera.yaw;
        }
        assert!(
            wrap_angle(scene.encounter_camera.yaw - left_yaw) > 0.35,
            "camera must turn right when player turns right"
        );

        // Moving forward (W) moves along the player's facing vector.
        let px0 = scene.player.x;
        let py0 = scene.player.y;
        let dir = (scene.player.facing_angle.cos(), scene.player.facing_angle.sin());
        let mut fwd = InputState::new();
        fwd.press_key_for_test(VirtualKey::W);
        for _ in 0..15 {
            scene.update(1. / 60., &fwd, &bank);
        }
        let move_dot = (scene.player.x - px0) * dir.0 + (scene.player.y - py0) * dir.1;
        assert!(move_dot > 1.0, "W must advance in the camera/player facing direction");
    }

    #[test]
    fn keep_transition_preserves_the_same_encounter_hud_in_all_subcell_modes() {
        use crate::engine::render_backend::{
            HeadlessBackend, QualityPreset, RenderBackend, RenderFrame, Viewport,
        };
        use crate::engine::renderer::{RendererOptions, SubcellMode};
        let bank = SpriteBank::build();
        let vp = Viewport::from_terminal(160, 50);
        let mut scene = ForestScene::new(Some(ClassKind::Mage), ForestPartId::CastleKeep, 0);
        let center = (240.0, 150.0);
        scene.player.x = center.0;
        scene.player.y = center.1 + 60.0;
        scene.on_resize(vp.pixel_width, vp.pixel_height);
        scene.camera.follow(scene.player.x, scene.player.y);
        scene.camera.x = scene.camera.target_x;
        scene.camera.y = scene.camera.target_y;
        let capture_dir = std::env::var_os("ATROCITUS_ASCENSION_TERMINAL_CAPTURE_DIR");
        let mut frame = Framebuffer::new(vp.pixel_width, vp.pixel_height);
        for (ticks, state) in [(10, "entrance"), (60, "perspective")] {
            for _ in 0..ticks {
                scene.update_arena(1.0 / 60.0, center);
            }
            assert!(scene.boss.active());
            let blend = scene.encounter_camera.blend();
            if state == "entrance" {
                assert!((0.0..0.16).contains(&blend));
            } else {
                assert!(blend >= 0.16);
            }
            let mut reference_ui = None;
            for (quality, mode) in [
                (QualityPreset::Low, SubcellMode::HalfBlock),
                (QualityPreset::High, SubcellMode::Quadrant),
                (QualityPreset::High, SubcellMode::Braille),
            ] {
                let config = quality.terminal_post_process(mode);
                scene.set_post_process_config(config);
                frame.clear(Color::BLACK);
                let mut ui = UiCanvas::new(vp.cols, vp.rows);
                scene.render(&mut frame, &mut ui, &bank);
                assert_eq!(frame.detail().is_some(), config.use_quadrants);
                assert!(frame.pixels.iter().any(|pixel| *pixel != Color::BLACK));
                let mut backend = HeadlessBackend::new(vp, quality).unwrap();
                backend.set_renderer_options(RendererOptions {
                    subcell_mode: mode,
                    ..RendererOptions::default()
                });
                backend
                    .render(&RenderFrame::from_dual_layer(vp, quality, &frame, &ui))
                    .unwrap();
                let label_row = ui.rows - 5;
                let label: String = ui.cells[label_row * ui.cols..(label_row + 1) * ui.cols]
                    .iter()
                    .map(|cell| cell.map_or(' ', |cell| cell.ch))
                    .collect();
                assert!(label.contains("BLIGHTED GREATWOOD"), "{state}: {label}");
                if let Some(ref cells) = reference_ui {
                    assert_eq!(&ui.cells, cells);
                } else {
                    reference_ui = Some(ui.cells.clone());
                }
                if let Some(ref dir) = capture_dir {
                    let dir = std::path::Path::new(dir).join("160x50");
                    std::fs::create_dir_all(&dir).unwrap();
                    std::fs::write(
                        dir.join(format!("{state}-{}.ansi", mode.as_str())),
                        backend.last_encoded_ansi(),
                    )
                    .unwrap();
                }
            }
        }
    }

    #[test]
    fn keyboard_lock_aims_at_a_live_weak_point_without_pointer_input() {
        let bank = SpriteBank::build();
        let center = (240., 150.);
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        scene.player.x = 232.;
        scene.player.y = 204.;
        scene.update_arena(1.0 / 60.0, center);
        scene.player.facing_angle = 0.0;
        let mut input = InputState::new();
        input.press_key_for_test(VirtualKey::Tab);
        assert!(!input.mouse_ever_detected);
        scene.update(1.0 / 60.0, &input, &bank);
        assert!(scene.encounter_camera.lock_on());
        assert_eq!(scene.last_mouse_world, (228.0, 152.0));
        let wanted = (152.0 - scene.player.y).atan2(228.0 - scene.player.x);
        assert!(wrap_angle(scene.player.facing_angle - wanted).abs() < 0.1);
    }

    #[test]
    fn aoe_stomp_and_hand_sweep_hit_in_zone_and_respect_safe_range() {
        let center = (240., 150.);

        // 1. HandSweep hits a player standing inside the arc, misses someone safely behind.
        let mut sweep_hit = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        sweep_hit.boss.phase = Phase::Fighting;
        sweep_hit.boss.attack = 2;
        sweep_hit.player.x = 272.;
        sweep_hit.player.y = 152.;
        for _ in 0..160 {
            sweep_hit.update_arena(1. / 60., center);
        }
        assert!(sweep_hit.player.hp < sweep_hit.player.max_hp, "sweep must strike inside arc");
        assert_eq!(
            sweep_hit.player.max_hp - sweep_hit.player.hp,
            sweep_hit.combat_data.greatwood.impact_damage,
            "sweep must deal damage only once per swing"
        );

        let mut sweep_safe = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        sweep_safe.boss.phase = Phase::Fighting;
        sweep_safe.boss.attack = 2;
        sweep_safe.player.x = 272.;
        sweep_safe.player.y = 152.;
        for _ in 0..84 {
            sweep_safe.update_arena(1. / 60., center);
        }
        // Run behind the boss before the hand sweeps through.
        sweep_safe.player.x = 200.;
        sweep_safe.player.y = 150.;
        for _ in 0..90 {
            sweep_safe.update_arena(1. / 60., center);
        }
        assert_eq!(sweep_safe.player.hp, sweep_safe.player.max_hp);

        // 2. AoEStomp damages close players, misses players outside STOMP_RADIUS.
        let mut stomp_hit = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        stomp_hit.boss.phase = Phase::Fighting;
        stomp_hit.boss.attack = 3;
        stomp_hit.player.x = 240.;
        stomp_hit.player.y = 178.;
        for _ in 0..145 {
            stomp_hit.update_arena(1. / 60., center);
        }
        assert!(stomp_hit.player.hp < stomp_hit.player.max_hp, "stomp must hit inside radius");
        assert!(stomp_hit.boss.stomp_ring_timer > 0., "stomp must spawn shockwave ring");

        let mut stomp_safe = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        stomp_safe.boss.phase = Phase::Fighting;
        stomp_safe.boss.attack = 3;
        stomp_safe.player.x = 240.;
        stomp_safe.player.y = 208.;
        for _ in 0..145 {
            stomp_safe.update_arena(1. / 60., center);
        }
        assert_eq!(stomp_safe.player.hp, stomp_safe.player.max_hp, "stomp must miss outside radius");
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
        assert!(fb.detail().is_some(), "exploration scenes now use 2x2 quadrant detail");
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
