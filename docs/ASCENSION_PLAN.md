# Atrocitus Project Ascension

## Phase 0 audit and proposed implementation plan

**Audited source** `fbbbe2f` on `main`
**Scope** Read-only audit of the game and an isolated benchmark and capture probe. The Phase 0 baseline describes the source before Ascension. The owner approved the native GPU Chapel slice for Phase 1.

## What the repository contains

| Claim | Verified implementation and boundary |
|---|---|
| Shared game and fixed step | Rust 2024. The terminal and GPU loops both drive `SceneManager` with 60 Hz fixed steps. They share `InputState`, key remapping, combat, saves, and settings. `InputFrame` exists and has tests. Live player and scene updates currently use `InputState` plus a separately resolved world aim. |
| Terminal and GPU | The terminal has half-block, quadrant, and Braille encoding, dirty rows, color quantization, and synchronized output. `default = []` has neither wgpu nor winit in its normal dependency tree. The GPU option is an actual wgpu/winit window with post-processing, instanced UI glyphs, and CPU-prepared world pixels. See [Cargo.toml](../Cargo.toml), [main.rs](../src/main.rs), and [gpu/window.rs](../src/engine/gpu/window.rs). |
| Render contract | Terminal and headless implement `RenderBackend`. `GpuApp` calls a separate `GpuPipeline` directly. `RenderFrame::from_dual_layer` supplies a default camera and empty sprite, light, shadow, particle, and UI slices. It has no terrain, geometry, or material descriptors and always borrows a `Framebuffer` and `UiCanvas`. See [render_backend.rs](../src/engine/render_backend.rs). |
| Combat and AI | Five playable mantles, shared combat resolution, stamina, posture, and deflection are active. The RON attack table and `AttackStateMachine` are tested independently. Live class attacks still use the player code. Enemy AI uses LOS, axis sliding, and last-known-position investigation. A* exists and is tested for grid navigation and terrain connectivity. The live enemy update does not call it. |
| Camera and bosses | `Camera` follows world positions in logical pixel space. Greatwood's own encounter drives yaw, blend, attack telegraphs, billboards, and reward state. `View::project` and `View::ground` have a tested round-trip error below 0.005 world units for the existing fixtures. The modular controller's Hollow Executioner is headless. |
| World and persistence | RON area and world data, Blight, one-way Moonroot Pools-to-Chapel passage, branching endings, v0/v1 save compatibility, isolated slots, settings, and checkpoint recovery are present. Three expansion regions remain blueprints. |
| Assets and mods | PNG/RON loader, metadata validation, shelf atlas, hot-reload helper, gallery, and data mod loader exist. The shipped `assets/` contains its authoring README. Live characters and environments are procedural. The gallery resolves external sprite sheets. GPU instances currently use a glyph atlas. The sprite mod override accessor and sprite atlas lack a live gameplay sprite-rendering call site. |
| Editor, tests, and release | Phase 11/12 added the standalone CLI editor with validation and undo/redo, the F10 CPU profiler, debug overlays, replay and snapshot tests, and terminal/GPU package workflows across three OSes. There is a CLI editor, with a GUI editor still on the Ascension roadmap. This audit checks workflow definitions and the Windows build. |

## Rendering audit

