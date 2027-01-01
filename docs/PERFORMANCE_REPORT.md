# Ascension performance report

## Phase 0 baseline

Windows, Intel Core i5-1235U and Iris Xe, release build at `fbbbe2f`. Each workload used 10 warm-up and 60 measured frames. See the [headless benchmark](ascension-baseline/headless-benchmark.txt), [GPU timing log](ascension-baseline/gpu-instrumented.txt), and [offscreen working-set sample](ascension-baseline/gpu-instrumented-memory.txt).

Greatwood at terminal 200×60 took 17.136 ms p50, 19.466 ms p95, and 19.839 ms p99 for CPU update, framebuffer construction, and ANSI encoding to memory. The legacy GPU Greatwood fixture at a 1280×800 offscreen target took 0.705 ms p50, 0.712 ms p95, and 0.712 ms p99 across the timestamped GPU passes after upload. Its per-frame detail-image payload was 256,000 bytes. Legacy GPU submission and completion are recorded separately from frame presentation. Neither benchmark measures desktop or terminal-emulator presentation.

## Phase 1 Chapel

Windows, Intel Iris Xe, Vulkan. The debug offscreen test used a 480×300 world image and a 1280×800 destination with High effects. It submitted one warm-up and 300 measured scene extracts from the same Chapel state. Initial texture traffic was 34,360 bytes for visible sprite frames and 1,165,800 bytes for the Chapel ground. During the measured frames both texture upload counts stayed at zero. The test counted zero full-world uploads and zero software scene raster calls. This run showed 13 visible sprite instances, five world draw calls, and 3,120 instance bytes per frame. Dynamic draw costs depend on the visible sprites and effects.

| Measurement | p50 | p95 | p99 |
|---|---:|---:|---:|
| CPU scene extraction | 0.214 ms | 0.317 ms | 0.454 ms |
| GPU world pass | 0.345 ms | 0.510 ms | 0.511 ms |
| GPU bloom passes | 0.251 ms | 0.370 ms | 0.371 ms |
| GPU composite and glyphs | 0.472 ms | 0.703 ms | 0.703 ms |

The GPU rows use periodic device timestamp samples. The CPU row measures extraction only. The test does not measure VSync pacing or live desktop presentation. F10 shows CPU acquire and present-call timings in the window runner and the GPU world, bloom, and composite pass timings on supported devices.

## Phase 2 Chapel geometry

The Phase 2 offscreen trace ran on the same Iris Xe Vulkan adapter, with a 480×300 world target and a 1280×800 output. This sample submitted 366 mesh triangles in 12 visible pieces, 10 sprite instances, and 12 total world draw calls. The first frame initialized 604,360 bytes of vertex and index buffers. After warm-up, 300 frames submitted 3,552 instance bytes per frame with zero new mesh, atlas, terrain, or complete world image uploads.

| Measurement | p50 | p95 | p99 |
|---|---:|---:|---:|
| CPU scene extraction | 0.352 ms | 0.555 ms | 1.316 ms |
| GPU world pass | 0.600 ms | 0.603 ms | 1.844 ms |
| GPU bloom passes | 0.367 ms | 1.160 ms | 1.184 ms |
| GPU composite and glyphs | 0.702 ms | 0.714 ms | 0.723 ms |

These debug-build samples record the offscreen workload while the workspace verification matrix was running. Interactive frame pacing remains unmeasured. The capture uses `native_chapel_draws_without_software_raster_and_keeps_resident_assets` with `ATROCITUS_ASCENSION_CAPTURE_DIR` set to the image output directory.

## Phase 3 native Keep

The Iris Xe Vulkan gameplay fixture submitted the following world workloads at 480×300 internal resolution and 1280×800 output. It used the display-independent logical view at every camera stage.

| Stage | Visible sprites | Mesh triangles | World draws | Instance bytes |
|---|---:|---:|---:|---:|
| Exploration | 11 | 24 | 6 | 2,208 |
| Entrance tilt | 31 | 146 | 13 | 5,280 |
| Active perspective | 26 | 164 | 15 | 5,088 |
| Root warning | 27 | 164 | 15 | 4,992 |

The initial frame uploaded 51,272 bytes of mesh data and 1,130,500 bytes of ground texture data. Both resources stayed resident through the sampled tilt, perspective, and attack frames. Each sampled native Keep frame used zero complete world framebuffer upload bytes and zero software world raster calls. Interactive frame pacing remains unmeasured.

