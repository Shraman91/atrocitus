//! Data-driven headless boss framework supporting multi-phase rules,
//! telegraphed attack cycling, posture-break stagger, and idempotent reward payout.

pub(crate) mod presentation;

use serde::{Deserialize, Serialize};
use std::fs;

const DEFAULT_BOSSES_RON: &str = include_str!("../../data/bosses.ron");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossPatternSpec {
    pub name: String,
    pub windup: f32,
    pub active: f32,
    pub recovery: f32,
    pub damage: i32,
    pub posture_damage: f32,
    pub range: f32,
    pub arc_half_angle: f32,
    pub callout: String,
}

impl BossPatternSpec {
    pub fn total_duration(&self) -> f32 {
        self.windup + self.active + self.recovery
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossPhaseSpec {
    pub phase_index: u8,
    /// Activate this phase once `hp / max_hp <= hp_threshold`.
    pub hp_threshold: f32,
    pub tempo_mult: f32,
    pub patterns: Vec<BossPatternSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossSpec {
    pub id: String,
    pub display_name: String,
    pub max_hp: i32,
    pub max_posture: f32,
    pub soul_reward: u32,
    pub reward_flag: String,
    pub phases: Vec<BossPhaseSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossCatalog {
    pub bosses: Vec<BossSpec>,
}

impl Default for BossCatalog {
    fn default() -> Self {
        ron::from_str(DEFAULT_BOSSES_RON)
            .expect("embedded data/bosses.ron fallback must remain valid")
    }
}

impl BossCatalog {
    pub fn load() -> Self {
        if let Some(modded) = crate::game::mods::active_bosses() {
            return modded.clone();
        }
        if let Ok(raw) = fs::read_to_string("data/bosses.ron")
            && let Ok(parsed) = ron::from_str::<Self>(&raw)
        {
            return parsed;
        }
        Self::default()
    }

    pub fn get(&self, id: &str) -> Option<&BossSpec> {
        self.bosses.iter().find(|b| b.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossEncounterState {
    Dormant,
    Active,
    Staggered,
    Defeated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossAttackStage {
    Windup,
    Active,
    Recovery,
}

/// Reusable headless controller for multi-phase boss encounters.
#[derive(Debug, Clone)]
pub struct BossController {
    pub spec: BossSpec,
    pub state: BossEncounterState,
    pub hp: i32,
    pub posture: f32,
    pub current_phase_idx: usize,
    pub pattern_idx: usize,
    pub cycle_elapsed: f32,
    pub stagger_timer: f32,
    pub active_hit_landed: bool,
    reward_claimed: bool,
}

impl BossController {
    pub fn new(spec: BossSpec) -> Self {
        let hp = spec.max_hp.max(1);
        Self {
            spec,
            state: BossEncounterState::Dormant,
            hp,
            posture: 0.0,
            current_phase_idx: 0,
            pattern_idx: 0,
            cycle_elapsed: 0.0,
            stagger_timer: 0.0,
            active_hit_landed: false,
            reward_claimed: false,
        }
    }

    /// Loads The Hollow Executioner headless vertical slice from `data/bosses.ron`.
    pub fn hollow_executioner() -> Self {
        let catalog = BossCatalog::load();
        let spec = catalog
            .get("hollow_executioner")
            .cloned()
            .unwrap_or_else(|| {
                BossCatalog::default()
                    .get("hollow_executioner")
                    .expect("hollow_executioner must exist in fallback catalog")
                    .clone()
            });
        Self::new(spec)
    }

    pub fn start(&mut self) {
        if self.state == BossEncounterState::Dormant {
            self.state = BossEncounterState::Active;
            self.cycle_elapsed = 0.0;
            self.active_hit_landed = false;
        }
    }

    pub fn current_phase(&self) -> &BossPhaseSpec {
        &self.spec.phases[self.current_phase_idx.min(self.spec.phases.len() - 1)]
    }

    pub fn current_pattern(&self) -> &BossPatternSpec {
        let phase = self.current_phase();
        &phase.patterns[self.pattern_idx % phase.patterns.len()]
    }

    pub fn attack_stage(&self) -> Option<BossAttackStage> {
        if self.state != BossEncounterState::Active {
            return None;
        }
        let pat = self.current_pattern();
        if self.cycle_elapsed < pat.windup {
            Some(BossAttackStage::Windup)
        } else if self.cycle_elapsed < pat.windup + pat.active {
            Some(BossAttackStage::Active)
        } else {
            Some(BossAttackStage::Recovery)
        }
    }

    pub fn telegraph_callout(&self) -> Option<&str> {
        if self.attack_stage() == Some(BossAttackStage::Windup) {
            Some(&self.current_pattern().callout)
        } else {
            None
        }
    }

    pub fn tick(&mut self, dt: f32) -> Option<BossAttackStage> {
        match self.state {
            BossEncounterState::Dormant | BossEncounterState::Defeated => None,
            BossEncounterState::Staggered => {
                self.stagger_timer -= dt.max(0.0);
                if self.stagger_timer <= 0.0 {
                    self.state = BossEncounterState::Active;
                    self.cycle_elapsed = 0.0;
                    self.active_hit_landed = false;
                }
                None
            }
            BossEncounterState::Active => {
                let tempo = self.current_phase().tempo_mult.max(0.1);
                let total = self.current_pattern().total_duration();
                self.cycle_elapsed += dt.max(0.0) * tempo;
                if self.cycle_elapsed >= total {
                    self.cycle_elapsed = 0.0;
                    self.active_hit_landed = false;
                    self.pattern_idx = (self.pattern_idx + 1) % self.current_phase().patterns.len();
                }
                self.attack_stage()
            }
        }
    }

    /// Applies HP + posture damage, handles phase transitions, posture stagger, and defeat.
    /// Returns `true` if the boss transitioned to `Defeated`.
    pub fn apply_hit(&mut self, damage: i32, posture_damage: f32) -> bool {
        if matches!(
            self.state,
            BossEncounterState::Dormant | BossEncounterState::Defeated
        ) {
            return false;
        }
        self.hp = (self.hp - damage.max(0)).max(0);
        if self.hp == 0 {
            self.state = BossEncounterState::Defeated;
            self.posture = 0.0;
            return true;
        }

        // Advance phase when HP crosses a lower phase threshold.
        let hp_ratio = self.hp as f32 / self.spec.max_hp.max(1) as f32;
        for (idx, phase) in self.spec.phases.iter().enumerate() {
            if idx > self.current_phase_idx && hp_ratio <= phase.hp_threshold {
                self.current_phase_idx = idx;
                self.pattern_idx = 0;
                self.cycle_elapsed = 0.0;
                self.active_hit_landed = false;
            }
        }

        if self.state == BossEncounterState::Active && posture_damage > 0.0 {
            self.posture += posture_damage;
            if self.posture >= self.spec.max_posture {
                self.posture = 0.0;
                self.state = BossEncounterState::Staggered;
                self.stagger_timer = 1.4;
                self.active_hit_landed = false;
            }
        }
        false
    }

    /// Pays out the boss soul reward at most once, even across repeated retry/reload calls.
    pub fn claim_reward(&mut self) -> Option<u32> {
        if self.state != BossEncounterState::Defeated || self.reward_claimed {
            return None;
        }
        self.reward_claimed = true;
        Some(self.spec.soul_reward)
    }

    /// Marks an already-defeated boss from persistent checkpoint state without paying again.
    pub fn restore_defeated(&mut self) {
        self.hp = 0;
        self.posture = 0.0;
        self.state = BossEncounterState::Defeated;
        self.reward_claimed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bosses_ron_matches_embedded_default_and_contains_both_encounters() {
        let loaded = BossCatalog::load();
        let fallback = BossCatalog::default();
        assert_eq!(loaded, fallback);
        assert!(loaded.get("blighted_greatwood").is_some());
        assert!(loaded.get("hollow_executioner").is_some());
    }

    #[test]
    fn hollow_executioner_transitions_phases_staggers_and_pays_reward_once() {
        let mut boss = BossController::hollow_executioner();
        assert_eq!(boss.state, BossEncounterState::Dormant);
        assert_eq!(boss.claim_reward(), None);

        boss.start();
        assert_eq!(boss.telegraph_callout(), Some("DELAYED CLEAVE"));
        assert_eq!(boss.tick(0.95), Some(BossAttackStage::Active));

        // Posture break interrupts attack into stagger window.
        assert!(!boss.apply_hit(20, 95.0));
        assert_eq!(boss.state, BossEncounterState::Staggered);
        boss.tick(1.5);
        assert_eq!(boss.state, BossEncounterState::Active);

        // Dropping to <= 50% HP enters phase 2 with faster Double Sweep pattern.
        assert!(!boss.apply_hit(70, 0.0));
        assert_eq!(boss.current_phase().phase_index, 2);
        assert_eq!(boss.telegraph_callout(), Some("DOUBLE SWEEP"));

        // Defeat pays reward strictly once.
        assert!(boss.apply_hit(200, 0.0));
        assert_eq!(boss.state, BossEncounterState::Defeated);
        assert_eq!(boss.claim_reward(), Some(2400));
        assert_eq!(boss.claim_reward(), None);
    }
}
