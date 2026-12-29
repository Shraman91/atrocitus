use super::{Scene, SceneTransition};
use crate::assets::{palette::Palette, sprites::SpriteBank};
use crate::engine::{
    audio::{SoundCue, play},
    framebuffer::Framebuffer,
    input::{InputState, VirtualKey},
};
use crate::game::settings::{Action, KeyBindings, UserSettings};
use crate::ui::{UiCanvas, canvas::PanelStyle, layout::Rect};

const TABS: [&str; 3] = ["Audio", "Display", "Controls"];
const AUDIO: [&str; 5] = [
    "Master volume",
    "Effects volume",
    "Ambience volume",
    "Interface volume",
    "Mute",
];
const DISPLAY: [&str; 6] = [
    "Reduced motion",
    "Screen shake",
    "Flash intensity",
    "High contrast UI",
    "Colorblind signals",
    "Wider HUD meters",
];

#[derive(Default)]
pub(super) struct SettingsScene {
    draft: UserSettings,
    tab: usize,
    selected: usize,
    capture: Option<Action>,
    status: String,
}

impl SettingsScene {
    fn count(&self) -> usize {
        match self.tab {
            0 => AUDIO.len(),
            1 => DISPLAY.len(),
            _ => Action::ALL.len() + 1,
        }
    }

    fn label(&self, row: usize) -> &'static str {
        match self.tab {
            0 => AUDIO[row],
            1 => DISPLAY[row],
            _ => Action::ALL
                .get(row)
                .map_or("Reset key bindings", |action| action.label()),
        }
    }

    fn value(&self, row: usize) -> String {
        let audio = &self.draft.audio;
        let display = &self.draft.accessibility;
        let percent = |value: f32| format!("{:.0}%", value * 100.0);
        let toggle = |value| String::from(if value { "On" } else { "Off" });
        match (self.tab, row) {
            (0, 0) => percent(audio.master),
            (0, 1) => percent(audio.sfx),
            (0, 2) => percent(audio.ambience),
            (0, 3) => percent(audio.ui),
            (0, _) => toggle(audio.muted),
            (1, 0) => toggle(display.reduced_motion),
            (1, 1) => percent(display.screen_shake_scale),
            (1, 2) => percent(display.flash_intensity),
            (1, 3) => toggle(display.high_contrast),
            (1, 4) => toggle(display.colorblind_signals),
            (1, _) => toggle(display.wide_hud),
            _ => Action::ALL.get(row).map_or_else(String::new, |&action| {
                self.draft.bindings.key(action).label()
            }),
        }
    }

    fn change(&mut self, direction: f32, confirm: bool) {
        let audio = &mut self.draft.audio;
        let display = &mut self.draft.accessibility;
        let step = |value: &mut f32| *value = (*value + direction * 0.1).clamp(0.0, 1.0);
        match (self.tab, self.selected) {
            (0, 0) => step(&mut audio.master),
            (0, 1) => step(&mut audio.sfx),
            (0, 2) => step(&mut audio.ambience),
            (0, 3) => step(&mut audio.ui),
            (0, _) => audio.muted = !audio.muted,
            (1, 0) => display.reduced_motion = !display.reduced_motion,
            (1, 1) => step(&mut display.screen_shake_scale),
            (1, 2) => step(&mut display.flash_intensity),
            (1, 3) => display.high_contrast = !display.high_contrast,
            (1, 4) => display.colorblind_signals = !display.colorblind_signals,
            (1, _) => display.wide_hud = !display.wide_hud,
            (_, row) if confirm => {
                if let Some(&action) = Action::ALL.get(row) {
                    self.capture = Some(action);
                    self.status = format!("Press a key for {}. Esc cancels.", action.label());
                } else {
                    self.draft.bindings = KeyBindings::default();
                    self.status = "Default bindings restored. Save to apply.".into();
                }
            }
            _ => {}
        }
    }

    fn save(&mut self) -> SceneTransition {
        self.draft.normalize();
        match self.draft.try_save() {
            Ok(()) => SceneTransition::ApplySettings(self.draft.clone()),
            Err(error) => {
                self.status = format!("Settings could not be saved. {error}");
                SceneTransition::None
            }
        }
    }
}

impl Scene for SettingsScene {
    fn set_user_settings(&mut self, settings: &UserSettings) {
        self.draft = settings.clone();
    }

    fn update(&mut self, _dt: f32, input: &InputState, _bank: &SpriteBank) -> SceneTransition {
        if let Some(action) = self.capture {
            if input.just_pressed(VirtualKey::Escape) {
                self.capture = None;
                self.status.clear();
            } else if let Some(key) = input.pressed_binding() {
                match self.draft.bindings.rebind(action, key) {
                    Ok(()) => {
                        self.capture = None;
                        self.status = format!("{} bound to {}.", action.label(), key.label());
                    }
                    Err(conflict) => {
                        self.status = format!(
                            "{} is already used by {conflict}. Choose another key.",
                            key.label()
                        );
                    }
                }
            } else if input.any_key_just_pressed {
                self.status = "Choose a letter, number, Space, Shift or Tab. Esc cancels.".into();
            }
            return SceneTransition::None;
        }
        if input.just_pressed(VirtualKey::Escape) {
            return SceneTransition::Pop;
        }
        if input.just_pressed(VirtualKey::Tab) {
            self.tab = (self.tab + 1) % TABS.len();
            self.selected = 0;
            self.status.clear();
            play(SoundCue::MenuClick);
            return SceneTransition::None;
        }

        let count = self.count();
        if input.just_pressed(VirtualKey::Up) || input.just_pressed(VirtualKey::W) {
            self.selected = (self.selected + count) % (count + 1);
        }
        if input.just_pressed(VirtualKey::Down) || input.just_pressed(VirtualKey::S) {
            self.selected = (self.selected + 1) % (count + 1);
        }
        let confirm = input.just_pressed(VirtualKey::Enter);
        if self.selected == count {
            if confirm {
                return self.save();
            }
        } else if confirm || input.just_pressed(VirtualKey::Right) {
            self.change(1.0, confirm);
        } else if input.just_pressed(VirtualKey::Left) {
            self.change(-1.0, false);
        }
        SceneTransition::None
    }

