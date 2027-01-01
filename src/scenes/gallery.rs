use super::{Scene, SceneTransition};
use crate::assets::mantles::{Mantle, MantlePose};
use crate::assets::manifest::{AssetRegistry, BoxMeta};
use crate::assets::palette::Palette;
use crate::assets::sprites::{Direction4, Sprite, SpriteBank};
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::engine::text::{FontSize, TextRenderer};
use crate::game::classes::ClassKind;
use crate::game::equipment::LayeredGear;
use crate::ui::canvas::PanelStyle;
use crate::ui::layout::Rect;
use crate::ui::UiCanvas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryViewMode {
    Albedo,
    Emissive,
    Normal,
}

impl GalleryViewMode {
    pub fn next(self) -> Self {
        match self {
            Self::Albedo => Self::Emissive,
            Self::Emissive => Self::Normal,
            Self::Normal => Self::Albedo,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Albedo => "Albedo",
            Self::Emissive => "Emissive",
            Self::Normal => "Normal",
        }
    }
}

const CHARACTER_SLUGS: [&str; 14] = [
    "adventurer",
    "mage",
    "knight",
    "assassin",
    "hunter",
    "alchemist",
    "firekeeper",
    "blacksmith",
    "unknown_adventurer",
    "witch",
    "acid_sludge",
    "bogged_skeleton",
    "carrion_fly",
    "corpse_worm",
];

const MANTLE_POSES: [MantlePose; 12] = [
    MantlePose::Idle,
    MantlePose::Walk,
    MantlePose::Run,
    MantlePose::Dodge,
    MantlePose::Strike,
    MantlePose::Cast,
    MantlePose::Hit,
    MantlePose::Death,
    MantlePose::Guard,
    MantlePose::Parry,
    MantlePose::Deflect,
    MantlePose::Interact,
];

pub struct GalleryScene {
    character_idx: usize,
    dir_idx: usize,
    state_idx: usize, // 0: Idle, 1: Walk, 2: Run, 3: Roll, 4: LMB, 5: RMB, 6: Hit, 7: Death
    paused: bool,
    anim_timer: f32,
    frame_step: usize,
    step_manual: bool,
    show_pivot: bool,
    show_boxes: bool,
    view_mode: GalleryViewMode,
    assets: AssetRegistry,
    term_cols: usize,
    term_rows: usize,
}

impl Default for GalleryScene {
    fn default() -> Self {
        Self::new()
    }
}

impl GalleryScene {
    pub fn new() -> Self {
        let mut assets = AssetRegistry::new("assets");
        for slug in CHARACTER_SLUGS {
            let _ = assets.load_optional(&format!("characters/{slug}.ron"));
            let _ = assets.load_optional(&format!("enemies/{slug}.ron"));
        }
        Self {
            character_idx: 0,
            dir_idx: 0,
            state_idx: 0,
            paused: false,
            anim_timer: 0.0,
            frame_step: 0,
            step_manual: false,
            show_pivot: false,
            show_boxes: false,
            view_mode: GalleryViewMode::Albedo,
            assets,
            term_cols: 120,
            term_rows: 40,
        }
    }

