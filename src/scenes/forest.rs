mod arena;
mod arena_view;
#[cfg(feature = "gpu")]
pub(crate) fn build_native_mesh(part: &ForestPartConfig, world: &World) -> crate::engine::world_mesh::WorldMesh {
    let mut mesh = match part.id {
        ForestPartId::Chapel => chapel_mesh::build(world),
        ForestPartId::CastleKeep => arena::native::keep_mesh(world),
        id => super::environment_mesh::forest_mesh(id, world),
    };
    part.details.append_geometry(&mut mesh);
    mesh
}
#[cfg(feature = "gpu")]
mod chapel_mesh;
#[cfg(feature = "gpu")]
pub(crate) fn prop_has_native_mesh(part: ForestPartId, kind: PropType) -> bool {
    match part {
        ForestPartId::Chapel => chapel_mesh::has_mesh(kind),
        ForestPartId::CastleKeep => false,
        _ => super::environment_mesh::forest_prop_is_mesh(kind),
    }
}
mod checkpoint;
#[cfg(feature = "gpu")]
mod native;
use arena::{Encounter, Phase};
use super::backpack::BackpackScene;
use super::blight_rite::BlightRiteScene;
use super::map::{MapScene, WorldChart};
use super::progression::ProgressionScene;
use super::settings::SettingsScene;
use super::spellbook::SpellbookScene;
use super::title::TitleScene;
use super::{Scene, SceneTransition};
use crate::assets::palette::Palette;
use crate::assets::sprites::SpriteBank;
use crate::engine::audio::{SoundCue, play};
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::engine::lighting::LightingEngine;
use crate::engine::postprocess::PostProcessor;
use crate::engine::render_backend::{PostProcessConfig, QualityPreset};
use crate::engine::text::TextRenderer;
use std::cell::RefCell;
use crate::game::bonfire::Bonfire;
use crate::game::camera::{Camera, encounter::EncounterCamera};
use crate::game::classes::ClassKind;
use crate::game::combat::{
    Bloodstain, CombatData, FloatingText, HazardPuddle, HeightBand, Hitbox,
    SpatialHash, StatusEffectKind,
};
use crate::game::corruption::CorruptionState;
use crate::game::enemy::{Enemy, EnemyKind, EnemyState};
use crate::game::inventory::{GroundItem, Inventory};
use crate::game::map::MapGrid;
use crate::game::narrative::{EndingKind, GREATWOOD_SLAIN, KEEP_ENDING};
use crate::game::particles::ParticleSystem;
use crate::game::player::Player;
use crate::game::settings::{Action, KeyBindings, UserSettings};
use crate::game::trade::PackFeedback;
use crate::game::world::{
    ForestAreaConfig, ForestPartConfig, ForestPartId, PropType, World,
};
use crate::game::world_graph::{ASHEN_COLOSSEUM, WorldGraph, WorldState};
use crate::ui::canvas::PanelStyle;
use crate::ui::UiCanvas;
use rand::RngExt;

const FOG_GATE_HALF_W: i32 = 19; // bank.fog_wall_gate width is 38
const FOG_GATE_BASE_Y: i32 = 35; // bottom row of pillar bases (height 36)
const FOG_GATE_INNER_LEFT: i32 = 5;
const FOG_GATE_INNER_RIGHT: i32 = 32;
const PAUSE_ITEMS: [&str; 6] = [
    "Resume Game", "Toggle Controls HUD", "Attributes", "Settings",
    "Return to Ashen Colosseum", "Exit to Title Menu",
];

fn fog_gate_inner_top(lx: i32) -> i32 {
    // Matches generate_fog_wall_gate() lintel underside pixel-for-pixel.
    ((lx - FOG_GATE_HALF_W).abs() * 8) / 15 + 6
}

pub struct ForestScene {
    area_config: ForestAreaConfig,
    world_graph: WorldGraph,
    world_state: WorldState,
    bindings: KeyBindings,
    current_part_id: ForestPartId,
    boss: Encounter,
    visited: Vec<(ForestPartId, MapGrid, Vec<GroundItem>)>,
    world: World,
    #[cfg(feature = "gpu")]
    ground_generation: u64,
    #[cfg(feature = "gpu")]
    native_mesh: std::cell::OnceCell<crate::engine::world_mesh::WorldMesh>,
    player: Player,
    camera: Camera,
    bonfire: Option<Bonfire>,
    map_grid: MapGrid,
    inventory: Inventory,
    particles: ParticleSystem,
    lighting: LightingEngine,
    time: f32,

    // Area & UI Banners
    area_banner_timer: f32,
    controls_hint_timer: f32,
    show_controls: bool,
    hints_preference: bool,
    show_debug: bool,
    is_paused: bool,
    pause_selected: usize,
    last_mouse_world: (f32, f32),
    encounter_camera: EncounterCamera,

    // Combat & Resources
    enemies: Vec<Enemy>,
    projectiles: Vec<crate::game::combat::Projectile>,
    puddles: Vec<HazardPuddle>,
    hitboxes: Vec<Hitbox>,
    floating_texts: Vec<FloatingText>,
    stain_part: Option<ForestPartId>,
    bloodstain: Option<Bloodstain>,
    spatial_hash: SpatialHash,
    combat_data: CombatData,
    debug_overlay: crate::game::debug_overlay::DebugOverlayFlags,
    spawn_cycle_idx: usize,
    next_enemy_id: usize,
    bloodstain_dropped: bool,
    retrieved_souls_banner_timer: f32,
    retrieved_souls_amount: u32,
    victory_banner_timer: f32,

    // Fog Wall Traversal
    traversal_timer: f32,
    traversal_target: Option<ForestPartId>,
    traversal_spawn: (f32, f32),
    traversal_prompt_timer: f32,
    traversal_prompt_text: String,

    // Ground Item Pickups
    ground_items: Vec<GroundItem>,
    discovered_landmarks: Vec<String>,
    locked_enemy: Option<usize>,
    post_process: PostProcessConfig,
    fx_scratch: RefCell<super::render_fx::ExplorationFxScratch>,
    arena_scratch: RefCell<arena::ArenaRenderScratch>,
    transition_fb: RefCell<Framebuffer>,
}

impl ForestScene {
    pub fn new(chosen_class: Option<ClassKind>, start_part: ForestPartId, carried_souls: u32) -> Self {
        let area_config = ForestAreaConfig::load();
        let mut world_state = WorldState::default();
        world_state.discover(start_part.region_id());
        let part_cfg = area_config
            .get_part(start_part)
            .cloned()
            .unwrap_or_else(|| area_config.parts[0].clone());

        let world = World::build_forest_part(&part_cfg);
        let combat_data = CombatData::load();
        let mut player=Player::with_stats(part_cfg.player_spawn.0, part_cfg.player_spawn.1,&combat_data);
        player.set_class(chosen_class);
        player.souls = carried_souls;

        let mut camera = Camera::new(world.width as f32, world.height as f32, 120.0, 80.0);
        camera.follow(player.x, player.y);
        camera.x = camera.target_x;
        camera.y = camera.target_y;

        let map_grid = MapGrid::new(world.width, world.height);
        let inventory = Inventory::new();


        let bonfire = part_cfg
            .bonfire
            .as_ref()
            .map(|b| Bonfire::new(b.x, b.y));

        let mut particles = ParticleSystem::new(128);
        Self::seed_ambient_particles(&mut particles, part_cfg.id, world.width, world.height);

        // Spawn enemies for starting part
        let mut enemies = Vec::with_capacity(part_cfg.enemy_spawns.len() + 8);
        for (i, sp) in part_cfg.enemy_spawns.iter().enumerate() {
            enemies.push(Enemy::new(i + 1, sp.kind, sp.x, sp.y, &combat_data));
        }

        // Spawn ground items for starting part
        let mut ground_items = Vec::with_capacity(part_cfg.ground_items.len());
        for (i, it) in part_cfg.ground_items.iter().enumerate() {
            ground_items.push(GroundItem::new(i + 1, it));
        }

        let spatial_hash = SpatialHash::with_bounds(world.width as f32, world.height as f32);
        Self {
            area_config,
            world_graph: WorldGraph::load(),
            world_state,
            bindings: KeyBindings::default(),
            current_part_id: start_part,
            boss: Encounter::new(combat_data.greatwood),
            visited: Vec::new(),
            world,
            #[cfg(feature = "gpu")]
            ground_generation: crate::engine::world_scene::next_ground_generation(),
            #[cfg(feature = "gpu")]
            native_mesh: std::cell::OnceCell::new(),
            player,
            camera,
            bonfire,
            map_grid,
            inventory,
            particles,
            lighting: Self::lighting_for(&part_cfg),
            time: 0.0,
            area_banner_timer: 5.0,
            controls_hint_timer: 8.0,
            show_controls: true,
            hints_preference: true,
            show_debug: false,
            is_paused: false,
            pause_selected: 0,
            last_mouse_world: (0.0, 0.0),
            encounter_camera: EncounterCamera::default(),

            enemies,
            projectiles: Vec::with_capacity(32),
            puddles: Vec::with_capacity(16),
            hitboxes: Vec::with_capacity(16),
            floating_texts: Vec::with_capacity(32),
            stain_part: None,
            bloodstain: None,
            spatial_hash,
            combat_data,
            debug_overlay: crate::game::debug_overlay::DebugOverlayFlags::default(),
            spawn_cycle_idx: 0,
            next_enemy_id: 20,
            bloodstain_dropped: false,
            retrieved_souls_banner_timer: 0.0,
            retrieved_souls_amount: 0,
            victory_banner_timer: 0.0,

            traversal_timer: 0.0,
            traversal_target: None,
            traversal_spawn: (0.0, 0.0),
            traversal_prompt_timer: 0.0,
            traversal_prompt_text: String::new(),

            ground_items,
            discovered_landmarks: Vec::new(),
            locked_enemy: None,
            post_process: QualityPreset::High.post_process_config(),
            fx_scratch: RefCell::new(super::render_fx::ExplorationFxScratch::default()),
            arena_scratch: RefCell::new(arena::ArenaRenderScratch::new()),
            transition_fb: RefCell::new(Framebuffer::new(120, 80)),
        }
    }

