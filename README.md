# Atrocitus

> A dark-fantasy, souls-like action RPG built in Rust with a custom dual-layer TrueColor terminal rendering engine.

---

## Overview

**Atrocitus** delivers a rich, atmospheric dark-fantasy experience rendered entirely in the terminal using ANSI 24-bit TrueColor. It features a unique **dual-layer rendering architecture**:
1. **Half-Block Pixel Layer (`▀`)**: Operates at double vertical resolution ($W \times 2H$) for rich 2.5D graphics, dynamic lighting, contact shadow ellipses, layered sprites, and atmospheric post-processing.
2. **Real Monospace Character UI Layer (`UiCanvas`)**: Draws crisp, native 1-cell monospace terminal characters over the pixel canvas with box-drawing borders (`─ │ ┌ ┐ └ ┘`), `unicode-width` word-wrapping, padding, and 2-cell screen anchoring.

## The Dread Keep

Follow the fog walls through the Chapel, Autumnal Woods and Gloomwood Deep. Rest at the keep's antechamber bonfire before approaching the central dais. The Blighted Greatwood wakes when you approach, and the camera lowers into perspective. WASD, mouse aim, class attacks, blocking and rolling keep their exploration bindings.

Side paths loop through the Bellcrypt Garden, Amber Overlook, Moonroot Pools and Cistern Court. Fog passages sit off the main trails and become visible when approached. Press **M** to see surveyed terrain, landmarks and discovered passages. During the Greatwood fight, Unicode quadrant blocks give the perspective view two horizontal samples per terminal cell, with supersampling for sprite edges and distant stonework.

Break the two flank sacs and the crown sac to expose the heart. Aim at the glowing growths for ranged attacks. Watch the marked ground for erupting roots, falling pods and the sweep. The exposed Greatwood can mark a second root strike after the first lands. Victory turns the Greatwood to ash and opens the throne gate to the hub.

Attacks have a committed direction and a recovery period. A late click after a landed melee strike can queue a combo follow-up. The Assassin has the shortest reach and quickest recovery, the Knight reaches farther with each combo strike, and the Hunter trades blade reach for the longest ranged attack. The Mage's nova rewards close positioning, while the Alchemist's lobbed vial replaces the previous acid pool on landing.

Resting, defeating the Greatwood, and leaving the forest through the pause menu save progress. Continue restores a forest checkpoint at the room's bonfire. Defeated bosses, explored forest maps, backpack contents, forge upgrades, collected loot and bloodstains persist. Starting a new journey replaces the active save after confirmation.

Use **B** to open the backpack and **Enter** to use the selected consumable. Witch purchases go directly into the backpack. Forge work consumes the displayed materials and souls. Attacking wears gear down, and repairs restore its reinforcement bonuses. **F1** toggles the forest controls and class hints.

Open **Attributes** from the pause menu to spend souls on Vitality, Endurance, Might, Arcane, and Resolve. Each attribute has five ranks. The first rank costs 120 souls, and each later rank costs 80 more. At the forge, use the **Craft** tab to turn materials into consumables.

Use **Left / Right** on the title menu to choose a save slot before selecting **New Game** or **Continue**. An existing local journey remains in slot 1. New saves and shared settings use the Atrocitus application data directory under `%APPDATA%` on Windows, `~/Library/Application Support` on macOS, or `$XDG_DATA_HOME` (normally `~/.local/share`) on Linux.

Open **Settings** from the title or pause menu. Use **Tab** to move between Audio, Display, and Controls, then select **Save settings** to apply your changes. **Escape** cancels edits and remains available for menu navigation. Display settings include reduced motion, shake and flash strength, high contrast, status symbols, and wider HUD meters.

### Tuning the encounter

- `data/areas/forest.ron` defines the room sequence, trails, landmarks, stage center, stone dais, gates, torches, props and loot.
- `data/combat.ron` defines class and enemy combat values. The `greatwood` section sets sac health, core health, attack speed, impact damage and the soul reward.
- `src/assets/boss_sprites.rs` contains the shared rig, palette, pivots and effect frames. The fight camera projects the existing floor and depth-sorts the sprite billboards.
- `src/engine/audio.rs` synthesizes combat, bonfire, loot and Greatwood sound effects and plays them through the default audio output. Set `ATROCITUS_MUTE=1` to launch silently.

