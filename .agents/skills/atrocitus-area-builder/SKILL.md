---
name: atrocitus-area-builder
description: Add or modify rooms, fog walls, trails, props, enemy squads, and ground loot in Atrocitus. Use when editing data/areas/forest.ron, data/colosseum.ron, src/game/world.rs, src/game/world/terrain.rs, or src/scenes/forest/checkpoint.rs.
---

# Atrocitus Area Builder

World geometry and encounters are RON-data-driven with Rust code fallbacks.

## Workflow
1. Edit `data/areas/forest.ron` (or `data/colosseum.ron`) and keep the corresponding fallback struct defaults in `src/game/world.rs` in sync.
2. When adding props, verify `PropType` handling in `World::get_prop_sprite`, `World::get_shadow_casters`, and collision setup.
3. Ensure every trail connects landmarks and ground items cleanly without overlapping colliders, and keep fog wall spawns unobstructed.
4. Keep `stage_center` / `stage_radius` clear of interior pillars so the 3D boss arena camera and attacks stay readable.
5. Respect save migration in `src/scenes/forest/checkpoint.rs` (`update_room`): expanding a room must preserve existing `MapGrid` exploration and already-collected `GroundItem` flags while appending newly placed loot.

## Verification
- `cargo test game::world::terrain::tests::marked_trails_fit_the_player_and_link_to_landmarks`
- `cargo test scenes::forest::checkpoint::tests::an_old_room_keeps_its_survey_and_collected_loot_when_expanded`
- `cargo test scenes::tests::test_area1_forest_four_parts_and_fog_walls`
