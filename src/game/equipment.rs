use super::classes::ClassKind;
use crate::assets::sprites::{Direction4, Sprite};
use crate::engine::{framebuffer::Framebuffer, world_ink::WorldInk};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayerKind {
    Head,
    Torso,
    Cape,
    MainHand,
    OffHand,
    Accessory,
}

pub struct LayeredGear {
    pub class: ClassKind,
    pub head: Option<Sprite>,
    pub torso: Option<Sprite>,
    pub cape: Option<Sprite>,
    pub main_hand: Option<Sprite>,
    pub off_hand: Option<Sprite>,
    pub accessory: Option<Sprite>,
}

impl LayeredGear {
    pub fn empty() -> Self {
        Self {
            class: ClassKind::Wanderer,
            head: None,
            torso: None,
            cape: None,
            main_hand: None,
            off_hand: None,
            accessory: None,
        }
    }

    /// Tries loading a custom PNG override for a gear layer, e.g. `assets/classes/mage/head.png`.
    pub fn try_load_png_override(class_id: &str, layer: LayerKind) -> Option<Sprite> {
        let layer_name = match layer {
            LayerKind::Head => "head",
            LayerKind::Torso => "torso",
            LayerKind::Cape => "cape",
            LayerKind::MainHand => "main_hand",
            LayerKind::OffHand => "off_hand",
            LayerKind::Accessory => "accessory",
        };
        let path_str = format!("assets/classes/{}/{}.png", class_id, layer_name);
        let path = Path::new(&path_str);
        if path.exists() {
            Sprite::load_png(path).ok()
        } else {
            None
        }
    }

    /// Composites all equipped layers in proper depth order for the given facing direction.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_composite(
        &self,
        fb: &mut Framebuffer,
        body_sprite: &Sprite,
        gear_sprites: &[Option<&Sprite>], // [head, torso, cape, main_hand, off_hand, accessory]
        draw_x: i32,
        draw_y: i32,
        dir: Direction4,
        flip_x: bool,
    ) {
        self.draw_layers(fb, body_sprite, gear_sprites, (draw_x, draw_y), dir, flip_x);
    }

    pub(crate) fn draw_layers(
        &self,
        target: &mut impl WorldInk,
        body: &Sprite,
        layers: &[Option<&Sprite>],
        position: (i32, i32),
        dir: Direction4,
        flip: bool,
    ) {
        let (head, torso, cape, main, off, accessory) = (
            layers[0], layers[1], layers[2], layers[3], layers[4], layers[5],
        );
        let body = Some(body);
        let ordered = match dir {
            Direction4::South | Direction4::SouthEast => {
                [cape, body, torso, head, off, main, accessory]
            }
            Direction4::North => [main, off, body, torso, head, cape, accessory],
            Direction4::East => [cape, off, body, torso, head, main, accessory],
        };
        for sprite in ordered.into_iter().flatten() {
            target.sprite(sprite, position.0, position.1, flip, 255);
        }
    }
}
