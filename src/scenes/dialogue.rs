use super::class_select::ClassSelectScene;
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

pub struct DialogueScene {
    lines: Vec<&'static str>,
    current_line: usize,
    char_timer: f32,
    chars_revealed: usize,
    time: f32,
    letterbox_anim: f32,
    reduced_motion: bool,
}

impl Default for DialogueScene {
    fn default() -> Self {
        Self::new()
    }
}

impl DialogueScene {
    pub fn new() -> Self {
        Self {
            lines: vec![
                "*Her lantern sways; warm ash settles along the hem of her veil.*\n“Rise, ~Ashen One~. The ruined {Colosseum} remembers your tread — even if your bones do not.”",
                "“Listen… no roar climbs the stone tiers now. Only the hush of cold {cinders}, and the low breath of a flame starved for purpose.”",
                "“Beyond the northern {Gate of Trials}, the old wood wakes beneath the ~Dread Keep~. Its roots drink deeply of the forgotten.”",
                "“Bare hands and borrowed rags will not endure what sleeps there. Before the gate yields to you, bind your ash to a ~Mantle~.”",
                "*She tilts the pale lantern toward you, steady and quiet.*\n“Speak the shape of your soul, wanderer. Which {discipline} will you carry into the dark?”",
            ],
            current_line: 0,
            char_timer: 0.0,
            chars_revealed: 0,
            time: 0.0,
            letterbox_anim: 0.0,
            reduced_motion: false,
        }
    }
}

impl Scene for DialogueScene {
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
        if self.reduced_motion {
            self.letterbox_anim = 1.0;
        } else if self.letterbox_anim < 1.0 {
            self.letterbox_anim = (self.letterbox_anim + dt * 3.0).min(1.0);
        }

        let total_chars = visible_char_count(self.lines[self.current_line]);
        if self.chars_revealed < total_chars {
            self.char_timer += dt * 42.0;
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
                return SceneTransition::Swap(Box::new(ClassSelectScene::new()));
            }
        }

        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        ui.clear();
        let w = fb.width as i32;
        let h = fb.height as i32;

        // Cinematic letterbox bars with a faint ember trim line.
        let eased = self.letterbox_anim * self.letterbox_anim * (3.0 - 2.0 * self.letterbox_anim);
        PostProcessor::apply_fade(fb, Color::BLACK, 0.16 * eased);
        let bar_height = (h as f32 * 0.12 * eased).round() as i32;
        fb.draw_rect(0, 0, w, bar_height, Palette::VOID_BLACK, true);
        fb.draw_rect(0, h - bar_height, w, bar_height, Palette::VOID_BLACK, true);
        if bar_height > 2 {
            let trim = Color::rgba(220, 128, 42, (eased * 110.0) as u8);
            fb.draw_line(0, bar_height - 1, w - 1, bar_height - 1, trim);
            fb.draw_line(0, h - bar_height, w - 1, h - bar_height, trim);
        }

        let raw_line = self.lines[self.current_line];
        let total_chars = visible_char_count(raw_line);
        let prompt = if self.chars_revealed < total_chars {
            "[Space / Click] Reveal  \u{00b7}  [Esc] Leave"
        } else if self.current_line + 1 == self.lines.len() {
            "[Space / Click] Claim Mantle  ·  [Esc] Leave"
        } else {
            "[Space / Click] Continue  ·  [Esc] Leave"
        };

        if let Some(aperture) = draw_dialogue_box(
            ui,
            &DialogueBoxSpec {
                speaker: "THE VEILED FIREKEEPER",
                epithet: "Keeper of the Dying Flame",
                emblem: "✦",
                accent: Palette::BONFIRE_ORANGE,
                raw_line,
                chars_revealed: self.chars_revealed,
                total_chars,
                page_index: self.current_line,
                page_count: self.lines.len(),
                prompt,
                time: self.time,
                border: BorderKind::Double,
                portrait: true,
            },
        ) {
            crate::ui::widgets::portrait(
                fb,
                ui,
                aperture,
                crate::assets::portraits::Portrait::Firekeeper.sprite(),
                Palette::BONFIRE_ORANGE,
            );
        }
    }
}
