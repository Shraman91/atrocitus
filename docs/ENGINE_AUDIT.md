# Atrocitus — Engine & Repository Audit (Phase 1)

**Commit audited:** `9196ba3` (with `save.ron` untracked from Git index during Phase 1)  
**Toolchain:** `rustc 1.97.1` / `cargo 1.97.1` (Rust edition 2024)  
**Dependencies (7):** `crossterm 0.29.0`, `image 0.25.10`, `rand 0.10.3`, `rodio 0.22.2`, `ron 0.8`, `serde 1.0.229`, `unicode-width 0.2`

---

## 1. Module Footprint

56 Rust source files (~26.7k lines total). Largest modules:

| Lines | File | Primary Responsibility |
|---:|---|---|
| 4,135 | `src/assets/sprites.rs` | Procedural sprites, outlines, rim/soft-edge helpers, `SpriteBank` |
| 2,524 | `src/assets/boss_sprites.rs` | Shared `BOSS_PARTS` rig, weak points, core, FX frames |
| 1,841 | `src/scenes/forest.rs` | Forest exploration, combat loop, fog gates, horizon rendering |
| 1,815 | `src/game/player.rs` | Movement, input handling, combat frame-data, animation, rendering |
| 1,732 | `src/scenes/forest/arena.rs` | Greatwood encounter, 3D `View` projection, wall raycasting, billboards |
| 1,158 | `src/scenes/lobby.rs` | Ashen Colosseum hub, NPCs, combat loop, 2× lighting/bloom rendering |
| 1,032 | `src/game/world.rs` | RON config loading, Colosseum & forest terrain builders, props, colliders |
| 848 | `src/game/combat.rs` | Height bands, hitboxes, projectiles, puddles, `SpatialHash`, `CombatData` |
| 732 | `src/game/enemy.rs` | Enemy state machine, status effects, rendering |
| 597 | `src/scenes/mod.rs` | `Scene` trait, `SceneManager`, fade state, multi-res tests |

---

## 2. Subsystem Audit

### 2.1 Game Loop & Timing (`src/main.rs`, `src/engine/timing.rs`)
- Fixed timestep accumulator (`TARGET_FPS = 60`, `FIXED_DT_SECS = 1.0 / 60.0`), spiral-of-death clamp (`100ms` max frame dt, max `5` catch-up steps per tick).
- Hybrid coarse `thread::sleep` + 2ms `spin_loop` frame pacing in `main.rs`.
- **Issue:** `#![allow(dead_code)]` at `src/main.rs:1` suppresses unused-code diagnostics across the entire crate.
- **Issue:** Live loop directly couples `crossterm::event`, `TerminalGuard`, `DiffRenderer`, `SceneManager`, `CursorRenderer`, and `audio::initialize()`.

### 2.2 Terminal & Input (`src/engine/terminal.rs`, `src/engine/input.rs`)
- `TerminalGuard` enables raw mode, alternate screen, bracketed paste, mouse capture, and best-effort Kitty keyboard enhancement flags; restores state in `Drop` and via panic hook.
- **Platform Risk:** `src/engine/input.rs:11-39` contains the **only `unsafe` code in the repository** — Windows-only `GetAsyncKeyState` FFI. Linux and macOS rely on `120ms` / `100ms` release timeouts on terminals without Kitty release events.
- **Input Coupling:** `map_crossterm_key` aliases `W/A/S/D` to both letter keys and arrow keys (`VirtualKey::W` + `VirtualKey::Up`), tangling movement and UI bindings, and allocates a fresh `Vec<VirtualKey>` per key event.
- **Allocation:** `InputState::begin_frame` allocates `expired: Vec<VirtualKey>` each frame when keys expire.
- **Compatibility Risk:** `verify_truecolor_support()` checks a fixed environment-variable allowlist with no CLI override flag.

