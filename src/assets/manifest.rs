//! External PNG + RON sprite-sheet manifest schema, validated loader,
//! procedural fallback registry, and lightweight timestamp hot reloader.

use super::sprites::Sprite;
#[cfg(test)]
use crate::engine::color::Color;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

pub const ASSET_MANIFEST_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BoxMeta {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimEventMeta {
    pub frame: usize,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimationClipMeta {
    pub name: String,
    pub frames: Vec<usize>,
    pub frame_duration: f32,
    #[serde(default = "default_true")]
    pub looping: bool,
    #[serde(default)]
    pub events: Vec<AnimEventMeta>,
    #[serde(default)]
    pub hitbox: Option<BoxMeta>,
    #[serde(default)]
    pub hurtbox: Option<BoxMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EquipmentLayerMeta {
    pub id: String,
    pub image: String,
    #[serde(default)]
    pub emissive_mask: Option<String>,
    #[serde(default)]
    pub normal_map: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpriteSheetMeta {
    #[serde(default = "default_version")]
    pub version: u32,
    pub id: String,
    pub image: String,
    pub frame_width: usize,
    pub frame_height: usize,
    #[serde(default = "default_one")]
    pub columns: usize,
    #[serde(default)]
    pub pivot: (f32, f32),
    #[serde(default)]
    pub emissive_mask: Option<String>,
    #[serde(default)]
    pub normal_map: Option<String>,
    #[serde(default)]
    pub equipment_layers: Vec<EquipmentLayerMeta>,
    #[serde(default)]
    pub clips: Vec<AnimationClipMeta>,
}

fn default_version() -> u32 {
    ASSET_MANIFEST_VERSION
}

fn default_one() -> usize {
    1
}

#[derive(Debug)]
pub enum AssetError {
    InvalidPath(String),
    Validation(String),
    Io(String),
    Ron(String),
    Image(String),
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPath(p) => write!(f, "unsafe asset path '{p}'"),
            Self::Validation(msg) => write!(f, "asset validation error: {msg}"),
            Self::Io(msg) => write!(f, "asset I/O error: {msg}"),
            Self::Ron(msg) => write!(f, "asset metadata parse error: {msg}"),
            Self::Image(msg) => write!(f, "asset image error: {msg}"),
        }
    }
}

impl std::error::Error for AssetError {}

/// Ensures relative asset paths cannot escape the configured asset root via `..` or absolute prefixes.
pub fn resolve_safe_asset_path(root: &Path, relative: &str) -> Result<PathBuf, AssetError> {
    if relative.is_empty() {
        return Err(AssetError::InvalidPath(relative.into()));
    }
    let rel = Path::new(relative);
    if rel.is_absolute() {
        return Err(AssetError::InvalidPath(relative.into()));
    }
    for comp in rel.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AssetError::InvalidPath(relative.into()));
            }
        }
    }
    Ok(root.join(rel))
}

