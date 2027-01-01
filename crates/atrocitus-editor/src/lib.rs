//! Standalone level-editor session engine reusing Atrocitus's exact RON area types.
//! Supports undo/redo editing, schema & gateway validation, template write protection,
//! and explicit-destination round-trip export.

use atrocitus::game::inventory::GroundItemConfig;
use atrocitus::game::world::{
    BonfireConfig, EnemySpawnConfig, FogWallConfig, ForestAreaConfig, ForestPartConfig,
    ForestPartId, PropConfig,
};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

#[cfg(any(test, feature = "gui"))]
pub mod authoring;

const MAX_UNDO_DEPTH: usize = 64;

#[derive(Debug, Clone)]
pub struct EditorSession {
    pub area: ForestAreaConfig,
    pub source_path: Option<PathBuf>,
    undo_stack: Vec<ForestAreaConfig>,
    redo_stack: Vec<ForestAreaConfig>,
}

impl EditorSession {
    pub fn from_area(area: ForestAreaConfig, source_path: Option<PathBuf>) -> Self {
        Self {
            area,
            source_path,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
        let area: ForestAreaConfig = ron::from_str(&raw)
            .map_err(|e| format!("failed to parse '{}': {e}", path.display()))?;
        Ok(Self::from_area(area, Some(path.to_path_buf())))
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    fn checkpoint(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.area.clone());
        self.redo_stack.clear();
    }

    fn part_mut(&mut self, id: ForestPartId) -> Result<&mut ForestPartConfig, String> {
        self.area
            .parts
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| format!("part {id:?} not found"))
    }

