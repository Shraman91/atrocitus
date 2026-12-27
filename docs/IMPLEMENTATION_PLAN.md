# Atrocitus — Phased Implementation Plan (Phases 1–12)

Each phase follows the strict gate: inspect → plan → approve → implement → verify → report → approve next phase. No crate extraction occurs solely for directory aesthetics; modules start cohesive and graduate to workspace crates only when dependency boundaries justify them.

---

## Phase 1 — Repository Audit & Technical Foundation (Current)
- Read-only audit across all subsystems (`docs/ENGINE_AUDIT.md`).
- Design & pipeline specs (`docs/ENGINE_DESIGN.md`, `docs/RENDERING_PIPELINE.md`).
- Reproducible release-mode baseline benchmark harness (`src/baseline_bench.rs`, `DiffRenderer::encode_to`) + measured report (`docs/PERFORMANCE_BASELINE.md`).
- Untrack runtime `save.ron` (`git rm --cached save.ron`) while preserving local data.
- Add multi-OS CI workflow (`.github/workflows/ci.yml`).
- Run and report baseline verification commands truthfully.

## Phase 2 — Core Engine Modularization
- Remove `#![allow(dead_code)]` incrementally and eliminate genuine dead paths.
- Introduce clean internal module boundaries before deciding on workspace crates:
  - `core`: fixed-timestep clock, deterministic RNG stream, stable entity IDs, event queue.
  - `input`: renderer-independent action snapshot (decouple `WASD` vs Arrow aliasing; isolate `GetAsyncKeyState` platform module).
  - `world` / `combat` / `ai`: resize `SpatialHash` to match world bounds; sync `CombatData` fallback via `include_str!`; share combat/collision update loop between `lobby.rs` and `forest.rs`.
  - `save`: add `schema_version`, `.bak` recovery, error-preserving load, and optional OS data-dir path helper (keeping existing `save.ron` readable).
- Decompose `player.rs`, `forest.rs`, and `arena.rs` into focused submodules without altering gameplay feel.
- Gate: headless combat/world tests run with zero terminal/audio initialization.

## Phase 3 — Hybrid Rendering Architecture
- Define backend-independent `RenderFrame`, `RenderCapabilities`, `Viewport`, `RenderError`, `RenderStats`, and `RenderBackend` trait.
- Build snapshot generator from simulation state (sprites, terrain, lights, shadows, fog gates, particles, UI primitives, camera transforms, post-processing config).
- Wrap existing terminal renderer behind `RenderBackend` + add `HeadlessBackend` for deterministic tests.
- Add CLI flags: `--renderer {terminal,gpu,auto}`, `--quality {low,medium,high,ultra}`, `--mute`, `--debug-render`.
- Keep GPU dependencies behind an optional `gpu` Cargo feature so terminal-only builds stay lightweight.

## Phase 4 — Advanced Terminal Rendering Engine
- Add selectable subcell modes: half-block (perf), quadrant (default high detail), experimental Braille FX, and adaptive quality.
- Optimize `DiffRenderer`: reusable encoding buffer, dirty-region/row tracking, run-length same-attribute batching, cursor cost minimization, optional bandwidth cap/coalescing.
- Reuse scratch buffers for `upscale_edge_directed_to_detail`, `apply_emissive_bloom`, `apply_entity_rim`, `apply_drifting_fog`, and `render_arena`.
- Add terminal capability overrides, ultrawide sizing tests, and terminal throughput comparisons against Phase 1 baseline.

## Phase 5 — Native GPU Rendering Backend (`--features gpu`)
- Add optional `wgpu` + `winit` crate/module selecting versions compatible with `rustc 1.97.1`.
- Implement swapchain/surface lifecycle, resize, VSync, fullscreen/borderless, device-loss reporting, and clean fallback to terminal mode.
- Build sprite atlas + instanced nearest-neighbor pixel-art pipeline, orthographic exploration pass, and perspective boss pass matching `View::project` / `View::ground`.
- Author WGSL shaders for lighting, AO, bloom, fog, palette grading, damage flash, dissolve, and optional CRT/terminal filter.
- Verify identical simulation state, saves, and boss encounters across terminal and GPU backends.

## Phase 6 — Visual Art, Animation & Environmental Overhaul
- Introduce external `assets/` PNG + RON animation metadata pipeline with validation and procedural fallbacks.
- Expand all 5 class animations (anticipation, follow-through, smear frames, trails, parry/deflect/stagger/death) synchronized with hitbox events.
- Add multi-layer environment rendering (parallax, foreground occlusion fade, animated foliage/weather, reflective puddles, region grading).
- Upgrade lighting with static/dynamic separation, occlusion-aware point lights, and cached static shadow/AO data.

## Phase 7 — Advanced Combat System
- Data-driven attack frame-data RON definitions (startup, active, recovery, posture, stamina, cancels, height band, events).
- Add posture meters, timed parry/deflection, guard breaks, riposte windows, and balanced stamina complementing class resources.
- Enhance buffering, hit-stop safety, lock-on/target switching, and class identity passes.

## Phase 8 — Enemy AI & Modular Boss Framework
- Wire `NavGrid` A* navigation and line-of-sight checks into enemy AI; add patrol, last-known position, retreat, stagger, and squad coordination.
- Extract reusable boss framework from `arena.rs` (phases, weak points, hazards, transitions, rewards).
- Prototype one new vertical-slice boss (e.g., *The Hollow Executioner*) before expanding to *The Astral Heretic* and *The Drowned Sovereign*.

## Phase 9 — World Expansion & Signature Corruption System
- Extend `data/areas/*.ron` into a connected region graph (gateways, shortcuts, persistent world flags, NPC states).
- Add new original biomes sequentially with distinct palettes and encounters.
- Implement the risk-reward **Corruption** mechanic affecting combat tradeoffs, hidden passages, visuals, encounters, and branching narrative/dialogue outcomes.

## Phase 10 — Progression, UI, Audio & Accessibility
- Expand RPG progression, equipment durability/reinforcement balance, shared backend-agnostic menu state, and boss/status HUDs.
- Extend Rodio audio with footsteps, ambience, layered boss music, volume categories, and graceful missing-device fallback.
- Complete multi-slot versioned saves with migration/recovery and accessibility options (remapping, controller support, reduced motion, colorblind-safe telegraphs, flash/shake controls).

## Phase 11 — Developer Tooling, Level Editor & Modding
- Debug-only profiler overlay (frame-time graph, pass timings, ANSI bytes/frame, hitboxes, navgrid, AI states, lighting bounds).
- Optional standalone editor crate (e.g., `egui`) exporting validated RON without entering the main game binary.
- Expanded `F4` asset/animation gallery and data-only mod manifest system with safe path resolution and validation.

## Phase 12 — Performance Engineering, Testing & Release
- Profile-driven optimizations verified against Phase 1 and Phase 4 baselines.
- Expand test suite: headless replay tests, rendering snapshot tests, save migration/recovery tests, cross-backend equivalence tests, property/fuzz tests.
- Produce terminal-only and GPU-enabled release packages, cross-platform CI release workflows, complete docs, and verified screenshots/benchmarks.
