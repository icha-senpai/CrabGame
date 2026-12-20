//! Saved weekly comparisons and wall-clock samples for the Statistics screen.
use crate::Player;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const SAMPLE_MS: i64 = 300_000;
const HOUR_MS: i64 = 3_600_000;
const MAX_SAMPLES: usize = 288;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    Kills,
    Gold,
    Actions,
    Slayer,
    Floor,
    Damage,
}

impl Measure {
    pub const ALL: [Self; 6] = [
        Self::Kills,
        Self::Gold,
        Self::Actions,
        Self::Slayer,
        Self::Floor,
        Self::Damage,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Kills => "Kills",
            Self::Gold => "Gold earned",
            Self::Actions => "Actions",
            Self::Slayer => "Slayer tasks",
            Self::Floor => "Tower floor",
            Self::Damage => "Weekly boss damage",
        }
    }
}

type Totals = BTreeMap<Measure, f64>;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WeeklyRecords {
    week: Option<i64>,
    start: Totals,
    floor: u64,
    best: Totals,
    last: Option<Totals>,
    announced: BTreeSet<Measure>,
}

#[derive(Debug)]
pub struct RecordRow {
    pub measure: Measure,
    pub current: f64,
    pub last: Option<f64>,
    pub best: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    Xp,
    Gold,
    Kills,
    Actions,
}

impl Rate {
    pub const ALL: [Self; 4] = [Self::Xp, Self::Gold, Self::Kills, Self::Actions];

    pub fn label(self) -> &'static str {
        match self {
            Self::Xp => "XP / hour",
            Self::Gold => "Gold / hour",
            Self::Kills => "Kills / hour",
            Self::Actions => "Actions / hour",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Sample {
    at: i64,
    xp: f64,
    gold: u64,
    kills: u64,
    actions: u64,
}

impl Sample {
    fn value(self, rate: Rate) -> f64 {
        match rate {
            Rate::Xp => self.xp,
            Rate::Gold => self.gold as f64,
            Rate::Kills => self.kills as f64,
            Rate::Actions => self.actions as f64,
        }
    }

    fn rate_since(self, start: Self, metric: Rate) -> Option<f64> {
        let ms = self.at.saturating_sub(start.at);
        (ms > 0).then(|| (self.value(metric) - start.value(metric)) * HOUR_MS as f64 / ms as f64)
    }
}

impl Player {
    pub fn best_hunt_streak(&self) -> u64 {
        self.previous_hunt_best.max(self.hunt_streak)
    }

    fn record_counters(&self) -> Totals {
        BTreeMap::from([
            (Measure::Kills, self.stats.kills as f64),
            (Measure::Gold, self.stats.earned as f64),
            (Measure::Actions, self.stats.actions as f64),
            (Measure::Slayer, self.slayer.completed as f64),
        ])
    }

    fn record_totals(&self) -> Totals {
        let mut totals = self.record_counters();
        for (key, value) in &mut totals {
            let start = self.records.start.get(key).copied().unwrap_or(*value);
            if *value >= start {
                *value -= start;
            }
        }
        totals.insert(Measure::Floor, self.records.floor as f64);
        totals.insert(
            Measure::Damage,
            if self.records.week.is_some() && self.records.week == self.weekly.week {
                self.weekly.dealt
            } else {
                0.
            },
        );
        totals
    }

    pub fn weekly_records(&self) -> impl Iterator<Item = RecordRow> + '_ {
        let totals = self.record_totals();
        Measure::ALL.into_iter().map(move |measure| {
            let current = totals[&measure];
            RecordRow {
                measure,
                current,
                last: self
                    .records
                    .last
                    .as_ref()
                    .map(|last| last.get(&measure).copied().unwrap_or(0.)),
                best: self
                    .records
                    .best
                    .get(&measure)
                    .copied()
                    .unwrap_or(0.)
                    .max(current),
            }
        })
    }

    pub(crate) fn ensure_records(&mut self) {
        let week = self.calendar.week();
        if self.records.week == Some(week) {
            return;
        }
        // Close out the recorded week before the weekly boss clears its damage.
        if self.records.week.is_some() {
            self.update_record_bests();
            self.records.last = Some(self.record_totals());
        }
        self.records.week = Some(week);
        self.records.start = self.record_counters();
        self.records.floor = 0;
        self.records.announced.clear();
    }

    fn update_record_bests(&mut self) -> Vec<&'static str> {
        let mut broken = Vec::new();
        for (measure, value) in self.record_totals() {
            let best = self.records.best.entry(measure).or_default();
            if value > *best {
                if *best > 0.
                    && self.records.last.is_some()
                    && self.records.announced.insert(measure)
                {
                    broken.push(measure.label());
                }
                *best = value;
            }
        }
        broken
    }

    pub(crate) fn tick_records(&mut self) {
        let broken = self.update_record_bests();
        if !broken.is_empty() {
            self.announce_moment(
                crate::recap::MomentKind::Success,
                "laurel-crown",
                format!("Best week! {}", broken.join(" · ")),
            );
        }
    }

    pub(crate) fn record_tower_floor(&mut self, floor: u64) {
        self.records.floor = self.records.floor.max(floor);
    }

    pub(crate) fn carry_records_to(&mut self, next: &mut Self) {
        self.update_record_bests();
        next.records = self.records.clone();
        next.records.start.insert(Measure::Slayer, 0.);
        next.history = self.history.clone();
    }

    pub(crate) fn sample_statistics(&mut self, reopening: bool) {
        let at = self.calendar.at;
        if at == 0
            || self.history.back().is_some_and(|last| {
                at <= last.at || (!reopening && at.saturating_sub(last.at) < SAMPLE_MS)
            })
        {
            return;
        }
        if self.history.len() >= MAX_SAMPLES {
            self.history.pop_front();
        }
        self.history.push_back(Sample {
            at,
            xp: self.skill_xp.values().sum::<f64>().round(),
            gold: self.stats.earned,
            kills: self.stats.kills,
            actions: self.stats.actions,
        });
    }

    /// Through the most recent sample, using the closest sample at least an hour
    /// earlier, or the earliest available sample if the history is shorter.
    pub fn recent_rate(&self, metric: Rate) -> Option<f64> {
        let end = *self.history.back()?;
        let start = self
            .history
            .iter()
            .rev()
            .find(|p| end.at.saturating_sub(p.at) >= HOUR_MS)
            .or_else(|| self.history.front())?;
        end.rate_since(*start, metric)
    }

    pub fn rate_history(&self, metric: Rate) -> Vec<(i64, f64)> {
        self.history
            .iter()
            .zip(self.history.iter().skip(1))
            .filter(|(_, end)| self.calendar.at.saturating_sub(end.at) <= 24 * HOUR_MS)
            .filter_map(|(start, end)| Some((end.at, end.rate_since(*start, metric)?.max(0.))))
            .collect()
    }
}
