# Project Ascension progress

## Phase 0 — Repository audit and visual specification

Complete. Audited pre-Ascension commit `fbbbe2f`, checked the engineering guide against the live call sites, captured the 27-frame offscreen GPU baseline, measured terminal CPU and legacy GPU costs, and recorded acceptance gates. Windows verification passed 116 default and 120 GPU-feature workspace tests. The default and GPU check, Clippy, and game release builds passed. Existing formatting drift affects 65 files. Interactive presentation checks remain open as detailed in the [visual QA report](VISUAL_QA_REPORT.md).

## Phase 1 — Native GPU render architecture

Implemented the approved Desecrated Chapel slice with a native ground pass, instanced sprites, depth-aware transparency, point lights, and shared UI. The tested native frames used zero full-world texture upload bytes and zero CPU world raster calls. At Phase 1, the Chapel was the native region and the legacy route handled other regions, menus, and stacked overlays. See the [renderer architecture](NATIVE_GPU_ARCHITECTURE.md), the [Chapel comparison frames](VISUAL_QA_REPORT.md#phase-1-chapel), and the [measured results](PERFORMANCE_REPORT.md#phase-1-chapel).

From the repository root, launch either GPU pipeline or the terminal edition.

```sh
cargo run --release --features gpu -- --renderer gpu --gpu-pipeline native
cargo run --release --features gpu -- --renderer gpu --gpu-pipeline legacy
cargo run --release -- --renderer terminal
```

Enter the Chapel through the Gate of Trials in the Ashen Colosseum or continue a Chapel save. F10 displays the active pipeline and diagnostics.

Windows verification passed workspace checks, strict Clippy, and release builds in both feature configurations. The terminal workspace passed 116 tests and the GPU workspace passed 122 tests, with one benchmark ignored in each. The terminal build's normal dependency tree contains neither wgpu nor winit. The existing repository-wide formatting check still reports pre-existing drift.

## Phase 2 — HD-2D geometry and world rendering

The native Chapel now draws indexed floor chunks, pointed arches, pews, an altar with steps, broken columns, graves, rubble, and perimeter retaining walls. The mesh and billboard passes share depth. The new geometry uses the existing layout, simulated positions, and collision. The render architecture, capture comparison, and measured GPU workloads are documented below.

- [World coordinates, anchors, and mesh lifecycle](HD2D_RENDER_PIPELINE.md#phase-2-chapel-geometry)
- [Native Chapel screenshots and depth verification](VISUAL_QA_REPORT.md#phase-2-chapel-geometry)
- [GPU geometry workload and timings](PERFORMANCE_REPORT.md#phase-2-chapel-geometry)

Windows verification passed workspace checks, strict Clippy, independent release builds, and 116 terminal plus 122 GPU workspace tests. The Phase 2 terminal release passed all three required grid sizes through ConPTY. The repository-wide formatter reported the same 64 paths as the Phase 1 baseline. Phase 2 is committed as `ca6b609`.

## Phase 3 — Unified camera and cinematic boss perspective

A shared encounter camera now drives the Greatwood introduction, active perspective, victory hold, and return. The Dread Keep stays on the native GPU route throughout the transition. Terminal and legacy GPU use the same view math with the existing software render path. Boss lock-on uses **Tab** and reduced motion skips the entrance and return tracks. The fixed-step combat timeline and checkpoint flow use the existing encounter simulation.

- [Shared camera and projection](HD2D_RENDER_PIPELINE.md#phase-3-shared-encounter-view)
- [Greatwood gameplay captures and QA](VISUAL_QA_REPORT.md#phase-3-greatwood-camera)
- [Native Keep submission counts](PERFORMANCE_REPORT.md#phase-3-native-keep)

Windows verification passed workspace checks, strict Clippy, independent release builds, and 121 terminal plus 127 GPU workspace tests. The repository-wide formatter still reports 63 paths with pre-existing drift. Phases 0–3 were pushed to `origin/main` through `6236818`.

## Phase 4 — Mantle art and asset production

The five classes now use authored 48×64 directional sprite sheets and separate starting equipment plates. The native gameplay path samples color, emission and normals from resident atlas entries. The software paths use palette-preserving reductions around the same foot pivot. The player pose follows the existing combat and movement state. Class selection and the gallery show the new art through their existing UI cutouts. Both release workflows stage the asset directory.

- [Rebuild, validate and inspect the mantle sets](ASSET_PRODUCTION_GUIDE.md#bundled-mantles)
- [Capture comparison and verification](VISUAL_QA_REPORT.md#phase-4-mantles)
- [Atlas payloads and benchmark measurements](PERFORMANCE_REPORT.md#phase-4-mantles)

The asset validator passed 860 referenced frames and 240 directional clips. The authoring script reproduced all 35 PNG and RON files byte-for-byte. Windows workspace checks, strict Clippy and independent release builds passed with both feature configurations. The terminal suite passed 122 tests and the GPU suite passed 129, with one benchmark ignored in each. The repository-wide formatting check reports the same 63 paths as the Phase 3 baseline.

Item-driven equipment artwork, dedicated turn blends, and live NPC interaction poses remain open. The asset guide records the available source plates and the specifications for extending them. Phase 4 was pushed to `origin/main` as `edb1c64`.

## Phase 5 — GPU lighting, materials and atmosphere

The Chapel and Keep now use material shading, a directional shadow pass for geometry and cutout sprites, and wall occlusion for strong nearby lights. Height and distance haze, depth-tested dust and embers, reflective wet stone and liquid ripples use the existing native world projection. Presets control lighting and atmospheric costs. Combat resources and world state use the existing simulation.

- [Native lighting and pass design](NATIVE_GPU_ARCHITECTURE.md#phase-5-forward-world-passes)
- [Lighting captures and visual QA](VISUAL_QA_REPORT.md#phase-5-lighting)
- [High and Low GPU timings](PERFORMANCE_REPORT.md#phase-5-lighting)

Run the native lighting profile from the repository root.

```sh
cargo run --release --features gpu -- --renderer gpu --gpu-pipeline native --quality high
```

Windows workspace checks, strict Clippy and independent release builds passed for both editions. The terminal suite passed 122 tests and the GPU suite passed 131, with one benchmark ignored in each. The workspace formatter reports the same 63 paths as Phase 4.

The current reflections approximate sky and local light. Full scene reflections, depth of field, film grain and additional region weather remain open. Phase 5 was pushed to `origin/main` as `ca4524e`.

## Phase 6 — Environmental overhaul

All five playable regions now have native world scenes and shared regional ground art. The Colosseum has carved seating, ring inlays, gate architecture and differentiated NPC stations. The Chapel has stained fragments, altar inlays and moss. The Autumnal Woods has layered canopies, leaf litter and weathered timber. Gloomwood has twisted trees, emissive mooncaps and reflective pools. The Keep has layered ramparts, renewed banners and additional stone detail around the existing encounter.

- [Regional art direction](ART_DIRECTION.md#regional-scenery)
- [Before and after captures in both renderers](VISUAL_QA_REPORT.md#phase-6-regional-scenery)
- [Steady-state regional workload](PERFORMANCE_REPORT.md#phase-6-regional-scenery)

Windows workspace checks, strict Clippy and independent release builds passed for both editions. The terminal suite passed 122 tests and the GPU suite passed 132, with one benchmark ignored in each. The workspace formatter reports the same 63 paths as Phase 5. Phase 6 was pushed to `origin/main` as `050ba32`.

## Phase 7 — Interface overhaul

The interface uses native-output GPU typography and analytic controls, with shared keyboard and mouse state. The title, mantle selection, inventory, merchants, dialogue, map, settings, HUD, pause, death and victory received layout or presentation changes. The world routes view uses the existing discovery, corruption and gateway state. [UI design system](UI_DESIGN_SYSTEM.md)

On Windows, workspace checks, strict Clippy and independent release builds passed in both feature configurations. The terminal suite passed 125 tests and the GPU suite passed 136, with one benchmark ignored in each. The workspace formatter reports 60 paths with pre-existing drift, down from 63 in Phase 6. [Gameplay captures and verification](VISUAL_QA_REPORT.md#phase-7-interface)

Phase 7 was pushed to `origin/main` as `94c92f2`.

## Phase 8 — Combat presentation

Combat hitboxes and resolved hits emit directional weapon trails, impact shards, deflection arcs, guard-break rings, spell effects and ash through the shared particle state. Greatwood uses rusted bark and mint-lit growths, countdown marks on the target circles, phase-specific lighting and an ash dissolution in both editions. The Hollow Executioner remains a headless controller fixture. [Combat presentation design](HD2D_RENDER_PIPELINE.md#phase-8-combat-presentation)

Windows workspace checks, strict Clippy, and independent release builds passed for both build configurations. The terminal suite passed 126 tests and the GPU suite passed 138, with one benchmark ignored in each. The workspace formatter reports 59 paths with pre-existing drift, down from 60 in Phase 7. [Encounter captures and verification](VISUAL_QA_REPORT.md#phase-8-combat-presentation)

Phase 8 was committed as `f82f7e1`.

## Phase 9 — Terminal edition visual parity

Half-block mode shades the logical world buffer, including during the Greatwood camera transition. Quadrant and Braille modes use the detailed buffer. Auto selects a sampling mode from the terminal capability hints and the quality preset. Explicit terminal modes take precedence.

The five class mantles use cached software samples with directional relief and preserved emission. Gloomwood adds a software fog treatment in the detailed modes. The Greatwood control legend uses the same dark plate as its encounter indicators for legibility over the arena floor.

- [Terminal rendering pipeline](HD2D_RENDER_PIPELINE.md#phase-9-terminal-parity)
- [Asset authoring and sampling](ASSET_PRODUCTION_GUIDE.md#terminal-mantle-sampling)
- [Visual QA](VISUAL_QA_REPORT.md#phase-9-terminal-parity)
- [Terminal measurements](PERFORMANCE_REPORT.md#phase-9-terminal-parity)

Windows workspace checks, strict Clippy, and independent optimized game builds passed in both feature configurations. The terminal suite passed 130 tests and the GPU suite passed 142, with one benchmark ignored in each. The workspace formatter reports 57 paths with pre-existing drift, down from 59 in Phase 8.

Phases 8 and 9 are on `origin/main` at `c95c070`.

## Phase 10 — Visual world editor

The optional `atrocitus-world-editor` opens the forest RON schema with a native GPU viewport. It reuses the CLI session and validators for placement, undo and redo, and protected separate-destination export. The editor includes orthographic and perspective previews, visibility guides, asset inspection and render diagnostics. [World editor guide](WORLD_EDITOR.md)

The terminal workspace passed 132 tests and the GPU workspace passed 144, with one benchmark ignored in each. Five tests passed in the opt-in editor configuration. Dependency checks kept windowing crates out of the default game and CLI editor. The workspace formatter reports 56 paths with pre-existing differences, one fewer than Phase 9. [Editor verification and captures](VISUAL_QA_REPORT.md#phase-10-visual-world-editor)

Independent optimized terminal, GPU, and editor builds passed. Strict Clippy passed in all three configurations. The live graphical editor exported a draft that passed the CLI validator while preserving its runtime save fixture.
