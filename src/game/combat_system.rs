//! Shared headless combat step reused by `LobbyScene` and `ForestScene`.
//! Runs without terminal, framebuffer, or audio initialization.

use super::combat::{
    CombatData, FloatingText, HazardPuddle, HeightBand, Hitbox, Projectile, SpatialHash,
    StatusEffectKind,
};
use super::enemy::{Enemy, EnemyState};
use super::particles::ParticleSystem;
use super::player::Player;
use super::world::World;
use crate::assets::palette::Palette;
use crate::engine::color::Color;

/// Per-scene configuration flags preserving encounter-specific behavior without duplicating code.
pub struct CombatStepConfig {
    /// Emit `"+X SOULS"` floating labels and kill spark bursts on enemy death.
    pub emit_kill_feedback: bool,
    /// Use full enemy hurtbox radius for contact checks (true in hub, false uses legacy `+ 6.0`).
    pub use_enemy_contact_radius: bool,
}

/// Runs one fixed-timestep combat tick:
/// 1. Enemy AI updates, contact damage, and `SpatialHash` broadphase rebuild.
/// 2. Melee hitbox resolution (plus optional boss weak-point callback).
/// 3. Projectile updates, lobbed vial impacts, and collision checks.
/// 4. Hazard puddle ticks and expiration.
#[allow(clippy::too_many_arguments)]
pub fn step_combat(
    dt: f32,
    config: CombatStepConfig,
    player: &mut Player,
    enemies: &mut [Enemy],
    world: &World,
    spatial_hash: &mut SpatialHash,
    hitboxes: &mut Vec<Hitbox>,
    projectiles: &mut Vec<Projectile>,
    puddles: &mut Vec<HazardPuddle>,
    floating_texts: &mut Vec<FloatingText>,
    particles: &mut ParticleSystem,
    combat_data: &CombatData,
    mut boss_hit_fn: impl FnMut(i32, &mut dyn FnMut((f32, f32), f32) -> bool) -> bool,
) {
    // 1. Update Enemies & Spatial Hash Broadphase
    spatial_hash.clear();
    let p_pos = (player.x, player.y);
    for (i, enemy) in enemies.iter_mut().enumerate() {
        enemy.update(
            dt,
            p_pos,
            world,
            projectiles,
            puddles,
            floating_texts,
            particles,
            combat_data,
        );

        // Contact damage to player
        if enemy.state != EnemyState::Dead && !player.is_dead {
            let e_pos = (enemy.x, enemy.y - enemy.z);
            let p_hb = player.get_hurtbox();
            let dx = e_pos.0 - p_hb.center.0;
            let dy = e_pos.1 - p_hb.center.1;
            let contact_r = if config.use_enemy_contact_radius {
                enemy.get_hurtbox().radius + p_hb.radius
            } else {
                p_hb.radius + 6.0
            };
            if dx * dx + dy * dy <= contact_r * contact_r {
                player.take_damage(
                    enemy.contact_damage,
                    (enemy.x, enemy.y),
                    enemy.band,
                    None,
                    floating_texts,
                    particles,
                );
            }
        }

        if enemy.state != EnemyState::Dead {
            let hb = enemy.get_hurtbox();
            spatial_hash.insert(i, hb.center.0, hb.center.1, hb.radius);
        }
    }

    // 2. Melee Attack Hitbox Collision
    let mut candidates = Vec::with_capacity(16);
    for hitbox in hitboxes.iter() {
        if !hitbox.is_player {
            continue;
        }
        if !player.hit_enemies_this_attack.contains(&usize::MAX)
            && boss_hit_fn(hitbox.damage, &mut |point, r| {
                hitbox.shape.contains_point(hitbox.origin, point, r)
            })
        {
            player.hit_enemies_this_attack.push(usize::MAX);
        }

        candidates.clear();
        spatial_hash.query_radius(
            hitbox.origin.0,
            hitbox.origin.1,
            hitbox.shape.query_radius(),
            &mut candidates,
        );
        for &target_id in &candidates {
            if target_id >= enemies.len() || player.hit_enemies_this_attack.contains(&target_id) {
                continue;
            }
            let enemy = &mut enemies[target_id];
            if enemy.state == EnemyState::Dead || !hitbox.band.hits(enemy.band) {
                continue;
            }
            let hb = enemy.get_hurtbox();
            if hitbox.shape.contains_point(hitbox.origin, hb.center, hb.radius) {
                player.hit_enemies_this_attack.push(target_id);
                let k_dir = if hitbox.knockback_dir.0.abs() > 0.001
                    || hitbox.knockback_dir.1.abs() > 0.001
                {
                    hitbox.knockback_dir
                } else {
                    let dx = hb.center.0 - hitbox.origin.0;
                    let dy = hb.center.1 - hitbox.origin.1;
                    let len = (dx * dx + dy * dy).sqrt().max(0.01);
                    (dx / len, dy / len)
                };

                let prev_hp = enemy.hp;
                enemy.take_damage(
                    hitbox.damage,
                    (k_dir.0 * hitbox.knockback, k_dir.1 * hitbox.knockback),
                    hitbox.hit_stop,
                    hitbox.status,
                    floating_texts,
                    particles,
                );

                if prev_hp > 0 && enemy.hp <= 0 {
                    player.souls += enemy.souls;
                    if config.emit_kill_feedback {
                        floating_texts.push(FloatingText::new(
                            enemy.x,
                            enemy.y - 18.0,
                            format!("+{} SOULS", enemy.souls),
                            Palette::TEXT_GOLD,
                            1.5,
                        ));
                    }
                }
                if config.emit_kill_feedback {
                    player.screen_shake.add(0.18);
                    for _ in 0..8 {
                        particles.spawn_spark(hb.center.0, hb.center.1, 0.0, -12.0);
                    }
                }
            }
        }
    }
    hitboxes.clear();

    // 3. Projectiles Update & Collision
    let mut surviving_projectiles = Vec::with_capacity(projectiles.len());
    for mut proj in projectiles.drain(..) {
        let active = proj.update(dt);
        if active
            && proj.is_player
            && !proj.is_lobbed
            && boss_hit_fn(proj.damage, &mut |p, r| {
                (p.0 - proj.x).hypot(p.1 - proj.y) <= r + proj.radius
            })
        {
            continue;
        }
        if !active {
            if proj.is_lobbed {
                HazardPuddle::place_vial(puddles, proj.x, proj.y, &combat_data.alchemist);
                floating_texts.push(FloatingText::new(
                    proj.x,
                    proj.y - 12.0,
                    "ACID PUDDLE",
                    Color::rgb(140, 220, 50),
                    0.8,
                ));
                for _ in 0..8 {
                    particles.spawn_spark(proj.x, proj.y, 0.0, -10.0);
                }
            }
            continue;
        }

        if proj.is_lobbed {
            surviving_projectiles.push(proj);
            continue;
        }

        let mut hit = false;
        if proj.is_player {
            for enemy in enemies.iter_mut() {
                if enemy.state == EnemyState::Dead || !proj.band.hits(enemy.band) {
                    continue;
                }
                let hb = enemy.get_hurtbox();
                let dx = proj.x - hb.center.0;
                let dy = proj.y - hb.center.1;
                if dx * dx + dy * dy <= (proj.radius + hb.radius).powi(2) {
                    let prev_hp = enemy.hp;
                    enemy.take_damage(
                        proj.damage,
                        (proj.vx * 0.08, proj.vy * 0.08),
                        2,
                        proj.status,
                        floating_texts,
                        particles,
                    );
                    if prev_hp > 0 && enemy.hp <= 0 {
                        player.souls += enemy.souls;
                        if config.emit_kill_feedback {
                            floating_texts.push(FloatingText::new(
                                enemy.x,
                                enemy.y - 18.0,
                                format!("+{} SOULS", enemy.souls),
                                Palette::TEXT_GOLD,
                                1.5,
                            ));
                        }
                    }
                    if config.emit_kill_feedback {
                        for _ in 0..8 {
                            particles.spawn_spark(proj.x, proj.y, 0.0, -12.0);
                        }
                    }
                    hit = true;
                    break;
                }
            }
        } else if !player.is_dead {
            let p_hb = player.get_hurtbox();
            if proj.band.hits(p_hb.band) {
                let dx = proj.x - p_hb.center.0;
                let dy = proj.y - p_hb.center.1;
                if dx * dx + dy * dy <= (proj.radius + p_hb.radius).powi(2) {
                    player.take_damage(
                        proj.damage,
                        (proj.x - proj.vx * 0.1, proj.y - proj.vy * 0.1),
                        proj.band,
                        proj.status,
                        floating_texts,
                        particles,
                    );
                    hit = true;
                }
            }
        }

        if !hit {
            surviving_projectiles.push(proj);
        }
    }
    *projectiles = surviving_projectiles;

    // 4. Hazard Puddles Update & Tick Damage
    let mut surviving_puddles = Vec::with_capacity(puddles.len());
    for mut puddle in puddles.drain(..) {
        if puddle.update(dt) {
            if puddle.tick_timer >= 0.5 {
                puddle.tick_timer -= 0.5;
                let p_rad_sq = puddle.radius * puddle.radius;
                if puddle.is_vial {
                    let dmg = puddle.dps.round() as i32;
                    boss_hit_fn(dmg, &mut |p, r| {
                        (p.0 - puddle.x).hypot(p.1 - puddle.y) <= r + puddle.radius
                    });
                }
                for enemy in enemies.iter_mut() {
                    if enemy.state == EnemyState::Dead || !puddle.band.hits(enemy.band) {
                        continue;
                    }
                    let dx = enemy.x - puddle.x;
                    let dy = enemy.y - puddle.y;
                    if dx * dx + dy * dy <= p_rad_sq {
                        let prev_hp = enemy.hp;
                        enemy.take_damage(
                            puddle.dps.round() as i32,
                            (0.0, 0.0),
                            1,
                            if puddle.is_acid {
                                Some(StatusEffectKind::Acid)
                            } else {
                                Some(StatusEffectKind::Slow)
                            },
                            floating_texts,
                            particles,
                        );
                        if prev_hp > 0 && enemy.hp <= 0 {
                            player.souls += enemy.souls;
                        }
                    }
                }

                if !player.is_dead && puddle.is_acid {
                    let dx = player.x - puddle.x;
                    let dy = player.y - puddle.y;
                    if dx * dx + dy * dy <= p_rad_sq {
                        player.take_damage(
                            1,
                            (puddle.x, puddle.y),
                            HeightBand::Low,
                            Some(StatusEffectKind::Acid),
                            floating_texts,
                            particles,
                        );
                    }
                }
            }
            surviving_puddles.push(puddle);
        }
    }
    *puddles = surviving_puddles;
}
