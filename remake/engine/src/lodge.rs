use crate::{
    Activity, Draw, FightKind, Player,
    calendar::{WorldDraw, browser_random_order},
    catalog::{Area, DATA, Mods, Monster, Stock},
    get,
    hunt_board::{Perk, monster_level},
    weekly::weekly_stats,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub slots: usize,
    pub poster_every: i64,
    pub poster_lasts: i64,
    pub retry: i64,
    pub stars: Vec<Stars>,
    pub traits: Vec<Trait>,
    pub epithets: Vec<Epithet>,
    pub roamers: Vec<Roamer>,
    pub roam_every: i64,
    pub roam_tracks: u64,
    pub roam_hp: f64,
    pub roam_tiers: Vec<Tier>,
    pub roam_kill: Loot,
    pub craft_skills: Vec<String>,
    pub craft_kinds: Vec<CraftKind>,
    pub craft_superior: Superior,
    pub craft_xp_bonus: f64,
    pub craft_slayer_share: f64,
    pub perks: Vec<Perk>,
}
#[derive(Deserialize)]
pub struct Stars {
    pub hp: f64,
    pub traits: usize,
    pub tracks: u64,
    pub pts: u64,
    pub gold: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trait {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub hp: Option<f64>,
    pub att: Option<f64>,
    pub def: Option<f64>,
    pub max_hit: Option<f64>,
    pub speed: Option<f64>,
}
#[derive(Deserialize)]
pub struct Epithet {
    pub id: String,
    pub name: String,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Roamer {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub color: String,
}
#[derive(Deserialize)]
pub struct Tier {
    pub at: f64,
    #[serde(flatten)]
    pub loot: Loot,
}
#[derive(Deserialize)]
pub struct Loot {
    pub pts: u64,
    pub items: Stock,
}
#[derive(Deserialize)]
pub struct CraftKind {
    pub id: String,
    pub icon: String,
    pub minutes: f64,
    pub min: f64,
    pub pts: f64,
    pub gold: f64,
}
#[derive(Deserialize)]
pub struct Superior {
    pub chance: f64,
    pub mult: f64,
    pub item: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Lodge {
    pub posters: Vec<Poster>,
    pub next_poster: i64,
    pub poster_seq: u64,
    pub trophies: BTreeSet<String>,
    pub named: BTreeMap<String, Named>,
    pub bounties: u64,
    pub beast: Option<Beast>,
    pub roamers: BTreeMap<String, RoamerRecord>,
    pub beast_kills: u64,
    pub craft: Craft,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Poster {
    pub id: u64,
    pub monster: String,
    pub stars: usize,
    pub traits: Vec<String>,
    pub epithet: String,
    pub until: i64,
    pub tracks: u64,
    pub found: bool,
    pub retry_at: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Named {
    pub monster: String,
    pub count: u64,
    pub best: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Beast {
    pub week: i64,
    pub id: String,
    pub level: u32,
    pub max: f64,
    pub hp: f64,
    pub tiers: usize,
    pub tracks: BTreeMap<i64, u64>,
    pub slain: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoamerRecord {
    pub seen: u64,
    pub slain: u64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Craft {
    pub offers: Vec<CraftOffer>,
    pub task: Option<CraftTask>,
    pub streak: u64,
    pub done: u64,
    sequence: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CraftOffer {
    pub id: u64,
    pub kind: String,
    pub skill: String,
    pub target: f64,
    pub superior: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CraftTask {
    pub offer: CraftOffer,
    pub base: f64,
}
pub struct Payout {
    pub points: u64,
    pub gold: f64,
    pub xp: f64,
}
pub struct CraftPayout {
    pub points: u64,
    pub gold: f64,
    pub xp: f64,
    pub slayer: f64,
    pub item: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum LodgeCommand {
    TakeCraft { id: u64 },
    DropCraft { id: u64 },
    RerollCraft,
    BuyPerk { id: String },
}

impl Player {
    fn track_target(&self, tracks: u64) -> u64 {
        if self.slayer.perks.contains("tracker") {
            tracks.div_ceil(2)
        } else {
            tracks
        }
    }
    pub fn poster_tracks(&self, poster: &Poster) -> u64 {
        self.track_target(DATA.lodge.stars[poster.stars - 1].tracks)
    }
    pub fn beast_tracks_needed(&self) -> u64 {
        self.track_target(DATA.lodge.roam_tracks)
    }
    pub fn bounty_pool(&self) -> impl Iterator<Item = &'static Monster> + '_ {
        let level = u64::from(self.combat_level());
        DATA.areas
            .iter()
            .filter(|a| self.area_open(a))
            .flat_map(|a| &a.monsters)
            .filter(move |m| m.slayer.is_none() && monster_level(m) <= level + 10)
    }
    pub(crate) fn ensure_posters(&mut self, draw: &mut impl Draw) {
        let now = self.calendar.at;
        if now == 0 {
            return;
        }
        self.lodge
            .posters
            .retain(|p| p.until > now && DATA.monster(&p.monster).is_some());
        let slots = DATA.lodge.slots + usize::from(self.slayer.perks.contains("board"));
        if now < self.lodge.next_poster {
            return;
        }
        if self.lodge.posters.len() < slots {
            let pool: Vec<_> = self.bounty_pool().collect();
            if pool.is_empty() {
                return;
            }
            while self.lodge.posters.len() < slots {
                let monster = &pool[(draw.unit().powf(0.6) * pool.len() as f64) as usize].id;
                let stars = if draw.unit() < 0.45 {
                    1
                } else if draw.unit() < 0.7 {
                    2
                } else {
                    3
                };
                let mut traits: Vec<_> = DATA.lodge.traits.iter().collect();
                browser_random_order(&mut traits, draw);
                let epithet = &DATA.lodge.epithets
                    [draw.integer([0, DATA.lodge.epithets.len() as u64 - 1]) as usize];
                self.lodge.poster_seq += 1;
                self.lodge.posters.push(Poster {
                    id: self.lodge.poster_seq,
                    monster: monster.clone(),
                    stars,
                    traits: traits
                        .into_iter()
                        .take(DATA.lodge.stars[stars - 1].traits)
                        .map(|t| t.id.clone())
                        .collect(),
                    epithet: epithet.id.clone(),
                    until: now + DATA.lodge.poster_lasts,
                    tracks: 0,
                    found: false,
                    retry_at: 0,
                });
            }
        }
        self.lodge.next_poster = now + DATA.lodge.poster_every;
    }
    pub fn poster_by_target(&self, id: &str) -> Option<&Poster> {
        let id: u64 = id.parse().ok()?;
        self.lodge.posters.iter().find(|p| p.id == id)
    }
    pub fn bounty_open(&self, p: &Poster) -> bool {
        p.found && self.calendar.at >= p.retry_at
    }
    pub fn bounty_name(&self, p: &Poster) -> String {
        let title = DATA
            .lodge
            .epithets
            .iter()
            .find(|e| e.id == p.epithet)
            .map_or("", |e| e.name.as_str());
        let base = DATA
            .monster(&p.monster)
            .map_or(p.monster.as_str(), |m| &m.name);
        format!("{base} “{title}”")
    }
    pub fn bounty_reward(&self, p: &Poster) -> Payout {
        let m = DATA.monster(&p.monster).expect("poster creature");
        let s = &DATA.lodge.stars[p.stars - 1];
        Payout {
            points: s.pts,
            gold: (monster_level(m) as f64 * 40. * s.gold).round(),
            xp: (m.hp * s.hp * 3.).round(),
        }
    }
    pub(crate) fn bounty_monster(&self, target: &str) -> Option<Monster> {
        let p = self.poster_by_target(target)?;
        let mut m = DATA.monster(&p.monster)?.clone();
        let f = self.monster_multiplier();
        m.name = self.bounty_name(p);
        m.boss = true;
        m.hp = (m.hp * f).round() * DATA.lodge.stars[p.stars - 1].hp;
        m.att = (m.att * f).round() * 1.15;
        m.def = (m.def * f).round() * 1.15;
        m.max_hit = (m.max_hit * f).round().max(1.) * 1.2;
        for t in DATA
            .lodge
            .traits
            .iter()
            .filter(|t| p.traits.contains(&t.id))
        {
            m.hp *= t.hp.unwrap_or(1.);
            m.att *= t.att.unwrap_or(1.);
            m.def *= t.def.unwrap_or(1.);
            m.max_hit *= t.max_hit.unwrap_or(1.);
            m.speed *= t.speed.unwrap_or(1.);
        }
        m.hp = m.hp.round();
        m.att = m.att.round();
        m.def = m.def.round();
        m.max_hit = m.max_hit.round().max(1.);
        m.gold = [0, 0];
        m.drops.clear();
        m.respawn = Some(0.);
        Some(m)
    }
    pub(crate) fn bounty_fall(&mut self, target: &str) {
        if let Ok(id) = target.parse::<u64>()
            && let Some(p) = self.lodge.posters.iter_mut().find(|p| p.id == id)
        {
            p.retry_at = self.calendar.at + DATA.lodge.retry;
        }
    }
    pub(crate) fn bounty_win(&mut self, target: &str) {
        let Some(p) = self.poster_by_target(target).cloned() else {
            return;
        };
        let reward = self.bounty_reward(&p);
        self.slayer.points += reward.points;
        self.add_gold(reward.gold * self.gold_multiplier());
        self.add_xp("slayer", reward.xp, true);
        self.lodge.trophies.insert(p.epithet.clone());
        let record = self
            .lodge
            .named
            .entry(p.epithet.clone())
            .or_insert_with(|| Named {
                monster: p.monster.clone(),
                count: 0,
                best: 0,
            });
        record.count += 1;
        record.best = record.best.max(p.stars);
        self.lodge.bounties += 1;
        self.lodge.posters.retain(|b| b.id != p.id);
        self.notice = format!(
            "{} brought in: +{} Slayer points.",
            self.bounty_name(&p),
            reward.points
        );
    }
    pub fn roam_week(&self) -> i64 {
        // The guild/lodge clock uses UTC Monday, unlike the local weekly-boss calendar.
        (self.calendar.at.div_euclid(86_400_000) + 3).div_euclid(7)
    }
    fn time_in_roam_week(&self) -> i64 {
        self.calendar.at - (self.roam_week() * 7 - 3) * 86_400_000
    }
    pub fn beast_leg(&self) -> i64 {
        self.time_in_roam_week() / DATA.lodge.roam_every
    }
    pub fn beast_moves_in(&self) -> i64 {
        DATA.lodge.roam_every - self.time_in_roam_week() % DATA.lodge.roam_every
    }
    pub fn beast_area(&self) -> Option<&'static Area> {
        let areas: Vec<_> = DATA
            .areas
            .iter()
            .filter(|a| self.area_open(a) && a.monsters.iter().any(|m| m.slayer.is_none()))
            .collect();
        if areas.is_empty() {
            return None;
        }
        let key = self.roam_week() * 97 + self.beast_leg();
        Some(areas[WorldDraw::new(key).integer([0, areas.len() as u64 - 1]) as usize])
    }
    pub fn beast_found(&self) -> bool {
        self.lodge.beast.as_ref().is_some_and(|b| {
            b.week == self.roam_week()
                && !b.slain
                && b.tracks.get(&self.beast_leg()).copied().unwrap_or(0)
                    >= self.beast_tracks_needed()
        })
    }
    pub fn beast_info(&self) -> Option<&'static Roamer> {
        DATA.lodge
            .roamers
            .iter()
            .find(|r| self.lodge.beast.as_ref().is_some_and(|b| b.id == r.id))
    }
    pub(crate) fn ensure_beast(&mut self) {
        let week = self.roam_week();
        if self.lodge.beast.as_ref().is_some_and(|b| b.week == week) {
            return;
        }
        if matches!(&self.activity, Some(Activity::Combat(f)) if f.kind == FightKind::Beast) {
            self.activity = None;
            self.notice = "A new beast has appeared; the old encounter ended.".into();
        }
        let level = self.combat_level().max(30);
        let max =
            (weekly_stats(level).hp * DATA.lodge.roam_hp * self.difficulty().monster.unwrap_or(1.))
                .round();
        let id = DATA.lodge.roamers[week.rem_euclid(DATA.lodge.roamers.len() as i64) as usize]
            .id
            .clone();
        self.lodge.roamers.entry(id.clone()).or_default().seen += 1;
        self.lodge.beast = Some(Beast {
            week,
            id,
            level,
            max,
            hp: max,
            tiers: 0,
            tracks: BTreeMap::new(),
            slain: false,
        });
    }
    pub(crate) fn beast_monster(&self, target: &str) -> Option<Monster> {
        let b = self.lodge.beast.as_ref().filter(|b| target == b.id)?;
        let r = self.beast_info()?;
        let s = weekly_stats(b.level);
        let f = self.difficulty().monster.unwrap_or(1.);
        let legend = if self.slayer.perks.contains("legend") {
            1.25
        } else {
            1.
        };
        Some(Monster {
            id: "roaming_beast".into(),
            icon: r.icon.clone(),
            name: r.name.clone(),
            hp: b.max,
            att: (s.att * f * 1.05).round(),
            def: (s.def * f / legend).round(),
            max_hit: (s.max_hit * f * 1.1).round().max(1.),
            speed: s.speed,
            gold: [0, 0],
            drops: vec![],
            weak: None,
            respawn: Some(0.),
            req_quest: None,
            slayer: None,
            boss: true,
        })
    }
    pub(crate) fn track_kill(&mut self, id: &str) {
        let key = self.beast_leg();
        let need = self.beast_tracks_needed();
        let week = self.roam_week();
        let matches_area = self
            .beast_area()
            .is_some_and(|a| a.monsters.iter().any(|m| m.id == id));
        let tracker = self.slayer.perks.contains("tracker");
        for p in &mut self.lodge.posters {
            if !p.found && p.monster == id {
                p.tracks += 1;
                let tracks = DATA.lodge.stars[p.stars - 1].tracks;
                p.found = p.tracks >= if tracker { tracks.div_ceil(2) } else { tracks };
            }
        }
        if let Some(b) = self
            .lodge
            .beast
            .as_mut()
            .filter(|b| matches_area && !b.slain && b.week == week)
        {
            let tracks = b.tracks.entry(key).or_default();
            *tracks = (*tracks + 1).min(need);
        }
    }
    pub(crate) fn book_beast_hit(&mut self, target: &str, hp: f64) {
        let Some(b) = self
            .lodge
            .beast
            .as_mut()
            .filter(|b| b.id == target && !b.slain)
        else {
            return;
        };
        b.hp = hp.max(0.);
        let from = b.tiers;
        while DATA
            .lodge
            .roam_tiers
            .get(b.tiers)
            .is_some_and(|t| b.hp <= b.max * (1. - t.at))
        {
            b.tiers += 1;
        }
        let tiers = b.tiers;
        for t in &DATA.lodge.roam_tiers[from..tiers] {
            self.slayer.points += t.loot.pts;
            for (id, qty) in &t.loot.items {
                self.add_item(id, *qty);
            }
        }
        if tiers > from {
            self.notice = format!(
                "Roaming beast: {}% damage milestone reached.",
                DATA.lodge.roam_tiers[tiers - 1].at * 100.
            );
        }
    }
    pub(crate) fn beast_win(&mut self, target: &str) {
        let Some(b) = self
            .lodge
            .beast
            .as_mut()
            .filter(|b| b.id == target && !b.slain)
        else {
            return;
        };
        b.hp = 0.;
        b.slain = true;
        self.lodge.beast_kills += 1;
        self.lodge.roamers.entry(target.into()).or_default().slain += 1;
        self.slayer.points += DATA.lodge.roam_kill.pts;
        for (id, qty) in &DATA.lodge.roam_kill.items {
            self.add_item(id, *qty);
        }
        self.notice = format!(
            "{} has fallen.",
            self.beast_info().expect("roamer info").name
        );
    }
    pub(crate) fn ensure_craft_offers(&mut self, draw: &mut impl Draw) {
        if self.lodge.craft.task.is_some() || !self.lodge.craft.offers.is_empty() {
            return;
        }
        let rules = &DATA.lodge;
        for kind in &rules.craft_kinds {
            let skill = &rules.craft_skills
                [draw.integer([0, rules.craft_skills.len() as u64 - 1]) as usize];
            let level = self.level(skill) as usize;
            let gap = DATA.xp[(level + 1).min(99)] - DATA.xp[level.min(98)];
            let target = (gap * kind.minutes / 60.).round().max(kind.min);
            self.lodge.craft.sequence += 1;
            self.lodge.craft.offers.push(CraftOffer {
                id: self.lodge.craft.sequence,
                kind: kind.id.clone(),
                skill: skill.clone(),
                target,
                superior: draw.unit() < rules.craft_superior.chance,
            });
        }
    }
    fn craft_xp(&self, skill: &str) -> f64 {
        get(&self.skill_xp, skill) + get(&self.over_xp, skill)
    }
    pub fn craft_progress(&self, task: &CraftTask) -> f64 {
        (self.craft_xp(&task.offer.skill) - task.base).clamp(0., task.offer.target)
    }
    pub fn craft_reward(&self, offer: &CraftOffer) -> CraftPayout {
        let rules = &DATA.lodge;
        let k = rules
            .craft_kinds
            .iter()
            .find(|k| k.id == offer.kind)
            .expect("craft kind");
        let mult = if offer.superior {
            rules.craft_superior.mult
        } else {
            1.
        };
        CraftPayout {
            points: (k.pts * mult).round() as u64,
            gold: ((150. + f64::from(self.hero_level()) * 40.) * k.gold * mult).round(),
            xp: (offer.target * rules.craft_xp_bonus).round(),
            slayer: (self.slayer_task_xp(&k.id)
                * self.xp_multiplier("slayer")
                * rules.craft_slayer_share
                * mult)
                .round(),
            item: offer.superior.then_some(&rules.craft_superior.item),
        }
    }
    pub(crate) fn tick_craft_task(&mut self) {
        if !self
            .lodge
            .craft
            .task
            .as_ref()
            .is_some_and(|t| self.craft_progress(t) >= t.offer.target)
        {
            return;
        }
        let t = self.lodge.craft.task.take().expect("finished craft task");
        let reward = self.craft_reward(&t.offer);
        self.lodge.craft.offers.clear();
        self.lodge.craft.streak += 1;
        self.lodge.craft.done += 1;
        self.slayer.points += reward.points;
        self.add_gold(reward.gold * self.gold_multiplier());
        self.add_xp(&t.offer.skill, reward.xp, false);
        self.add_xp("slayer", reward.slayer, false);
        if let Some(id) = reward.item {
            self.add_item(id, 1);
        }
        self.notice = format!("Craft task complete: +{} Slayer points.", reward.points);
    }
    pub(crate) fn lodge_modifier(&self, key: &str) -> f64 {
        let trophies: f64 = DATA
            .lodge
            .epithets
            .iter()
            .filter(|e| self.lodge.trophies.contains(&e.id))
            .map(|e| get(&e.mods, key))
            .sum();
        trophies
            + if self.slayer.perks.contains("handy")
                && self
                    .lodge
                    .craft
                    .task
                    .as_ref()
                    .is_some_and(|t| key.strip_prefix("speed.") == Some(&t.offer.skill))
            {
                0.1
            } else {
                0.
            }
    }
    pub(crate) fn lodge_command(
        &mut self,
        order: LodgeCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match order {
            LodgeCommand::TakeCraft { id } => {
                let offer = self
                    .lodge
                    .craft
                    .offers
                    .iter()
                    .find(|o| o.id == id && self.lodge.craft.task.is_none())
                    .cloned()
                    .ok_or("That craft task is no longer available.")?;
                let base = self.craft_xp(&offer.skill);
                self.lodge.craft.task = Some(CraftTask { offer, base });
                self.lodge.craft.offers.clear();
            }
            LodgeCommand::DropCraft { id } => {
                if self
                    .lodge
                    .craft
                    .task
                    .as_ref()
                    .is_none_or(|t| t.offer.id != id)
                {
                    return Err("That craft task changed.".into());
                }
                self.lodge.craft.task = None;
                self.lodge.craft.streak = 0;
                self.lodge.craft.offers.clear();
                self.ensure_craft_offers(draw);
            }
            LodgeCommand::RerollCraft => {
                if self.lodge.craft.task.is_some() || self.slayer.points < 5 {
                    return Err("You need five Slayer points and no active craft task.".into());
                }
                self.slayer.points -= 5;
                self.lodge.craft.offers.clear();
                self.ensure_craft_offers(draw);
            }
            LodgeCommand::BuyPerk { id } => {
                let perk = DATA
                    .lodge
                    .perks
                    .iter()
                    .find(|p| {
                        p.id == id
                            && self.slayer.points >= p.cost
                            && !self.slayer.perks.contains(&id)
                    })
                    .ok_or("That Lodge perk is unavailable.")?;
                self.slayer.points -= perk.cost;
                self.slayer.perks.insert(id);
            }
        }
        Ok(())
    }
}
