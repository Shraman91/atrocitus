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
    pub(crate) fn set_inventory(&mut self, inv: Inventory) {
        self.inventory = inv;
    }
    pub(super) fn checkpoint(&mut self, in_forest: bool) -> bool {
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
        let alternate_checkpoint = !SaveData::load().alternate_checkpoint;
        let cp_paths = crate::game::save::SavePaths::for_file(checkpoint_path(alternate_checkpoint));
        let result = crate::game::save::write_atomic_with_backup(&cp_paths, &data);
        let result = result.and_then(|_| {
            SaveData {
                schema_version: crate::game::save::SAVE_SCHEMA_VERSION,
                chosen_class: self.player.equipped_class,
                forest_progress: true,
                alternate_checkpoint,
                in_forest,
                souls: Some(self.player.souls),
                inventory: Some(self.inventory.clone()),
            }
            .try_save()
        });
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
                crate::game::save::SavePaths::for_file(checkpoint_path(save.alternate_checkpoint));
            crate::game::save::load_with_backup::<Checkpoint>(&cp_paths).into_option()
        } else {
            None
        };
        let part = snapshot
            .as_ref()
            .filter(|_| resume)
            .map_or(part, |s| s.part);
        let mut scene = Self::new(class, part, souls);
        scene.inventory = save.inventory.unwrap_or_default();
        if let Some(mut data) = snapshot {
            if let Some(index) = data.rooms.iter().position(|r| r.0 == part) {
                let (_, map, items) = data.rooms.swap_remove(index);
                if let Some(config) = scene.area_config.get_part(part) {
                    (scene.map_grid, scene.ground_items) = update_room(config, map, items);
                }
            }
            scene.visited = data.rooms;
            if data.slain {
                scene.boss.restore_fallen();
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
        let mut scene = ForestScene::new(Some(ClassKind::Knight), ForestPartId::DeepForest, 61);
        scene.ground_items[0].collected = true;
        scene.map_grid.reveal(40., 40., 20.);
        scene.switch_to_part(ForestPartId::CastleKeep, (240., 206.));
        let input = InputState::new();
        scene.update(1. / 60., &input, &bank);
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
        assert_eq!(scene.player.souls, 61 + reward);
        assert!(scene.victory_banner_timer > 3.0);
        for _ in 0..60 {
            scene.update(1. / 60., &input, &bank);
        }
        let mut banner = Framebuffer::new(120, 80);
        scene.draw_victory_banner(&mut banner);
        assert!(banner.pixels.contains(&Palette::TEXT_GOLD));
        let saved = SaveData::load();
        assert!(saved.in_forest);
        let mut restored = ForestScene::from_checkpoint(
            saved.chosen_class,
            ForestPartId::Chapel,
            saved.souls.unwrap(),
            true,
        );
        assert_eq!(restored.current_part_id, ForestPartId::CastleKeep);
        assert!(restored.boss.phase == Phase::Fallen);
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
