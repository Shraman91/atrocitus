# Atrocitus Implementation Progress & Checklist

Tracking document for all phases of development. Updated after every phase to preserve context and state.

---

## Overall Status
- **Current phase.** Next-Gen Hybrid Engine **Phases 1–12 complete** (verification, release automation, and documentation finalized).
- [Complete Technical Guide](docs/COMPLETE_TECHNICAL_GUIDE.md) · [Release Notes](docs/RELEASE_NOTES.md) · [Antigravity handoff](HANDOFF_ANTIGRAVITY.md).
- **Playable build.** Area 1 (`Chapel` → `AutumnWoods` → `DeepForest` → `CastleKeep` / Blighted Greatwood) runnable in both native ANSI TrueColor terminal mode (default, zero GPU deps) and optional native windowed GPU mode (`--features gpu`).
- **Phase 12 milestones.** Measured before/after baselines via `src/baseline_bench.rs`; optimized `lighting.rs` (4096-entry ACES LUT + horizontal light chord accumulation) and `arena.rs` (row-hoisted floor footprint, single-tap near fast path, integer RGB lerp, squared-distance telegraph culling, hoisted `billboard` inverse scale) cutting `Boss (Keep 3D)` headless render p50 by **2.46×** (`120×40`: `16.600 → 6.737 ms`), **2.52×** (`160×50`: `28.233 → 11.221 ms`), and **1.99×** (`200×60`: `35.043 → 17.621 ms`). Added deterministic fixed-step replay, 3-slot migration/recovery, viewport invariants, and render snapshot determinism tests in `tests/headless_{sim,render}.rs`; added cross-platform `.github/workflows/release.yml` (separate terminal + GPU archives), `CREDITS.md`, `docs/RELEASE_NOTES.md`, updated `docs/PERFORMANCE_BASELINE.md` Section 7, updated `README.md`, and authored `docs/COMPLETE_TECHNICAL_GUIDE.md`.
- **Phase 11 milestones.** Added bounded 120-sample ASCII-safe `FrameProfiler` overlay (`src/engine/profiler.rs`, toggled via `F10` or enabled at launch by `--debug-render`) with honest backend-specific counters (terminal ANSI bytes/cells vs GPU viewport), read-only `DebugOverlayFlags` presets (`src/game/debug_overlay.rs`, cycled on `F8` while keeping `F6` hitboxes) covering colliders, hurtboxes, `NavGrid` walkability, enemy AI states/`last_seen_pos`, entity IDs, and light bounds across `LobbyScene`, `ForestScene`, and `arena.rs`, expanded `F4` `GalleryScene` (`[`/`]` or `,`/`.` frame stepping, `P` pivot crosshair, `H` hitbox/hurtbox box, `V` `Albedo`/`Emissive`/`Normal` mode with honest `[META]`/`[PROC]`/`[THRESH]`/`[NO META]` badges and `ui.clear_rect` punch-through), versioned data-only mod loader (`src/game/mods.rs` + `--mods-dir`, checking `format_version`, duplicate IDs, dependencies, RON/domain validation, and canonical path containment against symlink escapes), and standalone zero-GUI-dep level editor crate `crates/atrocitus-editor` (`default-members = ["."]` workspace member) with undo/redo, schema/gateway validation, explicit export destinations, and bundled `data/` write protection. Verification: 113 workspace tests and 115 GPU tests passing, strict Clippy and release builds passing in both configurations.
- **Phase 10 milestones.** The pause menu offers five soul-funded attributes with five ranks each. The forge supports crafting, reinforcement, and repair, and the HUD warns when durability is low. The title screen selects among three save slots and preserves existing local saves in slot 1. Settings persist audio volumes and mute, display accessibility options, and remappable gameplay keys across both renderers.
- **Phase 9 milestones.** Press `V` at a forest bonfire to gain or purge Blight, uncover hidden lore, and make choices that determine the Greatwood ending. At Vespered or higher, the Vesper Compact opens a shortcut from Moonroot Pools to the Chapel. The world graph records five playable regions and three expansion blueprints. Corruption, discoveries, flags, and quest stages persist in the existing v1 save schema.
- **Phase 8 milestones.** Added `data/bosses.ron` + `src/game/boss.rs` (`BossCatalog` with embedded fallback, reusable `BossController` with multi-phase transitions, posture-break stagger, idempotent `claim_reward()`, **Blighted Greatwood** metadata, and **The Hollow Executioner** headless vertical slice), upgraded `enemy.rs` with `world_line_of_sight`, axis-sliding obstacle navigation, `last_seen_pos` investigation, and mid-windup `aim_lock`, and wired `Tab` exploration lock-on with a golden target reticle in `forest.rs`.
- **Phase 7 milestones.** Added declarative `data/attacks.ron` + `src/game/frame_data.rs` (`AttackFrameTable` with `include_str!` fallback + deterministic `AttackStateMachine`), stamina (`0..=100`, Mage casting free), posture (`0..=100`), `0.18s` timed deflection window (`DEFLECT!`), guard-break stagger (`GUARD BROKEN!`), guard counter bonus (`COUNTER!`), timed `0.16s` input buffers in `player.rs`, enemy posture meters & stagger in `enemy.rs`, posture damage propagation & `select_lock_on_target` in `combat_system.rs`, and compact Stamina/Posture meters + status badges in `combat_hud.rs`.
- **Phase 6 milestones.** Added validated external PNG+RON asset pipeline (`src/assets/manifest.rs`: `SpriteSheetMeta`, `AssetRegistry` with procedural fallbacks, path-traversal protection, emissive/normal map alignment checks, and timestamp-polling `AssetHotReloader`), deterministic shelf-packing `SpriteAtlas` (`src/assets/atlas.rs`), `assets/` directory guide (`assets/README.md`), melee weapon smear afterimages + running cloth/scarf ribbons (`src/game/player/render.rs`), foreground tall-prop occlusion fades (`occludes_standing_entity` / `draw_soft_edge_alpha` in `sprites.rs`, `forest.rs`, and `lobby.rs`), and `*.bak` in `.gitignore`.
- **Phase 5 milestones.** Added optional `gpu` feature (`wgpu 30.0.2`, `winit 0.30.13`, `pollster 1.0.3`, `bytemuck 1.25.2`), `shaders/atrocitus.wgsl` (half-res separable bloom, nearest-neighbor pixel-art composite, vignette/CRT/corruption/damage uniform hooks, instanced `UiCanvas` glyph overlay), `src/engine/gpu/{device,pipeline,glyph_atlas,viewport,input_winit,window,mod}.rs`, procedural `128×256` monospace bitmap atlas covering ASCII + 78 scanned non-ASCII UI glyphs, `--fullscreen`/`--no-vsync`/`--integer-scale`/`--crt` flags, `InputState` platform-agnostic injection helpers, and CI `--features gpu` coverage. Per-sprite PNG+RON atlas instancing is scheduled for Phase 6.
- **Phase 4 milestones.** Added `SubcellMode` (`Auto`, `HalfBlock`, `Quadrant`, `Braille`), `RendererOptions` (`--subcell`, `--color-step`, `--no-sync`), zero-`core::fmt` reusable `ansi_buf` + dirty-row spans + invisible fg/bg channel skipping in `DiffRenderer`, `TerminalCapabilities` + `Event::FocusLost` key clearing, `PostProcessScratch` (vignette LUT, zero-alloc bloom, angle-addition fog trig), `LightingScratch` scanline culling, `Framebuffer` reusable EPX upscale scratch + `braille_samples`, `ArenaRenderScratch` + transition framebuffer reuse, and end-to-end `QualityPreset` gating across `SceneManager`, `LobbyScene`, and `ForestScene`. See [docs/PERFORMANCE_BASELINE.md](docs/PERFORMANCE_BASELINE.md) Section 6 for real Phase 1 → Phase 4 deltas.
- **Phase 3 milestones.** Added `engine/render_backend.rs` (`RenderBackend`, `RenderCapabilities`, `Viewport`, `RenderError`, `RenderStats`, `RenderFrame` snapshot structs, `QualityPreset`, `TerminalBackend`, `HeadlessBackend`, `resolve_backend`), `engine/cli.rs` (`--renderer`, `--quality`, `--mute`, `--debug-render`, `--help`), `DiffRenderer` `EncodeSummary` byte/cell counting, `audio::initialize_with_mute`, `main.rs` backend wiring, and `tests/headless_render.rs`.
- **Phase 2 milestones.** Added `src/lib.rs`, `game/core.rs` (`EntityId`, `SimRng`, `GameEvent`, `InterpolationState`), `game/save.rs` (versioned atomic writes + `.bak` recovery), `engine/input_platform.rs` (sole `unsafe` site + `InputFrame`), dynamic `SpatialHash` past `512 px`, embedded `CombatData` fallback, shared `game/combat_system.rs`, shared `scenes/render_fx.rs`, `player/render.rs`, `arena_view.rs`, and `tests/headless_sim.rs`.
- **Baseline docs.** [docs/ENGINE_AUDIT.md](docs/ENGINE_AUDIT.md), [docs/IMPLEMENTATION_PLAN.md](docs/IMPLEMENTATION_PLAN.md), [docs/ENGINE_DESIGN.md](docs/ENGINE_DESIGN.md), [docs/RENDERING_PIPELINE.md](docs/RENDERING_PIPELINE.md), [docs/PERFORMANCE_BASELINE.md](docs/PERFORMANCE_BASELINE.md).
- **CI & Save hygiene.** Added `.github/workflows/ci.yml` (Windows, Ubuntu, macOS); untracked `save.ron` from Git while preserving local player data.

