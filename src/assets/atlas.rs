//! Deterministic shelf-packing sprite atlas builder producing a single RGBA
//! texture buffer plus normalized UV rects shared by CPU inspection and GPU batching.

use super::sprites::Sprite;
use crate::engine::color::Color;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasRect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl AtlasRect {
    /// Returns `[u0, v0, u1, v1]` normalized coordinates inside an atlas of size `(aw, ah)`.
    pub fn normalized_uv(&self, atlas_w: usize, atlas_h: usize) -> [f32; 4] {
        let aw = atlas_w.max(1) as f32;
        let ah = atlas_h.max(1) as f32;
        [
            self.x as f32 / aw,
            self.y as f32 / ah,
            (self.x + self.width) as f32 / aw,
            (self.y + self.height) as f32 / ah,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct SpriteAtlas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Color>,
    pub rects: HashMap<String, AtlasRect>,
}

impl SpriteAtlas {
    /// Shelf-packs `entries` into an atlas with `padding` transparent pixels between sprites.
    /// Tallest sprites are placed first for compact packing.
    pub fn pack(entries: &[(&str, &Sprite)], max_width: usize, padding: usize) -> Result<Self, String> {
        if entries.is_empty() {
            return Ok(Self {
                width: 1,
                height: 1,
                pixels: vec![Color::TRANSPARENT],
                rects: HashMap::new(),
            });
        }
        let max_w = max_width.max(1);
        let mut sorted: Vec<(&str, &Sprite)> = entries.to_vec();
        sorted.sort_by(|a, b| b.1.height.cmp(&a.1.height).then_with(|| a.0.cmp(b.0)));

        let mut placements: Vec<(&str, &Sprite, AtlasRect)> = Vec::with_capacity(sorted.len());
        let mut cursor_x = padding;
        let mut cursor_y = padding;
        let mut shelf_h = 0usize;
        let mut used_w = 0usize;

        for (name, sprite) in sorted {
            if sprite.width + padding * 2 > max_w {
                return Err(format!(
                    "sprite '{name}' ({}px wide) exceeds atlas max_width {max_w}px with padding {padding}",
                    sprite.width
                ));
            }
            if cursor_x + sprite.width + padding > max_w {
                cursor_x = padding;
                cursor_y += shelf_h + padding;
                shelf_h = 0;
            }
            let rect = AtlasRect {
                x: cursor_x,
                y: cursor_y,
                width: sprite.width,
                height: sprite.height,
            };
            placements.push((name, sprite, rect));
            cursor_x += sprite.width + padding;
            used_w = used_w.max(cursor_x);
            shelf_h = shelf_h.max(sprite.height);
        }

        let atlas_w = used_w.max(1);
        let atlas_h = (cursor_y + shelf_h + padding).max(1);
        let mut pixels = vec![Color::TRANSPARENT; atlas_w * atlas_h];
        let mut rects = HashMap::with_capacity(placements.len());

        for (name, sprite, rect) in placements {
            for sy in 0..sprite.height {
                let dst_row = (rect.y + sy) * atlas_w + rect.x;
                let src_row = sy * sprite.width;
                pixels[dst_row..dst_row + sprite.width]
                    .copy_from_slice(&sprite.pixels[src_row..src_row + sprite.width]);
            }
            rects.insert(name.to_string(), rect);
        }

        Ok(Self {
            width: atlas_w,
            height: atlas_h,
            pixels,
            rects,
        })
    }

    pub fn get(&self, name: &str) -> Option<AtlasRect> {
        self.rects.get(name).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_packs_sprites_without_overlap_and_preserves_pixels() {
        let mut a = Sprite::new(18, 30);
        a.set_pixel(5, 10, Color::rgb(255, 120, 40));
        let mut b = Sprite::new(22, 34);
        b.set_pixel(11, 17, Color::rgb(60, 200, 240));
        let mut c = Sprite::new(26, 20);
        c.set_pixel(1, 1, Color::rgb(130, 250, 90));

        let atlas = SpriteAtlas::pack(&[("hero", &a), ("smith", &b), ("sludge", &c)], 64, 1).unwrap();
        let all: Vec<AtlasRect> = atlas.rects.values().copied().collect();
        for i in 0..all.len() {
            assert!(all[i].x + all[i].width <= atlas.width);
            assert!(all[i].y + all[i].height <= atlas.height);
            for j in (i + 1)..all.len() {
                let (r1, r2) = (all[i], all[j]);
                let overlaps = r1.x < r2.x + r2.width
                    && r1.x + r1.width > r2.x
                    && r1.y < r2.y + r2.height
                    && r1.y + r1.height > r2.y;
                assert!(!overlaps, "atlas rects overlap: {r1:?} vs {r2:?}");
            }
        }

        let ra = atlas.get("hero").unwrap();
        assert_eq!(atlas.pixels[(ra.y + 10) * atlas.width + (ra.x + 5)], Color::rgb(255, 120, 40));
        let rb = atlas.get("smith").unwrap();
        assert_eq!(atlas.pixels[(rb.y + 17) * atlas.width + (rb.x + 11)], Color::rgb(60, 200, 240));
        let uv = ra.normalized_uv(atlas.width, atlas.height);
        assert!(uv[0] >= 0.0 && uv[2] <= 1.0 && uv[1] >= 0.0 && uv[3] <= 1.0);
    }
}
