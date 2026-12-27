use super::{Color, ForestPartConfig, ForestPartId};

pub(super) fn paint_keep(part: &ForestPartConfig, pixels: &mut [Color]) {
    let stage = part
        .stage_center
        .zip(part.stage_radius)
        .filter(|&(_, r)| r > 0.);
    for y in 14..part.height.saturating_sub(14) {
        for x in 14..part.width.saturating_sub(14) {
            let (u, v) = (x as f32, y as f32);
            let row = y / 11;
            let stagger = if row % 2 == 0 { x } else { x + 10 };
            let pillar_moss =
                (0.6 * (u * 0.047 + v * 0.092).sin() + 0.4 * (u * 0.08 - v * 0.041).cos()).max(0.);
            let mut stone = if stagger % 20 == 0 || y % 11 == 0 {
                Color::rgb(30, 33, 46)
            } else if stagger % 20 == 1 || y % 11 == 1 {
                Color::rgb(89, 90, 108)
            } else {
                let shade = 0.84 + grain(stagger / 20, row) * 0.27;
                Color::rgb(65, 68, 85).scale(shade)
            };
            stone = stone.lerp(Color::rgb(56, 71, 66), pillar_moss * 0.62);
            if let Some(((cx, cy), radius)) = stage {
                let (dx, dy) = (u - cx, v - cy);
                let distance = dx.hypot(dy);
                let r = dx.hypot(dy / 0.79);
                let angle = dy.atan2(dx);
                let joint = (angle * 12.).sin().abs();
                let ward = radius + 4.;
                if (dy <= 0. || dx.abs() >= 12.)
                    && ((distance - ward).abs() < 0.85
                        || ((ward - 4. ..ward + 3.).contains(&distance) && joint < 0.12))
                {
                    stone = Color::rgb(174, 128, 77);
                } else if r < radius {
                    let inset = radius - r;
                    let gold = Color::rgb(160, 117, 75);
                    stone = if inset < 2. || (6. ..7.4).contains(&inset) {
                        Color::rgb(145, 133, 128).scale(0.84 + dy / (radius * 5.))
                    } else if inset < 10. {
                        Color::rgb(57, 51, 68).scale(0.86 + 0.23 * joint)
                    } else if (r - radius * 0.64).abs() < 0.85
                        || (r - radius * 0.38).abs() < 0.9
                        || ((radius * 0.41..radius * 0.61).contains(&r) && joint < 0.16)
                    {
                        gold
                    } else if r < radius * 0.35 {
                        let crest = radius * (0.15 + 0.16 * (angle * 4.).cos().powi(2));
                        if (r - crest).abs() < 1.2 || r < 3. {
                            gold
                        } else {
                            Color::rgb(91, 49, 61)
                        }
                    } else {
                        stone.lerp(Color::rgb(104, 99, 117), 0.38)
                    };
                } else if (r - radius) < 4. {
                    stone = stone.scale(0.67);
                }
            }
            pixels[y * part.width + x] = stone.scale(0.95 + grain(x, y) * 0.10);
        }
    }
}

