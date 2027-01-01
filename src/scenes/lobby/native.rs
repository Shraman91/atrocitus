use super::*;
use crate::engine::world_ink::WorldInk;
use crate::engine::world_scene::{Atmosphere, Ground, WorldList, WorldView};
use crate::game::world::PropType;
use crate::scenes::environment_mesh::{colosseum_mesh, colosseum_prop_is_mesh};

impl LobbyScene {
    pub(super) fn extract_native<'a>(
        &'a self,
        bank: &SpriteBank,
        ui: &mut UiCanvas,
        list: &mut WorldList<'_>,
    ) -> Option<WorldView<'a>> {
        if self.debug_overlay.any_active() {
            return None;
        }
        let camera = [
            self.camera.x.round(),
            self.camera.y.round(),
            self.camera.screen_w,
            self.camera.screen_h,
        ];
        list.camera = camera;
        let player = &self.player;
        let frame = self.banner_timer as usize;
        self.gather_lights(&mut list.draws.lights);

        list.ground();
        if let Some(stain) = &self.bloodstain {
            stain.draw_world(list, 0, 0, self.time);
        }
        for puddle in &self.puddles {
            puddle.draw_world(list, 0, 0, self.time);
        }
        for prop in self
            .world
            .props
            .iter()
            .filter(|p| !colosseum_prop_is_mesh(p.sprite_index))
        {
            let sprite = self.world.get_prop_sprite(bank, prop, frame);
            if matches!(
                prop.sprite_index,
                PropType::BonePile | PropType::RottingCorpse
            ) {
                list.ground();
            } else {
                list.billboard(prop.base_y as f32);
            }
            let alpha =
                if sprite.occludes_standing_entity(prop.x, prop.y, prop.base_y, player.x, player.y)
                {
                    118
                } else {
                    255
                };
            if prop.sprite_index == PropType::WallTorch {
                list.glow_sprite(sprite, prop.x, prop.y, alpha);
            } else {
                list.sprite(sprite, prop.x, prop.y, false, alpha);
            }
        }
        list.billboard(self.bonfire.y.round());
        list.glow_sprite(
            &bank.bonfire_anim[self.bonfire.anim_frame],
            (self.bonfire.x - 9.0).round() as i32,
            (self.bonfire.y - 18.0).round() as i32,
            255,
        );
        for npc in [
            &self.firekeeper,
            &self.blacksmith,
            &self.adventurer,
            &self.witch,
        ] {
            list.billboard(npc.y.round());
            npc.draw_world(list, bank, 0, 0);
        }
        for enemy in &self.enemies {
            list.billboard(enemy.y.round());
            enemy.extract_world(list, bank);
        }
        list.billboard(player.y.round());
        player.draw_world(list, bank, 0, 0, 0.0);
        for projectile in &self.projectiles {
            list.billboard(projectile.y.round());
            projectile.draw_world(list, 0, 0);
        }
        list.ground();
        self.particles.draw_world(list, |x, y| (x, y));
        self.particles
            .combat
            .draw_native(list, self.player.accessibility().reduced_motion);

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
        let key = self.bindings.key(Action::Interact).label();
        self.bonfire
            .draw_prompt(list, 0, 0, player.x, player.y, &key);
        self.draw_prompts(list, 0, 0, &key);
        self.render_hud(ui);
        if self.bonfire.rest_banner_timer > 0.0 {
            ui.print_centered(
                ui.rows / 3,
                "BONFIRE RESTED",
                Palette::TEXT_GOLD,
                Some(Palette::UI_PANEL_BG),
            );
        }

        Some(WorldView {
            ground: Ground {
                generation: self.ground_generation,
                size: [self.world.width as u32, self.world.height as u32],
                pixels: &self.world.ground_pixels,
            },
            mesh: self.native_mesh.get_or_init(|| colosseum_mesh(&self.world)),
            camera,
            player_anchor: [player.x, player.y],
            arena: None,
            ambient: self.lighting.ambient,
            atmosphere: Atmosphere::Colosseum,
            fog: None,
            time: self.time,
            fade: 0.0,
            corruption: player.corruption().shader_intensity(),
            flash: 0.0,
            damage_flash: (player.flinch_timer.max(0.0) * 0.32).min(0.10)
                * player.accessibility().flash_scale(),
        })
    }
}
