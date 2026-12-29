# Atrocitus — Complete Technical Guide & Architecture Flow

This document describes the complete end-to-end flow and technical architecture of **Atrocitus** across all 12 Next-Gen Hybrid Engine phases. Every path, struct, invariant, formula, CLI flag, and benchmark cited here reflects the actual repository state.

---

## 1. Executive Overview

**Atrocitus** is an original dark-fantasy, souls-like 2.5D/perspective action RPG written in Rust (edition 2024). It is built around one core engineering constraint:

> **One simulation, two first-class presentation backends.**

1. **Terminal-First Default (`default = []`)**: Native 24-bit ANSI TrueColor renderer using Unicode half-blocks (`▀`), `2×2` quadrants (`▘▝▀▖▌▞▛▗▚▐▜▄▙▟█`), or `2×4` Braille patterns, paired with a crisp `1`-cell monospace `UiCanvas`. Zero GPU or windowing dependencies.
2. **Optional Native GPU Window (`--features gpu`)**: Cross-platform `wgpu 30.0` + `winit 0.30.13` window presenting the exact same `Framebuffer` and `UiCanvas` through WGSL shaders (bloom, vignette, optional CRT scanlines, live Blight distortion) and an instanced procedural glyph atlas.

Both modes execute the exact same:
- Fixed-timestep `60 Hz` `SceneManager` simulation
- `InputState` / `InputFrame` gameplay action contract
- Procedural + optional external PNG/RON assets (`SpriteBank`, `AssetRegistry`)
- `data/*.ron` schemas, embedded fallbacks, and validated data-only mods (`--mods-dir`)
- Audio sink (`rodio 0.22.2` synthesized cues or silent mute)
- Versioned save slots and user settings

---

## 2. Workspace & Repository Layout

```text
atrocitus/
├── Cargo.toml                      # Workspace root (default-members = ["."], optional gpu feature)
├── Cargo.lock
├── .github/workflows/
│   ├── ci.yml                      # Windows/Ubuntu/macOS CI (fmt, check, test, clippy, release, gpu)
│   └── release.yml                 # Separate terminal (+editor) and GPU release archive packaging
├── shaders/
│   └── atrocitus.wgsl              # GPU bloom, composite, CRT/vignette/Blight/damage & glyph UI shaders
├── assets/
│   └── README.md                   # Authoring guide for external PNG+RON sprite sheets & atlases
├── data/
│   ├── colosseum.ron               # Ashen Colosseum hub dimensions, lights, shafts & props
│   ├── combat.ron                  # Player/class/enemy stats & Greatwood encounter tuning
│   ├── attacks.ron                 # Declarative startup/active/recovery frame-data table
│   ├── bosses.ron                  # BossCatalog specs (Blighted Greatwood, Hollow Executioner slice)
│   ├── world_graph.ron             # Playable regions, gateways, Blight gates & blueprint expansions
│   ├── lore.ron                    # Branching lore archive & dialogue nodes
│   └── areas/
│       └── forest.ron              # 4-part Area 1 layout (Chapel, AutumnWoods, DeepForest, CastleKeep)
├── crates/
│   └── atrocitus-editor/           # Standalone RON level editor/validator workspace binary (zero GUI deps)
│       ├── Cargo.toml
│       └── src/{lib.rs, main.rs}
├── tests/
│   ├── headless_sim.rs             # Headless combat, SpatialHash, deterministic replay, 3-slot recovery
│   └── headless_render.rs          # RenderBackend multi-res, subcell ANSI, snapshot determinism
├── docs/
│   ├── ENGINE_AUDIT.md             # Phase 1 audit findings
│   ├── IMPLEMENTATION_PLAN.md      # 12-phase engineering roadmap
│   ├── ENGINE_DESIGN.md            # Target module boundaries & CLI contract
│   ├── RENDERING_PIPELINE.md       # Dual-layer / subcell pipeline notes
│   ├── PERFORMANCE_BASELINE.md     # Real measured Phase 1, Phase 4 & Phase 12 benchmarks
│   ├── RELEASE_NOTES.md            # v0.1.0 release notes
│   └── COMPLETE_TECHNICAL_GUIDE.md # This document
└── src/
    ├── lib.rs                      # Library root exposing engine, game, assets, scenes, ui headlessly
    ├── main.rs                     # CLI parsing, save dir config, mods init, GPU/terminal main loops
    ├── baseline_bench.rs           # Ignored release benchmark harness (`run_phase1_baseline_bench`)
    ├── assets/                     # palette, font_data, sprites, enemy_sprites, boss_sprites, manifest, atlas
    ├── engine/                     # cli, color, cursor, framebuffer, input, input_platform, lighting,
    │                               # pathfinding, postprocess, profiler, render_backend, renderer,
    │                               # terminal, text, timing, audio, gpu/ (behind #[cfg(feature = "gpu")])
    ├── game/                       # bonfire, boss, camera, classes, combat, combat_system, core,
    │                               # corruption, debug_overlay, enemy, equipment, frame_data, inventory,
    │                               # map, mods, narrative, npc, particles, player (+render), progression,
    │                               # save, settings, trade, world (+terrain), world_graph
    ├── scenes/                     # mod (SceneManager), title, loading, lobby, class_select, dialogue,
    │                               # dialogue_ui, adventurer_dialogue, blacksmith, witch_shop, backpack,
    │                               # spellbook, map, gallery, settings, progression, blight_rite,
    │                               # combat_hud, render_fx, forest (+arena, arena_view, checkpoint)
    └── ui/                         # layout (Rect, unicode-width wrap/truncate), canvas (UiCanvas, UiCell)
```

