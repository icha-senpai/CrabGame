use crate::{
    Draw, Player, Plot,
    calendar::Seeded,
    catalog::{DATA, Drop, Mods, Monster, Stock},
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DAY: i64 = 86_400_000;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FestivalRules {
    pub seasons: Vec<Season>,
    pub fairs: Vec<Fair>,
    pub tokens: Tokens,
    pub track: Vec<Stage>,
    pub fair_track: Vec<Stage>,
    pub market: Vec<Market>,
    pub tower_mult: u64,
    pub omen_mult: f64,
    pub bloom_crop: String,
    pub bloom_score: BloomScore,
    pub free_seeds: u64,
    pub log_value: Stock,
    pub bonfire_levels: Vec<u64>,
    pub bonfire_tokens: f64,
    pub sunfish: Special,
    pub stand_requests: usize,
    pub stand_reward: StandReward,
    pub giant: Special,
    pub wraith: Wraith,
    pub gifts: BTreeMap<String, Gift>,
    pub gift_points: u64,
}
#[derive(Deserialize)]
pub struct Season {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub tint: String,
    pub start: [u32; 2],
    pub end: [u32; 2],
    pub mods: Mods,
    pub shop: Vec<Shelf>,
}
#[derive(Deserialize)]
pub struct Fair {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub tint: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    pub action_chance: f64,
    pub kill_chance: f64,
    pub boss: u64,
    pub task: u64,
}
#[derive(Deserialize)]
pub struct Stage {
    pub pts: u64,
    pub reward: Reward,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Reward {
    pub gold: u64,
    pub tokens: u64,
    pub items: Stock,
}
#[derive(Deserialize)]
pub struct Shelf {
    pub id: String,
    pub kind: String,
    pub r#ref: String,
    pub cost: u64,
    pub qty: Option<u64>,
}
#[derive(Deserialize)]
pub struct Market {
    pub id: String,
    pub item: String,
    pub qty: u64,
    pub gold: u64,
    pub stock: u64,
}
#[derive(Deserialize)]
pub struct BloomScore {
    pub base: u64,
    pub soil: Vec<u64>,
    pub bountiful: u64,
    pub season: u64,
}
#[derive(Deserialize)]
pub struct Special {
    pub item: String,
    pub points: u64,
    pub tokens: u64,
    pub chance: Option<f64>,
}
#[derive(Deserialize)]
pub struct StandReward {
    pub points: Vec<u64>,
    pub tokens: u64,
}
#[derive(Deserialize)]
pub struct Wraith {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub points: u64,
    pub tokens: u64,
}
#[derive(Deserialize)]
pub struct Gift {
    pub likes: Vec<String>,
    pub gives: Stock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Window {
    pub index: usize,
    pub year: i32,
    pub month: u32,
    pub start: i64,
    pub end: i64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Festivals {
    pub key: String,
    pub tokens: u64,
    pub earned: u64,
    pub points: u64,
    pub claimed: BTreeSet<usize>,
    pub cosmetics: BTreeSet<String>,
    pub seeds_day: String,
    pub blooms: u64,
    pub best_bloom: u64,
    pub fed: u64,
    pub sunfish: u64,
    pub stand_day: String,
    pub stand: Vec<Request>,
    pub giants: u64,
    pub wraiths: u64,
    pub gifts: BTreeMap<String, String>,
    pub tracks_done: u64,
    pub blooms_total: u64,
    pub wraith_total: u64,
    pub fair_key: String,
    pub fair_points: u64,
    pub fair_claimed: BTreeSet<usize>,
    pub fair_bought: BTreeMap<String, u64>,
    pub fairs_done: u64,
    #[serde(default)]
    pub best_place: Option<usize>,
}
pub struct FestivalPlace {
    pub name: String,
    pub guild: Option<String>,
    pub hero: bool,
    pub points: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub item: String,
    pub qty: u64,
    pub done: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum FestivalCommand {
    Track {
        key: String,
        index: usize,
    },
    Shop {
        key: String,
        id: String,
    },
    FairTrack {
        key: String,
        index: usize,
    },
    Market {
        key: String,
        id: String,
    },
    Seeds,
    Feed {
        log: String,
        qty: u64,
    },
    Stand {
        day: String,
        index: usize,
        item: String,
    },
    Giants,
    Gift {
        person: String,
        item: String,
    },
}

fn midnight(year: i32, month: u32, day: u32, offset: i32) -> Option<i64> {
    Some(
        NaiveDate::from_ymd_opt(year, month + 1, day)?
            .and_hms_opt(0, 0, 0)?
            .and_utc()
            .timestamp_millis()
            - i64::from(offset) * 60_000,
    )
}
fn season_window(index: usize, year: i32, offset: i32) -> Option<Window> {
    let s = &DATA.festivals.seasons[index];
    let [start_month, start_day] = s.start;
    Some(Window {
        index,
        year,
        month: start_month,
        start: midnight(year, start_month, start_day, offset)?,
        end: midnight(
            year + i32::from(s.end[0] < start_month),
            s.end[0],
            s.end[1],
            offset,
        )?,
    })
}
fn season_at(at: i64, year: i32, offset: i32) -> Option<Window> {
    DATA.festivals
        .seasons
        .iter()
        .enumerate()
        .flat_map(|(i, _)| [year - 1, year].map(move |y| (i, y)))
        .filter_map(|(i, y)| season_window(i, y, offset))
        .find(|w| at >= w.start && at < w.end)
}
fn fair_window(year: i32, month: u32, offset: i32) -> Option<Window> {
    let dow = NaiveDate::from_ymd_opt(year, month + 1, 1)?
        .weekday()
        .num_days_from_sunday();
    let start = midnight(year, month, 8 + (12 - dow) % 7, offset)?;
    let end = start + 3 * DAY;
    if season_at(start, year, offset).is_some() || season_at(end - 1, year, offset).is_some() {
        return None;
    }
    Some(Window {
        index: month as usize % DATA.festivals.fairs.len(),
        year,
        month,
        start,
        end,
    })
}
pub(crate) fn calendar_windows(
    at: i64,
    date: DateTime<Utc>,
    offset: i32,
) -> (Option<Window>, Option<Window>) {
    let year = date.year();
    let season = season_at(at, year, offset);
    let fair = fair_window(year, date.month0(), offset).filter(|w| at >= w.start && at < w.end);
    (season, fair)
}
impl Player {
    pub fn festival_window(&self) -> Option<&Window> {
        self.calendar.festival.as_ref()
    }
    pub fn festival(&self) -> Option<&'static Season> {
        DATA.festivals.seasons.get(self.festival_window()?.index)
    }
    pub fn fair(&self) -> Option<&'static Fair> {
        DATA.festivals.fairs.get(self.calendar.fair.as_ref()?.index)
    }
    pub fn festival_is(&self, id: &str) -> bool {
        self.festival().is_some_and(|s| s.id == id)
    }
    pub fn fair_is(&self, id: &str) -> bool {
        self.fair().is_some_and(|f| f.id == id)
    }
    pub fn festival_claimable(&self) -> usize {
        let r = &DATA.festivals;
        let s = &self.festivals;
        if self.festival().is_some() {
            r.track
                .iter()
                .enumerate()
                .filter(|(i, stage)| !s.claimed.contains(i) && s.points >= stage.pts)
                .count()
                + usize::from(self.festival_seed_ready())
        } else if self.fair().is_some() {
            r.fair_track
                .iter()
                .enumerate()
                .filter(|(i, stage)| !s.fair_claimed.contains(i) && s.fair_points >= stage.pts)
                .count()
        } else {
            0
        }
    }
    pub fn season_windows(&self) -> Vec<(&'static Season, Window)> {
        let offset = self.calendar.offset_minutes;
        let at = self.calendar.at;
        let year = DateTime::from_timestamp_millis(at + i64::from(offset) * 60_000)
            .map_or(1970, |date| date.year());
        let mut out: Vec<_> = DATA
            .festivals
            .seasons
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                [year - 1, year, year + 1]
                    .into_iter()
                    .filter_map(|year| season_window(i, year, offset))
                    .find(|w| w.end > at)
                    .map(|w| (f, w))
            })
            .collect();
        out.sort_by_key(|(_, w)| w.start);
        out
    }
    pub(crate) fn ensure_festivals(&mut self) {
        if let Some(w) = self.festival_window() {
            let key = format!("{}-{}", DATA.festivals.seasons[w.index].id, w.year);
            if self.festivals.key != key {
                let s = &mut self.festivals;
                *s = Festivals {
                    key,
                    cosmetics: std::mem::take(&mut s.cosmetics),
                    tracks_done: s.tracks_done,
                    blooms_total: s.blooms_total,
                    wraith_total: s.wraith_total,
                    fair_key: std::mem::take(&mut s.fair_key),
                    fair_points: s.fair_points,
                    fair_claimed: std::mem::take(&mut s.fair_claimed),
                    fair_bought: std::mem::take(&mut s.fair_bought),
                    fairs_done: s.fairs_done,
                    best_place: s.best_place,
                    ..Festivals::default()
                };
            }
        }
        if let Some(w) = &self.calendar.fair {
            let key = format!(
                "{}-{}-{}",
                DATA.festivals.fairs[w.index].id, w.year, w.month
            );
            if self.festivals.fair_key != key {
                self.festivals.fair_key = key;
                self.festivals.fair_points = 0;
                self.festivals.fair_claimed.clear();
                self.festivals.fair_bought.clear();
            }
        }
    }
    pub fn summer_bonfire(&self) -> usize {
        DATA.festivals
            .bonfire_levels
            .iter()
            .filter(|&&v| self.festivals.fed >= v)
            .count()
            .saturating_sub(1)
    }
    pub fn festival_ranking(&self) -> Vec<FestivalPlace> {
        let Some(window) = self.festival_window() else {
            return vec![];
        };
        let days = (self.calendar.at - window.start).max(0) as f64 / DAY as f64;
        let mut ranked = self
            .guilds
            .list
            .iter()
            .flat_map(|g| {
                self.founding_roster(g)
                    .into_iter()
                    .filter(|m| !m.hero)
                    .take(2)
                    .map(move |m| {
                        let pace = 10.
                            + f64::from(m.level) * 0.5
                            + g.tier as f64 * 5.
                            + (g.seed % 13) as f64;
                        FestivalPlace {
                            name: m.name,
                            guild: Some(g.name()),
                            hero: false,
                            points: (pace * days).round() as u64,
                        }
                    })
            })
            .collect::<Vec<_>>();
        ranked.push(FestivalPlace {
            name: self.profile.name.clone(),
            guild: None,
            hero: true,
            points: self.festivals.points,
        });
        ranked.sort_by_key(|row| std::cmp::Reverse((row.points, row.hero)));
        ranked
    }
    pub(crate) fn record_festival_place(&mut self) {
        if self.festival().is_some()
            && let Some(i) = self.festival_ranking().iter().position(|row| row.hero)
        {
            let place = i + 1;
            self.festivals.best_place = Some(
                self.festivals
                    .best_place
                    .map_or(place, |best| best.min(place)),
            );
        }
    }
    fn token_increase(&self) -> f64 {
        if self.festival_is("summer") {
            1. + self.summer_bonfire() as f64 * DATA.festivals.bonfire_tokens
        } else {
            1.
        }
    }
    fn festival_points(&mut self, points: u64) {
        if self.festival().is_some() {
            self.festivals.points +=
                (points as f64 * (1. + self.modifier("festPoints"))).round() as u64;
        }
    }
    pub(crate) fn festival_tokens(&mut self, tokens: u64) {
        if self.festival().is_none() {
            return;
        }
        self.festivals.tokens += tokens;
        self.festivals.earned += tokens;
        self.festival_points(tokens);
    }
    pub(crate) fn festival_action(&mut self, seconds: f64, draw: &mut impl Draw) {
        if self.festival().is_some()
            && draw.unit()
                < DATA.festivals.tokens.action_chance * self.token_increase() * seconds / 3.
        {
            self.festival_tokens(1);
        }
    }
    pub(crate) fn festival_kill(&mut self, monster: &Monster, draw: &mut impl Draw) {
        if self.festival().is_some() {
            if monster.boss {
                self.festival_tokens(DATA.festivals.tokens.boss);
            } else if draw.unit() < DATA.festivals.tokens.kill_chance * self.token_increase() {
                self.festival_tokens(1);
            }
        }
    }
    pub(crate) fn festival_fish(&mut self, fish: &str) {
        if self.fair_is("derby") {
            self.festivals.fair_points +=
                (f64::from(DATA.fish[fish].lvl) / 5.).round().max(1.) as u64;
        }
        let sunfish = &DATA.festivals.sunfish;
        if self.festival_is("summer") && fish == sunfish.item {
            self.festivals.sunfish += 1;
            self.festival_points(sunfish.points);
            self.festival_tokens(sunfish.tokens);
        }
    }
    pub(crate) fn festival_harvest(&mut self, plot: &Plot, qty: u64, draw: &mut impl Draw) {
        let rules = &DATA.festivals;
        if self.festival_is("spring") && plot.crop == rules.bloom_crop {
            let b = &rules.bloom_score;
            let score = (b.base
                + b.soil.get(plot.soil as usize).copied().unwrap_or(0)
                + if self.crop_in_season(&plot.crop) {
                    b.season
                } else {
                    0
                })
                * if plot.event.as_deref() == Some("bountiful") {
                    b.bountiful
                } else {
                    1
                };
            self.festivals.blooms += qty;
            self.festivals.blooms_total += qty;
            self.festivals.best_bloom = self.festivals.best_bloom.max(score);
            self.festival_points(score * qty);
            self.festival_tokens(qty);
        }
        if self.festival_is("harvest") && draw.unit() < rules.giant.chance.unwrap_or(0.) {
            self.add_item(&rules.giant.item, 1);
        }
    }
    pub(crate) fn ensure_stand(&mut self) {
        let day = self.calendar.day_key();
        if !self.festival_is("harvest") || self.festivals.stand_day == day {
            return;
        }
        let mut rng = Seeded::new(&format!("stand{day}{}", self.created_at));
        let mut crops: Vec<_> = DATA
            .crops_in_order
            .iter()
            .filter(|id| {
                let c = &DATA.crops[*id];
                !c.hybrid && !c.festival && c.lvl <= self.level("farming") + 5
            })
            .map(|id| Request {
                item: id.clone(),
                qty: rng.integer([10, 25]),
                done: false,
            })
            .collect();
        crops.extend(
            DATA.actions
                .iter()
                .filter(|a| {
                    a.skill == "cooking" && a.lvl <= self.level("cooking") && a.out.len() == 1
                })
                .filter_map(|a| a.out.first().map(|(id, _)| id))
                .filter(|id| !DATA.items[*id].festival)
                .map(|id| Request {
                    item: id.clone(),
                    qty: rng.integer([5, 12]),
                    done: false,
                }),
        );
        let mut requests = Vec::new();
        while requests.len() < DATA.festivals.stand_requests && !crops.is_empty() {
            requests.push(crops.remove(rng.integer([0, crops.len() as u64 - 1]) as usize));
        }
        self.festivals.stand_day = day;
        self.festivals.stand = requests;
    }
    pub fn frost_wraith(&self) -> Monster {
        let w = &DATA.festivals.wraith;
        let cl = u64::from(self.combat_level());
        let level = cl as f64;
        Monster {
            id: w.id.clone(),
            name: w.name.clone(),
            icon: w.icon.clone(),
            hp: (8. + level * 1.6).round(),
            att: (2. + level * 0.7).round(),
            def: (2. + level * 0.7).round(),
            max_hit: (1. + level * 0.12).round().max(1.),
            speed: 2.6,
            gold: [cl, cl * 3],
            drops: vec![Drop {
                item: "ice_shard".into(),
                chance: 0.25,
                qty: [1, 2],
            }],
            weak: Some("magic".into()),
            respawn: None,
            req_quest: None,
            slayer: None,
            boss: false,
        }
    }
    pub(crate) fn festival_wraith_win(&mut self) {
        if !self.festival_is("winter") {
            return;
        }
        self.festivals.wraiths += 1;
        self.festivals.wraith_total += 1;
        self.festival_points(DATA.festivals.wraith.points);
        self.festival_tokens(DATA.festivals.wraith.tokens);
    }
    pub fn festival_owned(&self, item: &Shelf) -> bool {
        match item.kind.as_str() {
            "pet" => self.pets.care.contains_key(&item.r#ref),
            "item" => false,
            _ => self
                .festivals
                .cosmetics
                .contains(&format!("{}:{}", item.kind, item.r#ref)),
        }
    }
    pub fn festival_seed_ready(&self) -> bool {
        self.festival_is("spring") && self.festivals.seeds_day != self.calendar.day_key()
    }
    pub fn can_gift(&self, person: &str, item: &str) -> bool {
        self.festival_is("winter")
            && self.qty(item) > 0
            && DATA
                .story
                .people
                .iter()
                .any(|who| who.id == person && self.chapter_unlocked(&who.met))
            && DATA
                .festivals
                .gifts
                .get(person)
                .is_some_and(|g| g.likes.iter().any(|id| id == item))
            && self
                .festivals
                .gifts
                .get(person)
                .is_none_or(|day| day != &self.calendar.day_key())
    }
    pub(crate) fn festival_command(&mut self, order: FestivalCommand) -> Result<(), String> {
        self.ensure_festivals();
        let rules = &DATA.festivals;
        const CLOSED: &str = "This festival activity is not available.";
        match order {
            FestivalCommand::Track { key, index } => {
                let rule = rules
                    .track
                    .get(index)
                    .filter(|r| {
                        self.festival().is_some()
                            && self.festivals.key == key
                            && self.festivals.points >= r.pts
                            && !self.festivals.claimed.contains(&index)
                    })
                    .ok_or(CLOSED)?;
                self.festivals.claimed.insert(index);
                self.festivals.tokens += rule.reward.tokens;
                self.festivals.earned += rule.reward.tokens;
                for (id, qty) in &rule.reward.items {
                    self.add_item(id, *qty);
                }
                if self.festivals.claimed.len() == rules.track.len() {
                    self.festivals.tracks_done += 1;
                }
            }
            FestivalCommand::FairTrack { key, index } => {
                let rule = rules
                    .fair_track
                    .get(index)
                    .filter(|r| {
                        self.fair().is_some()
                            && self.festivals.fair_key == key
                            && self.festivals.fair_points >= r.pts
                            && !self.festivals.fair_claimed.contains(&index)
                    })
                    .ok_or(CLOSED)?;
                self.festivals.fair_claimed.insert(index);
                self.add_gold(rule.reward.gold as f64);
                for (id, qty) in &rule.reward.items {
                    self.add_item(id, *qty);
                }
                if self.festivals.fair_claimed.len() == rules.fair_track.len() {
                    self.festivals.fairs_done += 1;
                }
            }
            FestivalCommand::Shop { key, id } => {
                let row = self
                    .festival()
                    .filter(|_| self.festivals.key == key)
                    .and_then(|s| {
                        s.shop.iter().find(|row| {
                            row.id == id
                                && !self.festival_owned(row)
                                && self.festivals.tokens >= row.cost
                        })
                    })
                    .ok_or(CLOSED)?;
                self.festivals.tokens -= row.cost;
                match row.kind.as_str() {
                    "item" => self.add_item(&row.r#ref, row.qty.unwrap_or(1)),
                    "pet" => self.pets.admit(row.r#ref.clone(), self.calendar.at),
                    _ => {
                        self.festivals
                            .cosmetics
                            .insert(format!("{}:{}", row.kind, row.r#ref));
                    }
                }
            }
            FestivalCommand::Market { key, id } => {
                let row = rules
                    .market
                    .iter()
                    .find(|r| {
                        r.id == id
                            && self.fair_is("market")
                            && self.festivals.fair_key == key
                            && self.gold >= r.gold as f64
                            && self.festivals.fair_bought.get(&id).copied().unwrap_or(0) < r.stock
                    })
                    .ok_or(CLOSED)?;
                self.gold -= row.gold as f64;
                *self.festivals.fair_bought.entry(id).or_default() += 1;
                self.add_item(&row.item, row.qty);
                self.festivals.fair_points += (row.gold + 50) / 100;
            }
            FestivalCommand::Seeds => {
                if !self.festival_seed_ready() {
                    return Err(CLOSED.into());
                }
                self.festivals.seeds_day = self.calendar.day_key();
                self.add_item(&format!("{}_seed", rules.bloom_crop), rules.free_seeds);
            }
            FestivalCommand::Feed { log, qty } => {
                let n = qty.min(self.qty(&log));
                let v = rules
                    .log_value
                    .get(&log)
                    .filter(|_| self.festival_is("summer") && n > 0)
                    .ok_or(CLOSED)?
                    * n;
                self.remove_item(&log, n);
                self.festivals.fed += v;
                self.festival_points(v);
            }
            FestivalCommand::Stand { day, index, item } => {
                self.ensure_stand();
                let r = self
                    .festivals
                    .stand
                    .get(index)
                    .filter(|r| {
                        self.festival_is("harvest")
                            && self.festivals.stand_day == day
                            && r.item == item
                            && !r.done
                            && self.qty(&item) >= r.qty
                    })
                    .ok_or(CLOSED)?;
                self.remove_item(&item, r.qty);
                self.festivals.stand[index].done = true;
                self.festival_points(rules.stand_reward.points[index]);
                self.festival_tokens(rules.stand_reward.tokens);
            }
            FestivalCommand::Giants => {
                let n = self.qty(&rules.giant.item);
                if !self.festival_is("harvest") || n == 0 {
                    return Err(CLOSED.into());
                }
                self.remove_item(&rules.giant.item, n);
                self.festivals.giants += n;
                self.festival_points(rules.giant.points * n);
                self.festival_tokens(rules.giant.tokens * n);
            }
            FestivalCommand::Gift { person, item } => {
                if !self.can_gift(&person, &item) {
                    return Err(CLOSED.into());
                }
                self.remove_item(&item, 1);
                self.festival_points(rules.gift_points);
                for (id, qty) in &rules.gifts[&person].gives {
                    self.add_item(id, *qty);
                }
                self.festivals.gifts.insert(person, self.calendar.day_key());
            }
        }
        Ok(())
    }
}
