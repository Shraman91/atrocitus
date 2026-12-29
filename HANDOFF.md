# Atrocitus — Handoff for Codex (6.2 Sol, High Effort): Phases 9 & 10

> **Repo:** `c:\Users\vkdgs\OneDrive\Desktop\Projects\atrocitus`  
> **Branch / HEAD:** `main` at `1b7f30a` (Phases 1–8 committed **locally only — NOT pushed**)  
> **Working Tree:** Clean (`save.ron`, `save.ron.bak`, `forest-checkpoint*.ron*` are local/gitignored — do **not** delete or stage them)  
> **Toolchain:** `rustc 1.97.1` / `cargo 1.97.1` (edition `2024`), Windows 11 x86_64

---

## 1. Execution Protocol & Hard Guardrails

Follow these non-negotiable rules before editing any file:

1. **Read first:** `AGENTS.md`, `PROGRESS.md`, `docs/ENGINE_DESIGN.md`, `docs/PERFORMANCE_BASELINE.md`, and relevant skills under `.agents/skills/` (`atrocitus-area-builder`, `atrocitus-boss-encounter`, `atrocitus-dialogue-ui`, `atrocitus-perspective-renderer`, `atrocitus-sprite-authoring`, `atrocitus-verify`).
2. **One phase at a time:** Implement Phase 9 completely, verify, report exact results, and wait for approval (or commit only when explicitly requested) before starting Phase 10. **Never push automatically.**
3. **Zero fabricated results:** Never introduce placeholder systems and claim them as implemented; never invent benchmark or test numbers.
4. **Invariants from `AGENTS.md`:**
   - Minimum terminal resolution `120x40` (`120x80` logical px); keep layouts/projections working at `120x40`, `160x50`, and `200x60`.
   - Dual-layer UI: never draw opaque `UiCanvas` cells over sprite previews (`GalleryScene`, `ClassSelectScene`) — punch out with `ui.clear_rect(...)`.
   - UTF-8 safety: use `unicode-width` and character-based slicing (`dialogue_ui::wrap_styled`, `visible_char_count`) — never slice `&str` by byte index.
   - Data fallbacks: keep `data/*.ron` schemas and embedded Rust defaults (`include_str!` / `fallback_default`) strictly synchronized.
   - Boss & Audio: keep `BOSS_PARTS` idle frame 0 matching `GREATWOOD_IDLE` pixel-for-pixel, keep `View::project` and `View::ground` exact inverses across all yaws/blends/sizes, and keep every `SoundCue` variant inside `SoundCue::ALL` (peak `0.04..0.5`, length `1_000..48_000`, starts at `0.0`, ends `|sample| < 0.001`).
   - Do **not** add unnecessary dependencies; keep terminal-only builds (`default = []`) GPU-free.
   - **Originality:** Original dark-fantasy characters, bosses, regions, items, and mythology (no borrowed Souls names or lore).

### Windows Verification Commands (Note: `link.exe` Requires `vcvars64.bat`)

Run from repo root via `cmd /c`:

