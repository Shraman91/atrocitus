---
name: atrocitus-boss-encounter
description: Add, tune, or debug boss fights, attack patterns, weak points, and synthesized audio cues in Atrocitus. Use when editing src/scenes/forest/arena.rs, src/assets/boss_sprites.rs, data/combat.ron, src/engine/audio.rs, or src/scenes/forest/checkpoint.rs.
---

# Atrocitus Boss Encounter Workflow

The Dread Keep boss encounter (`Blighted Greatwood`) is driven by `Encounter` in `src/scenes/forest/arena.rs`, rig art in `src/assets/boss_sprites.rs`, tuning in `data/combat.ron`, and synthesized SFX in `src/engine/audio.rs`.

## Adding or Tuning an Attack
1. Represent attacks explicitly in `BossAttack` (`RootSpike`, `HandSweep`, `SeedPod`, `AoEStomp`) and update `from_index`, `callout`, `attack_duration`, and `warning_radius`.
2. Structure every attack as clear `WINDUP` → `IMPACT` (or active sweep window) → recovery:
   - Pair visual ground telegraphs in `render_arena` with exact hit geometry in `update_arena` (circles for root/pod/stomp, arc wedge + single-hit `sweep_hit_landed` flag for `HandSweep`).
   - Animate the rig in `Encounter::pose` (e.g., lift/slam offset for `AoEStomp`, pulled-back/sweeping arm offset for `HandSweep`).
   - Surface a short atmospheric telegraph cue in `draw_greatwood_health` (`telegraph_callout()`).
   - Keep `impact_damage`, `attack_speed`, `sac_health`, `core_health`, and `soul_reward` driven by `data/combat.ron` (`GreatwoodConfig`).
3. Ensure attack index `0` remains `RootSpike` (including `double_root` when `exposed()`) unless updating the deterministic tempo/retarget tests intentionally.

## Synthesized Audio Cues (`src/engine/audio.rs`)
- Add variants to `SoundCue`, append them to `SoundCue::ALL`, update the array length, and add `SoundLayer` tuples in `render()`.
- Keep peak amplitude between `0.04` and `0.5`, length between `1_000` and `48_000` samples, start at `0.0`, and end with `|sample| < 0.001` (enforced by `each_cue_has_a_short_audible_signal_with_headroom`).

## Checkpoint & Reward Semantics (`src/scenes/forest/checkpoint.rs`)
- Victory saves `slain = true` and pays `soul_reward` once; revisiting `CastleKeep` or choosing Continue must never respawn or double-pay the boss.

## Tests to Run
- `cargo test scenes::forest::arena::tests`
- `cargo test engine::audio::tests`
- `cargo test scenes::forest::checkpoint::tests`
