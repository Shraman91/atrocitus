use crate::engine::{audio::AudioSettings, input::VirtualKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io,
};

use super::save::{SavePaths, load_with_backup, write_atomic_with_backup};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Roll,
    Interact,
    TogglePace,
    Sprint,
    Backpack,
    Map,
    Spellbook,
    LockOn,
    Rite,
}

impl Action {
    pub const ALL: [Self; 13] = [
        Self::MoveUp,
        Self::MoveDown,
        Self::MoveLeft,
        Self::MoveRight,
        Self::Roll,
        Self::Interact,
        Self::TogglePace,
        Self::Sprint,
        Self::Backpack,
        Self::Map,
        Self::Spellbook,
        Self::LockOn,
        Self::Rite,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MoveUp => "Move forward",
            Self::MoveDown => "Move backward",
            Self::MoveLeft => "Move left / turn left",
            Self::MoveRight => "Move right / turn right",
            Self::Roll => "Dodge roll",
            Self::Interact => "Interact",
            Self::TogglePace => "Toggle walk / run",
            Self::Sprint => "Hold to swap pace",
            Self::Backpack => "Backpack",
            Self::Map => "Map",
            Self::Spellbook => "Spellbook",
            Self::LockOn => "Target lock",
            Self::Rite => "Bonfire rite / Moonroot passage",
        }
    }

    pub fn default_key(self) -> VirtualKey {
        match self {
            Self::MoveUp => VirtualKey::W,
            Self::MoveDown => VirtualKey::S,
            Self::MoveLeft => VirtualKey::A,
            Self::MoveRight => VirtualKey::D,
            Self::Roll => VirtualKey::Space,
            Self::Interact => VirtualKey::E,
            Self::TogglePace => VirtualKey::R,
            Self::Sprint => VirtualKey::Shift,
            Self::Backpack => VirtualKey::B,
            Self::Map => VirtualKey::M,
            Self::Spellbook => VirtualKey::K,
            Self::LockOn => VirtualKey::Tab,
            Self::Rite => VirtualKey::Char('v'),
        }
    }

    pub(crate) fn arrow_alias(self) -> Option<VirtualKey> {
        match self {
            Self::MoveUp => Some(VirtualKey::Up),
            Self::MoveDown => Some(VirtualKey::Down),
            Self::MoveLeft => Some(VirtualKey::Left),
            Self::MoveRight => Some(VirtualKey::Right),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KeyBindings(HashMap<Action, VirtualKey>);

impl KeyBindings {
    pub fn movement_label(&self) -> String {
        [
            Action::MoveUp,
            Action::MoveLeft,
            Action::MoveDown,
            Action::MoveRight,
        ]
        .into_iter()
        .map(|action| self.key(action).label())
        .collect::<Vec<_>>()
        .join("/")
    }

    pub fn key(&self, action: Action) -> VirtualKey {
        self.0
            .get(&action)
            .copied()
            .unwrap_or_else(|| action.default_key())
    }

    pub fn rebind(&mut self, action: Action, key: VirtualKey) -> Result<(), &'static str> {
        let key = key
            .bindable()
            .ok_or("Choose a letter, number, Space, Shift or Tab")?;
        if let Some(conflict) = Action::ALL
            .into_iter()
            .find(|&other| other != action && self.key(other) == key)
        {
            return Err(conflict.label());
        }
        if key == action.default_key() {
            self.0.remove(&action);
        } else {
            self.0.insert(action, key);
        }
        Ok(())
    }

    fn normalize(&mut self) {
        let mut used = HashSet::new();
        let mut bindings = HashMap::new();
        for action in Action::ALL {
            let Some(key) = self.key(action).bindable().filter(|&key| used.insert(key)) else {
                *self = Self::default();
                return;
            };
            if key != action.default_key() {
                bindings.insert(action, key);
            }
        }
        self.0 = bindings;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccessibilitySettings {
    pub reduced_motion: bool,
    pub screen_shake_scale: f32,
    pub flash_intensity: f32,
    pub high_contrast: bool,
    pub colorblind_signals: bool,
    pub wide_hud: bool,
}

impl Default for AccessibilitySettings {
    fn default() -> Self {
        Self {
            reduced_motion: false,
            screen_shake_scale: 1.0,
            flash_intensity: 1.0,
            high_contrast: false,
            colorblind_signals: false,
            wide_hud: false,
        }
    }
}

pub(crate) fn unit_interval(value: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(0.0, 1.0)
    }
}

impl AccessibilitySettings {
    pub fn shake_scale(self) -> f32 {
        if self.reduced_motion {
            0.0
        } else {
            unit_interval(self.screen_shake_scale, 1.0)
        }
    }

    pub fn flash_scale(self) -> f32 {
        if self.reduced_motion {
            0.0
        } else {
            unit_interval(self.flash_intensity, 1.0)
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    pub audio: AudioSettings,
    pub accessibility: AccessibilitySettings,
    pub bindings: KeyBindings,
    pub graphics: GraphicsSettings,
    pub assistance: AssistanceSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssistanceSettings {
    pub control_hints: bool,
}

impl Default for AssistanceSettings {
    fn default() -> Self {
        Self {
            control_hints: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsSettings {
    pub bloom: bool,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self { bloom: true }
    }
}

impl GraphicsSettings {
    pub fn apply(
        self,
        mut config: crate::engine::render_backend::PostProcessConfig,
    ) -> crate::engine::render_backend::PostProcessConfig {
        config.enable_bloom &= self.bloom;
        config
    }
}

impl UserSettings {
    pub fn load() -> Self {
        Self::load_from(&SavePaths::settings())
    }

    pub fn try_save(&self) -> io::Result<()> {
        self.save_to(&SavePaths::settings())
    }

    pub fn load_from(paths: &SavePaths) -> Self {
        let mut settings: Self = load_with_backup(paths).into_option().unwrap_or_default();
        settings.normalize();
        settings
    }

    pub fn save_to(&self, paths: &SavePaths) -> io::Result<()> {
        let mut settings = self.clone();
        settings.normalize();
        write_atomic_with_backup(paths, &settings)
    }

    pub fn normalize(&mut self) {
        self.audio = self.audio.normalized();
        self.accessibility.screen_shake_scale =
            unit_interval(self.accessibility.screen_shake_scale, 1.0);
        self.accessibility.flash_intensity = unit_interval(self.accessibility.flash_intensity, 1.0);
        self.bindings.normalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::input::InputState;

    #[test]
    fn settings_defaults_and_atomic_round_trip_preserve_partial_legacy_files() {
        let dir = std::env::temp_dir().join(format!(
            "atrocitus-settings-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let paths = SavePaths::in_dir(&dir, "settings.ron");
        std::fs::write(&paths.primary, "(audio: (master: 0.6))").unwrap();
        let mut settings = UserSettings::load_from(&paths);
        assert_eq!(settings.audio.master, 0.6);
        assert_eq!(settings.audio.ui, 1.0);
        assert_eq!(settings.accessibility, AccessibilitySettings::default());
        assert_eq!(settings.bindings, KeyBindings::default());
        settings.audio.muted = true;
        settings.accessibility.colorblind_signals = true;
        settings.accessibility.reduced_motion = true;
        settings
            .bindings
            .rebind(Action::Roll, VirtualKey::Char('q'))
            .unwrap();
        settings.save_to(&paths).unwrap();
        assert_eq!(UserSettings::load_from(&paths), settings);
        std::fs::write(&paths.primary, "{broken").unwrap();
        let backup = UserSettings::load_from(&paths);
        assert_eq!(backup.audio.master, 0.6);
        assert!(!backup.audio.muted);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bindings_conflict_across_key_aliases_and_drive_the_action_frame() {
        let mut bindings = KeyBindings::default();
        assert_eq!(
            bindings.rebind(Action::Roll, VirtualKey::Char('E')),
            Err(Action::Interact.label())
        );
        assert!(bindings.rebind(Action::Roll, VirtualKey::Escape).is_err());
        bindings
            .rebind(Action::Roll, VirtualKey::Char('Q'))
            .unwrap();
        let mut input = InputState::new();
        input.set_bindings(&bindings);
        input.press_key_for_test(VirtualKey::Space);
        assert!(!input.action_frame((0.0, 0.0), false).roll_pressed);
        input.press_key_for_test(VirtualKey::Char('q'));
        assert!(input.action_frame((0.0, 0.0), false).roll_pressed);
        bindings = KeyBindings::default();
        input.set_bindings(&bindings);
        assert!(input.action_frame((0.0, 0.0), false).roll_pressed);
    }
}
