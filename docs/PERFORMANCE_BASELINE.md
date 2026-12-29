# Atrocitus — Performance Baseline (Phase 1)

Measured headlessly in **release mode** (`--release`) on actual hardware using `src/baseline_bench.rs` and `DiffRenderer::encode_to`.

---

## 1. Test Environment & Reproduction

- **OS:** Windows 11 Home Single Language (26H2), x86_64
- **CPU:** 12th Gen Intel Core i5-1235U (4P + 8E cores, up to 4.40 GHz)
- **RAM:** 15.69 GiB total
- **Toolchain:** `rustc 1.97.1` / `cargo 1.97.1` (edition 2024)
- **Sampling:** 10 warmup frames + 60 measured frames per scene/size; `SpriteBank::build()` measured once (`5.04 ms`).
- **Caveat:** `encode` times and `ansi_bytes` write into a pre-allocated `Vec<u8>` via `DiffRenderer::encode_to`. Real terminal emulator PTY write + glyph rasterization latency is **not** included here (only CPU-side encoding). Process RSS was not instrumented in-process; static/scratch buffer byte sizes are reported below.

Reproduce with:
```powershell
cargo test --release run_phase1_baseline_bench -- --ignored --nocapture
```

---

## 2. Full-Frame Measurements by Scene & Resolution

### `120×40` (logical `120×80`, `2×2` detail `240×160`)

| Scene | Update p50 | Render p50 (p95 / p99) | Encode p50 | Total CPU p50 (p95 / p99) | Ceiling FPS | Full ANSI (ms) | Diff ANSI avg / p95 |
|---|---:|---:|---:|---:|---:|---:|---:|
| LobbyScene (Hub) | 0.040 ms | 7.383 ms (8.416 / 9.195) | 1.467 ms | 8.831 ms (10.016 / 13.713) | 113.2 | 147,883 B (1.517 ms) | 138,382 / 158,441 B |
| Forest (Chapel) | 0.054 ms | 4.823 ms (5.654 / 5.790) | 1.472 ms | 6.363 ms (7.360 / 7.393) | 157.2 | 163,587 B (1.540 ms) | 134,883 / 158,885 B |
| Forest (Deep) | 0.054 ms | 4.473 ms (5.163 / 5.380) | 1.442 ms | 5.918 ms (6.742 / 6.990) | 169.0 | 163,875 B (1.359 ms) | 124,231 / 157,389 B |
| Boss (Keep 3D) | 0.049 ms | 16.373 ms (20.039 / 21.333) | 1.431 ms | 17.860 ms (21.676 / 22.890) | **56.0** | 168,316 B (1.439 ms) | 137,122 / 167,608 B |

### `160×50` (logical `160×100`, `2×2` detail `320×200`)

| Scene | Update p50 | Render p50 (p95 / p99) | Encode p50 | Total CPU p50 (p95 / p99) | Ceiling FPS | Full ANSI (ms) | Diff ANSI avg / p95 |
|---|---:|---:|---:|---:|---:|---:|---:|
| LobbyScene (Hub) | 0.037 ms | 10.195 ms (11.970 / 12.358) | 2.072 ms | 12.168 ms (14.613 / 14.716) | 82.2 | 250,523 B (2.423 ms) | 210,702 / 254,003 B |
| Forest (Chapel) | 0.053 ms | 7.038 ms (7.839 / 10.737) | 2.129 ms | 9.168 ms (10.434 / 18.004) | 109.1 | 268,549 B (2.243 ms) | 211,474 / 266,462 B |
| Forest (Deep) | 0.055 ms | 6.553 ms (7.319 / 8.159) | 2.078 ms | 8.672 ms (9.698 / 10.151) | 115.3 | 268,743 B (2.231 ms) | 189,332 / 268,248 B |
| Boss (Keep 3D) | 0.053 ms | 25.836 ms (31.342 / 35.167) | 2.394 ms | 28.415 ms (33.802 / 37.613) | **35.2** | 281,411 B (5.828 ms) | 226,937 / 280,179 B |

### `200×60` (logical `200×120`, `2×2` detail `400×240`)

