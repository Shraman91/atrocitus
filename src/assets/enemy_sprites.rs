//! Forest enemy plates shared by the software renderer and native GPU atlas.
//!
//! Each frame keeps the same logical size and bottom-center anchor. A dot is
//! transparent, and embers and poison highlights carry an emissive mask.

use super::character_ink::ink;
use super::enemy_plates::*;
use crate::assets::sprites::Sprite;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;

pub type Rgb = [u8; 3];

pub fn palette(ch: char) -> Option<Rgb> {
    ink(ch)
}

/// Characters that glow by themselves.
pub fn is_emissive(ch: char) -> bool {
    matches!(ch, 'e' | 'v')
}

#[derive(Clone, Copy)]
pub struct CharSprite {
    pub name: &'static str,
    pub frames: &'static [&'static [&'static str]],
    /// Number of leading frames that form the ambient animation.
    ambient_frames: usize,
    /// Seconds each frame is shown when looping.
    pub frame_secs: f32,
}

impl CharSprite {
    /// (width, height) in pixels.
    pub fn size(&self) -> (usize, usize) {
        let f = self.frames[0];
        (f.first().map_or(0, |r| r.chars().count()), f.len())
    }

    /// Frame to show at time `t` (seconds), looping.
    pub fn frame_at(&self, t: f32) -> &'static [&'static str] {
        let i = ((t / self.frame_secs).max(0.0) as usize) % self.ambient_frames;
        self.frames[i]
    }

    /// Convert a given frame to an engine `Sprite`.
    pub fn to_sprite(self, frame: usize) -> Sprite {
        let (w, h) = self.size();
        let mut sp = Sprite::new(w, h);
        let rows = self.frames[frame % self.frames.len()];
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if let Some(rgb) = palette(ch) {
                    sp.set_pixel(x, y, Color::rgb(rgb[0], rgb[1], rgb[2]));
                }
            }
        }
        sp
    }

    /// Draw frame `frame` with its bottom-centre at (feet_x, feet_y).
    /// `put(x, y, colour, emissive)` is called for every visible pixel; `flip_x` mirrors the sprite.
    pub fn draw_frame<F: FnMut(i32, i32, Rgb, bool)>(
        &self,
        frame: usize,
        feet_x: i32,
        feet_y: i32,
        flip_x: bool,
        mut put: F,
    ) {
        let rows = self.frames[frame % self.frames.len()];
        let (w, h) = self.size();
        let x0 = feet_x - (w as i32) / 2;
        let y0 = feet_y - h as i32;
        for (j, row) in rows.iter().enumerate() {
            for (i, ch) in row.chars().enumerate() {
                if let Some(rgb) = palette(ch) {
                    let dx = if flip_x { w - 1 - i } else { i };
                    put(x0 + dx as i32, y0 + j as i32, rgb, is_emissive(ch));
                }
            }
        }
    }

    /// Draw the looping animation at time `t`.
    pub fn draw<F: FnMut(i32, i32, Rgb, bool)>(&self, t: f32, feet_x: i32, feet_y: i32, flip_x: bool, put: F) {
        let i = ((t / self.frame_secs).max(0.0) as usize) % self.ambient_frames;
        self.draw_frame(i, feet_x, feet_y, flip_x, put);
    }

    /// Helper to draw directly onto a Framebuffer
    pub fn draw_to_framebuffer(&self, t: f32, feet_x: i32, feet_y: i32, flip_x: bool, fb: &mut Framebuffer) {
        self.draw(t, feet_x, feet_y, flip_x, |x, y, rgb, _emissive| {
            fb.set_pixel(x, y, Color::rgb(rgb[0], rgb[1], rgb[2]));
        });
    }
}

pub(super) const SLUDGE_WINDUP: usize = 4;
pub(super) const SLUDGE_SPIT: usize = 5;
pub(super) const SLUDGE_HIT: usize = 6;
pub(super) const SLUDGE_SPILL_START: usize = 7;
pub(crate) const ARCHER_DRAW: usize = 2;
pub(crate) const ARCHER_RELEASE: usize = 3;
pub(crate) const ARCHER_HIT: usize = 4;
pub(super) const ARCHER_FALLEN: usize = 5;
pub(crate) const FLY_WINDUP: usize = 2;
pub(crate) const FLY_DIVE: usize = 3;
pub(super) const FLY_FALLEN: usize = 4;
pub(crate) const WORM_WINDUP: usize = 3;
pub(crate) const WORM_LUNGE: usize = 4;
pub(super) const WORM_FALLEN: usize = 5;

pub const SLUDGE: CharSprite = CharSprite {
    name: "acid sludge",
    frames: &[
        SLUDGE_0, SLUDGE_1, SLUDGE_2, SLUDGE_3, SLUDGE_4, SLUDGE_5, SLUDGE_6, SLUDGE_7, SLUDGE_8,
        SLUDGE_9,
    ],
    ambient_frames: 4,
    frame_secs: 0.18,
};

pub const SKELETON: CharSprite = CharSprite {
    name: "bogged archer",
    frames: &[
        SKELETON_0, SKELETON_1, SKELETON_2, SKELETON_3, SKELETON_4, SKELETON_5,
    ],
    ambient_frames: 2,
    frame_secs: 0.22,
};

pub const FLY: CharSprite = CharSprite {
    name: "carrion fly",
    frames: &[FLY_0, FLY_1, FLY_2, FLY_3, FLY_4],
    ambient_frames: 2,
    frame_secs: 1.0 / 12.0,
};

pub const WORM: CharSprite = CharSprite {
    name: "corpse worm",
    frames: &[WORM_0, WORM_1, WORM_2, WORM_3, WORM_4, WORM_5],
    ambient_frames: 3,
    frame_secs: 1.0 / 7.0,
};

pub const ALL: &[&CharSprite] = &[&SLUDGE, &SKELETON, &FLY, &WORM];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_rectangular_same_size_and_use_known_colours() {
        for s in ALL {
            let (w, h) = s.size();
            assert!(w > 0 && h > 0 && s.frames.len() >= 2, "{}", s.name);
            for f in s.frames {
                assert_eq!(f.len(), h, "{} height", s.name);
                for r in f.iter() {
                    assert_eq!(r.chars().count(), w, "{} width", s.name);
                    assert!(r.chars().all(|c| c == '.' || palette(c).is_some()), "{} colour", s.name);
                }
            }
        }
    }

    #[test]
    fn draw_stays_inside_the_sprite_box() {
        let s = &SKELETON;
        let (w, h) = s.size();
        let mut n = 0;
        s.draw(0.0, 100, 200, false, |x, y, _, _| {
            n += 1;
            assert!(x >= 100 - w as i32 / 2 && x < 100 + w as i32 && y >= 200 - h as i32 && y < 200);
        });
        assert!(n > 50);
    }
}
