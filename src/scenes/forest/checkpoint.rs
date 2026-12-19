use super::*;
use crate::game::classes::SaveData;
use serde::{Deserialize, Serialize};
use std::{fs, io};

type Room = (ForestPartId, MapGrid, Vec<GroundItem>);

#[derive(Serialize, Deserialize)]
struct Checkpoint {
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
            part: self.current_part_id,
            rooms,
            slain: self.boss.phase == Phase::Fallen,
            stain: self.stain_part.zip(self.bloodstain.clone()),
        };
        let alternate_checkpoint = !SaveData::load().alternate_checkpoint;
        let result = (|| -> io::Result<()> {
            fs::write(
                "forest-checkpoint.tmp",
                ron::to_string(&data).map_err(io::Error::other)?,
            )?;
            fs::rename(
                "forest-checkpoint.tmp",
                checkpoint_path(alternate_checkpoint),
            )
        })();
        let result = result.and_then(|_| {
            SaveData {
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
            fs::read_to_string(checkpoint_path(save.alternate_checkpoint))
                .ok()
                .and_then(|s| ron::from_str::<Checkpoint>(&s).ok())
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
                if map.width == scene.world.width
                    && map.height == scene.world.height
                    && map.explored.len() == map.width * map.height
                {
                    scene.map_grid = map;
                    scene.ground_items = items;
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
                "forest-checkpoint.ron",
                "forest-checkpoint-alt.ron",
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
        restored.switch_to_part(ForestPartId::DeepForest, (40., 40.));
        assert!(restored.ground_items[0].collected);
        assert!(restored.map_grid.explored[40 * restored.map_grid.width + 40]);
        restored.switch_to_part(ForestPartId::CastleKeep, (240., 150.));
        restored.update(1. / 60., &input, &bank);
        assert_eq!(restored.player.souls, 61 + reward);
        assert!(!restored.boss.active());
    }
}