    fn lighting_for(part: &ForestPartConfig) -> LightingEngine {
        let (r, g, b) = part.ambient_color;
        LightingEngine {
            ambient: Color::rgb(r, g, b),
        }
    }

    fn seed_ambient_particles(
        particles: &mut ParticleSystem,
        part_id: ForestPartId,
        w: usize,
        h: usize,
    ) {
        let mut rng = rand::rng();
        match part_id {
            ForestPartId::Chapel => {
                for _ in 0..20 {
                    let rx = rng.random_range(20.0..(w as f32 - 20.0));
                    let ry = rng.random_range(20.0..(h as f32 - 20.0));
                    particles.spawn_ash(rx, ry);
                }
            }
            ForestPartId::AutumnWoods => {
                for _ in 0..25 {
                    let rx = rng.random_range(15.0..(w as f32 - 15.0));
                    let ry = rng.random_range(15.0..(h as f32 - 15.0));
                    particles.spawn_leaf(rx, ry);
                }
            }
            ForestPartId::DeepForest => {
                for _ in 0..25 {
                    let rx = rng.random_range(20.0..(w as f32 - 20.0));
                    let ry = rng.random_range(20.0..(h as f32 - 20.0));
                    particles.spawn_spore(rx, ry);
                }
            }
            ForestPartId::CastleKeep => {
                for _ in 0..20 {
                    let rx = rng.random_range(30.0..(w as f32 - 30.0));
                    let ry = rng.random_range(30.0..(h as f32 - 30.0));
                    particles.spawn_ember(rx, ry, 0.0, -8.0, 1.5);
                }
            }
        }
    }

    /// Transitions player into another part of the forest/castle via fog wall traversal.
    pub fn switch_to_part(&mut self, next_part_id: ForestPartId, spawn_pos: (f32, f32)) {
        let previous = self.current_part_id;
        self.current_part_id = next_part_id;
        self.world_state.discover(next_part_id.region_id());
        let part_cfg = self
            .area_config
            .get_part(next_part_id)
            .cloned()
            .unwrap_or_else(|| self.area_config.parts[0].clone());

        self.world = World::build_forest_part(&part_cfg);
        #[cfg(feature = "gpu")]
        {
            self.ground_generation = crate::engine::world_scene::next_ground_generation();
            self.native_mesh.take();
        }
        self.spatial_hash = SpatialHash::with_bounds(self.world.width as f32, self.world.height as f32);
        self.lighting = Self::lighting_for(&part_cfg);
        self.camera = Camera::new(
            self.world.width as f32,
            self.world.height as f32,
            self.camera.screen_w,
            self.camera.screen_h,
        );

        self.player.x = spawn_pos.0;
        self.player.y = spawn_pos.1;
        self.player.vx = 0.0;
        self.player.vy = 0.0;
        self.camera.follow(self.player.x, self.player.y);
        self.camera.x = self.camera.target_x;
        self.camera.y = self.camera.target_y;

        let grid = MapGrid::new(self.world.width, self.world.height);
        self.visited.push((
            previous,
            std::mem::replace(&mut self.map_grid, grid),
            std::mem::take(&mut self.ground_items),
        ));
        self.floating_texts.clear();

        self.bonfire = part_cfg
            .bonfire
            .as_ref()
            .map(|b| Bonfire::new(b.x, b.y));

        // Clear transient combat elements and spawn enemies for new part
        self.projectiles.clear();
        self.puddles.clear();
        self.hitboxes.clear();
        self.particles = ParticleSystem::new(128);
        Self::seed_ambient_particles(&mut self.particles, next_part_id, self.world.width, self.world.height);

        self.enemies.clear();
        self.locked_enemy = None;
        for (i, sp) in part_cfg.enemy_spawns.iter().enumerate() {
            self.enemies.push(Enemy::new(
                self.next_enemy_id + i,
                sp.kind,
                sp.x,
                sp.y,
                &self.combat_data,
            ));
        }

        if let Some(index) = self.visited.iter().position(|room| room.0 == next_part_id) {
            let (_, grid, items) = self.visited.swap_remove(index);
            (self.map_grid, self.ground_items) = checkpoint::update_room(&part_cfg, grid, items);
        } else {
            for (i, it) in part_cfg.ground_items.iter().enumerate() {
                self.ground_items
                    .push(GroundItem::new(self.next_enemy_id + 100 + i, it));
            }
        }
        self.next_enemy_id += part_cfg.enemy_spawns.len() + part_cfg.ground_items.len() + 20;

        self.area_banner_timer = 5.0;
        self.victory_banner_timer = 0.0;
        self.encounter_camera = EncounterCamera::default();
    }

    pub(super) fn discover_hub(&mut self) {
        self.world_state.discover(ASHEN_COLOSSEUM);
    }

    fn gateway_available(&self, to: &str) -> Result<(), &'static str> {
        self.world_graph.traverse(
            self.current_part_id.region_id(),
            to,
            &self.world_state,
            &self.player.corruption(),
        )
    }

    fn queue_traversal(&mut self, target: ForestPartId, spawn: (f32, f32)) {
        self.traversal_timer = 0.6;
        self.traversal_target = Some(target);
        self.traversal_spawn = spawn;
    }

    fn traversal_flash_alpha(&self) -> u8 {
        if self.traversal_timer <= 0.0 {
            return 0;
        }
        let progress = (1.0 - self.traversal_timer / 0.6).clamp(0.0, 1.0);
        let alpha = progress.min(1.0 - progress) * 440.0;
        (alpha * self.player.accessibility().flash_scale()).round() as u8
    }

    fn moonroot_passage(&self, part: &ForestPartConfig) -> Option<(f32, f32)> {
        let chapel = ForestPartId::Chapel.region_id();
        let gate = self.world_graph.gateway(part.id.region_id(), chapel)?;
        if part.id != ForestPartId::DeepForest
            || !gate.shortcut
            || !gate.is_visible(&self.player.corruption())
        {
            return None;
        }
        part.landmarks.iter().find(|site| site.name == "Moonroot Pools").map(|site| site.position)
    }

    fn can_open_rite(&self) -> bool {
        !self.player.is_dead
            && !self.boss.active()
            && self.traversal_timer <= 0.0
            && self.bonfire.as_ref().is_some_and(|bonfire| {
                bonfire.is_player_in_range(self.player.x, self.player.y)
            })
    }

    fn near_moonroot_passage(&self, part: &ForestPartConfig) -> bool {
        !self.player.is_dead && self.moonroot_passage(part).is_some_and(|(x, y)| {
            (self.player.x - x).hypot(self.player.y - y) < 22.0
        })
    }

    fn respawn_area_enemies(&mut self) {
        if let Some(part_cfg) = self.area_config.get_part(self.current_part_id) {
            self.enemies.clear();
            self.locked_enemy = None;
            for (i, sp) in part_cfg.enemy_spawns.iter().enumerate() {
                self.enemies.push(Enemy::new(
                    self.next_enemy_id + i,
                    sp.kind,
                    sp.x,
                    sp.y,
                    &self.combat_data,
                ));
            }
            self.next_enemy_id += part_cfg.enemy_spawns.len() + 10;
        }
    }
}

impl Scene for ForestScene {
    fn set_user_settings(&mut self, settings: &UserSettings) {
        self.player.set_accessibility(settings.accessibility);
        self.bindings.clone_from(&settings.bindings);
        if self.hints_preference != settings.assistance.control_hints {
            self.hints_preference = settings.assistance.control_hints;
            self.show_controls = self.hints_preference;
        }
    }

    fn apply_blight_rite(&mut self, world: WorldState, corruption: CorruptionState) {
        self.save_blight_rite(world, corruption);
    }

