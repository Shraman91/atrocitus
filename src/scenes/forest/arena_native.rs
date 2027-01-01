use super::*;
use crate::engine::world_ink::WorldInk;
use crate::engine::world_mesh::{Material, WorldMesh};
use crate::engine::world_scene::{Atmosphere, Ground, WorldList, WorldView};

impl ForestScene {
    pub(in crate::scenes::forest) fn extract_keep<'a>(
        &'a self,
        bank: &SpriteBank,
        ui: &mut UiCanvas,
        list: &mut WorldList<'_>,
        part: &ForestPartConfig,
        center: (f32, f32),
    ) -> WorldView<'a> {
        let view = self.view();
        let camera = [0.0, 0.0, view.w, view.h];
        list.camera = camera;
        list.arena = Some(view);
        self.exploration_lights(part, &mut list.draws.lights);
        if let Some(light) = self.boss.presentation_light(center) {
            list.draws.lights.push(light);
        }
        self.arena_floor_ink(list, center);
        for prop in &self.world.props {
            let anchor = [prop.x as f32, prop.base_y as f32];
            list.camera_facing(anchor);
            let sprite = self
                .world
                .get_prop_sprite(bank, prop, (self.time * 2.) as usize);
            let fades = view.blend < 0.16
                && sprite.occludes_standing_entity(
                    prop.x,
                    prop.y,
                    prop.base_y,
                    self.player.x,
                    self.player.y,
                );
            let alpha = if fades { 118 } else { 255 };
            if prop.sprite_index == crate::game::world::PropType::CastleBrazier {
                list.glow_sprite(sprite, 0, prop.y - prop.base_y, alpha);
            } else {
                list.sprite(sprite, 0, prop.y - prop.base_y, false, alpha);
            }
        }
        if let Some(bonfire) = &self.bonfire {
            list.camera_facing([bonfire.x, bonfire.y]);
            list.glow_sprite(&bank.bonfire_anim[bonfire.anim_frame], -9, -18, 255);
        }
        for (x, y) in part
            .colosseum_gate
            .into_iter()
            .filter(|_| self.boss.phase == Phase::Fallen)
            .chain(part.fog_wall.iter().map(|fog| (fog.x, fog.y)))
            .chain(part.return_fog_wall.iter().map(|fog| (fog.x, fog.y)))
        {
            list.camera_facing([x, y]);
            list.gate_mist([-FOG_GATE_HALF_W, -FOG_GATE_BASE_Y, 38, 36]);
            list.sprite(
                &bank.fog_wall_gate,
                -FOG_GATE_HALF_W,
                -FOG_GATE_BASE_Y,
                false,
                255,
            );
        }
        self.arena_boss_ink(list, center);
        for enemy in &self.enemies {
            // Reuse enemy state selection. The normal Keep has no roaming
            // enemies, but user-authored room configs can supply them.
            enemy.extract_arena_world(list, bank);
        }
        list.camera_facing([self.player.x, self.player.y]);
        self.player.draw_world(
            list,
            bank,
            self.player.x.round() as i32,
            self.player.y.round() as i32,
            view.yaw,
        );
        for projectile in &self.projectiles {
            list.camera_facing([projectile.x, projectile.y]);
            projectile.draw_world(
                list,
                projectile.x.round() as i32,
                projectile.y.round() as i32,
            );
        }
        list.ground();
        self.particles.draw_world(list, |x, y| (x, y));
        self.particles
            .combat
            .draw_native(list, self.player.accessibility().reduced_motion);

        list.overlay(0.06);
        for text in &self.floating_texts {
            let (x, y, _) = view.project(text.x, text.y);
            let x =
                x.round() as i32 - TextRenderer::measure_width(&text.text, FontSize::Tiny3x5) / 2;
            TextRenderer::draw_world(
                list,
                x,
                y.round() as i32,
                &text.text,
                FontSize::Tiny3x5,
                text.color,
            );
        }
        if self.victory_banner_timer > 0.0 {
            ui.print_centered(
                ui.rows / 2,
                "GREATWOOD FELLED",
                Palette::TEXT_GOLD,
                Some(Palette::UI_PANEL_BG),
            );
        } else if let Some(fire) = &self.bonfire
            && fire.is_player_in_range(self.player.x, self.player.y)
            && !fire.is_resting
        {
            let key = self.bindings.key(Action::Interact).label();
            ui.print_centered(
                ui.rows.saturating_sub(4),
                &format!("[{key}] REST AT BONFIRE"),
                Palette::TEXT_GOLD,
                Some(Palette::UI_PANEL_BG),
            );
        }
        self.render_ui(ui, part);
        WorldView {
            ground: Ground {
                generation: self.ground_generation,
                size: [self.world.width as u32, self.world.height as u32],
                pixels: &self.world.ground_pixels,
            },
            mesh: self
                .native_mesh
                .get_or_init(|| super::build_native_mesh(part, &self.world)),
            camera,
            arena: Some(view),
            player_anchor: [self.player.x, self.player.y],
            ambient: Color::rgb(121, 133, 157),
            atmosphere: Atmosphere::Keep,
            fog: part.details.fog,
            time: self.time,
            fade: 0.0,
            corruption: self.player.corruption().shader_intensity(),
            flash: self.traversal_flash_alpha() as f32 / 255.0,
            damage_flash: self.native_damage_flash(),
        }
    }

    fn arena_floor_ink(&self, list: &mut WorldList<'_>, center: (f32, f32)) {
        list.ground();
        for puddle in &self.puddles {
            puddle.draw_world(list, 0, 0, self.time);
        }
        for item in self.ground_items.iter().filter(|item| !item.collected) {
            list.draw_circle(
                item.x.round() as i32,
                item.y.round() as i32,
                2,
                item.item.rarity.color(),
                true,
            );
        }
        if let Some(stain) = self
            .bloodstain
            .as_ref()
            .filter(|_| self.stain_part == Some(self.current_part_id))
        {
            stain.draw_world(list, 0, 0, self.time);
        }
        let pulse = self.warning_pulse();
        let ring = |list: &mut WorldList<'_>, at, radius, rgb: [u8; 3], opacity: f32| {
            list.sector(
                at,
                (0.0, radius),
                (0.0, std::f32::consts::PI),
                Color::rgba(rgb[0], rgb[1], rgb[2], (opacity * pulse) as u8),
            );
        };
        if self.boss.active() && self.boss.cycle >= WINDUP {
            match self.boss.current_attack() {
                BossAttack::HandSweep => {
                    let outer = self.boss.sweep_outer_radius();
                    list.sector(
                        center,
                        (SWEEP_INNER_RADIUS, outer),
                        (self.boss.sweep_angle, SWEEP_HALF_ANGLE),
                        Color::rgba(245, 118, 58, (120.0 * pulse) as u8),
                    );
                    if (IMPACT..=SWEEP_ACTIVE_END).contains(&self.boss.cycle) {
                        let t = (self.boss.cycle - IMPACT) / (SWEEP_ACTIVE_END - IMPACT);
                        let angle = self.boss.sweep_angle
                            + self.boss.sweep_side * (1.0 - 2.0 * t) * SWEEP_HALF_ANGLE;
                        list.sector(
                            center,
                            (SWEEP_INNER_RADIUS, outer),
                            (angle, SWEEP_CONTACT_ANGLE),
                            Color::rgba(255, 211, 137, 106),
                        );
                        list.sector(
                            center,
                            (outer - 2.0, outer),
                            (angle, SWEEP_CONTACT_ANGLE),
                            Color::rgba(255, 228, 169, 178),
                        );
                    }
                }
                BossAttack::AoEStomp => {
                    ring(list, center, STOMP_RADIUS, [242, 92, 62], 110.0);
                    if self.boss.cycle < IMPACT {
                        let edge =
                            STOMP_RADIUS * (1.0 - ((self.boss.cycle - WINDUP) / (IMPACT - WINDUP)));
                        list.sector(
                            center,
                            ((edge - 2.2).max(0.0), edge),
                            (0.0, std::f32::consts::PI),
                            Color::rgba(255, 180, 108, 152),
                        );
                    }
                }
                BossAttack::RootSpike | BossAttack::SeedPod => {
                    let color = if self.boss.current_attack() == BossAttack::SeedPod {
                        [164, 200, 86]
                    } else {
                        [240, 127, 72]
                    };
                    ring(
                        list,
                        self.boss.target,
                        self.boss.warning_radius(),
                        color,
                        138.0,
                    );
                    if let Some(radius) = self.boss.target_countdown_radius() {
                        list.sector(
                            self.boss.target,
                            ((radius - 1.3).max(0.0), radius),
                            (0.0, std::f32::consts::PI),
                            Color::rgba(243, 223, 167, 170),
                        );
                    }
                }
            }
        }
        if self.boss.stomp_ring_timer > 0.0 {
            let fade = (self.boss.stomp_ring_timer / STOMP_RING_DURATION).clamp(0.0, 1.0);
            let radius = 10.0 + (1.0 - fade) * 44.0;
            list.sector(
                center,
                (radius - 3.4, radius + 3.4),
                (0.0, std::f32::consts::PI),
                Color::rgba(255, 214, 138, (195.0 * fade) as u8),
            );
        }
    }

    fn arena_boss_ink(&self, list: &mut WorldList<'_>, center: (f32, f32)) {
        let ash = self.boss.ash_progress();
        if self.boss.phase != Phase::Fallen {
            list.ground();
            list.draw_ellipse(
                center.0.round() as i32,
                center.1.round() as i32,
                38,
                8,
                Color::rgba(14, 11, 22, 120),
            );
        } else if ash > 0.0 && self.boss.settling > 0.0 {
            list.ground();
            list.draw_ellipse(
                center.0.round() as i32,
                center.1.round() as i32,
                (19.0 + 14.0 * ash) as i32,
                (5.0 + 4.0 * ash) as i32,
                Color::rgba(93, 79, 92, (158.0 * ash) as u8),
            );
        }
        if ash < 1.0 {
            list.camera_facing([center.0, center.1]);
            self.boss.pose_parts(self.time, |part, frame, dx, dy| {
                let (x, y) = part.top_left(frame);
                list.dissolving_rig(
                    part.sprite,
                    frame,
                    [(x + dx) as f32, (y + dy) as f32],
                    TREE_SCALE,
                    part.mirrored,
                    ash,
                );
            });
        }
        if self.boss.active()
            && self.boss.cycle >= WINDUP
            && matches!(
                self.boss.current_attack(),
                BossAttack::RootSpike | BossAttack::SeedPod
            )
        {
            let (sprite, frame, lift) = self.boss.attack_sprite();
            let (width, height) = sprite.size();
            list.camera_facing([self.boss.target.0, self.boss.target.1]);
            list.encounter_sprite(
                sprite,
                frame,
                [-(width as f32) * 0.5, -(height as f32) - lift * 2.0],
                0.5,
                false,
                255,
            );
        }
    }
}