pub(super) fn paint_trails(part: &ForestPartConfig, pixels: &mut [Color]) {
    if part.trails.is_empty() {
        return;
    }
    let (w, h) = (part.width, part.height);
    let (surface, trim) = match part.id {
        ForestPartId::Chapel => (Color::rgb(113, 105, 116), Color::rgb(72, 68, 82)),
        ForestPartId::AutumnWoods => (Color::rgb(141, 98, 64), Color::rgb(110, 69, 35)),
        ForestPartId::DeepForest => (Color::rgb(84, 107, 94), Color::rgb(48, 84, 74)),
        ForestPartId::CastleKeep => (Color::rgb(114, 111, 122), Color::rgb(94, 75, 65)),
    };
    let mut distances = vec![f32::INFINITY; pixels.len()];
    for trail in &part.trails {
        for span in trail.windows(2) {
            let [(ax, ay), (bx, by)] = [span[0], span[1]];
            let (dx, dy) = (bx - ax, by - ay);
            let length_sq = dx * dx + dy * dy;
            if length_sq <= f32::EPSILON {
                continue;
            }
            for y in ((ay.min(by) - 12.) as usize).max(14)
                ..((ay.max(by) + 13.) as usize).min(h.saturating_sub(14))
            {
                for x in ((ax.min(bx) - 12.) as usize).max(14)
                    ..((ax.max(bx) + 13.) as usize).min(w.saturating_sub(14))
                {
                    let (px, py) = (x as f32 - ax, y as f32 - ay);
                    let t = ((px * dx + py * dy) / length_sq).clamp(0., 1.);
                    let i = y * w + x;
                    distances[i] = distances[i].min((px - t * dx).hypot(py - t * dy));
                }
            }
        }
    }
    for (i, (pixel, distance)) in pixels.iter_mut().zip(distances).enumerate() {
        if distance > 13. {
            continue;
        }
        let (x, y) = (i % w, i / w);
        let irregular = distance + (x as f32 * 0.21 + y as f32 * 0.14).sin() * 0.95;
        let tone = 0.90 + 0.12 * grain(x / 5, y / 5) + 0.05 * grain(x, y);
        let smooth_step = |t: f32| {
            let c = t.clamp(0., 1.);
            c * c * (3. - 2. * c)
        };
        let center = smooth_step((8.5 - irregular) / 3.5);
        let shoulder = smooth_step((13. - irregular) / 5.5);
        *pixel = pixel
            .lerp(trim, shoulder * 0.56)
            .lerp(surface.scale(tone), center * 0.80);
    }
}

pub(super) fn grain(x: usize, y: usize) -> f32 {
    let n = (x as u32).wrapping_mul(0x85eb_ca6b) ^ (y as u32).wrapping_mul(0xc2b2_ae35);
    ((n ^ (n >> 15)).wrapping_mul(0x27d4_eb2d) >> 24) as f32 / 255.
}

/// Bakes static contact ambient occlusion into `ground_pixels` around perimeter walls
/// (or Colosseum rim) and the base footprint of every prop. Zero per-frame cost!
pub(crate) fn bake_contact_ao(
    width: usize,
    height: usize,
    pixels: &mut [Color],
    props: &[super::PropInstance],
    colosseum_ellipse: Option<(f32, f32, f32, f32)>,
) {
    let m = HORIZON_BORDER as f32;
    // 1. Soft wall-base AO gradient along the playable perimeter.
    if let Some((cx, cy, rx, ry)) = colosseum_ellipse {
        for y in 0..height {
            let dy = (y as f32 - cy) / ry;
            let row = y * width;
            for x in 0..width {
                let dx = (x as f32 - cx) / rx;
                let r = dx.hypot(dy);
                if (0.86..=1.02).contains(&r) {
                    let t = ((r - 0.86) / 0.14).clamp(0.0, 1.0);
                    let ao = 1.0 - 0.30 * t * t;
                    pixels[row + x] = pixels[row + x].scale(ao);
                }
            }
        }
    } else {
        for y in HORIZON_BORDER as usize..height.saturating_sub(HORIZON_BORDER as usize) {
            let dy = (y as f32 - m).min((height as f32 - 1.0 - m) - y as f32);
            let row = y * width;
            for x in HORIZON_BORDER as usize..width.saturating_sub(HORIZON_BORDER as usize) {
                let dx = (x as f32 - m).min((width as f32 - 1.0 - m) - x as f32);
                let dist = dx.min(dy);
                if dist < 6.0 {
                    let t = 1.0 - (dist / 6.0);
                    let ao = 1.0 - 0.32 * t * t;
                    pixels[row + x] = pixels[row + x].scale(ao);
                }
            }
        }
    }

    // 2. Soft elliptical contact AO beneath prop feet, pillars, trees, and arches.
    for p in props {
        let (sprite_w, rx, ry, strength) = match p.sprite_index {
            super::PropType::GnarledTree | super::PropType::AutumnTree => (34.0, 14.0, 6.0, 0.38),
            super::PropType::ChapelArch
            | super::PropType::ColosseumArch
            | super::PropType::GateOfTrials
            | super::PropType::FogWallGate => (32.0, 15.0, 6.0, 0.36),
            super::PropType::ChapelAltar
            | super::PropType::SpectatorStand
            | super::PropType::BrokenCart => (28.0, 14.0, 6.0, 0.34),
            super::PropType::CastlePillar
            | super::PropType::GargoyleStatue
            | super::PropType::HeadlessGladiator
            | super::PropType::CastleBrazier => (20.0, 10.0, 5.0, 0.34),
            super::PropType::WallTorch
            | super::PropType::CastleBanner
            | super::PropType::GlowingMushrooms => continue,
            _ => (18.0, 9.0, 4.5, 0.28),
        };
        let cx = p.x as f32 + sprite_w * 0.5;
        let cy = p.base_y as f32;
        let y0 = ((cy - ry).floor() as i32).max(0) as usize;
        let y1 = ((cy + ry).ceil() as i32).min(height.saturating_sub(1) as i32) as usize;
        let x0 = ((cx - rx).floor() as i32).max(0) as usize;
        let x1 = ((cx + rx).ceil() as i32).min(width.saturating_sub(1) as i32) as usize;
        for y in y0..=y1 {
            let ny = (y as f32 - cy) / ry;
            let ny2 = ny * ny;
            let row = y * width;
            for x in x0..=x1 {
                let nx = (x as f32 - cx) / rx;
                let r2 = nx * nx + ny2;
                if r2 < 1.0 {
                    let ao = 1.0 - strength * (1.0 - r2).powf(1.5);
                    pixels[row + x] = pixels[row + x].scale(ao);
                }
            }
        }
    }
}

