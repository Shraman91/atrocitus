use super::{Scene, SceneTransition};
use crate::assets::{
    mantles::MantlePose,
    palette::Palette,
    sprites::{Direction4, SpriteBank},
};
use crate::engine::{
    color::Color,
    framebuffer::Framebuffer,
    input::{InputState, VirtualKey},
    postprocess::PostProcessor,
};
use crate::game::{
    classes::{ClassDef, ClassKind, SaveData},
    inventory::Inventory,
    trade::{PackAction, PackFeedback},
};
use crate::ui::{
    Rect, UiCanvas,
    canvas::{BorderKind, PanelStyle},
    truncate_ellipsis,
    widgets::{button, portrait},
    word_wrap,
};

const FILTERS: [&str; 4] = ["All items", "Consumables", "Materials", "Other"];
const COLS: usize = 5;
const CAPACITY: usize = 20;

pub struct BackpackScene {
    pub inventory: Inventory,
    feedback: Option<&'static str>,
    selected: usize,
    filter: usize,
    sort: bool,
    class: Option<ClassDef>,
    viewport: (usize, usize),
    time: f32,
    reduced_motion: bool,
}

fn panel(cols: usize, rows: usize) -> Rect {
    let w = cols.saturating_sub(8).min(110);
    Rect::from_dims(
        ((cols - w) / 2) as i32,
        (rows.saturating_sub(28) / 2) as i32,
        w,
        28,
    )
}

fn slot(panel: Rect, index: usize) -> Rect {
    Rect::new(
        panel.x + 3 + (index % COLS) as i32 * 11,
        panel.y + 6 + (index / COLS) as i32 * 4,
        10,
        4,
    )
}

fn filter_button(panel: Rect, index: usize) -> Rect {
    Rect::new(panel.x + 3 + index as i32 * 14, panel.y + 2, 14, 1)
}

impl BackpackScene {
    pub fn new(inventory: Inventory) -> Self {
        Self::with_class(inventory, SaveData::load().chosen_class)
    }

    pub fn with_class(inventory: Inventory, kind: Option<ClassKind>) -> Self {
        let class = kind.and_then(|kind| {
            ClassDef::load_all()
                .into_iter()
                .find(|class| class.kind() == kind)
        });
        Self {
            inventory,
            feedback: None,
            selected: 0,
            filter: 0,
            sort: false,
            class,
            viewport: (120, 40),
            time: 0.0,
            reduced_motion: false,
        }
    }

    fn displayed_slots(&self) -> Vec<usize> {
        let mut slots: Vec<usize> = (0..CAPACITY)
            .filter(|&index| {
                self.filter == 0
                    || self.inventory.slots[index].as_ref().is_some_and(|item| {
                        let consumable = item.category.eq_ignore_ascii_case("consumable");
                        let material = item.category.eq_ignore_ascii_case("material");
                        match self.filter {
                            1 => consumable,
                            2 => material,
                            _ => !consumable && !material,
                        }
                    })
            })
            .collect();
        if self.sort {
            slots.sort_by_key(|&index| {
                self.inventory.slots[index]
                    .as_ref()
                    .map_or((true, ""), |item| (false, item.name.as_str()))
            });
        }
        slots
    }
}

impl Scene for BackpackScene {
    fn pack_feedback(&mut self, feedback: PackFeedback) {
        self.feedback = Some(feedback.message);
        self.inventory = feedback.inventory;
        self.selected = self
            .selected
            .min(self.displayed_slots().len().saturating_sub(1));
    }

    fn set_user_settings(&mut self, settings: &crate::game::settings::UserSettings) {
        self.reduced_motion = settings.accessibility.reduced_motion;
    }

    fn on_resize(&mut self, w: usize, h: usize) {
        self.viewport = (w, h / 2);
    }

