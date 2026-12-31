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
