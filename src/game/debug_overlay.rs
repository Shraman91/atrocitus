//! Read-only world debug overlay flags and drawing routines shared across exploration scenes.
//! Never mutates simulation state, hit detection, camera picking, or saves.

use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::text::{FontSize, TextRenderer};
use crate::game::combat::HeightBand;
use crate::game::enemy::{Enemy, EnemyState};
use crate::game::player::Player;
use crate::game::world::World;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DebugOverlayFlags {
    pub hitboxes: bool,
    pub nav_grid: bool,
    pub ai_states: bool,
    pub light_bounds: bool,
    pub entity_ids: bool,
}

impl DebugOverlayFlags {
    pub const fn any_active(self) -> bool {
        self.hitboxes || self.nav_grid || self.ai_states || self.light_bounds || self.entity_ids
    }

    /// Cycles progressive presets on `F8`:
    /// Off -> Hitboxes -> +NavGrid -> +AI/IDs -> +Lights -> Off.
    pub fn cycle_preset(&mut self) {
        *self = if !self.any_active() {
            Self {
                hitboxes: true,
                ..Self::default()
            }
        } else if self.hitboxes && !self.nav_grid && !self.ai_states && !self.light_bounds {
            Self {
                hitboxes: true,
                nav_grid: true,
                ..Self::default()
            }
        } else if self.nav_grid && !self.ai_states {
            Self {
                hitboxes: true,
                nav_grid: true,
                ai_states: true,
                entity_ids: true,
                light_bounds: false,
            }
        } else if !self.light_bounds {
            Self {
                hitboxes: true,
                nav_grid: true,
                ai_states: true,
                entity_ids: true,
                light_bounds: true,
            }
        } else {
            Self::default()
        };
    }

    pub const fn preset_label(self) -> &'static str {
        if !self.any_active() {
            "OFF"
        } else if self.light_bounds {
            "ALL (BOX+NAV+AI+LIGHT)"
        } else if self.ai_states || self.entity_ids {
            "BOX+NAV+AI/ID"
        } else if self.nav_grid {
            "BOX+NAV"
        } else if self.hitboxes {
            "HITBOXES"
        } else {
            "CUSTOM"
        }
    }
}

pub fn enemy_state_tag(state: EnemyState) -> &'static str {
    match state {
        EnemyState::Idle { .. } => "IDLE",
        EnemyState::Chase => "CHASE",
        EnemyState::AttackWindup { .. } => "WIND",
        EnemyState::Attacking { .. } => "ATK",
        EnemyState::Recovery { .. } => "REC",
        EnemyState::Flinch { .. } => "STAG",
        EnemyState::Dead => "DEAD",
    }
}

