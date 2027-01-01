//! Authored class plates shared by gameplay and the asset previews.

use super::manifest::{
    AnimationClipMeta, AssetError, LoadedSpriteSheet, load_sprite_sheet, slice_frame,
};
use super::sprites::{Direction4, Sprite};
use crate::engine::color::Color;
use crate::game::classes::ClassKind;
use std::path::Path;
use std::sync::OnceLock;

pub const CLASSES: [ClassKind; 5] = [
    ClassKind::Knight,
    ClassKind::Assassin,
    ClassKind::Mage,
    ClassKind::Hunter,
    ClassKind::Alchemist,
];
const DIRECTIONS: [&str; 4] = ["south", "north", "east", "southeast"];
const CLIPS: [&str; 12] = [
    "idle", "walk", "run", "dodge", "strike", "guard", "parry", "deflect", "cast", "hit", "death",
    "interact",
];
const SIZE: [usize; 2] = [48, 64];

#[derive(Clone, Copy)]
pub enum MantlePose {
    Idle,
    Walk,
    Run,
    Dodge,
    Strike,
    Guard,
    Parry,
    Deflect,
    Cast,
    Hit,
    Death,
    Interact,
}

fn direction_index(direction: Direction4) -> usize {
    match direction {
        Direction4::South => 0,
        Direction4::North => 1,
        Direction4::East => 2,
        Direction4::SouthEast => 3,
    }
}

pub struct MantleFrame {
    pub albedo: Sprite,
    pub emissive: Sprite,
    pub normal: Sprite,
    pub terminal: Sprite,
    pub preview: Sprite,
    pub(crate) terminal_glows: Vec<usize>,
    pivot: [i32; 2],
}

impl MantleFrame {
    /// Rect in logical world pixels. Flipping keeps the ground anchor fixed.
    pub fn world_rect(&self, feet: (i32, i32), flip: bool) -> [i32; 4] {
        let w = self.terminal.width as i32;
        let h = self.terminal.height as i32;
        let x = if flip {
            w - self.pivot[0]
        } else {
            self.pivot[0]
        };
        [feet.0 - x, feet.1 - self.pivot[1], w, h]
    }

    pub fn source_pivot(&self) -> [i32; 2] {
        self.pivot.map(|coord| coord * 2)
    }
}

pub struct Mantle {
    clips: Vec<AnimationClipMeta>,
    frames: Vec<Option<MantleFrame>>,
}

impl Mantle {
    pub fn clip(&self, direction: Direction4, pose: MantlePose) -> &AnimationClipMeta {
        &self.clips[direction_index(direction) * CLIPS.len() + pose as usize]
    }

    pub fn frame(&self, direction: Direction4, pose: MantlePose, step: usize) -> &MantleFrame {
        let clip = self.clip(direction, pose);
        let index = if clip.looping {
            step % clip.frames.len()
        } else {
            step.min(clip.frames.len() - 1)
        };
        self.frames[clip.frames[index]]
            .as_ref()
            .expect("validated mantle frame")
    }

    pub fn timed(&self, direction: Direction4, pose: MantlePose, seconds: f32) -> &MantleFrame {
        let clip = self.clip(direction, pose);
        self.frame(direction, pose, (seconds / clip.frame_duration) as usize)
    }

    pub fn progress(&self, direction: Direction4, pose: MantlePose, progress: f32) -> &MantleFrame {
        let count = self.clip(direction, pose).frames.len();
        let step = ((progress * count as f32) as usize).min(count - 1);
        self.frame(direction, pose, step)
    }
}

pub struct Mantles([Option<Mantle>; CLASSES.len()]);

impl Mantles {
    pub fn bundled() -> &'static Self {
        static BUNDLED: OnceLock<Mantles> = OnceLock::new();
        BUNDLED.get_or_init(|| {
            Self(CLASSES.map(|class| {
                // Missing or invalid external art falls back to layered procedural gear.
                load_mantle(Path::new("assets"), class).ok()
            }))
        })
    }

    pub fn get(&self, class: ClassKind) -> Option<&Mantle> {
        self.0[CLASSES.iter().position(|kind| *kind == class)?].as_ref()
    }
}