---

## Phase Checklist

### Phase 1: Improve the Starting Area ("The Ashen Colosseum")
- [x] **Data-Driven Configuration (`data/colosseum.ron`)**
  - [x] Externalize arena dimensions, light sources, torch positions, prop layouts, and dialogue strings.
  - [x] Serde loader in `src/game/world.rs` so tuning does not require recompiling.
- [x] **Richer Arena Ground & Tile Art**
  - [x] Layered stone textures with 3-4 tone ramps and hue-shifted shadows (cool) and warm highlights.
  - [x] Cracked flagstones, sand patches, bone piles, rubble, moss growth, puddles reflecting firelight.
- [x] **Raised Central Dais & Bonfire Architecture**
  - [x] Raised stone dais with carved concentric steps leading to the bonfire.
  - [x] Coiled sword sprite, animated flame, rising ember particles, and warm light pool.
- [x] **Expanded Colosseum Prop & Structural Set**
  - [x] 2nd tier of stands with arched facades and spectator silhouettes.
  - [x] Wall torches acting as secondary warm light sources.
  - [x] Statues of headless gladiators, weapon racks, and iron cages.
  - [x] Broken columns, fallen arches, and swaying tattered banners.
- [x] **Walkable Layout & Lighting Pass**
  - [x] Ensure generous walking paths around all props; no collision traps.
  - [x] Clearly lit standing spots and interaction room for all 4 NPCs.
  - [x] Visible paved path to the Gate of Trials with `[E] Examine Gate` / `[E] Enter` prompt.
  - [x] Ambient light floor ($\ge 35\%$), soft blue-moonlight, radial bonfire light with harmonic flicker, per-torch lights, light shafts through broken roof, drifting ash & fog. No pitch-black zones.