```powershell
cmd /c "call `"C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat`" >nul && cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo check --features gpu --all-targets && cargo build --release"
```

When changing GPU code (`src/engine/gpu/`, `shaders/`), also run:
- `cargo test --features gpu`
- `cargo clippy --features gpu --all-targets -- -D warnings`
- `cargo build --release --features gpu`

> **Known formatting status:** `cargo fmt --all -- --check` currently fails with **`60` unique files** of pre-existing formatting drift. Formatting was explicitly deferred by the user for a dedicated formatting-only commit later — do **not** mass-reformat unrelated files; report fmt drift honestly.

---

## 2. What Is Already Implemented (Phases 1–8)

### Recent Commit History (`main`, local, unpushed since Phase 1)

| Commit | Phase | Summary |
|---|---|---|
| `7671d3b` | Phase 1 | Audit & design docs (`docs/{ENGINE_AUDIT,IMPLEMENTATION_PLAN,ENGINE_DESIGN,RENDERING_PIPELINE,PERFORMANCE_BASELINE}.md`), ignored baseline bench (`src/baseline_bench.rs`), `.github/workflows/ci.yml`, untracked `save.ron`. |
| `452e87e` | Phase 2 | `src/lib.rs`, `src/game/core.rs` (`EntityId`, `SimRng`, `GameEvent`, `InterpolationState`), `src/game/save.rs` (versioned atomic writes + `.bak` recovery), `src/engine/input_platform.rs` (sole `unsafe` Windows `GetAsyncKeyState` FFI), dynamic `SpatialHash::with_bounds` past `512px`, `src/game/combat_system.rs`, `src/scenes/render_fx.rs`, `player/render.rs`, `arena_view.rs`, `tests/headless_sim.rs`. |
| `fd653ed` | Phase 3 | `src/engine/render_backend.rs` (`RenderBackend`, `RenderCapabilities`, `Viewport`, `RenderError`, `RenderStats`, `RenderFrame`, `QualityPreset`, `TerminalBackend`, `HeadlessBackend`, `resolve_backend`), `src/engine/cli.rs`, `EncodeSummary` byte/cell stats, `audio::initialize_with_mute`, `tests/headless_render.rs`. |
| `b71d55d` | Phase 4 | `SubcellMode` (`Auto`, `HalfBlock`, `Quadrant`, `Braille`), `RendererOptions` (`--subcell`, `--color-step`, `--no-sync`), fast zero-`core::fmt` `ansi_buf` + dirty-row spans + invisible fg/bg skip in `DiffRenderer`, `TerminalCapabilities::detect()`, `Event::FocusLost` key clearing, `PostProcessScratch` (vignette LUT, zero-alloc bloom, angle-addition fog), `LightingScratch`, `Framebuffer` upscale scratch + `braille_samples`, `ArenaRenderScratch` + transition buffer reuse, end-to-end `QualityPreset` gating. |
| `b59d9fa` | Phase 5 | Optional `[features] gpu = ["dep:wgpu", "dep:winit", "dep:pollster", "dep:bytemuck"]` (`wgpu 30.0.2`, `winit 0.30.13`, `pollster 1.0.3`, `bytemuck 1.25.2`), `shaders/atrocitus.wgsl` (half-res bloom, nearest-neighbor pixel-art composite, vignette/CRT/damage/corruption uniform hooks, instanced `UiCanvas` overlay), `src/engine/gpu/{device,pipeline,glyph_atlas,viewport,input_winit,window,mod}.rs`, procedural `128x256` monospace bitmap atlas (ASCII + 78 scanned non-ASCII UI glyphs), `--fullscreen`/`--no-vsync`/`--integer-scale`/`--crt`, `InputState::inject_*`, CI `--features gpu` coverage. |
| `487a043` | Phase 6 | `src/assets/manifest.rs` (`SpriteSheetMeta`, `AssetRegistry` with procedural fallbacks, path-traversal guard, emissive/normal map size checks, timestamp-polling `AssetHotReloader`), `src/assets/atlas.rs` (shelf-packing `SpriteAtlas` + normalized UVs), `assets/` layout + `assets/README.md`, melee weapon smear afterimages & running cloth ribbons (`src/game/player/render.rs`), foreground tall-prop occlusion fades (`occludes_standing_entity`, `draw_soft_edge_alpha`), `*.bak` in `.gitignore`. |
| `29e50f0` | Phase 7 | `data/attacks.ron` + `src/game/frame_data.rs` (`AttackFrameTable` w/ `include_str!` fallback + deterministic `AttackStateMachine`), `Player` stamina (`0..=100`, Mage casting free), posture (`0..=100`), `0.18s` timed deflection (`DEFLECT!`), guard break (`GUARD BROKEN!`), guard counter (`COUNTER!`, `+2` bonus damage), timed `0.16s` input buffers, enemy posture meters & stagger (`enemy.rs`), posture propagation + `select_lock_on_target` (`combat_system.rs`), Stamina/Posture meters & badges (`combat_hud.rs`). |
| `1b7f30a` | Phase 8 | `data/bosses.ron` + `src/game/boss.rs` (`BossCatalog` w/ `include_str!` fallback, `BossController` w/ multi-phase transitions, posture stagger, idempotent `claim_reward()`, **Blighted Greatwood** metadata, **The Hollow Executioner** headless vertical slice), `enemy.rs` (`world_line_of_sight`, `try_move_with_slide`, `last_seen_pos` investigation, mid-windup `aim_lock`), `Tab` lock-on + target diamond reticle in `src/scenes/forest.rs`. |

### Verified Baseline at HEAD (`1b7f30a`)
- `cargo check --workspace` — **passed**
- `cargo test --workspace` — **passed (`84 passed, 0 failed, 1 ignored`)**:
  - `atrocitus` lib unit tests: `80 passed`
  - `atrocitus` bin unit tests: `0 passed, 1 ignored` (`baseline_bench::run_phase1_baseline_bench`)
  - `tests/headless_render.rs`: `2 passed`
  - `tests/headless_sim.rs`: `2 passed`
- `cargo clippy --workspace --all-targets -- -D warnings` — **passed** (0 code warnings)
- `cargo check --features gpu --all-targets` — **passed**
- `cargo build --release` — **passed**
- Phase 4 perf summary (see `docs/PERFORMANCE_BASELINE.md` Section 6):
  - `LobbyScene` p50: `120x40` `172.4 FPS`, `160x50` `97.3 FPS`, `200x60` `93.2 FPS`
  - `Forest (Chapel)` p50: `120x40` `218.2 FPS`, `160x50` `128.3 FPS`, `200x60` `128.6 FPS`
  - `emissive_bloom`: `2,304,000 B -> 0 B/frame` steady-state alloc
  - `vignette`: `2.467 -> 0.444 ms` at `200x60` (5.6× faster)
  - Known residual CPU bottleneck: `Boss (Keep 3D)` `render_arena` stays `17.8 ms` (`120x40`) / `37.7 ms` (`200x60`) due to per-pixel `sample_floor` (12 reads + 9 lerps per pixel) and software lighting across `400x240` pixels.

### Honest Partial/Deferred Items From Earlier Phases
Keep these boundaries clear — do **not** report them as finished unless you finish them:
- `RenderFrame::{sprites, lights, shadows, particles, ui_primitives}` in `src/engine/render_backend.rs` are empty slices in `from_dual_layer(...)`; both terminal and GPU backends share the rendered `Framebuffer` (`detail` `2W×4H` or logical `W×2H`) + `UiCanvas` overlay today.
- GPU mode (`--features gpu`) has passed headless compilation, clippy, and unit tests, **but** live interactive desktop window FPS/visual appearance has not been manually benchmarked.
- `assets/` has directory structure + `assets/README.md`, with no external PNG/RON art files populated yet (procedural sprites remain active; full GPU per-sprite atlas draw batching is a future follow-up).
- `AttackFrameTable`/`AttackStateMachine` (`src/game/frame_data.rs`) and `BossController` (**The Hollow Executioner**) are validated headless modules; individual class swings in `player.rs` still run existing inline dispatch, and Hollow Executioner does not yet have a rendered arena/sprites.
- `src/engine/gpu/` WGSL shader `mood_params.z` (`corruption`) is currently hardcoded to `0.0` in `src/engine/gpu/pipeline.rs` — Phase 9 should wire live corruption intensity there (or expose a setter)!

---

## 3. What Is Yet to Be Implemented: Phase 9 — World Expansion & Signature Corruption System

### Relevant Existing Files
- `data/areas/forest.ron` (keep intact — do **not** break `terrain::tests` or `exploration_tests`)
- `src/game/world.rs` (`ForestPartId`, `ForestAreaConfig`, `ForestPartConfig`)
- `src/game/classes.rs` (`SaveData`, `#[serde(default)]`, `schema_version`)
- `src/game/save.rs` (`SAVE_SCHEMA_VERSION = 1`, `SavePaths`, `write_atomic_with_backup`, `load_with_backup`)
- `src/game/player.rs` (`Player`, combat damage/HP hooks)
- `src/scenes/combat_hud.rs` (compact top-left HUD meters & badges)
- `src/scenes/dialogue.rs`, `src/scenes/adventurer_dialogue.rs`, `src/scenes/dialogue_ui.rs`
- `src/engine/gpu/pipeline.rs` (`mood_params.z` corruption hook)

