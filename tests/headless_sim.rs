//! Headless integration tests confirming core simulation, spatial hashing,
//! combat resolution, deterministic RNG, and versioned save recovery run
//! without initializing a terminal, renderer, or audio backend.

use atrocitus::engine::input::{InputState, VirtualKey};
use atrocitus::game::classes::{ClassKind, SaveData};
use atrocitus::game::combat::{CombatData, HeightBand, Hitbox, HitboxShape, SpatialHash};
use atrocitus::game::combat_system::{CombatStepConfig, step_combat};
use atrocitus::game::core::{EntityIdGen, InterpolationState, SimRng};
use atrocitus::game::enemy::{Enemy, EnemyKind, EnemyState};
use atrocitus::game::particles::ParticleSystem;
use atrocitus::game::player::Player;
use atrocitus::game::save::{LoadOutcome, SAVE_SCHEMA_VERSION, SavePaths, load_with_backup, write_atomic_with_backup};
use atrocitus::game::world::{ForestAreaConfig, ForestPartId, World};

#[test]
fn headless_simulation_moves_fights_and_indexes_past_512px() {
    let area = ForestAreaConfig::fallback_default();
    let deep = area.get_part(ForestPartId::DeepForest).unwrap();
    let world = World::build_forest_part(deep);
    let combat_data = CombatData::default();

    // Verify dynamic SpatialHash covers the entire expanded 785x515 Gloomwood map.
    let mut hash = SpatialHash::with_bounds(world.width as f32, world.height as f32);
    assert!(hash.cols() * 32 >= world.width);
    assert!(hash.rows() * 32 >= world.height);

    let mut player = Player::with_stats(680.0, 220.0, &combat_data);
    player.set_class(Some(ClassKind::Knight));
    let mut enemies = vec![Enemy::new(1, EnemyKind::Worm, 694.0, 220.0, &combat_data)];
    let mut projectiles = Vec::new();
    let mut puddles = Vec::new();
    let mut floating = Vec::new();
    let mut particles = ParticleSystem::new(32);
    let mut hitboxes = vec![Hitbox {
        origin: (680.0, 212.0),
        shape: HitboxShape::Circle { radius: 28.0 },
        band: HeightBand::All,
        damage: 99,
        knockback: 0.0,
        knockback_dir: (1.0, 0.0),
        is_player: true,
        hit_stop: 0,
        status: None,
    }];

    // Move slightly using InputState without touching crossterm/terminal.
    let mut input = InputState::new();
    input.press_key_for_test(VirtualKey::D);
    let start_x = player.x;
    player.update(
        1.0 / 60.0,
        &input,
        (720.0, 220.0),
        &world,
        &mut projectiles,
        &mut puddles,
        &mut hitboxes,
        &mut floating,
        &mut particles,
        &combat_data,
    );
    assert!(player.x >= start_x);

    step_combat(
        1.0 / 60.0,
        CombatStepConfig {
            emit_kill_feedback: true,
            use_enemy_contact_radius: false,
        },
        &mut player,
        &mut enemies,
        &world,
        &mut hash,
        &mut hitboxes,
        &mut projectiles,
        &mut puddles,
        &mut floating,
        &mut particles,
        &combat_data,
        |_, _| false,
    );

    assert_eq!(enemies[0].state, EnemyState::Dead);
    assert!(player.souls > 0);

    // Deterministic simulation utilities remain repeatable.
    let mut rng_a = SimRng::seeded(1337);
    let mut rng_b = SimRng::seeded(1337);
    assert_eq!(rng_a.range_f32(0.0, 10.0), rng_b.range_f32(0.0, 10.0));
    let mut ids = EntityIdGen::new();
    assert_ne!(ids.alloc(), ids.alloc());
    let mut interp = InterpolationState::new(0.0, 0.0);
    interp.snapshot(10.0, 20.0);
    assert_eq!(interp.sample(0.25), (2.5, 5.0));
}

