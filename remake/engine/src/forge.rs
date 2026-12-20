use crate::{
    Draw, Player,
    catalog::{DATA, Item, Stock},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgeRules {
    pub seal: String,
    pub heat_max: u8,
    pub heat_bonus: f64,
    pub fuse_count: usize,
    pub qualities: Vec<Quality>,
    pub bases: Vec<RelicBase>,
    pub reforge: BTreeMap<String, Cost>,
    pub fuse: BTreeMap<String, Cost>,
    pub reshape: BTreeMap<String, Cost>,
    pub slots: Vec<String>,
    pub enchant_per_level: f64,
    pub protect_item: String,
    pub enchants: Vec<Enchant>,
}
#[derive(Deserialize)]
pub struct Quality {
    pub id: String,
    pub name: String,
    pub weight: f64,
}
#[derive(Deserialize)]
pub struct RelicBase {
    pub id: String,
    pub name: String,
    pub icon: String,
}
#[derive(Deserialize)]
pub struct Cost {
    pub gold: u64,
    pub dust: u64,
}
#[derive(Deserialize)]
pub struct Enchant {
    pub gold: u64,
    pub items: Stock,
    pub chance: f64,
    pub risky: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Forge {
    pub heat: u8,
    pub reforged: u64,
    pub fused: u64,
    pub reshaped: u64,
    pub ascended: u64,
    pub forged_mythic: u64,
    pub discoveries: BTreeMap<String, u64>,
    pub enchantments: BTreeMap<String, usize>,
    #[serde(default)]
    pub last: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ForgeCommand {
    Enchant {
        slot: String,
        level: usize,
        protect: bool,
    },
    Reforge {
        item: String,
        slot: Option<String>,
        sealed: bool,
    },
    Fuse {
        quality: String,
        base: String,
    },
    Reshape {
        item: String,
        base: String,
    },
}
impl ForgeRules {
    pub fn rank(&self, quality: &str) -> Option<usize> {
        self.qualities.iter().position(|q| q.id == quality)
    }
    fn roll(
        &self,
        start: usize,
        upgrade_from: usize,
        boost: f64,
        draw: &mut impl Draw,
    ) -> &Quality {
        let weight = |i: usize, q: &Quality| q.weight * if i > upgrade_from { boost } else { 1. };
        let pool = self.qualities.iter().enumerate().skip(start);
        let total: f64 = pool.clone().map(|(i, q)| weight(i, q)).sum();
        let mut r = draw.unit() * total;
        pool.filter_map(|(i, q)| {
            r -= weight(i, q);
            (r < 0.).then_some(q)
        })
        .next()
        .unwrap_or(self.qualities.last().expect("relic qualities"))
    }
}
impl Player {
    pub fn enchant_level(&self, slot: &str) -> usize {
        self.forge
            .enchantments
            .get(slot)
            .copied()
            .unwrap_or_default()
    }
    pub fn enchant_multiplier(&self, slot: &str) -> f64 {
        1. + self.enchant_level(slot) as f64 * DATA.forge.enchant_per_level
    }
    pub fn enchant_chance(&self, rule: &Enchant) -> f64 {
        (rule.chance + self.modifier("enchantChance")).min(1.)
    }
    pub fn can_enchant(&self, rule: &Enchant) -> bool {
        self.gold >= rule.gold as f64 && self.holds(&rule.items)
    }
    pub fn can_pay_forge(&self, c: &Cost) -> bool {
        self.gold >= c.gold as f64 && self.qty("stardust") >= c.dust
    }
    fn pay_forge(&mut self, c: &Cost) {
        self.gold -= c.gold as f64;
        self.remove_item("stardust", c.dust);
    }
    pub fn relics_owned(&self) -> Vec<(&str, Option<&str>, u64)> {
        let rank = |id| {
            DATA.item(id)
                .and_then(|it| DATA.forge.rank(it.quality.as_deref()?))
                .unwrap_or_default()
        };
        let mut all: Vec<_> = self
            .equipment
            .iter()
            .map(|(slot, id)| (id.as_str(), Some(slot.as_str()), 1))
            .chain(
                self.inventory
                    .iter()
                    .map(|(id, &qty)| (id.as_str(), None, qty)),
            )
            .filter(|&(id, _, qty)| qty > 0 && DATA.item(id).is_some_and(|it| it.relic.is_some()))
            .collect();
        all.sort_by_key(|&(id, slot, _)| (slot.is_none(), std::cmp::Reverse(rank(id))));
        all
    }
    fn held_relic(&self, id: &str, slot: Option<&str>) -> Option<&'static Item> {
        DATA.item(id).filter(|it| it.relic.is_some()).filter(|_| {
            slot.map_or_else(
                || self.qty(id) > 0,
                |slot| self.equipment.get(slot).is_some_and(|held| held == id),
            )
        })
    }
    pub fn reforge_odds(&self, quality: &str, sealed: bool) -> Vec<(&'static Quality, f64)> {
        let rules = &DATA.forge;
        let Some(rank) = rules.rank(quality) else {
            return vec![];
        };
        let boost = 1. + rules.heat_bonus * f64::from(self.forge.heat);
        let mut weights: Vec<_> = rules
            .qualities
            .iter()
            .enumerate()
            .skip(if sealed { rank } else { 0 })
            .map(|(i, q)| (q, q.weight * if i > rank { boost } else { 1. }))
            .collect();
        let total: f64 = weights.iter().map(|(_, w)| *w).sum();
        for (_, w) in &mut weights {
            *w /= total;
        }
        weights
    }
    pub fn fuse_inputs(&self, quality: &str) -> Vec<String> {
        let mut candidates: Vec<_> = DATA
            .forge
            .bases
            .iter()
            .map(|b| format!("{}_{quality}", b.id))
            .filter(|id| !self.locked.contains(id) && self.qty(id) > 0)
            .collect();
        candidates.sort_by_key(|id| std::cmp::Reverse(self.qty(id)));
        candidates
            .into_iter()
            .flat_map(|id| {
                let n = self.qty(&id).min(DATA.forge.fuse_count as u64) as usize;
                std::iter::repeat_n(id, n)
            })
            .take(DATA.forge.fuse_count)
            .collect()
    }
    pub(crate) fn gain_relic(&mut self, minimum: &str, draw: &mut impl Draw) -> String {
        let rules = &DATA.forge;
        let quality = rules.roll(
            rules.rank(minimum).unwrap_or_default(),
            usize::MAX,
            1.,
            draw,
        );
        let base = &rules.bases[draw.integer([0, rules.bases.len() as u64 - 1]) as usize];
        let item = format!("{}_{}", base.id, quality.id);
        self.add_item(&item, 1);
        *self
            .forge
            .discoveries
            .entry(quality.id.clone())
            .or_default() += 1;
        item
    }
    fn swap_relic(&mut self, old: &str, new: &str, slot: Option<String>) {
        if let Some(slot) = slot {
            self.equipment.insert(slot, new.to_owned());
        } else {
            self.remove_item(old, 1);
            self.add_item(new, 1);
        }
    }
    pub(crate) fn forge_command(
        &mut self,
        order: ForgeCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        let rules = &DATA.forge;
        let msg = match order {
            ForgeCommand::Enchant {
                slot,
                level,
                protect,
            } => {
                let level_now = self.enchant_level(&slot);
                let rule = rules
                    .enchants
                    .get(level_now)
                    .filter(|rule| {
                        level == level_now && rules.slots.contains(&slot) && self.can_enchant(rule)
                    })
                    .ok_or("That enchantment changed or is unavailable.")?;
                let shield = protect && rule.risky && self.qty(&rules.protect_item) > 0;
                self.gold -= rule.gold as f64;
                for (id, qty) in &rule.items {
                    self.remove_item(id, *qty);
                }
                if shield {
                    self.remove_item(&rules.protect_item, 1);
                }
                if draw.unit() < self.enchant_chance(rule) {
                    self.forge.enchantments.insert(slot.clone(), level_now + 1);
                    format!("{slot} enchanted to +{}.", level_now + 1)
                } else if rule.risky && !shield {
                    self.forge.enchantments.insert(slot.clone(), level_now - 1);
                    format!("{slot} fell to +{}.", level_now - 1)
                } else {
                    format!("{slot} enchantment failed without a level loss.")
                }
            }
            ForgeCommand::Reforge { item, slot, sealed } => {
                let it = self
                    .held_relic(&item, slot.as_deref())
                    .ok_or("That relic is no longer there.")?;
                let before = it.quality.as_deref().expect("relic quality");
                let cost = rules
                    .reforge
                    .get(before)
                    .filter(|c| self.can_pay_forge(c) && (!sealed || self.qty(&rules.seal) > 0))
                    .ok_or("Reforging needs more materials or is unavailable at this quality.")?;
                let rank = rules.rank(before).expect("relic quality");
                let quality = rules.roll(
                    if sealed { rank } else { 0 },
                    rank,
                    1. + rules.heat_bonus * f64::from(self.forge.heat),
                    draw,
                );
                let id = format!(
                    "{}_{}",
                    it.relic.as_deref().expect("relic base"),
                    quality.id
                );
                self.pay_forge(cost);
                if sealed {
                    self.remove_item(&rules.seal, 1);
                }
                self.swap_relic(&item, &id, slot);
                self.forge.reforged += 1;
                if rules.rank(&quality.id).expect("relic quality") > rank {
                    self.forge.heat = 0;
                    self.forge.ascended += 1;
                    if quality.id == "mythic" {
                        self.forge.forged_mythic += 1;
                    }
                } else {
                    self.forge.heat = (self.forge.heat + 1).min(rules.heat_max);
                }
                format!("Reforged {} into {}.", it.name, DATA.label(&id))
            }
            ForgeCommand::Fuse { quality, base } => {
                let next = rules
                    .rank(&quality)
                    .and_then(|i| rules.qualities.get(i + 1))
                    .ok_or("That quality cannot be fused.")?;
                let inputs = self.fuse_inputs(&quality);
                let cost = rules
                    .fuse
                    .get(&quality)
                    .filter(|c| {
                        self.can_pay_forge(c)
                            && inputs.len() == rules.fuse_count
                            && rules.bases.iter().any(|b| b.id == base)
                    })
                    .ok_or("Fusion needs more eligible relics or materials.")?;
                self.pay_forge(cost);
                for id in inputs {
                    self.remove_item(&id, 1);
                }
                let id = format!("{base}_{}", next.id);
                self.add_item(&id, 1);
                self.forge.fused += 1;
                if next.id == "mythic" {
                    self.forge.forged_mythic += 1;
                }
                format!("Fused {}.", DATA.label(&id))
            }
            ForgeCommand::Reshape { item, base } => {
                let it = self
                    .held_relic(&item, None)
                    .ok_or("That relic is not in the bag.")?;
                let q = it.quality.as_deref().expect("relic quality");
                let cost = rules
                    .reshape
                    .get(q)
                    .filter(|c| {
                        self.can_pay_forge(c)
                            && it.relic.as_deref() != Some(&base)
                            && rules.bases.iter().any(|b| b.id == base)
                    })
                    .ok_or("Reshaping needs another relic type and enough materials.")?;
                let id = format!("{base}_{q}");
                self.pay_forge(cost);
                self.swap_relic(&item, &id, None);
                self.forge.reshaped += 1;
                format!("Reshaped {} into {}.", it.name, DATA.label(&id))
            }
        };
        self.forge.last = Some(msg);
        Ok(())
    }
}