- [x] **Control Scheme Alignment**
  - [x] Set `Space` as the only dodge roll key (unbind RMB from roll).
  - [x] Reserve `LMB` for primary attack and `RMB` for class secondary.
  - [x] Update README, HUD controls hint, and pause menu text.
- [x] **Verification**
  - [x] Tested and verified at 120x40, 160x50, 200x60.
  - [x] `cargo check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo build --release`.
  - [x] Steady 60 FPS performance.

---

### Phase 2: Character, NPC and Enemy Sprite Quality Pass
- [x] **Player Sprite System**
  - [x] Adventurer base (travel clothes, backpack, scarf, 1px dark outline, cool rim highlight) in 8 directions (4 bases + flip_x) at 18x30 proportions.
  - [x] Idle (4-frame breathing cycle), walk (6-frame cycle), roll (7-frame dedicated cycle with smear/dust).
- [x] **Class Overlays & Animation Frames**
  - [x] Mage (witch hat, twilight celestial robe, cyan glowing orb staff), Knight (winged plate, tabard, cape, shield, longsword), Assassin (hooded cowl, red silk sash, dual daggers), Hunter (tricorn hat, buff duster, flintlock pistol-swords), Alchemist (plague cowl, goggles, belt vials, floating arcane eye).
  - [x] Attack frames for LMB and RMB (4 action frames per direction).
  - [x] Hit reaction frame and death frame for each class gear set.
- [x] **NPC Quality Pass**
  - [x] Firekeeper (veiled, swayed iron lantern with pulsing ember, 4-frame idle).
  - [x] Blacksmith (broad, apron, hammer, anvil, strike spark burst and recoil smoke, 4-frame idle).
  - [x] Unknown Adventurer (hooded, masked, blade sharpening with 4-point glint flash, 4-frame idle).
  - [x] Shady Witch (hunched, crooked hat, bubbling flask with sparkle pop, 4-frame idle).
