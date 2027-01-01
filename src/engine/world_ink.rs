//! Drawing operations shared by world sprites and combat effects.

use super::{Color, Framebuffer};
use crate::assets::mantles::MantleFrame;
use crate::assets::sprites::Sprite;

pub(crate) trait WorldInk {
    fn sprite(&mut self, sprite: &Sprite, x: i32, y: i32, flip: bool, alpha: u8);
    fn mantle(
        &mut self,
        frame: &MantleFrame,
        feet: (i32, i32),
        ground_z: f32,
        flip: bool,
        alpha: u8,
    );
    fn sprite_at_ground(
        &mut self,
        sprite: &Sprite,
        position: (i32, i32),
        _ground_z: f32,
        flip: bool,
        alpha: u8,
    ) {
        self.sprite(sprite, position.0, position.1, flip, alpha);
    }
    fn set_pixel(&mut self, x: i32, y: i32, color: Color);
    fn set_pixel_blend(&mut self, x: i32, y: i32, color: Color);
    fn set_pixel_add(&mut self, x: i32, y: i32, color: Color);
    fn in_bounds(&self, x: i32, y: i32) -> bool;
    fn draw_ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color);
    fn liquid(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color) {
        self.draw_ellipse(x, y, rx, ry, color);
    }
    fn contact_shadow(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color) {
        self.draw_ellipse(x, y, rx, ry, color);
    }
    fn draw_circle(&mut self, x: i32, y: i32, r: i32, color: Color, filled: bool);
    fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Color);
    fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color, filled: bool);
}

impl WorldInk for Framebuffer {
    fn sprite(&mut self, sprite: &Sprite, x: i32, y: i32, flip: bool, alpha: u8) {
        if alpha == 255 {
            sprite.draw(self, x, y, flip);
        } else {
            sprite.draw_alpha(self, x, y, flip, alpha);
        }
    }

    fn mantle(
        &mut self,
        frame: &MantleFrame,
        feet: (i32, i32),
        _ground_z: f32,
        flip: bool,
        alpha: u8,
    ) {
        let [x, y, width, _] = frame.world_rect(feet, flip);
        self.sprite(&frame.terminal, x, y, flip, alpha);
        if alpha != 255 {
            return;
        }
        let width = width as usize;
        for &source in &frame.terminal_glows {
            let col = source % width;
            let sx = x + if flip { width - 1 - col } else { col } as i32;
            let sy = y + (source / width) as i32;
            if self.in_bounds(sx, sy) {
                let index = sy as usize * self.width + sx as usize;
                self.emissive_marks.push((index, self.pixels[index]));
            }
        }
    }

    fn set_pixel_blend(&mut self, x: i32, y: i32, color: Color) {
        self.set_pixel_blend(x, y, color);
    }
    fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        self.set_pixel(x, y, color);
    }

    fn set_pixel_add(&mut self, x: i32, y: i32, color: Color) {
        self.set_pixel_add(x, y, color);
    }

    fn in_bounds(&self, x: i32, y: i32) -> bool {
        self.in_bounds(x, y)
    }

    fn draw_ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color) {
        self.draw_ellipse(x, y, rx, ry, color);
    }

    fn draw_circle(&mut self, x: i32, y: i32, r: i32, color: Color, filled: bool) {
        self.draw_circle(x, y, r, color, filled);
    }

    fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Color) {
        self.draw_line(x0, y0, x1, y1, color);
    }

    fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color, filled: bool) {
        self.draw_rect(x, y, w, h, color, filled);
    }
}
