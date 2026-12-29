# Atrocitus — Target Engine Design

This document defines the architectural boundaries for evolving Atrocitus into a dual-backend (terminal + optional GPU) action RPG without discarding its terminal-first identity.

---

## 1. Guiding Principles

1. **Single simulation, two first-class renderers:** Terminal (ANSI TrueColor + Unicode subcell) and GPU (`wgpu` + `winit`) consume the exact same immutable `RenderFrame` snapshot generated from the exact same fixed-timestep simulation.
2. **Terminal remains default and GPU-free:** Building without `--features gpu` pulls zero graphics/windowing dependencies.
3. **Preserve hard invariants:**
   - Minimum terminal grid `120×40` (`120×80` logical pixels); verified at `120×40`, `160×50`, `200×60`.
   - Never cover sprite previews in `UiCanvas` (`GalleryScene`, `ClassSelectScene`) — use `ui.clear_rect(...)`.
   - UTF-8-safe character slicing (`unicode-width`, `dialogue_ui::wrap_styled`, `visible_char_count`).
   - `data/*.ron` schemas and embedded fallbacks stay synchronized (prefer `include_str!`).
   - `BOSS_PARTS` idle frame 0 matches `GREATWOOD_IDLE` pixel-for-pixel.
   - `View::project` and `View::ground` remain exact inverses across all yaws, blends, and sizes.
   - All `SoundCue` variants live inside `SoundCue::ALL` with peak headroom `0.04..0.5`.
   - Rendering quality or backend choice never changes gameplay timings, hitboxes, AI, or saves.

---

## 2. Target Data Flow

```text
Platform Events (crossterm | winit | test driver)
                    |
                    v
            Action Input Snapshot
                    |
                    v
   Fixed-Timestep Simulation (60 Hz, headless)
     - World / Collision / Dynamic SpatialHash
     - Combat Frame-Data / Resources / Events
     - AI / Modular Boss State Machines
     - Inventory / Checkpoints / Corruption
                    |
         +----------+----------+
         |                     |
         v                     v
   Audio Event Bus       Render Snapshot
  (Rodio | NullSink)     (RenderFrame)
                               |
                               v
                      trait RenderBackend
                  +------------+------------+
                  |            |            |
            Terminal       Headless      GPU (opt)
            Backend        Backend     (wgpu/winit)
```

---

## 3. Target Module Boundaries (Gradual Extraction)

Start as clean modules inside the existing crate in Phase 2, extracting workspace crates only when compile-time or dependency isolation warrants it (e.g., `atrocitus-render-gpu` to isolate `wgpu`/`winit`, `atrocitus-editor` to isolate `egui`):

| Domain | Current Location | Target Boundary |
|---|---|---|
| Math & Camera | `game/camera.rs`, `arena.rs::View`, `player.rs` angle helpers | Shared math module (no renderer imports) |
| Core Simulation | `main.rs`, `engine/timing.rs`, `rand::rng()` | Fixed-step runner, seeded RNG, event queue, stable entity IDs |
| Input Actions | `engine/input.rs` | Platform adapter (`crossterm`/Windows FFI) → renderer-agnostic `InputFrame` |
| World & Terrain | `game/world.rs`, `game/world/terrain.rs`, `data/*.ron` | Data-driven region graph, dynamic `SpatialHash`, baked AO/horizon |
| Combat & AI | `game/{combat,combat_system,frame_data,boss,player,enemy}.rs`, `data/{combat,attacks,bosses}.ron`, `arena.rs` | Shared combat resolver, frame-data state machine, stamina/posture/deflection, LOS/sliding AI & modular boss framework |
| Assets | `assets/*.rs` + `src/assets/{manifest,atlas}.rs` (Phase 6) | External PNG+RON loader with procedural fallbacks, hot reloader & shelf-packing atlas |
| Audio | `engine/audio.rs` | Injectable `AudioSink` trait (`RodioAudio` / `NullAudio`) |
| Persistence | `game/classes.rs`, `scenes/forest/checkpoint.rs` | Versioned atomic save store with `.bak` recovery & OS data dir |
| Modding & Editor | `src/game/mods.rs`, `crates/atrocitus-editor/` (Phase 11) | Data-only `mod.ron` manifest loader with canonical path containment & standalone RON level editor (`default-members = ["."]`) |
| Developer Tooling | `src/engine/profiler.rs`, `src/game/debug_overlay.rs`, `src/scenes/gallery.rs` (Phase 11) | Bounded `F10` frame profiler, `F8`/`F6` read-only world/nav/AI/light overlays, and expanded `F4` asset inspection gallery |
| Rendering API | `engine/render_backend.rs` (Phase 3) | `RenderFrame`, `RenderCapabilities`, `RenderBackend`, `HeadlessBackend`, `TerminalBackend` |
| Terminal Backend | `engine/{framebuffer,lighting,postprocess,renderer,terminal,text,cursor}.rs` | `TerminalBackend` with scratch buffers & ANSI run-length encoding (Phase 4) |
| GPU Backend | `engine/gpu/` + `shaders/atrocitus.wgsl` (Phase 5, `--features gpu`) | `wgpu 30.0.2` + `winit 0.30.13` + WGSL bloom/post + instanced `UiCanvas` glyph atlas |

---

## 4. CLI Surface (Phases 3–5)

```text
--renderer terminal | gpu | auto
--quality low | medium | high | ultra
--subcell auto | half | quadrant | braille
--color-step 1 | 2 | 4 | 8
--no-sync
--fullscreen
--no-vsync
--integer-scale
--crt
--mute
--debug-render
--mods-dir <path>
-h | --help
```

- Terminal-only builds (`default = []`) pull zero GPU/windowing dependencies; `--renderer gpu` returns `RenderError::BackendUnavailable` explaining how to rebuild with `--features gpu`.
- With `--features gpu`, `--renderer gpu` launches the native `winit` + `wgpu` window, and `--renderer auto` falls back cleanly to `TerminalBackend` with a stderr notice if adapter/window creation fails.
- `--quality` gates both terminal and GPU post-processing passes (`bloom`, `shadows`, `dither`, `vignette`, `quadrants`).

---

## 5. Save Compatibility Contract

- Current schema (`SaveData` + `Checkpoint`) remains loadable via versioned migration.
- Atomic write protocol: write temp file → flush/sync → rotate existing save to `.bak` → rename temp into place.
- Parse/IO failures surface explicitly instead of silently overwriting progress with `Default`.
- Active runtime saves remain gitignored and never tracked in version control.
