use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribute {
    Vitality,
    Endurance,
    Might,
    Arcane,
    Resolve,
}

impl Attribute {
    pub const ALL: [Self; 5] = [
        Self::Vitality,
        Self::Endurance,
        Self::Might,
        Self::Arcane,
        Self::Resolve,
    ];
    pub const CAP: u8 = 5;

    pub fn label(self) -> &'static str {
        match self {
            Self::Vitality => "Vitality",
            Self::Endurance => "Endurance",
            Self::Might => "Might",
            Self::Arcane => "Arcane",
            Self::Resolve => "Resolve",
        }
    }

    pub fn benefit(self) -> &'static str {
        match self {
            Self::Vitality => "+1 max HP",
            Self::Endurance => "+8 max stamina",
            Self::Might => "+1 melee damage",
            Self::Arcane => "+10 max mana",
            Self::Resolve => "+10 max posture",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progression {
    ranks: [u8; 5],
}

impl Progression {
    pub fn rank(&self, attribute: Attribute) -> u8 {
        self.ranks[attribute as usize].min(Attribute::CAP)
    }

    pub fn cost(&self, attribute: Attribute) -> Option<u32> {
        let rank = self.rank(attribute);
        (rank < Attribute::CAP).then_some(120 + u32::from(rank) * 80)
    }

    pub fn invest(&mut self, attribute: Attribute, souls: &mut u32) -> Result<(), &'static str> {
        let cost = self.cost(attribute).ok_or("Attribute cap reached")?;
        let remaining = souls.checked_sub(cost).ok_or("Insufficient souls")?;
        self.ranks[attribute as usize] += 1;
        *souls = remaining;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn investment_charges_only_for_an_available_rank() {
        let mut progress = Progression::default();
        let mut souls = 119;
        assert!(progress.invest(Attribute::Vitality, &mut souls).is_err());
        assert_eq!(progress.rank(Attribute::Vitality), 0);
        assert_eq!(souls, 119);
        souls = 1_400;
        for _ in 0..Attribute::CAP {
            progress.invest(Attribute::Vitality, &mut souls).unwrap();
        }
        assert_eq!(souls, 0);
        souls = 9_999;
        assert!(progress.invest(Attribute::Vitality, &mut souls).is_err());
        assert_eq!(souls, 9_999);
        assert_eq!(progress.rank(Attribute::Vitality), Attribute::CAP);
        assert_eq!(progress.rank(Attribute::Arcane), 0);
    }
}
