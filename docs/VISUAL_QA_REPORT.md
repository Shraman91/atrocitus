# Visual QA report

## Phase 0 baseline

Captured 27 offscreen frames from the game at `fbbbe2f`, using the legacy GPU passes on Intel Iris Xe and Vulkan at 1280×800. These are game-rendered frames from isolated fixtures. The victory fixture uses real item transactions and boss hit resolution. See the [capture directory](ascension-baseline/captures/), with [Chapel](ascension-baseline/captures/desecrated-chapel.png), [Greatwood transition](ascension-baseline/captures/greatwood-approach-frame-85.png), [victory](ascension-baseline/captures/greatwood-victory-fixture.png), and [settings](ascension-baseline/captures/settings.png).

Review cases include bright pools washing out nearby detail, repetitive flagstones, narrow GPU glyphs, crown cropping on the Greatwood approach, and HUD fragments around the map. The terminal and desktop presentation capture sweep, fullscreen and DPI testing, and live performance measurements remain open.

## Phase 1 Chapel

The offscreen GPU regression fixture rendered the same Chapel game state through both GPU pipelines at 1280×800. The courtyard pair captures the approach gate. The nave pair follows 101 fixed movement steps and shows the pews, arches, the player, and lit enemy details. These frames use the existing game art. See the [legacy courtyard](ascension-phase-1/chapel-legacy.png), [native courtyard](ascension-phase-1/chapel-native.png), [legacy nave](ascension-phase-1/chapel-nave-legacy.png), and [native nave](ascension-phase-1/chapel-nave-native.png).

| Terminal ANSI replay | Legacy GPU | Native GPU |
|---|---|---|
| ![Terminal Chapel courtyard](ascension-phase-1/chapel-terminal.png) | ![Legacy GPU Chapel courtyard](ascension-phase-1/chapel-legacy.png) | ![Native GPU Chapel courtyard](ascension-phase-1/chapel-native.png) |

The terminal image replays a 160×50 frame emitted by the game's ANSI renderer in an 8×16 cell grid. The native comparison preserves sprite silhouettes and crisp HUD glyphs. The courtyard remains dim, and the nave exposes the repeated flagstone palette and simpler light falloff. The first native capture rendered dark midtones through the legacy tone curve. The revised linear composite preserves more shadow detail.

The terminal release passed Windows ConPTY smoke tests at 120×40, 160×50, and 200×60. Each run continued into the Chapel, opened the pause menu, returned to the title, and exited cleanly. Each captured stream contained TrueColor output and alternate-screen restoration. The ConPTY runs verify terminal protocol and navigation. Emulator-specific font, color, and keyboard checks remain open.

The GPU test read back a second physical size at 1024×720 with integer letterboxing and a changed internal scene resolution. It verified matching logical pointer coordinates, letterbox clamping, and reuse of terrain and atlas assets.

A separate Windows smoke test launched the actual GPU game on an isolated desktop. It entered the Chapel from a fixture save, resized the client area from 1280×800 to 1009×682, minimized and restored, entered 1536×864 borderless fullscreen, and returned to the prior client size. After each change, opening the map presented legacy mode and closing it returned to native Chapel rendering. Live DPI changes and other operating systems remain unverified.

## Phase 2 Chapel geometry

The same Chapel gameplay fixture captured indexed geometry in both the courtyard and nave at 1280×800. The nave shows the extruded limestone arch openings and pew seats and backs. Meshes retain the Chapel route and sprite scale. The courtyard remains dim near spawn. [Phase 1 nave](ascension-phase-1/chapel-nave-native.png) · [Phase 2 nave](ascension-phase-2/chapel-nave.png) · [Phase 2 courtyard](ascension-phase-2/chapel-courtyard.png)

An offscreen GPU pixel test places an upright sprite behind a raised wall. It checks that the head remains visible, the wall occludes the feet, and the foreground coverage reveals the silhouette when the player is obstructed. The fixed-step Chapel fixture also compares world positions, combat timers, aim, enemies, and save payload across terminal, legacy GPU, and native rendering.

The Phase 2 terminal release passed the same Windows ConPTY sequence at 120×40, 160×50, and 200×60. Each session entered the Chapel, opened the pause menu, returned to the title, and exited with TrueColor output and alternate-screen restoration.

