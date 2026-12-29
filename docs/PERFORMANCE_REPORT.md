# Ascension performance report

## Phase 0 baseline

Windows, Intel Core i5-1235U and Iris Xe, release build at `fbbbe2f`. Each workload used 10 warm-up and 60 measured frames. See the [headless benchmark](ascension-baseline/headless-benchmark.txt), [GPU timing log](ascension-baseline/gpu-instrumented.txt), and [offscreen working-set sample](ascension-baseline/gpu-instrumented-memory.txt).

Greatwood at terminal 200×60 took 17.136 ms p50, 19.466 ms p95, and 19.839 ms p99 for CPU update, framebuffer construction, and ANSI encoding to memory. The legacy GPU Greatwood fixture at a 1280×800 offscreen target took 0.705 ms p50, 0.712 ms p95, and 0.712 ms p99 across the timestamped GPU passes after upload. Its per-frame detail-image payload was 256,000 bytes. Legacy GPU submission and completion are recorded separately from frame presentation. Neither benchmark measures desktop or terminal-emulator presentation.
