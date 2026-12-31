use super::{Scene, SceneTransition};
use crate::assets::mantles::MantlePose;
use crate::assets::palette::Palette;
use crate::assets::sprites::{Direction4, SpriteBank};
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::game::classes::{ClassDef, SaveData};
use crate::game::combat::CombatData;
use crate::game::equipment::LayeredGear;
use crate::ui::canvas::PanelStyle;
use crate::ui::layout::Rect;
use crate::ui::UiCanvas;
use crate::ui::widgets::button;

fn confirmation(cols: usize, rows: usize) -> (Rect, Rect, Rect) {
    let panel = Rect::from_dims(
        cols.saturating_sub(52) as i32 / 2,
        rows.saturating_sub(8) as i32 / 2,
        52,
        8,
    );
    let accept = Rect::new(panel.x + 5, panel.y + 5, 19, 1);
    let cancel = Rect::new(panel.x + 28, panel.y + 5, 19, 1);
    (panel, accept, cancel)
}

pub struct ClassSelectScene {
    classes: Vec<ClassDef>,
    selected_idx: usize,
    preview_timer: f32,
    confirm_modal: bool,
    time: f32,
    term_cols: usize,
    term_rows: usize,
    reduced_motion: bool,
    combat: CombatData,
}

impl Default for ClassSelectScene {
    fn default() -> Self {
        Self::new()
    }
}

impl ClassSelectScene {
    pub fn new() -> Self {
        let mut classes = ClassDef::load_all();
        if classes.is_empty() {
            classes = ClassDef::builtin_classes();
        }
        let save = SaveData::load();
        let initial_idx = if let Some(current) = save.chosen_class {
            classes.iter().position(|c| c.kind() == current).unwrap_or(0)
        } else {
            0
        };

        Self {
            classes,
            selected_idx: initial_idx,
            preview_timer: 0.0,
            confirm_modal: false,
            time: 0.0,
            term_cols: 120,
            term_rows: 40,
            reduced_motion: false,
            combat: CombatData::load(),
        }
    }
}

