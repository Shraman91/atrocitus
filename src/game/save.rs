//! Versioned atomic save persistence with backup (`.bak`) recovery.
//! Preserves legacy relative filenames (`save.ron`, `forest-checkpoint*.ron`)
//! while exposing explicit `LoadOutcome<T>` so corrupt files are never silently wiped.

use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, atomic::{AtomicUsize, Ordering}};

pub const SAVE_SCHEMA_VERSION: u32 = 1;
pub const SAVE_SLOT_COUNT: usize = 3;

struct SaveDirectories {
    app_data: PathBuf,
    first_slot: PathBuf,
}

static DIRECTORIES: OnceLock<SaveDirectories> = OnceLock::new();
static ACTIVE_SLOT: AtomicUsize = AtomicUsize::new(0);
static WRITE_LOCK: Mutex<()> = Mutex::new(());

pub fn default_save_dir() -> PathBuf {
    let home_dir = || std::env::var_os("HOME").filter(|path| !path.is_empty()).map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").filter(|path| !path.is_empty()).map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home_dir().map(|home| home.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| home_dir().map(|home| home.join(".local/share")))
    };
    base.map_or_else(|| PathBuf::from("."), |base| base.join("atrocitus"))
}

/// Selects on-disk locations at launch. Keep an existing CWD journey in slot one.
pub fn configure_save_directories() {
    DIRECTORIES.get_or_init(|| {
        let app_data = default_save_dir();
        let legacy = PathBuf::from(".");
        let first_slot = if ["save.ron", "save.ron.bak", "forest-checkpoint.ron", "forest-checkpoint-alt.ron"]
            .iter()
            .any(|name| legacy.join(name).exists())
        {
            legacy
        } else {
            app_data.clone()
        };
        SaveDirectories { app_data, first_slot }
    });
}

pub fn active_slot() -> usize {
    ACTIVE_SLOT.load(Ordering::Relaxed)
}

pub fn select_slot(index: usize) -> bool {
    if index >= SAVE_SLOT_COUNT {
        return false;
    }
    ACTIVE_SLOT.store(index, Ordering::Relaxed);
    true
}

fn slot_dir(base: &Path, index: usize) -> Option<PathBuf> {
    match index {
        0 => Some(base.to_path_buf()),
        index if index < SAVE_SLOT_COUNT => Some(base.join(format!("slot-{}", index + 1))),
        _ => None,
    }
}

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
        Self::active_file("save.ron")
    }

    pub fn slot(base: &Path, index: usize) -> Option<Self> {
        slot_dir(base, index).map(|dir| Self::in_dir(&dir, "save.ron"))
    }

    pub fn active_file(name: &str) -> Self {
        let index = active_slot();
        let base = DIRECTORIES.get().map_or(Path::new("."), |dirs| {
            if index == 0 { &dirs.first_slot } else { &dirs.app_data }
        });
        let dir = slot_dir(base, index).expect("active save slot is in range");
        Self::in_dir(&dir, name)
    }

    pub fn settings() -> Self {
        let dir = DIRECTORIES.get().map_or(Path::new("."), |dirs| dirs.app_data.as_path());
        Self::in_dir(dir, "settings.ron")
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
pub fn write_atomic_with_backup<T: Serialize + DeserializeOwned>(
    paths: &SavePaths,
    value: &T,
) -> io::Result<()> {
    let _write_guard = WRITE_LOCK.lock().map_err(|_| io::Error::other("Save lock poisoned"))?;
    let serialized = ron::to_string(value).map_err(io::Error::other)?;
    if let Some(dir) = paths.primary.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    write_synced(&paths.temp, serialized.as_bytes())?;

    match fs::read_to_string(&paths.primary) {
        Ok(previous) if ron::from_str::<T>(&previous).is_ok() => {
            let backup_temp = paths.backup.with_extension("bak.tmp");
            write_synced(&backup_temp, previous.as_bytes())?;
            fs::rename(backup_temp, &paths.backup)?;
        }
        Ok(_) => {}
        Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::InvalidData) => {}
        Err(error) => return Err(error),
    }
    fs::rename(&paths.temp, &paths.primary)
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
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

    match fs::read_to_string(&paths.backup) {
        Ok(raw) => match ron::from_str::<T>(&raw) {
            Ok(data) => return LoadOutcome::RecoveredFromBackup(data),
            Err(err) if primary_err.is_none() => return LoadOutcome::Corrupt(err.to_string()),
            Err(_) => {}
        },
        Err(err) if primary_err.is_none() && err.kind() != io::ErrorKind::NotFound => {
            return LoadOutcome::Corrupt(err.to_string());
        }
        Err(_) => {}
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

    #[test]
    fn three_slots_keep_primary_and_backup_separate() {
        let dir = std::env::temp_dir().join(format!(
            "atrocitus-slots-{}-{}", std::process::id(), rand::random::<u64>()
        ));
        let legacy = SavePaths::slot(&dir, 0).unwrap();
        assert_eq!(legacy.primary, dir.join("save.ron"));
        assert!(SavePaths::slot(&dir, 3).is_none());
        for index in 0..SAVE_SLOT_COUNT {
            let paths = SavePaths::slot(&dir, index).unwrap();
            for souls in [index as u32 + 10, index as u32 + 20] {
                write_atomic_with_backup(&paths, &DummySave { schema_version: 1, souls }).unwrap();
            }
        }
        let second_slot = SavePaths::slot(&dir, 1).unwrap();
        fs::write(&second_slot.primary, "broken").unwrap();
        assert!(matches!(load_with_backup::<DummySave>(&second_slot), LoadOutcome::RecoveredFromBackup(save) if save.souls == 11));
        write_atomic_with_backup(&second_slot, &DummySave { schema_version: 1, souls: 31 }).unwrap();
        fs::write(&second_slot.primary, "broken again").unwrap();
        assert!(matches!(load_with_backup::<DummySave>(&second_slot), LoadOutcome::RecoveredFromBackup(save) if save.souls == 11));
        for index in [0, 2] {
            let paths = SavePaths::slot(&dir, index).unwrap();
            assert!(matches!(load_with_backup::<DummySave>(&paths), LoadOutcome::Loaded(save) if save.souls == index as u32 + 20));
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
