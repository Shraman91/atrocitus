//! Baked scenery shared by both renderers. Coordinates here are visual only.

use super::{Color, ForestPartConfig, ForestPartId, PropType, terrain::grain};

pub(crate) const GLOOMWOOD_POOLS: [(f32, f32, f32); 5] = [
    (0.23, 0.44, 37.0),
    (0.48, 0.34, 34.0),
    (0.34, 0.59, 22.0),
    (0.82, 0.63, 36.0),
    (0.84, 0.47, 27.0),
];
pub(crate) const COLOSSEUM_STATIONS: [(f32, f32); 4] =
    [(24.0, -6.0), (-34.0, 8.0), (-22.0, -26.0), (36.0, 18.0)];

pub fn paint_colosseum(w: usize, h: usize, pixels: &mut [Color]) {
    let [cx, cy] = [w as f32 * 0.5, h as f32 * 0.5];
    let bronze = Color::rgb(153, 109, 69);
    let antique = Color::rgb(132, 120, 115);
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let [x, y] = [(index % w) as f32, (index / w) as f32];
        let [dx, dy] = [(x - cx) / (w as f32 * 0.44), (y - cy) / (h as f32 * 0.38)];
        let ring = dx.hypot(dy);
        if !(0.45..1.22).contains(&ring) || ((x - cx).abs() < 10.0 && y < cy) {
            continue;
        }
        let wedge = (dy.atan2(dx) * 22.0).sin().abs();
        let fleck = 0.8 + 0.22 * grain(index % w / 3, index / w);
        if (0.59..0.635).contains(&ring) || (0.74..0.77).contains(&ring) {
            *pixel = pixel.lerp(bronze.scale(fleck), if wedge < 0.13 { 0.17 } else { 0.53 });
        } else if (0.83..0.94).contains(&ring) || (1.025..1.18).contains(&ring) {
            let tread = (ring * 34.0).fract();
            let shade = if tread < 0.17 {
                0.47
            } else if tread < 0.29 {
                1.12
            } else {
                0.77
            };
            let trim = antique.scale(shade * fleck * if wedge < 0.17 { 0.59 } else { 1.0 });
            *pixel = pixel.lerp(trim, if ring > 1.0 { 0.41 } else { 0.60 });
        } else if ring > 0.48 && wedge < 0.10 && (index / w + index % w) % 21 < 13 {
            *pixel = pixel.scale(0.80);
        }
    }
    let mut ground = GroundArt { w, h, pixels };
    ground.scatter(None);
    for ((dx, dy), ink) in COLOSSEUM_STATIONS.into_iter().zip([
        Color::rgb(143, 100, 70),
        Color::rgb(123, 76, 66),
        Color::rgb(105, 114, 130),
        Color::rgb(110, 77, 118),
    ]) {
        let [x, y] = [(cx + dx).round() as i32, (cy + dy).round() as i32 + 2];
        for sy in -6_i32..=6 {
            for sx in -9_i32..=9 {
                let edge = (sx as f32 / 9.0).hypot(sy as f32 / 6.0);
                if edge < 1.0 {
                    let border = edge > 0.78 && (sx + sy).rem_euclid(5) != 0;
                    ground.tint(x + sx, y + sy, ink, if border { 0.68 } else { 0.28 });
                }
            }
        }
    }
}

pub fn paint_forest(part: &ForestPartConfig, pixels: &mut [Color]) {
    let mut ground = GroundArt {
        w: part.width,
        h: part.height,
        pixels,
    };
    ground.scatter(Some(part));
    // Lay each decorative pavement out around the existing altar anchor.
    if part.id == ForestPartId::Chapel {
        for altar in part
            .props
            .iter()
            .filter(|prop| prop.prop_type == PropType::ChapelAltar)
        {
            let [cx, cy] = [altar.x + 15, altar.y + 24];
            for dy in -7_i32..19 {
                for dx in -20_i32..21 {
                    let edge = dx.abs().max((dy - 5).abs());
                    if edge > 20 || dx.abs() + (dy - 5).abs() > 28 {
                        continue;
                    }
                    let inlay = dx.abs() == 16
                        || (dy - 5).abs() == 11
                        || (dx.abs() + (dy - 5).abs() == 12 && dx.abs() < 11);
                    let color = if inlay {
                        Color::rgb(157, 137, 111)
                    } else {
                        Color::rgb(86, 77, 108)
                    };
                    ground.tint(cx + dx, cy + dy, color, if inlay { 0.60 } else { 0.43 });
                }
            }
        }
    }
}