---

## 3. End-to-End Runtime Flow

```mermaid
flowchart TD
    A["CLI Parse (LaunchConfig::from_env)"] --> B["configure_save_directories()"]
    B --> C["mods::initialize_from_dir(--mods-dir)"]
    C --> D{"Renderer Choice"}
    D -- "gpu / auto (feature=gpu)" --> E["gpu::run_gpu_app (winit + wgpu)"]
    D -- "terminal / fallback" --> F["verify_truecolor_support + TerminalGuard::init"]
    E --> G["Shared Init: Audio, SpriteBank, Framebuffer, UiCanvas, SceneManager, UserSettings, InputState"]
    F --> G
    G --> H["Frame Loop Tick (60 Hz FIXED_DT)"]
    H --> I["Poll Platform Events (crossterm or winit) -> InputState"]
    I --> J["Update F2 layout / F10 profiler toggles"]
    J --> K["Fixed-Step Update (0..=5 steps, clamped 100 ms backlog)"]
    K --> L["Render Scene -> Framebuffer + UiCanvas"]
    L --> M["Draw Debug Overlays (F2/F6/F8/F10) + Ember Cursor"]
    M --> N{"Present Backend"}
    N -- "Terminal" --> O["RenderFrame -> TerminalBackend -> DiffRenderer (ANSI + DEC ?2026h/?2026l)"]
    N -- "GPU" --> P["GpuPipeline: Upload FB/UI textures -> Bloom -> Composite/Post WGSL -> Swapchain"]
```

### Detailed Startup Sequence (`src/main.rs`)

1. **CLI parsing (`engine::cli::LaunchConfig::from_env`)** happens before entering raw terminal mode so errors and `--help` print cleanly to stdout/stderr.
2. **Save directory resolution (`game::save::configure_save_directories`)** checks if legacy CWD files (`save.ron`, `save.ron.bak`, `forest-checkpoint.ron`, `forest-checkpoint-alt.ron`) exist. If so, Slot 1 preserves the legacy working-directory journey; Slots 2–3 and shared `settings.ron` live in the OS app-data directory (`%APPDATA%\atrocitus`, `~/Library/Application Support/atrocitus`, or `$XDG_DATA_HOME/atrocitus`).
3. **Mod discovery (`game::mods::initialize_from_dir`)** runs once at startup if `--mods-dir <path>` is passed. Invalid mods emit structured stderr warnings and are skipped without blocking launch; valid mods install into a `OnceLock<ResolvedModOverrides>`.
4. **Backend selection**:
   - Compiled with `--features gpu` and `--renderer gpu|auto`: attempts `engine::gpu::run_gpu_app`. If `--renderer gpu` fails, exits non-zero with the concrete error. If `--renderer auto` fails, logs a notice and falls back cleanly to terminal mode.
   - Default build (`default = []`): `--renderer gpu` returns `RenderError::BackendUnavailable` explaining how to rebuild with `--features gpu`.
5. **Terminal guard & TrueColor probe**: Checks `verify_truecolor_support()`, probes `TerminalCapabilities::detect()`, then initializes RAII `TerminalGuard` (raw mode, alternate screen, mouse capture, panic hook guaranteeing terminal restoration even on unwind).
6. **Audio initialization (`engine::audio::initialize_with_mute`)**: Respects `--mute` and `ATROCITUS_MUTE=1`. Audio initialization failures degrade silently so the game always launches.
7. **Scene & settings load**: `SpriteBank::build()` procedurally constructs character, NPC, enemy, prop, and boss rigs (~4–5 ms in release). `UserSettings::load()` populates volumes, accessibility flags, and `KeyBindings`. `SceneManager` starts on `TitleScene`.

### Fixed-Timestep Loop (`engine::timing::Time`)

- Target simulation frequency: `60 Hz` (`FIXED_DT_SECS = 1.0 / 60.0`, `FIXED_DT = 16,666 µs`).
- Frame delta is clamped at `100 ms` to avoid spiral-of-death after pauses/breakpoints.
- At most `5` fixed steps execute per rendered frame before dropping excess backlog.
- `input.begin_frame(now)` expires held keys without release events; `input.consume_edges()` clears transient press/release edges after each simulation step.
- Presentation runs once per tick after simulation; terminal mode sleeps until `FIXED_DT - 2 ms` and spins briefly (`std::hint::spin_loop()`) for tight frame pacing.
- On resize below `120×40`, the loop pauses simulation and displays a live resize barrier until enlarged.

