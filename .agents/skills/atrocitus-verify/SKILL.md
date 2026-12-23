---
name: atrocitus-verify
description: Run the standard verification suite for Atrocitus after code, data, sprite, UI, or renderer changes.
---

# Atrocitus Verification Runbook

Run all three checks in order from the repository root (`PowerShell` on Windows — chain with `;` and check `$LASTEXITCODE`):

1. **Tests** (unit + integration, including multi-res `120x40`/`160x50`/`200x60`, boss rig parity, projection inverse, combat, and checkpoint child-process tests):
   ```powershell
   cargo test
   ```
2. **Linting** (zero warnings allowed):
   ```powershell
   cargo clippy --all-targets -- -D warnings
   ```
3. **Release Build** (required for smooth 60 FPS terminal play):
   ```powershell
   cargo build --release
   ```

When touching a specific subsystem, report which targeted tests confirmed it (e.g., `arena::tests`, `dialogue_ui::tests`, `audio::tests`, `enemy_sprites::tests`, `boss_sprites::tests`, `terrain::tests`).
