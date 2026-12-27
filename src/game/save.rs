//! Versioned atomic save persistence with backup (`.bak`) recovery.
//! Preserves legacy relative filenames (`save.ron`, `forest-checkpoint*.ron`)
//! while exposing explicit `LoadOutcome<T>` so corrupt files are never silently wiped.

use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const SAVE_SCHEMA_VERSION: u32 = 1;

/// Logical save file locations (defaults preserve existing relative CWD paths).
#[derive(Debug, Clone)]
pub struct SavePaths {
    pub primary: PathBuf,
    pub backup: PathBuf,
    pub temp: PathBuf,
}

impl SavePaths {
    pub fn for_file(name: &str) -> Self {
        let primary = PathBuf::from(name);
        let backup = PathBuf::from(format!("{name}.bak"));
        let temp = PathBuf::from(format!("{name}.tmp"));
        Self {
            primary,
            backup,
            temp,
        }
    }

    pub fn in_dir(dir: &Path, name: &str) -> Self {
        Self {
            primary: dir.join(name),
            backup: dir.join(format!("{name}.bak")),
            temp: dir.join(format!("{name}.tmp")),
        }
    }

    pub fn main_save() -> Self {
        Self {
            primary: PathBuf::from("save.ron"),
            backup: PathBuf::from("save.ron.bak"),
            temp: PathBuf::from("save.tmp"),
        }
    }
}

/// Result of attempting to load a versioned RON save file.
#[derive(Debug)]
pub enum LoadOutcome<T> {
    Loaded(T),
    RecoveredFromBackup(T),
    Missing,
    Corrupt(String),
}

impl<T> LoadOutcome<T> {
    pub fn into_option(self) -> Option<T> {
        match self {
            Self::Loaded(v) | Self::RecoveredFromBackup(v) => Some(v),
            Self::Missing | Self::Corrupt(_) => None,
        }
    }
}

/// Writes `value` as RON to `paths.temp`, syncs bytes to disk, copies any existing
/// valid primary file to `paths.backup`, and atomically renames `temp` to `primary`.
pub fn write_atomic_with_backup<T: Serialize>(paths: &SavePaths, value: &T) -> io::Result<()> {
    let serialized = ron::to_string(value).map_err(io::Error::other)?;
    let mut file = File::create(&paths.temp)?;
    file.write_all(serialized.as_bytes())?;
    file.sync_all()?;
    drop(file);

    if paths.primary.exists() {
        let _ = fs::copy(&paths.primary, &paths.backup);
    }
    fs::rename(&paths.temp, &paths.primary)
}

/// Loads `paths.primary`, transparently falling back to `paths.backup` if the
/// primary file exists but fails to parse or read.
pub fn load_with_backup<T: DeserializeOwned>(paths: &SavePaths) -> LoadOutcome<T> {
    let primary_exists = paths.primary.exists();
    let primary_err = if primary_exists {
        match fs::read_to_string(&paths.primary).and_then(|raw| {
            ron::from_str::<T>(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        }) {
            Ok(data) => return LoadOutcome::Loaded(data),
            Err(err) => Some(err.to_string()),
        }
    } else {
        None
    };

    if paths.backup.exists()
        && let Ok(raw) = fs::read_to_string(&paths.backup)
        && let Ok(data) = ron::from_str::<T>(&raw)
    {
        return LoadOutcome::RecoveredFromBackup(data);
    }

    match primary_err {
        Some(err) => LoadOutcome::Corrupt(err),
        None => LoadOutcome::Missing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct DummySave {
        #[serde(default)]
        schema_version: u32,
        souls: u32,
    }

    #[test]
    fn atomic_save_rotates_backup_and_recovers_from_corruption() {
        let dir = std::env::temp_dir().join(format!(
            "atrocitus-save-test-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        ));
        fs::create_dir_all(&dir).unwrap();
        let paths = SavePaths::in_dir(&dir, "save.ron");

        write_atomic_with_backup(&paths, &DummySave { schema_version: 1, souls: 42 }).unwrap();
        write_atomic_with_backup(&paths, &DummySave { schema_version: 1, souls: 99 }).unwrap();
        assert!(matches!(load_with_backup::<DummySave>(&paths), LoadOutcome::Loaded(d) if d.souls == 99));

        // Corrupt primary; recovery must pull the previous intact snapshot from `.bak`.
        fs::write(&paths.primary, "{broken ron").unwrap();
        assert!(matches!(
            load_with_backup::<DummySave>(&paths),
            LoadOutcome::RecoveredFromBackup(d) if d.souls == 42
        ));

        let _ = fs::remove_dir_all(&dir);
    }
}
