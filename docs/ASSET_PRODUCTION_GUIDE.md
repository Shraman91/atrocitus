# Asset production guide

Reuse the PNG/RON sprite sheet registry, atlas packer, gallery, and procedural fallback. Record every production asset's source and permissions in the credits and asset manifest. Validate dimensions, frame bounds, duration, pivots, clips, event markers, and alignment of emissive and normal maps.

Start from the [art direction](ART_DIRECTION.md). Export lossless PNG with a clean transparent edge and a stable pose anchor. Separate body, equipment, emissive, and normal layers when the renderer can use them. Verify scale at runtime with the actual camera, including a terminal preview. Use approved lower-resolution art where simple downsampling loses the silhouette or readable weak points.

## Bundled mantles

Each class has 48×64 pixel frames, a foot pivot at (24, 60), and four authored directions. Left-facing gameplay uses horizontal mirroring. The shared world footprint is 24×32 logical pixels. The class selection uses 18×24 previews that fit inside the cleared card interiors at 120×40.

Export the body and starting kit as separate PNG plates. Each has an albedo, grayscale emissive intensity, and linear RGB tangent-space normal plate. Use aligned binary alpha across the three plates. A missing equipment mask defaults to zero emission or a neutral normal. Place all frames in the same grid and declare the starting kit in `equipment_layers`. Layers composite in manifest order before atlas upload. They represent the class's starting equipment. Runtime item-driven visual swaps still need authored equipment variants and item-to-layer mapping.

Use the direction prefixes `south`, `north`, `east`, and `southeast`. Each includes idle, walk, run, dodge, strike, guard, parry, deflect, cast, hit, death, and interact clips. Frame durations control timed preview and presentation playback. Fixed-step combat supplies attack and dodge progress. Authored event markers describe individual poses. The event markers are available for inspection and future effects, while existing simulation timers continue to control hitboxes, deflections and recovery.

For asset production, install Pillow, then run from the repository root.

```sh
python tools/author_mantles.py
cargo run --release -- --validate-assets
```

The validator checks all five class IDs, dimensions, clip coverage, frame indices, durations, bounded pivots, mask alignment, and the combined atlas budget. The game loads art once per process. Restart after replacing asset files. Missing or rejected mantle directories select the existing procedural class visuals.

Open the gallery with **F4** from the Ashen Colosseum. Use **A/D** to select a class, **W/S** to change direction, **Tab** to cycle all clips, **Space** to pause, and **[ / ]** to step. **V** switches between albedo, emissive and normal displays. **P** shows the foot pivot. The stage uses the source plate when the terminal has room.

## Remaining artwork

The bundled set covers the five player mantles and their starting kits. To extend it, author item-specific layers in the same 48×64 frame grid and (24, 60) pivot. For interaction, the hand-off pose is gallery-ready and needs an explicit gameplay presentation trigger. Dedicated turn blends, separate guard-break and class-specific secondary attack poses need their own state mapping and silhouettes. Portraits, enemies and bosses keep their existing art for their later phases.

## Environment plates and materials

The Phase 6 scenery plates are authored in Rust at their existing logical frame dimensions. Tree variants key on prop coordinates. The Autumn canopy sways within its original bounds and the Gloomwood branches preserve the same foot anchor at every site. Lantern and fungus plates have distinct bright color clusters for native emission.

Add ground stains and debris through the baked room scenery. Keep route shoulders and boss warnings legible. Place native replacement meshes at the corresponding prop anchor, with the geometry footprint inside the existing occupied area. Review their software sprite counterparts at 120×40 before expanding their dimensions. [Scenery plates](../src/assets/environment.rs) · [Surface art](../src/game/world/scenery.rs)
## Interface art

NPC portrait art and inventory pictograms are authored in [portraits.rs](../src/assets/portraits.rs). Portraits use an approximately square source with a directional ramp. Inventory pictograms distinguish vials, blades, keys and materials by silhouette and carry rarity in their fill. Preview each aperture at the three supported terminal grids and at 720p GPU output. Font source files and licenses are listed in the [bundled asset manifest](../assets/ASSET_MANIFEST.md).
## Boss skins and combat particles

The canonical Greatwood grids and rig pivots also feed the terminal gallery and parity fixtures. Keep the raw rig and its composite in agreement when editing those grids. The cinematic skin adds deterministic texture by paint token and source pixel. Use it for both the terminal boss paint and native atlas rasterization so mirrored limbs have the same finish. [Greatwood grid and skin](../src/assets/boss_sprites.rs)

## Terminal mantle sampling

The loader caches a 24×32 world sprite and an 18×24 menu preview from each composited 48×64 mantle frame. The palette average uses covered texels. A small emission accent can take priority over nearby dark pixels, and the normal plate provides a subtle fixed-direction shading cue before scene lighting. Keep the emissive and normal plates aligned with the albedo and equipment layers. Verify the weakest lit accent and narrowest silhouette at both terminal sizes, including the flipped, offscreen-clipped and perspective poses.

In exploration and in the projected Keep, opaque actors contribute only their visible emissive pixels to software lighting. Large bloom remains controlled by the graphics preset. Both software footprints use the same authored clip timing as the native sprites.

## World editor asset inspection

Use the [editor Asset tab](WORLD_EDITOR.md#asset-inspection) to review the five validated class mantles. Step through the selected directional clip and inspect pivots, texture channels, and equipment plates independently. Verify authored hit and hurt bounds against the source frame and inspect frame events on the timeline. The viewer can display a shared runtime shape sample on clips where the manifest leaves a box unset.