pub(crate) const HORIZON_BORDER: i32 = 14;

pub(crate) fn paint_next_area_border(part: &ForestPartConfig, pixels: &mut [Color]) {
    let (w, h) = (part.width as i32, part.height as i32);
    let margin = HORIZON_BORDER + 4;
    for y in 0..h {
        for x in 0..w {
            let edge = x.min(w - 1 - x).min(y).min(h - 1 - y);
            if edge < margin {
                let pixel = &mut pixels[(y * w + x) as usize];
                let extent = ((margin - edge) as f32 / 5.0).min(1.0);
                let fade = extent * extent * (3.0 - 2.0 * extent);
                *pixel = pixel.lerp(next_area_horizon_pixel(part.id, x, y, w, h), fade);
            }
        }
    }
}

pub(crate) fn next_area_horizon_pixel(id: ForestPartId, x: i32, y: i32, w: i32, h: i32) -> Color {
    let x_depth = (HORIZON_BORDER - 1 - x.min(w - 1 - x)) as f32;
    let y_depth = (HORIZON_BORDER - 1 - y.min(h - 1 - y)) as f32;
    let height = x_depth.max(y_depth).max(0.0);
    let weight = ((x_depth - y_depth) / 5.0 + 0.5).clamp(0.0, 1.0);
    if weight <= 0.0 {
        horizon_column(id, x as f32).sample(height, 1.0)
    } else if weight >= 1.0 {
        horizon_column(id, y as f32).sample(height, 1.0)
    } else {
        horizon_column(id, x as f32)
            .sample(height, 1.0)
            .lerp(horizon_column(id, y as f32).sample(height, 1.0), weight)
    }
}

/// One column of the view beyond the current area's playable ground.
pub(crate) struct HorizonColumn {
    sky: Color,
    haze: Color,
    stone: Color,
    far_height: f32,
    near_height: f32,
    arch_height: f32,
}

impl HorizonColumn {
    pub(crate) fn sample(&self, height: f32, edge: f32) -> Color {
        let coverage = |distance: f32| (0.5 + distance / edge).clamp(0.0, 1.0);
        let sky = self.haze.lerp(self.sky, ((height - 4.0) / 14.0).clamp(0.0, 1.0));
        let far = sky.lerp(self.stone.lerp(self.haze, 0.55), coverage(self.far_height - height));
        let solid = coverage(self.near_height - height);
        let opening = coverage(height - 0.9) * coverage(self.arch_height - height);
        let rim = (1.0 - (self.near_height - height).abs() / 1.8).max(0.0);
        let near = self.stone.lerp(self.haze, rim * 0.36);
        far.lerp(near, solid * (1.0 - opening))
    }
}

