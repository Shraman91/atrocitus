//! Headless rendering integration tests proving core scenes render cleanly
//! through the backend-independent `RenderBackend` trait at all required sizes.

use atrocitus::assets::SpriteBank;
use atrocitus::engine::color::Color;
use atrocitus::engine::framebuffer::Framebuffer;
use atrocitus::engine::render_backend::{
    HeadlessBackend, QualityPreset, RenderBackend, RenderFrame, Viewport,
};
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

    for (cols, rows) in [(120, 40), (160, 50), (200, 60)] {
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
