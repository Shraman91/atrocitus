# Project Ascension progress

## Phase 0 — Repository audit and visual specification

Complete. Audited pre-Ascension commit `fbbbe2f`, checked the engineering guide against the live call sites, captured the 27-frame offscreen GPU baseline, measured terminal CPU and legacy GPU costs, and recorded acceptance gates. Windows verification passed 116 default and 120 GPU-feature workspace tests. The default and GPU check, Clippy, and game release builds passed. Existing formatting drift affects 65 files. Interactive presentation checks remain open as detailed in the [visual QA report](VISUAL_QA_REPORT.md).

## Phase 1 — Native GPU render architecture

Approved. The [plan](ASCENSION_PLAN.md) starts with the Desecrated Chapel using resident baseline textures, instanced sprites, and depth. Legacy GPU and terminal remain available. Start Phase 2 after the owner reviews the Phase 1 results.
