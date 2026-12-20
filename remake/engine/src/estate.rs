use crate::Draw;
use crate::{
    Activity, Player,
    calendar::Seeded,
    catalog::{DATA, Mods, Stock},
    get,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const HOUR: f64 = 3_600_000.;
pub const PRODUCING_ROOMS: [&str; 4] = ["garden", "kitchen", "library", "vault"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeRules {
    pub rooms: Vec<Room>,
    pub trophies: Vec<Trophy>,
    pub beds_per_level: usize,
    pub drill: f64,
    pub rest: f64,
    pub store_hours: f64,
}
#[derive(Deserialize)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub desc: Vec<String>,
    pub costs: Vec<Stock>,
}
#[derive(Deserialize)]
pub struct Trophy {
    pub id: String,
    pub boss: String,
    pub room: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub tint: String,
    pub kills: u64,
    pub cost: Stock,
    pub mods: Mods,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChurchRules {
    pub favour: Vec<Favour>,
    pub offerings: Vec<OfferingRule>,
    pub offering_xp: f64,
    pub blessings: Vec<Blessing>,
    pub duration: f64,
    pub prayers: Vec<Prayer>,
    pub bones: Vec<Bone>,
    pub drain: f64,
    pub grace: Vec<u64>,
    pub grace_speed: f64,
    pub graceful: Vec<Graceful>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Favour {
    pub favour: u64,
    pub duration: f64,
    pub slot: usize,
    pub discount: f64,
}
#[derive(Deserialize)]
pub struct OfferingRule {
    pub item: String,
    pub per: u64,
    pub favour: u64,
}
#[derive(Deserialize)]
pub struct Blessing {
    pub id: String,
    pub icon: String,
    pub name: String,
    pub desc: String,
    pub lvl: u32,
    pub cost: u64,
}
#[derive(Deserialize)]
pub struct Prayer {
    pub id: String,
    pub icon: String,
    pub name: String,
    pub desc: String,
    pub lvl: u32,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Bone {
    pub item: String,
    pub xp: f64,
}
#[derive(Deserialize)]
pub struct Graceful {
    pub id: String,
    pub lvl: u32,
    pub cost: u64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrestigeRules {
    pub max: u32,
    pub xp_per_level: f64,
    pub speed_per_level: f64,
    pub global_xp: f64,
    pub legacy_xp: f64,
    pub legacy_speed: f64,
}
#[derive(Deserialize)]
pub struct EquipmentSet {
    pub id: String,
    pub name: String,
    pub pieces: Vec<String>,
    pub bonuses: Vec<SetBonus>,
}
#[derive(Deserialize)]
pub struct SetBonus {
    pub n: usize,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct BuffTiming {
    pub potion: f64,
    pub elixir: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Estate {
    pub rooms: BTreeMap<String, usize>,
    pub trophies: BTreeSet<String>,
    pub work_at: BTreeMap<String, f64>,
    pub church: Church,
    pub blessings: Mods,
    pub prayer: Option<String>,
    pub prayer_timer: f64,
    pub grace: usize,
    pub prestige: BTreeMap<String, u32>,
    pub prestige_best: BTreeMap<String, u32>,
    pub elixir: f64,
    pub potion: Option<Potion>,
    pub selected_potion: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Church {
    pub favour: u64,
    pub day: String,
    pub offering: Option<Offering>,
    pub given: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offering {
    pub item: String,
    pub qty: u64,
    pub favour: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Potion {
    pub id: String,
    pub remaining: f64,
}
pub enum Production {
    Item(String),
    Xp(String),
    Gold,
}
pub struct Stored {
    pub production: Production,
    pub per_hour: f64,
    pub qty: u64,
    pub hours: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum EstateCommand {
    Build { room: String },
    Hang { id: String },
    Collect { room: Option<String> },
    Give { day: String },
    Bless { id: String },
    Consecrate,
    Prayer { id: Option<String> },
    BuyGrace,
    BuyGraceful { id: String },
    Prestige { skill: String },
    DrinkPotion { id: String },
    SelectPotion { id: Option<String> },
}

impl Player {
    pub fn room(&self, id: &str) -> usize {
        self.estate.rooms.get(id).copied().unwrap_or(0)
    }
    pub fn blessed(&self, id: &str) -> bool {
        get(&self.estate.blessings, id) > 0.
    }
    pub fn active_blessings(&self) -> usize {
        self.estate.blessings.values().filter(|n| **n > 0.).count()
    }
    pub fn favour_level(&self) -> usize {
        DATA.church
            .favour
            .iter()
            .rposition(|r| self.estate.church.favour >= r.favour)
            .unwrap_or(0)
    }
    pub fn blessing_slots(&self) -> usize {
        1 + (self.level("prayer") / 30) as usize + DATA.church.favour[self.favour_level()].slot
    }
    pub fn blessing_duration(&self) -> f64 {
        DATA.church.duration
            * (1.
                + 0.25 * self.room("chapel") as f64
                + self.modifier("blessing")
                + DATA.church.favour[self.favour_level()].duration)
    }
    pub fn blessing_cost(&self, b: &Blessing) -> u64 {
        (b.cost as f64 * (1. - DATA.church.favour[self.favour_level()].discount)).round() as u64
    }
    pub fn prestige_rank(&self, skill: &str) -> u32 {
        self.estate.prestige.get(skill).copied().unwrap_or(0)
    }
    pub fn prestige_legacy(&self, skill: &str) -> u32 {
        self.prestige_rank(skill)
            .max(self.estate.prestige_best.get(skill).copied().unwrap_or(0))
    }
    pub fn worn_set_pieces(&self, set: &EquipmentSet) -> usize {
        set.pieces
            .iter()
            .filter(|id| {
                self.equipment.values().any(|worn| {
                    DATA.item(worn)
                        .and_then(|it| it.base.as_ref())
                        .unwrap_or(worn)
                        == *id
                })
            })
            .count()
    }
    pub fn trophy_blocker(&self, t: &Trophy) -> Option<&'static str> {
        if self.estate.trophies.contains(&t.id) {
            Some("Already hung")
        } else if self.kills_by.get(&t.boss).copied().unwrap_or(0) < t.kills {
            Some("Defeat the boss more times")
        } else if self.room(&t.room) == 0 {
            Some("Build its room")
        } else if !self.can_pay(&t.cost) {
            Some("Missing materials")
        } else {
            None
        }
    }
    pub(crate) fn estate_modifier(&self, key: &str) -> f64 {
        let sets: f64 = DATA
            .sets
            .iter()
            .filter(|s| s.bonuses.iter().any(|b| b.mods.contains_key(key)))
            .map(|set| {
                let pieces = self.worn_set_pieces(set);
                set.bonuses
                    .iter()
                    .filter(|b| pieces >= b.n)
                    .map(|b| get(&b.mods, key))
                    .sum::<f64>()
            })
            .sum();
        let trophies: f64 = DATA
            .home
            .trophies
            .iter()
            .filter(|t| self.estate.trophies.contains(&t.id))
            .map(|t| get(&t.mods, key))
            .sum();
        let prayer = if self.combat_update || matches!(&self.activity, Some(Activity::Combat(_))) {
            self.estate
                .prayer
                .as_ref()
                .and_then(|id| DATA.church.prayers.iter().find(|p| &p.id == id))
                .map_or(0., |p| get(&p.mods, key))
        } else {
            0.
        };
        sets + trophies
            + prayer
            + if key == "speed" {
                DATA.church.grace_speed * self.estate.grace as f64
            } else {
                0.
            }
    }
    fn ensure_home_clocks(&mut self) {
        for room in PRODUCING_ROOMS {
            if self.room(room) > 0 {
                self.estate
                    .work_at
                    .entry(room.into())
                    .or_insert(self.calendar.at as f64);
            }
        }
    }
    pub fn home_storage(&self, room: &str) -> Option<Stored> {
        let level = self.room(room) as f64;
        let since = self.estate.work_at.get(room)?;
        let hours = ((self.calendar.at as f64 - since) / HOUR).clamp(0., DATA.home.store_hours);
        let (production, per_hour) = match room {
            "garden" => {
                let id = DATA
                    .crops_in_order
                    .iter()
                    .filter(|id| DATA.crops[*id].lvl <= self.level("farming"))
                    .rev()
                    .max_by_key(|id| DATA.items[*id].value)?;
                (Production::Item(id.clone()), level * 2.)
            }
            "kitchen" => {
                let id = DATA
                    .actions
                    .iter()
                    .filter(|a| a.skill == "cooking" && a.lvl <= self.level("cooking"))
                    .flat_map(|a| a.out.keys())
                    .filter(|id| DATA.items[*id].heal > 0)
                    .rev()
                    .max_by_key(|id| DATA.items[*id].heal)?;
                (Production::Item(id.clone()), level * 3.)
            }
            "library" => {
                let id = DATA.skills.iter().min_by(|a, b| {
                    get(&self.skill_xp, &a.id).total_cmp(&get(&self.skill_xp, &b.id))
                })?;
                let l = self.level(&id.id).min(98) as usize;
                (
                    Production::Xp(id.id.clone()),
                    (0.01 * level * (DATA.xp[l + 1] - DATA.xp[l])).round(),
                )
            }
            "vault" => (
                Production::Gold,
                (40. * level * (1. + f64::from(self.hero_level()) / 10.)).round(),
            ),
            _ => return None,
        };
        Some(Stored {
            production,
            per_hour,
            hours,
            qty: (per_hour * hours).floor() as u64,
        })
    }
    fn collect_room(&mut self, room: &str) -> bool {
        let Some(st) = self.home_storage(room).filter(|s| s.qty >= 1) else {
            return false;
        };
        match st.production {
            Production::Item(id) => self.add_item(&id, st.qty),
            Production::Xp(id) => self.add_xp(&id, st.qty as f64, false),
            Production::Gold => self.add_gold(st.qty as f64),
        }
        let now = self.calendar.at as f64;
        let prev = self
            .estate
            .work_at
            .get_mut(room)
            .expect("known storage clock");
        *prev = if st.hours >= DATA.home.store_hours {
            now
        } else {
            *prev + st.qty as f64 / st.per_hour * HOUR
        };
        true
    }
    pub fn home_beds(&self) -> usize {
        self.room("bedroom") * DATA.home.beds_per_level
    }
    pub fn home_guests(&self) -> Vec<&str> {
        self.company
            .members
            .iter()
            .filter(|m| {
                !self.company.party.contains(&m.id)
                    && !self.tavern.trips.iter().any(|t| {
                        t.crew
                            .contains(&crate::tavern::CrewRef::Company(m.id.clone()))
                    })
            })
            .take(self.home_beds())
            .map(|m| m.id.as_str())
            .collect()
    }
    pub(crate) fn update_estate(&mut self, dt: f64) {
        for left in self.estate.blessings.values_mut() {
            *left = (*left - dt).max(0.);
        }
        self.estate.elixir = (self.estate.elixir - dt).max(0.);
        if let Some(p) = &mut self.estate.potion {
            p.remaining -= dt;
            if p.remaining <= 0. {
                self.estate.potion = None;
            }
        }
    }
    pub(crate) fn tick_prayer(&mut self, dt: f64) {
        if self.estate.prayer.is_none() || !matches!(self.activity, Some(Activity::Combat(_))) {
            return;
        }
        self.estate.prayer_timer += dt;
        if self.estate.prayer_timer < DATA.church.drain {
            return;
        }
        self.estate.prayer_timer -= DATA.church.drain;
        if let Some(b) = DATA.church.bones.iter().find(|b| self.qty(&b.item) > 0) {
            self.remove_item(&b.item, 1);
            self.add_xp("prayer", b.xp, true);
        } else {
            self.estate.prayer = None;
            self.announce(
                crate::alerts::AlertKind::Warning,
                "crossed-bones",
                "Your prayer faded: no bones left.",
            );
        }
    }
    pub(crate) fn update_home_training(&mut self, dt: f64) {
        if self.company.members.is_empty() || self.home_beds() == 0 {
            return;
        }
        let ids: Vec<_> = self.home_guests().into_iter().map(str::to_owned).collect();
        let trust = (0.2 + 0.1 * self.room("kitchen") as f64) * dt / 3600.;
        let drill = DATA.home.drill * self.room("armory") as f64 * dt / 3600.;
        let rest = DATA.home.rest * self.room("bedroom") as f64 * dt * 1000.;
        for id in ids {
            let m = self.company.member_mut(&id).expect("home companion");
            if m.trust < 100 {
                m.home_trust += trust;
                let points = m.home_trust.floor();
                m.home_trust -= points;
                m.trust = (m.trust + points as u32).min(100);
            }
            if m.level < 99 {
                m.home_xp += drill * m.xp_needed() as f64;
                let xp = m.home_xp.floor();
                m.home_xp -= xp;
                m.gain_xp(xp as u64);
            }
            if m.hurt_until > self.calendar.at {
                m.hurt_until -= rest.round() as i64;
            }
        }
    }
    pub(crate) fn refresh_church(&mut self) {
        let day = self.calendar.day_key();
        if day == self.estate.church.day {
            return;
        }
        let mut random = Seeded::new(&format!("offering{day}{}", self.created_at));
        let rules = &DATA.church.offerings;
        let o = &rules[(random.unit() * rules.len() as f64) as usize];
        self.estate.church.day = day;
        self.estate.church.offering = Some(Offering {
            item: o.item.clone(),
            qty: o.per * (2 + u64::from(self.hero_level() / 15)),
            favour: o.favour,
        });
        self.estate.church.given = false;
    }
    pub(crate) fn drink_potion(&mut self, id: &str) -> Result<(), String> {
        let potion = DATA
            .item(id)
            .filter(|i| i.r#type == "potion" && self.qty(id) > 0)
            .ok_or("That potion is unavailable.")?;
        self.remove_item(id, 1);
        if potion.elixir {
            self.estate.elixir += DATA.buffs_timing.elixir;
        } else {
            self.estate.potion = Some(Potion {
                id: id.into(),
                remaining: DATA.buffs_timing.potion,
            });
        }
        Ok(())
    }
    pub(crate) fn auto_drink(&mut self) {
        if self.estate.potion.is_none()
            && let Some(potion) = self
                .estate
                .selected_potion
                .clone()
                .filter(|id| self.qty(id) > 0)
        {
            let _ = self.drink_potion(&potion);
        }
    }
    pub fn boosted(&self, id: &str) -> f64 {
        let level = f64::from(self.level(id));
        level
            + self
                .estate
                .potion
                .as_ref()
                .and_then(|p| DATA.item(&p.id)?.buff.get(id))
                .map_or(0., |b| b[0] + (level * b[1]).floor())
    }
    pub(crate) fn estate_command(&mut self, cmd: EstateCommand) -> Result<(), String> {
        match cmd {
            EstateCommand::Build { room } => {
                let level = self.room(&room);
                let cost = DATA
                    .home
                    .rooms
                    .iter()
                    .find(|r| r.id == room)
                    .and_then(|r| r.costs.get(level))
                    .filter(|c| self.can_pay(c))
                    .ok_or("That room cannot be upgraded.")?;
                self.pay(cost);
                self.estate.rooms.insert(room, level + 1);
                self.ensure_home_clocks();
                self.ensure_plots();
            }
            EstateCommand::Hang { id } => {
                let t = DATA
                    .home
                    .trophies
                    .iter()
                    .find(|t| t.id == id)
                    .ok_or("Unknown trophy.")?;
                if let Some(reason) = self.trophy_blocker(t) {
                    return Err(reason.into());
                }
                self.pay(&t.cost);
                self.estate.trophies.insert(id);
            }
            EstateCommand::Collect { room } => {
                self.ensure_home_clocks();
                if let Some(room) = room {
                    if !self.collect_room(&room) {
                        return Err("There's nothing ready in that room.".into());
                    }
                } else {
                    for room in PRODUCING_ROOMS {
                        self.collect_room(room);
                    }
                }
            }
            EstateCommand::Give { day } => {
                self.refresh_church();
                let ch = &self.estate.church;
                let o = ch
                    .offering
                    .as_ref()
                    .filter(|o| !ch.given && ch.day == day && self.qty(&o.item) >= o.qty)
                    .cloned()
                    .ok_or("Today's offering isn't available.")?;
                self.remove_item(&o.item, o.qty);
                self.estate.church.given = true;
                self.estate.church.favour += o.favour;
                self.add_xp("prayer", o.favour as f64 * DATA.church.offering_xp, true);
            }
            EstateCommand::Bless { id } => {
                let b = DATA
                    .church
                    .blessings
                    .iter()
                    .find(|b| b.id == id && self.level("prayer") >= b.lvl)
                    .ok_or("That blessing isn't unlocked.")?;
                let cost = self.blessing_cost(b) as f64;
                if self.gold < cost
                    || (!self.blessed(&id) && self.active_blessings() >= self.blessing_slots())
                {
                    return Err("Not enough gold or free blessing slots.".into());
                }
                self.gold -= cost;
                self.estate.blessings.insert(id, self.blessing_duration());
            }
            EstateCommand::Consecrate => {
                if self.qty("holy_water") == 0 || self.active_blessings() == 0 {
                    return Err("You need holy water and an active blessing.".into());
                }
                self.remove_item("holy_water", 1);
                let full = self.blessing_duration();
                for timer in self.estate.blessings.values_mut().filter(|t| **t > 0.) {
                    *timer = full;
                }
            }
            EstateCommand::Prayer { id } => {
                if id.as_ref().is_some_and(|id| {
                    !DATA
                        .church
                        .prayers
                        .iter()
                        .any(|p| &p.id == id && p.lvl <= self.level("prayer"))
                }) {
                    return Err("That prayer isn't unlocked.".into());
                }
                self.estate.prayer = id;
            }
            EstateCommand::BuyGrace => {
                let cost = DATA
                    .church
                    .grace
                    .get(self.estate.grace)
                    .filter(|&&n| self.qty("mark_of_grace") >= n)
                    .ok_or("Grace is maxed or needs more marks.")?;
                self.remove_item("mark_of_grace", *cost);
                self.estate.grace += 1;
            }
            EstateCommand::BuyGraceful { id } => {
                let g = DATA
                    .church
                    .graceful
                    .iter()
                    .find(|g| {
                        g.id == id
                            && g.lvl <= self.level("agility")
                            && self.qty("mark_of_grace") >= g.cost
                    })
                    .ok_or("The outfit piece needs more marks or Agility.")?;
                self.remove_item("mark_of_grace", g.cost);
                self.add_item(&id, 1);
            }
            EstateCommand::Prestige { skill } => {
                if self.level(&skill) < 99 || self.prestige_rank(&skill) >= DATA.prestige.max {
                    return Err("This skill cannot prestige yet.".into());
                }
                self.skill_xp.insert(
                    skill.clone(),
                    if skill == "hitpoints" {
                        DATA.xp[10]
                    } else {
                        0.
                    },
                );
                self.over_xp.remove(&skill);
                let level = self.prestige_rank(&skill) + 1;
                self.estate.prestige.insert(skill.clone(), level);
                let best = self.estate.prestige_best.entry(skill.clone()).or_default();
                *best = (*best).max(level);
                if skill == "hitpoints" {
                    self.hp = self.hp.min(self.max_hp());
                }
                if matches!(&self.activity, Some(Activity::Skill(s)) if s.skill == skill) {
                    self.activity = None;
                }
            }
            EstateCommand::DrinkPotion { id } => self.drink_potion(&id)?,
            EstateCommand::SelectPotion { id } => {
                if id.as_ref().is_some_and(|id| {
                    !DATA
                        .item(id)
                        .is_some_and(|p| p.r#type == "potion" && !p.elixir && self.qty(id) > 0)
                }) {
                    return Err("That potion can't be selected.".into());
                }
                self.estate.selected_potion = id;
            }
        }
        Ok(())
    }
}
