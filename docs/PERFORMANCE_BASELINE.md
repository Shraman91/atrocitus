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
