---
name: atrocitus-sprite-authoring
description: Author, polish, and validate pixel/character-grid sprites for players, NPCs, enemies, and bosses in Atrocitus. Use when editing src/assets/sprites.rs, src/assets/enemy_sprites.rs, src/assets/boss_sprites.rs, src/assets/palette.rs, or src/game/equipment.rs.
---

# Atrocitus Sprite Authoring

Atrocitus has two sprite systems. Follow the conventions of the one you are editing so silhouettes stay readable on dark TrueColor terminal backgrounds.

## 1. Procedural `Sprite` System (`src/assets/sprites.rs`, `src/assets/palette.rs`)
- Humanoid bodies and `ClassGearSet` layers are `18x30` (Blacksmith is `22x34`; Acid Sludge is `26x20`).
- Use the 4 base directions (`South`, `North`, `East`, `SouthEast`) plus `flip_x` mirroring.
- Composite depth order lives in `src/game/equipment.rs` (`draw_composite`) — update it if adding a layer slot.
- Keep figure-ground separation strong against dark stone floors (`STONE_DARK`/`STONE_MID`):
  - Outline with `Palette::OUTLINE_DARK` (`add_outline`).
  - Use `add_cool_rim(Palette::RIM_LIGHT_COOL)`, which preserves bright highlights, eyes, and emissives (luma >= 185).
  - Avoid dark-on-dark cloth/leather ramps that vanish after `LightingEngine::apply_lighting`.
- Keep `src/scenes/gallery.rs` (`F4`) and `src/scenes/class_select.rs` preview punch-through (`ui.clear_rect(...)`) intact so sprites are never covered by UI cells.

## 2. Character-Grid `CharSprite` / `BossPart` System (`src/assets/enemy_sprites.rs`, `src/assets/boss_sprites.rs`)
- Every frame in a `CharSprite` must be rectangular with identical `(width, height)` across frames; `.` is transparent.
- Only use tokens registered in that module's `palette(ch)` function.
- `enemy_sprites.rs` is bottom-anchored (`feet_x`, `feet_y`). Emissive tokens (`'e'`, `'v'`) are recorded via `Enemy::draw_with_glows` and restored after lighting in `LobbyScene` and `ForestScene`.
- `boss_sprites.rs` uses rig coordinates relative to the trunk feet origin (`x` right, `y` down). Keep `BOSS_PARTS` sorted by ascending `layer`, maintain matching `pivots` per frame, and preserve `WEAK_POINTS` / `CORE_CENTER` / `ARM_HANDS` alignment.
- Emissive tokens (`'<'`, `'>'`, `'E'`, `'F'`, `'f'`, `'v'`, `'z'`) bypass lighting via `glows`.
- Do not break `rig_matches_the_composite_pose`: idle rig frame 0 must match `GREATWOOD_IDLE` pixel for pixel.

## Validation Checklist
- Run `cargo test assets::` (checks rectangular grids, known palette chars, layer sorting, weak-point bounds, and composite pose parity).
- Run `cargo test scenes::tests::test_gallery_and_class_select_sprites_not_obscured_by_ui`.
- Run `cargo test scenes::tests::test_phase2_sprite_quality_and_gallery_coverage`.
