//! Original Colosseum NPC pixel plates and four-pose ambient animation cycles.

use super::character_ink::ink;
use super::sprites::Sprite;
use crate::engine::color::Color;

type Patch = (usize, usize, &'static str);

fn paint_row(sprite: &mut Sprite, x: usize, y: usize, row: &str) {
    for (offset, token) in row.chars().enumerate() {
        let color = ink(token).map_or(Color::TRANSPARENT, |[r, g, b]| Color::rgb(r, g, b));
        sprite.set_pixel(x + offset, y, color);
    }
}

fn cycle(rows: &[&str], poses: [&[Patch]; 3]) -> [Sprite; 4] {
    let mut base = Sprite::new(rows[0].len(), rows.len());
    for (y, row) in rows.iter().enumerate() {
        paint_row(&mut base, 0, y, row);
    }
    std::array::from_fn(|frame| {
        let mut sprite = base.clone();
        if let Some(patches) = frame.checked_sub(1).map(|index| poses[index]) {
            for &(x, y, row) in patches {
                paint_row(&mut sprite, x, y, row);
            }
        }
        sprite
    })
}

// The Cinder Custodian.
const FIREKEEPER: &[&str] = &[
    "..................",
    "........KKKKK.....",
    ".......KCCCCKK....",
    ".......CYCCCCK....",
    "......KYCCJIICK...",
    ".....KCYCCIKIEK...",
    ".....KCYCIJKIEK...",
    ".....KCYCIIKIEK...",
    ".....KCYCIIIEKK...",
    ".....KCCYCCICKK...",
    "....KKKCYCCCAK....",
    "....KKKCYCCAAK....",
    "...KKKKYJBEAcA....",
    "...KKKAYBEBccA....",
    "...KKHYBEBAccAK...",
    "..KKHYBEBBAccGK...",
    "..KHKAEBJBGGGAK...",
    "...KKABBBBHccAK...",
    "..KHKABBBBc11KK...",
    "..HJHKBBCAcHcKK...",
    ".KH4HKBBCAcccKK...",
    "..HHHKBCBAccHKK...",
    "..KKKKBCBAcccKK...",
    "....KKBCAAccJcKK..",
    "....KKBCAAAccHKK..",
    "....KKBCAAAcccAK..",
    "...KKBBCAAAcccAKK.",
    "...KKBCCAAACCAAAK.",
    "....KAAACCCAKKK...",
    ".....KKKKKKKK.....",
];

const FIREKEEPER_1: &[Patch] = &[
    (3, 16, "KH"),
    (3, 17, "."),
    (2, 18, ".KHK"),
    (2, 19, ".HJH"),
    (1, 20, ".KHiHK"),
    (2, 21, ".HHH"),
    (2, 22, "."),
];

const FIREKEEPER_2: &[Patch] = &[
    (3, 16, "KH"),
    (3, 17, ".H"),
    (2, 18, ".."),
    (2, 19, ".K"),
    (1, 20, "..HJH"),
    (2, 21, "KH4HK"),
    (2, 22, ".HHH"),
    (3, 23, "K"),
];

const FIREKEEPER_3: &[Patch] = &[
    (3, 16, "KH"),
    (3, 17, "H"),
    (2, 18, ".K"),
    (2, 19, "KHK"),
    (1, 20, ".HJ"),
    (1, 21, "KHi"),
    (2, 22, "HHH"),
    (2, 23, "KK"),
];

pub(super) fn firekeeper() -> [Sprite; 4] {
    cycle(FIREKEEPER, [FIREKEEPER_1, FIREKEEPER_2, FIREKEEPER_3])
}

// Valen at his anvil.
const BLACKSMITH: &[&str] = &[
    "......................",
    "............K.........",
    ".......KKCCCCK........",
    "......KKCEEEECKK......",
    "......KCECCCCECK......",
    ".....KKECCGGGGGC......",
    ".....KKCCCGHHHHCK.....",
    ".....KCCCCGKKJKGK.....",
    ".....KCCCCGGGGGKK.....",
    ".....KKCCCGGGGCKK.....",
    "....KKKKCCCCGCKK......",
    "....KABAAAAACAGKKKKKK.",
    "...KKBBBGAAAAKGADDDDK.",
    "..KKBBBKGBAAKGKAKBBBK.",
    "..KBBBBKKGAKKGBKKKKKK.",
    "..KBBBBKTGKGGTKCKG....",
    "..KBBBBKTTGTTTKKCG....",
    "..KBBBBKWUUTTTKKKK....",
    "..KKBIKKWUUTTTKKKK....",
    "...KABKKWUUTTTKKKK....",
    "...KAAKKWUUTTTKKKK....",
    "...KAAKHHUUTHHKKK.....",
    "...KKAKWUIIHTTKKK.....",
    "....KAKWUUUTTTKKKKKKKK",
    "....KAKUUUUTTKKBBDDDDB",
    "....KAAUUUUUKBDDDBBBBK",
    "....KAATUUUUTKBBBBBBK.",
    "...KKCATUUUUUKKBBKKK..",
    "...KKCAKKTTTTTKBBKK...",
    "...KKCAAAKKTKKKBBBK...",
    "..KKACAAAKAKAKKBBBKK..",
    "..KKCAAAKKKAAKBCCCBK..",
    "...KAAAAK.KAABBBBBCB..",
    "...KKKKKK.KKKKKKKKKKK.",
];

const BLACKSMITH_1: &[Patch] = &[
    (15, 6, "KKKKK"),
    (15, 7, "DDDDK"),
    (16, 8, "BBBK"),
    (17, 9, "KKK"),
    (16, 10, "G"),
    (16, 11, "G...."),
    (16, 12, "C...."),
    (16, 13, "C...."),
    (16, 14, "C...."),
    (16, 15, "CK"),
    (17, 16, "K"),
];

const BLACKSMITH_2: &[Patch] = &[
    (16, 3, "KKK"),
    (14, 4, "DDDDK"),
    (14, 5, "KBBBK"),
    (14, 6, "KKKKK"),
    (15, 8, "G"),
    (15, 9, "C"),
    (15, 10, "C"),
    (15, 11, "CK...."),
    (15, 12, "CK...."),
    (16, 13, "C...."),
    (16, 14, "C...."),
    (16, 15, "CK"),
    (17, 16, "K"),
];

const BLACKSMITH_3: &[Patch] = &[
    (16, 11, "....."),
    (16, 12, "....."),
    (17, 13, "...."),
    (17, 14, "...."),
    (17, 15, "KKKKK"),
    (17, 16, "DDDDK"),
    (18, 17, "BBBK"),
    (18, 18, "KKKK"),
    (18, 19, "G"),
    (18, 20, "G"),
    (18, 21, "K.J"),
    (16, 22, "J.J"),
    (19, 23, "4"),
];

pub(super) fn blacksmith() -> [Sprite; 4] {
    cycle(BLACKSMITH, [BLACKSMITH_1, BLACKSMITH_2, BLACKSMITH_3])
}

// The road-worn Adventurer.
const ADVENTURER: &[&str] = &[
    "..................",
    "..................",
    ".......KKKKK......",
    "......KAEEDKK.....",
    "....KKKEDDEEK.....",
    "....KKDDDDDDAK....",
    "....KKDDDUUUAK....",
    "....KDDDAUUWAK....",
    "....KDgDUUUUgK....",
    "....KAghhgghhK....",
    "....KKggghhfffK...",
    "...KK332gggghff...",
    "..KK3223221GfhfK..",
    "..KK2223221G1fgf..",
    "..KK223221G11ffg..",
    "..K2223221G11ffgK.",
    "..K223222I1111ffg.",
    "..K22222I111T1ffg.",
    "..KK2222GTUUUUT1K.",
    "...KW22G1TUUIUT1K.",
    "...KW2G21TUUUUTK..",
    "....K2221TTTTTTK..",
    "....K2221111T11K..",
    "....K2211111KKKK..",
    "....K2B11111KK....",
    "...K11B1K111KK....",
    "...K1B1KK1D1KK....",
    "...K1B1KKK1DD1K...",
    "....111K.K111KK...",
    "....KKKK.KKKKK....",
];

const ADVENTURER_1: &[Patch] = &[
    (16, 14, "f"),
    (15, 15, "fg"),
    (16, 16, "fg"),
    (15, 17, "1K"),
];

const ADVENTURER_2: &[Patch] = &[
    (16, 14, "g"),
    (15, 15, "ffg"),
    (16, 16, "K"),
    (15, 17, "1K"),
];

const ADVENTURER_3: &[Patch] = &[(16, 15, "f"), (15, 17, "1K")];

pub(super) fn adventurer() -> [Sprite; 4] {
    cycle(ADVENTURER, [ADVENTURER_1, ADVENTURER_2, ADVENTURER_3])
}

// Morgana the Witch.
const WITCH: &[&str] = &[
    "............K.....",
    "..........KK222K..",
    "........K02200K...",
    ".......K03000K....",
    ".......K20110K....",
    "......K0210U0K....",
    "......K20UUU0KKKK.",
    "......02UUWK0KKIK.",
    "......02UUUUK.K1K.",
    ".....K03UUU0KK111K",
    ".....020aaUaaK221K",
    "....K02a00IaaK131K",
    "...KK2aaa3IabaKK..",
    "...K2KaaaI0bbaCH..",
    "...K2aaaaa0bbaKH..",
    "...KKaaaa00bbKKH..",
    "...KKKaaa10bbKKH..",
    ".....Ka2a1bbbKKH..",
    ".....Ka210bbbK.H..",
    ".....K2a10bbbK.GH.",
    ".....K2100bbaK..H.",
    "....KK2100bbaK..G.",
    "....K2a300bbaa..G.",
    "....K2a00bbbaaK.G.",
    "....Ka300bbbbaK.G.",
    "...Kaa000bbbbaa.G.",
    "...Ka000ab2bbbaKG.",
    "..Ka002222bbaaaaG.",
    "...KaaaaaabaaaKKG.",
    "...KKKKKKKKKKKK...",
];

const WITCH_1: &[Patch] = &[
    (14, 5, "KKK"),
    (15, 6, "I"),
    (15, 7, "1"),
    (13, 8, "K111K"),
    (14, 9, "22"),
    (14, 10, "14"),
    (14, 11, ".K.."),
    (15, 12, "C"),
];

const WITCH_2: &[Patch] = &[
    (14, 5, "KKK"),
    (15, 6, "I"),
    (15, 7, "1"),
    (13, 8, "K111K"),
    (14, 9, "22"),
    (14, 10, "14"),
    (14, 11, ".K.."),
    (15, 12, "C"),
];

const WITCH_3: &[Patch] = &[];

pub(super) fn witch() -> [Sprite; 4] {
    cycle(WITCH, [WITCH_1, WITCH_2, WITCH_3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_poses_animate_with_fixed_foot_anchors() {
        for (name, frames, size) in [
            ("Firekeeper", firekeeper(), (18, 30)),
            ("Valen", blacksmith(), (22, 34)),
            ("Adventurer", adventurer(), (18, 30)),
            ("Morgana", witch(), (18, 30)),
        ] {
            let (width, height) = size;
            let foot_row = width * (height - 1);
            assert!(frames[0].pixels[foot_row..].iter().any(|p| p.a > 0));
            assert!(frames.iter().any(|p| p.pixels != frames[0].pixels));
            for frame in &frames {
                assert_eq!((frame.width, frame.height), size, "{name}");
                assert_eq!(
                    frame.pixels[foot_row..],
                    frames[0].pixels[foot_row..],
                    "{name} foot row"
                );
            }
        }
    }
}
