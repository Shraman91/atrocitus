use super::*;
use crate::engine::text::FontSize;
use crate::engine::world_ink::WorldInk;
use crate::engine::world_scene::{Atmosphere, Ground, WorldList, WorldView};

impl ForestScene {
    #[cfg(test)]
    pub(crate) fn frame_scenery_fixture(&mut self, x: f32, y: f32) {
        self.player.x = x;
        self.player.y = y;
        self.camera.follow(x, y);
        self.camera.update(2.0);
    }

    pub(super) fn extract_native_world<'a>(
        &'a self,
        bank: &SpriteBank,
        ui: &mut UiCanvas,
        list: &mut WorldList<'_>,
    ) -> Option<WorldView<'a>> {
        let part = self.area_config.get_part(self.current_part_id)?;
        if self.current_part_id == ForestPartId::CastleKeep
            && !self.debug_overlay.any_active()
            && let Some(center) = part.stage_center
        {
            return Some(self.extract_keep(bank, ui, list, part, center));
        }
        if self.current_part_id == ForestPartId::CastleKeep
            || part.stage_center.is_some()
            || self.debug_overlay.any_active()
        {
            return None;
        }

        let camera = [
            self.camera.x.round(),
            self.camera.y.round(),
            self.camera.screen_w,
            self.camera.screen_h,
        ];
        list.camera = camera;
        self.exploration_lights(part, &mut list.draws.lights);
        list.ground();
        if let Some(stain) = self
            .bloodstain
            .as_ref()
            .filter(|_| self.stain_part == Some(self.current_part_id))
        {
            stain.draw_world(list, 0, 0, self.time);
        }
        if let Some(fire) = &self.bonfire {
            list.billboard(fire.y.round());
            list.glow_sprite(
                &bank.bonfire_anim[fire.anim_frame],
                (fire.x - 9.0).round() as i32,
                (fire.y - 18.0).round() as i32,
                255,
            );
        }
        list.ground();
        for puddle in &self.puddles {
            puddle.draw_world(list, 0, 0, self.time);
        }
        for item in self.ground_items.iter().filter(|item| !item.collected) {
            let (x, y) = (item.x.round() as i32, item.y.round() as i32);
            let ink = item.item.rarity.color();
            let pulse = (item.pulse_timer * 3.5).sin() * 0.3 + 0.7;
            list.draw_ellipse(x, y + 2, 4, 2, Color::rgba(0, 0, 0, 120));
            list.draw_circle(
                x,
                y,
                6,
                Color::rgba(ink.r, ink.g, ink.b, (36.0 * pulse) as u8),
                false,
            );
            for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
                list.set_pixel_add(
                    x + dx,
                    y + dy,
                    if (dx, dy) == (0, 0) {
                        Color::WHITE
                    } else {
                        ink
                    },
                );
            }
        }

        for prop in self
            .world
            .props
            .iter()
            .filter(|prop| !match self.current_part_id {
                ForestPartId::Chapel => super::chapel_mesh::has_mesh(prop.sprite_index),
                _ => crate::scenes::environment_mesh::forest_prop_is_mesh(prop.sprite_index),
            })
        {
            let sprite = self
                .world
                .get_prop_sprite(bank, prop, (self.time * 2.0) as usize);
            if matches!(
                prop.sprite_index,
                crate::game::world::PropType::BonePile
                    | crate::game::world::PropType::RottingCorpse
            ) {
                list.ground();
                list.sprite(sprite, prop.x, prop.y, false, 255);
                continue;
            }
            list.billboard(prop.base_y as f32);
            let alpha = self.scenery_alpha(sprite, prop);
            if matches!(
                prop.sprite_index,
                crate::game::world::PropType::GlowingMushrooms
                    | crate::game::world::PropType::WallTorch
            ) {
                list.glow_sprite(sprite, prop.x, prop.y, alpha);
            } else {
                list.sprite(sprite, prop.x, prop.y, false, alpha);
            }
        }
        for (x, y) in part
            .colosseum_gate
            .into_iter()
            .chain(part.fog_wall.iter().map(|fog| (fog.x, fog.y)))
            .chain(part.return_fog_wall.iter().map(|fog| (fog.x, fog.y)))
        {
            list.billboard(y.round());
            let left = x.round() as i32 - FOG_GATE_HALF_W;
            let top = y.round() as i32 - FOG_GATE_BASE_Y;
            list.gate_mist([
                left,
                top,
                bank.fog_wall_gate.width as i32,
                bank.fog_wall_gate.height as i32,
            ]);
            list.sprite(&bank.fog_wall_gate, left, top, false, 255);
        }
        for enemy in &self.enemies {
            list.billboard(enemy.y.round());
            enemy.extract_world(list, bank);
        }
        list.billboard(self.player.y.round());
        self.player.draw_world(list, bank, 0, 0, 0.0);

        for projectile in &self.projectiles {
            list.billboard(projectile.y.round());
            projectile.draw_world(list, 0, 0);
        }
        list.ground();
        self.particles.draw_world(list, |x, y| (x, y));
        self.particles
            .combat
            .draw_native(list, self.player.accessibility().reduced_motion);
        if let Some(enemy) = self.locked_enemy.and_then(|idx| self.enemies.get(idx))
            && enemy.state != EnemyState::Dead
        {
            list.billboard(enemy.y.round());
            let (x, y) = (
                enemy.x.round() as i32,
                (enemy.y - enemy.z - 26.0).round() as i32,
            );
            list.draw_line(x - 3, y, x + 3, y, Palette::TEXT_GOLD);
            list.draw_line(x, y - 3, x, y + 3, Palette::TEXT_GOLD);
        }

        list.overlay(0.06);
        for text in &self.floating_texts {
            let x = text.x.round() as i32
                - TextRenderer::measure_width(&text.text, FontSize::Tiny3x5) / 2;
            TextRenderer::draw_world(
                list,
                x,
                text.y.round() as i32,
                &text.text,
                FontSize::Tiny3x5,
                text.color,
            );
        }
        if let Some(fire) = &self.bonfire {
            if fire.rest_banner_timer > 0.0 {
                ui.print_centered(
                    ui.rows / 3,
                    "BONFIRE RESTED",
                    Palette::TEXT_GOLD,
                    Some(Palette::UI_PANEL_BG),
                );
            } else if fire.is_player_in_range(self.player.x, self.player.y) && !fire.is_resting {
                let key = self.bindings.key(Action::Interact).label();
                let message = format!("[{key}] REST AT BONFIRE");
                let x = fire.x.round() as i32
                    - TextRenderer::measure_width(&message, FontSize::Tiny3x5) / 2;
                let y = fire.y.round() as i32 - 28;
                TextRenderer::draw_world(
                    list,
                    x,
                    y,
                    &message,
                    FontSize::Tiny3x5,
                    Palette::TEXT_GOLD,
                );
            }
        }
        self.render_ui(ui, part);

        Some(WorldView {
            ground: Ground {
                generation: self.ground_generation,
                size: [self.world.width as u32, self.world.height as u32],
                pixels: &self.world.ground_pixels,
            },
            mesh: self.native_mesh.get_or_init(|| match self.current_part_id {
                ForestPartId::Chapel => super::chapel_mesh::build(&self.world),
                id => crate::scenes::environment_mesh::forest_mesh(id, &self.world),
            }),
            player_anchor: [self.player.x, self.player.y],
            camera,
            arena: None,
            ambient: self.lighting.ambient,
            atmosphere: match self.current_part_id {
                ForestPartId::Chapel => Atmosphere::Chapel,
                ForestPartId::AutumnWoods => Atmosphere::Autumn,
                ForestPartId::DeepForest => Atmosphere::Gloomwood,
                ForestPartId::CastleKeep => Atmosphere::Keep,
            },
            time: self.time,
            fade: 0.0,
            corruption: self.player.corruption().shader_intensity(),
            flash: self.traversal_flash_alpha() as f32 / 255.0,
            damage_flash: self.native_damage_flash(),
        })
    }

    pub(super) fn native_damage_flash(&self) -> f32 {
        (self.player.flinch_timer.max(0.0) * 0.32).min(0.10)
            * self.player.accessibility().flash_scale()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::renderer::DiffRenderer;
    use crate::engine::timing::FIXED_DT_SECS;
    use crate::engine::world_scene::{ImageId, ImageSource, WorldDraws, WorldImages};
    use crate::game::classes::SaveData;
    use std::time::Instant;

    struct ResolveImages;

    impl WorldImages for ResolveImages {
        fn resolve(&mut self, _: ImageSource<'_>) -> Option<ImageId> {
            Some(ImageId(0))
        }
    }

    #[test]
    fn chapel_combat_and_picking_agree_across_repeated_render_paths() {
        let bank = SpriteBank::build();
        let make_scene = || ForestScene::new(Some(ClassKind::Knight), ForestPartId::Chapel, 20);
        let (mut terminal, mut legacy, mut native) = (make_scene(), make_scene(), make_scene());
        for scene in [&mut terminal, &mut legacy, &mut native] {
            scene.on_resize(160, 100);
        }
        let mut input = InputState::new();
        let now = Instant::now();
        let mut frames = [Framebuffer::new(160, 100), Framebuffer::new(160, 100)];
        let mut ui = UiCanvas::new(160, 50);
        let mut draws = WorldDraws::default();
        let mut images = ResolveImages;
        let mut renderer = DiffRenderer::new(160, 50);
        let mut output = Vec::new();
        let mut saw_attack = false;
        let mut saw_dodge = false;
        for tick in 0..96 {
            match tick {
                0 => {
                    input.inject_key_press(&[VirtualKey::W], now, false);
                    input.inject_mouse_move(82.0, 22.0);
                }
                28 => input.mouse_left_just_pressed = true,
                29 => input.mouse_left_just_pressed = false,
                61 => input.inject_key_press(&[VirtualKey::Space], now, false),
                62 => input.inject_key_release(&[VirtualKey::Space]),
                75 => input.inject_key_release(&[VirtualKey::W]),
                _ => {}
            }
            for scene in [&mut terminal, &mut legacy, &mut native] {
                assert!(matches!(
                    scene.update(FIXED_DT_SECS, &input, &bank),
                    SceneTransition::None
                ));
            }
            input.consume_edges();
            saw_attack |= native.player.is_attacking;
            saw_dodge |= native.player.is_rolling;
            if tick % 8 == 0 {
                for (idx, scene) in [&terminal, &legacy].into_iter().enumerate() {
                    frames[idx].clear(Color::BLACK);
                    ui.clear();
                    scene.render(&mut frames[idx], &mut ui, &bank);
                    if idx == 0 {
                        output.clear();
                        renderer.encode_to(&frames[idx], &ui, &mut output).unwrap();
                    }
                }
                ui.clear();
                let mut list = WorldList::new(&mut draws, &mut images);
                let snapshot = native.world_view(&bank, &mut ui, &mut list).unwrap();
                assert_eq!(
                    snapshot.camera,
                    [
                        native.camera.x.round(),
                        native.camera.y.round(),
                        160.0,
                        100.0
                    ]
                );
                assert!(!draws.quads.is_empty());
            }
            for scene in [&terminal, &legacy] {
                assert_eq!(scene.last_mouse_world, native.last_mouse_world);
                assert_eq!(scene.player.x, native.player.x);
                assert_eq!(scene.player.y, native.player.y);
                assert_eq!(scene.player.hp, native.player.hp);
                assert_eq!(scene.player.stamina, native.player.stamina);
                assert_eq!(scene.player.posture, native.player.posture);
                assert_eq!(scene.player.attack_timer, native.player.attack_timer);
                assert_eq!(scene.hitboxes.len(), native.hitboxes.len());
                assert_eq!(scene.projectiles.len(), native.projectiles.len());
                assert_eq!(scene.enemies.len(), native.enemies.len());
                for (left, right) in scene.enemies.iter().zip(&native.enemies) {
                    assert_eq!(
                        (left.id, left.x, left.y, left.hp, left.state),
                        (right.id, right.x, right.y, right.hp, right.state)
                    );
                }
            }
        }
        assert!(saw_attack && saw_dodge);
        let save_payload = |scene: &ForestScene| {
            let mut save = SaveData {
                chosen_class: scene.player.equipped_class,
                souls: Some(scene.player.souls),
                corruption: scene.player.corruption(),
                ..SaveData::default()
            };
            save.set_world_state(&scene.world_state);
            ron::to_string(&save).unwrap()
        };
        assert_eq!(save_payload(&legacy), save_payload(&native));
        assert_eq!(save_payload(&terminal), save_payload(&native));
    }
}