#[test]
fn legacy_v0_save_migrates_and_backup_recovers_corrupt_primary() {
    let dir = std::env::temp_dir().join(format!(
        "atrocitus-phase2-save-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let paths = SavePaths::in_dir(&dir, "save.ron");

    // Legacy v0 file omits `schema_version` completely.
    std::fs::write(&paths.primary, "(chosen_class:Some(Mage),souls:Some(321))").unwrap();
    match load_with_backup::<SaveData>(&paths) {
        LoadOutcome::Loaded(save) => {
            assert_eq!(save.chosen_class, Some(ClassKind::Mage));
            assert_eq!(save.souls, Some(321));
            assert_eq!(save.schema_version, 0);
            // Save with schema version, then write a second snapshot so `.bak` holds 321.
            let mut upgraded = save;
            upgraded.schema_version = SAVE_SCHEMA_VERSION;
            write_atomic_with_backup(&paths, &upgraded).unwrap();
            upgraded.souls = Some(777);
            write_atomic_with_backup(&paths, &upgraded).unwrap();
        }
        other => panic!("expected legacy save to load cleanly, got {other:?}"),
    }

    // Corrupt primary save and verify fallback recovers intact `.bak`.
    std::fs::write(&paths.primary, "not valid ron {{{").unwrap();
    match load_with_backup::<SaveData>(&paths) {
        LoadOutcome::RecoveredFromBackup(save) => {
            assert_eq!(save.schema_version, SAVE_SCHEMA_VERSION);
            assert_eq!(save.souls, Some(321));
        }
        other => panic!("expected recovery from backup, got {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deterministic_fixed_step_replay_produces_identical_snapshots() {
    fn run_replay() -> (f32, f32, i32, f32, f32, u32, usize, u64) {
        let area = ForestAreaConfig::fallback_default();
        let chapel = area.get_part(ForestPartId::Chapel).unwrap();
        let world = World::build_forest_part(chapel);
        let combat_data = CombatData::default();
        let mut hash = SpatialHash::with_bounds(world.width as f32, world.height as f32);
        let mut player = Player::with_stats(chapel.player_spawn.0, chapel.player_spawn.1, &combat_data);
        player.set_class(Some(ClassKind::Knight));
        let mut enemies = vec![Enemy::new(1, EnemyKind::Worm, chapel.player_spawn.0 + 18.0, chapel.player_spawn.1, &combat_data)];
        let mut projectiles = Vec::new();
        let mut puddles = Vec::new();
        let mut hitboxes = Vec::new();
        let mut floating = Vec::new();
        let mut particles = ParticleSystem::new(32);
        let mut rng = SimRng::seeded(0xA720_C170);

        for tick in 0..90u32 {
            let mut input = InputState::new();
            if tick < 20 {
                input.press_key_for_test(VirtualKey::D);
            } else if tick == 20 {
                input.press_key_for_test(VirtualKey::Space);
            } else if tick == 45 {
                input.inject_mouse_button(true, true);
            } else if tick == 55 {
                input.inject_mouse_button(false, true);
            }
            let aim = (player.x + 28.0, player.y);
            player.update(
                1.0 / 60.0,
                &input,
                aim,
                &world,
                &mut projectiles,
                &mut puddles,
                &mut hitboxes,
                &mut floating,
                &mut particles,
                &combat_data,
            );
            step_combat(
                1.0 / 60.0,
                CombatStepConfig {
                    emit_kill_feedback: true,
                    use_enemy_contact_radius: false,
                },
                &mut player,
                &mut enemies,
                &world,
                &mut hash,
                &mut hitboxes,
                &mut projectiles,
                &mut puddles,
                &mut floating,
                &mut particles,
                &combat_data,
                |_, _| false,
            );
            let _ = rng.next_u64();
        }
        (
            player.x,
            player.y,
            player.hp,
            player.stamina,
            player.posture,
            player.souls,
            enemies.iter().filter(|e| e.state != EnemyState::Dead).count(),
            rng.next_u64(),
        )
    }

    assert_eq!(run_replay(), run_replay());
}

#[test]
fn multi_slot_saves_migrate_and_recover_independently() {
    let dir = std::env::temp_dir().join(format!(
        "atrocitus-phase12-slots-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    ));
    std::fs::create_dir_all(&dir).unwrap();

    for slot in 1..=3u32 {
        let paths = SavePaths::in_dir(&dir, &format!("slot_{slot}.ron"));
        // Seed legacy v0 save omitting schema_version
        std::fs::write(
            &paths.primary,
            format!("(chosen_class:Some(Knight),souls:Some({}))", slot * 100),
        )
        .unwrap();
        let LoadOutcome::Loaded(mut save) = load_with_backup::<SaveData>(&paths) else {
            panic!("slot {slot} legacy load failed");
        };
        assert_eq!(save.souls, Some(slot * 100));
        save.schema_version = SAVE_SCHEMA_VERSION;
        write_atomic_with_backup(&paths, &save).unwrap();

        save.souls = Some(slot * 1000);
        write_atomic_with_backup(&paths, &save).unwrap();

        std::fs::write(&paths.primary, "corrupt{{{").unwrap();
        let LoadOutcome::RecoveredFromBackup(recovered) = load_with_backup::<SaveData>(&paths) else {
            panic!("slot {slot} backup recovery failed");
        };
        assert_eq!(recovered.souls, Some(slot * 100));
    }

    let _ = std::fs::remove_dir_all(&dir);
}
