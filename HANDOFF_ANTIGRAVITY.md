# Atrocitus handoff for Antigravity

Phases 1–10 of the Next-Gen Hybrid Engine roadmap are implemented. Start from `main` with the Phase 9 and 10 changes. Implement Phase 11 first, verify and report its results, then proceed to Phase 12 through the review checkpoints in the roadmap.

Read [AGENTS.md](AGENTS.md), [PROGRESS.md](PROGRESS.md), the [implementation plan](docs/IMPLEMENTATION_PLAN.md), the [engine design](docs/ENGINE_DESIGN.md), the [rendering pipeline](docs/RENDERING_PIPELINE.md), and the [performance baseline](docs/PERFORMANCE_BASELINE.md). Check the relevant workflows under `.agents/skills/` before touching those subsystems. The feature roadmap in `docs/IMPLEMENTATION_PLAN.md` uses a different phase numbering from the earlier first-area checklist in `PROGRESS.md`.

## Working baseline

- Default Cargo features build the terminal game. The optional `gpu` feature enables the native wgpu and winit window. Both present the shared `Framebuffer` and `UiCanvas`. The GPU shader receives live Blight intensity, and reduced motion disables its distortion.
- The playable route runs from Ashen Colosseum through Dread Keep and the Blighted Greatwood. Phase 9 added Blight rites at forest bonfires, a corruption-gated Moonroot shortcut, branching lore, three Greatwood endings, and persistent discoveries, flags, and quests. Start in `src/game/{corruption,world_graph,narrative}.rs` and `data/{world_graph,lore}.ron`.
- Phase 10 added soul-funded attributes, forge crafting and repairs, three save slots, and persistent volume, accessibility, and keybinding settings. Start in `src/game/{progression,trade,save,settings}.rs`, `src/scenes/{title,progression,settings}.rs`, and `src/engine/{audio,input}.rs`.
- Save schema v1 accepts v0 and older v1 files through defaulted fields. A legacy working-directory journey resolves to Slot 1. New slots and shared settings use the OS application data directory. Forest checkpoints use alternating files and backup recovery. Use isolated fixture directories for testing and packaging.
- The Hollow Executioner has a headless controller. Ossuary Cloister, Sunken Nave, and Starless Choir are expansion blueprints in the world graph. The per-class combat paths still dispatch inline alongside the headless attack frame-data module.
- The asset loader, atlas packing, and procedural fallbacks exist. External production art, GPU per-sprite batching, and populated sprite and light collections in `RenderFrame::from_dual_layer` are deferred. The existing GPU glyph overlay and framebuffer path are the working presentation baseline.
- Windows verification at the Phase 10 baseline passed 105 default and 109 GPU tests, with one ignored benchmark in each configuration. Strict Clippy and release builds passed for both. Phase 10 UI layouts passed at `120x40`, `160x50`, and `200x60`. Verification was headless. The repository-wide rustfmt check reports existing drift in 60 files, and the current CI workflow runs that check before the build jobs' remaining steps.

## Phase 11 — Developer tooling, level editor, and modding

1. Extend the existing `--debug-render` entry point and F-key tooling with an opt-in profiler overlay. Record real frame times, fixed-step update time, render passes, and terminal ANSI bytes and changed cells where those counters apply. Inspect `src/main.rs`, `src/engine/{cli,timing,render_backend,renderer}.rs`, and `src/engine/gpu/window.rs`. Use bounded history and label renderer-specific metrics.
2. Add toggles for entity bounds and IDs where available, hitboxes, the walkability grid, enemy AI states, and lighting bounds. Reuse the F6 hitbox view and existing `World::nav_grid`. Start in `src/scenes/{forest,lobby}.rs`, `src/game/{world,enemy,combat}.rs`, and `src/engine/{pathfinding,lighting}.rs`. Confirm the overlay keeps gameplay state, hit detection, camera picking, and save behavior consistent across renderers.
3. Build the optional standalone level editor as a separate executable. Use the game's RON types and loaders to validate and round-trip a forest-area fixture, including its spawns, bonfires, props, loot, and gateway links. Keep GUI dependencies outside the default game package. Protect bundled templates and use explicit export destinations for edited files.
4. Expand the existing F4 gallery with clip and frame selection, playback and stepping, pivots, hitboxes and hurtboxes, emissive masks, and normal-map views where metadata exists. Reuse `src/scenes/gallery.rs`, `src/assets/{manifest,atlas,sprites}.rs`, and [the asset guide](assets/README.md). Maintain the preview punch-through with `ui.clear_rect(...)`.
5. Add versioned, data-only mod manifests and connect them to supported runtime content. Reuse the asset schema and path validation. Validate references, duplicate IDs, format versions, and paths inside the chosen mod root, including link resolution. Define deterministic precedence and actionable errors for bad manifests. Exercise discovery, validation, and fallback using fixtures.

