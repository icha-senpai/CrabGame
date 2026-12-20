//! A recap is the difference around a single, server-owned settlement.
use crate::{Activity, FightKind, Mods, Player, Stock, catalog::DATA, level_from};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recap {
    pub away: f64,
    pub credited: f64,
    pub capped: bool,
    pub cap: f64,
    pub activity: Option<OfflineActivity>,
    pub stopped: bool,
    pub stop_reason: Option<String>,
    pub moments: Vec<RecapMoment>,
    pub items: BTreeMap<String, i64>,
    pub xp: Mods,
    pub levels: BTreeMap<String, LevelGain>,
    pub hero_level: Option<LevelGain>,
    pub gold: f64,
    pub kills: u64,
    pub eaten: u64,
    pub deaths: u64,
    pub tower_tokens: u64,
    pub expeditions: u64,
    pub achievements: Vec<String>,
    pub chapters: Vec<String>,
    pub mythics: BTreeMap<String, u64>,
    pub eggs: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OfflineActivity {
    Skill { skill: String, action: String },
    Combat { name: String },
    Tower { floor: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelGain {
    pub from: u32,
    pub to: u32,
}

impl LevelGain {
    fn between(from: u32, to: u32) -> Option<Self> {
        (to > from).then_some(Self { from, to })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MomentKind {
    Mythic,
    Rare,
    Success,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecapMoment {
    pub kind: MomentKind,
    pub icon: String,
    pub text: String,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub(crate) enum MomentFold {
    Repeat,
    Latest(String),
    Achievement { name: String, gold: u64 },
}

#[derive(Debug, Clone, Default)]
pub(crate) struct MomentLog {
    entries: Vec<(RecapMoment, MomentFold)>,
    pub stop_reason: Option<String>,
}

impl MomentLog {
    pub fn push(&mut self, kind: MomentKind, icon: &str, text: &str, fold: MomentFold) {
        // The browser bounds the raw stream before grouping it for display.
        if self.entries.len() < 400 {
            self.entries.push((
                RecapMoment {
                    kind,
                    icon: icon.into(),
                    text: text.into(),
                    count: 1,
                },
                fold,
            ));
        }
    }

    fn highlights(self) -> Vec<RecapMoment> {
        let mut latest = BTreeMap::new();
        for (i, (_, fold)) in self.entries.iter().enumerate() {
            if let MomentFold::Latest(key) = fold {
                latest.insert(key.as_str(), i);
            }
        }
        let mut shown: Vec<(usize, RecapMoment)> = Vec::new();
        let mut by_text = BTreeMap::new();
        let mut achievements = Vec::new();
        let mut gold = 0u64;
        let mut first_achievement = None;

        for (i, (row, fold)) in self.entries.iter().enumerate() {
            match fold {
                MomentFold::Achievement { name, gold: earned } => {
                    first_achievement.get_or_insert((i, row));
                    achievements.push(name.as_str());
                    gold = gold.saturating_add(*earned);
                }
                MomentFold::Latest(key) if latest[key.as_str()] != i => {}
                _ => match by_text.entry(row.text.as_str()) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(shown.len());
                        shown.push((i, row.clone()));
                    }
                    std::collections::btree_map::Entry::Occupied(entry) => {
                        shown[*entry.get()].1.count += 1;
                    }
                },
            }
        }
        if let Some((i, first)) = first_achievement {
            let mut row = first.clone();
            if achievements.len() > 1 {
                row.icon = "trophy".into();
                row.text = format!(
                    "{} achievements: {}{}.",
                    achievements.len(),
                    achievements[..achievements.len().min(5)].join(", "),
                    if achievements.len() > 5 { "…" } else { "" }
                );
            }
            if gold > 0 {
                row.text.push_str(&format!(" +{gold} gold."));
            }
            shown.push((i, row));
        }
        shown.sort_by_key(|(order, row)| (row.kind, *order));
        shown.into_iter().map(|(_, row)| row).collect()
    }
}

pub(crate) struct BeforeAway {
    away: f64,
    cap: f64,
    activity: Option<OfflineActivity>,
    stock: Stock,
    xp: Mods,
    hero_level: u32,
    earned: u64,
    kills: u64,
    eaten: u64,
    deaths: u64,
    tokens: u64,
    expeditions: u64,
    achievements: BTreeSet<String>,
    chapters: BTreeSet<String>,
    mythics: BTreeMap<String, u64>,
    eggs: BTreeMap<String, u64>,
}

impl BeforeAway {
    pub fn new(p: &mut Player, away: f64, cap: f64) -> Self {
        p.alerts.begin_recap();
        let activity = match p.activity.as_ref() {
            Some(Activity::Skill(s)) => Some(OfflineActivity::Skill {
                skill: s.skill.clone(),
                action: s.action.clone(),
            }),
            Some(Activity::Combat(f)) if f.kind == FightKind::Tower => {
                Some(OfflineActivity::Tower { floor: f.floor })
            }
            Some(Activity::Combat(f)) if f.kind == FightKind::Weekly => {
                Some(OfflineActivity::Combat {
                    name: crate::weekly::boss_for_week(
                        p.weekly.week.unwrap_or_else(|| p.calendar.week()),
                    )
                    .name
                    .clone(),
                })
            }
            Some(Activity::Combat(f)) => Some(OfflineActivity::Combat {
                name: p
                    .fight_monster(f)
                    .map_or_else(|| DATA.label(&f.target).to_owned(), |m| m.name.clone()),
            }),
            None => None,
        };
        Self {
            away,
            cap,
            activity,
            stock: p.inventory.clone(),
            xp: p.skill_xp.clone(),
            hero_level: p.hero_level(),
            earned: p.stats.earned,
            kills: p.stats.kills,
            eaten: p.stats.eaten,
            deaths: p.stats.deaths,
            tokens: p.tower.tokens,
            expeditions: p.stats.expeditions,
            achievements: p.story.achievements.keys().cloned().collect(),
            chapters: p.story.chapters.keys().cloned().collect(),
            mythics: p.mythics.clone(),
            eggs: eggs(p),
        }
    }

    pub fn finish(self, p: &mut Player, credited: f64) -> Recap {
        let mut moments = p.alerts.finish_recap();
        let items = self
            .stock
            .keys()
            .chain(p.inventory.keys())
            .filter_map(|id| {
                let delta = p.qty(id) as i64 - self.stock.get(id).copied().unwrap_or(0) as i64;
                (delta != 0).then(|| (id.clone(), delta))
            })
            .collect();
        let mut xp = Mods::new();
        let mut levels = BTreeMap::new();
        for (id, value) in &p.skill_xp {
            let before = self.xp.get(id).copied().unwrap_or(0.);
            if *value != before {
                xp.insert(id.clone(), value - before);
                if let Some(change) = LevelGain::between(level_from(before), level_from(*value)) {
                    levels.insert(id.clone(), change);
                }
            }
        }
        Recap {
            away: self.away,
            cap: self.cap,
            credited,
            capped: self.away > self.cap,
            stopped: self.activity.is_some() && p.activity.is_none(),
            stop_reason: moments.stop_reason.take(),
            moments: moments.highlights(),
            activity: self.activity,
            items,
            xp,
            levels,
            hero_level: LevelGain::between(self.hero_level, p.hero_level()),
            gold: p.stats.earned.saturating_sub(self.earned) as f64,
            kills: p.stats.kills.saturating_sub(self.kills),
            eaten: p.stats.eaten.saturating_sub(self.eaten),
            deaths: p.stats.deaths.saturating_sub(self.deaths),
            tower_tokens: p.tower.tokens.saturating_sub(self.tokens),
            expeditions: p.stats.expeditions.saturating_sub(self.expeditions),
            achievements: p
                .story
                .achievements
                .keys()
                .filter(|id| !self.achievements.contains(*id))
                .cloned()
                .collect(),
            chapters: p
                .story
                .chapters
                .keys()
                .filter(|id| !self.chapters.contains(*id))
                .cloned()
                .collect(),
            mythics: gained(&self.mythics, &p.mythics),
            eggs: gained(&self.eggs, &eggs(p)),
        }
    }
}

fn eggs(p: &Player) -> BTreeMap<String, u64> {
    let mut counts = BTreeMap::new();
    for egg in &p.pets.eggs {
        *counts.entry(egg.pet.clone()).or_default() += 1;
    }
    counts
}

fn gained(before: &BTreeMap<String, u64>, after: &BTreeMap<String, u64>) -> BTreeMap<String, u64> {
    after
        .iter()
        .filter_map(|(id, n)| {
            let n = n.saturating_sub(before.get(id).copied().unwrap_or(0));
            (n > 0).then(|| (id.clone(), n))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_rank_then_keep_event_order_and_fold_the_browser_groups() {
        let mut log = MomentLog::default();
        let mut push = |kind, text, fold| log.push(kind, "sparkles", text, fold);
        use MomentFold::{Achievement, Latest, Repeat};
        use MomentKind::{Mythic, Rare, Success, Warning};
        push(Warning, "Expedition failed.", Repeat);
        push(Success, "Mastery 20", Latest("mining/copper".into()));
        push(Rare, "Egg found.", Repeat);
        push(
            Success,
            "Tireless",
            Achievement {
                name: "Tireless".into(),
                gold: 50,
            },
        );
        push(Rare, "Found a shard.", Repeat);
        push(Mythic, "Found a Mythic.", Repeat);
        push(Rare, "Egg found.", Repeat);
        push(
            Success,
            "Smith",
            Achievement {
                name: "Smith".into(),
                gold: 25,
            },
        );
        push(Success, "Mastery 30", Latest("mining/copper".into()));

        assert_eq!(
            log.highlights()
                .iter()
                .map(|row| (row.text.as_str(), row.count))
                .collect::<Vec<_>>(),
            [
                ("Found a Mythic.", 1),
                ("Egg found.", 2),
                ("Found a shard.", 1),
                ("2 achievements: Tireless, Smith. +75 gold.", 1),
                ("Mastery 30", 1),
                ("Expedition failed.", 1),
            ]
        );
    }

    #[test]
    fn capture_is_bounded_before_grouping() {
        let mut log = MomentLog::default();
        for _ in 0..400 {
            log.push(
                MomentKind::Rare,
                "cosmic-egg",
                "Egg found.",
                MomentFold::Repeat,
            );
        }
        log.push(
            MomentKind::Mythic,
            "sparkles",
            "Too late",
            MomentFold::Repeat,
        );
        let highlights = log.highlights();
        assert_eq!(highlights.len(), 1);
        assert_eq!(highlights[0].count, 400);
    }
}