---

## 4. Hard Project Invariants

| Invariant | Where Enforced |
|---|---|
| Minimum grid `120×40` (`120×80` logical px); tested at `120×40`, `160×50`, `200×60` (plus `240×40`, `120×70`) | `MIN_TERMINAL_{COLS,ROWS}`, `scenes::tests`, `headless_render.rs` |
| No opaque `UiCanvas` cells over sprite previews (`GalleryScene`, `ClassSelectScene`) | `ui.clear_rect(stage_rect)`, `gallery::tests`, `scenes::tests` |
| UTF-8-safe wrapping & typewriter reveal (never byte-slice `&str`) | `unicode-width`, `ui/layout.rs`, `dialogue_ui::wrap_styled`, `visible_char_count` |
| `data/*.ron` schemas synchronized with embedded Rust fallbacks | `include_str!` defaults in `world.rs`, `combat.rs`, `frame_data.rs`, `boss.rs`, `narrative.rs`, `world_graph.rs` |
| `BOSS_PARTS` idle frame 0 matches `GREATWOOD_IDLE` | `assets::boss_sprites::tests` |
| `View::project` and `View::ground` exact inverses across yaws, blends, and sizes | `arena::tests::floor_picking_inverts_the_transition_at_all_supported_sizes` |
| Every `SoundCue` variant registered inside `SoundCue::ALL` with headroom `0.04..0.5` | `engine::audio::tests` |
| Only `src/engine/input_platform.rs` uses `unsafe` FFI (`GetAsyncKeyState` on Windows) | Codebase boundary |
| Rendering quality or backend never alters combat timings, hitboxes, AI, or saves | Decoupled `QualityPreset` & `RenderBackend` |

---

## 5. Input Subsystem & Cross-Backend Normalization

- **`VirtualKey` (`src/engine/input.rs`)**: Platform-agnostic enum (`W/A/S/D`, arrows, `R`, `E`, `B`, `M`, `K`, `Space`, `Shift`, `Tab`, `Enter`, `Escape`, `F1..=F10`, `Char(char)`, `Any`).
- **Remappable bindings (`src/game/settings.rs`)**: `Action` maps gameplay intents (`MoveUp/Down/Left/Right`, `Roll`, `Interact`, `TogglePace`, `Sprint`, `Map`, `Backpack`, `Spellbook`, `Rite`, etc.) to `VirtualKey`s with conflict detection across WASD/arrow aliases.
- **Terminal adapter (`crossterm`)**: Translates `KeyEvent` and `MouseEvent` (`col` → `x`, `row * 2.0 + 0.5` → `y`) into `InputState`. Clears all held keys/buttons on `Event::FocusLost`.
- **Windows release accuracy (`src/engine/input_platform.rs`)**: Queries `GetAsyncKeyState` so terminals that omit key-release events still stop movement instantaneously (`0 ms` hang). Non-Windows terminals fall back to `FIRST_PRESS_TIMEOUT = 120 ms` / `REPEAT_TIMEOUT = 100 ms`.
- **GPU adapter (`src/engine/gpu/input_winit.rs`)**: Translates `winit` `PhysicalKey`, cursor position (via `ViewportRect::screen_to_logical`), mouse buttons, and scroll deltas into the exact same `InputState::inject_*` methods.
- **`InputFrame`**: Pure action snapshot (`move_vec`, `aim_world`, `aim_active`, `roll_pressed`, `primary/secondary`, `interact`, `toggle_run_pressed`, `sprint_held`) consumed by player simulation.

---

## 6. Hybrid Rendering Interface (`src/engine/render_backend.rs`)

```rust
pub trait RenderBackend {
    fn capabilities(&self) -> RenderCapabilities;
    fn resize(&mut self, viewport: Viewport) -> Result<(), RenderError>;
    fn render(&mut self, frame: &RenderFrame<'_>) -> Result<RenderStats, RenderError>;
    fn force_redraw(&mut self) {}
    fn set_renderer_options(&mut self, _options: RendererOptions) {}
}
```

- **`Viewport`**: Stores terminal `cols`, `rows`, and logical pixel dimensions (`pixel_width = cols`, `pixel_height = rows * 2`).
- **`QualityPreset`**: `Low` (disables quadrants, bloom, soft shadows, rim light, dither, vignette), `Medium` (quadrants + shadows + rim + dither + `0.30` vignette), `High` (adds bloom `r=3`, `0.38` vignette), `Ultra` (bloom `r=4`, `0.42` vignette).
- **`RenderFrame`**: Borrows `Viewport`, `QualityPreset`, `CameraSnapshot`, `PostProcessConfig`, optional snapshot slices (`sprites`, `lights`, `shadows`, `particles`, `ui_primitives`), plus the dual-layer `Framebuffer` and `UiCanvas`. (Note: external GPU per-sprite batching via populated snapshot slices is a future extension; current dual-layer presentation is the verified baseline.)
- **`TerminalBackend`**: Wraps `DiffRenderer` and returns exact `EncodeSummary` (`bytes_encoded`, `cells_changed`).
- **`HeadlessBackend`**: Encodes ANSI into an in-memory `Vec<u8>` buffer for automated testing, snapshots, and `baseline_bench.rs`.

