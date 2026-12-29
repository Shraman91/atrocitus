# Native GPU architecture

The runtime has one fixed-step simulation. Its read-only scene extraction describes visual camera state, terrain and geometry, stable image handles, sprite frames and pivots, lights, and effects. Terminal and legacy GPU keep their existing software rasterizer during migration. A supported native frame draws scene commands into GPU-owned color and depth targets and composites the shared interface.

The Phase 1 slice uses a native orthographic Chapel with resident ground and sprite textures. It maintains current world-unit framing and picking. App-wide GPU mode selects an explicit `legacy` or `native` pipeline and reports the active path when a scene needs legacy support.

Treat device resources, scene-image targets, and swapchain configuration as distinct lifetimes. Scene buffers grow when needed and are reused. Assets should be keyed by stable identities or generation, and room texture rebuilds should have a measurable cause. Use forward opaque/cutout, depth-tested transparency, post-processing, and UI passes until evidence favors a more complex layout.

The [approved Phase 1 gate](ASCENSION_PLAN.md#phase-1-acceptance-tests) describes fallback, upload, projection, and frame-equivalence checks.
