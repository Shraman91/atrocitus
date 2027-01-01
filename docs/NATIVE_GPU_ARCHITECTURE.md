# Native GPU architecture

The runtime has one fixed-step simulation. Its read-only scene extraction describes visual camera state, terrain and geometry, stable image handles, sprite frames and pivots, lights, and effects. Terminal and legacy GPU keep their existing software rasterizer during migration. A supported native frame draws scene commands into GPU-owned color and depth targets and composites the shared interface.

The Phase 1 slice uses a native orthographic Desecrated Chapel. Start it with `cargo run --release --features gpu -- --renderer gpu --gpu-pipeline native`. The title, unsupported regions, stacked overlays, and software world diagnostics use the legacy path. A room or asset that exceeds texture capacity also takes the legacy path. Mode changes go to standard error. F10 identifies the active path and shows workload and timing counters. The GPU default is `legacy`.

## Commands, resources, and passes

1. [World scene descriptors](../src/engine/world_scene.rs) carry the orthographic logical camera, a borrowed ground asset with a generation, lights, and visible world quads. The [Chapel extractor](../src/scenes/forest/native.rs) reads existing game state. Player pose and draw order, enemy frame selection, projectiles, puddles, and particles share their selection or drawing functions with software presentation.
2. The [world atlas](../src/engine/gpu/world_atlas.rs) allocates one padded 1024×1024 albedo atlas and one aligned emissive atlas per native renderer. First visibility uploads an existing sprite frame into a stable slot. Bank sprites use immutable storage identity within the current bank. Character-grid frames use their sprite name and frame index. Replacing a bank requires new atlas residency. Ground uploads once per terrain generation. Atlas overflow or an oversized ground texture takes the documented fallback.
3. The [native world pass](../src/engine/gpu/native.rs) draws one ground plane and batched instanced sprites into linear RGBA16F with Depth32Float. Feet determine depth. Opaque and cutout pixels write depth, then sorted transparent and additive draws test it. Ready-to-draw bounds cull quads, and the camera bounds cull lights before the shader sees a fixed maximum of 24. The material binds a neutral normal texture and uses emissive masks for character-grid art.
4. The [presentation pipeline](../src/engine/gpu/pipeline.rs) composites the world target with half-resolution bloom where enabled, vignette, traversal effects, and the existing GPU glyph overlay. Native world colors receive display transfer at composition. The native cursor uses the same logical coordinates as the software cursor and input.

At the reference 160×100 logical view, Low renders the world at 320×200, Medium and High at 480×300, and Ultra at 640×400. Window scaling and letterboxing use the logical view and the current physical viewport. The camera's world extent and input mapping are independent of the selected internal resolution. The terminal and legacy GPU paths keep their shared software world presentation. The Chapel floor is still the existing baked ground art mapped onto a plane. Phase 2 covers authored 3D geometry.

Device resources, scene targets, and swapchain configuration have distinct lifetimes. Buffers grow to accommodate visible work and then reuse capacity. The presenter rebuilds the color and bloom targets when the internal dimensions or pipeline format change. Native depth depends only on internal dimensions. Timestamp queries are optional and read back asynchronously. Offscreen samples and limits are recorded in the [performance report](PERFORMANCE_REPORT.md).

