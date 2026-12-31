use super::*;
use crate::game::classes::SaveData;
use serde::{Deserialize, Serialize};

type Room = (ForestPartId, MapGrid, Vec<GroundItem>);

pub(super) fn update_room(
    part: &ForestPartConfig,
    map: MapGrid,
    mut items: Vec<GroundItem>,
) -> (MapGrid, Vec<GroundItem>) {
    let mut next_id = items.iter().map(|item| item.id).max().unwrap_or(0);
    for placed in &part.ground_items {
        if !items
            .iter()
            .any(|item| (item.x, item.y) == (placed.x, placed.y) && item.item.name == placed.name)
        {
            next_id = next_id.saturating_add(1);
            items.push(GroundItem::new(next_id, placed));
        }
    }
    (map.resized(part.width, part.height), items)
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    #[serde(default)]
    schema_version: u32,
    part: ForestPartId,
    rooms: Vec<Room>,
    slain: bool,
    stain: Option<(ForestPartId, Bloodstain)>,
}

impl ForestScene {
    pub(crate) fn set_carryover(&mut self, inv: Inventory, progression: crate::game::progression::Progression) {
        self.inventory = inv;
        self.player.set_progression(progression);
    }
    pub(super) fn checkpoint(&mut self, in_forest: bool) -> bool {
        let result = self.write_checkpoint(in_forest, &self.world_state, self.player.corruption());
        self.report_checkpoint(result)
    }

    pub(super) fn save_blight_rite(&mut self, world: WorldState, corruption: CorruptionState) {
        if world == self.world_state && corruption == self.player.corruption() {
            return;
        }
        let result = self.write_checkpoint(true, &world, corruption);
        if self.report_checkpoint(result) {
            self.world_state = world;
            if corruption.level() > self.player.corruption().level() {
                play(SoundCue::BlightWhisper);
            }
            self.player.set_corruption(corruption);
            self.traversal_prompt_text = "Bonfire rite recorded".into();
            self.traversal_prompt_timer = 2.0;
        }
    }

    fn write_checkpoint(
        &self,
        in_forest: bool,
        world: &WorldState,
        corruption: CorruptionState,
    ) -> std::io::Result<()> {
        let mut rooms = self.visited.clone();
        rooms.push((
            self.current_part_id,
            self.map_grid.clone(),
            self.ground_items.clone(),
        ));
        let data = Checkpoint {
            schema_version: crate::game::save::SAVE_SCHEMA_VERSION,
            part: self.current_part_id,
            rooms,
            slain: self.boss.phase == Phase::Fallen,
            stain: self.stain_part.zip(self.bloodstain.clone()),
        };
        let mut save = SaveData::load();
        let alternate_checkpoint = !save.alternate_checkpoint;
        let cp_paths = crate::game::save::SavePaths::active_file(checkpoint_path(alternate_checkpoint));
        crate::game::save::write_atomic_with_backup(&cp_paths, &data)?;
        save.chosen_class = self.player.equipped_class;
        save.forest_progress = true;
        save.alternate_checkpoint = alternate_checkpoint;
        save.in_forest = in_forest;
        save.souls = Some(self.player.souls);
        save.inventory = Some(self.inventory.clone());
        save.corruption = corruption;
        save.progression = self.player.progression();
        save.set_world_state(world);
        if !in_forest && !save.discovered_regions.iter().any(|region| region == ASHEN_COLOSSEUM) {
            save.discovered_regions.push(ASHEN_COLOSSEUM.into());
        }
        save.try_save()
    }

    fn report_checkpoint(&mut self, result: std::io::Result<()>) -> bool {
        if let Err(error) = result {
            self.traversal_prompt_text = format!("Save failed: {error}");
            self.traversal_prompt_timer = 5.;
            return false;
        }
        true
    }

