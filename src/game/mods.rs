//! Versioned, data-only mod manifest loader with safe path containment,
//! dependency checking, deterministic precedence, and clean fallback to built-in data.

use crate::assets::manifest::{load_sprite_sheet, resolve_safe_asset_path, LoadedSpriteSheet};
use crate::game::boss::BossCatalog;
use crate::game::combat::CombatData;
use crate::game::frame_data::AttackFrameTable;
use crate::game::narrative::LoreArchive;
use crate::game::world::ForestAreaConfig;
use crate::game::world_graph::WorldGraph;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const MOD_FORMAT_VERSION: u32 = 1;
pub const MOD_MANIFEST_FILENAME: &str = "mod.ron";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModContentPaths {
    #[serde(default)]
    pub combat: Option<String>,
    #[serde(default)]
    pub attacks: Option<String>,
    #[serde(default)]
    pub bosses: Option<String>,
    #[serde(default)]
    pub lore: Option<String>,
    #[serde(default)]
    pub world_graph: Option<String>,
    #[serde(default)]
    pub forest_area: Option<String>,
    #[serde(default)]
    pub sprites: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModManifest {
    #[serde(default = "default_mod_format_version")]
    pub format_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub load_order: i32,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub content: ModContentPaths,
}

fn default_mod_format_version() -> u32 {
    MOD_FORMAT_VERSION
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModError {
    pub mod_dir: PathBuf,
    pub message: String,
}

impl std::fmt::Display for ModError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "mod '{}': {}", self.mod_dir.display(), self.message)
    }
}

impl std::error::Error for ModError {}

#[derive(Default)]
pub struct ResolvedModOverrides {
    pub loaded_ids: Vec<String>,
    pub combat: Option<CombatData>,
    pub attacks: Option<AttackFrameTable>,
    pub bosses: Option<BossCatalog>,
    pub lore: Option<LoreArchive>,
    pub world_graph: Option<WorldGraph>,
    pub forest_area: Option<ForestAreaConfig>,
    pub sprites: HashMap<String, LoadedSpriteSheet>,
}

#[derive(Default)]
pub struct ModLoadReport {
    pub overrides: ResolvedModOverrides,
    pub warnings: Vec<ModError>,
}

static ACTIVE_MODS: OnceLock<ResolvedModOverrides> = OnceLock::new();

/// Installs validated mod overrides once at startup and returns any skipped-mod warnings.
pub fn initialize_from_dir(mods_dir: &Path) -> Vec<ModError> {
    let report = ModManager::discover_and_load(mods_dir);
    let _ = ACTIVE_MODS.set(report.overrides);
    report.warnings
}

pub fn active_combat() -> Option<&'static CombatData> {
    ACTIVE_MODS.get().and_then(|m| m.combat.as_ref())
}

pub fn active_attacks() -> Option<&'static AttackFrameTable> {
    ACTIVE_MODS.get().and_then(|m| m.attacks.as_ref())
}

pub fn active_bosses() -> Option<&'static BossCatalog> {
    ACTIVE_MODS.get().and_then(|m| m.bosses.as_ref())
}

pub fn active_lore() -> Option<&'static LoreArchive> {
    ACTIVE_MODS.get().and_then(|m| m.lore.as_ref())
}

pub fn active_world_graph() -> Option<&'static WorldGraph> {
    ACTIVE_MODS.get().and_then(|m| m.world_graph.as_ref())
}

pub fn active_forest_area() -> Option<&'static ForestAreaConfig> {
    ACTIVE_MODS.get().and_then(|m| m.forest_area.as_ref())
}

pub fn active_sprite(id: &str) -> Option<&'static LoadedSpriteSheet> {
    ACTIVE_MODS.get().and_then(|m| m.sprites.get(id))
}

struct DiscoveredMod {
    dir: PathBuf,
    manifest: ModManifest,
}

pub struct ModManager;

