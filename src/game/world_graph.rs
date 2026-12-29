use super::corruption::CorruptionState;
use super::world::ForestPartId;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs};

pub const ASHEN_COLOSSEUM: &str = "ashen_colosseum";

impl ForestPartId {
    pub fn region_id(self) -> &'static str {
        match self {
            Self::Chapel => "desecrated_chapel",
            Self::AutumnWoods => "autumnal_woods",
            Self::DeepForest => "gloomwood_deep",
            Self::CastleKeep => "dread_keep",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionNode {
    pub id: String,
    pub name: String,
    pub palette_hint: String,
    pub npc_ids: Vec<String>,
    pub boss_id: Option<String>,
    pub is_playable: bool,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GatewayEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub required_flag: Option<String>,
    pub min_corruption: f32,
    pub hidden_until_corrupted: bool,
    pub shortcut: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldState {
    pub discovered_regions: Vec<String>,
    pub unlocked_flags: Vec<String>,
    pub quest_states: Vec<(String, String)>,
}

impl WorldState {
    pub fn discover(&mut self, region: &str) {
        if !self.discovered_regions.iter().any(|id| id == region) {
            self.discovered_regions.push(region.into());
        }
    }

    pub fn has_flag(&self, flag: &str) -> bool {
        self.unlocked_flags.iter().any(|id| id == flag)
    }

    pub fn unlock(&mut self, flag: &str) {
        if !self.has_flag(flag) {
            self.unlocked_flags.push(flag.into());
        }
    }

    pub fn quest_stage(&self, quest: &str) -> Option<&str> {
        self.quest_states
            .iter()
            .find(|(id, _)| id == quest)
            .map(|(_, stage)| stage.as_str())
    }

    pub fn advance_quest(&mut self, quest: &str, stage: &str) {
        if let Some((_, current)) = self.quest_states.iter_mut().find(|(id, _)| id == quest) {
            stage.clone_into(current);
        } else {
            self.quest_states.push((quest.into(), stage.into()));
        }
    }
}

impl GatewayEdge {
    pub fn is_visible(&self, corruption: &CorruptionState) -> bool {
        !self.hidden_until_corrupted || corruption.reveals_hidden_paths()
    }
}

pub fn can_traverse(
    edge: &GatewayEdge,
    state: &WorldState,
    corruption: &CorruptionState,
) -> Result<(), &'static str> {
    if !edge.is_visible(corruption) {
        return Err("The passage is hidden");
    }
    if corruption.level() < edge.min_corruption {
        return Err("The passage requires more Blight");
    }
    if edge
        .required_flag
        .as_deref()
        .is_some_and(|flag| !state.has_flag(flag))
    {
        return Err("The passage is sealed");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldGraph {
    pub regions: Vec<RegionNode>,
    pub gateways: Vec<GatewayEdge>,
}

impl Default for WorldGraph {
    fn default() -> Self {
        ron::from_str(include_str!("../../data/world_graph.ron"))
            .expect("embedded world graph must be valid RON")
    }
}

impl WorldGraph {
    pub fn load() -> Self {
        if let Some(modded) = crate::game::mods::active_world_graph() {
            return modded.clone();
        }
        if let Ok(raw) = fs::read_to_string("data/world_graph.ron")
            && let Ok(graph) = ron::from_str::<Self>(&raw)
            && graph.validate().is_ok()
        {
            return graph;
        }
        Self::default()
    }

    pub fn region(&self, id: &str) -> Option<&RegionNode> {
        self.regions.iter().find(|region| region.id == id)
    }

    pub fn gateway(&self, from: &str, to: &str) -> Option<&GatewayEdge> {
        self.gateways
            .iter()
            .find(|gate| gate.from == from && gate.to == to)
    }

    pub fn traverse(
        &self,
        from: &str,
        to: &str,
        state: &WorldState,
        corruption: &CorruptionState,
    ) -> Result<(), &'static str> {
        let edge = self.gateway(from, to).ok_or("There is no passage here")?;
        if !self.region(to).is_some_and(|region| region.is_playable) {
            return Err("This passage leads beyond the surveyed regions");
        }
        can_traverse(edge, state, corruption)
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut regions = HashSet::new();
        for region in &self.regions {
            if !regions.insert(region.id.as_str()) {
                return Err(format!("Duplicate region {}", region.id));
            }
        }
        let mut ids = HashSet::new();
        let mut routes = HashSet::new();
        for edge in &self.gateways {
            if !ids.insert(&edge.id) || !routes.insert((&edge.from, &edge.to)) {
                return Err(format!("Duplicate gateway {}", edge.id));
            }
            if !regions.contains(edge.from.as_str()) || !regions.contains(edge.to.as_str()) {
                return Err(format!("Gateway {} has an unknown region", edge.id));
            }
            if !(0.0..=100.0).contains(&edge.min_corruption) {
                return Err(format!(
                    "Gateway {} has an invalid Blight threshold",
                    edge.id
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{boss::BossCatalog, world::ForestAreaConfig};

    #[test]
    fn graph_matches_the_embedded_fallback_and_playable_forest() {
        let raw = fs::read_to_string("data/world_graph.ron").unwrap();
        let mut graph: WorldGraph = ron::from_str(&raw).unwrap();
        assert_eq!(graph, WorldGraph::default());
        assert!(graph.validate().is_ok());
        let area = ForestAreaConfig::load();
        assert_eq!(
            graph.regions.iter().filter(|node| node.is_playable).count(),
            5
        );
        assert!(graph.region(ASHEN_COLOSSEUM).unwrap().is_playable);
        for part in &area.parts {
            assert!(graph.region(part.id.region_id()).unwrap().is_playable);
            for door in part.fog_wall.iter().chain(&part.return_fog_wall) {
                assert!(
                    graph
                        .gateway(part.id.region_id(), door.target_part.region_id())
                        .is_some()
                );
            }
        }
        for id in ["ossuary_cloister", "sunken_nave", "starless_choir"] {
            assert!(!graph.region(id).unwrap().is_playable);
        }
        let bosses = BossCatalog::default();
        for boss in graph
            .regions
            .iter()
            .filter_map(|node| node.boss_id.as_deref())
        {
            assert!(bosses.get(boss).is_some());
        }
        graph.gateways[0].to = "missing".into();
        assert!(graph.validate().is_err());
    }

    #[test]
    fn shortcuts_require_their_flags_and_blight_and_blueprints_are_inaccessible() {
        let graph = WorldGraph::default();
        let mut state = WorldState::default();
        let mut corruption = CorruptionState::default();
        let gate = graph
            .gateway("gloomwood_deep", "desecrated_chapel")
            .unwrap();
        assert!(gate.shortcut);
        assert!(!gate.is_visible(&corruption));
        state.unlock("vesper_compact");
        assert!(can_traverse(gate, &state, &corruption).is_err());
        corruption.gain(50.0);
        assert!(gate.is_visible(&corruption));
        assert!(can_traverse(gate, &WorldState::default(), &corruption).is_err());
        assert!(
            graph
                .traverse(&gate.from, &gate.to, &state, &corruption)
                .is_ok()
        );
        assert!(
            graph
                .traverse("dread_keep", ASHEN_COLOSSEUM, &state, &corruption)
                .is_err()
        );
        state.unlock("greatwood_slain");
        assert!(
            graph
                .traverse("dread_keep", ASHEN_COLOSSEUM, &state, &corruption)
                .is_ok()
        );
        assert!(
            graph
                .traverse("dread_keep", "ossuary_cloister", &state, &corruption)
                .is_err()
        );
    }
}