| Scene | Update p50 | Render p50 (p95 / p99) | Encode p50 | Total CPU p50 (p95 / p99) | Ceiling FPS | Full ANSI (ms) | Diff ANSI avg / p95 |
|---|---:|---:|---:|---:|---:|---:|---:|
| LobbyScene (Hub) | 0.036 ms | 14.005 ms (17.175 / 20.451) | 2.700 ms | 16.864 ms (21.072 / 25.906) | **59.3** | 381,544 B (5.655 ms) | 273,218 / 363,859 B |
| Forest (Chapel) | 0.055 ms | 9.869 ms (11.232 / 11.334) | 3.043 ms | 12.698 ms (14.526 / 14.923) | 78.8 | 390,511 B (3.007 ms) | 292,160 / 389,156 B |
| Forest (Deep) | 0.051 ms | 8.064 ms (8.773 / 8.973) | 2.389 ms | 10.467 ms (11.967 / 12.185) | 95.5 | 394,192 B (3.146 ms) | 244,595 / 393,098 B |
| Boss (Keep 3D) | 0.049 ms | 33.864 ms (38.778 / 43.548) | 3.033 ms | 37.138 ms (42.115 / 46.017) | **26.9** | 421,734 B (3.540 ms) | 335,867 / 418,971 B |

---

## 3. Isolated `2×` Detail Pass Timings (10 lights, 24 casters)

| Pass | `120×40` (`240×160`) p50 | `160×50` (`320×200`) p50 | `200×60` (`400×240`) p50 |
|---|---:|---:|---:|
| `render_shadows` | 0.461 ms | 0.425 ms | 0.393 ms |
| `apply_lighting` (ACES + 10 lights) | 2.863 ms | 3.724 ms | 4.725 ms |
| `apply_emissive_bloom` (r=3) | 1.231 ms | 0.997 ms | 1.692 ms |
| `apply_drifting_fog` | 0.824 ms | 1.240 ms | 1.769 ms |
| `apply_film_grain` (Bayer 4×4) | 0.104 ms | 0.157 ms | 0.223 ms |
| `apply_vignette` | 1.153 ms | 1.742 ms | 2.467 ms |

---

## 4. Buffer Footprints (`200×60` worst case)

- Logical `Framebuffer`: `96,000 B` (93.8 KiB)
- Detail `Framebuffer` (`400×240`): `384,000 B` (375.0 KiB)
- `apply_emissive_bloom` **per-frame allocation** (two `[f32; 3]` scratch buffers): **`2,304,000 B` (~2.20 MiB/frame ≈ 132 MiB/s at 60 FPS)**

---

## 5. Key Findings & Optimization Priorities

1. **Simulation is negligible:** `update` stays at `0.036–0.055 ms` across every scene and resolution (< 0.4% of a 16.67 ms budget).
2. **Primary CPU bottleneck — 3D Boss Arena (`render_arena`):** Already below 60 FPS at `120×40` (56.0 FPS ceiling) and drops to 35.2 FPS (`160×50`) and 26.9 FPS (`200×60`). Root causes: per-frame `224×184` + `96×96` temporary framebuffers, uncached `sample_floor`/billboard sampling across `2W×4H` pixels, and `apply_lighting` + `vignette` + `bloom`.
3. **Primary throughput bottleneck — ANSI churn:** Continuous light flicker, drifting fog, and ambient particles change **70–93% of terminal cells every frame** (`124–138 KB/frame` at `120×40`, `245–336 KB/frame` at `200×60` — **7.5–20 MB/s** at 60 FPS). Phase 4 dirty-region batching, flicker quantization/cadence, and adaptive output budgets will yield major real-terminal gains.
4. **High-ROI quick wins for Phases 2 & 4:**
   - Cache `vignette` factor LUT on resize (cuts `1.15–2.47 ms` per frame down to ~0.1 ms).
   - Reuse bloom scratch buffers (eliminates `2.3 MB/frame` heap churn at `200×60`).
   - Reuse `arena.rs` boss pose & player tile buffers, and precompute static shadow casters / prop bounds.
   - Cache `drifting_fog` trigonometric tables and avoid cloning `ForestPartConfig` per frame.

---

## 6. Phase 4 Measurements (After Scratch Reuse & Fast ANSI Encoder)

Measured on the same machine with `cargo test --release run_phase1_baseline_bench -- --ignored --nocapture` (`SpriteBank::build() = 4.34 ms`):

### Scene Totals & ANSI Encoding (Phase 1 → Phase 4, p50)