### Tasks

#### 9.1 Signature Corruption System (`src/game/corruption.rs`)
- Define `CorruptionTier`:
  - `Pure` (`0.0..25.0`): baseline stats, zero penalty.
  - `Tainted` (`25.0..50.0`): `+12%` attack multiplier, `-1` effective max HP (min `6`), subtle violet mood tint.
  - `Vespered` (`50.0..75.0`): `+25%` attack multiplier, `reveals_hidden_paths() == true`, `1.12×` enemy aggro scale, `-2` effective max HP.
  - `Unbound` (`75.0..=100.0`): `+40%` attack multiplier, alternate ending eligibility, `1.22×` enemy aggro scale, `-3` effective max HP, faster posture strain.
- Implement `CorruptionState { value: f32, total_gained: f32, purges: u32 }` with `Serialize`/`Deserialize`/`Default` (`#[serde(default)]`):
  - `gain(&mut self, amount: f32)` (clamps `0..=100`, tracks `total_gained`)
  - `purge(&mut self, amount: f32)` (clamps `0..=100`, increments `purges`)
  - `tier(&self) -> CorruptionTier`
  - `damage_multiplier(&self) -> f32`
  - `effective_max_hp(&self, base_max_hp: i32) -> i32` (floor `>= 6`)
  - `enemy_aggro_multiplier(&self) -> f32`
  - `posture_strain_multiplier(&self) -> f32`
  - `reveals_hidden_paths(&self) -> bool`
  - `shader_intensity(&self) -> f32` (`value / 100.0` for `SceneUniforms::mood_params.z`)