impl Scene for ClassSelectScene {
    fn set_user_settings(&mut self, settings: &crate::game::settings::UserSettings) {
        self.reduced_motion = settings.accessibility.reduced_motion;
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
        if !self.reduced_motion {
            self.time += dt;
            self.preview_timer += dt;
        }

        if self.confirm_modal {
            let (_, accept, cancel) = confirmation(self.term_cols, self.term_rows);
            let (x, y) = (input.mouse_cell.0 as i32, input.mouse_cell.1 as i32);
            if input.just_pressed(VirtualKey::Enter)
                || input.just_pressed(VirtualKey::Space)
                || input.action_pressed(crate::game::settings::Action::Interact)
                || (input.mouse_left_just_pressed && accept.contains(x, y))
            {
                let chosen = self.classes[self.selected_idx].kind();
                let mut save = SaveData::load();
                save.chosen_class = Some(chosen);
                save.save();
                return SceneTransition::Pop;
            }

            if input.just_pressed(VirtualKey::Escape)
                || (input.mouse_left_just_pressed && cancel.contains(x, y))
            {
                self.confirm_modal = false;
            }
            return SceneTransition::None;
        }

        // Keyboard Navigation
        if input.just_pressed(VirtualKey::A) || input.just_pressed(VirtualKey::Left) {
            if self.selected_idx > 0 {
                self.selected_idx -= 1;
            } else {
                self.selected_idx = self.classes.len().saturating_sub(1);
            }
        }
        if input.just_pressed(VirtualKey::D) || input.just_pressed(VirtualKey::Right) {
            if self.selected_idx + 1 < self.classes.len() {
                self.selected_idx += 1;
            } else {
                self.selected_idx = 0;
            }
        }

        // Mouse hover and click detection on cards
        let num_cards = self.classes.len();
        let card_w = ((self.term_cols.saturating_sub(14)) / num_cards).clamp(18, 24);
        let card_gap = 2;
        let total_w = num_cards * card_w + (num_cards - 1) * card_gap;
        let start_col = (self.term_cols.saturating_sub(total_w)) / 2;
        let start_row = 5;
        let card_h = 16;

        let mx = input.mouse_cell.0;
        let my = input.mouse_cell.1;

        for i in 0..num_cards {
            let cx = start_col + i * (card_w + card_gap);
            if (input.mouse_moved || input.mouse_left_just_pressed)
                && mx >= cx && mx < cx + card_w && my >= start_row && my < start_row + card_h
            {
                self.selected_idx = i;
                if input.mouse_left_just_pressed {
                    self.confirm_modal = true;
                }
            }
        }

        // Confirm / Cancel keys
        if input.just_pressed(VirtualKey::Enter) || input.just_pressed(VirtualKey::Space) {
            self.confirm_modal = true;
        }

        if input.just_pressed(VirtualKey::Escape) {
            return SceneTransition::Pop;
        }

        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, bank: &SpriteBank) {
        // Dark background on framebuffer
        fb.clear(Palette::VOID_BLACK);

        // Header Title in UiCanvas
        ui.print_centered(2, "CHOOSE YOUR MANTLE", Palette::TEXT_GOLD, None);
        ui.print_centered(
            3,
            "The Firekeeper binds your soul to an ancient discipline.",
            Palette::TEXT_MUTED,
            None,
        );

        // Calculate card layout
        let num_cards = self.classes.len();
        let card_w = ((ui.cols.saturating_sub(14)) / num_cards).clamp(18, 24);
        let card_gap = 2;
        let total_w = num_cards * card_w + (num_cards - 1) * card_gap;
        let start_col = (ui.cols.saturating_sub(total_w)) / 2;
        let start_row = 5;
        let card_h = 16;

        let rot_dirs = [
            Direction4::South,
            Direction4::SouthEast,
            Direction4::East,
            Direction4::North,
        ];
        let rot_idx = ((self.preview_timer / 0.8) as usize) % 4;
        let preview_dir = rot_dirs[rot_idx];
        let preview_dir_idx = match preview_dir {
            Direction4::South => 0,
            Direction4::North => 1,
            Direction4::East => 2,
            Direction4::SouthEast => 3,
        };

        let dummy_gear = LayeredGear::empty();

        for (i, class_def) in self.classes.iter().enumerate() {
            let cx = start_col + i * (card_w + card_gap);
            let is_sel = i == self.selected_idx;
            let accent = class_def.accent_color();

            let card_rect = Rect::new(cx as i32, start_row as i32, card_w as i32, card_h as i32);
            let panel_style = if is_sel {
                crate::ui::canvas::PanelStyle {
                    border: crate::ui::canvas::BorderKind::Double,
                    border_color: accent,
                    title_color: accent,
                    bg_color: Some(Color::rgb(14, 16, 22)),
                }
            } else {
                PanelStyle::single()
            };
            ui.draw_panel(card_rect, &class_def.name, panel_style);

            // Punch out interior of the card on UI canvas so framebuffer half-block sprites show through
            let card_interior = Rect::new(cx as i32 + 1, start_row as i32 + 1, card_w as i32 - 2, card_h as i32 - 3);
            ui.clear_rect(card_interior);
            fb.draw_rect(
                card_interior.x,
                card_interior.y * 2,
                card_interior.w,
                card_interior.h * 2,
                Color::rgb(14, 16, 22),
                true,
            );

            // Soft silhouette spotlight behind each class card character
            let char_pixel_x = (cx as i32) + (card_w as i32 - 18) / 2;
            let char_pixel_y = ((start_row + 1) * 2) as i32 + 1;
            fb.draw_circle(
                char_pixel_x + 9,
                char_pixel_y + 13,
                11,
                Color::rgba(accent.r, accent.g, accent.b, if is_sel { 44 } else { 22 }),
                true,
            );

            let idle_frame = ((self.time * 2.5) as usize) % 4;
            let body_sprite = &bank.body_idle[preview_dir_idx][idle_frame];
            if let Some(art) = bank.mantles.get(class_def.kind()) {
                let frame = art.timed(preview_dir, MantlePose::Idle, self.time);
                frame
                    .preview
                    .draw(fb, char_pixel_x, char_pixel_y + 1, false);
            } else if let Some(gear_set) = bank.get_class_gear(class_def.kind()) {
                let gear_sprites: [Option<&crate::assets::sprites::Sprite>; 6] = [
                    Some(&gear_set.head[preview_dir_idx]),
                    Some(&gear_set.torso[preview_dir_idx]),
                    gear_set.cape[preview_dir_idx].as_ref(),
                    gear_set.main_hand[preview_dir_idx].as_ref(),
                    gear_set.off_hand[preview_dir_idx].as_ref(),
                    gear_set.accessory[preview_dir_idx].as_ref(),
                ];
                dummy_gear.draw_composite(
                    fb,
                    body_sprite,
                    &gear_sprites,
                    char_pixel_x,
                    char_pixel_y,
                    preview_dir,
                    false,
                );
            }

            // Weapon / Style tag at bottom of card
            let wep_abbr = match class_def.kind() {
                crate::game::classes::ClassKind::Mage => "STAFF",
                crate::game::classes::ClassKind::Knight => "SWORD",
                crate::game::classes::ClassKind::Assassin => "DAGGERS",
                crate::game::classes::ClassKind::Hunter => "GUNBLADE",
                crate::game::classes::ClassKind::Alchemist => "VIAL",
                _ => "BARE",
            };
            let tag_col = cx + (card_w.saturating_sub(wep_abbr.len())) / 2;
            ui.print(tag_col, start_row + card_h - 2, wep_abbr, Palette::TEXT_MUTED, Some(Color::rgb(14, 16, 22)));
        }

        // Details Panel for currently selected class
        let cur = &self.classes[self.selected_idx];
        let det_row = start_row + card_h + 1;
        let det_h = 9;
        let det_rect = Rect::new(start_col as i32, det_row as i32, total_w as i32, det_h);
        ui.draw_panel(det_rect, "Mantle details", PanelStyle::single());

        let bg = PanelStyle::single().bg_color;
        use crate::game::classes::ClassKind;
        let stats = &self.combat;
        let (description, attribute) = match cur.kind() {
            ClassKind::Knight => (
                "Hold ground with a shield and answer pressure with a guard counter.",
                format!(
                    "Opening strike  {} damage   ·   Shield reduction  {:.0}%",
                    stats.knight.combo1_damage,
                    stats.knight.shield_damage_reduction * 100.0
                ),
            ),
            ClassKind::Assassin => (
                "Slip to a new angle with Shadowstep and strike with short blades.",
                format!(
                    "Opening strike  {} damage   ·   Shadowstep recovery  {:.1}s",
                    stats.assassin.combo1_damage, stats.assassin.shadowstep_cooldown
                ),
            ),
            ClassKind::Mage => (
                "Spend mana on ranged sorcery and use Nova when enemies close in.",
                format!(
                    "Bolt  {} damage   ·   Nova  {:.0} mana   ·   Recovery  {:.1}s",
                    stats.mage.bolt_damage, stats.mage.nova_mana_cost, stats.mage.nova_cooldown
                ),
            ),
            ClassKind::Hunter => (
                "Cut in close or fire the flintlock to cover an opening.",
                format!(
                    "Blade  {} damage   ·   Flintlock  {} damage   ·   Recovery  {:.1}s",
                    stats.hunter.blade_damage,
                    stats.hunter.flintlock_damage,
                    stats.hunter.flintlock_cooldown
                ),
            ),
            ClassKind::Alchemist => (
                "Throw reagents and conjure the Arcane Eye to control space.",
                format!(
                    "Acid puddle  {:.0} damage/s   ·   Arcane Eye recovery  {:.1}s",
                    stats.alchemist.vial_puddle_dps, stats.alchemist.eye_cooldown
                ),
            ),
            ClassKind::Wanderer => (
                "Fight with the equipment you carry.",
                format!("Health  {}", stats.player.max_health),
            ),
        };
        for (i, (line, color)) in [
            (cur.title.clone(), cur.accent_color()),
            (cur.lore.clone(), Palette::TEXT_NORMAL),
            (description.to_owned(), Palette::TEXT_BRIGHT),
            (attribute, Palette::TEXT_GOLD),
            (
                format!("Main hand   {}", cur.weapon_name),
                Palette::TEXT_NORMAL,
            ),
            (
                format!("Off hand     {}", cur.offhand_name),
                Palette::TEXT_MUTED,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            ui.print(
                start_col + 3,
                det_row + i + 1,
                &crate::ui::truncate_ellipsis(&line, total_w - 6),
                color,
                bg,
            );
        }

        // Footer Instructions
        ui.print_centered(
            ui.rows.saturating_sub(2),
            "[< / > / Hover] Select  |  [Enter / Click] Awaken  |  [Esc] Back",
            Palette::TEXT_MUTED,
            None,
        );

        // Confirmation Modal Popup
        if self.confirm_modal {
            let (modal_rect, accept, cancel) = confirmation(ui.cols, ui.rows);
            ui.draw_panel(modal_rect, "CONFIRM SELECTION", PanelStyle::double());

            let bg = Some(Color::rgb(14, 16, 22));
            ui.print_centered(
                modal_rect.y as usize + 2,
                &format!("Awaken as {}?", cur.name),
                Palette::TEXT_GOLD,
                bg,
            );
            button(ui, accept, "Confirm [Enter]", true, true);
            button(ui, cancel, "Cancel [Esc]", false, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stationary_mouse_does_not_override_keyboard_class_selection() {
        let bank = SpriteBank::build();
        let mut scene = ClassSelectScene::new();
        scene.selected_idx = 0;
        let mut input = InputState::new();
        input.mouse_cell = (10, 7);
        input.press_key_for_test(VirtualKey::Right);
        scene.update(0.0, &input, &bank);
        assert_eq!(scene.selected_idx, 1);

        input.consume_edges();
        input.mouse_moved = true;
        scene.update(0.0, &input, &bank);
        assert_eq!(scene.selected_idx, 0);
    }
}