    fn update(&mut self, dt: f32, input: &InputState, _bank: &SpriteBank) -> SceneTransition {
        if !self.reduced_motion {
            self.time += dt;
        }
        if input.just_pressed(VirtualKey::Escape)
            || input.action_pressed(crate::game::settings::Action::Backpack)
        {
            return SceneTransition::Pop;
        }
        if input.just_pressed(VirtualKey::F5) {
            return SceneTransition::Pack(PackAction::DebugItems);
        }
        let panel = panel(self.viewport.0, self.viewport.1);
        let (x, y) = (input.mouse_cell.0 as i32, input.mouse_cell.1 as i32);
        let clicked = input.mouse_left_just_pressed;
        if let Some(filter) =
            (0..FILTERS.len()).find(|&index| clicked && filter_button(panel, index).contains(x, y))
        {
            self.filter = filter;
            self.selected = 0;
        } else if input.just_pressed(VirtualKey::Tab) {
            self.filter = (self.filter + 1) % FILTERS.len();
            self.selected = 0;
        }
        if input.just_pressed(VirtualKey::Char('q'))
            || (clicked && Rect::new(panel.x + 60, panel.y + 2, 21, 1).contains(x, y))
        {
            self.sort = !self.sort;
            self.selected = 0;
        }

        let slots = self.displayed_slots();
        let navigation = [
            (
                VirtualKey::Left,
                VirtualKey::A,
                self.selected
                    .checked_sub(1)
                    .filter(|_| !self.selected.is_multiple_of(COLS)),
            ),
            (
                VirtualKey::Right,
                VirtualKey::D,
                (self.selected % COLS < COLS - 1).then_some(self.selected + 1),
            ),
            (
                VirtualKey::Up,
                VirtualKey::W,
                self.selected.checked_sub(COLS),
            ),
            (VirtualKey::Down, VirtualKey::S, Some(self.selected + COLS)),
        ];
        for (arrow, letter, next) in navigation {
            if (input.just_pressed(arrow) || input.just_pressed(letter))
                && let Some(next) = next.filter(|&index| index < slots.len())
            {
                self.selected = next;
            }
        }
        if (input.mouse_moved || clicked)
            && let Some(index) = (0..slots.len()).find(|&index| slot(panel, index).contains(x, y))
        {
            self.selected = index;
        }
        let use_rect = Rect::new(panel.x + 59, panel.bottom() - 3, 17, 1);
        if (input.just_pressed(VirtualKey::Enter) || (clicked && use_rect.contains(x, y)))
            && let Some(&index) = slots.get(self.selected)
        {
            return SceneTransition::Pack(PackAction::Use(index));
        }
        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, bank: &SpriteBank) {
        ui.clear();
        PostProcessor::apply_fade(fb, Color::BLACK, 0.55);
        let panel = panel(ui.cols, ui.rows);
        let style = PanelStyle::double();
        let bg = style.bg_color;
        ui.draw_panel(panel, "Adventurer's pack", style);
        for (index, label) in FILTERS.into_iter().enumerate() {
            button(
                ui,
                filter_button(panel, index),
                label,
                self.filter == index,
                true,
            );
        }
        button(
            ui,
            Rect::new(panel.x + 60, panel.y + 2, 21, 1),
            if self.sort {
                "Sort by name"
            } else {
                "Sort by slot"
            },
            self.sort,
            true,
        );

        let slots = self.displayed_slots();
        for (visible, &index) in slots.iter().enumerate() {
            let rect = slot(panel, visible);
            let focused = visible == self.selected;
            let border = if focused {
                Palette::GOLD_TRIM
            } else {
                Color::rgb(48, 48, 58)
            };
            let item = self.inventory.slots[index].as_ref();
            ui.draw_panel(
                rect,
                "",
                PanelStyle {
                    border: BorderKind::Single,
                    border_color: border,
                    title_color: border,
                    bg_color: bg,
                },
            );
            if let Some(item) = item {
                let icon = crate::assets::portraits::pack_icon(&item.category);
                let ink = item.rarity.color();
                let backing = bg.unwrap_or(Color::BLACK);
                ui.clear_rect(Rect::new(rect.x + 1, rect.y + 1, 3, 2));
                let sample = |x: usize, y: usize| match icon.get(y).map(|row| row.as_bytes()[x]) {
                    Some(b'+') => ink.lerp(Color::WHITE, 0.42),
                    Some(b'#') => ink.scale(0.85),
                    _ => backing,
                };
                for row in 0..4 {
                    for col in 0..3 {
                        let (x, y) = (col * 2, row * 2);
                        fb.set_overlay_quad(
                            rect.x + 1 + col as i32,
                            (rect.y + 1) * 2 + row as i32,
                            [
                                sample(x, y),
                                sample(x + 1, y),
                                sample(x, y + 1),
                                sample(x + 1, y + 1),
                            ],
                        );
                    }
                }
                ui.print_bold(
                    (rect.x + 5) as usize,
                    (rect.y + 2) as usize,
                    &truncate_ellipsis(&format!("×{}", item.count), 4),
                    ink,
                    bg,
                );
            }
        }
        if slots.is_empty() {
            ui.print(
                (panel.x + 4) as usize,
                (panel.y + 7) as usize,
                "No items in this category",
                Palette::TEXT_MUTED,
                bg,
            );
        }

        let right = panel.x as usize + 59;
        let y = panel.y as usize;
        let width = panel.right() as usize - right - 3;
        let class = self.class.as_ref();
        let preview = Rect::new(panel.right() - 18, panel.y + 5, 15, 9);
        ui.print_bold(right, y + 5, "EQUIPMENT", Palette::TEXT_GOLD, bg);
        if let Some(class) = class {
            ui.print_bold(right, y + 7, &class.name, class.accent_color(), bg);
            for (i, name) in [&class.weapon_name, &class.offhand_name]
                .into_iter()
                .enumerate()
            {
                ui.print(
                    right,
                    y + 9 + i * 2,
                    &truncate_ellipsis(name, width - 17),
                    Palette::TEXT_BRIGHT,
                    bg,
                );
            }
            if let Some(art) = bank.mantles.get(class.kind()) {
                let frame = art.timed(Direction4::SouthEast, MantlePose::Idle, self.time);
                portrait(fb, ui, preview, &frame.preview, class.accent_color());
            }
        } else {
            ui.print(right, y + 8, "No mantle equipped", Palette::TEXT_MUTED, bg);
        }
        let forge = self.inventory.forge;
        ui.print(
            right,
            y + 14,
            &format!(
                "Power +{}   Guard +{}   Gear {}%",
                forge.power,
                forge.guard,
                forge.durability()
            ),
            Palette::TEXT_GOLD,
            bg,
        );

        let item = slots
            .get(self.selected)
            .and_then(|&index| self.inventory.slots[index].as_ref());
        if let Some(item) = item {
            ui.print_bold(
                right,
                y + 16,
                &truncate_ellipsis(&format!("{} ×{}", item.name, item.count), width),
                item.rarity.color(),
                bg,
            );
            ui.print(
                right,
                y + 17,
                &truncate_ellipsis(&format!("{:?} · {}", item.rarity, item.category), width),
                Palette::TEXT_MUTED,
                bg,
            );
            for (i, line) in word_wrap(&item.description, width)
                .iter()
                .take(5)
                .enumerate()
            {
                ui.print(right, y + 19 + i, line, Palette::TEXT_NORMAL, bg);
            }
        } else {
            ui.print(
                right,
                y + 16,
                "Empty inventory slot",
                Palette::TEXT_MUTED,
                bg,
            );
        }
        button(
            ui,
            Rect::new(right as i32, panel.bottom() - 3, 17, 1),
            "Use item",
            false,
            item.is_some(),
        );
        crate::ui::widgets::footer(
            ui,
            panel.bottom() as usize + 1,
            self.feedback
                .unwrap_or("[Tab] Filter   [Q] Sort   [Arrows] Select   [Enter] Use   [Esc] Close"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::inventory::{Item, ItemRarity};

    #[test]
    fn sorting_and_filtering_keep_transaction_slot_indices() {
        let item = |name: &str, category: &str| Item {
            name: name.into(),
            count: 1,
            rarity: ItemRarity::Common,
            description: String::new(),
            category: category.into(),
        };
        let mut inventory = Inventory::new();
        inventory.slots.fill(None);
        inventory.slots[3] = Some(item("Zinc", "Material"));
        inventory.slots[12] = Some(item("Antidote", "Consumable"));
        inventory.slots[17] = Some(item("Tonic", "Consumable"));
        let bank = SpriteBank::build();
        let mut scene = BackpackScene::with_class(inventory, Some(ClassKind::Knight));
        let mut press = |key| {
            let mut input = InputState::new();
            input.press_key_for_test(key);
            scene.update(0.0, &input, &bank)
        };
        press(VirtualKey::Char('q'));
        assert!(matches!(
            press(VirtualKey::Enter),
            SceneTransition::Pack(PackAction::Use(12))
        ));
        press(VirtualKey::Tab);
        press(VirtualKey::Right);
        assert!(matches!(
            press(VirtualKey::Enter),
            SceneTransition::Pack(PackAction::Use(17))
        ));
        press(VirtualKey::Tab);
        assert!(matches!(
            press(VirtualKey::Enter),
            SceneTransition::Pack(PackAction::Use(3))
        ));
    }
}
