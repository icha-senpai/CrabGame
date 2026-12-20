use crate::{
    Draw, Player,
    catalog::{DATA, Mods, Stock},
    get,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub minimum: u32,
    pub lives_kept: usize,
    pub trial_shards: f64,
    pub frail_hp: f64,
    pub legacy_xp: f64,
    pub trials: Vec<Trial>,
    pub branches: Vec<Branch>,
    pub upgrades: Vec<Upgrade>,
    pub tier_gate: Vec<u64>,
    pub oath_gate: u64,
    pub socket_gate: u64,
    pub crowns: BTreeMap<String, Crown>,
    pub crown_cost: u64,
    pub crown_step: u64,
    pub keystones: BTreeMap<String, Keystone>,
    pub oaths: BTreeMap<String, Vec<String>>,
    pub free_respec: f64,
    pub respec_keep: f64,
    pub one_craft: Craft,
    pub gem_rarities: Vec<Rarity>,
    pub gem_affixes: indexmap::IndexMap<String, [f64; 2]>,
    pub gem_uniques: indexmap::IndexMap<String, Mods>,
    pub gems_max: usize,
    pub pacts: Vec<Pact>,
    pub pact_shards: f64,
    pub milestones: Vec<Milestone>,
    pub memento_max: u64,
    pub record_bonus: f64,
    pub ascendancies: BTreeMap<String, Vec<Ascendancy>>,
    pub asc_points_per_trial: usize,
    pub asc_nodes: usize,
}
#[derive(Deserialize)]
pub struct Trial {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub color: String,
    pub reward: Mods,
}
#[derive(Deserialize)]
pub struct Branch {
    pub id: String,
    pub icon: String,
    pub color: String,
}
#[derive(Deserialize)]
pub struct Upgrade {
    pub id: String,
    pub branch: String,
    pub icon: String,
    pub tier: usize,
    pub max: u64,
    pub cost: u64,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Crown {
    pub id: String,
    pub icon: String,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Keystone {
    pub icon: String,
    pub mods: Mods,
    #[serde(default)]
    pub flags: BTreeMap<String, serde_json::Value>,
}
#[derive(Deserialize)]
pub struct Craft {
    pub own: f64,
    pub rest: f64,
}
#[derive(Deserialize)]
pub struct Rarity {
    pub id: String,
    pub power: f64,
    pub count: usize,
    pub salvage: u64,
    pub reroll: u64,
    pub upgrade: Option<u64>,
}
#[derive(Deserialize)]
pub struct Pact {
    pub id: String,
    pub icon: String,
    pub max: u64,
    pub weight: u64,
    pub per: Mods,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Milestone {
    pub lives: u64,
    pub mementos: usize,
    pub gems: bool,
    pub pacts: bool,
    pub ascendancy: bool,
    pub shards: f64,
    pub keep_gold: f64,
    pub gather_start: u32,
    pub title: Option<String>,
    pub tint: bool,
}
#[derive(Deserialize)]
pub struct Ascendancy {
    pub id: String,
    pub icon: String,
    pub color: String,
    pub nodes: Vec<(String, Mods)>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gem {
    pub id: u64,
    pub rarity: usize,
    pub mods: Mods,
    pub unique: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Life {
    pub n: u64,
    pub start: i64,
    pub end: i64,
    pub played: f64,
    pub race: String,
    pub trial: Option<String>,
    pub hero: u32,
    pub combat: u32,
    pub total: u32,
    pub kills: u64,
    pub bosses: u64,
    pub best: String,
    pub best_level: u32,
    pub shards: u64,
    pub gems: Vec<usize>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Aether {
    pub shards: u64,
    pub total: u64,
    pub count: u64,
    pub trial: Option<String>,
    pub trials: Stock,
    pub races: Stock,
    pub upgrades: Stock,
    pub crowns: Stock,
    pub oaths: BTreeMap<String, String>,
    pub gems: Vec<Gem>,
    pub sockets: BTreeMap<String, u64>,
    gem_seq: u64,
    pub pacts: Stock,
    pub next_pacts: Stock,
    pub mementos: BTreeMap<usize, String>,
    pub ascendancy: Option<String>,
    pub nodes: usize,
    pub craft_skill: Option<String>,
    pub lives: VecDeque<Life>,
    pub start_at: Option<i64>,
    pub start_play: f64,
    pub records: Mods,
    pub peak: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AetherCommand {
    Ascend {
        count: u64,
        race: String,
        trial: Option<String>,
    },
    GiveUp,
    Buy {
        id: String,
    },
    Crown {
        branch: String,
    },
    Oath {
        branch: String,
        id: String,
    },
    CraftSkill {
        skill: String,
    },
    Reset,
    Pact {
        id: String,
        rank: u64,
    },
    BreakPacts,
    Memento {
        slot: usize,
        item: Option<String>,
    },
    Socket {
        branch: String,
        gem: Option<u64>,
    },
    Salvage {
        gem: u64,
    },
    Reroll {
        gem: u64,
    },
    Improve {
        gem: u64,
    },
    Choose {
        id: String,
    },
    Node,
}
impl Player {
    pub fn trial(&self, id: &str) -> bool {
        self.aether.trial.as_deref() == Some(id)
    }
    pub fn boon_flag(&self, id: &str) -> bool {
        self.aether.oaths.values().any(|o| {
            DATA.aether.keystones[o]
                .flags
                .get(id)
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        })
    }
    pub fn shop_closed(&self) -> bool {
        self.trial("selfmade") || self.aether.pacts.get("closed_shop").copied().unwrap_or(0) > 0
    }
    pub(crate) fn pact_monsters(&self) -> f64 {
        1. + DATA
            .aether
            .pacts
            .iter()
            .map(|p| get(&p.per, "monster") * n(&self.aether.pacts, &p.id) as f64)
            .sum::<f64>()
    }
    pub fn asc_milestones(&self) -> impl Iterator<Item = &'static Milestone> + '_ {
        DATA.aether
            .milestones
            .iter()
            .filter(|m| self.aether.count >= m.lives)
    }
    pub fn memento_slots(&self) -> usize {
        self.asc_milestones().map(|m| m.mementos).sum()
    }
    pub fn upgrade_rank(&self, id: &str) -> u64 {
        n(&self.aether.upgrades, id)
    }
    pub fn branch_spent(&self, branch: &str) -> u64 {
        let ranks = n(&self.aether.crowns, branch);
        DATA.aether
            .upgrades
            .iter()
            .filter(|u| u.branch == branch)
            .map(|u| u.cost * triangle(self.upgrade_rank(&u.id)))
            .sum::<u64>()
            + DATA.aether.crown_cost * ranks
            + DATA.aether.crown_step * triangle(ranks.saturating_sub(1))
    }
    pub fn crown_cost(&self, branch: &str) -> u64 {
        DATA.aether.crown_cost + DATA.aether.crown_step * n(&self.aether.crowns, branch)
    }
    pub fn can_upgrade(&self, u: &Upgrade) -> bool {
        let rank = self.upgrade_rank(&u.id);
        rank < u.max
            && self.branch_spent(&u.branch) >= DATA.aether.tier_gate[u.tier]
            && self.aether.shards >= u.cost * (rank + 1)
    }
    pub fn aether_refund(&self) -> u64 {
        let spent = DATA
            .aether
            .branches
            .iter()
            .map(|b| self.branch_spent(&b.id))
            .sum::<u64>();
        if self.free_aether_change() {
            spent
        } else {
            (spent as f64 * DATA.aether.respec_keep).floor() as u64
        }
    }
    pub fn free_aether_change(&self) -> bool {
        (self.stats.seconds - self.aether.start_play) * 1000. < DATA.aether.free_respec
    }
    pub fn asc_choices(&self) -> &'static [Ascendancy] {
        DATA.aether
            .ascendancies
            .get(&self.profile.role)
            .map_or(&[], Vec::as_slice)
    }
    pub fn asc_picked(&self) -> Option<&'static Ascendancy> {
        let id = self.aether.ascendancy.as_ref()?;
        self.asc_choices().iter().find(|a| &a.id == id)
    }
    pub fn asc_node_cap(&self) -> usize {
        if self.asc_milestones().any(|m| m.ascendancy) {
            (self.aether.trials.len() * DATA.aether.asc_points_per_trial).min(DATA.aether.asc_nodes)
        } else {
            0
        }
    }
    pub(crate) fn aether_modifier(&self, key: &str) -> f64 {
        let rules = &DATA.aether;
        let a = &self.aether;
        if a.count == 0 && a.shards == 0 {
            return 0.;
        }
        let legacy = if key == "xp" {
            a.races.values().filter(|&&count| count > 0).count() as f64 * rules.legacy_xp
        } else {
            0.
        };
        let craft = if self.boon_flag("oneCraft") {
            a.craft_skill.as_deref().map_or(0., |s| {
                if key == "xp" {
                    rules.one_craft.rest
                } else if key.strip_prefix("xp.") == Some(s) {
                    rules.one_craft.own
                } else {
                    0.
                }
            })
        } else {
            0.
        };
        legacy
            + craft
            + rules
                .upgrades
                .iter()
                .map(|u| get(&u.mods, key) * self.upgrade_rank(&u.id) as f64)
                .sum::<f64>()
            + a.crowns
                .iter()
                .map(|(b, r)| get(&rules.crowns[b].mods, key) * *r as f64)
                .sum::<f64>()
            + a.oaths
                .values()
                .map(|id| get(&rules.keystones[id].mods, key))
                .sum::<f64>()
            + a.sockets
                .values()
                .filter_map(|id| a.gems.iter().find(|g| g.id == *id))
                .map(|g| {
                    get(&g.mods, key)
                        + g.unique
                            .as_ref()
                            .map_or(0., |id| get(&rules.gem_uniques[id], key))
                })
                .sum::<f64>()
            + rules
                .trials
                .iter()
                .filter(|t| a.trials.contains_key(&t.id))
                .map(|t| get(&t.reward, key))
                .sum::<f64>()
            + rules
                .pacts
                .iter()
                .map(|p| get(&p.per, key) * n(&a.pacts, &p.id) as f64)
                .sum::<f64>()
            + self.asc_picked().map_or(0., |p| {
                p.nodes
                    .iter()
                    .take(a.nodes.min(self.asc_node_cap()))
                    .map(|(_, m)| get(m, key))
                    .sum()
            })
    }
    pub fn can_ascend(&self) -> bool {
        self.total_level() >= DATA.aether.minimum
    }
    pub fn quest_points(&self) -> u64 {
        DATA.quests
            .iter()
            .filter(|q| self.quest_done(&q.id))
            .map(|q| q.reward.qp)
            .sum()
    }
    fn life_bosses(&self) -> u64 {
        DATA.bosses
            .iter()
            .filter(|b| self.kills_by.get(&b.id).copied().unwrap_or(0) > 0)
            .count() as u64
    }
    pub fn pact_weight(&self, next: bool) -> u64 {
        DATA.aether
            .pacts
            .iter()
            .map(|p| {
                p.weight
                    * n(
                        if next {
                            &self.aether.next_pacts
                        } else {
                            &self.aether.pacts
                        },
                        &p.id,
                    )
            })
            .sum()
    }
    pub fn base_shards(&self) -> u64 {
        if !self.can_ascend() {
            return 0;
        }
        ((f64::from(self.total_level()) / 100.).powf(1.6)
            + f64::from(self.hero_level()) / 4.
            + self.quest_points() as f64 / 4.
            + self.life_bosses() as f64 * 2.)
            .floor() as u64
    }
    fn life_records(&self) -> [(&'static str, f64); 4] {
        [
            ("fastest", self.stats.seconds - self.aether.start_play),
            ("bosses", self.life_bosses() as f64),
            ("shards", self.base_shards() as f64),
            ("weight", self.pact_weight(false) as f64),
        ]
    }
    pub fn shards_for_ascension(&self) -> u64 {
        let rules = &DATA.aether;
        let beaten = self
            .life_records()
            .into_iter()
            .filter(|&(key, v)| {
                self.aether
                    .records
                    .get(key)
                    .is_some_and(|&old| if key == "fastest" { v < old } else { v > old })
            })
            .count();
        let oath = self
            .aether
            .oaths
            .values()
            .find_map(|id| {
                rules.keystones[id]
                    .flags
                    .get("shardMult")
                    .and_then(|v| v.as_f64())
            })
            .unwrap_or(1.);
        (self.base_shards() as f64
            * if self.aether.trial.is_some() {
                rules.trial_shards
            } else {
                1.
            }
            * (1. + rules.pact_shards * self.pact_weight(false) as f64)
            * (1. + rules.record_bonus * beaten as f64)
            * (1. + self.asc_milestones().map(|m| m.shards).sum::<f64>())
            * oath)
            .floor() as u64
    }
    fn ascend(
        &mut self,
        count: u64,
        race: String,
        trial: Option<String>,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        let rules = &DATA.aether;
        if count != self.aether.count
            || !self.can_ascend()
            || !DATA.races.iter().any(|r| r.id == race)
            || trial
                .as_ref()
                .is_some_and(|id| !rules.trials.iter().any(|t| &t.id == id))
        {
            return Err("This rebirth is not available.".into());
        }
        let gained = self.shards_for_ascension();
        let best = DATA
            .skills
            .iter()
            .rev()
            .max_by(|a, b| get(&self.skill_xp, &a.id).total_cmp(&get(&self.skill_xp, &b.id)))
            .expect("skills");
        let life = Life {
            n: count + 1,
            start: self.aether.start_at.unwrap_or(self.created_at),
            end: self.calendar.at,
            played: self.stats.seconds - self.aether.start_play,
            race: self.profile.race.clone(),
            trial: self.aether.trial.clone(),
            hero: self.hero_level(),
            combat: self.combat_level(),
            total: self.total_level(),
            kills: self.kills_by.values().sum(),
            bosses: self.life_bosses(),
            best: best.id.clone(),
            best_level: self.level(&best.id),
            shards: gained,
            gems: vec![],
        };
        let weight = self.pact_weight(false);
        let marks = self.life_records();
        let gold = (self.gold * self.asc_milestones().map(|m| m.keep_gold).sum::<f64>()).floor();
        let equipped = |id: &str| self.equipment.values().any(|held| held == id);
        let mementos: Vec<_> = self
            .aether
            .mementos
            .iter()
            .filter(|(slot, _)| **slot < self.memento_slots())
            .map(|(_, id)| {
                (
                    id.clone(),
                    (self.qty(id) + u64::from(equipped(id))).min(rules.memento_max),
                )
            })
            .collect();
        let mythics: Vec<_> = DATA
            .items
            .iter()
            .filter(|(_, i)| i.myth.is_some())
            .filter_map(|(id, _)| {
                let qty =
                    self.qty(id) + self.equipment.values().filter(|v| *v == id).count() as u64;
                (qty > 0).then(|| (id.clone(), qty))
            })
            .collect();
        let mut profile = self.profile.clone();
        profile.race = race;
        let mut next = Player::new(profile)?;
        // Start a new life from the original kit; carry only lifetime state.
        next.created_at = self.created_at;
        next.calendar = self.calendar.clone();
        next.stats = self.stats.clone();
        next.auto_chain = self.auto_chain;
        next.presentation = self.presentation;
        self.carry_records_to(&mut next);
        next.story = self.story.clone();
        next.bestiary = self.bestiary.clone();
        next.discoveries = self.discoveries.clone();
        next.compendium = self.compendium.clone();
        next.mythics = self.mythics.clone();
        next.mythic_streak = self.mythic_streak.clone();
        next.pets = self.pets.clone();
        next.company = self.company.clone();
        next.estate.church = self.estate.church.clone();
        next.estate.trophies = self.estate.trophies.clone();
        for s in &DATA.skills {
            next.estate
                .prestige_best
                .insert(s.id.clone(), self.prestige_legacy(&s.id));
        }
        next.prep.bars = self.prep.bars.clone();
        next.prep.auto = self.prep.auto;
        next.festivals = self.festivals.clone();
        next.appearance = self.appearance.clone();
        next.festivals.fair_key.clear();
        next.omens = self.omens.clone();
        next.omens.event = None;
        next.omens.next_live_roll = Some(self.calendar.at + 60_000);
        next.forge = self.forge.clone();
        next.forge.enchantments.clear();
        next.weekly = self.weekly.clone();
        next.thief = self.thief.clone();
        next.routines = self.routines.clone();
        next.lodge = self.lodge.clone();
        next.crown.endings.clone_from(&self.crown.endings);
        next.echoes.clone_from(&self.echoes);
        next.guilds.clone_from(&self.guilds);
        next.tasks = self.tasks.clone();
        next.rebase_tasks(self);
        next.screens_open = self.screens_open.clone();
        next.last_route = self.last_route.clone();
        next.aether = self.aether.clone();
        let a = &mut next.aether;
        a.shards += gained;
        a.total += gained;
        a.count += 1;
        *a.races.entry(life.race.clone()).or_default() += 1;
        if let Some(id) = &life.trial {
            *a.trials.entry(id.clone()).or_default() += 1;
        }
        a.trial = trial;
        a.start_at = Some(self.calendar.at);
        a.start_play = self.stats.seconds;
        a.peak = 0.;
        for (id, v) in marks {
            if id == "fastest" || v > 0. {
                let val = a.records.entry(id.into()).or_insert(v);
                *val = if id == "fastest" {
                    val.min(v)
                } else {
                    val.max(v)
                };
            }
        }
        a.lives.push_front(life);
        a.lives.truncate(rules.lives_kept);
        for (id, n) in mementos {
            next.add_item(&id, n);
        }
        for (id, n) in mythics {
            next.add_item(&id, n);
            next.locked.insert(id);
        }
        if next.asc_milestones().any(|m| m.gems) {
            next.asc_gems(gained, weight, draw);
        }
        next.aether.pacts = if next.asc_milestones().any(|m| m.pacts) {
            next.aether.next_pacts.clone()
        } else {
            Stock::new()
        };
        let gather = next.asc_milestones().map(|m| m.gather_start).sum::<u32>();
        let start = next.aether_modifier("startSkills").floor() as u32;
        for s in &DATA.skills {
            if s.cat == "combat" {
                continue;
            }
            let level = if s.cat == "gathering" {
                start.max(gather)
            } else {
                start
            };
            if level > 1 {
                let val = next.skill_xp.entry(s.id.clone()).or_default();
                *val = val.max(DATA.xp[level.min(99) as usize]);
            }
        }
        if next.trial("arcane") {
            next.style = "magic".into();
        } else if next.trial("steel") {
            next.style = "attack".into();
        }
        next.gold += gold + next.aether_modifier("startGold").floor();
        next.hp = next.max_hp();
        next.rebase_guild_tasks(self);
        next.notice = format!("Reborn. Gained {gained} Aether shards.");
        *self = next;
        Ok(())
    }
    fn asc_gems(&mut self, gained: u64, weight: u64, draw: &mut impl Draw) {
        let w = weight as f64;
        let legend = 0.02 + 0.004 * w;
        let epic = legend + 0.1 + 0.01 * w;
        let rare = epic + 0.3 + 0.01 * w;
        let count = (1 + gained / 80 + u64::from(weight >= 10)).min(5);
        for _ in 0..count {
            let roll = draw.unit();
            let rarity = if roll < legend {
                3
            } else if roll < epic {
                2
            } else if roll < rare {
                1
            } else {
                0
            };
            self.aether.gem_seq += 1;
            let id = self.aether.gem_seq;
            self.aether.gems.push(roll_gem(id, rarity, draw));
            if let Some(life) = self.aether.lives.front_mut() {
                life.gems.push(rarity);
            }
        }
        while self.aether.gems.len() > DATA.aether.gems_max {
            let unsocketed = |g: &Gem| !self.aether.sockets.values().any(|&id| id == g.id);
            let idx = self
                .aether
                .gems
                .iter()
                .position(|g| g.rarity == 0 && unsocketed(g))
                .or_else(|| self.aether.gems.iter().position(unsocketed));
            let Some(idx) = idx else { break };
            self.aether.shards +=
                DATA.aether.gem_rarities[self.aether.gems.remove(idx).rarity].salvage;
        }
    }
    pub(crate) fn aether_command(
        &mut self,
        c: AetherCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        let r = &DATA.aether;
        const DENIED: &str = "That Aether tree action isn't available.";
        match c {
            AetherCommand::Ascend { count, race, trial } => {
                return self.ascend(count, race, trial, draw);
            }
            AetherCommand::GiveUp => {
                self.aether.trial = None;
            }
            AetherCommand::Buy { id } => {
                let u = r
                    .upgrades
                    .iter()
                    .find(|u| u.id == id && self.can_upgrade(u))
                    .ok_or(DENIED)?;
                let rank = self.upgrade_rank(&id) + 1;
                self.aether.shards -= rank * u.cost;
                self.aether.upgrades.insert(id, rank);
            }
            AetherCommand::Crown { branch } => {
                let cost = self.crown_cost(&branch);
                if !r.crowns.contains_key(&branch)
                    || self.branch_spent(&branch) < r.oath_gate
                    || self.aether.shards < cost
                {
                    return Err(DENIED.into());
                }
                self.aether.shards -= cost;
                *self.aether.crowns.entry(branch).or_default() += 1;
            }
            AetherCommand::Oath { branch, id } => {
                if !r.oaths.get(&branch).is_some_and(|o| o.contains(&id))
                    || self.branch_spent(&branch) < r.oath_gate
                    || self
                        .aether
                        .oaths
                        .get(&branch)
                        .is_some_and(|o| o != &id && !self.free_aether_change())
                {
                    return Err(DENIED.into());
                }
                self.aether.oaths.insert(branch, id);
            }
            AetherCommand::CraftSkill { skill } => {
                if DATA.skill(&skill).is_none()
                    || self
                        .aether
                        .craft_skill
                        .as_ref()
                        .is_some_and(|s| s != &skill && !self.free_aether_change())
                {
                    return Err(DENIED.into());
                }
                self.aether.craft_skill = Some(skill);
            }
            AetherCommand::Reset => {
                self.aether.shards += self.aether_refund();
                self.aether.upgrades.clear();
                self.aether.crowns.clear();
                self.aether.oaths.clear();
                self.aether.sockets.clear();
            }
            AetherCommand::Pact { id, rank } => {
                if !self.asc_milestones().any(|m| m.pacts)
                    || !r.pacts.iter().any(|p| p.id == id && rank <= p.max)
                {
                    return Err(DENIED.into());
                }
                if rank == 0 {
                    self.aether.next_pacts.shift_remove(&id);
                } else {
                    self.aether.next_pacts.insert(id, rank);
                }
            }
            AetherCommand::BreakPacts => self.aether.pacts.clear(),
            AetherCommand::Memento { slot, item } => {
                if slot >= self.memento_slots()
                    || item.as_ref().is_some_and(|id| {
                        DATA.item(id).is_none_or(|it| it.myth.is_some())
                            || self
                                .aether
                                .mementos
                                .iter()
                                .any(|(&i, v)| i != slot && v == id)
                    })
                {
                    return Err(DENIED.into());
                }
                if let Some(id) = item {
                    self.aether.mementos.insert(slot, id);
                } else {
                    self.aether.mementos.remove(&slot);
                }
            }
            AetherCommand::Socket { branch, gem } => {
                if !r.crowns.contains_key(&branch)
                    || self.branch_spent(&branch) < r.socket_gate
                    || gem.is_some_and(|id| !self.aether.gems.iter().any(|g| g.id == id))
                {
                    return Err(DENIED.into());
                }
                if let Some(id) = gem {
                    self.aether.sockets.retain(|_, v| *v != id);
                    self.aether.sockets.insert(branch, id);
                } else {
                    self.aether.sockets.remove(&branch);
                }
            }
            AetherCommand::Salvage { gem } => {
                let i = self
                    .aether
                    .gems
                    .iter()
                    .position(|g| g.id == gem)
                    .ok_or(DENIED)?;
                self.aether.sockets.retain(|_, id| *id != gem);
                self.aether.shards += r.gem_rarities[self.aether.gems.remove(i).rarity].salvage;
            }
            AetherCommand::Reroll { gem } => {
                let g = self
                    .aether
                    .gems
                    .iter_mut()
                    .find(|g| g.id == gem)
                    .ok_or(DENIED)?;
                let cost = r.gem_rarities[g.rarity].reroll;
                if self.aether.shards < cost {
                    return Err(DENIED.into());
                }
                self.aether.shards -= cost;
                *g = roll_gem(g.id, g.rarity, draw);
            }
            AetherCommand::Improve { gem } => {
                let g = self
                    .aether
                    .gems
                    .iter_mut()
                    .find(|g| g.id == gem)
                    .ok_or(DENIED)?;
                let old = &r.gem_rarities[g.rarity];
                let cost = old
                    .upgrade
                    .filter(|&cost| self.aether.shards >= cost)
                    .ok_or(DENIED)?;
                self.aether.shards -= cost;
                g.rarity += 1;
                let new = &r.gem_rarities[g.rarity];
                for v in g.mods.values_mut() {
                    *v = round(*v * new.power / old.power);
                }
                if g.mods.len() < new.count {
                    roll_affix(g, new, draw);
                }
                if new.id == "legendary" {
                    g.unique = Some(gem_unique(draw));
                }
            }
            AetherCommand::Choose { id } => {
                if !self.asc_milestones().any(|m| m.ascendancy)
                    || !self.asc_choices().iter().any(|c| c.id == id)
                    || self
                        .aether
                        .ascendancy
                        .as_ref()
                        .is_some_and(|old| old != &id && !self.free_aether_change())
                {
                    return Err(DENIED.into());
                }
                self.aether.ascendancy = Some(id);
                self.aether.nodes = 0;
            }
            AetherCommand::Node => {
                if self.asc_picked().is_none() || self.aether.nodes >= self.asc_node_cap() {
                    return Err(DENIED.into());
                }
                self.aether.nodes += 1;
            }
        }
        self.hp = self.hp.min(self.max_hp());
        Ok(())
    }
}
fn n(m: &Stock, k: &str) -> u64 {
    m.get(k).copied().unwrap_or(0)
}
fn triangle(n: u64) -> u64 {
    n.saturating_mul(n + 1) / 2
}
fn round(n: f64) -> f64 {
    (n * 1000.).round() / 1000.
}
fn gem_unique(draw: &mut impl Draw) -> String {
    let pool = &DATA.aether.gem_uniques;
    pool.get_index(draw.integer([0, pool.len() as u64 - 1]) as usize)
        .unwrap()
        .0
        .clone()
}
fn roll_affix(g: &mut Gem, q: &Rarity, draw: &mut impl Draw) {
    let keys: Vec<_> = DATA
        .aether
        .gem_affixes
        .iter()
        .filter(|(key, _)| !g.mods.contains_key(*key))
        .collect();
    let (key, [lo, hi]) = keys[draw.integer([0, keys.len() as u64 - 1]) as usize];
    g.mods
        .insert(key.clone(), round((lo + draw.unit() * (hi - lo)) * q.power));
}
fn roll_gem(id: u64, rarity: usize, draw: &mut impl Draw) -> Gem {
    let q = &DATA.aether.gem_rarities[rarity];
    let mut g = Gem {
        id,
        rarity,
        mods: Mods::new(),
        unique: None,
    };
    for _ in 0..q.count {
        roll_affix(&mut g, q, draw);
    }
    if q.id == "legendary" {
        g.unique = Some(gem_unique(draw));
    }
    g
}
