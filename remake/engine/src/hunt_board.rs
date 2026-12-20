use crate::{
    Draw, Fight, FightKind, Player,
    catalog::{Area, DATA, Mods, Monster, Stock},
    get,
    guilds::Guild,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlayerRules {
    pub kinds: Vec<TaskKind>,
    pub shop: Vec<PointShop>,
    pub perks: Vec<Perk>,
    pub superior: f64,
    pub sigils: [u64; 2],
    pub reroll: u64,
    pub block: u64,
    pub block_max: usize,
    pub streak_chest: u64,
    pub helms: Mods,
}
#[derive(Deserialize)]
pub struct TaskKind {
    pub id: String,
    pub icon: String,
    pub size: [u64; 2],
    pub pick: [f64; 2],
    pub pts: f64,
    pub gold: f64,
    pub xp: f64,
}
#[derive(Deserialize)]
pub struct PointShop {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub cost: u64,
    pub items: Option<Stock>,
    pub item: Option<String>,
}
#[derive(Deserialize)]
pub struct Perk {
    pub id: String,
    pub icon: String,
    pub cost: u64,
    pub name: Option<String>,
    pub desc: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerRules {
    pub icons: Vec<String>,
    pub titles: Vec<String>,
    pub monster: String,
    pub affixes: Vec<Affix>,
    pub affix_tokens: f64,
    pub guardians: Vec<String>,
    pub shop: Vec<PointShop>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Affix {
    pub id: String,
    pub icon: String,
    pub name: String,
    pub desc: String,
    pub r#trait: Option<String>,
    pub speed: Option<f64>,
    pub max_hit: Option<f64>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Slayer {
    pub points: u64,
    pub completed: u64,
    pub streak: u64,
    pub offers: Vec<Offer>,
    pub task: Option<Task>,
    pub blocked: BTreeSet<String>,
    pub perks: BTreeSet<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offer {
    pub kind: String,
    pub monster: String,
    pub total: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub offer: Offer,
    pub left: u64,
}
pub struct SlayerReward {
    pub points: u64,
    pub gold: f64,
    pub xp: f64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tower {
    pub tokens: u64,
    pub best: u64,
    pub cleared: BTreeSet<u64>,
}
pub struct TowerRival<'a> {
    pub name: String,
    pub role: String,
    pub guild: Option<&'a Guild>,
    pub best: u64,
}

pub struct GuardianReward {
    pub tokens: u64,
    pub chests: u64,
    pub shard: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum HuntCommand {
    TakeTask {
        kind: String,
        monster: String,
        total: u64,
    },
    Reroll,
    SlayerBuy {
        id: String,
    },
    Perk {
        id: String,
    },
    Block {
        id: String,
    },
    Unblock {
        id: String,
    },
    TowerBuy {
        id: String,
    },
}

pub fn monster_level(m: &Monster) -> u64 {
    (0.25 * (m.def + m.hp) + 0.65 * m.att).round().max(1.) as u64
}

impl Player {
    pub fn area_open(&self, area: &Area) -> bool {
        area.req_quest
            .as_deref()
            .is_none_or(|id| self.quest_done(id))
    }
    fn slayer_candidates(&self) -> Vec<&'static Monster> {
        let cl = u64::from(self.combat_level());
        let mut pool: Vec<_> = DATA
            .areas
            .iter()
            .filter(|a| self.area_open(a))
            .flat_map(|a| &a.monsters)
            .filter(|m| {
                monster_level(m) <= cl + 8
                    && m.slayer.is_none_or(|l| self.level("slayer") >= l)
                    && !self.slayer.blocked.contains(&m.id)
            })
            .collect();
        pool.sort_by_key(|m| monster_level(m));
        pool
    }
    pub(crate) fn slayer_task_xp(&self, id: &str) -> f64 {
        let Some(kind) = DATA.slayer.kinds.iter().find(|k| k.id == id) else {
            return 0.;
        };
        let pool = self.slayer_candidates();
        if pool.is_empty() {
            return 0.;
        }
        let span = task_range(kind, pool.len());
        let hp = pool[span.clone()].iter().map(|m| m.hp).sum::<f64>() / span.count() as f64;
        let size = (kind.size[0] + kind.size[1]) as f64 / 2. + f64::from(self.level("slayer") / 5);
        size * hp * kind.xp
    }
    pub(crate) fn ensure_slayer_offers(&mut self, draw: &mut impl Draw) {
        if self.slayer.task.is_some() || !self.slayer.offers.is_empty() {
            return;
        }
        let pool = self.slayer_candidates();
        if pool.is_empty() {
            return;
        }
        for kind in &DATA.slayer.kinds {
            let range = task_range(kind, pool.len());
            let monster = pool[draw.integer([*range.start() as u64, *range.end() as u64]) as usize]
                .id
                .clone();
            let base = (draw.integer(kind.size) + u64::from(self.level("slayer") / 5)) as f64;
            let total = (base
                * if self.slayer.perks.contains("extend") {
                    1.5
                } else {
                    1.
                })
            .round() as u64;
            self.slayer.offers.push(Offer {
                kind: kind.id.clone(),
                monster,
                total,
            });
        }
    }
    pub fn slayer_reward(&self, o: &Offer) -> Option<SlayerReward> {
        let m = DATA.monster(&o.monster)?;
        let kind = DATA.slayer.kinds.iter().find(|k| k.id == o.kind)?;
        let level = monster_level(m);
        let streak = if (self.slayer.streak + 1) % 10 == 0 {
            5.
        } else {
            1.
        };
        let extend = if self.slayer.perks.contains("extend") {
            1.5
        } else {
            1.
        };
        let bounty = if self.slayer.perks.contains("bounty") {
            1.5
        } else {
            1.
        };
        Some(SlayerReward {
            points: ((4 + level / 8) as f64 * kind.pts * extend * streak).round() as u64,
            gold: (o.total as f64 * level as f64 * kind.gold * bounty).round(),
            xp: (o.total as f64 * m.hp * kind.xp).round(),
        })
    }
    pub(crate) fn on_slayer_task(&self, id: &str) -> bool {
        self.slayer
            .task
            .as_ref()
            .is_some_and(|t| t.offer.monster == id)
    }
    pub(crate) fn task_helm(&self, id: &str) -> f64 {
        if self.on_slayer_task(id) {
            self.equipment
                .get("head")
                .map_or(0., |id| get(&DATA.slayer.helms, id))
        } else {
            0.
        }
    }
    pub(crate) fn pay_slayer_kill(
        &mut self,
        id: &str,
        hp: f64,
        superior: bool,
        draw: &mut impl Draw,
    ) {
        if superior {
            let n = draw.integer(DATA.slayer.sigils)
                + u64::from(
                    self.slayer
                        .task
                        .as_ref()
                        .is_some_and(|t| t.offer.kind == "hard"),
                );
            self.add_item("slayer_sigil", n);
            self.add_xp("slayer", (hp * 3.).round(), true);
            self.stats.superiors += 1;
        }
        if !self.on_slayer_task(id) {
            return;
        }
        self.add_xp(
            "slayer",
            (hp * if self.slayer.perks.contains("insight") {
                1.15
            } else {
                1.
            })
            .round(),
            true,
        );
        let t = self.slayer.task.as_mut().expect("matching task");
        t.left = t.left.saturating_sub(1);
        if t.left > 0 {
            return;
        }
        let t = self.slayer.task.take().expect("completed task");
        self.slayer.offers.clear();
        let Some(reward) = self.slayer_reward(&t.offer) else {
            return;
        };
        self.slayer.streak += 1;
        self.slayer.points += reward.points;
        self.slayer.completed += 1;
        self.add_gold(reward.gold * self.gold_multiplier());
        self.add_xp("slayer", reward.xp, true);
        if self.slayer.streak % DATA.slayer.streak_chest == 0 {
            self.add_item("gem_chest", 1);
            if self.slayer.streak % (DATA.slayer.streak_chest * 2) == 0 {
                self.add_item("starlight_shard", 1);
            }
        }
        self.roll_pet(|s| s.slayer, 1., draw);
        self.notice = format!("Slayer task complete · {} points", reward.points);
    }
    pub fn affix(&self, floor: u64) -> Option<&'static Affix> {
        let block = (floor.saturating_sub(1)) / 5;
        if block == 0 {
            return None;
        }
        let mut h = (self.calendar.week() as u32)
            .wrapping_add(1)
            .wrapping_mul(374_761_393)
            ^ (block as u32).wrapping_add(1).wrapping_mul(668_265_263);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        h ^= h >> 16;
        DATA.tower
            .affixes
            .get(h as usize % DATA.tower.affixes.len())
    }
    pub fn tower_floor(&self, floor: u64) -> Monster {
        let floor = floor.max(1);
        let f = floor as f64;
        let is_guard = floor % 10 == 0;
        let affix = self.affix(floor);
        let name = if is_guard {
            format!(
                "{} ★",
                DATA.tower.guardians[(floor as usize / 10 - 1) % DATA.tower.guardians.len()]
            )
        } else {
            let tier = ((floor as usize - 1) / 15).min(DATA.tower.titles.len() - 1);
            DATA.tower
                .monster
                .replace("{title}", &DATA.tower.titles[tier])
                .replace("{floor}", &floor.to_string())
        };
        let a = ((2. + f * 1.4) * if is_guard { 1.15 } else { 1. }).round();
        let hit = ((1. + f * 0.3) * if is_guard { 1.2 } else { 1. })
            .round()
            .max(1.);
        Monster {
            id: format!("tower_{floor}"),
            name,
            icon: DATA.tower.icons[((floor as usize - 1) / 5) % DATA.tower.icons.len()].clone(),
            hp: ((8. + f * 5. + f.powf(1.35)) * if is_guard { 1.5 } else { 1. }).round(),
            att: a,
            def: a,
            max_hit: (hit * affix.and_then(|a| a.max_hit).unwrap_or(1.))
                .round()
                .max(1.),
            speed: 2.4 * affix.and_then(|a| a.speed).unwrap_or(1.),
            gold: [floor.saturating_mul(2), floor.saturating_mul(4)],
            drops: vec![],
            weak: Some(["melee", "ranged", "magic"][(floor % 3) as usize].into()),
            respawn: None,
            req_quest: None,
            slayer: None,
            boss: false,
        }
    }
    pub fn tower_checkpoint(&self) -> u64 {
        self.tower.best / 10 * 10 + 1
    }
    pub fn tower_rivals(&self) -> Vec<TowerRival<'_>> {
        let day = self.calendar.at.div_euclid(86_400_000);
        let days = (day - self.guilds.founded).max(0) as f64;
        let mut rows = self
            .guilds
            .list
            .iter()
            .flat_map(|g| {
                self.founding_roster(g, 3)
                    .into_iter()
                    .map(move |m| TowerRival {
                        name: m.name,
                        role: m.role,
                        guild: Some(g),
                        best: (f64::from(m.level) * 0.9
                            + g.tier as f64 * 4.
                            + (days * 0.6).min(40.)
                            - 10.)
                            .round()
                            .max(1.) as u64,
                    })
            })
            .collect::<Vec<_>>();
        rows.push(TowerRival {
            name: self.profile.name.clone(),
            role: self.profile.role.clone(),
            guild: None,
            best: self.tower.best,
        });
        rows.sort_by_key(|row| std::cmp::Reverse((row.best, row.guild.is_none())));
        rows
    }
    pub fn guardian_reward(floor: u64) -> Option<GuardianReward> {
        (floor > 0 && floor % 10 == 0).then(|| GuardianReward {
            tokens: floor,
            chests: 1 + floor / 50,
            shard: floor % 50 == 0,
        })
    }
    pub(crate) fn pay_tower_floor(&mut self, f: &mut Fight) {
        if f.kind != FightKind::Tower {
            return;
        }
        let floor = f.floor;
        let reward = Self::guardian_reward(floor);
        let basic = (1 + floor / 10) as f64 * if reward.is_some() { 3. } else { 1. };
        let tokens = (basic
            * if self.affix(floor).is_some() {
                DATA.tower.affix_tokens
            } else {
                1.
            })
        .round() as u64;
        if self.fair_is("tower_rush") {
            self.tower.tokens += tokens * DATA.festivals.tower_mult;
            self.festivals.fair_points += 2;
        } else {
            self.tower.tokens += tokens;
        }
        if let Some(reward) = reward
            && self.tower.cleared.insert(floor)
        {
            self.tower.tokens += reward.tokens;
            self.add_item("gem_chest", reward.chests);
            if reward.shard {
                self.add_item("starlight_shard", 1);
            }
            if self.alerts.recording_moments() {
                self.record_moment(
                    crate::recap::MomentKind::Rare,
                    "stone-tower",
                    &format!("Defeated the guardian on floor {floor}."),
                    crate::recap::MomentFold::Repeat,
                );
            }
        }
        self.tower.best = self.tower.best.max(floor);
        self.record_tower_floor(floor);
        f.floor += 1;
        f.respawn = 1.;
    }
    pub(crate) fn hunt_command(
        &mut self,
        cmd: HuntCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match cmd {
            HuntCommand::TakeTask {
                kind,
                monster,
                total,
            } => {
                self.ensure_slayer_offers(draw);
                let offer = self
                    .slayer
                    .offers
                    .iter()
                    .find(|o| o.kind == kind && o.monster == monster && o.total == total)
                    .filter(|_| self.slayer.task.is_none())
                    .cloned()
                    .ok_or("That offer has changed.")?;
                self.slayer.task = Some(Task {
                    left: offer.total,
                    offer,
                });
                self.slayer.offers.clear();
            }
            HuntCommand::Reroll => {
                if self.slayer.task.is_some() || self.slayer.points < DATA.slayer.reroll {
                    return Err("You can't reroll yet.".into());
                }
                self.slayer.points -= DATA.slayer.reroll;
                self.slayer.offers.clear();
                self.ensure_slayer_offers(draw);
            }
            HuntCommand::SlayerBuy { id } => {
                let it = DATA
                    .slayer
                    .shop
                    .iter()
                    .find(|i| i.id == id && self.slayer.points >= i.cost)
                    .ok_or("Not enough Slayer points.")?;
                if id == "skip" {
                    if self.slayer.task.is_none() {
                        return Err("You don't have a task to skip.".into());
                    }
                    self.slayer.task = None;
                    self.slayer.offers.clear();
                }
                self.slayer.points -= it.cost;
                self.point_purchase(it);
            }
            HuntCommand::Perk { id } => {
                let perk = DATA
                    .slayer
                    .perks
                    .iter()
                    .find(|p| {
                        p.id == id
                            && self.slayer.points >= p.cost
                            && !self.slayer.perks.contains(&id)
                    })
                    .ok_or("That perk is unavailable or already owned.")?;
                self.slayer.points -= perk.cost;
                self.slayer.perks.insert(id);
            }
            HuntCommand::Block { id } => {
                if self.slayer.blocked.len() >= DATA.slayer.block_max
                    || self.slayer.blocked.contains(&id)
                    || self.slayer.points < DATA.slayer.block
                    || !DATA
                        .areas
                        .iter()
                        .any(|a| a.monsters.iter().any(|m| m.id == id))
                {
                    return Err("You can't block that monster.".into());
                }
                self.slayer.points -= DATA.slayer.block;
                if self.on_slayer_task(&id) {
                    self.slayer.task = None;
                }
                self.slayer.offers.retain(|o| o.monster != id);
                self.slayer.blocked.insert(id);
            }
            HuntCommand::Unblock { id } => {
                self.slayer.blocked.remove(&id);
            }
            HuntCommand::TowerBuy { id } => {
                let it = DATA
                    .tower
                    .shop
                    .iter()
                    .find(|i| i.id == id && self.tower.tokens >= i.cost)
                    .ok_or("Not enough Tower tokens.")?;
                self.tower.tokens -= it.cost;
                self.point_purchase(it);
            }
        }
        Ok(())
    }
    fn point_purchase(&mut self, it: &PointShop) {
        if let Some(id) = &it.item {
            self.add_item(id, 1);
        }
        if let Some(items) = &it.items {
            for (id, n) in items {
                self.add_item(id, *n);
            }
        }
    }
}

fn task_range(kind: &TaskKind, len: usize) -> std::ops::RangeInclusive<usize> {
    let top = (len - 1) as f64;
    let [a, b] = kind.pick;
    let from = (a * top).floor() as usize;
    from..=((b * top).ceil() as usize).max(from)
}