    fn corruption_intensity(&self) -> Option<f32> {
        Some(self.player.corruption().shader_intensity())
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

    fn set_post_process_config(&mut self, config: PostProcessConfig) {
        self.post_process = config;
    }

    fn update(&mut self, dt: f32, input: &InputState, _bank: &SpriteBank) -> SceneTransition {
        self.time += dt;

        // Pause Menu Toggle (ESC)
        if input.just_pressed(VirtualKey::Escape) {
            self.is_paused = !self.is_paused;
        }

        if self.is_paused {
            if input.just_pressed(VirtualKey::W) || input.just_pressed(VirtualKey::Up) {
                self.pause_selected = self.pause_selected.saturating_sub(1);
            }
            if input.just_pressed(VirtualKey::S) || input.just_pressed(VirtualKey::Down) {
                self.pause_selected = (self.pause_selected + 1).min(PAUSE_ITEMS.len() - 1);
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
                    1 => self.show_controls = !self.show_controls,
                    2 => return SceneTransition::Push(Box::new(ProgressionScene::new(&self.player))),
                    3 => return SceneTransition::Push(Box::new(SettingsScene::default())),
                    4 => {
                        // Return to Ashen Colosseum hub
                        if !self.checkpoint(false) {
                            self.is_paused = false;
                            return SceneTransition::None;
                        }
                        let mut lobby = super::lobby::LobbyScene::new(World::build(240, 160));
                        lobby.player.souls = self.player.souls;
                        lobby.player.set_class(self.player.equipped_class);
                        return SceneTransition::Switch(Box::new(lobby));
                    }
                    5 => {
                        if !self.checkpoint(true) {
                            self.is_paused = false;
                            return SceneTransition::None;
                        }
                        return SceneTransition::Switch(Box::new(TitleScene::new()));
                    }
                    _ => {}
                }
            }
            return SceneTransition::None;
        }

        if input.action_pressed(Action::Rite) && self.can_open_rite() {
            return SceneTransition::Push(Box::new(BlightRiteScene::new(
                self.world_state.clone(),
                self.player.corruption(),
            )));
        }

        // Hotkeys for Inventory (B), Spells (K), Map (M)
        if input.action_pressed(Action::Backpack) {
            return SceneTransition::Push(Box::new(BackpackScene::with_class(
                self.inventory.clone(),
                self.player.equipped_class,
            )));
        }

        if input.action_pressed(Action::Spellbook) {
            return SceneTransition::Push(Box::new(SpellbookScene::new()));
        }

        // Cycle exploration combat lock-on target (Tab)
        if input.action_pressed(Action::LockOn) && self.boss.active() {
            self.encounter_camera.toggle_lock();
        } else if input.action_pressed(Action::LockOn) {
            self.locked_enemy = crate::game::combat_system::select_lock_on_target(
                (self.player.x, self.player.y),
                &self.enemies,
                self.locked_enemy,
                160.0,
                210.0,
                true,
            );
        } else if self.locked_enemy.is_some() {
            self.locked_enemy = crate::game::combat_system::select_lock_on_target(
                (self.player.x, self.player.y),
                &self.enemies,
                self.locked_enemy,
                160.0,
                210.0,
                false,
            );
        }

        // Open Map (M)
        if input.action_pressed(Action::Map) {
            let part_cfg = self
                .area_config
                .get_part(self.current_part_id)
                .cloned()
                .unwrap_or_else(|| self.area_config.parts[0].clone());

            let b_pos = self.bonfire.as_ref().map(|b| (b.x, b.y)).unwrap_or((0.0, 0.0));
            let fog_pos = part_cfg.fog_wall.as_ref().map(|f| (f.x, f.y)).unwrap_or((0.0, 0.0));

            let mut markers = Vec::new();
            if let Some(fog) = &part_cfg.return_fog_wall {
                markers.push(("↓", (fog.x, fog.y), Palette::GOLD_TRIM));
            }
            if let Some(center) = part_cfg.stage_center {
                markers.push(("◆", center, Palette::BONFIRE_ORANGE));
            }
            if let Some(gate) = part_cfg.colosseum_gate.filter(|_| {
                part_cfg.stage_center.is_none() || self.boss.phase == Phase::Fallen
            }) {
                markers.push(("◇", gate, Palette::GOLD_TRIM));
            }
            let mut moonroot_surveyed = false;
            if let Some(passage) = self.moonroot_passage(&part_cfg) {
                moonroot_surveyed = self.discovered_landmarks.iter().any(|name| name == "Moonroot Pools");
                if moonroot_surveyed {
                    markers.push(("◈", passage, Color::rgb(202, 162, 229)));
                }
            }
            let chart = WorldChart::new(
                &self.world_graph,
                &self.world_state,
                self.player.corruption(),
                part_cfg.id.region_id(),
            )
            .with_encounter(self.boss.active())
            .with_hidden_route(moonroot_surveyed);
            let map = MapScene::new(
                format!("{} - MAP", part_cfg.name.to_uppercase()),
                self.map_grid.clone(),
                (self.player.x, self.player.y),
                self.player.facing_angle,
                b_pos,
                fog_pos,
                markers,
                (self.world.width as f32, self.world.height as f32),
            )
            .with_forest_terrain(&self.world, part_cfg.landmarks)
            .with_world_chart(chart);
            return SceneTransition::Push(Box::new(map));
        }

        // Debug hotkeys
        if input.just_pressed(VirtualKey::F1) {
            self.show_controls = !self.show_controls;
        }
        if input.just_pressed(VirtualKey::F3) {
            self.show_debug = !self.show_debug;
        }
        if input.just_pressed(VirtualKey::F6) {
            self.debug_overlay.hitboxes = !self.debug_overlay.hitboxes;
        }
        if input.just_pressed(VirtualKey::F8) {
            self.debug_overlay.cycle_preset();
            let label = format!("DEBUG OVERLAY: {}", self.debug_overlay.preset_label());
            self.floating_texts.push(FloatingText::new(
                self.player.x,
                self.player.y - 24.0,
                label,
                Palette::TEXT_GOLD,
                1.2,
            ));
        }
        if self.current_part_id != ForestPartId::CastleKeep && input.just_pressed(VirtualKey::F7) {
            let (mx, my) = input.mouse_world_at(self.camera.x, self.camera.y);
            let kinds = [EnemyKind::Sludge, EnemyKind::Skeleton, EnemyKind::Fly, EnemyKind::Worm];
            let kind = kinds[self.spawn_cycle_idx % kinds.len()];
            self.spawn_cycle_idx += 1;
            self.enemies.push(Enemy::new(self.next_enemy_id, kind, mx, my, &self.combat_data));
            self.next_enemy_id += 1;
            self.floating_texts.push(FloatingText::new(
                mx,
                my - 16.0,
                format!("SPAWNED {}", kind.display_name().to_uppercase()),
                Palette::TEXT_GOLD,
                1.5,
            ));
        }

        // Active Fog Traversal Sequence
        if self.traversal_timer > 0.0 {
            self.traversal_timer -= dt;
            if self.traversal_timer <= 0.3 && self.traversal_target.is_some() {
                let target = self.traversal_target.take().unwrap();
                let spawn = self.traversal_spawn;
                self.switch_to_part(target, spawn);
            }
            return SceneTransition::None;
        }

        let stage = self
            .area_config
            .get_part(self.current_part_id)
            .and_then(|p| p.stage_center);
        let in_perspective = self.encounter_camera.orbiting() && stage.is_some();
        let (mouse_world, view_control) = if in_perspective {
            let fresh_mouse = input.mouse_moved
                || input.mouse_left_just_pressed
                || input.mouse_right_just_pressed;
            let fresh = (fresh_mouse && input.mouse_ever_detected)
                .then(|| self.arena_aim(input.mouse_pos));
            let (aim, active) = self.encounter_camera.update_aim(
                fresh, input.mouse_left_held || input.mouse_right_held, dt,
            );
            let lock = stage.filter(|_| self.boss.active() && self.encounter_camera.lock_on())
                .map(|center| self.arena_lock_target(center));
            let pointer = aim.filter(|_| active && input.mouse_ever_detected);
            let aim_active = pointer.is_some() || lock.is_some();
            let mw = pointer.or(lock).or(aim).unwrap_or_else(|| (
                self.player.x + self.player.facing_angle.cos() * 32.0,
                self.player.y + self.player.facing_angle.sin() * 32.0,
            ));
            let yaw = self.arena_yaw();
            (mw, Some((yaw, aim_active)))
        } else {
            (input.mouse_world_at(self.camera.x, self.camera.y), None)
        };
        self.last_mouse_world = mouse_world;

        // 1. Update Player
        self.player.update_with_gear_in_view(
            dt,
            input,
            mouse_world,
            view_control,
            &self.world,
            &mut self.projectiles,
            &mut self.puddles,
            &mut self.hitboxes,
            &mut self.floating_texts,
            &mut self.particles,
            &self.combat_data,
            &mut self.inventory.forge,
        );

        if let Some(center) = stage {
            self.update_arena(dt, center);
        }
        let fighting = self.boss.active();
        // 2. Mage Corpse Siphon (synergy with rotting corpses in Chapel + mob corpses)
        if self.player.equipped_class == Some(ClassKind::Mage) && !self.player.is_dead {
            let mut nearest_corpse: Option<(f32, f32, bool)> = None;
            let mut best_dist_sq = 28.0 * 28.0;

            for enemy in &mut self.enemies {
                if enemy.state == EnemyState::Dead && !enemy.is_corpse_consumed {
                    let dx = self.player.x - enemy.x;
                    let dy = self.player.y - enemy.y;
                    let d2 = dx * dx + dy * dy;
                    if d2 < best_dist_sq {
                        best_dist_sq = d2;
                        nearest_corpse = Some((enemy.x, enemy.y, true));
                    }
                }
            }

            for prop in &self.world.props {
                if prop.sprite_index == PropType::RottingCorpse {
                    let dx = self.player.x - prop.x as f32;
                    let dy = self.player.y - prop.y as f32;
                    let d2 = dx * dx + dy * dy;
                    if d2 < best_dist_sq {
                        best_dist_sq = d2;
                        nearest_corpse = Some((prop.x as f32, prop.y as f32, false));
                    }
                }
            }

            if let Some((cx, cy, is_enemy)) = nearest_corpse {
                if input.action_held(Action::Interact) {
                    self.player.corpse_channel_timer += dt;
                    for _ in 0..2 {
                        self.particles.spawn_spark(cx, cy, 0.0, -10.0);
                    }
                    if self.player.corpse_channel_timer >= self.combat_data.player.corpse_channel_time {
                        self.player.mana = (self.player.mana + self.combat_data.player.corpse_mana_restore).min(self.player.max_mana);
                        self.player.corpse_channel_timer = 0.0;
                        if !is_enemy {
                            self.world.props.retain(|p| {
                                !(p.sprite_index == PropType::RottingCorpse
                                    && p.x == cx as i32
                                    && p.y == cy as i32)
                            });
                        } else if let Some(target) = self.enemies.iter_mut().find(|e| {
                            e.state == EnemyState::Dead
                                && !e.is_corpse_consumed
                                && (e.x - cx).abs() < 1.
                                && (e.y - cy).abs() < 1.
                        }) {
                            target.is_corpse_consumed = true;
                        }
                        self.floating_texts.push(FloatingText::new(
                            self.player.x,
                            self.player.y - 20.0,
                            format!("+{:.0} MANA (SIPHONED)",self.combat_data.player.corpse_mana_restore),
                            Palette::MAGE_PURPLE,
                            1.4,
                        ));
                    }
                } else {
                    self.player.corpse_channel_timer = 0.0;
                }
            } else {
                self.player.corpse_channel_timer = 0.0;
            }
        }

        // 3-6. Shared headless combat step (enemies, contact, broadphase, melee, projectiles, puddles)
        let boss = &mut self.boss;
        crate::game::combat_system::step_combat(
            dt,
            crate::game::combat_system::CombatStepConfig {
                emit_kill_feedback: true,
                use_enemy_contact_radius: false,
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
            |damage, overlaps| {
                stage.is_some_and(|center| boss.hit(center, damage, overlaps))
            },
        );

        use crate::game::particles::CombatTone;
        if let Some(impact) = self.boss.take_impact() {
            self.particles.combat.burst(
                impact.position,
                impact.height,
                None,
                CombatTone::Heart,
                if impact.broken { 21 } else { 9 },
            );
            if impact.broken {
                self.particles.combat.ring(impact.position, 0.2, 11.0, CombatTone::Heart);
            }
        }

        // 7. Souls Death & Bloodstain Loop
        if fighting && self.boss.phase == Phase::Fallen {
            self.encounter_camera.celebrate(self.player.accessibility().reduced_motion);
            if let Some(center) = stage {
                self.present_greatwood_fall(center);
            }
            let reward = self.combat_data.greatwood.soul_reward;
            self.player.souls = self.player.souls.saturating_add(reward);
            self.world_state.unlock(GREATWOOD_SLAIN);
            let ending = EndingKind::resolve(&self.world_state, self.player.corruption().tier());
            self.world_state.advance_quest(KEEP_ENDING, ending.stage());
            self.victory_banner_timer = TextRenderer::ANNOUNCEMENT_DURATION;
            if self.checkpoint(true) {
                self.traversal_prompt_text = format!("+{reward} SOULS");
                self.traversal_prompt_timer = 5.;
            }
        }
        if self.player.is_dead {
            if !self.bloodstain_dropped {
                self.bloodstain_dropped = true;
                self.stain_part = Some(self.current_part_id);
                self.bloodstain = None;
                if self.player.souls > 0 {
                    self.bloodstain = Some(Bloodstain::new(self.player.x, self.player.y, self.player.souls));
                    self.player.souls = 0;
                }
            }
            if self.player.death_timer >= 2.5
                || (self.player.death_timer >= 0.4 && input.just_pressed(VirtualKey::Enter))
            {
                let respawn_pos = self.bonfire.as_ref().map(|b| (b.x, b.y)).unwrap_or((
                    self.world.width as f32 * 0.5,
                    self.world.height as f32 * 0.7,
                ));
                if self.boss.active() {
                    self.boss = Encounter::new(self.combat_data.greatwood);
                    self.encounter_camera = EncounterCamera::default();
                }
                self.projectiles.clear();
                self.puddles.clear();
                self.player.respawn_at(respawn_pos.0, respawn_pos.1);
                self.bloodstain_dropped = false;
                self.respawn_area_enemies();
                self.floating_texts.push(FloatingText::new(
                    self.player.x,
                    self.player.y - 28.0,
                    "RESTORED AT BONFIRE",
                    Palette::BONFIRE_ORANGE,
                    1.5,
                ));
            }
        } else if let Some(stain) = self
            .bloodstain
            .as_ref()
            .filter(|_| self.stain_part == Some(self.current_part_id))
        {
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
            }
        }

        if self.retrieved_souls_banner_timer > 0.0 {
            self.retrieved_souls_banner_timer -= dt;
        }

        // 8. Update Floating Texts, Map Reveal & Landmark Discovery
        self.floating_texts.retain_mut(|ft| ft.update(dt));
        self.map_grid.reveal(self.player.x, self.player.y, 45.0);
        if !self.player.is_dead
            && let Some(part_cfg) = self.area_config.get_part(self.current_part_id)
        {
            for lm in &part_cfg.landmarks {
                let d = (self.player.x - lm.position.0).hypot(self.player.y - lm.position.1);
                if d < 36.0 && !self.discovered_landmarks.iter().any(|n| n == &lm.name) {
                    self.discovered_landmarks.push(lm.name.clone());
                    self.floating_texts.push(FloatingText::new(
                        self.player.x,
                        self.player.y - 34.0,
                        format!("◈ {}", lm.name.to_uppercase()),
                        Palette::TEXT_GOLD,
                        2.4,
                    ));
                }
            }
        }

        // 9. Bonfire Update & Resting
        if let Some(bonfire) = &mut self.bonfire {
            let was_resting = bonfire.is_resting;
            bonfire.update(dt, self.player.x, self.player.y, input, &mut self.particles);
            if !was_resting && bonfire.is_resting {
                self.player.hp = self.player.effective_max_hp();
                self.player.mana = self.player.max_mana;
                self.checkpoint(true);
                self.player.poison_timer = 0.0;
                self.player.acid_timer = 0.0;
                self.respawn_area_enemies();
                self.floating_texts.push(FloatingText::new(
                    self.player.x,
                    self.player.y - 28.0,
                    "RESTED AT BONFIRE - FOES RESPAWNED",
                    Palette::BONFIRE_YELLOW,
                    2.0,
                ));
            }
        }

        // 10. Fog Wall & Gate Proximity Checks
        let part_cfg = self
            .area_config
            .get_part(self.current_part_id)
            .cloned()
            .unwrap_or_else(|| self.area_config.parts[0].clone());

        let mx = mouse_world.0;
        let my = mouse_world.1;
        let clicked = input.mouse_left_just_pressed;
        let pressed_e = input.action_pressed(Action::Interact);
        let interact_key = self.bindings.key(Action::Interact).label();

        // Ground Item Pickups
        let p_pos = (self.player.x, self.player.y);
        for item in &mut self.ground_items {
            if item.collected {
                continue;
            }
            item.pulse_timer += dt * 3.5;
            let dx = p_pos.0 - item.x;
            let dy = p_pos.1 - item.y;
            let dist_sq = dx * dx + dy * dy;

            if dist_sq < 24.0 * 24.0 && !self.player.is_dead {
                let mouse_hover = (mx - item.x).abs() < 16.0 && (my - item.y).abs() < 16.0;
                self.traversal_prompt_timer = 0.2;
                self.traversal_prompt_text = format!("[Click / {interact_key}] Loot: {} (x{})", item.item.name, item.item.count);

                if pressed_e || (clicked && mouse_hover) {
                    if !self.inventory.add_item(item.item.clone()) {
                        self.traversal_prompt_text = "Backpack full".into();
                        break;
                    }
                    item.collected = true;
                    play(SoundCue::Loot);
                    self.floating_texts.push(FloatingText::new(
                        item.x,
                        item.y - 18.0,
                        format!("+{} {}", item.item.count, item.item.name),
                        item.item.rarity.color(),
                        1.8,
                    ));
                    self.player.screen_shake.add(0.12);
                    for _ in 0..12 {
                        self.particles.spawn_spark(item.x, item.y - 4.0, 0.0, -18.0);
                    }
                    break;
                }
            }
        }

        // The forest config supplies gate placement and spawn points, and the graph supplies access.
        for fog in part_cfg.fog_wall.iter().chain(&part_cfg.return_fog_wall) {
            if !self.world_graph.gateway(self.current_part_id.region_id(), fog.target_part.region_id())
                .is_some_and(|edge| edge.is_visible(&self.player.corruption()))
            {
                continue;
            }
            let dx = (self.player.x - fog.x).abs();
            let dy = (self.player.y - fog.y).abs();
            let in_range = dx < (fog.width * 0.5 + 10.0) && dy < 22.0;
            let mouse_hover = (mx - fog.x).abs() < (fog.width * 0.5 + 8.0) && (my - fog.y).abs() < 18.0;

            if in_range && !self.player.is_dead {
                self.traversal_prompt_timer = 0.2;
                match self.gateway_available(fog.target_part.region_id()) {
                    Ok(()) => {
                        self.traversal_prompt_text = format!("[Click / {interact_key}] {}", fog.prompt);
                        if pressed_e || (clicked && mouse_hover) {
                            self.queue_traversal(fog.target_part, fog.target_spawn);
                        }
                    }
                    Err(reason) => self.traversal_prompt_text = reason.into(),
                }
            }
        }

        if input.action_pressed(Action::Rite)
            && self.near_moonroot_passage(&part_cfg)
            && let Some(chapel) = self.area_config.get_part(ForestPartId::Chapel)
            && self.gateway_available(chapel.id.region_id()).is_ok()
        {
            self.queue_traversal(chapel.id, chapel.player_spawn);
        }

        // Return to Ashen Colosseum Gate (in Chapel)
        let keep_exit =
            self.current_part_id == ForestPartId::CastleKeep && self.boss.phase == Phase::Fallen;
        if let Some(col_gate) = part_cfg
            .colosseum_gate
            .filter(|_| self.current_part_id != ForestPartId::CastleKeep || keep_exit)
        {
            let dx = (self.player.x - col_gate.0).abs();
            let dy = (self.player.y - col_gate.1).abs();
            let in_range = dx < 24.0 && dy < 20.0;
            let mouse_hover = (mx - col_gate.0).abs() < 22.0 && (my - col_gate.1).abs() < 18.0;

            if in_range && !self.player.is_dead {
                self.traversal_prompt_timer = 0.2;
                if let Err(reason) = self.gateway_available(ASHEN_COLOSSEUM) {
                    self.traversal_prompt_text = reason.into();
                } else {
                    self.traversal_prompt_text = format!("[Click / {interact_key}] Return to The Ashen Colosseum");
                    if pressed_e || (clicked && mouse_hover) {
                        if !self.checkpoint(false) {
                            return SceneTransition::None;
                        }
                        let mut lobby = super::lobby::LobbyScene::new(World::build(240, 160));
                        lobby.player.souls = self.player.souls;
                        lobby.player.set_class(self.player.equipped_class);
                        return SceneTransition::Switch(Box::new(lobby));
                    }
                }
            }
        }

        if self.traversal_prompt_timer > 0.0 {
            self.traversal_prompt_timer -= dt;
        }

        // Ambient particles spawn
        let mut rng = rand::rng();
        match self.current_part_id {
            ForestPartId::Chapel => {
                if rng.random_range(0..10) < 3 {
                    let rx = rng.random_range(20.0..(self.world.width as f32 - 20.0));
                    let ry = rng.random_range(20.0..(self.world.height as f32 - 20.0));
                    self.particles.spawn_ash(rx, ry);
                }
            }
            ForestPartId::AutumnWoods => {
                if rng.random_range(0..10) < 4 {
                    let rx = rng.random_range(10.0..(self.world.width as f32 - 10.0));
                    let ry = rng.random_range(0.0..(self.world.height as f32 * 0.4));
                    self.particles.spawn_leaf(rx, ry);
                }
            }
            ForestPartId::DeepForest => {
                if rng.random_range(0..10) < 4 {
                    let rx = rng.random_range(20.0..(self.world.width as f32 - 20.0));
                    let ry = rng.random_range(20.0..(self.world.height as f32 - 20.0));
                    self.particles.spawn_spore(rx, ry);
                }
            }
            ForestPartId::CastleKeep => {
                if rng.random_range(0..10) < 3 {
                    let rx = rng.random_range(40.0..(self.world.width as f32 - 40.0));
                    let ry = rng.random_range(40.0..(self.world.height as f32 - 40.0));
                    self.particles.spawn_ember(rx, ry, 0.0, -8.0, 1.4);
                }
            }
        }

        self.particles.update(dt);
        let (shake_ox, shake_oy) = self.player.shake_offset(self.time);
        // Keep the exploration reference tracking during the transition so
        // the return reaches the current player, including after moving in the arena.
        self.camera.follow(self.player.x + shake_ox, self.player.y + shake_oy);
        self.camera.update(dt);

        if self.area_banner_timer > 0.0 {
            self.area_banner_timer -= dt;
        }
        self.victory_banner_timer = if input.just_pressed(VirtualKey::Enter) {
            0.0
        } else {
            (self.victory_banner_timer - dt).max(0.0)
        };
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
        self.extract_native_world(bank, ui, list)
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, bank: &SpriteBank) {
        let part_cfg = self
            .area_config
            .get_part(self.current_part_id)
            .unwrap_or(&self.area_config.parts[0]);

        if let Some(center) = part_cfg.stage_center.filter(|_| self.encounter_camera.orbiting()) {
            // Both projections nearly agree at the low end of the tilt. Blend their lighting
            // and scenery there so switching paths does not flash a different scene.
            let t = (self.encounter_camera.blend() / 0.16).clamp(0.0, 1.0);
            if t < 1.0 {
                self.render_exploration(fb, bank, part_cfg);
                let mut arena = self.transition_fb.borrow_mut();
                if (arena.width, arena.height) != (fb.width, fb.height) {
                    arena.resize(fb.width, fb.height);
                }
                arena.clear(Color::BLACK);
                self.render_perspective(&mut arena, bank, center);
                fb.blend_world(&arena, t * t * (3.0 - 2.0 * t));
            } else {
                self.render_perspective(fb, bank, center);
                self.draw_arena_text(fb);
            }
        } else {
            self.render_exploration(fb, bank, part_cfg);
        }
        self.draw_victory_banner(fb);
        self.render_ui(ui, part_cfg);
    }
}