/// Draws active read-only overlays (walkability grid, colliders, hitboxes, AI states,
/// entity IDs, and light radii) in world coordinates offset by `(cam_x, cam_y)`.
pub fn draw_world_overlays(
    fb: &mut Framebuffer,
    cam: (i32, i32),
    flags: DebugOverlayFlags,
    world: &World,
    player: &Player,
    enemies: &[Enemy],
    extra_lights: &[(f32, f32, f32)],
) {
    let (cam_x, cam_y) = cam;
    if !flags.any_active() {
        return;
    }

    // 1. Walkability NavGrid (clipped to viewport)
    if flags.nav_grid {
        let grid = &world.nav_grid;
        let min_c = ((cam_x.max(0) as f32) / grid.cell_size).floor() as usize;
        let max_c = (((cam_x + fb.width as i32).max(0) as f32) / grid.cell_size)
            .ceil()
            .min(grid.cols as f32) as usize;
        let min_r = ((cam_y.max(0) as f32) / grid.cell_size).floor() as usize;
        let max_r = (((cam_y + fb.height as i32).max(0) as f32) / grid.cell_size)
            .ceil()
            .min(grid.rows as f32) as usize;

        for r in min_r..max_r {
            for c in min_c..max_c {
                let (wx, wy) = grid.cell_to_world(c, r);
                let sx = wx.round() as i32 - cam_x;
                let sy = wy.round() as i32 - cam_y;
                if grid.is_walkable(c, r) {
                    if (c + r) % 2 == 0 {
                        fb.set_pixel_blend(sx, sy, Color::rgba(60, 175, 190, 95));
                    }
                } else {
                    fb.set_pixel_blend(sx, sy, Color::rgba(220, 60, 60, 185));
                }
            }
        }
    }

    // 2. Light bounds (world torches + optional scene bonfire/dynamic lights)
    if flags.light_bounds {
        for light in &world.torch_lights {
            let sx = light.x.round() as i32 - cam_x;
            let sy = light.y.round() as i32 - cam_y;
            let r = light.radius.round().max(1.0) as i32;
            fb.draw_circle(sx, sy, r, Color::rgba(245, 200, 95, 145), false);
            fb.set_pixel(sx, sy, Color::rgb(255, 235, 130));
        }
        for &(lx, ly, radius) in extra_lights {
            let sx = lx.round() as i32 - cam_x;
            let sy = ly.round() as i32 - cam_y;
            let r = radius.round().max(1.0) as i32;
            fb.draw_circle(sx, sy, r, Color::rgba(255, 145, 65, 170), false);
            fb.set_pixel(sx, sy, Color::rgb(255, 195, 110));
        }
    }

    // 3. Static world collider AABBs (shown alongside hitboxes)
    if flags.hitboxes {
        for col in &world.colliders {
            let sx = col.x.round() as i32 - cam_x;
            let sy = col.y.round() as i32 - cam_y;
            let sw = col.w.round().max(1.0) as i32;
            let sh = col.h.round().max(1.0) as i32;
            if sx + sw < 0 || sx >= fb.width as i32 || sy + sh < 0 || sy >= fb.height as i32 {
                continue;
            }
            fb.draw_rect(sx, sy, sw, sh, Color::rgba(230, 165, 55, 140), false);
        }
    }

    // 4. Player hurtbox & optional ID tag
    let p_hb = player.get_hurtbox();
    let p_sx = (p_hb.center.0 - cam_x as f32).round() as i32;
    let p_sy = (p_hb.center.1 - cam_y as f32).round() as i32;
    if flags.hitboxes {
        fb.draw_circle(p_sx, p_sy, p_hb.radius.round() as i32, Color::rgb(50, 240, 90), false);
    }
    if flags.entity_ids || flags.ai_states {
        TextRenderer::draw_text(
            fb,
            p_sx - 10,
            p_sy - 18,
            "[P0]",
            FontSize::Tiny3x5,
            Color::rgb(90, 245, 130),
        );
    }

    // 5. Enemies: hurtboxes, IDs, AI state labels, and last_seen_pos markers
    for enemy in enemies {
        if enemy.state == EnemyState::Dead {
            continue;
        }
        let hb = enemy.get_hurtbox();
        let sx = (hb.center.0 - cam_x as f32).round() as i32;
        let sy = (hb.center.1 - cam_y as f32).round() as i32;
        let band_col = match hb.band {
            HeightBand::High => Color::rgb(80, 180, 255),
            HeightBand::Low => Color::rgb(255, 220, 50),
            HeightBand::Mid => Color::rgb(60, 240, 100),
            HeightBand::All => Color::rgb(255, 80, 255),
        };
        if flags.hitboxes {
            fb.draw_circle(sx, sy, hb.radius.round() as i32, band_col, false);
        }
        if flags.ai_states || flags.entity_ids {
            let tag = if flags.entity_ids && flags.ai_states {
                format!("#{} {}", enemy.id, enemy_state_tag(enemy.state))
            } else if flags.entity_ids {
                format!("#{}", enemy.id)
            } else {
                enemy_state_tag(enemy.state).to_string()
            };
            TextRenderer::draw_text(fb, sx - 12, sy - 16, &tag, FontSize::Tiny3x5, band_col);
        }
        if flags.ai_states
            && let Some((lx, ly)) = enemy.last_seen_pos
        {
            let lsx = lx.round() as i32 - cam_x;
            let lsy = ly.round() as i32 - cam_y;
            fb.draw_circle(lsx, lsy, 2, Color::rgba(255, 130, 80, 200), false);
            fb.draw_line(sx, sy, lsx, lsy, Color::rgba(255, 130, 80, 110));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::combat::CombatData;
    use crate::game::enemy::EnemyKind;

    #[test]
    fn preset_cycles_and_draw_is_read_only_across_sizes() {
        let mut flags = DebugOverlayFlags::default();
        assert!(!flags.any_active());
        flags.cycle_preset();
        assert!(flags.hitboxes && !flags.nav_grid);
        flags.cycle_preset();
        assert!(flags.nav_grid && !flags.ai_states);
        flags.cycle_preset();
        assert!(flags.ai_states && flags.entity_ids && !flags.light_bounds);
        flags.cycle_preset();
        assert!(flags.light_bounds);
        flags.cycle_preset();
        assert!(!flags.any_active());

        let world = World::build(120, 80);
        let player = Player::new(60.0, 40.0);
        let combat = CombatData::default();
        let mut enemy = Enemy::new(7, EnemyKind::Skeleton, 80.0, 42.0, &combat);
        enemy.last_seen_pos = Some((68.0, 40.0));
        let enemies = [enemy];
        let snap = (player.x, player.y, enemies[0].x, enemies[0].y, enemies[0].id);

        let all = DebugOverlayFlags {
            hitboxes: true,
            nav_grid: true,
            ai_states: true,
            light_bounds: true,
            entity_ids: true,
        };
        for (pw, ph) in [(120, 80), (160, 100), (200, 120)] {
            let mut fb = Framebuffer::new(pw, ph);
            draw_world_overlays(&mut fb, (0, 0), all, &world, &player, &enemies, &[(60.0, 40.0, 32.0)]);
        }
        assert_eq!(snap, (player.x, player.y, enemies[0].x, enemies[0].y, enemies[0].id));
    }
}