fn load_mantle(root: &Path, class: ClassKind) -> Result<Mantle, AssetError> {
    let id = class.id();
    let path = format!("characters/{id}/mantle.ron");
    let invalid = |detail: &str| AssetError::Validation(format!("{path}: {detail}"));
    let LoadedSpriteSheet {
        meta,
        frames,
        emissive,
        normal,
        equipment_layers,
    } = load_sprite_sheet(root, &path)?;
    let [w, h] = SIZE;
    if meta.id != id || [meta.frame_width, meta.frame_height] != SIZE {
        return Err(invalid("expected matching class id and 48×64 frames"));
    }
    let pivot = [meta.pivot.0, meta.pivot.1];
    if pivot.iter().zip(SIZE).any(|(&coord, size)| {
        !coord.is_finite() || coord < 0.0 || coord > size as f32 || coord % 2.0 != 0.0
    }) {
        return Err(invalid(
            "pivot must land on a logical pixel within the frame",
        ));
    }
    let pivot = pivot.map(|coord| coord as i32 / 2);
    let (Some(emissive), Some(normal)) = (emissive, normal) else {
        return Err(invalid("aligned emissive and normal plates are required"));
    };
    if emissive.width != w * meta.columns {
        return Err(invalid(
            "plate width must equal frame width times column count",
        ));
    }
    let mut clips = Vec::with_capacity(DIRECTIONS.len() * CLIPS.len());
    let mut used = vec![false; frames.len()];
    for direction in DIRECTIONS {
        for pose in CLIPS {
            let name = format!("{direction}_{pose}");
            let mut matches = meta.clips.iter().filter(|clip| clip.name == name);
            let clip = matches
                .next()
                .ok_or_else(|| invalid(&format!("missing clip {name}")))?;
            if matches.next().is_some() {
                return Err(invalid(&format!("duplicated clip {name}")));
            }
            for &index in &clip.frames {
                used[index] = true;
            }
            clips.push(clip.clone());
        }
    }
    let frames = frames
        .into_iter()
        .enumerate()
        .map(|(index, mut albedo)| {
            if !used[index] {
                return Ok(None);
            }
            let mut emissive = slice_frame(&emissive, w, h, meta.columns, index);
            let mut normal = slice_frame(&normal, w, h, meta.columns, index);
            if !albedo.pixels.iter().any(|p| p.a > 0)
                || !aligned(&albedo, Some(&emissive), Some(&normal))
            {
                return Err(invalid(&format!(
                    "empty frame or mismatched plate coverage at {index}"
                )));
            }
            for (layer, desc) in equipment_layers.iter().zip(&meta.equipment_layers) {
                let plate = slice_frame(&layer.image, w, h, meta.columns, index);
                let glow = layer
                    .emissive
                    .as_ref()
                    .map(|image| slice_frame(image, w, h, meta.columns, index));
                let relief = layer
                    .normal
                    .as_ref()
                    .map(|image| slice_frame(image, w, h, meta.columns, index));
                if !aligned(&plate, glow.as_ref(), relief.as_ref()) {
                    return Err(invalid(&format!(
                        "mismatched coverage on {} at frame {index}",
                        desc.id
                    )));
                }
                for (i, pixel) in plate
                    .pixels
                    .into_iter()
                    .enumerate()
                    .filter(|(_, p)| p.a != 0)
                {
                    albedo.pixels[i] = pixel;
                    emissive.pixels[i] = glow
                        .as_ref()
                        .map_or(Color::rgb(0, 0, 0), |frame| frame.pixels[i]);
                    normal.pixels[i] = relief
                        .as_ref()
                        .map_or(Color::rgb(128, 128, 255), |frame| frame.pixels[i]);
                }
            }
            let mut terminal_glows = Vec::new();
            let terminal = reduce(
                &albedo,
                &emissive,
                &normal,
                (24, 32),
                Some(&mut terminal_glows),
            );
            let preview = reduce(&albedo, &emissive, &normal, (18, 24), None);
            Ok(Some(MantleFrame {
                terminal,
                terminal_glows,
                preview,
                albedo,
                emissive,
                normal,
                pivot,
            }))
        })
        .collect::<Result<_, _>>()?;
    Ok(Mantle { clips, frames })
}

fn aligned(plate: &Sprite, glow: Option<&Sprite>, relief: Option<&Sprite>) -> bool {
    plate.pixels.iter().enumerate().all(|(index, pixel)| {
        matches!(pixel.a, 0 | 255)
            && [glow, relief]
                .into_iter()
                .flatten()
                .all(|mask| mask.pixels[index].a == pixel.a)
    })
}

