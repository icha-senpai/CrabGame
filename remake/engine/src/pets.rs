use crate::{
    Draw, Player,
    catalog::{DATA, Mods},
    get,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PetRules {
    pub species: Vec<Species>,
    pub xp: Vec<f64>,
    pub full_max: f64,
    pub start_full: f64,
    pub hunger: f64,
    pub skill_share: f64,
    pub hatch: i64,
    pub pat_cooldown: i64,
    pub pat_bond: f64,
    pub bond_max: f64,
    pub bond_time: f64,
    pub basket_max: usize,
    pub nick_max: usize,
    pub tiers: Vec<Tier>,
    pub curious: f64,
    pub gives_at: f64,
    pub loyal: f64,
    pub devoted: f64,
    pub gift_pools: BTreeMap<String, Vec<String>>,
}
#[derive(Deserialize)]
pub struct Tier {
    pub at: f64,
    pub name: String,
}
#[derive(Deserialize)]
pub struct Species {
    pub id: String,
    pub icon: String,
    pub tint: String,
    pub name: String,
    pub desc: String,
    pub source: Source,
    pub chance: f64,
    pub mods: Mods,
    pub diet: String,
}
#[derive(Deserialize)]
#[serde(default)]
pub struct Source {
    pub skill: Option<String>,
    pub monster: Option<String>,
    pub slayer: bool,
    pub dice: bool,
    pub omen: Option<String>,
    pub festival: Option<String>,
}
impl Default for Source {
    fn default() -> Self {
        Self {
            skill: None,
            monster: None,
            slayer: false,
            dice: false,
            omen: None,
            festival: None,
        }
    }
}
impl PetRules {
    pub fn pet(&self, id: &str) -> Option<&Species> {
        self.species.iter().find(|p| p.id == id)
    }
    pub fn tier(&self, bond: f64) -> &Tier {
        self.tiers
            .iter()
            .rev()
            .find(|t| bond >= t.at)
            .unwrap_or(&self.tiers[0])
    }
    pub fn max_level(&self) -> usize {
        self.xp.len()
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pets {
    pub active: Option<String>,
    pub care: BTreeMap<String, Care>,
    pub eggs: Vec<Egg>,
    pub basket: Vec<Gift>,
    pub gift_at: f64,
    timer: f64,
}
impl Default for Pets {
    fn default() -> Self {
        Self {
            active: None,
            care: BTreeMap::new(),
            eggs: vec![],
            basket: vec![],
            gift_at: 0.,
            timer: 5.,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Care {
    pub found_at: i64,
    pub level: usize,
    pub xp: f64,
    pub bond: f64,
    pub full: f64,
    pub at: i64,
    pub pat_at: i64,
    pub nickname: String,
    pub time: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Egg {
    pub pet: String,
    pub at: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gift {
    pub pet: String,
    pub item: String,
    pub qty: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PetCommand {
    Hatch { pet: String, at: i64 },
    Switch { id: Option<String> },
    Feed { pet: String, item: String },
    Pat { pet: String },
    Rename { pet: String, name: String },
    Collect,
}
#[derive(Debug, Clone, Copy)]
pub struct FoodValue {
    pub favorite: bool,
    pub full: f64,
    pub bond: f64,
    pub xp: f64,
}

impl Pets {
    pub fn fullness(&self, id: &str, now: i64) -> f64 {
        self.care.get(id).map_or(0., |c| {
            if self.active.as_deref() != Some(id) {
                c.full
            } else {
                (c.full - (now - c.at) as f64 / DATA.pets.hunger * DATA.pets.full_max).max(0.)
            }
        })
    }
    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.care
            .get(id)
            .map(|c| c.nickname.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| DATA.pets.pet(id).map(|p| p.name.as_str()))
            .unwrap_or(id)
    }
    pub fn bonus(&self, id: &str, now: i64) -> f64 {
        self.care.get(id).map_or(0., |c| {
            (1. + 0.05 * (c.level.saturating_sub(1)) as f64)
                * if self.active.as_deref() == Some(id) {
                    if self.fullness(id, now) <= 0. {
                        1.
                    } else if c.bond >= DATA.pets.devoted {
                        2.5
                    } else {
                        2.
                    }
                } else if c.bond >= DATA.pets.bond_max {
                    1.5
                } else {
                    1.
                }
        })
    }
    pub(crate) fn modifier(&self, key: &str, now: i64) -> f64 {
        self.care
            .keys()
            .filter_map(|id| DATA.pets.pet(id))
            .map(|p| get(&p.mods, key) * self.bonus(&p.id, now))
            .sum()
    }
    fn settle_full(&mut self, id: &str, now: i64) {
        let full = self.fullness(id, now);
        if let Some(c) = self.care.get_mut(id) {
            c.full = full;
            c.at = now;
        }
    }
    fn select(&mut self, id: Option<String>, now: i64) -> Result<(), String> {
        if id.as_ref().is_some_and(|id| !self.care.contains_key(id)) {
            return Err("You haven't hatched that pet.".into());
        }
        if let Some(old) = self.active.clone() {
            self.settle_full(&old, now);
        }
        // Freeze the chosen resting fullness before making its clock active.
        if let Some(id) = &id {
            self.settle_full(id, now);
            self.gift_at = now as f64 + gift_delay(self.care[id].bond);
        }
        self.active = id;
        Ok(())
    }
    pub(crate) fn admit(&mut self, id: String, now: i64) {
        if self.care.contains_key(&id) {
            return;
        }
        self.care.insert(
            id.clone(),
            Care {
                found_at: now,
                level: 1,
                xp: 0.,
                bond: 0.,
                full: DATA.pets.start_full,
                at: now,
                pat_at: 0,
                nickname: String::new(),
                time: 0.,
            },
        );
        if self.active.is_none() {
            let _ = self.select(Some(id), now);
        }
    }
    pub fn food(pet: &Species, id: &str) -> Option<FoodValue> {
        let cat = DATA.item_categories.get(id)?;
        let favorite = &pet.diet == cat;
        if !favorite && cat != "food" {
            return None;
        }
        let worth = (DATA.item(id)?.value.max(1) as f64).sqrt();
        Some(if favorite {
            FoodValue {
                favorite,
                full: 30.,
                bond: 3.,
                xp: (30. + worth * 4.).round(),
            }
        } else {
            FoodValue {
                favorite,
                full: 20.,
                bond: 1.,
                xp: (15. + worth * 3.).round(),
            }
        })
    }
    fn add_xp(c: &mut Care, n: f64) {
        let rules = &DATA.pets;
        if c.level >= rules.max_level() {
            return;
        }
        c.xp += n * if c.bond >= rules.curious { 1.1 } else { 1. };
        while c.level < rules.max_level() && c.xp >= rules.xp[c.level - 1] {
            c.xp -= rules.xp[c.level - 1];
            c.level += 1;
        }
        if c.level >= rules.max_level() {
            c.xp = 0.;
        }
    }
    pub(crate) fn hero_xp(&mut self, gained: f64, now: i64) {
        if let Some(id) = &self.active
            && self.fullness(id, now) > 0.
            && let Some(c) = self.care.get_mut(id)
        {
            Self::add_xp(c, gained * DATA.pets.skill_share);
        }
    }
    pub(crate) fn advance(&mut self, dt: f64, now: i64, draw: &mut impl Draw) {
        let Some(id) = self.active.as_deref() else {
            return;
        };
        let Some(p) = DATA.pets.pet(id) else {
            return;
        };
        let fed = self.fullness(id, now) > 0.;
        let Some(c) = self.care.get_mut(id) else {
            return;
        };
        let rules = &DATA.pets;
        if fed {
            c.time += dt;
            if c.time >= rules.bond_time {
                c.time -= rules.bond_time;
                c.bond = (c.bond + 1.).min(rules.bond_max);
            }
        }
        self.timer += dt;
        if self.timer < 5. {
            return;
        }
        self.timer = 0.;
        let now = now as f64;
        let every = gift_delay(c.bond);
        if c.bond < rules.gives_at || self.basket.len() >= rules.basket_max {
            if self.gift_at < now {
                self.gift_at = now + every;
            }
            return;
        }
        let starve = c.at as f64 + c.full / rules.full_max * rules.hunger;
        let Some(pool) = rules
            .gift_pools
            .get(&p.diet)
            .filter(|pool| !pool.is_empty())
        else {
            return;
        };
        let open = (pool.len() as f64 * (0.3 + 0.7 * c.level as f64 / rules.max_level() as f64))
            .ceil()
            .max(1.) as usize;
        while self.gift_at <= now.min(starve) && self.basket.len() < rules.basket_max {
            let gift = &pool[(draw.unit() * open as f64) as usize];
            let size = (2 + c.level) as f64
                * if c.bond >= rules.loyal { 1.5 } else { 1. }
                * (0.5 + draw.unit() * 0.5);
            let qty = (size / (DATA.items[gift].value as f64 / 5.).max(1.).sqrt())
                .round()
                .max(1.) as u64;
            self.basket.push(Gift {
                pet: id.into(),
                item: gift.clone(),
                qty,
            });
            self.gift_at += every;
        }
        if self.gift_at < now && (self.basket.len() >= rules.basket_max || starve <= now) {
            self.gift_at = now + every;
        }
    }
}
fn gift_delay(bond: f64) -> f64 {
    (45. - bond * 0.3) * 60_000.
}

impl Player {
    pub(crate) fn roll_pet(
        &mut self,
        fits: impl Fn(&Source) -> bool,
        scale: f64,
        draw: &mut impl Draw,
    ) {
        for p in DATA.pets.species.iter().filter(|p| fits(&p.source)) {
            if self.pets.care.contains_key(&p.id) || self.pets.eggs.iter().any(|e| e.pet == p.id) {
                continue;
            }
            if draw.unit()
                < p.chance * scale * (1. + self.modifier("loot") * 0.5 + self.modifier("petChance"))
            {
                self.pets.eggs.push(Egg {
                    pet: p.id.clone(),
                    at: self.calendar.at,
                });
                self.announce_moment(
                    crate::recap::MomentKind::Rare,
                    "cosmic-egg",
                    "You found a mysterious egg.",
                );
            }
        }
    }
    pub(crate) fn pet_command(&mut self, cmd: PetCommand) -> Result<(), String> {
        let now = self.calendar.at;
        let rules = &DATA.pets;
        match cmd {
            PetCommand::Hatch { pet, at } => {
                let slot = self
                    .pets
                    .eggs
                    .iter()
                    .position(|e| e.pet == pet && e.at == at && now - e.at >= rules.hatch)
                    .ok_or("That egg isn't ready or has already hatched.")?;
                self.pets.eggs.remove(slot);
                if let Some(species) = rules.pet(&pet) {
                    self.alert(
                        crate::alerts::AlertKind::Important,
                        &species.icon,
                        format!("{} hatched.", species.name),
                    );
                }
                self.pets.admit(pet, now);
            }
            PetCommand::Switch { id } => self.pets.select(id, now)?,
            PetCommand::Feed { pet, item } => {
                let value = rules
                    .pet(&pet)
                    .and_then(|p| Pets::food(p, &item))
                    .filter(|_| {
                        self.pets.care.contains_key(&pet)
                            && self.pets.fullness(&pet, now) < rules.full_max - 1.
                            && self.qty(&item) > 0
                    })
                    .ok_or("This pet can't eat that now.")?;
                self.remove_item(&item, 1);
                self.pets.settle_full(&pet, now);
                let c = self.pets.care.get_mut(&pet).expect("owned pet");
                let hungry = c.full <= 0.;
                c.full = (c.full + value.full).min(rules.full_max);
                c.bond = (c.bond + value.bond).min(rules.bond_max);
                Pets::add_xp(c, value.xp);
                if self.pets.active.as_ref() == Some(&pet)
                    && (hungry || self.pets.gift_at < now as f64)
                {
                    self.pets.gift_at = now as f64 + gift_delay(c.bond);
                }
            }
            PetCommand::Pat { pet } => {
                let c = self
                    .pets
                    .care
                    .get_mut(&pet)
                    .filter(|c| now - c.pat_at >= rules.pat_cooldown)
                    .ok_or("Try petting it later.")?;
                c.pat_at = now;
                c.bond = (c.bond + rules.pat_bond).min(rules.bond_max);
            }
            PetCommand::Rename { pet, name } => {
                let c = self
                    .pets
                    .care
                    .get_mut(&pet)
                    .ok_or("You haven't hatched that pet.")?;
                c.nickname = name
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .scan(0, |length, ch| {
                        *length += ch.len_utf16();
                        (*length <= rules.nick_max).then_some(ch)
                    })
                    .filter(|c| !c.is_control())
                    .collect();
            }
            PetCommand::Collect => {
                if self.pets.basket.is_empty() {
                    return Err("The basket is empty.".into());
                }
                for gift in std::mem::take(&mut self.pets.basket) {
                    self.add_item(&gift.item, gift.qty);
                }
                if let Some(id) = &self.pets.active
                    && self.pets.gift_at < now as f64
                {
                    self.pets.gift_at = now as f64 + gift_delay(self.pets.care[id].bond);
                }
            }
        }
        Ok(())
    }
}