impl ModManager {
    /// Discovers `mod.ron` manifests inside immediate subdirectories of `mods_dir`,
    /// validates schemas, dependencies, duplicate IDs, and canonical path containment,
    /// then merges overrides in deterministic `(load_order, id)` precedence order.
    pub fn discover_and_load(mods_dir: &Path) -> ModLoadReport {
        let mut report = ModLoadReport::default();
        if !mods_dir.exists() {
            report.warnings.push(ModError {
                mod_dir: mods_dir.to_path_buf(),
                message: "mods directory does not exist (falling back to built-in data)".into(),
            });
            return report;
        }
        let entries = match fs::read_dir(mods_dir) {
            Ok(rd) => rd,
            Err(e) => {
                report.warnings.push(ModError {
                    mod_dir: mods_dir.to_path_buf(),
                    message: format!("failed to read mods directory: {e}"),
                });
                return report;
            }
        };

        let mut dirs: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();

        let mut discovered: Vec<DiscoveredMod> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();

        for dir in dirs {
            let manifest_path = dir.join(MOD_MANIFEST_FILENAME);
            if !manifest_path.exists() {
                continue;
            }
            match load_manifest(&dir, &manifest_path) {
                Ok(manifest) => {
                    if !seen_ids.insert(manifest.id.clone()) {
                        report.warnings.push(ModError {
                            mod_dir: dir,
                            message: format!("duplicate mod id '{}'", manifest.id),
                        });
                        continue;
                    }
                    discovered.push(DiscoveredMod { dir, manifest });
                }
                Err(err) => report.warnings.push(err),
            }
        }

        // Validate dependencies before applying overrides so missing deps fail cleanly.
        let valid_ids: HashSet<String> = discovered.iter().map(|m| m.manifest.id.clone()).collect();
        let mut ready: Vec<DiscoveredMod> = Vec::new();
        for item in discovered {
            if let Some(missing) = item
                .manifest
                .dependencies
                .iter()
                .find(|dep| !valid_ids.contains(*dep))
            {
                report.warnings.push(ModError {
                    mod_dir: item.dir,
                    message: format!(
                        "mod '{}' requires missing or invalid dependency '{missing}'",
                        item.manifest.id
                    ),
                });
                continue;
            }
            ready.push(item);
        }

        // Deterministic precedence: lower load_order applies first, higher overrides it; ties by id.
        ready.sort_by(|a, b| {
            a.manifest
                .load_order
                .cmp(&b.manifest.load_order)
                .then_with(|| a.manifest.id.cmp(&b.manifest.id))
        });

        let mut pending_sprites: BTreeMap<String, LoadedSpriteSheet> = BTreeMap::new();
        for item in ready {
            if let Err(err) = apply_mod(&item.dir, &item.manifest, &mut report.overrides, &mut pending_sprites) {
                report.warnings.push(err);
                continue;
            }
            report.overrides.loaded_ids.push(item.manifest.id);
        }
        report.overrides.sprites = pending_sprites.into_iter().collect();
        report
    }
}

fn validate_mod_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn load_manifest(mod_dir: &Path, manifest_path: &Path) -> Result<ModManifest, ModError> {
    let raw = fs::read_to_string(manifest_path).map_err(|e| ModError {
        mod_dir: mod_dir.to_path_buf(),
        message: format!("failed to read {MOD_MANIFEST_FILENAME}: {e}"),
    })?;
    let manifest: ModManifest = ron::from_str(&raw).map_err(|e| ModError {
        mod_dir: mod_dir.to_path_buf(),
        message: format!("invalid {MOD_MANIFEST_FILENAME}: {e}"),
    })?;
    if manifest.format_version != MOD_FORMAT_VERSION {
        return Err(ModError {
            mod_dir: mod_dir.to_path_buf(),
            message: format!(
                "unsupported format_version {} (expected {MOD_FORMAT_VERSION})",
                manifest.format_version
            ),
        });
    }
    if !validate_mod_id(&manifest.id) {
        return Err(ModError {
            mod_dir: mod_dir.to_path_buf(),
            message: format!(
                "invalid mod id '{}' (use ASCII alphanumeric, '-', or '_')",
                manifest.id
            ),
        });
    }
    if manifest.name.trim().is_empty() || manifest.version.trim().is_empty() {
        return Err(ModError {
            mod_dir: mod_dir.to_path_buf(),
            message: "mod name and version must not be empty".into(),
        });
    }
    Ok(manifest)
}

/// Validates relative path syntax AND canonical containment inside `mod_root`
/// so symlinks or directory junctions cannot escape the mod directory.
pub fn resolve_contained_mod_path(mod_root: &Path, relative: &str) -> Result<PathBuf, ModError> {
    let joined = resolve_safe_asset_path(mod_root, relative).map_err(|e| ModError {
        mod_dir: mod_root.to_path_buf(),
        message: e.to_string(),
    })?;
    let canon_root = fs::canonicalize(mod_root).map_err(|e| ModError {
        mod_dir: mod_root.to_path_buf(),
        message: format!("cannot canonicalize mod root: {e}"),
    })?;
    let canon_target = fs::canonicalize(&joined).map_err(|e| ModError {
        mod_dir: mod_root.to_path_buf(),
        message: format!("missing or unreadable mod file '{relative}': {e}"),
    })?;
    if !canon_target.starts_with(&canon_root) {
        return Err(ModError {
            mod_dir: mod_root.to_path_buf(),
            message: format!("path '{relative}' escapes mod root via link resolution"),
        });
    }
    Ok(canon_target)
}