The optimized Phase 2 GPU build passed the isolated Windows window probe. Native Chapel presentation recovered after resize, minimize and restore, borderless fullscreen, and return to windowed mode. The map overlay presented through legacy GPU and returned to native after each transition. Cross-platform and mixed-DPI presentation remain unverified.

## Phase 3 Greatwood camera

The gameplay fixture walks into the Keep encounter and captures the same simulated frames through both GPU routes. It shows the top-down approach, the tilt at 0.432, the active perspective, and a root warning. The checkpoint child fixture drives the actual combat hit resolution to an Unbound Eclipse victory and captures the hold, return, and settled exploration camera. All images were rendered offscreen at 1280×800 on the Iris Xe Vulkan adapter.

- [Keep exploration](ascension-phase-3/keep-exploration-native.png)
- [Native tilt](ascension-phase-3/greatwood-transition-native.png) and [legacy tilt at the same tick](ascension-phase-3/greatwood-transition-legacy.png)
- [Active perspective](ascension-phase-3/greatwood-perspective-native.png) and [root warning](ascension-phase-3/greatwood-telegraph-native.png)
- [Victory hold](ascension-phase-3/greatwood-victory-native.png), [return](ascension-phase-3/greatwood-return-native.png), and [settled exploration](ascension-phase-3/greatwood-settled-native.png)

Review caught reversed GPU depth during the tilt and a cropped Greatwood crown. The corrected depth mapping keeps the sprite above the floor, and the framing lens brings both the player and the canopy into view in the recorded transition. Readback tests check a billboard against the floor at five blends and yaws. Camera tests cover projection inversion, the near-scale boundary, reduced motion, lock-on, and return timing. The checkpoint test verifies that victory survives Continue and pays the reward once.

The optimized Windows GPU build presented the native Keep after resize, minimize and restore, borderless fullscreen, and return to windowed mode. The isolated fixture opened and closed the map after each display change, confirming the switch to legacy overlay presentation and back to native. Mixed-DPI and cross-platform display behavior remain unverified.

The terminal release loaded the Keep checkpoint, opened pause, and exited cleanly with TrueColor output and alternate-screen restoration at 120×40, 160×50, and 200×60. The terminal boss projection was verified in the software-renderer tests and the paired legacy gameplay captures.

## Phase 4 mantles

The 1280×800 captures come from the actual game render passes with fixed-step Chapel fixtures on Intel Iris Xe using Vulkan. The five fixtures share the same camera, spawn and aim. The class selection capture uses the existing GPU interface presenter. Its compact sprite previews fit inside the transparent card interiors.

| Knight | Assassin | Mage | Hunter | Alchemist |
|---|---|---|---|---|
| [Chapel](ascension-phase-4/chapel-knight-native.png) | [Chapel](ascension-phase-4/chapel-assassin-native.png) | [Chapel](ascension-phase-4/chapel-mage-native.png) | [Chapel](ascension-phase-4/chapel-hunter-native.png) | [Chapel](ascension-phase-4/chapel-alchemist-native.png) |

![Five class previews in the existing class selection](ascension-phase-4/class-selection.png)

The first capture set showed dark cloth and armor losing their silhouettes against the Chapel floor. The native mantle material now applies a cool minimum fill while retaining directional light and emissive details. The courtyard remains dim. The [nave](ascension-phase-4/chapel-nave-native.png) and [Greatwood perspective](ascension-phase-4/greatwood-perspective-native.png) frames show the Knight's silhouette under different lighting and cameras. Each sprite uses the same foot anchor in the native and software views.

The [terminal Chapel frame](ascension-phase-4/chapel-terminal.png) replays the game's 160×50 ANSI output from the same fixture. The software lighting at this spawn is dark enough to suppress most armor detail. The terminal release passed Windows ConPTY playback with bundled art at 120×40, 160×50, and 200×60. Each run loaded a Knight checkpoint, opened pause, restored the alternate screen and exited cleanly. Dedicated terminal emulator and multi-platform presentation checks remain open.