- [x] **Enemy Sprite Set (Phase 3 Preparation)**
  - [x] Sludge (~26px blobby acid ooze with squash/stretch idle, squelch walk, swelling vomit wind-up, spit frame, hit, death melt).
  - [x] Skeleton (16x25 bogged archer, `src/assets/enemy_sprites.rs`: 0 = idle with bow, 1 = walk, 2 = bow drawn with telegraph poison arrow).
  - [x] Fly (12x9 carrion fly, `src/assets/enemy_sprites.rs`: 0 = wings up, 1 = wings down with ground shadow).
  - [x] Worm (12x8 segmented horror grub, `src/assets/enemy_sprites.rs`: 3-frame undulating wiggle cycle).
  - [x] Added `CharSprite` system with palette mapping and emissive pixel flags (`e` and `v`) for dark glowing eyes and poison tips.
- [x] **Sprite Gallery (`F4`) & Controls Polish**
  - [x] Fix sprite visibility in Gallery: punch out UI cells over stage rect with `ui.clear_rect()`, rendering half-block TrueColor sprites directly over a stone floor on `Framebuffer`.
  - [x] Fix Class Select preview visibility: punch out UI cells over card interior so rotating class character preview renders cleanly without UI box interference.
  - [x] Fix Windows keyboard release lag: implement `GetAsyncKeyState` physical key release query so WASD stops instantly (0ms hang instead of 500ms timeout).
  - [x] Fix mouse world coordinates: accurately project screen mouse cursor into world space using camera offset (`input.mouse_world_at()`) for pixel-accurate aiming, rolling, and NPC clicks.
  - [x] Snappy movement: increased walk speed to 56.0 and run to 86.0; reduced acceleration to 0.07s and stop time to 0.04s.
  - [x] Responsive dodge roll: duration 0.38s, cooldown 0.48s, with 0.15s input buffering window.
  - [x] Added `test_gallery_and_class_select_sprites_not_obscured_by_ui` integration test. All 14 tests passing.

---

### Phase 3: Core Combat + Resources Framework
- [x] **Frame-Data Attack System**
  - [x] Startup, active, recovery frames, damage, knockback, hit-stop (2-4 frames), trauma-based screen shake.
  - [x] Hitbox shapes (Arc cleave, Circle AoE, AABB, Projectile) with Height Bands (Low, Mid, High, All).
  - [x] Spatial hash grid (32px cells) for zero-allocation broadphase collision queries.
  - [x] Roll invulnerability frames (frames 2 through 14 of 23-frame roll) and post-damage i-frames with sprite blink.
- [x] **2.5D Height System**
  - [x] Ground position $(x, y)$ and height $z$. Flying enemies (Carrion Fly) at High band with ground shadow.
  - [x] Strict height-band collision checks: Low-only attacks cannot hit High flying enemies; High attacks hit Mid/High; All hits all.
- [x] **Player Combat HUD & Resources**
  - [x] 5 Hearts with half-heart granularity (10 HP total) in UI layer with damage white-flash.
  - [x] Souls counter (`✦ 100 SOULS`).
  - [x] Mage-only mana bar (`MANA [████████░░░░] 60/100`) with regen.
  - [x] Status effect indicators: Poison DoT (`[☣ POISON 4.2s]`), Acid burn (`[⚡ ACID 2.8s]`).
  - [x] Class ability HUD with move descriptions and `[↑High]` height band tags.
- [x] **Souls & Death Loop**
  - [x] "YOU DIED" death screen and bloodstain dropping at player death location.
  - [x] Bonfire respawn with full HP and cleared status effects; retrieving bloodstain restores souls with `+X SOULS RETRIEVED` banner.
  - [x] Defeated enemies yield souls with floating "+X" text and leave persistent corpses.
- [x] **Corpse Consumption & Hazard Zones**
  - [x] Poison DoT and Acid puddle hazard zones dealing periodic tick damage.
  - [x] Mage corpse consumption: holding `E` for 0.8s channels dark purple siphon stream, consumes corpse, and restores 40 mana.