## Key Systems
- **Fluid WASD Movement & Mouse Aiming**: WASD provides smooth acceleration ($\sim 0.12\text{s}$) and deceleration ($\sim 0.08\text{s}$) with separate X/Y wall collision sliding. The mouse continuously aims player facing with 8-direction hysteresis buffer.
- **Eased Dodge Roll**: Space triggers an ease-out roll along the held WASD direction (or facing direction when idle) covering $\sim 65\text{px}$ over $0.45\text{s}$, with invulnerability glow, motion blur ghost trails, $0.8\text{s}$ cooldown, and input buffering during the final $100\text{ms}$.
- **The Ashen Colosseum Hub & 4 Interactive NPCs**:
  - **The Veiled Firekeeper**: Choose your class / mantle (Knight, Mage, Assassin, Hunter, Alchemist) with warm amber aura.
  - **Blacksmith Valen**: Forging & upgrade station with hammer animation and glowing forge coals.
  - **Unknown Adventurer**: Cryptic world lore and warnings with teal moonlight.
  - **Shady Witch Morgana**: Arcane shop selling spells and dark elixirs with violet cauldron light.
- **Overlays & Progression**:
  - **Map (`M`)**: Real-time fog-of-war tracking, entity markers, and directional player arrow.
  - **Backpack (`B`)**: 5×4 inventory grid, equipped gear sidebar, item rarities, tooltips, and `F5` debug loot.
  - **Spellbook (`K`)**: Arcane codex with class incantations.
  - **Sprite Gallery (`F4`)**: Fullscreen 1x and 3x scale viewer with direction and animation toggles.
  - **Layout Debug Overlay (`F2`)**: Visualizes all UI layout bounding boxes with colored bracket corners.

---

## Screenshots

### The Ashen Colosseum (Hub)
![The Ashen Colosseum hub with bonfire lighting, NPCs, rim highlights, and soft shadows](docs/screenshots/colosseum.png)

### The Desecrated Chapel & Aligned Fog Gate
![The Desecrated Chapel showing the fog wall aligned inside its gothic gate and the Autumnal Woods silhouette beyond the border](docs/screenshots/chapel.png)

### The Gloomwood Deep
![The Gloomwood Deep featuring bioluminescent mushrooms, emissive bloom, and the fog gate to The Dread Keep](docs/screenshots/gloomwood.png)

### The Dread Keep — Blighted Greatwood (3D Perspective Boss Fight)
![Blighted Greatwood boss fight in The Dread Keep 3D perspective arena with glowing weak-point sacs and raised ramparts](docs/screenshots/greatwood_boss.png)

### Mantle / Class Selection
![Class selection screen showcasing all five mantles in responsive terminal cards](docs/screenshots/class_select.png)

---

## Controls

| Input | Action |
|---|---|
| **W, A, S, D** | Smooth Character Movement (with X/Y wall collision sliding) |
| **Mouse Cursor** | Aim Character Facing (Continuous 8-directional hysteresis) |
| **LMB** | Primary Attack / UI Selection |
| **RMB** | Class Secondary Ability (Block, Nova, Shadowstep, Flintlock, Eye) |
| **Space** | Eased Dodge Roll in WASD Direction (i-frame glow + ghost trails) |
| **E** / **Left-Click** | Interact with NPCs, Bonfire, Gate / Consume Corpse (Mage) |
| **M** | Toggle Colosseum Map (Fog-of-war & entity radar) |
| **B** | Toggle Backpack / Inventory (5×4 grid & gear inspection) |
| **K** | Toggle Spellbook (Mage incantations & catalysts) |
| **F1** or **H** | Toggle Controls Hint HUD |
| **F2** | Toggle UI Layout Debug Bounding Boxes |
| **F3** | Toggle FPS / Debug Overlay (Coordinates, Camera, Colliders) |
| **F4** | Open Fullscreen Sprite Gallery (1x & 3x scale viewer) |
| **F5** | Debug: Populate Backpack with 8 Test Items |
| **F6** | Debug: Toggle Hitbox / Hurtbox Overlay |
| **F7** | Debug: Spawn Enemy at Cursor |
| **F9** | Debug: Reset Class / Mantle |
| **Esc** | Pause Menu / Back / Close Overlays |

