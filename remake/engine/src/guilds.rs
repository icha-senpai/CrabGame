use crate::{
    Activity, Draw, Player,
    calendar::{WorldDraw, browser_random_order},
    catalog::{DATA, Mods, Stock},
    enigmas::{Answer, Clue, Enigma, index, shuffled},
    get,
    hunt_board::monster_level,
    tavern::roll_name,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DAY: i64 = 86_400_000;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub roles: Vec<String>,
    pub role_icons: BTreeMap<String, String>,
    pub tiers: Vec<usize>,
    pub groups: BTreeMap<String, Vec<String>>,
    pub emblems: Vec<Emblem>,
    pub emblems_by_role: BTreeMap<String, Vec<String>>,
    pub group_names: BTreeMap<String, String>,
    pub mottos: Vec<String>,
    pub colors: Vec<String>,
    pub legacy_puzzles: Vec<String>,
    pub ranks: Vec<Rank>,
    pub fees: Vec<u64>,
    pub role_skills: BTreeMap<String, Vec<String>>,
    pub hero_req: Vec<u32>,
    pub skill_req: Vec<u32>,
    pub total_req: Vec<u32>,
    pub perks: BTreeMap<String, Vec<Mods>>,
    pub asks: BTreeMap<String, Vec<String>>,
    pub trial_size: Vec<f64>,
    pub puzzle_wait: i64,
    pub contract_slots: usize,
    pub contract_period: i64,
    pub contract_sizes: Vec<f64>,
    pub swap_cost: u64,
    pub leave_cooldown: i64,
    pub shop: Vec<Shop>,
    pub outputs: BTreeMap<String, Vec<Output>>,
    pub affairs: Vec<AffairRule>,
    pub affairs_by: BTreeMap<String, Vec<String>>,
    pub affair_items: Vec<String>,
    pub affair_period: i64,
    pub affair_first: i64,
    pub affair_wait: Vec<i64>,
    pub affair_tries: Vec<u64>,
    pub lead_size: Vec<f64>,
    pub hint_cost: u64,
    pub hint_cut: f64,
    pub level_pay: Vec<f64>,
    pub balance: Vec<Balance>,
    pub rune_recall: Vec<Recall>,
    pub ring_symbols: Vec<String>,
    pub cipher_messages: Vec<String>,
    pub cipher_words: Vec<[String; 2]>,
}
#[derive(Deserialize)]
pub struct Rank {
    pub id: String,
    pub name: String,
    pub rep: u64,
}
#[derive(Deserialize)]
pub struct Emblem {
    pub id: String,
    pub icon: String,
    pub name: String,
}
#[derive(Deserialize)]
pub struct Output {
    pub item: String,
    pub lvl: u32,
    pub time: f64,
    pub per: f64,
}
#[derive(Deserialize)]
pub struct Shop {
    pub id: String,
    pub items: Stock,
    pub cost: u64,
    pub tier: usize,
    pub rank: usize,
}
#[derive(Deserialize)]
pub struct AffairRule {
    pub id: String,
    pub enigma: String,
    pub icon: String,
    pub name: String,
    pub story: String,
}
#[derive(Deserialize)]
pub struct Balance {
    pub coins: usize,
    pub weighs: usize,
    pub either: bool,
}
#[derive(Deserialize)]
pub struct Recall {
    pub runes: usize,
    pub length: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Guilds {
    pub list: Vec<Guild>,
    pub founded: i64,
    pub member: Option<String>,
    pub joined: i64,
    pub rep: Stock,
    pub marks: u64,
    pub trial: Option<Trial>,
    pub contracts: Vec<Contract>,
    pub period: Option<i64>,
    pub left_at: Option<i64>,
    pub best: BTreeMap<String, usize>,
    pub affair: Option<Affair>,
    pub affair_at: Option<i64>,
    pub talked: Stock,
    pub contracts_done: u64,
    pub affairs_done: u64,
    pub affairs_alone: u64,
    #[serde(default)]
    pub leadership: crate::guild_leadership::Leadership,
    sequence: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Guild {
    pub id: String,
    pub tier: usize,
    pub focus: String,
    pub roles: Vec<String>,
    pub group: String,
    pub emblem: String,
    pub color: String,
    pub motto: String,
    pub leader: String,
    pub leader_role: String,
    pub renown: u64,
    pub growth: u64,
    pub members: usize,
    pub seed: i64,
}
pub struct Member {
    pub name: String,
    pub role: String,
    pub rank: usize,
    pub level: u32,
    pub contrib: u64,
    pub leader: bool,
    pub hero: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trial {
    pub guild: String,
    pub task: Task,
    pub puzzle: Puzzle,
    pub solved: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contract {
    pub id: u64,
    pub task: Task,
    pub size: f64,
    pub reward: Reward,
    pub claimed: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Affair {
    pub guild: String,
    pub active: bool,
    pub giver: String,
    pub role: String,
    pub puzzle: Puzzle,
    pub leads: Vec<Task>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Puzzle {
    pub id: u64,
    pub kind: String,
    pub level: usize,
    pub enigma: Enigma,
    pub seed: i64,
    pub started: i64,
    pub wait_until: i64,
    pub tries: u64,
    pub hints: u64,
    pub context: Context,
    pub notes: BTreeMap<usize, u8>,
    pub extra: Vec<Clue>,
    pub held: BTreeSet<usize>,
    pub letters: usize,
    pub extra_weigh: bool,
    pub lives: u64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Context {
    pub suspects: Vec<String>,
    pub places: Vec<String>,
    pub items: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub goal: Goal,
    pub target: f64,
    pub base: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "id")]
pub enum Goal {
    Kill(String),
    Kills,
    Elite,
    Xp(String),
    Dungeon,
    Slayer,
    Item(String),
    Gold,
    Fest,
    Talk(String),
}
impl Goal {
    fn delivery(&self) -> bool {
        matches!(self, Self::Item(_) | Self::Gold)
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Reward {
    pub marks: u64,
    pub rep: u64,
    pub gold: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Holder {
    Trial,
    Affair,
    Challenge,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "action")]
pub enum GuildCommand {
    Apply {
        id: String,
    },
    AbandonTrial {
        id: u64,
    },
    FinishTrial {
        id: u64,
    },
    Leave {
        id: String,
    },
    Claim {
        id: u64,
    },
    Swap {
        id: u64,
    },
    Shop {
        id: String,
    },
    AcceptAffair {
        id: u64,
    },
    DeclineAffair {
        id: u64,
    },
    Hint {
        id: u64,
    },
    Answer {
        holder: Holder,
        id: u64,
        answer: Answer,
    },
    Turn {
        holder: Holder,
        id: u64,
        row: usize,
        col: usize,
        dir: i8,
    },
    Weigh {
        holder: Holder,
        id: u64,
        left: Vec<usize>,
        right: Vec<usize>,
    },
    Note {
        holder: Holder,
        id: u64,
        key: usize,
        value: u8,
    },
}
impl Guild {
    pub fn name(&self) -> String {
        format!(
            "{} of {}",
            DATA.guilds.group_names[&self.group],
            self.emblem().name
        )
    }
    pub fn emblem(&self) -> &'static Emblem {
        DATA.guilds
            .emblems
            .iter()
            .find(|e| e.id == self.emblem)
            .expect("guild emblem")
    }
    pub fn fee(&self) -> u64 {
        DATA.guilds.fees[self.tier]
    }
    pub(crate) fn asks(&self) -> Vec<&'static str> {
        let r = &DATA.guilds;
        if self.focus == "open" {
            r.asks["open"].iter().map(String::as_str).collect()
        } else {
            self.roles
                .iter()
                .flat_map(|role| r.asks[role].iter().map(String::as_str))
                .collect()
        }
    }
    pub(crate) fn enigma_pool(&self) -> Vec<&'static AffairRule> {
        let r = &DATA.guilds;
        if let Some(ids) = r.affairs_by.get(&self.focus) {
            ids.iter()
                .filter_map(|id| r.affairs.iter().find(|a| a.id == *id))
                .collect()
        } else {
            r.affairs.iter().collect()
        }
    }
}
impl Puzzle {
    pub fn rule(&self) -> &'static AffairRule {
        DATA.guilds
            .affairs
            .iter()
            .find(|a| a.id == self.kind)
            .expect("guild enigma")
    }
}

impl Player {
    pub fn ensure_guilds(&mut self) {
        if !self.guilds.list.is_empty() || self.created_at == 0 {
            return;
        }
        let r = &DATA.guilds;
        let hash = world_hash(&format!("{}|{}", self.created_at, self.profile.name));
        let mut draw = WorldDraw::new(i64::from(hash));
        let mut roles: Vec<_> = r.roles.iter().chain(&r.roles).cloned().collect();
        browser_random_order(&mut roles, &mut draw);
        let mut shapes: Vec<_> = roles.into_iter().map(|s| (s.clone(), vec![s])).collect();
        for _ in 0..4 {
            let mut roles = r.roles.clone();
            browser_random_order(&mut roles, &mut draw);
            roles.truncate(if draw.unit() < 0.3 { 3 } else { 2 });
            shapes.push(("multi".into(), roles));
        }
        shapes.extend((0..3).map(|_| ("open".into(), vec![])));
        shapes.push((self.profile.role.clone(), vec![self.profile.role.clone()]));
        browser_random_order(&mut shapes, &mut draw);
        let own = shapes
            .iter()
            .position(|(role, _)| role == &self.profile.role)
            .expect("own guild");
        shapes.swap(0, own);
        let mut emblems = BTreeSet::new();
        let mut leaders = BTreeSet::new();
        for (i, (focus, roles)) in shapes.into_iter().enumerate() {
            let flavor = if matches!(focus.as_str(), "multi" | "open") {
                &r.roles[index(&mut draw, r.roles.len())]
            } else {
                &focus
            };
            let groups = &r.groups[&focus];
            let preferred = &r.emblems_by_role[flavor];
            let mut group = &groups[0];
            let mut emblem = &r.emblems[0].id;
            for tries in 0..40 {
                group = &groups[index(&mut draw, groups.len())];
                emblem = if tries < 20 {
                    &preferred[index(&mut draw, preferred.len())]
                } else {
                    &r.emblems[index(&mut draw, r.emblems.len())].id
                };
                if !emblems.contains(emblem) {
                    break;
                }
            }
            if emblems.contains(emblem) {
                let free: Vec<_> = r
                    .emblems
                    .iter()
                    .filter(|e| !emblems.contains(&e.id))
                    .collect();
                emblem = &free[index(&mut draw, free.len())].id;
            }
            emblems.insert(emblem.clone());
            let leader = loop {
                let feminine = draw.unit() >= 0.5;
                let name = roll_name(&mut draw, feminine);
                if leaders.insert(name.clone()) {
                    break name;
                }
            };
            let motto = r.mottos[index(&mut draw, r.mottos.len())].clone();
            // Legacy trial type is no longer used, but consumes a founding draw.
            index(&mut draw, r.legacy_puzzles.len());
            let pool = if roles.is_empty() { &r.roles } else { &roles };
            let leader_role = pool[index(&mut draw, pool.len())].clone();
            let tier = r.tiers[i];
            self.guilds.list.push(Guild {
                id: format!("g{i}"),
                tier,
                focus,
                roles,
                group: group.clone(),
                emblem: emblem.clone(),
                color: r.colors[i % r.colors.len()].clone(),
                motto,
                leader,
                leader_role,
                renown: (tier as f64 * 900. + draw.unit() * 700.).round() as u64,
                growth: (tier as f64 * 30. + draw.unit() * 60.).round() as u64,
                members: (6. + tier as f64 * 5. + draw.unit() * 14.).round() as usize,
                seed: (draw.unit() * 1_000_000_000.) as i64,
            });
        }
        self.guilds.founded = self.calendar.at.div_euclid(DAY);
    }
    pub fn guild(&self, id: &str) -> Option<&Guild> {
        self.guilds.list.iter().find(|g| g.id == id)
    }
    pub fn my_guild(&self) -> Option<&Guild> {
        self.guild(self.guilds.member.as_deref()?)
    }
    pub fn guild_rank(&self, id: &str) -> usize {
        let rep = self.guilds.rep.get(id).copied().unwrap_or(0);
        DATA.guilds
            .ranks
            .iter()
            .rposition(|r| rep >= r.rep)
            .unwrap_or(0)
    }
    pub fn best_guild_rank(&self) -> Option<usize> {
        self.guilds
            .best
            .values()
            .copied()
            .chain(self.my_guild().map(|g| self.guild_rank(&g.id)))
            .max()
    }
    pub fn guild_perk(&self, g: &Guild) -> Mods {
        self.guild_perk_at(g, self.guild_rank(&g.id))
    }
    pub(crate) fn guild_perk_at(&self, g: &Guild, rank: usize) -> Mods {
        let r = &DATA.guilds;
        let factor = (rank + 1) as f64 / r.ranks.len() as f64;
        let mut mods = Mods::new();
        for role in if g.focus == "open" {
            vec!["open"]
        } else {
            g.roles.iter().map(String::as_str).collect()
        } {
            for (key, &value) in &r.perks[role][g.tier] {
                *mods.entry(key.clone()).or_default() +=
                    value * if g.focus == "multi" { 0.55 } else { 1. };
            }
        }
        for v in mods.values_mut() {
            *v = (*v * factor * 1000.).round() / 1000.;
        }
        mods
    }
    pub(crate) fn guild_modifier(&self, key: &str) -> f64 {
        self.my_guild().map_or(0., |g| {
            get(&self.guild_perk(g), key)
                * if self.leads_guild(&g.id) {
                    DATA.guild_leadership.leader_perk
                } else {
                    1.
                }
                * if self.boon_flag("guildDouble") {
                    2.
                } else {
                    1.
                }
        }) + self.guild_seal_mod(key)
            + self.hall_modifier(key)
    }
    pub fn guild_renown(&self, g: &Guild) -> u64 {
        let day = self.calendar.at.div_euclid(DAY);
        let age = (day - self.guilds.founded).max(0) as u64;
        let wobble = (WorldDraw::new(g.seed + day).unit() * g.growth as f64).round() as u64;
        g.renown
            + self.guild_league_renown(g)
            + 2 * self
                .guilds
                .leadership
                .halls
                .get(&g.id)
                .map_or(0, |h| h.renown)
            + g.growth * age
            + wobble
            + 2 * self.guilds.rep.get(&g.id).copied().unwrap_or(0)
            + if self
                .guilds
                .leadership
                .fallen
                .values()
                .any(|f| f.joined.as_ref() == Some(&g.id))
            {
                DATA.guild_leadership.fallen_renown
            } else {
                0
            }
    }
    pub(crate) fn founding_roster(&self, g: &Guild, limit: usize) -> Vec<Member> {
        let r = &DATA.guilds;
        let days = (self.calendar.at.div_euclid(DAY) - self.guilds.founded).max(0);
        let mut draw = WorldDraw::new(g.seed);
        let mut roster = vec![Member {
            name: g.leader.clone(),
            role: g.leader_role.clone(),
            rank: r.ranks.len() - 1,
            level: (20 + g.tier as u32 * 15 + index(&mut draw, 10) as u32).min(99),
            contrib: (g.renown as f64 * 0.4).round() as u64,
            leader: true,
            hero: false,
        }];
        let mut names = BTreeSet::from([g.leader.clone()]);
        for _ in 1..(g.members + days as usize / 3).min(limit) {
            let name = loop {
                let feminine = draw.unit() < 0.5;
                let name = roll_name(&mut draw, feminine);
                if names.insert(name.clone()) {
                    break name;
                }
            };
            let raw = draw.unit() * draw.unit() * (r.ranks.len() - 1) as f64
                + if g.tier > 3 { 1. } else { 0. };
            let rank = (raw as usize).min(r.ranks.len() - 2);
            let roles = if g.roles.is_empty() {
                &r.roles
            } else {
                &g.roles
            };
            let role = roles[index(&mut draw, roles.len())].clone();
            let level = (g.tier as f64 * 12. + rank as f64 * 6. + draw.unit() * 20. - 8.)
                .round()
                .clamp(1., 99.) as u32;
            let contrib = (r.ranks[rank].rep as f64 * (0.8 + draw.unit() * 0.6)
                + days as f64 * draw.unit() * 4.)
                .round() as u64;
            roster.push(Member {
                name,
                role,
                rank,
                level,
                contrib,
                leader: false,
                hero: false,
            });
        }
        roster
    }
    pub fn guild_roster(&self, g: &Guild) -> Vec<Member> {
        let mut roster = self.founding_roster(g, usize::MAX);
        if let Some(fallen) = self.guilds.leadership.fallen.get(&g.id) {
            if fallen.fate != "stay" {
                roster.retain(|m| m.name != fallen.name);
            } else if let Some(m) = roster.iter_mut().find(|m| m.name == fallen.name) {
                m.leader = false;
            }
        }
        for f in self
            .guilds
            .leadership
            .fallen
            .values()
            .filter(|f| f.joined.as_ref() == Some(&g.id))
        {
            if !roster.iter().any(|m| m.name == f.name) {
                roster.push(Member {
                    name: f.name.clone(),
                    role: f.role.clone(),
                    rank: 5,
                    level: (25 + g.tier as u32 * 15).min(99),
                    contrib: 2500,
                    leader: false,
                    hero: false,
                });
            }
        }
        if self.guilds.member.as_ref() == Some(&g.id) {
            roster.push(Member {
                name: self.profile.name.clone(),
                role: self.profile.role.clone(),
                rank: self.guild_rank(&g.id),
                level: self.hero_level(),
                contrib: self.guilds.rep.get(&g.id).copied().unwrap_or(0),
                leader: self.leads_guild(&g.id),
                hero: true,
            });
        }
        roster.sort_by_key(|m| std::cmp::Reverse((m.leader, m.rank, m.contrib)));
        roster
    }
    pub fn guild_requirements(&self, g: &Guild) -> Vec<(String, u32, bool)> {
        let r = &DATA.guilds;
        let mut req = vec![(
            "Hero level".into(),
            r.hero_req[g.tier],
            self.hero_level() >= r.hero_req[g.tier],
        )];
        if g.focus == "open" {
            req.push((
                "Total level".into(),
                r.total_req[g.tier],
                self.total_level() >= r.total_req[g.tier],
            ));
        } else {
            for role in &g.roles {
                let needed = if g.focus == "multi" {
                    (f64::from(r.skill_req[g.tier]) * 0.8).round() as u32
                } else {
                    r.skill_req[g.tier]
                };
                for id in r.role_skills[role]
                    .iter()
                    .take(if g.focus == "multi" { 1 } else { 2 })
                {
                    req.push((
                        DATA.skill(id).map_or(id.as_str(), |s| &s.name).to_owned(),
                        needed,
                        self.level(id) >= needed,
                    ));
                }
            }
        }
        req.retain(|(_, n, _)| *n > 1);
        req
    }
    pub fn guild_status(&self, g: &Guild) -> &'static str {
        if self.guilds.member.as_ref() == Some(&g.id) {
            "Member"
        } else if self.guilds.trial.as_ref().is_some_and(|t| t.guild == g.id) {
            "Entry trial in progress"
        } else if self.guilds.member.is_some() || self.guilds.trial.is_some() {
            "Already with another guild"
        } else if self.guilds.leadership.seals.contains_key(&g.id) {
            "Retired master"
        } else if g.focus != "open" && !g.roles.contains(&self.profile.role) {
            "Requires a different role"
        } else if self
            .guilds
            .left_at
            .is_some_and(|at| self.calendar.at < at + DATA.guilds.leave_cooldown)
        {
            "Waiting after leaving"
        } else if self.guild_requirements(g).iter().any(|(_, _, ok)| !*ok) {
            "Requirements not met"
        } else if self.gold < g.fee() as f64 {
            "Entry fee not affordable"
        } else {
            "Open"
        }
    }
    fn guild_counter(&self, goal: &Goal) -> f64 {
        (match goal {
            Goal::Kill(id) => self.bestiary.get(id).copied().unwrap_or(0),
            Goal::Kills => self.stats.kills,
            Goal::Elite => self.stats.elites,
            Goal::Xp(id) => return get(&self.skill_xp, id) + get(&self.over_xp, id),
            Goal::Dungeon => self.stats.dungeons,
            Goal::Slayer => self.slayer.completed,
            Goal::Item(id) => self.qty(id),
            Goal::Gold => return self.gold,
            Goal::Fest => self.festivals.points,
            Goal::Talk(id) => self.guilds.talked.get(id).copied().unwrap_or(0),
        }) as f64
    }
    pub fn guild_progress(&self, task: &Task) -> f64 {
        (self.guild_counter(&task.goal) - task.base).clamp(0., task.target)
    }
    pub(crate) fn make_guild_task(&self, ask: &str, size: f64, draw: &mut impl Draw) -> Task {
        let (kind, arg) = ask.split_once(':').unwrap_or((ask, ""));
        let (goal, target) = match kind {
            "kill" => {
                let level = u64::from(self.combat_level()) + 4;
                let mut pool = DATA
                    .areas
                    .iter()
                    .filter(|a| self.area_open(a))
                    .flat_map(|a| &a.monsters)
                    .filter(|m| m.slayer.is_none() && monster_level(m) <= level)
                    .collect::<Vec<_>>();
                pool.sort_by_key(|m| std::cmp::Reverse(monster_level(m)));
                let id = if pool.is_empty() {
                    "chicken".into()
                } else {
                    pool[index(draw, pool.len().min(3))].id.clone()
                };
                (Goal::Kill(id), (size * 2.2).round().max(5.))
            }
            "elite" => (Goal::Elite, (size / 25.).round().max(1.)),
            "dungeon" => (Goal::Dungeon, (size / 20.).round().max(1.)),
            "slayer" => (Goal::Slayer, (size / 25.).round().max(1.)),
            "xp" => {
                let level = self.level(arg) as usize;
                let gap = DATA.xp[(level + 1).min(99)] - DATA.xp[level.min(98)];
                (Goal::Xp(arg.into()), (gap * size / 60.).round().max(200.))
            }
            "deliver" => {
                let mut pool = DATA
                    .guilds
                    .outputs
                    .get(arg)
                    .into_iter()
                    .flatten()
                    .filter(|o| {
                        o.lvl <= self.level(arg)
                            && DATA
                                .item(&o.item)
                                .is_some_and(|it| matches!(it.r#type.as_str(), "" | "rune"))
                    })
                    .collect::<Vec<_>>();
                pool.sort_by_key(|o| std::cmp::Reverse(o.lvl));
                if pool.is_empty() {
                    (Goal::Kills, (size * 3.).round().max(8.))
                } else {
                    let o = pool[index(draw, pool.len().min(3))];
                    (
                        Goal::Item(o.item.clone()),
                        (size * 60. / (o.time / o.per)).round().max(5.),
                    )
                }
            }
            "gold" => (
                Goal::Gold,
                ((300. + f64::from(self.hero_level()) * 120.) * size / 15.)
                    .round()
                    .max(200.),
            ),
            "fest" => (Goal::Fest, (size * 6.).round().max(30.)),
            _ => (Goal::Kills, (size * 3.).round().max(8.)),
        };
        let base = if goal.delivery() {
            0.
        } else {
            self.guild_counter(&goal)
        };
        Task { goal, target, base }
    }
    fn pay_guild_task(&mut self, t: &Task) {
        match &t.goal {
            Goal::Item(id) => self.remove_item(id, t.target as u64),
            Goal::Gold => self.gold -= t.target,
            _ => {}
        }
    }
    fn guild_rep_add(&mut self, id: &str, n: u64) {
        let n = if self.guilds.leadership.seals.contains_key(id)
            && self.guild_rank(id) + 1 < DATA.guilds.ranks.len()
        {
            n * DATA.guild_leadership.rejoin_mult
        } else {
            n
        };
        *self.guilds.rep.entry(id.into()).or_default() += n;
        let rank = self.guild_rank(id);
        let best = self.guilds.best.entry(id.into()).or_default();
        *best = (*best).max(rank);
    }
    pub(crate) fn next_guild_id(&mut self) -> u64 {
        self.guilds.sequence += 1;
        self.guilds.sequence
    }
    fn contract(&mut self, g: &Guild, asks: &[&str], size: f64, draw: &mut impl Draw) -> Contract {
        let ask = asks[index(draw, asks.len())];
        let task = self.make_guild_task(ask, size, draw);
        let f = size / 15.;
        let tier = g.tier as f64;
        let pay = if self.leads_guild(&g.id) {
            DATA.guild_leadership.leader_pay * (1. + self.hall_effect("contracts").pay)
        } else {
            1.
        };
        let reward = Reward {
            marks: ((3. + tier * 2.) * f * pay).round() as u64,
            rep: ((15. + tier * 4.) * f).round() as u64,
            gold: ((150. + f64::from(self.hero_level()) * 60.) * tier * f * pay).round() as u64,
        };
        Contract {
            id: self.next_guild_id(),
            task,
            size,
            reward,
            claimed: false,
        }
    }
    pub(crate) fn ensure_contracts(&mut self) {
        let Some(g) = self.my_guild().cloned() else {
            return;
        };
        let r = &DATA.guilds;
        let period = self.calendar.at.div_euclid(r.contract_period);
        if self.guilds.period != Some(period) {
            let keep = std::mem::take(&mut self.guilds.contracts)
                .into_iter()
                .filter(|c| {
                    !c.claimed
                        && !c.task.goal.delivery()
                        && self.guild_progress(&c.task) >= c.task.target
                })
                .collect::<Vec<_>>();
            let new =
                (r.contract_slots + self.hall_effect("contracts").slots).saturating_sub(keep.len());
            self.guilds.contracts = keep;
            let mut rng = WorldDraw::new(g.seed + period * 7919);
            let mut asks = g.asks();
            if self.festival().is_some() {
                asks.extend(["fest"; 3]);
            }
            for i in 0..new {
                let contract = self.contract(
                    &g,
                    &asks,
                    r.contract_sizes[i % r.contract_sizes.len()],
                    &mut rng,
                );
                self.guilds.contracts.push(contract);
            }
            self.guilds.period = Some(period);
        }
        self.ensure_affair(&g);
    }
    fn enigma_level(&self, g: &Guild) -> usize {
        let base = match self.profile.difficulty.as_str() {
            "easy" => 0i32,
            "hard" => 2,
            _ => 1,
        };
        (base
            + if g.tier >= 4 {
                1
            } else if g.tier <= 1 {
                -1
            } else {
                0
            })
        .clamp(0, 2) as usize
    }
    pub(crate) fn guild_puzzle(
        &self,
        rule: &AffairRule,
        level: usize,
        seed: i64,
        draw: &mut WorldDraw,
        suspects: Vec<String>,
    ) -> Result<Puzzle, String> {
        let enigma = Enigma::new(&rule.enigma, &mut WorldDraw::new(seed), level)?;
        let mut context = Context::default();
        if let Enigma::Deduction { places, .. } = &enigma {
            let n = places.len();
            context.suspects = shuffled(suspects, draw).into_iter().take(n).collect();
            while context.suspects.len() < n {
                context
                    .suspects
                    .push(format!("Stranger {}", context.suspects.len() + 1));
            }
            context.places = shuffled(DATA.areas.iter().map(|a| a.name.clone()).collect(), draw)
                .into_iter()
                .take(n)
                .collect();
            context.items = shuffled(
                DATA.guilds
                    .affair_items
                    .iter()
                    .map(|id| DATA.label(id).to_owned())
                    .collect(),
                draw,
            )
            .into_iter()
            .take(n)
            .collect();
        }
        Ok(Puzzle {
            id: 0,
            kind: rule.id.clone(),
            level,
            enigma,
            seed,
            started: self.calendar.at,
            wait_until: 0,
            tries: 0,
            hints: 0,
            context,
            notes: BTreeMap::new(),
            extra: vec![],
            held: BTreeSet::new(),
            letters: 0,
            extra_weigh: false,
            lives: 0,
        })
    }
    fn ensure_affair(&mut self, g: &Guild) {
        if self.guilds.affair.is_some() {
            return;
        }
        let now = self.calendar.at;
        let due = *self
            .guilds
            .affair_at
            .get_or_insert(now + DATA.guilds.affair_first);
        if now < due {
            return;
        }
        let mut draw = WorldDraw::new(g.seed + now.div_euclid(60_000));
        let pool = g.enigma_pool();
        let rule = pool[index(&mut draw, pool.len())];
        let roster = self
            .guild_roster(g)
            .into_iter()
            .filter(|m| !m.hero && !m.leader)
            .collect::<Vec<_>>();
        let member = &roster[index(&mut draw, roster.len())];
        let seed = (draw.unit() * 1_000_000_000.) as i64;
        let suspects = roster
            .iter()
            .filter(|m| m.name != member.name)
            .map(|m| m.name.clone())
            .collect();
        let Ok(mut puzzle) =
            self.guild_puzzle(rule, self.enigma_level(g), seed, &mut draw, suspects)
        else {
            return;
        };
        puzzle.id = self.next_guild_id();
        self.guilds.affair = Some(Affair {
            guild: g.id.clone(),
            active: false,
            giver: member.name.clone(),
            role: member.role.clone(),
            puzzle,
            leads: vec![],
        });
    }
    pub fn affair_ready(&self) -> bool {
        self.guilds
            .affair
            .as_ref()
            .is_some_and(|a| a.active && a.leads.iter().all(|t| self.guild_progress(t) >= t.target))
    }
    pub fn affair_reward(&self, a: &Affair) -> Reward {
        let tier = self.guild(&a.guild).map_or(1, |g| g.tier) as f64;
        let f = 3.2
            * DATA.guilds.level_pay[a.puzzle.level]
            * (1. - a.puzzle.hints as f64 * DATA.guilds.hint_cut).max(0.25);
        Reward {
            marks: (((3. + tier * 2.) * 2. * f).round() * (1. + self.hall_effect("archive").reward))
                .round() as u64,
            rep: ((15. + tier * 4.) * 2. * f).round() as u64,
            gold: (((150. + f64::from(self.hero_level()) * 60.) * tier * 2. * f).round()
                * (1. + self.hall_effect("archive").reward))
                .round() as u64,
        }
    }
    pub fn guild_hint_cost(&self) -> Option<u64> {
        let a = self.guilds.affair.as_ref().filter(|a| a.active)?;
        let p = &a.puzzle;
        let more = match &p.enigma {
            Enigma::Deduction { places, .. } => p.extra.len() + 1 < places.len(),
            Enigma::Cipher { .. } => p.letters < 2,
            Enigma::Beam { grid, solution, .. } => grid != solution,
            Enigma::Astrolabe { .. } => !p.enigma.right(&Answer::Arrange),
            Enigma::Balance { .. } => !p.extra_weigh,
            Enigma::Echo { .. } => p.lives < 2,
        };
        more.then_some(if p.hints == 0 && self.hall_effect("archive").free_hint {
            0
        } else {
            DATA.guilds.hint_cost * (p.hints + 1)
        })
    }
    fn guild_hint(&mut self, id: u64) -> Result<(), String> {
        let cost = self
            .guild_hint_cost()
            .filter(|&cost| self.guilds.marks >= cost)
            .ok_or("No hint is available.")?;
        let p = &mut self
            .guilds
            .affair
            .as_mut()
            .filter(|a| a.puzzle.id == id)
            .ok_or("This affair changed.")?
            .puzzle;
        self.guilds.marks -= cost;
        p.hints += 1;
        match &mut p.enigma {
            Enigma::Deduction {
                places, culprit, ..
            } => {
                let suspect = (0..places.len())
                    .find(|i| {
                        i != culprit
                            && !p
                                .extra
                                .iter()
                                .any(|c| matches!(c,Clue::Place{suspect,..} if suspect==i))
                    })
                    .expect("hint suspect");
                p.extra.push(Clue::Place {
                    suspect,
                    place: places[suspect],
                    yes: true,
                });
            }
            Enigma::Cipher { .. } => p.letters += 1,
            Enigma::Beam { grid, solution, .. } => {
                let n = grid.len();
                if let Some(i) = (0..n * n).find(|i| grid[i / n][i % n] != solution[i / n][i % n]) {
                    grid[i / n][i % n] = solution[i / n][i % n];
                    p.held.insert(i);
                }
            }
            Enigma::Astrolabe {
                rings, at, target, ..
            } => {
                if let Some(i) = rings
                    .iter()
                    .zip(at)
                    .zip(target)
                    .position(|((r, i), target)| &r[*i] != target)
                {
                    for _ in 0..DATA.guilds.ring_symbols.len() {
                        if let Enigma::Astrolabe {
                            rings, at, target, ..
                        } = &p.enigma
                            && rings[i][at[i]] == target[i]
                        {
                            break;
                        }
                        p.enigma.rearrange(i, 0, 1, &p.held);
                    }
                }
            }
            Enigma::Balance { weighs, .. } => {
                *weighs += 1;
                p.extra_weigh = true;
            }
            Enigma::Echo { .. } => p.lives += 1,
        }
        Ok(())
    }
    fn puzzle_mut(&mut self, holder: Holder, id: u64, ready: bool) -> Option<&mut Puzzle> {
        if holder == Holder::Affair && ready && !self.affair_ready() {
            return None;
        }
        match holder {
            Holder::Trial => self
                .guilds
                .trial
                .as_mut()
                .filter(|t| !t.solved)
                .map(|t| &mut t.puzzle),
            Holder::Affair => self
                .guilds
                .affair
                .as_mut()
                .filter(|a| a.active)
                .map(|a| &mut a.puzzle),
            Holder::Challenge => self
                .guilds
                .leadership
                .challenge
                .as_mut()
                .filter(|t| !t.solved)
                .map(|t| &mut t.puzzle),
        }
        .filter(|p| p.id == id)
    }
    fn settle_puzzle(&mut self, holder: Holder, id: u64, answer: Answer) -> Result<(), String> {
        let now = self.calendar.at;
        let p = self
            .puzzle_mut(holder, id, true)
            .filter(|p| now >= p.wait_until && p.enigma.can_answer(&answer))
            .ok_or("This answer cannot be submitted now.")?;
        if p.enigma.right(&answer) {
            if holder == Holder::Trial {
                self.guilds.trial.as_mut().expect("trial").solved = true;
                self.notice = "Guild enigma solved.".into();
            } else if holder == Holder::Challenge {
                self.guilds
                    .leadership
                    .challenge
                    .as_mut()
                    .expect("challenge")
                    .solved = true;
                self.notice = "The leader's enigma is solved.".into();
            } else {
                let a = self.guilds.affair.take().expect("affair");
                let pay = self.affair_reward(&a);
                self.guilds.marks += pay.marks;
                self.add_gold(pay.gold as f64);
                self.guild_rep_add(&a.guild, pay.rep);
                self.add_hall_renown(pay.rep);
                self.guilds.affairs_done += 1;
                if a.puzzle.hints == 0 {
                    self.guilds.affairs_alone += 1;
                }
                self.guilds.affair_at = Some(self.affair_next(now));
                self.notice = format!(
                    "Affair settled: +{} marks, +{} reputation and +{} gold.",
                    pay.marks, pay.rep, pay.gold
                );
            }
            return Ok(());
        }
        self.notice = "That is not it.".into();
        let p = self.puzzle_mut(holder, id, true).expect("open puzzle");
        if matches!(p.enigma, Enigma::Beam { .. } | Enigma::Astrolabe { .. }) {
            return Ok(());
        }
        p.tries += 1;
        if holder == Holder::Affair
            && p.tries
                >= DATA.guilds.affair_tries[p.level]
                    + if matches!(p.enigma, Enigma::Echo { .. }) {
                        p.lives
                    } else {
                        0
                    }
        {
            self.guilds.affair = None;
            self.guilds.affair_at = Some(self.affair_next(now));
            self.notice = "The trail went cold; the affair is lost.".into();
            return Ok(());
        }
        p.wait_until = now
            + if holder != Holder::Affair {
                DATA.guilds.puzzle_wait
            } else {
                DATA.guilds.affair_wait[p.level]
            };
        p.enigma.retry(
            if holder != Holder::Affair {
                p.started
            } else {
                p.seed
            },
            p.tries,
        );
        Ok(())
    }
    pub(crate) fn guild_note_talk(&mut self, id: &str) {
        *self.guilds.talked.entry(id.into()).or_default() += 1;
    }
    fn affair_next(&self, now: i64) -> i64 {
        now + (DATA.guilds.affair_period as f64 * (1. - self.hall_effect("archive").sooner)) as i64
    }
    pub(crate) fn rebase_guild_tasks(&mut self, old: &Player) {
        let base = |p: &Self, t: &Task| p.guild_counter(&t.goal) - old.guild_progress(t);
        let trial = old.guilds.trial.as_ref().map(|t| base(self, &t.task));
        let contracts = old
            .guilds
            .contracts
            .iter()
            .map(|c| base(self, &c.task))
            .collect::<Vec<_>>();
        let leads = old
            .guilds
            .affair
            .as_ref()
            .map(|a| a.leads.iter().map(|t| base(self, t)).collect::<Vec<_>>())
            .unwrap_or_default();
        if let Some((t, b)) = self.guilds.trial.as_mut().zip(trial)
            && !t.task.goal.delivery()
        {
            t.task.base = b;
        }
        for (c, b) in self.guilds.contracts.iter_mut().zip(contracts) {
            if !c.task.goal.delivery() {
                c.task.base = b;
            }
        }
        if let Some(a) = &mut self.guilds.affair {
            for (t, b) in a.leads.iter_mut().zip(leads) {
                if !t.goal.delivery() {
                    t.base = b;
                }
            }
        }
    }
    pub(crate) fn guild_command(
        &mut self,
        order: GuildCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        const CLOSED: &str = "This guild action isn't available.";
        self.ensure_guilds();
        let now = self.calendar.at;
        match order {
            GuildCommand::Apply { id } => {
                let g = self
                    .guild(&id)
                    .filter(|g| self.guild_status(g) == "Open")
                    .cloned()
                    .ok_or(CLOSED)?;
                let mut rng = WorldDraw::new(g.seed + now);
                let options = g.enigma_pool();
                let rule = options[g.seed as usize % options.len()];
                let seed = (rng.unit() * 1_000_000_000.) as i64;
                let suspects = self.guild_roster(&g).into_iter().map(|m| m.name).collect();
                let mut puzzle = self.guild_puzzle(
                    rule,
                    self.enigma_level(&g).saturating_sub(1),
                    seed,
                    &mut rng,
                    suspects,
                )?;
                let asks = g.asks();
                let task = self.make_guild_task(
                    asks[index(&mut rng, asks.len())],
                    DATA.guilds.trial_size[g.tier],
                    &mut rng,
                );
                self.gold -= g.fee() as f64;
                puzzle.id = self.next_guild_id();
                self.guilds.trial = Some(Trial {
                    guild: id,
                    task,
                    puzzle,
                    solved: false,
                });
            }
            GuildCommand::AbandonTrial { id } => {
                if self.guilds.trial.as_ref().is_none_or(|t| t.puzzle.id != id) {
                    return Err(CLOSED.into());
                }
                self.guilds.trial = None;
            }
            GuildCommand::FinishTrial { id } => {
                let t = self
                    .guilds
                    .trial
                    .as_ref()
                    .filter(|t| {
                        t.puzzle.id == id
                            && t.solved
                            && self.guild_progress(&t.task) >= t.task.target
                    })
                    .cloned()
                    .ok_or(CLOSED)?;
                self.pay_guild_task(&t.task);
                self.guilds.member = Some(t.guild.clone());
                self.guilds.trial = None;
                self.guilds.joined = now;
                self.guilds.rep.entry(t.guild.clone()).or_default();
                self.guilds.best.entry(t.guild).or_default();
                self.guilds.contracts.clear();
                self.guilds.period = None;
                self.ensure_contracts();
            }
            GuildCommand::Leave { id } => {
                if self.guilds.member.as_ref() != Some(&id) {
                    return Err(CLOSED.into());
                }
                if self.can_retire() {
                    self.guild_retire(&id)?;
                } else {
                    self.guilds.rep.insert(id, 0);
                    self.clear_membership(Some(now));
                }
            }
            GuildCommand::Claim { id } => {
                self.ensure_contracts();
                let g = self.guilds.member.clone().ok_or(CLOSED)?;
                let i = self
                    .guilds
                    .contracts
                    .iter()
                    .position(|c| {
                        c.id == id && !c.claimed && self.guild_progress(&c.task) >= c.task.target
                    })
                    .ok_or(CLOSED)?;
                let c = self.guilds.contracts[i].clone();
                self.pay_guild_task(&c.task);
                self.guilds.contracts[i].claimed = true;
                self.guilds.contracts_done += 1;
                self.guilds.marks += c.reward.marks;
                self.add_gold(c.reward.gold as f64);
                self.guild_rep_add(&g, c.reward.rep);
                self.add_hall_renown(c.reward.rep);
            }
            GuildCommand::Swap { id } => {
                self.ensure_contracts();
                let g = self
                    .my_guild()
                    .filter(|_| self.guilds.marks >= DATA.guilds.swap_cost)
                    .cloned()
                    .ok_or(CLOSED)?;
                let i = self
                    .guilds
                    .contracts
                    .iter()
                    .position(|c| c.id == id && !c.claimed)
                    .ok_or(CLOSED)?;
                let c = self.contract(&g, &g.asks(), self.guilds.contracts[i].size, draw);
                self.guilds.contracts[i] = c;
                self.guilds.marks -= DATA.guilds.swap_cost;
            }
            GuildCommand::Shop { id } => {
                let g = self.my_guild().ok_or(CLOSED)?;
                let row = DATA
                    .guilds
                    .shop
                    .iter()
                    .find(|r| {
                        r.id == id
                            && r.tier <= g.tier
                            && r.rank <= self.guild_rank(&g.id)
                            && r.cost <= self.guilds.marks
                    })
                    .ok_or(CLOSED)?;
                self.guilds.marks -= row.cost;
                for (id, &qty) in &row.items {
                    self.add_item(id, qty);
                }
            }
            GuildCommand::AcceptAffair { id } => {
                let g = self.my_guild().ok_or(CLOSED)?;
                let a = self
                    .guilds
                    .affair
                    .as_ref()
                    .filter(|a| a.puzzle.id == id && !a.active && a.guild == g.id)
                    .ok_or(CLOSED)?;
                let mut rng = WorldDraw::new(a.puzzle.seed + 17);
                let level = a.puzzle.level;
                let asks = g
                    .asks()
                    .into_iter()
                    .filter(|ask| !ask.starts_with("deliver") && *ask != "gold")
                    .collect::<Vec<_>>();
                let met = DATA
                    .story
                    .people
                    .iter()
                    .filter(|c| c.id != "keeper" && self.chapter_unlocked(&c.met))
                    .collect::<Vec<_>>();
                let mut leads = vec![];
                if !met.is_empty() {
                    let who = &met[index(&mut rng, met.len())].id;
                    let goal = Goal::Talk(who.clone());
                    let base = self.guild_counter(&goal);
                    leads.push(Task {
                        goal,
                        target: 1.,
                        base,
                    });
                }
                while leads.len() < 1 + level {
                    leads.push(self.make_guild_task(
                        asks[index(&mut rng, asks.len())],
                        DATA.guilds.lead_size[level],
                        &mut rng,
                    ));
                }
                let a = self.guilds.affair.as_mut().expect("offered affair");
                a.leads = shuffled(leads, &mut rng);
                a.active = true;
                a.puzzle.started = now;
            }
            GuildCommand::DeclineAffair { id } => {
                if self
                    .guilds
                    .affair
                    .as_ref()
                    .is_none_or(|a| a.puzzle.id != id || a.active)
                {
                    return Err(CLOSED.into());
                }
                self.guilds.affair = None;
                self.guilds.affair_at = Some(now + DATA.guilds.affair_period / 2);
            }
            GuildCommand::Hint { id } => self.guild_hint(id)?,
            GuildCommand::Answer { holder, id, answer } => {
                self.settle_puzzle(holder, id, answer)?
            }
            GuildCommand::Turn {
                holder,
                id,
                row,
                col,
                dir,
            } => {
                let p = self.puzzle_mut(holder, id, true).ok_or(CLOSED)?;
                if !p.enigma.rearrange(row, col, dir, &p.held) {
                    return Err(CLOSED.into());
                }
            }
            GuildCommand::Weigh {
                holder,
                id,
                left,
                right,
            } => {
                let p = self
                    .puzzle_mut(holder, id, true)
                    .filter(|p| now >= p.wait_until)
                    .ok_or(CLOSED)?;
                if !p.enigma.weigh(left, right) {
                    return Err("Both pans need equal numbers of different coins.".into());
                }
            }
            GuildCommand::Note {
                holder,
                id,
                key,
                value,
            } => {
                let p = self.puzzle_mut(holder, id, false).ok_or(CLOSED)?;
                if !matches!(&p.enigma,Enigma::Deduction {places,..} if key<2*places.len()*places.len())
                    || value > 2
                {
                    return Err(CLOSED.into());
                }
                if value == 0 {
                    p.notes.remove(&key);
                } else {
                    p.notes.insert(key, value);
                }
            }
        }
        Ok(())
    }
    pub(crate) fn clear_membership(&mut self, left_at: Option<i64>) {
        self.guilds.member = None;
        self.guilds.contracts.clear();
        self.guilds.period = None;
        self.guilds.left_at = left_at;
        self.guilds.affair = None;
        self.guilds.affair_at = None;
        self.guilds.leadership.challenge = None;
        if matches!(&self.activity, Some(Activity::Combat(f)) if f.kind == crate::FightKind::GuildDuel)
        {
            self.activity = None;
        }
    }
}
pub(crate) fn world_hash(input: &str) -> u32 {
    input.encode_utf16().fold(2_166_136_261u32, |hash, c| {
        (hash ^ u32::from(c)).wrapping_mul(16_777_619)
    })
}