1. The terminal path calls `SceneManager::render`, creates a dual-layer frame, and encodes changed terminal cells through `DiffRenderer`. `Framebuffer` stores logical color plus optional reusable 2× detail. Preserve this path and its battle-tested picking, font handling, debug overlays, dither, emission, and resize behavior.
2. GPU also calls `SceneManager::render`. `GpuPipeline::render` then repacks all selected pixels into RGBA and calls `Queue::write_texture` every frame. The runtime grid is 160×50 cells, or 160×100 logical pixels. A ready detail buffer uploads 320×200×4 = 256,000 bytes. The base-only upload is 64,000 bytes. A full detail upload at 60 frames per second would submit 15.36 MB/s of world-color payload, before row padding, UI, and staging overhead. These are byte counts, with timings measured separately.
3. The high preset submits two bloom draws, one composite draw, and one instanced glyph draw when UI is present. There are zero world-geometry or world-sprite draws. It uses an RGBA8 scene texture and has no depth attachment, material batches, lighting geometry, or separate emissive target. Ambient lighting, occlusion, sprite sorting, and the Greatwood scene are already baked into CPU pixels. Shader damage flash has a slot, with zero supplied for its live uniform.
4. Texture dimensions are cached and buffers reused. `ensure_scene_textures` rebuilds the scene, two bloom textures, and their bindings on input dimension changes. Switching between logical-only menus and detailed world scenes can trigger these changes. Resizing a native window currently reconfigures its surface and viewport separately. Sprite atlas lifetime, surface/device recovery, and target recreation should be independently observable in the native path.
5. The boss is still the highest CPU workload in the measured fixtures. Its floor sampling, walls, telegraphs, world lighting, and projected sprite compositing all happen before GPU submission. Phase 12 already optimized the floor sampler and lighting. See [arena.rs](../src/scenes/forest/arena.rs), [lighting.rs](../src/engine/lighting.rs), and [the Phase 12 baseline](PERFORMANCE_BASELINE.md).
6. GPU upload selects the detail buffer directly when ready. CPU draws made only to the logical buffer after `resolve_detail` can therefore be absent from GPU presentation unless a later operation merges them. The terminal resolves this case when selecting subcell colors. Treat the cursor, floating text, bonfire prompts, and debug graphics as explicit migration and QA cases. Keep `UiCanvas::clear_rect` preview holes intact.
7. `GpuApp` scales its fixed grid to a letterboxed window and passes inverse viewport coordinates to gameplay. The GPU world image and glyph layout inherit this shared grid. The current CPU profiler combines upload, encoding, submit, and present work into one GPU-side CPU measurement. It has no GPU pass timestamps.

### Coordinate contract

| Space | Rule |
|---|---|
| Simulation | Existing 2D ground `(x,y)`, collision geometry, hit bands, ability ranges, and gameplay look direction. Resolution never changes these units. |
| Arena reference projection | Existing `View` transforms ground to its logical viewport and back. Capture its values after simulation. Keep camera-relative steering and hit targeting authoritative. |
| Terminal | W columns by H rows, W×2H logical pixels, optional 2W×4H detail. `UiCanvas` remains cell-based and Unicode-width-aware. |
| GPU world | Map `(x,y)` to `(x, visual_elevation, y)` with a documented handedness. Elevation, mesh geometry, and material shading are presentation state. |
| GPU scene image | Render to a configurable internal color/depth target. Start the comparison with 480×300 and 640×400 trials at the current 16:10 reference aspect. The same scene framing and world aim should survive an internal quality-scale change. |
| Swapchain and UI | Native physical pixels for presentation, DPI-independent designed units for later GPU UI, and character cells for terminal UI. Convert pointer position through the matching viewport and the projection that drew the scene. Letterbox bars are outside the scene interaction area. |

## Measurements and visual evidence

Windows machine with Intel Core i5-1235U, `rustc 1.97.1`, release harness, shipped data copied into an isolated fixture, 10 warm-up and 60 measured frames per scene and grid. The benchmark encodes ANSI to memory and times CPU work. It excludes terminal-emulator glyph rendering and PTY throughput. Raw results are in [headless-benchmark.txt](ascension-baseline/headless-benchmark.txt).

| Workload | CPU update p50 | CPU render p50 | ANSI encode p50 | Total p50 / p95 / p99 |
|---|---:|---:|---:|---:|
| Colosseum at 160×50 | 0.044 ms | 5.967 ms | 1.684 ms | 7.797 / 9.350 / 9.681 ms |
| Chapel at 160×50 | 0.083 ms | 4.696 ms | 1.991 ms | 6.813 / 10.145 / 10.546 ms |
| Greatwood at 120×40 | 0.048 ms | 6.183 ms | 0.839 ms | 7.084 / 7.879 / 8.440 ms |
| Greatwood at 160×50 | 0.063 ms | 10.871 ms | 1.567 ms | 12.620 / 13.926 / 14.215 ms |
| Greatwood at 200×60 | 0.062 ms | 14.877 ms | 2.260 ms | 17.136 / 19.466 / 19.839 ms |

At 200×60 the harness reports 96,000 bytes of base color, 384,000 bytes of detail color, and 2,304,000 bytes of reusable bloom capacity. These are buffer footprints. Workspace tests passed with **116 default and 120 GPU-feature tests**, including the editor, and one benchmark was ignored per suite. Both feature configurations passed Cargo checks, Clippy with `-D warnings`, and game release builds. The Windows sandbox emitted a build-cache hard-link fallback warning. The GPU shader creation test can return early on unavailable adapters. The offscreen probe gives separate hardware evidence. `cargo fmt --all -- --check` reported existing drift in 65 files on this commit.

### Offscreen GPU hardware baseline