### 2.3 Framebuffer & Renderer (`src/engine/framebuffer.rs`, `src/engine/renderer.rs`)
- `Framebuffer` supports logical `W×2H` pixels plus an optional `2W×2H` `detail` buffer (`begin_detail`, `upscale_edge_directed_to_detail`, `resolve_detail`, `quadrants`).
- `DiffRenderer` renders real monospace `UiCanvas` cells over `2×2` Unicode quadrant blocks (`▘▝▀▖▌▞▛▗▚▐▜▄▙▟█`) or `1×2` half-blocks (`▀`), wrapped in DEC Synchronized Output (`\x1b[?2026h` .. `\x1b[?2026l`), skipping flush when zero cells change.
- **Phase 1 Addition:** Extracted non-behavioral `DiffRenderer::encode_to` (`encode_diff_frame`) so headless benchmarks can measure ANSI encoding time and bytes/frame identically to stdout.
- **Allocation:** `upscale_edge_directed_to_detail` allocates `is_glow: Vec<bool>`, clones all `fb.pixels`, and allocates `detail_glows` every frame.
- **Optimization Gap:** `DiffRenderer` writes ANSI sequences cell-by-cell without reusable encoding buffers, dirty-region tracking, or run-length batching of same-attribute spans.

### 2.4 Lighting & Post-Processing (`src/engine/lighting.rs`, `src/engine/postprocess.rs`)
- Soft directional radial shadows with slight moon skew, ACES filmic rational tone mapping (`tone_map_channel`), nearest-light 1 px sprite rim lighting (`nearest_light_rim`), sparse separable Gaussian emissive bloom (`apply_emissive_bloom`), drifting ground fog, static 4×4 Bayer anti-banding dither (`apply_film_grain`), and circular vignette.
- **Allocation:** `apply_emissive_bloom` allocates `weights`, `horiz`, and `blurred` float buffers every frame at `2W×2H` (see `docs/PERFORMANCE_BASELINE.md` for exact byte counts). `apply_drifting_fog` allocates `wave1` and `x_phase` vectors per frame.
- **Allocation:** `apply_entity_rim` in `src/assets/sprites.rs` allocates `drawn: Vec<bool>` per entity per frame.
- **Duplication:** The entire `2×` upscale → shadows → ACES lighting → restore glows → bloom → Bayer dither → vignette block is duplicated between `src/scenes/lobby.rs` and `src/scenes/forest.rs`.

### 2.5 Sprites & Assets (`src/assets/sprites.rs`, `src/assets/boss_sprites.rs`, `src/assets/enemy_sprites.rs`)
- Procedural `Sprite` system (`18×30` player/class layers, props, NPCs) plus rectangular character-grid `CharSprite`/`BossPart` rigs.
- Invariants verified by `assets::boss_sprites::tests` and `assets::enemy_sprites::tests` (including `rig_matches_the_composite_pose`).
- **Maintainability:** All pixel art is hardcoded in Rust source (>6,900 lines across 3 files), with no external PNG+metadata atlas pipeline yet (targeted for Phase 6).

### 2.6 Perspective Camera & Boss Encounter (`src/scenes/forest/arena.rs`)
- Full 360-degree player-oriented `View` with exact `View::project` / `View::ground` inverses (verified across `120×80`, `160×100`, `200×120`, multiple blends and yaws).
- Calm camera tracking with `CAM_DEADZONE = 0.16`, `CAM_FOLLOW_RATE = 1.65`, `CAM_MAX_YAW_SPEED = 1.25`, held steady during WASD dodge rolls.
- 4 attacks (`RootSpike`, `SeedPod`, `HandSweep`, `AoEStomp`) with ground telegraphs, single-hit sweep flag, shockwave ring, and `SoundCue` audio hooks.
- Backface/behind-plane culling in `raycast_keep_wall` handles the expanded `CastleKeep` arena (`stage_radius = 92.0`).
- **Allocation:** `render_arena` allocates `pose = Framebuffer::new(224, 184)`, `emissive: Vec<bool>`, `tile = Framebuffer::new(96, 96)`, temporary FX framebuffers, `col_walls`, `order`, and cloned `lights` every frame.