    pub fn edit_part<T>(
        &mut self,
        id: ForestPartId,
        edit: impl FnOnce(&mut ForestPartConfig) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut draft = self
            .area
            .get_part(id)
            .ok_or_else(|| format!("part {id:?} not found"))?
            .clone();
        let result = edit(&mut draft)?;
        let mut candidate = self.area.clone();
        *candidate
            .parts
            .iter_mut()
            .find(|part| part.id == id)
            .expect("draft room exists") = draft;
        Self::validate_area(&candidate).map_err(|errors| errors.join("; "))?;
        self.checkpoint();
        self.area = candidate;
        Ok(result)
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.area, prev);
        self.redo_stack.push(current);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.area, next);
        self.undo_stack.push(current);
        true
    }

    pub fn add_prop(&mut self, part_id: ForestPartId, prop: PropConfig) -> Result<(), String> {
        if self.area.get_part(part_id).is_none() {
            return Err(format!("part {part_id:?} not found"));
        }
        self.checkpoint();
        self.part_mut(part_id)?.props.push(prop);
        Ok(())
    }

    pub fn move_prop(
        &mut self,
        part_id: ForestPartId,
        index: usize,
        x: i32,
        y: i32,
    ) -> Result<(), String> {
        let part = self
            .area
            .get_part(part_id)
            .ok_or_else(|| format!("part {part_id:?} not found"))?;
        if index >= part.props.len() {
            return Err(format!(
                "prop index {index} out of bounds ({})",
                part.props.len()
            ));
        }
        self.checkpoint();
        let p = &mut self.part_mut(part_id)?.props[index];
        p.x = x;
        p.y = y;
        Ok(())
    }

    pub fn remove_prop(
        &mut self,
        part_id: ForestPartId,
        index: usize,
    ) -> Result<PropConfig, String> {
        let part = self
            .area
            .get_part(part_id)
            .ok_or_else(|| format!("part {part_id:?} not found"))?;
        if index >= part.props.len() {
            return Err(format!(
                "prop index {index} out of bounds ({})",
                part.props.len()
            ));
        }
        self.checkpoint();
        Ok(self.part_mut(part_id)?.props.remove(index))
    }

    pub fn add_enemy_spawn(
        &mut self,
        part_id: ForestPartId,
        spawn: EnemySpawnConfig,
    ) -> Result<(), String> {
        if self.area.get_part(part_id).is_none() {
            return Err(format!("part {part_id:?} not found"));
        }
        self.checkpoint();
        self.part_mut(part_id)?.enemy_spawns.push(spawn);
        Ok(())
    }

    pub fn move_enemy_spawn(
        &mut self,
        part_id: ForestPartId,
        index: usize,
        x: f32,
        y: f32,
    ) -> Result<(), String> {
        let part = self
            .area
            .get_part(part_id)
            .ok_or_else(|| format!("part {part_id:?} not found"))?;
        if index >= part.enemy_spawns.len() {
            return Err(format!(
                "enemy_spawn index {index} out of bounds ({})",
                part.enemy_spawns.len()
            ));
        }
        self.checkpoint();
        let sp = &mut self.part_mut(part_id)?.enemy_spawns[index];
        sp.x = x;
        sp.y = y;
        Ok(())
    }

    pub fn remove_enemy_spawn(
        &mut self,
        part_id: ForestPartId,
        index: usize,
    ) -> Result<EnemySpawnConfig, String> {
        let part = self
            .area
            .get_part(part_id)
            .ok_or_else(|| format!("part {part_id:?} not found"))?;
        if index >= part.enemy_spawns.len() {
            return Err(format!(
                "enemy_spawn index {index} out of bounds ({})",
                part.enemy_spawns.len()
            ));
        }
        self.checkpoint();
        Ok(self.part_mut(part_id)?.enemy_spawns.remove(index))
    }

    pub fn add_ground_item(
        &mut self,
        part_id: ForestPartId,
        item: GroundItemConfig,
    ) -> Result<(), String> {
        if self.area.get_part(part_id).is_none() {
            return Err(format!("part {part_id:?} not found"));
        }
        self.checkpoint();
        self.part_mut(part_id)?.ground_items.push(item);
        Ok(())
    }

    pub fn remove_ground_item(
        &mut self,
        part_id: ForestPartId,
        index: usize,
    ) -> Result<GroundItemConfig, String> {
        let part = self
            .area
            .get_part(part_id)
            .ok_or_else(|| format!("part {part_id:?} not found"))?;
        if index >= part.ground_items.len() {
            return Err(format!(
                "ground_item index {index} out of bounds ({})",
                part.ground_items.len()
            ));
        }
        self.checkpoint();
        Ok(self.part_mut(part_id)?.ground_items.remove(index))
    }

    pub fn set_bonfire(
        &mut self,
        part_id: ForestPartId,
        bonfire: Option<BonfireConfig>,
    ) -> Result<(), String> {
        if self.area.get_part(part_id).is_none() {
            return Err(format!("part {part_id:?} not found"));
        }
        self.checkpoint();
        self.part_mut(part_id)?.bonfire = bonfire;
        Ok(())
    }

    pub fn set_fog_wall(
        &mut self,
        part_id: ForestPartId,
        is_return: bool,
        wall: Option<FogWallConfig>,
    ) -> Result<(), String> {
        if self.area.get_part(part_id).is_none() {
            return Err(format!("part {part_id:?} not found"));
        }
        self.checkpoint();
        let part = self.part_mut(part_id)?;
        if is_return {
            part.return_fog_wall = wall;
        } else {
            part.fog_wall = wall;
        }
        Ok(())
    }

    /// Validates area structure, bounds, loot counts, spawns, bonfires, and gateway links.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        Self::validate_area(&self.area)
    }

    fn validate_area(area: &ForestAreaConfig) -> Result<(), Vec<String>> {
        let mut errors = match area.validate() {
            Ok(()) => Vec::new(),
            Err(errs) => errs,
        };
        for part in &area.parts {
            let max_x = i64::try_from(part.width)
                .unwrap_or(i64::MAX)
                .saturating_add(32);
            let max_y = i64::try_from(part.height)
                .unwrap_or(i64::MAX)
                .saturating_add(32);
            for (i, prop) in part.props.iter().enumerate() {
                if prop.x < -32
                    || i64::from(prop.x) > max_x
                    || prop.y < -32
                    || i64::from(prop.y) > max_y
                {
                    errors.push(format!(
                        "part {:?} prop[{i}] {:?} at ({}, {}) far outside bounds {}x{}",
                        part.id, prop.prop_type, prop.x, prop.y, part.width, part.height
                    ));
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Exports validated RON strictly to `dest`, refusing to overwrite bundled `data/` templates
    /// unless `allow_overwrite_template` is explicitly true.
    pub fn export_to(&self, dest: &Path, allow_overwrite_template: bool) -> Result<(), String> {
        if is_runtime_path(dest) {
            return Err(format!(
                "refusing to write to a runtime save or settings path '{}'",
                dest.display()
            ));
        }
        if !allow_overwrite_template && is_protected_template_path(dest) {
            return Err(format!(
                "refusing to overwrite bundled template path '{}'; pass --allow-overwrite-template or export to a separate destination",
                dest.display()
            ));
        }
        if let Err(errs) = self.validate() {
            return Err(format!("validation failed:\n- {}", errs.join("\n- ")));
        }
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
        }
        let ron_text = ron::ser::to_string_pretty(&self.area, ron::ser::PrettyConfig::default())
            .map_err(|e| format!("failed to serialize area RON: {e}"))?;
        fs::write(dest, ron_text).map_err(|e| format!("failed to write '{}': {e}", dest.display()))
    }

    /// The graphical editor only creates a new document at an explicit destination.
    pub fn export_new(&self, dest: &Path) -> Result<(), String> {
        if dest
            .extension()
            .and_then(|ext| ext.to_str())
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("ron"))
        {
            return Err("Choose a new .ron file".into());
        }
        if is_runtime_path(dest) || is_protected_template_path(dest) {
            return Err(
                "Choose a destination outside game data templates and runtime saves".into(),
            );
        }
        self.validate().map_err(|errors| errors.join("; "))?;
        let text = ron::ser::to_string_pretty(&self.area, ron::ser::PrettyConfig::default())
            .map_err(|e| e.to_string())?;
        // The parent must already exist so a failed export leaves no new directories.
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dest)
            .map_err(|e| format!("Could not create '{}': {e}", dest.display()))?;
        if let Err(err) = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
        {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err(format!("Could not write '{}': {err}", dest.display()));
        }
        Ok(())
    }
}