Intel Iris Xe using Vulkan. Legacy high-quality pipeline with a 320×200 scene upload and a 1280×800 offscreen render target. Both timed scenes reuse fixed game frames. The audit probe inserted timestamp queries into a scratch copy of the shipped passes. It ran 10 warm-up and 60 measured submissions per workload. See [raw timing log](ascension-baseline/gpu-instrumented.txt) and [process memory sample](ascension-baseline/gpu-instrumented-memory.txt).

| Workload | CPU upload enqueue p50 / p95 / p99 | GPU first pass to last p50 / p95 / p99 | Serialized submit and completion wait p50 / p95 / p99 |
|---|---:|---:|---:|
| Colosseum | 0.043 / 0.127 / 0.175 ms | 0.701 / 0.705 / 0.707 ms | 1.808 / 2.087 / 2.247 ms |
| Greatwood | 0.037 / 0.106 / 0.131 ms | 0.705 / 0.712 / 0.712 ms | 1.597 / 2.005 / 2.404 ms |

The upload figure times the host `write_texture` call with a prepacked RGBA buffer. The GPU timestamp span covers both bloom passes and composite with glyphs. It starts after the queued transfer and excludes swapchain acquire, present, and the desktop compositor. Each workload submits four draws with visible glyphs and 256,000 bytes of scene color per frame. Peak sampled process working set was 383,660,032 bytes (365.9 MiB) for the mixed capture run. That includes CPU textures, application and driver allocation, and capture overhead. GPU memory residency and live frame pacing remain unmeasured.

The five [checked-in screenshots](screenshots) are from `9196ba3`, with an older HUD. Colosseum's warm/cold split and Greatwood's three glowing growths give strong focal points. Broad Colosseum highlights wash out nearby silhouettes. The Chapel's dark stone merges with its masonry, and the Chapel and Gloomwood reuse closely related gate shapes. The five class cards read at a glance, with simple faces, sparse equipment shading, and unused lower space. Keep the silhouettes, colors associated with interaction, and readable arena cues as baseline comparisons.

The [current capture set](ascension-baseline/captures/) contains frames from the actual scene renderer and legacy GPU passes. It includes all five playable areas, title and loading, class select and gallery, merchants and dialogue, backpack, spellbook, map, settings, pause, attributes, Blight rite, Greatwood approach frames, combat, death, and the Ashen Dawn victory. Death and victory use controlled gameplay fixtures. The new frames corroborate overexposed bonfire highlights, repeated masonry patterns, narrow low-contrast GPU glyphs, a Greatwood crown cropped during the tested approach, and portions of the base HUD visible around the map. Treat these as repeatable visual QA cases. Interactive terminal captures, desktop swapchain captures, DPI and fullscreen checks, and physical presentation timing are open.

## Proposed art and UI specification

- Use chipped limestone, black oak, worn bronze, and fractured oath rings as recurring architectural and material details. Give each region distinct silhouettes, even when viewed in grayscale. Use a cool upper-left key in exploration and warm local light from braziers. Use a raised orthographic view around 52° downward as a Phase 2 test angle. Reserve the lower perspective for the arena.
- Pilot a 48×64 source canvas for a humanoid, with a consistently marked foot pivot and roughly 5.5–6 heads of height. Test 64×96 for frames where layered gear or extended motion benefits from it. Keep an approximate starting density of two source texels per visual world unit and keep collision anchors separate. Preserve deliberate small silhouettes in terminal variants. Treat these dimensions as a testable art brief.
- Use 3–5 shades per material ramp. Anchor the world with Void Black `#08090D`, Obsidian `#13151C`, Ash Grey `#363A43`, and Ancient Stone `#77747A`. Use Antique Bronze `#AD8950` for worn trims, Blood Crimson `#8F2638` for cloth and danger, Ember Orange `#E99A43` for fire, Spectral Teal `#398C89` for living mire, Moonlight Silver `#A9BACD` for silhouettes, and Arcane Violet `#7860A8` for Blight. Add shape or text alongside color for attack cues and statuses.
- Use warm bronze, ember, and cool stone for the Colosseum. Use silver light, worn grey masonry, and dim violet glass for the Chapel. Use russet leaf litter, charcoal trunks, and amber light for Autumnal Woods. Use blue-black roots, teal spores, and silver pools for Gloomwood. Use obsidian, crimson hanging cloth, and warm roots against moonlit stone for Dread Keep.
- Key frames show anticipation, contact, and follow-through. Feet should stay planted during pivots. Cloth and equipment can trail the pose. Gameplay owns hit frames, recovery, hit-stop, and stamina. Preserve Knight armor and shield mass, Assassin hood and paired blades, Mage catalyst, Hunter coat and pole silhouette, and Alchemist glass and instruments.
- Put resources and statuses top-left, souls and region top-right, equipment and cooldowns bottom-left, and prompts and boss cues bottom-center. Keep the middle clear. Use charcoal panels, restrained bronze borders, one display face candidate such as Cormorant Garamond, and a legible UI face candidate such as Source Sans 3, subject to asset licensing and rendering tests. Keep keyboard focus visible, use 8-unit spacing for the GPU panel design, and retain real terminal text where appropriate.