    fn render(&self, _fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        let width = ui.cols.saturating_sub(8).min(78);
        let height = 25;
        let x = ui.cols.saturating_sub(width) / 2;
        let y = ui.rows.saturating_sub(height) / 2;
        let panel = PanelStyle::double();
        let bg = panel.bg_color;
        ui.draw_panel(
            Rect::from_dims(x as i32, y as i32, width, height),
            "SETTINGS",
            panel,
        );
        for (index, tab) in TABS.iter().enumerate() {
            let label = if index == self.tab {
                format!("[{tab}]")
            } else {
                format!(" {tab} ")
            };
            let color = if index == self.tab {
                Palette::TEXT_GOLD
            } else {
                Palette::TEXT_MUTED
            };
            ui.print(x + 4 + index * 16, y + 2, &label, color, bg);
        }
        let count = self.count();
        for row in 0..count {
            let selected = self.selected == row;
            let color = if selected {
                Palette::TEXT_GOLD
            } else {
                Palette::TEXT_BRIGHT
            };
            let marker = if selected { "> " } else { "  " };
            ui.print(
                x + 4,
                y + 4 + row,
                &format!("{marker}{}", self.label(row)),
                color,
                bg,
            );
            ui.print(
                x + width.saturating_sub(17),
                y + 4 + row,
                &self.value(row),
                color,
                bg,
            );
        }
        let save = if self.selected == count {
            "> Save settings"
        } else {
            "  Save settings"
        };
        ui.print_bold(x + 4, y + 19, save, Palette::TEXT_GOLD, bg);
        let status = crate::ui::layout::truncate_ellipsis(&self.status, width.saturating_sub(8));
        ui.print(x + 4, y + 21, &status, Palette::TEXT_BRIGHT, bg);
        ui.print_centered(
            y + 23,
            "[Tab] Section   [↑/↓] Select   [←/→] Adjust   [Enter] Confirm   [Esc] Cancel",
            Palette::TEXT_MUTED,
            bg,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::player::Player;
    use crate::scenes::progression::ProgressionScene;

    #[test]
    fn menus_fit_all_supported_grids_and_controls_capture_with_the_keyboard() {
        let bank = SpriteBank::build();
        let mut scene = SettingsScene::default();
        let press = |key| {
            let mut input = InputState::new();
            input.press_key_for_test(key);
            input
        };
        for _ in 0..2 {
            scene.update(0.0, &press(VirtualKey::Tab), &bank);
        }
        for _ in 0..4 {
            scene.update(0.0, &press(VirtualKey::Down), &bank);
        }
        scene.update(0.0, &press(VirtualKey::Enter), &bank);
        assert_eq!(scene.capture, Some(Action::Roll));
        scene.update(0.0, &press(VirtualKey::E), &bank);
        assert_eq!(scene.capture, Some(Action::Roll));
        scene.update(0.0, &press(VirtualKey::Char('q')), &bank);
        assert_eq!(scene.capture, None);
        assert_eq!(
            scene.draft.bindings.key(Action::Roll),
            VirtualKey::Char('q')
        );

        let player = Player::new(0.0, 0.0);
        let mut progression = ProgressionScene::new(&player);
        assert!(matches!(
            progression.update(0.0, &press(VirtualKey::Enter), &bank),
            SceneTransition::Pack(crate::game::trade::PackAction::Invest(
                crate::game::progression::Attribute::Vitality
            ))
        ));
        let contains = |ui: &UiCanvas, text: &str| {
            ui.cells.chunks_exact(ui.cols).any(|row| {
                row.iter()
                    .map(|cell| cell.map_or(' ', |cell| cell.ch))
                    .collect::<String>()
                    .contains(text)
            })
        };
        for (cols, rows) in [(120, 40), (160, 50), (200, 60)] {
            let mut ui = UiCanvas::new(cols, rows);
            let mut fb = Framebuffer::new(cols, rows * 2);
            scene.render(&mut fb, &mut ui, &bank);
            assert!(contains(&ui, "Reset key bindings"));
            assert!(contains(&ui, "Save settings"));
            assert!(contains(&ui, "[Esc] Cancel"));
            ui.clear();
            progression.render(&mut fb, &mut ui, &bank);
            assert!(contains(&ui, "Vitality"));
            assert!(contains(&ui, "+10 max posture"));
            assert!(contains(&ui, "[Enter] Invest"));
        }
    }
}