pub(in crate::scenes::forest) fn keep_mesh(world: &World) -> WorldMesh {
    let mut mesh = WorldMesh::chunked_floor(world.width, world.height);
    let (x0, x1) = (14.0, world.width as f32 - 14.0);
    let (z0, z1) = (17.0, world.height as f32 - 17.0);
    let walls = [
        ([x0, z0], [x1, z0]),
        ([x1, z0], [x1, z1]),
        ([x1, z1], [x0, z1]),
        ([x0, z1], [x0, z0]),
    ];
    for (a, b) in walls {
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let segments = (length / 30.0).ceil().max(1.0) as usize;
        let inward = [
            -(b[1] - a[1]) / length.max(1.0),
            (b[0] - a[0]) / length.max(1.0),
        ];
        let wall = |i: usize, along: f32, height, offset: f32| {
            let p = (i as f32 + along) / segments as f32;
            [
                a[0] + (b[0] - a[0]) * p + inward[0] * offset,
                height,
                a[1] + (b[1] - a[1]) * p + inward[1] * offset,
            ]
        };
        for i in 0..segments {
            mesh.piece(false, |mesh| {
                let top = if i % 3 == 1 { 50.0 } else { 56.0 };
                let base = Color::rgb(172, 175, 199).scale(0.90 + (i % 5) as f32 * 0.037);
                mesh.surface(
                    [
                        wall(i, 0., 0., 0.),
                        wall(i, 1., 0., 0.),
                        wall(i, 1., top, 0.),
                        wall(i, 0., top, 0.),
                    ],
                    Material::InteriorWall,
                    base,
                );
                for (start, end, face, shade) in [
                    (0.0, 4.0, 1.4, 0.77),
                    (18.0, 20.0, 0.7, 1.06),
                    (top - 4.0, top - 2.0, 1.1, 1.23),
                ] {
                    mesh.surface(
                        [
                            wall(i, 0., start, face),
                            wall(i, 1., start, face),
                            wall(i, 1., end, face),
                            wall(i, 0., end, face),
                        ],
                        Material::InteriorWall,
                        base.scale(shade),
                    );
                }
                for (left, right, cap) in [(0.06, 0.24, top + 6.), (0.68, 0.91, top + 3.4)] {
                    mesh.surface(
                        [
                            wall(i, left, top - 0.5, 0.45),
                            wall(i, right, top - 0.5, 0.45),
                            wall(i, right, cap, 0.45),
                            wall(i, left, cap, 0.45),
                        ],
                        Material::InteriorWall,
                        base.scale(1.16),
                    );
                }
                if i % 2 == 0 {
                    mesh.surface(
                        [
                            wall(i, 0.14, 0., 1.7),
                            wall(i, 0.32, 0., 1.7),
                            wall(i, 0.32, top - 7., 1.6),
                            wall(i, 0.14, top - 7., 1.6),
                        ],
                        Material::InteriorWall,
                        base.scale(0.73),
                    );
                    for (l, r, bot, high) in [(0.44, 0.60, 23., 32.), (0.49, 0.55, 17.0, 34.)] {
                        mesh.surface(
                            [
                                wall(i, l, bot, 0.44),
                                wall(i, r, bot, 0.44),
                                wall(i, r, high, 0.44),
                                wall(i, l, high, 0.44),
                            ],
                            Material::InteriorWall,
                            base.scale(0.55),
                        );
                    }
                }
            });
        }
    }
    mesh
}