- Wire `corruption: CorruptionState` (or scalar `f32`) onto `Player` and display a compact `Blight` / tier badge in `src/scenes/combat_hud.rs` only when `> 0.0` so `Pure` runs keep the exact current HUD layout.

#### 9.2 Data-Driven World Graph (`data/world_graph.ron` + `src/game/world_graph.rs`)
- Layer `WorldGraph` **on top** of existing `ForestAreaConfig` (do not rewrite `data/areas/forest.ron`).
- Embed synchronized fallback via `include_str!("../../data/world_graph.ron")`.
- Schema:
  - `RegionNode`: `id`, `name`, `palette_hint`, `npc_ids`, `boss_id: Option<String>`, `is_playable: bool`, `summary`.
  - `GatewayEdge`: `id`, `from`, `to`, `required_flag: Option<String>`, `min_corruption: f32`, `hidden_until_corrupted: bool`, `shortcut: bool`.
- Include existing playable regions (`ashen_colosseum`, `desecrated_chapel`, `autumnal_woods`, `gloomwood_deep`, `dread_keep`) with `is_playable: true`, plus original expansion blueprint regions (`ossuary_cloister` referencing `hollow_executioner`, `sunken_nave`, `starless_choir`) with `is_playable: false` unless you actually build playable tilemaps/scenes for them.
- Implement `WorldState` (`discovered_regions`, `unlocked_flags`, `quest_states`) + `can_traverse(&GatewayEdge, &WorldState, &CorruptionState) -> Result<(), &'static str>` + `validate(&self)` (verifies every edge endpoint exists).

#### 9.3 Branching Narrative, Lore & Endings (`data/lore.ron` + `src/game/narrative.rs`)
- Create original dark-fantasy lore fragments (`LoreEntry { id, title, text, hidden_corruption_text: Option<String>, min_corruption: f32 }`) with `include_str!` fallback.
- Implement conditional branching `DialogueNode` / `DialogueChoice` with requirements (`required_flag`, `min_corruption`) and deterministic `DialogueEffect` variants (`SetFlag(String)`, `AddCorruption(f32)`, `PurgeCorruption(f32)`, `AdvanceQuest { quest: String, stage: String }`).
- Implement `EndingKind` (`AshenDawn`, `VesperCompact`, `UnboundEclipse`) resolved cleanly from world flags + `CorruptionTier`.
- Keep all prose formatting compatible with `dialogue_ui::wrap_styled` (UTF-8-safe).

