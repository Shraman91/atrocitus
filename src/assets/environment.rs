//! Original, anchored pixel silhouettes for regional scenery.
use super::sprites::Sprite;
use crate::engine::Color;

const DARK: Color = Color::rgb(23, 20, 26);

pub(super) fn tree(deep: bool, variant: usize, frame: usize) -> Sprite {
    let mut art = if deep {
        Sprite::new(38, 46)
    } else {
        Sprite::new(34, 42)
    };
    let [cx, bottom] = [(art.width / 2) as i32, art.height as i32 - 2];
    let lead = [-2, 0, 2][variant];
    let wind = [0, 1, 0, -1][frame % 4];
    let bark = if deep {
        [
            Color::rgb(35, 39, 49),
            Color::rgb(66, 83, 92),
            Color::rgb(107, 123, 119),
        ]
    } else {
        [
            Color::rgb(55, 36, 37),
            Color::rgb(122, 85, 65),
            Color::rgb(190, 142, 100),
        ]
    };
    let joints = [
        [cx, bottom],
        [cx - 2, bottom - 10],
        [cx + lead, 19],
        [cx - 2 + lead, 11],
    ];
    for (index, (dx, dy)) in [(-11, 0), (-7, -2), (11, 0), (8, -3)]
        .into_iter()
        .enumerate()
    {
        let root = [cx + dx, bottom + dy];
        stroke(
            &mut art,
            joints[1],
            root,
            if deep { 2.7 } else { 1.6 },
            bark[0],
        );
        if index % 2 == 0 {
            stroke(&mut art, joints[1], [root[0], root[1] - 1], 0.55, bark[1]);
        }
    }
    for (index, pair) in joints.windows(2).enumerate() {
        let r = if deep {
            [4.8, 4.2, 2.7][index]
        } else {
            [3.1, 2.7, 1.9][index]
        };
        stroke(&mut art, pair[0], pair[1], r + 1.0, DARK);
        stroke(&mut art, pair[0], pair[1], r, bark[1]);
        stroke(
            &mut art,
            [pair[0][0] - 1, pair[0][1]],
            [pair[1][0] - 2, pair[1][1]],
            0.68,
            bark[2],
        );
    }
    let branch_tips = [
        [4 + lead, 13],
        [9, 7],
        [cx + 4, 5],
        [cx + 11, 11],
        [cx + 14, 19],
    ];
    for (i, [x, y]) in branch_tips.into_iter().enumerate() {
        let fork = [cx + (x - cx) / 2 + lead / 2, y + 7];
        let root = joints[1 + i % 2];
        stroke(&mut art, root, fork, if deep { 2.8 } else { 1.7 }, bark[0]);
        stroke(
            &mut art,
            fork,
            [x + wind, y],
            if deep { 1.5 } else { 0.9 },
            bark[1],
        );
        stroke(
            &mut art,
            fork,
            [x + (i as i32 - 2).signum() * 2, y + 4],
            0.55,
            bark[2],
        );
    }
    if deep {
        for (i, dx) in [-13, -8, -4, 5, 10, 13].into_iter().enumerate() {
            let x = cx + dx + lead;
            let top = 12 + (i as i32 % 3) * 3;
            let low = top + 6 + (i as i32 % 2) * 5;
            stroke(
                &mut art,
                [x, top],
                [x - 2, low],
                0.6,
                Color::rgb(48, 81, 76),
            );
            stroke(
                &mut art,
                [x + 1, top + 1],
                [x + wind, low - 2],
                0.55,
                Color::rgb(71, 106, 95),
            );
        }
        for (dx, dy, w) in [(-6, -6, 4), (1, -12, 3), (3, -4, 4), (-3, -20, 2)] {
            let x = cx + dx + lead / 2;
            let y = bottom + dy;
            stroke(
                &mut art,
                [x, y],
                [x + w, y - 1],
                0.65,
                Color::rgb(78, 153, 133),
            );
            put(&mut art, x + 1, y - 1, Color::rgb(130, 196, 160));
        }
    } else {
        let highlights = [
            Color::rgb(220, 152, 72),
            Color::rgb(192, 110, 62),
            Color::rgb(231, 174, 91),
        ];
        let shade = [
            Color::rgb(115, 54, 32),
            Color::rgb(106, 44, 34),
            Color::rgb(117, 62, 39),
        ];
        for (i, (x, y, rx, ry)) in [
            (10, 19, 8, 5),
            (21, 20, 9, 5),
            (25, 13, 7, 7),
            (8, 12, 7, 6),
            (20, 10, 9, 7),
            (13, 7, 8, 5),
            (24, 6, 5, 4),
        ]
        .into_iter()
        .enumerate()
        {
            let center = [
                x + (lead + wind) * (23 - y) / 17,
                y + (i as i32 + lead).rem_euclid(3) - 1,
            ];
            for py in center[1] - ry..=center[1] + ry {
                for px in center[0] - rx..=center[0] + rx {
                    let u = (px - center[0]) as f32 / rx as f32;
                    let v = (py - center[1]) as f32 / ry as f32;
                    let grain = fleck(px, py, (variant * 9 + i) as u32);
                    let edge = u * u + v * v + (grain - 0.5) * 0.27;
                    if edge <= 1.0 {
                        let face = (0.46 - u * 0.26 - v * 0.38 + grain * 0.32).clamp(0.12, 1.0);
                        let ink = shade[variant]
                            .lerp(highlights[variant], face)
                            .scale(if edge > 0.81 && v > -0.1 { 0.75 } else { 1.0 });
                        put(&mut art, px, py, ink);
                    }
                }
            }
        }
        for (i, [x, y]) in [[2, 25], [11, 28], [27, 28], [29, 24]]
            .into_iter()
            .enumerate()
        {
            put(
                &mut art,
                x + wind + i as i32 % 2,
                y + frame as i32 % 2,
                shade[variant].lerp(highlights[variant], 0.58),
            );
        }
    }
    art
}