---

## 7. Terminal Rendering Engine Deep Dive

### 7.1 `Framebuffer` & Subcell Detail (`src/engine/framebuffer.rs`)
- Base logical buffer: `W × 2H` RGBA `Color` pixels (`fb.pixels`).
- Optional `2×` detail buffer: `2W × 4H` pixels allocated once and reused across frames (`begin_detail()` / `resolve_detail()`).
- Used for both exploration scenes (when `use_quadrants` is enabled) and the 3D Dread Keep boss arena.
- Reusable EPX upscale scratch and `braille_samples(x, row)` provide `2×2` quadrant or `2×4` Braille sampling without per-frame heap allocations.

### 7.2 `DiffRenderer` (`src/engine/renderer.rs`)
Supports four `SubcellMode`s:
- `Auto`: Resolves to `Quadrant` when `PostProcessConfig::use_quadrants` is true, else `HalfBlock`.
- `HalfBlock`: Emits `'▀'` (`fg` = top pixel, `bg` = bottom pixel).
- `Quadrant`: Fits each `2×2` block into the best foreground/background RGB pair using Unicode quadrants (`▘▝▀▖▌▞▛▗▚▐▜▄▙▟█`).
- `Braille`: Encodes `2×4` luminance patterns into `U+2800..=U+28FF` dots.

Key optimizations (Phase 4):
- Compares current cell grid against `prev_cells` and tracks dirty-row spans.
- Zero-`core::fmt` integer formatting directly into a reusable `ansi_buf: Vec<u8>`.
- Skips redundant SGR color escapes and invisible fg/bg channels (e.g., fg on `' '`, bg on `'█'`).
- Optional RGB channel quantization via `--color-step <1|2|4|8>` to curb PTY bandwidth.
- Wraps frames in DEC synchronized output (`\x1b[?2026h` ... `\x1b[0m\x1b[?2026l`) when supported and not disabled by `--no-sync`.

### 7.3 `LightingEngine` (`src/engine/lighting.rs`)
- **Narkowicz 2015 ACES filmic tone mapping** (`tone_map_channel`): Soft-shoulder rational curve `(x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14)` prevents overlapping firelight from clipping flat white.
- **Phase 12 LUT optimization**: A `4096`-entry `[u8; 4096]` lookup table (`OnceLock`, covering HDR `0.0..=1023.75` in `0.25` steps) fits in L1 cache and falls back to the exact formula above `1023.75`.
- **Per-scanline horizontal chord accumulation (`LightingScratch::row_gain`)**: First culls lights vertically per row (`dy = (scr_y - ly) * 1.4` for 2.5D flattening), then computes the exact horizontal chord `[x0..x1]` via `(eff_r2 - dy2).sqrt()` and accumulates only over touched pixels. Cuts `apply_lighting` isolated pass time by **2.0×**.
- **Soft directional shadows (`render_shadows`)**: Blends the primary light vector with a subtle moon vector `(-0.30, 0.22)` and stamps a radially feathered `(1 - r²)^1.45` ellipse with row skew.
- **Silhouette rim highlights (`nearest_light_rim`)**: Computes the strongest light direction per sprite for a `1 px` directional rim pop.

### 7.4 `PostProcessor` (`src/engine/postprocess.rs`)
Uses reusable `PostProcessScratch` (`0 B/frame` steady-state heap allocation):
- **Emissive bloom**: Separable blur strictly on bright emissive pixels above threshold (eliminated `2.30 MiB/frame` allocation at `200×60` in Phase 4).
- **Drifting fog**: Angle-addition trigonometric recurrence per row instead of per-pixel `sin`/`cos`.
- **Static 4×4 Bayer dither (`apply_film_grain`)**: Breaks up dark gradient banding without temporal flicker.
- **Cached vignette LUT**: Computed once per resize (5.0–6.4× speedup in Phase 4).

---

## 8. Optional Native GPU Backend (`src/engine/gpu/` + `shaders/atrocitus.wgsl`)

Enabled strictly via `--features gpu`:
- **`device.rs`**: Initializes `wgpu::Instance`, adapter, device, queue, and surface swapchain (VSync toggle via `--no-vsync`, graceful resize/reconfigure, `CurrentSurfaceTexture` handling).
- **`viewport.rs`**: Fits logical `Framebuffer` aspect ratio into the physical window with optional `--integer-scale` whole-pixel snapping; provides `screen_to_logical` for exact mouse aiming.
- **`glyph_atlas.rs`**: Procedurally synthesizes a `128×256` monospace bitmap atlas covering printable ASCII plus 78 scanned non-ASCII UI glyphs (`─ │ ┌ ┐ └ ┘ ✦ ◈ ▸ ▏..█`, etc.) — zero bundled font copyright risk.
- **`pipeline.rs` + `shaders/atrocitus.wgsl`**:
  1. Uploads `Framebuffer` pixels (nearest-neighbor pixel-art filtering) and `UiCanvas` cell instances.
  2. Runs separable half-resolution emissive bloom pass.
  3. Composites scene with subtle vignette, optional `--crt` scanlines (`0.45` intensity), damage flash, and **live Blight corruption uniform** (automatically zeroed when `accessibility.reduced_motion` is enabled).
  4. Draws instanced `UiCanvas` glyphs crisply on top.
