use super::adventurer_dialogue::AdventurerDialogueScene;
use super::backpack::BackpackScene;
use super::blacksmith::BlacksmithScene;
use super::dialogue::DialogueScene;
use super::forest::ForestScene;
use super::gallery::GalleryScene;
use super::map::{MapScene, WorldChart};
use super::progression::ProgressionScene;
use super::settings::SettingsScene;
use super::spellbook::SpellbookScene;
use super::title::TitleScene;
use super::witch_shop::WitchShopScene;
use super::{Scene, SceneTransition};
use crate::assets::palette::Palette;
use crate::assets::sprites::SpriteBank;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::engine::lighting::LightingEngine;
use crate::engine::render_backend::{PostProcessConfig, QualityPreset};
use crate::engine::text::{FontSize, TextRenderer};
use std::cell::RefCell;
use crate::game::bonfire::Bonfire;
use crate::game::camera::Camera;
use crate::game::classes::{ClassKind, SaveData};
use crate::game::combat::{
    Bloodstain, CombatData, FloatingText, HazardPuddle, HeightBand, Hitbox, Projectile,
    SpatialHash,
};
use crate::game::enemy::{Enemy, EnemyKind, EnemyState};
use crate::game::inventory::Inventory;
use crate::game::map::MapGrid;
use crate::game::npc::{Npc, NpcKind};
use crate::game::particles::ParticleSystem;
use crate::game::player::Player;
use crate::game::settings::{Action, KeyBindings, UserSettings};
use crate::game::trade::PackFeedback;
use crate::game::world::{ForestPartId, World};
use crate::game::world_graph::{ASHEN_COLOSSEUM, WorldGraph, WorldState};
use crate::ui::canvas::PanelStyle;
use crate::ui::UiCanvas;

#[cfg(feature = "gpu")]
mod native;

const PAUSE_ITEMS: [&str; 5] = ["RESUME", "ATTRIBUTES", "SETTINGS", "SAVE & MAIN MENU", "SAVE & QUIT"];

