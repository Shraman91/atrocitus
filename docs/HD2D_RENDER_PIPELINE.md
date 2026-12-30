# HD-2D render pipeline

Simulation uses two ground coordinates. Native world space maps simulation `(x,y)` to `(x, visual_elevation, y)`. The simulation collision, navigation, and aim rules remain in ground space. The existing arena projection retains its inverse on the tested gameplay domain.

The terminal samples W×2H logical pixels, with optional 2W×4H detail, and composes W×H Unicode cells. Native GPU rendering uses an independent color and depth target, a viewport transform into physical window pixels, and a UI surface with its own layout. An internal quality change keeps the same projection and aim.

Bind stable asset handles and nearest-filtered padded atlases for the primary cutout pass. Sort transparent effects in camera depth order with depth testing and without depth writes. Keep emission in the appropriate scene pass and draw interface glyphs after presentation grading. Phase 2 introduces height-bearing geometry and Phase 3 introduces the shared camera rig.

The Phase 1 Chapel plane uses the baked terrain texture at its existing ground scale. The GPU maps quads from world units to the camera's logical orthographic extent. The same extent drives picking and UI placement at every scene quality scale. Sprite feet define occlusion depth while props retain their world anchors. [Phase 1 resource and pass details](NATIVE_GPU_ARCHITECTURE.md#commands-resources-and-passes)

## Phase 2 Chapel geometry

Native geometry uses `(simulation_x, visual_height, simulation_y)`. A fixed 52-degree orthographic view uses compensated logical screen coordinates `(x, z - height * cot(52°))` before camera translation. Ground points project to `(x,z)`, preserving the units of the simulation, mouse mapping, camera follow, and world save positions. GPU depth uses `z + height * tan(52°)`. Each physical vertex contributes its own depth. Internal scene resolution and viewport scaling leave the ground transform invariant.

[The Chapel mesh builder](../src/scenes/forest/chapel_mesh.rs) preserves the existing world anchors and keeps perimeter stones on the impassable rim. It builds textured 64×64 ground chunks and sculpted prop meshes once per room generation. The baked ground source retains trail color, flagstones, moss, and contact shading. Masonry, oak, bronze, shale, and moss use a resident material atlas. Steps are part of the altar model. The walkable floor stays at height zero.

Characters and upright props keep their existing art, projected size, and feet. The native quad vertex shader reconstructs a vertical world-space billboard at the supplied ground pivot. Shadows and ground FX use the ground plane. The mesh depth buffer occludes both cutout and blended sprite pixels. Foreground structures overlapping the player's projected silhouette use a stable coverage pattern that leaves gaps for the player to show through. HUD glyphs still render at the final viewport scale.

The Chapel uses one fixed exploration yaw. Phase 3 covers the shared multi-mode rig and camera transitions. The terminal and the legacy GPU mode continue to use their software scenery. Later regions and asset production cover additional structures, including bridges and cliff faces.
