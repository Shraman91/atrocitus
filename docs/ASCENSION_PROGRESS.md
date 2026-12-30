# Project Ascension progress

## Phase 0 — Repository audit and visual specification

Complete. Audited pre-Ascension commit `fbbbe2f`, checked the engineering guide against the live call sites, captured the 27-frame offscreen GPU baseline, measured terminal CPU and legacy GPU costs, and recorded acceptance gates. Windows verification passed 116 default and 120 GPU-feature workspace tests. The default and GPU check, Clippy, and game release builds passed. Existing formatting drift affects 65 files. Interactive presentation checks remain open as detailed in the [visual QA report](VISUAL_QA_REPORT.md).

## Phase 1 — Native GPU render architecture

Implemented the approved Desecrated Chapel slice with a native ground pass, instanced sprites, depth-aware transparency, point lights, and shared UI. The tested native frames used zero full-world texture upload bytes and zero CPU world raster calls. The terminal renderer and legacy GPU remain available. Menus, stacked overlays, software world diagnostics, and regions outside the Chapel use the legacy GPU route. See the [renderer architecture](NATIVE_GPU_ARCHITECTURE.md), the [Chapel comparison frames](VISUAL_QA_REPORT.md#phase-1-chapel), and the [measured results](PERFORMANCE_REPORT.md#phase-1-chapel).

From the repository root, launch either GPU pipeline or the terminal edition.

```sh
cargo run --release --features gpu -- --renderer gpu --gpu-pipeline native
cargo run --release --features gpu -- --renderer gpu --gpu-pipeline legacy
cargo run --release -- --renderer terminal
```

Enter the Chapel through the Gate of Trials in the Ashen Colosseum or continue a Chapel save. F10 displays the active pipeline and diagnostics. Phase 2 awaits approval.

Windows verification passed workspace checks, strict Clippy, and release builds in both feature configurations. The terminal workspace passed 116 tests and the GPU workspace passed 122 tests, with one benchmark ignored in each. The terminal build's normal dependency tree contains neither wgpu nor winit. The existing repository-wide formatting check still reports pre-existing drift.