Phase 11 is ready for review when the overlays and gallery work at all three supported sizes, the editor round-trips a validated fixture, and a sample data-only mod loads through the game path. Include tests for malformed manifests, invalid paths, and fallback behavior.

## Phase 12 — Performance, testing, and release

1. Measure the Phase 10 or post-Phase 11 baseline on the target hardware before optimizing. Reuse `src/baseline_bench.rs` and the methodology in [PERFORMANCE_BASELINE.md](docs/PERFORMANCE_BASELINE.md). Record build flags, hardware, resolution, sample count, median, p95, and p99. Label headless ANSI encoding separately from live PTY and desktop GPU measurements.
2. Profile the Dread Keep boss first. The Phase 4 measurements show headless `render_arena` at roughly 17.8 ms at `120x40` and 37.7 ms at `200x60`. Check the current costs of `sample_floor`, lighting, detail passes, and allocations in `src/scenes/forest/arena.rs` before choosing an optimization. Compare the same workloads and quality presets before and after. Preserve picking, telegraphs, emissive weak points, and death and victory behavior.
3. Add deterministic headless replays through the fixed-step input path and compare stable simulation snapshots. Extend `tests/headless_sim.rs` and `tests/headless_render.rs` for command sequences, migration and recovery across slots, viewport and projection invariants, rendering snapshots, and terminal/GPU equivalence. Compare shared simulation outcomes and UI state across backends. Track presentation differences with backend-specific checks.
4. Package terminal-only and GPU builds separately and add cross-platform release automation alongside `.github/workflows/ci.yml`. Test the actual packages for launch, bundled data or embedded fallbacks, and save-directory behavior. Verify the formatting gate when evaluating CI. Handle any repository-wide formatting cleanup in its own change, as recorded in the earlier handoff.
5. Finish the player README, release notes, credits and licenses, screenshots, and measured performance report. Record which OS and backend combinations were built and which were exercised interactively. Preserve the original dark-fantasy assets and text.

Phase 12 is ready for review when the performance report includes measured before and after results, deterministic tests and the full verification matrix pass, and the release artifacts and documentation have been checked.

## Verification and invariants

- Preserve the terminal minimum of `120x40`, including layouts and projection at `160x50` and `200x60`. Keep `View::project` and `View::ground` inverse across yaw and blend. Keep `BOSS_PARTS` idle frame 0 aligned with `GREATWOOD_IDLE`.
- Use Unicode cell widths and character counts for dialogue and UI. Keep bundled RON defaults synchronized with file schemas. Keep every sound cue in `SoundCue::ALL`. Keep local saves, backups, checkpoints, settings, and build products outside source commits.
- Run from the repository root. On Windows, use an x64 Native Tools Command Prompt or load `vcvars64.bat` from Visual Studio Build Tools before running Cargo.

```text
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release
cargo check --features gpu --all-targets
cargo test --features gpu
cargo clippy --features gpu --all-targets -- -D warnings
cargo build --release --features gpu
```

The opt-in benchmark is `cargo test --release run_phase1_baseline_bench -- --ignored --nocapture`. Report exact results and call out pending interactive checks or any platform limitations.