The Windows GPU release loaded the bundled assets from an isolated installation-shaped folder and presented the native Keep. The window successfully resized from 1280×800 to 1009×682, minimized and restored, entered 1536×864 borderless fullscreen and returned to windowed mode. Opening and closing the map after each change confirmed that native presentation resumed.

## Phase 5 lighting

The 1280×800 comparison captures use the same Chapel scene, player position, aim and UI. The High capture shows shadows from the arches, pews and Knight, airborne dust, and reflected light on wet flagstones. Low keeps the contact shadows and base haze. The wet stone retains the underlying tiles so it reads as part of the floor.

| Before lighting update | Phase 5 High | Phase 5 Low |
|---|---|---|
| [Phase 4 nave](ascension-phase-4/chapel-nave-native.png) | [High nave](ascension-phase-5/chapel-nave-native.png) | [Low nave](ascension-phase-5/chapel-nave-low.png) |

The Greatwood fixture shows the same shadow direction during the perspective transition and root warning. The weak points and warning remain visible against the floor, and the UI composites above the depth-dependent effects. The offscreen checks also compare floor pixels with and without a wall and verify that steady point lights reuse their occlusion rows. [Perspective transition](ascension-phase-5/greatwood-transition-native.png) · [Root warning](ascension-phase-5/greatwood-telegraph-native.png)

The optimized terminal release passed Windows ConPTY playback at 120×40, 160×50 and 200×60. The smoke fixture loaded the Keep, opened pause, restored the alternate screen and exited cleanly at each size. Dedicated terminal emulator and non-Windows display checks remain open.

The optimized GPU release presented the native Keep after resize, minimize and restore, fullscreen, and return to windowed mode. Opening and closing the map after each display change verified the transition to the overlay renderer and back to native lighting.

## Phase 6 regional scenery

The native comparison uses actual 1280×800 framebuffer readbacks from the regional gameplay fixtures. The terminal images replay the corresponding game's ANSI output at 160×50 using 8×16 cells. The Phase 0 reference frames use earlier camera positions. Compare region identity, path contrast, prop scale and character visibility across each row.

| Region | Phase 0 reference | Phase 6 native GPU | Phase 6 terminal |
|---|---|---|---|
| Ashen Colosseum | [Before](ascension-baseline/captures/ashen-colosseum.png) | [Native](ascension-phase-6/ashen-colosseum-native.png) | [Terminal](ascension-phase-6/ashen-colosseum-terminal.png) |
| Desecrated Chapel | [Before](ascension-baseline/captures/desecrated-chapel.png) | [Native](ascension-phase-6/desecrated-chapel-native.png) | [Terminal](ascension-phase-6/desecrated-chapel-terminal.png) |
| Autumnal Woods | [Before](ascension-baseline/captures/autumnal-woods.png) | [Native](ascension-phase-6/autumnal-woods-native.png) | [Terminal](ascension-phase-6/autumnal-woods-terminal.png) |
| Gloomwood Deep | [Before](ascension-baseline/captures/gloomwood-deep.png) | [Native](ascension-phase-6/gloomwood-deep-native.png) | [Terminal](ascension-phase-6/gloomwood-deep-terminal.png) |
| Dread Keep | [Before](ascension-baseline/captures/dread-keep.png) | [Native](ascension-phase-6/dread-keep-native.png) | [Terminal](ascension-phase-6/dread-keep-terminal.png) |

The Colosseum fixtures show the stations around the central ring. Chapel and both woods fixtures show the contrast between marked routes and nearby scenery. The Keep encounter capture shows the layered ramparts and crimson banners from the boss perspective while the arena floor remains visible. [Greatwood perspective](ascension-phase-6/greatwood-perspective-native.png)

The final review checked the Autumn canopy against nearby skeletons, the Gloomwood pool against the trail, and the Chapel altar against the nave opening. In the terminal frames, deep shadows compress foliage and masonry detail while the path edges and emissive accents remain visible.

The terminal release validated the bundled mantle art and passed Windows ConPTY playback at 120×40, 160×50, and 200×60. The route, checkpoint, boss timing, and projection suites passed. The five-region GPU fixture verified both presentations for each room.