#### 9.4 Save Migration Compatibility (`src/game/classes.rs`)
- Extend `SaveData` with `#[serde(default)]` fields:
  - `pub corruption: CorruptionState`
  - `pub world_flags: Vec<String>`
  - `pub discovered_regions: Vec<String>`
  - `pub quest_states: Vec<(String, String)>`
- Confirm old v0/v1 `save.ron` text lacking these fields still deserializes cleanly with `Pure` corruption and empty lists.
- Bump `SAVE_SCHEMA_VERSION` only if you also write explicit migration logic and update `tests/headless_sim.rs` (`legacy_v0_save_migrates_and_backup_recovers_corrupt_primary`).

#### 9.5 Phase 9 Acceptance Criteria
1. `corruption` tests: tier boundaries, clamping, `gain`/`purge`, max-HP floor `>= 6`, hidden-path reveal.
2. `world_graph` tests: `data/world_graph.ron == WorldGraph::default()`, all endpoints valid, shortcut & corruption gates enforced, `is_playable` honestly reflects implemented regions.
3. `narrative` tests: `data/lore.ron == LoreArchive::default()`, branching effects mutate `WorldState` + `CorruptionState`, hidden lore unlocked at `Vespered+`, deterministic ending selection.
4. Legacy `SaveData` migration test passes; existing `data/areas/forest.ron`, `terrain::tests`, `checkpoint::tests`, and `arena::tests` remain green.
5. Full baseline verification suite passes (see Section 1).

---

## 4. What Is Yet to Be Implemented: Phase 10 — Progression, UI, Audio & Accessibility

### Relevant Existing Files
- `src/game/inventory.rs` (`Inventory`, `Item`, `ItemRarity`, 20-slot inventory)
- `src/game/trade.rs` (`PackAction`, `WARES`, `RECIPES`, forge reinforcement)
- `src/game/classes.rs` (`ClassDef`, `SpellBook`, `SaveData`)
- `src/game/save.rs` (`SavePaths`, `LoadOutcome`, `write_atomic_with_backup`, `load_with_backup`)
- `src/engine/audio.rs` (`SoundCue`, `SoundCue::ALL`, `initialize_with_mute`, `set_sink`, `play`)
- `src/engine/cli.rs` (`LaunchConfig`)
- `src/ui/` + `src/scenes/{backpack,blacksmith,witch_shop,combat_hud,dialogue_ui,map,spellbook,title}.rs`

### Tasks

#### 10.1 RPG Progression & Safe Transactions (`src/game/progression.rs` or extend `inventory.rs` / `trade.rs`)
- Expand character progression without grindy redundant currencies:
  - Compact attribute allocation (`Vitality`, `Endurance`, `Might`, `Arcane`, `Resolve`) with clear soul cost curve and stat caps.
  - Weapon upgrade tiers / crafting recipes reusing existing `Titanite Shard` / `Blood-Stained Amber` style materials and `ForgeState`.
  - Ensure all purchase/upgrade/craft/consume actions remain atomic (deduct resources and grant rewards together; zero duplication or negative balances).
  - Add equipment durability feedback/repair hooks (leveraging existing `ForgeState::wear`).
- Persist progression inside `SaveData` using `#[serde(default)]`.

#### 10.2 Multi-Slot Saves & OS App Data Directory (`src/game/save.rs`)
- Add optional `SavePaths::slot(base_dir, slot_idx)` supporting multiple slots (e.g., slots `0..=2`) while preserving legacy `save.ron` / `forest-checkpoint*.ron` resolution for slot `0` or existing users.
- Add an OS-aware helper `default_save_dir()` (Windows `%APPDATA%\atrocitus`, macOS `~/Library/Application Support/atrocitus`, Linux `$XDG_DATA_HOME/atrocitus` or `~/.local/share/atrocitus`) behind a clean helper — **without** breaking existing CWD tests or losing existing `save.ron` progress!
- Keep `write_atomic_with_backup` (`sync_all` + `.bak` rotation) and `load_with_backup` recovery intact.

