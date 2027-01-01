# HD-2D render pipeline

Simulation uses two ground coordinates. Native world space maps simulation `(x,y)` to `(x, visual_elevation, y)`. The simulation collision, navigation, and aim rules remain in ground space. The existing arena projection retains its inverse on the tested gameplay domain.

The terminal samples W×2H logical pixels, with optional 2W×4H detail, and composes W×H Unicode cells. Native GPU rendering uses an independent color and depth target, a viewport transform into physical window pixels, and a UI surface with its own layout. An internal quality change keeps the same projection and aim.

Bind stable asset handles and nearest-filtered padded atlases for the primary cutout pass. Sort transparent effects in camera depth order with depth testing and without depth writes. Keep emission in the appropriate scene pass and draw interface glyphs after presentation grading. Phase 2 introduces height-bearing geometry and Phase 3 introduces the shared camera rig.

The Phase 1 Chapel plane uses the baked terrain texture at its existing ground scale. The GPU maps quads from world units to the camera's logical orthographic extent. The same extent drives picking and UI placement at every scene quality scale. Sprite feet define occlusion depth while props retain their world anchors. [Phase 1 resource and pass details](NATIVE_GPU_ARCHITECTURE.md#commands-resources-and-passes)

## Phase 2 Chapel geometry

Native geometry uses `(simulation_x, visual_height, simulation_y)`. A fixed 52-degree orthographic view uses compensated logical screen coordinates `(x, z - height * cot(52°))` before camera translation. Ground points project to `(x,z)`, preserving the units of the simulation, mouse mapping, camera follow, and world save positions. GPU depth uses `z + height * tan(52°)`. Each physical vertex contributes its own depth. Internal scene resolution and viewport scaling leave the ground transform invariant.

[The Chapel mesh builder](../src/scenes/forest/chapel_mesh.rs) preserves the existing world anchors and keeps perimeter stones on the impassable rim. It builds textured 64×64 ground chunks and sculpted prop meshes once per room generation. The baked ground source retains trail color, flagstones, moss, and contact shading. Masonry, oak, bronze, shale, and moss use a resident material atlas. Steps are part of the altar model. The walkable floor stays at height zero.

Characters and upright props keep their existing art, projected size, and feet. The native quad vertex shader reconstructs a vertical world-space billboard at the supplied ground pivot. Shadows and ground FX use the ground plane. The mesh depth buffer occludes both cutout and blended sprite pixels. Foreground structures overlapping the player's projected silhouette use a stable coverage pattern that leaves gaps for the player to show through. HUD glyphs still render at the final viewport scale.

The Chapel uses one fixed exploration yaw. The terminal and legacy GPU mode continue to use their software scenery. Later regions and asset production cover additional structures, including bridges and cliff faces.

## Phase 3 shared encounter view

[The encounter rig](../src/game/camera/encounter.rs) owns exploration, introduction, projection transition, active combat, victory hold, and return. It samples the existing damped and clamped exploration reference while the active arena camera follows the player and looks ahead. The entrance frames the player and boss before handing off to the orbit controls. Reduced motion uses an immediate camera change at engagement and victory and suppresses shake. Tab locks the camera to the boss and targets the nearest intact growth when the pointer is idle.

For world coordinates rotated into camera space `(rx, ry)`, the Keep projects floors with the homogeneous divisor `w = 1 - tilt * ry / 100`. Logical scale is `zoom / w` for visible floor points. The software view caps the near scale and inverts that capped branch explicitly. The GPU uses the shared pivot, yaw, zoom, and tilt to project physical vertices, then clips the near region. The clip-space depth numerator is `0.66 * (w - 0.15 * tilt) - (1 - tilt) * ry / 4096`. The resulting depth decreases toward the camera across the tilt. The framing lens adjusts zoom and vertical position when the boss is in front of the player. The terminal retains its own software wall raycaster, billboards, and lighting.

[The native Keep extraction](../src/scenes/forest/arena_native.rs) keeps floor and wall geometry resident across the entrance, fight, and return. Billboard pivots project through the same view as ground picking. GPU materials show the inward rampart faces, keeping the view clear near an arena boundary. Stage combat events, item state, and encounter persistence use the existing simulation.

## Phase 4 sprite sampling

The player selects a directional pose from shared simulation state and anchors it at the existing ground position. In the Keep, both renderers apply the encounter yaw before picking the direction. Terminal and legacy GPU use the compiled 24×32 plate. The native world pass samples the full 48×64 source in the same logical footprint. Depth still follows the foot anchor, including during the perspective transition and dodges.