## Phase 1 proposal for approval

Start with the **Desecrated Chapel**. Its player, enemy, props, emissive gate, and fog make it a useful controlled comparison with the legacy renderer.

1. Add reusable, borrowed scene descriptors alongside the existing dual-layer API in `src/engine/render_backend.rs` and a focused render-scene module. Give assets and geometry stable IDs and explicit invalidation. Extract the camera, clip/frame with pivot and layers, props, terrain, lights, and effect requests from current scene state. Keep shared timing and selection logic in the existing game. A descriptor for visual telemetry is valid only if the renderer or debug tools use it.
2. In `src/scenes/mod.rs`, `src/scenes/forest.rs`, `src/game/player/render.rs`, and the asset registry, separate Chapel world extraction from overlay drawing. Keep existing `Scene::render` for terminal and legacy GPU. A supported native frame should never invoke the CPU world rasterizer. Use resident ground and sprite asset textures from existing inputs for the first slice, then replace the ground presentation with authored geometry in Phase 2.
3. In `src/engine/gpu/{window,pipeline,device,viewport}.rs` and a native WGSL module under `shaders/`, add a native branch and explicit `--gpu-pipeline legacy|native` selection. Legacy remains the default while coverage grows. Expose which scenes take each path. Use a forward opaque/cutout pass writing depth, sorted transparency reading depth, and separate post-process and UI passes. Use a linear scene target and test color conversion at presentation. Use padded atlas UVs, emissive masks where present, and a normal-map binding point with a neutral fallback. Keep the existing GPU UI initially.
4. Extend the profiler with CPU extraction, instance bytes, scene texture upload bytes, resource rebuilds, draws, visible sprites, GPU timestamp passes where available, and acquire/present timings. Separate CPU queue timing and offscreen completion from actual interactive pacing. Preserve feature gates and use the existing CLI/editor architecture.

### Phase 1 acceptance tests

- On a supported Chapel frame, counters show visible sprite instances, real world draws, **zero full-frame scene texture upload bytes**, and **zero CPU world raster calls**. Instances are batched by atlas/material and the atlas stays resident across a 300-frame steady-state trace.
- Compare a shared fixed-step fixture for terminal, GPU legacy, and GPU native. Player/world state, action timings, collision decisions, saved state, and encounter event sequences agree. Pointer tests cover matching world targets, viewport edges, letterboxing, and a change in internal resolution.
- Run the three mandated terminal grid sizes and exercise native resize, minimize/restore, fullscreen, and fallback reporting. Use compatible hardware or offscreen adapters as available, with explicit evidence for each. Check emissive edges, depth/alpha ordering, text layers, visual comparison frames, and preview cutouts.
- Pass terminal and GPU check/test/Clippy/release matrices. Keep default dependencies GPU-free, retain save/editor/mod compatibility, and capture a side-by-side visual fixture from each active renderer.

## Phase 2 approved Chapel geometry

Use the existing Chapel prop anchors and room dimensions to build indexed geometry. Keep the existing ground art and routes as texture data across 64-unit chunks. Use textured height-bearing masonry, furniture, and retaining walls in the existing footprints. Shade meshes with face normals. Place paper sprites on upright world-space planes with their existing projected foot pivots and use the same depth buffer as the meshes. Compensate the 52-degree orthographic projection so the ground plane keeps the same scale and aim mapping.

The primary risks are altered route cues, sprite clipping, foreground obstruction, texture seams, and excess per-frame GPU traffic. The gates are a fixed-step replay across render paths, a pixel-level GPU test of wall occlusion and foreground fading, stable texture and mesh residency after warm-up, comparison captures of the Chapel, and independent terminal and GPU builds. The first geometry rollout is scoped to the Chapel. Other regions and the boss perspective keep their existing presentation paths.

## Phase 3 approved encounter camera