impl ForestScene {
    fn render_perspective(&self, fb: &mut Framebuffer, bank: &SpriteBank, center: (f32, f32)) {
        let mut scratch = self.arena_scratch.borrow_mut();
        let target = if self.post_process.use_quadrants {
            fb.begin_detail()
        } else {
            &mut *fb
        };
        self.render_arena(target, bank, center, &mut scratch);
        if self.post_process.enable_dither {
            PostProcessor::apply_film_grain(target, 0);
        }
        let vig = if self.post_process.vignette_strength > 0.0 {
            0.26f32.min(self.post_process.vignette_strength)
        } else {
            0.0
        };
        if vig > 0.0 {
            PostProcessor::apply_vignette_cached(target, vig, &mut scratch.post);
        }
        if self.post_process.use_quadrants {
            fb.resolve_detail();
        }
    }

    fn exploration_lights(
        &self,
        part_cfg: &ForestPartConfig,
        lights: &mut Vec<crate::engine::lighting::PointLight>,
    ) {
        if let Some(bonfire) = &self.bonfire {
            lights.push(bonfire.get_light());
        }
        lights.push(crate::engine::lighting::PointLight {
            x: self.player.x,
            y: self.player.y - 10.0,
            radius: 52.0,
            intensity: 0.72,
            color: Color::rgb(205, 220, 245),
            flicker_amount: 0.02,
        });
        lights.extend_from_slice(&self.world.torch_lights);
        if let Some((x, y)) = part_cfg.stage_center {
            lights.push(crate::engine::lighting::PointLight {
                x,
                y: y - 48.,
                radius: 95.,
                intensity: 0.65,
                color: Color::rgb(216, 172, 128),
                flicker_amount: 0.025,
            });
        }
        for item in &self.ground_items {
            if !item.collected {
                lights.push(crate::engine::lighting::PointLight {
                    x: item.x,
                    y: item.y,
                    radius: 22.0,
                    intensity: 0.70,
                    color: item.item.rarity.color(),
                    flicker_amount: 0.04,
                });
            }
        }
    }

