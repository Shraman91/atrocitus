use super::dialogue_ui::{DialogueBoxSpec, draw_dialogue_box, visible_char_count};
use super::{Scene, SceneTransition};
use crate::assets::palette::Palette;
use crate::assets::sprites::SpriteBank;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::engine::postprocess::PostProcessor;
use crate::ui::canvas::BorderKind;
use crate::ui::UiCanvas;

pub struct AdventurerDialogueScene {
    lines: Vec<&'static str>,
    current_line: usize,
    char_timer: f32,
    chars_revealed: usize,
    time: f32,
    reduced_motion: bool,
}

impl Default for AdventurerDialogueScene {
    fn default() -> Self {
        Self::new()
    }
}

impl AdventurerDialogueScene {
    pub fn new() -> Self {
        Self {
            lines: vec![
                "*He drags a flat whetstone along the notch of his blade.*\n“Heh… another hollow dragged in by the moon. Still wearing that look — the one that thinks stone stays quiet.”",
                "“Do you hear the bells? Three cracked tolls for three kings who marched past the {Gate of Trials}. Not one brought back his shadow.”",
                "“That ~coiled sword~ in the sand doesn’t mend you. It just keeps the ash from scattering long enough to hurt all over again.”",
                "“If you’re stubborn enough for the {Dread Keep}, mind the rotted tree perched on the dais — the {Blighted Greatwood}.”",
                "“Three swollen ~rot-sacs~ hold its crust shut. Break them first… and when the floor shudders beneath it, get clear before the roots split stone. Its sweeping bough takes half the ring in one swing.”",
                "*He checks the keen edge with a thumb, then looks away.*\n“Keep your roll sharp, stranger. Don’t trust the witch’s smiles, nor the firekeeper’s silence.”",
            ],
            current_line: 0,
            char_timer: 0.0,
            chars_revealed: 0,
            time: 0.0,
            reduced_motion: false,
        }
    }
}

impl Scene for AdventurerDialogueScene {
    fn set_user_settings(&mut self, settings: &crate::game::settings::UserSettings) {
        self.reduced_motion = settings.accessibility.reduced_motion;
    }

    fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        _bank: &SpriteBank,
    ) -> SceneTransition {
        self.time += dt;

        let total_chars = visible_char_count(self.lines[self.current_line]);
        if self.chars_revealed < total_chars {
            self.char_timer += dt * 40.0;
            self.chars_revealed = (self.char_timer as usize).min(total_chars);
        }

        let wants_advance = input.just_pressed(VirtualKey::Space)
            || input.just_pressed(VirtualKey::Enter)
            || input.action_pressed(crate::game::settings::Action::Interact)
            || input.mouse_left_just_pressed;

        if input.just_pressed(VirtualKey::Escape) {
            return SceneTransition::Pop;
        }

        if wants_advance {
            if self.chars_revealed < total_chars {
                self.chars_revealed = total_chars;
            } else if self.current_line + 1 < self.lines.len() {
                self.current_line += 1;
                self.chars_revealed = 0;
                self.char_timer = 0.0;
            } else {
                return SceneTransition::Pop;
            }
        }

        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        ui.clear();
        let fade = if self.reduced_motion { 1.0 } else { (self.time * 4.0).min(1.0) };
        PostProcessor::apply_fade(fb, Color::BLACK, 0.24 * fade);

        let raw_line = self.lines[self.current_line];
        let total_chars = visible_char_count(raw_line);
        let prompt = if self.chars_revealed < total_chars {
            "[Space / Click] Reveal  \u{00b7}  [Esc] Leave"
        } else if self.current_line + 1 == self.lines.len() {
            "[Space / Click] Part Ways  ·  [Esc] Leave"
        } else {
            "[Space / Click] Continue  ·  [Esc] Leave"
        };

        if let Some(aperture) = draw_dialogue_box(
            ui,
            &DialogueBoxSpec {
                speaker: "UNKNOWN ADVENTURER",
                epithet: "Twice-Fallen Wanderer",
                emblem: "⚔",
                accent: Palette::MAGE_CYAN,
                raw_line,
                chars_revealed: self.chars_revealed,
                total_chars,
                page_index: self.current_line,
                page_count: self.lines.len(),
                prompt,
                time: self.time,
                border: BorderKind::Rounded,
                portrait: true,
            },
        ) {
            crate::ui::widgets::portrait(
                fb,
                ui,
                aperture,
                crate::assets::portraits::Portrait::Adventurer.sprite(),
                Palette::MAGE_CYAN,
            );
        }
    }
}