Move the entrance, orbit, victory hold, and return timeline out of Greatwood's combat counters into a reusable camera rig. Use the same logical viewport, yaw, pivot, and rational scale for the terminal inverse projection and the GPU's homogeneous Keep projection. Give the Keep resident floor and wall geometry so it can remain on the native route throughout the encounter. Use the existing Greatwood part frames and gameplay attack parameters for billboard poses and world-space warnings.

The principal risks are reversed depth during intermediate blends, discontinuities at the yaw seam, drift from a static mouse, occluding near walls, and persistence changes at victory. Check exact floor picking across sizes and yaws, pixel visibility partway through the tilt, keyboard lock-on, reduced motion, fixed-step attack and victory timing, and uninterrupted native submission. Capture both GPU routes using the same input fixture and verify the terminal release at its required grid sizes.

## Phase 4 approved mantle production

Reuse the PNG/RON loader and the shared world sprite submission. Validate paired albedo, emissive and normal plates and compose an aligned starting-kit layer at load time. Store 48×64 native frames, a shared logical footprint, and compact software previews. Read directional clips from both renderers. Continue to use the player's fixed-step combat progress to select combat poses. Show the same authored clips and masks in the gallery and bundle the plates in both release archives.

The principal risks are pivot drift under camera rotation, loss of small details in the terminal, stale atlas entries, invalid companion plates, and a missing asset directory in a packaged build. Require an asset validator, preserved procedural fallbacks, native atlas residency after warm-up, gameplay and class-selection captures, terminal playback at the required grid sizes, and full terminal and GPU verification.

## Phase 5 approved lighting, materials and atmosphere

Use the existing forward world pass for material response, fog, and reflections. Precede it with an optional directional depth pass for the Chapel and Keep. Reuse the existing mesh and sprite residency. Cache a floor-level visibility profile for strong point lights that need wall blocking. Apply regional grading before the existing native UI composition and retain gameplay-driven light, hazard and damage inputs. [Pass scheduling](../src/engine/gpu/pipeline.rs) · [World shading](../shaders/native_world.wgsl) · [Point-light visibility](../src/engine/gpu/native_local_shadows.rs)

The visual risks are shadow acne, detached contact shadows, fog obscuring warning shapes, muted character contrast, and liquid highlights overpowering nearby objects. The workload risks are per-frame static uploads and shadow processing on Low. Verify visible mesh and sprite occlusion, changes to puddle highlights, residency, all existing projection and combat tests, matched quality captures, independent release builds, and measured GPU pass costs.

## Phase 6 approved environmental overhaul

Keep the existing area files authoritative for footprints, travel, landmarks and encounters. Add deterministic surface details to the shared terrain and use the existing prop anchors for original seasonal vegetation, worn masonry and heraldry. Extend native submission to the hub and both wooded regions. Add depth-bearing architecture to the hub, reflective water to Gloomwood and layered ramparts to the Keep. Retain the software views and the existing viewport transforms. [Terrain art](../src/game/world/scenery.rs) · [Regional geometry](../src/scenes/environment_mesh.rs)

The principal risks are obscured actors, mismatch between visible and walkable ground, visual clutter over warnings, and resource churn while crossing regions. Verify authored travel routes and old checkpoints, the Greatwood camera and targeting, all five regional render paths, and representative gameplay frames in both editions.

## Phase 7 interface gates

Build the interface on the Phase 6 viewport and scene stack. Use shared layout bounds for rendering and mouse targets, route item and purchase actions through the current transaction handlers, and keep terminal width accounting in the ANSI encoder. The GPU pass owns output-resolution typography, flat fills, panel rules and meter coverage. Check menu fit at all three supported terminal grids and test the GPU at common desktop sizes and an ultrawide viewport. Validate readability against both bright and dark scenery and inspect portrait and class preview apertures for occlusion. [UI design system](UI_DESIGN_SYSTEM.md)

## Phase 8 combat presentation gates