fn resolved_target(path: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(path).ok()?;
    let (prefix, root) = absolute
        .ancestors()
        .find_map(|prefix| fs::canonicalize(prefix).ok().map(|root| (prefix, root)))?;
    let mut resolved = root;
    for component in absolute.strip_prefix(prefix).ok()?.components() {
        match component {
            Component::ParentDir => {
                resolved.pop();
            }
            Component::Normal(name) => resolved.push(name),
            _ => {}
        }
    }
    Some(resolved)
}

fn is_runtime_path(path: &Path) -> bool {
    let reserved = |path: &Path| {
        path.file_name().is_some_and(|name| {
            let name = name.to_string_lossy().to_ascii_lowercase();
            let name = name
                .split(':')
                .next()
                .unwrap_or_default()
                .trim_end_matches([' ', '.']);
            name == "save"
                || name.starts_with("save.")
                || name.starts_with("forest-checkpoint")
                || name == "settings"
                || name.starts_with("settings.")
        })
    };
    if reserved(path) {
        return true;
    }
    let Some(target) = resolved_target(path) else {
        return false;
    };
    if reserved(&target) {
        return true;
    }
    let root = atrocitus::game::save::default_save_dir();
    root != Path::new(".") && resolved_target(&root).is_some_and(|root| target.starts_with(root))
}

/// Returns true when `path` targets the bundled repository `data/` directory templates.
pub fn is_protected_template_path(path: &Path) -> bool {
    let comps: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_ascii_lowercase()),
            _ => None,
        })
        .collect();
    if let Some(idx) = comps.iter().position(|c| c == "data") {
        let rest = &comps[idx + 1..];
        let is_bundled = matches!(
            rest.first().map(String::as_str),
            Some("areas")
                | Some("colosseum.ron")
                | Some("combat.ron")
                | Some("attacks.ron")
                | Some("bosses.ron")
                | Some("lore.ron")
                | Some("world_graph.ron")
        );
        if is_bundled {
            return true;
        }
    }

    let bundled_data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    if let Ok(canon_data) = fs::canonicalize(&bundled_data)
        && let Some(canon_dest) = resolved_target(path)
        && canon_dest.starts_with(&canon_data)
    {
        return true;
    }
    false
}

pub fn parse_part_id(s: &str) -> Result<ForestPartId, String> {
    match s.to_ascii_lowercase().as_str() {
        "chapel" => Ok(ForestPartId::Chapel),
        "autumnwoods" | "autumn_woods" | "woods" => Ok(ForestPartId::AutumnWoods),
        "deepforest" | "deep_forest" | "deep" => Ok(ForestPartId::DeepForest),
        "castlekeep" | "castle_keep" | "keep" => Ok(ForestPartId::CastleKeep),
        other => Err(format!("unknown ForestPartId '{other}'")),
    }
}

