# Atrocitus External Asset Pipeline

Atrocitus ships five PNG + RON mantle sets under `characters/`. If a set is missing or invalid, the game uses the built-in procedural visuals for that class. Run `atrocitus --validate-assets` from the installation directory to validate the bundled sets. See [asset provenance](ASSET_MANIFEST.md).

## Directory Layout

- `characters/` — Player mantle sheets (`48×64` px per frame) with aligned body, equipment, emissive and normal plates
- `enemies/` — Enemy sprite sheets (`Sludge 26×20`, `Skeleton 16×25`, `Fly 12×9`, `Worm 12×8`)
- `bosses/` — Multi-part boss sheets & props
- `weapons/`, `armor/` — Layered equipment overrides (`head`, `torso`, `cape`, `main_hand`, `off_hand`, `accessory`)
- `environments/` — Props, trees, arches, tiles, and ruins
- `particles/`, `icons/`, `fonts/`, `audio/`, `atlases/` — VFX, UI icons, fonts, audio clips, and packed atlases

## Aseprite / LibreSprite Export Rules

1. Export RGBA PNG sprite sheets arranged in a uniform grid (`columns × rows`) with **100% transparent backgrounds** (`alpha = 0`).
2. Keep interior outlines crisp (`#0A080F` / `Palette::OUTLINE_DARK`) and avoid muddy dark-on-dark cloth ramps so figures remain readable after ACES lighting.
3. Optional companion maps must match the sheet's exact `(width, height)`:
   - Emissive mask: `<name>_e.png` (eyes, glowing mushrooms, runes, weak-point sacs)
   - Normal map: `<name>_n.png` (linear RGB for GPU sprite shading)
4. Write a matching RON manifest (see `src/assets/manifest.rs`):

```ron
(
    version: 1,
    id: "example_blade",
    image: "weapons/example_blade.png",
    frame_width: 18,
    frame_height: 30,
    columns: 4,
    pivot: (9.0, 28.0),
    emissive_mask: None,
    normal_map: None,
    clips: [
        (
            name: "swing",
            frames: [0, 1, 2, 3],
            frame_duration: 0.08,
            looping: false,
            events: [
                (frame: 1, name: "active_start"),
            ],
            hitbox: None,
            hurtbox: None,
        ),
    ],
)
```

## Validation & Packing

- Paths must stay relative to `assets/` (absolute paths and `..` traversal are rejected).
- Corrupt or mismatched overrides return a structured `AssetError` and never panic; callers fall back to procedural sprites.
- `src/assets/atlas.rs` provides deterministic shelf packing (`SpriteAtlas::pack`) with configurable transparent padding.
