use super::combat::{HeightBand, Hitbox, HitboxShape, Projectile, StatusEffectKind};
use super::inventory::{Inventory, Item, ItemRarity};
use super::player::Player;
use crate::engine::color::Color;

pub enum PackAction {
    Use(usize),
    Buy(usize),
    Forge(usize, usize),
    DebugItems,
}

pub const WARES: [(&str, u32, &str); 4] = [
    (
        "Abyssal Dart",
        150,
        "Cast a dart of dark magic in your facing direction.",
    ),
    (
        "Mist of Cinders",
        300,
        "Shroud yourself in ash for three seconds of protection.",
    ),
    (
        "Bloodflame Surge",
        550,
        "Spend one heart to scorch all foes within 48 paces.",
    ),
    (
        "Flask of Pure Vitriol",
        200,
        "Hurl an acid-coated bolt that corrodes its target.",
    ),
];

pub struct Recipe {
    pub label: &'static str,
    pub material: &'static str,
    pub count: u32,
    pub price: u32,
    pub strength: u8,
}
pub const RECIPES: [[Recipe; 3]; 3] = [
    [
        Recipe {
            label: "Hone the edge (+1 power)",
            material: "Titanite Shard",
            count: 1,
            price: 100,
            strength: 1,
        },
        Recipe {
            label: "Cinder forging (+2 power)",
            material: "Blood-Stained Amber",
            count: 1,
            price: 250,
            strength: 2,
        },
        Recipe {
            label: "Lordly reinforcement (+3 power)",
            material: "Lordly Cinder Shard",
            count: 1,
            price: 500,
            strength: 3,
        },
    ],
    [
        Recipe {
            label: "Strengthen mail (+1 guard)",
            material: "Bone Ash Charcoal",
            count: 1,
            price: 80,
            strength: 1,
        },
        Recipe {
            label: "Temper plates (+2 guard)",
            material: "Titanite Chunk",
            count: 1,
            price: 220,
            strength: 2,
        },
        Recipe {
            label: "Reinforce cuirass (+3 guard)",
            material: "Reinforced Cuirass Plating",
            count: 1,
            price: 400,
            strength: 3,
        },
    ],
    [
        Recipe {
            label: "Sharpen the edge (25% repair)",
            material: "",
            count: 0,
            price: 30,
            strength: 25,
        },
        Recipe {
            label: "Rebind the fittings (50% repair)",
            material: "",
            count: 0,
            price: 50,
            strength: 50,
        },
        Recipe {
            label: "Full overhaul (100% repair)",
            material: "",
            count: 0,
            price: 120,
            strength: 100,
        },
    ],
];

impl Inventory {
    fn spend_one(&mut self, i: usize, count: u32) {
        if let Some(item) = &mut self.slots[i] {
            item.count -= count;
            if item.count == 0 {
                self.slots[i] = None;
            }
        }
    }

