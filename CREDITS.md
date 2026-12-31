# Credits & Third-Party Notices

## Original Work

All characters, bosses, environments, procedural sprites, dark-fantasy lore, dialogue, WGSL shaders, and synthesized Rodio sound cues in **Atrocitus** are original works created for this repository.

The five Ascension mantle sprite sets use original silhouettes, palettes, equipment and poses authored in `tools/author_mantles.py`. The [asset manifest](assets/ASSET_MANIFEST.md) lists the bundled files and their provenance.

No copyrighted third-party sprites, fonts, audio recordings, or game lore assets are bundled. The optional `gpu` bitmap glyph atlas is procedurally synthesized inside `src/engine/gpu/glyph_atlas.rs`.

## Rust Dependencies

Default (terminal-only) build:
- `crossterm` (`0.29.0`) — MIT — cross-platform raw terminal, alternate screen, keyboard & mouse events
- `image` (`0.25.10`) — MIT / Apache-2.0 — PNG loading/saving for optional external sprite sheets
- `rand` (`0.10.3`) — MIT / Apache-2.0 — randomized combat, particles, and tests
- `rodio` (`0.22.2`) — MIT / Apache-2.0 — procedural audio playback sink
- `ron` (`0.8`) — MIT / Apache-2.0 — Rusty Object Notation config, save, mod, and level-editor serialization
- `serde` (`1.0.229`) — MIT / Apache-2.0 — serialization framework
- `unicode-width` (`0.2`) — MIT / Apache-2.0 — Unicode terminal cell-width measurement

Optional `--features gpu` build:
- `wgpu` (`30.0`) — MIT / Apache-2.0 — cross-platform GPU rendering API
- `winit` (`0.30.13`) — Apache-2.0 — native window lifecycle and input handling
- `pollster` (`1.0.3`) — MIT / Apache-2.0 — lightweight async executor for GPU adapter/device initialization
- `bytemuck` (`1.25.2`) — Zlib / Apache-2.0 / MIT — safe plain-old-data vertex/uniform casting

License notices for each dependency are maintained by their respective authors on crates.io.