The optimized GPU release passed live Windows display checks in Dread Keep and Gloomwood Deep. Both recovered after a resize from 1280×800 to 1009×682, minimize and restore, fullscreen at 1536×864, and return to windowed mode. Each display change was followed by opening and closing the map to verify native scene recovery. Dedicated terminal emulators and non-Windows displays remain open.

To regenerate the regional GPU frames and ANSI streams from the gameplay fixture, run this from PowerShell in the repository root.

```powershell
$env:ATROCITUS_ASCENSION_REGION_CAPTURE_DIR = 'target/ascension-region-captures'
cargo test --features gpu every_existing_region_submits_native_scenery_and_renders_in_terminal -- --nocapture
```
## Phase 7 interface

The current views use the game’s scene render methods on a 1280×720 sRGB GPU target. The fixture supplies the inventory and discovery state. The title shows the active slot in the capture environment. The terminal frames replay the game’s 160×50 ANSI output.

| View | Phase 0 reference | Phase 7 GPU | Phase 7 terminal |
|---|---|---|---|
| Title | [Before](ascension-baseline/captures/title-menu.png) | [Title](ascension-phase-7/title.png) | [Terminal](ascension-phase-7/title-terminal.png) |
| Mantle selection | [Before](ascension-baseline/captures/class-select.png) | [Mantles](ascension-phase-7/classes.png) | [Terminal](ascension-phase-7/classes-terminal.png) |
| Adventurer’s pack | [Before](ascension-baseline/captures/backpack.png) | [Pack](ascension-phase-7/backpack.png) | [Terminal](ascension-phase-7/backpack-terminal.png) |
| Area map | [Before](ascension-baseline/captures/map.png) | [Map](ascension-phase-7/map.png) | |
| World routes | | [Routes](ascension-phase-7/world-routes.png) | |
| Firekeeper dialogue | [Before](ascension-baseline/captures/firekeeper-dialogue.png) | [Dialogue](ascension-phase-7/dialogue.png) | |
| Forgemaster | [Before](ascension-baseline/captures/blacksmith.png) | [Forge](ascension-phase-7/forge.png) | |
| Morgana | [Before](ascension-baseline/captures/witch-shop.png) | [Shop](ascension-phase-7/witch.png) | |
| Settings | [Before](ascension-baseline/captures/settings.png) | [Settings](ascension-phase-7/settings.png) | |

The capture review checked contrast, body type, headings, shop and inventory labels, and portrait and mantle apertures. The final captures use thicker panel headings and high-contrast control legends over the Colosseum. The title was also rendered at 1920×1080, 2560×1440, and 1920×800. [Ultrawide title](ascension-phase-7/title-1920x800.png)

The optimized terminal release passed Windows ConPTY playback at 120×40, 160×50, and 200×60. Each run opened Settings, visited Graphics and Assistance, continued into Dread Keep, opened the pack and map, paused, and returned to the title. TrueColor output and alternate-screen restoration were observed in all three runs.

The optimized GPU release opened Dread Keep through the title menu’s Continue button using mouse input. The Dread Keep and Gloomwood Deep probes opened and closed the map after resizing, minimizing and restoring, entering fullscreen, and returning to windowed mode. Both returned to their native world pass after each display change. Interactive verification used Windows ConPTY and Windows GPU windows. Per-monitor DPI changes and additional terminal emulators remain open.

To regenerate the GPU frames and terminal streams in PowerShell, run the fixture from the repository root.

```powershell
$env:ATROCITUS_ASCENSION_UI_CAPTURE_DIR = 'target/ascension-ui-captures'
cargo test --features gpu interface_draws_real_game_menus_at_native_output_sizes -- --nocapture
```
## Phase 8 combat presentation

The GPU images are 1280×800 readbacks from the Dread Keep renderer. The fixture advances the existing encounter to each attack and captures controlled weak-point and defeat states. The deflection uses the regular player damage resolver. The terminal images replay the corresponding 160×50 ANSI frames.

