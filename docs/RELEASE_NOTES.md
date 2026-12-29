# Atrocitus v0.1.0 — Release Notes

First full release milestone covering Next-Gen Hybrid Engine **Phases 1–12**.

## Highlights

- **Dual Rendering Architecture:** Terminal-first ANSI TrueColor + Unicode subcell renderer (`HalfBlock`, `Quadrant`, `Braille`, `Auto`) alongside an optional native `wgpu` + `winit` GPU window (`--features gpu`) sharing the exact same simulation, assets, controls, and saves.
- **Playable Gothic Route:** Ashen Colosseum hub (`4` NPCs, `5` playable classes) → Desecrated Chapel → Autumnal Woods → Gloomwood Deep → Dread Keep (**Blighted Greatwood** 3D perspective boss fight with weak points, double root spike, AoE stomp, hand sweep, and 3 endings).
- **Combat & AI:** Frame-data attack tables (`data/attacks.ron`), stamina & posture meters, `0.18s` timed deflection (`DEFLECT!`), guard breaks, guard counters, input buffering, LOS/wall-sliding enemy AI, `last_seen_pos` investigation, `Tab` lock-on, and reusable `BossController` (`Hollow Executioner` headless slice included).
- **Corruption, World Graph & Lore:** Bonfire Blight rites (`V`), corruption-gated Moonroot Pools shortcut, branching lore/dialogue (`data/lore.ron`), world graph (`data/world_graph.ron`) with expansion blueprints, and persistent discoveries/flags/quests.
- **Progression, Persistence & Accessibility:** Soul-funded attributes, forge crafting/reinforcement/repair, 3 isolated save slots with atomic write + `.bak` recovery and OS app-data directory support, volume/mute sliders, reduced motion, screen-shake scaling, colorblind signals, and remappable keys.
- **Developer Tooling, Editor & Modding:** `F10` bounded frame profiler (`--debug-render`), `F8`/`F6` world/nav/AI/light debug overlays, expanded `F4` Sprite Gallery (frame stepping, pivot, boxes, albedo/emissive/normal views), versioned data-only mod loader (`--mods-dir`), and standalone `atrocitus-editor` workspace executable.
- **Performance & Reliability:** Phase 4 scratch/ANSI optimization + Phase 12 ACES LUT, horizontal light chord accumulation, and floor/billboard fast paths boosted `Boss (Keep 3D)` headless render speed by **2.0–2.5×** (`129.7 FPS` @ `120×40`, `76.1 FPS` @ `160×50`, `49.2 FPS` @ `200×60` ceiling). Deterministic replay, multi-slot migration/recovery, and render snapshot equivalence tests are included.

## Build & Run Variants

- **Terminal-only (default, zero GPU deps):** `cargo build --release`
- **GPU window (optional):** `cargo build --release --features gpu`
- **Standalone Level Editor:** `cargo build --release -p atrocitus-editor`

## Known Scope Notes

- Automated verification ran headlessly on Windows (VS 18 Build Tools, `rustc 1.97.1`). Live interactive PTY/GPU visual playtesting across macOS/Linux terminals and dedicated GPUs remains recommended before tagging public binaries.
- Existing `cargo fmt --all -- --check` drift is tracked separately from feature work.
- External production art sheets and expansion regions (`Ossuary Cloister`, `Sunken Nave`, `Starless Choir`) are blueprint hooks ready for authoring.
