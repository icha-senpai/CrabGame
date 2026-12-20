use crate::{
    Player,
    catalog::{DATA, Mods, Monster},
    get,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub groups: Vec<Group>,
    pub hunt_bonus: f64,
    pub kill_tiers: [[u64; 3]; 2],
    pub pages: Vec<Page>,
    pub crafted: indexmap::IndexMap<String, Vec<String>>,
    pub masterworks: Vec<Milestone>,
}
#[derive(Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub monsters: Vec<String>,
    pub gold: u64,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Page {
    pub id: String,
    pub items: Vec<String>,
    pub gold: u64,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Milestone {
    pub n: usize,
    pub gold: u64,
    pub mods: Mods,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Compendium {
    pub drops: BTreeMap<String, BTreeSet<String>>,
    #[serde(default)]
    pub moves: BTreeMap<String, BTreeSet<String>>,
    pub grades: BTreeMap<String, u8>,
    pub groups_claimed: BTreeSet<String>,
    pub pages_claimed: BTreeSet<String>,
    pub milestones_claimed: BTreeSet<usize>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum CompendiumCommand {
    Group { id: String },
    Page { id: String },
    Masterwork { index: usize },
}

impl Player {
    pub fn knowledge_goals(&self, m: &Monster) -> [u64; 3] {
        DATA.compendium.kill_tiers[usize::from(m.boss)]
    }
    pub fn knowledge(&self, m: &Monster) -> usize {
        let kills = self.bestiary.get(&m.id).copied().unwrap_or(0);
        self.knowledge_goals(m)
            .into_iter()
            .take_while(|goal| kills >= *goal)
            .count()
    }
    fn surveyed_monsters(&self) -> impl Iterator<Item = &'static Monster> {
        DATA.compendium
            .groups
            .iter()
            .flat_map(|g| &g.monsters)
            .filter_map(|id| DATA.monster(id))
    }
    pub fn beasts_seen(&self) -> usize {
        self.surveyed_monsters()
            .filter(|m| self.knowledge(m) >= 1)
            .count()
    }
    pub fn beasts_hunted(&self) -> usize {
        self.surveyed_monsters()
            .filter(|m| self.knowledge(m) >= 3)
            .count()
    }
    pub fn group_studied(&self, group: &Group) -> usize {
        group
            .monsters
            .iter()
            .filter(|id| DATA.monster(id).is_some_and(|m| self.knowledge(m) >= 2))
            .count()
    }
    pub fn page_count(&self, page: &Page) -> usize {
        page.items
            .iter()
            .filter(|id| self.discoveries.contains(*id))
            .count()
    }
    pub fn masterworks(&self) -> usize {
        DATA.compendium
            .crafted
            .values()
            .flatten()
            .filter(|id| self.compendium.grades.get(*id).is_some_and(|&g| g >= 3))
            .count()
    }
    pub fn compendium_claimable(&self) -> usize {
        let rules = &DATA.compendium;
        rules
            .groups
            .iter()
            .filter(|g| {
                self.group_studied(g) >= g.monsters.len()
                    && !self.compendium.groups_claimed.contains(&g.id)
            })
            .count()
            + rules
                .pages
                .iter()
                .filter(|p| {
                    !p.items.is_empty()
                        && self.page_count(p) >= p.items.len()
                        && !self.compendium.pages_claimed.contains(&p.id)
                })
                .count()
            + rules
                .masterworks
                .iter()
                .enumerate()
                .filter(|(i, m)| {
                    !self.compendium.milestones_claimed.contains(i) && self.masterworks() >= m.n
                })
                .count()
    }
    pub(crate) fn record_drop(&mut self, monster: &str, item: &str) {
        if DATA
            .compendium
            .groups
            .iter()
            .any(|g| g.monsters.iter().any(|id| id == monster))
        {
            self.compendium
                .drops
                .entry(monster.into())
                .or_default()
                .insert(item.into());
        }
    }
    pub(crate) fn compendium_modifier(&self, key: &str) -> f64 {
        let rules = &DATA.compendium;
        rules
            .groups
            .iter()
            .filter(|g| self.compendium.groups_claimed.contains(&g.id))
            .map(|g| get(&g.mods, key))
            .sum::<f64>()
            + rules
                .pages
                .iter()
                .filter(|p| self.compendium.pages_claimed.contains(&p.id))
                .map(|p| get(&p.mods, key))
                .sum::<f64>()
            + self
                .compendium
                .milestones_claimed
                .iter()
                .filter_map(|&i| rules.masterworks.get(i))
                .map(|m| get(&m.mods, key))
                .sum::<f64>()
    }
    pub(crate) fn compendium_command(&mut self, op: CompendiumCommand) -> Result<(), String> {
        let rules = &DATA.compendium;
        let gold = match op {
            CompendiumCommand::Group { id } => {
                let group = rules
                    .groups
                    .iter()
                    .find(|g| g.id == id && self.group_studied(g) == g.monsters.len())
                    .ok_or("That group isn't fully studied.")?;
                if !self.compendium.groups_claimed.insert(id) {
                    return Err("Already claimed.".into());
                }
                group.gold
            }
            CompendiumCommand::Page { id } => {
                let page = rules
                    .pages
                    .iter()
                    .find(|p| {
                        p.id == id && !p.items.is_empty() && self.page_count(p) == p.items.len()
                    })
                    .ok_or("That page isn't complete.")?;
                if !self.compendium.pages_claimed.insert(id) {
                    return Err("Already claimed.".into());
                }
                page.gold
            }
            CompendiumCommand::Masterwork { index } => {
                let m = rules
                    .masterworks
                    .get(index)
                    .filter(|m| self.masterworks() >= m.n)
                    .ok_or("That masterwork milestone isn't complete.")?;
                if !self.compendium.milestones_claimed.insert(index) {
                    return Err("Already claimed.".into());
                }
                m.gold
            }
        };
        self.add_gold(gold as f64);
        self.notice = format!("Compendium reward: {gold} gold.");
        Ok(())
    }
}