    fn mantle(&self, bank: &SpriteBank) -> Option<&'static Mantle> {
        bank.mantles
            .get(ClassKind::from_id(CHARACTER_SLUGS[self.character_idx]))
    }

    fn direction(&self) -> Direction4 {
        [
            Direction4::South,
            Direction4::North,
            Direction4::East,
            Direction4::SouthEast,
        ][self.dir_idx]
    }

    fn current_frame_count(&self, bank: &SpriteBank) -> usize {
        if let Some(mantle) = self.mantle(bank) {
            return mantle
                .clip(self.direction(), MANTLE_POSES[self.state_idx])
                .frames
                .len();
        }
        match (self.character_idx, self.state_idx) {
            (0..=5, 0) => 4,
            (0..=5, 1) | (0..=5, 2) => 6,
            (0..=5, 3) => 7,
            (0..=5, 4) | (0..=5, 5) => 4,
            (6..=9, _) => 4,
            (10, 7) => 3,
            (10, 0..=2) => 4,
            (11, 0..=1) | (11, 2) => 4,
            (12, 0..=5) => 2,
            (13, 0..=2) => 4,
            (13, 3..=5) => 2,
            _ => 1,
        }
    }

    fn active_frame_idx(&self, count: usize) -> usize {
        if count <= 1 {
            return 0;
        }
        if self.step_manual {
            self.frame_step % count
        } else {
            (self.anim_timer as usize) % count
        }
    }

    fn render_sprite_mode(&self, fb: &mut Framebuffer, sp: &Sprite, x: i32, y: i32) {
        match self.view_mode {
            GalleryViewMode::Albedo => sp.draw(fb, x, y, false),
            GalleryViewMode::Emissive => {
                // Preview bright emissive pixels over a dimmed silhouette unless external mask exists.
                for sy in 0..sp.height {
                    for sx in 0..sp.width {
                        let c = sp.get_pixel(sx, sy);
                        if c.a == 0 {
                            continue;
                        }
                        let lum = (c.r as u16 * 30 + c.g as u16 * 59 + c.b as u16 * 11) / 100;
                        let out = if lum >= 175 {
                            c
                        } else {
                            Color::rgba(c.r / 6, c.g / 6, c.b / 6, c.a)
                        };
                        fb.set_pixel_blend(x + sx as i32, y + sy as i32, out);
                    }
                }
            }
            GalleryViewMode::Normal => {
                // Neutral tangent-space normal fallback tinted across the silhouette when no external map exists.
                for sy in 0..sp.height {
                    for sx in 0..sp.width {
                        let c = sp.get_pixel(sx, sy);
                        if c.a == 0 {
                            continue;
                        }
                        fb.set_pixel_blend(x + sx as i32, y + sy as i32, Color::rgba(128, 128, 255, c.a));
                    }
                }
            }
        }
    }

    fn external_meta_for(&self, char_idx: usize) -> Option<&crate::assets::manifest::LoadedSpriteSheet> {
        self.assets.get(CHARACTER_SLUGS[char_idx])
    }

    fn clip_boxes(&self, char_idx: usize, fallback_w: f32, fallback_h: f32) -> (BoxMeta, Option<BoxMeta>, bool) {
        if let Some(sheet) = self.external_meta_for(char_idx)
            && let Some(clip) = sheet.meta.clips.first()
        {
            let hurt = clip.hurtbox.clone().unwrap_or(BoxMeta {
                x: 2.0,
                y: 2.0,
                w: (fallback_w - 4.0).max(2.0),
                h: (fallback_h - 4.0).max(2.0),
            });
            return (hurt, clip.hitbox.clone(), true);
        }
        (
            BoxMeta {
                x: 2.0,
                y: 2.0,
                w: (fallback_w - 4.0).max(2.0),
                h: (fallback_h - 4.0).max(2.0),
            },
            matches!(self.state_idx, 4 | 5).then_some(BoxMeta {
                x: fallback_w * 0.45,
                y: fallback_h * 0.2,
                w: fallback_w * 0.7,
                h: fallback_h * 0.5,
            }),
            false,
        )
    }
}

impl Scene for GalleryScene {
    fn on_resize(&mut self, w: usize, h: usize) {
        self.term_cols = w;
        self.term_rows = h / 2;
    }

