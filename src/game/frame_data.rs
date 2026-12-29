//! Data-driven attack frame-data definitions and deterministic attack state machine.
//! Synchronized with `data/attacks.ron` via an embedded `include_str!` fallback.

use super::combat::HeightBand;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;

const DEFAULT_ATTACKS_RON: &str = include_str!("../../data/attacks.ron");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttackFrameData {
    pub id: String,
    pub startup: f32,
    pub active: f32,
    pub recovery: f32,
    pub damage: i32,
    pub posture_damage: f32,
    pub stamina_cost: f32,
    pub reach: f32,
    pub spread: f32,
    pub band: HeightBand,
    pub knockback: f32,
    pub cancel_window: f32,
    pub combo_window: f32,
    pub hit_stop: u32,
}

impl AttackFrameData {
    pub fn total_duration(&self) -> f32 {
        self.startup + self.active + self.recovery
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttackFrameTable {
    pub attacks: Vec<AttackFrameData>,
}

impl Default for AttackFrameTable {
    fn default() -> Self {
        ron::from_str(DEFAULT_ATTACKS_RON)
            .expect("embedded data/attacks.ron fallback must remain valid")
    }
}

impl AttackFrameTable {
    pub fn load() -> Self {
        if let Some(modded) = crate::game::mods::active_attacks() {
            return modded.clone();
        }
        if let Ok(raw) = fs::read_to_string("data/attacks.ron")
            && let Ok(parsed) = ron::from_str::<Self>(&raw)
        {
            return parsed;
        }
        Self::default()
    }

    pub fn get(&self, id: &str) -> Option<&AttackFrameData> {
        self.attacks.iter().find(|a| a.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackPhase {
    Startup,
    Active,
    Recovery,
    Done,
}

/// Deterministic, headless frame-data state machine preventing recovery skipping
/// and duplicate unintended target hits across active frames.
#[derive(Debug, Clone)]
pub struct AttackStateMachine {
    pub data: AttackFrameData,
    pub elapsed: f32,
    hit_targets: HashSet<usize>,
}

impl AttackStateMachine {
    pub fn new(data: AttackFrameData) -> Self {
        Self {
            data,
            elapsed: 0.0,
            hit_targets: HashSet::new(),
        }
    }

    pub fn advance(&mut self, dt: f32) -> AttackPhase {
        self.elapsed += dt.max(0.0);
        self.phase()
    }

    pub fn phase(&self) -> AttackPhase {
        if self.elapsed < self.data.startup {
            AttackPhase::Startup
        } else if self.elapsed < self.data.startup + self.data.active {
            AttackPhase::Active
        } else if self.elapsed < self.data.total_duration() {
            AttackPhase::Recovery
        } else {
            AttackPhase::Done
        }
    }

    /// Dodge cancel is permitted only during late recovery (`cancel_window` before `Done`).
    pub fn can_cancel_roll(&self) -> bool {
        if self.phase() != AttackPhase::Recovery {
            return false;
        }
        let remaining = self.data.total_duration() - self.elapsed;
        remaining <= self.data.cancel_window
    }

    /// Combo chaining opens only once active frames finish and within the configured window.
    pub fn can_combo(&self) -> bool {
        self.data.combo_window > 0.0
            && matches!(self.phase(), AttackPhase::Recovery | AttackPhase::Done)
            && self.elapsed <= self.data.total_duration() + self.data.combo_window
    }

    /// Records a target hit once per swing; returns `false` if already hit.
    pub fn register_hit(&mut self, entity_id: usize) -> bool {
        if self.phase() != AttackPhase::Active {
            return false;
        }
        self.hit_targets.insert(entity_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacks_ron_loads_and_matches_embedded_default() {
        let loaded = AttackFrameTable::load();
        let fallback = AttackFrameTable::default();
        assert_eq!(loaded, fallback);
        assert!(loaded.get("knight_combo_1").is_some());
        assert!(loaded.get("mage_bolt").unwrap().stamina_cost == 0.0);
    }

    #[test]
    fn state_machine_transitions_cleanly_and_deduplicates_hits() {
        let table = AttackFrameTable::default();
        let k1 = table.get("knight_combo_1").unwrap().clone();
        let mut sm = AttackStateMachine::new(k1);

        assert_eq!(sm.phase(), AttackPhase::Startup);
        assert!(!sm.register_hit(7), "startup frames must not register hits");
        assert!(!sm.can_cancel_roll());

        sm.advance(0.10);
        assert_eq!(sm.phase(), AttackPhase::Active);
        assert!(sm.register_hit(7));
        assert!(!sm.register_hit(7), "duplicate hit in same swing must be rejected");
        assert!(!sm.can_cancel_roll(), "active frames must not be roll-canceled");

        sm.advance(0.12);
        assert_eq!(sm.phase(), AttackPhase::Recovery);
        assert!(!sm.register_hit(9), "recovery frames must not register hits");
        assert!(sm.can_combo());
        assert!(!sm.can_cancel_roll(), "early recovery cannot be skipped");

        sm.advance(0.08);
        assert!(sm.can_cancel_roll(), "late recovery allows roll cancel");

        sm.advance(0.12);
        assert_eq!(sm.phase(), AttackPhase::Done);
    }
}