fn read_ron_checked<T>(mod_root: &Path, relative: &str, label: &str) -> Result<T, ModError>
where
    T: for<'de> Deserialize<'de>,
{
    let path = resolve_contained_mod_path(mod_root, relative)?;
    let raw = fs::read_to_string(&path).map_err(|e| ModError {
        mod_dir: mod_root.to_path_buf(),
        message: format!("failed to read {label} '{relative}': {e}"),
    })?;
    ron::from_str(&raw).map_err(|e| ModError {
        mod_dir: mod_root.to_path_buf(),
        message: format!("invalid {label} RON '{relative}': {e}"),
    })
}

fn apply_mod(
    mod_root: &Path,
    manifest: &ModManifest,
    out: &mut ResolvedModOverrides,
    sprites_out: &mut BTreeMap<String, LoadedSpriteSheet>,
) -> Result<(), ModError> {
    // Stage all parsed assets before committing so a partial failure never leaves mixed state.
    let combat = match &manifest.content.combat {
        Some(rel) => Some(read_ron_checked::<CombatData>(mod_root, rel, "combat")?),
        None => None,
    };
    let attacks = match &manifest.content.attacks {
        Some(rel) => Some(read_ron_checked::<AttackFrameTable>(mod_root, rel, "attacks")?),
        None => None,
    };
    let bosses = match &manifest.content.bosses {
        Some(rel) => Some(read_ron_checked::<BossCatalog>(mod_root, rel, "bosses")?),
        None => None,
    };
    let lore = match &manifest.content.lore {
        Some(rel) => {
            let parsed = read_ron_checked::<LoreArchive>(mod_root, rel, "lore")?;
            if !parsed.validate() {
                return Err(ModError {
                    mod_dir: mod_root.to_path_buf(),
                    message: format!("lore archive '{rel}' failed schema validation"),
                });
            }
            Some(parsed)
        }
        None => None,
    };
    let world_graph = match &manifest.content.world_graph {
        Some(rel) => {
            let parsed = read_ron_checked::<WorldGraph>(mod_root, rel, "world_graph")?;
            if let Err(reason) = parsed.validate() {
                return Err(ModError {
                    mod_dir: mod_root.to_path_buf(),
                    message: format!("world_graph '{rel}' failed validation: {reason}"),
                });
            }
            Some(parsed)
        }
        None => None,
    };
    let forest_area = match &manifest.content.forest_area {
        Some(rel) => {
            let parsed = read_ron_checked::<ForestAreaConfig>(mod_root, rel, "forest_area")?;
            if let Err(errs) = parsed.validate() {
                return Err(ModError {
                    mod_dir: mod_root.to_path_buf(),
                    message: format!("forest_area '{rel}' failed validation: {}", errs.join("; ")),
                });
            }
            Some(parsed)
        }
        None => None,
    };

    let mut loaded_sprites = Vec::with_capacity(manifest.content.sprites.len());
    for rel in &manifest.content.sprites {
        // Ensure manifest path itself is contained inside the mod root before loading.
        let _ = resolve_contained_mod_path(mod_root, rel)?;
        let sheet = load_sprite_sheet(mod_root, rel).map_err(|e| ModError {
            mod_dir: mod_root.to_path_buf(),
            message: format!("sprite '{rel}' failed validation: {e}"),
        })?;
        // Ensure referenced image/mask paths also stay contained inside mod_root.
        let _ = resolve_contained_mod_path(mod_root, &sheet.meta.image)?;
        if let Some(em) = &sheet.meta.emissive_mask {
            let _ = resolve_contained_mod_path(mod_root, em)?;
        }
        if let Some(nm) = &sheet.meta.normal_map {
            let _ = resolve_contained_mod_path(mod_root, nm)?;
        }
        loaded_sprites.push(sheet);
    }

    if let Some(c) = combat {
        out.combat = Some(c);
    }
    if let Some(a) = attacks {
        out.attacks = Some(a);
    }
    if let Some(b) = bosses {
        out.bosses = Some(b);
    }
    if let Some(l) = lore {
        out.lore = Some(l);
    }
    if let Some(w) = world_graph {
        out.world_graph = Some(w);
    }
    if let Some(f) = forest_area {
        out.forest_area = Some(f);
    }
    for s in loaded_sprites {
        sprites_out.insert(s.meta.id.clone(), s);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "atrocitus_mods_{label}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn loads_valid_mods_in_deterministic_order_and_rejects_bad_manifests() {
        let root = temp_dir("valid_and_bad");

        // Mod A (load_order 10) overrides combat
        let mod_a = root.join("mod_a");
        fs::create_dir_all(&mod_a).unwrap();
        let mut combat_a = CombatData::default();
        combat_a.player.max_health = 14;
        fs::write(
            mod_a.join("combat.ron"),
            ron::ser::to_string_pretty(&combat_a, ron::ser::PrettyConfig::default()).unwrap(),
        )
        .unwrap();
        fs::write(
            mod_a.join(MOD_MANIFEST_FILENAME),
            r#"(
                format_version: 1,
                id: "mod_a",
                name: "Mod A",
                version: "1.0.0",
                load_order: 10,
                dependencies: [],
                content: (combat: Some("combat.ron")),
            )"#,
        )
        .unwrap();

        // Mod B (load_order 20, depends on mod_a) wins precedence over Mod A
        let mod_b = root.join("mod_b");
        fs::create_dir_all(&mod_b).unwrap();
        let mut combat_b = CombatData::default();
        combat_b.player.max_health = 18;
        fs::write(
            mod_b.join("combat.ron"),
            ron::ser::to_string_pretty(&combat_b, ron::ser::PrettyConfig::default()).unwrap(),
        )
        .unwrap();
        fs::write(
            mod_b.join(MOD_MANIFEST_FILENAME),
            r#"(
                format_version: 1,
                id: "mod_b",
                name: "Mod B",
                version: "1.0.0",
                load_order: 20,
                dependencies: ["mod_a"],
                content: (combat: Some("combat.ron")),
            )"#,
        )
        .unwrap();

        // Duplicate id rejected
        let mod_dup = root.join("mod_dup");
        fs::create_dir_all(&mod_dup).unwrap();
        fs::write(
            mod_dup.join(MOD_MANIFEST_FILENAME),
            r#"(
                format_version: 1,
                id: "mod_a",
                name: "Dup",
                version: "1.0.0",
            )"#,
        )
        .unwrap();

        // Unsupported format version rejected
        let mod_ver = root.join("mod_ver");
        fs::create_dir_all(&mod_ver).unwrap();
        fs::write(
            mod_ver.join(MOD_MANIFEST_FILENAME),
            r#"(
                format_version: 99,
                id: "mod_ver",
                name: "Future",
                version: "2.0.0",
            )"#,
        )
        .unwrap();

        // Missing dependency rejected
        let mod_dep = root.join("mod_dep");
        fs::create_dir_all(&mod_dep).unwrap();
        fs::write(
            mod_dep.join(MOD_MANIFEST_FILENAME),
            r#"(
                format_version: 1,
                id: "mod_dep",
                name: "Orphan",
                version: "1.0.0",
                dependencies: ["nonexistent_base"],
            )"#,
        )
        .unwrap();

        // Path traversal rejected
        let mod_esc = root.join("mod_esc");
        fs::create_dir_all(&mod_esc).unwrap();
        fs::write(
            mod_esc.join(MOD_MANIFEST_FILENAME),
            r#"(
                format_version: 1,
                id: "mod_esc",
                name: "Escape",
                version: "1.0.0",
                content: (combat: Some("../mod_a/combat.ron")),
            )"#,
        )
        .unwrap();

        // Corrupt RON rejected without poisoning valid mods
        let mod_bad_ron = root.join("mod_bad_ron");
        fs::create_dir_all(&mod_bad_ron).unwrap();
        fs::write(mod_bad_ron.join("combat.ron"), "{{not ron").unwrap();
        fs::write(
            mod_bad_ron.join(MOD_MANIFEST_FILENAME),
            r#"(
                format_version: 1,
                id: "mod_bad_ron",
                name: "Corrupt",
                version: "1.0.0",
                content: (combat: Some("combat.ron")),
            )"#,
        )
        .unwrap();

        let report = ModManager::discover_and_load(&root);
        assert_eq!(report.overrides.loaded_ids, vec!["mod_a", "mod_b"]);
        assert_eq!(report.overrides.combat.as_ref().unwrap().player.max_health, 18);
        assert_eq!(report.warnings.len(), 5);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_mods_dir_falls_back_gracefully() {
        let missing = std::env::temp_dir().join("atrocitus_definitely_missing_mods_dir_xyz");
        let _ = fs::remove_dir_all(&missing);
        let report = ModManager::discover_and_load(&missing);
        assert!(report.overrides.loaded_ids.is_empty());
        assert!(report.overrides.combat.is_none());
        assert_eq!(report.warnings.len(), 1);
    }
}