    fn update(&mut self, dt: f32, input: &InputState, bank: &SpriteBank) -> SceneTransition {
        if !self.paused {
            let fallback_speed = match self.state_idx {
                0 => 3.0,  // gentle idle
                1 => 8.0,  // walk
                2 => 13.0, // run
                3 => 11.0, // roll
                4 | 5 => 7.5, // attacks
                _ => 4.0,
            };
            let speed = self.mantle(bank).map_or(fallback_speed, |mantle| {
                1.0 / mantle
                    .clip(self.direction(), MANTLE_POSES[self.state_idx])
                    .frame_duration
            });
            self.anim_timer += dt * speed;
        }

        if input.just_pressed(VirtualKey::Escape) || input.just_pressed(VirtualKey::F4) {
            return SceneTransition::Pop;
        }

        // Space toggles pause and exits manual stepping
        if input.just_pressed(VirtualKey::Space) {
            self.paused = !self.paused;
            if !self.paused {
                self.step_manual = false;
            }
        }

        // Manual frame stepping ([/, previous, ]/. next) auto-pauses
        let frame_count = self.current_frame_count(bank);
        if input.just_pressed(VirtualKey::Char('[')) || input.just_pressed(VirtualKey::Char(',')) {
            self.paused = true;
            if !self.step_manual {
                self.frame_step = (self.anim_timer as usize) % frame_count.max(1);
                self.step_manual = true;
            }
            self.frame_step = (self.frame_step + frame_count.max(1) - 1) % frame_count.max(1);
        }
        if input.just_pressed(VirtualKey::Char(']')) || input.just_pressed(VirtualKey::Char('.')) {
            self.paused = true;
            if !self.step_manual {
                self.frame_step = (self.anim_timer as usize) % frame_count.max(1);
                self.step_manual = true;
            }
            self.frame_step = (self.frame_step + 1) % frame_count.max(1);
        }

        // Developer inspection toggles
        if input.just_pressed(VirtualKey::Char('p')) {
            self.show_pivot = !self.show_pivot;
        }
        if input.just_pressed(VirtualKey::Char('h')) {
            self.show_boxes = !self.show_boxes;
        }
        if input.just_pressed(VirtualKey::Char('v')) {
            self.view_mode = self.view_mode.next();
        }

        let num_characters = 14;
        // Cycle character with Left/Right or A/D
        if input.just_pressed(VirtualKey::A) || input.just_pressed(VirtualKey::Left) {
            self.step_manual = false;
            if self.character_idx > 0 {
                self.character_idx -= 1;
            } else {
                self.character_idx = num_characters - 1;
            }
        }
        if input.just_pressed(VirtualKey::D) || input.just_pressed(VirtualKey::Right) {
            self.step_manual = false;
            if self.character_idx + 1 < num_characters {
                self.character_idx += 1;
            } else {
                self.character_idx = 0;
            }
        }

        // Cycle direction with Up/Down or W/S
        if input.just_pressed(VirtualKey::W) || input.just_pressed(VirtualKey::Up) {
            if self.dir_idx > 0 {
                self.dir_idx -= 1;
            } else {
                self.dir_idx = 3;
            }
        }
        if input.just_pressed(VirtualKey::S) || input.just_pressed(VirtualKey::Down) {
            if self.dir_idx < 3 {
                self.dir_idx += 1;
            } else {
                self.dir_idx = 0;
            }
        }

        // Direct animation state selection (1..=8)
        for (i, ch) in ['1', '2', '3', '4', '5', '6', '7', '8'].iter().enumerate() {
            if input.just_pressed(VirtualKey::Char(*ch)) {
                self.state_idx = i;
                self.step_manual = false;
                self.frame_step = 0;
            }
        }

        // Tab cycles state forward
        let state_count = if self.mantle(bank).is_some() {
            MANTLE_POSES.len()
        } else {
            8
        };
        if self.state_idx >= state_count {
            self.state_idx = 0;
        }
        if input.just_pressed(VirtualKey::Tab) {
            self.state_idx = (self.state_idx + 1) % state_count;
            self.step_manual = false;
            self.frame_step = 0;
        }

        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, bank: &SpriteBank) {
        fb.clear(Palette::VOID_BLACK);

        let mantle = self.mantle(bank);
        let pw = (ui.cols.saturating_sub(12)).min(88);
        let ph = (ui.rows.saturating_sub(6)).min(if mantle.is_some() { 44 } else { 28 });
        let px = (ui.cols.saturating_sub(pw)) / 2;
        let py = (ui.rows.saturating_sub(ph)) / 2;

        let panel_rect = Rect::new(px as i32, py as i32, pw as i32, ph as i32);
        ui.draw_panel(panel_rect, "F4 SPRITE GALLERY & SILHOUETTE VIEWER", PanelStyle::double());

        let characters: [(&str, &str, Color); 14] = [
            (
                "Adventurer (Base Wanderer)",
                "Starting mantle: traveler scarf, linen jerkin, bedroll backpack & sturdy boots.",
                Palette::ASH_WHITE,
            ),
            (
                "Mage (Pyromancer / Sorcerer)",
                "Embroidered dusk robes and a moon-glass catalyst.",
                Palette::MAGE_CYAN,
            ),
            (
                "Knight (Ashen Sentinel)",
                "Riveted steel, a crimson mantle, a bronze-rimmed shield and a broadsword.",
                Palette::KNIGHT_GOLD,
            ),
            (
                "Assassin (Shadow Weaver)",
                "Layered soot cloth, a high cowl and a narrow grave blade.",
                Palette::ASSASSIN_RED,
            ),
            (
                "Hunter (Beast Stalker)",
                "A feathered tricorn, weathered leather and twin pistol swords.",
                Palette::HUNTER_BRASS,
            ),
            (
                "Alchemist (Plague Scholar)",
                "A brass respirator, reactive glass vials and an engraved pestle.",
                Palette::ALCHEMIST_TEAL,
            ),
            (
                "The Veiled Firekeeper",
                "Blindfolded maiden tending the sacred flame with an eternal ember iron lantern.",
                Palette::BONFIRE_ORANGE,
            ),
            (
                "Blacksmith Valen",
                "Master of the forge; thick leather apron, striking red-hot steel on anvil with sparks.",
                Palette::BONFIRE_RED,
            ),
            (
                "Unknown Adventurer",
                "Cynical wanderer sharpening a weathered gladius with a whetstone.",
                Palette::MAGE_CYAN,
            ),
            (
                "Shady Witch Morgana",
                "Purveyor of forbidden elixirs; crooked hat with candle flame & bubbling boiling flask.",
                Color::rgb(215, 80, 255),
            ),
            (
                "Acid Sludge (Corrosive Ooze)",
                "Lurking subterranean slime; squash-and-stretch body, dripping acidic maw & vomit spit.",
                Palette::SLUDGE_ACID_YELLOW,
            ),
            (
                "Bogged Skeleton (Archer)",
                "Moss-covered bones overgrown with red mushrooms; draws a poison-tipped recurve bow.",
                Palette::POISON_ARROW_GREEN,
            ),
            (
                "Carrion Fly (Swarmer)",
                "Swarming arena vermin; buzzing translucent wings, toxic red eyes & ground shadow.",
                Palette::FLY_EYE_TOXIC,
            ),
            (
                "Corpse Worm (Burrower)",
                "Pale segmented grub; flares concentric rows of needle-sharp teeth to devour flesh.",
                Palette::WORM_PALE_FLESH,
            ),
        ];

        let state_names = [
            "1: Idle (Breathing)",
            "2: Walk (Measured Pace)",
            "3: Run (Dynamic Stride)",
            "4: Roll / Dodge / Scurry",
            "5: LMB (Primary Attack)",
            "6: RMB (Secondary Skill)",
            "7: Hit (Damage Flinch)",
            "8: Death (Defeat / Collapse)",
            "Guard",
            "Parry",
            "Deflect",
            "Interact",
        ];

        let cur_char = characters[self.character_idx];
        let bg = Some(Color::rgb(14, 16, 22));

        // Header info - compact and centered
        let char_header = format!("◄ [A]  Entity [{}/14]: {}  [D] ►", self.character_idx + 1, cur_char.0);
        let char_hx = px + (pw.saturating_sub(char_header.len())) / 2;
        ui.print_bold(char_hx, py + 1, &char_header, cur_char.2, bg);

        let dir = self.direction();
        let dir_str = match self.dir_idx {
            0 => "South (Front)",
            1 => "North (Back)",
            2 => "East (Profile)",
            _ => "SouthEast (3/4)",
        };

        let pause_tag = if self.paused { " [PAUSED]" } else { "" };
        let frame_count = self.current_frame_count(bank);
        let frame_idx = self.active_frame_idx(frame_count);
        let pose = MANTLE_POSES[self.state_idx];
        let authored_clip = mantle.map(|mantle| mantle.clip(dir, pose));
        let state_name = if mantle.is_some() && self.state_idx == 5 {
            "6: Catalyst / Cast"
        } else {
            state_names[self.state_idx]
        };
        let state_header = format!(
            "[1-8/Tab] {}  F:{}/{}  [W/S] {}  [V] {}{}",
            state_name,
            frame_idx + 1,
            frame_count,
            dir_str,
            self.view_mode.label(),
            pause_tag
        );
        let state_w = crate::ui::text_width(&state_header);
        let state_hx = px + (pw.saturating_sub(state_w)) / 2;
        ui.print(state_hx, py + 2, &state_header, Palette::TEXT_GOLD, bg);

        // Subtitle lore
        ui.print_centered(py + 3, cur_char.1, Palette::TEXT_MUTED, bg);

        // Define clear showcase stage rectangle and punch out all UI cells
        // so the half-block TrueColor Framebuffer displays without any text box overlay
        let stage_top = py + 5;
        let stage_bottom = py + ph - 3;
        let stage_rect = Rect::new(px as i32 + 2, stage_top as i32, pw as i32 - 4, (stage_bottom - stage_top) as i32);
        ui.clear_rect(stage_rect);

        // Draw dark stone stage floor directly in Framebuffer
        fb.draw_rect(
            stage_rect.x,
            stage_rect.y * 2,
            stage_rect.w,
            stage_rect.h * 2,
            Color::rgb(11, 13, 19),
            true,
        );

        let center_x = stage_rect.x + (stage_rect.w / 2);

        // Category label right above the stage
        let ext_sheet = if mantle.is_some() {
            None
        } else {
            self.external_meta_for(self.character_idx)
        };
        let mut mode_badge = match self.view_mode {
            GalleryViewMode::Albedo => {
                if ext_sheet.is_some() {
                    "─ PREVIEW [META] ─"
                } else {
                    "─ PREVIEW [PROC] ─"
                }
            }
            GalleryViewMode::Emissive => {
                if ext_sheet.and_then(|s| s.emissive.as_ref()).is_some() {
                    "─ EMISSIVE [META] ─"
                } else {
                    "─ EMISSIVE [THRESH] ─"
                }
            }
            GalleryViewMode::Normal => {
                if ext_sheet.and_then(|s| s.normal.as_ref()).is_some() {
                    "─ NORMAL [META] ─"
                } else {
                    "─ NORMAL [NO META] ─"
                }
            }
        }
        .to_owned();
        if let Some(clip) = authored_clip {
            mode_badge = format!(
                "{}  {} ms/frame",
                self.view_mode.label(),
                (clip.frame_duration * 1000.0).round()
            );
            for event in clip.events.iter().filter(|event| event.frame == frame_idx) {
                mode_badge.push_str("  ");
                mode_badge.push_str(&event.name);
            }
        }
        ui.print(
            (center_x - (crate::ui::text_width(&mode_badge) as i32 / 2)).max(0) as usize,
            py + 4,
            &mode_badge,
            Palette::TEXT_BRIGHT,
            bg,
        );

        // Pedestal ground line anchored near bottom of the stage
        let pedestal_pixel_y = (stage_bottom as i32 * 2) - 8;

        // Concentric ground stone dais and contact shadow under sprite
        fb.draw_rect(center_x - 22, pedestal_pixel_y, 44, 2, Palette::STONE_MID, true);
        fb.draw_rect(center_x - 16, pedestal_pixel_y - 1, 32, 1, Palette::STONE_WARM_MID, true);
        fb.draw_ellipse(center_x, pedestal_pixel_y - 1, 12, 3, Color::rgba(4, 5, 10, 150));

        // Soft atmospheric spotlight glow behind the character for clear silhouette readability
        fb.draw_circle(center_x, pedestal_pixel_y - 16, 26, Color::rgba(255, 210, 140, 28), false);
        fb.draw_circle(center_x, pedestal_pixel_y - 16, 18, Color::rgba(130, 155, 200, 32), true);

        // Standardized anchor calculations for humanoid (18x30)
        let render_x = center_x - 9;
        let render_y = pedestal_pixel_y - 30;
        let (mut box_x, mut box_y, mut box_w, mut box_h) = (render_x, render_y, 18usize, 30usize);

        let dummy_gear = LayeredGear::empty();
        let draw_mode_ext = |fb: &mut Framebuffer, sheet: &crate::assets::manifest::LoadedSpriteSheet, sx: i32, sy: i32, fi: usize| -> bool {
            let Some(frame) = sheet.frames.get(fi % sheet.frames.len().max(1)) else {
                return false;
            };
            match self.view_mode {
                GalleryViewMode::Albedo => frame.draw(fb, sx, sy, false),
                GalleryViewMode::Emissive => {
                    if let Some(em) = &sheet.emissive {
                        em.draw(fb, sx, sy, false);
                    } else {
                        self.render_sprite_mode(fb, frame, sx, sy);
                    }
                }
                GalleryViewMode::Normal => {
                    if let Some(nm) = &sheet.normal {
                        nm.draw(fb, sx, sy, false);
                    } else {
                        self.render_sprite_mode(fb, frame, sx, sy);
                    }
                }
            }
            true
        };

        let drew_mantle = mantle.is_some_and(|art| {
            let frame = art.frame(dir, pose, frame_idx);
            let plate = match self.view_mode {
                GalleryViewMode::Albedo => &frame.albedo,
                GalleryViewMode::Emissive => &frame.emissive,
                GalleryViewMode::Normal => &frame.normal,
            };
            let scale = if stage_rect.h * 2 - 8 >= plate.height as i32 {
                1
            } else {
                2
            };
            let [pivot_x, pivot_y] = frame.source_pivot();
            box_x = center_x - pivot_x / scale;
            box_y = pedestal_pixel_y - pivot_y / scale;
            box_w = plate.width / scale as usize;
            box_h = plate.height / scale as usize;
            if scale == 1 {
                plate.draw(fb, box_x, box_y, false);
            } else if self.view_mode == GalleryViewMode::Albedo {
                frame.terminal.draw(fb, box_x, box_y, false);
            } else {
                for y in 0..box_h {
                    for x in 0..box_w {
                        let ink = plate.get_pixel(x * 2, y * 2);
                        fb.set_pixel_blend(box_x + x as i32, box_y + y as i32, ink);
                    }
                }
            }
            true
        });
        let drew_external = drew_mantle
            || ext_sheet.is_some_and(|s| {
                let sx = center_x - (s.meta.frame_width as i32 / 2);
                let sy = pedestal_pixel_y - s.meta.frame_height as i32;
                box_x = sx;
                box_y = sy;
                box_w = s.meta.frame_width;
                box_h = s.meta.frame_height;
                draw_mode_ext(fb, s, sx, sy, frame_idx)
            });

        if !drew_external {
            match self.character_idx {
                0 => {
                    let sp = match self.state_idx {
                        0 => &bank.body_idle[self.dir_idx][frame_idx % 4],
                        1 => &bank.body_walk[self.dir_idx][frame_idx % 6],
                        2 => &bank.body_run[self.dir_idx][frame_idx % 6],
                        3 => &bank.body_roll[self.dir_idx][frame_idx % 7],
                        4 => &bank.body_lmb[self.dir_idx][frame_idx % 4],
                        5 => &bank.body_rmb[self.dir_idx][frame_idx % 4],
                        6 => &bank.body_hit[self.dir_idx],
                        _ => &bank.body_death,
                    };
                    self.render_sprite_mode(fb, sp, render_x, render_y);
                }
                1..=5 => {
                    let class_kind = match self.character_idx {
                        1 => ClassKind::Mage,
                        2 => ClassKind::Knight,
                        3 => ClassKind::Assassin,
                        4 => ClassKind::Hunter,
                        _ => ClassKind::Alchemist,
                    };

                    if let Some(gear_set) = bank.get_class_gear(class_kind) {
                        match self.state_idx {
                            0..=2 if self.view_mode == GalleryViewMode::Albedo => {
                                let body = match self.state_idx {
                                    0 => &bank.body_idle[self.dir_idx][frame_idx % 4],
                                    1 => &bank.body_walk[self.dir_idx][frame_idx % 6],
                                    _ => &bank.body_run[self.dir_idx][frame_idx % 6],
                                };
                                let gear_sprites = [
                                    Some(&gear_set.head[self.dir_idx]),
                                    Some(&gear_set.torso[self.dir_idx]),
                                    gear_set.cape[self.dir_idx].as_ref(),
                                    gear_set.main_hand[self.dir_idx].as_ref(),
                                    gear_set.off_hand[self.dir_idx].as_ref(),
                                    gear_set.accessory[self.dir_idx].as_ref(),
                                ];
                                dummy_gear.draw_composite(fb, body, &gear_sprites, render_x, render_y, dir, false);
                            }
                            0..=2 => {
                                let body = match self.state_idx {
                                    0 => &bank.body_idle[self.dir_idx][frame_idx % 4],
                                    1 => &bank.body_walk[self.dir_idx][frame_idx % 6],
                                    _ => &bank.body_run[self.dir_idx][frame_idx % 6],
                                };
                                self.render_sprite_mode(fb, body, render_x, render_y);
                            }
                            3 => {
                                let sp = &bank.body_roll[self.dir_idx][frame_idx % 7];
                                self.render_sprite_mode(fb, sp, render_x, render_y);
                            }
                            4 => {
                                let sp = &gear_set.lmb_frames[self.dir_idx][frame_idx % 4];
                                self.render_sprite_mode(fb, sp, render_x, render_y);
                            }
                            5 => {
                                let sp = &gear_set.rmb_frames[self.dir_idx][frame_idx % 4];
                                self.render_sprite_mode(fb, sp, render_x, render_y);
                            }
                            6 => {
                                let sp = &gear_set.hit_frame[self.dir_idx];
                                self.render_sprite_mode(fb, sp, render_x, render_y);
                            }
                            _ => {
                                let sp = &gear_set.death_frame;
                                self.render_sprite_mode(fb, sp, render_x, render_y);
                            }
                        }
                    }
                }
                6 => {
                    let sp = &bank.firekeeper_anim[frame_idx % 4];
                    self.render_sprite_mode(fb, sp, render_x, render_y);
                }
                7 => {
                    box_x = center_x - 11;
                    box_y = pedestal_pixel_y - 34;
                    box_w = 22;
                    box_h = 34;
                    let sp = &bank.blacksmith_anim[frame_idx % 4];
                    self.render_sprite_mode(fb, sp, box_x, box_y);
                }
                8 => {
                    let sp = &bank.adventurer_anim[frame_idx % 4];
                    self.render_sprite_mode(fb, sp, render_x, render_y);
                }
                9 => {
                    let sp = &bank.witch_anim[frame_idx % 4];
                    self.render_sprite_mode(fb, sp, render_x, render_y);
                }
                10 => {
                    box_x = center_x - 13;
                    box_y = pedestal_pixel_y - 20;
                    box_w = 26;
                    box_h = 20;
                    let sp = match self.state_idx {
                        0 => &bank.sludge_idle[frame_idx % 4],
                        1 | 2 => &bank.sludge_walk[frame_idx % 4],
                        3 => &bank.sludge_walk[1],
                        4 => &bank.sludge_vomit_spit,
                        5 => &bank.sludge_vomit_windup,
                        6 => &bank.sludge_hit,
                        _ => &bank.sludge_death[frame_idx % 3],
                    };
                    self.render_sprite_mode(fb, sp, box_x, box_y);
                }
                11 => {
                    box_x = center_x - 8;
                    box_y = pedestal_pixel_y - 25;
                    box_w = 16;
                    box_h = 25;
                    let sp = match self.state_idx {
                        0 => &bank.skeleton_idle[self.dir_idx][frame_idx % 4],
                        1 | 2 => &bank.skeleton_walk[self.dir_idx][frame_idx % 4],
                        3 => &bank.skeleton_walk[self.dir_idx][1],
                        4 => &bank.skeleton_release[self.dir_idx],
                        5 => &bank.skeleton_draw[self.dir_idx][2],
                        6 => &bank.skeleton_hit[self.dir_idx],
                        _ => &bank.skeleton_death,
                    };
                    self.render_sprite_mode(fb, sp, box_x, box_y);
                }
                12 => {
                    box_x = center_x - 6;
                    box_y = pedestal_pixel_y - if self.state_idx == 7 { 9 } else { 18 };
                    box_w = 12;
                    box_h = 9;
                    let sp = match self.state_idx {
                        4 => &bank.fly_attack[1],
                        5 => &bank.fly_attack[0],
                        6 => &bank.fly_hit,
                        7 => &bank.fly_death,
                        _ => &bank.fly_anim[frame_idx % 2],
                    };
                    bank.fly_shadow.draw(fb, box_x, pedestal_pixel_y - 4, false);
                    self.render_sprite_mode(fb, sp, box_x, box_y);
                }
                _ => {
                    box_x = center_x - 6;
                    box_y = pedestal_pixel_y - 8;
                    box_w = 12;
                    box_h = 8;
                    let sp = match self.state_idx {
                        3 | 4 => &bank.worm_lunge[1],
                        5 => &bank.worm_lunge[0],
                        6 => &bank.worm_hit,
                        7 => &bank.worm_death,
                        _ => &bank.worm_anim[frame_idx % 4],
                    };
                    self.render_sprite_mode(fb, sp, box_x, box_y);
                }
            }
        }

        // Optional hitbox/hurtbox inspection overlay (H)
        if self.show_boxes {
            let (mut hurt, mut hit, mut from_meta) =
                self.clip_boxes(self.character_idx, box_w as f32, box_h as f32);
            if drew_mantle && let Some(mantle) = self.mantle(bank) {
                let clip = mantle.clip(dir, MANTLE_POSES[self.state_idx]);
                let scaled = |bounds: &BoxMeta| BoxMeta {
                    x: bounds.x * 0.5,
                    y: bounds.y * 0.5,
                    w: bounds.w * 0.5,
                    h: bounds.h * 0.5,
                };
                let marked_hurtbox = clip.hurtbox.as_ref().map(scaled);
                hit = clip.hitbox.as_ref().map(scaled);
                from_meta = marked_hurtbox.is_some() || hit.is_some();
                if let Some(bounds) = marked_hurtbox {
                    hurt = bounds;
                }
            }
            fb.draw_rect(
                box_x + hurt.x.round() as i32,
                box_y + hurt.y.round() as i32,
                hurt.w.round().max(1.0) as i32,
                hurt.h.round().max(1.0) as i32,
                Color::rgba(70, 235, 110, 200),
                false,
            );
            if let Some(hb) = hit {
                fb.draw_rect(
                    box_x + hb.x.round() as i32,
                    box_y + hb.y.round() as i32,
                    hb.w.round().max(1.0) as i32,
                    hb.h.round().max(1.0) as i32,
                    Color::rgba(245, 80, 70, 210),
                    false,
                );
            }
            TextRenderer::draw_text(
                fb,
                box_x - 2,
                box_y - 7,
                if from_meta { "[META BOX]" } else { "[PROC BOX]" },
                FontSize::Tiny3x5,
                Color::rgb(120, 235, 145),
            );
        }

        // Optional pivot anchor crosshair (P)
        if self.show_pivot {
            let (pv_x, pv_y) = if drew_mantle {
                (center_x, pedestal_pixel_y)
            } else if let Some(s) = ext_sheet {
                (box_x + s.meta.pivot.0.round() as i32, box_y + s.meta.pivot.1.round() as i32)
            } else {
                (center_x, pedestal_pixel_y - 1)
            };
            fb.draw_line(pv_x - 5, pv_y, pv_x + 5, pv_y, Color::rgb(255, 95, 220));
            fb.draw_line(pv_x, pv_y - 5, pv_x, pv_y + 5, Color::rgb(255, 95, 220));
            fb.set_pixel(pv_x, pv_y, Color::rgb(255, 240, 120));
        }

        // Footer instructions - anchored at bottom of panel
        ui.print_centered(
            py + ph - 2,
            "[A/D] Entity  [W/S] Dir  [1-8/Tab] State  [Space] Pause  [[/]] Step  [F4/Esc] Close",
            Palette::TEXT_GOLD,
            bg,
        );
        ui.print_centered(
            py + ph - 1,
            &format!(
                "[V] Mode:{}  [P] Pivot:{}  [H] Boxes:{}  ·  No opaque UI over stage",
                self.view_mode.label(),
                if self.show_pivot { "ON" } else { "OFF" },
                if self.show_boxes { "ON" } else { "OFF" },
            ),
            Palette::TEXT_MUTED,
            bg,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_controls_step_frames_and_render_with_punched_stage() {
        let bank = SpriteBank::build();
        let mut scene = GalleryScene::new();

        let mut input = InputState::new();
        input.press_key_for_test(VirtualKey::Char(']'));
        scene.update(0.016, &input, &bank);
        assert!(scene.paused && scene.step_manual && scene.frame_step == 1);

        let mut input = InputState::new();
        input.press_key_for_test(VirtualKey::Char('p'));
        input.press_key_for_test(VirtualKey::Char('h'));
        input.press_key_for_test(VirtualKey::Char('v'));
        scene.update(0.016, &input, &bank);
        assert!(scene.show_pivot && scene.show_boxes);
        assert_eq!(scene.view_mode, GalleryViewMode::Emissive);

        for (cols, rows) in [(120, 40), (160, 50), (200, 60)] {
            scene.on_resize(cols, rows * 2);
            let mut fb = Framebuffer::new(cols, rows * 2);
            let mut ui = UiCanvas::new(cols, rows);
            scene.render(&mut fb, &mut ui, &bank);
            let pw = (cols.saturating_sub(12)).min(88);
            let ph = (rows.saturating_sub(6)).min(28);
            let px = (cols.saturating_sub(pw)) / 2;
            let py = (rows.saturating_sub(ph)) / 2;
            // Verify center of preview stage stays transparent in UiCanvas.
            let mid_cell = ui.get_cell((px + pw / 2) as i32, (py + ph / 2) as i32);
            assert!(mid_cell.is_none());
        }
    }
}
