mod render;

use super::classes::ClassKind;
use super::combat::{CombatData, HazardPuddle, HeightBand, Hitbox, HitboxShape, Hurtbox, Projectile, ScreenShake, StatusEffectKind, FloatingText};
use super::equipment::LayeredGear;
use super::particles::ParticleSystem;
use super::world::{Collider, World};
use crate::assets::palette::Palette;
use crate::engine::audio::{SoundCue, play};
use crate::assets::sprites::Direction4;
use crate::engine::color::Color;
use crate::engine::input::InputState;
#[cfg(test)]
use crate::engine::input::VirtualKey;
use crate::engine::lighting::ShadowCaster;
use std::f32::consts::PI;

pub const PLAYER_WALK_SPEED: f32 = 56.0;
pub const PLAYER_RUN_SPEED: f32 = 90.0;
pub const ROLL_DURATION: f32 = 0.38;
pub const ROLL_COOLDOWN: f32 = 0.48;
pub const ROLL_DISTANCE: f32 = 68.0;
pub const PARRY_WINDOW: f32 = 0.18;
const STAMINA_REGEN_RATE: f32 = 32.0;
const STAMINA_REGEN_DELAY: f32 = 0.35;
const POSTURE_DECAY_RATE: f32 = 18.0;
const POSTURE_DECAY_DELAY: f32 = 1.2;
const INPUT_BUFFER_WINDOW: f32 = 0.16;
const GUARD_COUNTER_WINDOW: f32 = 1.2;
const BLOCK_FEEDBACK_DURATION: f32 = 0.8;
const BLOCK_IMPACT_INTERVAL: f32 = 0.22;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MoveMode {
    #[default]
    Walk,
    Run,
}

impl MoveMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Walk => "WALK",
            Self::Run => "RUN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAttackKind {
    Primary(usize), // Combo step: 0, 1, 2
    Secondary,
}

pub struct Player {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub dir4: Direction4,
    pub flip_x: bool,
    pub facing_angle: f32, // Continuous angle for 8-direction hysteresis
    pub is_moving: bool,
    pub is_running: bool,
    pub move_mode: MoveMode,
    pub anim_timer: f32,
    pub anim_frame: usize,
    pub dust_timer: f32,
    pub equipped_class: Option<ClassKind>,
    pub gear: LayeredGear,

    // Dodge Roll state machine
    pub is_rolling: bool,
    pub roll_timer: f32,
    pub roll_cooldown: f32,
    pub roll_dir: (f32, f32),
    pub roll_buffered: bool,
    pub roll_ghosts: Vec<(f32, f32, f32, Direction4, bool)>, // (x, y, life, dir, flip)

    // Combat Stats & Resources
    pub armor_guard: u8,
    pub hp: i32,
    pub max_hp: i32,
    progression: super::progression::Progression,
    accessibility: super::settings::AccessibilitySettings,
    corruption: super::corruption::CorruptionState,
    corruption_damage_remainder: u8,
    health_trail: f32,
    pub souls: u32,
    pub mana: f32,
    pub max_mana: f32,
    pub stamina: f32,
    pub max_stamina: f32,
    stamina_regen_delay: f32,
    pub posture: f32,
    pub max_posture: f32,
    posture_regen_delay: f32,
    pub parry_window_timer: f32,
    pub guard_counter_timer: f32,
    pub deflect_feedback_timer: f32,
    pub guard_break_timer: f32,
    pending_counter_bonus: i32,
    roll_buffer_timer: f32,
    attack_buffer_timer: f32,
    post_damage_iframes:f32,
    shield_reduction:f32,
    pub poison_timer: f32,
    pub poison_tick_timer: f32,
    pub acid_timer: f32,
    pub acid_tick_timer: f32,
    pub i_frames_timer: f32,
    pub hit_stop: u32,
    pub flinch_timer: f32,
    pub is_dead: bool,
    pub death_timer: f32,
    pub screen_shake: ScreenShake,

    // Attack State Machine
    pub is_attacking: bool,
    pub attack_kind: PlayerAttackKind,
    pub attack_timer: f32,
    pub attack_duration: f32,
    attack_recovery: f32,
    attack_angle: f32,
    melee_arc: Option<(f32, f32)>,
    pub attack_hitbox_spawned: bool,
    pub attack_buffered: bool,
    pub hit_enemies_this_attack: Vec<usize>,
    pub combo_step: usize,
    pub combo_window_timer: f32,
    pub secondary_cooldown: f32,
    pub is_blocking: bool,
    pub block_feedback_timer: f32,
    pub backstab_buff_timer: f32,
    pub corpse_channel_timer: f32,
    pub corpse_channel_target: Option<usize>,
    pub is_charging_nova: bool,
    pub nova_charge_timer: f32,
}

impl Player {
    pub fn new(x: f32, y: f32) -> Self {Self::with_stats(x,y,&CombatData::default())}

