use crate::{
    Activity, Draw, Fight, FightKind, Player,
    calendar::Seeded,
    catalog::{DATA, Monster, Stock},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyRules {
    pub bosses: Vec<Boss>,
    pub minimum_level: u32,
    pub resistance: f64,
    pub enrage_every: f64,
    pub enrage_step: f64,
    pub attempt_time: f64,
    pub mechanics: BTreeMap<String, Mechanic>,
    pub milestones: Vec<Milestone>,
}
#[derive(Deserialize)]
pub struct Boss {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub tint: String,
    pub resist: String,
    pub weak: String,
    pub mechanic: String,
    pub trophy: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Mechanic {
    pub every: f64,
    pub lasts: f64,
    pub mult: f64,
    pub share: f64,
    pub slow: f64,
}
#[derive(Deserialize)]
pub struct Milestone {
    pub fraction: f64,
    pub gold: u64,
    pub items: Stock,
    pub relic: Option<String>,
}
pub(crate) struct WeeklyStats {
    pub hp: f64,
    pub att: f64,
    pub def: f64,
    pub max_hit: f64,
    pub speed: f64,
    pub thrall_hp: f64,
    pub thrall_hit: f64,
}
pub(crate) fn weekly_stats(level: u32) -> WeeklyStats {
    let cl = f64::from(level);
    WeeklyStats {
        hp: 90. * cl + 1000.,
        att: (cl * 1.2).round(),
        def: (cl * 1.25).round(),
        max_hit: (1. + cl * 0.15).round(),
        speed: 2.6,
        thrall_hp: (cl * 0.25).round() + 8.,
        thrall_hit: ((2. + cl * 0.22) * 0.4).round().max(1.),
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Week {
    pub week: Option<i64>,
    pub locked_level: Option<u32>,
    pub max_hp: f64,
    pub hp: f64,
    pub dealt: f64,
    pub best: f64,
    pub attempts: u64,
    pub claimed: BTreeSet<usize>,
    pub killed: bool,
    pub slain: BTreeMap<String, u64>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Attempt {
    pub secs: f64,
    pub dealt: f64,
    pub hard: f64,
    pub frost: f64,
    pub thrall: f64,
    mechanic_secs: f64,
    thrall_secs: f64,
    recent: f64,
}

fn cycle_order(cycle: i64, n: usize) -> Vec<usize> {
    let mut draw = Seeded::new(&format!("weekly-{cycle}"));
    let mut slots: Vec<_> = (0..n).collect();
    for i in (1..n).rev() {
        slots.swap(i, draw.integer([0, i as u64]) as usize);
    }
    slots
}
pub fn boss_for_week(week: i64) -> &'static Boss {
    let bosses = &DATA.weekly.bosses;
    let n = bosses.len() as i64;
    let cycle = week.div_euclid(n);
    let mut slots = cycle_order(cycle, n as usize);
    if cycle > 0 && slots[0] == cycle_order(cycle - 1, n as usize)[n as usize - 1] {
        slots.swap(0, 1);
    }
    &bosses[slots[week.rem_euclid(n) as usize]]
}
impl Player {
    pub fn weekly_boss(&self) -> &'static Boss {
        boss_for_week(self.calendar.week())
    }
    pub fn weekly_open(&self) -> bool {
        self.combat_level() >= DATA.weekly.minimum_level
    }
    pub fn weekly_max_hp(&self) -> f64 {
        if self.weekly.week == Some(self.calendar.week()) && self.weekly.locked_level.is_some() {
            self.weekly.max_hp
        } else {
            self.weekly_initial_hp(self.combat_level().max(DATA.weekly.minimum_level))
        }
    }
    pub fn weekly_hp(&self) -> f64 {
        if self.weekly.week == Some(self.calendar.week()) && self.weekly.locked_level.is_some() {
            self.weekly.hp
        } else {
            self.weekly_max_hp()
        }
    }
    pub fn weekly_level(&self) -> u32 {
        self.weekly
            .locked_level
            .unwrap_or_else(|| self.combat_level().max(DATA.weekly.minimum_level))
    }
    fn weekly_initial_hp(&self, level: u32) -> f64 {
        (weekly_stats(level).hp * self.difficulty().monster.unwrap_or(1.)).round()
    }
    pub fn weekly_reset_seconds(&self) -> i64 {
        let next = (19_723 + (self.calendar.week() + 1) * 7) * 86_400_000;
        (next - self.calendar.at - i64::from(self.calendar.offset_minutes) * 60_000 + 999) / 1000
    }
    pub(crate) fn ensure_weekly(&mut self) {
        self.ensure_records();
        let now = self.calendar.week();
        if self.weekly.week == Some(now) {
            return;
        }
        if matches!(&self.activity, Some(Activity::Combat(f)) if f.kind == FightKind::Weekly) {
            self.activity = None;
            self.announce(
                crate::alerts::AlertKind::Warning,
                "crowned-skull",
                "A new week has begun. The previous attempt ended.",
            );
        }
        self.weekly = Week {
            week: Some(now),
            slain: std::mem::take(&mut self.weekly.slain),
            ..Week::default()
        };
    }
    pub(crate) fn begin_weekly(&mut self, fight: &mut Fight) {
        if self.weekly.locked_level.is_none() {
            let level = self.weekly_level();
            let hp = self.weekly_initial_hp(level);
            self.weekly.locked_level = Some(level);
            self.weekly.max_hp = hp;
            self.weekly.hp = hp;
        }
        self.weekly.attempts += 1;
        fight.weekly = Some(Attempt::default());
        fight.monster_hp = self.weekly.hp;
    }
    pub fn weekly_fury(&self, attempt: &Attempt) -> f64 {
        DATA.weekly
            .enrage_step
            .powf((attempt.secs / DATA.weekly.enrage_every).floor())
    }
    pub(crate) fn weekly_monster(&self, f: &Fight) -> Monster {
        let b = self.weekly_boss();
        let stats = weekly_stats(self.weekly_level());
        let difficulty = self.difficulty().monster.unwrap_or(1.);
        let fury = f.weekly.as_ref().map_or(1., |a| self.weekly_fury(a));
        // Weekly stats apply the difficulty once and do not include weather scaling.
        Monster {
            id: b.id.clone(),
            name: b.name.clone(),
            icon: b.icon.clone(),
            hp: self.weekly_max_hp(),
            att: (stats.att * difficulty).round(),
            def: (stats.def * difficulty).round(),
            max_hit: (stats.max_hit * difficulty * fury).round().max(1.),
            speed: stats.speed,
            gold: [0, 0],
            drops: vec![],
            weak: Some(b.weak.clone()),
            respawn: None,
            req_quest: None,
            slayer: None,
            boss: false,
        }
    }
    pub(crate) fn weekly_tick(
        &mut self,
        fight: &mut Fight,
        m: &Monster,
        secs: f64,
        draw: &mut impl Draw,
    ) -> bool {
        let Some(a) = fight.weekly.as_mut() else {
            return false;
        };
        a.secs += secs;
        if a.secs >= DATA.weekly.attempt_time {
            self.notice = format!("Time's up against {}. {:.0} damage dealt.", m.name, a.dealt);
            return true;
        }
        a.hard = (a.hard - secs).max(0.);
        a.frost = (a.frost - secs).max(0.);
        a.mechanic_secs += secs;
        let mechanic = self.weekly_boss().mechanic.as_str();
        let rule = &DATA.weekly.mechanics[mechanic];
        let due = a.mechanic_secs >= rule.every;
        let mut damage = 0.;
        match mechanic {
            "harden" if due => {
                a.mechanic_secs -= rule.every;
                a.hard = rule.lasts;
                self.notice = format!("{} hardens its armour.", m.name);
            }
            "frost" if due => {
                a.mechanic_secs -= rule.every;
                a.frost = rule.lasts;
                self.notice = format!("{} slows your attacks with frost.", m.name);
            }
            "regen" if due => {
                a.mechanic_secs -= rule.every;
                let heal =
                    (self.weekly.max_hp - fight.monster_hp).min((a.recent * rule.share).floor());
                a.recent = 0.;
                if heal > 0. {
                    fight.monster_hp += heal;
                    self.weekly.hp = fight.monster_hp;
                    self.notice = format!("{} regrows {:.0} health.", m.name, heal);
                }
            }
            "breath" if due => {
                a.mechanic_secs -= rule.every;
                damage = draw.integer([m.max_hit as u64, 2 * m.max_hit as u64]) as f64;
                self.notice = format!("{} breathes fire for {:.0} damage.", m.name, damage);
            }
            "summon" => {
                let stats = weekly_stats(self.weekly_level());
                if a.thrall <= 0. && due {
                    a.mechanic_secs = 0.;
                    a.thrall_secs = 0.;
                    a.thrall = stats.thrall_hp;
                    self.notice = format!("{} summons a thrall.", m.name);
                }
                if a.thrall > 0. {
                    a.thrall_secs += secs;
                    if a.thrall_secs >= m.speed {
                        a.thrall_secs -= m.speed;
                        if draw.unit() < 0.6 {
                            damage = draw.integer([0, stats.thrall_hit as u64]) as f64;
                        }
                    }
                }
            }
            _ => {}
        }
        if damage > 0. {
            self.weekly_hurt(damage);
        }
        false
    }
    pub(crate) fn weekly_pace(&self, fight: &Fight) -> f64 {
        if fight.weekly.as_ref().is_some_and(|a| a.frost > 0.) {
            DATA.weekly.mechanics["frost"].slow
        } else {
            1.
        }
    }
    pub(crate) fn damage_to_enemy(
        &mut self,
        fight: &mut Fight,
        damage: f64,
        style: Option<&str>,
    ) -> f64 {
        let mut damage = damage.max(0.);
        if let Some(attempt) = fight.weekly.as_mut().filter(|_| damage > 0.) {
            if attempt.thrall > 0. {
                attempt.thrall = (attempt.thrall - damage).max(0.);
                if attempt.thrall == 0. {
                    self.notice = "The thrall falls.".into();
                }
                damage = 0.;
            } else {
                if Some(self.weekly_boss().resist.as_str()) == style {
                    damage *= DATA.weekly.resistance;
                }
                if attempt.hard > 0. {
                    damage *= DATA.weekly.mechanics["harden"].mult;
                }
                damage = damage.round().max(1.);
            }
        }
        let dealt = damage.min(fight.monster_hp).max(0.);
        fight.monster_hp -= dealt;
        dealt
    }
    pub(crate) fn book_weekly_damage(&mut self, f: &mut Fight, dealt: f64) {
        let Some(a) = &mut f.weekly else {
            return;
        };
        self.weekly.hp = f.monster_hp;
        self.weekly.dealt += dealt;
        a.dealt += dealt;
        a.recent += dealt;
        self.weekly.best = self.weekly.best.max(a.dealt);
        if self.weekly_boss().mechanic == "reflect" && dealt > 0. {
            let back = (dealt * DATA.weekly.mechanics["reflect"].share).round();
            if back > 0. {
                self.weekly_hurt(back);
            }
        }
    }
    fn weekly_hurt(&mut self, damage: f64) {
        self.hp -= damage;
        self.auto_eat();
    }
    pub(crate) fn kill_weekly(&mut self) {
        let boss = self.weekly_boss();
        self.weekly.hp = 0.;
        self.weekly.killed = true;
        self.stats.kills += 1;
        let slain = self.weekly.slain.entry(boss.id.clone()).or_default();
        *slain += 1;
        if *slain == 1 {
            self.add_item(&boss.trophy, 1);
        }
        self.announce(
            crate::alerts::AlertKind::Important,
            "crowned-skull",
            format!("{} has been slain.", boss.name),
        );
    }
    pub fn weekly_milestone_reached(&self, index: usize) -> bool {
        DATA.weekly.milestones.get(index).is_some_and(|m| {
            self.weekly.week == Some(self.calendar.week())
                && self.weekly.max_hp > 0.
                && (self.weekly.killed
                    || self.weekly.dealt >= self.weekly.max_hp * m.fraction - 0.5)
        })
    }
    pub fn weekly_milestone_gold(&self, m: &Milestone) -> f64 {
        (f64::from(self.weekly_level()) * m.gold as f64 * self.gold_multiplier()).floor()
    }
    pub(crate) fn claim_weekly(
        &mut self,
        week: i64,
        index: usize,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        self.ensure_weekly();
        if self.weekly.week != Some(week)
            || !self.weekly_milestone_reached(index)
            || !self.weekly.claimed.insert(index)
        {
            return Err("That weekly milestone isn't available.".into());
        }
        let m = &DATA.weekly.milestones[index];
        let gold = self.weekly_milestone_gold(m);
        self.add_gold(gold);
        let mut items: Vec<_> = m
            .items
            .iter()
            .map(|(id, qty)| {
                self.add_item(id, *qty);
                format!("{qty} × {}", DATA.label(id))
            })
            .collect();
        if let Some(minimum) = &m.relic {
            items.push(DATA.label(&self.gain_relic(minimum, draw)).to_owned());
        }
        self.announce(
            crate::alerts::AlertKind::Important,
            "crowned-skull",
            format!("Milestone claimed: {gold:.0} gold · {}.", items.join(" · ")),
        );
        Ok(())
    }
}
