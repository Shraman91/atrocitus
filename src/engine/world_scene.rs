//! World submission in simulation units. The target resolution is
//! chosen later by the presenter and never feeds into simulation or picking.

use super::world_mesh::WorldMesh;
use super::{Color, lighting::PointLight, world_ink::WorldInk};
use crate::assets::{enemy_sprites::CharSprite, mantles::MantleFrame, sprites::Sprite};
use crate::game::camera::encounter::View;
use std::sync::atomic::{AtomicU64, Ordering};

pub fn next_ground_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub struct Ground<'a> {
    pub generation: u64,
    pub size: [u32; 2],
    pub pixels: &'a [Color],
}

pub struct WorldView<'a> {
    pub ground: Ground<'a>,
    pub mesh: &'a WorldMesh,
    pub player_anchor: [f32; 2],
    pub camera: [f32; 4],
    pub arena: Option<View>,
    pub ambient: Color,
    pub atmosphere: Atmosphere,
    pub fog: Option<crate::game::world::authoring::RoomFog>,
    pub time: f32,
    pub fade: f32,
    pub corruption: f32,
    pub flash: f32,
    pub damage_flash: f32,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Atmosphere {
    #[default]
    Neutral,
    Chapel,
    Keep,
    Colosseum,
    Autumn,
    Gloomwood,
}

impl Atmosphere {
    pub fn renderer_name(self) -> &'static str {
        match self {
            Self::Neutral => "native-world",
            Self::Chapel => "native-chapel",
            Self::Keep => "native-keep",
            Self::Colosseum => "native-colosseum",
            Self::Autumn => "native-autumn",
            Self::Gloomwood => "native-gloomwood",
        }
    }
}

#[derive(Clone, Copy)]
pub struct ImageId(pub u32);

