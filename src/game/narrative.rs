use super::corruption::{CorruptionState, CorruptionTier};
use super::world_graph::WorldState;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs};

pub const GREATWOOD_SLAIN: &str = "greatwood_slain";
pub const KEEP_ENDING: &str = "keep_ending";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoreEntry {
    pub id: String,
    pub title: String,
    pub text: String,
    pub hidden_corruption_text: Option<String>,
    pub min_corruption: f32,
}

impl LoreEntry {
    pub fn hidden_text(&self, corruption: &CorruptionState) -> Option<&str> {
        if corruption.reveals_hidden_paths() && corruption.level() >= self.min_corruption {
            self.hidden_corruption_text.as_deref()
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DialogueEffect {
    SetFlag(String),
    AddCorruption(f32),
    PurgeCorruption(f32),
    AdvanceQuest { quest: String, stage: String },
}

impl DialogueEffect {
    pub fn apply(&self, world: &mut WorldState, corruption: &mut CorruptionState) {
        match self {
            Self::SetFlag(flag) => world.unlock(flag),
            Self::AddCorruption(amount) => corruption.gain(*amount),
            Self::PurgeCorruption(amount) => corruption.purge(*amount),
            Self::AdvanceQuest { quest, stage } => world.advance_quest(quest, stage),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DialogueChoice {
    pub label: String,
    pub next_node: Option<String>,
    pub required_flag: Option<String>,
    pub min_corruption: f32,
    pub effects: Vec<DialogueEffect>,
}

impl DialogueChoice {
    pub fn available(&self, world: &WorldState, corruption: &CorruptionState) -> bool {
        corruption.level() >= self.min_corruption
            && self
                .required_flag
                .as_deref()
                .is_none_or(|flag| world.has_flag(flag))
    }

    pub fn apply(&self, world: &mut WorldState, corruption: &mut CorruptionState) -> bool {
        if !self.available(world, corruption) {
            return false;
        }
        for effect in &self.effects {
            effect.apply(world, corruption);
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DialogueNode {
    pub id: String,
    pub lore_id: String,
    pub choices: Vec<DialogueChoice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoreArchive {
    pub entries: Vec<LoreEntry>,
    pub dialogue: Vec<DialogueNode>,
}

impl Default for LoreArchive {
    fn default() -> Self {
        ron::from_str(include_str!("../../data/lore.ron")).expect("embedded lore must be valid RON")
    }
}

impl LoreArchive {
    pub fn load() -> Self {
        if let Some(modded) = crate::game::mods::active_lore() {
            return modded.clone();
        }
        if let Ok(raw) = fs::read_to_string("data/lore.ron")
            && let Ok(archive) = ron::from_str::<Self>(&raw)
            && archive.validate()
        {
            return archive;
        }
        Self::default()
    }

    pub fn entry(&self, id: &str) -> Option<&LoreEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn node(&self, id: &str) -> Option<&DialogueNode> {
        self.dialogue.iter().find(|node| node.id == id)
    }

    pub fn validate(&self) -> bool {
        let entries: HashSet<_> = self.entries.iter().map(|entry| &entry.id).collect();
        let nodes: HashSet<_> = self.dialogue.iter().map(|node| &node.id).collect();
        entries.len() == self.entries.len()
            && nodes.len() == self.dialogue.len()
            && self.node("rite").is_some()
            && self
                .entries
                .iter()
                .all(|entry| (0.0..=100.0).contains(&entry.min_corruption))
            && self.dialogue.iter().all(|node| {
                entries.contains(&node.lore_id)
                    && node.choices.iter().all(|choice| {
                        (0.0..=100.0).contains(&choice.min_corruption)
                            && choice
                                .next_node
                                .as_ref()
                                .is_none_or(|next| nodes.contains(next))
                    })
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndingKind {
    AshenDawn,
    VesperCompact,
    UnboundEclipse,
}

impl EndingKind {
    pub fn resolve(world: &WorldState, tier: CorruptionTier) -> Self {
        if tier == CorruptionTier::Unbound && world.has_flag("eclipse_oath") {
            Self::UnboundEclipse
        } else if tier >= CorruptionTier::Vespered && world.has_flag("vesper_compact") {
            Self::VesperCompact
        } else {
            Self::AshenDawn
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::AshenDawn => "Ashen Dawn",
            Self::VesperCompact => "Vesper Compact",
            Self::UnboundEclipse => "Unbound Eclipse",
        }
    }

    pub fn stage(self) -> &'static str {
        match self {
            Self::AshenDawn => "ashen_dawn",
            Self::VesperCompact => "vesper_compact",
            Self::UnboundEclipse => "unbound_eclipse",
        }
    }

    pub fn from_stage(stage: &str) -> Option<Self> {
        match stage {
            "ashen_dawn" => Some(Self::AshenDawn),
            "vesper_compact" => Some(Self::VesperCompact),
            "unbound_eclipse" => Some(Self::UnboundEclipse),
            _ => None,
        }
    }

    pub fn epilogue(self) -> &'static str {
        match self {
            Self::AshenDawn => "The fire catches. For the first time, the watch can come home.",
            Self::VesperCompact => {
                "At dawn, the bells ring for the living and the names beneath the pools."
            }
            Self::UnboundEclipse => {
                "You leave the hearth cold. Over the ridge, your shadow walks ahead of you."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lore_matches_the_fallback_and_observes_hidden_thresholds() {
        let archive: LoreArchive =
            ron::from_str(&fs::read_to_string("data/lore.ron").unwrap()).unwrap();
        assert_eq!(archive, LoreArchive::default());
        assert!(archive.validate());
        let mut corruption = CorruptionState::default();
        let compact = archive.entry("moonroot_debt").unwrap();
        let watch = archive.entry("eclipse_oath").unwrap();
        corruption.gain(49.0);
        assert_eq!(compact.hidden_text(&corruption), None);
        corruption.gain(1.0);
        assert!(compact.hidden_text(&corruption).is_some());
        assert_eq!(watch.hidden_text(&corruption), None);
        corruption.gain(25.0);
        assert!(watch.hidden_text(&corruption).is_some());
    }

    #[test]
    fn choices_gate_effects_and_resolve_endings_deterministically() {
        let archive = LoreArchive::default();
        let mut world = WorldState::default();
        let mut corruption = CorruptionState::default();
        let rite = archive.node("rite").unwrap();
        let compact = &archive.node("compact").unwrap().choices[0];
        let oath = &archive.node("watch").unwrap().choices[0];
        assert!(!compact.apply(&mut world, &mut corruption));
        assert!(!oath.apply(&mut world, &mut corruption));
        for _ in 0..3 {
            assert!(rite.choices[0].apply(&mut world, &mut corruption));
        }
        assert!(!oath.apply(&mut world, &mut corruption));
        assert_eq!(
            EndingKind::resolve(&world, corruption.tier()),
            EndingKind::AshenDawn
        );
        assert!(compact.apply(&mut world, &mut corruption));
        assert!(compact.apply(&mut world, &mut corruption));
        assert_eq!(world.quest_stage("moonroot_debt"), Some("sworn"));
        assert_eq!(world.unlocked_flags.len(), 1);
        assert_eq!(
            EndingKind::resolve(&world, corruption.tier()),
            EndingKind::VesperCompact
        );
        assert!(oath.apply(&mut world, &mut corruption));
        assert_eq!(
            EndingKind::resolve(&world, corruption.tier()),
            EndingKind::UnboundEclipse
        );
        assert!(rite.choices[1].apply(&mut world, &mut corruption));
        assert_eq!(corruption.purges, 1);
        assert_eq!(
            EndingKind::resolve(&world, corruption.tier()),
            EndingKind::VesperCompact
        );
    }
}