    pub fn act(
        &mut self,
        action: PackAction,
        p: &mut Player,
        shots: &mut Vec<Projectile>,
        hits: &mut Vec<Hitbox>,
    ) -> &'static str {
        if p.is_dead {
            return "Unavailable while fallen";
        }
        match action {
            PackAction::DebugItems => {
                self.add_debug_items();
                "Added test items"
            }
            PackAction::Buy(i) => {
                let Some(&(name, price, description)) = WARES.get(i) else {
                    return "Unknown ware";
                };
                if p.souls < price {
                    return "Insufficient souls";
                }
                let item = Item {
                    name: name.into(),
                    description: description.into(),
                    category: "Consumable".into(),
                    count: 1,
                    rarity: ItemRarity::Rare,
                };
                if !self.add_item(item) {
                    return "Backpack full";
                }
                p.souls -= price;
                "Purchased and stored in backpack"
            }
            PackAction::Forge(tab, i) => {
                let Some(recipe) = RECIPES.get(tab).and_then(|r| r.get(i)) else {
                    return "Unknown recipe";
                };
                if tab == 2 && self.forge.wear == 0 {
                    return "Gear is already fully repaired";
                }
                if tab < 2
                    && (if tab == 0 {
                        self.forge.power
                    } else {
                        self.forge.guard
                    }) >= 6
                {
                    return "Maximum reinforcement reached";
                }
                if p.souls < recipe.price {
                    return "Insufficient souls";
                }
                if recipe.count > 0 {
                    let Some(slot) = self.slots.iter().position(|s| {
                        s.as_ref().is_some_and(|it| {
                            it.name == recipe.material && it.count >= recipe.count
                        })
                    }) else {
                        return "Missing forging material";
                    };
                    self.spend_one(slot, recipe.count);
                }
                p.souls -= recipe.price;
                match tab {
                    0 => self.forge.power = (self.forge.power + recipe.strength).min(6),
                    1 => self.forge.guard = (self.forge.guard + recipe.strength).min(6),
                    _ => self.forge.wear = self.forge.wear.saturating_sub(recipe.strength),
                }
                "Work completed"
            }
            PackAction::Use(i) => {
                let Some(item) = self.slots.get(i).and_then(Option::as_ref) else {
                    return "Empty slot";
                };
                match item.name.as_str() {
                    "Estus Flask" | "Purified Estus Tear" if p.hp == p.max_hp => {
                        return "Health is full";
                    }
                    "Estus Flask" | "Purified Estus Tear" => p.hp = (p.hp + 3).min(p.max_hp),
                    "Hero's Estus Draught" => {
                        p.hp = p.max_hp;
                        p.i_frames_timer = 5.;
                    }
                    "Autumn Bark Salve" => {
                        p.poison_timer = 0.;
                        p.acid_timer = 0.;
                    }
                    "Mist of Cinders" => p.i_frames_timer = 3.,
                    "Bioluminescent Spore Flask" => {
                        p.roll_cooldown = 0.;
                        p.mana = p.max_mana;
                    }
                    "Soul Vessel of the Desecrated" => p.souls = p.souls.saturating_add(250),
                    "Large Soul of a Lost Pilgrim" => p.souls = p.souls.saturating_add(400),
                    "Soul of an Ancient Sentinel" => p.souls = p.souls.saturating_add(750),
                    "Great Soul of the Dread Champion" => p.souls = p.souls.saturating_add(1200),
                    "Firebomb Crates" | "Bloodflame Surge" => {
                        if item.name == "Bloodflame Surge" {
                            if p.hp <= 1 {
                                return "Requires a spare heart";
                            }
                            p.hp -= 1;
                        }
                        hits.push(Hitbox {
                            origin: (p.x, p.y),
                            shape: HitboxShape::Circle { radius: 48. },
                            band: HeightBand::All,
                            damage: 10,
                            knockback: 18.,
                            knockback_dir: (0., 0.),
                            is_player: true,
                            hit_stop: 2,
                            status: None,
                        });
                        p.hit_enemies_this_attack.clear();
                    }
                    "Abyssal Dart" | "Flask of Pure Vitriol" | "Poison-Dipped Kukri" => {
                        let status = match item.name.as_str() {
                            "Flask of Pure Vitriol" => Some(StatusEffectKind::Acid),
                            "Poison-Dipped Kukri" => Some(StatusEffectKind::Poison),
                            _ => None,
                        };
                        shots.push(Projectile {
                            x: p.x,
                            y: p.y,
                            vx: 180. * p.facing_angle.cos(),
                            vy: 180. * p.facing_angle.sin(),
                            band: HeightBand::All,
                            damage: 7,
                            lifespan: 1.,
                            max_lifespan: 1.,
                            is_player: true,
                            status,
                            radius: 4.,
                            color: Color::rgb(150, 105, 190),
                            emissive: true,
                            is_lobbed: false,
                            lob_timer: 0.,
                            lob_duration: 0.,
                            target_pos: (p.x, p.y),
                        });
                    }
                    _ => return "This item has no direct use",
                }
                self.spend_one(i, 1);
                "Item used"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn purchases_forging_and_consumption_commit_only_when_valid() {
        let mut pack = Inventory::new();
        let mut player = Player::new(0., 0.);
        let (mut shots, mut hits) = (Vec::new(), Vec::new());
        player.souls = 100;
        pack.act(PackAction::Buy(0), &mut player, &mut shots, &mut hits);
        assert_eq!(player.souls, 100);
        pack.act(PackAction::Forge(0, 0), &mut player, &mut shots, &mut hits);
        assert_eq!((pack.forge.power, player.souls), (1, 0));
        player.souls = 150;
        pack.act(PackAction::Buy(0), &mut player, &mut shots, &mut hits);
        let slot = pack
            .slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|i| i.name == WARES[0].0))
            .unwrap();
        pack.act(PackAction::Use(slot), &mut player, &mut shots, &mut hits);
        assert_eq!(shots.len(), 1);
        assert_eq!(player.souls, 0);
        assert!(pack.slots[slot].is_none());
    }
}