enum RenderableItem<'a> {
    Prop(&'a crate::game::world::PropInstance),
    Player,
    Bonfire,
    Npc(&'a Npc),
    Enemy(&'a Enemy),
}

pub struct LobbyScene {
    pub world: World,
    pub player: Player,
    #[cfg(feature = "gpu")]
    ground_generation: u64,
    #[cfg(feature = "gpu")]
    native_mesh: std::cell::OnceCell<crate::engine::world_mesh::WorldMesh>,
    world_graph: WorldGraph,
    world_state: WorldState,
    bindings: KeyBindings,
    save_failure: Option<String>,
    camera: Camera,
    bonfire: Bonfire,
    firekeeper: Npc,
    blacksmith: Npc,
    adventurer: Npc,
    witch: Npc,
    map_grid: MapGrid,
    inventory: Inventory,
    particles: ParticleSystem,
    lighting: LightingEngine,
    time: f32,
    banner_timer: f32,
    area_banner_timer: f32,
    controls_hint_timer: f32,
    show_controls: bool,
    hints_preference: bool,
    show_debug: bool,
    is_paused: bool,
    pause_selected: usize,
    gate_dialogue_timer: f32,
    last_mouse_world: (f32, f32),

    // Phase 3 Combat & Resources
    enemies: Vec<Enemy>,
    projectiles: Vec<Projectile>,
    puddles: Vec<HazardPuddle>,
    hitboxes: Vec<Hitbox>,
    floating_texts: Vec<FloatingText>,
    bloodstain: Option<Bloodstain>,
    spatial_hash: SpatialHash,
    combat_data: CombatData,
    debug_overlay: crate::game::debug_overlay::DebugOverlayFlags,
    spawn_cycle_idx: usize,
    next_enemy_id: usize,
    bloodstain_dropped: bool,
    retrieved_souls_banner_timer: f32,
    retrieved_souls_amount: u32,
    post_process: PostProcessConfig,
    fx_scratch: RefCell<super::render_fx::ExplorationFxScratch>,
}

impl LobbyScene {
    #[cfg(all(test, feature = "gpu"))]
    pub(crate) fn frame_scenery_fixture(&mut self) {
        let x = self.world.width as f32 * 0.5;
        let y = self.world.height as f32 * 0.5 - 9.0;
        self.camera.follow(x, y);
        self.camera.update(2.0);
    }

    fn save_hub(&mut self) -> bool {
        let mut save = SaveData::load();
        save.souls = Some(self.player.souls);
        save.inventory = Some(self.inventory.clone());
        save.in_forest = false;
        save.chosen_class = self.player.equipped_class;
        save.corruption = self.player.corruption();
        save.progression = self.player.progression();
        save.set_world_state(&self.world_state);
        self.save_failure = save.try_save().err().map(|error| format!("Save failed. {error}"));
        self.save_failure.is_none()
    }

    fn gate_access(&self) -> Result<(), &'static str> {
        self.world_graph.traverse(
            ASHEN_COLOSSEUM,
            ForestPartId::Chapel.region_id(),
            &self.world_state,
            &self.player.corruption(),
        )
    }

    pub fn new(world: World) -> Self {
        let cx = world.width as f32 * 0.5;
        let cy = world.height as f32 * 0.5;

        let combat_data = CombatData::load();
        let mut player=Player::with_stats(cx, cy + 18.0,&combat_data);
        let save = SaveData::load();
        player.set_class(save.chosen_class);
        player.set_progression(save.progression);
        player.set_corruption(save.corruption);
        let mut world_state = save.world_state();
        world_state.discover(ASHEN_COLOSSEUM);
        if let Some(souls) = save.souls {
            player.souls = souls;
        }

        let camera = Camera::new(world.width as f32, world.height as f32, 120.0, 80.0);
        let bonfire = Bonfire::new(cx, cy);
        let kinds = [
            NpcKind::Firekeeper,
            NpcKind::Blacksmith,
            NpcKind::UnknownAdventurer,
            NpcKind::ShadyWitch,
        ];
        let [firekeeper, blacksmith, adventurer, witch] = std::array::from_fn(|i| {
            let (dx, dy) = crate::game::world::scenery::COLOSSEUM_STATIONS[i];
            Npc::new(kinds[i], cx + dx, cy + dy)
        });
        let map_grid = MapGrid::new(world.width, world.height);
        let inventory = save.inventory.unwrap_or_default();


        let mut particles = ParticleSystem::new(128);
        for _ in 0..25 {
            particles.spawn_ash(
                cx + rand::random::<f32>() * 120.0 - 60.0,
                cy + rand::random::<f32>() * 80.0 - 40.0,
            );
        }

        // Starting area is a peaceful Firelink-style hub - no initial enemies
        let enemies = Vec::new();

        let spatial_hash = SpatialHash::with_bounds(world.width as f32, world.height as f32);
        Self {
            world,
            #[cfg(feature = "gpu")]
            ground_generation: crate::engine::world_scene::next_ground_generation(),
            #[cfg(feature = "gpu")]
            native_mesh: std::cell::OnceCell::new(),
            player,
            world_graph: WorldGraph::load(),
            world_state,
            bindings: KeyBindings::default(),
            save_failure: None,
            camera,
            bonfire,
            firekeeper,
            blacksmith,
            adventurer,
            witch,
            map_grid,
            inventory,
            particles,
            lighting: LightingEngine::new(),
            time: 0.0,
            banner_timer: 0.0,
            area_banner_timer: 5.0,
            controls_hint_timer: 9.0,
            show_controls: true,
            hints_preference: true,
            show_debug: false,
            is_paused: false,
            pause_selected: 0,
            gate_dialogue_timer: 0.0,
            last_mouse_world: (0.0, 0.0),

            enemies,
            projectiles: Vec::with_capacity(32),
            puddles: Vec::with_capacity(16),
            hitboxes: Vec::with_capacity(16),
            floating_texts: Vec::with_capacity(32),
            bloodstain: None,
            spatial_hash,
            combat_data,
            debug_overlay: crate::game::debug_overlay::DebugOverlayFlags::default(),
            spawn_cycle_idx: 0,
            next_enemy_id: 2,
            bloodstain_dropped: false,
            retrieved_souls_banner_timer: 0.0,
            retrieved_souls_amount: 0,
            post_process: QualityPreset::High.post_process_config(),
            fx_scratch: RefCell::new(super::render_fx::ExplorationFxScratch::default()),
        }
    }
}

impl Scene for LobbyScene {
    fn set_user_settings(&mut self, settings: &UserSettings) {
        self.player.set_accessibility(settings.accessibility);
        self.bindings.clone_from(&settings.bindings);
        if self.hints_preference != settings.assistance.control_hints {
            self.hints_preference = settings.assistance.control_hints;
            self.show_controls = self.hints_preference;
        }
    }

    fn corruption_intensity(&self) -> Option<f32> {
        Some(self.player.corruption().shader_intensity())
    }

    fn on_resume(&mut self) {
        // Keep player equipped class in sync with save.ron
        let save = SaveData::load();
        if self.player.equipped_class != save.chosen_class {
            self.player.set_class(save.chosen_class);
        }
    }

    fn set_post_process_config(&mut self, config: PostProcessConfig) {
        self.post_process = config;
    }
    fn pack_action(
        &mut self,
        action: crate::game::trade::PackAction,
    ) -> Option<PackFeedback> {
        let message = self.inventory.act(
            action,
            &mut self.player,
            &mut self.projectiles,
            &mut self.hitboxes,
        );
        Some(PackFeedback::new(message, &self.inventory, &self.player))
    }
    fn on_resize(&mut self, w: usize, h: usize) {
        self.camera.resize(w as f32, h as f32);
    }

    fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        _bank: &SpriteBank,
    ) -> SceneTransition {
        self.time += dt;
        self.banner_timer += dt * 2.5;
        let mouse_world = input.mouse_world_at(self.camera.x, self.camera.y);
        self.last_mouse_world = mouse_world;

        // Toggle Debug overlay (F3)
        if input.just_pressed(VirtualKey::F3) {
            self.show_debug = !self.show_debug;
        }

        // Toggle Hitbox / Hurtbox / Height Band debug visualization (F6)
        if input.just_pressed(VirtualKey::F6) {
            self.debug_overlay.hitboxes = !self.debug_overlay.hitboxes;
            self.floating_texts.push(FloatingText::new(
                self.player.x,
                self.player.y - 32.0,
                if self.debug_overlay.hitboxes { "DEBUG: HITBOXES ON" } else { "DEBUG: HITBOXES OFF" },
                Palette::TEXT_GOLD,
                1.0,
            ));
        }

        // Cycle combined debug overlays (F8): Off -> Hitboxes -> +NavGrid -> +AI/IDs -> +Lights
        if input.just_pressed(VirtualKey::F8) {
            self.debug_overlay.cycle_preset();
            self.floating_texts.push(FloatingText::new(
                self.player.x,
                self.player.y - 32.0,
                format!("DEBUG OVERLAY: {}", self.debug_overlay.preset_label()),
                Palette::TEXT_GOLD,
                1.2,
            ));
        }

        // F7: Enemy Spawner at cursor! Cycles Sludge -> Skeleton -> Fly -> Worm
        if input.just_pressed(VirtualKey::F7) {
            let spawn_types = [
                EnemyKind::Sludge,
                EnemyKind::Skeleton,
                EnemyKind::Fly,
                EnemyKind::Worm,
            ];
            let kind = spawn_types[self.spawn_cycle_idx % spawn_types.len()];
            self.spawn_cycle_idx += 1;
            let id = self.next_enemy_id;
            self.next_enemy_id += 1;
            self.enemies.push(Enemy::new(id, kind, mouse_world.0, mouse_world.1, &self.combat_data));
            self.floating_texts.push(FloatingText::new(
                mouse_world.0,
                mouse_world.1 - 20.0,
                format!("SPAWNED: {}", kind.display_name()),
                Palette::BONFIRE_ORANGE,
                1.2,
            ));
            for _ in 0..8 {
                self.particles.spawn_spark(mouse_world.0, mouse_world.1, 0.0, -15.0);
            }
        }

        // Open Sprite Gallery viewer (F4)
        if input.just_pressed(VirtualKey::F4) {
            return SceneTransition::Push(Box::new(GalleryScene::new()));
        }

        // Populate backpack with debug items (F5)
        if input.just_pressed(VirtualKey::F5) {
            self.inventory.add_debug_items();
        }

        // Reset class debug hotkey (F9)
        if input.just_pressed(VirtualKey::F9) {
            self.player.set_class(None);
            let mut save = SaveData::load();
            save.reset();
            self.player.set_corruption(save.corruption);
            self.player.set_progression(save.progression);
            self.world_state = save.world_state();
            self.world_state.discover(ASHEN_COLOSSEUM);
        }

        // Open Spell Book hotkey (K)
        if !self.is_paused && input.action_pressed(Action::Spellbook) {
            return SceneTransition::Push(Box::new(SpellbookScene::new()));
        }

        // Open Map hotkey (M)
        let gate_pos = (
            self.world.width as f32 * 0.5,
            self.world.height as f32 * 0.5 - self.world.height as f32 * 0.38 + 24.0,
        );
        if !self.is_paused && input.action_pressed(Action::Map) {
            let chart = WorldChart::new(
                &self.world_graph,
                &self.world_state,
                self.player.corruption(),
                ASHEN_COLOSSEUM,
            );
            return SceneTransition::Push(Box::new(MapScene::new(
                "THE ASHEN COLOSSEUM - MAP".to_string(),
                self.map_grid.clone(),
                (self.player.x, self.player.y),
                self.player.facing_angle,
                (self.bonfire.x, self.bonfire.y),
                gate_pos,
                vec![
                    ("F", (self.firekeeper.x, self.firekeeper.y), Palette::BONFIRE_ORANGE),
                    ("B", (self.blacksmith.x, self.blacksmith.y), Palette::BONFIRE_RED),
                    ("A", (self.adventurer.x, self.adventurer.y), Palette::MAGE_CYAN),
                    ("W", (self.witch.x, self.witch.y), Color::rgb(190, 80, 245)),
                ],
                (self.world.width as f32, self.world.height as f32),
            ).with_world_chart(chart)));
        }

        // Open Backpack hotkey (B)
        if !self.is_paused && input.action_pressed(Action::Backpack) {
            return SceneTransition::Push(Box::new(BackpackScene::with_class(
                self.inventory.clone(),
                self.player.equipped_class,
            )));
        }

        // Toggle Controls hint (F1 / H)
        if input.just_pressed(VirtualKey::F1) {
            self.show_controls = !self.show_controls;
            if self.show_controls {
                self.controls_hint_timer = 6.0;
            }
        }

        // Toggle Pause (Escape)
        if input.just_pressed(VirtualKey::Escape) {
            self.is_paused = !self.is_paused;
            self.pause_selected = 0;
        }

        if self.is_paused {
            if input.just_pressed(VirtualKey::W) || input.just_pressed(VirtualKey::Up) {
                if self.pause_selected > 0 {
                    self.pause_selected -= 1;
                } else {
                    self.pause_selected = PAUSE_ITEMS.len() - 1;
                }
            }
            if input.just_pressed(VirtualKey::S) || input.just_pressed(VirtualKey::Down) {
                if self.pause_selected + 1 < PAUSE_ITEMS.len() {
                    self.pause_selected += 1;
                } else {
                    self.pause_selected = 0;
                }
            }
            let hovered = crate::ui::widgets::pause_hover(
                input,
                self.camera.screen_w as usize,
                self.camera.screen_h as usize / 2,
                PAUSE_ITEMS.len(),
            );
            if let Some(index) = hovered {
                self.pause_selected = index;
            }
            if input.just_pressed(VirtualKey::Enter)
                || input.just_pressed(VirtualKey::Space)
                || (input.mouse_left_just_pressed && hovered.is_some())
            {
                match self.pause_selected {
                    0 => self.is_paused = false,
                    1 => return SceneTransition::Push(Box::new(ProgressionScene::new(&self.player))),
                    2 => return SceneTransition::Push(Box::new(SettingsScene::default())),
                    3 | 4 => {
                        if !self.save_hub() {
                            return SceneTransition::None;
                        }
                        return if self.pause_selected == 3 {
                            SceneTransition::Switch(Box::new(TitleScene::new()))
                        } else {
                            SceneTransition::Quit
                        };
                    }
                    _ => {}
                }
            }
            return SceneTransition::None;
        }

        // -------------------------------------------------------------
        // COMBAT & ENTITY SIMULATION
        // -------------------------------------------------------------

        // 1. Player Update
        self.player.update_with_gear(
            dt,
            input,
            mouse_world,
            &self.world,
            &mut self.projectiles,
            &mut self.puddles,
            &mut self.hitboxes,
            &mut self.floating_texts,
            &mut self.particles,
            &self.combat_data,
            &mut self.inventory.forge,
        );

        // 2. Mage Corpse Consumption (Hold E near defeated corpse for 0.8s)
        if self.player.equipped_class == Some(ClassKind::Mage) && input.action_held(Action::Interact) && !self.player.is_dead {
            let mut nearest_corpse: Option<&mut Enemy> = None;
            let mut nearest_dist = 36.0;
            for e in &mut self.enemies {
                if e.state == EnemyState::Dead && !e.is_corpse_consumed {
                    let d = ((e.x - self.player.x).powi(2) + (e.y - self.player.y).powi(2)).sqrt();
                    if d < nearest_dist {
                        nearest_dist = d;
                        nearest_corpse = Some(e);
                    }
                }
            }

            if let Some(corpse) = nearest_corpse {
                self.player.corpse_channel_timer += dt;
                // Purple siphon particle stream
                self.particles.spawn_spark(
                    corpse.x + (rand::random::<f32>() * 6.0 - 3.0),
                    corpse.y - 4.0,
                    (self.player.x - corpse.x) * 2.0,
                    (self.player.y - 12.0 - corpse.y) * 2.0,
                );
                if self.player.corpse_channel_timer >= self.combat_data.player.corpse_channel_time {
                    corpse.is_corpse_consumed = true;
                    self.player.corpse_channel_timer = 0.0;
                    self.player.mana = (self.player.mana + self.combat_data.player.corpse_mana_restore).min(self.player.max_mana);
                    self.floating_texts.push(FloatingText::new(
                        self.player.x,
                        self.player.y - 32.0,
                        format!("+{:.0} MANA (SIPHONED)",self.combat_data.player.corpse_mana_restore),
                        Palette::MAGE_CYAN,
                        1.2,
                    ));
                    for _ in 0..12 {
                        self.particles.spawn_spark(self.player.x, self.player.y - 12.0, 0.0, -20.0);
                    }
                }
            } else {
                self.player.corpse_channel_timer = 0.0;
            }
        } else {
            self.player.corpse_channel_timer = 0.0;
        }

        // 3-6. Shared headless combat step
        crate::game::combat_system::step_combat(
            dt,
            crate::game::combat_system::CombatStepConfig {
                emit_kill_feedback: false,
                use_enemy_contact_radius: true,
            },
            &mut self.player,
            &mut self.enemies,
            &self.world,
            &mut self.spatial_hash,
            &mut self.hitboxes,
            &mut self.projectiles,
            &mut self.puddles,
            &mut self.floating_texts,
            &mut self.particles,
            &self.combat_data,
            |_, _| false,
        );

        // 7. Bloodstain & Souls Death Loop
        if self.player.is_dead {
            if !self.bloodstain_dropped {
                self.bloodstain_dropped = true;
                if self.player.souls > 0 {
                    self.bloodstain = Some(Bloodstain::new(self.player.x, self.player.y, self.player.souls));
                    self.player.souls = 0;
                }
            }
            if self.player.death_timer >= 2.5
                || (self.player.death_timer >= 0.4 && input.just_pressed(VirtualKey::Enter))
            {
                // Respawn at bonfire
                self.player.respawn_at(self.bonfire.x, self.bonfire.y);
                self.bloodstain_dropped = false;
                self.floating_texts.push(FloatingText::new(
                    self.player.x,
                    self.player.y - 28.0,
                    "RESTORED AT BONFIRE",
                    Palette::BONFIRE_ORANGE,
                    1.5,
                ));
            }
        } else if let Some(stain) = &self.bloodstain {
            // Retrieve bloodstain
            let dx = self.player.x - stain.x;
            let dy = self.player.y - stain.y;
            if dx * dx + dy * dy <= 24.0 * 24.0 {
                let retrieved = stain.souls;
                self.player.souls += retrieved;
                self.retrieved_souls_amount = retrieved;
                self.retrieved_souls_banner_timer = 2.5;
                self.bloodstain = None;
                self.bloodstain_dropped = false;
                self.floating_texts.push(FloatingText::new(
                    self.player.x,
                    self.player.y - 28.0,
                    format!("+{} SOULS RETRIEVED", retrieved),
                    Palette::TEXT_GOLD,
                    1.5,
                ));
                for _ in 0..16 {
                    self.particles.spawn_spark(self.player.x, self.player.y - 10.0, 0.0, -18.0);
                }
            }
        }

        if self.retrieved_souls_banner_timer > 0.0 {
            self.retrieved_souls_banner_timer -= dt;
        }

        // 8. Update Floating Texts
        self.floating_texts.retain_mut(|ft| ft.update(dt));

        // 9. Standard Lobby World Updates
        self.map_grid.reveal(self.player.x, self.player.y, 45.0);
        let was_resting = self.bonfire.is_resting;
        self.bonfire
            .update(dt, self.player.x, self.player.y, input, &mut self.particles);
        if self.bonfire.is_resting && !was_resting {
            self.player.hp = self.player.effective_max_hp();
            self.player.mana = self.player.max_mana;
            self.save_hub();
        }
        self.firekeeper.update(dt);
        self.blacksmith.update(dt);
        self.adventurer.update(dt);
        self.witch.update(dt);

        let mx = mouse_world.0;
        let my = mouse_world.1;
        let pressed_talk = input.action_pressed(Action::Interact);
        let clicked = input.mouse_left_just_pressed;

        if self.firekeeper.is_player_in_range(self.player.x, self.player.y)
            && (pressed_talk || (clicked && self.firekeeper.is_mouse_hovered(mx, my)))
        {
            return SceneTransition::Push(Box::new(DialogueScene::new()));
        }

        if self.blacksmith.is_player_in_range(self.player.x, self.player.y)
            && (pressed_talk || (clicked && self.blacksmith.is_mouse_hovered(mx, my)))
        {
            return SceneTransition::Push(Box::new(BlacksmithScene::with_loadout(
                self.player.equipped_class, self.inventory.forge, self.player.souls,
            )));
        }

        if self.adventurer.is_player_in_range(self.player.x, self.player.y)
            && (pressed_talk || (clicked && self.adventurer.is_mouse_hovered(mx, my)))
        {
            return SceneTransition::Push(Box::new(AdventurerDialogueScene::new()));
        }

        if self.witch.is_player_in_range(self.player.x, self.player.y)
            && (pressed_talk || (clicked && self.witch.is_mouse_hovered(mx, my)))
        {
            return SceneTransition::Push(Box::new(WitchShopScene::with_souls(self.player.souls)));
        }

        // Gate of Trials interaction (Transitions to Dilapidated Forest Area)
        let dist_to_gate = ((self.player.x - gate_pos.0).powi(2) + (self.player.y - gate_pos.1).powi(2)).sqrt();
        let clicked_gate = input.mouse_left_just_pressed
            && (mx - gate_pos.0).abs() < 24.0
            && (my - gate_pos.1).abs() < 24.0;

        if ((dist_to_gate < 28.0 && pressed_talk)
            || (dist_to_gate < 36.0 && clicked_gate))
            && self.gate_access().is_ok()
        {
            let mut forest = ForestScene::from_checkpoint(
                self.player.equipped_class,
                ForestPartId::Chapel,
                self.player.souls,
                false,
            );
            forest.set_carryover(self.inventory.clone(), self.player.progression());
            forest.discover_hub();
            return SceneTransition::Switch(Box::new(forest));
        }

        // Ambient particles
        if rand::random::<f32>() < 0.25 {
            let cx = self.camera.x + rand::random::<f32>() * self.camera.screen_w;
            let cy = self.camera.y + rand::random::<f32>() * self.camera.screen_h;
            self.particles.spawn_ash(cx, cy);
        }

        self.particles.update(dt);

        // Camera Follow with Trauma-based Screen Shake
        let (shake_ox, shake_oy) = self.player.shake_offset(self.time);
        self.camera.follow(self.player.x + shake_ox, self.player.y + shake_oy);
        self.camera.update(dt);

        if self.area_banner_timer > 0.0 {
            self.area_banner_timer -= dt;
        }
        if self.controls_hint_timer > 0.0 {
            self.controls_hint_timer -= dt;
        }

        SceneTransition::None
    }

    #[cfg(feature = "gpu")]
    fn world_view<'a>(
        &'a self,
        bank: &SpriteBank,
        ui: &mut UiCanvas,
        list: &mut crate::engine::world_scene::WorldList<'_>,
    ) -> Option<crate::engine::world_scene::WorldView<'a>> {
        self.extract_native(bank, ui, list)
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, bank: &SpriteBank) {
        let cam_x = self.camera.x.round() as i32;
        let cam_y = self.camera.y.round() as i32;
        let banner_frame = (self.banner_timer as usize) % 2;

        // 1. Parallax Distant Colosseum Sky & Blood Moon
        self.world.draw_parallax_sky(fb, self.camera.x, self.camera.y);

        // 2. Arena Ground Plane (Sand & Flagstones)
        self.world.draw_ground(fb, cam_x, cam_y);

        // 3. Ground Hazards & Bloodstain
        for puddle in &self.puddles {
            puddle.draw(fb, cam_x, cam_y, self.time);
        }
        if let Some(stain) = &self.bloodstain {
            stain.draw(fb, cam_x, cam_y, self.time);
        }

        // 4. Y-Sorting Render Queue
        let mut render_queue = Vec::with_capacity(self.world.props.len() + 6 + self.enemies.len());

        for prop in &self.world.props {
            render_queue.push((prop.base_y, RenderableItem::Prop(prop)));
        }
        render_queue.push((self.player.y.round() as i32, RenderableItem::Player));
        render_queue.push((self.bonfire.y.round() as i32, RenderableItem::Bonfire));
        render_queue.push((self.firekeeper.y.round() as i32, RenderableItem::Npc(&self.firekeeper)));
        render_queue.push((self.blacksmith.y.round() as i32, RenderableItem::Npc(&self.blacksmith)));
        render_queue.push((self.adventurer.y.round() as i32, RenderableItem::Npc(&self.adventurer)));
        render_queue.push((self.witch.y.round() as i32, RenderableItem::Npc(&self.witch)));

        for enemy in &self.enemies {
            render_queue.push((enemy.y.round() as i32, RenderableItem::Enemy(enemy)));
        }

        render_queue.sort_by_key(|&(y, _)| y);

        // Precompute lights so sprites gain 1 px Fresnel-style rim highlights facing flames/torches.
        let mut all_lights = Vec::with_capacity(6 + self.world.torch_lights.len());
        let bonfire_light = self.gather_lights(&mut all_lights);

        // Render Depth-Sorted Entities
        let mut glows = Vec::new();
        let mut rim_buf = Vec::new();
        for (_, item) in render_queue {
            match item {
                RenderableItem::Prop(p) => {
                    let sprite = self.world.get_prop_sprite(bank, p, banner_frame);
                    let sx = p.x - cam_x;
                    let sy = p.y - cam_y;
                    let alpha = if sprite.occludes_standing_entity(
                        p.x,
                        p.y,
                        p.base_y,
                        self.player.x,
                        self.player.y,
                    ) {
                        118
                    } else {
                        255
                    };
                    sprite.draw_soft_edge_alpha(fb, sx, sy, false, alpha);
                }
                RenderableItem::Player => {
                    let rim = crate::engine::lighting::nearest_light_rim(
                        &all_lights,
                        self.player.x,
                        self.player.y - 10.0,
                    );
                    if let Some(rim_info) = rim {
                        let bounds = (
                            self.player.x.round() as i32 - cam_x - 22,
                            self.player.y.round() as i32 - cam_y - 34,
                            44,
                            40,
                        );
                        crate::assets::sprites::snapshot_fb_region(
                            fb, bounds.0, bounds.1, bounds.2, bounds.3, &mut rim_buf,
                        );
                        self.player.draw(fb, bank, cam_x, cam_y);
                        crate::assets::sprites::apply_entity_rim(fb, &rim_buf, bounds, rim_info);
                    } else {
                        self.player.draw(fb, bank, cam_x, cam_y);
                    }
                }
                RenderableItem::Bonfire => {
                    self.bonfire.draw(fb, bank, cam_x, cam_y);
                }
                RenderableItem::Npc(npc) => {
                    let rim = crate::engine::lighting::nearest_light_rim(
                        &all_lights,
                        npc.x,
                        npc.y - 10.0,
                    );
                    if let Some(rim_info) = rim {
                        let bounds = (
                            npc.x.round() as i32 - cam_x - 18,
                            npc.y.round() as i32 - cam_y - 32,
                            36,
                            36,
                        );
                        crate::assets::sprites::snapshot_fb_region(
                            fb, bounds.0, bounds.1, bounds.2, bounds.3, &mut rim_buf,
                        );
                        npc.draw(fb, bank, cam_x, cam_y);
                        crate::assets::sprites::apply_entity_rim(fb, &rim_buf, bounds, rim_info);
                    } else {
                        npc.draw(fb, bank, cam_x, cam_y);
                    }
                }
                RenderableItem::Enemy(enemy) => {
                    let rim = if enemy.state != EnemyState::Dead {
                        crate::engine::lighting::nearest_light_rim(&all_lights, enemy.x, enemy.y - 8.0)
                    } else {
                        None
                    };
                    if let Some(rim_info) = rim {
                        let bounds = (
                            enemy.x.round() as i32 - cam_x - 20,
                            enemy.y.round() as i32 - cam_y - 30,
                            40,
                            36,
                        );
                        crate::assets::sprites::snapshot_fb_region(
                            fb, bounds.0, bounds.1, bounds.2, bounds.3, &mut rim_buf,
                        );
                        enemy.draw_with_glows(fb, bank, cam_x, cam_y, &mut glows);
                        crate::assets::sprites::apply_entity_rim(fb, &rim_buf, bounds, rim_info);
                    } else {
                        enemy.draw_with_glows(fb, bank, cam_x, cam_y, &mut glows);
                    }
                }
            }
        }

        // 5. In-flight Projectiles
        for proj in &self.projectiles {
            proj.draw(fb, cam_x, cam_y);
        }

        // 6. Particles (Embers, Ash, Sparks, Dust)
        self.particles.draw(fb, cam_x, cam_y);

        // Volumetric Light Shafts (composed before 2x lighting so ACES rolls highlights smoothly)
        self.world.draw_light_shafts(fb, cam_x, cam_y, self.time);

        // 7. Promote crisp unlit scene to 2x2 quadrant detail buffer and apply shadows, ACES
        // lighting, emissive bloom, drifting fog, static Bayer dither, and vignette.
        let mut shadow_casters = self.world.get_shadow_casters();
        shadow_casters.push(self.player.get_shadow_caster());
        shadow_casters.push(self.firekeeper.get_shadow_caster());
        shadow_casters.push(self.blacksmith.get_shadow_caster());
        shadow_casters.push(self.adventurer.get_shadow_caster());
        shadow_casters.push(self.witch.get_shadow_caster());
        for enemy in &self.enemies {
            if enemy.state != EnemyState::Dead {
                shadow_casters.push(enemy.get_shadow_caster());
            }
        }

        glows.append(&mut fb.emissive_marks);
        super::render_fx::apply_exploration_fx(
            fb,
            super::render_fx::ExplorationFxParams {
                ambient: self.lighting.ambient,
                bonfire_light: Some(bonfire_light),
                lights: &all_lights,
                shadow_casters: &shadow_casters,
                glows: &glows,
                cam_x,
                cam_y,
                time: self.time,
                fog_time: (!self.player.accessibility().reduced_motion).then_some(self.time),
                traversal_whiteout_alpha: 0,
                vignette_strength: 0.40,
                config: self.post_process,
            },
            &mut self.fx_scratch.borrow_mut(),
        );

        // 9. Floating Combat Text
        self.particles.combat.draw_exploration(fb, (cam_x, cam_y), self.player.accessibility().reduced_motion);
        for ft in &self.floating_texts {
            ft.draw(fb, cam_x, cam_y);
        }

        // 10. F6/F8 Debug Overlay: Hitboxes, NavGrid, AI states, Entity IDs, Light bounds
        if self.debug_overlay.any_active() {
            let extra_lights = [(self.bonfire.x, self.bonfire.y, 92.0)];
            crate::game::debug_overlay::draw_world_overlays(
                fb,
                (cam_x, cam_y),
                self.debug_overlay,
                &self.world,
                &self.player,
                &self.enemies,
                &extra_lights,
            );
            if self.debug_overlay.hitboxes {
                let p_hb = self.player.get_hurtbox();
                let p_sx = (p_hb.center.0 - cam_x as f32).round() as i32;
                let p_sy = (p_hb.center.1 - cam_y as f32).round() as i32;
                TextRenderer::draw_text(fb, p_sx - 10, p_sy - 16, "[Player Mid]", FontSize::Tiny3x5, Color::rgb(40, 240, 60));

                // Player active attack swing (Red)
                if self.player.is_attacking {
                    let reach = match self.player.equipped_class {
                        Some(ClassKind::Knight) => 38,
                        Some(ClassKind::Assassin) => 28,
                        Some(ClassKind::Hunter) => 38,
                        _ => 32,
                    };
                    fb.draw_circle(p_sx, p_sy, reach, Color::rgba(255, 60, 60, 180), false);
                }

                // Enemy Height Band tags
                for enemy in &self.enemies {
                    if enemy.state != EnemyState::Dead {
                        let hb = enemy.get_hurtbox();
                        let sx = (hb.center.0 - cam_x as f32).round() as i32;
                        let sy = (hb.center.1 - cam_y as f32).round() as i32;
                        let band_col = match hb.band {
                            HeightBand::High => Color::rgb(80, 180, 255),
                            HeightBand::Low => Color::rgb(255, 220, 50),
                            HeightBand::Mid => Color::rgb(60, 240, 100),
                            HeightBand::All => Color::rgb(255, 80, 255),
                        };
                        TextRenderer::draw_text(fb, sx - 12, sy - 10, hb.band.display_tag(), FontSize::Tiny3x5, band_col);
                    }
                }

                // Puddles (Yellow Low)
                for puddle in &self.puddles {
                    let sx = (puddle.x - cam_x as f32).round() as i32;
                    let sy = (puddle.y - cam_y as f32).round() as i32;
                    fb.draw_circle(sx, sy, puddle.radius.round() as i32, Color::rgb(255, 230, 40), false);
                }
            }
        }

        let interact_key = self.bindings.key(Action::Interact).label();
        self.bonfire.draw_ui(fb, cam_x, cam_y, self.player.x, self.player.y, &interact_key);
        self.draw_prompts(fb, cam_x, cam_y, &interact_key);
        self.render_hud(ui);
    }
}

