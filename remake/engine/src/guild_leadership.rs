use crate::{
    Activity, Draw, FightKind, Player,
    calendar::WorldDraw,
    catalog::{DATA, Mods, Monster},
    company::Merc,
    enigmas::index,
    get,
    guilds::{Guild, Puzzle, Task, world_hash},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub leader_perk: f64,
    pub leader_pay: f64,
    pub seal_share: f64,
    pub seal_cap: Mods,
    pub challenge_minutes: Vec<f64>,
    pub retry: i64,
    pub forge_minutes: f64,
    pub forge_limit: i64,
    pub rejoin_rep: u64,
    pub rejoin_mult: u64,
    pub moves: BTreeMap<String, Vec<String>>,
    pub natures: Vec<String>,
    pub fate_odds: BTreeMap<String, indexmap::IndexMap<String, f64>>,
    pub fallen_return: [f64; 2],
    pub fallen_renown: u64,
    pub fallen_rumour: f64,
    pub fallen_merc: BTreeMap<String, String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Leadership {
    pub leader: Option<String>,
    pub seals: BTreeMap<String, Seal>,
    pub led: BTreeMap<String, i64>,
    pub challenge: Option<Challenge>,
    pub fallen: BTreeMap<String, Fallen>,
    #[serde(default)]
    pub halls: BTreeMap<String, crate::guild_hall::Hall>,
    #[serde(default)]
    pub league: Option<crate::guild_league::League>,
    #[serde(default)]
    pub league_renown: crate::catalog::Stock,
    #[serde(default)]
    pub news: crate::guild_news::GuildNews,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Seal {
    pub at: i64,
    pub perk: Mods,
    pub tier: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Challenge {
    pub guild: String,
    pub puzzle: Puzzle,
    pub task: Task,
    pub solved: bool,
    pub retry_at: i64,
    pub forge: Option<ForgeDuel>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgeDuel {
    pub task: Task,
    pub until: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fallen {
    pub name: String,
    pub role: String,
    pub nature: String,
    pub fate: String,
    pub at: i64,
    pub return_at: Option<i64>,
    pub joined: Option<String>,
    pub hired: bool,
    #[serde(default)]
    pub returned: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "action")]
pub enum LeadershipCommand {
    Challenge,
    Abandon { id: u64 },
    Retire { id: String },
    Rejoin { id: String },
    Forge { id: u64 },
    Hire { id: String },
}
impl Player {
    pub fn leads_guild(&self, id: &str) -> bool {
        self.guilds.leadership.leader.as_deref() == Some(id)
    }
    fn master(&self, id: &str) -> bool {
        self.guild_rank(id) + 1 == DATA.guilds.ranks.len()
    }
    pub fn can_challenge(&self) -> bool {
        self.my_guild().is_some_and(|g| self.master(&g.id))
            && self.guilds.leadership.leader.is_none()
            && self.guilds.leadership.challenge.is_none()
    }
    pub fn can_retire(&self) -> bool {
        self.my_guild().is_some_and(|g| {
            self.leads_guild(&g.id)
                || (self.master(&g.id) && !self.guilds.leadership.seals.contains_key(&g.id))
        })
    }
    pub fn can_rejoin(&self, id: &str) -> bool {
        self.guilds.leadership.seals.contains_key(id)
            && self.guilds.member.is_none()
            && self.guilds.trial.is_none()
    }
    pub fn guild_duel_open(&self) -> bool {
        self.guilds.leadership.challenge.as_ref().is_some_and(|c| {
            self.guilds.member.as_ref() == Some(&c.guild)
                && c.solved
                && c.forge.is_none()
                && self.calendar.at >= c.retry_at
                && self.guild_progress(&c.task) >= c.task.target
        })
    }
    pub(crate) fn guild_seal_mod(&self, key: &str) -> f64 {
        if self.boon_flag("noSeals") {
            return 0.;
        }
        let sum: f64 = self
            .guilds
            .leadership
            .seals
            .iter()
            .filter(|(id, _)| Some(*id) != self.guilds.member.as_ref())
            .map(|(_, s)| get(&s.perk, key))
            .sum();
        sum.min(
            DATA.guild_leadership
                .seal_cap
                .get(key)
                .copied()
                .unwrap_or(sum),
        )
    }
    pub(crate) fn guild_duel_monster(&self, target: &str) -> Option<Monster> {
        let g = self
            .my_guild()
            .filter(|g| g.id == target && g.focus != "artisan")?;
        Some(self.guild_opponent(g, &g.leader, false, 1.))
    }
    pub(crate) fn guild_opponent(
        &self,
        g: &Guild,
        name: &str,
        rival: bool,
        factor: f64,
    ) -> Monster {
        let cl = f64::from(self.combat_level());
        let t = g.tier as f64;
        let f = self.monster_multiplier() * factor;
        let skill = ((2. + cl * 0.7) * (1. + t * 0.04)).round();
        let hp = ((8. + cl * 1.6) * (2.4 + t * 0.4)).round();
        let hit = ((1. + cl * 0.12) * (1.1 + t * 0.06)).round().max(2.);
        Monster {
            id: if rival { "guild_rival" } else { "guild_leader" }.into(),
            name: name.into(),
            icon: if rival {
                "hooded-figure"
            } else {
                "crowned-skull"
            }
            .into(),
            hp: (hp * f).round(),
            att: (skill * f).round(),
            def: (skill * f).round(),
            max_hit: (hit * f).round().max(1.),
            speed: 2.4,
            gold: [0, 0],
            drops: vec![],
            weak: None,
            respawn: Some(0.),
            req_quest: None,
            slayer: None,
            boss: true,
        }
    }
    pub(crate) fn guild_duel_moves(&self) -> &'static [String] {
        let r = &DATA.guild_leadership;
        self.my_guild()
            .and_then(|g| r.moves.get(&g.focus))
            .unwrap_or(&r.moves["open"])
    }
    pub(crate) fn guild_duel_win(&mut self, draw: &mut impl Draw) {
        let Some(g) = self.my_guild().cloned() else {
            return;
        };
        let h = &mut self.guilds.leadership;
        h.leader = Some(g.id.clone());
        h.challenge = None;
        h.led.insert(g.id.clone(), self.calendar.at);
        h.halls
            .entry(g.id.clone())
            .or_insert_with(|| crate::guild_hall::Hall::new(self.calendar.at));
        self.add_item("guild_mantle", 1);
        self.guild_leader_falls(&g, draw);
        self.notice = format!("You now lead {}.", g.name());
    }
    pub(crate) fn guild_duel_loss(&mut self) {
        if let Some(c) = self.guilds.leadership.challenge.as_mut() {
            c.retry_at = self.calendar.at + DATA.guild_leadership.retry;
            c.forge = None;
        }
        self.notice = "The guild leader retains the seat. Try again tomorrow.".into();
    }
    fn guild_leader_falls(&mut self, g: &Guild, draw: &mut impl Draw) {
        let r = &DATA.guild_leadership;
        if self.guilds.leadership.fallen.contains_key(&g.id) {
            return;
        }
        let hash = world_hash(&format!("{}|nature", g.seed)) as usize;
        let nature = &r.natures[hash % r.natures.len()];
        let mut roll = draw.unit();
        let fate = r.fate_odds[nature]
            .iter()
            .find_map(|(f, &w)| {
                let yes = roll < w;
                roll -= w;
                yes.then_some(f.as_str())
            })
            .unwrap_or("stay");
        let return_at = if fate == "rival" {
            let [low, high] = r.fallen_return;
            Some(self.calendar.at + ((low + draw.unit() * (high - low)) * 86_400_000.) as i64)
        } else {
            None
        };
        let joined = if fate == "defect" {
            let others = self
                .guilds
                .list
                .iter()
                .filter(|x| x.id != g.id)
                .collect::<Vec<_>>();
            Some(others[index(draw, others.len())].id.clone())
        } else {
            None
        };
        self.guilds.leadership.fallen.insert(
            g.id.clone(),
            Fallen {
                name: g.leader.clone(),
                role: g.leader_role.clone(),
                nature: nature.clone(),
                fate: fate.into(),
                at: self.calendar.at,
                return_at,
                joined,
                hired: false,
                returned: false,
            },
        );
    }
    pub(crate) fn guild_retire(&mut self, id: &str) -> Result<(), String> {
        let g = self
            .my_guild()
            .filter(|g| g.id == id && self.can_retire())
            .ok_or("You cannot retire with honours yet.")?;
        let mut perk = self.guild_perk_at(g, DATA.guilds.ranks.len() - 1);
        for value in perk.values_mut() {
            *value = (*value * DATA.guild_leadership.seal_share * 1000.).round() / 1000.;
        }
        let tier = g.tier;
        let h = &mut self.guilds.leadership;
        if !h.seals.contains_key(id) {
            h.seals.insert(
                id.into(),
                Seal {
                    at: self.calendar.at,
                    perk,
                    tier,
                },
            );
            self.guilds.rep.insert(id.into(), 0);
        }
        h.leader = None;
        h.challenge = None;
        self.clear_membership(None);
        Ok(())
    }
    pub(crate) fn tick_guild_forge(&mut self, draw: &mut impl Draw) {
        let Some(f) = self
            .guilds
            .leadership
            .challenge
            .as_ref()
            .and_then(|c| c.forge.as_ref())
        else {
            return;
        };
        if self.guild_progress(&f.task) >= f.task.target {
            self.guild_duel_win(draw);
        } else if self.calendar.at >= f.until {
            self.guild_duel_loss();
        }
    }
    pub(crate) fn leadership_command(
        &mut self,
        order: LeadershipCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        let r = &DATA.guild_leadership;
        match order {
            LeadershipCommand::Challenge => {
                let g = self
                    .my_guild()
                    .filter(|_| self.can_challenge())
                    .cloned()
                    .ok_or("The leadership challenge is unavailable.")?;
                let mut rng = WorldDraw::new(g.seed + self.calendar.at);
                let pool = g.enigma_pool();
                let rule = pool[g.seed as usize % pool.len()];
                let seed = (rng.unit() * 1_000_000_000.) as i64;
                let suspects = self
                    .guild_roster(&g)
                    .into_iter()
                    .filter(|m| !m.hero)
                    .map(|m| m.name)
                    .collect();
                let mut puzzle = self.guild_puzzle(rule, 2, seed, &mut rng, suspects)?;
                let asks = g
                    .asks()
                    .into_iter()
                    .filter(|s| !s.starts_with("deliver") && *s != "gold")
                    .collect::<Vec<_>>();
                let task = self.make_guild_task(
                    asks[index(&mut rng, asks.len())],
                    r.challenge_minutes[g.tier],
                    &mut rng,
                );
                puzzle.id = self.next_guild_id();
                self.guilds.leadership.challenge = Some(Challenge {
                    guild: g.id,
                    puzzle,
                    task,
                    solved: false,
                    retry_at: 0,
                    forge: None,
                });
            }
            LeadershipCommand::Abandon { id } => {
                if self
                    .guilds
                    .leadership
                    .challenge
                    .as_ref()
                    .is_none_or(|c| c.puzzle.id != id)
                {
                    return Err("That challenge changed.".into());
                }
                self.guilds.leadership.challenge = None;
                if matches!(&self.activity, Some(Activity::Combat(f)) if f.kind == FightKind::GuildDuel)
                {
                    self.activity = None;
                }
            }
            LeadershipCommand::Retire { id } => self.guild_retire(&id)?,
            LeadershipCommand::Rejoin { id } => {
                if self.guild(&id).is_none() || !self.can_rejoin(&id) {
                    return Err("You can't rejoin this guild right now.".into());
                }
                self.guilds
                    .rep
                    .entry(id.clone())
                    .and_modify(|n| *n = (*n).max(r.rejoin_rep))
                    .or_insert(r.rejoin_rep);
                self.guilds.member = Some(id);
                self.guilds.joined = self.calendar.at;
                self.guilds.contracts.clear();
                self.guilds.period = None;
                self.ensure_contracts();
            }
            LeadershipCommand::Forge { id } => {
                let g = self
                    .my_guild()
                    .filter(|g| g.focus == "artisan" && self.guild_duel_open())
                    .ok_or("The forge duel isn't ready.")?;
                if self
                    .guilds
                    .leadership
                    .challenge
                    .as_ref()
                    .is_none_or(|c| c.puzzle.id != id)
                {
                    return Err("That challenge changed.".into());
                }
                let best = g
                    .asks()
                    .into_iter()
                    .filter_map(|s| s.strip_prefix("xp:"))
                    .rev()
                    .max_by_key(|skill| self.level(skill))
                    .unwrap_or("smithing");
                let task = self.make_guild_task(&format!("xp:{best}"), r.forge_minutes, draw);
                self.guilds
                    .leadership
                    .challenge
                    .as_mut()
                    .expect("forge challenge")
                    .forge = Some(ForgeDuel {
                    task,
                    until: self.calendar.at + r.forge_limit,
                });
            }
            LeadershipCommand::Hire { id } => {
                let cost = self.merc_hire_cost() * 2;
                let fallen = self
                    .guilds
                    .leadership
                    .fallen
                    .get_mut(&id)
                    .filter(|f| f.fate == "mercenary" && !f.hired && self.gold >= cost as f64)
                    .ok_or("This mercenary is unavailable.")?;
                let name = fallen.name.clone();
                let role = r
                    .fallen_merc
                    .get(&fallen.role)
                    .map_or_else(|| "squire".into(), String::clone);
                self.gold -= cost as f64;
                fallen.hired = true;
                let member = format!("fallen:{id}");
                self.company.members.push(Merc {
                    id: member.clone(),
                    name,
                    role,
                    level: 20,
                    feminine: false,
                    xp: 0,
                    trust: 0,
                    hurt_until: 0,
                    quest_count: 0,
                    quest_done: false,
                    home_trust: 0.,
                    home_xp: 0.,
                });
                if self.company.party.len() < DATA.company.party_slots {
                    self.company.party.push(member);
                }
            }
        }
        Ok(())
    }
}
