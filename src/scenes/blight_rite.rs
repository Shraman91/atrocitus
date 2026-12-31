use super::dialogue_ui::{DialogueBoxSpec, draw_dialogue_box, visible_char_count};
use super::{Scene, SceneTransition};
use crate::assets::{palette::Palette, sprites::SpriteBank};
use crate::engine::{
    color::Color,
    framebuffer::Framebuffer,
    input::{InputState, VirtualKey},
    postprocess::PostProcessor,
};
use crate::game::{
    corruption::CorruptionState,
    narrative::{DialogueChoice, DialogueNode, LoreArchive},
    world_graph::WorldState,
};
use crate::ui::{
    UiCanvas,
    canvas::{BorderKind, PanelStyle},
    layout::{Rect, truncate_ellipsis},
};

const ACCENT: Color = Color::rgb(202, 162, 229);
const VISIBLE_CHOICES: usize = 8;

pub(super) struct BlightRiteScene {
    archive: LoreArchive,
    node_id: String,
    world: WorldState,
    corruption: CorruptionState,
    selected: usize,
    time: f32,
}

impl BlightRiteScene {
    pub(super) fn new(world: WorldState, corruption: CorruptionState) -> Self {
        Self {
            archive: LoreArchive::load(),
            node_id: "rite".into(),
            world,
            corruption,
            selected: 0,
            time: 0.0,
        }
    }

    fn node(&self) -> &DialogueNode {
        self.archive
            .node(&self.node_id)
            .expect("validated dialogue node")
    }

    fn choices(&self) -> impl Iterator<Item = &DialogueChoice> {
        self.node()
            .choices
            .iter()
            .filter(|choice| choice.available(&self.world, &self.corruption))
    }
}

impl Scene for BlightRiteScene {
    fn update(&mut self, dt: f32, input: &InputState, _bank: &SpriteBank) -> SceneTransition {
        self.time += dt;
        if input.just_pressed(VirtualKey::Escape) {
            return SceneTransition::Pop;
        }
        let count = self.choices().count();
        if count == 0 {
            return SceneTransition::None;
        }
        if input.just_pressed(VirtualKey::Up) || input.just_pressed(VirtualKey::W) {
            self.selected = (self.selected + count - 1) % count;
        }
        if input.just_pressed(VirtualKey::Down) || input.just_pressed(VirtualKey::S) {
            self.selected = (self.selected + 1) % count;
        }
        if input.just_pressed(VirtualKey::Enter) {
            let choice = self.choices().nth(self.selected).cloned();
            let Some(choice) = choice else {
                return SceneTransition::None;
            };
            if !choice.apply(&mut self.world, &mut self.corruption) {
                return SceneTransition::None;
            }
            if let Some(next_node) = choice.next_node {
                self.node_id = next_node;
                self.selected = 0;
            } else {
                return SceneTransition::BlightRite {
                    world: std::mem::take(&mut self.world),
                    corruption: self.corruption,
                };
            }
        }
        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        ui.clear();
        PostProcessor::apply_fade(fb, Color::BLACK, 0.26);

        let lore = self
            .archive
            .entry(&self.node().lore_id)
            .expect("validated lore reference");
        let text = if let Some(hidden) = lore.hidden_text(&self.corruption) {
            format!("{}\n{hidden}", lore.text)
        } else {
            lore.text.clone()
        };
        let total_chars = visible_char_count(&text);
        let blight = format!(
            "Blight {:.1} · {}",
            self.corruption.level(),
            self.corruption.tier().label()
        );
        draw_dialogue_box(
            ui,
            &DialogueBoxSpec {
                speaker: &lore.title,
                epithet: &blight,
                emblem: "◈",
                accent: ACCENT,
                raw_line: &text,
                chars_revealed: total_chars,
                total_chars,
                page_index: 0,
                page_count: 1,
                prompt: "[↑/↓] Choose   [Enter] Confirm   [Esc] Leave",
                time: self.time,
                border: BorderKind::Double,
                portrait: false,
            },
        );

        let count = self.choices().count();
        let height = count.min(VISIBLE_CHOICES) + 2;
        let width = ui.cols.saturating_sub(8).min(78);
        let x = ui.cols.saturating_sub(width) / 2;
        let y = ui.rows.saturating_sub(14 + height);
        let rect = Rect::from_dims(x as i32, y as i32, width, height);
        ui.draw_panel(rect, "BONFIRE RITE", PanelStyle::double());
        let first = self.selected.saturating_sub(VISIBLE_CHOICES - 1);
        for (i, choice) in self.choices().enumerate().skip(first).take(VISIBLE_CHOICES) {
            let selected = i == self.selected;
            let text = truncate_ellipsis(
                &format!("{} {}", if selected { "›" } else { " " }, choice.label),
                width.saturating_sub(6),
            );
            let color = if selected {
                ACCENT
            } else {
                Palette::TEXT_MUTED
            };
            ui.print(
                x + 3,
                y + 1 + i - first,
                &text,
                color,
                Some(Palette::UI_PANEL_BG),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rite_and_blight_badge_fit_every_supported_grid() {
        let bank = SpriteBank::build();
        let mut corruption = CorruptionState::default();
        corruption.gain(50.0);
        let scene = BlightRiteScene::new(WorldState::default(), corruption);
        for (cols, rows) in [(120, 40), (160, 50), (200, 60)] {
            let mut ui = UiCanvas::new(cols, rows);
            let mut fb = Framebuffer::new(cols, rows * 2);
            let mut player = crate::game::player::Player::new(0.0, 0.0);
            let row_text = |ui: &UiCanvas, row| -> String {
                ui.cells
                    .chunks_exact(cols)
                    .nth(row)
                    .unwrap()
                    .iter()
                    .map(|cell| cell.map_or(' ', |cell| cell.ch))
                    .collect()
            };
            super::super::combat_hud::draw_player(&mut ui, &player, "R");
            assert!(!row_text(&ui, 5).contains("Blight"));
            player.set_corruption(corruption);
            super::super::combat_hud::draw_player(&mut ui, &player, "R");
            assert!(row_text(&ui, 5).contains("Blight 50.0 · Vespered"));

            scene.render(&mut fb, &mut ui, &bank);
            assert!(row_text(&ui, rows - 19).contains("BONFIRE RITE"));
            assert!(row_text(&ui, rows - 12).contains("Blight 50.0 · Vespered"));
            assert!(row_text(&ui, rows - 4).contains("[Enter] Confirm"));
        }
    }
}