| Moment | Native GPU | Terminal |
|---|---|---|
| Entrance | [Entrance](ascension-phase-8/entrance-native.png) | |
| Root countdown | [Rising roots](ascension-phase-8/rising-roots-native.png) | [Terminal](ascension-phase-8/rising-roots-terminal.png) |
| Root impact | [Root impact](ascension-phase-8/root-impact-native.png) | |
| Seed pod | [Blighted spores](ascension-phase-8/blighted-spores-native.png) | |
| Active sweep | [Sweeping bough](ascension-phase-8/sweeping-bough-native.png) | [Terminal](ascension-phase-8/sweeping-bough-terminal.png) |
| Stomp | [Root tremor](ascension-phase-8/root-tremor-native.png) | |
| Exposed heart | [Heart](ascension-phase-8/exposed-heart-native.png) | |
| Perfect deflection | [Deflection](ascension-phase-8/perfect-deflect-native.png) | [Terminal](ascension-phase-8/perfect-deflect-terminal.png) |
| Dissolution | [Ash](ascension-phase-8/dissolution-native.png) | [Terminal](ascension-phase-8/dissolution-terminal.png) |

Earlier captures provide the [Phase 5 root warning](ascension-phase-5/greatwood-telegraph-native.png) and [Phase 6 perspective](ascension-phase-6/greatwood-perspective-native.png).

Review of the final frames checked the countdown against the persistent warning outline, the active sweep against the outer edge, the intact growths against burst growths, and readability of the health and attack cues. The revised frames keep the upper crown inside the viewport and the keyboard hint out of the boss bar.

The optimized terminal release validated the mantle assets and passed live Windows ConPTY playback at 120×40, 160×50, and 200×60. Each run continued into Dread Keep, opened the pack and map, paused, and exited through the title with TrueColor and alternate-screen restoration.

The optimized GPU release continued into Dread Keep through the title’s mouse target. Dread Keep and Gloomwood Deep both returned from the map overlay to the native world after resize, minimize and restore, fullscreen, and return to windowed mode.

```powershell
$env:ATROCITUS_ASCENSION_COMBAT_CAPTURE_DIR = 'target/ascension-combat-captures'
cargo test --features gpu combat_effects_render_from_live_encounter_states_in_both_editions -- --nocapture
```


## Phase 9 terminal parity

These 160×50 captures replay the ANSI output of the terminal encoder from controlled Greatwood gameplay states. The same simulation state is rendered at Low in half-block mode and High in quadrant and Braille modes. The encounter fixture asserts the same HUD cells in all three modes during the camera blend and during perspective combat.

| Moment | Half-block | Quadrant | Braille |
|---|---|---|---|
| Early camera blend | | [Entrance](ascension-phase-9/entrance-quadrant.png) | |
| Perspective | [Low](ascension-phase-9/perspective-half.png) | [High](ascension-phase-9/perspective-quadrant.png) | [High](ascension-phase-9/perspective-braille.png) |

The final captures show the Mage's glowing staff and Greatwood's three weak points in every glyph mode. The early camera frame shows the Mage facing the dais. The controls hint uses bright text and a dark backing over the arena floor. The Braille image uses one foreground and one background for each cell.

```powershell
$env:ATROCITUS_ASCENSION_TERMINAL_CAPTURE_DIR = 'target/ascension-phase9/captures'
cargo test --lib keep_transition_preserves_the_same_encounter_hud_in_all_subcell_modes -- --nocapture
```

The optimized Windows terminal release passed live ConPTY checks at 120×40, 160×50, 200×60, 240×40, and 120×70. The probe opened Settings, resumed Dread Keep, opened the pack and map, paused, and exited through the title. TrueColor output, cursor restoration, and alternate-screen restoration were observed. At 160×50 the process displayed the minimum-size warning after a resize to 104×36 and returned to the title after restoring the original size. Separate 160×50 runs passed with explicit half-block, quadrant, and Braille selection at Low. The Braille run emitted Unicode Braille glyphs.

Automated input checks exercised key release and held-key clearing on focus loss. Capability fixtures exercised Windows Terminal, WezTerm, Alacritty, Ghostty, VS Code, iTerm2, Apple Terminal, and a multiplexer environment. Live checks in individual emulator applications remain open.

The asset validator accepted 860 mantle frames and 240 directional clips across the five classes.

