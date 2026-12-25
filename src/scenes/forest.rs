mod arena;
mod checkpoint;
use arena::{Encounter, Phase};
use super::backpack::BackpackScene;
use super::map::MapScene;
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
use crate::engine::text::TextRenderer;
use crate::game::bonfire::Bonfire;
use crate::game::camera::Camera;
use crate::game::classes::ClassKind;
use crate::game::combat::{
    Bloodstain, CombatData, FloatingText, HazardPuddle, HeightBand, Hitbox,
    SpatialHash, StatusEffectKind,
};
use crate::game::enemy::{Enemy, EnemyKind, EnemyState};
use crate::game::inventory::{GroundItem, Inventory};
use crate::game::map::MapGrid;
use crate::game::particles::ParticleSystem;
use crate::game::player::Player;
use crate::game::world::{
    ForestAreaConfig, ForestPartConfig, ForestPartId, PropType, World,
};
use crate::ui::canvas::PanelStyle;
use crate::ui::layout::Rect;
use crate::ui::UiCanvas;
use rand::RngExt;

const FOG_GATE_HALF_W: i32 = 19; // bank.fog_wall_gate width is 38
const FOG_GATE_BASE_Y: i32 = 35; // bottom row of pillar bases (height 36)
const FOG_GATE_INNER_LEFT: i32 = 5;
const FOG_GATE_INNER_RIGHT: i32 = 32;

fn fog_gate_inner_top(lx: i32) -> i32 {
    // Matches generate_fog_wall_gate() lintel underside pixel-for-pixel.
    ((lx - FOG_GATE_HALF_W).abs() * 8) / 15 + 6
}

pub struct ForestScene {
    area_config: ForestAreaConfig,
    current_part_id: ForestPartId,
    boss: Encounter,
    visited: Vec<(ForestPartId, MapGrid, Vec<GroundItem>)>,
    world: World,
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
    show_debug: bool,
    is_paused: bool,
    pause_selected: usize,
    last_mouse_world: (f32, f32),
    cam_yaw: f32,
    arena_aim_world: Option<(f32, f32)>,
    arena_aim_hold: f32,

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
    debug_hitboxes: bool,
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
}