---

## Terminal Requirements

- **Color Support**: 24-bit TrueColor terminal (`COLORTERM=truecolor` or modern emulator).
  - Recommended terminals: **Windows Terminal**, **WezTerm**, **Alacritty**, **Ghostty**, **iTerm2**, or **VSCode Terminal**.
- **Minimum Resolution**: **120 columns × 40 rows** (corresponds to a **120×80** logical pixel canvas).
  - *If your window is smaller, a live warning screen prompts you to enlarge the window, resuming automatically once resized.*
  - *Fully tested and optimized for 120×40, 160×50, and 200×60.*

---

## Building & Running

### Prerequisites
- Rust stable (2024 edition or newer)
- Cargo
- On Linux, ALSA development headers and `pkg-config` for the audio backend

### Run in Release Mode (Recommended for optimal 60 FPS performance)
```bash
cargo run --release
```

### Run Tests & Verification
```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

---

## Architecture

```
src/
├── main.rs                 # 60Hz loop, Kitty protocol + repeat fallback, dual-layer rendering
├── ui/
│   ├── mod.rs              # UI subsystem exports
│   ├── layout.rs           # Rect, Margin, Padding, word_wrap, text_width, truncation
│   └── canvas.rs           # UiCanvas, UiCell, border styles, debug rect overlays
├── engine/
│   ├── color.rs            # 8-bit RGBA color math, blending, lerp, and ANSI writing
│   ├── framebuffer.rs      # 2D logical pixel grid, half-block primitives, draw_ellipse
│   ├── renderer.rs         # DiffRenderer composing pixel Framebuffer and UiCanvas text
│   ├── input.rs            # Mouse tracking, held key timing, and VirtualKey mappings
│   ├── timing.rs           # 60 Hz fixed-timestep clock & FPS monitor
│   ├── lighting.rs         # 2.5D radial point lights, soft shadows & elevated light floor
│   ├── postprocess.rs      # Drifting ground fog simulation, film grain, and vignette
│   └── text.rs             # 3x5 and 5x7 bitmap pixel font rasterizers
├── assets/
│   ├── palette.rs          # Ashen dark-fantasy Souls-like color palette
│   ├── font_data.rs        # Bitmap glyph lookup tables
│   └── sprites.rs          # Layered character gear, dark outlines, rim lighting & animations
├── game/
│   ├── camera.rs           # Smooth 2.5D follow camera with boundary clamping
│   ├── classes.rs          # Class attributes, gear loadouts & RON save persistence
│   ├── equipment.rs        # Layered equipment compositing for character sprites
│   ├── inventory.rs        # 5x4 grid inventory system, rarities, tooltips & F5 debug items
│   ├── map.rs              # MapGrid fog-of-war discovery system
│   ├── npc.rs              # 4 Colosseum NPCs (Firekeeper, Blacksmith, Adventurer, Witch)
│   ├── particles.rs        # Zero-allocation particle pool (embers, ash, dust)
│   ├── player.rs           # Velocity movement, wall sliding, mouse aim, eased dodge roll
│   └── world.rs            # Colosseum arena ground, parallax sky, colliders & props
└── scenes/
    ├── mod.rs              # Scene trait & cross-fade state machine + resolution tests
    ├── title.rs            # Centered 41-char block logo, native UI menus & settings modal
    ├── loading.rs          # Asset preload, real-char progress bar & rotating lore tips
    ├── lobby.rs            # The Ashen Colosseum hub with all 4 NPCs & ambient effects
    ├── class_select.rs     # Responsive 5-column class cards & mantle selection
    ├── dialogue.rs         # Firekeeper dialogue with word-wrapping and choice prompt
    ├── blacksmith.rs       # Blacksmith forge & upgrade station
    ├── adventurer_dialogue.rs # Unknown Adventurer cryptic lore dialogue
    ├── witch_shop.rs       # Shady Witch arcane shop & dark elixirs
    ├── map.rs              # Fullscreen arena map with fog-of-war & entity markers
    ├── backpack.rs         # 5x4 grid inventory overlay with paper-doll equipment
    ├── spellbook.rs        # Mage spellbook codex (mapped to 'K')
    └── gallery.rs          # Fullscreen 1x and 3x sprite gallery viewer ('F4')
```