- **`window.rs`**: `winit 0.30.13` `ApplicationHandler` (`GpuApp`) driving the identical `SceneManager`, `SpriteBank`, `InputState`, `FrameProfiler` (`F10`), `debug_layout` (`F2`), `F11` borderless fullscreen toggle, and `FocusLost` key clearing.

---

## 9. 3D Perspective Boss Arena (`src/scenes/forest/arena.rs` & `arena_view.rs`)

When the player enters The Dread Keep (`ForestPartId::CastleKeep`) and approaches the central dais, `cam_blend` transitions smoothly from `0.0` (top-down exploration) to `1.0` (player-oriented 3D perspective).

### Coordinate & Inverse Projection Invariant
- `View::project(wx, wy) -> (sx, sy, k)` transforms world ground coordinates through camera position `(view.x, view.y)`, player-oriented `view.yaw` (`sin_y`, `cos_y`), vertical foreshortening `vert_scale = 1 - 0.48 * blend`, and perspective denominator `zoom * vert_scale + ry * blend / 100`.
- `View::ground(sx, sy) -> Option<(wx, wy)>` is the exact algebraic inverse, verified across `(120×80, 160×100, 200×120)`, `blend ∈ {0.0, 0.25, 0.75, 1.0}`, and all yaw angles (tolerance `< 0.005 px`).
- Player-oriented camera tracks yaw across the `±π` seam via `wrap_angle`, damped by `CAM_DEADZONE = 0.16`, `CAM_FOLLOW_RATE = 1.65`, and `CAM_MAX_YAW_SPEED = 1.25 rad/s`.

### Optimized Rendering Pipeline (Phase 12)
1. **Per-column setup**: `raycast_keep_wall` computes keep rampart wall hits and `terrain::horizon_column` samples distant area silhouettes (replacing void black).
2. **Per-row ground scanlines**: Hoists `footprint = (0.7 / (scale * scale) - 0.2).clamp(0., 5.)`, `haze`, and affine `(wx0, wy0, dwx, dwy)` steps once per row.
3. **Floor sampling (`sample_floor_fast`)**: Shares `(ix, next_x, fx)` across taps, uses **1 bilinear tap** when `footprint < 0.15` (foreground) and **3 taps** with fixed-point integer `lerp_rgb_u8` (`+128 >> 8` rounding) in the distance.
4. **Squared-distance telegraph culling**: Skips `sqrt` and `atan2` for ground pixels outside `HandSweep`, `AoEStomp`, `RootSpike`, `SeedPod`, and shockwave radii.
5. **Depth-sorted billboards (`billboard`)**: Sorts props, Greatwood boss pose framebuffer (`224×184` reused scratch), player `96×96` tile, and FX sprites by camera-space depth `ry`. Uses hoisted `inv_k = 1.0 / k`, sharp nearest-neighbor texels for opaque interiors, and premultiplied-alpha `filtered_edge` interpolation only along alpha borders.
6. **Emissive preservation**: Captures boss weak-point glowing pixel indices before `arena_light.apply_lighting_cached`, retains unoccluded entries, restores emissive brightness, and runs separable `apply_emissive_bloom_cached`.

Measured result (Windows 11, `--release`): `Boss (Keep 3D)` render p50 improved from `16.600 → 6.737 ms` (`120×40`, **2.46×**), `28.233 → 11.221 ms` (`160×50`, **2.52×**), and `35.043 → 17.621 ms` (`200×60`, **1.99×**).

---

## 10. Core Simulation, Classes & Combat

### Shared Combat Resolver (`src/game/combat_system.rs` & `combat.rs`)
- **Dynamic `SpatialHash`**: `32 px` broadphase cells dynamically sized to world bounds (handles expanded maps up to and past `785×515 px`).
- **Height Bands (`HeightBand`)**: `Low` (worms, acid puddles), `Mid` (humanoids, skeletons), `High` (hovering carrion flies), `All` (radial nova, blasts).
- **Frame-Data State Machine (`src/game/frame_data.rs` + `data/attacks.ron`)**: Declarative `Startup` / `Active` / `Recovery` durations, damage, posture damage, stamina cost, reach, cancel/combo windows, and i-frame properties preventing recovery skipping.
- **Stamina, Posture & Deflection (`src/game/player.rs`)**:
  - Stamina `0..=100` (Mage casting remains mana-driven).
  - Posture `0..=100`, `0.18 s` timed parry deflection window (`DEFLECT!`), guard-break stagger (`GUARD BROKEN!`), and guard counter bonus (`COUNTER!`).
  - `0.16 s` input buffering for rolls and combo follow-ups.
  - WASD-driven ease-out dodge roll with i-frames, ghost afterimages, and separate X/Y collision sliding.
  - Walk/run pace toggle (`R`) and temporary sprint/walk swap (`Shift`).