impl LobbyScene {
    fn gather_lights(
        &self,
        lights: &mut Vec<crate::engine::lighting::PointLight>,
    ) -> crate::engine::lighting::PointLight {
        let bonfire_light = self.bonfire.get_light();
        let firekeeper_light = self.firekeeper.get_light(self.time);
        let blacksmith_light = self.blacksmith.get_light(self.time);
        let adventurer_light = self.adventurer.get_light(self.time);
        let witch_light = self.witch.get_light(self.time);
        let player_aura = crate::engine::lighting::PointLight {
            x: self.player.x,
            y: self.player.y - 10.0,
            radius: 52.0,
            intensity: 0.72,
            color: Color::rgb(205, 222, 245),
            flicker_amount: 0.02,
        };
        lights.push(bonfire_light);
        lights.push(firekeeper_light);
        lights.push(blacksmith_light);
        lights.push(adventurer_light);
        lights.push(witch_light);
        lights.push(player_aura);
        lights.extend_from_slice(&self.world.torch_lights);
        bonfire_light
    }

    fn draw_prompts(
        &self,
        fb: &mut impl crate::engine::world_ink::WorldInk,
        cam_x: i32,
        cam_y: i32,
        interact_key: &str,
    ) {
        for npc in [
            &self.firekeeper,
            &self.blacksmith,
            &self.adventurer,
            &self.witch,
        ] {
            npc.draw_ui(
                fb,
                cam_x,
                cam_y,
                self.player.x,
                self.player.y,
                self.last_mouse_world.0,
                self.last_mouse_world.1,
                interact_key,
            );
        }

        // Mage Corpse Siphon Prompt
        if self.player.equipped_class == Some(ClassKind::Mage) && !self.player.is_dead {
            for e in &self.enemies {
                if e.state == EnemyState::Dead && !e.is_corpse_consumed {
                    let d = ((e.x - self.player.x).powi(2) + (e.y - self.player.y).powi(2)).sqrt();
                    if d < 35.0 {
                        let sx = (e.x - cam_x as f32).round() as i32;
                        let sy = (e.y - cam_y as f32).round() as i32;
                        let prompt = format!("[Hold {interact_key}] SIPHON CORPSE");
                        let w = TextRenderer::measure_width(&prompt, FontSize::Tiny3x5);
                        TextRenderer::draw_world(
                            fb,
                            sx - w / 2,
                            sy - 18,
                            &prompt,
                            FontSize::Tiny3x5,
                            Palette::MAGE_CYAN,
                        );
                        break;
                    }
                }
            }
        }

        // Gate of Trials Prompt
        let gate_pos = (
            self.world.width as f32 * 0.5,
            self.world.height as f32 * 0.5 - self.world.height as f32 * 0.38 + 24.0,
        );
        let dist_to_gate = ((self.player.x - gate_pos.0).powi(2) + (self.player.y - gate_pos.1).powi(2)).sqrt();
        let gate_scr_x = (gate_pos.0 - cam_x as f32).round() as i32;
        let gate_scr_y = (gate_pos.1 - cam_y as f32).round() as i32;

        if dist_to_gate < 30.0 {
            let prompt = self.gate_access().err().map_or_else(
                || format!("[Click / {interact_key}] ENTER THE DILAPIDATED FOREST"), str::to_owned,
            );
            let prompt_w = TextRenderer::measure_width(&prompt, FontSize::Tiny3x5);
            let bx = gate_scr_x - prompt_w / 2;
            let by = gate_scr_y - 26;
            fb.draw_rect(bx - 2, by - 1, prompt_w + 4, 7, Palette::UI_PANEL_BG, true);
            fb.draw_rect(bx - 2, by - 1, prompt_w + 4, 7, Palette::UI_BORDER, false);
            TextRenderer::draw_world(fb, bx, by, &prompt, FontSize::Tiny3x5, Palette::TEXT_GOLD);
        }

    }