    pub fn with_stats(x:f32,y:f32,data:&CombatData)->Self {
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            dir4: Direction4::South,
            flip_x: false,
            facing_angle: std::f32::consts::FRAC_PI_2, // facing South initially
            is_moving: false,
            is_running: false,
            move_mode: MoveMode::Walk,
            anim_timer: 0.0,
            anim_frame: 0,
            dust_timer: 0.0,
            equipped_class: None,
            gear: LayeredGear::empty(),
            is_rolling: false,
            roll_timer: 0.0,
            roll_cooldown: 0.0,
            roll_dir: (0.0, 1.0),
            roll_buffered: false,
            roll_ghosts: Vec::with_capacity(8),

            armor_guard: 0,
            hp: data.player.max_health.max(6),
            max_hp:data.player.max_health,
            progression: super::progression::Progression::default(),
            accessibility: super::settings::AccessibilitySettings::default(),
            corruption: super::corruption::CorruptionState::default(),
            corruption_damage_remainder: 0,
            health_trail: data.player.max_health.max(6) as f32,
            souls:data.player.initial_souls,
            mana:data.player.max_mana,
            max_mana:data.player.max_mana,
            stamina: 100.0,
            max_stamina: 100.0,
            stamina_regen_delay: 0.0,
            posture: 0.0,
            max_posture: 100.0,
            posture_regen_delay: 0.0,
            parry_window_timer: 0.0,
            guard_counter_timer: 0.0,
            deflect_feedback_timer: 0.0,
            guard_break_timer: 0.0,
            pending_counter_bonus: 0,
            roll_buffer_timer: 0.0,
            attack_buffer_timer: 0.0,
            post_damage_iframes:data.player.post_damage_iframes,
            shield_reduction:data.knight.shield_damage_reduction.clamp(0.,1.),
            poison_timer: 0.0,
            poison_tick_timer: 0.0,
            acid_timer: 0.0,
            acid_tick_timer: 0.0,
            i_frames_timer: 0.0,
            hit_stop: 0,
            flinch_timer: 0.0,
            is_dead: false,
            death_timer: 0.0,
            screen_shake: ScreenShake::new(),

            is_attacking: false,
            attack_kind: PlayerAttackKind::Primary(0),
            attack_timer: 0.0,
            attack_duration: 0.0,
            attack_recovery: 0.0,
            attack_angle: 0.0,
            melee_arc: None,
            attack_hitbox_spawned: false,
            attack_buffered: false,
            hit_enemies_this_attack: Vec::with_capacity(8),
            combo_step: 0,
            combo_window_timer: 0.0,
            secondary_cooldown: 0.0,
            is_blocking: false,
            block_feedback_timer: 0.0,
            backstab_buff_timer: 0.0,
            corpse_channel_timer: 0.0,
            corpse_channel_target: None,
            is_charging_nova: false,
            nova_charge_timer: 0.0,
        }
    }

    pub fn set_class(&mut self, class: Option<ClassKind>) {
        self.equipped_class = class;
    }

    pub fn toggle_move_mode(&mut self) -> MoveMode {
        self.move_mode = match self.move_mode {
            MoveMode::Walk => MoveMode::Run,
            MoveMode::Run => MoveMode::Walk,
        };
        self.move_mode
    }

    pub fn recovering_attack(&self) -> bool {
        self.attack_recovery > 0.
    }

    pub fn get_collider(&self) -> Collider {
        Collider::new(self.x - 6.0, self.y - 4.0, 12.0, 8.0)
    }

    pub fn get_hurtbox(&self) -> Hurtbox {
        Hurtbox {
            center: (self.x, self.y - 12.0),
            radius: 7.5,
            band: HeightBand::Mid,
            is_player: true,
        }
    }

    pub fn get_shadow_caster(&self) -> ShadowCaster {
        ShadowCaster {
            x: self.x,
            y: self.y,
            width: 14.0,
            height: 28.0,
        }
    }

    pub fn is_invulnerable(&self) -> bool {
        if self.is_dead || self.i_frames_timer > 0.0 {
            return true;
        }
        if self.is_rolling {
            // Frames 2..14 of 23-frame roll (~0.033s to ~0.231s elapsed)
            let elapsed = ROLL_DURATION - self.roll_timer;
            let start_iframe = (2.0 / 23.0) * ROLL_DURATION;
            let end_iframe = (14.0 / 23.0) * ROLL_DURATION;
            if elapsed >= start_iframe && elapsed <= end_iframe {
                return true;
            }
        }
        false
    }

    pub fn health_trail(&self) -> f32 {
        self.health_trail.max(self.hp as f32)
    }

    pub fn corruption(&self) -> super::corruption::CorruptionState {
        self.corruption
    }

    pub fn set_corruption(&mut self, corruption: super::corruption::CorruptionState) {
        if self.corruption.tier() != corruption.tier() {
            self.corruption_damage_remainder = 0;
        }
        self.corruption = corruption;
        self.hp = self.hp.min(self.effective_max_hp());
        self.health_trail = self.health_trail.min(self.effective_max_hp() as f32);
    }

    pub fn effective_max_hp(&self) -> i32 {
        let vitality = i32::from(self.progression.rank(super::progression::Attribute::Vitality));
        self.corruption.effective_max_hp(self.max_hp.saturating_add(vitality))
    }

    pub fn progression(&self) -> super::progression::Progression {
        self.progression
    }

    pub fn accessibility(&self) -> super::settings::AccessibilitySettings {
        self.accessibility
    }

    pub fn set_accessibility(&mut self, settings: super::settings::AccessibilitySettings) {
        self.accessibility = settings;
    }

    pub fn shake_offset(&self, time: f32) -> (f32, f32) {
        let scale = self.accessibility.shake_scale();
        let (x, y) = self.screen_shake.get_offset(time);
        (x * scale, y * scale)
    }

    pub fn set_progression(&mut self, next: super::progression::Progression) {
        use super::progression::Attribute;
        let delta = |attribute| f32::from(next.rank(attribute)) - f32::from(self.progression.rank(attribute));
        let stamina = delta(Attribute::Endurance) * 8.0;
        let mana = delta(Attribute::Arcane) * 10.0;
        let posture = delta(Attribute::Resolve) * 10.0;
        let old_hp = self.effective_max_hp();
        self.progression = next;
        self.max_stamina += stamina;
        self.max_mana += mana;
        self.max_posture += posture;
        self.stamina = (self.stamina + stamina.max(0.0)).min(self.max_stamina);
        self.mana = (self.mana + mana.max(0.0)).min(self.max_mana);
        self.posture = self.posture.min(self.max_posture);
        let max_hp = self.effective_max_hp();
        if !self.is_dead {
            self.hp = self.hp.saturating_add((max_hp - old_hp).max(0)).min(max_hp);
        }
        self.health_trail = self.health_trail.clamp(self.hp as f32, max_hp as f32);
    }

    pub fn invest_attribute(&mut self, attribute: super::progression::Attribute) -> Result<(), &'static str> {
        let mut next = self.progression;
        next.invest(attribute, &mut self.souls)?;
        self.set_progression(next);
        Ok(())
    }

    /// Carry fractional bonus damage between landed hits because health uses whole points.
    pub(crate) fn deal_corrupted_damage(&mut self, base_damage: i32, hit: impl FnOnce(i32) -> bool) -> bool {
        let bonus = i64::from(base_damage.max(0)) * i64::from(self.corruption.damage_bonus_percent())
            + i64::from(self.corruption_damage_remainder);
        let damage = base_damage.saturating_add((bonus / 100) as i32);
        if hit(damage) {
            self.corruption_damage_remainder = (bonus % 100) as u8;
            true
        } else {
            false
        }
    }

    pub(crate) fn melee_damage(&self, base_damage: i32) -> i32 {
        base_damage.saturating_add(i32::from(self.progression.rank(super::progression::Attribute::Might)))
    }

    pub fn take_damage(
        &mut self,
        damage: i32,
        attack_origin: (f32, f32),
        band: HeightBand,
        status: Option<StatusEffectKind>,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
    ) -> bool {
        if self.is_invulnerable() {
            return false;
        }

        let hurtbox = self.get_hurtbox();
        if !band.hits(hurtbox.band) {
            return false;
        }

        let mut final_damage = damage;
        let mut blocked = false;
        let dx = attack_origin.0 - self.x;
        let dy = attack_origin.1 - self.y;
        let dist = (dx * dx + dy * dy).sqrt().max(0.01);
        let attack_dir = (dx / dist, dy / dist);

        // Check Knight Shield Block & Timed Deflection
        if self.is_blocking && self.equipped_class == Some(ClassKind::Knight) {
            let facing_x = self.facing_angle.cos();
            let facing_y = self.facing_angle.sin();
            // Dot product between facing and incoming attack direction
            let dot = facing_x * attack_dir.0 + facing_y * attack_dir.1;
            if dot > 0.2 {
                if self.parry_window_timer > 0.0 {
                    // Perfect deflection: zero HP & zero posture damage, opens guard counter!
                    self.parry_window_timer = 0.0;
                    self.deflect_feedback_timer = 0.85;
                    self.guard_counter_timer = GUARD_COUNTER_WINDOW;
                    self.block_feedback_timer = BLOCK_FEEDBACK_DURATION;
                    self.hit_stop = 4;
                    self.screen_shake.add(0.28);
                    play(SoundCue::Deflect);
                    floating_texts.push(FloatingText::new(
                        self.x,
                        self.y - 24.0,
                        "DEFLECT!",
                        Palette::TEXT_GOLD,
                        0.9,
                    ));
                    for _ in 0..10 {
                        particles.spawn_spark(
                            self.x + facing_x * 9.0,
                            self.y - 12.0,
                            -facing_x * 16.0,
                            -facing_y * 16.0,
                        );
                    }
                    return false;
                }

                // Frontal sustained block: 80% damage reduction, stamina & posture drain.
                final_damage = ((damage as f32) * (1.-self.shield_reduction)).round() as i32;
                blocked = true;
                // Sustained contact is tested every tick. Replaying hit-stop here on every
                // absorbed contact would keep the player frozen inside the enemy.
                if self.block_feedback_timer <= BLOCK_FEEDBACK_DURATION - BLOCK_IMPACT_INTERVAL {
                    self.spend_stamina(12.0);
                    self.posture += 18.0 * self.corruption.posture_strain_multiplier();
                    self.posture_regen_delay = POSTURE_DECAY_DELAY;
                    let guard_broken = self.posture >= self.max_posture;
                    if guard_broken {
                        self.posture = 0.0;
                        self.is_blocking = false;
                        self.guard_break_timer = 0.65;
                        self.flinch_timer = 0.45;
                        floating_texts.push(FloatingText::new(
                            self.x,
                            self.y - 24.0,
                            "GUARD BROKEN!",
                            Color::rgb(245, 108, 86),
                            1.0,
                        ));
                    }
                    self.hit_stop = 4;
                    self.screen_shake.add(0.25);
                    self.block_feedback_timer = BLOCK_FEEDBACK_DURATION;
                    play(if guard_broken { SoundCue::GuardBreak } else { SoundCue::ShieldBlock });
                    for _ in 0..6 {
                        particles.spawn_spark(
                            self.x + facing_x * 8.0,
                            self.y - 12.0,
                            -facing_x * 12.0,
                            -facing_y * 12.0,
                        );
                    }
                }
                if final_damage == 0 {
                    return false;
                }
            }
        }

        final_damage = (final_damage as f32 * (1. - 0.09 * self.armor_guard as f32)).round() as i32;
        if !blocked && final_damage > 0 {
            play(SoundCue::PlayerHurt);
        }
        self.hp = (self.hp - final_damage).max(0);
        self.i_frames_timer=self.post_damage_iframes;
        self.flinch_timer = 0.20;
        self.hit_stop = 3;
        self.screen_shake.add(0.45);

        // Directional flinch knockback
        self.vx = -attack_dir.0 * 22.0;
        self.vy = -attack_dir.1 * 22.0;

        floating_texts.push(FloatingText::new(
            self.x,
            self.y - 24.0,
            format!("-{}", final_damage),
            Color::rgb(255, 60, 60),
            0.85,
        ));

        for _ in 0..5 {
            particles.spawn_spark(self.x, self.y - 12.0, -attack_dir.0 * 15.0, -attack_dir.1 * 15.0);
        }

        if let Some(effect) = status {
            match effect {
                StatusEffectKind::Poison => {
                    self.poison_timer = 6.0;
                    floating_texts.push(FloatingText::new(
                        self.x,
                        self.y - 30.0,
                        "POISONED",
                        Color::rgb(100, 240, 80),
                        0.9,
                    ));
                }
                StatusEffectKind::Acid => {
                    self.acid_timer = 3.5;
                    floating_texts.push(FloatingText::new(
                        self.x,
                        self.y - 30.0,
                        "ACID BURN",
                        Color::rgb(240, 160, 40),
                        0.9,
                    ));
                }
                StatusEffectKind::Slow => {}
            }
        }

        if self.hp <= 0 {
            self.is_dead = true;
            self.death_timer = 0.0;
            self.screen_shake.add(0.8);
            true
        } else {
            false
        }
    }

    pub fn spend_stamina(&mut self, amount: f32) {
        if amount <= 0.0 {
            return;
        }
        self.stamina = (self.stamina - amount).max(0.0);
        self.stamina_regen_delay = STAMINA_REGEN_DELAY;
    }

    pub fn respawn_at(&mut self, bonfire_x: f32, bonfire_y: f32) {
        self.x = bonfire_x;
        self.y = bonfire_y + 16.0;
        self.vx = 0.0;
        self.vy = 0.0;
        self.hp = self.effective_max_hp();
        self.health_trail = self.hp as f32;
        self.mana = self.max_mana;
        self.stamina = self.max_stamina;
        self.stamina_regen_delay = 0.0;
        self.posture = 0.0;
        self.posture_regen_delay = 0.0;
        self.parry_window_timer = 0.0;
        self.guard_counter_timer = 0.0;
        self.deflect_feedback_timer = 0.0;
        self.guard_break_timer = 0.0;
        self.pending_counter_bonus = 0;
        self.roll_buffer_timer = 0.0;
        self.attack_buffer_timer = 0.0;
        self.poison_timer = 0.0;
        self.acid_timer = 0.0;
        self.i_frames_timer = 1.0;
        self.is_dead = false;
        self.death_timer = 0.0;
        self.is_attacking = false;
        self.attack_recovery = 0.0;
        self.attack_buffered = false;
        self.combo_step = 0;
        self.combo_window_timer = 0.0;
        self.is_charging_nova = false;
        self.is_blocking = false;
        self.block_feedback_timer = 0.0;
        self.flinch_timer = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_with_gear(
        &mut self,
        dt: f32,
        input: &InputState,
        mouse_world: (f32, f32),
        world: &World,
        projectiles: &mut Vec<Projectile>,
        puddles: &mut Vec<HazardPuddle>,
        hitboxes: &mut Vec<Hitbox>,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
        combat_data: &CombatData,
        gear: &mut super::inventory::ForgeState,
    ) {
        self.update_with_gear_in_view(
            dt,
            input,
            mouse_world,
            None,
            world,
            projectiles,
            puddles,
            hitboxes,
            floating_texts,
            particles,
            combat_data,
            gear,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_with_gear_in_view(
        &mut self,
        dt: f32,
        input: &InputState,
        mouse_world: (f32, f32),
        view_control: Option<(f32, bool)>,
        world: &World,
        projectiles: &mut Vec<Projectile>,
        puddles: &mut Vec<HazardPuddle>,
        hitboxes: &mut Vec<Hitbox>,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
        combat_data: &CombatData,
        gear: &mut super::inventory::ForgeState,
    ) {
        let (hits, shots) = (hitboxes.len(), projectiles.len());
        self.armor_guard = if gear.wear < 100 { gear.guard } else { 0 };
        self.update_internal(
            dt,
            input,
            mouse_world,
            view_control,
            world,
            projectiles,
            puddles,
            hitboxes,
            floating_texts,
            particles,
            combat_data,
        );
        if hitboxes.len() > hits || projectiles.len() > shots {
            let power = if gear.wear < 100 {
                gear.power as i32
            } else {
                0
            };
            for hit in &mut hitboxes[hits..] {
                hit.damage += power;
            }
            for shot in &mut projectiles[shots..] {
                shot.damage += power;
            }
            gear.wear = gear.wear.saturating_add(1).min(100);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        mouse_world: (f32, f32),
        world: &World,
        projectiles: &mut Vec<Projectile>,
        puddles: &mut Vec<HazardPuddle>,
        hitboxes: &mut Vec<Hitbox>,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
        combat_data: &CombatData,
    ) {
        self.update_internal(
            dt,
            input,
            mouse_world,
            None,
            world,
            projectiles,
            puddles,
            hitboxes,
            floating_texts,
            particles,
            combat_data,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn update_internal(
        &mut self,
        dt: f32,
        input: &InputState,
        mouse_world: (f32, f32),
        view_control: Option<(f32, bool)>,
        world: &World,
        projectiles: &mut Vec<Projectile>,
        puddles: &mut Vec<HazardPuddle>,
        hitboxes: &mut Vec<Hitbox>,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
        combat_data: &CombatData,
    ) {
        self.health_trail = (self.health_trail - dt * self.effective_max_hp() as f32 * 0.55)
            .max(self.hp as f32);
        self.block_feedback_timer = (self.block_feedback_timer - dt).max(0.0);
        self.parry_window_timer = (self.parry_window_timer - dt).max(0.0);
        self.guard_counter_timer = (self.guard_counter_timer - dt).max(0.0);
        self.deflect_feedback_timer = (self.deflect_feedback_timer - dt).max(0.0);
        self.guard_break_timer = (self.guard_break_timer - dt).max(0.0);

        if self.stamina_regen_delay > 0.0 {
            self.stamina_regen_delay = (self.stamina_regen_delay - dt).max(0.0);
        } else if self.stamina < self.max_stamina {
            let rate = if self.is_blocking {
                STAMINA_REGEN_RATE * 0.45
            } else {
                STAMINA_REGEN_RATE
            };
            self.stamina = (self.stamina + rate * dt).min(self.max_stamina);
        }

        if self.posture_regen_delay > 0.0 {
            self.posture_regen_delay = (self.posture_regen_delay - dt).max(0.0);
        } else if self.posture > 0.0 {
            self.posture = (self.posture - POSTURE_DECAY_RATE * dt).max(0.0);
        }

        if self.roll_buffer_timer > 0.0 {
            self.roll_buffer_timer = (self.roll_buffer_timer - dt).max(0.0);
            if self.roll_buffer_timer <= 0.0 {
                self.roll_buffered = false;
            }
        }
        if self.attack_buffer_timer > 0.0 {
            self.attack_buffer_timer = (self.attack_buffer_timer - dt).max(0.0);
            if self.attack_buffer_timer <= 0.0 {
                self.attack_buffered = false;
            }
        }
        // Hit-stop frames freeze player action
        if self.hit_stop > 0 {
            self.hit_stop -= 1;
            return;
        }

        // Screen shake decay
        self.screen_shake.update(dt);

        // Dead state
        if self.is_dead {
            self.death_timer += dt;
            self.vx *= 0.82;
            self.vy *= 0.82;
            return;
        }

        // Decay i-frames & flinch
        if self.i_frames_timer > 0.0 {
            self.i_frames_timer -= dt;
        }
        if self.flinch_timer > 0.0 {
            self.flinch_timer -= dt;
        }
        if self.backstab_buff_timer > 0.0 {
            self.backstab_buff_timer -= dt;
        }
        if self.secondary_cooldown > 0.0 {
            self.secondary_cooldown -= dt;
        }

        // Status effects: Poison DoT (ticks every 1.5s for 6s)
        if self.poison_timer > 0.0 {
            self.poison_timer -= dt;
            self.poison_tick_timer += dt;
            if self.poison_tick_timer >= 1.5 {
                self.poison_tick_timer = 0.0;
                self.hp = (self.hp - 1).max(0);
                floating_texts.push(FloatingText::new(
                    self.x,
                    self.y - 20.0,
                    "-1",
                    Color::rgb(80, 220, 80),
                    0.6,
                ));
                if self.hp <= 0 {
                    self.is_dead = true;
                    self.death_timer = 0.0;
                    self.screen_shake.add(0.8);
                    return;
                }
            }
        }

        // Status effects: Acid burn
        if self.acid_timer > 0.0 {
            self.acid_timer -= dt;
            self.acid_tick_timer += dt;
            if self.acid_tick_timer >= 1.0 {
                self.acid_tick_timer = 0.0;
                self.hp = (self.hp - 1).max(0);
                floating_texts.push(FloatingText::new(
                    self.x,
                    self.y - 20.0,
                    "-1",
                    Color::rgb(220, 150, 40),
                    0.6,
                ));
                if self.hp <= 0 {
                    self.is_dead = true;
                    self.death_timer = 0.0;
                    self.screen_shake.add(0.8);
                    return;
                }
            }
        }

        // Mana regeneration for Mage
        if self.equipped_class == Some(ClassKind::Mage) {
            self.mana = (self.mana + combat_data.player.mana_regen_rate * dt).min(self.max_mana);
        }

        // Decay ghost trails
        self.roll_ghosts.retain_mut(|(_, _, life, _, _)| {
            *life -= dt * 3.5;
            *life > 0.0
        });

        // Roll Cooldown & Input Buffering
        if self.roll_cooldown > 0.0 {
            self.roll_cooldown -= dt;
            if self.roll_cooldown <= 0.15 && input.action_pressed(super::settings::Action::Roll) {
                self.roll_buffered = true;
                self.roll_buffer_timer = INPUT_BUFFER_WINDOW;
            }
        }

        // Combo window timer
        self.attack_recovery = (self.attack_recovery - dt).max(0.0);
        if self.combo_window_timer > 0.0 {
            self.combo_window_timer -= dt;
            if self.combo_window_timer <= 0.0 {
                self.combo_step = 0;
            }
        }

        // Player facing: mouse aim when actively aiming, or smooth keyboard turning in 3D view.
        let use_mouse_aim = view_control.map_or(input.mouse_ever_detected, |(_, active)| active);
        if !self.is_rolling && !self.is_attacking {
            if use_mouse_aim && input.mouse_ever_detected {
                let aim_dx = mouse_world.0 - self.x;
                let aim_dy = mouse_world.1 - self.y;
                if aim_dx * aim_dx + aim_dy * aim_dy >= 144.0 {
                    let (new_dir, new_flip) = update_direction_hysteresis(
                        aim_dx,
                        aim_dy,
                        &mut self.facing_angle,
                    );
                    self.dir4 = new_dir;
                    self.flip_x = new_flip;
                }
            } else if view_control.is_some() {
                let (raw_x, _) = input.movement_vector();
                if raw_x.abs() > 0.01 {
                    let turn_rate = 1.35;
                    self.facing_angle = wrap_angle(self.facing_angle + raw_x * turn_rate * dt);
                    let (new_dir, new_flip) = direction_from_angle(self.facing_angle);
                    self.dir4 = new_dir;
                    self.flip_x = new_flip;
                }
            }
        }

        // -------------------------------------------------------------
        // COMBAT ACTIONS: ATTACK & BLOCK
        // -------------------------------------------------------------
        let aim_dx = mouse_world.0 - self.x;
        let aim_dy = mouse_world.1 - self.y;
        let aim_dist_sq = aim_dx * aim_dx + aim_dy * aim_dy;
        let (aim_norm, aim_angle) = if use_mouse_aim && input.mouse_ever_detected && aim_dist_sq >= 36.0 {
            let d = aim_dist_sq.sqrt();
            ((aim_dx / d, aim_dy / d), aim_dy.atan2(aim_dx))
        } else {
            ((self.facing_angle.cos(), self.facing_angle.sin()), self.facing_angle)
        };
        let aim_dist = aim_dist_sq.sqrt().max(0.01);

        // Knight Shield Block (Hold RMB) — raising guard opens the timed parry window.
        let was_blocking = self.is_blocking;
        if self.equipped_class == Some(ClassKind::Knight) && self.guard_break_timer <= 0.0 {
            self.is_blocking = input.mouse_right_held && !self.is_rolling && !self.is_attacking
                && self.attack_recovery <= 0.0;
        } else {
            self.is_blocking = false;
        }
        if self.is_blocking && !was_blocking {
            self.parry_window_timer = PARRY_WINDOW;
        }
        if self.is_blocking {
            self.attack_buffered = false;
            self.attack_buffer_timer = 0.0;
        }

        // Mage Nova Charging
        if self.is_charging_nova {
            self.nova_charge_timer -= dt;
            // Gather flame particles
            particles.spawn_spark(
                self.x + ((self.nova_charge_timer * 15.0).cos() * 18.0),
                self.y - 12.0 + ((self.nova_charge_timer * 15.0).sin() * 18.0),
                0.0,
                0.0,
            );
            if self.nova_charge_timer <= 0.0 {
                play(SoundCue::SpellCast);
                self.is_charging_nova = false;
                self.attack_recovery = 0.24;
                self.hit_enemies_this_attack.clear();
                self.secondary_cooldown = combat_data.mage.nova_cooldown;
                self.mana -= combat_data.mage.nova_mana_cost;
                self.screen_shake.add(0.65);
                // Cinder Nova radial AoE in HeightBand::All!
                hitboxes.push(Hitbox {
                    origin: (self.x, self.y - 12.0),
                    shape: HitboxShape::Circle { radius: combat_data.mage.nova_radius },
                    band: HeightBand::All,
                    damage: combat_data.mage.nova_damage,
                    knockback: combat_data.mage.nova_knockback,
                    knockback_dir: (0.0, 0.0),
                    is_player: true,
                    hit_stop: 4,
                    status: None,
                });
                floating_texts.push(FloatingText::new(
                    self.x,
                    self.y - 32.0,
                    "CINDER NOVA!",
                    Palette::MAGE_CYAN,
                    1.0,
                ));
                for _ in 0..16 {
                    let angle = rand::random::<f32>() * 2.0 * PI;
                    let spd = 30.0 + rand::random::<f32>() * 40.0;
                    particles.spawn_spark(self.x, self.y - 10.0, angle.cos() * spd, angle.sin() * spd);
                }
            }
        }

        // Process Secondary Skill (RMB)
        if input.mouse_right_just_pressed && !self.is_rolling && !self.is_attacking
            && self.attack_recovery <= 0.0 && self.secondary_cooldown <= 0.0 {
            match self.equipped_class {
                Some(ClassKind::Knight) => {
                    // Handled above via is_blocking hold
                }
                Some(ClassKind::Mage) => {
                    if self.mana >= combat_data.mage.nova_mana_cost && !self.is_charging_nova {
                        self.is_charging_nova = true;
                        self.nova_charge_timer = combat_data.mage.nova_charge_time;
                    }
                }
                Some(ClassKind::Assassin) => {
                    // Shadowstep blink
                    play(SoundCue::Dodge);
                    self.secondary_cooldown = combat_data.assassin.shadowstep_cooldown;
                    for _ in 0..6 {
                        particles.spawn_dust(self.x, self.y - 8.0);
                    }
                    let step_dist = combat_data.assassin.shadowstep_distance;
                    let target_x = self.x + aim_norm.0 * step_dist;
                    let target_y = self.y + aim_norm.1 * step_dist;
                    let test_col = Collider::new(target_x - 5.0, target_y - 3.0, 10.0, 6.0);
                    if !world.check_collision(&test_col) {
                        self.x = target_x;
                        self.y = target_y;
                    }
                    self.backstab_buff_timer = combat_data.assassin.backstab_window;
                    floating_texts.push(FloatingText::new(
                        self.x,
                        self.y - 28.0,
                        "SHADOWSTEP",
                        Palette::ASSASSIN_RED,
                        0.8,
                    ));
                    for _ in 0..8 {
                        particles.spawn_dust(self.x, self.y - 8.0);
                    }
                }
                Some(ClassKind::Hunter) => {
                    // Pistol-Sword Flintlock Shot (High band)
                    play(SoundCue::Flintlock);
                    self.secondary_cooldown = combat_data.hunter.flintlock_cooldown;
                    let shot_speed = combat_data.hunter.flintlock_speed;
                    projectiles.push(Projectile {
                        x: self.x + aim_norm.0 * 12.0,
                        y: self.y - 14.0 + aim_norm.1 * 4.0,
                        vx: aim_norm.0 * shot_speed,
                        vy: aim_norm.1 * shot_speed,
                        band: HeightBand::High,
                        damage: combat_data.hunter.flintlock_damage,
                        lifespan: (combat_data.hunter.flintlock_range - 12.0).max(0.0) / shot_speed,
                        max_lifespan: (combat_data.hunter.flintlock_range - 12.0).max(0.0) / shot_speed,
                        is_player: true,
                        status: None,
                        radius: 3.0,
                        color: Color::rgb(240, 240, 255),
                        emissive: true,
                        is_lobbed: false,
                        lob_timer: 0.0,
                        lob_duration: 0.0,
                        target_pos: (0.0, 0.0),
                    });
                    // Recoil
                    self.vx -= aim_norm.0 * combat_data.hunter.flintlock_recoil * 3.5;
                    self.vy -= aim_norm.1 * combat_data.hunter.flintlock_recoil * 3.5;
                    self.screen_shake.add(0.35);
                    self.attack_recovery = 0.24;
                    floating_texts.push(FloatingText::new(
                        self.x,
                        self.y - 28.0,
                        "FLINTLOCK [↑High]",
                        Palette::HUNTER_BRASS,
                        0.8,
                    ));
                }
                Some(ClassKind::Alchemist) => {
                    // Eye Rite slowing field
                    play(SoundCue::SpellCast);
                    self.secondary_cooldown = combat_data.alchemist.eye_cooldown;
                    let eye_x = self.x + aim_norm.0 * combat_data.alchemist.eye_distance;
                    let eye_y = self.y + aim_norm.1 * combat_data.alchemist.eye_distance;
                    puddles.push(HazardPuddle::new(
                        eye_x,
                        eye_y,
                        combat_data.alchemist.eye_radius,
                        1.0,
                        combat_data.alchemist.eye_slow_duration,
                        false,
                    ));
                    floating_texts.push(FloatingText::new(
                        eye_x,
                        eye_y - 16.0,
                        "EYE RITE (SLOW)",
                        Palette::ALCHEMIST_TEAL,
                        1.0,
                    ));
                }
                None | Some(ClassKind::Wanderer) => {}
            }
        }

        // Give a deliberate late combo input one slot. Early clicks and recovery clicks expire.
        if input.mouse_left_just_pressed && !self.is_charging_nova {
            if self.is_attacking {
                let progress = 1.0 - (self.attack_timer / self.attack_duration).clamp(0.0, 1.0);
                if (0.68..=0.94).contains(&progress) && !self.hit_enemies_this_attack.is_empty() {
                    self.attack_buffered = true;
                    self.attack_buffer_timer = INPUT_BUFFER_WINDOW;
                }
            } else if self.attack_recovery <= 0.0 && !self.is_rolling && !self.is_blocking {
                self.attack_buffered = true;
                self.attack_buffer_timer = INPUT_BUFFER_WINDOW;
            }
        }

        let min_attack_stamina = match self.equipped_class {
            Some(ClassKind::Mage) => 0.0,
            _ => 5.0,
        };
        if self.attack_buffered && !self.is_attacking && !self.is_rolling && !self.is_blocking
            && !self.is_charging_nova && self.attack_recovery <= 0.0
            && self.stamina >= min_attack_stamina
        {
            self.attack_buffered = false;
            self.attack_buffer_timer = 0.0;
            let attack_stamina_cost = match self.equipped_class {
                Some(ClassKind::Mage) => 0.0,
                Some(ClassKind::Alchemist) => 6.0,
                Some(ClassKind::Assassin) => 8.0,
                _ => 10.0,
            };
            self.spend_stamina(attack_stamina_cost);
            self.pending_counter_bonus = if self.guard_counter_timer > 0.0 {
                self.guard_counter_timer = 0.0;
                floating_texts.push(FloatingText::new(
                    self.x,
                    self.y - 24.0,
                    "COUNTER!",
                    Palette::TEXT_GOLD,
                    0.8,
                ));
                2
            } else {
                0
            };
            self.hit_enemies_this_attack.clear();
            self.attack_angle = aim_angle;
            self.melee_arc = None;

            match self.equipped_class {
                Some(ClassKind::Mage) => {
                    if self.mana >= combat_data.mage.bolt_mana_cost {
                        play(SoundCue::SpellCast);
                        self.mana -= combat_data.mage.bolt_mana_cost;
                        self.is_attacking = true;
                        self.attack_kind = PlayerAttackKind::Primary(0);
                        self.attack_timer = 0.36;
                        self.attack_duration = self.attack_timer;
                        self.attack_hitbox_spawned = true;

                        let bolt_speed = combat_data.mage.bolt_speed;
                        projectiles.push(Projectile {
                            x: self.x + aim_norm.0 * 12.0,
                            y: self.y - 12.0 + aim_norm.1 * 4.0,
                            vx: aim_norm.0 * bolt_speed,
                            vy: aim_norm.1 * bolt_speed,
                            band: HeightBand::All,
                            damage: combat_data.mage.bolt_damage,
                            lifespan: (combat_data.mage.bolt_range - 12.0).max(0.0) / bolt_speed,
                            max_lifespan: (combat_data.mage.bolt_range - 12.0).max(0.0) / bolt_speed,
                            is_player: true,
                            status: None,
                            radius: 3.5,
                            color: Color::rgb(100, 210, 255),
                            emissive: true,
                            is_lobbed: false,
                            lob_timer: 0.0,
                            lob_duration: 0.0,
                            target_pos: (0.0, 0.0),
                        });
                    }
                }
                Some(ClassKind::Alchemist) => {
                    // Lob acid vial
                    self.is_attacking = true;
                    self.attack_kind = PlayerAttackKind::Primary(0);
                    self.attack_timer = 0.38;
                    self.attack_duration = self.attack_timer;
                    self.attack_hitbox_spawned = true;

                    let lob_dist = aim_dist.min(combat_data.alchemist.vial_range);
                    play(SoundCue::WeaponSwing);
                    let lob_dur = (lob_dist / combat_data.alchemist.vial_arc_speed).max(0.25);
                    projectiles.push(Projectile {
                        x: self.x,
                        y: self.y - 12.0,
                        vx: aim_norm.0 * (lob_dist / lob_dur),
                        vy: aim_norm.1 * (lob_dist / lob_dur),
                        band: HeightBand::Mid,
                        damage: 1,
                        lifespan: lob_dur,
                        max_lifespan: lob_dur,
                        is_player: true,
                        status: Some(StatusEffectKind::Acid),
                        radius: 3.0,
                        color: Color::rgb(160, 230, 40),
                        emissive: true,
                        is_lobbed: true,
                        lob_timer: 0.0,
                        lob_duration: lob_dur,
                        target_pos: (self.x + aim_norm.0 * lob_dist, self.y + aim_norm.1 * lob_dist),
                    });
                }
                _ => {
                    // Combo melee attacks (Knight, Assassin, Hunter, Wanderer)
                    let step = self.combo_step;
                    self.melee_arc = Some(match self.equipped_class {
                        Some(ClassKind::Knight) => ([combat_data.knight.combo1_reach, combat_data.knight.combo2_reach, combat_data.knight.combo3_reach][step], 1.05),
                        Some(ClassKind::Assassin) => (combat_data.assassin.combo_reach, 0.84),
                        Some(ClassKind::Hunter) => (combat_data.hunter.blade_reach, 1.12),
                        _ => (18., 0.98),
                    });
                    self.is_attacking = true;
                    self.attack_kind = PlayerAttackKind::Primary(step);
                    self.attack_timer = match (self.equipped_class, step) {
                        (Some(ClassKind::Assassin), 2) => 0.30,
                        (Some(ClassKind::Assassin), _) => 0.24,
                        (_, 2) => 0.40,
                        _ => 0.32,
                    };
                    self.attack_duration = self.attack_timer;
                    self.attack_hitbox_spawned = false;
                    self.combo_step = (step + 1) % 3;
                    self.combo_window_timer = 1.05;
                }
            }
        }

        // Active Attack Update & Hitbox Generation
        if self.is_attacking {
            self.attack_timer -= dt;
            let progress = 1.0 - (self.attack_timer / self.attack_duration).clamp(0.0, 1.0);

            // Resolve a melee swing once, at contact, in its committed direction.
            if progress >= 0.43 && !self.attack_hitbox_spawned
                && let Some((radius, spread)) = self.melee_arc {
                self.attack_hitbox_spawned = true;
                play(SoundCue::WeaponSwing);
                let aim_angle = self.attack_angle;
                let aim_norm = (aim_angle.cos(), aim_angle.sin());
                let shape = HitboxShape::Arc { radius, angle: aim_angle, spread };
                match self.equipped_class {
                    Some(ClassKind::Knight) => {
                        let step = match self.attack_kind {
                            PlayerAttackKind::Primary(s) => s,
                            _ => 0,
                        };
                        let (dmg, band, k_back) = match step {
                            0 => (combat_data.knight.combo1_damage, HeightBand::Mid, 18.0),
                            1 => (combat_data.knight.combo2_damage, HeightBand::Mid, 22.0),
                            _ => (combat_data.knight.combo3_damage, HeightBand::All, combat_data.knight.combo3_knockback),
                        };
                        hitboxes.push(Hitbox {
                            origin: (self.x, self.y - 12.0),
                            shape,
                            band,
                            damage: dmg,
                            knockback: k_back,
                            knockback_dir: aim_norm,
                            is_player: true,
                            hit_stop: 3,
                            status: None,
                        });
                        self.screen_shake.add(0.12);
                    }
                    Some(ClassKind::Assassin) => {
                        let step = match self.attack_kind {
                            PlayerAttackKind::Primary(s) => s,
                            _ => 0,
                        };
                        let crit_mult = if self.backstab_buff_timer > 0.0 {
                            combat_data.assassin.backstab_multiplier
                        } else {
                            1.0
                        };
                        let base_dmg = match step {
                            0 => combat_data.assassin.combo1_damage,
                            1 => combat_data.assassin.combo2_damage,
                            _ => combat_data.assassin.combo3_damage,
                        };
                        let final_dmg = ((base_dmg as f32) * crit_mult).round() as i32;
                        hitboxes.push(Hitbox {
                            origin: (self.x, self.y - 12.0),
                            shape,
                            band: HeightBand::Mid,
                            damage: final_dmg,
                            knockback: 16.0,
                            knockback_dir: aim_norm,
                            is_player: true,
                            hit_stop: 2,
                            status: None,
                        });
                        if crit_mult > 1.0 {
                            floating_texts.push(FloatingText::new(
                                self.x,
                                self.y - 28.0,
                                "BACKSTAB CRIT!",
                                Palette::ASSASSIN_RED,
                                0.9,
                            ));
                            self.screen_shake.add(0.35);
                        }
                    }
                    Some(ClassKind::Hunter) => {
                        hitboxes.push(Hitbox {
                            origin: (self.x, self.y - 12.0),
                            shape,
                            band: HeightBand::Mid,
                            damage: combat_data.hunter.blade_damage,
                            knockback: 18.0,
                            knockback_dir: aim_norm,
                            is_player: true,
                            hit_stop: 2,
                            status: None,
                        });
                    }
                    _ => {
                        // Wanderer basic cane
                        hitboxes.push(Hitbox {
                            origin: (self.x, self.y - 12.0),
                            shape,
                            band: HeightBand::Mid,
                            damage: 2,
                            knockback: 16.0,
                            knockback_dir: aim_norm,
                            is_player: true,
                            hit_stop: 2,
                            status: None,
                        });
                    }
                }
                if let Some(hb) = hitboxes.last_mut() {
                    hb.damage = self.melee_damage(hb.damage).saturating_add(self.pending_counter_bonus);
                }
                self.pending_counter_bonus = 0;
            }

            if self.attack_timer <= 0.0 {
                self.is_attacking = false;
                let step = match self.attack_kind {
                    PlayerAttackKind::Primary(step) => step,
                    PlayerAttackKind::Secondary => 0,
                };
                self.attack_recovery = match (self.equipped_class, step) {
                    (Some(ClassKind::Alchemist), _) => (combat_data.alchemist.vial_cooldown - self.attack_duration).max(0.20),
                    (Some(ClassKind::Mage), _) => 0.24,
                    (Some(ClassKind::Assassin), 2) => 0.32,
                    (Some(ClassKind::Assassin), _) => 0.14,
                    (_, 2) => 0.42,
                    _ => 0.19,
                };
            }
        }

        // Trigger Dodge Roll (Space only)
        let wants_roll = (input.action_pressed(super::settings::Action::Roll) || self.roll_buffered)
            && self.roll_cooldown <= 0.0
            && !self.is_attacking
            && self.stamina >= 10.0;

        if wants_roll {
            play(SoundCue::Dodge);
            self.spend_stamina(20.0);
            self.roll_buffered = false;
            self.roll_buffer_timer = 0.0;
            self.attack_buffered = false;
            self.attack_buffer_timer = 0.0;
            self.combo_step = 0;
            self.is_rolling = true;
            self.roll_timer = ROLL_DURATION;
            self.roll_cooldown = ROLL_COOLDOWN;

            let (raw_dx, raw_dy) = input.movement_vector();
            let (move_dx, move_dy) = match view_control {
                Some((yaw, _)) => camera_relative_move(raw_dx, raw_dy, yaw),
                None => (raw_dx, raw_dy),
            };
            let move_len = move_dx.hypot(move_dy);

            if move_len > 0.001 {
                self.roll_dir = (move_dx / move_len, move_dy / move_len);
            } else {
                self.roll_dir = (self.facing_angle.cos(), self.facing_angle.sin());
            }

            let (r_dir, r_flip) = update_direction_hysteresis(
                self.roll_dir.0,
                self.roll_dir.1,
                &mut self.facing_angle,
            );
            self.dir4 = r_dir;
            self.flip_x = r_flip;

            self.roll_ghosts.push((self.x, self.y, 1.0, self.dir4, self.flip_x));
            particles.spawn_dust(self.x, self.y);
        }

        // Active Dodge Roll Execution
        if self.is_rolling {
            self.roll_timer -= dt;
            if self.roll_timer <= 0.0 {
                self.is_rolling = false;
                self.roll_timer = 0.0;
            } else {
                let v0 = (2.0 * ROLL_DISTANCE) / ROLL_DURATION;
                let current_roll_speed = v0 * (self.roll_timer / ROLL_DURATION);

                let move_x = self.roll_dir.0 * current_roll_speed * dt;
                let move_y = self.roll_dir.1 * current_roll_speed * dt;

                let test_x_col = Collider::new(self.x + move_x - 5.0, self.y - 3.0, 10.0, 6.0);
                if !world.check_collision(&test_x_col) {
                    self.x += move_x;
                }
                let test_y_col = Collider::new(self.x - 5.0, self.y + move_y - 3.0, 10.0, 6.0);
                if !world.check_collision(&test_y_col) {
                    self.y += move_y;
                }

                let roll_progress = (1.0 - (self.roll_timer / ROLL_DURATION)).clamp(0.0, 0.99);
                self.anim_frame = (roll_progress * 7.0) as usize;

                self.dust_timer += dt;
                if self.dust_timer > 0.05 {
                    self.dust_timer = 0.0;
                    self.roll_ghosts.push((self.x, self.y, 0.75, self.dir4, self.flip_x));
                    particles.spawn_dust(self.x, self.y);
                }
                return;
            }
        }

        // Movement with smooth acceleration & deceleration (camera-relative in 3D view)
        let (raw_dx, raw_dy) = input.movement_vector();
        let (key_dx, key_dy) = match view_control {
            Some((yaw, false)) => {
                // When keyboard-turning in 3D, W/S move forward/back along player's facing direction
                // while A/D gently turn and arc slightly so turning feels natural.
                let forward = (self.facing_angle.cos(), self.facing_angle.sin());
                let right = (yaw.cos(), yaw.sin());
                let strafe = raw_dx * 0.35;
                let fwd = -raw_dy;
                let vx = forward.0 * fwd + right.0 * strafe;
                let vy = forward.1 * fwd + right.1 * strafe;
                let len = vx.hypot(vy);
                if len > 1.0 { (vx / len, vy / len) } else { (vx, vy) }
            }
            Some((yaw, true)) => camera_relative_move(raw_dx, raw_dy, yaw),
            None => (raw_dx, raw_dy),
        };
        // Toggle Walk / Run pace mode cleanly with [R]
        if input.action_pressed(super::settings::Action::TogglePace) {
            let mode = self.toggle_move_mode();
            floating_texts.push(FloatingText::new(
                self.x,
                self.y - 30.0,
                if mode == MoveMode::Run { "PACE: RUN" } else { "PACE: WALK" },
                if mode == MoveMode::Run { Palette::TEXT_GOLD } else { Palette::TEXT_MUTED },
                0.85,
            ));
        }

        let shift_held = input.action_held(super::settings::Action::Sprint);
        self.is_running = match self.move_mode {
            MoveMode::Walk => shift_held,
            MoveMode::Run => !shift_held,
        };

        let mut max_speed = if self.is_running {
            PLAYER_RUN_SPEED
        } else {
            PLAYER_WALK_SPEED
        };

        if self.is_blocking {
            max_speed *= combat_data.knight.shield_move_speed_mult;
        } else if self.is_attacking || self.is_charging_nova {
            max_speed *= 0.58;
        }

        let target_vx = key_dx * max_speed;
        let target_vy = key_dy * max_speed;

        let accel_rate = max_speed / 0.08;
        let decel_rate = max_speed / 0.05;

        let rate_x = if target_vx.abs() > self.vx.abs() { accel_rate } else { decel_rate };
        let rate_y = if target_vy.abs() > self.vy.abs() { accel_rate } else { decel_rate };

        self.vx = approach(self.vx, target_vx, rate_x * dt);
        self.vy = approach(self.vy, target_vy, rate_y * dt);

        let current_speed = (self.vx * self.vx + self.vy * self.vy).sqrt();
        self.is_moving = current_speed > 1.0;

        if self.is_moving {
            let move_x = self.vx * dt;
            let move_y = self.vy * dt;

            let test_x_col = Collider::new(self.x + move_x - 6.0, self.y - 4.0, 12.0, 8.0);
            if !world.check_collision(&test_x_col) {
                self.x += move_x;
            } else {
                self.vx = 0.0;
            }

            let test_y_col = Collider::new(self.x - 6.0, self.y + move_y - 4.0, 12.0, 8.0);
            if !world.check_collision(&test_y_col) {
                self.y += move_y;
            } else {
                self.vy = 0.0;
            }

            let base_fps = if self.is_running { 13.0 } else { 8.0 };
            let speed_ref = if self.is_running { PLAYER_RUN_SPEED } else { PLAYER_WALK_SPEED };
            let anim_speed_factor = (current_speed / speed_ref).clamp(0.55, 1.5);
            let previous_frame = self.anim_frame;
            self.anim_timer += dt * base_fps * anim_speed_factor;
            self.anim_frame = (self.anim_timer as usize) % 6;
            if self.anim_frame != previous_frame && self.anim_frame.is_multiple_of(3) {
                play(SoundCue::Footstep);
            }

            self.dust_timer += dt;
            let dust_interval = if self.is_running { 0.11 } else { 0.24 };
            if self.dust_timer > dust_interval {
                self.dust_timer = 0.0;
                particles.spawn_dust(self.x + if self.flip_x { 2.0 } else { -2.0 }, self.y);
            }
        } else {
            self.anim_timer += dt * 2.5;
            self.anim_frame = (self.anim_timer as usize) % 4;
            self.dust_timer = 0.0;
        }
    }
}

pub(crate) fn wrap_angle(mut angle: f32) -> f32 {
    while angle < -PI {
        angle += std::f32::consts::TAU;
    }
    while angle > PI {
        angle -= std::f32::consts::TAU;
    }
    angle
}

pub(crate) fn camera_relative_move(raw_dx: f32, raw_dy: f32, yaw: f32) -> (f32, f32) {
    let forward = (yaw.sin(), -yaw.cos());
    let right = (yaw.cos(), yaw.sin());
    let fwd = -raw_dy;
    let mx = forward.0 * fwd + right.0 * raw_dx;
    let my = forward.1 * fwd + right.1 * raw_dx;
    let len = mx.hypot(my);
    if len > 1.0 { (mx / len, my / len) } else { (mx, my) }
}

fn direction_from_angle(angle: f32) -> (Direction4, bool) {
    let mut deg = angle.to_degrees();
    if deg < 0.0 {
        deg += 360.0;
    }
    match deg {
        d if (22.5..67.5).contains(&d) => (Direction4::SouthEast, false),
        d if (67.5..112.5).contains(&d) => (Direction4::South, false),
        d if (112.5..157.5).contains(&d) => (Direction4::SouthEast, true),
        d if (157.5..247.5).contains(&d) => (Direction4::East, true),
        d if (247.5..292.5).contains(&d) => (Direction4::North, false),
        _ => (Direction4::East, false),
    }
}

#[inline]
fn approach(current: f32, target: f32, max_step: f32) -> f32 {
    let diff = target - current;
    if diff.abs() <= max_step {
        target
    } else {
        current + diff.signum() * max_step
    }
}

fn update_direction_hysteresis(
    aim_dx: f32,
    aim_dy: f32,
    current_angle: &mut f32,
) -> (Direction4, bool) {
    if aim_dx.abs() < 0.001 && aim_dy.abs() < 0.001 {
        return (Direction4::South, false);
    }

    let target_angle = aim_dy.atan2(aim_dx);
    let mut diff = target_angle - *current_angle;
    while diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    while diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }

    if diff.abs() > 0.1745 {
        *current_angle = target_angle;
    }

    let mut deg = current_angle.to_degrees();
    if deg < 0.0 {
        deg += 360.0;
    }

    match deg {
        d if (22.5..67.5).contains(&d) => (Direction4::SouthEast, false),
        d if (67.5..112.5).contains(&d) => (Direction4::South, false),
        d if (112.5..157.5).contains(&d) => (Direction4::SouthEast, true),
        d if (157.5..247.5).contains(&d) => (Direction4::East, true),
        d if (247.5..292.5).contains(&d) => (Direction4::North, false),
        _ => (Direction4::East, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::SpriteBank;
    use crate::engine::Framebuffer;

    #[test]
    fn test_player_invulnerability_and_iframes() {
        let mut player = Player::new(100.0, 100.0);
        assert!(!player.is_invulnerable());

        // 1. Post-damage i-frames
        player.i_frames_timer = 0.5;
        assert!(player.is_invulnerable());
        player.i_frames_timer = 0.0;
        assert!(!player.is_invulnerable());

        // 2. Roll i-frames (frames 2..14 out of 23 frames, roll duration 0.38s)
        player.is_rolling = true;
        // Frame 0: elapsed 0.0 -> roll_timer = 0.38
        player.roll_timer = ROLL_DURATION;
        assert!(!player.is_invulnerable());

        // Frame 5: elapsed (5/23)*0.38 = 0.0826 -> roll_timer = 0.38 - 0.0826 = 0.2974
        player.roll_timer = ROLL_DURATION - (5.0 / 23.0) * ROLL_DURATION;
        assert!(player.is_invulnerable());

        // Frame 18: elapsed (18/23)*0.38 -> outside frames 2..14
        player.roll_timer = ROLL_DURATION - (18.0 / 23.0) * ROLL_DURATION;
        assert!(!player.is_invulnerable());
    }

    #[test]
    fn repeated_clicks_cannot_skip_recovery_or_duplicate_a_swing() {
        let area = crate::game::world::ForestAreaConfig::fallback_default();
        let world = World::build_forest_part(&area.parts[0]);
        let data = CombatData::default();
        let mut player = Player::with_stats(220., 240., &data);
        player.set_class(Some(ClassKind::Knight));
        let mut shots = Vec::new();
        let mut puddles = Vec::new();
        let mut hits = Vec::new();
        let mut text = Vec::new();
        let mut particles = ParticleSystem::new(16);
        let mut forge = crate::game::inventory::ForgeState::default();
        let mut input = InputState::new();
        input.mouse_ever_detected = true;
        input.mouse_left_just_pressed = true;
        let mut impact_frames = Vec::new();
        for frame in 0..130 {
            let target = if frame == 0 { (255., 240.) } else { (190., 240.) };
            player.update_with_gear(1. / 60., &input, target, &world, &mut shots, &mut puddles,
                &mut hits, &mut text, &mut particles, &data, &mut forge);
            if let Some(hit) = hits.pop() {
                assert!(hits.is_empty());
                if impact_frames.is_empty() {
                    let HitboxShape::Arc { radius, angle, .. } = hit.shape else { panic!("Expected a sword arc") };
                    assert_eq!(radius, data.knight.combo1_reach);
                    assert!(angle.abs() < 0.001);
                }
                impact_frames.push(frame);
            }
        }
        assert!(impact_frames.len() >= 3);
        assert!(impact_frames.windows(2).all(|frames| frames[1] - frames[0] >= 29));
        assert_eq!(usize::from(forge.wear), impact_frames.len());
    }

    #[test]
    fn corruption_damage_carries_small_bonuses_only_on_landed_hits() {
        let mut player = Player::new(0.0, 0.0);
        let mut corruption = player.corruption();
        corruption.gain(25.0);
        player.set_corruption(corruption);
        let mut dealt = 0;
        for _ in 0..100 {
            assert!(!player.deal_corrupted_damage(1, |_| false));
            assert!(player.deal_corrupted_damage(1, |damage| {
                dealt += damage;
                true
            }));
        }
        assert_eq!(dealt, 112);
    }

    #[test]
    fn test_knight_frontal_block_damage_reduction() {
        let mut player = Player::new(100.0, 100.0);
        player.set_class(Some(ClassKind::Knight));
        player.facing_angle = 0.0; // Facing East (+X)
        player.is_blocking = true;

        let mut floating_texts = Vec::new();
        let mut particles = ParticleSystem::new(16);

        // Attack from East (front): origin is at (130, 100)
        let died = player.take_damage(
            5,
            (130.0, 100.0),
            HeightBand::Mid,
            None,
            &mut floating_texts,
            &mut particles,
        );
        assert!(!died);
        // 5 damage with 80% reduction -> (5 * 0.20) = 1 damage taken
        assert_eq!(player.hp, 9);
        assert!(player.block_feedback_timer > 0.0);
        assert_eq!(floating_texts.len(), 1);
        assert_eq!(floating_texts[0].text, "-1");

        player.i_frames_timer = 0.0;
        player.hit_stop = 0;
        floating_texts.clear();
        assert!(!player.take_damage(
            1,
            (130.0, 100.0),
            HeightBand::Mid,
            None,
            &mut floating_texts,
            &mut particles,
        ));
        assert_eq!(player.hp, 9);
        assert_eq!(player.hit_stop, 0);
        assert!(player.block_feedback_timer > 0.0);
        assert!(floating_texts.is_empty());
    }

    #[test]
    fn test_player_death_and_respawn_loop() {
        let mut player = Player::new(100.0, 100.0);
        player.souls = 100;
        let mut floating_texts = Vec::new();
        let mut particles = ParticleSystem::new(16);

        let died = player.take_damage(
            15,
            (110.0, 100.0),
            HeightBand::Mid,
            None,
            &mut floating_texts,
            &mut particles,
        );
        assert!(died);
        assert!(player.is_dead);
        assert_eq!(player.hp, 0);

        // Respawn at bonfire
        player.respawn_at(140.0, 95.0);
        assert!(!player.is_dead);
        assert_eq!(player.hp, player.max_hp);
        assert_eq!(player.mana, player.max_mana);
        assert_eq!(player.x, 140.0);
        assert_eq!(player.y, 111.0);
    }

    #[test]
    fn test_blocking_and_attack_visual_rendering() {
        let bank = SpriteBank::build();
        let mut fb = Framebuffer::new(80, 60);

        let mut player = Player::new(40.0, 30.0);
        player.set_class(Some(ClassKind::Knight));

        // 1. Test shield block stance rendering
        player.is_blocking = true;
        player.draw(&mut fb, &bank, 0, 0);

        // 2. Test attack slash crescent trail rendering
        player.is_blocking = false;
        player.is_attacking = true;
        player.attack_timer = player.attack_duration * 0.5; // mid-swing
        player.draw(&mut fb, &bank, 0, 0);

        // 3. Test walk, run, and roll cycle rendering
        player.is_attacking = false;
        player.is_moving = true;
        player.is_running = false;
        for f in 0..6 {
            player.anim_frame = f;
            player.draw(&mut fb, &bank, 0, 0);
        }
        player.is_running = true;
        for f in 0..6 {
            player.anim_frame = f;
            player.draw(&mut fb, &bank, 0, 0);
        }
        player.is_rolling = true;
        for f in 0..7 {
            player.anim_frame = f;
            player.draw(&mut fb, &bank, 0, 0);
        }
    }

    #[test]
    fn walk_and_run_toggle_changes_pace_and_shift_swaps_temporarily() {
        let area = crate::game::world::ForestAreaConfig::fallback_default();
        let world = World::build_forest_part(&area.parts[0]);
        let data = CombatData::default();
        let mut walk_p = Player::with_stats(220., 240., &data);
        let mut run_p = Player::with_stats(220., 240., &data);
        let mut shots = Vec::new();
        let mut puddles = Vec::new();
        let mut hits = Vec::new();
        let mut text = Vec::new();
        let mut particles = ParticleSystem::new(16);

        let mut toggle = InputState::new();
        toggle.press_key_for_test(VirtualKey::R);
        run_p.update(1. / 60., &toggle, (220., 240.), &world, &mut shots, &mut puddles, &mut hits, &mut text, &mut particles, &data);
        assert_eq!(run_p.move_mode, MoveMode::Run);
        assert_eq!(walk_p.move_mode, MoveMode::Walk);

        let mut hold_d = InputState::new();
        hold_d.press_key_for_test(VirtualKey::D);
        for _ in 0..20 {
            walk_p.update(1. / 60., &hold_d, (220., 240.), &world, &mut shots, &mut puddles, &mut hits, &mut text, &mut particles, &data);
            run_p.update(1. / 60., &hold_d, (220., 240.), &world, &mut shots, &mut puddles, &mut hits, &mut text, &mut particles, &data);
        }
        assert!(run_p.is_running);
        assert!(!walk_p.is_running);
        assert!(run_p.x > walk_p.x + 6.0, "run mode must move faster than walk mode");

        // Holding Shift in Run mode temporarily drops to Walk pace.
        let mut hold_d_shift = InputState::new();
        hold_d_shift.press_key_for_test(VirtualKey::D);
        hold_d_shift.press_key_for_test(VirtualKey::Shift);
        run_p.update(1. / 60., &hold_d_shift, (220., 240.), &world, &mut shots, &mut puddles, &mut hits, &mut text, &mut particles, &data);
        assert!(!run_p.is_running);
    }

    #[test]
    fn dodge_roll_uses_wasd_instead_of_mouse_cursor() {
        let area = crate::game::world::ForestAreaConfig::fallback_default();
        let world = World::build_forest_part(&area.parts[0]);
        let data = CombatData::default();
        let mut shots = Vec::new();
        let mut puddles = Vec::new();
        let mut hits = Vec::new();
        let mut text = Vec::new();
        let mut particles = ParticleSystem::new(16);

        // 2D mode: cursor sits far to the right, but player holds A + Space.
        let mut player = Player::with_stats(220., 240., &data);
        let mut input = InputState::new();
        input.mouse_ever_detected = true;
        input.press_key_for_test(VirtualKey::A);
        input.press_key_for_test(VirtualKey::Space);
        player.update(
            1. / 60.,
            &input,
            (400., 240.),
            &world,
            &mut shots,
            &mut puddles,
            &mut hits,
            &mut text,
            &mut particles,
            &data,
        );
        assert!(player.is_rolling);
        assert!(
            player.roll_dir.0 < -0.95 && player.roll_dir.1.abs() < 0.05,
            "roll must follow held A instead of mouse cursor, got {:?}",
            player.roll_dir
        );

        // 3D view mode facing East (yaw = +PI/2): holding W + Space rolls East, ignoring mouse south.
        let mut view_player = Player::with_stats(220., 240., &data);
        let mut view_input = InputState::new();
        view_input.mouse_ever_detected = true;
        view_input.press_key_for_test(VirtualKey::W);
        view_input.press_key_for_test(VirtualKey::Space);
        let mut forge = crate::game::inventory::ForgeState::default();
        view_player.update_with_gear_in_view(
            1. / 60.,
            &view_input,
            (220., 400.),
            Some((std::f32::consts::FRAC_PI_2, true)),
            &world,
            &mut shots,
            &mut puddles,
            &mut hits,
            &mut text,
            &mut particles,
            &data,
            &mut forge,
        );
        assert!(view_player.is_rolling);
        assert!(
            view_player.roll_dir.0 > 0.95 && view_player.roll_dir.1.abs() < 0.05,
            "3D roll must follow camera-relative W instead of mouse cursor, got {:?}",
            view_player.roll_dir
        );
    }

    #[test]
    fn timed_parry_deflects_and_sustained_block_breaks_posture() {
        let data = CombatData::default();
        let mut p = Player::with_stats(100.0, 100.0, &data);
        p.set_class(Some(ClassKind::Knight));
        p.facing_angle = 0.0; // East
        p.is_blocking = true;
        p.parry_window_timer = PARRY_WINDOW;
        let mut text = Vec::new();
        let mut particles = ParticleSystem::new(16);

        // Inside parry window: zero HP damage, zero posture damage, grants counter window.
        p.take_damage(5, (140.0, 100.0), HeightBand::Mid, None, &mut text, &mut particles);
        assert_eq!(p.hp, p.max_hp);
        assert_eq!(p.posture, 0.0);
        assert!(p.guard_counter_timer > 0.0);

        // Sustained blocking past parry window reduces damage by 80% and builds posture until break.
        p.parry_window_timer = 0.0;
        p.posture = 90.0;
        p.block_feedback_timer = 0.0;
        p.take_damage(5, (140.0, 100.0), HeightBand::Mid, None, &mut text, &mut particles);
        assert_eq!(p.hp, p.max_hp - 1);
        assert!(!p.is_blocking, "guard break must lower shield");
        assert!(p.guard_break_timer > 0.0);
    }

    #[test]
    fn stamina_spends_regens_and_mage_casts_cost_zero_stamina() {
        let data = CombatData::default();
        let world = World::build(240, 160);
        let (mut shots, mut puddles, mut hits, mut text) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut particles = ParticleSystem::new(16);

        let mut mage = Player::with_stats(120.0, 80.0, &data);
        mage.set_class(Some(ClassKind::Mage));
        let mut click = InputState::new();
        click.mouse_left_just_pressed = true;
        mage.update(1.0 / 60.0, &click, (180.0, 80.0), &world, &mut shots, &mut puddles, &mut hits, &mut text, &mut particles, &data);
        assert_eq!(mage.stamina, mage.max_stamina, "Mage casting must cost zero stamina");

        let mut knight = Player::with_stats(120.0, 80.0, &data);
        knight.set_class(Some(ClassKind::Knight));
        let mut roll = InputState::new();
        roll.press_key_for_test(VirtualKey::Space);
        knight.update(1.0 / 60.0, &roll, (180.0, 80.0), &world, &mut shots, &mut puddles, &mut hits, &mut text, &mut particles, &data);
        assert!((knight.stamina - 80.0).abs() < 0.01, "roll must spend 20 stamina");

        let idle = InputState::new();
        for _ in 0..90 {
            knight.update(1.0 / 60.0, &idle, (180.0, 80.0), &world, &mut shots, &mut puddles, &mut hits, &mut text, &mut particles, &data);
        }
        assert!(knight.stamina > 99.0, "stamina must recover cleanly after regen delay");
    }
}