pub(super) fn weathered(mut art: Sprite, cool: bool) -> Sprite {
    let moss = if cool {
        Color::rgb(66, 83, 98)
    } else {
        Color::rgb(91, 93, 64)
    };
    for y in 0..art.height {
        for x in 0..art.width {
            let old = art.get_pixel(x, y);
            if old.a < 240 || old.r.max(old.g).max(old.b) < 49 {
                continue;
            }
            let grain = fleck(x as i32 / 2, y as i32, 11);
            let patina = fleck(x as i32 / 4, y as i32 / 5, 37);
            let material = old
                .scale(0.88 + grain * 0.23)
                .lerp(moss, (patina - 0.63).max(0.0) * 0.63);
            art.set_pixel(x, y, material);
        }
    }
    art
}

pub(super) fn banner(width: usize, height: usize, frame: usize, keep: bool) -> Sprite {
    let mut art = Sprite::new(width, height);
    let x = width as i32 / 2;
    let hem = height as i32 - 3;
    let bronze = Color::rgb(163, 116, 67);
    let ruby = if keep {
        Color::rgb(126, 40, 65)
    } else {
        Color::rgb(143, 57, 42)
    };
    for row in 3..hem {
        let sway = (frame as i32 % 2) * (row - 3) / (hem / 2);
        for column in -4_i32..=4 {
            if row + column.abs() / 2 >= hem - (column + 3).rem_euclid(3) {
                continue;
            }
            let color = if column.abs() == 4 {
                bronze.scale(0.70)
            } else {
                ruby.scale(
                    0.64 + fleck(column / 2, row / 3, 31) * 0.39
                        + if column == -2 { 0.22 } else { 0.0 },
                )
            };
            put(&mut art, x + column + sway, row, color);
            let dy = row - hem / 2;
            if (column.abs() + dy.abs() == 4 && row < hem - 4)
                || (column == 0 && (-2..=4).contains(&dy))
            {
                put(
                    &mut art,
                    x + column + sway,
                    row,
                    bronze.scale(0.76 + (column < 0) as u8 as f32 * 0.25),
                );
            }
        }
    }
    for px in 1..width - 1 {
        art.set_pixel(px, 2, bronze);
        art.set_pixel(px, 3, bronze.scale(0.53));
    }
    art
}

