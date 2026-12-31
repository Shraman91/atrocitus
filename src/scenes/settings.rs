use super::{Scene, SceneTransition};
use crate::assets::{palette::Palette, sprites::SpriteBank};
use crate::engine::{
    audio::{SoundCue, play},
    framebuffer::Framebuffer,
    input::{InputState, VirtualKey},
};
use crate::game::settings::{Action, KeyBindings, UserSettings};
use crate::ui::{
    UiCanvas,
    canvas::PanelStyle,
    layout::Rect,
    widgets::{button, meter},
};

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    #[default]
    Audio,
    Graphics,
    Controls,
    Accessibility,
    Interface,
    Assistance,
}

impl Tab {
    const ALL: [Self; 6] = [
        Self::Audio,
        Self::Graphics,
        Self::Controls,
        Self::Accessibility,
        Self::Interface,
        Self::Assistance,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Graphics => "Graphics",
            Self::Controls => "Controls",
            Self::Accessibility => "Accessibility",
            Self::Interface => "Interface",
            Self::Assistance => "Assistance",
        }
    }

    fn labels(self) -> &'static [&'static str] {
        match self {
            Self::Audio => &[
                "Master volume",
                "Effects volume",
                "Ambience volume",
                "Interface volume",
                "Mute",
            ],
            Self::Graphics => &["Bloom"],
            Self::Accessibility => &[
                "Reduced motion",
                "Screen shake",
                "Flash intensity",
                "Colorblind signals",
            ],
            Self::Interface => &["High contrast UI", "Wider HUD meters"],
            Self::Assistance => &["Contextual control hints"],
            Self::Controls => &[],
        }
    }
}

pub(super) struct SettingsScene {
    draft: UserSettings,
    tab: usize,
    selected: usize,
    capture: Option<Action>,
    status: String,
    viewport: (usize, usize),
}

impl Default for SettingsScene {
    fn default() -> Self {
        Self {
            draft: UserSettings::default(),
            tab: 0,
            selected: 0,
            capture: None,
            status: String::new(),
            viewport: (120, 40),
        }
    }
}

fn bounds(cols: usize, rows: usize) -> Rect {
    let width = cols.saturating_sub(8).min(102);
    Rect::from_dims(
        ((cols - width) / 2) as i32,
        (rows.saturating_sub(25) / 2) as i32,
        width,
        25,
    )
}

fn tab_button(panel: Rect, index: usize) -> Rect {
    Rect::new(panel.x + 3 + index as i32 * 16, panel.y + 2, 16, 1)
}

impl SettingsScene {
    fn tab(&self) -> Tab {
        Tab::ALL[self.tab]
    }

    fn count(&self) -> usize {
        if self.tab() == Tab::Controls {
            Action::ALL.len() + 1
        } else {
            self.tab().labels().len()
        }
    }

