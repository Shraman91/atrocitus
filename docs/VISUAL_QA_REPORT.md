# Visual QA report

## Phase 0 baseline

Captured 27 offscreen frames from the game at `fbbbe2f`, using the legacy GPU passes on Intel Iris Xe and Vulkan at 1280×800. These are game-rendered frames from isolated fixtures. The victory fixture uses real item transactions and boss hit resolution. See the [capture directory](ascension-baseline/captures/), with [Chapel](ascension-baseline/captures/desecrated-chapel.png), [Greatwood transition](ascension-baseline/captures/greatwood-approach-frame-85.png), [victory](ascension-baseline/captures/greatwood-victory-fixture.png), and [settings](ascension-baseline/captures/settings.png).

Review cases include bright pools washing out nearby detail, repetitive flagstones, narrow GPU glyphs, crown cropping on the Greatwood approach, and HUD fragments around the map. The terminal and desktop presentation capture sweep, fullscreen and DPI testing, and live performance measurements remain open.
