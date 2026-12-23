use crate::{
    Draw, Fight, Player,
    catalog::{DATA, Mods, Monster},
    get,
    tavern::{CrewRef, roll_name},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyRules {
    pub roles: Vec<MercRole>,
    pub party_slots: usize,
    pub swing: f64,
    pub hurt_time: i64,
    pub uniques: BTreeMap<String, Unique>,
}
#[derive(Deserialize)]
pub struct MercRole {
    pub id: String,
    pub icon: String,
    pub tint: String,
    pub name: String,
    pub desc: String,
    #[serde(flatten)]
    pub stats: Mods,
}
#[derive(Deserialize)]
pub struct Unique {
    pub name: String,
    pub title: String,
    pub bio: String,
    pub hint: String,
    pub role: String,
    pub home: String,
    pub icon: String,
    pub tint: String,
    pub unlock: MercUnlock,
    pub boost: Mods,
    pub perk: Mods,
    pub quest: MercQuest,
}
#[derive(Deserialize)]
pub struct MercUnlock {
    pub chapter: Option<String>,
    pub affairs: Option<u64>,
}
#[derive(Deserialize)]
pub struct MercQuest {
    pub kill: Option<String>,
    pub affairs: Option<u64>,
    pub n: u64,
    pub boost: Mods,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Company {
    pub members: Vec<Merc>,
    pub party: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Merc {
    pub id: String,
    pub role: String,
    pub name: String,
    pub feminine: bool,
    pub level: u32,
    pub xp: u64,
    pub trust: u32,
    pub hurt_until: i64,
    pub quest_count: u64,
    pub quest_done: bool,
    #[serde(default)]
    pub home_trust: f64,
    #[serde(default)]
    pub home_xp: f64,
}
impl Merc {
    pub fn role(&self) -> &'static MercRole {
        DATA.company
            .roles
            .iter()
            .find(|r| r.id == self.role)
            .expect("known trade")
    }
    pub fn unique(&self) -> Option<&'static Unique> {
        DATA.company.uniques.get(&self.id)
    }
    pub fn wage(&self) -> u64 {
        20 + u64::from(self.level) * 8
    }
    pub fn xp_needed(&self) -> u64 {
        40 * u64::from(self.level)
    }
    pub fn gain_xp(&mut self, xp: u64) {
        if self.level == 99 {
            return;
        }
        self.xp += xp;
        while self.level < 99 && self.xp >= self.xp_needed() {
            self.xp -= self.xp_needed();
            self.level += 1;
        }
    }
    fn stat(&self, k: &str) -> f64 {
        self.unique()
            .and_then(|u| {
                (if self.quest_done {
                    u.quest.boost.get(k)
                } else {
                    None
                })
                .or_else(|| u.boost.get(k))
            })
            .copied()
            .unwrap_or_else(|| get(&self.role().stats, k))
    }
    pub fn power(&self, combat_level: u32) -> f64 {
        (0.4 + 0.6 * (f64::from(self.level) / f64::from(combat_level.max(1))).min(1.))
            * if self.trust >= 50 { 1.1 } else { 1. }
    }
}
impl Company {
    pub fn member(&self, id: &str) -> Option<&Merc> {
        self.members.iter().find(|m| m.id == id)
    }
    pub(crate) fn member_mut(&mut self, id: &str) -> Option<&mut Merc> {
        self.members.iter_mut().find(|m| m.id == id)
    }
    pub(crate) fn modifier(&self, key: &str) -> f64 {
        self.members
            .iter()
            .filter_map(Merc::unique)
            .map(|m| get(&m.perk, key))
            .sum()
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum CompanyCommand {
    Hire { role: String },
    Recruit { id: String },
    Dismiss { id: String },
    ToggleParty { id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MercAvailability {
    Ready,
    Recovering { milliseconds: i64 },
    OnExpedition,
}

impl Player {
    pub fn combat_level(&self) -> u32 {
        let l = |id| f64::from(self.level(id));
        let base = 0.25 * (l("defense") + l("hitpoints"));
        let melee = 0.325 * (l("attack") + l("strength"));
        let ranged = 0.325 * (l("ranged") * 1.5).floor();
        let magic = 0.325 * (l("magic") * 1.5).floor();
        (base + melee.max(ranged).max(magic)).floor() as u32
    }
    pub fn merc_hire_cost(&self) -> u64 {
        500 + 200 * u64::from(self.combat_level())
    }
    pub fn can_recruit(&self, id: &str) -> bool {
        self.company.member(id).is_none()
            && DATA.company.uniques.get(id).is_some_and(|u| {
                if let Some(chapter) = &u.unlock.chapter {
                    self.chapter_unlocked(chapter)
                } else {
                    u.unlock
                        .affairs
                        .is_some_and(|required| self.guilds.affairs_done >= required)
                }
            })
    }
    pub fn party_slots(&self) -> usize {
        DATA.company.party_slots + self.aether_modifier("partySlots") as usize
    }

    pub fn merc_availability(&self, merc: &Merc) -> MercAvailability {
        if self.tavern.trips.iter().any(|trip| {
            trip.crew
                .iter()
                .any(|hand| matches!(hand, CrewRef::Company(id) if id == &merc.id))
        }) {
            MercAvailability::OnExpedition
        } else if merc.hurt_until > self.calendar.at {
            MercAvailability::Recovering {
                milliseconds: merc.hurt_until.saturating_sub(self.calendar.at),
            }
        } else {
            MercAvailability::Ready
        }
    }
    pub(crate) fn company_command(
        &mut self,
        op: CompanyCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match op {
            CompanyCommand::Hire { role } => {
                let fee = self.merc_hire_cost() as f64;
                if self.gold < fee
                    || self.company.member(&role).is_some()
                    || !DATA.company.roles.iter().any(|r| r.id == role)
                {
                    return Err("You can't hire that companion.".into());
                }
                let feminine = draw.unit() < 0.5;
                let mut name = roll_name(draw, feminine);
                for _ in 0..32 {
                    if !self.company.members.iter().any(|m| m.name == name) {
                        break;
                    }
                    name = roll_name(draw, feminine);
                }
                if self.company.members.iter().any(|m| m.name == name) {
                    name = format!("{name} ({role})");
                }
                self.gold -= fee;
                if self.company.party.len() < self.party_slots() {
                    self.company.party.push(role.clone());
                }
                self.company.members.push(Merc {
                    id: role.clone(),
                    role,
                    name,
                    feminine,
                    level: 1,
                    xp: 0,
                    trust: 0,
                    hurt_until: 0,
                    quest_count: 0,
                    quest_done: false,
                    home_trust: 0.,
                    home_xp: 0.,
                });
            }
            CompanyCommand::Recruit { id } => {
                if !self.can_recruit(&id) {
                    return Err("That companion is not ready to join.".into());
                }
                let u = &DATA.company.uniques[&id];
                if self.company.party.len() < self.party_slots() {
                    self.company.party.push(id.clone());
                }
                self.company.members.push(Merc {
                    id,
                    role: u.role.clone(),
                    name: u.name.clone(),
                    feminine: false,
                    level: 1,
                    xp: 0,
                    trust: 0,
                    hurt_until: 0,
                    quest_count: 0,
                    quest_done: false,
                    home_trust: 0.,
                    home_xp: 0.,
                });
            }
            CompanyCommand::Dismiss { id } => {
                self.drop_hand(&CrewRef::Company(id.clone()));
                self.company.members.retain(|m| m.id != id);
                self.company.party.retain(|p| p != &id);
            }
            CompanyCommand::ToggleParty { id } => {
                if let Some(i) = self.company.party.iter().position(|p| p == &id) {
                    self.company.party.remove(i);
                } else if self.company.member(&id).is_some()
                    && self.company.party.len() < self.party_slots()
                {
                    self.company.party.push(id);
                } else {
                    return Err("The party is full or that companion is unavailable.".into());
                }
            }
        }
        Ok(())
    }
    pub fn selected_party(&self) -> impl Iterator<Item = &Merc> {
        self.company
            .party
            .iter()
            .filter_map(|id| self.company.member(id))
    }
    pub fn party_ready(&self) -> impl Iterator<Item = &Merc> {
        self.selected_party()
            .filter(|m| self.merc_availability(m) == MercAvailability::Ready)
    }
    pub fn party_wages(&self) -> u64 {
        self.party_ready().map(Merc::wage).sum()
    }
    pub(crate) fn bring_party(&mut self, fight: &mut Fight) {
        let cost = self.party_wages() as f64;
        if self.gold < cost {
            self.announce(
                crate::alerts::AlertKind::Warning,
                "two-coins",
                format!("The party stayed behind. Wages cost {cost:.0} gold."),
            );
            return;
        }
        fight.party = self.party_ready().map(|m| m.id.clone()).collect();
        self.gold -= cost;
    }
    pub fn fight_party<'a>(&'a self, f: &'a Fight) -> impl Iterator<Item = &'a Merc> {
        f.party.iter().filter_map(|id| self.company.member(id))
    }
    pub(crate) fn hero_draw_share(&self, f: &Fight) -> f64 {
        1. / (1. + self.fight_party(f).map(|m| m.stat("draw")).sum::<f64>())
    }
    pub(crate) fn party_guard(&self, f: &Fight) -> f64 {
        self.fight_party(f)
            .fold(0_f64, |best, m| best.max(m.stat("guard")))
    }
    pub(crate) fn company_tick(
        &mut self,
        f: &mut Fight,
        dt: f64,
        max_hit: f64,
        draw: &mut impl Draw,
    ) {
        if f.party.iter().all(|id| self.company.member(id).is_none()) {
            return;
        }
        if f.charge
            .as_ref()
            .is_some_and(|c| DATA.moves[&c.id].cut && !c.archer_checked)
        {
            let archer = self
                .fight_party(f)
                .find(|m| m.stat("interrupt") > 0.)
                .map(|m| m.stat("interrupt"));
            if archer.is_some_and(|chance| draw.unit() < chance) {
                f.charge = None;
            } else if let Some(charge) = &mut f.charge {
                charge.archer_checked = true;
            }
        }
        let cleanse = self
            .fight_party(f)
            .map(|m| m.stat("cleanse"))
            .find(|every| *every > 0.);
        if let Some(every) = cleanse {
            f.cleanse_timer += dt;
            if f.cleanse_timer >= every
                && let Some(id) = ["bleed", "poison", "burn"]
                    .into_iter()
                    .find(|id| f.player_status.contains_key(*id))
            {
                f.cleanse_timer = 0.;
                f.player_status.shift_remove(id);
            }
        }
        f.merc_timer += dt;
        if f.merc_timer < DATA.company.swing {
            return;
        }
        f.merc_timer -= DATA.company.swing;
        let level = self.combat_level();
        let max_hp = self.max_hp();
        let mut hp = self.hp;
        let (mut damage, mut breaking) = (0., 0.);
        for m in self.fight_party(f) {
            let power = m.power(level);
            if m.stat("heal") > 0. && hp < max_hp {
                hp = max_hp.min(hp + (max_hp * m.stat("heal") * power).round().max(1.));
            }
            if draw.unit() >= 0.8 {
                continue;
            }
            let blow =
                draw.integer([1, (max_hit * m.stat("dmg") * power).round().max(1.) as u64]) as f64;
            damage += blow;
            breaking += blow * m.stat("breaker").max(1.);
        }
        self.hp = hp;
        let dealt = self.damage_to_enemy(f, damage, None);
        self.book_attack(f, dealt);
        if let Some(charge) = &mut f.charge {
            charge.damage += breaking;
        }
    }
    pub(crate) fn company_kill(&mut self, fight: &Fight, m: &Monster, hp: f64) {
        let xp = (0.25 * (m.def + hp) + 0.65 * m.att).round().max(1.) as u64;
        for id in &fight.party {
            if let Some(member) = self.company.member_mut(id) {
                member.trust = (member.trust + if m.boss { 3 } else { 1 }).min(100);
                if member.trust == 100
                    && !member.quest_done
                    && let Some(q) = member
                        .unique()
                        .map(|u| &u.quest)
                        .filter(|q| q.kill.as_ref() == Some(&m.id))
                {
                    member.quest_count += 1;
                    member.quest_done = member.quest_count >= q.n;
                }
                member.gain_xp(xp);
            }
        }
    }
    pub(crate) fn company_fall(&mut self, f: &Fight) {
        for id in &f.party {
            if let Some(m) = self.company.member_mut(id) {
                m.hurt_until = self.calendar.at + DATA.company.hurt_time;
            }
        }
    }
}
