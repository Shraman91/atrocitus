//! Player sprite rendering, dodge ghosts, shield barrier arcs, and melee slash trails.

use super::{PARRY_WINDOW, Player, ROLL_DURATION, direction_from_angle, wrap_angle};
use crate::assets::mantles::{Mantle, MantleFrame, MantlePose};
use crate::assets::palette::Palette;
use crate::assets::sprites::{Direction4, SpriteBank};
use crate::engine::color::Color;
use crate::engine::{framebuffer::Framebuffer, world_ink::WorldInk};
use crate::game::classes::ClassKind;
use std::f32::consts::PI;

impl Player {
    pub fn draw(&self, fb: &mut Framebuffer, bank: &SpriteBank, cam_x: i32, cam_y: i32) {
        self.draw_in_view(fb, bank, cam_x, cam_y, 0.0);
    }

    pub fn draw_in_view(
        &self,
        fb: &mut Framebuffer,
        bank: &SpriteBank,
        cam_x: i32,
        cam_y: i32,
        view_yaw: f32,
    ) {
        self.draw_world(fb, bank, cam_x, cam_y, view_yaw);
    }

    pub(crate) fn draw_world(
        &self,
        fb: &mut impl WorldInk,
        bank: &SpriteBank,
        cam_x: i32,
        cam_y: i32,
        view_yaw: f32,
    ) {
        let draw_x = (self.x - 9.0).round() as i32 - cam_x;
        let draw_y = (self.y - 28.0).round() as i32 - cam_y;

        // Contact shadow
        let shadow_cx = draw_x + 9;
        let shadow_cy = draw_y + 28;
        fb.contact_shadow(shadow_cx, shadow_cy, 7, 3, Color::rgba(5, 6, 12, 140));

        let (draw_dir, draw_flip) = if view_yaw.abs() > 0.001 {
            direction_from_angle(wrap_angle(self.facing_angle - view_yaw))
        } else {
            (self.dir4, self.flip_x)
        };
        let art = self
            .equipped_class
            .and_then(|class| bank.mantles.get(class));
        let feet = (shadow_cx, shadow_cy);
        let ground_z = self.y.round();
        let draw_mantle =
            |fb: &mut _, frame| WorldInk::mantle(fb, frame, feet, ground_z, draw_flip, 255);

        // Draw death collapse
        if self.is_dead {
            if let Some(art) = art {
                draw_mantle(fb, art.timed(draw_dir, MantlePose::Death, self.death_timer));
            } else if let Some(gear_set) = self.equipped_class.and_then(|c| bank.get_class_gear(c))
            {
                fb.sprite(&gear_set.death_frame, draw_x, draw_y, draw_flip, 255);
            } else {
                fb.sprite(&bank.body_idle[0][0], draw_x, draw_y, draw_flip, 255);
            }
            return;
        }

        // Post-damage blink: skip drawing on alternate frames
        if self.accessibility().flash_scale() >= 0.5
            && self.i_frames_timer > 0.0
            && ((self.i_frames_timer * 30.0) as usize).is_multiple_of(2)
        {
            return;
        }

        // Motion blur ghost trails
        for &(gx, gy, glife, gdir, gflip) in self.roll_ghosts.iter().filter(|_| !self.accessibility().reduced_motion) {
            let g_sx = (gx - 9.0).round() as i32 - cam_x;
            let g_sy = (gy - 28.0).round() as i32 - cam_y;
            let g_dir_idx = match gdir {
                Direction4::South => 0,
                Direction4::North => 1,
                Direction4::East => 2,
                Direction4::SouthEast => 3,
            };
            let body = &bank.body_roll[g_dir_idx][2];
            let alpha = (glife * 110.0).clamp(0.0, 255.0) as u8;
            if let Some(art) = art {
                let (dir, flip) = if view_yaw.abs() > 0.001 {
                    let a = self.roll_dir.1.atan2(self.roll_dir.0);
                    direction_from_angle(wrap_angle(a - view_yaw))
                } else {
                    (gdir, gflip)
                };
                fb.mantle(
                    art.frame(dir, MantlePose::Dodge, 2),
                    (g_sx + 9, g_sy + 28),
                    gy.round(),
                    flip,
                    alpha,
                );
            } else {
                fb.sprite_at_ground(body, (g_sx, g_sy), gy.round(), gflip, alpha);
            }
        }

        let dir_idx = match draw_dir {
            Direction4::South => 0,
            Direction4::North => 1,
            Direction4::East => 2,
            Direction4::SouthEast => 3,
        };

        // Base Body sprite
        let body_sprite = if self.is_rolling {
            &bank.body_roll[dir_idx][self.anim_frame % 7]
        } else if self.flinch_timer > 0.0 {
            &bank.body_hit[dir_idx]
        } else if self.is_blocking {
            &bank.body_block[dir_idx]
        } else if self.is_attacking {
            let f = ((1.0 - (self.attack_timer / self.attack_duration).clamp(0.0, 1.0)) * 4.0)
                as usize
                % 4;
            &bank.body_lmb[dir_idx][f]
        } else if self.is_moving && self.is_running {
            &bank.body_run[dir_idx][self.anim_frame % 6]
        } else if self.is_moving {
            &bank.body_walk[dir_idx][self.anim_frame % 6]
        } else {
            &bank.body_idle[dir_idx][self.anim_frame % 4]
        };

        // Class-accented i-frame glow & speed smear arc during dodge roll
        if self.is_rolling {
            let life = (self.roll_timer / ROLL_DURATION).clamp(0.0, 1.0);
            let accent = self
                .equipped_class
                .as_ref()
                .map_or(Palette::BONFIRE_YELLOW, ClassKind::accent_color);
            let glow_col = Color::rgba(accent.r, accent.g, accent.b, (life * 92.0) as u8);
            let core_col = Color::rgba(255, 245, 220, (life * 115.0) as u8);
            fb.draw_circle(shadow_cx, shadow_cy - 12, 12, glow_col, false);
            let back_ang = (self.roll_dir.1.atan2(self.roll_dir.0)) - view_yaw + PI;
            for step in -2i32..=2 {
                let a = back_ang + step as f32 * 0.25;
                let px = (shadow_cx as f32 + a.cos() * 11.0).round() as i32;
                let py = ((shadow_cy - 12) as f32 + a.sin() * 9.0).round() as i32;
                fb.set_pixel_blend(px, py, core_col);
            }
            if let Some(art) = art {
                draw_mantle(fb, art.progress(draw_dir, MantlePose::Dodge, 1.0 - life));
            } else {
                fb.sprite(body_sprite, draw_x, draw_y, draw_flip, 255);
            }
            return;
        }

        // Dedicated Blocking Stance & Frontal Defensive Barrier Arc
        if self.is_blocking {
            if let Some(art) = art {
                let frame = if self.deflect_feedback_timer > 0.63 {
                    art.timed(
                        draw_dir,
                        MantlePose::Deflect,
                        0.85 - self.deflect_feedback_timer,
                    )
                } else if self.parry_window_timer > 0.0 {
                    art.timed(
                        draw_dir,
                        MantlePose::Parry,
                        PARRY_WINDOW - self.parry_window_timer,
                    )
                } else {
                    art.frame(draw_dir, MantlePose::Guard, 0)
                };
                draw_mantle(fb, frame);
            } else if let Some(gear_set) = self
                .equipped_class
                .and_then(|class| bank.get_class_gear(class))
            {
                fb.sprite(
                    &gear_set.block_frame[dir_idx],
                    draw_x,
                    draw_y,
                    draw_flip,
                    255,
                );
            } else {
                fb.sprite(&bank.body_block[dir_idx], draw_x, draw_y, draw_flip, 255);
            }

            // Draw Frontal Shield Barrier Arc in facing aim direction (rotated by view_yaw)
            let shield_cx = self.x - cam_x as f32;
            let shield_cy = (self.y - 12.0) - cam_y as f32;
            let r = 16.0;
            let barrier_angle = self.facing_angle - view_yaw;

            for step in -3i32..=3i32 {
                let ang = barrier_angle + (step as f32 * 0.22);
                let px = (shield_cx + ang.cos() * r).round() as i32;
                let py = (shield_cy + ang.sin() * r).round() as i32;

                let (core_col, rim_col) = match self.equipped_class {
                    Some(ClassKind::Knight) => (
                        Color::rgba(255, 235, 140, 230),
                        Color::rgba(255, 180, 40, 160),
                    ),
                    Some(ClassKind::Mage) => (
                        Color::rgba(190, 240, 255, 230),
                        Color::rgba(80, 200, 255, 160),
                    ),
                    _ => (
                        Color::rgba(240, 245, 255, 210),
                        Color::rgba(140, 160, 190, 140),
                    ),
                };

                fb.set_pixel_blend(px, py, core_col);
                fb.set_pixel_blend(px + 1, py, rim_col);
                fb.set_pixel_blend(px, py + 1, rim_col);
            }
            return;
        }

        // Secondary cloth/scarf ribbon trailing behind the player when running.
        if self.is_moving && self.is_running && !self.is_attacking {
            self.draw_cloth_trail(fb, cam_x, cam_y, view_yaw);
        }

        if let Some(art) = art {
            draw_mantle(fb, self.mantle_pose(art, draw_dir));
            if self.is_attacking && self.flinch_timer <= 0.0 {
                self.draw_attack_trail(fb, cam_x, cam_y, view_yaw);
            }
            return;
        }

        // Layered gear composite rendering
        if let Some(gear_set) = self.equipped_class.and_then(|class| bank.get_class_gear(class)) {
            if self.flinch_timer > 0.0 {
                fb.sprite(&gear_set.hit_frame[dir_idx], draw_x, draw_y, draw_flip, 255);
                return;
            }
            if self.is_attacking {
                let f = ((1.0 - (self.attack_timer / self.attack_duration).clamp(0.0, 1.0)) * 4.0)
                    as usize
                    % 4;
                fb.sprite(
                    &gear_set.lmb_frames[dir_idx][f],
                    draw_x,
                    draw_y,
                    draw_flip,
                    255,
                );

                self.draw_attack_trail(fb, cam_x, cam_y, view_yaw);
                return;
            }

            let gear_sprites: [Option<&crate::assets::sprites::Sprite>; 6] = [
                Some(&gear_set.head[dir_idx]),
                Some(&gear_set.torso[dir_idx]),
                gear_set.cape[dir_idx].as_ref(),
                gear_set.main_hand[dir_idx].as_ref(),
                gear_set.off_hand[dir_idx].as_ref(),
                gear_set.accessory[dir_idx].as_ref(),
            ];
            self.gear.draw_layers(
                fb,
                body_sprite,
                &gear_sprites,
                (draw_x, draw_y),
                draw_dir,
                draw_flip,
            );
            return;
        }

        // Unarmored Wanderer default
        let empty_gear: [Option<&crate::assets::sprites::Sprite>; 6] =
            [None, None, None, None, None, None];
        self.gear.draw_layers(
            fb,
            body_sprite,
            &empty_gear,
            (draw_x, draw_y),
            draw_dir,
            draw_flip,
        );

        if self.is_attacking {
            self.draw_attack_trail(fb, cam_x, cam_y, view_yaw);
        }
    }

