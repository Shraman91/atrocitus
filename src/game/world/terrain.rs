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
