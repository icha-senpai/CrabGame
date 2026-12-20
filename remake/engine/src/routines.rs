use crate::{Activity, Draw, FightKind, Player, catalog::DATA, hunt_board::HuntCommand};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub max: usize,
    pub quick_wait: i64,
    pub manual_pause: i64,
    pub log_size: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum When {
    Always,
    Idle,
    ItemBelow { item: String, n: u64 },
    ItemAtLeast { item: String, n: u64 },
    Weather { id: String },
    Night,
    Day,
    Omen,
    Patrons { n: u64 },
    FarmReady,
    NoSlayerTask,
    Festival,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Then {
    Skill { skill: String, action: String },
    Fight { monster: String },
    HuntOmen,
    Stop,
    Serve,
    Harvest,
    CollectYard,
    Sell { item: String, n: u64 },
    SellJunk,
    SlayerTask { task: String },
}
impl Then {
    pub fn changes_activity(&self) -> bool {
        matches!(
            self,
            Self::Skill { .. } | Self::Fight { .. } | Self::HuntOmen | Self::Stop
        )
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: u64,
    pub enabled: bool,
    pub interrupt: bool,
    pub last: Option<i64>,
    pub when: When,
    pub then: Then,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub at: i64,
    pub when: When,
    pub then: Then,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Key {
    Skill(String, String),
    Combat(FightKind, String),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Routines {
    pub enabled: bool,
    pub rules: Vec<Rule>,
    pub log: Vec<Entry>,
    last_activity: Option<Key>,
    manual_at: Option<i64>,
    sequence: u64,
}
impl Default for Routines {
    fn default() -> Self {
        Self {
            enabled: true,
            rules: vec![],
            log: vec![],
            last_activity: None,
            manual_at: None,
            sequence: 0,
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    CookWhenLow,
    FishInRain,
    MineWhenIdle,
    ServePatrons,
    HuntOmens,
    SlayerTask,
    CollectYard,
    SellJunk,
}
impl Template {
    pub const ALL: [Self; 8] = [
        Self::CookWhenLow,
        Self::FishInRain,
        Self::MineWhenIdle,
        Self::ServePatrons,
        Self::HuntOmens,
        Self::SlayerTask,
        Self::CollectYard,
        Self::SellJunk,
    ];
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RoutineCommand {
    Master { enabled: bool },
    Add { when: When, then: Then },
    Template { template: Template },
    Remove { id: u64 },
    ChangeWhen { id: u64, when: When },
    ChangeThen { id: u64, then: Then },
    Switch { id: u64, enabled: bool },
    Interrupt { id: u64, enabled: bool },
    Move { id: u64, earlier: bool },
}

fn activity_key(activity: &Option<Activity>) -> Option<Key> {
    activity.as_ref().map(|a| match a {
        Activity::Skill(a) => Key::Skill(a.skill.clone(), a.action.clone()),
        Activity::Combat(f) => Key::Combat(f.kind, f.target.clone()),
    })
}
impl Player {
    pub fn routine_template(&self, t: Template) -> Option<(When, Then, bool)> {
        let best = |skill: &str| {
            DATA.actions
                .iter()
                .rev()
                .find(|a| a.skill == skill && self.skill_gate(a).is_ok())
        };
        let skill_action = |a: &crate::catalog::Action| Then::Skill {
            skill: a.skill.clone(),
            action: a.id.clone(),
        };
        Some(match t {
            Template::CookWhenLow => {
                let item = self.food.as_deref().unwrap_or("shrimp");
                let recipe = DATA
                    .actions
                    .iter()
                    .find(|a| a.skill == "cooking" && a.out.contains_key(item))?;
                (
                    When::ItemBelow {
                        item: item.into(),
                        n: 20,
                    },
                    skill_action(recipe),
                    false,
                )
            }
            Template::FishInRain => (
                When::Weather { id: "rain".into() },
                skill_action(best("fishing")?),
                true,
            ),
            Template::MineWhenIdle => (When::Idle, skill_action(best("mining")?), false),
            Template::ServePatrons => (When::Patrons { n: 1 }, Then::Serve, false),
            Template::HuntOmens => (When::Omen, Then::HuntOmen, true),
            Template::SlayerTask => (
                When::NoSlayerTask,
                Then::SlayerTask {
                    task: "standard".into(),
                },
                false,
            ),
            Template::CollectYard => (When::Always, Then::CollectYard, false),
            Template::SellJunk => (When::Always, Then::SellJunk, false),
        })
    }
    pub fn routine_holds(&self, w: &When) -> bool {
        match w {
            When::Always => true,
            When::Idle => self.activity.is_none(),
            When::ItemBelow { item, n } => self.qty(item) < *n,
            When::ItemAtLeast { item, n } => self.qty(item) >= *n,
            When::Weather { id } => self
                .calendar
                .weather
                .and_then(|i| DATA.weathers.get(i))
                .is_some_and(|w| &w.id == id),
            When::Night => self.calendar.night,
            When::Day => !self.calendar.night,
            When::Omen => self.active_omen().is_some_and(|o| o.hunt.is_some()),
            When::Patrons { n } => {
                self.tavern
                    .patrons
                    .iter()
                    .filter(|g| g.until > self.calendar.at as f64 && self.qty(&g.item) >= g.qty)
                    .count() as u64
                    >= *n
            }
            When::FarmReady => self.plots.iter().flatten().any(|p| p.remaining <= 0.),
            When::NoSlayerTask => self.slayer.task.is_none(),
            When::Festival => self.festival().is_some(),
        }
    }
    fn routine_target(&self, then: &Then) -> Result<Option<Key>, ()> {
        match then {
            Then::Stop => Ok(None),
            Then::Skill { skill, action }
                if DATA
                    .action(skill, action)
                    .is_some_and(|a| self.can_start(a)) =>
            {
                Ok(Some(Key::Skill(skill.clone(), action.clone())))
            }
            Then::Fight { monster }
                if self.attack_block().is_none()
                    && DATA
                        .areas
                        .iter()
                        .filter(|a| a.req_quest.as_deref().is_none_or(|q| self.quest_done(q)))
                        .any(|a| {
                            a.monsters.iter().any(|m| {
                                &m.id == monster && self.level("slayer") >= m.slayer.unwrap_or(1)
                            })
                        }) =>
            {
                Ok(Some(Key::Combat(FightKind::Area, monster.clone())))
            }
            Then::HuntOmen if self.attack_block().is_none() => self
                .active_omen()
                .and_then(|o| o.hunt.clone())
                .map(|id| Some(Key::Combat(FightKind::Omen, id)))
                .ok_or(()),
            _ => Err(()),
        }
    }
    pub fn routine_blocked(&self, then: &Then) -> bool {
        then.changes_activity() && self.routine_target(then).is_err()
    }
    fn routine_quick(&mut self, then: &Then, draw: &mut impl Draw) -> bool {
        match then {
            Then::Serve => {
                let before = self.stats.patrons;
                let _ = self.command_tavern(crate::tavern::TavernCommand::ServeAll, draw);
                self.stats.patrons > before
            }
            Then::Harvest => {
                let before = self.stats.harvests;
                let _ = self.farm_command(crate::farm::FarmCommand::HarvestAll, draw);
                self.stats.harvests > before
            }
            Then::CollectYard => ["coop", "hive"]
                .into_iter()
                .any(|id| self.collect_farm(id, draw).is_ok()),
            Then::Sell { item, n } => self
                .sell_to_shop(item, self.qty(item).saturating_sub(*n))
                .is_ok_and(|gold| gold > 0),
            Then::SellJunk => {
                let before = self.gold;
                let _ = self.apply(crate::Command::SellJunk, draw);
                self.gold > before
            }
            Then::SlayerTask { task } => {
                if self.slayer.task.is_some() {
                    return false;
                }
                self.ensure_slayer_offers(draw);
                let Some(o) = self
                    .slayer
                    .offers
                    .iter()
                    .find(|o| &o.kind == task)
                    .or_else(|| self.slayer.offers.first())
                    .cloned()
                else {
                    return false;
                };
                self.hunt_command(
                    HuntCommand::TakeTask {
                        kind: o.kind,
                        monster: o.monster,
                        total: o.total,
                    },
                    draw,
                )
                .is_ok()
            }
            _ => false,
        }
    }
    pub(crate) fn run_routines(&mut self, draw: &mut impl Draw) {
        if !self.routines.enabled || self.routines.rules.is_empty() {
            return;
        }
        let key = activity_key(&self.activity);
        let now = self.calendar.at;
        if self.routines.last_activity != key && key.is_some() {
            self.routines.manual_at = Some(now);
        }
        self.routines.last_activity = key.clone();
        let hands_off = self
            .routines
            .manual_at
            .is_some_and(|at| now - at < DATA.routines.manual_pause);
        let mut chosen = false;
        // One activity rule may act, but any ready quick rule may act in list order.
        let mut rules = std::mem::take(&mut self.routines.rules);
        for rule in &mut rules {
            if !rule.enabled
                || (chosen && rule.then.changes_activity())
                || !self.routine_holds(&rule.when)
            {
                continue;
            }
            if rule.then.changes_activity() {
                let Ok(target) = self.routine_target(&rule.then) else {
                    continue;
                };
                if target == key {
                    chosen = true;
                    continue;
                }
                if self.activity.is_some() && (!rule.interrupt || hands_off) {
                    continue;
                }
                let changed = match target {
                    Some(Key::Skill(skill, action)) => self.start_skill(skill, action).is_ok(),
                    Some(Key::Combat(kind, target)) => {
                        self.start_combat(kind, target, draw).is_ok()
                    }
                    None => self.activity.take().is_some(),
                };
                if !changed {
                    continue;
                }
                self.routines.last_activity = activity_key(&self.activity);
                chosen = true;
            } else if rule
                .last
                .is_some_and(|at| now - at < DATA.routines.quick_wait)
                || !self.routine_quick(&rule.then, draw)
            {
                continue;
            }
            rule.last = Some(now);
            self.routines.log.insert(
                0,
                Entry {
                    at: now,
                    when: rule.when.clone(),
                    then: rule.then.clone(),
                },
            );
            self.routines.log.truncate(DATA.routines.log_size);
        }
        self.routines.rules = rules;
    }
    pub(crate) fn routine_command(&mut self, order: RoutineCommand) -> Result<(), String> {
        match order {
            RoutineCommand::Add { when, then } => self.add_routine(when, then, false)?,
            RoutineCommand::Template { template } => {
                let (when, then, interrupt) = self
                    .routine_template(template)
                    .ok_or("This template has no usable action.")?;
                self.add_routine(when, then, interrupt)?;
            }
            RoutineCommand::Master { enabled } => self.routines.enabled = enabled,
            RoutineCommand::Remove { id } => self.routines.rules.retain(|r| r.id != id),
            RoutineCommand::ChangeWhen { id, when } => {
                validate_when(&when)?;
                self.get_rule(id)?.when = when;
            }
            RoutineCommand::ChangeThen { id, then } => {
                validate_then(&then)?;
                self.get_rule(id)?.then = then;
            }
            RoutineCommand::Switch { id, enabled } => self.get_rule(id)?.enabled = enabled,
            RoutineCommand::Interrupt { id, enabled } => self.get_rule(id)?.interrupt = enabled,
            RoutineCommand::Move { id, earlier } => {
                let rules = &mut self.routines.rules;
                let i = rules
                    .iter()
                    .position(|r| r.id == id)
                    .ok_or("This rule was removed.")?;
                let j = if earlier {
                    i.checked_sub(1)
                } else {
                    Some(i + 1).filter(|&j| j < rules.len())
                };
                if let Some(j) = j {
                    rules.swap(i, j);
                }
            }
        }
        Ok(())
    }
    fn get_rule(&mut self, id: u64) -> Result<&mut Rule, String> {
        self.routines
            .rules
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| "This rule was removed.".into())
    }
    fn add_routine(&mut self, when: When, then: Then, interrupt: bool) -> Result<(), String> {
        validate_when(&when)?;
        validate_then(&then)?;
        if self.routines.rules.len() == DATA.routines.max {
            return Err("The routines list is full.".into());
        }
        self.routines.sequence += 1;
        self.routines.rules.push(Rule {
            id: self.routines.sequence,
            enabled: true,
            interrupt,
            last: None,
            when,
            then,
        });
        Ok(())
    }
}
fn validate_when(w: &When) -> Result<(), String> {
    let pass = match w {
        When::ItemBelow { item, n } | When::ItemAtLeast { item, n } => {
            DATA.item(item).is_some() && *n <= 999999
        }
        When::Patrons { n } => *n <= 999999,
        When::Weather { id } => DATA.weathers.iter().any(|w| &w.id == id),
        _ => true,
    };
    if pass {
        Ok(())
    } else {
        Err("Invalid routine condition.".into())
    }
}
fn validate_then(t: &Then) -> Result<(), String> {
    let pass = match t {
        Then::Skill { skill, action } => DATA.action(skill, action).is_some(),
        Then::Fight { monster } => DATA
            .areas
            .iter()
            .any(|a| a.monsters.iter().any(|m| &m.id == monster)),
        Then::Sell { item, n } => DATA.item(item).is_some() && *n <= 999999,
        Then::SlayerTask { task } => DATA.slayer.kinds.iter().any(|k| &k.id == task),
        _ => true,
    };
    if pass {
        Ok(())
    } else {
        Err("Invalid routine action.".into())
    }
}
