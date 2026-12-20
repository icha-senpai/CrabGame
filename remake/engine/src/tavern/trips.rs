use super::{WorkerStatus, guarded, pick};
use crate::{
    Draw, Player,
    catalog::{DATA, Drop, Stock},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize)]
pub struct Expedition {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub power: u32,
    pub gold: f64,
    pub loot: Vec<Drop>,
    #[serde(default)]
    pub map: bool,
}
#[derive(Deserialize)]
pub struct ExpeditionDuration {
    pub hours: u32,
    pub mult: f64,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct TripRole {
    pub chance: f64,
    pub loot: f64,
    pub rare: f64,
    pub shield: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct TripEventRule {
    pub id: String,
    pub icon: String,
    pub good: bool,
    pub chance: f64,
    pub loot: f64,
    pub gold: f64,
    pub rare: u32,
    pub xp: f64,
    pub by: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum CrewRef {
    Worker(u64),
    Company(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trip {
    pub uid: u64,
    pub destination: String,
    pub duration: usize,
    pub remaining: f64,
    pub crew: Vec<CrewRef>,
    pub repeat: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripEvent {
    pub id: String,
    pub saved: Option<CrewRef>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripReport {
    pub time: i64,
    pub destination: String,
    pub crew: Vec<String>,
    pub events: Vec<TripEvent>,
    pub ok: bool,
    pub hurt: bool,
    pub gold: u64,
    pub items: Stock,
    pub hours: u32,
}

#[derive(Default)]
struct CrewBonus {
    level: u32,
    chance: f64,
    loot: f64,
    rare: f64,
    shield: bool,
}

impl Player {
    pub fn crew_capacity(&self) -> usize {
        2 + (self.tavern.level - 1) / 2
    }
    pub fn crew_name(&self, hand: &CrewRef) -> Option<&str> {
        match hand {
            CrewRef::Worker(uid) => self.tavern.worker(*uid).map(|w| w.person.name.as_str()),
            CrewRef::Company(id) => self.company.member(id).map(|m| m.name.as_str()),
        }
    }
    fn crew_trade(&self, hand: &CrewRef) -> Option<&str> {
        match hand {
            CrewRef::Worker(uid) => self.tavern.worker(*uid).map(|w| w.person.spec.as_str()),
            CrewRef::Company(id) => self.company.member(id).map(|m| m.role.as_str()),
        }
    }
    fn hand_level(&self, hand: &CrewRef) -> u32 {
        match hand {
            CrewRef::Worker(uid) => self.tavern.worker(*uid).map_or(0, |w| w.person.level()),
            CrewRef::Company(id) => self.company.member(id).map_or(0, |m| m.level),
        }
    }
    pub fn crew_free(&self, hand: &CrewRef) -> bool {
        match hand {
            CrewRef::Worker(uid) => self.tavern.worker(*uid).is_some_and(|w| {
                w.person.spec == "adventurer" && w.injured == 0. && w.trip.is_none()
            }),
            CrewRef::Company(id) => {
                self.company
                    .member(id)
                    .is_some_and(|m| m.hurt_until <= self.calendar.at)
                    && !self.tavern.trips.iter().any(|t| t.crew.contains(hand))
            }
        }
    }
    pub fn crew_choices(&self) -> Vec<CrewRef> {
        self.tavern
            .workers
            .iter()
            .filter(|w| w.person.spec == "adventurer")
            .map(|w| CrewRef::Worker(w.person.uid))
            .chain(
                self.company
                    .members
                    .iter()
                    .map(|m| CrewRef::Company(m.id.clone())),
            )
            .collect()
    }
    pub fn best_crew(&self, destination: &Expedition) -> Vec<CrewRef> {
        let free: Vec<_> = self
            .crew_choices()
            .into_iter()
            .filter(|hand| self.crew_free(hand))
            .collect();
        let mut crew: Vec<CrewRef> = Vec::new();
        while crew.len() < self.crew_capacity() {
            let next = free
                .iter()
                .filter(|h| !crew.contains(*h))
                .rev()
                .map(|hand| {
                    let mut people = crew.clone();
                    people.push(hand.clone());
                    (
                        hand,
                        self.trip_chance(&people, destination)
                            + f64::from(self.hand_level(hand)) * 1e-6,
                    )
                })
                .max_by(|a, b| a.1.total_cmp(&b.1));
            let Some((next, _)) = next else { break };
            crew.push(next.clone());
        }
        crew
    }
    fn crew_bonus(&self, crew: &[CrewRef], destination: &Expedition) -> CrewBonus {
        let mut b = CrewBonus {
            level: crew.iter().map(|h| self.hand_level(h)).max().unwrap_or(0)
                + DATA.tavern.crew_level * crew.len().saturating_sub(1) as u32,
            ..CrewBonus::default()
        };
        for h in crew {
            if let Some(rule) = self.crew_trade(h).and_then(|r| DATA.tavern.roles.get(r)) {
                b.chance += rule.chance;
                b.loot += rule.loot;
                b.rare += rule.rare;
                b.shield |= rule.shield;
            }
            match h {
                CrewRef::Worker(uid) => {
                    if let Some(w) = self.tavern.worker(*uid) {
                        b.chance += w.person.trait_sum("expSuccess");
                        b.loot += w.person.trait_sum("expLoot");
                    }
                }
                CrewRef::Company(id) => {
                    if self
                        .company
                        .member(id)
                        .is_some_and(|m| m.unique().is_some_and(|u| u.home == destination.id))
                    {
                        b.chance += 0.1;
                        b.loot += 0.25;
                    }
                }
            }
        }
        b
    }
    pub fn trip_chance(&self, crew: &[CrewRef], destination: &Expedition) -> f64 {
        if crew.is_empty() {
            return 0.;
        }
        let b = self.crew_bonus(crew, destination);
        Self::chance(destination, &b, 0.)
    }
    fn chance(destination: &Expedition, b: &CrewBonus, extra: f64) -> f64 {
        (0.55 + (f64::from(b.level) - f64::from(destination.power)) * 0.02 + b.chance + extra)
            .clamp(0.05, 0.97)
    }
    pub fn trip_preview_gold(
        &self,
        crew: &[CrewRef],
        destination: &Expedition,
        duration: usize,
    ) -> u64 {
        let haul = 1. + DATA.tavern.crew_haul * crew.len().saturating_sub(1) as f64;
        (destination.gold * DATA.tavern.durations[duration].mult * haul).round() as u64
    }
    pub(super) fn send_trip(
        &mut self,
        crew: Vec<CrewRef>,
        destination: String,
        duration: usize,
        repeat: bool,
    ) -> Result<(), String> {
        let ex = DATA
            .tavern
            .destinations
            .iter()
            .find(|e| e.id == destination)
            .ok_or("Unknown expedition.")?;
        let dur = DATA
            .tavern
            .durations
            .get(duration)
            .ok_or("Unknown travel duration.")?;
        guarded(
            !crew.is_empty()
                && crew.len() <= self.crew_capacity()
                && crew.iter().collect::<BTreeSet<_>>().len() == crew.len()
                && crew.iter().all(|h| self.crew_free(h)),
            "Choose free, eligible crew members.",
        )?;
        if ex.map {
            guarded(
                self.qty("treasure_map") > 0,
                "This trip needs a treasure map.",
            )?;
            self.remove_item("treasure_map", 1);
        }
        let uid = self.tavern.uid();
        for h in &crew {
            if let CrewRef::Worker(id) = h {
                let w = self.tavern.worker_mut(*id).expect("crew checked");
                w.task = None;
                w.trip = Some(uid);
                w.status = WorkerStatus::Expedition;
            }
        }
        self.tavern.trips.push(Trip {
            uid,
            destination,
            duration,
            crew,
            repeat,
            remaining: f64::from(dur.hours) * 3600.,
        });
        Ok(())
    }
    pub(super) fn recall_trip(&mut self, uid: u64) -> Result<(), String> {
        let i = self
            .tavern
            .trips
            .iter()
            .position(|t| t.uid == uid)
            .ok_or("That crew is not away.")?;
        self.end_trip(i);
        Ok(())
    }
    pub(crate) fn drop_hand(&mut self, hand: &CrewRef) {
        if let Some(index) = self.tavern.trips.iter().position(|t| t.crew.contains(hand)) {
            self.tavern.trips[index].crew.retain(|h| h != hand);
            if self.tavern.trips[index].crew.is_empty() {
                self.end_trip(index);
            }
        }
    }
    fn end_trip(&mut self, index: usize) -> Trip {
        let trip = self.tavern.trips.remove(index);
        for hand in &trip.crew {
            if let CrewRef::Worker(uid) = hand
                && let Some(w) = self.tavern.worker_mut(*uid)
            {
                w.trip = None;
                if w.status == WorkerStatus::Expedition {
                    w.status = WorkerStatus::Idle;
                }
            }
        }
        trip
    }
    pub(super) fn update_trips(&mut self, dt: f64, draw: &mut impl Draw) {
        let mut pos = 0;
        let count = self.tavern.trips.len();
        for _ in 0..count {
            let trip = &mut self.tavern.trips[pos];
            trip.remaining -= dt;
            if trip.remaining > 0. {
                pos += 1;
                continue;
            }
            let trip = self.end_trip(pos);
            self.resolve_trip(trip, draw);
        }
    }
    fn resolve_trip(&mut self, mut t: Trip, draw: &mut impl Draw) {
        let Some(ex) = DATA
            .tavern
            .destinations
            .iter()
            .find(|e| e.id == t.destination)
        else {
            return;
        };
        t.crew.retain(|hand| self.crew_name(hand).is_some());
        if t.crew.is_empty() {
            return;
        }
        let dur = &DATA.tavern.durations[t.duration];
        let mut effects = TripEventRule::default();
        let mut events = Vec::new();
        for _ in 0..(f64::from(dur.hours) / 4.).round().max(1.) as u32 {
            let e = pick(draw, &DATA.tavern.events);
            let saved = if e.good {
                None
            } else {
                t.crew
                    .iter()
                    .find(|h| {
                        self.crew_trade(h)
                            .is_some_and(|tr| e.by.iter().any(|id| id == tr))
                    })
                    .cloned()
            };
            if saved.is_none() {
                effects.chance += e.chance;
                effects.loot += e.loot;
                effects.gold += e.gold;
                effects.rare += e.rare;
                effects.xp += e.xp;
            }
            events.push(TripEvent {
                id: e.id.clone(),
                saved,
            });
        }
        let b = self.crew_bonus(&t.crew, ex);
        let ok = draw.unit() < Self::chance(ex, &b, effects.chance);
        let haul = 1. + DATA.tavern.crew_haul * (t.crew.len() - 1) as f64;
        let loot_mult = (1. + b.loot + effects.loot).max(0.2);
        let rolls = (f64::from(dur.hours) * 3. * haul * if ok { 1. } else { 0.25 }).round() as u32;
        let mut items = Stock::new();
        for _ in 0..rolls {
            for d in &ex.loot {
                if draw.unit()
                    < d.chance * loot_mult * if d.chance <= 0.1 { 1. + b.rare } else { 1. }
                {
                    *items.entry(d.item.clone()).or_default() += draw.integer(d.qty);
                }
            }
        }
        if ok
            && let Some(rarest) = ex
                .loot
                .iter()
                .rev()
                .min_by(|a, b| a.chance.total_cmp(&b.chance))
        {
            for _ in 0..effects.rare {
                *items.entry(rarest.item.clone()).or_default() += draw.integer(rarest.qty);
            }
        }
        for (id, qty) in &items {
            self.add_item(id, *qty);
        }
        let gold = (ex.gold
            * dur.mult
            * haul
            * if ok { 1. } else { 0.3 }
            * (1. + effects.gold).max(0.2)
            * self.gold_multiplier())
        .floor();
        self.add_gold(gold);
        let bonus = (if ok { 1. } else { 0.5 }) * (1. + effects.xp);
        let xp = 150. * dur.mult * (1. + f64::from(ex.power) / 10.) * bonus;
        let hurt = !ok && !b.shield;
        let names = t
            .crew
            .iter()
            .filter_map(|h| self.crew_name(h).map(str::to_owned))
            .collect();
        for hand in &t.crew {
            match hand {
                CrewRef::Worker(uid) => {
                    if let Some(w) = self.tavern.worker_mut(*uid) {
                        w.grow((xp * (1. + w.person.trait_sum("xp"))).round(), draw);
                        let immune = DATA
                            .tavern
                            .traits
                            .iter()
                            .any(|r| r.no_injury && w.person.traits.contains(&r.id));
                        if hurt && !immune {
                            w.injured = DATA.tavern.injury;
                            w.status = WorkerStatus::Injured;
                        }
                    }
                }
                CrewRef::Company(id) => {
                    if let Some(m) = self.company.member_mut(id) {
                        let saved = events
                            .iter()
                            .filter(|e| e.saved.as_ref() == Some(hand))
                            .count() as u32;
                        m.trust = (m.trust + if ok { 3 } else { 1 } + saved).min(100);
                        m.gain_xp(
                            ((10. + f64::from(ex.power) / 2.) * f64::from(dur.hours) * bonus)
                                .round() as u64,
                        );
                        if hurt {
                            m.hurt_until = self.calendar.at + DATA.company.hurt_time;
                        }
                    }
                }
            }
        }
        self.stats.expeditions += 1;
        self.tavern.reports.insert(
            0,
            TripReport {
                time: self.calendar.at,
                destination: t.destination.clone(),
                crew: names,
                events,
                ok,
                hurt,
                gold: gold as u64,
                items,
                hours: dur.hours,
            },
        );
        self.tavern.reports.truncate(DATA.tavern.reports);
        self.notice = format!(
            "{} expedition {}. +{gold:.0} gold.",
            ex.name,
            if ok { "succeeded" } else { "failed" }
        );
        if self.alerts.recording_moments() {
            let text = self.notice.clone();
            self.record_moment(
                if ok {
                    crate::recap::MomentKind::Success
                } else {
                    crate::recap::MomentKind::Warning
                },
                "treasure-map",
                &text,
                crate::recap::MomentFold::Repeat,
            );
        }
        if t.repeat
            && self
                .send_trip(t.crew, t.destination, t.duration, true)
                .is_err()
        {
            self.notice.push_str(" The crew could not depart again.");
        }
    }
}