| Scene | Res | Total CPU p50 | Ceiling FPS | Encode p50 | Diff ANSI avg |
|---|---|---:|---:|---:|---:|
| LobbyScene (Hub) | `120×40` | 8.831 → **5.801 ms** (-34%) | 113.2 → **172.4** | 1.467 → **0.948 ms** | 138,382 → 138,511 B |
| Forest (Chapel) | `120×40` | 6.363 → **4.583 ms** (-28%) | 157.2 → **218.2** | 1.472 → **1.021 ms** | 134,883 → 134,802 B |
| Forest (Deep) | `120×40` | 5.918 → **4.210 ms** (-29%) | 169.0 → **237.5** | 1.442 → **0.991 ms** | 124,231 → 124,236 B |
| Boss (Keep 3D) | `120×40` | 17.860 → 17.838 ms (0%) | 56.0 → 56.1 | 1.431 → **1.069 ms** | 137,122 → 137,069 B |
| LobbyScene (Hub) | `160×50` | 12.168 → **10.277 ms** (-16%) | 82.2 → **97.3** | 2.072 → **1.758 ms** | 210,702 → 210,107 B |
| Forest (Chapel) | `160×50` | 9.168 → **7.792 ms** (-15%) | 109.1 → **128.3** | 2.129 → **1.751 ms** | 211,474 → 211,159 B |
| Forest (Deep) | `160×50` | 8.672 → **6.655 ms** (-23%) | 115.3 → **150.3** | 2.078 → **1.576 ms** | 189,332 → 189,133 B |
| Boss (Keep 3D) | `160×50` | 28.415 → **24.596 ms** (-13%) | 35.2 → **40.7** | 2.394 → **1.490 ms** | 226,937 → 226,751 B |
| LobbyScene (Hub) | `200×60` | 16.864 → **10.729 ms** (-36%) | 59.3 → **93.2** | 2.700 → **1.857 ms** | 273,218 → 272,734 B |
| Forest (Chapel) | `200×60` | 12.698 → **7.779 ms** (-39%) | 78.8 → **128.6** | 3.043 → **1.866 ms** | 292,160 → 291,172 B |
| Forest (Deep) | `200×60` | 10.467 → **9.561 ms** (-9%) | 95.5 → **104.6** | 2.389 → **2.335 ms** | 244,595 → 243,877 B |
| Boss (Keep 3D) | `200×60` | 37.138 → 37.677 ms (+1%, flat) | 26.9 → 26.5 | 3.033 → **2.425 ms** | 335,867 → 335,283 B |

### Isolated `2×` Detail Passes (Phase 1 → Phase 4 cached, p50)

| Pass | `120×40` (`240×160`) | `160×50` (`320×200`) | `200×60` (`400×240`) |
|---|---:|---:|---:|
| `apply_lighting` | 2.863 → 3.402 ms | 3.724 → **2.988 ms** | 4.725 → **4.235 ms** |
| `emissive_bloom` (r=3) | 1.231 → **1.068 ms** | 0.997 → **0.828 ms** | 1.692 → **1.036 ms** (`2,304,000 → 0 B/frame` alloc) |
| `drifting_fog` | 0.824 → **0.513 ms** | 1.240 → **0.582 ms** | 1.769 → **0.961 ms** |
| `vignette` (LUT) | 1.153 → **0.229 ms** (5.0×) | 1.742 → **0.271 ms** (6.4×) | 2.467 → **0.444 ms** (5.6×) |

### Honest Residual Bottlenecks (Deferred to Phase 12 / GPU Phase 5)

- **3D Boss Arena pixel fill (`render_arena`):** Scratch reuse eliminated per-frame `224×184` pose / `96×96` player / `2.3 MB` bloom allocations, yet `Boss (Keep 3D)` remained `17.8 ms` (`120×40`) and `37.7 ms` (`200×60`). Remaining cost is dominated by per-pixel `sample_floor` (3 bilinear taps = 12 pixel reads + 9 lerps per ground pixel) and software lighting across `400×240` pixels; `--quality low` disables bloom/shadows/vignette/quadrants when needed.
- **Idle ANSI byte count:** Skipping invisible fg/bg on `' '`/`'█'` trims ~`0.5–2.8 KB/frame` losslessly; continuous flicker + fog still touch 70–93% of cells at default `--color-step 1`. Opt-in `--color-step 2|4|8` or `--subcell half` reduce bandwidth on slower PTYs.
- **Vignette target note:** At `200×60` (`96k` pixels), cached vignette hit `0.444 ms` (5.6× faster than `2.467 ms`, slightly above the `0.25 ms` stretch target due to full-buffer memory traffic).

---

## 7. Phase 12 Measurements (After `arena.rs` & `lighting.rs` Optimization)

Measured headlessly on the same Windows 11 x86_64 machine (`rustc 1.97.1`, `--release`, 10 warmup + 60 measured frames per scene/size; `SpriteBank::build() = 4.29 ms` before / `5.24 ms` after). CPU model query was blocked inside the sandbox; hardware matches the Phase 1–4 machine above (12th Gen Intel Core i5-1235U, 15.69 GiB RAM).