- **Five Distinct Classes**:
  - **Knight**: 3-hit Low/Mid/High combo, frontal heater shield block/parry (`RMB`).
  - **Mage**: Ember Bolt (`LMB`), radial Cinder Nova (`RMB`, `All` bands), corpse siphon (`E`).
  - **Assassin**: Rapid dagger flurry (`LMB`), Shadowstep teleport-dash with `3×` backstab crit (`RMB`).
  - **Hunter**: Twin blade sweep (`LMB`), High-band Flintlock shot with recoil (`RMB`).
  - **Alchemist**: Lobbed Acid Vial leaving a Low acid puddle (`LMB`), Eye Rite slowing field (`RMB`).
- **Deterministic Simulation Helpers (`src/game/core.rs`)**: `EntityIdGen`, seeded `SimRng`, `GameEvent` queue, and `InterpolationState`.

---

## 11. Enemy AI & Modular Boss Framework

### Enemy AI (`src/game/enemy.rs`)
- States: `Idle`, `Chase`, `AttackWindup` (with mid-windup `aim_lock`), `Attacking`, `Recovery`, `Flinch` (stagger/posture break), `Dead`.
- Tethered home radii prevent full-map clumping; `world_line_of_sight` checks collider occlusion; `try_move_with_slide` slides cleanly around obstacles; `last_seen_pos` drives search/investigation behavior after losing sight.
- Exploration `Tab` lock-on selects targets via `select_lock_on_target` with a golden diamond reticle.
- Navigation grid (`engine/pathfinding.rs`): `NavGrid` (`cell_size = 4.0 px`) with 8-direction A* pathfinding and closest-walkable fallback.

### Modular Boss Framework (`src/game/boss.rs` + `data/bosses.ron`)
- `BossCatalog` loads declarative multi-phase boss definitions with embedded fallback.
- `BossController` encapsulates dormant/active/staggered/defeated transitions, weak points, posture break, and idempotent `claim_reward()`.
- **Blighted Greatwood** (playable in `CastleKeep`): 3 glowing weak-point sacs (2 flank + 1 crown) protecting the exposed heart; attacks include `RootSpike` (double strike when exposed), `SeedPod`, `HandSweep` (`~130°` sweeping arc), and `AoEStomp` (expanding ring + safe distance). Defeat turns the rig to ash, triggers one of three endings, and persists victory without reward duplication.
- **The Hollow Executioner**: Implemented as a headless vertical slice in `boss.rs` verifying framework reuse without copying scene code.

---

## 12. World Graph, Corruption, Narrative & Progression

- **World & Terrain (`src/game/world.rs`, `terrain.rs`, `data/areas/forest.ron`)**:
  - Hub: **Ashen Colosseum** (`4` NPCs: Firekeeper, Blacksmith Valen, Unknown Adventurer, Shady Witch Morgana).
  - Area 1: **The Desecrated Chapel** (`670×435`) → **The Autumnal Woods** (`740×470`) → **The Gloomwood Deep** (`785×515`) → **The Dread Keep** (`665×425`).
  - Precomputed contact ambient occlusion around walls/props, marked trails connecting landmarks, horizon silhouettes beyond room boundaries, aligned shimmering fog walls, and `24` ground loot placements (`6` per part).
- **World Graph (`src/game/world_graph.rs` + `data/world_graph.ron`)**: Records 5 playable regions, Blight-gated shortcut edges (e.g., Moonroot Pools ↔ Chapel once `Vespered` + `vesper_compact`), and 3 future expansion blueprints (`Ossuary Cloister`, `Sunken Nave`, `Starless Choir`).
- **Corruption / Blight (`src/game/corruption.rs`)**: Ranges `0..=100` across tiers `Pure` (`0–24`), `Tainted` (`25–49`, +12% dmg, -1 max HP), `Vespered` (`50–74`, +25% dmg, -2 max HP, 1.12× enemy aggro), and `Unbound` (`75–100`, +40% dmg, -3 max HP). Drives bonfire Blight rites (`V`), shortcut unlocks, GPU shader distortion, and ending selection.
- **Branching Lore & Endings (`src/game/narrative.rs` + `data/lore.ron`)**: Schema-validated entries and dialogue choice trees leading to 3 endings (`AshenDawn`, `VesperCompact`, `UnboundEclipse`).
- **Progression & Trade (`src/game/progression.rs`, `trade.rs`, `inventory.rs`)**: 5 soul-funded attributes (Vitality, Endurance, Might, Arcane, Resolve; 5 ranks each, `120 + 80 × rank` souls), 20-slot (`5×4`) inventory with rarity stacking, forge crafting/reinforcement/repair, and gear durability wear/warnings.

