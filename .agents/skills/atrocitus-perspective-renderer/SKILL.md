---
name: atrocitus-perspective-renderer
description: Modify the dual-layer terminal renderer, player-oriented 3D perspective camera, lighting, post-processing, or frame pacing in Atrocitus. Use when editing src/engine/renderer.rs, src/engine/framebuffer.rs, src/engine/lighting.rs, src/engine/postprocess.rs, src/game/camera.rs, src/main.rs, or View in src/scenes/forest/arena.rs.
---

# Atrocitus Perspective & Rendering Pipeline

Atrocitus renders a dual layer: `Framebuffer` (`W x 2H` half-blocks `▀`, or `2x2` quadrant blocks `▘▝▀▖▌▞▛▗▚▐▜▄▙▟█` via `begin_detail`/`resolve_detail`) beneath `UiCanvas` (`W x H` real monospace cells).

## Player-Oriented 3D Camera (`src/scenes/forest/arena.rs`)
- `View` supports full 360-degree `yaw` (`0.0` = North `-Y`; turning left decreases `yaw`, turning right increases `yaw`).
- **`View::project` and `View::ground` must remain exact inverses** across all `blend` values (`0.0..=1.0`), all `yaw` values, and all required resolutions (`120x80`, `160x100`, `200x120`).
- Prevent static-mouse spin loops: update `arena_aim_world` only on `mouse_moved || mouse_left_just_pressed || mouse_right_just_pressed`, holding `arena_aim_hold` briefly so camera smoothing finishes cleanly without rotating endlessly.
- Keep `A`/`D` camera-relative steering and keyboard turning working in `player.rs` (`update_with_gear_in_view` and `draw_in_view`).
- Depth-sort arena props, boss, and player by camera-space depth `view.depth(x, y)` (never world `y` when `yaw != 0`).
- Raycast all four keep rampart walls once per column (`col_walls`) and compute ground scanline increments once per row.

## Smoothness & Clarity Invariants
- Keep `DiffRenderer::render` wrapped in DEC Synchronized Output (`\x1b[?2026h` ... `\x1b[?2026l`) and skip flushing when zero cells changed.
- Never replace static anti-banding Bayer dither (`PostProcessor::apply_film_grain`) with per-frame high-amplitude random noise — it causes cell-diff churn and terminal flicker.
- Preserve emissive `glows` pixels (boss weak points, enemy eyes/poison) by filtering `glows.retain(|(i, c)| fb.pixels[*i] == *c)` before `apply_lighting` and restoring them afterward.
- In `billboard()`, use nearest-neighbor sampling for fully opaque interior texels and premultiplied-alpha `filtered_edge` only on alpha boundary texels so outlines and eyes stay sharp.
- Use frame-rate independent exponential smoothing (`1.0 - (-k * dt).exp()`) for cameras and yaw tracking.

## Verification
- `cargo test engine::`
- `cargo test scenes::forest::arena::tests::floor_picking_inverts_the_transition_at_all_supported_sizes`
- `cargo test scenes::forest::arena::tests::player_oriented_camera_turns_with_player_and_steers_forward`