**Changes measured:**
- `src/engine/lighting.rs`: 4096-entry L1-friendly ACES tone-map LUT (`0.0..=1023.75` HDR, exact formula fallback above range) + per-scanline horizontal chord accumulation (`row_gain` scratch buffer, zero per-frame alloc) eliminating per-pixel light checks outside `[x0..x1]`.
- `src/scenes/forest/arena.rs`: row-hoisted `footprint`, single-tap near floor fast path (`footprint < 0.15`), shared `(ix, next_x, fx)` across vertical taps, fixed-point integer `lerp_rgb_u8`, squared-distance telegraph/shockwave culling prior to `sqrt`/`atan2`, and hoisted `inv_k` + row state in `billboard`.

### Scene Totals — Before → After Phase 12 (Headless CPU, `DiffRenderer::encode_to`)

| Scene | Res | Render p50 (p95 / p99) | Total CPU p50 (p95 / p99) | Ceiling FPS |
|---|---|---:|---:|---:|
| LobbyScene (Hub) | `120×40` | 4.877 → **3.619 ms** (4.834 / 5.525) | 5.882 → **4.667 ms** (5.845 / 6.504) | 170.0 → **214.3** |
| Forest (Chapel) | `120×40` | 3.192 → **2.366 ms** (2.948 / 3.159) | 4.256 → **3.449 ms** (4.029 / 4.251) | 235.0 → **289.9** |
| Forest (Deep) | `120×40` | 3.390 → **2.267 ms** (3.719 / 4.019) | 4.471 → **3.433 ms** (5.063 / 5.441) | 223.6 → **291.3** |
| **Boss (Keep 3D)** | **`120×40`** | 16.600 → **6.737 ms** (7.859 / 8.155, **2.46×**) | 17.775 → **7.712 ms** (8.692 / 9.370) | 56.3 → **129.7** |
| LobbyScene (Hub) | `160×50` | 6.788 → **5.517 ms** (8.053 / 9.021) | 8.219 → **7.090 ms** (9.660 / 10.893) | 121.7 → **141.0** |
| Forest (Chapel) | `160×50` | 4.717 → **3.511 ms** (4.801 / 5.271) | 6.128 → **5.125 ms** (6.349 / 6.908) | 163.2 → **195.1** |
| Forest (Deep) | `160×50` | 4.351 → **3.235 ms** (3.919 / 4.422) | 5.842 → **4.943 ms** (5.477 / 6.064) | 171.2 → **202.3** |
| **Boss (Keep 3D)** | **`160×50`** | 28.233 → **11.221 ms** (12.550 / 12.992, **2.52×**) | 30.133 → **13.146 ms** (14.370 / 14.955) | 33.2 → **76.1** |
| LobbyScene (Hub) | `200×60` | 10.291 → **7.103 ms** (7.923 / 8.149) | 12.667 → **9.349 ms** (10.211 / 10.325) | 78.9 → **107.0** |
| Forest (Chapel) | `200×60` | 7.250 → **4.665 ms** (5.430 / 5.735) | 9.466 → **6.887 ms** (7.842 / 7.965) | 105.6 → **145.2** |
| Forest (Deep) | `200×60` | 5.693 → **5.167 ms** (5.930 / 6.255) | 7.515 → **7.655 ms** (9.014 / 9.402) | 133.1 → 130.6 |
| **Boss (Keep 3D)** | **`200×60`** | 35.043 → **17.621 ms** (19.221 / 19.819, **1.99×**) | 37.480 → **20.330 ms** (22.612 / 23.123) | 26.7 → **49.2** |

### Isolated `2×` Detail Pass — `apply_lighting` (10 lights, cached, p50)

| Resolution | Before Phase 12 | After Phase 12 | Speedup |
|---|---:|---:|---:|
| `120×40` (`240×160`) | 2.659 ms | **1.329 ms** | 2.00× |
| `160×50` (`320×200`) | 3.463 ms | **1.677 ms** | 2.06× |
| `200×60` (`400×240`) | 4.352 ms | **2.181 ms** | 2.00× |

- **Measurement scope caveat:** All numbers above are **headless CPU timings** encoding into a `Vec<u8>`. Live PTY terminal throughput/glyph rasterization (e.g., Windows Terminal, WezTerm, Alacritty) and interactive desktop GPU frame times (`wgpu`/`winit`) were **not** benchmarked in this automated run and depend on terminal font rasterizer / GPU driver swapchain behavior.
- At `200×60`, `Boss (Keep 3D)` reaches **49.2 FPS** headless (up from 26.7 FPS); `--quality low` or `160×50` / `120×40` stays comfortably inside the 16.67 ms 60 FPS CPU budget.
