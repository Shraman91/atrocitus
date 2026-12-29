use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum CorruptionTier {
    #[default]
    Pure,
    Tainted,
    Vespered,
    Unbound,
}

impl CorruptionTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pure => "Pure",
            Self::Tainted => "Tainted",
            Self::Vespered => "Vespered",
            Self::Unbound => "Unbound",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CorruptionState {
    pub value: f32,
    pub total_gained: f32,
    pub purges: u32,
}

impl CorruptionState {
    pub fn level(&self) -> f32 {
        if self.value.is_nan() {
            0.0
        } else {
            self.value.clamp(0.0, 100.0)
        }
    }

    pub fn gain(&mut self, amount: f32) {
        if amount.is_finite() && amount > 0.0 {
            let previous = self.level();
            self.value = (previous + amount).min(100.0);
            self.total_gained += self.value - previous;
        }
    }

    pub fn purge(&mut self, amount: f32) {
        if amount.is_finite() && amount > 0.0 && self.level() > 0.0 {
            self.value = (self.level() - amount).max(0.0);
            self.purges = self.purges.saturating_add(1);
        }
    }

    pub fn tier(&self) -> CorruptionTier {
        match self.level() {
            value if value >= 75.0 => CorruptionTier::Unbound,
            value if value >= 50.0 => CorruptionTier::Vespered,
            value if value >= 25.0 => CorruptionTier::Tainted,
            _ => CorruptionTier::Pure,
        }
    }

    pub fn damage_multiplier(&self) -> f32 {
        1.0 + self.damage_bonus_percent() as f32 / 100.0
    }

    pub(crate) fn damage_bonus_percent(&self) -> u8 {
        match self.tier() {
            CorruptionTier::Pure => 0,
            CorruptionTier::Tainted => 12,
            CorruptionTier::Vespered => 25,
            CorruptionTier::Unbound => 40,
        }
    }

    pub fn effective_max_hp(&self, base_max_hp: i32) -> i32 {
        let penalty = match self.tier() {
            CorruptionTier::Pure => 0,
            CorruptionTier::Tainted => 1,
            CorruptionTier::Vespered => 2,
            CorruptionTier::Unbound => 3,
        };
        base_max_hp.saturating_sub(penalty).max(6)
    }

    pub fn enemy_aggro_multiplier(&self) -> f32 {
        match self.tier() {
            CorruptionTier::Pure | CorruptionTier::Tainted => 1.0,
            CorruptionTier::Vespered => 1.12,
            CorruptionTier::Unbound => 1.22,
        }
    }

    pub fn posture_strain_multiplier(&self) -> f32 {
        if self.tier() == CorruptionTier::Unbound {
            1.25
        } else {
            1.0
        }
    }

    pub fn reveals_hidden_paths(&self) -> bool {
        self.tier() >= CorruptionTier::Vespered
    }

    pub fn shader_intensity(&self) -> f32 {
        self.level() / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_and_modifiers_change_at_the_thresholds() {
        for (value, tier, damage, hp, aggro, strain, hidden) in [
            (0.0, CorruptionTier::Pure, 1.0, 10, 1.0, 1.0, false),
            (24.99, CorruptionTier::Pure, 1.0, 10, 1.0, 1.0, false),
            (25.0, CorruptionTier::Tainted, 1.12, 9, 1.0, 1.0, false),
            (49.99, CorruptionTier::Tainted, 1.12, 9, 1.0, 1.0, false),
            (50.0, CorruptionTier::Vespered, 1.25, 8, 1.12, 1.0, true),
            (74.99, CorruptionTier::Vespered, 1.25, 8, 1.12, 1.0, true),
            (75.0, CorruptionTier::Unbound, 1.40, 7, 1.22, 1.25, true),
            (100.0, CorruptionTier::Unbound, 1.40, 7, 1.22, 1.25, true),
        ] {
            let state = CorruptionState {
                value,
                ..CorruptionState::default()
            };
            assert_eq!(state.tier(), tier);
            assert_eq!(state.damage_multiplier(), damage);
            assert_eq!(state.effective_max_hp(10), hp);
            assert_eq!(state.enemy_aggro_multiplier(), aggro);
            assert_eq!(state.posture_strain_multiplier(), strain);
            assert_eq!(state.reveals_hidden_paths(), hidden);
        }
    }

    #[test]
    fn gain_and_purge_track_applied_changes_at_the_caps() {
        let mut state = CorruptionState::default();
        state.gain(85.0);
        state.gain(25.0);
        state.gain(-40.0);
        state.gain(f32::NAN);
        assert_eq!(state.value, 100.0);
        assert_eq!(state.total_gained, 100.0);
        assert_eq!(state.effective_max_hp(7), 6);
        assert_eq!(state.shader_intensity(), 1.0);
        state.purge(150.0);
        state.purge(25.0);
        state.purge(-10.0);
        state.gain(25.0);
        assert_eq!(state.value, 25.0);
        assert_eq!(state.purges, 1);
        assert_eq!(state.total_gained, 125.0);
    }
}