/// Sample covered texels at the presentation scale. An emissive accent can
/// survive a whole footprint of dark metal, and empty texels never dilute edges.
fn reduce(
    source: &Sprite,
    emissive: &Sprite,
    normals: &Sprite,
    (w, h): (usize, usize),
    mut glows: Option<&mut Vec<usize>>,
) -> Sprite {
    let mut result = Sprite::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let xs = x * source.width / w..(x + 1) * source.width / w;
            let ys = y * source.height / h..(y + 1) * source.height / h;
            let samples = ys
                .flat_map(|sy| xs.clone().map(move |sx| sy * source.width + sx))
                .filter(|&i| source.pixels[i].a >= 128);
            let (mut sums, mut covered) = ([0; 3], 0);
            let mut brightest = (95, Color::BLACK);
            for i in samples.clone() {
                let p = source.pixels[i];
                sums[0] += i32::from(p.r);
                sums[1] += i32::from(p.g);
                sums[2] += i32::from(p.b);
                covered += 1;

                let glow = emissive.pixels[i];
                let peak = glow.r.max(glow.g).max(glow.b);
                if peak > brightest.0 {
                    // Give the emitting texel a readable floor without bleaching its hue.
                    brightest = (
                        peak,
                        Color::rgb(p.r.max(glow.r), p.g.max(glow.g), p.b.max(glow.b)),
                    );
                }
            }
            if covered == 0 {
                continue;
            }
            if brightest.0 > 95 {
                result.set_pixel(x, y, brightest.1);
                if let Some(glows) = glows.as_deref_mut() {
                    glows.push(y * w + x);
                }
                continue;
            }

            let mean = sums.map(|channel| channel / covered);
            let best = samples.min_by_key(|&i| {
                let p = source.pixels[i];
                [p.r, p.g, p.b]
                    .into_iter()
                    .zip(mean)
                    .map(|(channel, average)| (i32::from(channel) - average).pow(2))
                    .sum::<i32>()
            });
            if let Some(i) = best {
                let n = normals.pixels[i];
                // The authored normal plate has a neutral (128, 128, 255).
                let tilt = (128.0 - f32::from(n.r)) * 0.10 + (128.0 - f32::from(n.g)) * 0.15;
                let shade = (1.0 + tilt / 128.0).clamp(0.82, 1.14);
                result.set_pixel(x, y, source.pixels[i].scale(shade));
            }
        }
    }
    result
}

pub fn validate(root: &Path) -> Result<(usize, usize), AssetError> {
    // Leave room in the resident GPU atlas for enemies and world props.
    const ART_BUDGET: usize = 1536;
    let mut art = Vec::with_capacity(CLASSES.len());
    for class in CLASSES {
        art.push(load_mantle(root, class)?);
    }
    let named: Vec<_> = art
        .iter()
        .zip(CLASSES)
        .flat_map(|(mantle, class)| {
            mantle
                .frames
                .iter()
                .enumerate()
                .filter_map(move |(i, frame)| {
                    Some((format!("{}-{i}", class.id()), &frame.as_ref()?.albedo))
                })
        })
        .collect();
    let entries: Vec<_> = named
        .iter()
        .map(|(id, sprite)| (id.as_str(), *sprite))
        .collect();
    let atlas =
        super::atlas::SpriteAtlas::pack(&entries, 2048, 1).map_err(AssetError::Validation)?;
    if atlas.height > ART_BUDGET {
        return Err(AssetError::Validation(format!(
            "mantle atlas exceeds {ART_BUDGET} rows"
        )));
    }
    Ok((
        entries.len(),
        art.iter().map(|mantle| mantle.clips.len()).sum(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_sampling_retains_covered_edges_and_single_texel_emission() {
        let mut albedo = Sprite::new(6, 2);
        let mut emission = Sprite::new(6, 2);
        let mut normals = Sprite::new(6, 2);
        albedo.set_pixel(1, 1, Color::rgb(100, 70, 50));
        normals.set_pixel(1, 1, Color::rgb(32, 32, 255));
        for x in 4..6 {
            for y in 0..2 {
                albedo.set_pixel(x, y, Color::rgb(28, 35, 32));
            }
        }
        emission.set_pixel(5, 1, Color::rgb(42, 218, 170));
        let mut glows = Vec::new();
        let terminal = reduce(&albedo, &emission, &normals, (3, 1), Some(&mut glows));
        assert!(terminal.get_pixel(0, 0).r > 100);
        assert_eq!(terminal.get_pixel(1, 0), Color::TRANSPARENT);
        assert_eq!(terminal.get_pixel(2, 0), Color::rgb(42, 218, 170));
        assert_eq!(glows, [2]);
    }

    #[test]
    fn bundled_plates_validate_and_poses_clamp() {
        let (frames, clips) = validate(Path::new("assets")).expect("bundled mantle plates");
        assert_eq!(clips, CLASSES.len() * DIRECTIONS.len() * CLIPS.len());
        assert!(frames >= clips);
        let mantle = Mantles::bundled().get(ClassKind::Knight).unwrap();
        let (direction, pose) = (Direction4::South, MantlePose::Strike);
        let last = mantle.frame(direction, pose, 3);
        assert!(std::ptr::eq(mantle.progress(direction, pose, 1.0), last));
        assert_eq!(last.world_rect((50, 60), false), [38, 30, 24, 32]);
        assert_eq!(last.world_rect((50, 60), true), [38, 30, 24, 32]);
    }
}
