use super::{Scene, SceneTransition};
use crate::assets::palette::Palette;
use crate::assets::sprites::SpriteBank;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::game::classes::ClassKind;
use crate::game::inventory::ForgeState;
use crate::game::trade::{PackFeedback, RECIPES};
use crate::ui::canvas::PanelStyle;
use crate::ui::layout::Rect;
use crate::ui::{
    UiCanvas,
    widgets::{button, offer, portrait},
    truncate_ellipsis,
};
use crate::engine::postprocess::PostProcessor;

pub struct BlacksmithScene {
    selected_tab: usize,
    selected_option: usize,
    time: f32,
    feedback_message: Option<(&'static str, f32)>,
    term_cols: usize,
    term_rows: usize,
    class: Option<ClassKind>,
    forge: ForgeState,
    souls: u32,
}

impl Default for BlacksmithScene {
    fn default() -> Self {
        Self::new()
    }
}

impl BlacksmithScene {
    pub fn new() -> Self {
        Self {
            selected_tab: 0,
            selected_option: 0,
            time: 0.0,
            feedback_message: None,
            term_cols: 120,
            term_rows: 40,
            class: None,
            forge: ForgeState::default(),
            souls: 0,
        }
    }

    pub fn with_loadout(class: Option<ClassKind>, forge: ForgeState, souls: u32) -> Self {
        Self {
            class,
            forge,
            souls,
            ..Self::new()
        }
    }
}

fn forge_panel(cols: usize, rows: usize) -> Rect {
    let w = cols.saturating_sub(12).min(96);
    let h = rows.saturating_sub(8).min(24);
    Rect::from_dims(((cols - w) / 2) as i32, ((rows - h) / 2) as i32, w, h)
}

fn recipe_rect(panel: Rect, index: usize) -> Rect {
    Rect::new(panel.x + 4, panel.y + 8 + index as i32 * 4, panel.w - 26, 2)
}

fn forge_tab(panel: Rect, index: usize) -> Rect {
    Rect::new(panel.x + 4 + index as i32 * 15, panel.y + 4, 14, 1)
}

impl Scene for BlacksmithScene {
    fn pack_feedback(&mut self, feedback: PackFeedback) {
        self.feedback_message = Some((feedback.message, 2.5));
        self.forge = feedback.inventory.forge;
        self.souls = feedback.souls;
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

        // Tab navigation (A/D, Left/Right)
        if input.just_pressed(VirtualKey::A) || input.just_pressed(VirtualKey::Left) {
            if self.selected_tab > 0 {
                self.selected_tab -= 1;
            } else {
                self.selected_tab = RECIPES.len() - 1;
            }
            self.selected_option = 0;
        }
        if input.just_pressed(VirtualKey::D) || input.just_pressed(VirtualKey::Right) {
            if self.selected_tab + 1 < RECIPES.len() {
                self.selected_tab += 1;
            } else {
                self.selected_tab = 0;
            }
            self.selected_option = 0;
        }

        // Option navigation (W/S, Up/Down)
        if input.just_pressed(VirtualKey::W) || input.just_pressed(VirtualKey::Up) {
            if self.selected_option > 0 {
                self.selected_option -= 1;
            } else {
                self.selected_option = 2;
            }
        }
        if input.just_pressed(VirtualKey::S) || input.just_pressed(VirtualKey::Down) {
            if self.selected_option < 2 {
                self.selected_option += 1;
            } else {
                self.selected_option = 0;
            }
        }

        // Action confirmation
        let panel = forge_panel(self.term_cols, self.term_rows);
        let (x, y) = (input.mouse_cell.0 as i32, input.mouse_cell.1 as i32);
        if input.mouse_left_just_pressed
            && let Some(tab) =
                (0..RECIPES.len()).find(|&index| forge_tab(panel, index).contains(x, y))
        {
            self.selected_tab = tab;
            self.selected_option = 0;
            return SceneTransition::None;
        }
        let hovered = (0..RECIPES[self.selected_tab].len())
            .find(|&index| recipe_rect(panel, index).contains(x, y));
        if let Some(index) = hovered
            && (input.mouse_moved || input.mouse_left_just_pressed)
        {
            self.selected_option = index;
        }
        if input.just_pressed(VirtualKey::Enter)
            || input.just_pressed(VirtualKey::Space)
            || (input.mouse_left_just_pressed && hovered.is_some())
        {
            return SceneTransition::Pack(crate::game::trade::PackAction::Forge(
                self.selected_tab,
                self.selected_option,
            ));
        }

        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        ui.clear();
        PostProcessor::apply_fade(fb, Color::BLACK, 0.48);
        let panel = forge_panel(ui.cols, ui.rows);
        let style = PanelStyle::double();
        let bg = style.bg_color;
        ui.draw_panel(panel, "Forgemaster Valen", style);
        portrait(
            fb,
            ui,
            Rect::new(panel.right() - 19, panel.y + 3, 16, 11),
            crate::assets::portraits::Portrait::Valen.sprite(),
            Palette::BONFIRE_ORANGE,
        );

        let x = (panel.x + 4) as usize;
        let y = panel.y as usize;
        let quip = [
            "“Bring iron and ember. A dull edge only feeds the dirt.”",
            "“Good steel takes the blow so your ribs needn’t argue.”",
            "“Chipped, cracked, and blood-soured… hand it over.”",
            "“Set your pouch down. We’ll make the scraps earn their keep.”",
        ][self.selected_tab];
        ui.print(x, y + 2, quip, Palette::TEXT_MUTED, bg);
        for (index, name) in ["Weapon", "Armor", "Repair", "Craft"]
            .into_iter()
            .enumerate()
        {
            button(
                ui,
                forge_tab(panel, index),
                name,
                index == self.selected_tab,
                true,
            );
        }
        let class = self
            .class
            .as_ref()
            .map_or("Wanderer", ClassKind::display_name);
        let loadout = format!(
            "{class}   ·   Power +{}   Guard +{}   Gear {}%   ·   {} souls",
            self.forge.power,
            self.forge.guard,
            self.forge.durability(),
            self.souls
        );
        ui.print(
            x,
            y + 6,
            &truncate_ellipsis(&loadout, 69),
            Palette::TEXT_GOLD,
            bg,
        );

        for (index, recipe) in RECIPES[self.selected_tab].iter().enumerate() {
            let detail = if recipe.count > 0 {
                format!(
                    "{}× {}   ·   {} souls",
                    recipe.count, recipe.material, recipe.price
                )
            } else {
                format!("{} souls", recipe.price)
            };
            offer(
                ui,
                recipe_rect(panel, index),
                recipe.label,
                &detail,
                index == self.selected_option,
            );
        }

        if let Some((message, _)) = self.feedback_message {
            ui.print_bold(
                x,
                panel.bottom() as usize - 3,
                message,
                Palette::BONFIRE_YELLOW,
                bg,
            );
        } else {
            let selected = &RECIPES[self.selected_tab][self.selected_option];
            let cap = crate::game::trade::REINFORCEMENT_CAP;
            let projection = match self.selected_tab {
                0 => format!(
                    "Power  +{} → +{}",
                    self.forge.power,
                    self.forge.power.saturating_add(selected.strength).min(cap)
                ),
                1 => format!(
                    "Guard  +{} → +{}",
                    self.forge.guard,
                    self.forge.guard.saturating_add(selected.strength).min(cap)
                ),
                2 => format!(
                    "Gear  {}% → {}%",
                    self.forge.durability(),
                    self.forge
                        .durability()
                        .saturating_add(selected.strength)
                        .min(100)
                ),
                _ => format!(
                    "Remaining souls  {}",
                    self.souls.saturating_sub(selected.price)
                ),
            };
            ui.print(
                x,
                panel.bottom() as usize - 3,
                &projection,
                Palette::TEXT_GOLD,
                bg,
            );
        }
        crate::ui::widgets::footer(
            ui,
            panel.bottom() as usize + 1,
            "[←/→] Tabs   [↑/↓] Select   [Enter / Click] Confirm   [Esc] Leave",
        );
    }
}