    fn scenery_alpha(
        &self,
        sprite: &crate::assets::sprites::Sprite,
        prop: &crate::game::world::PropInstance,
    ) -> u8 {
        use crate::game::world::PropType;
        let covers = |x, y| sprite.occludes_standing_entity(prop.x, prop.y, prop.base_y, x, y);
        if covers(self.player.x, self.player.y) {
            return 118;
        }
        let foliage = matches!(
            prop.sprite_index,
            PropType::AutumnTree | PropType::GnarledTree
        );
        if foliage
            && self.enemies.iter().any(|enemy| {
                let dx = enemy.x - self.player.x;
                let dy = enemy.y - self.player.y;
                enemy.state != EnemyState::Dead
                    && dx * dx + dy * dy < 56.0 * 56.0
                    && covers(enemy.x, enemy.y - enemy.z)
            })
        {
            return 118;
        }
        255
    }

    fn render_exploration(
        &self,
        fb: &mut Framebuffer,
        bank: &SpriteBank,
        part_cfg: &ForestPartConfig,
    ) {
        let cam_x = self.camera.x.round() as i32;
        let cam_y = self.camera.y.round() as i32;

        // Build lights early so entities receive a 1 px Fresnel-style rim highlight
        // facing the nearest torch, bonfire, or soul orb.
        let mut all_lights = Vec::with_capacity(4 + self.world.torch_lights.len());
        self.exploration_lights(part_cfg, &mut all_lights);

        // Distant scenery scrolls at subpixel precision while nearby ground remains
        // aligned with the top-down sprites and their shadows.
        use crate::game::world::terrain::{HORIZON_BORDER, next_area_horizon_pixel};
        self.world.draw_ground(fb, cam_x, cam_y);
        let ww = self.world.width as i32;
        let wh = self.world.height as i32;
        let base_x = self.camera.x.floor() as i32;
        let base_y = self.camera.y.floor() as i32;
        let frac_x = self.camera.x - base_x as f32;
        let frac_y = self.camera.y - base_y as f32;
        let sample = |wx: i32, wy: i32| {
            if (0..ww).contains(&wx) && (0..wh).contains(&wy) {
                self.world.ground_pixels[wy as usize * self.world.width + wx as usize]
            } else {
                next_area_horizon_pixel(self.current_part_id, wx, wy, ww, wh)
            }
        };
        let mut glows = Vec::new();
        for (sy, row) in fb.pixels.chunks_exact_mut(fb.width).enumerate() {
            let wy = cam_y + sy as i32;
            let y_border = !(HORIZON_BORDER..wh - HORIZON_BORDER).contains(&wy);
            if !y_border && cam_x >= HORIZON_BORDER && cam_x + row.len() as i32 <= ww - HORIZON_BORDER {
                continue;
            }
            for (sx, pixel) in row.iter_mut().enumerate() {
                let wx = cam_x + sx as i32;
                if y_border || !(HORIZON_BORDER..ww - HORIZON_BORDER).contains(&wx) {
                    let x = base_x + sx as i32;
                    let y = base_y + sy as i32;
                    let top = sample(x, y).lerp(sample(x + 1, y), frac_x);
                    let bottom = sample(x, y + 1).lerp(sample(x + 1, y + 1), frac_x);
                    *pixel = top.lerp(bottom, frac_y);
                    glows.push((sy * fb.width + sx, *pixel));
                }
            }
        }

        // 2. Draw Bloodstain
        if let Some(stain) = self
            .bloodstain
            .as_ref()
            .filter(|_| self.stain_part == Some(self.current_part_id))
        {
            stain.draw(fb, cam_x, cam_y, self.time);
        }

        // 3. Draw Bonfire (UI prompt drawn after detail resolve so text stays crisp)
        if let Some(bonfire) = &self.bonfire {
            bonfire.draw(fb, bank, cam_x, cam_y);
        }
        if let Some((x, y)) = self.moonroot_passage(part_cfg) {
            let x = x.round() as i32 - cam_x;
            let y = y.round() as i32 - cam_y;
            let violet = Color::rgb(164, 111, 209);
            fb.draw_line(x - 6, y, x, y - 4, violet);
            fb.draw_line(x, y - 4, x + 6, y, violet);
            fb.draw_line(x + 6, y, x, y + 4, violet);
            fb.draw_line(x, y + 4, x - 6, y, violet);
        }

        // 4. Draw Hazard Puddles
        for puddle in &self.puddles {
            puddle.draw(fb, cam_x, cam_y, self.time);
        }

        // 4b. Draw Ground Item Pickups (emissive glowing soul orbs)
        for item in &self.ground_items {
            if item.collected {
                continue;
            }
            let sx = (item.x - self.camera.x).round() as i32;
            let sy = (item.y - self.camera.y).round() as i32;

            if sx < -10 || sx > fb.width as i32 + 10 || sy < -10 || sy > fb.height as i32 + 10 {
                continue;
            }

            // Contact shadow
            fb.draw_ellipse(sx, sy + 2, 4, 2, Color::rgba(0, 0, 0, 120));

            // Pulsing ethereal halo
            let pulse = (item.pulse_timer * 3.5).sin() * 0.3 + 0.7;
            let col = item.item.rarity.color();
            let alpha = (36.0 * pulse) as u8;
            fb.draw_circle(sx, sy, 6, Color::rgba(col.r, col.g, col.b, alpha), false);

            // Shimmering star core (emissive so it shines & blooms brightly through darkness)
            for (ox, oy, c) in [
                (0, 0, Color::WHITE),
                (-1, 0, col),
                (1, 0, col),
                (0, -1, col),
                (0, 1, col),
            ] {
                let (px, py) = (sx + ox, sy + oy);
                if fb.in_bounds(px, py) {
                    fb.set_pixel(px, py, c);
                    glows.push((py as usize * fb.width + px as usize, c));
                }
            }
        }

        // 5. Y-Sorted Render Entities (Corpses, Props, Fog Gates, Enemies, Player)
        enum RenderItem<'a> {
            Prop(&'a crate::game::world::PropInstance),
            FogGate(f32, f32),
            Enemy(&'a Enemy),
            Player,
            Boss,
        }

        let mut render_queue = Vec::with_capacity(self.world.props.len() + self.enemies.len() + 4);
        for p in &self.world.props {
            render_queue.push((p.base_y, RenderItem::Prop(p)));
        }
        if let Some((x, y)) = part_cfg.colosseum_gate.filter(|_| {
            part_cfg.stage_center.is_none() || self.boss.phase == Phase::Fallen
        }) {
            render_queue.push((y.round() as i32, RenderItem::FogGate(x, y)));
        }
        if let Some(fog) = &part_cfg.fog_wall {
            render_queue.push((fog.y.round() as i32, RenderItem::FogGate(fog.x, fog.y)));
        }
        if let Some(ret_fog) = &part_cfg.return_fog_wall {
            render_queue.push((ret_fog.y.round() as i32, RenderItem::FogGate(ret_fog.x, ret_fog.y)));
        }
        for e in &self.enemies {
            render_queue.push((e.y.round() as i32, RenderItem::Enemy(e)));
        }
        render_queue.push((self.player.y.round() as i32, RenderItem::Player));
        if let Some(center) = part_cfg.stage_center {
            render_queue.push((center.1 as i32, RenderItem::Boss));
        }
        render_queue.sort_by_key(|k| k.0);

        let mut rim_buf = Vec::new();
        let banner_frame = (self.time * 2.0) as usize;
        for (_, item) in render_queue {
            match item {
                RenderItem::Prop(p) => {
                    let sprite = self.world.get_prop_sprite(bank, p, banner_frame);
                    let sx = p.x - cam_x;
                    let sy = p.y - cam_y;
                    let alpha = self.scenery_alpha(sprite, p);
                    sprite.draw_soft_edge_alpha(fb, sx, sy, false, alpha);
                }
                RenderItem::FogGate(gx, gy) => {
                    let gate_left = gx.round() as i32 - cam_x - FOG_GATE_HALF_W;
                    let gate_top = gy.round() as i32 - cam_y - FOG_GATE_BASE_Y;
                    self.draw_shimmering_fog_wall(fb, gx, gy, cam_x, cam_y);
                    bank.fog_wall_gate.draw_soft_edge(fb, gate_left, gate_top, false);
                }
                RenderItem::Enemy(e) => {
                    let rim = if e.state != EnemyState::Dead {
                        crate::engine::lighting::nearest_light_rim(&all_lights, e.x, e.y - 8.0)
                    } else {
                        None
                    };
                    if let Some(rim_info) = rim {
                        let bounds = (
                            e.x.round() as i32 - cam_x - 20,
                            e.y.round() as i32 - cam_y - 30,
                            40,
                            36,
                        );
                        crate::assets::sprites::snapshot_fb_region(
                            fb, bounds.0, bounds.1, bounds.2, bounds.3, &mut rim_buf,
                        );
                        e.draw_with_glows(fb, bank, cam_x, cam_y, &mut glows);
                        crate::assets::sprites::apply_entity_rim(fb, &rim_buf, bounds, rim_info);
                    } else {
                        e.draw_with_glows(fb, bank, cam_x, cam_y, &mut glows);
                    }
                }
                RenderItem::Boss => {
                    let (x, y) = part_cfg.stage_center.unwrap();
                    self.draw_tree(fb, x - cam_x as f32, y - cam_y as f32, 1., &mut glows);
                }
                RenderItem::Player => {
                    // Use non-self torch/bonfire lights for the player's directional rim highlight.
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
            }
        }

        // 6. Draw Projectiles
        for proj in &self.projectiles {
            proj.draw(fb, cam_x, cam_y);
        }

        // 7. Draw Ambient Particles
        self.particles.draw(fb, cam_x, cam_y);

        if let Some(idx) = self.locked_enemy
            && let Some(target) = self.enemies.get(idx)
            && target.state != EnemyState::Dead
        {
            let tx = target.x.round() as i32 - cam_x;
            let ty = (target.y - target.z - 26.0).round() as i32 - cam_y;
            let reticle = Palette::TEXT_GOLD;
            fb.set_pixel(tx, ty - 2, reticle);
            fb.set_pixel(tx - 2, ty, reticle);
            fb.set_pixel(tx + 2, ty, reticle);
            fb.set_pixel(tx, ty + 2, reticle);
            if self.player.accessibility().colorblind_signals {
                fb.draw_line(tx - 3, ty, tx + 3, ty, reticle);
                fb.draw_line(tx, ty - 3, tx, ty + 3, reticle);
            }
        }

        let mut shadow_casters = self.world.get_shadow_casters();
        shadow_casters.push(self.player.get_shadow_caster());
        for enemy in &self.enemies {
            if enemy.state != EnemyState::Dead {
                shadow_casters.push(enemy.get_shadow_caster());
            }
        }

        // 8. Light the world at the selected software sampling density.
        glows.append(&mut fb.emissive_marks);
        super::render_fx::apply_exploration_fx(
            fb,
            super::render_fx::ExplorationFxParams {
                ambient: self.lighting.ambient,
                bonfire_light: self.bonfire.as_ref().map(|b| b.get_light()),
                lights: &all_lights,
                shadow_casters: &shadow_casters,
                glows: &glows,
                cam_x,
                cam_y,
                time: self.time,
                fog_time: (self.current_part_id == ForestPartId::DeepForest && self.post_process.use_quadrants)
                    .then_some(if self.player.accessibility().reduced_motion { 0.0 } else { self.time }),
                traversal_whiteout_alpha: self.traversal_flash_alpha(),
                vignette_strength: 0.38,
                config: self.post_process,
            },
            &mut self.fx_scratch.borrow_mut(),
        );

        // 9. Crisp Logical Overlays (Bonfire Prompt, Floating Texts, Debug Hitboxes)
        self.particles.combat.draw_exploration(fb, (cam_x, cam_y), self.player.accessibility().reduced_motion);
        if let Some(bonfire) = &self.bonfire {
            bonfire.draw_ui(fb, cam_x, cam_y, self.player.x, self.player.y, &self.bindings.key(Action::Interact).label());
        }
        for ft in &self.floating_texts {
            ft.draw(fb, cam_x, cam_y);
        }

        if self.debug_overlay.any_active() {
            let mut extra_lights = [(0.0f32, 0.0f32, 0.0f32); 1];
            let extra = if let Some(b) = &self.bonfire {
                extra_lights[0] = (b.x, b.y, 92.0);
                &extra_lights[..]
            } else {
                &[]
            };
            crate::game::debug_overlay::draw_world_overlays(
                fb,
                (cam_x, cam_y),
                self.debug_overlay,
                &self.world,
                &self.player,
                &self.enemies,
                extra,
            );
        }
    }

    fn draw_victory_banner(&self, fb: &mut Framebuffer) {
        TextRenderer::draw_announcement(
            fb,
            "Enemy felled",
            Palette::TEXT_GOLD,
            self.victory_banner_timer,
        );
    }

    fn draw_shimmering_fog_wall(
        &self,
        fb: &mut Framebuffer,
        fx: f32,
        fy: f32,
        cam_x: i32,
        cam_y: i32,
    ) {
        let distance = (self.player.x - fx).hypot(self.player.y - fy);
        let visibility = ((58.0 - distance) / 24.0).clamp(0.0, 1.0);
        if visibility == 0.0 {
            return;
        }
        let time = self.time;
        let gate_left = fx.round() as i32 - cam_x - FOG_GATE_HALF_W;
        let gate_top = fy.round() as i32 - cam_y - FOG_GATE_BASE_Y;
        let half_inner = (FOG_GATE_INNER_RIGHT - FOG_GATE_INNER_LEFT) as f32 * 0.5;
        let inner_mid = (FOG_GATE_INNER_LEFT + FOG_GATE_INNER_RIGHT) as f32 * 0.5;

        for lx in FOG_GATE_INNER_LEFT..=FOG_GATE_INNER_RIGHT {
            let x = gate_left + lx;
            if x < 0 || x >= fb.width as i32 {
                continue;
            }
            let top_ly = fog_gate_inner_top(lx);
            let span = (FOG_GATE_BASE_Y - top_ly).max(1) as f32;
            let dx_norm = ((lx as f32 - inner_mid) / half_inner).abs();
            let edge_alpha = (1.0 - dx_norm * dx_norm * 0.55).max(0.0);

            for ly in top_ly..=FOG_GATE_BASE_Y {
                let y = gate_top + ly;
                if y < 0 || y >= fb.height as i32 {
                    continue;
                }
                let dy_norm = (ly - top_ly) as f32 / span;
                // Subtle slate backing inside the arch opening keeps the mist readable over any ground.
                let backing_a = (visibility * 96.0 * edge_alpha) as u8;
                fb.set_pixel_blend(x, y, Color::rgba(24, 34, 50, backing_a));

                // Smooth continuous multi-octave sine mist (no hard modulo stripes).
                let fx_f = x as f32;
                let fy_f = y as f32;
                let w1 = (fy_f * 0.22 + time * 2.6 + (fx_f * 0.14).sin() * 1.4).sin() * 0.5 + 0.5;
                let w2 = (fx_f * 0.28 - time * 1.9 + (fy_f * 0.17).cos() * 1.2).cos() * 0.5 + 0.5;
                let w3 = ((fx_f * 0.11 + fy_f * 0.19) + time * 1.3).sin() * 0.5 + 0.5;
                let density = (w1 * 0.44 + w2 * 0.34 + w3 * 0.22).powf(1.2);
                let shimmer = 0.78 + 0.22 * (time * 2.4 + fy_f * 0.16).sin();
                let a = (visibility
                    * edge_alpha
                    * shimmer
                    * (0.48 + dy_norm * 0.34)
                    * (95.0 + density * 125.0))
                    .clamp(0.0, 225.0) as u8;

                if a > 0 {
                    let base_mist = Color::rgb(92, 128, 168).lerp(Color::rgb(228, 242, 255), density);
                    fb.set_pixel_blend(x, y, Color::rgba(base_mist.r, base_mist.g, base_mist.b, a));
                }
            }
        }
    }

    fn render_ui(&self, ui: &mut UiCanvas, part_cfg: &ForestPartConfig) {
        let cols = ui.cols;
        let rows = ui.rows;
        let hud_bg = Some(Color::rgb(14, 16, 22));

        if self.boss.active() && let Some((cue, ink)) = self.boss.presentation_callout() {
            ui.print_centered(2, cue, ink, hud_bg);
        }
        if self.show_debug{
            ui.print(2,rows.saturating_sub(7),&format!("({:.0}, {:.0})  mobs {}  shots {}",self.player.x,self.player.y,self.enemies.len(),self.projectiles.len()),Palette::TEXT_MUTED,hud_bg);
        }
        // Area Title Banner (Centred at Top)
        if self.area_banner_timer > 0.0 {
            let title = part_cfg.name.to_uppercase();
            let sub = &part_cfg.subtitle;
            let fade = self.area_banner_timer.min(1.0);
            let ink = Palette::TEXT_MUTED.lerp(Palette::TEXT_BRIGHT, fade);
            ui.print_centered(2, &title, ink, hud_bg);
            ui.print_centered(3, sub, Palette::TEXT_MUTED, hud_bg);
        }

        let key = |action| self.bindings.key(action).label();
        super::combat_hud::draw_player(ui, &self.player, &key(Action::TogglePace));
        super::combat_hud::draw_durability(ui, self.inventory.forge);
        super::combat_hud::draw_loadout(ui, &self.player, &self.inventory);
        super::combat_hud::draw_region(ui, &part_cfg.name);

        // Retrieved Souls Banner
        if self.retrieved_souls_banner_timer > 0.0 {
            let msg = format!("✦ +{} SOULS RETRIEVED ✦", self.retrieved_souls_amount);
            let mx = (cols.saturating_sub(msg.len())) / 2;
            ui.print(mx, 5, &msg, Palette::TEXT_GOLD, Some(Color::rgb(20, 18, 12)));
        }

        if self.player.is_dead {
            super::combat_hud::draw_death_notice(ui, self.player.death_timer);
        } else if self.victory_banner_timer > 0.0
            && let Some(ending) = self.world_state.quest_stage(KEEP_ENDING).and_then(EndingKind::from_stage)
        {
            super::combat_hud::draw_victory(ui, ending.title(), ending.epilogue());
        }

        if self.can_open_rite() {
            ui.print_centered(rows.saturating_sub(6), &format!("[{}] Bonfire rite", key(Action::Rite)), Palette::TEXT_GOLD, hud_bg);
        } else if self.near_moonroot_passage(part_cfg) {
            let prompt = self.gateway_available(ForestPartId::Chapel.region_id())
                .err()
                .map_or_else(|| format!("[{}] Take the Moonroot passage to the Chapel", key(Action::Rite)), str::to_owned);
            ui.print_centered(rows.saturating_sub(6), &prompt, Palette::TEXT_GOLD, hud_bg);
        }

        // Traversal / Interaction Prompt
        if self.traversal_prompt_timer > 0.0 {
            let px = (cols.saturating_sub(crate::ui::text_width(&self.traversal_prompt_text))) / 2;
            let py = rows.saturating_sub(5);
            ui.print(
                px,
                py,
                &self.traversal_prompt_text,
                Palette::TEXT_BRIGHT,
                Some(Palette::UI_PANEL_BG),
            );
        }

        // Bottom Controls Hint Bar
        if self.show_controls {
            let movement = self.bindings.movement_label();
            let hint = if self.boss.active() {
                let turn = format!("{}/{}", key(Action::MoveLeft), key(Action::MoveRight));
                if self.boss.exposed() {
                    format!("Strike the exposed heart  ·  Mouse / {turn} turn  ·  Watch for double root, stomp & sweep  ·  [F1] Hide")
                } else {
                    format!("Break the 3 sacs  ·  Mouse / {turn} turn  ·  Dodge stomp & hand sweep ({})  ·  [F1] Hide", key(Action::Roll))
                }
            } else if self.controls_hint_timer > 0.0 {
                match self.player.equipped_class {
                    Some(ClassKind::Knight) => {
                        format!("Hold RMB facing the attacker to block. {} rolls through the blow. [F1] Hide", key(Action::Roll))
                    }
                    Some(ClassKind::Hunter) => {
                        "Aim at a flying foe and press RMB to fire a high shot. [F1] Hide".into()
                    }
                    Some(ClassKind::Mage) => {
                        format!("Hold {} near a corpse to siphon mana. {} rolls away from danger. [F1] Hide", key(Action::Interact), key(Action::Roll))
                    }
                    _ => format!("Move with {movement} and press {} to dodge. [F1] Hide", key(Action::Roll)),
                }
            } else {
                format!("[{movement}] Move  [{}] Walk/Run  [{}] Swap Pace  [Mouse] Aim  [LMB] Attack  [RMB] Skill  [{}] Roll  [{}] Interact  [{}] Map  [{}] Pack  [Esc] Pause",
                    key(Action::TogglePace), key(Action::Sprint), key(Action::Roll), key(Action::Interact), key(Action::Map), key(Action::Backpack))
            };
            let cy = rows.saturating_sub(2);
            for (offset, line) in crate::ui::word_wrap(&hint, cols.saturating_sub(4)).iter().enumerate() {
                ui.print(
                    2,
                    cy + offset,
                    line,
                    Palette::TEXT_BRIGHT,
                    super::combat_hud::PLATE,
                );
            }
        }

        // Pause Menu Panel
        if self.boss.active() {
            self.draw_greatwood_health(ui);
        }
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
    }

    fn draw_greatwood_health(&self, ui: &mut UiCanvas) {
        let width = (ui.cols / 2).clamp(28, 74);
        let left = ui.cols.saturating_sub(width) / 2;
        let row = ui.rows.saturating_sub(4);
        let (health, trail) = self.boss.health();
        let fill = if self.boss.exposed() { Color::rgb(229, 118, 75) } else { Color::rgb(190, 62, 80) };
        let title = if let Some(cue) = self.boss.telegraph_callout() {
            format!("◈ BLIGHTED GREATWOOD  —  {} ◈", cue)
        } else {
            "◈ BLIGHTED GREATWOOD ◈".to_string()
        };
        ui.print_centered(row.saturating_sub(1), &title, Palette::TEXT_GOLD, super::combat_hud::PLATE);
        let weak_points = self.boss.weak_point_label(self.encounter_camera.lock_on());
        ui.print_centered(row.saturating_sub(2), &weak_points, Color::rgb(166, 226, 201), super::combat_hud::PLATE);
        super::combat_hud::draw_meter(ui, left, row, width, health, trail, fill);
    }
}

#[cfg(all(test, feature = "gpu"))]
#[derive(Clone, Copy)]
pub(crate) enum CombatFixture {
    Entrance,
    RootWarning,
    RootImpact,
    PodImpact,
    Sweep,
    Stomp,
    Exposed,
    Deflect,
    Dissolving,
}

#[cfg(test)]
mod exploration_tests {
    use super::*;

    #[test]
    fn accessibility_scales_exploration_flash_and_shake_and_labels_status() {
        let mut scene = ForestScene::new(None, ForestPartId::Chapel, 0);
        scene.traversal_timer = 0.3;
        scene.player.screen_shake.add(1.0);
        scene.player.poison_timer = 1.0;
        scene.player.acid_timer = 1.0;
        let mut settings = UserSettings::default();
        settings.accessibility.screen_shake_scale = 0.25;
        settings.accessibility.flash_intensity = 0.5;
        settings.accessibility.colorblind_signals = true;
        settings.accessibility.wide_hud = true;
        scene.set_user_settings(&settings);
        assert_eq!(scene.traversal_flash_alpha(), 110);
        assert_eq!(scene.player.shake_offset(0.0), (0.0, 1.5));
        let mut ui = UiCanvas::new(120, 40);
        super::super::combat_hud::draw_player(&mut ui, &scene.player, "R");
        let status: String = ui.cells[480..600].iter().map(|cell| cell.map_or(' ', |cell| cell.ch)).collect();
        assert!(status.contains("[P] Poison"));
        assert!(status.contains("[A] Acid"));
        assert_eq!(ui.get_cell(37, 2).unwrap().ch, '╴');

        settings.accessibility.reduced_motion = true;
        scene.set_user_settings(&settings);
        assert_eq!(scene.traversal_flash_alpha(), 0);
        assert_eq!(scene.player.shake_offset(0.0), (0.0, 0.0));
    }

    #[test]
    fn moonroot_shortcut_needs_blight_and_the_compact_before_traversing() {
        let bank = SpriteBank::build();
        let mut scene = ForestScene::new(None, ForestPartId::DeepForest, 0);
        scene.enemies.clear();
        let part = scene.area_config.get_part(ForestPartId::DeepForest).unwrap().clone();
        let landmark = part.landmarks.iter().find(|landmark| landmark.name == "Moonroot Pools").unwrap();
        (scene.player.x, scene.player.y) = landmark.position;
        let mut interact = InputState::new();
        interact.press_key_for_test(VirtualKey::Char('v'));
        scene.update(1.0 / 60.0, &interact, &bank);
        assert!(scene.moonroot_passage(&part).is_none());
        assert!(scene.traversal_target.is_none());

        let mut corruption = CorruptionState::default();
        corruption.gain(50.0);
        scene.player.set_corruption(corruption);
        scene.update(1.0 / 60.0, &interact, &bank);
        assert!(scene.moonroot_passage(&part).is_some());
        assert!(scene.traversal_target.is_none());
        scene.world_state.unlock("vesper_compact");

        scene.update(1.0 / 60.0, &interact, &bank);
        assert_eq!(scene.traversal_target, Some(ForestPartId::Chapel));
        for _ in 0..40 {
            scene.update(1.0 / 60.0, &InputState::new(), &bank);
        }
        assert_eq!(scene.current_part_id, ForestPartId::Chapel);
        assert!(scene.world_state.discovered_regions.iter().any(|region| region == "desecrated_chapel"));
        assert!(scene.ground_items.iter().all(|item| !item.collected));
    }

    #[test]
    fn a_hidden_fog_door_only_traverses_on_approach() {
        let bank = SpriteBank::build();
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::Chapel, 0);
        let fog = scene.area_config.get_part(ForestPartId::Chapel).unwrap().fog_wall.clone().unwrap();
        let mut interact = InputState::new();
        interact.press_key_for_test(VirtualKey::E);
        scene.update(1. / 60., &interact, &bank);
        assert!(scene.traversal_target.is_none());
        scene.player.x = fog.x;
        scene.player.y = fog.y + 12.;
        scene.update(1. / 60., &interact, &bank);
        assert_eq!(scene.traversal_target, Some(fog.target_part));
        for _ in 0..40 {
            scene.update(1. / 60., &InputState::new(), &bank);
        }
        assert_eq!(scene.current_part_id, fog.target_part);
    }

    #[test]
    fn fog_wall_mist_fits_flush_inside_gate_arch() {
        let bank = SpriteBank::build();
        let gate = &bank.fog_wall_gate;
        assert_eq!((gate.width, gate.height), (38, 36));
        for lx in FOG_GATE_INNER_LEFT..=FOG_GATE_INNER_RIGHT {
            let top_ly = fog_gate_inner_top(lx);
            // The pixel directly above the opening must be opaque lintel stone.
            assert!(
                gate.pixels[(top_ly - 1) as usize * gate.width + lx as usize].a > 0,
                "missing lintel stone directly above mist at lx={lx}, ly={}",
                top_ly - 1
            );
            // Every pixel inside the opening must be transparent doorway space.
            for ly in top_ly..=FOG_GATE_BASE_Y {
                assert_eq!(
                    gate.pixels[ly as usize * gate.width + lx as usize].a,
                    0,
                    "fog mist overlaps gate stonework at lx={lx}, ly={ly}"
                );
            }
        }
        // Left & right pillar inner faces must immediately bound the mist.
        assert!(gate.pixels[20 * gate.width + (FOG_GATE_INNER_LEFT - 1) as usize].a > 0);
        assert!(gate.pixels[20 * gate.width + (FOG_GATE_INNER_RIGHT + 1) as usize].a > 0);

        // Rendering a fog wall at a gate paints mist strictly inside the opening.
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::Chapel, 0);
        scene.player.x = 60.0;
        scene.player.y = 50.0;
        let mut fb = Framebuffer::new(120, 80);
        fb.clear(Color::BLACK);
        scene.draw_shimmering_fog_wall(&mut fb, 60.0, 50.0, 0, 0);
        let gate_left = 60 - FOG_GATE_HALF_W;
        let gate_top = 50 - FOG_GATE_BASE_Y;
        let mut painted = 0;
        for y in 0..fb.height as i32 {
            for x in 0..fb.width as i32 {
                if fb.pixels[y as usize * fb.width + x as usize] != Color::BLACK {
                    let lx = x - gate_left;
                    let ly = y - gate_top;
                    assert!(
                        (FOG_GATE_INNER_LEFT..=FOG_GATE_INNER_RIGHT).contains(&lx),
                        "mist spilled horizontally outside gate at lx={lx}"
                    );
                    assert!(
                        ly >= fog_gate_inner_top(lx) && ly <= FOG_GATE_BASE_Y,
                        "mist spilled vertically outside arch at lx={lx}, ly={ly}"
                    );
                    painted += 1;
                }
            }
        }
        assert!(painted > 200, "expected substantial mist fill inside gate opening");
    }

