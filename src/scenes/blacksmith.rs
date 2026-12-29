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
use crate::ui::UiCanvas;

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
        Self { class, forge, souls, ..Self::new() }
    }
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
        let width=self.term_cols.saturating_sub(12).min(84);
        let height=self.term_rows.saturating_sub(8).min(22);
        let left=(self.term_cols-width)/2;
        let first=(self.term_rows-height)/2+7;
        let (x,y)=input.mouse_cell;
        let hovered=(left+4..left+width.saturating_sub(2)).contains(&x)
            .then(||y.checked_sub(first)).flatten()
            .filter(|row|row/3<3 && row%3<2);
        if let Some(row)=hovered && (input.mouse_moved || input.mouse_left_just_pressed){self.selected_option=row/3;}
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

    fn render(&self, _fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        let pw = (ui.cols.saturating_sub(12)).min(84);
        let ph = (ui.rows.saturating_sub(8)).min(22);
        let px = (ui.cols.saturating_sub(pw)) / 2;
        let py = (ui.rows.saturating_sub(ph)) / 2;

        let panel_rect = Rect::new(px as i32, py as i32, pw as i32, ph as i32);
        ui.draw_panel(panel_rect, " ⚒ FORGEMASTER VALEN — THE ANVIL ", PanelStyle::double());

        let class_name = if let Some(c) = self.class {
            c.display_name()
        } else {
            "UNARMORED ADVENTURER"
        };

        let bg = Some(Color::rgb(14, 16, 22));
        let quip = match self.selected_tab {
            0 => "“Bring iron and ember. A dull edge only feeds the dirt.”",
            1 => "“Good steel takes the blow so your ribs needn’t argue.”",
            3 => "“Set your pouch down. We’ll make the scraps earn their keep.”",
            _ => "“Chipped, cracked, and blood-soured… hand it over.”",
        };
        ui.print_styled(
            (px + 4) as i32,
            (py + 1) as i32,
            quip,
            Palette::TEXT_MUTED,
            bg,
            false,
            true,
        );

        // Tabs
        let tabs = [" [WEAPON] ", " [ARMOR] ", " [REPAIR] ", " [CRAFT] "];
        let mut tab_col = px + 4;
        let tab_row = py + 3;

        for (idx, &tab) in tabs.iter().enumerate() {
            let is_sel = idx == self.selected_tab;
            let col = if is_sel { Palette::BONFIRE_RED } else { Palette::TEXT_MUTED };
            let tab_bg = if is_sel { Some(Color::rgb(28, 18, 20)) } else { bg };
            if is_sel {
                ui.print_bold(tab_col, tab_row, tab, col, tab_bg);
            } else {
                ui.print(tab_col, tab_row, tab, col, tab_bg);
            }
            tab_col += tab.len() + 2;
        }

        // Active Loadout Info
        let loadout = format!(
            "{class_name}  ·  Power +{}  Guard +{}  ·  {}% durability  ·  {} souls",
            self.forge.power, self.forge.guard, self.forge.durability(), self.souls,
        );
        ui.print(px + 4, py + 5, &crate::ui::layout::truncate_ellipsis(&loadout, pw.saturating_sub(8)), Palette::TEXT_GOLD, bg);

        // Options according to tab
        for (i, recipe) in RECIPES[self.selected_tab]
            .iter()
            .enumerate()
        {
            let opt = recipe.label;
            let req = if recipe.count > 0 {
                format!(
                    "{}× {}  ·  {} souls",
                    recipe.count, recipe.material, recipe.price
                )
            } else {
                format!("{} souls", recipe.price)
            };
            let opt_row = py + 7 + i * 3;
            let is_sel = i == self.selected_option;
            let (prefix, text_col, bold) = if is_sel {
                ("▸ ", Palette::BONFIRE_ORANGE, true)
            } else {
                ("  ", Palette::TEXT_BRIGHT, false)
            };

            let line = format!("{}{}", prefix, opt);
            if bold {
                ui.print_bold(px + 4, opt_row, &line, text_col, bg);
            } else {
                ui.print(px + 4, opt_row, &line, text_col, bg);
            }
            ui.print(px + 8, opt_row + 1, &req, Palette::TEXT_MUTED, bg);
        }

        // Feedback toast
        if let Some((msg, _)) = self.feedback_message {
            let reply = format!("◆ “{}”", msg);
            ui.print_bold(px + 4, py + ph - 3, &reply, Palette::BONFIRE_YELLOW, bg);
        }

        // Footer
        ui.print_centered(
            py + ph + 1,
            "[←/→] Tabs  ·  [↑/↓] Select  ·  [Enter / Click] Confirm  ·  [Esc] Leave",
            Palette::TEXT_MUTED,
            None,
        );
    }
}
