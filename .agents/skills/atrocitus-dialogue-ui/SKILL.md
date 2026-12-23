---
name: atrocitus-dialogue-ui
description: Write dark-fantasy NPC dialogue and build or adjust terminal UI panels in Atrocitus. Use when editing src/scenes/dialogue_ui.rs, src/scenes/dialogue.rs, src/scenes/adventurer_dialogue.rs, src/scenes/blacksmith.rs, src/scenes/witch_shop.rs, src/ui/canvas.rs, or src/ui/layout.rs.
---

# Atrocitus Dialogue & Terminal UI

## Gothic Dialogue Formatting (`src/scenes/dialogue_ui.rs`)
- Use `draw_dialogue_box` with `DialogueBoxSpec` for multi-beat NPC conversations (`speaker`, `epithet`, `emblem`, `accent`, `border`, beat pips, blinking continue marker).
- Inline markup spans:
  - `{text}` — bold speaker accent (key places, threats, actions)
  - `~text~` — bold golden lore term (Mantle, Ashen One, Dread Keep, rot-sacs)
  - `*text*` — dim whispered stage direction
- **Always slice typewriter reveals by visible character count (`visible_char_count` + `wrap_styled`), never byte index**, so UTF-8 typography (`—`, `…`, `“`, `”`, `·`, `◈`, `✦`) never panics.

## NPC Voices
- **The Veiled Firekeeper** (`Palette::BONFIRE_ORANGE`, `BorderKind::Double`, `✦`): solemn, hushed, poetic, ember imagery.
- **Unknown Adventurer** (`Palette::MAGE_CYAN`, `BorderKind::Rounded`, `⚔`): dry gallows humor, sharp warnings about the Dread Keep and Greatwood.
- **Forgemaster Valen** (`Palette::BONFIRE_RED` / `GOLD_TRIM`, `BorderKind::Double`, `⚒`): terse, gritty, iron-and-ash smithing quips reacting to the active tab.
- **Shady Witch Morgana** (violet `rgb(190, 80, 245)`, `BorderKind::Double`, `☾`): sly, eerie, velvet whispers reacting to the selected ware.

## Layout Guardrails
- Target minimum terminal size `120x40`, and verify layouts at `120x40`, `160x50`, and `200x60`.
- Whenever a sprite renders inside a UI panel (e.g., Gallery, Class Select), punch out the interior with `ui.clear_rect(rect)` so `UiCanvas` never obscures `Framebuffer` graphics.
- Run `cargo test scenes::dialogue_ui::tests` and `cargo test ui::`.
