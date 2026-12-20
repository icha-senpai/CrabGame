use crate::{
    Draw, Player,
    catalog::{DATA, Mods, Stock},
    get,
    guilds::{Guild, world_hash},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const HOUR: i64 = 3_600_000;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub rooms: Vec<Room>,
    pub costs: BTreeMap<String, Vec<Cost>>,
    pub store_hours: f64,
    pub workshop_rate: Mods,
    pub member_max: u64,
    pub hours: Vec<u64>,
    pub share: f64,
    pub haul: Haul,
    pub traits: BTreeMap<String, Mods>,
    pub trait_ids: Vec<String>,
    pub tier_up: Vec<u64>,
    pub renown: Renown,
    pub workshop: BTreeMap<String, Levels<String>>,
    pub jobs: BTreeMap<String, Levels<BaseJob>>,
}
#[derive(Deserialize)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub effects: Vec<RoomEffect>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RoomEffect {
    pub gold: f64,
    pub marks: f64,
    pub pay: f64,
    pub slots: usize,
    pub sooner: f64,
    pub reward: f64,
    pub free_hint: bool,
    pub per_hour: f64,
    pub members: usize,
    pub xp: f64,
    pub room: usize,
    pub each: f64,
}
#[derive(Deserialize)]
pub struct Cost {
    pub gold: u64,
    pub marks: u64,
    pub items: Stock,
}
#[derive(Deserialize)]
pub struct Haul {
    pub chance: f64,
    pub mult: u64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Renown {
    pub job_hour: u64,
    pub room_level: u64,
    pub rival_won: u64,
    pub rival_lost: u64,
}
#[derive(Deserialize)]
pub struct Levels<T> {
    pub skill: Option<String>,
    pub levels: Vec<Level<T>>,
}
#[derive(Deserialize)]
pub struct Level<T> {
    pub level: u32,
    pub value: T,
}
#[derive(Deserialize)]
pub struct BaseJob {
    pub gold: f64,
    pub items: Stock,
    pub rare: Option<Rare>,
}
#[derive(Clone, Deserialize)]
pub struct Rare {
    pub item: String,
    pub chance: f64,
}
pub struct Preview {
    pub gold: u64,
    pub items: Stock,
    pub rare: Option<Rare>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hall {
    pub rooms: BTreeMap<String, usize>,
    pub members: Vec<HallMember>,
    pub renown: u64,
    pub tier_ups: u64,
    pub treasury_at: i64,
    pub workshop_at: i64,
    pub jobs_done: u64,
    #[serde(default)]
    pub rival: Option<crate::guild_league::Rival>,
    #[serde(default)]
    pub next_rival: Option<i64>,
    #[serde(default)]
    pub defended: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HallMember {
    pub name: String,
    pub role: String,
    pub level: u64,
    pub xp: u64,
    pub knack: String,
    pub job: Option<Job>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub hours: u64,
    pub start: i64,
    pub end: i64,
}
pub struct Candidate {
    pub name: String,
    pub role: String,
    pub level: u32,
    pub former: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum HallCommand {
    Build { id: String, level: usize },
    Treasury,
    Workshop,
    Recruit { name: String },
    Dismiss { name: String },
    Send { name: String, hours: u64 },
    Claim { name: String, start: i64 },
    ClaimAll,
}
impl Hall {
    pub fn new(at: i64) -> Self {
        Self {
            rooms: BTreeMap::new(),
            members: Vec::new(),
            renown: 0,
            tier_ups: 0,
            treasury_at: at,
            workshop_at: at,
            jobs_done: 0,
            rival: None,
            next_rival: None,
            defended: 0,
        }
    }
}
impl Player {
    pub fn hall(&self) -> Option<&Hall> {
        let g = self.my_guild().filter(|g| self.leads_guild(&g.id))?;
        self.guilds.leadership.halls.get(&g.id)
    }
    pub fn hall_level(&self, id: &str) -> usize {
        self.hall()
            .and_then(|h| h.rooms.get(id).copied())
            .unwrap_or(0)
    }
    pub fn hall_effect(&self, id: &str) -> &'static RoomEffect {
        let r = DATA
            .hall
            .rooms
            .iter()
            .find(|r| r.id == id)
            .expect("hall room");
        &r.effects[self.hall_level(id)]
    }
    pub fn hall_cost(&self, id: &str) -> Option<&'static Cost> {
        let g = self.my_guild().filter(|g| self.leads_guild(&g.id))?;
        DATA.hall.costs[line(g)].get(self.hall_level(id))
    }
    pub fn hall_can_pay(&self, c: &Cost) -> bool {
        self.gold >= c.gold as f64 && self.guilds.marks >= c.marks && self.holds(&c.items)
    }
    pub(crate) fn hall_modifier(&self, key: &str) -> f64 {
        if self.hall().is_none() || !matches!(key, "xp" | "gold") {
            return 0.;
        }
        let effect = self.hall_effect("banners");
        self.guilds.leadership.seals.len().min(effect.room) as f64 * effect.each
    }
    pub(crate) fn add_hall_renown(&mut self, value: u64) {
        let Some(g) = self
            .guilds
            .leadership
            .leader
            .as_ref()
            .filter(|id| Some(*id) == self.guilds.member.as_ref())
        else {
            return;
        };
        let Some(h) = self.guilds.leadership.halls.get_mut(g) else {
            return;
        };
        h.renown += value;
        let Some(g) = self.guilds.list.iter_mut().find(|guild| &guild.id == g) else {
            return;
        };
        while DATA
            .hall
            .tier_up
            .get(g.tier)
            .is_some_and(|&need| h.renown >= need)
        {
            g.tier += 1;
            h.tier_ups += 1;
        }
    }
    pub fn hall_treasury(&self) -> (u64, u64) {
        let Some(h) = self.hall() else {
            return (0, 0);
        };
        let e = self.hall_effect("treasury");
        let hours = stored(h.treasury_at, self.calendar.at);
        (
            ((e.gold * (1. + f64::from(self.hero_level()) / 25.)).round() * hours).floor() as u64,
            (e.marks * hours).floor() as u64,
        )
    }
    pub fn hall_workshop(&self) -> Option<(&'static str, u64)> {
        let (g, h) = self.my_guild().zip(self.hall())?;
        let line = line(g);
        let item = pick_level(self, &DATA.hall.workshop[line]);
        let rate = DATA.hall.workshop_rate.get(line).copied().unwrap_or(1.);
        let qty = (rate
            * self.hall_effect("workshop").per_hour
            * stored(h.workshop_at, self.calendar.at))
        .floor() as u64;
        Some((item, qty))
    }
    pub fn hall_candidates(&self) -> Vec<Candidate> {
        let Some((g, h)) = self.my_guild().zip(self.hall()) else {
            return vec![];
        };
        let available = |name: &str| !h.members.iter().any(|m| m.name == name);
        let former = self
            .guilds
            .leadership
            .fallen
            .get(&g.id)
            .filter(|f| f.fate == "stay" && available(&f.name))
            .map(|f| Candidate {
                name: f.name.clone(),
                role: f.role.clone(),
                level: 60,
                former: true,
            });
        former
            .into_iter()
            .chain(
                self.founding_roster(g, usize::MAX)
                    .into_iter()
                    .filter(|m| !m.leader && available(&m.name))
                    .take(8)
                    .map(|m| Candidate {
                        name: m.name,
                        role: m.role,
                        level: m.level,
                        former: false,
                    }),
            )
            .collect()
    }
    pub fn hall_preview(&self, m: &HallMember, hours: u64) -> Preview {
        let r = &DATA.hall;
        let role = if r.jobs.contains_key(&m.role) {
            m.role.as_str()
        } else {
            "open"
        };
        let base = pick_level(self, &r.jobs[role]);
        let mods = &r.traits[&m.knack];
        let f = hours as f64
            * (1. + 0.04 * (m.level - 1) as f64)
            * (1. + get(mods, "yield"))
            * (1. - r.share - get(mods, "share"));
        Preview {
            gold: (base.gold * f * (1. + get(mods, "gold"))).round() as u64,
            items: base
                .items
                .iter()
                .map(|(id, &n)| (id.clone(), (n as f64 * f).round().max(1.) as u64))
                .collect(),
            rare: base.rare.as_ref().map(|r| Rare {
                item: r.item.clone(),
                chance: (r.chance * hours as f64).min(1.),
            }),
        }
    }
    fn collect_hall_treasury(&mut self, id: &str) {
        let (gold, marks) = self.hall_treasury();
        self.add_gold(gold as f64 * self.gold_multiplier());
        self.guilds.marks += marks;
        self.guilds
            .leadership
            .halls
            .get_mut(id)
            .expect("led hall")
            .treasury_at = self.calendar.at;
    }
    fn collect_hall_workshop(&mut self, id: &str) {
        if let Some((item, n)) = self.hall_workshop() {
            self.add_item(item, n);
        }
        self.guilds
            .leadership
            .halls
            .get_mut(id)
            .expect("led hall")
            .workshop_at = self.calendar.at;
    }
    fn collect_hall_job(
        &mut self,
        id: &str,
        name: &str,
        start: i64,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        let h = &self.guilds.leadership.halls[id];
        let m = h
            .members
            .iter()
            .find(|m| m.name == name)
            .ok_or("That member isn't in the hall.")?;
        let job = m
            .job
            .as_ref()
            .filter(|j| j.start == start && self.calendar.at >= j.end)
            .ok_or("That job hasn't finished.")?;
        let hours = job.hours;
        let preview = self.hall_preview(m, hours);
        let r = &DATA.hall;
        let mods = &r.traits[&m.knack];
        let mult = if draw.unit() < r.haul.chance + get(mods, "haul") {
            r.haul.mult
        } else {
            1
        };
        let xp =
            (hours as f64 * 10. * (1. + self.hall_effect("barracks").xp) * (1. + get(mods, "xp")))
                .round() as u64;
        self.add_gold((preview.gold * mult) as f64 * self.gold_multiplier());
        for (id, n) in preview.items {
            self.add_item(&id, n * mult);
        }
        if let Some(rare) = preview.rare
            && draw.unit() < rare.chance
        {
            self.add_item(&rare.item, 1);
        }
        let h = self.guilds.leadership.halls.get_mut(id).expect("led hall");
        let m = h
            .members
            .iter_mut()
            .find(|m| m.name == name)
            .expect("hall member");
        m.xp += xp;
        while m.level < r.member_max && m.xp >= 10 * m.level {
            m.xp -= 10 * m.level;
            m.level += 1;
        }
        if m.level >= r.member_max {
            m.xp = 0;
        }
        m.job = None;
        h.jobs_done += 1;
        self.add_hall_renown(r.renown.job_hour * hours);
        self.notice = format!(
            "{name} is back{}.",
            if mult > 1 { " with a great haul" } else { "" }
        );
        Ok(())
    }
    pub(crate) fn hall_command(
        &mut self,
        c: HallCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        const CLOSED: &str = "That hall action isn't available.";
        let id = self
            .my_guild()
            .filter(|g| self.leads_guild(&g.id))
            .map(|g| g.id.clone())
            .ok_or(CLOSED)?;
        self.guilds
            .leadership
            .halls
            .entry(id.clone())
            .or_insert_with(|| Hall::new(self.calendar.at));
        match c {
            HallCommand::Build { id: room, level } => {
                if !DATA.hall.rooms.iter().any(|r| r.id == room) || self.hall_level(&room) != level
                {
                    return Err(CLOSED.into());
                }
                let cost = self
                    .hall_cost(&room)
                    .filter(|c| self.hall_can_pay(c))
                    .ok_or("You need more materials or the room is fully built.")?;
                if room == "workshop" {
                    self.collect_hall_workshop(&id);
                }
                if room == "treasury" {
                    self.collect_hall_treasury(&id);
                }
                self.gold -= cost.gold as f64;
                self.guilds.marks -= cost.marks;
                for (item, &n) in &cost.items {
                    self.remove_item(item, n);
                }
                self.guilds
                    .leadership
                    .halls
                    .get_mut(&id)
                    .expect("led hall")
                    .rooms
                    .insert(room, level + 1);
                self.add_hall_renown(DATA.hall.renown.room_level * (level + 1) as u64);
            }
            HallCommand::Treasury => self.collect_hall_treasury(&id),
            HallCommand::Workshop => self.collect_hall_workshop(&id),
            HallCommand::Recruit { name } => {
                if self.guilds.leadership.halls[&id].members.len()
                    >= self.hall_effect("barracks").members
                {
                    return Err("The barracks are full.".into());
                }
                let c = self
                    .hall_candidates()
                    .into_iter()
                    .find(|m| m.name == name)
                    .ok_or(CLOSED)?;
                let r = &DATA.hall;
                let knack = if c.former {
                    "former_leader".into()
                } else {
                    r.trait_ids[world_hash(&name) as usize % r.trait_ids.len()].clone()
                };
                let level = if c.former {
                    20
                } else {
                    (f64::from(c.level) / 4.)
                        .round()
                        .clamp(1., r.member_max as f64) as u64
                };
                self.guilds
                    .leadership
                    .halls
                    .get_mut(&id)
                    .expect("led hall")
                    .members
                    .push(HallMember {
                        name,
                        role: c.role,
                        level,
                        xp: 0,
                        knack,
                        job: None,
                    });
            }
            HallCommand::Dismiss { name } => {
                let h = self.guilds.leadership.halls.get_mut(&id).expect("led hall");
                let i = h
                    .members
                    .iter()
                    .position(|m| m.name == name && m.job.is_none())
                    .ok_or(CLOSED)?;
                h.members.remove(i);
            }
            HallCommand::Send { name, hours } => {
                if !DATA.hall.hours.contains(&hours) {
                    return Err(CLOSED.into());
                }
                let h = self.guilds.leadership.halls.get_mut(&id).expect("led hall");
                let m = h
                    .members
                    .iter_mut()
                    .find(|m| m.name == name && m.job.is_none())
                    .ok_or(CLOSED)?;
                let start = self.calendar.at;
                m.job = Some(Job {
                    hours,
                    start,
                    end: start + hours as i64 * HOUR,
                });
            }
            HallCommand::Claim { name, start } => self.collect_hall_job(&id, &name, start, draw)?,
            HallCommand::ClaimAll => {
                let due = self.guilds.leadership.halls[&id]
                    .members
                    .iter()
                    .filter_map(|m| {
                        m.job
                            .as_ref()
                            .filter(|j| j.end <= self.calendar.at)
                            .map(|j| (m.name.clone(), j.start))
                    })
                    .collect::<Vec<_>>();
                for (name, start) in due {
                    self.collect_hall_job(&id, &name, start, draw)?;
                }
            }
        }
        Ok(())
    }
}
fn stored(since: i64, now: i64) -> f64 {
    ((now - since) as f64 / HOUR as f64).clamp(0., DATA.hall.store_hours)
}
fn line(g: &Guild) -> &str {
    if g.focus == "multi" { "open" } else { &g.focus }
}
fn pick_level<T>(p: &Player, rows: &'static Levels<T>) -> &'static T {
    let skill = rows.skill.as_deref().map_or(1, |id| p.level(id));
    &rows
        .levels
        .iter()
        .rev()
        .find(|l| skill >= l.level)
        .unwrap_or(&rows.levels[0])
        .value
}
