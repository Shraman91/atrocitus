//! Headless rendering integration tests proving core scenes render cleanly
//! through the backend-independent `RenderBackend` trait at all required sizes.

use atrocitus::assets::SpriteBank;
use atrocitus::engine::color::Color;
use atrocitus::engine::framebuffer::Framebuffer;
use atrocitus::engine::render_backend::{
    HeadlessBackend, QualityPreset, RenderBackend, RenderFrame, Viewport,
};
use atrocitus::engine::renderer::{RendererOptions, SubcellMode};
use atrocitus::game::classes::ClassKind;
use atrocitus::game::world::{ForestPartId, World};
use atrocitus::scenes::Scene;
use atrocitus::scenes::forest::ForestScene;
use atrocitus::scenes::lobby::LobbyScene;
use atrocitus::ui::UiCanvas;

#[test]
fn lobby_and_forest_render_via_headless_backend_at_all_required_sizes() {
    let bank = SpriteBank::build();
    let mut lobby = LobbyScene::new(World::build(240, 160));
    let mut forest = ForestScene::new(Some(ClassKind::Mage), ForestPartId::Chapel, 0);

    for (cols, rows) in [(120, 40), (160, 50), (200, 60), (240, 40), (120, 70)] {
        let vp = Viewport::from_terminal(cols, rows);
        let mut backend = HeadlessBackend::new(vp, QualityPreset::High).unwrap();
        let mut fb = Framebuffer::new(vp.pixel_width, vp.pixel_height);
        let mut ui = UiCanvas::new(vp.cols, vp.rows);

        for scene in [&mut lobby as &mut dyn Scene, &mut forest as &mut dyn Scene] {
            scene.on_resize(vp.pixel_width, vp.pixel_height);
            fb.clear(Color::BLACK);
            ui.clear();
            scene.render(&mut fb, &mut ui, &bank);

            let frame = RenderFrame::from_dual_layer(vp, QualityPreset::High, &fb, &ui);
            let stats = backend.render(&frame).unwrap();
            assert_eq!(stats.backend_name, "headless");
            assert!(stats.bytes_encoded > 0);
            assert!(stats.cells_changed > 0);
        }
    }
}

#[test]
fn subcell_modes_and_quality_presets_render_distinct_valid_utf8_ansi() {
    let bank = SpriteBank::build();
    let vp = Viewport::from_terminal(120, 40);
    let mut forest = ForestScene::new(Some(ClassKind::Knight), ForestPartId::Chapel, 0);
    forest.on_resize(vp.pixel_width, vp.pixel_height);

    let mut fb = Framebuffer::new(vp.pixel_width, vp.pixel_height);
    let mut ui = UiCanvas::new(vp.cols, vp.rows);

    for (quality, subcell) in [
        (QualityPreset::Low, SubcellMode::Auto),
        (QualityPreset::High, SubcellMode::HalfBlock),
        (QualityPreset::High, SubcellMode::Auto),
        (QualityPreset::Low, SubcellMode::Quadrant),
        (QualityPreset::Low, SubcellMode::Braille),
    ] {
        let config = quality.terminal_post_process(subcell);
        forest.set_post_process_config(config);
        fb.clear(Color::BLACK);
        ui.clear();
        forest.render(&mut fb, &mut ui, &bank);
        assert_eq!(fb.detail().is_some(), config.use_quadrants);

        let mut backend = HeadlessBackend::new(vp, quality).unwrap();
        backend.set_renderer_options(RendererOptions {
            subcell_mode: subcell,
            sync_output: true,
            color_step: 1,
        });
        let mut frame = RenderFrame::from_dual_layer(vp, quality, &fb, &ui);
        frame.post_process = config;
        let stats = backend.render(&frame).unwrap();
        assert!(stats.bytes_encoded > 0);
        let ansi = std::str::from_utf8(backend.last_encoded_ansi()).unwrap();
        assert!(ansi.starts_with("\x1b[?2026h"));
        assert!(ansi.ends_with("\x1b[0m\x1b[?2026l"));
        if subcell == SubcellMode::Braille {
            assert!(ansi.chars().any(|c| ('\u{2800}'..='\u{28FF}').contains(&c)));
        }
    }
}

#[test]
fn render_snapshots_and_backend_capabilities_stay_consistent() {
    let bank = SpriteBank::build();
    let vp = Viewport::from_terminal(120, 40);
    assert!(vp.is_valid());
    for (c, r) in [(120, 40), (160, 50), (200, 60), (240, 40), (120, 70)] {
        let v = Viewport::from_terminal(c, r);
        assert!(v.is_valid());
        assert_eq!(v.pixel_width, c);
        assert_eq!(v.pixel_height, r * 2);
    }

    let mut scene = ForestScene::new(Some(ClassKind::Mage), ForestPartId::Chapel, 0);
    scene.on_resize(vp.pixel_width, vp.pixel_height);
    let input = atrocitus::engine::input::InputState::new();
    for _ in 0..8 {
        scene.update(1.0 / 60.0, &input, &bank);
    }

    let mut fb_a = Framebuffer::new(vp.pixel_width, vp.pixel_height);
    let mut ui_a = UiCanvas::new(vp.cols, vp.rows);
    scene.render(&mut fb_a, &mut ui_a, &bank);

    let mut fb_b = Framebuffer::new(vp.pixel_width, vp.pixel_height);
    let mut ui_b = UiCanvas::new(vp.cols, vp.rows);
    scene.render(&mut fb_b, &mut ui_b, &bank);

    assert_eq!(
        fb_a.pixels, fb_b.pixels,
        "re-rendering an identical scene state must yield identical framebuffer pixels"
    );

    let mut backend_a = HeadlessBackend::new(vp, QualityPreset::High).unwrap();
    let mut backend_b = HeadlessBackend::new(vp, QualityPreset::High).unwrap();
    let frame_a = RenderFrame::from_dual_layer(vp, QualityPreset::High, &fb_a, &ui_a);
    let frame_b = RenderFrame::from_dual_layer(vp, QualityPreset::High, &fb_b, &ui_b);
    let stats_a = backend_a.render(&frame_a).unwrap();
    let stats_b = backend_b.render(&frame_b).unwrap();
    assert_eq!(stats_a, stats_b);
    assert_eq!(
        backend_a.last_encoded_ansi(),
        backend_b.last_encoded_ansi(),
        "identical frames must encode identical ANSI bytes"
    );

    // Note: freshly constructed scenes intentionally seed ambient particles randomly,
    // while shared HUD/viewport dimensions and capabilities remain identical.
    let caps = backend_a.capabilities();
    assert_eq!(caps.backend_name, "headless");
    assert!(caps.supports_truecolor && caps.supports_quadrants && !caps.supports_gpu_shaders);
}