The authored atlas maps use the same texel layout for albedo, emission and normals. The shader samples the three together at each cutout texel. Class selection and the gallery retain their transparent UiCanvas interiors and draw the appropriate preview size below them.

## Phase 5 lighting and atmosphere

The native Chapel and Keep use a cool directional key and the existing point lights. Geometry supplies its surface roughness, metallic response, emission and pixel coverage. Mantles sample their authored normals and emissions. Cloth and moss stay matte, while bronze, glass, water and arcane details give different material responses. Raised meshes and alpha-tested upright sprites share a directional shadow map. Existing ground-contact ellipses still anchor figures at their feet.

Nearby strong lights sample a cached angular visibility profile built from a horizontal section through the room geometry. This leaves arches open above their pillars and attenuates floor-level light through walls. The shader softens the result at blocker edges and at elevation. Short-range fill lights use direct falloff.

Depth and height control the haze applied to the native world surfaces. Chapel shafts use cool directional scattering and drifting dust. The Keep uses violet haze and warm aerial motes. Emissive weak points and combat warning shapes retain stronger contrast. The reflective wet flagstones and existing hazard puddles use animated surface normals, local light highlights and a stylized sky reflection.

Low renders with a smaller internal image, a smaller light budget, base fog, and contact shadows. Medium enables the shadow map and light-blocking profiles with reduced budgets. High and Ultra increase the light and mote budgets and shadow resolution. Layout, movement, collision, saved data and target picking all use their existing coordinate spaces.

## Phase 6 shared regional scenery

The Colosseum and all forest regions use the original map bounds, route data, prop anchors, and collision. Their visual ground detail is baked once during room construction. The terminal presents the baked ground and original-resolution prop plates. Native GPU rendering uses the same ground image, anchored sprite plates and specialized regional meshes.

The Colosseum seating follows the existing perimeter and frames the gate. The Chapel keeps the floor under its window remnants and rubble. Autumn uses depth-tested timber and animated crowns. Gloomwood shades the same painted pools with the Phase 5 reflective material. Keep trim and crenellations sit on the existing wall lines, while the arena's projected floor, attack warnings and camera transforms retain their existing coordinates.

Foliage can fade in front of the player or an enemy within combat distance. The angle and shape of paths and openings remain authored by the world data. Prop variation and sway use world anchors and presentation time.
## Interface composition

World passes keep their rendering resolution. The UI maps the logical scene layout into the surface viewport at presentation, then draws text and analytic meter and border shapes after world effects. Portrait and equipment layers use punched apertures in the UI. The terminal consumes the same controls and content through its character grid. [UI design system](UI_DESIGN_SYSTEM.md)
## Phase 8 combat presentation

Emissions come from the existing swing, hit, deflection, guard, spell, and boss cue paths. The fixed-timestep particle state owns positions and lifetimes. Weapon arcs and shockwaves share shape parameters across renderers. The terminal draws small projected strokes. The GPU submits soft motes and thin depth-tested sectors using the native transparent instance batch. Quality culls decorative motes outside the rendering budget and preserves warning geometry.

Greatwood’s original part grids carry a second skin with engraved bark and brighter roots and growths. Both presentations use the same part frames, pivots, wound anchors, and defeat progress. The native shader erodes the rig from the crown using the software dissolve threshold. The shared boss presentation cue tracks entrance, heart exposure and defeat. Camera staging remains in the existing encounter rig. [Combat effects](../src/game/particles/combat.rs) · [Boss presentation cues](../src/game/boss/presentation.rs)

## Phase 9 terminal parity

Half-block mode lights the logical framebuffer. Quadrant and Braille modes construct the 2× world detail buffer using edge-directed scaling in exploration and direct rasterization in the Keep. The arena crossfade works at both sample densities. Picking and orbit use the shared logical viewport at either setting. High and Ultra retain the software shadow and bloom budgets. Gloomwood uses the cached fog pass in the detailed modes, with a stationary pattern when reduced motion is enabled.

Braille uses one foreground and one background per cell. The encoder can split near-equal luminance samples on a color boundary and keeps the Unicode Braille dot mapping. Quadrants continue to use the existing two-color partition. Lighting runs at the selected software density. The encoder still uses dirty row spans, color quantization and synchronized output where selected.