    fn render_hud(&self, ui: &mut UiCanvas) {
        let key = |action| self.bindings.key(action).label();
        let interact_key = key(Action::Interact);
        // Area Banner "THE ASHEN COLOSSEUM"
        if self.area_banner_timer > 0.0 {
            ui.print_centered(2, "THE ASHEN COLOSSEUM", Palette::TEXT_BRIGHT, None);
            ui.print_centered(3, "PROVING GROUNDS OF THE FALLEN", Palette::TEXT_MUTED, None);
        }

        let hud_bg = super::combat_hud::PLATE;
        super::combat_hud::draw_player(ui, &self.player, &key(Action::TogglePace));
        super::combat_hud::draw_durability(ui, self.inventory.forge);
        super::combat_hud::draw_loadout(ui, &self.player, &self.inventory);
        super::combat_hud::draw_region(ui, "Ashen Colosseum");

        // Retrieved Souls Banner
        if self.retrieved_souls_banner_timer > 0.0 {
            let msg = format!("✦ +{} SOULS RETRIEVED ✦", self.retrieved_souls_amount);
            ui.print_centered(ui.rows / 2 - 2, &msg, Palette::TEXT_GOLD, Some(Color::rgb(14, 16, 22)));
        }

        if self.player.is_dead {
            super::combat_hud::draw_death_notice(ui, self.player.death_timer);
        }

        // Controls Hint Box (Bottom-Left 2-cell margin)
        if self.show_controls || (self.hints_preference && self.controls_hint_timer > 0.0) {
            let base_r = ui.rows.saturating_sub(4);
            let move_hint = match self.player.equipped_class {
                Some(ClassKind::Knight) => "[LMB] 3-Hit Combo [Low/Mid/↑High]   [RMB] Frontal Shield Block",
                Some(ClassKind::Mage) => "[LMB] Ember Bolt [Mid]   [RMB] Cinder Nova [*All]",
                Some(ClassKind::Assassin) => "[LMB] Dagger Flurry [Mid]   [RMB] Shadowstep (3x Backstab)",
                Some(ClassKind::Hunter) => "[LMB] Twin Blade Sweep [Mid]   [RMB] Pistol Flintlock [↑High]",
                Some(ClassKind::Alchemist) => "[LMB] Acid Vial Lob [↓Low]   [RMB] Eye Rite Slowing Field",
                None | Some(ClassKind::Wanderer) => "[LMB] Strike [Mid]   [RMB] Kick [Low]",
            };
            ui.print(2, base_r.saturating_sub(1), move_hint, Palette::TEXT_MUTED, hud_bg);
            let motion_hint = format!("[{}] Move  [{}] Walk/Run  [{}] Swap Pace  [Mouse] Aim  [LMB] Attack  [RMB] Ability  [{}] Roll",
                self.bindings.movement_label(), key(Action::TogglePace), key(Action::Sprint), key(Action::Roll));
            ui.print(2, base_r, &motion_hint, Palette::TEXT_GOLD, hud_bg);
            ui.print(2, base_r + 1, &format!("[{interact_key}] Interact/Siphon  [F6] Hitbox Debug  [F7] Spawn Enemy (Cycle)"), Palette::TEXT_NORMAL, hud_bg);
            ui.print(2, base_r + 2, &format!("[{}] Map  [{}] Backpack  [{}] Spells  [F4] Gallery  [Esc] Pause",
                key(Action::Map), key(Action::Backpack), key(Action::Spellbook)), Palette::TEXT_MUTED, hud_bg);
        }

        // Debug Overlay (F3)
        if self.show_debug {
            let px = self.player.x;
            let py = self.player.y;
            ui.print(2, 6, &format!("POS: ({:.1}, {:.1}) | DIR: {:?} | HP: {}", px, py, self.player.dir4, self.player.hp), Palette::TEXT_GOLD, hud_bg);
            ui.print(2, 7, &format!("ENEMIES: {} | PROJECTILES: {} | PUDDLES: {}", self.enemies.len(), self.projectiles.len(), self.puddles.len()), Palette::TEXT_NORMAL, hud_bg);
        }

        // Pause Menu Overlay
        if self.is_paused {
            use crate::ui::widgets::{button, pause_button, pause_panel};
            let rect = pause_panel(ui.cols, ui.rows, PAUSE_ITEMS.len());
            ui.draw_panel(rect, "Paused", PanelStyle::double());
            for (i, &item) in PAUSE_ITEMS.iter().enumerate() {
                button(
                    ui,
                    pause_button(rect, i),
                    item,
                    i == self.pause_selected,
                    true,
                );
            }
        }
        if let Some(error) = &self.save_failure {
            ui.print_centered(ui.rows.saturating_sub(7), &crate::ui::layout::truncate_ellipsis(error, ui.cols.saturating_sub(4)), Palette::TEXT_BRIGHT, hud_bg);
        }
    }
}
