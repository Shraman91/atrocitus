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

Windows verification passed workspace checks, strict Clippy, independent release builds, and 121 terminal plus 127 GPU workspace tests. The repository-wide formatter still reports 63 paths with pre-existing drift. Phase 4 awaits approval.
