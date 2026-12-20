//! Region threat is wall time, so every catch-up action sees the same return clock.
use crate::{
    Player,
    catalog::{Area, DATA, Monster, Stock},
    recap::MomentKind,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const HOUR_MS: f64 = 3_600_000.;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    rise: f64,
    per_kill: f64,
    per_elite: f64,
    start: [f64; 2],
    pub max: f64,
    levels: Vec<ThreatLevel>,
    effects: Effects,
    overrun: f64,
    pub cleanse: f64,
    bounties: Stock,
}

#[derive(Deserialize)]
pub struct ThreatLevel {
    pub id: String,
    at: f64,
    pub name: String,
    pub desc: String,
    pub color: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Effects {
    pub monster: f64,
    pub loot: f64,
    pub gold: f64,
    pub elite: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Realm {
    pub regions: BTreeMap<String, RegionThreat>,
    pub cleansed: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RegionThreat {
    pub threat: f64,
    pub at: i64,
    pub overrun: bool,
}

impl RegionThreat {
    fn at(self, now: i64) -> f64 {
        let rules = &DATA.realm;
        (self.threat + rules.rise * now.saturating_sub(self.at).max(0) as f64 / HOUR_MS)
            .min(rules.max)
    }
}

impl Player {
    fn ensure_realm(&mut self) {
        if DATA
            .areas
            .iter()
            .all(|area| self.realm.regions.contains_key(&area.id))
        {
            return;
        }
        let [low, high] = DATA.realm.start;
        for (i, area) in DATA.areas.iter().enumerate() {
            self.realm
                .regions
                .entry(area.id.clone())
                .or_insert_with(|| RegionThreat {
                    threat: low + ((i * 37) % 100) as f64 / 100. * (high - low),
                    at: self.calendar.at,
                    overrun: false,
                });
        }
    }

    pub fn threat_of(&self, area: &str) -> f64 {
        self.realm
            .regions
            .get(area)
            .map_or(0., |state| state.at(self.calendar.at))
    }

    pub fn threat_level(&self, area: &str) -> &'static ThreatLevel {
        let threat = self.threat_of(area);
        DATA.realm
            .levels
            .iter()
            .rev()
            .find(|level| threat >= level.at)
            .unwrap_or(&DATA.realm.levels[0])
    }

    pub fn region_effects(&self, area: &str) -> Effects {
        let rules = &DATA.realm;
        let restless = rules.levels[1].at;
        let share = ((self.threat_of(area) - restless) / (rules.overrun - restless)).clamp(0., 1.);
        Effects {
            monster: rules.effects.monster * share,
            loot: rules.effects.loot * share,
            gold: rules.effects.gold * share,
            elite: rules.effects.elite * share,
        }
    }

    pub fn realm_bounty(&self, area: &str) -> Option<u64> {
        self.realm.regions.get(area).filter(|r| r.overrun)?;
        DATA.realm
            .bounties
            .get(area)
            .map(|base| (*base as f64 * self.gold_multiplier()).floor().max(0.) as u64)
    }

    pub(crate) fn creature_region(m: &Monster) -> Option<&'static Area> {
        // `REGION_OF` is built only from ordinary area creatures, not mapped bosses.
        if m.boss {
            return None;
        }
        DATA.areas
            .iter()
            .rfind(|area| area.monsters.iter().any(|creature| creature.id == m.id))
    }

    pub(crate) fn tick_realm(&mut self) {
        self.ensure_realm();
        let now = self.calendar.at;
        for area in &DATA.areas {
            let state = self
                .realm
                .regions
                .get_mut(&area.id)
                .expect("initialized realm");
            state.threat = state.at(now);
            state.at = now;
            if !state.overrun && state.threat >= DATA.realm.overrun {
                state.overrun = true;
                self.moment(
                    MomentKind::Warning,
                    "death-skull",
                    format!("{} is overrun.", area.name),
                );
            }
        }
    }

    pub(crate) fn ease_region(&mut self, area: &Area, elite: bool) {
        self.ensure_realm();
        let rules = &DATA.realm;
        let now = self.calendar.at;
        let Some(state) = self.realm.regions.get_mut(&area.id) else {
            return;
        };
        state.threat = (state.at(now)
            - if elite {
                rules.per_elite
            } else {
                rules.per_kill
            })
        .max(0.);
        state.at = now;
        if state.threat >= rules.overrun {
            state.overrun = true;
        }
        if state.threat <= rules.cleanse
            && let Some(bounty) = self.realm_bounty(&area.id)
        {
            self.realm
                .regions
                .get_mut(&area.id)
                .expect("known region")
                .overrun = false;
            self.realm.cleansed += 1;
            self.add_gold(bounty as f64);
            self.moment(
                MomentKind::Success,
                "laurel-crown",
                format!("{} cleansed. +{bounty} gold.", area.name),
            );
        }
    }
}