The [approved Phase 1 gate](ASCENSION_PLAN.md#phase-1-acceptance-tests) describes fallback, upload, projection, and frame-equivalence checks.

## Phase 2 mesh submission

Scenes can now supply an immutable visual mesh beside their quad and light lists. [The native mesh renderer](../src/engine/gpu/native_mesh.rs) caches indexed geometry by terrain generation, culls projected piece bounds, and batches contiguous visible ranges with the same coverage mode. A world-space material shader samples the room's ground texture and a small atlas for architecture. It runs in the native color and depth pass before billboards. The F10 overlay shows visible parts, submitted triangles, and geometry upload bytes.

The [projection and footprint rules](HD2D_RENDER_PIPELINE.md#phase-2-chapel-geometry) keep physical rendering coordinates independent of simulation and asset persistence.

## Phase 3 native Keep

The Dread Keep uses the native path in exploration, through the Greatwood encounter, and on victory return. Its GPU mesh and sprite passes take the same [logical camera snapshot](HD2D_RENDER_PIPELINE.md#phase-3-shared-encounter-view) as terminal gameplay. Greatwood part frames use aligned albedo and emissive entries in the resident sprite atlas. Static mesh buffers include the Keep floor and ramparts. Ground warnings use the encounter's active geometry and extent. The legacy GPU option, stacked interfaces, and software debug overlays still use the compatibility presenter.

## Phase 4 player art residency

The native sprite atlas uses one 2048×2048 layout for color, emissive intensity and tangent-space normals. The authored mantle submits the existing world quad footprint with UVs into its 48×64 source frame. Texture upload occurs when a frame first enters the resident set. The stationary frame uses the same slot across draws and resizes. Other sprite types carry neutral normals and keep their existing emissive behavior. Mirroring the UVs also mirrors the authored tangent x component. The normal plate's alpha identifies the player texels that receive minimum fill for silhouette visibility.

The game keeps one validated mantle library for the life of the process. Installing new plates requires a restart so both the compiled preview images and GPU residency are rebuilt. This path supplies material data for the Phase 5 lighting work.

## Phase 5 forward world passes

An optional depth pass precedes the existing cutout, transparent and additive world draws. It projects visible upright sprite silhouettes and nearby raised meshes into an orthographic light view snapped to shadow texels. Caster bindings are separate from receiver bindings. The forward shader samples four neighboring shadow texels and retains existing foot pivots and the arena projection.

Point lights are culled and ranked against the view. Long-range local visibility uses cached 128-sample polar depth rows in a 128×12 R32Float texture. Rows key on room generation and light position and radius. Flicker and animated intensity reuse resident rows. The renderer tracks shadow draws, texture uploads, selected lights and atmospheric motes, and measures the shadow pass separately on timestamp-capable adapters.

Fog, shaft scattering, and liquid reflections are evaluated at the fragment's world position. Motes use depth-tested additive quads. Their placement is seeded from world cells and does not consume gameplay RNG. The final composite applies regional grading, accessibility-scaled damage feedback and existing corruption effects before drawing UI glyphs.

## Phase 6 regional submission

The Colosseum and the two wooded regions now submit native world frames. The lobby reuses its terminal HUD, interaction prompts, NPC poses, and point lights. Forest exploration uses one scene extractor with a regional ground mesh and atmosphere. Keep exploration and the Greatwood sequence still use the shared encounter view. Overlay scenes and software debug modes retain legacy presentation.

Each room caches its mesh and uses a unique ground generation for terrain and light visibility. The sprite atlas also stores the lit color clusters on sconces, bonfires, mooncaps and Keep braziers. Animated frames resolve once per atlas residency. Region names in the GPU status distinguish Colosseum, Chapel, Autumn, Gloomwood and Keep.
## Output-resolution interface

The final pass blends interface instances after world lighting, grading, fog, and post-processing. A single GPU atlas holds outline coverage for the two embedded faces and original status symbols. Panel rules and resource meters use analytic coverage in the same instance batch. Surface-format conversion keeps palette colors stable on linear and sRGB swapchains. The scene viewport maps window clicks to the shared logical menu bounds. [UI design system](UI_DESIGN_SYSTEM.md)

## Phase 10 editor viewport

The standalone graphical editor enables the engine's `editor-preview` feature through its own `gui` feature. Its read-only preview builds shared terrain, navigation and meshes from the draft. It uses the same world draw list, sprite atlas, camera projection and GPU passes as the game. The editor uses the existing native compositor and glyph coverage for its independent controls. A world rebuild publishes a new ground generation. Camera movement and asset inspection reuse existing resources.

The diagnostic pane reads native pass timestamps, draw counters, instance and mesh counts, and upload bytes. The texture estimate covers world atlas plates, terrain, current color and depth targets, and the directional shadow map.
