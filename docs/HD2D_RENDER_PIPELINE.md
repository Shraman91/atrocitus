# HD-2D render pipeline

Simulation uses two ground coordinates. Native world space maps simulation `(x,y)` to `(x, visual_elevation, y)`. The simulation collision, navigation, and aim rules remain in ground space. The existing arena projection retains its inverse on the tested gameplay domain.

The terminal samples W×2H logical pixels, with optional 2W×4H detail, and composes W×H Unicode cells. Native GPU rendering uses an independent color and depth target, a viewport transform into physical window pixels, and a UI surface with its own layout. An internal quality change keeps the same projection and aim.

Bind stable asset handles and nearest-filtered padded atlases for the primary cutout pass. Sort transparent effects in camera depth order with depth testing and without depth writes. Keep emission in the appropriate scene pass and draw interface glyphs after presentation grading. Phase 2 introduces height-bearing geometry and Phase 3 introduces the shared camera rig.