Reuse the current combat frame data, boss rig, and shared encounter camera. Draw short effects from simulation events and budget cosmetic particles in the GPU pass. Compare the entrance, the four attacks, the exposed heart, a deflection, and dissolution in native and terminal captures. Verify projected warning visibility, unchanged hit and reward behavior, and resident GPU resources after warm-up. [Combat presentation design](HD2D_RENDER_PIPELINE.md#phase-8-combat-presentation)

## Phase 9 terminal parity gates

Build on the Phase 4 mantle plates, Phase 6 environment art, Phase 7 menus and Phase 8 boss presentation. Sample mantle albedo, relief and light accents for the existing software sprite footprints. Preserve the authored pivots and route visible emitting pixels through the exploration and perspective lighting passes. Select logical or detailed world sampling at startup from the terminal capability hints, quality preset and explicit subcell selection. Keep the existing ANSI encoder, viewport contract, floor projection and shared simulation.

Check color separation in Braille, visible emissive details after lighting, the Greatwood transition and HUD across modes, and live resize and restoration at the five requested grids. Compare the same CPU rendering and ANSI workloads with the Phase 8 baseline. Verify independent terminal and GPU builds. [Terminal rendering pipeline](HD2D_RENDER_PIPELINE.md#phase-9-terminal-parity)

## Phase 10 world editor gates

Use the existing RON workspace crate, history and validation, and place the graphical executable behind an opt-in feature. Use the established Winit windowing and native GPU compositor for the viewport and interface. Build the preview from the draft as a save-free world. Keep visual meshes and collision authoring explicit in optional fields with legacy defaults. The GUI creates new validated documents at an explicit destination.

Test placement, invalid edit rollback, asset timeline and layer previews, projection picking, undo and redo, RON round trips, and runtime save protection. Verify the GUI feature independently from the default game and check the live editor's resize and export path. [World editor guide](WORLD_EDITOR.md)

## Later dependencies and gates

| Phase | Depends on | Gate |
|---|---|---|
| 2 HD-2D geometry | 1's scene, atlas, and depth contract | A playable Chapel with GPU ground and architectural meshes, depth-tested sprites, and equivalent collision, routes, and items. |
| 3 Camera | 2's renderer, the legacy inverse fixtures | One shared play/picking model. Derive projection across blend and near-plane domains, preserve yaw and steering, and test reduced motion, target picks, and victory persistence at supported sizes. |
| 4 Asset production | Validated dimensions, depth, and camera from 2–3 | Original external art and animation for five mantles, validated metadata and masks, provenance, fallback coverage, and action timing parity. |
| 5 Lighting and atmosphere | Geometry/materials from 2 and assets from 4 | Real per-material lighting, depth-aware atmospheric effects, readable contact/shadows, and measured low-preset costs. |
| 6 Environments | 4's content workflow and 5's lighting | Before/after game captures in every existing region, matched collision/nav/loot/gate fixtures, and readable foreground occlusion. |
| 7 UI | 1's separation of presentation and menu state, a stable viewport | Native typography and layout with keyboard/mouse and DPI QA, consistent transactions and accessible terminal equivalents at all mandated grids. |
| 8 Combat and boss visuals | 3's camera, 4's rigs, 5–6's atmosphere and arenas | Each Greatwood attack, telegraph, weak point, and victory shown clearly, with identical hit timing and one-time rewards. |
| 9 Terminal parity | 4–8's production art and UI | Clear terminal variants, all subcell modes and five requested grids/emulators where available, with terminal CPU and ANSI measurements compared against the baseline. |
| 10 Graphical editor | Native viewport, validated content schemas, and current CLI editor | Separate executable, schema/gateway round-trip and undo tests, preview mode, protected saves, and a GPU-free default game dependency tree. |
| 11 QA and release | 1–10 | Full automated and interactive matrix, actual captures and labeled measurements, original-asset credits, separate packages, and measured hardware presets. Proposed medium-preset target for Iris Xe is p95 at or below 16.67 ms at 1080p presentation on the agreed representative workloads. Confirm the internal resolution and budget with measured results. |

## Regression controls and review

| Risk | Control |
|---|---|
| View/picking drift or camera smoothing affects combat | Keep simulation-owned view inputs. Derive and test mapping around yaw seams, near-plane edges, viewport boundaries, and transitions. Compare resolved world intents across matched backends. |
| Depth and alpha halos hide sprites, weak points, or UI | Separate cutout and transparent passes with stable ordering. Keep premultiplication and edge sampling consistent. Test sprite feet, occluding walls, mask alignment, and active telegraphs. |
| Asset upload churn or driver/device issues | Track residency and generation IDs, queue stalls, capabilities, and surface/device recreation. Use the existing legacy route during migration and report fallback explicitly. |
| Save or encounter regressions | Reuse game state and world schemas. Compare save fixtures, 3-slot recovery, rewards, quest flags, and action/event ticks. Keep visual elevation separate from collision. |
| Terminal, UI, or content regressions | Keep existing measured paths and skill invariants. Test `120x40`, `160x50`, `200x60`, preview holes, Unicode, and cue registration. Retain original data and independently verified art credits. |
