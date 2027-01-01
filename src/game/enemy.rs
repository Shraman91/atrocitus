use crate::assets::enemy_sprites;
use crate::assets::palette::Palette;
use crate::engine::audio::{SoundCue, play};
use crate::assets::sprites::SpriteBank;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::lighting::ShadowCaster;
use crate::game::combat::{CombatData, HazardPuddle, HeightBand, Hurtbox, Projectile, StatusEffectKind, FloatingText};
use crate::game::particles::ParticleSystem;
use crate::game::world::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnemyKind {
    Sludge,
    Skeleton,
    Fly,
    Worm,
}

impl EnemyKind {
    pub fn display_name(&self) -> &'static str {
        match self {
            EnemyKind::Sludge => "Acid Sludge",
            EnemyKind::Skeleton => "Bogged Archer",
            EnemyKind::Fly => "Carrion Fly",
            EnemyKind::Worm => "Corpse Worm",
        }
    }

    pub fn default_band(&self) -> HeightBand {
        match self {
            EnemyKind::Sludge => HeightBand::Low,
            EnemyKind::Skeleton => HeightBand::Mid,
            EnemyKind::Fly => HeightBand::High,
            EnemyKind::Worm => HeightBand::Low,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnemyState {
    Idle { timer: f32 },
    Chase,
    AttackWindup { timer: f32, max_timer: f32 },
    Attacking { timer: f32 },
    Recovery { timer: f32 },
    Flinch { timer: f32 },
    Dead,
}

pub struct Enemy {
    pub id: usize,
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub home_x: f32,
    pub home_y: f32,
    pub z: f32, // Height for aerial/flying enemies
    pub vx: f32,
    pub vy: f32,
    pub flip_x: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub posture: f32,
    pub max_posture: f32,
    posture_decay_delay: f32,
    pub souls: u32,
    pub state: EnemyState,
    pub band: HeightBand,
    pub hit_stop: u32,
    pub flinch_timer: f32,
    pub poison_timer: f32,
    pub poison_tick_timer: f32,
    pub slow_timer: f32,
    pub anim_timer: f32,
    pub anim_frame: usize,
    pub attack_cooldown: f32,
    pub is_corpse_consumed: bool,
    pub death_timer: f32,
    pub contact_damage: i32,
    pub move_speed: f32,
    pub last_seen_pos: Option<(f32, f32)>,
    pub search_timer: f32,
    aim_lock: Option<(f32, f32)>,
}

/// Checks whether a straight segment between `from` and `to` stays clear of solid colliders.
pub fn world_line_of_sight(world: &World, from: (f32, f32), to: (f32, f32)) -> bool {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let dist = dx.hypot(dy);
    if dist < 4.0 {
        return true;
    }
    let steps = (dist / 8.0).ceil() as usize;
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let x = from.0 + dx * t;
        let y = from.1 + dy * t;
        let probe = crate::game::world::Collider::new(x - 1.5, y - 1.5, 3.0, 3.0);
        if world.check_collision(&probe) {
            return false;
        }
    }
    true
}

// The ranged release pose occupies the opening portion of the existing recovery.
const SLUDGE_RECOVERY_SECS: f32 = 0.4;
const ARCHER_RECOVERY_SECS: f32 = 0.35;
const RELEASE_POSE_SECS: f32 = 0.12;

enum EnemySprite<'a> {
    Raster(&'a crate::assets::sprites::Sprite, i32, i32, u8),
    Grid(&'static enemy_sprites::CharSprite, usize),
}

impl Enemy {
    pub fn new(id: usize, kind: EnemyKind, x: f32, y: f32, combat_data: &CombatData) -> Self {
        let (hp, souls, speed, contact_dmg) = match kind {
            EnemyKind::Sludge => (
                combat_data.enemies.sludge.max_hp,
                combat_data.enemies.sludge.souls,
                combat_data.enemies.sludge.move_speed,
                combat_data.enemies.sludge.contact_damage,
            ),
            EnemyKind::Skeleton => (
                combat_data.enemies.skeleton.max_hp,
                combat_data.enemies.skeleton.souls,
                combat_data.enemies.skeleton.move_speed,
                combat_data.enemies.skeleton.contact_damage,
            ),
            EnemyKind::Fly => (
                combat_data.enemies.fly.max_hp,
                combat_data.enemies.fly.souls,
                combat_data.enemies.fly.move_speed,
                combat_data.enemies.fly.contact_damage,
            ),
            EnemyKind::Worm => (
                combat_data.enemies.worm.max_hp,
                combat_data.enemies.worm.souls,
                combat_data.enemies.worm.move_speed,
                combat_data.enemies.worm.contact_damage,
            ),
        };

        let initial_z = if kind == EnemyKind::Fly {
            combat_data.enemies.fly.hover_height
        } else {
            0.0
        };

        let max_posture = match kind {
            EnemyKind::Worm => 20.0,
            EnemyKind::Fly => 25.0,
            EnemyKind::Skeleton => 35.0,
            EnemyKind::Sludge => 40.0,
        };

        Self {
            id,
            kind,
            x,
            y,
            home_x: x,
            home_y: y,
            z: initial_z,
            vx: 0.0,
            vy: 0.0,
            flip_x: false,
            hp,
            max_hp: hp,
            posture: 0.0,
            max_posture,
            posture_decay_delay: 0.0,
            souls,
            state: EnemyState::Idle { timer: 0.8 + ((id % 4) as f32) * 0.4 },
            band: kind.default_band(),
            hit_stop: 0,
            flinch_timer: 0.0,
            poison_timer: 0.0,
            poison_tick_timer: 0.0,
            slow_timer: 0.0,
            anim_timer: (id as f32) * 0.7, // Desync animation loops
            anim_frame: 0,
            attack_cooldown: 0.8 + ((id % 5) as f32) * 0.3,
            is_corpse_consumed: false,
            death_timer: 0.0,
            contact_damage: contact_dmg,
            move_speed: speed,
            last_seen_pos: None,
            search_timer: 0.0,
            aim_lock: None,
        }
    }

    pub fn get_hurtbox(&self) -> Hurtbox {
        let (radius, y_offset) = match self.kind {
            EnemyKind::Sludge => (14.0, 8.0),
            EnemyKind::Skeleton => (12.0, 14.0),
            EnemyKind::Fly => (10.0, 6.0),
            EnemyKind::Worm => (10.0, 4.0),
        };
        Hurtbox {
            center: (self.x, self.y - y_offset - self.z),
            radius,
            band: self.band,
            is_player: false,
        }
    }

    pub fn get_shadow_caster(&self) -> ShadowCaster {
        ShadowCaster {
            x: self.x,
            y: self.y,
            width: 12.0,
            height: 14.0,
        }
    }

    pub fn take_damage(
        &mut self,
        damage: i32,
        knockback: (f32, f32),
        hit_stop: u32,
        status: Option<StatusEffectKind>,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
    ) {
        if self.state == EnemyState::Dead {
            return;
        }

        if damage > 0 {
            play(SoundCue::EnemyHit);
        }
        self.hp = (self.hp - damage).max(0);
        self.hit_stop = hit_stop;
        self.flinch_timer = 0.22;
        self.state = EnemyState::Flinch { timer: 0.22 };

        // Apply knockback
        self.vx = knockback.0;
        self.vy = knockback.1;

        // Floating damage number
        let text_col = if damage >= 5 {
            Color::rgb(255, 70, 70) // Critical / Heavy
        } else {
            Palette::TEXT_NORMAL
        };
        floating_texts.push(FloatingText::new(
            self.x,
            self.y - self.z - 16.0,
            format!("-{}", damage),
            text_col,
            0.8,
        ));

        let tone = if damage >= 5 {
            super::particles::CombatTone::Critical
        } else {
            super::particles::CombatTone::Steel
        };
        particles.combat.burst((self.x, self.y), self.z + 8.0, Some(knockback.1.atan2(knockback.0)), tone, 8);

        // Apply status effect
        if let Some(effect) = status {
            match effect {
                StatusEffectKind::Poison => {
                    self.poison_timer = 6.0;
                    floating_texts.push(FloatingText::new(
                        self.x,
                        self.y - self.z - 22.0,
                        "POISON",
                        Color::rgb(100, 230, 80),
                        0.9,
                    ));
                }
                StatusEffectKind::Acid => {
                    self.hp = (self.hp - 1).max(0);
                    floating_texts.push(FloatingText::new(
                        self.x,
                        self.y - self.z - 22.0,
                        "ACID",
                        Color::rgb(220, 160, 40),
                        0.9,
                    ));
                }
                StatusEffectKind::Slow => {
                    self.slow_timer = 4.0;
                    floating_texts.push(FloatingText::new(
                        self.x,
                        self.y - self.z - 22.0,
                        "SLOW",
                        Color::rgb(80, 180, 255),
                        0.9,
                    ));
                }
            }
        }

        if self.hp <= 0 {
            self.state = EnemyState::Dead;
            self.z = 0.0;
            self.band = HeightBand::Low;
            floating_texts.push(FloatingText::new(
                self.x,
                self.y - 12.0,
                format!("+{} SOULS", self.souls),
                Palette::BONFIRE_ORANGE,
                1.4,
            ));
            for _ in 0..8 {
                particles.spawn_spark(self.x, self.y - 6.0, 0.0, -12.0);
            }
        }
    }

    pub fn apply_slow(&mut self, duration: f32) {
        self.slow_timer = duration;
    }

    /// Accumulates posture damage; breaks enemy stance into an extended stagger window at `max_posture`.
    pub fn apply_posture_damage(
        &mut self,
        amount: f32,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
    ) -> bool {
        if self.state == EnemyState::Dead || amount <= 0.0 {
            return false;
        }
        self.posture += amount;
        self.posture_decay_delay = 1.6;
        if self.posture >= self.max_posture {
            self.posture = 0.0;
            self.flinch_timer = 0.95;
            self.state = EnemyState::Flinch { timer: 0.95 };
            self.hit_stop = self.hit_stop.max(3);
            floating_texts.push(FloatingText::new(
                self.x,
                self.y - self.z - 26.0,
                "STAGGER!",
                Palette::TEXT_GOLD,
                1.0,
            ));
            for _ in 0..8 {
                particles.spawn_spark(self.x, self.y - self.z - 8.0, 0.0, -14.0);
            }
            return true;
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        player_pos: (f32, f32),
        world: &World,
        projectiles: &mut Vec<Projectile>,
        puddles: &mut Vec<HazardPuddle>,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
        combat_data: &CombatData,
    ) {
        self.update_with_aggro(
            dt, player_pos, 1.0, world, projectiles, puddles, floating_texts, particles, combat_data,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_with_aggro(
        &mut self,
        dt: f32,
        player_pos: (f32, f32),
        aggro_scale: f32,
        world: &World,
        projectiles: &mut Vec<Projectile>,
        puddles: &mut Vec<HazardPuddle>,
        floating_texts: &mut Vec<FloatingText>,
        particles: &mut ParticleSystem,
        combat_data: &CombatData,
    ) {
        // Hit-stop freezes logic
        if self.hit_stop > 0 {
            self.hit_stop -= 1;
            return;
        }

        // Dead corpse logic
        if self.state == EnemyState::Dead {
            self.death_timer += dt;
            self.vx *= 0.85;
            self.vy *= 0.85;
            return;
        }

        if self.posture_decay_delay > 0.0 {
            self.posture_decay_delay -= dt;
        } else if self.posture > 0.0 {
            self.posture = (self.posture - 12.0 * dt).max(0.0);
        }

        // Status effects: Poison DoT
        if self.poison_timer > 0.0 {
            self.poison_timer -= dt;
            self.poison_tick_timer += dt;
            if self.poison_tick_timer >= 1.5 {
                self.poison_tick_timer = 0.0;
                self.hp = (self.hp - 1).max(0);
                floating_texts.push(FloatingText::new(
                    self.x,
                    self.y - self.z - 14.0,
                    "-1",
                    Color::rgb(80, 220, 80),
                    0.6,
                ));
                if self.hp <= 0 {
                    self.state = EnemyState::Dead;
                    self.z = 0.0;
                    self.band = HeightBand::Low;
                    return;
                }
            }
        }

        // Slow effect
        let speed_mult = if self.slow_timer > 0.0 {
            self.slow_timer -= dt;
            0.5
        } else {
            1.0
        };

        if self.attack_cooldown > 0.0 {
            self.attack_cooldown -= dt;
        }

        let dx = player_pos.0 - self.x;
        let dy = player_pos.1 - self.y;
        let dist = (dx * dx + dy * dy).sqrt().max(0.1);
        match self.state {
            EnemyState::AttackWindup { .. } => {
                self.flip_x = self.aim_lock.map_or(dx, |(locked_dx, _)| locked_dx) < 0.0;
            }
            EnemyState::Attacking { .. } | EnemyState::Recovery { .. } => {}
            _ => self.flip_x = dx < 0.0,
        }

        match self.state {
            EnemyState::Flinch { mut timer } => {
                timer -= dt;
                self.x += self.vx * dt;
                self.y += self.vy * dt;
                self.vx *= 0.88;
                self.vy *= 0.88;
                if timer <= 0.0 {
                    self.state = EnemyState::Chase;
                } else {
                    self.state = EnemyState::Flinch { timer };
                }
            }
            EnemyState::Idle { mut timer } => {
                timer -= dt;
                self.anim_timer += dt * 2.0;

                let aggro_dist = match self.kind {
                    EnemyKind::Skeleton => 115.0,
                    EnemyKind::Fly => 95.0,
                    _ => 75.0,
                };

                if dist < aggro_dist * aggro_scale && world_line_of_sight(world, (self.x, self.y), player_pos) {
                    self.last_seen_pos = Some(player_pos);
                    self.search_timer = 2.6;
                    self.state = EnemyState::Chase;
                } else {
                    // Gentle tether to spawn home position so enemies don't wander off or clump
                    let h_dx = self.home_x - self.x;
                    let h_dy = self.home_y - self.y;
                    let h_dist = (h_dx * h_dx + h_dy * h_dy).sqrt();
                    if h_dist > 18.0 {
                        self.vx = (h_dx / h_dist) * (self.move_speed * 0.35);
                        self.vy = (h_dy / h_dist) * (self.move_speed * 0.35);
                        let move_x = self.vx * dt;
                        let move_y = self.vy * dt;
                        self.try_move_with_slide(world, move_x, move_y);
                    } else {
                        self.vx *= 0.8;
                        self.vy *= 0.8;
                    }

                    if timer <= 0.0 {
                        timer = 2.0 + ((self.id % 3) as f32) * 0.8;
                    }
                    self.state = EnemyState::Idle { timer };
                }
            }
            EnemyState::Chase => {
                // Drop aggro if player retreats far away
                if dist > 210.0 * aggro_scale {
                    self.state = EnemyState::Idle { timer: 2.5 };
                    self.last_seen_pos = None;
                    self.search_timer = 0.0;
                    self.vx *= 0.5;
                    self.vy *= 0.5;
                    return;
                }

                let has_los = world_line_of_sight(world, (self.x, self.y), player_pos);
                if has_los {
                    self.last_seen_pos = Some(player_pos);
                    self.search_timer = 2.6;
                } else if self.search_timer > 0.0 {
                    // Investigate last-known position instead of cheating through walls or snapping home.
                    self.search_timer -= dt;
                    if let Some((lx, ly)) = self.last_seen_pos {
                        let s_dx = lx - self.x;
                        let s_dy = ly - self.y;
                        let s_dist = s_dx.hypot(s_dy);
                        if s_dist > 8.0 {
                            let cur_speed = self.move_speed * speed_mult * 0.9;
                            self.vx = (s_dx / s_dist) * cur_speed;
                            self.vy = (s_dy / s_dist) * cur_speed;
                            self.try_move_with_slide(world, self.vx * dt, self.vy * dt);
                            self.anim_timer += dt * 5.0;
                        } else {
                            self.search_timer = 0.0;
                        }
                    }
                    if self.search_timer <= 0.0 {
                        self.last_seen_pos = None;
                        self.state = EnemyState::Idle { timer: 2.0 };
                    }
                    return;
                } else {
                    self.last_seen_pos = None;
                    self.state = EnemyState::Idle { timer: 2.0 };
                    return;
                }

                self.anim_timer += dt * 6.0;
                let cur_speed = self.move_speed * speed_mult;

                match self.kind {
                    EnemyKind::Sludge => {
                        // Advance towards player
                        let dir_x = dx / dist;
                        let dir_y = dy / dist;
                        self.vx = dir_x * cur_speed;
                        self.vy = dir_y * cur_speed;

                        // Vomit attack trigger
                        if dist <= combat_data.enemies.sludge.attack_reach && self.attack_cooldown <= 0.0 {
                            self.state = EnemyState::AttackWindup {
                                timer: 0.45,
                                max_timer: 0.45,
                            };
                            self.vx = 0.0;
                            self.vy = 0.0;
                        }
                    }
                    EnemyKind::Skeleton => {
                        let kite_dist = combat_data.enemies.skeleton.kite_distance;
                        if dist < kite_dist {
                            // Kite away from player
                            let dir_x = -dx / dist;
                            let dir_y = -dy / dist;
                            self.vx = dir_x * cur_speed * 1.1;
                            self.vy = dir_y * cur_speed * 1.1;
                        } else if dist > 110.0 {
                            // Approach player
                            let dir_x = dx / dist;
                            let dir_y = dy / dist;
                            self.vx = dir_x * cur_speed;
                            self.vy = dir_y * cur_speed;
                        } else {
                            // In firing range
                            self.vx = 0.0;
                            self.vy = 0.0;
                            if self.attack_cooldown <= 0.0 {
                                self.state = EnemyState::AttackWindup {
                                    timer: 0.55,
                                    max_timer: 0.55,
                                };
                            }
                        }
                    }
                    EnemyKind::Fly => {
                        // High band erratic flight
                        self.z = combat_data.enemies.fly.hover_height;
                        self.band = HeightBand::High;

                        let wobble_x = (self.anim_timer * 3.5).cos() * 22.0;
                        let wobble_y = (self.anim_timer * 2.8).sin() * 22.0;
                        let target_x = player_pos.0 + wobble_x;
                        let target_y = player_pos.1 + wobble_y;
                        let t_dx = target_x - self.x;
                        let t_dy = target_y - self.y;
                        let t_dist = (t_dx * t_dx + t_dy * t_dy).sqrt().max(1.0);

                        self.vx = (t_dx / t_dist) * cur_speed;
                        self.vy = (t_dy / t_dist) * cur_speed;

                        if dist < 65.0 && self.attack_cooldown <= 0.0 {
                            self.state = EnemyState::AttackWindup {
                                timer: 0.35,
                                max_timer: 0.35,
                            };
                        }
                    }
                    EnemyKind::Worm => {
                        // Worm swarming crawl
                        let dir_x = dx / dist;
                        let dir_y = dy / dist;
                        self.vx = dir_x * cur_speed;
                        self.vy = dir_y * cur_speed;

                        if dist <= combat_data.enemies.worm.lunge_reach && self.attack_cooldown <= 0.0 {
                            self.state = EnemyState::AttackWindup {
                                timer: 0.25,
                                max_timer: 0.25,
                            };
                        }
                    }
                }

                // Apply movement with axis-sliding so enemies navigate cleanly around pillars.
                let move_x = self.vx * dt;
                let move_y = self.vy * dt;
                self.try_move_with_slide(world, move_x, move_y);
            }
            EnemyState::AttackWindup { mut timer, max_timer } => {
                timer -= dt;
                self.anim_timer += dt * 4.0;
                // Lock attack direction halfway through windup so dodge-rolls evade telegraphs fairly.
                if timer <= max_timer * 0.5 && self.aim_lock.is_none() {
                    self.aim_lock = Some((dx / dist, dy / dist));
                }
                if timer <= 0.0 {
                    let (locked_dx, locked_dy) = self.aim_lock.take().unwrap_or((dx / dist, dy / dist));
                    self.flip_x = locked_dx < 0.0;
                    // Execute attack
                    match self.kind {
                        EnemyKind::Sludge => {
                            // Vomit acid projectile + acid puddle
                            let (dir_x, dir_y) = (locked_dx, locked_dy);
                            particles.spawn_spark(self.x, self.y - 4.0, dir_x * 20.0, dir_y * 20.0);
                            projectiles.push(Projectile {
                                x: self.x,
                                y: self.y - 4.0,
                                vx: dir_x * 90.0,
                                vy: dir_y * 90.0,
                                band: HeightBand::Low,
                                damage: combat_data.enemies.sludge.vomit_damage,
                                lifespan: 0.6,
                                max_lifespan: 0.6,
                                is_player: false,
                                status: Some(StatusEffectKind::Acid),
                                radius: 3.5,
                                color: Color::rgb(140, 220, 50),
                                emissive: false,
                                is_lobbed: false,
                                lob_timer: 0.0,
                                lob_duration: 0.0,
                                target_pos: (0.0, 0.0),
                            });
                            // Drop acid puddle at current position
                            puddles.push(HazardPuddle::new(self.x + dir_x * 12.0, self.y + dir_y * 12.0, 18.0, 2.0, 3.5, true));
                            self.attack_cooldown = combat_data.enemies.sludge.vomit_cooldown;
                            self.state = EnemyState::Recovery {
                                timer: SLUDGE_RECOVERY_SECS,
                            };
                        }
                        EnemyKind::Skeleton => {
                            // Shoot poison arrow along telegraphed aim vector
                            let (dir_x, dir_y) = (locked_dx, locked_dy);
                            projectiles.push(Projectile {
                                x: self.x,
                                y: self.y - 12.0,
                                vx: dir_x * combat_data.enemies.skeleton.arrow_speed,
                                vy: dir_y * combat_data.enemies.skeleton.arrow_speed,
                                band: HeightBand::Mid,
                                damage: combat_data.enemies.skeleton.arrow_damage,
                                lifespan: 0.9,
                                max_lifespan: 0.9,
                                is_player: false,
                                status: Some(StatusEffectKind::Poison),
                                radius: 2.5,
                                color: Color::rgb(141, 255, 102),
                                emissive: true,
                                is_lobbed: false,
                                lob_timer: 0.0,
                                lob_duration: 0.0,
                                target_pos: (0.0, 0.0),
                            });
                            self.attack_cooldown = combat_data.enemies.skeleton.attack_cooldown;
                            self.state = EnemyState::Recovery {
                                timer: ARCHER_RECOVERY_SECS,
                            };
                        }
                        EnemyKind::Fly => {
                            // Dive-bite: lower height to Mid band and dash towards telegraphed point
                            self.z = 2.0;
                            self.band = HeightBand::Mid;
                            self.vx = locked_dx * 120.0;
                            self.vy = locked_dy * 120.0;
                            self.state = EnemyState::Attacking { timer: 0.3 };
                        }
                        EnemyKind::Worm => {
                            // Lunge forward along locked vector
                            self.vx = locked_dx * 95.0;
                            self.vy = locked_dy * 95.0;
                            self.state = EnemyState::Attacking { timer: 0.25 };
                        }
                    }
                } else {
                    self.state = EnemyState::AttackWindup { timer, max_timer };
                }
            }
            EnemyState::Attacking { mut timer } => {
                timer -= dt;
                self.x += self.vx * dt;
                self.y += self.vy * dt;
                if timer <= 0.0 {
                    if self.kind == EnemyKind::Fly {
                        self.z = combat_data.enemies.fly.hover_height;
                        self.band = HeightBand::High;
                        self.attack_cooldown = combat_data.enemies.fly.attack_cooldown;
                    } else if self.kind == EnemyKind::Worm {
                        self.attack_cooldown = combat_data.enemies.worm.attack_cooldown;
                    }
                    self.state = EnemyState::Recovery { timer: 0.3 };
                } else {
                    self.state = EnemyState::Attacking { timer };
                }
            }
            EnemyState::Recovery { mut timer } => {
                timer -= dt;
                self.vx *= 0.85;
                self.vy *= 0.85;
                if timer <= 0.0 {
                    self.state = EnemyState::Chase;
                } else {
                    self.state = EnemyState::Recovery { timer };
                }
            }
            EnemyState::Dead => {}
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, bank: &SpriteBank, cam_x: i32, cam_y: i32) {
        let mut ignored = Vec::new();
        self.draw_with_glows(fb, bank, cam_x, cam_y, &mut ignored);
    }

    pub fn draw_with_glows(
        &self,
        fb: &mut Framebuffer,
        bank: &SpriteBank,
        cam_x: i32,
        cam_y: i32,
        glows: &mut Vec<(usize, Color)>,
    ) {
        if self.is_corpse_consumed {
            return;
        }

        let sx = (self.x - cam_x as f32).round() as i32;
        let ground_sy = (self.y - cam_y as f32).round() as i32;
        let spr_sy = ground_sy - (self.z.round() as i32);

        let (rx, ry, shadow) = self.shadow_ink();
        fb.draw_ellipse(sx, ground_sy, rx, ry, shadow);
        let Some(sprite) = self.sprite(bank) else {
            return;
        };
        match sprite {
            EnemySprite::Raster(sprite, x, y, 255) => {
                sprite.draw(fb, sx + x, spr_sy + y, self.flip_x)
            }
            EnemySprite::Raster(sprite, x, y, alpha) => {
                sprite.draw_alpha(fb, sx + x, ground_sy + y, self.flip_x, alpha);
            }
            EnemySprite::Grid(sprite, frame) => {
                sprite.draw_frame(frame, sx, spr_sy, self.flip_x, |px, py, rgb, emissive| {
                    let col = Color::rgb(rgb[0], rgb[1], rgb[2]);
                    fb.set_pixel(px, py, col);
                    if emissive && fb.in_bounds(px, py) {
                        glows.push((py as usize * fb.width + px as usize, col));
                    }
                });
            }
        }
        if let Some(fill) = self.health_bar_fill() {
            let bar_y = self.health_bar_y(spr_sy);
            fb.draw_rect(sx - 8, bar_y, 16, 4, Color::rgb(20, 20, 25), true);
            fb.draw_rect(sx - 7, bar_y + 1, fill, 2, Color::rgb(220, 50, 50), true);
        }
    }

    fn shadow_ink(&self) -> (i32, i32, Color) {
        match self.kind {
            EnemyKind::Fly => (5, 2, Color::rgba(5, 8, 14, 110)),
            EnemyKind::Sludge => (11, 4, Color::rgba(10, 20, 10, 130)),
            EnemyKind::Skeleton => (8, 3, Color::rgba(8, 10, 16, 130)),
            EnemyKind::Worm => (6, 2, Color::rgba(12, 10, 14, 120)),
        }
    }

    fn health_bar_y(&self, feet_y: i32) -> i32 {
        feet_y
            - if self.kind == EnemyKind::Skeleton {
                29
            } else {
                23
            }
    }

    fn health_bar_fill(&self) -> Option<i32> {
        (self.hp < self.max_hp && self.hp > 0 && self.state != EnemyState::Dead).then(|| {
            ((self.hp as f32 / self.max_hp as f32) * 14.0)
                .ceil()
                .max(1.0) as i32
        })
    }

    fn sprite<'a>(&self, bank: &'a SpriteBank) -> Option<EnemySprite<'a>> {
        use EnemySprite::{Grid, Raster};
        if self.state == EnemyState::Dead {
            return Some(match self.kind {
                EnemyKind::Sludge => Raster(&bank.sludge_death[2], -13, -18, 180),
                EnemyKind::Skeleton => Raster(&bank.skeleton_death, -8, -25, 180),
                EnemyKind::Fly => Raster(&bank.fly_death, -6, -9, 160),
                EnemyKind::Worm => Raster(&bank.worm_death, -6, -8, 160),
            });
        }
        if matches!(self.state, EnemyState::Flinch { .. })
            && ((self.flinch_timer * 30.0) as usize).is_multiple_of(2)
        {
            return None;
        }
        Some(match self.kind {
            EnemyKind::Sludge => {
                let frame = match self.state {
                    EnemyState::AttackWindup { .. } => &bank.sludge_vomit_windup,
                    EnemyState::Recovery { timer }
                        if timer > SLUDGE_RECOVERY_SECS - RELEASE_POSE_SECS =>
                    {
                        &bank.sludge_vomit_spit
                    }
                    EnemyState::Flinch { .. } => &bank.sludge_hit,
                    EnemyState::Chase => &bank.sludge_walk[(self.anim_timer as usize) % 4],
                    _ => &bank.sludge_idle[(self.anim_timer as usize) % 4],
                };
                Raster(frame, -13, -16, 255)
            }
            EnemyKind::Skeleton => Grid(
                &enemy_sprites::SKELETON,
                match self.state {
                    EnemyState::AttackWindup { .. } => enemy_sprites::ARCHER_DRAW,
                    EnemyState::Recovery { timer }
                        if timer > ARCHER_RECOVERY_SECS - RELEASE_POSE_SECS =>
                    {
                        enemy_sprites::ARCHER_RELEASE
                    }
                    EnemyState::Flinch { .. } => enemy_sprites::ARCHER_HIT,
                    EnemyState::Chase => (self.anim_timer as usize) % 2,
                    _ => 0,
                },
            ),
            EnemyKind::Fly => Grid(
                &enemy_sprites::FLY,
                match self.state {
                    EnemyState::AttackWindup { .. } => enemy_sprites::FLY_WINDUP,
                    EnemyState::Attacking { .. } => enemy_sprites::FLY_DIVE,
                    _ => (self.anim_timer * 12.0) as usize % 2,
                },
            ),
            EnemyKind::Worm => Grid(
                &enemy_sprites::WORM,
                match self.state {
                    EnemyState::AttackWindup { .. } => enemy_sprites::WORM_WINDUP,
                    EnemyState::Attacking { .. } => enemy_sprites::WORM_LUNGE,
                    _ => (self.anim_timer * 7.0) as usize % 3,
                },
            ),
        })
    }

    #[cfg(feature = "gpu")]
    pub(crate) fn extract_world(
        &self,
        draws: &mut crate::engine::world_scene::WorldList<'_>,
        bank: &SpriteBank,
    ) {
        self.extract_visual(draws, bank, (self.x.round() as i32, self.y.round() as i32));
    }

    #[cfg(feature = "gpu")]
    pub(crate) fn extract_arena_world(
        &self,
        draws: &mut crate::engine::world_scene::WorldList<'_>,
        bank: &SpriteBank,
    ) {
        draws.camera_facing([self.x, self.y]);
        self.extract_visual(draws, bank, (0, 0));
    }

    #[cfg(feature = "gpu")]
    fn extract_visual(
        &self,
        draws: &mut crate::engine::world_scene::WorldList<'_>,
        bank: &SpriteBank,
        (x, y): (i32, i32),
    ) {
        use crate::engine::world_ink::WorldInk;
        if self.is_corpse_consumed {
            return;
        }
        let py = y - self.z.round() as i32;
        let (rx, ry, shadow) = self.shadow_ink();
        draws.contact_shadow(x, y, rx, ry, shadow);
        let Some(sprite) = self.sprite(bank) else {
            return;
        };
        match sprite {
            EnemySprite::Raster(sprite, dx, dy, alpha) => {
                let anchor = if self.state == EnemyState::Dead {
                    y
                } else {
                    py
                };
                draws.sprite(sprite, x + dx, anchor + dy, self.flip_x, alpha);
            }
            EnemySprite::Grid(sprite, frame) => draws.grid(sprite, frame, (x, py), self.flip_x),
        }
        if let Some(fill) = self.health_bar_fill() {
            let bar_y = self.health_bar_y(py);
            draws.solid([x - 8, bar_y, 16, 4], Color::rgb(20, 20, 25));
            draws.solid([x - 7, bar_y + 1, fill, 2], Color::rgb(220, 50, 50));
        }
    }

    fn try_move_with_slide(&mut self, world: &World, move_x: f32, move_y: f32) {
        let full = crate::game::world::Collider::new(self.x + move_x - 5.0, self.y + move_y - 3.0, 10.0, 6.0);
        if !world.check_collision(&full) {
            self.x += move_x;
            self.y += move_y;
            return;
        }
        let slide_x = crate::game::world::Collider::new(self.x + move_x - 5.0, self.y - 3.0, 10.0, 6.0);
        if !world.check_collision(&slide_x) {
            self.x += move_x;
            return;
        }
        let slide_y = crate::game::world::Collider::new(self.x - 5.0, self.y + move_y - 3.0, 10.0, 6.0);
        if !world.check_collision(&slide_y) {
            self.y += move_y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::Collider;

    #[test]
    fn mob_art_follows_telegraph_release_and_recovery() {
        let bank = SpriteBank::build();
        let data = CombatData::default();
        let windup = EnemyState::AttackWindup {
            timer: 0.1,
            max_timer: 0.3,
        };
        let active = EnemyState::Attacking { timer: 0.2 };

        let mut sludge = Enemy::new(0, EnemyKind::Sludge, 0.0, 0.0, &data);
        sludge.state = windup;
        assert!(
            matches!(sludge.sprite(&bank), Some(EnemySprite::Raster(sprite, -13, -16, 255))
            if std::ptr::eq(sprite, &bank.sludge_vomit_windup))
        );
        sludge.state = EnemyState::Recovery {
            timer: SLUDGE_RECOVERY_SECS,
        };
        assert!(
            matches!(sludge.sprite(&bank), Some(EnemySprite::Raster(sprite, -13, -16, 255))
            if std::ptr::eq(sprite, &bank.sludge_vomit_spit))
        );
        sludge.state = EnemyState::Recovery { timer: 0.1 };
        assert!(
            matches!(sludge.sprite(&bank), Some(EnemySprite::Raster(sprite, -13, -16, 255))
            if std::ptr::eq(sprite, &bank.sludge_idle[0]))
        );

        for (kind, strike, draw, release) in [
            (
                EnemyKind::Skeleton,
                EnemyState::Recovery {
                    timer: ARCHER_RECOVERY_SECS,
                },
                enemy_sprites::ARCHER_DRAW,
                enemy_sprites::ARCHER_RELEASE,
            ),
            (
                EnemyKind::Fly,
                active,
                enemy_sprites::FLY_WINDUP,
                enemy_sprites::FLY_DIVE,
            ),
            (
                EnemyKind::Worm,
                active,
                enemy_sprites::WORM_WINDUP,
                enemy_sprites::WORM_LUNGE,
            ),
        ] {
            let mut enemy = Enemy::new(0, kind, 0.0, 0.0, &data);
            enemy.state = windup;
            assert!(
                matches!(enemy.sprite(&bank), Some(EnemySprite::Grid(_, frame)) if frame == draw)
            );
            enemy.state = strike;
            assert!(
                matches!(enemy.sprite(&bank), Some(EnemySprite::Grid(_, frame)) if frame == release)
            );
        }
    }

    #[test]
    fn enemy_los_wall_slide_and_aim_lock_behave_fairly() {
        let data = CombatData::default();
        let mut world = World::build(240, 160);
        world.colliders.push(Collider::new(115.0, 60.0, 10.0, 40.0));

        assert!(!world_line_of_sight(&world, (90.0, 80.0), (150.0, 80.0)));
        assert!(world_line_of_sight(&world, (90.0, 80.0), (105.0, 80.0)));

        // Wall-slide moves vertically along a wall instead of freezing dead.
        let mut e = Enemy::new(1, EnemyKind::Sludge, 109.0, 80.0, &data);
        let y0 = e.y;
        e.try_move_with_slide(&world, 4.0, 4.0);
        assert!((e.y - y0).abs() > 3.5, "enemy must slide along wall");

        // Skeleton locks aim halfway through windup and does not snap onto a dodging player.
        let mut clear_world = World::build(240, 160);
        clear_world.colliders.clear();
        let mut skel = Enemy::new(2, EnemyKind::Skeleton, 80.0, 80.0, &data);
        skel.state = EnemyState::AttackWindup { timer: 0.30, max_timer: 0.55 };
        let (mut shots, mut puddles, mut texts) = (Vec::new(), Vec::new(), Vec::new());
        let mut particles = ParticleSystem::new(8);
        // Halfway through windup: player is straight East.
        skel.update(0.05, (160.0, 80.0), &clear_world, &mut shots, &mut puddles, &mut texts, &mut particles, &data);
        // Player dodges across the archer before release.
        for _ in 0..20 {
            skel.update(0.02, (40.0, 10.0), &clear_world, &mut shots, &mut puddles, &mut texts, &mut particles, &data);
            if !shots.is_empty() {
                break;
            }
        }
        assert_eq!(shots.len(), 1);
        assert!(!skel.flip_x, "the bow should face the locked release direction");
        assert!(shots[0].vx > 80.0 && shots[0].vy.abs() < 5.0, "shot must honor locked telegraph direction, got ({}, {})", shots[0].vx, shots[0].vy);
    }
}