    fn mantle_pose<'a>(&self, art: &'a Mantle, direction: Direction4) -> &'a MantleFrame {
        if self.flinch_timer > 0.0 {
            return art.frame(
                direction,
                MantlePose::Hit,
                usize::from(self.flinch_timer <= 0.09),
            );
        }
        if self.is_attacking {
            let pose = if self.equipped_class == Some(ClassKind::Mage) {
                MantlePose::Cast
            } else {
                MantlePose::Strike
            };
            let progress = 1.0 - (self.attack_timer / self.attack_duration).clamp(0.0, 1.0);
            return art.progress(direction, pose, progress);
        }
        if self.is_charging_nova {
            return art.frame(
                direction,
                MantlePose::Cast,
                1 + usize::from(self.nova_charge_timer < 0.15),
            );
        }
        let pose = if self.is_moving && self.is_running {
            MantlePose::Run
        } else if self.is_moving {
            MantlePose::Walk
        } else {
            MantlePose::Idle
        };
        art.frame(direction, pose, self.anim_frame)
    }

    fn draw_attack_trail(&self, fb: &mut impl WorldInk, cam_x: i32, cam_y: i32, view_yaw: f32) {
        let Some((reach, spread)) = self.melee_arc else {
            return;
        };
        let progress = 1.0 - (self.attack_timer / self.attack_duration).clamp(0.0, 1.0);
        if !(0.24..=0.76).contains(&progress) {
            return;
        }

        let (x, y) = (self.x - cam_x as f32, self.y - 12.0 - cam_y as f32);
        let (rim, core, glow) = match self.equipped_class {
            Some(ClassKind::Knight) => (
                Color::rgba(255, 215, 80, 215),
                Color::rgba(255, 252, 235, 250),
                Color::rgba(255, 160, 45, 145),
            ),
            Some(ClassKind::Assassin) => (
                Color::rgba(240, 72, 76, 210),
                Color::rgba(255, 240, 240, 245),
                Color::rgba(179, 45, 46, 130),
            ),
            Some(ClassKind::Hunter) => (
                Color::rgba(218, 178, 112, 205),
                Color::rgba(252, 250, 240, 245),
                Color::rgba(145, 120, 82, 125),
            ),
            _ => (
                Color::rgba(145, 195, 245, 185),
                Color::rgba(245, 250, 255, 235),
                Color::rgba(88, 166, 255, 120),
            ),
        };
        let sweep = (progress - 0.24) / 0.52;
        let base_angle = self.attack_angle - view_yaw;
        for step in -6i32..=6 {
            let fraction = (step as f32 / 12. + sweep * 1.45 - 0.72).clamp(-1., 1.);
            let angle = base_angle + fraction * spread;
            let taper = 1. - (step.abs() as f32 / 7.5);
            let outer = reach - step.abs() as f32 * 0.45;
            for (radius, color) in [
                (outer, core),
                (outer - 1.3 * taper, rim),
                (outer - 2.6 * taper, glow),
            ] {
                let sx = (x + angle.cos() * radius).round() as i32;
                let sy = (y + angle.sin() * radius).round() as i32;
                fb.set_pixel_blend(sx, sy, color);
            }
            // Subtle trailing weapon smear afterimage behind the active swing arc.
            if step < 0 {
                let lag_angle = angle - 0.16;
                let smear_col = Color::rgba(glow.r, glow.g, glow.b, (glow.a / 2).max(28));
                let sx = (x + lag_angle.cos() * (outer - 1.0)).round() as i32;
                let sy = (y + lag_angle.sin() * (outer - 1.0)).round() as i32;
                fb.set_pixel_blend(sx, sy, smear_col);
            }
        }
    }

    fn draw_cloth_trail(&self, fb: &mut impl WorldInk, cam_x: i32, cam_y: i32, view_yaw: f32) {
        let speed = self.vx.hypot(self.vy);
        if speed < 10.0 {
            return;
        }
        let back_angle = self.vy.atan2(self.vx) - view_yaw + PI;
        let accent = self
            .equipped_class
            .as_ref()
            .map_or(Color::rgb(138, 128, 148), ClassKind::accent_color);
        let phase = self.anim_frame as f32 * 0.9;
        let anchor_x = self.x - cam_x as f32;
        let anchor_y = self.y - 16.0 - cam_y as f32;

        for i in 1..=4 {
            let dist = 2.0 + i as f32 * 1.4;
            let flutter = (phase + i as f32 * 0.9).sin() * (0.55 + i as f32 * 0.25);
            let px = (anchor_x + back_angle.cos() * dist - back_angle.sin() * flutter).round() as i32;
            let py = (anchor_y + back_angle.sin() * dist + back_angle.cos() * flutter).round() as i32;
            let alpha = (145u8).saturating_sub(i as u8 * 26);
            fb.set_pixel_blend(px, py, Color::rgba(accent.r, accent.g, accent.b, alpha));
        }
    }
}
