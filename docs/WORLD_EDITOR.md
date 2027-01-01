# Atrocitus World Editor

## Launch

Run from the repository root so the viewport and asset inspector can load the bundled art.

```powershell
cargo run --release -p atrocitus-editor --features gui --bin atrocitus-world-editor -- data/areas/forest.ron
```

The editor opens the four rooms in a `ForestAreaConfig` document. The graphical preview uses the game's native GPU renderer and requires a compatible adapter. The CLI can inspect, validate, edit and export the same RON without the graphical feature.

```powershell
cargo run --release -p atrocitus-editor -- validate data/areas/forest.ron
```

## Edit a region

1. Choose a region and frame it. Use the wheel to zoom, middle-drag to pan, or `Q` and `E` to orbit the perspective view. The viewport uses the game's ground picking math.
2. Use **Terrain** to paint 16-pixel tiles. Use **Collision** or **Geometry** to drag a rectangle. Painted tiles change ground appearance. Geometry creates a material-assigned prism in the native scene. Collision explicitly edits the shared obstacle and navigation grid.
3. Place props, enemy spawns, light sources, loot, checkpoints, gateways, the player spawn, and the Greatwood arena from the tool list. Use the brush arrows for variants and the forward or return gateway choice. The camera tool stores a draft framing preset.
4. Use **Select** and click an object. **Properties** opens the exact typed record for that object, including values such as gateway destinations, spawn coordinates, light intensity and tint, geometry height, and loot names. **Fog** opens the regional color and density record. `Ctrl+Enter` applies the edit and `Ctrl+Z` or `Ctrl+Y` moves through history.
5. Use **Validate**, then **Export** to create a new `.ron` file in an existing directory. The CLI `validate` command checks an exported document independently.

A drag is one undo step. Camera navigation is transient until you place a camera preset. Geometry and collision are separate tools, so an architectural preview cannot silently change movement. The collision overlay includes generated obstacles and authored rectangles. The light overlay outlines point-light radii.

## Play an exported region

Export the area as `my_mods/editor-draft/forest.ron` and put a `mod.ron` beside it.

```ron
(
    id: "editor-draft",
    name: "Editor draft",
    version: "0.1.0",
    content: (forest_area: Some("forest.ron")),
)
```

```powershell
cargo run --release -- --renderer terminal --mods-dir ./my_mods
cargo run --release --features gpu -- --renderer gpu --gpu-pipeline native --mods-dir ./my_mods
```

## Asset inspection

Use **Assets** to browse the validated class mantles. Select a direction and clip, then play, pause, step, or click a frame on the timeline. Choose albedo, emissive, or normal channels and inspect the base plate, a separate equipment layer, or their composite. Frame events appear above the image.

The pivot cross uses the manifest's source coordinates. Authored box metadata takes priority. The viewer shows a runtime hurtbox for bundled plates without authored hurtboxes. On strike and cast clips it can show the first contact shape or projectile emitted by an isolated sample of the shared combat update. The sample shows shape and placement. Clip timing remains the asset timeline.

## Diagnostics

Open **Diagnostics** or press `F10` in the world tab to see adapter and viewport dimensions, internal render size, world and shadow draws, resident mesh vertices, submitted indices and instances, light selection, atlas entries, texture estimates, and per-resource upload bytes. GPU pass times appear when the adapter supports timestamp queries. WGPU validation errors appear in the diagnostic panel and stderr.

## Data and export boundaries

New maps can include an optional `details` record with terrain tiles, collision rectangles, material prisms, fog, and camera presets. The record is omitted from exports of rooms that use the existing defaults. Use the region's existing fields for placement, spawns, checkpoints and gateways. The native renderer consumes prisms and fog overrides. The terminal edition shares the baked ground, collision, navigation and gameplay fields. The camera preset is authoring data.

The editor preview builds from the draft without opening a game session or save slot. Graphical exports create new documents and protect bundled templates, runtime save names, settings and the runtime data directory. The CLI retains its explicit template-overwrite option. The standalone CLI and default game keep their existing dependency boundaries.

The current graphical document type covers the forest and Dread Keep. The Colosseum has a separate RON schema.