#### 10.3 Audio Categories & Volume Controls (`src/engine/audio.rs`)
- Add `AudioSettings { master: f32, sfx: f32, ambience: f32, ui: f32, muted: bool }` (persisted in settings/save).
- Categorize `SoundCue` variants (SFX vs UI/bonfire vs boss/ambience) without violating the `SoundCue::ALL` invariant or peak headroom (`0.04..0.5`).
- Add optional footsteps / menu click / parry-deflect / guard-break / corruption whisper synthesized cues (keeping every new cue inside `SoundCue::ALL` and verified by `each_cue_has_a_short_audible_signal_with_headroom`).
- Ensure audio init failures remain strictly non-fatal (game launches silently).

#### 10.4 Settings & Accessibility (`src/game/settings.rs` + `src/scenes/settings.rs` or menu integration)
- Add `UserSettings` (RON-persisted, atomic write, `#[serde(default)]`):
  - **Audio:** `master`, `sfx`, `ambience`, `ui`, `muted`
  - **Accessibility:** `reduced_motion`, `screen_shake_scale` (`0.0..=1.0`), `flash_intensity` (`0.0..=1.0`), `high_contrast`, `colorblind_signals` (shape/symbol/text cues alongside color — never color alone), `ui_scale` / difficulty assists (optional parry window / damage-taken multiplier, clearly labeled)
  - **Controls:** remappable `KeyBindings` table (`HashMap<Action, VirtualKey>`) with conflict detection + reset-to-defaults; keyboard-only navigation across core menus
- Wire `screen_shake_scale`, `reduced_motion`, `flash_intensity`, and `colorblind_signals` into `Player::screen_shake`, `combat_hud.rs`, and post-processing fades so they actually take effect across both terminal and GPU modes.
- Keep `Settings` panel/scene clean at `120x40`, `160x50`, and `200x60` using UTF-8-safe layout helpers (`unicode-width`, `ui::layout`).

#### 10.5 UI & Menu Polish (Shared State Across Terminal + GPU)
- Ensure all core menus (`Title`, `ClassSelect`, `Backpack`, `Blacksmith`, `WitchShop`, `Spellbook`, `Map`, `Settings`, `Pause`, `Death`, `Victory`) support full keyboard navigation and consistent state across both renderers.
- Never draw opaque `UiCanvas` backgrounds over sprite previews (`GalleryScene`, `ClassSelectScene`).

#### 10.6 Phase 10 Acceptance Criteria
1. Progression/transaction tests verify atomic attribute level-ups, crafting/upgrades, insufficient-funds rejection, and zero duplication.
2. Multi-slot save tests verify isolated slot read/write, atomic `.bak` recovery across slots, and legacy `save.ron` compatibility.
3. Audio tests verify `SoundCue::ALL` headroom/length invariants for any new cues, volume clamping, category scaling, and silent launch when muted or missing device.
4. Settings & accessibility tests verify RON round-trip, legacy defaults, keybind remapping + conflict detection, and `colorblind_signals` / `screen_shake_scale` / `reduced_motion` wiring.
5. `120x40`, `160x50`, and `200x60` layout tests pass for any new UI scenes/panels.
6. Full verification suite passes across terminal-only and `--features gpu` builds.

---

## 5. Remaining Roadmap After Phase 10

- **Phase 11 — Developer Tooling, Level Editor & Modding:** frame-time graph / entity / hitbox / nav-grid / lighting debug overlays, standalone optional `egui` level editor crate, expanded sprite gallery (animation playback, pivot/hitbox/emissive/normal previews), data-driven mod manifests with safe path validation.
- **Phase 12 — Performance Engineering, Testing & Release:** optimize `Boss (Keep 3D)` `render_arena` (`sample_floor` & software lighting), replayable deterministic simulation tests, property-based math invariants, median/p95/p99 benchmarks, cross-platform release packaging, final README/credits/licenses.

---

## 6. Quick Reference: Suggested First Commands for Codex

```powershell
git status --short
git log -n 5 --oneline
cat AGENTS.md
cat PROGRESS.md
```

Then start **Phase 9** by reading `src/game/world.rs`, `src/game/classes.rs`, `src/game/corruption.rs` (new), `data/areas/forest.ron`, and `.agents/skills/atrocitus-area-builder/SKILL.md` + `.agents/skills/atrocitus-dialogue-ui/SKILL.md`.