---

## 13. Persistence, Settings & Accessibility

- **Atomic Versioned Saves (`src/game/save.rs`)**:
  - `SAVE_SCHEMA_VERSION = 1`, backward-compatible with legacy `v0` files via `#[serde(default)]` fields.
  - Protocol: write `.tmp` → flush/sync → rotate existing primary to `.bak` → rename `.tmp` into place under a process-wide mutex.
  - `LoadOutcome<T>` explicitly reports `Loaded`, `RecoveredFromBackup`, `Missing`, or errors so corrupt saves are never silently clobbered.
  - **3 isolated save slots** (`slot-2/`, `slot-3/` under OS app-data dir; Slot 1 keeps legacy CWD saves if present).
  - **Forest checkpoints (`scenes/forest/checkpoint.rs`)**: Alternating primary/alt files with backup recovery.
- **Settings & Accessibility (`src/game/settings.rs`, `scenes/settings.rs`)**:
  - Audio volume sliders (master/SFX/ambience/UI) and mute toggle.
  - Reduced motion (also zeros GPU Blight distortion), screen-shake scale, flash intensity scale, high contrast, status symbols, and wider HUD meters.
  - Remappable keybindings persisted and re-applied dynamically after every update tick.

---

## 14. Assets, Modding, Developer Tooling & Level Editor

### External Asset Pipeline (`src/assets/manifest.rs`, `atlas.rs`)
- `SpriteSheetMeta` (RON) pairs with PNG sprite sheets, frame grid dimensions, pivot, optional emissive/normal masks (alignment-validated), clips, frame events, and hitbox/hurtbox metadata.
- `AssetRegistry::load_optional` falls back seamlessly to procedural sprites when overrides are absent.
- `resolve_safe_asset_path` rejects absolute paths and `..` traversal.
- `AssetHotReloader` polls file mtimes with zero extra threads or crates.
- `SpriteAtlas::pack` performs deterministic shelf packing.

### Data-Only Mod System (`src/game/mods.rs` + `--mods-dir`)
- Discovers `mod.ron` (`format_version = 1`) in immediate subdirectories of `--mods-dir`.
- Enforces safe ASCII IDs, unique IDs, declared dependency presence, RON parsing + domain validation (`LoreArchive::validate`, `WorldGraph::validate`, `ForestAreaConfig::validate`), and **canonical containment** (`fs::canonicalize`) inside the mod root to block symlink/junction escapes.
- Merges overrides in deterministic `(load_order, id)` precedence order (higher `load_order` wins); invalid mods are skipped with actionable stderr diagnostics while preserving built-in fallbacks.
- Supported slots: `combat`, `attacks`, `bosses`, `lore`, `world_graph`, `forest_area`, `sprites`.

### Developer Tooling
- **Frame Profiler (`src/engine/profiler.rs`, `F10` / `--debug-render`)**: Zero-alloc 120-sample ring buffer displaying median/p95/max frame time, avg update/render/encode ms, ASCII sparkline (`._-=+*#@`), and explicitly labeled backend counters (`ANSI: ...B / ... cells` vs `View: WxH (no ANSI)`).
- **World Debug Overlays (`src/game/debug_overlay.rs`, `F8` cycle / `F6` hitboxes)**: Read-only presets (`OFF` → `HITBOXES` → `BOX+NAV` → `BOX+NAV+AI/ID` → `ALL`) rendering colliders, hurtboxes, clipped `NavGrid` walkability cells, enemy IDs/AI states/`last_seen_pos` vectors, light radii, and boss sac/light tags.
- **Expanded Sprite Gallery (`src/scenes/gallery.rs`, `F4`)**: 14 entities, 4 directions, 8 animation states, `Space` pause, `[` / `]` (or `,` / `.`) frame stepping, `P` pivot crosshair, `H` hitbox/hurtbox bounds, `V` view mode (`Albedo`/`Emissive`/`Normal`) with honest `[META]`/`[PROC]`/`[THRESH]`/`[NO META]` badges and `ui.clear_rect` punch-through.
- **Layout & Spawn Debug**: `F2` UI layout bounding boxes, `F3` scene coords, `F5` debug items, `F7` spawn enemy at cursor, `F9` reset class.

### Standalone Level Editor (`crates/atrocitus-editor/`)
- Separate workspace member (`default-members = ["."]`) with zero GUI dependencies in the main game package.
- Reuses exact `ForestAreaConfig` types/validators for `validate`, `inspect`, `export`, and `interactive` REPL editing (`add/move/rm` props, enemy spawns, ground loot, bonfires, fog-wall gateways, undo/redo up to 64 steps).
- Protects bundled `data/` templates from accidental overwrite unless `--allow-overwrite-template` is explicitly passed.

---

## 15. Audio System (`src/engine/audio.rs`)

