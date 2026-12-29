# Asset production guide

Reuse the PNG/RON sprite sheet registry, atlas packer, gallery, and procedural fallback. Record every production asset's source and permissions in the credits and asset manifest. Validate dimensions, frame bounds, duration, pivots, clips, event markers, and alignment of emissive and normal maps.

Start from the [art direction](ART_DIRECTION.md). Export lossless PNG with a clean transparent edge and a stable pose anchor. Separate body, equipment, emissive, and normal layers when the renderer can use them. Verify scale at runtime with the actual camera, including a terminal preview. Use approved lower-resolution art where simple downsampling loses the silhouette or readable weak points.