pub fn format_summary(area: &ForestAreaConfig) -> String {
    let mut out = format!("Area: {} ({} parts)\n", area.title, area.parts.len());
    for part in &area.parts {
        let bf = part
            .bonfire
            .as_ref()
            .map(|b| format!("bonfire='{}'({:.0},{:.0})", b.name, b.x, b.y))
            .unwrap_or_else(|| "no-bonfire".into());
        let fw = part
            .fog_wall
            .as_ref()
            .map(|g| format!("->{:?}({:.0},{:.0})", g.target_part, g.x, g.y))
            .unwrap_or_else(|| "none".into());
        out.push_str(&format!(
            "  {:?}: {}x{} | spawn=({:.0},{:.0}) | props={} spawns={} loot={} | {bf} | gate={fw}\n",
            part.id,
            part.width,
            part.height,
            part.player_spawn.0,
            part.player_spawn.1,
            part.props.len(),
            part.enemy_spawns.len(),
            part.ground_items.len(),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrocitus::game::enemy::EnemyKind;
    use atrocitus::game::inventory::ItemRarity;
    use atrocitus::game::world::PropType;

    #[test]
    fn round_trips_forest_fixture_with_undo_redo_and_template_protection() {
        let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/areas/forest.ron");
        let mut session = EditorSession::open(&bundled).unwrap();
        assert!(session.validate().is_ok());

        let orig_props = session
            .area
            .get_part(ForestPartId::Chapel)
            .unwrap()
            .props
            .len();
        let orig_spawns = session
            .area
            .get_part(ForestPartId::Chapel)
            .unwrap()
            .enemy_spawns
            .len();

        session
            .add_prop(
                ForestPartId::Chapel,
                PropConfig {
                    x: 42,
                    y: 44,
                    prop_type: PropType::GraveStone,
                },
            )
            .unwrap();
        session
            .move_prop(ForestPartId::Chapel, orig_props, 48, 50)
            .unwrap();
        session
            .add_enemy_spawn(
                ForestPartId::Chapel,
                EnemySpawnConfig {
                    kind: EnemyKind::Skeleton,
                    x: 64.0,
                    y: 66.0,
                },
            )
            .unwrap();
        session
            .add_ground_item(
                ForestPartId::Chapel,
                GroundItemConfig {
                    x: 70.0,
                    y: 72.0,
                    name: "Editor Test Shard".into(),
                    count: 2,
                    rarity: ItemRarity::Uncommon,
                    description: "Fixture loot item".into(),
                    category: "Material".into(),
                },
            )
            .unwrap();
        session
            .set_bonfire(
                ForestPartId::Chapel,
                Some(BonfireConfig {
                    x: 52.0,
                    y: 52.0,
                    name: "Test Hearth".into(),
                }),
            )
            .unwrap();

        assert!(session.undo());
        assert_ne!(
            session
                .area
                .get_part(ForestPartId::Chapel)
                .unwrap()
                .bonfire
                .as_ref()
                .unwrap()
                .name,
            "Test Hearth"
        );
        assert!(session.redo());
        assert_eq!(
            session
                .area
                .get_part(ForestPartId::Chapel)
                .unwrap()
                .bonfire
                .as_ref()
                .unwrap()
                .name,
            "Test Hearth"
        );

        // Template write protection must reject overwriting bundled data/ files.
        assert!(session.export_to(&bundled, false).is_err());
        assert!(
            session
                .export_to(Path::new("data/areas/forest.ron"), false)
                .is_err()
        );

        // Export to explicit temp path and verify lossless round-trip reload.
        let out_path = std::env::temp_dir().join(format!(
            "atrocitus_editor_roundtrip_{}.ron",
            std::process::id()
        ));
        let _ = fs::remove_file(&out_path);
        session.export_to(&out_path, false).unwrap();

        let reloaded = EditorSession::open(&out_path).unwrap();
        assert!(reloaded.validate().is_ok());
        let chapel = reloaded.area.get_part(ForestPartId::Chapel).unwrap();
        assert_eq!(chapel.props.len(), orig_props + 1);
        assert_eq!(
            (chapel.props[orig_props].x, chapel.props[orig_props].y),
            (48, 50)
        );
        assert_eq!(chapel.enemy_spawns.len(), orig_spawns + 1);
        assert!(
            chapel
                .ground_items
                .iter()
                .any(|g| g.name == "Editor Test Shard")
        );
        let _ = fs::remove_file(&out_path);
    }

    #[test]
    fn validation_catches_bad_gateway_target_spawn() {
        let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/areas/forest.ron");
        let mut session = EditorSession::open(&bundled).unwrap();
        session
            .set_fog_wall(
                ForestPartId::Chapel,
                false,
                Some(FogWallConfig {
                    x: 100.0,
                    y: 40.0,
                    width: 24.0,
                    target_part: ForestPartId::AutumnWoods,
                    target_spawn: (99999.0, 99999.0),
                    prompt: "Broken".into(),
                }),
            )
            .unwrap();
        assert!(session.validate().is_err());
    }
}