struct GroundArt<'a> {
    w: usize,
    h: usize,
    pixels: &'a mut [Color],
}

impl GroundArt<'_> {
    fn tint(&mut self, x: i32, y: i32, color: Color, alpha: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let pixel = &mut self.pixels[y as usize * self.w + x as usize];
            if u16::from(pixel.r) + u16::from(pixel.g) + u16::from(pixel.b) > 45 {
                *pixel = pixel.lerp(color, alpha);
            }
        }
    }

    fn scatter(&mut self, part: Option<&ForestPartConfig>) {
        for y in (18..self.h.saturating_sub(20)).step_by(10) {
            for x in (18..self.w.saturating_sub(20)).step_by(10) {
                let n = grain(x / 10 + 11, y / 10 + 29);
                if n < 0.38 {
                    continue;
                }
                let x = x as i32 + (n * 8.0) as i32;
                let y = y as i32 + (grain(x as usize, y) * 9.0) as i32;
                let keep_center = part.and_then(|part| part.stage_center.zip(part.stage_radius));
                if keep_center
                    .is_some_and(|((cx, cy), r)| (x as f32 - cx).hypot(y as f32 - cy) < r + 8.)
                {
                    continue;
                }
                match part.map(|p| p.id) {
                    Some(ForestPartId::AutumnWoods) => {
                        let ink = Color::rgb(115, 42, 27).lerp(Color::rgb(224, 153, 74), n * n);
                        for (i, (dx, dy)) in
                            [(0, 0), (2, -2), (-3, 1), (4, 3)].into_iter().enumerate()
                        {
                            let x = x + dx;
                            let y = y + dy;
                            let tilt = if i % 2 == 0 { 1 } else { -1 };
                            self.tint(x, y + 1, Color::rgb(42, 24, 22), 0.52);
                            self.tint(x, y, ink, 0.70);
                            self.tint(x + tilt, y, ink.scale(0.86), 0.63);
                            self.tint(x + tilt, y - 1, ink.scale(1.18), 0.68);
                        }
                    }
                    Some(ForestPartId::DeepForest) => {
                        let ground = self.pixels[y as usize * self.w + x as usize];
                        if ground.b > ground.g {
                            if n > 0.77 {
                                for dx in -2..=3 {
                                    self.tint(x + dx, y, Color::rgb(91, 140, 153), 0.22);
                                }
                            }
                        } else {
                            for (dx, dy) in [(-1, 1), (0, 0), (1, 0), (2, -1), (4, -2)] {
                                self.tint(x + dx, y + dy, Color::rgb(25, 30, 38), 0.66);
                                self.tint(x + dx - 1, y + dy, Color::rgb(63, 104, 86), 0.44);
                            }
                            if n > 0.86 {
                                self.tint(x, y - 1, Color::rgb(115, 180, 148), 0.72);
                            }
                        }
                    }
                    level => {
                        let moss = match level {
                            None => Color::rgb(101, 96, 68),
                            Some(ForestPartId::CastleKeep) => Color::rgb(83, 71, 92),
                            _ => Color::rgb(74, 98, 76),
                        };
                        let sign = if n > 0.65 { 1 } else { -1 };
                        if n > 0.57 {
                            for (dx, dy) in [(0, 0), (1, 0), (2, 1), (2, 2), (3, 3), (4, 3)] {
                                self.tint(x + sign * dx, y + dy, Color::rgb(33, 29, 36), 0.55);
                                self.tint(x + sign * dx - 1, y + dy + 1, moss, 0.31);
                            }
                        } else {
                            for (dx, dy) in [(0, 0), (1, 0), (-2, 1), (2, 1), (0, 2)] {
                                self.tint(x + dx, y + dy, moss, 0.37);
                            }
                        }
                    }
                }
            }
        }
    }
}