- Procedural synthesis via `rodio 0.22.2` (no external copyrighted audio assets).
- Every `SoundCue` variant is enumerated in `SoundCue::ALL` and tested for non-silent waveform energy with peak amplitude in `0.04..0.5`.
- Supports live volume categories, `--mute`, and `ATROCITUS_MUTE=1`. Audio device failures never prevent launching the game.

---

## 16. CLI Reference

```text
atrocitus [OPTIONS]
  --renderer <terminal|gpu|auto>         Backend selection (default: auto)
  --quality <low|medium|high|ultra>      Presentation quality tier (default: high)
  --subcell <auto|half|quadrant|braille> Terminal glyph resolution (default: auto)
  --color-step <1|2|4|8>                 RGB channel quantization step (default: 1)
  --no-sync                              Disable DEC synchronized output (?2026h/?2026l)
  --fullscreen                           GPU borderless fullscreen (--features gpu)
  --no-vsync                             Disable GPU VSync (--features gpu)
  --integer-scale                        Whole-pixel GPU viewport scaling (--features gpu)
  --crt                                  Subtle CRT scanlines (--features gpu)
  --mute                                 Disable audio output
  --debug-render                         Start with F10 frame profiler overlay enabled
  --mods-dir <path>                      Load validated data-only mods from directory
  -h, --help                             Print usage and exit
```

---

## 17. CI/CD & Release Packaging

- **[.github/workflows/ci.yml](../.github/workflows/ci.yml)**: Runs on `windows-latest`, `ubuntu-latest` (`libasound2-dev`), and `macos-latest`: `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --release`, plus GPU feature `check`, `test`, and `clippy`.
- **[.github/workflows/release.yml](../.github/workflows/release.yml)**: Runs on `v*` tags or manual dispatch, producing **separate** `terminal` (includes `atrocitus-editor`) and `gpu` (`--features gpu`, includes `shaders/`) archives with `data/`, `assets/README.md`, `README.md`, `CREDITS.md`, and `docs/RELEASE_NOTES.md`. Active save files are gitignored and never bundled.

---

## 18. Testing & Measured Performance Summary

### Test Coverage
- **Core unit tests** (`src/**/*.rs`): Sprites, boss rig parity, perspective inverse (`View::project`/`ground`), player movement/roll/pace/parry/combo recovery, enemy LOS/slide/aim-lock, corruption, world graph, narrative validation, progression/trade, 3-slot atomic saves, settings/bindings, dialogue UTF-8 wrapping, `SoundCue::ALL`, profiler ring buffer, debug overlay presets, gallery punch-out & controls, mod validation/precedence/traversal rejection, and optional GPU WGSL pipeline compile test.
- **Headless simulation (`tests/headless_sim.rs`)**: Dynamic `SpatialHash` past `512 px`, combat resolution, deterministic fixed-step replay snapshot equality, legacy v0 migration, and independent 3-slot `.bak` backup recovery.
- **Headless rendering (`tests/headless_render.rs`)**: Multi-res (`120×40`, `160×50`, `200×60`, `240×40`, `120×70`) `RenderBackend` rendering, valid UTF-8 ANSI subcell modes (`Low`/`Quadrant`/`Braille`), viewport invariants, and frame/ANSI determinism.
- **Level editor (`crates/atrocitus-editor/src/lib.rs`)**: Round-trip load → edit → undo/redo → validate → export → reload, template write protection, and invalid gateway target detection.

### Performance Progression (Headless CPU p50, Windows 11, `--release`, `DiffRenderer::encode_to`)

| Workload | Res | Phase 1 Baseline | Phase 4 (Scratch/ANSI) | Phase 12 (LUT + Arena) | Speedup vs Phase 1 |
|---|---|---:|---:|---:|---:|
| LobbyScene (Hub) | `120×40` | 8.831 ms | 5.801 ms | **4.667 ms** (214.3 FPS) | 1.89× |
| Forest (Chapel) | `120×40` | 6.363 ms | 4.583 ms | **3.449 ms** (289.9 FPS) | 1.84× |
| Forest (Deep) | `120×40` | 5.918 ms | 4.210 ms | **3.433 ms** (291.3 FPS) | 1.72× |
| Boss (Keep 3D) | `120×40` | 17.860 ms | 17.838 ms | **7.712 ms** (129.7 FPS) | **2.32×** |
| Boss (Keep 3D) | `160×50` | 28.415 ms | 24.596 ms | **13.146 ms** (76.1 FPS) | **2.16×** |
| Boss (Keep 3D) | `200×60` | 37.138 ms | 37.677 ms | **20.330 ms** (49.2 FPS) | **1.83×** |

*Measurement note:* All timings above measure headless CPU update + render + ANSI encoding into a `Vec<u8>`. Live PTY terminal throughput, emulator glyph rasterization, and interactive GPU swapchain timings were not measured inside automated CI/sandbox runs and depend on the user's terminal emulator or GPU driver. See [docs/PERFORMANCE_BASELINE.md](PERFORMANCE_BASELINE.md) for full p95/p99 and isolated-pass tables.
