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
        (QualityPreset::High, SubcellMode::Quadrant),
        (QualityPreset::High, SubcellMode::Braille),
    ] {
        forest.set_post_process_config(quality.post_process_config());
        fb.clear(Color::BLACK);
        ui.clear();
        forest.render(&mut fb, &mut ui, &bank);

        let mut backend = HeadlessBackend::new(vp, quality).unwrap();
        backend.set_renderer_options(RendererOptions {
            subcell_mode: subcell,
            sync_output: true,
            color_step: 1,
        });
        let frame = RenderFrame::from_dual_layer(vp, quality, &fb, &ui);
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
