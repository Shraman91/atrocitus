use std::sync::OnceLock;

use crate::assets::sprites::Sprite;
use crate::engine::color::Color;

#[derive(Clone, Copy)]
pub(crate) enum Portrait {
    Firekeeper,
    Adventurer,
    Valen,
    Morgana,
}

impl Portrait {
    pub(crate) fn sprite(self) -> &'static Sprite {
        static PORTRAITS: OnceLock<[Sprite; 4]> = OnceLock::new();
        &PORTRAITS.get_or_init(|| {
            [
                Self::Firekeeper,
                Self::Adventurer,
                Self::Valen,
                Self::Morgana,
            ]
            .map(paint)
        })[self as usize]
    }
}

fn paint(kind: Portrait) -> Sprite {
    let mut art = Sprite::new(30, 32);
    let (cloth, rim, skin, metal) = match kind {
        Portrait::Firekeeper => (0x302334, 0x988293, 0xd8c6b1, 0xca9f56),
        Portrait::Adventurer => (0x252f35, 0x5e7b92, 0xb68d76, 0x849cab),
        Portrait::Valen => (0x3e2823, 0xa76c47, 0xd09670, 0xc18f5a),
        Portrait::Morgana => (0x302541, 0x766490, 0xb799bc, 0xcba2d5),
    };
    let [cloth, rim, skin, metal] = [cloth, rim, skin, metal].map(Color::from_hex);
    let shadow = Color::rgb(16, 15, 22);
    let firekeeper = matches!(kind, Portrait::Firekeeper);
    let traveler = matches!(kind, Portrait::Adventurer);
    let smith = matches!(kind, Portrait::Valen);
    let witch = matches!(kind, Portrait::Morgana);

    for y in 0..32i32 {
        let dy = y - 15;
        for x in 0..30i32 {
            let dx = x - 15;
            let noise = ((x * 37 + y * 53 + x * y * 19) % 17) as f32 / 16.0;
            let light = (0.52 - dx as f32 * 0.042 + (15 - y) as f32 * 0.02).clamp(0.12, 0.89);
            let tone = |ink: Color| ink.scale(0.82 + noise * 0.21);
            let shoulders = y >= 21 && dx.abs() <= (5 + (y - 21) * 2).min(14);
            let hood = dx * dx * 2 + dy * dy <= if smith { 115 } else { 171 };
            let hat = witch
                && (((2..12).contains(&y) && dx >= y / 3 - 7 && dx < y)
                    || ((12..=14).contains(&y) && dx >= -13 && dx <= 13 - (y - 12) * 2));
            if !(hood || shoulders || hat) {
                continue;
            }
            let pleat = ((x + y / 2) % 5) as f32 * 0.035;
            let mut pixel = cloth.lerp(rim, light * 0.57 + pleat);
            if shoulders {
                let collar = (dx + (y - 24) / 2).abs() - (y - 21).min(9);
                if (0..=1).contains(&collar) {
                    pixel = metal.lerp(shadow, noise * 0.5 + 0.15);
                } else if smith && y >= 29 && dx.abs() <= 6 {
                    pixel = rim.lerp(cloth, noise * 0.5);
                }
            }
            if dx * dx * 3 + (y - 16) * (y - 16) * 2 <= 92 && (y >= 10 || smith) {
                pixel = skin.lerp(shadow, 0.50 - light * 0.47 + noise * 0.08);
                if (y == 15 && matches!(dx, -3 | -2 | 2 | 3)) || (y == 19 && (-2..=1).contains(&dx))
                {
                    pixel = shadow;
                } else if x == 14 && (16..=18).contains(&y) {
                    pixel = skin.lerp(Color::WHITE, 0.18);
                }
            }
            if firekeeper && (13..=15).contains(&y) && dx.abs() <= 5 {
                pixel = if y == 13 {
                    metal
                } else {
                    shadow.lerp(rim, light * 0.5)
                };
            }
            if firekeeper && (9..=12).contains(&y) && (dx.abs() == 12 - y || y == 12) {
                pixel = metal.lerp(Color::WHITE, light * 0.45);
            }
            if traveler && (17..=22).contains(&y) && dx.abs() <= (23 - y) {
                pixel = cloth.lerp(rim, light * 0.7 + pleat);
            }
            if traveler && y == 15 && dx == 3 {
                pixel = metal.lerp(Color::WHITE, 0.6);
            }
            if smith && (18..=23).contains(&y) && dx.abs() <= (24 - y) {
                pixel = rim.lerp(shadow, 0.5 + noise * 0.29);
            }
            if smith && y == 11 && dx.abs() <= 6 {
                pixel = metal.lerp(shadow, noise * 0.35);
                if dx.abs() == 3 {
                    pixel = Color::rgb(241, 191, 105);
                }
            }
            if witch && y == 12 && dx <= 4 {
                pixel = rim.lerp(metal, light * 0.56);
            }
            if witch && (18..=22).contains(&y) && dx == 7 {
                pixel = if y == 21 { metal } else { rim };
            }
            art.pixels[(y * 30 + x) as usize] = tone(pixel);
        }
    }
    art
}

pub(crate) fn pack_icon(category: &str) -> &'static [&'static str; 7] {
    match category {
        category if category.eq_ignore_ascii_case("Consumable") => &[
            "..++..", "..##..", ".####.", ".#+##.", ".#++#.", ".####.", "..##..",
        ],
        category if category.eq_ignore_ascii_case("Weapon") => &[
            ".....+", "....##", "...##.", "..##..", ".+#+..", ".#+...", "+.....",
        ],
        category if category.eq_ignore_ascii_case("Key Item") => &[
            ".###..", "##.+#.", "##..#.", ".###..", "...##.", "....#+", "....#.",
        ],
        _ => &[
            "...#..", "..##..", ".#+##.", ".#++#.", "##+##.", ".###..", "..#...",
        ],
    }
}
