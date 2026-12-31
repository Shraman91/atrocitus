use super::loading::LoadingScene;
use super::settings::SettingsScene;
use super::{Scene, SceneTransition};
use crate::assets::palette::Palette;
use crate::assets::sprites::SpriteBank;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::game::classes::SaveData;
use crate::game::save::{LoadOutcome, SAVE_SLOT_COUNT, active_slot, select_slot};
use crate::game::settings::{AccessibilitySettings, UserSettings};
use crate::ui::UiCanvas;
use crate::ui::{Rect, widgets::button};
use rand::RngExt;

fn menu_rect(cols: usize, rows: usize, index: usize) -> Rect {
    Rect::new(
        (cols as i32 - 34) / 2,
        (rows / 2 + 2 + index * 2) as i32,
        34,
        1,
    )
}

fn ruined_skyline(x: f32, height: f32, phase: f32) -> (i32, bool) {
    let band = ((x + phase) * 0.083).floor();
    let position = ((x + phase) * 0.083).rem_euclid(1.0);
    let width = 0.17 + (band * 7.71).sin().abs() * 0.08;
    let offset = (position - 0.5).abs();
    let tower = offset < width;
    let spire = (1.0 - offset / width).max(0.0);
    let crest = height - (band * 2.44).sin().abs() * 8.0;
    let top = if tower {
        crest - 8.0 - spire * spire * 10.0
    } else {
        height + 2.0 + (band * 1.39).cos() * 6.0
    };
    (top.round() as i32, tower && offset < width * 0.28)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TitleState {
    PressAnyKey,
    Menu,
    ConfirmNew,
}

pub struct TitleScene {
    state: TitleState,
    has_save: bool,
    unreadable_save: bool,
    error: String,
    accessibility: AccessibilitySettings,
    selected_item: usize,
    time: f32,
    embers: Vec<(f32, f32, f32, f32, f32)>, // (x, y, vx, vy, life)
    term_cols: usize,
    term_rows: usize,
}

impl Default for TitleScene {
    fn default() -> Self {
        Self::new()
    }
}

impl TitleScene {
    pub fn new() -> Self {
        let mut embers = Vec::with_capacity(60);
        let mut rng = rand::rng();
        for _ in 0..50 {
            embers.push((
                rng.random_range(0.0..140.0),
                rng.random_range(0.0..90.0),
                rng.random_range(-2.0..2.0),
                rng.random_range(-10.0..-4.0),
                rng.random_range(0.5..3.0),
            ));
        }

        let mut scene = Self {
            has_save: false,
            unreadable_save: false,
            error: String::new(),
            accessibility: AccessibilitySettings::default(),
            state: TitleState::PressAnyKey,
            selected_item: 0,
            time: 0.0,
            embers,
            term_cols: 120,
            term_rows: 40,
        };
        scene.refresh_slot();
        scene
    }

    fn refresh_slot(&mut self) {
        let outcome = SaveData::load_outcome();
        self.unreadable_save = matches!(outcome, LoadOutcome::Corrupt(_));
        self.has_save = outcome.into_option().is_some_and(|save| {
            save.chosen_class.is_some() || save.souls.is_some() || save.forest_progress
        });
        self.error.clear();
    }

    fn activate(&mut self) -> SceneTransition {
        match self.selected_item {
            0 if self.has_save || self.unreadable_save => self.state = TitleState::ConfirmNew,
            0 => return SceneTransition::Switch(Box::new(LoadingScene::new())),
            1 if self.has_save => return SceneTransition::Switch(Box::new(LoadingScene::new())),
            2 => return SceneTransition::Push(Box::new(SettingsScene::default())),
            3 => return SceneTransition::Quit,
            _ => {}
        }
        SceneTransition::None
    }
}

impl Scene for TitleScene {
    fn set_user_settings(&mut self, settings: &UserSettings) {
        self.accessibility = settings.accessibility;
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
        let dt = if self.accessibility.reduced_motion { 0.0 } else { dt };
        self.time += dt;

        // Update ember particles
        let mut rng = rand::rng();
        for ember in &mut self.embers {
            ember.4 -= dt;
            if ember.4 <= 0.0 {
                ember.0 = rng.random_range(0.0..self.term_cols as f32);
                ember.1 = (self.term_rows * 2).saturating_sub(4) as f32;
                ember.2 = rng.random_range(-2.0..2.0);
                ember.3 = rng.random_range(-12.0..-4.0);
                ember.4 = rng.random_range(2.0..4.0);
            } else {
                ember.0 += ember.2 * dt;
                ember.1 += ember.3 * dt;
                ember.0 += ((ember.1 * 0.1).sin() * 2.0) * dt;
            }
        }

        match self.state {
            TitleState::PressAnyKey => {
                if input.just_pressed(VirtualKey::Enter)
                    || input.just_pressed(VirtualKey::Space)
                    || input.mouse_left_just_pressed
                    || input.any_key_just_pressed
                {
                    self.state = TitleState::Menu;
                }
            }
            TitleState::Menu => {
                let slot = active_slot();
                let next_slot = if input.just_pressed(VirtualKey::Left) || input.just_pressed(VirtualKey::A) {
                    (slot + SAVE_SLOT_COUNT - 1) % SAVE_SLOT_COUNT
                } else if input.just_pressed(VirtualKey::Right) || input.just_pressed(VirtualKey::D) {
                    (slot + 1) % SAVE_SLOT_COUNT
                } else {
                    slot
                };
                if next_slot != slot && select_slot(next_slot) {
                    self.refresh_slot();
                }
                // Keyboard Navigation
                if input.just_pressed(VirtualKey::W) || input.just_pressed(VirtualKey::Up) {
                    if self.selected_item > 0 {
                        self.selected_item -= 1;
                    } else {
                        self.selected_item = 3;
                    }
                }
                if input.just_pressed(VirtualKey::S) || input.just_pressed(VirtualKey::Down) {
                    if self.selected_item < 3 {
                        self.selected_item += 1;
                    } else {
                        self.selected_item = 0;
                    }
                }

                // Mouse Navigation
                for i in 0..4 {
                    let target = menu_rect(self.term_cols, self.term_rows, i);
                    if target.contains(input.mouse_cell.0 as i32, input.mouse_cell.1 as i32)
                        && (input.mouse_moved || input.mouse_left_just_pressed)
                    {
                        self.selected_item = i;
                        if input.mouse_left_just_pressed {
                            return self.activate();
                        }
                    }
                }

                if input.just_pressed(VirtualKey::Enter) || input.just_pressed(VirtualKey::Space) {
                    return self.activate();
                }
            }
            TitleState::ConfirmNew => {
                if input.just_pressed(VirtualKey::Escape) {
                    self.state = TitleState::Menu;
                    self.error.clear();
                }
                if self.state == TitleState::ConfirmNew && input.just_pressed(VirtualKey::Enter) {
                    match SaveData::default().try_save() {
                        Ok(()) => return SceneTransition::Switch(Box::new(LoadingScene::new())),
                        Err(error) => self.error = format!("Could not reset slot. {error}"),
                    }
                }
            }
        }

        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        // Deep background gradient
        fb.draw_gradient_v(0, 0, fb.width as i32, fb.height as i32, Palette::VOID_BLACK, Palette::DEEP_NIGHT);

        // Successive silhouettes of a ruined cloister fade into the ash.
        for x in 0..fb.width {
            for (scale, level, drift, wall, mullion) in [
                (
                    0.78,
                    0.63,
                    self.time * 0.6,
                    Color::rgb(23, 29, 40),
                    Color::rgb(35, 40, 50),
                ),
                (
                    0.50,
                    0.79,
                    25.0 - self.time * 1.3,
                    Color::rgb(10, 13, 20),
                    Color::rgb(51, 40, 34),
                ),
            ] {
                let (top, window) =
                    ruined_skyline(x as f32 * scale, fb.height as f32 * level, drift);
                for y in top..fb.height as i32 {
                    let slit = window && y > top + 10 && y < top + 15;
                    fb.set_pixel(x as i32, y, if slit { mullion } else { wall });
                }
            }
        }

        // Rose-window ribs and parallax fog above the ruins.
        let center = fb.width as f32 * 0.5;
        let rose_y = fb.height as f32 * 0.26;
        let radius = fb.height as f32 * 0.19;
        for y in 0..fb.height {
            for x in 0..fb.width {
                let dx = (x as f32 - center) * 1.23;
                let dy = y as f32 - rose_y;
                let r = dx.hypot(dy) / radius;
                if r < 1.4 {
                    let angle = dy.atan2(dx);
                    let petal = 0.51 + 0.29 * (angle * 8.0).cos();
                    let tracery = (r - 0.91).abs() < 0.038 || (r - petal).abs() < 0.043;
                    let ink = if tracery {
                        Color::rgb(57, 61, 68)
                    } else {
                        Color::rgb(35, 43, 52)
                    };
                    fb.set_pixel_add(x as i32, y as i32, ink.scale((1.0 - r / 1.4).powi(2)));
                }
                let mist_y = 0.72 + (x as f32 * 0.053 - self.time * 0.5).sin() * 0.055;
                let mist = (1.0 - (y as f32 / fb.height as f32 - mist_y).abs() * 8.8).max(0.0);
                if mist > 0.0 {
                    fb.set_pixel_add(x as i32, y as i32, Color::rgb(10, 13, 17).scale(mist));
                }
            }
        }

        // Draw floating glowing embers
        for ember in &self.embers {
            let ex = ember.0.round() as i32;
            let ey = ember.1.round() as i32;
            let alpha = (ember.4 / 3.0).clamp(0.0, 1.0);
            let col = if ember.4 > 2.0 {
                Palette::BONFIRE_YELLOW.scale(alpha)
            } else if ember.4 > 1.0 {
                Palette::BONFIRE_ORANGE.scale(alpha)
            } else {
                Palette::BONFIRE_RED.scale(alpha)
            };
            fb.set_pixel_add(ex, ey, col);
        }

        // Centered stylized block logo fitting within 60% of terminal width
        let logo_lines = [
            "▄▀█  ▀█▀  █▀▄  ▄▀▄  ▄▀▀  █  ▀█▀  █ █  ▄▀▀",
            "█▀█   █   █▀▄  █ █  █    █   █   █ █  ▀▀▄",
            "▀ ▀   ▀   ▀ ▀  ▀▀▀  ▀▀▀  ▀   ▀   ▀▀▀  ▀▀▀",
        ];
        let glow = ((self.time * 2.0).sin() * 0.2 + 0.8).clamp(0.0, 1.0);
        let gold_glow = Palette::GOLD_TRIM.scale(glow);
        let logo_start_row = (ui.rows / 2).saturating_sub(8);

        ui.wordmark(logo_start_row, "ATROCITUS", &logo_lines, gold_glow);

        ui.print_centered(
            logo_start_row + 4,
            "COLOSSEUM OF ASH & CINDERS",
            Palette::TEXT_MUTED,
            None,
        );

        let has_save = self.has_save;

        // Render current state UI with real terminal character glyphs
        match self.state {
            TitleState::PressAnyKey => {
                let flash = ((self.time * 4.0).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
                if self.accessibility.flash_scale() < 0.5 || flash > 0.3 {
                    ui.print_centered(
                        ui.rows / 2 + 3,
                        "[ PRESS ANY KEY OR CLICK TO ENTER ]",
                        Palette::TEXT_GOLD,
                        None,
                    );
                }
            }
            TitleState::Menu => {
                let menu_items = [
                    ("New game", true),
                    ("Continue", has_save),
                    ("Settings", true),
                    ("Quit", true),
                ];

                let start_row = ui.rows / 2 + 2;
                let status = if has_save { "Journey saved" } else if self.unreadable_save { "Unreadable save" } else { "Empty" };
                ui.print_centered(start_row - 2, &format!("[← / →]  Slot {} of {SAVE_SLOT_COUNT}  ·  {status}", active_slot() + 1), Palette::TEXT_GOLD, None);
                for (i, &(label, enabled)) in menu_items.iter().enumerate() {
                    button(
                        ui,
                        menu_rect(ui.cols, ui.rows, i),
                        label,
                        i == self.selected_item,
                        enabled,
                    );
                }
            }
            TitleState::ConfirmNew => {
                ui.print_centered(
                    ui.rows / 2 + 3,
                    &format!("Replace the journey in slot {}?", active_slot() + 1),
                    Palette::TEXT_BRIGHT,
                    None,
                );
                ui.print_centered(
                    ui.rows / 2 + 5,
                    "[Enter] New game    [Esc] Keep save",
                    Palette::TEXT_GOLD,
                    None,
                );
                ui.print_centered(
                    ui.rows / 2 + 7,
                    &crate::ui::layout::truncate_ellipsis(&self.error, ui.cols.saturating_sub(4)),
                    Palette::TEXT_GOLD,
                    None,
                );
            }
        }
    }
}
