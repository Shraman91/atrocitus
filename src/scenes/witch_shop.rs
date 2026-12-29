use super::{Scene, SceneTransition};
use crate::assets::palette::Palette;
use crate::assets::sprites::SpriteBank;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::ui::canvas::PanelStyle;
use crate::ui::layout::Rect;
use crate::ui::UiCanvas;

pub struct WitchShopScene {
    selected_idx: usize,
    time: f32,
    feedback_message: Option<(&'static str, f32)>,
    term_cols: usize,
    term_rows: usize,
}

impl Default for WitchShopScene {
    fn default() -> Self {
        Self::new()
    }
}

impl WitchShopScene {
    pub fn new() -> Self {
        Self {
            selected_idx: 0,
            time: 0.0,
            feedback_message: None,
            term_cols: 120,
            term_rows: 40,
        }
    }
}

impl Scene for WitchShopScene {
    fn pack_feedback(&mut self, feedback: crate::game::trade::PackFeedback) {
        let msg = feedback.message;
        self.feedback_message = Some((msg, 2.5));
    }
    fn on_resize(&mut self, w: usize, h: usize) {
        self.term_cols = w;
        self.term_rows = h / 2;
    }

    fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        _bank: &SpriteBank,
    ) -> SceneTransition {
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

        let width=self.term_cols.saturating_sub(12).min(80);
        let height=self.term_rows.saturating_sub(8).min(20);
        let left=(self.term_cols-width)/2;
        let first=(self.term_rows-height)/2+4;
        let (x,y)=input.mouse_cell;
        let hovered=(left+4..left+width.saturating_sub(2)).contains(&x)
            .then(||y.checked_sub(first)).flatten()
            .filter(|row|row/3<4 && row%3<2);
        if let Some(row)=hovered && (input.mouse_moved || input.mouse_left_just_pressed){self.selected_idx=row/3;}
        if input.just_pressed(VirtualKey::Enter)
            || input.just_pressed(VirtualKey::Space)
            || (input.mouse_left_just_pressed && hovered.is_some())
        {
            return SceneTransition::Pack(crate::game::trade::PackAction::Buy(self.selected_idx));
        }

        SceneTransition::None
    }

    fn render(&self, _fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        let pw = (ui.cols.saturating_sub(12)).min(80);
        let ph = (ui.rows.saturating_sub(8)).min(20);
        let px = (ui.cols.saturating_sub(pw)) / 2;
        let py = (ui.rows.saturating_sub(ph)) / 2;

        let panel_rect = Rect::new(px as i32, py as i32, pw as i32, ph as i32);
        let witch_accent = Color::rgb(190, 80, 245);
        let style = PanelStyle {
            border: crate::ui::canvas::BorderKind::Double,
            border_color: witch_accent,
            title_color: witch_accent,
            bg_color: Some(Color::rgb(14, 16, 22)),
        };
        ui.draw_panel(panel_rect, " ☾ SHADY WITCH MORGANA — FORBIDDEN ARCANA ", style);

        let bg = Some(Color::rgb(14, 16, 22));
        let quip = match self.selected_idx {
            0 => "“A quiet dart brewed where moonlight never dared climb…”",
            1 => "“Wrap yourself in cinder-breath, and even death blinks.”",
            2 => "“Power remembers what it cost. One drop of blood, darling.”",
            _ => "“Careful with the stopper — it hungers for iron and flesh.”",
        };
        ui.print_styled((px + 4) as i32, (py + 2) as i32, quip, Color::rgb(186, 162, 206), bg, false, true);

        let items = crate::game::trade::WARES;
        for (i, &(name, cost, desc)) in items.iter().enumerate() {
            let row = py + 4 + i * 3;
            let is_sel = i == self.selected_idx;

            let (prefix, name_col, bold) = if is_sel {
                ("▸ ", witch_accent, true)
            } else {
                ("  ", Palette::TEXT_BRIGHT, false)
            };

            let line = format!("{}{:<26}  ✦ {} souls", prefix, name, cost);
            if bold {
                ui.print_bold(px + 4, row, &line, name_col, bg);
            } else {
                ui.print(px + 4, row, &line, name_col, bg);
            }
            ui.print(px + 8, row + 1, desc, Palette::TEXT_MUTED, bg);
        }

        if let Some((msg, _)) = self.feedback_message {
            let reply = format!("◈ “{}”", msg);
            ui.print_bold(px + 4, py + ph - 2, &reply, Palette::BONFIRE_YELLOW, bg);
        }

        ui.print_centered(
            py + ph + 1,
            "[W/S] Browse  ·  [Enter / Click] Barter  ·  [Esc] Leave",
            Palette::TEXT_MUTED,
            None,
        );
    }
}