/// Coordinates repeat every 360 units so an orbit has a continuous seam.
pub(crate) fn horizon_column(id: ForestPartId, along: f32) -> HorizonColumn {
    let phase = along.to_radians();
    let wave = |frequency: f32| (phase * frequency).sin();
    let ridge = |period: f32, half_width: f32| {
        let distance = (along.rem_euclid(period) - period * 0.5).abs();
        (1.0 - distance / half_width).max(0.0)
    };
    let (sky, haze, stone, far_height, near_height, arch_height) = match id {
        ForestPartId::Chapel => (
            (97, 45, 28), (154, 87, 48), (44, 23, 24),
            9.5 + 2.2 * wave(8.0) + 1.6 * wave(17.0),
            3.1 + 5.6 * ridge(18.0, 8.9).sqrt() + wave(47.0) * 0.55, -2.0,
        ),
        ForestPartId::AutumnWoods => (
            (25, 66, 77), (57, 111, 106), (10, 31, 36),
            10.4 + 2.6 * wave(9.0) + 1.8 * wave(19.0),
            2.6 + 7.5 * ridge(15.0, 6.0) + 0.8 * wave(31.0), -2.0,
        ),
        ForestPartId::DeepForest => (
            (59, 57, 83), (105, 100, 132), (26, 29, 52),
            8.9 + 3.8 * ridge(45.0, 12.0) + 1.0 * wave(7.0),
            4.4 + (ridge(30.0, 5.0) * 3.4).min(1.0) * 4.0
                + ridge(30.0, 2.3) * 4.2 + (ridge(6.0, 2.0) * 2.5).min(1.0) * 1.3, -2.0,
        ),
        ForestPartId::CastleKeep => (
            (86, 46, 57), (159, 103, 95), (43, 26, 33),
            10.8 + 1.8 * wave(7.0) + 0.8 * wave(17.0),
            7.5 + 1.4 * wave(11.0) + 0.75 * wave(29.0),
            5.2 * ridge(18.0, 5.6).sqrt() - 0.8,
        ),
    };
    let rgb = |(r, g, b)| Color::rgb(r, g, b);
    HorizonColumn {
        sky: rgb(sky),
        haze: rgb(haze),
        stone: rgb(stone),
        far_height,
        near_height,
        arch_height,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Collider, ForestAreaConfig, World};

    #[test]
    fn marked_trails_fit_the_player_and_link_to_landmarks() {
        let mut blocked = Vec::new();
        let area = ForestAreaConfig::fallback_default();
        for part in &area.parts {
            let world = World::build_forest_part(part);
            for trail in &part.trails {
                for span in trail.windows(2) {
                    let [(ax, ay), (bx, by)] = [span[0], span[1]];
                    let steps = (bx - ax).hypot(by - ay).ceil() as u32;
                    for step in 0..=steps {
                        let t = step as f32 / steps.max(1) as f32;
                        let x = ax + (bx - ax) * t;
                        let y = ay + (by - ay) * t;
                        if world.check_collision(&Collider::new(x - 6., y - 4., 12., 8.)) {
                            blocked.push(format!("{}: {:?} at ({x:.1}, {y:.1})", part.name, span));
                            break;
                        }
                    }
                }
            }
            for landmark in &part.landmarks {
                assert!(
                    part.trails
                        .iter()
                        .flatten()
                        .any(|&p| p == landmark.position)
                );
                assert!(part.ground_items.iter().any(|item| {
                    (item.x - landmark.position.0).hypot(item.y - landmark.position.1) < 8.
                }));
            }
            for fog in [part.fog_wall.as_ref(), part.return_fog_wall.as_ref()]
                .into_iter()
                .flatten()
            {
                let gate = (fog.x, fog.y);
                assert!(
                    !world.check_collision(&Collider::new(fog.x - 6., fog.y - 4., 12., 8.)),
                    "{} fog wall is obstructed",
                    part.name
                );
                assert!(
                    world.nav_grid.find_path(part.player_spawn, gate).is_some(),
                    "{} fog wall is unreachable",
                    part.name
                );
                let other = World::build_forest_part(area.get_part(fog.target_part).unwrap());
                let (x, y) = fog.target_spawn;
                assert!(
                    !other.check_collision(&Collider::new(x - 6., y - 4., 12., 8.)),
                    "{} arrival is obstructed",
                    part.name
                );
            }
        }
        assert!(blocked.is_empty(), "{}", blocked.join("\n"));
    }
}