## Phase 4 mantles

The shared native sprite atlas reserves 36 MiB of texture texels across 2048×2048 RGBA8 albedo, R8 emission and RGBA8 normals. An individual 48×64 mantle frame submits 27,648 bytes when first resolved. The validated 860-frame art catalog fits the atlas budget. The two software sprite sizes are compiled once per process and reused.

The 301-frame offscreen Chapel fixture ran on Windows with Intel Iris Xe and Vulkan. Initial atlas uploads totaled 46,224 bytes. The repeated stationary frame reported zero atlas, terrain or mesh uploads and zero full-world software framebuffer uploads. It drew five sprites and 366 mesh triangles across 12 world draws. The separate mantle fixture confirmed zero atlas bytes on the repeat draw for each class.

| Time in ms | Median | p95 | p99 |
|---|---:|---:|---:|
| CPU scene extraction | 0.331 | 0.455 | 0.697 |
| GPU world pass | 0.361 | 0.461 | 0.553 |
| GPU bloom | 0.249 | 0.319 | 0.345 |
| GPU composite | 0.470 | 0.601 | 0.616 |

These are offscreen phase timings. Interactive FPS and broader hardware targets remain to be measured.

## Phase 5 lighting

Windows, Intel Iris Xe, Vulkan. The debug offscreen nave fixture used a fixed gameplay state and a 1280×800 output. High renders the world at 480×300 with a 768×768 directional shadow map. Low renders at 320×200 with base fog and contact shadows. The table compares each complete preset, including its internal resolution. It uses 15 timestamp samples per preset after warm-up.

| Preset and pass | Median ms | p95 ms | p99 ms |
|---|---:|---:|---:|
| High world | 0.740 | 0.807 | 0.807 |
| High directional shadows | 0.094 | 0.103 | 0.103 |
| Low world | 0.341 | 0.426 | 0.426 |
| Low directional shadows | 0 | 0 | 0 |

The separate 301-frame High courtyard fixture measured 0.395 ms median CPU scene extraction and 0.635 ms median GPU world time. Its steady frame recorded five sprites, 382 mesh triangles, 18 world draws, six shadow draws, seven selected lights and 36 motes. It repeated with zero atlas, terrain, mesh and point-light visibility uploads after warm-up. The first local light visibility row uploaded 512 bytes. All native fixtures avoided a full software world framebuffer upload.

The High shadow map occupies 2.25 MiB of depth texels. The point-light visibility texture uses 6 KiB. Low uses a one-texel directional placeholder and skips directional shadow submission. Interactive frame pacing and broader GPU hardware remain unmeasured.

## Phase 6 regional scenery

Windows, Intel Iris Xe, Vulkan. The High fixtures submitted a 480×300 world at a 1280×800 output. The table records the second draw of each fixed regional gameplay state.

| Region | Visible sprites | Mesh triangles | World draws | Shadow draws |
|---|---:|---:|---:|---:|
| Ashen Colosseum | 27 | 318 | 31 | 2 |
| Desecrated Chapel | 4 | 1,188 | 17 | 5 |
| Autumnal Woods | 12 | 166 | 21 | 3 |
| Gloomwood Deep | 9 | 114 | 20 | 3 |
| Dread Keep approach | 3 | 24 | 7 | 3 |

The repeat draws uploaded zero bytes for the ground, mesh, sprite atlas and local light visibility. The native fixtures also reported zero complete software framebuffer upload bytes. The mesh and detail costs vary with the camera and visible scenery. The five-region comparison measures submitted work and residency. Interactive frame pacing remains unmeasured.
## Phase 7 interface workload

The interface coverage atlas uses 2,949,120 bytes of R8 texture storage per GPU pipeline and is uploaded at creation. The compositor reuses the instance buffer and draws the coverage atlas, panel rules and meter fills in one batch. Background-only cells skip font sampling. This calculation describes texture storage. Phase 7 did not measure the UI’s isolated frame time.
## Phase 8 combat effects

