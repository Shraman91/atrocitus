# Atrocitus — Project Guardrails

- **Terminal Resolution**: Minimum `120x40` (`120x80` logical pixels); always keep layouts and projections working at `120x40`, `160x50`, and `200x60`.
- **Dual-Layer UI**: Never draw opaque `UiCanvas` cells over sprite previews (`GalleryScene`, `ClassSelectScene`); punch out sprite regions with `ui.clear_rect(...)`.
- **UTF-8 Safety**: Use `unicode-width` and character-based slicing (`dialogue_ui::wrap_styled`, `visible_char_count`) for all typewriter dialogue and wrapping — never slice `&str` by byte index.
- **Data Fallbacks**: Keep `data/*.ron` schemas and Rust fallback defaults (`CombatData::default`, `ForestAreaConfig::fallback_default`) synchronized.
- **Boss & Audio Invariants**: Keep `BOSS_PARTS` idle frame 0 matching `GREATWOOD_IDLE`, keep `View::project` and `View::ground` exact inverses across all yaws and blends, and keep all `SoundCue` entries inside `SoundCue::ALL`.
- **Skills**: Project workflows live in `.agents/skills/` (`atrocitus-sprite-authoring`, `atrocitus-boss-encounter`, `atrocitus-perspective-renderer`, `atrocitus-area-builder`, `atrocitus-dialogue-ui`, `atrocitus-verify`).
- **Verification**: Before finishing changes, pass `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo build --release`.