pub enum ImageSource<'a> {
    Sprite(&'a Sprite),
    Glow(&'a Sprite),
    Mantle(&'a MantleFrame),
    Grid(&'static CharSprite, usize),
    Encounter(&'static crate::assets::boss_sprites::CharSprite, usize),
}

pub trait WorldImages {
    fn resolve(&mut self, source: ImageSource<'_>) -> Option<ImageId>;
}

#[derive(Clone, Copy)]
pub enum Shape {
    Image(ImageId, bool),
    DissolvingRig {
        image: ImageId,
        flip: bool,
        ash: f32,
        scale: f32,
    },
    Solid,
    Ellipse,
    Ring,
    Line([f32; 4]),
    GateMist,
    Liquid,
    Mote,
    CombatMote,
    Sector {
        inner: f32,
        angle: f32,
        half: f32,
    },
}

#[derive(Clone, Copy)]
pub struct Quad {
    pub rect: [f32; 4],
    pub shape: Shape,
    pub color: Color,
    pub placement: Placement,
    pub bias: f32,
    pub unlit: bool,
    pub transparent: bool,
    pub additive: bool,
}

#[derive(Clone, Copy)]
pub enum Placement {
    Ground,
    Elevated { height: f32 },
    Billboard { z: f32 },
    CameraFacing { anchor: [f32; 2] },
    Overlay { depth: f32 },
}

#[derive(Default)]
pub struct WorldDraws {
    pub quads: Vec<Quad>,
    pub lights: Vec<PointLight>,
}

pub struct WorldList<'a> {
    pub draws: &'a mut WorldDraws,
    images: &'a mut dyn WorldImages,
    pub camera: [f32; 4],
    pub arena: Option<View>,
    placement: Placement,
    sequence: u32,
    unlit: bool,
}

impl<'a> WorldList<'a> {
    pub fn new(draws: &'a mut WorldDraws, images: &'a mut dyn WorldImages) -> Self {
        draws.quads.clear();
        draws.lights.clear();
        Self {
            draws,
            images,
            camera: [0.0; 4],
            arena: None,
            placement: Placement::Ground,
            sequence: 0,
            unlit: false,
        }
    }

    pub fn ground(&mut self) {
        self.placement = Placement::Ground;
        self.unlit = false;
    }

    /// An upright sheet in the X/height plane with its feet at world Z.
    pub fn billboard(&mut self, z: f32) {
        self.placement = Placement::Billboard { z };
        self.unlit = false;
    }

    pub fn camera_facing(&mut self, anchor: [f32; 2]) {
        self.placement = Placement::CameraFacing { anchor };
        self.unlit = false;
    }

    pub fn overlay(&mut self, depth: f32) {
        self.placement = Placement::Overlay { depth };
        self.unlit = true;
    }

    fn visible(&self, [mut x, mut y, mut w, mut h]: [f32; 4]) -> bool {
        if let Some(view) = self.arena {
            match self.placement {
                Placement::CameraFacing { anchor } => {
                    if view.w_at(view.depth(anchor[0], anchor[1])) < 0.15 {
                        return false;
                    }
                    let (sx, sy, scale) = view.project(anchor[0], anchor[1]);
                    x = sx + x * scale;
                    y = sy + y * scale;
                    w *= scale;
                    h *= scale;
                }
                Placement::Ground | Placement::Elevated { .. } => {
                    let corners = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)];
                    if corners
                        .iter()
                        .all(|&(x, y)| view.w_at(view.depth(x, y)) < 0.15)
                    {
                        return false;
                    }
                    if corners
                        .iter()
                        .any(|&(x, y)| view.w_at(view.depth(x, y)) < 0.15)
                    {
                        return true;
                    }
                    let bounds = corners.into_iter().map(|(x, y)| view.project(x, y)).fold(
                        [
                            f32::INFINITY,
                            f32::INFINITY,
                            f32::NEG_INFINITY,
                            f32::NEG_INFINITY,
                        ],
                        |[l, t, r, b], (sx, sy, _)| [l.min(sx), t.min(sy), r.max(sx), b.max(sy)],
                    );
                    [x, y, w, h] = [
                        bounds[0],
                        bounds[1],
                        bounds[2] - bounds[0],
                        bounds[3] - bounds[1],
                    ];
                }
                _ => {}
            }
        }
        let [left, top, width, height] = self.camera;
        x + w > left && y + h > top && x < left + width && y < top + height
    }

    fn push(&mut self, rect: [f32; 4], shape: Shape, color: Color, additive: bool) {
        if color.a == 0 || !self.visible(rect) {
            return;
        }
        self.sequence += 1;
        self.draws.quads.push(Quad {
            rect,
            shape,
            color,
            placement: self.placement,
            bias: 0.000_08 + self.sequence as f32 * 0.000_000_4,
            unlit: self.unlit,
            transparent: color.a < 255 || additive,
            additive,
        });
    }

    fn image(&mut self, source: ImageSource<'_>, rect: [f32; 4], flip: bool, alpha: u8) {
        if self.visible(rect)
            && let Some(id) = self.images.resolve(source)
        {
            self.push(
                rect,
                Shape::Image(id, flip),
                Color::rgba(255, 255, 255, alpha),
                false,
            );
        }
    }

    pub fn grid(
        &mut self,
        sprite: &'static CharSprite,
        frame: usize,
        feet: (i32, i32),
        flip: bool,
    ) {
        let (w, h) = sprite.size();
        self.image(
            ImageSource::Grid(sprite, frame % sprite.frames.len()),
            [
                (feet.0 - w as i32 / 2) as f32,
                (feet.1 - h as i32) as f32,
                w as f32,
                h as f32,
            ],
            flip,
            255,
        );
    }

    pub fn glow_sprite(&mut self, sprite: &Sprite, x: i32, y: i32, alpha: u8) {
        self.image(
            ImageSource::Glow(sprite),
            [
                x as f32,
                y as f32,
                sprite.width as f32,
                sprite.height as f32,
            ],
            false,
            alpha,
        );
    }

    pub fn encounter_sprite(
        &mut self,
        sprite: &'static crate::assets::boss_sprites::CharSprite,
        frame: usize,
        offset: [f32; 2],
        scale: f32,
        flip: bool,
        alpha: u8,
    ) {
        let (w, h) = sprite.size();
        self.image(
            ImageSource::Encounter(sprite, frame % sprite.frames.len()),
            [
                offset[0] * scale,
                offset[1] * scale,
                w as f32 * scale,
                h as f32 * scale,
            ],
            flip,
            alpha,
        );
    }

    pub fn dissolving_rig(
        &mut self,
        sprite: &'static crate::assets::boss_sprites::CharSprite,
        frame: usize,
        offset: [f32; 2],
        scale: f32,
        flip: bool,
        ash: f32,
    ) {
        if ash <= 0.0 {
            self.encounter_sprite(sprite, frame, offset, scale, flip, 255);
            return;
        }
        let (w, h) = sprite.size();
        let rect = [
            offset[0] * scale,
            offset[1] * scale,
            w as f32 * scale,
            h as f32 * scale,
        ];
        if ash < 1.0
            && self.visible(rect)
            && let Some(image) = self.images.resolve(ImageSource::Encounter(sprite, frame))
        {
            self.push(
                rect,
                Shape::DissolvingRig {
                    image,
                    flip,
                    ash,
                    scale,
                },
                Color::rgba(255, 255, 255, 254),
                false,
            );
        }
    }

    pub fn sector(
        &mut self,
        center: (f32, f32),
        range: (f32, f32),
        direction: (f32, f32),
        color: Color,
    ) {
        let (inner, outer) = range;
        if outer <= 0.0 {
            return;
        }
        self.push(
            [center.0 - outer, center.1 - outer, outer * 2.0, outer * 2.0],
            Shape::Sector {
                inner: inner / outer,
                angle: direction.0,
                half: direction.1,
            },
            color,
            false,
        );
    }

    pub fn combat_sector(
        &mut self,
        center: (f32, f32),
        height: f32,
        radius: f32,
        direction: (f32, f32),
        color: Color,
    ) {
        self.placement = Placement::Elevated { height };
        self.unlit = true;
        self.sector(center, ((radius - 1.8).max(0.0), radius), direction, color);
    }

    pub fn combat_mote(&mut self, [x, y, height]: [f32; 3], radius: f32, color: Color) {
        self.placement = Placement::Elevated { height };
        self.unlit = true;
        self.push(
            [x - radius, y - radius, radius * 2.0, radius * 2.0],
            Shape::CombatMote,
            color,
            false,
        );
    }

    pub fn solid(&mut self, rect: [i32; 4], color: Color) {
        self.push(rect.map(|v| v as f32), Shape::Solid, color, false);
    }

    pub fn gate_mist(&mut self, rect: [i32; 4]) {
        self.push(
            rect.map(|v| v as f32),
            Shape::GateMist,
            Color::rgba(119, 114, 183, 148),
            false,
        );
    }
}

impl WorldInk for WorldList<'_> {
    fn liquid(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color) {
        self.push(
            [
                (x - rx) as f32,
                (y - ry) as f32,
                (2 * rx + 1) as f32,
                (2 * ry + 1) as f32,
            ],
            Shape::Liquid,
            color,
            false,
        );
    }

    fn mantle(
        &mut self,
        frame: &MantleFrame,
        feet: (i32, i32),
        ground_z: f32,
        flip: bool,
        alpha: u8,
    ) {
        let placement = self.placement;
        if self.arena.is_none() {
            self.placement = Placement::Billboard { z: ground_z };
        }
        self.image(
            ImageSource::Mantle(frame),
            frame.world_rect(feet, flip).map(|v| v as f32),
            flip,
            alpha,
        );
        self.placement = placement;
    }

    fn sprite(&mut self, sprite: &Sprite, x: i32, y: i32, flip: bool, alpha: u8) {
        self.image(
            ImageSource::Sprite(sprite),
            [
                x as f32,
                y as f32,
                sprite.width as f32,
                sprite.height as f32,
            ],
            flip,
            alpha,
        );
    }

    fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        self.solid([x, y, 1, 1], color);
    }

    fn sprite_at_ground(
        &mut self,
        sprite: &Sprite,
        position: (i32, i32),
        ground_z: f32,
        flip: bool,
        alpha: u8,
    ) {
        let placement = self.placement;
        if self.arena.is_none() {
            self.placement = Placement::Billboard { z: ground_z };
        }
        self.sprite(sprite, position.0, position.1, flip, alpha);
        self.placement = placement;
    }

    fn set_pixel_blend(&mut self, x: i32, y: i32, color: Color) {
        self.set_pixel(x, y, color);
    }

    fn set_pixel_add(&mut self, x: i32, y: i32, color: Color) {
        self.push([x as f32, y as f32, 1.0, 1.0], Shape::Solid, color, true);
    }

    fn in_bounds(&self, x: i32, y: i32) -> bool {
        self.visible([x as f32, y as f32, 1.0, 1.0])
    }

    fn draw_ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color) {
        self.push(
            [
                (x - rx) as f32,
                (y - ry) as f32,
                (2 * rx + 1) as f32,
                (2 * ry + 1) as f32,
            ],
            Shape::Ellipse,
            color,
            false,
        );
    }

    fn contact_shadow(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color) {
        let placement = self.placement;
        self.placement = Placement::Ground;
        let [ox, oz] = if let Placement::CameraFacing { anchor } = placement {
            anchor
        } else {
            [0.0; 2]
        };
        self.draw_ellipse(x + ox.round() as i32, y + oz.round() as i32, rx, ry, color);
        self.placement = placement;
    }

    fn draw_circle(&mut self, x: i32, y: i32, r: i32, color: Color, filled: bool) {
        if filled {
            self.draw_ellipse(x, y, r, r, color);
        } else {
            self.push(
                [
                    (x - r) as f32,
                    (y - r) as f32,
                    (2 * r + 1) as f32,
                    (2 * r + 1) as f32,
                ],
                Shape::Ring,
                color,
                false,
            );
        }
    }

    fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Color) {
        let (x, y) = (x0.min(x1), y0.min(y1));
        self.push(
            [
                (x - 1) as f32,
                (y - 1) as f32,
                ((x0 - x1).abs() + 3) as f32,
                ((y0 - y1).abs() + 3) as f32,
            ],
            Shape::Line([
                x0 as f32 + 0.5,
                y0 as f32 + 0.5,
                x1 as f32 + 0.5,
                y1 as f32 + 0.5,
            ]),
            color,
            false,
        );
    }

    fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color, filled: bool) {
        if filled {
            self.solid([x, y, w, h], color);
        } else {
            self.solid([x, y, w, 1], color);
            self.solid([x, y + h - 1, w, 1], color);
            self.solid([x, y + 1, 1, h - 2], color);
            self.solid([x + w - 1, y + 1, 1, h - 2], color);
        }
    }
}