- [x] **5 Playable Class Move Sets**
  - [x] Knight: 3-hit combo (Low, Mid, High rising slash) + frontal shield block (`RMB`, 80% damage reduction, staggered attacker).
  - [x] Mage: Ember Bolt (`LMB`, Mid band, 5 mana) + Cinder Nova (`RMB`, radial explosion, All bands, 25 mana) + Corpse Siphon (`E`).
  - [x] Assassin: Rapid 3-hit dagger flurry (`LMB`) + Shadowstep (`RMB`, 45px teleport-dash with 3x backstab crit window).
  - [x] Hunter: Twin blade sweep (`LMB`, wide arc Mid band) + Flintlock Shot (`RMB`, silver bullet High band, hits flying enemies, recoil).
  - [x] Alchemist: Acid Vial Throw (`LMB`, lobbed arc, creates Low acid puddle for 3.5s) + Eye Rite (`RMB`, slows enemies by 50% for 4s).
- [x] **Combat Debug Tools**
  - [x] `F6`: Toggle hitbox, hurtbox, and height-band visualization (green hurtbox, blue High, yellow Low, red active attacks).
  - [x] `F7`: Enemy spawner at cursor position cycling Sludge -> Skeleton -> Fly -> Worm.
- [x] **Data-Driven Configuration (`data/combat.ron`)**
  - [x] All player HP, mana, regen, class move damages, reaches, cooldowns, and enemy stats externalized with Ron deserialization and code fallbacks.

---

### Phase 4: The Dilapidated Forest & The Dread Keep (First Area)
- [x] **4-Part Gothic Area Architecture (`data/areas/forest.ron`)**
  - [x] Externalized data configuration for all 4 parts, ambient lighting colors, dimensions, bonfires, player spawn coordinates, prop lists, and enemy spawn tables.
  - [x] Serde loading with code fallback in `src/game/world.rs`.
- [x] **Part 1: The Desecrated Chapel**
  - [x] Gothic ruined chapel nave with cracked flagstones and crumbling arched walls.
  - [x] Scattered rotting corpses (siphonable by Mage for +40 mana), ancient carved pews, gothic altar, grave stones, and broken chapel arch.
  - [x] Mobs: Corpse Worms (burrowing vermin) and Carrion Flies (buzzing High-band swarmers).
  - [x] South Gate returning to Ashen Colosseum hub; forward Fog Wall leading to Autumn Woods.
  - [x] Checkpoint bonfire at the chapel threshold.
- [x] **Part 2: The Autumnal Woods**
  - [x] Transition zone into the woods with a lighter fall/autumn atmosphere (amber/rust ground foliage, golden birch trees).
  - [x] Fallen logs, broken peasant carts, weathered split-rail wooden fences.
  - [x] Fluttering autumn leaves ambient particle system (`spawn_leaf`).
  - [x] Mobs: Acid Sludges (corrosive ooze blobs) and Bogged Skeletons (kiting archers drawing poisoned arrows).
  - [x] Shimmering Fog Walls connecting back to Chapel and forward into Deep Forest.
- [x] **Part 3: The Gloomwood Deep**
  - [x] Dense, thick, oppressive forest with dark teal peat bogs and twisted canopy.
  - [x] Massive gnarled trees, tangled root briars, rotten hollow stumps.
  - [x] Animated bioluminescent glowing mushrooms (teal/cyan caps) as natural light sources.
  - [x] Drifting glowing spore particles (`spawn_spore`).
  - [x] All 4 mobs active in dense ambush encounters (Worms, Flies, Sludges, Skeletons).
  - [x] Shimmering Fog Walls connecting back to Autumn Woods and forward into Castle Keep.
- [x] **Part 4: The Dread Keep (Castle Boss Area)**
  - [x] Imposing gothic castle courtyard with obsidian flagstone flooring and towering battlements.
  - [x] Massive gothic castle pillars, grotesque gargoyle statues, animated iron braziers with violet-amber fire, and tattered wall banners.
  - [x] **Big elevated circular stage at the center** with concentric stone steps and heraldic runes, ready for boss encounters.
  - [x] Elite castle guard sentinels stationed on and around the perimeter of the stage.
  - [x] Return Fog Wall back into Deep Forest.
- [x] **Dark Souls-Style Shimmering Fog Walls**
  - [x] Rendered with undulating mist currents and soft golden-teal ethereal luminescence.
  - [x] Proximity detection and mouse hover interaction: `[Click / E] Traverse Fog Wall to <Destination>`.
  - [x] Smooth traversal transitions between connected parts with positioning at designated spawn points.
