use crate::{
    Activity, Draw, Player,
    catalog::{DATA, Stock},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub max_heat: f64,
    pub heat_decay: f64,
    pub heat_fail: f64,
    pub heat_on_fail: f64,
    pub jail_at: f64,
    pub jail_slope: f64,
    pub actions: BTreeMap<String, f64>,
    pub levels: Vec<Level>,
    pub stolen: Vec<Stolen>,
    pub stolen_chance: f64,
    pub stages: Vec<String>,
    pub gear_chance: f64,
    pub heists: Vec<Heist>,
}
#[derive(Deserialize)]
pub struct Level {
    pub jail: i64,
    pub bribe: u64,
    pub informant: u64,
}
#[derive(Deserialize)]
pub struct Stolen {
    pub id: String,
    pub lvl: u32,
    pub value: u64,
    pub weight: f64,
}
#[derive(Deserialize)]
pub struct Heist {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub req: BTreeMap<String, u32>,
    pub lockpick: u32,
    pub cd: i64,
    pub heat: f64,
    pub gold: [u64; 2],
    pub loot: indexmap::IndexMap<String, [u64; 2]>,
    pub gear: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Thief {
    pub heat: f64,
    pub heat_at: i64,
    pub jail_until: i64,
    pub jailed: u64,
    pub fenced: u64,
    pub heists: u64,
    pub last: BTreeMap<String, i64>,
    pub done: BTreeMap<String, u64>,
    pub report: Option<Report>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub id: String,
    pub stages: Vec<(String, bool, f64)>,
    pub clean: bool,
    pub caught: bool,
    pub gold: f64,
    pub items: Stock,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ThiefCommand {
    Bribe,
    Informant,
    Fence { item: String, qty: u64 },
    Heist { id: String },
}

impl Player {
    pub fn heat(&self) -> f64 {
        (self.thief.heat
            - (self.calendar.at - self.thief.heat_at).max(0) as f64 / DATA.thief.heat_decay)
            .max(0.)
    }
    fn set_heat(&mut self, v: f64) {
        self.thief.heat = v.clamp(0., DATA.thief.max_heat);
        self.thief.heat_at = self.calendar.at;
    }
    fn add_heat(&mut self, n: f64) {
        self.set_heat(self.heat() + n * (1. - self.modifier("heat").min(0.6)));
    }
    pub fn jail_seconds(&self) -> f64 {
        self.thief
            .jail_until
            .saturating_sub(self.calendar.at)
            .max(0) as f64
            / 1000.
    }
    pub fn thief_level(&self) -> &'static Level {
        &DATA.thief.levels[self.level("thieving") as usize]
    }
    pub fn fence_multiplier(&self) -> f64 {
        1.6 - self.heat() / 125.
    }
    pub fn fence_price(&self, item: &str) -> u64 {
        DATA.thief
            .stolen
            .iter()
            .find(|s| s.id == item)
            .map_or(0, |s| {
                (s.value as f64 * self.fence_multiplier()).round() as u64
            })
    }
    pub(crate) fn thief_success(&mut self, id: &str, draw: &mut impl Draw) {
        self.add_heat(DATA.thief.actions[id]);
        let level = self.level("thieving");
        if draw.unit()
            >= DATA.thief.stolen_chance
                * (1. + f64::from(level) / 60.)
                * (1. + self.modifier("loot"))
        {
            return;
        }
        let pool = || DATA.thief.stolen.iter().filter(|s| s.lvl <= level);
        let mut r = draw.unit() * pool().map(|s| s.weight).sum::<f64>();
        if let Some(item) = pool()
            .find(|s| {
                r -= s.weight;
                r < 0.
            })
            .or_else(|| pool().next())
        {
            self.add_item(&item.id, 1);
            self.notice = format!("Lifted {}.", DATA.label(&item.id));
        }
    }
    fn jail(&mut self, mult: i64) {
        self.thief.jail_until = self
            .calendar
            .at
            .saturating_add(self.thief_level().jail * mult);
        self.thief.jailed += 1;
        if matches!(&self.activity,Some(Activity::Skill(a)) if a.skill=="thieving") {
            self.activity = None;
        }
        self.announce_moment(
            crate::recap::MomentKind::Warning,
            "hooded-figure",
            "Caught! The guard dragged you off to jail.",
        );
    }
    pub(crate) fn thief_fail(&mut self, draw: &mut impl Draw) -> bool {
        let chance = ((self.heat() - DATA.thief.jail_at) * DATA.thief.jail_slope).max(0.);
        self.add_heat(DATA.thief.heat_on_fail);
        if draw.unit() >= chance {
            return false;
        }
        self.jail(1);
        true
    }
    pub fn heist_left(&self, h: &Heist) -> i64 {
        self.thief
            .last
            .get(&h.id)
            .map_or(0, |at| (at + h.cd - self.calendar.at).max(0))
    }
    pub fn can_heist(&self, h: &Heist) -> bool {
        self.jail_seconds() == 0.
            && self.heist_left(h) == 0
            && self.tool_tier("lockpick") >= h.lockpick
            && h.req.iter().all(|(id, &n)| self.level(id) >= n)
    }
    pub fn heist_odds(&self, h: &Heist) -> [f64; 4] {
        let over = f64::from(self.level("thieving")) - f64::from(h.req["thieving"]);
        let agi = f64::from(self.level("agility")) - f64::from(h.req["agility"]);
        let tools = f64::from(self.tool_tier("lockpick")) - f64::from(h.lockpick);
        [
            0.9 + over * 0.005,
            0.82 + over * 0.006 + agi * 0.004,
            0.8 + over * 0.004 + tools * 0.05,
            0.82 + agi * 0.008,
        ]
        .map(|x| (x - self.heat() * 0.004 + self.modifier("thieving").min(0.1)).clamp(0.3, 0.97))
    }
    fn run_heist(&mut self, h: &Heist, draw: &mut impl Draw) {
        self.thief.last.insert(h.id.clone(), self.calendar.at);
        let odds = self.heist_odds(h);
        let mut report = Report {
            id: h.id.clone(),
            stages: vec![],
            clean: true,
            caught: false,
            gold: 0.,
            items: Stock::new(),
        };
        let mut share = 1.;
        let mut heat = h.heat;
        for (stage, chance) in DATA.thief.stages.iter().zip(odds) {
            let ok = draw.unit() < chance;
            report.stages.push((stage.clone(), ok, chance));
            if !ok {
                report.clean = false;
                match stage.as_str() {
                    "crack" => {
                        share = 0.25;
                        heat *= 0.5;
                    }
                    "escape" => {
                        share = 0.;
                        report.caught = true;
                    }
                    _ => {
                        share = 0.;
                        heat *= 0.25;
                    }
                }
                break;
            }
        }
        if share > 0. {
            report.gold = (draw.integer(h.gold) as f64 * share).round();
            self.add_gold(report.gold);
            for (id, range) in &h.loot {
                let qty = (draw.integer(*range) as f64 * share).round() as u64;
                if qty > 0 {
                    self.add_item(id, qty);
                    report.items.insert(id.clone(), qty);
                }
            }
        }
        if report.clean {
            if let Some(gear) = &h.gear
                && self.qty(gear) == 0
                && !self.equipment.values().any(|id| id == gear)
                && draw.unit() < DATA.thief.gear_chance
            {
                self.add_item(gear, 1);
                report.items.insert(gear.clone(), 1);
            }
            *self.thief.done.entry(h.id.clone()).or_default() += 1;
            self.add_xp("thieving", f64::from(h.req["thieving"]) * 120., true);
        }
        if report.caught {
            self.set_heat(self.heat().max(80.));
            self.jail(2);
        } else {
            self.add_heat(heat);
            self.notice = format!(
                "{}: {} · {:.0} gold.",
                h.name,
                if report.clean {
                    "clean job"
                } else {
                    "the job went wrong"
                },
                report.gold
            );
        }
        self.thief.heists += 1;
        self.thief.report = Some(report);
    }
    pub(crate) fn thief_command(
        &mut self,
        command: ThiefCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match command {
            ThiefCommand::Bribe => {
                let cost = self.thief_level().bribe as f64;
                if self.jail_seconds() == 0. || self.gold < cost {
                    return Err("The bribe isn't available.".into());
                }
                self.gold -= cost;
                self.thief.jail_until = 0;
            }
            ThiefCommand::Informant => {
                let cost = self.thief_level().informant as f64;
                if self.heat() < 5. || self.gold < cost {
                    return Err("The informant isn't available.".into());
                }
                self.gold -= cost;
                self.set_heat(self.heat() / 2.);
            }
            ThiefCommand::Fence { item, qty } => {
                let price = self.fence_price(&item);
                let qty = qty.min(self.qty(&item));
                if price == 0 || qty == 0 {
                    return Err("There is nothing to fence.".into());
                }
                let gold = price * qty;
                self.remove_item(&item, qty);
                self.add_gold(gold as f64);
                self.thief.fenced += gold;
            }
            ThiefCommand::Heist { id } => {
                let h = DATA
                    .thief
                    .heists
                    .iter()
                    .find(|h| h.id == id && self.can_heist(h))
                    .ok_or("This heist is not ready.")?;
                self.run_heist(h, draw);
            }
        }
        Ok(())
    }
}
