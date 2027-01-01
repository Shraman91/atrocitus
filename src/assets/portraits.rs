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
        Portrait::Firekeeper => (0x29323e, 0xa5b2b8, 0xd8c6b1, 0xca9f56),
        Portrait::Adventurer => (0x252f35, 0x5e7b92, 0xb68d76, 0x849cab),
        Portrait::Valen => (0x29323e, 0x73889b, 0xa77957, 0xc39b62),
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
            let hat =
                witch && (2..=14).contains(&y) && dx >= 4 - y && dx <= (7 - (y - 2) / 2).max(1);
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
            if firekeeper && (10..=20).contains(&y) && dx.abs() <= 6 - (y - 14).abs() / 2 {
                pixel = metal.lerp(shadow, 0.16 + (dx + 5).max(0) as f32 * 0.05);
                if (12..=17).contains(&y) && dx == 1 {
                    pixel = shadow;
                } else if (11..=18).contains(&y) && dx == -3 {
                    pixel = metal.lerp(Color::WHITE, 0.35);
                }
            }
            if traveler && (18..=23).contains(&y) && dx.abs() <= 6 {
                let scarf = Color::from_hex(0x874252);
                pixel = scarf.lerp(Color::from_hex(0xc26a55), light * 0.8 + pleat);
            }
            if traveler && y == 15 && dx == 3 {
                pixel = metal.lerp(Color::WHITE, 0.6);
            }
            if smith && (11..=22).contains(&y) && dx.abs() <= 7 - (y - 15).max(0) / 2 {
                pixel = metal.lerp(shadow, 0.48 + noise * 0.26);
                if y == 13 {
                    pixel = metal.lerp(rim, 0.36);
                } else if y == 14 {
                    pixel = if dx == 2 {
                        Color::from_hex(0xf3bf76)
                    } else {
                        shadow
                    };
                } else if y >= 18 && dx.abs() == 2 {
                    pixel = shadow;
                }
            }
            if witch && hat && dx == 4 - y {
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
