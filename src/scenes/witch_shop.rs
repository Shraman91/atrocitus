use super::{Scene, SceneTransition};
use crate::assets::palette::Palette;
use crate::assets::sprites::SpriteBank;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::ui::canvas::PanelStyle;
use crate::ui::layout::Rect;
use crate::ui::{
    UiCanvas,
    widgets::{offer, portrait},
};
use crate::engine::postprocess::PostProcessor;

pub struct WitchShopScene {
    selected_idx: usize,
    time: f32,
    feedback_message: Option<(&'static str, f32)>,
    term_cols: usize,
    term_rows: usize,
    souls: u32,
}

impl Default for WitchShopScene {
    fn default() -> Self {
        Self::new()
    }
}

impl WitchShopScene {
    pub fn with_souls(souls: u32) -> Self {
        Self {
            souls,
            ..Self::new()
        }
    }

    pub fn new() -> Self {
        Self {
            selected_idx: 0,
            time: 0.0,
            feedback_message: None,
            term_cols: 120,
            term_rows: 40,
            souls: 0,
        }
    }
}

fn shop_panel(cols: usize, rows: usize) -> Rect {
    let w = (cols.saturating_sub(12)).min(96);
    let h = (rows.saturating_sub(8)).min(21);
    Rect::from_dims(((cols - w) / 2) as i32, ((rows - h) / 2) as i32, w, h)
}

fn ware_rect(panel: Rect, index: usize) -> Rect {
    Rect::new(panel.x + 4, panel.y + 5 + index as i32 * 3, panel.w - 25, 2)
}

impl Scene for WitchShopScene {
    fn pack_feedback(&mut self, feedback: crate::game::trade::PackFeedback) {
        self.souls = feedback.souls;
        let msg = feedback.message;
        self.feedback_message = Some((msg, 2.5));
    }
    fn on_resize(&mut self, w: usize, h: usize) {
        self.term_cols = w;
        self.term_rows = h / 2;
    }

    fn update(&mut self, dt: f32, input: &InputState, _bank: &SpriteBank) -> SceneTransition {
        self.time += dt;

        if let Some((_, ref mut timer)) = self.feedback_message {
            *timer -= dt;
            if *timer <= 0.0 {
                self.feedback_message = None;
            }
        }

        if input.just_pressed(VirtualKey::Escape) {
            return SceneTransition::Pop;
        }

        let num_items = 4;
        if input.just_pressed(VirtualKey::W) || input.just_pressed(VirtualKey::Up) {
            if self.selected_idx > 0 {
                self.selected_idx -= 1;
            } else {
                self.selected_idx = num_items - 1;
            }
        }
        if input.just_pressed(VirtualKey::S) || input.just_pressed(VirtualKey::Down) {
            if self.selected_idx + 1 < num_items {
                self.selected_idx += 1;
            } else {
                self.selected_idx = 0;
            }
        }

        let panel = shop_panel(self.term_cols, self.term_rows);
        let (x, y) = (input.mouse_cell.0 as i32, input.mouse_cell.1 as i32);
        let hovered = (0..num_items).find(|&index| ware_rect(panel, index).contains(x, y));
        if let Some(index) = hovered
            && (input.mouse_moved || input.mouse_left_just_pressed)
        {
            self.selected_idx = index;
        }
        if input.just_pressed(VirtualKey::Enter)
            || input.just_pressed(VirtualKey::Space)
            || (input.mouse_left_just_pressed && hovered.is_some())
        {
            return SceneTransition::Pack(crate::game::trade::PackAction::Buy(self.selected_idx));
        }

        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        ui.clear();
        PostProcessor::apply_fade(fb, Color::BLACK, 0.48);
        let panel = shop_panel(ui.cols, ui.rows);
        let accent = Color::rgb(190, 130, 217);
        let mut style = PanelStyle::double();
        style.border_color = accent.scale(0.59);
        style.title_color = accent;
        ui.draw_panel(panel, "Morgana's wares", style);
        portrait(
            fb,
            ui,
            Rect::new(panel.right() - 18, panel.y + 3, 15, 10),
            crate::assets::portraits::Portrait::Morgana.sprite(),
            accent,
        );

        let x = (panel.x + 4) as usize;
        let y = panel.y as usize;
        let bg = style.bg_color;
        let quip = [
            "“A quiet dart brewed where moonlight never dared climb…”",
            "“Wrap yourself in cinder-breath, and even death blinks.”",
            "“Power remembers what it cost. One drop of blood, darling.”",
            "“Careful with the stopper. It hungers for iron and flesh.”",
        ][self.selected_idx];
        ui.print(x, y + 2, quip, Palette::TEXT_MUTED, bg);
        ui.print_bold(
            x,
            y + 3,
            &format!("◆  {} souls", self.souls),
            Palette::TEXT_GOLD,
            bg,
        );

        for (i, &(name, cost, description)) in crate::game::trade::WARES.iter().enumerate() {
            let status = if self.souls < cost {
                " · Short on souls"
            } else {
                ""
            };
            offer(
                ui,
                ware_rect(panel, i),
                &format!("{name}   ·   {cost} souls{status}"),
                description,
                i == self.selected_idx,
            );
        }
        if let Some((message, _)) = self.feedback_message {
            ui.print_bold(
                x,
                panel.bottom() as usize - 2,
                message,
                Palette::BONFIRE_YELLOW,
                bg,
            );
        }
        crate::ui::widgets::footer(
            ui,
            panel.bottom() as usize + 1,
            "[↑/↓] Browse   [Enter / Click] Barter   [Esc] Leave",
        );
    }
}