impl ForestScene {
    pub fn new(chosen_class: Option<ClassKind>, start_part: ForestPartId, carried_souls: u32) -> Self {
        let area_config = ForestAreaConfig::load();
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

        Self {
            area_config,
            current_part_id: start_part,
            boss: Encounter::new(combat_data.greatwood),
            visited: Vec::new(),
            world,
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
            show_debug: false,
            is_paused: false,
            pause_selected: 0,
            last_mouse_world: (0.0, 0.0),
            cam_yaw: 0.0,
            arena_aim_world: None,
            arena_aim_hold: 0.0,

            enemies,
            projectiles: Vec::with_capacity(32),
            puddles: Vec::with_capacity(16),
            hitboxes: Vec::with_capacity(16),
            floating_texts: Vec::with_capacity(32),
            stain_part: None,
            bloodstain: None,
            spatial_hash: SpatialHash::new(),
            combat_data,
            debug_hitboxes: false,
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
        let part_cfg = self
            .area_config
            .get_part(next_part_id)
            .cloned()
            .unwrap_or_else(|| self.area_config.parts[0].clone());

        self.world = World::build_forest_part(&part_cfg);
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
        self.cam_yaw = 0.0;
        self.arena_aim_world = None;
        self.arena_aim_hold = 0.0;
    }

    fn respawn_area_enemies(&mut self) {
        if let Some(part_cfg) = self.area_config.get_part(self.current_part_id) {
            self.enemies.clear();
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
    fn pack_action(
        &mut self,
        action: crate::game::trade::PackAction,
    ) -> Option<(&'static str, Inventory)> {
        let message = self.inventory.act(
            action,
            &mut self.player,
            &mut self.projectiles,
            &mut self.hitboxes,
        );
        Some((message, self.inventory.clone()))
    }
    fn on_resize(&mut self, w: usize, h: usize) {
        self.camera.resize(w as f32, h as f32);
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
                self.pause_selected = (self.pause_selected + 1).min(3);
            }
            if input.just_pressed(VirtualKey::Enter) || input.just_pressed(VirtualKey::Space) {
                match self.pause_selected {
                    0 => self.is_paused = false,
                    1 => self.show_controls = !self.show_controls,
                    2 => {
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
                    3 => {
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

        // Hotkeys for Inventory (B), Spells (K), Map (M)
        if input.just_pressed(VirtualKey::B) {
            return SceneTransition::Push(Box::new(BackpackScene::new(self.inventory.clone())));
        }

        if input.just_pressed(VirtualKey::K) {
            return SceneTransition::Push(Box::new(SpellbookScene::new()));
        }

        // Open Map (M)
        if input.just_pressed(VirtualKey::M) {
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
            .with_forest_terrain(&self.world, part_cfg.landmarks);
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
            self.debug_hitboxes = !self.debug_hitboxes;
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
        let in_perspective = self.boss.perspective() && stage.is_some();
        let (mouse_world, view_control) = if in_perspective {
            let fresh_mouse = input.mouse_moved
                || input.mouse_left_just_pressed
                || input.mouse_right_just_pressed;
            if fresh_mouse && input.mouse_ever_detected {
                self.arena_aim_world = Some(self.arena_aim(input.mouse_pos));
                self.arena_aim_hold = 0.45;
            } else if input.mouse_left_held || input.mouse_right_held {
                self.arena_aim_hold = self.arena_aim_hold.max(0.15);
            } else {
                self.arena_aim_hold = (self.arena_aim_hold - dt).max(0.0);
            }
            let aim_active = self.arena_aim_hold > 0.0 && input.mouse_ever_detected;
            let mw = self
                .arena_aim_world
                .unwrap_or_else(|| (
                    self.player.x + self.player.facing_angle.cos() * 32.0,
                    self.player.y + self.player.facing_angle.sin() * 32.0,
                ));
            let yaw = crate::game::player::wrap_angle(self.cam_yaw)
                * self.boss.blend_factor();
            (mw, Some((yaw, aim_active)))
        } else {
            self.arena_aim_world = None;
            self.arena_aim_hold = 0.0;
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
                if input.is_held(VirtualKey::E) {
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

        // 3. Update Enemies & Spatial Hash Broadphase
        self.spatial_hash.clear();
        let p_pos = (self.player.x, self.player.y);
        for i in 0..self.enemies.len() {
            self.enemies[i].update(
                dt,
                p_pos,
                &self.world,
                &mut self.projectiles,
                &mut self.puddles,
                &mut self.floating_texts,
                &mut self.particles,
                &self.combat_data,
            );

            // Contact damage to player
            if self.enemies[i].state != EnemyState::Dead && !self.player.is_dead {
                let e_pos = (self.enemies[i].x, self.enemies[i].y - self.enemies[i].z);
                let p_hb = self.player.get_hurtbox();
                let dx = e_pos.0 - p_hb.center.0;
                let dy = e_pos.1 - p_hb.center.1;
                let contact_dist_sq = (p_hb.radius + 6.0).powi(2);
                if dx * dx + dy * dy <= contact_dist_sq {
                    self.player.take_damage(
                        self.enemies[i].contact_damage,
                        (self.enemies[i].x, self.enemies[i].y),
                        self.enemies[i].band,
                        None,
                        &mut self.floating_texts,
                        &mut self.particles,
                    );
                }
            }

            if self.enemies[i].state != EnemyState::Dead {
                let hb = self.enemies[i].get_hurtbox();
                self.spatial_hash
                    .insert(i, hb.center.0, hb.center.1, hb.radius);
            }
        }

        // 4. Melee Attack Hitbox Collision
        let mut candidates = Vec::with_capacity(16);
        for hitbox in &self.hitboxes {
            if let Some(center) = stage
                && !self.player.hit_enemies_this_attack.contains(&usize::MAX)
                && self.boss.hit(center, hitbox.damage, |point, r| {
                    hitbox.shape.contains_point(hitbox.origin, point, r)
                })
            {
                self.player.hit_enemies_this_attack.push(usize::MAX);
            }
            candidates.clear();
            self.spatial_hash.query_radius(
                hitbox.origin.0,
                hitbox.origin.1,
                hitbox.shape.query_radius(),
                &mut candidates,
            );
            for &target_id in &candidates {
                if target_id < self.enemies.len() {
                    let enemy = &mut self.enemies[target_id];
                    if enemy.state == EnemyState::Dead {
                        continue;
                    }
                    if self.player.hit_enemies_this_attack.contains(&target_id) {
                        continue;
                    }
                    if !hitbox.band.hits(enemy.band) {
                        continue;
                    }
                    let hb = enemy.get_hurtbox();
                    if hitbox.shape.contains_point(hitbox.origin, hb.center, hb.radius) {
                        self.player.hit_enemies_this_attack.push(target_id);
                        let k_dir = if hitbox.knockback_dir.0.abs() > 0.001 || hitbox.knockback_dir.1.abs() > 0.001 {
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
                            &mut self.floating_texts,
                            &mut self.particles,
                        );

                        if prev_hp > 0 && enemy.hp <= 0 {
                            self.player.souls += enemy.souls;
                            self.floating_texts.push(FloatingText::new(
                                enemy.x,
                                enemy.y - 18.0,
                                format!("+{} SOULS", enemy.souls),
                                Palette::TEXT_GOLD,
                                1.5,
                            ));
                        }

                        self.player.screen_shake.add(0.18);
                        for _ in 0..8 {
                            self.particles.spawn_spark(hb.center.0, hb.center.1, 0.0, -12.0);
                        }
                    }
                }
            }
        }
        self.hitboxes.clear();

        // 5. Update Projectiles
        let mut surviving_projectiles = Vec::with_capacity(self.projectiles.len());
        for mut proj in self.projectiles.drain(..) {
            let active = proj.update(dt);
            if active && proj.is_player && !proj.is_lobbed
                && stage.is_some_and(|c| {
                    self.boss.hit(c, proj.damage, |p, r| {
                        (p.0 - proj.x).hypot(p.1 - proj.y) <= r + proj.radius
                    })
                })
            {
                continue;
            }
            if !active {
                if proj.is_lobbed {
                    HazardPuddle::place_vial(&mut self.puddles, proj.x, proj.y, &self.combat_data.alchemist);
                    self.floating_texts.push(FloatingText::new(
                        proj.x,
                        proj.y - 12.0,
                        "ACID PUDDLE",
                        Color::rgb(140, 220, 50),
                        0.8,
                    ));
                    for _ in 0..8 {
                        self.particles.spawn_spark(proj.x, proj.y, 0.0, -10.0);
                    }
                }
                continue;
            }

            if proj.is_lobbed {
                surviving_projectiles.push(proj);
                continue;
            }

            if proj.is_player {
                let mut hit = false;
                for enemy in &mut self.enemies {
                    if enemy.state == EnemyState::Dead {
                        continue;
                    }
                    if !proj.band.hits(enemy.band) {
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
                            &mut self.floating_texts,
                            &mut self.particles,
                        );
                        if prev_hp > 0 && enemy.hp <= 0 {
                            self.player.souls += enemy.souls;
                            self.floating_texts.push(FloatingText::new(
                                enemy.x,
                                enemy.y - 18.0,
                                format!("+{} SOULS", enemy.souls),
                                Palette::TEXT_GOLD,
                                1.5,
                            ));
                        }
                        hit = true;
                        for _ in 0..8 {
                            self.particles.spawn_spark(proj.x, proj.y, 0.0, -12.0);
                        }
                        break;
                    }
                }
                if !hit {
                    surviving_projectiles.push(proj);
                }
            } else if !self.player.is_dead {
                let p_hb = self.player.get_hurtbox();
                let dx = proj.x - p_hb.center.0;
                let dy = proj.y - p_hb.center.1;
                if dx * dx + dy * dy <= (proj.radius + p_hb.radius).powi(2) {
                    self.player.take_damage(
                        proj.damage,
                        (proj.x - proj.vx * 0.1, proj.y - proj.vy * 0.1),
                        proj.band,
                        proj.status,
                        &mut self.floating_texts,
                        &mut self.particles,
                    );
                } else {
                    surviving_projectiles.push(proj);
                }
            }
        }
        self.projectiles = surviving_projectiles;

        // 6. Hazard Puddles
        let mut surviving_puddles = Vec::with_capacity(self.puddles.len());
        for mut puddle in self.puddles.drain(..) {
            let active = puddle.update(dt);
            if active {
                let p_rad_sq = puddle.radius * puddle.radius;
                if puddle.tick_timer >= 0.5 {
                    puddle.tick_timer -= 0.5;
                    if puddle.is_vial
                        && let Some(c) = stage
                    {
                        self.boss.hit(c, puddle.dps.round() as i32, |p, r| {
                            (p.0 - puddle.x).hypot(p.1 - puddle.y) <= r + puddle.radius
                        });
                    }
                    for enemy in &mut self.enemies {
                        if enemy.state == EnemyState::Dead {
                            continue;
                        }
                        if puddle.band.hits(enemy.band) {
                            let dx = enemy.x - puddle.x;
                            let dy = enemy.y - puddle.y;
                            if dx * dx + dy * dy <= p_rad_sq {
                                let prev_hp = enemy.hp;
                                enemy.take_damage(
                                    puddle.dps.round() as i32,
                                    (0.0, 0.0),
                                    1,
                                    if puddle.is_acid { Some(StatusEffectKind::Acid) } else { Some(StatusEffectKind::Slow) },
                                    &mut self.floating_texts,
                                    &mut self.particles,
                                );
                                if prev_hp > 0 && enemy.hp <= 0 {
                                    self.player.souls += enemy.souls;
                                }
                            }
                        }
                    }

                    if !self.player.is_dead && puddle.is_acid {
                        let dx = self.player.x - puddle.x;
                        let dy = self.player.y - puddle.y;
                        if dx * dx + dy * dy <= p_rad_sq {
                            self.player.take_damage(
                                1,
                                (puddle.x, puddle.y),
                                HeightBand::Low,
                                Some(StatusEffectKind::Acid),
                                &mut self.floating_texts,
                                &mut self.particles,
                            );
                        }
                    }
                }
                surviving_puddles.push(puddle);
            }
        }
        self.puddles = surviving_puddles;

        // 7. Souls Death & Bloodstain Loop
        if fighting && self.boss.phase == Phase::Fallen {
            let reward = self.combat_data.greatwood.soul_reward;
            self.player.souls = self.player.souls.saturating_add(reward);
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
            if self.player.death_timer >= 2.5 {
                let respawn_pos = self.bonfire.as_ref().map(|b| (b.x, b.y)).unwrap_or((
                    self.world.width as f32 * 0.5,
                    self.world.height as f32 * 0.7,
                ));
                if self.boss.active() {
                    self.boss = Encounter::new(self.combat_data.greatwood);
                    self.cam_yaw = 0.0;
                    self.arena_aim_world = None;
                    self.arena_aim_hold = 0.0;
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
                self.player.hp = self.player.max_hp;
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
        let pressed_e = input.just_pressed(VirtualKey::E);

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
                self.traversal_prompt_text = format!("[Click / E] Loot: {} (x{})", item.item.name, item.item.count);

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

        // Northern Fog Wall (advance to next part)
        if let Some(fog) = &part_cfg.fog_wall {
            let dx = (self.player.x - fog.x).abs();
            let dy = (self.player.y - fog.y).abs();
            let in_range = dx < (fog.width * 0.5 + 10.0) && dy < 22.0;
            let mouse_hover = (mx - fog.x).abs() < (fog.width * 0.5 + 8.0) && (my - fog.y).abs() < 18.0;

            if in_range {
                self.traversal_prompt_timer = 0.2;
                self.traversal_prompt_text = format!("[Click / E] {}", fog.prompt);

                if (pressed_e || (clicked && mouse_hover)) && fog.target_part != self.current_part_id {
                    self.traversal_timer = 0.6;
                    self.traversal_target = Some(fog.target_part);
                    self.traversal_spawn = fog.target_spawn;
                }
            }
        }

        // Southern Return Fog Wall (backtrack to previous part)
        if let Some(return_fog) = &part_cfg.return_fog_wall {
            let dx = (self.player.x - return_fog.x).abs();
            let dy = (self.player.y - return_fog.y).abs();
            let in_range = dx < (return_fog.width * 0.5 + 10.0) && dy < 22.0;
            let mouse_hover = (mx - return_fog.x).abs() < (return_fog.width * 0.5 + 8.0) && (my - return_fog.y).abs() < 18.0;

            if in_range {
                self.traversal_prompt_timer = 0.2;
                self.traversal_prompt_text = format!("[Click / E] {}", return_fog.prompt);

                if pressed_e || (clicked && mouse_hover) {
                    self.traversal_timer = 0.6;
                    self.traversal_target = Some(return_fog.target_part);
                    self.traversal_spawn = return_fog.target_spawn;
                }
            }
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

            if in_range {
                self.traversal_prompt_timer = 0.2;
                self.traversal_prompt_text = "[Click / E] Return to The Ashen Colosseum".to_string();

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
        let (shake_ox, shake_oy) = self.player.screen_shake.get_offset(self.time);
        self.camera.follow(self.player.x + shake_ox, self.player.y + shake_oy);
        self.camera.update(dt);

        if self.area_banner_timer > 0.0 {
            self.area_banner_timer -= dt;
        }
        self.victory_banner_timer = (self.victory_banner_timer - dt).max(0.0);
        if self.controls_hint_timer > 0.0 {
            self.controls_hint_timer -= dt;
        }

        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, bank: &SpriteBank) {
        let cam_x = self.camera.x.round() as i32;
        let cam_y = self.camera.y.round() as i32;

        let part_cfg = self
            .area_config
            .get_part(self.current_part_id)
            .cloned()
            .unwrap_or_else(|| self.area_config.parts[0].clone());

        if let Some(center) = part_cfg.stage_center.filter(|_| self.boss.perspective()) {
            let detail = fb.begin_detail();
            self.render_arena(detail, bank, center);
            PostProcessor::apply_film_grain(detail, 0);
            PostProcessor::apply_vignette(detail, 0.26);
            fb.resolve_detail();
            self.draw_arena_text(fb);
            self.draw_victory_banner(fb);
            self.render_ui(ui, &part_cfg);
            return;
        }
        // Build lights early so entities receive a 1 px Fresnel-style rim highlight
        // facing the nearest torch, bonfire, or soul orb.
        let mut all_lights = Vec::with_capacity(4 + self.world.torch_lights.len());
        if let Some(bonfire) = &self.bonfire {
            all_lights.push(bonfire.get_light());
        }
        all_lights.push(crate::engine::lighting::PointLight {
            x: self.player.x,
            y: self.player.y - 10.0,
            radius: 52.0,
            intensity: 0.72,
            color: Color::rgb(205, 220, 245),
            flicker_amount: 0.02,
        });
        all_lights.extend_from_slice(&self.world.torch_lights);
        if let Some((x, y)) = part_cfg.stage_center {
            all_lights.push(crate::engine::lighting::PointLight {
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
                all_lights.push(crate::engine::lighting::PointLight {
                    x: item.x,
                    y: item.y,
                    radius: 22.0,
                    intensity: 0.70,
                    color: item.item.rarity.color(),
                    flicker_amount: 0.04,
                });
            }
        }

        // 1. Draw Next-Area Horizon Silhouette & Ground
        crate::game::world::terrain::draw_next_area_horizon(
            fb,
            self.current_part_id,
            cam_x,
            cam_y,
            self.world.width,
            self.world.height,
        );
        self.world.draw_ground(fb, cam_x, cam_y);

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

        // 4. Draw Hazard Puddles
        for puddle in &self.puddles {
            puddle.draw(fb, cam_x, cam_y, self.time);
        }

        // 4b. Draw Ground Item Pickups (emissive glowing soul orbs)
        let mut glows = Vec::new();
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
                    let sprite = self.world.get_prop_sprite(bank, p.sprite_index, banner_frame);
                    let sx = p.x - cam_x;
                    let sy = p.y - cam_y;
                    sprite.draw_soft_edge(fb, sx, sy, false);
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

        // Keep unobstructed next-area horizon silhouette pixels clearly legible past map edges.
        let ww = self.world.width as i32;
        let wh = self.world.height as i32;
        for sy in 0..fb.height {
            let wy = cam_y + sy as i32;
            let row = sy * fb.width;
            let y_outside = wy < 14 || wy >= wh - 14;
            for sx in 0..fb.width {
                let wx = cam_x + sx as i32;
                if y_outside || wx < 14 || wx >= ww - 14 {
                    let idx = row + sx;
                    let expected = if wx >= 0 && wx < ww && wy >= 0 && wy < wh {
                        self.world.ground_pixels[wy as usize * self.world.width + wx as usize]
                    } else {
                        crate::game::world::terrain::next_area_horizon_pixel(
                            self.current_part_id,
                            wx,
                            wy,
                            ww,
                            wh,
                        )
                    };
                    if fb.pixels[idx] == expected {
                        glows.push((idx, expected));
                    }
                }
            }
        }

        let mut shadow_casters = self.world.get_shadow_casters();
        shadow_casters.push(self.player.get_shadow_caster());
        for enemy in &self.enemies {
            if enemy.state != EnemyState::Dead {
                shadow_casters.push(enemy.get_shadow_caster());
            }
        }

        // 8. Promote crisp unlit scene into 2x2 quadrant detail buffer, then run soft shadows,
        // ACES filmic lighting, emissive bloom, static Bayer dither, and vignette at 2x scale.
        glows.retain(|(index, col)| fb.pixels[*index] == *col);
        let bonfire_light = self.bonfire.as_ref().map(|b| b.get_light());
        let lighting = LightingEngine { ambient: self.lighting.ambient };
        let traversal_timer = self.traversal_timer;
        let time = self.time;
        {
            let (detail, mut detail_glows) = fb.upscale_edge_directed_to_detail(&glows);
            let lights_2x: Vec<_> = all_lights
                .iter()
                .map(|l| crate::engine::lighting::PointLight {
                    x: l.x * 2.0,
                    y: l.y * 2.0,
                    radius: l.radius * 2.0,
                    ..*l
                })
                .collect();
            let casters_2x: Vec<_> = shadow_casters
                .iter()
                .map(|c| crate::engine::lighting::ShadowCaster {
                    x: c.x * 2.0,
                    y: c.y * 2.0,
                    width: c.width * 2.0,
                    height: c.height * 2.0,
                })
                .collect();
            if let Some(mut b_light) = bonfire_light {
                b_light.x *= 2.0;
                b_light.y *= 2.0;
                b_light.radius *= 2.0;
                lighting.render_shadows(detail, &b_light, &casters_2x, cam_x * 2, cam_y * 2);
            }
            detail_glows.retain(|(index, col)| detail.pixels[*index] == *col);
            lighting.apply_lighting(detail, &lights_2x, cam_x * 2, cam_y * 2, time);
            for (index, col) in detail_glows {
                detail.pixels[index] = col;
            }
            PostProcessor::apply_emissive_bloom(detail, 185, 0.44, 3);
            if traversal_timer > 0.0 {
                let progress = 1.0 - (traversal_timer / 0.6);
                let alpha = if progress < 0.5 {
                    (progress * 2.0 * 220.0) as u8
                } else {
                    ((1.0 - progress) * 2.0 * 220.0) as u8
                };
                detail.draw_rect(
                    0,
                    0,
                    detail.width as i32,
                    detail.height as i32,
                    Color::rgba(215, 230, 255, alpha),
                    true,
                );
            }
            PostProcessor::apply_film_grain(detail, 0);
            PostProcessor::apply_vignette(detail, 0.38);
        }
        fb.resolve_detail();

        // 9. Crisp Logical Overlays (Bonfire Prompt, Floating Texts, Debug Hitboxes)
        if let Some(bonfire) = &self.bonfire {
            bonfire.draw_ui(fb, cam_x, cam_y, self.player.x, self.player.y);
        }
        for ft in &self.floating_texts {
            ft.draw(fb, cam_x, cam_y);
        }

        if self.debug_hitboxes {
            for hb in self.enemies.iter().filter(|e|e.state!=EnemyState::Dead).map(Enemy::get_hurtbox).chain(std::iter::once(self.player.get_hurtbox())) {
                fb.draw_circle(hb.center.0 as i32-cam_x,hb.center.1 as i32-cam_y,hb.radius as i32,Color::rgb(120,250,90),false);
            }
        }
        // 10. UI Canvas Layer (Real Monospace Characters)
        self.draw_victory_banner(fb);
        self.render_ui(ui, &part_cfg);
    }
}

impl ForestScene {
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

        if self.show_debug{
            ui.print(2,rows.saturating_sub(7),&format!("({:.0}, {:.0})  mobs {}  shots {}",self.player.x,self.player.y,self.enemies.len(),self.projectiles.len()),Palette::TEXT_MUTED,hud_bg);
        }
        // Area Title Banner (Centred at Top)
        if self.area_banner_timer > 0.0 {
            let title = format!("- {} -", part_cfg.name.to_uppercase());
            let sub = &part_cfg.subtitle;
            let title_w = title.len();
            let sub_w = sub.len();

            let tx = (cols.saturating_sub(title_w)) / 2;
            let sx = (cols.saturating_sub(sub_w)) / 2;

            let alpha_col = if self.area_banner_timer > 4.0 {
                Palette::TEXT_GOLD
            } else if self.area_banner_timer > 1.0 {
                Palette::TEXT_BRIGHT
            } else {
                Palette::TEXT_MUTED
            };

            ui.print(tx, 2, &title, alpha_col, hud_bg);
            ui.print(sx, 3, sub, Palette::TEXT_MUTED, hud_bg);
        }

        // Souls Counter & Class Mantle (Top-Left)
        let class_name = if let Some(class) = self.player.equipped_class {
            class.display_name()
        } else {
            "UNBOUND WANDERER"
        };
        let class_col = if let Some(class) = self.player.equipped_class {
            class.accent_color()
        } else {
            Palette::TEXT_MUTED
        };

        let pace = self.player.move_mode.label();
        let top_line = format!("╺[MANTLE: {}]╸   ✦ {} SOULS   [R] {}", class_name, self.player.souls, pace);
        ui.print(2, 1, &top_line, class_col, hud_bg);

        // Hearts Display (5 Hearts, 10 HP total, half-heart granularity)
        let mut hearts_str = String::with_capacity(32);
        for i in 0..5 {
            let heart_hp = (self.player.hp - i * 2).clamp(0, 2);
            if heart_hp == 2 {
                hearts_str.push_str("♥ ");
            } else if heart_hp == 1 {
                hearts_str.push_str("♡ ");
            } else {
                hearts_str.push_str("· ");
            }
        }
        let hearts_col = if self.player.i_frames_timer > 0.4 {
            Color::WHITE
        } else if self.player.hp <= 3 {
            Color::rgb(255, 60, 60)
        } else {
            Color::rgb(235, 75, 75)
        };
        let hp_line = format!("{} ({}/10 HP)", hearts_str, self.player.hp);
        ui.print(2, 2, &hp_line, hearts_col, hud_bg);

        // Mage-only Mana Bar
        let mut row_offset = 3;
        if self.player.equipped_class == Some(ClassKind::Mage) {
            let mana_int = self.player.mana.round() as i32;
            let bar_len = 10;
            let fill = ((self.player.mana / self.player.max_mana) * bar_len as f32).round() as usize;
            let mut bar = String::with_capacity(16);
            for b in 0..bar_len {
                if b < fill {
                    bar.push('█');
                } else {
                    bar.push('░');
                }
            }
            let mana_str = format!("MANA [{}] {}/100", bar, mana_int);
            ui.print(2, row_offset, &mana_str, Palette::MAGE_CYAN, hud_bg);
            row_offset += 1;
        }

        // Status Effects Badges
        let mut status_str = String::new();
        if self.player.poison_timer > 0.0 {
            status_str.push_str(&format!("[☣ POISON {:.1}s] ", self.player.poison_timer));
        }
        if self.player.acid_timer > 0.0 {
            status_str.push_str(&format!("[⚡ ACID {:.1}s] ", self.player.acid_timer));
        }
        if !status_str.is_empty() {
            ui.print(2, row_offset, &status_str, Color::rgb(140, 240, 80), hud_bg);
            row_offset += 1;
        }
        if self.player.block_feedback_timer > 0.0 && !self.player.is_dead {
            ui.print(2, row_offset, "[BLOCKED]", Palette::TEXT_GOLD, hud_bg);
        } else if self.player.recovering_attack() && !self.player.is_dead {
            ui.print(2, row_offset, "Recovering", Palette::TEXT_MUTED, hud_bg);
        }

        // Retrieved Souls Banner
        if self.retrieved_souls_banner_timer > 0.0 {
            let msg = format!("✦ +{} SOULS RETRIEVED ✦", self.retrieved_souls_amount);
            let mx = (cols.saturating_sub(msg.len())) / 2;
            ui.print(mx, 5, &msg, Palette::TEXT_GOLD, Some(Color::rgb(20, 18, 12)));
        }

        // "YOU DIED" Banner
        if self.player.is_dead {
            let death_str = "✦ YOU DIED ✦";
            let dx = (cols.saturating_sub(death_str.len())) / 2;
            let dy = rows / 2;
            ui.print(dx, dy, death_str, Color::rgb(255, 45, 45), Some(Color::rgb(20, 8, 8)));
        }

        // Traversal / Interaction Prompt
        if self.traversal_prompt_timer > 0.0 {
            let px = (cols.saturating_sub(self.traversal_prompt_text.len())) / 2;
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
            let hint = if self.boss.active() {
                if self.boss.exposed() {
                    "Strike the exposed heart  ·  Mouse / A-D turn  ·  Watch for double root, stomp & sweep  ·  [F1] Hide"
                } else {
                    "Break the 3 sacs  ·  Mouse / A-D turn  ·  Dodge stomp & hand sweep (Space)  ·  [F1] Hide"
                }
            } else if self.controls_hint_timer > 0.0 {
                match self.player.equipped_class {
                    Some(ClassKind::Knight) => {
                        "Hold RMB facing the attacker to block. Space rolls through the blow. [F1] Hide"
                    }
                    Some(ClassKind::Hunter) => {
                        "Aim at a flying foe and press RMB to fire a high shot. [F1] Hide"
                    }
                    Some(ClassKind::Mage) => {
                        "Hold E near a corpse to siphon mana. Space rolls away from danger. [F1] Hide"
                    }
                    _ => "Move with WASD and press Space to dodge. [F1] Hide",
                }
            } else {
                "[WASD] Move  [R] Walk/Run  [Shift] Swap Pace  [Mouse] Aim  [LMB] Attack  [RMB] Skill  [Space] Roll  [E] Interact  [M] Map  [B] Pack  [Esc] Pause"
            };
            let cy = rows.saturating_sub(2);
            ui.print(2, cy, hint, Palette::TEXT_MUTED, None);
        }

        // Pause Menu Panel
        if self.boss.active() {
            self.draw_greatwood_health(ui);
        }
        if self.is_paused {
            let pw = 42;
            let ph = 12;
            let px = (cols.saturating_sub(pw)) / 2;
            let py = (rows.saturating_sub(ph)) / 2;

            let panel_rect = Rect::new(px as i32, py as i32, pw as i32, ph as i32);
            ui.draw_panel(panel_rect, "PAUSED - ATROCITUS", PanelStyle::double());

            let opts = [
                "Resume Game",
                "Toggle Controls HUD",
                "Return to Ashen Colosseum",
                "Exit to Title Menu",
            ];
            for (i, opt) in opts.iter().enumerate() {
                let is_sel = i == self.pause_selected;
                let text = if is_sel {
                    format!(" > {} < ", opt)
                } else {
                    format!("   {}   ", opt)
                };
                let col = if is_sel {
                    Palette::TEXT_GOLD
                } else {
                    Palette::TEXT_MUTED
                };
                let ox = px + (pw.saturating_sub(text.len())) / 2;
                ui.print(ox, py + 3 + i * 2, &text, col, None);
            }
        }
    }

    fn draw_greatwood_health(&self, ui: &mut UiCanvas) {
        const BLOCKS: [char; 9] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];
        let width = (ui.cols / 2).clamp(28, 74);
        let left = ui.cols.saturating_sub(width) / 2;
        let row = ui.rows.saturating_sub(4);
        let (health, trail) = self.boss.health();
        let track = Color::rgb(32, 20, 32);
        let fill = if self.boss.exposed() { Color::rgb(229, 118, 75) } else { Color::rgb(190, 62, 80) };
        let title = if let Some(cue) = self.boss.telegraph_callout() {
            format!("◈ BLIGHTED GREATWOOD  —  {} ◈", cue)
        } else {
            "◈ BLIGHTED GREATWOOD ◈".to_string()
        };
        ui.print_centered(row.saturating_sub(1), &title, Palette::TEXT_GOLD, Some(track));
        for col in 0..width {
            let live = (health * width as f32 - col as f32).clamp(0., 1.);
            let recent = (trail * width as f32 - col as f32).clamp(0., 1.);
            let fading = track.lerp(Color::rgb(148, 98, 66), recent);
            let glyph = BLOCKS[(live * 8.).round() as usize];
            let shade = fill.lerp(Color::rgb(252, 154, 104), 0.22 * (1. - col as f32 / width as f32));
            ui.print(left + col, row, glyph.encode_utf8(&mut [0; 4]), shade, Some(fading));
        }
    }
}

#[cfg(test)]
mod exploration_tests {
    use super::*;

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