The independently built GPU release opened Dread Keep from the title with mouse input. The map overlay and native Keep frame presented after window resizing, minimize and restore, fullscreen, and return to windowed mode. The client area measured 1280×800 initially, 1009×682 after resize, and 1536×864 in fullscreen.

## Phase 10 visual world editor

These 1280×928 GPU readbacks use the same interface and native world passes as the editor window. The fixture paints a bronze tile stroke, undoes and redoes it, then adds a material prism. Both projections show the same draft with collision and light guides. The inspector shows the Knight's east strike on frame two, with the starting-kit normal plate, source pivot and runtime combat bounds.

| Capture | Review |
|---|---|
| [Orthographic Chapel](ascension-phase-10/chapel-orthographic.png) | Painted tile boundaries, geometry, collision footprints and light influence |
| [Perspective Chapel](ascension-phase-10/chapel-perspective.png) | Raised mesh depth, grounded sprites, guide placement and camera picking |
| [Mantle inspector](ascension-phase-10/mantle-inspector.png) | Direction, clip timeline, equipment layer, normal channel and the full strike contour |

The initial review caught clipped status labels and an attack guide clipped at the viewport edge. The final interface wraps the adapter and fits the asset and attack contour together.

The terminal release passed Windows ConPTY checks at 120×40, 160×50, and 200×60. These runs opened Settings, resumed Dread Keep, opened the pack and map, and restored the terminal on exit. The 160×50 run also crossed the minimum-size resize barrier.

To regenerate the three editor captures in PowerShell, run from the repository root.

```powershell
$env:ATROCITUS_ASCENSION_EDITOR_CAPTURE_DIR = Join-Path (Get-Location) 'target/ascension-editor-captures'
cargo test -p atrocitus-editor --features gui editor_viewport_edits_and_gallery_capture_use_the_live_layout -- --nocapture
```

The optimized editor window passed real mouse input on Windows. The probe painted a terrain stroke, undid and redid it, switched projection and diagnostics, exported a new area, and browsed the asset tab after resizing from 1320×900 to 1033×702. The exported RON retained the painted tiles and passed the independent CLI validator. The fixture's runtime save was unchanged.

The optimized GPU game opened Dread Keep through the Continue button and returned from the map to the native world after resize, minimize and restore, fullscreen, and return to windowed mode.

## Colosseum cast and mob sprite redesign

The [sprite proof](sprite-redesign/sprite-poses.png) shows source pixels at integer zoom. The gameplay captures exercise the normal world rendering paths. Native images use 1280?800 GPU readback on Intel Iris Xe with Vulkan. Terminal images replay 160?50 ANSI frames produced by the software renderer.

| Scene | Captures | Review |
|---|---|---|
| Ashen Colosseum | [Native GPU](sprite-redesign/ashen-colosseum-native.png), [terminal](sprite-redesign/ashen-colosseum-terminal.png) | Lantern, hammer and anvil, scarf, and violet cowl distinguish all four NPCs. |
| Desecrated Chapel | [Native GPU](sprite-redesign/desecrated-chapel-native.png) | Red eye pinpoints and cool wing tips separate Carrion Flies from the flagstones. |
| Autumnal Woods | [Native GPU](sprite-redesign/autumnal-woods-native.png) | The archer's standing profile and the sludge's low, cracked vessel read at different heights along the caravan route. |
| Chapel ossuary | [Native GPU](sprite-redesign/chapel-ossuary-native.png), [terminal](sprite-redesign/chapel-ossuary-terminal.png) | Pale rib segments pick out the Corpse Worms on the stone floor. |

The first gameplay captures exposed weak wing and cowl contrast in shadow. The revised sprites concentrate brighter clusters along the wing tips and cowl seams. The archer's health meter now clears its helmet and bow. Automated checks exercise the new pose selection, locked attack facing, NPC foot anchors, and supported terminal Gallery sizes.

To reproduce the native readbacks and ANSI frames, run this from the repository root in PowerShell.

```powershell
$env:ATROCITUS_ASCENSION_REGION_CAPTURE_DIR = Join-Path (Get-Location) 'target/sprite-review'
cargo test -p atrocitus --features gpu every_existing_region_submits_native_scenery_and_renders_in_terminal -- --nocapture
```