    fn label(&self, row: usize) -> &'static str {
        if self.tab() == Tab::Controls {
            Action::ALL
                .get(row)
                .map_or("Reset key bindings", |action| action.label())
        } else {
            self.tab().labels()[row]
        }
    }

    fn slider(&self, row: usize) -> Option<f32> {
        let audio = self.draft.audio;
        let display = self.draft.accessibility;
        match (self.tab(), row) {
            (Tab::Audio, 0) => Some(audio.master),
            (Tab::Audio, 1) => Some(audio.sfx),
            (Tab::Audio, 2) => Some(audio.ambience),
            (Tab::Audio, 3) => Some(audio.ui),
            (Tab::Accessibility, 1) => Some(display.screen_shake_scale),
            (Tab::Accessibility, 2) => Some(display.flash_intensity),
            _ => None,
        }
    }

    fn value(&self, row: usize) -> String {
        if let Some(value) = self.slider(row) {
            return format!("{:.0}%", value * 100.0);
        }
        let display = &self.draft.accessibility;
        let on = match (self.tab(), row) {
            (Tab::Audio, _) => self.draft.audio.muted,
            (Tab::Graphics, _) => self.draft.graphics.bloom,
            (Tab::Accessibility, 0) => display.reduced_motion,
            (Tab::Accessibility, _) => display.colorblind_signals,
            (Tab::Interface, 0) => display.high_contrast,
            (Tab::Interface, _) => display.wide_hud,
            (Tab::Assistance, _) => self.draft.assistance.control_hints,
            (Tab::Controls, _) => {
                return Action::ALL.get(row).map_or_else(String::new, |&action| {
                    self.draft.bindings.key(action).label()
                });
            }
        };
        if on { "On".into() } else { "Off".into() }
    }

    fn change(&mut self, direction: f32, confirm: bool) {
        let tab = self.tab();
        let audio = &mut self.draft.audio;
        let display = &mut self.draft.accessibility;
        let step = |value: &mut f32| *value = (*value + direction * 0.1).clamp(0.0, 1.0);
        match (tab, self.selected) {
            (Tab::Audio, 0) => step(&mut audio.master),
            (Tab::Audio, 1) => step(&mut audio.sfx),
            (Tab::Audio, 2) => step(&mut audio.ambience),
            (Tab::Audio, 3) => step(&mut audio.ui),
            (Tab::Audio, _) => audio.muted = !audio.muted,
            (Tab::Graphics, _) => self.draft.graphics.bloom = !self.draft.graphics.bloom,
            (Tab::Accessibility, 0) => display.reduced_motion = !display.reduced_motion,
            (Tab::Accessibility, 1) => step(&mut display.screen_shake_scale),
            (Tab::Accessibility, 2) => step(&mut display.flash_intensity),
            (Tab::Accessibility, _) => display.colorblind_signals = !display.colorblind_signals,
            (Tab::Interface, 0) => display.high_contrast = !display.high_contrast,
            (Tab::Interface, _) => display.wide_hud = !display.wide_hud,
            (Tab::Assistance, _) => {
                self.draft.assistance.control_hints = !self.draft.assistance.control_hints;
            }
            (Tab::Controls, row) if confirm => {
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
    fn on_resize(&mut self, width: usize, height: usize) {
        self.viewport = (width, height / 2);
    }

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
            self.tab = (self.tab + 1) % Tab::ALL.len();
            self.selected = 0;
            self.status.clear();
            play(SoundCue::MenuClick);
            return SceneTransition::None;
        }

        let panel = bounds(self.viewport.0, self.viewport.1);
        let (mx, my) = (input.mouse_cell.0 as i32, input.mouse_cell.1 as i32);
        let count = self.count();
        if input.mouse_left_just_pressed {
            if let Some(tab) =
                (0..Tab::ALL.len()).find(|&index| tab_button(panel, index).contains(mx, my))
            {
                self.tab = tab;
                self.selected = 0;
                self.status.clear();
                return SceneTransition::None;
            }
            if Rect::new(panel.x + 4, panel.y + 19, 24, 1).contains(mx, my) {
                return self.save();
            }
            let rows = Rect::new(panel.x + 4, panel.y + 4, panel.w - 8, count as i32);
            if rows.contains(mx, my) {
                self.selected = (my - rows.y) as usize;
                let direction = if self.slider(self.selected).is_some() && mx < panel.right() - 19 {
                    -1.0
                } else {
                    1.0
                };
                self.change(direction, true);
                return SceneTransition::None;
            }
        }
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
        let rect = bounds(ui.cols, ui.rows);
        let (x, y, width) = (rect.x as usize, rect.y as usize, rect.w as usize);
        let panel = PanelStyle::double();
        let bg = panel.bg_color;
        ui.draw_panel(rect, "Settings", panel);
        for (index, tab) in Tab::ALL.into_iter().enumerate() {
            button(
                ui,
                tab_button(rect, index),
                tab.label(),
                index == self.tab,
                true,
            );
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
            if let Some(value) = self.slider(row) {
                meter(
                    ui,
                    Rect::new(rect.right() - 34, rect.y + 4 + row as i32, 15, 1),
                    value,
                    0.0,
                    Palette::GOLD_TRIM,
                );
            }
            ui.print(
                x + width.saturating_sub(17),
                y + 4 + row,
                &self.value(row),
                color,
                bg,
            );
        }
        button(
            ui,
            Rect::new(rect.x + 4, rect.y + 19, 24, 1),
            "Save settings",
            self.selected == count,
            true,
        );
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
