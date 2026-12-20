use crate::{
    Activity, Draw, FightKind, Player,
    calendar::{WorldDraw, browser_random_order},
    catalog::{DATA, Monster, Stock},
    enigmas::index,
    guild_leadership::ForgeDuel,
    guild_news::GuildNewsKind,
    guilds::Guild,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DAY: i64 = 86_400_000;
const NEWS_FRESH_MS: f64 = 6. * 3_600_000.;
const fn start(week: i64) -> i64 {
    (week * 7 - 3) * DAY
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub rewards: Vec<Reward>,
    pub rest: Reward,
    pub pace: Pace,
    pub styles: Vec<String>,
    pub burst: Burst,
    pub shadows: usize,
    pub shadow: [f64; 2],
    pub rival_every: [f64; 2],
    pub rival_window: i64,
    pub rival_strength: f64,
    pub fallen_strength: f64,
}
#[derive(Deserialize)]
pub struct Reward {
    pub marks: u64,
    pub items: Stock,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pace {
    pub base: f64,
    pub per_tier: f64,
    pub low: f64,
    pub spread: f64,
    pub push: f64,
}
#[derive(Deserialize)]
pub struct Burst {
    pub chance: f64,
    pub share: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct League {
    pub week: i64,
    pub base: Stock,
    pub result: Option<ResultRow>,
    pub day: Option<i64>,
    pub day_places: BTreeMap<String, usize>,
    #[serde(default)]
    seen_deals: BTreeSet<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultRow {
    pub week: i64,
    pub place: usize,
    pub guild: String,
    pub claimed: bool,
}
pub struct Standing<'a> {
    pub guild: &'a Guild,
    pub gain: u64,
    pub mine: bool,
    pub shadow: bool,
    pub moved: i32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rival {
    pub name: String,
    pub role: String,
    pub at: i64,
    pub until: i64,
    pub forge: Option<ForgeDuel>,
    pub fallen: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "action")]
pub enum LeagueCommand {
    Claim { week: i64 },
    Defend { at: i64 },
}

struct LeaguePlan {
    weekly: f64,
    style: &'static str,
    deals: [Option<LeagueDeal>; 7],
}

struct LeagueDeal {
    at: f64,
    renown: u64,
}

fn league_plan(g: &Guild, week: i64) -> LeaguePlan {
    let r = &DATA.league;
    let p = &r.pace;
    let mut rng = WorldDraw::new(g.seed + week * 131);
    let weekly = (p.base + p.per_tier * g.tier as f64) * (p.low + rng.unit() * p.spread) * p.push;
    let style = &r.styles[index(&mut rng, r.styles.len())];
    let deals = std::array::from_fn(|day| {
        (rng.unit() < r.burst.chance).then(|| LeagueDeal {
            at: start(week) as f64 + (day as f64 + rng.unit()) * DAY as f64,
            renown: (weekly * r.burst.share * (0.6 + rng.unit() * 0.8)).round() as u64,
        })
    });
    LeaguePlan {
        weekly,
        style,
        deals,
    }
}

impl Player {
    pub(crate) fn npc_league_gain(&self, g: &Guild, at: i64, week: i64) -> u64 {
        let plan = league_plan(g, week);
        let t = ((at - start(week)) as f64 / (7 * DAY) as f64).clamp(0., 1.);
        let mut value = plan.weekly
            * match plan.style {
                "sprinter" => 1. - (1. - t).powi(2),
                "closer" => t.powf(1.7),
                _ => t,
            };
        for deal in plan
            .deals
            .into_iter()
            .flatten()
            .filter(|d| d.at <= at as f64)
        {
            value += deal.renown as f64;
        }
        value.round() as u64
    }
    pub(crate) fn guild_league_renown(&self, g: &Guild) -> u64 {
        let leadership = &self.guilds.leadership;
        leadership.league_renown.get(&g.id).copied().unwrap_or(0)
            + leadership
                .league
                .as_ref()
                .filter(|_| !self.leads_guild(&g.id))
                .map_or(0, |l| self.npc_league_gain(g, self.calendar.at, l.week))
    }
    fn league_table_at<'a>(&'a self, l: &League, at: i64) -> Vec<Standing<'a>> {
        let mine = self.guilds.leadership.leader.as_deref();
        let my_gain = mine
            .and_then(|id| {
                self.guild(id).map(|g| {
                    self.guild_renown(g)
                        .saturating_sub(l.base.get(id).copied().unwrap_or(0))
                })
            })
            .unwrap_or(0);
        let mut shadows = BTreeMap::new();
        if let Some(id) = mine {
            let mut draw = WorldDraw::new(l.week * 7 + id.len() as i64 * 13);
            let mut others = self
                .guilds
                .list
                .iter()
                .filter(|g| g.id != id)
                .collect::<Vec<_>>();
            browser_random_order(&mut others, &mut draw);
            let [low, high] = DATA.league.shadow;
            for g in others.into_iter().take(DATA.league.shadows) {
                shadows.insert(g.id.as_str(), low + draw.unit() * (high - low));
            }
        }
        let mut table = self
            .guilds
            .list
            .iter()
            .map(|g| {
                let my = mine == Some(g.id.as_str());
                let shadow = shadows.get(g.id.as_str());
                let gain = if my {
                    my_gain
                } else {
                    self.npc_league_gain(g, at, l.week)
                        .max(shadow.map_or(0, |rate| (my_gain as f64 * rate).round() as u64))
                };
                Standing {
                    guild: g,
                    gain,
                    mine: my,
                    shadow: shadow.is_some(),
                    moved: 0,
                }
            })
            .collect::<Vec<_>>();
        table.sort_by_key(|s| std::cmp::Reverse(s.gain));
        for (i, r) in table.iter_mut().enumerate() {
            let place = i + 1;
            r.moved = l.day_places.get(&r.guild.id).copied().unwrap_or(place) as i32 - place as i32;
        }
        table
    }
    pub fn league_table(&self) -> Vec<Standing<'_>> {
        self.guilds
            .leadership
            .league
            .as_ref()
            .map_or_else(Vec::new, |l| self.league_table_at(l, self.calendar.at))
    }
    pub fn league_reset(&self) -> i64 {
        start(self.roam_week() + 1) - self.calendar.at
    }
    pub(crate) fn ensure_league(&mut self) {
        if self.guilds.list.is_empty() {
            return;
        }
        let week = self.roam_week();
        let day = self.calendar.at.div_euclid(DAY);
        let h = &mut self.guilds.leadership;
        let l = h.league.get_or_insert_with(|| League {
            week,
            base: Stock::new(),
            result: None,
            day: None,
            day_places: BTreeMap::new(),
            seen_deals: BTreeSet::new(),
        });
        if l.week != week {
            let week_old = l.week;
            let table = self.league_table_at(
                self.guilds.leadership.league.as_ref().expect("league"),
                start(week_old + 1) - 1,
            );
            let mut result = None;
            let mut gains = vec![];
            for (i, row) in table.into_iter().enumerate() {
                if row.mine {
                    result = Some(ResultRow {
                        week: week_old,
                        place: i + 1,
                        guild: row.guild.id.clone(),
                        claimed: false,
                    });
                } else {
                    gains.push((row.guild.id.clone(), row.gain));
                }
            }
            let h = &mut self.guilds.leadership;
            let l = h.league.as_mut().expect("league");
            l.result = result.or_else(|| l.result.take().filter(|r| !r.claimed));
            l.week = week;
            l.base.clear();
            l.day = None;
            l.day_places.clear();
            l.seen_deals.clear();
            for (id, gain) in gains {
                *h.league_renown.entry(id).or_default() += gain;
            }
        }
        if self
            .guilds
            .leadership
            .league
            .as_ref()
            .is_some_and(|l| l.base.is_empty())
        {
            let base = self
                .guilds
                .list
                .iter()
                .map(|g| (g.id.clone(), self.guild_renown(g)))
                .collect();
            self.guilds.leadership.league.as_mut().expect("league").base = base;
        }
        if self
            .guilds
            .leadership
            .league
            .as_ref()
            .is_some_and(|l| l.day != Some(day))
        {
            let places = self
                .league_table()
                .into_iter()
                .enumerate()
                .map(|(i, row)| (row.guild.id.clone(), i + 1))
                .collect();
            let l = self.guilds.leadership.league.as_mut().expect("league");
            l.day = Some(day);
            l.day_places = places;
        }
    }
    pub(crate) fn tick_league_news(&mut self) {
        let leadership = &mut self.guilds.leadership;
        let (Some(mine), Some(league)) = (&leadership.leader, &mut leadership.league) else {
            return;
        };
        let now = self.calendar.at;
        // Same draws and order as the standings. Mark past deals seen even if
        // they are too old to report, so revisiting a hall cannot replay them.
        for g in self.guilds.list.iter().filter(|g| &g.id != mine) {
            for (i, deal) in league_plan(g, league.week)
                .deals
                .into_iter()
                .flatten()
                .enumerate()
            {
                if deal.at <= now as f64
                    && league.seen_deals.insert(format!("{}:{i}", g.id))
                    && now as f64 - deal.at < NEWS_FRESH_MS
                {
                    leadership.news.push(
                        now,
                        GuildNewsKind::Deal {
                            guild: g.id.clone(),
                            renown: deal.renown,
                        },
                    );
                }
            }
        }
    }
    pub fn guild_rival(&self) -> Option<&Rival> {
        self.hall()?.rival.as_ref()
    }
    fn rival_fighting(&self) -> bool {
        matches!(&self.activity,Some(Activity::Combat(f))if f.kind==FightKind::GuildRival)
    }
    pub(crate) fn guild_rival_monster(&self, target: &str) -> Option<Monster> {
        let g = self
            .my_guild()
            .filter(|g| g.id == target && g.focus != "artisan")?;
        let r = self.guild_rival()?;
        let factor = if r.fallen {
            DATA.league.fallen_strength
        } else {
            DATA.league.rival_strength
        };
        Some(self.guild_opponent(g, &r.name, true, factor))
    }
    pub(crate) fn tick_guild_rival(&mut self) {
        let Some(g) = self.my_guild().filter(|g| self.leads_guild(&g.id)).cloned() else {
            return;
        };
        let id = &g.id;
        let now = self.calendar.at;
        let r = &DATA.league;
        if let Some(f) = self.guild_rival().and_then(|r| r.forge.as_ref()) {
            if self.guild_progress(&f.task) >= f.task.target {
                self.settle_rival(true);
            } else if now >= f.until {
                self.settle_rival(false);
            }
        }
        if self.guild_rival().is_some_and(|r| now > r.until) && !self.rival_fighting() {
            self.settle_rival(false);
        }
        let Some(h) = self.hall() else {
            return;
        };
        let mut rng = WorldDraw::new(h.renown as i64 + now.div_euclid(DAY));
        let schedule = |draw: &mut WorldDraw| {
            let [a, b] = DATA.league.rival_every;
            now + ((a + draw.unit() * (b - a)) * DAY as f64) as i64
        };
        let old = h.next_rival;
        let first = old.unwrap_or_else(|| schedule(&mut rng));
        let mut next = first;
        let rival =
            if h.rival.is_some() {
                None
            } else if let Some(f) = self.guilds.leadership.fallen.get(id).filter(|f| {
                f.fate == "rival" && !f.returned && f.return_at.is_some_and(|a| now >= a)
            }) {
                Some(Rival {
                    name: f.name.clone(),
                    role: f.role.clone(),
                    at: now,
                    until: now + r.rival_window,
                    forge: None,
                    fallen: true,
                })
            } else if now >= first {
                let pool = self
                    .founding_roster(&g, usize::MAX)
                    .into_iter()
                    .filter(|m| !m.leader && !h.members.iter().any(|x| x.name == m.name))
                    .collect::<Vec<_>>();
                let found = (!pool.is_empty()).then(|| &pool[index(&mut rng, pool.len())]);
                next = schedule(&mut rng);
                found.map(|m| Rival {
                    name: m.name.clone(),
                    role: m.role.clone(),
                    at: now,
                    until: now + r.rival_window,
                    forge: None,
                    fallen: false,
                })
            } else {
                None
            };
        let h = self.guilds.leadership.halls.get_mut(id).expect("led hall");
        h.next_rival = Some(next);
        if let Some(r) = rival {
            self.notice = format!("{} challenges you for the guild seat.", r.name);
            h.rival = Some(r);
        }
    }
    pub(crate) fn settle_rival(&mut self, won: bool) {
        let Some(id) = self.guilds.leadership.leader.clone() else {
            return;
        };
        let Some(h) = self.guilds.leadership.halls.get_mut(&id) else {
            return;
        };
        let Some(r) = h.rival.take() else {
            return;
        };
        if won {
            h.defended += 1;
            self.add_hall_renown(DATA.hall.renown.rival_won * if r.fallen { 2 } else { 1 });
            self.notice = format!("You beat {} and keep the guild seat.", r.name);
        } else {
            h.renown = h.renown.saturating_sub(DATA.hall.renown.rival_lost);
            self.notice = format!("Your guild lost renown to {}. You keep the seat.", r.name);
        }
        if r.fallen
            && let Some(f) = self.guilds.leadership.fallen.get_mut(&id)
        {
            f.returned = true;
            f.fate = "retire".into();
        }
    }
    pub(crate) fn league_command(
        &mut self,
        command: LeagueCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match command {
            LeagueCommand::Claim { week } => {
                self.ensure_league();
                let r = self
                    .guilds
                    .leadership
                    .league
                    .as_mut()
                    .and_then(|l| l.result.as_mut())
                    .filter(|r| r.week == week && !r.claimed)
                    .ok_or("No league reward to claim.")?;
                r.claimed = true;
                let reward = DATA
                    .league
                    .rewards
                    .get(r.place.saturating_sub(1))
                    .unwrap_or(&DATA.league.rest);
                self.guilds.marks += reward.marks;
                for (id, &n) in &reward.items {
                    self.add_item(id, n);
                }
            }
            LeagueCommand::Defend { at } => {
                self.tick_guild_rival();
                let g = self.my_guild().cloned().ok_or("No guild to defend.")?;
                let rival = self
                    .guild_rival()
                    .filter(|r| r.at == at && r.forge.is_none())
                    .ok_or("That rival isn't available.")?;
                if g.focus == "artisan" {
                    let skill = g
                        .asks()
                        .into_iter()
                        .filter_map(|s| s.strip_prefix("xp:"))
                        .rev()
                        .max_by_key(|s| self.level(s))
                        .unwrap_or("smithing");
                    let task = self.make_guild_task(
                        &format!("xp:{skill}"),
                        DATA.guild_leadership.forge_minutes,
                        draw,
                    );
                    let until = self.calendar.at + DATA.guild_leadership.forge_limit;
                    self.guilds
                        .leadership
                        .halls
                        .get_mut(&g.id)
                        .and_then(|h| h.rival.as_mut())
                        .expect("active rival")
                        .forge = Some(ForgeDuel { task, until });
                } else {
                    let _ = rival;
                    self.start_combat(FightKind::GuildRival, g.id, draw)?;
                }
            }
        }
        Ok(())
    }
}