    pub(crate) fn from_checkpoint(
        class: Option<ClassKind>,
        part: ForestPartId,
        souls: u32,
        resume: bool,
    ) -> Self {
        let save = SaveData::load();
        let snapshot = if save.forest_progress {
            let cp_paths =
                crate::game::save::SavePaths::active_file(checkpoint_path(save.alternate_checkpoint));
            crate::game::save::load_with_backup::<Checkpoint>(&cp_paths).into_option()
        } else {
            None
        };
        let part = snapshot
            .as_ref()
            .filter(|_| resume)
            .map_or(part, |s| s.part);
        let mut scene = Self::new(class, part, souls);
        scene.world_state = save.world_state();
        scene.world_state.discover(part.region_id());
        scene.player.set_progression(save.progression);
        scene.player.set_corruption(save.corruption);
        scene.inventory = save.inventory.unwrap_or_default();
        if let Some(mut data) = snapshot {
            for (room, ..) in &data.rooms {
                scene.world_state.discover(room.region_id());
            }
            if let Some(index) = data.rooms.iter().position(|r| r.0 == part) {
                let (_, map, items) = data.rooms.swap_remove(index);
                if let Some(config) = scene.area_config.get_part(part) {
                    (scene.map_grid, scene.ground_items) = update_room(config, map, items);
                }
            }
            scene.visited = data.rooms;
            if data.slain {
                scene.boss.restore_fallen();
                scene.world_state.unlock(GREATWOOD_SLAIN);
            }
            if let Some((part, stain)) = data.stain {
                scene.stain_part = Some(part);
                scene.bloodstain = Some(stain);
            }
            if resume && let Some(b) = &scene.bonfire {
                scene.player.respawn_at(b.x, b.y);
                scene.camera.follow(b.x, b.y);
                scene.camera.x = scene.camera.target_x;
                scene.camera.y = scene.camera.target_y;
            }
        }
        scene
    }
}