The shared combat pool holds up to 128 shards and 24 short-lived bands. The GPU caps visible combat motes at 24, 48, 80, and 128 for Low through Ultra. Countdown rings and sweep outlines are outside that cosmetic cap. The terminal samples every second shard at full motion and every fourth shard in reduced motion. The GPU reuses the transparent instance buffer and resident sprite atlas. The encounter fixture checks Low’s mote cap and zero software world-frame upload bytes. Isolated particle GPU timing remains unmeasured.

High preset on Windows with Intel Iris Xe and Vulkan, using a 480×300 world presented at 1280×800. World draws include architecture, sprites, warnings, and effects.

| Captured state | Combat motes | World draws |
|---|---:|---:|
| Entrance | 0 | 14 |
| Root countdown | 0 | 15 |
| Root impact | 18 | 19 |
| Seed pod impact | 22 | 19 |
| Active sweep | 30 | 31 |
| Stomp impact | 24 | 17 |
| Exposed heart | 0 | 15 |
| Perfect deflection | 18 | 21 |
| Dissolution | 19 | 19 |

## Phase 9 terminal parity

Windows x86-64, optimized headless benchmark. Each scene ran for 10 warm-up frames and 60 measured frames at 120×40, 160×50, and 200×60. Total CPU time includes simulation, software rendering, and ANSI encoding into an in-memory buffer. The table shows the reverse-order repeat for High and the serial Low run at 160×50. Live ConPTY tests checked input, layout, and recovery separately.

| Scene | Phase 8 High p50 / p95 / p99 ms | Phase 9 High p50 / p95 / p99 ms | Phase 9 Low p50 / p95 / p99 ms | Phase 8 High / Phase 9 High / Phase 9 Low mean ANSI diff bytes |
|---|---:|---:|---:|---:|
| Ashen Colosseum | 9.085 / 9.896 / 10.290 | 9.247 / 9.768 / 9.860 | 1.968 / 2.326 / 2.446 | 215,770 / 215,764 / 223,590 |
| Desecrated Chapel | 6.326 / 6.808 / 6.931 | 6.598 / 7.074 / 7.288 | 1.260 / 1.342 / 1.352 | 210,913 / 210,119 / 202,411 |
| Gloomwood Deep | 5.807 / 6.163 / 6.373 | 6.852 / 7.634 / 7.659 | 1.221 / 1.474 / 1.638 | 189,896 / 190,978 / 199,005 |
| Greatwood perspective | 18.448 / 19.330 / 19.415 | 17.903 / 18.975 / 19.049 | 4.336 / 4.670 / 4.768 | 207,650 / 206,881 / 192,529 |

High uses the detailed quadrant buffer. Low uses half-block output, a logical-resolution world buffer, and lighter effects. The Low Keep p95 was 3.786 ms at 120×40, 4.670 ms at 160×50, and 6.827 ms at 200×60. At 200×60, Low avoids the 384,000-byte RGBA detail buffer and retains the 96,000-byte logical framebuffer.

High measurements varied between the two runs. For example, Gloomwood at 200×60 had Phase 8 p95 values of 12.890 and 15.448 ms and Phase 9 p95 values of 29.693 and 13.614 ms. The slower Phase 9 sample also had slower simulation update and ANSI encoding. Its isolated detailed fog pass measured 1.625 ms median.

Run the benchmark from the repository root. High is the default. Set the quality override for the separate Low run.

```powershell
cargo test --release --bin atrocitus baseline_bench -- --ignored --nocapture
$env:ATROCITUS_BENCH_QUALITY = 'low'
cargo test --release --bin atrocitus baseline_bench -- --ignored --nocapture
```

## Phase 10 editor diagnostics

The Chapel editor fixture used Intel Iris Xe with Vulkan. The scene rendered at 396×288 into a 1280×928 output. These counters describe the initial submission for each captured view.

| View | World draws | Shadow draws | Instances | Resident mesh vertices | Submitted mesh indices |
|---|---:|---:|---:|---:|---:|
| Orthographic | 33 | 7 | 106 | 10,720 | 5,442 |
| Perspective | 40 | 7 | 178 | 10,720 | 9,018 |

The texture estimate was 39.0 MiB in each capture, including 36.0 MiB for the three shared atlas plates. The initial draft uploaded 1,165,800 bytes of ground and 793,280 bytes of mesh data. Offscreen captures recorded submission counts. The live diagnostic pane samples pass timings when its adapter provides timestamp queries.
