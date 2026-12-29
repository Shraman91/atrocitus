use super::{Scene, SceneTransition};
use crate::assets::{palette::Palette, sprites::SpriteBank};
use crate::engine::{
    framebuffer::Framebuffer,
    input::{InputState, VirtualKey},
};
use crate::game::{
    player::Player,
    progression::{Attribute, Progression},
    trade::{PackAction, PackFeedback},
};
use crate::ui::{UiCanvas, canvas::PanelStyle, layout::Rect};

pub(super) struct ProgressionScene {
    selected: usize,
    progression: Progression,
    souls: u32,
    message: &'static str,
}

impl ProgressionScene {
    pub(super) fn new(player: &Player) -> Self {
        Self {
            selected: 0,
            progression: player.progression(),
            souls: player.souls,
            message: "",
        }
    }
}

impl Scene for ProgressionScene {
    fn pack_feedback(&mut self, feedback: PackFeedback) {
        self.progression = feedback.progression;
        self.souls = feedback.souls;
        self.message = feedback.message;
    }

    fn update(&mut self, _dt: f32, input: &InputState, _bank: &SpriteBank) -> SceneTransition {
        if input.just_pressed(VirtualKey::Escape) {
            return SceneTransition::Pop;
        }
        let count = Attribute::ALL.len();
        if input.just_pressed(VirtualKey::Up) || input.just_pressed(VirtualKey::W) {
            self.selected = (self.selected + count - 1) % count;
        }
        if input.just_pressed(VirtualKey::Down) || input.just_pressed(VirtualKey::S) {
            self.selected = (self.selected + 1) % count;
        }
        if input.just_pressed(VirtualKey::Enter) {
            return SceneTransition::Pack(PackAction::Invest(Attribute::ALL[self.selected]));
        }
        SceneTransition::None
    }

    fn render(&self, _fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        let width = ui.cols.saturating_sub(8).min(68);
        let height = 18;
        let x = ui.cols.saturating_sub(width) / 2;
        let y = ui.rows.saturating_sub(height) / 2;
        let panel = PanelStyle::double();
        let bg = panel.bg_color;
        ui.draw_panel(
            Rect::from_dims(x as i32, y as i32, width, height),
            "ATTRIBUTES",
            panel,
        );
        ui.print(
            x + 4,
            y + 2,
            &format!("{} souls", self.souls),
            Palette::TEXT_GOLD,
            bg,
        );
        for (i, attribute) in Attribute::ALL.into_iter().enumerate() {
            let rank = self.progression.rank(attribute);
            let cost = self
                .progression
                .cost(attribute)
                .map_or_else(|| "Max rank".into(), |cost| format!("{cost} souls"));
            let (marker, ink) = if i == self.selected {
                (">", Palette::TEXT_GOLD)
            } else {
                (" ", Palette::TEXT_BRIGHT)
            };
            let row = y + 4 + i * 2;
            ui.print(
                x + 4,
                row,
                &format!(
                    "{marker} {:<10}  {rank}/{}    {}",
                    attribute.label(),
                    Attribute::CAP,
                    attribute.benefit()
                ),
                ink,
                bg,
            );
            ui.print(x + width.saturating_sub(17), row, &cost, ink, bg);
        }
        ui.print(x + 4, y + 14, self.message, Palette::TEXT_GOLD, bg);
        ui.print_centered(
            y + 16,
            "[↑/↓] Select   [Enter] Invest   [Esc] Back",
            Palette::TEXT_MUTED,
            bg,
        );
    }
}
