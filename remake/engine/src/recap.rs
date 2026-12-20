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
    pub fn new(p: &Player, away: f64, cap: f64) -> Self {
        let activity = match p.activity.as_ref() {
            Some(Activity::Skill(s)) => Some(OfflineActivity::Skill {
                skill: s.skill.clone(),
                action: s.action.clone(),
            }),
            Some(Activity::Combat(f)) if f.kind == FightKind::Tower => {
                Some(OfflineActivity::Tower { floor: f.floor })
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

    pub fn finish(self, p: &Player, credited: f64) -> Recap {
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