    #[test]
    fn map_edges_show_next_area_silhouettes_instead_of_void_black() {
        let config = ForestAreaConfig::load();
        let mut avg_colors = Vec::new();
        for part in &config.parts {
            let world = World::build_forest_part(part);
            let mut black_border = 0usize;
            let mut border_count = 0usize;
            let (mut sum_r, mut sum_g, mut sum_b) = (0u64, 0u64, 0u64);
            for y in 0..world.height {
                for x in 0..world.width {
                    if x < 14 || x >= world.width - 14 || y < 14 || y >= world.height - 14 {
                        let c = world.ground_pixels[y * world.width + x];
                        if c == Palette::VOID_BLACK {
                            black_border += 1;
                        }
                        sum_r += u64::from(c.r);
                        sum_g += u64::from(c.g);
                        sum_b += u64::from(c.b);
                        border_count += 1;
                    }
                }
            }
            assert_eq!(black_border, 0, "{} border still has VOID_BLACK pixels", part.name);
            avg_colors.push((
                part.id,
                sum_r / border_count as u64,
                sum_g / border_count as u64,
                sum_b / border_count as u64,
            ));
        }
        // Adjacent areas must have distinct next-area silhouette palettes.
        for pair in avg_colors.windows(2) {
            let diff = pair[0].1.abs_diff(pair[1].1)
                + pair[0].2.abs_diff(pair[1].2)
                + pair[0].3.abs_diff(pair[1].3);
            assert!(diff > 20, "expected distinct silhouette tones between {:?} and {:?}", pair[0].0, pair[1].0);
        }
    }
}
