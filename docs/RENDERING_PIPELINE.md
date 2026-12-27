# Atrocitus — Current Rendering Pipeline

Documents the live rendering architecture as of commit `9196ba3` (prior to Phase 3 hybrid backend extraction).

---

## 1. Dual-Layer Model

Atrocitus draws two layers every frame:
1. **`Framebuffer`** — logical pixel canvas of `W × 2H` (plus an optional `2W × 2H` `detail` supersampling buffer resolved into `2×2` Unicode quadrant blocks `▘▝▀▖▌▞▛▗▚▐▜▄▙▟█`).
2. **`UiCanvas`** — crisp `W × H` monospace character grid anchored directly in terminal cells (`─ │ ┌ ┐ └ ┘`, `unicode-width` wrapping). Where `UiCell` is present it replaces the underlying quadrant cell; where `None`, the graphics layer shows through cleanly.

Terminal output is produced by `DiffRenderer` (`src/engine/renderer.rs`), comparing `curr_cells` against `prev_cells`, emitting 24-bit TrueColor ANSI escapes only for changed cells inside DEC Synchronized Output (`\x1b[?2026h` .. `\x1b[?2026l`), and skipping flush entirely when zero cells change.

---

## 2. Exploration Pipeline (`LobbyScene`, `ForestScene` Pre-Boss)

1. **Background / Horizon:**
   - `LobbyScene`: Colosseum parallax sky + blood moon (`World::draw_parallax_sky`) + baked arena ground (`World::draw_ground`).
   - `ForestScene`: Next-area horizon silhouette (`terrain::draw_next_area_horizon`: `Chapel → AutumnWoods`, `AutumnWoods → DeepForest`, `DeepForest → CastleKeep`, `CastleKeep → Ashen Colosseum`) + `World::draw_ground` (includes baked static contact AO and next-area border pixels).
2. **Ground-Layer Entities:** Bloodstains, bonfire sprite, hazard puddles, ground item soul orbs (recorded in `glows`).
3. **Y-Sorted Queue:**
   - Props rendered via `Sprite::draw_soft_edge` (lower-alpha bevels on dark outer outline corners; crisp interiors).
   - Active `FogWallGate` entries draw continuous multi-octave sine mist clipped strictly inside the pointed stone arch opening (`lx = 5..=32`, `ly = fog_gate_inner_top(lx)..=35`) before `bank.fog_wall_gate.draw_soft_edge`.
   - Player, NPCs, and enemies snapshot their tiny local bounding box, render, and apply a 1 px light-facing Fresnel-style rim highlight (`apply_entity_rim` using `nearest_light_rim`, skipping bright eyes/accents `max(r,g,b) > 220`).
   - Enemy emissive eyes/poison tokens are recorded in `glows`.
4. **Effects & Horizon Preservation:** Projectiles, particles, Colosseum light shafts (lobby), and unobstructed next-area horizon border pixels preserved in `glows` so dark silhouettes remain legible far from torches.
5. **Edge-Directed `2×2` Upscale:** `Framebuffer::upscale_edge_directed_to_detail` performs Scale2x/EPX silhouette beveling from `W×2H` into `2W×4H` (`detail`) while keeping flat interiors, eyes, and `glows` crisp and remapping `glows` indices.
6. **Full `2×` Lighting & Post-Processing on `detail`:**
   - Soft directional radial shadows (`LightingEngine::render_shadows`, `(1 - r²)^1.45` falloff + subtle moon skew `(-0.30, 0.22)`).
   - ACES filmic tone-mapped lighting (`LightingEngine::apply_lighting` + `tone_map_channel`, ambient readability floor `>= (76, 82, 102)`).
   - Restore surviving `detail_glows` (filtered so occluded pixels never shine through sprites).
   - Sparse thresholded separable emissive bloom (`PostProcessor::apply_emissive_bloom(detail, 185, 0.44, 3)`).
   - Drifting ground fog (lobby) / traversal fade (forest).
   - Static 4×4 ordered Bayer anti-banding dither (`PostProcessor::apply_film_grain`, zero frame-to-frame noise churn).
   - Vignette (`0.40` lobby / `0.38` forest).
7. **Resolve & Crisp Overlays:** `fb.resolve_detail()` averages subpixel pairs back to logical pixels while keeping `detail` ready for `Framebuffer::quadrants()`. Bonfire prompts, floating combat text, victory banners, F6 debug hitboxes, and `UiCanvas` render afterward at crisp logical resolution.

---

## 3. 3D Perspective Boss Arena Pipeline (`src/scenes/forest/arena.rs`)

Active during the Dread Keep `Blighted Greatwood` encounter (`stage_center.is_some()` and `boss.perspective()`):

1. `fb.begin_detail()` allocates/reuses the `2W×4H` detail buffer directly.
2. `View` uses full 360-degree `yaw` (`0.0` = North `-Y`), with `View::project` and `View::ground` as exact orthonormal inverses across all blends and supported resolutions.
3. Per-column 4-wall raycasting (`col_walls` via `View::raycast_keep_wall` with backface and behind-plane culling) and per-row ground scanlines render sky, keep ramparts, ground flagstones, telegraphs (`RootSpike`, `SeedPod`, `HandSweep`, `AoEStomp`), and stomp shockwave rings.
4. Props, Greatwood (`draw_projected_tree`), and player (`player.draw_in_view`) are depth-sorted by camera-space depth `view.depth(x, y)` and composited via `billboard()` (nearest-neighbor opaque interiors, premultiplied-alpha `filtered_edge` on boundaries).
5. `glows` are retained strictly where unoccluded, `arena_light.apply_lighting` applies ACES lighting, `glows` are restored, and `PostProcessor::apply_emissive_bloom(detail, 185, 0.46, 3)` blooms weak-point sacs and sparks.
6. Static Bayer dither + vignette (`0.26`) → `fb.resolve_detail()` → projected floating text, victory banner, boss HP bar, and `UiCanvas`.

---

## 4. Known Bottlenecks (To Address in Phases 2 & 4)

- Per-frame heap allocations in `upscale_edge_directed_to_detail`, `apply_emissive_bloom`, `apply_drifting_fog`, `apply_entity_rim`, `render_arena`, and `ForestScene::render` (`part_cfg.clone()`).
- Cell-by-cell ANSI write loop in `DiffRenderer` without dirty-region skipping or same-style run batching.
- Fixed `16×16` `SpatialHash` clamping on forest maps wider than `512 px`.
- Actual measured timings are recorded in [PERFORMANCE_BASELINE.md](PERFORMANCE_BASELINE.md).