### 2.7 Collision, Pathfinding & Combat (`src/game/combat.rs`, `src/engine/pathfinding.rs`, `src/game/enemy.rs`, `src/game/player.rs`)
- **Defect — `SpatialHash` Bounds (`src/game/combat.rs:384-420`):** Fixed `16×16` grid at `32.0` px cell size covers only `512×512`, whereas all four forest areas exceed `512 px` width (`Chapel: 670×435`, `AutumnWoods: 740×470`, `DeepForest: 785×515`, `CastleKeep: 665×425`). Entities at `x >= 512` clamp into column 15, degrading broadphase efficiency in the eastern halves of maps.
- **Unused Code:** `NavGrid::find_path` is only exercised in tests (`terrain::tests` and `pathfinding::tests`); live enemy AI does not use A* navigation.
- **Allocation:** `NavGrid::run_astar` allocates `dist`, `parent`, and `BinaryHeap` per call.
- **Coupling & Duplication:** `player.rs` (1,815 lines) mixes input, movement physics, combat hitboxes, global audio calls, particles, floating text, and rendering. Enemy update, contact damage, `SpatialHash` queries, melee collision, projectiles, and puddle ticks are duplicated between `forest.rs` and `lobby.rs`.
- **RNG:** `rand::rng()` is called directly across `bonfire.rs`, `particles.rs`, `forest.rs`, and `title.rs`, preventing deterministic replay without seeded streams.

### 2.8 World, Persistence & Data Loaders (`src/game/world.rs`, `src/game/world/terrain.rs`, `src/game/classes.rs`, `src/scenes/forest/checkpoint.rs`)
- `ForestAreaConfig::fallback_default` and `ColosseumConfig::fallback_default` embed the `.ron` files via `include_str!` (always synchronized).
- **Drift Risk:** `CombatData::load()` falls back to a manually duplicated `CombatData::default()` instead of `include_str!`.
- **Tracked Runtime Save (fixed in Phase 1):** `save.ron` was tracked in Git despite being listed in `.gitignore`. Untracked via `git rm --cached save.ron` while preserving local player data.
- **Save Risks:**
  - Paths (`save.ron`, `save.tmp`, `forest-checkpoint*.ron`, `forest-checkpoint.tmp`) are relative to the current working directory.
  - `SaveData::load()` silently returns `Default` on parse errors, risking silent overwrite on next save.
  - No `schema_version` header, no `.bak` backup recovery, and `save.ron` + `forest-checkpoint*.ron` rename separately rather than as a single versioned transaction.
- **Per-Frame Clone:** `ForestScene::render` clones the entire `ForestPartConfig` every frame (`src/scenes/forest.rs`). `World::get_shadow_casters()` allocates a fresh `Vec<ShadowCaster>` every frame for static props.

### 2.9 Audio (`src/engine/audio.rs`)
- Procedural mono `24 kHz` synthesis for all 17 `SoundCue` variants via `rodio 0.22`, guarded by `ATROCITUS_MUTE` and an `85ms` per-cue cooldown.
- Global `OnceLock` state makes per-instance headless audio mocking harder (partially mitigated by `set_sink`).
- **Platform Note:** Linux requires `libasound2-dev` and `pkg-config` for ALSA playback support.

### 2.10 Documentation, Formatting & Missing Regression Tests
- **Outdated Docs:** `ARCHITECTURE.md` and `PROGRESS.md` lagged behind the live engine (documented pre-quadrant rendering, smaller room sizes, and 25–26 tests instead of 58).
- **Formatting Drift:** `cargo fmt --all -- --check --files-with-diff` reports 44 files (42 pre-existing plus `src/engine/renderer.rs` and `src/baseline_bench.rs` touched in Phase 1; un-reformatted intentionally to keep Phase 1 diffs minimal).
- **Line Endings:** Mixed LF/CRLF across `src/` and `data/`.
- **Missing Tests:** `SpatialHash` beyond `512 px`, corrupted/truncated save recovery, `DiffRenderer` byte count & zero-change skip, deterministic headless input replay, and cross-platform CI execution.

---

## 3. Prioritized Backlog Entering Phase 2

1. Fix `SpatialHash` sizing dynamically from world dimensions (Phase 2).
2. Extract reusable scratch buffers for `Framebuffer::detail`, `apply_emissive_bloom`, `apply_entity_rim`, `render_arena`, and `get_shadow_casters` (Phase 2 / Phase 4 / Phase 12).
3. Separate simulation from `InputState` / `audio::play` / rendering; deduplicate `forest.rs` and `lobby.rs` combat & `2×` render orchestration (Phase 2–3).
4. Add `schema_version`, backup `.bak` recovery, and platform data directory support for saves (Phase 2 / Phase 10).
5. Migrate `CombatData::default()` fallback to `include_str!("../../data/combat.ron")` (Phase 2).
6. Decide on a dedicated `cargo fmt` cleanup commit and `.gitattributes` line-ending normalization before enforcing strict fmt gating in CI.