pub(super) fn chapel_glass(mut arch: Sprite) -> Sprite {
    for (points, ink) in [
        (
            &[[12, 15], [13, 15], [13, 14], [14, 13], [13, 13]][..],
            Color::rgb(115, 97, 155),
        ),
        (
            &[[18, 13], [19, 14], [19, 15], [20, 16], [18, 14]][..],
            Color::rgb(70, 128, 151),
        ),
        (
            &[[15, 11], [16, 10], [16, 11], [17, 12]][..],
            Color::rgb(165, 112, 105),
        ),
    ] {
        for &[x, y] in points {
            if arch.get_pixel(x, y).a == 0 {
                arch.set_pixel(x, y, ink);
            }
        }
    }
    arch
}

pub(super) fn sconce(frame: usize) -> Sprite {
    let mut art = Sprite::new(8, 14);
    let metal = Color::rgb(90, 58, 46);
    let trim = Color::rgb(177, 131, 79);
    art.fill_rect(3, 7, 2, 6, metal);
    art.fill_rect(2, 12, 4, 1, trim.scale(0.68));
    art.fill_rect(1, 7, 6, 2, metal);
    art.fill_rect(2, 8, 4, 1, trim);
    art.fill_rect(2, 6, 4, 1, Color::rgb(71, 36, 39));
    stroke(
        &mut art,
        [2, 6],
        [3 + frame as i32, 3],
        1.55,
        Color::rgb(197, 74, 38),
    );
    stroke(
        &mut art,
        [4, 6],
        [3 + frame as i32, 1],
        1.05,
        Color::rgb(241, 146, 64),
    );
    stroke(&mut art, [3, 6], [4, 4], 0.65, Color::rgb(255, 211, 124));
    art
}

pub(super) fn mooncaps(frame: usize) -> Sprite {
    let mut art = Sprite::new(20, 18);
    for [cx, top, radius, base] in [[4_i32, 7, 3, 16], [14, 8, 4, 17], [10, 2, 5, 17]] {
        stroke(
            &mut art,
            [cx, top + 3],
            [cx - 1, base],
            1.0,
            Color::rgb(62, 91, 102),
        );
        stroke(
            &mut art,
            [cx, top + 4],
            [cx, base - 2],
            0.55,
            Color::rgb(112, 153, 155),
        );
        for y in top..=top + 4 {
            let span = if y == top {
                radius - 2
            } else if y > top + 2 {
                radius
            } else {
                radius - 1
            };
            for x in cx - span..=cx + span {
                let offset = (x - cx).abs() as f32 / radius as f32;
                let cap = if y == top + 4 {
                    Color::rgb(48, 137, 144).scale(if (x + cx) % 3 == 0 { 0.73 } else { 1.0 })
                } else {
                    let t = (0.68 - offset * 0.34 + fleck(x, y, 61) * 0.22).clamp(0.0, 1.0);
                    Color::rgb(39, 130, 140)
                        .lerp(Color::rgb(160, 243, 206), t)
                        .scale(0.90 + frame as f32 * 0.10)
                };
                put(&mut art, x, y, cap);
            }
        }
        put(&mut art, cx - 1, top + 1, Color::rgb(174, 244, 208));
    }
    put(&mut art, 2 + frame as i32, 4, Color::rgb(101, 171, 166));
    put(&mut art, 17, 5 - frame as i32, Color::rgb(130, 205, 191));
    art
}

fn fleck(x: i32, y: i32, salt: u32) -> f32 {
    let n = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ salt;
    ((n ^ (n >> 16)).wrapping_mul(0x7feb_352d) >> 24) as f32 / 255.0
}

fn put(art: &mut Sprite, x: i32, y: i32, color: Color) {
    if x >= 0 && y >= 0 {
        art.set_pixel(x as usize, y as usize, color);
    }
}

fn stroke(art: &mut Sprite, a: [i32; 2], b: [i32; 2], width: f32, ink: Color) {
    let border = width.ceil() as i32;
    let [dx, dy] = [(b[0] - a[0]) as f32, (b[1] - a[1]) as f32];
    let len2 = (dx * dx + dy * dy).max(1.0);
    for y in a[1].min(b[1]) - border..=a[1].max(b[1]) + border {
        for x in a[0].min(b[0]) - border..=a[0].max(b[0]) + border {
            let [px, py] = [(x - a[0]) as f32, (y - a[1]) as f32];
            let t = ((px * dx + py * dy) / len2).clamp(0.0, 1.0);
            if (px - t * dx).hypot(py - t * dy) <= width {
                put(art, x, y, ink);
            }
        }
    }
}