fn checkpoint_path(alternate: bool) -> &'static str {
    if alternate {
        "forest-checkpoint-alt.ron"
    } else {
        "forest-checkpoint.ron"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::combat::{Hitbox, HitboxShape};

    #[test]
    fn an_old_room_keeps_its_survey_and_collected_loot_when_expanded() {
        let area = ForestAreaConfig::fallback_default();
        let part = area.get_part(ForestPartId::Chapel).unwrap();
        let mut old_map = MapGrid::new(440, 320);
        old_map.reveal(95., 110., 4.);
        let mut original: Vec<_> = part.ground_items[..5]
            .iter()
            .enumerate()
            .map(|(i, placed)| GroundItem::new(i + 1, placed))
            .collect();
        original[0].collected = true;
        let (map, items) = update_room(part, old_map, original);
        assert_eq!((map.width, map.height), (part.width, part.height));
        assert!(map.is_explored(95, 110));
        assert!(!map.is_explored(520, 245));
        assert!(items[0].collected);
        assert_eq!(items.len(), 6);
        assert!(!items[5].collected);
        assert_eq!(update_room(part, map, items).1.len(), 6);
    }

    #[test]
    fn victory_survives_continue_and_cannot_pay_twice() {
        // Exercise the real relative save paths in a child with its own working directory.
        const FLAG: &str = "ATROCITUS_CHECKPOINT_CHILD";
        if std::env::var_os(FLAG).is_none() {
            let dir = std::env::temp_dir().join(format!(
                "atrocitus-checkpoint-{}-{}",
                std::process::id(),
                rand::random::<u64>()
            ));
            std::fs::create_dir(&dir).unwrap();
            let result=std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact","scenes::forest::checkpoint::tests::victory_survives_continue_and_cannot_pay_twice"])
                .current_dir(&dir).env(FLAG,"1").output().unwrap();
            for file in [
                "save.ron",
                "save.ron.bak",
                "forest-checkpoint.ron",
                "forest-checkpoint.ron.bak",
                "forest-checkpoint-alt.ron",
                "forest-checkpoint-alt.ron.bak",
            ] {
                if dir.join(file).exists() {
                    std::fs::remove_file(dir.join(file)).unwrap();
                }
            }
            std::fs::remove_dir(dir).unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stdout)
            );
            return;
        }
        let bank = SpriteBank::build();
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::DeepForest, 181);
        let feedback = scene.pack_action(crate::game::trade::PackAction::Invest(
            crate::game::progression::Attribute::Vitality,
        )).unwrap();
        assert_eq!(feedback.souls, 61);
        scene.ground_items[0].collected = true;
        scene.map_grid.reveal(40., 40., 20.);
        let bonfire = scene.bonfire.as_ref().unwrap();
        (scene.player.x, scene.player.y) = (bonfire.x + 15.0, bonfire.y);
        let key = |pressed| {
            let mut input = InputState::new();
            input.press_key_for_test(pressed);
            input
        };
        let mut perform_rite = |steps: &[VirtualKey]| {
            let SceneTransition::Push(mut rite) =
                scene.update(0.0, &key(VirtualKey::Char('v')), &bank)
            else {
                panic!("a forest bonfire should open the rite");
            };
            for (i, &step) in steps.iter().enumerate() {
                let transition = rite.update(0.0, &key(step), &bank);
                if i + 1 == steps.len() {
                    let SceneTransition::BlightRite { world, corruption } = transition else {
                        panic!("the last choice should confirm the rite");
                    };
                    scene.apply_blight_rite(world, corruption);
                } else {
                    assert!(matches!(transition, SceneTransition::None));
                }
            }
        };
        for _ in 0..3 {
            perform_rite(&[VirtualKey::Enter]);
        }
        perform_rite(&[VirtualKey::Up, VirtualKey::Enter, VirtualKey::Enter]);
        perform_rite(&[
            VirtualKey::Up, VirtualKey::Enter, VirtualKey::Down, VirtualKey::Enter, VirtualKey::Enter,
        ]);
        assert_eq!(scene.player.corruption().level(), 75.0);
        assert_eq!(scene.player.hp, 8);
        assert_eq!(SaveData::load().corruption, scene.player.corruption());

        scene.switch_to_part(ForestPartId::CastleKeep, (240., 206.));
        let input = InputState::new();
        use crate::game::camera::encounter::CameraMode;
        for _ in 0..75 {
            scene.update(1. / 60., &input, &bank);
        }
        assert_eq!(scene.encounter_camera.mode(), CameraMode::BossPerspective);
        for _ in 0..4 {
            scene.player.hit_enemies_this_attack.clear();
            scene.hitboxes.push(Hitbox {
                origin: (240., 150.),
                shape: HitboxShape::Circle { radius: 42. },
                band: HeightBand::All,
                damage: 100,
                knockback: 0.,
                knockback_dir: (0., 0.),
                is_player: true,
                hit_stop: 0,
                status: None,
            });
            scene.update(1. / 60., &input, &bank);
        }
        let reward = scene.combat_data.greatwood.soul_reward;
        assert!(scene.boss.phase == Phase::Fallen);
        assert_eq!(scene.encounter_camera.mode(), CameraMode::BossVictory);
        assert_eq!(scene.player.souls, 61 + reward);
        assert!(scene.victory_banner_timer > 3.0);
        #[cfg(feature = "gpu")]
        if let Some(dir) = std::env::var_os("ATROCITUS_ASCENSION_VICTORY_CAPTURE_DIR") {
            crate::engine::gpu::capture_victory_fixture(scene, &bank, &std::path::PathBuf::from(dir));
            return;
        }
        for _ in 0..60 {
            scene.update(1. / 60., &input, &bank);
        }
        assert_eq!(scene.encounter_camera.mode(), CameraMode::ReturnToExploration);
        let mut banner = Framebuffer::new(120, 80);
        scene.draw_victory_banner(&mut banner);
        assert!(banner.pixels.contains(&Palette::TEXT_GOLD));
        for _ in 0..75 {
            scene.update(1. / 60., &input, &bank);
        }
        assert_eq!(scene.encounter_camera.mode(), CameraMode::ExplorationOrthographic);
        assert_eq!(scene.player.souls, 61 + reward);
        let saved = SaveData::load();
        assert!(saved.in_forest);
        assert_eq!(saved.corruption.level(), 75.0);
        assert_eq!(saved.world_state().quest_stage("moonroot_debt"), Some("sworn"));
        assert_eq!(saved.world_state().quest_stage(KEEP_ENDING), Some("unbound_eclipse"));
        let mut restored = ForestScene::from_checkpoint(
            saved.chosen_class,
            ForestPartId::Chapel,
            saved.souls.unwrap(),
            true,
        );
        assert_eq!(restored.current_part_id, ForestPartId::CastleKeep);
        assert!(restored.boss.phase == Phase::Fallen);
        assert_eq!(restored.encounter_camera.mode(), CameraMode::ExplorationOrthographic);
        assert_eq!(restored.player.hp, restored.player.effective_max_hp());
        assert_eq!(restored.player.corruption(), saved.corruption);
        assert_eq!(restored.player.progression(), saved.progression);
        assert_eq!(restored.player.effective_max_hp(), 8);
        assert_eq!(restored.world_state, saved.world_state());
        assert_eq!(restored.victory_banner_timer, 0.0);
        restored.switch_to_part(ForestPartId::DeepForest, (40., 40.));
        assert!(restored.ground_items[0].collected);
        assert!(restored.map_grid.explored[40 * restored.map_grid.width + 40]);
        restored.switch_to_part(ForestPartId::CastleKeep, (240., 150.));
        restored.update(1. / 60., &input, &bank);
        assert_eq!(restored.player.souls, 61 + reward);
        assert!(!restored.boss.active());
    }
}
