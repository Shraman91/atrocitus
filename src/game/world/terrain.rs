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
    let m = BORDER_MARGIN as f32;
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
        for y in BORDER_MARGIN as usize..height.saturating_sub(BORDER_MARGIN as usize) {
            let dy = (y as f32 - m).min((height as f32 - 1.0 - m) - y as f32);
            let row = y * width;
            for x in BORDER_MARGIN as usize..width.saturating_sub(BORDER_MARGIN as usize) {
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

const BORDER_MARGIN: i32 = 14;

/// Paints the 14px perimeter border of a forest section with a horizon silhouette
/// depicting the next area beyond the current room.
pub(crate) fn paint_next_area_border(part: &ForestPartConfig, pixels: &mut [Color]) {
    let (w, h) = (part.width, part.height);
    let m = BORDER_MARGIN as usize;
    for y in 0..h {
        let row = y * w;
        let y_border = y < m || y >= h.saturating_sub(m);
        for x in 0..w {
            if y_border || x < m || x >= w.saturating_sub(m) {
                pixels[row + x] =
                    next_area_horizon_pixel(part.id, x as i32, y as i32, w as i32, h as i32);
            }
        }
    }
}

/// Fills the framebuffer with the next-area horizon silhouette for pixels around or
/// outside a forest section's playable rectangle.
pub(crate) fn draw_next_area_horizon(
    fb: &mut crate::engine::framebuffer::Framebuffer,
    part_id: ForestPartId,
    cam_x: i32,
    cam_y: i32,
    world_w: usize,
    world_h: usize,
) {
    let ww = world_w as i32;
    let wh = world_h as i32;
    for sy in 0..fb.height {
        let wy = cam_y + sy as i32;
        let row = sy * fb.width;
        for sx in 0..fb.width {
            let wx = cam_x + sx as i32;
            fb.pixels[row + sx] = next_area_horizon_pixel(part_id, wx, wy, ww, wh);
        }
    }
}

/// Returns the atmospheric silhouette color visible beyond the boundary of `part_id`,
/// previewing the next area of the game (Chapel -> AutumnWoods -> DeepForest ->
/// CastleKeep -> Ashen Colosseum).
pub(crate) fn next_area_horizon_pixel(
    part_id: ForestPartId,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Color {
    let dx_out = if x < BORDER_MARGIN {
        BORDER_MARGIN - 1 - x
    } else if x >= w - BORDER_MARGIN {
        x - (w - BORDER_MARGIN)
    } else {
        -1
    };
    let dy_out = if y < BORDER_MARGIN {
        BORDER_MARGIN - 1 - y
    } else if y >= h - BORDER_MARGIN {
        y - (h - BORDER_MARGIN)
    } else {
        -1
    };
    let (depth_i, along_i) = if dx_out >= dy_out {
        (dx_out.max(0), y)
    } else {
        (dy_out.max(0), x)
    };
    let depth = depth_i as f32;
    let along = along_i as f32;
    let fade = (depth / 14.0).clamp(0.0, 1.0);
    let speck = grain(x.unsigned_abs() as usize, y.unsigned_abs() as usize);

    match part_id {
        // Chapel looks out onto The Autumnal Woods.
        ForestPartId::Chapel => {
            let sky = Color::rgb(52, 31, 27).lerp(Color::rgb(112, 62, 36), fade);
            let crown_h = 5.2
                + (along * 0.16).sin().abs() * 4.8
                + (along * 0.37).cos() * 1.6;
            let trunk_dist = (along.rem_euclid(19.0) - 9.0).abs();
            let in_trunk = trunk_dist < 1.35 && depth < 10.5;
            if depth < 1.8 {
                Color::rgb(26, 17, 17)
            } else if depth <= crown_h {
                let rim = (crown_h - depth).clamp(0.0, 1.8);
                if rim < 1.5 {
                    let leaf_glow = if speck > 0.62 {
                        Color::rgb(212, 134, 52)
                    } else {
                        Color::rgb(164, 86, 40)
                    };
                    Color::rgb(30, 17, 16).lerp(leaf_glow, 1.0 - rim / 1.5)
                } else {
                    Color::rgb(26, 16, 17).scale(0.88 + speck * 0.22)
                }
            } else if in_trunk {
                Color::rgb(24, 15, 14)
            } else if speck > 0.965 && depth < 12.5 {
                Color::rgb(208, 132, 54)
            } else {
                sky
            }
        }
        // Autumnal Woods looks out onto The Gloomwood Deep.
        ForestPartId::AutumnWoods => {
            let sky = Color::rgb(19, 38, 46).lerp(Color::rgb(42, 82, 88), fade);
            let canopy_h = 5.8
                + (along * 0.21).sin() * 2.6
                + (along * 0.09).cos().abs() * 3.4;
            let trunk_dist = (along.rem_euclid(17.0) - 8.0).abs();
            let in_trunk = trunk_dist < 1.5 && depth < 11.8;
            let mush_slot = along_i.rem_euclid(23);
            let mushroom = (mush_slot == 11 || mush_slot == 12) && depth_i == 3;
            let mush_stem = mush_slot == 11 && depth_i == 2;
            if depth < 1.8 {
                Color::rgb(14, 24, 26)
            } else if mushroom {
                if mush_slot == 11 {
                    Color::rgb(72, 224, 176)
                } else {
                    Color::rgb(58, 180, 226)
                }
            } else if mush_stem {
                Color::rgb(38, 76, 78)
            } else if depth <= canopy_h {
                let rim = (canopy_h - depth).clamp(0.0, 1.6);
                if rim < 1.4 {
                    Color::rgb(16, 28, 30).lerp(Color::rgb(50, 110, 98), 1.0 - rim / 1.4)
                } else {
                    Color::rgb(12, 21, 24).scale(0.88 + speck * 0.22)
                }
            } else if in_trunk {
                Color::rgb(12, 20, 22)
            } else if speck > 0.97 && depth < 12.0 {
                Color::rgb(68, 210, 172)
            } else {
                sky
            }
        }
        // Gloomwood Deep looks out onto The Dread Keep battlements.
        ForestPartId::DeepForest => {
            let sky = Color::rgb(28, 30, 50).lerp(Color::rgb(70, 68, 98), fade);
            let slot = along_i.rem_euclid(34);
            let in_tower = (4..=12).contains(&slot);
            let in_spire = (6..=10).contains(&slot);
            let merlon = along_i.rem_euclid(6) < 3;
            let wall_h = if in_spire && slot == 8 {
                12.5
            } else if in_spire {
                10.5
            } else if in_tower {
                8.8
            } else if merlon {
                6.6
            } else {
                4.4
            };
            let window = slot == 8 && (depth_i == 5 || depth_i == 6);
            if depth < 1.8 {
                Color::rgb(18, 20, 32)
            } else if window {
                Color::rgb(232, 156, 72)
            } else if depth <= wall_h {
                let rim = (wall_h - depth).clamp(0.0, 1.2);
                if rim < 1.0 {
                    Color::rgb(104, 108, 138)
                } else {
                    Color::rgb(20, 22, 34).scale(0.90 + speck * 0.16)
                }
            } else {
                sky
            }
        }
        // Dread Keep looks out onto the ruined arches of The Ashen Colosseum.
        ForestPartId::CastleKeep => {
            let sky = Color::rgb(58, 28, 36).lerp(Color::rgb(126, 72, 74), fade);
            let bay = along_i.rem_euclid(18) - 9;
            let crumble = (along * 0.13).sin() * 1.4;
            let wall_h = 8.4 + crumble;
            let in_arch_cutout =
                bay.abs() <= 3 && depth >= 2.2 && depth <= (5.8 - bay.abs() as f32 * 0.55);
            if depth < 1.8 {
                Color::rgb(24, 16, 22)
            } else if depth <= wall_h && !in_arch_cutout {
                let rim = (wall_h - depth).clamp(0.0, 1.2);
                if rim < 1.0 {
                    Color::rgb(156, 134, 136)
                } else {
                    Color::rgb(26, 18, 24).scale(0.90 + speck * 0.16)
                }
            } else if in_arch_cutout && depth < 3.6 {
                Color::rgb(122, 58, 52)
            } else {
                sky
            }
        }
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