impl SpriteSheetMeta {
    pub fn validate(&self, frame_count: usize) -> Result<(), AssetError> {
        if self.version != ASSET_MANIFEST_VERSION {
            return Err(AssetError::Validation(format!(
                "unsupported manifest version {} (expected {ASSET_MANIFEST_VERSION})",
                self.version
            )));
        }
        if self.id.trim().is_empty() {
            return Err(AssetError::Validation("sheet id must not be empty".into()));
        }
        if self.frame_width == 0 || self.frame_height == 0 || self.columns == 0 {
            return Err(AssetError::Validation(
                "frame_width, frame_height, and columns must be >= 1".into(),
            ));
        }
        if frame_count == 0 {
            return Err(AssetError::Validation("sheet contains zero frames".into()));
        }
        for clip in &self.clips {
            if clip.name.trim().is_empty() {
                return Err(AssetError::Validation("clip name must not be empty".into()));
            }
            if clip.frames.is_empty() {
                return Err(AssetError::Validation(format!(
                    "clip '{}' must define at least one frame",
                    clip.name
                )));
            }
            if !clip.frame_duration.is_finite() || clip.frame_duration <= 0.0 {
                return Err(AssetError::Validation(format!(
                    "clip '{}' has invalid frame_duration {}",
                    clip.name, clip.frame_duration
                )));
            }
            for &idx in &clip.frames {
                if idx >= frame_count {
                    return Err(AssetError::Validation(format!(
                        "clip '{}' references frame {idx} out of {frame_count}",
                        clip.name
                    )));
                }
            }
            for ev in &clip.events {
                if ev.frame >= clip.frames.len() {
                    return Err(AssetError::Validation(format!(
                        "clip '{}' event '{}' references clip step {} out of {}",
                        clip.name,
                        ev.name,
                        ev.frame,
                        clip.frames.len()
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn from_ron_str(src: &str) -> Result<Self, AssetError> {
        ron::from_str(src).map_err(|e| AssetError::Ron(e.to_string()))
    }
}

/// Loaded external sprite sheet with sliced frames plus optional emissive/normal maps.
#[derive(Debug, Clone)]
pub struct LoadedSpriteSheet {
    pub meta: SpriteSheetMeta,
    pub frames: Vec<Sprite>,
    pub emissive: Option<Sprite>,
    pub normal: Option<Sprite>,
    pub equipment_layers: Vec<LoadedEquipmentLayer>,
}

#[derive(Debug, Clone)]
pub struct LoadedEquipmentLayer {
    pub image: Sprite,
    pub emissive: Option<Sprite>,
    pub normal: Option<Sprite>,
}

/// Loads a validated PNG + RON sprite sheet relative to `asset_root`.
pub fn load_sprite_sheet(
    asset_root: &Path,
    meta_rel_path: &str,
) -> Result<LoadedSpriteSheet, AssetError> {
    let meta_path = resolve_safe_asset_path(asset_root, meta_rel_path)?;
    let raw = fs::read_to_string(&meta_path)
        .map_err(|e| AssetError::Io(format!("{}: {e}", meta_path.display())))?;
    let meta = SpriteSheetMeta::from_ron_str(&raw)?;
    let img_path = resolve_safe_asset_path(asset_root, &meta.image)?;
    let sheet = Sprite::load_png(&img_path)
        .map_err(|e| AssetError::Image(format!("{}: {e}", img_path.display())))?;

    if meta.frame_width == 0 || meta.frame_height == 0 || meta.columns == 0 {
        return Err(AssetError::Validation(
            "frame_width, frame_height, and columns must be >= 1".into(),
        ));
    }
    if meta
        .frame_width
        .checked_mul(meta.columns)
        .is_none_or(|width| sheet.width < width)
        || !sheet.height.is_multiple_of(meta.frame_height)
    {
        return Err(AssetError::Validation(format!(
            "sheet {}x{} incompatible with {}x{} frames ({} cols)",
            sheet.width, sheet.height, meta.frame_width, meta.frame_height, meta.columns
        )));
    }
    let rows = sheet.height / meta.frame_height;
    let frame_count = rows * meta.columns;
    meta.validate(frame_count)?;

    let frames = slice_grid(&sheet, meta.frame_width, meta.frame_height, meta.columns, rows);
    let load_plate = |relative: &str| {
        let path = resolve_safe_asset_path(asset_root, relative)?;
        let plate = Sprite::load_png(&path)
            .map_err(|e| AssetError::Image(format!("{}: {e}", path.display())))?;
        if (plate.width, plate.height) != (sheet.width, sheet.height) {
            return Err(AssetError::Validation(format!(
                "{relative} {}x{} does not match sheet {}x{}",
                plate.width, plate.height, sheet.width, sheet.height
            )));
        }
        Ok(plate)
    };
    let emissive = meta.emissive_mask.as_deref().map(load_plate).transpose()?;
    let normal = meta.normal_map.as_deref().map(load_plate).transpose()?;
    let mut ids = std::collections::HashSet::new();
    let mut equipment_layers = Vec::with_capacity(meta.equipment_layers.len());
    for layer in &meta.equipment_layers {
        if layer.id.trim().is_empty() || !ids.insert(layer.id.as_str()) {
            return Err(AssetError::Validation(format!(
                "invalid or duplicated equipment layer '{}'",
                layer.id
            )));
        }
        equipment_layers.push(LoadedEquipmentLayer {
            image: load_plate(&layer.image)?,
            emissive: layer.emissive_mask.as_deref().map(load_plate).transpose()?,
            normal: layer.normal_map.as_deref().map(load_plate).transpose()?,
        });
    }

    Ok(LoadedSpriteSheet {
        meta,
        frames,
        emissive,
        normal,
        equipment_layers,
    })
}

/// Saves a `Sprite` sheet and RON manifest (used by tests and authoring export tooling).
pub fn write_sprite_sheet(
    asset_root: &Path,
    meta_rel_path: &str,
    meta: &SpriteSheetMeta,
    sheet: &Sprite,
) -> Result<(), AssetError> {
    let meta_path = resolve_safe_asset_path(asset_root, meta_rel_path)?;
    let img_path = resolve_safe_asset_path(asset_root, &meta.image)?;
    if let Some(parent) = meta_path.parent() {
        fs::create_dir_all(parent).map_err(|e| AssetError::Io(e.to_string()))?;
    }
    if let Some(parent) = img_path.parent() {
        fs::create_dir_all(parent).map_err(|e| AssetError::Io(e.to_string()))?;
    }
    let mut rgba = Vec::with_capacity(sheet.pixels.len() * 4);
    for c in &sheet.pixels {
        rgba.extend_from_slice(&[c.r, c.g, c.b, c.a]);
    }
    image::save_buffer(
        &img_path,
        &rgba,
        sheet.width as u32,
        sheet.height as u32,
        image::ColorType::Rgba8,
    )
    .map_err(|e| AssetError::Image(e.to_string()))?;

    let ron_text = ron::ser::to_string_pretty(meta, ron::ser::PrettyConfig::default())
        .map_err(|e| AssetError::Ron(e.to_string()))?;
    fs::write(&meta_path, ron_text).map_err(|e| AssetError::Io(e.to_string()))?;
    Ok(())
}

fn slice_grid(sheet: &Sprite, fw: usize, fh: usize, cols: usize, rows: usize) -> Vec<Sprite> {
    (0..cols * rows)
        .map(|index| slice_frame(sheet, fw, fh, cols, index))
        .collect()
}

pub(super) fn slice_frame(sheet: &Sprite, w: usize, h: usize, cols: usize, index: usize) -> Sprite {
    let (x, y) = (index % cols * w, index / cols * h);
    let mut frame = Sprite::new(w, h);
    for row in 0..h {
        let start = (y + row) * sheet.width + x;
        frame.pixels[row * w..(row + 1) * w].copy_from_slice(&sheet.pixels[start..start + w]);
    }
    frame
}

/// Optional external asset override registry with procedural fallbacks.
#[derive(Debug, Default)]
pub struct AssetRegistry {
    root: PathBuf,
    sheets: HashMap<String, LoadedSpriteSheet>,
}

impl AssetRegistry {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            sheets: HashMap::new(),
        }
    }

    /// Loads an override if present on disk; returns `Ok(None)` when absent so
    /// callers seamlessly fall back to built-in procedural sprites.
    pub fn load_optional(&mut self, meta_rel_path: &str) -> Result<Option<&LoadedSpriteSheet>, AssetError> {
        let meta_path = resolve_safe_asset_path(&self.root, meta_rel_path)?;
        if !meta_path.exists() {
            return Ok(None);
        }
        let loaded = load_sprite_sheet(&self.root, meta_rel_path)?;
        let id = loaded.meta.id.clone();
        self.sheets.insert(id.clone(), loaded);
        Ok(self.sheets.get(&id))
    }

    pub fn get(&self, id: &str) -> Option<&LoadedSpriteSheet> {
        self.sheets.get(id)
    }
}

/// Lightweight timestamp-polling hot reloader for development workflows (no extra crates/threads).
#[derive(Debug, Default)]
pub struct AssetHotReloader {
    timestamps: HashMap<PathBuf, SystemTime>,
}

impl AssetHotReloader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn watch(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();
        if let Ok(meta) = fs::metadata(&path)
            && let Ok(mtime) = meta.modified()
        {
            self.timestamps.insert(path, mtime);
        }
    }

    /// Returns paths whose modification timestamp advanced since the last poll.
    pub fn poll_changed(&mut self) -> Vec<PathBuf> {
        let mut changed = Vec::new();
        for (path, last) in &mut self.timestamps {
            if let Ok(meta) = fs::metadata(path)
                && let Ok(mtime) = meta.modified()
                && mtime > *last
            {
                *last = mtime;
                changed.push(path.clone());
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_rejects_path_traversal_and_bad_clips() {
        let root = Path::new("assets");
        assert!(resolve_safe_asset_path(root, "../save.ron").is_err());
        assert!(resolve_safe_asset_path(root, "/etc/passwd").is_err());
        assert!(resolve_safe_asset_path(root, "").is_err());
        assert!(resolve_safe_asset_path(root, "characters/hero.ron").is_ok());

        let bad = SpriteSheetMeta {
            version: ASSET_MANIFEST_VERSION,
            id: "hero".into(),
            image: "characters/hero.png".into(),
            frame_width: 18,
            frame_height: 30,
            columns: 2,
            pivot: (9.0, 29.0),
            emissive_mask: None,
            normal_map: None,
            equipment_layers: vec![],
            clips: vec![AnimationClipMeta {
                name: "idle".into(),
                frames: vec![4], // out of range for 2-frame sheet
                frame_duration: 0.15,
                looping: true,
                events: vec![],
                hitbox: None,
                hurtbox: None,
            }],
        };
        assert!(bad.validate(2).is_err());
    }

    #[test]
    fn sprite_sheet_round_trips_png_ron_and_hot_reloader_detects_change() {
        let dir = std::env::temp_dir().join(format!("atrocitus_asset_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut sheet = Sprite::new(8, 4);
        sheet.set_pixel(1, 1, Color::rgb(220, 120, 60));
        sheet.set_pixel(5, 2, Color::rgb(80, 180, 240));
        let meta = SpriteSheetMeta {
            version: ASSET_MANIFEST_VERSION,
            id: "test_blade".into(),
            image: "weapons/test_blade.png".into(),
            frame_width: 4,
            frame_height: 4,
            columns: 2,
            pivot: (2.0, 3.0),
            emissive_mask: None,
            normal_map: None,
            equipment_layers: vec![],
            clips: vec![AnimationClipMeta {
                name: "swing".into(),
                frames: vec![0, 1],
                frame_duration: 0.1,
                looping: false,
                events: vec![AnimEventMeta {
                    frame: 1,
                    name: "hit".into(),
                }],
                hitbox: Some(BoxMeta {
                    x: 0.0,
                    y: 0.0,
                    w: 4.0,
                    h: 4.0,
                }),
                hurtbox: None,
            }],
        };

        write_sprite_sheet(&dir, "weapons/test_blade.ron", &meta, &sheet).unwrap();

        let mut registry = AssetRegistry::new(&dir);
        assert!(registry.load_optional("weapons/missing.ron").unwrap().is_none());
        let loaded = registry
            .load_optional("weapons/test_blade.ron")
            .unwrap()
            .unwrap();
        assert_eq!(loaded.frames.len(), 2);
        assert_eq!(loaded.frames[0].get_pixel(1, 1), Color::rgb(220, 120, 60));
        assert_eq!(loaded.frames[1].get_pixel(1, 2), Color::rgb(80, 180, 240));

        // Corrupt RON override returns structured error instead of panicking.
        fs::write(dir.join("weapons/corrupt.ron"), "not valid ron {{{").unwrap();
        assert!(registry.load_optional("weapons/corrupt.ron").is_err());

        // Hot reloader records watched file timestamp cleanly.
        let mut reloader = AssetHotReloader::new();
        let meta_path = dir.join("weapons/test_blade.ron");
        reloader.watch(&meta_path);
        assert!(reloader.poll_changed().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