- [x] **Full Combat & Resource Integration**
  - [x] Bonfire checkpoint rest restores HP/mana and respawns area mobs.
  - [x] All class movesets (Knight 3-hit combo & block, Mage Bolt/Nova/Corpse siphon, Assassin flurry/shadowstep, Hunter twin blade/flintlock, Alchemist vial/eye) fully functional and dealing damage against all mobs.
  - [x] Souls accumulation and bloodstain dropping/retrieval on death.
  - [x] Map (`M`) tracking world coordinates across all 4 parts.
- [x] **Vast Explorable Areas & Non-Clumping Enemy Squads**
  - [x] Expanded world dimensions across all 4 parts (Chapel: 440x320, Autumn Woods: 480x340, Gloomwood Deep: 520x380, Dread Keep: 480x340).
  - [x] Rich sub-regions, branching side paths, secluded clearings, ruins, and natural choke points.
  - [x] Enemy tether and aggro radius system (`EnemyState::Idle` with home-position tether, distinct detection radiuses: Skeletons 115px, Flies 95px, Sludges/Worms 75px, and distance-based de-aggro). Prevents all mobs from clumping together!
  - [x] Scattered solo wanderers, perimeter sentinels, and tactical grouped squads (ambush packs, cemetery worm nests, caravan raiders, mire squads).
- [x] **Ground Item Pickups & Souls Looting System**
  - [x] 20 unique items scattered across all 4 areas (5 per area) in secret alcoves, behind enemy squads, and at landmarks.
  - [x] Shimmering souls-like ground beacons with pulsing colored halos, emissive star cores, and dynamic point light illumination.
  - [x] Interactive looting prompt: `[Click / E] Loot: <Item Name> (x<Count>)`.
  - [x] On pickup: adds to player's 20-slot inventory, displays floating text in item rarity color, bursts glowing spark particles, and shakes screen.
  - [x] Items include healing tears, weapon upgrade materials (Titanite Chunks, Amber), throwing firebombs, key armory keys, curing salves, and soul vessels.
- [x] **Expanded Fullscreen Map (`M`) & Exploration Telemetry**
  - [x] Grand responsive map layout dynamically adapting to 120x40, 160x50, 200x60 (up to 180 cols and 56 rows).
  - [x] Exploration percentage calculation and visual progress bar (`[████████░░░░] 64%`).
  - [x] Rectangular gothic perimeter walls with gate passage gaps for Forest parts; oval perimeter for Ashen Colosseum.
  - [x] Player directional position arrow (`▶`, `▼`, `▲`, `◢`, `◣`), bonfire beacon (`🔥`), fog walls (`🌫`), passage gates (`░`), and NPC markers.
- [x] **Improved Character Attack, Shield & Walking Animations**
  - [x] Dynamic walking animations: boot lifting off ground (`l_boot_y`, `r_boot_y` vertical displacements), leg forward/back stride swing, arm counter-swings, and head/torso bobbing across a 6-frame cycle.
  - [x] Expressive attack animations: windup telegraphs, forward lunges, greatsword cleave trails, and dynamic weapon crescent blade trails rendered on `Framebuffer`.
  - [x] Dedicated shield blocking stances: Knight raised heater shield with braced knees, Mage warding staff, Assassin twin-dagger X-guard, Hunter parry, and Alchemist buckler stance.
  - [x] Radiant frontal shield barrier arc facing aim direction on `Framebuffer` with 80% damage reduction, deflection sparks, and "BLOCKED!" feedback.
- [x] **Verification & Tests**
  - [x] Dedicated unit/integration test `test_area1_forest_four_parts_and_fog_walls` verifying all 4 parts, props, enemy tables, terrain generation, and multi-resolution rendering.
  - [x] Dedicated unit test `test_blocking_and_attack_visual_rendering` testing shield barrier, weapon trails, and 6-frame walk cycle.
  - [x] All 26 tests pass. Zero clippy warnings (`cargo clippy --all-targets -- -D warnings`).
  - [x] Release build compiled successfully (`cargo build --release`).

---

### Phase 5 first-area polish

- [x] Dedicated keep encounter, shared pixel rig, perspective camera, weak points, attack telegraphs, retry and victory gate.
- [x] Data-driven boss health, damage and reward. All five class attack paths can damage the Greatwood.
- [x] Dismissible class and boss hints, impact feedback and optional audio event hooks.
- [x] Forest checkpoint persistence, inventory transactions, forge reinforcement and usable consumables.
- [x] Automated coverage for projection, scene updates, room revisits, victory saves and reward duplication.

Human playtesting remains for difficulty and camera comfort across terminal sizes. Recorded audio and the later bosses referenced by the spellbook are future content.
