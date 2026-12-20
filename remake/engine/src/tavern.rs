//! Shared-stock work, the hiring board, bar and day-stamped orders.
mod trips;
pub use trips::{
    CrewRef, Expedition, ExpeditionDuration, Trip, TripEventRule, TripReport, TripRole,
};

use crate::{
    Draw, Player,
    calendar::Seeded,
    catalog::{Action, DATA, Drop, Mods, Stock},
    get, level_from,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TavernRules {
    pub specialties: Vec<Specialty>,
    pub rarities: Vec<Rarity>,
    pub traits: Vec<WorkerTrait>,
    pub worker_names: Vec<String>,
    pub wage_base: f64,
    pub hire_hours: u64,
    pub refresh: i64,
    pub levels: Vec<TavernLevel>,
    pub veterans: Vec<u32>,
    pub promotions: BTreeMap<String, PromotionRule>,
    pub promote_hours: u64,
    pub destinations: Vec<Expedition>,
    pub durations: Vec<ExpeditionDuration>,
    pub crew_level: u32,
    pub crew_haul: f64,
    pub roles: BTreeMap<String, TripRole>,
    pub events: Vec<TripEventRule>,
    pub injury: f64,
    pub reports: usize,
    pub order_outputs: Vec<OrderOutput>,
    pub order_count: usize,
    pub drinks: Vec<Drink>,
    pub drink_duration: f64,
    pub mystery: Mystery,
    pub brews: BTreeMap<String, String>,
    pub guests: Vec<Guest>,
    pub patron_every: f64,
    pub patron_stay: f64,
    pub patron_pay: f64,
    pub guest_chance: f64,
}

#[derive(Deserialize)]
pub struct Specialty {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub skill: Option<String>,
    pub tavern: usize,
}
#[derive(Deserialize)]
pub struct Rarity {
    pub id: String,
    pub name: String,
    pub color: String,
    pub eff: f64,
    pub wage: f64,
    pub weight: f64,
    pub lvl: [u64; 2],
    pub traits: usize,
    pub tavern: usize,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkerTrait {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub good: bool,
    #[serde(default)]
    pub no_injury: bool,
    #[serde(flatten)]
    pub stats: Mods,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TavernLevel {
    pub name: String,
    pub slots: usize,
    pub board: usize,
    pub max_bet: u64,
    pub cost: Stock,
}
#[derive(Deserialize)]
pub struct PromotionRule {
    pub lvl: u32,
    pub tokens: u64,
}
#[derive(Deserialize)]
pub struct Drink {
    pub id: String,
    pub icon: String,
    pub name: String,
    pub desc: String,
    pub price: Stock,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Mystery {
    pub tokens: u64,
    pub loot: Vec<Drop>,
}
#[derive(Deserialize)]
pub struct Guest {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub reward: Stock,
    pub festival: Option<String>,
}
#[derive(Deserialize)]
pub struct OrderOutput {
    pub skill: String,
    pub item: String,
    pub per: f64,
    pub lvl: u32,
    pub time: f64,
    pub xp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tavern {
    pub level: usize,
    pub tokens: u64,
    pub board_at: i64,
    pub board: Vec<Candidate>,
    pub workers: Vec<Worker>,
    pub trips: Vec<Trip>,
    pub reports: Vec<TripReport>,
    pub orders: Vec<Order>,
    pub orders_day: String,
    pub drink: Option<ActiveDrink>,
    pub patrons: Vec<Patron>,
    pub patron_at: Option<f64>,
    pub reputation: u64,
    pub dice: Dice,
    #[serde(default)]
    pub games: crate::games::Tables,
    pub next_id: u64,
}
impl Default for Tavern {
    fn default() -> Self {
        Self {
            level: 1,
            tokens: 0,
            board_at: 0,
            board: vec![],
            workers: vec![],
            trips: vec![],
            reports: vec![],
            orders: vec![],
            orders_day: String::new(),
            drink: None,
            patrons: vec![],
            patron_at: None,
            reputation: 0,
            dice: Dice::default(),
            games: crate::games::Tables::default(),
            next_id: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidate {
    pub uid: u64,
    pub name: String,
    pub avatar: String,
    pub spec: String,
    pub rarity: String,
    pub traits: Vec<String>,
    pub xp: f64,
}
impl Candidate {
    pub fn level(&self) -> u32 {
        level_from(self.xp)
    }
    pub fn specialty(&self) -> &'static Specialty {
        DATA.tavern
            .specialties
            .iter()
            .find(|s| s.id == self.spec)
            .expect("worker specialty")
    }
    pub fn rarity(&self) -> &'static Rarity {
        DATA.tavern
            .rarities
            .iter()
            .find(|r| r.id == self.rarity)
            .expect("worker rarity")
    }
    pub fn trait_sum(&self, key: &str) -> f64 {
        self.traits
            .iter()
            .filter_map(|id| DATA.tavern.traits.iter().find(|t| &t.id == id))
            .map(|t| get(&t.stats, key))
            .sum()
    }
    pub fn wage(&self) -> u64 {
        self.wage_at(self.rarity())
    }
    fn wage_at(&self, rarity: &Rarity) -> u64 {
        (DATA.tavern.wage_base
            * rarity.wage
            * (1. + f64::from(self.level()) / 10.)
            * (1. + self.trait_sum("wage")))
        .round()
        .max(1.) as u64
    }
    pub fn hire_fee(&self) -> u64 {
        self.wage() * DATA.tavern.hire_hours
    }
    pub fn efficiency(&self) -> f64 {
        ((self.rarity().eff + self.trait_sum("speed")) * (1. + f64::from(self.level()) * 0.004))
            .max(0.1)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Worker {
    pub person: Candidate,
    pub task: Option<Task>,
    pub status: WorkerStatus,
    pub injured: f64,
    pub trip: Option<u64>,
    pub made: u64,
    pub veteran: usize,
}
impl Worker {
    pub fn eligible_actions(&self) -> impl Iterator<Item = &'static Action> {
        let skill = self.person.specialty().skill.as_deref();
        DATA.actions
            .iter()
            .filter(move |a| Some(a.skill.as_str()) == skill)
    }
    fn grow(&mut self, xp: f64, draw: &mut impl Draw) {
        self.person.xp = (self.person.xp + xp).min(DATA.xp[99]);
        let due = DATA
            .tavern
            .veterans
            .iter()
            .filter(|&&n| self.person.level() >= n)
            .count();
        while self.veteran < due {
            self.veteran += 1;
            if let Some(index) = self
                .person
                .traits
                .iter()
                .position(|id| DATA.tavern.traits.iter().any(|t| &t.id == id && !t.good))
            {
                self.person.traits.remove(index);
            } else {
                self.learn_good_trait(draw);
            }
        }
    }
    fn learn_good_trait(&mut self, draw: &mut impl Draw) {
        let pool = DATA
            .tavern
            .traits
            .iter()
            .filter(|t| t.good && !self.person.traits.contains(&t.id))
            .collect::<Vec<_>>();
        if !pool.is_empty() {
            self.person.traits.push(pick(draw, &pool).id.clone());
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerStatus {
    Idle,
    Working,
    NoMaterials,
    Unpaid,
    Expedition,
    Injured,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub action: String,
    pub progress: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub item: String,
    pub qty: u64,
    pub skill: String,
    pub gold: u64,
    pub xp: f64,
    pub tokens: u64,
    pub done: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveDrink {
    pub id: String,
    pub remaining: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Patron {
    pub uid: u64,
    pub until: f64,
    pub name: String,
    pub guest: Option<String>,
    pub item: String,
    pub qty: u64,
    pub tip: f64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Dice {
    pub played: u64,
    pub won: u64,
    pub net: i64,
    pub recent: Vec<i64>,
    pub last: Option<DiceRound>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiceRound {
    pub hero: [u64; 2],
    pub keeper: [u64; 2],
    pub delta: i64,
    pub result: String,
}

pub struct Promotion {
    pub rarity: &'static Rarity,
    pub lvl: u32,
    pub tokens: u64,
    pub gold: u64,
    pub blocker: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum TavernCommand {
    Upgrade,
    RerollBoard {
        token: bool,
    },
    Hire {
        candidate: u64,
    },
    Fire {
        worker: u64,
    },
    Assign {
        worker: u64,
        recipe: String,
    },
    Unassign {
        worker: u64,
    },
    AssignIdle,
    Promote {
        worker: u64,
    },
    DeliverOrder {
        index: usize,
        day: String,
        item: String,
    },
    DeliverReady,
    RerollOrder {
        index: usize,
        day: String,
        item: String,
    },
    BuyDrink {
        id: String,
        own: bool,
    },
    MysteryChest,
    Serve {
        patron: u64,
    },
    ServeAll,
    Dice {
        stake: u64,
    },
    SendTrip {
        crew: Vec<CrewRef>,
        destination: String,
        duration: usize,
        repeat: bool,
    },
    RecallTrip {
        trip: u64,
    },
    RepeatTrip {
        trip: u64,
        repeat: bool,
    },
}

pub fn roll_name(draw: &mut impl Draw, feminine: bool) -> String {
    let syllables = &DATA.name_syllables;
    let start = &syllables["start"];
    let mid = &syllables["mid"];
    let end = &syllables[if feminine { "she" } else { "he" }];
    for _ in 0..20 {
        let name = format!(
            "{}{}{}",
            pick(draw, start),
            pick(draw, mid),
            pick(draw, end)
        );
        if (4..=9).contains(&name.len())
            && !name
                .to_ascii_lowercase()
                .as_bytes()
                .windows(3)
                .any(|w| w[0] == w[1] && w[1] == w[2])
        {
            return name;
        }
    }
    format!("{}{}", pick(draw, start), pick(draw, end))
}
fn pick<'a, T>(draw: &mut impl Draw, pool: &'a [T]) -> &'a T {
    &pool[(draw.unit() * pool.len() as f64) as usize]
}
fn guarded(pass: bool, message: &'static str) -> Result<(), String> {
    if pass { Ok(()) } else { Err(message.into()) }
}

impl Tavern {
    pub fn definition(&self) -> &'static TavernLevel {
        &DATA.tavern.levels[self.level - 1]
    }
    pub fn next(&self) -> Option<&'static TavernLevel> {
        DATA.tavern.levels.get(self.level)
    }
    pub fn free_slots(&self) -> usize {
        self.definition().slots.saturating_sub(self.workers.len())
    }
    pub fn wages(&self) -> u64 {
        self.workers
            .iter()
            .filter(|w| w.task.is_some() && w.status == WorkerStatus::Working)
            .map(|w| w.person.wage())
            .sum()
    }
    pub fn reroll_cost(&self) -> u64 {
        100 * self.level as u64
    }
    pub fn worker(&self, uid: u64) -> Option<&Worker> {
        self.workers.iter().find(|w| w.person.uid == uid)
    }
    fn worker_mut(&mut self, uid: u64) -> Option<&mut Worker> {
        self.workers.iter_mut().find(|w| w.person.uid == uid)
    }
    fn uid(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
    pub fn workers_busy(&self) -> bool {
        self.workers
            .iter()
            .any(|w| (w.task.is_some() && w.status == WorkerStatus::Working) || w.injured > 0.)
            || !self.trips.is_empty()
    }
    pub fn drink_mod(&self, key: &str) -> f64 {
        self.drink
            .as_ref()
            .filter(|d| d.remaining > 0.)
            .and_then(|d| DATA.tavern.drinks.iter().find(|row| row.id == d.id))
            .map_or(0., |d| get(&d.mods, key))
    }
    fn refresh_board(&mut self, at: i64, force: bool, draw: &mut impl Draw) {
        if !force && at < self.board_at && !self.board.is_empty() {
            return;
        }
        let data = &DATA.tavern;
        let specs = data
            .specialties
            .iter()
            .filter(|s| s.tavern <= self.level)
            .collect::<Vec<_>>();
        let rarities = data
            .rarities
            .iter()
            .filter(|r| r.tavern <= self.level)
            .collect::<Vec<_>>();
        let weight: f64 = rarities.iter().map(|r| r.weight).sum();
        self.board.clear();
        for _ in 0..self.definition().board {
            let mut roll = draw.unit() * weight;
            let rarity = rarities
                .iter()
                .find(|r| {
                    roll -= r.weight;
                    roll < 0.
                })
                .copied()
                .unwrap_or(rarities[0]);
            let mut traits = Vec::new();
            // Repeated draws are legal; use the remaining pool if a controlled stream repeats indefinitely.
            for _ in 0..32 {
                if traits.len() >= rarity.traits {
                    break;
                }
                let tr = &pick(draw, &data.traits).id;
                if !traits.contains(tr) {
                    traits.push(tr.clone());
                }
            }
            for tr in &data.traits {
                if traits.len() >= rarity.traits {
                    break;
                }
                if !traits.contains(&tr.id) {
                    traits.push(tr.id.clone());
                }
            }
            let uid = self.uid();
            self.board.push(Candidate {
                uid,
                name: pick(draw, &data.worker_names).clone(),
                avatar: pick(draw, &DATA.avatars).clone(),
                spec: pick(draw, &specs).id.clone(),
                rarity: rarity.id.clone(),
                traits,
                xp: DATA.xp[draw.integer(rarity.lvl) as usize],
            });
        }
        self.board_at = at + data.refresh * 1000;
    }
}

impl Player {
    pub fn can_pay(&self, cost: &Stock) -> bool {
        cost.iter().all(|(id, n)| match id.as_str() {
            "gold" => self.gold >= *n as f64,
            "tokens" => self.tavern.tokens >= *n,
            _ => self.qty(id) >= *n,
        })
    }
    pub(crate) fn pay(&mut self, cost: &Stock) {
        for (id, n) in cost {
            if *n == 0 {
                continue;
            }
            match id.as_str() {
                "gold" => self.gold -= *n as f64,
                "tokens" => self.tavern.tokens -= *n,
                _ => self.remove_item(id, *n),
            }
        }
    }
    pub(crate) fn holds(&self, items: &Stock) -> bool {
        items.iter().all(|(id, n)| self.qty(id) >= *n)
    }

    pub fn promotion(&self, worker: &Worker) -> Option<Promotion> {
        let i = DATA
            .tavern
            .rarities
            .iter()
            .position(|r| r.id == worker.person.rarity)?;
        let rarity = DATA.tavern.rarities.get(i + 1)?;
        let rule = DATA.tavern.promotions.get(&rarity.id)?;
        let gold = worker.person.wage_at(rarity) * DATA.tavern.promote_hours;
        let blocker = if worker.person.level() < rule.lvl {
            Some("Worker level too low")
        } else if self.tavern.level < rarity.tavern {
            Some("Tavern level too low")
        } else if self.gold < gold as f64 {
            Some("Not enough gold")
        } else if self.tavern.tokens < rule.tokens {
            Some("Not enough tavern tokens")
        } else {
            None
        };
        Some(Promotion {
            rarity,
            gold,
            blocker,
            lvl: rule.lvl,
            tokens: rule.tokens,
        })
    }

    pub(crate) fn enter_tavern(&mut self, draw: &mut impl Draw) {
        self.tavern.refresh_board(self.calendar.at, false, draw);
        self.refresh_orders();
        self.refresh_patrons(draw);
    }

    pub(crate) fn update_tavern(&mut self, seconds: f64, draw: &mut impl Draw) {
        // A worker's outputs are already in the bag when the next worker or hero looks.
        // Keep stable staff order without cloning candidate and task data on each tick.
        let mut staff = std::mem::take(&mut self.tavern.workers);
        for worker in &mut staff {
            self.update_worker(worker, seconds, draw);
        }
        self.tavern.workers = staff;
        self.update_trips(seconds, draw);
        if let Some(drink) = &mut self.tavern.drink {
            drink.remaining -= seconds;
            if drink.remaining <= 0. {
                self.tavern.drink = None;
            }
        }
    }

    fn update_worker(&mut self, w: &mut Worker, dt: f64, draw: &mut impl Draw) {
        if w.injured > 0. {
            w.injured = (w.injured - dt).max(0.);
            if w.injured == 0. && w.task.is_none() && w.trip.is_none() {
                w.status = WorkerStatus::Idle;
            }
            return;
        }
        if w.trip.is_some() {
            return;
        }
        let Some(task) = &w.task else {
            return;
        };
        let Some(action) = w
            .person
            .specialty()
            .skill
            .as_ref()
            .and_then(|sk| DATA.action(sk, &task.action))
        else {
            w.task = None;
            w.status = WorkerStatus::Idle;
            return;
        };
        if !self.holds(&action.input) {
            w.status = WorkerStatus::NoMaterials;
            return;
        }
        let cost = w.person.wage() as f64 / 3600. * dt;
        if self.gold < cost {
            if w.status != WorkerStatus::Unpaid {
                self.announce(
                    crate::alerts::AlertKind::Warning,
                    "two-coins",
                    format!("{} cannot be paid.", w.person.name),
                );
            }
            w.status = WorkerStatus::Unpaid;
            return;
        }
        self.gold -= cost;
        self.stats.wages += cost;
        w.status = WorkerStatus::Working;
        let duration = action.time / w.person.efficiency();
        w.task.as_mut().expect("working task").progress += dt;
        while w.task.as_ref().is_some_and(|t| t.progress >= duration) {
            if !self.holds(&action.input) {
                w.status = WorkerStatus::NoMaterials;
                break;
            }
            w.task.as_mut().expect("working task").progress -= duration;
            self.complete_worker(w, action, draw);
        }
    }
    fn complete_worker(&mut self, w: &mut Worker, a: &Action, draw: &mut impl Draw) {
        if !a.input.is_empty() && draw.unit() >= w.person.trait_sum("preserve") {
            for (id, n) in &a.input {
                self.remove_item(id, *n);
            }
        }
        let lvl = w.person.level();
        w.grow(
            a.xp * (1. + w.person.trait_sum("xp")) * self.difficulty().xp.unwrap_or(1.),
            draw,
        );
        self.stats.worker_actions += 1;
        let above = f64::from(lvl.saturating_sub(a.lvl));
        let clumsy = w.person.trait_sum("clumsy");
        if a.fail.is_some() && draw.unit() < (0.55 - above * 0.012 + clumsy).clamp(0.05, 0.6) {
            return;
        }
        if a.burn && draw.unit() < (0.45 - above * 0.025).max(0.) + clumsy {
            self.add_item("burnt_food", 1);
            return;
        }
        let double = if draw.unit() < w.person.trait_sum("double") {
            2
        } else {
            1
        };
        if a.catch.is_some()
            && let Some(id) = self.roll_fish(a, lvl, 0., draw)
        {
            self.add_item(id, double);
            w.made += double;
        }
        for (id, qty) in &a.out {
            let multi = if a.rune_mult {
                1 + u64::from(lvl.saturating_sub(a.lvl) / 12)
            } else {
                1
            };
            let n = qty * double * multi;
            self.add_item(id, n);
            w.made += n;
        }
        if let Some(range) = a.gold {
            self.add_gold((draw.integer(range) * double) as f64 * self.gold_multiplier());
        }
        for extra in &a.extra {
            if draw.unit() < extra.chance * 0.5 {
                self.add_item(&extra.item, draw.integer(extra.qty));
            }
        }
    }

    fn assign(&mut self, worker: u64, recipe: String) -> Result<(), String> {
        let w = self
            .tavern
            .worker_mut(worker)
            .ok_or("That worker is no longer here.")?;
        guarded(
            w.trip.is_none() && w.injured <= 0.,
            "That worker is away or injured.",
        )?;
        guarded(
            w.eligible_actions()
                .any(|a| a.id == recipe && a.lvl <= w.person.level()),
            "That worker cannot do this recipe.",
        )?;
        w.task = Some(Task {
            action: recipe,
            progress: 0.,
        });
        w.status = WorkerStatus::Working;
        Ok(())
    }
    fn assign_idle(&mut self) {
        let assignments: Vec<_> = self
            .tavern
            .workers
            .iter()
            .filter(|w| {
                w.trip.is_none()
                    && w.injured == 0.
                    && (w.task.is_none() || w.status == WorkerStatus::NoMaterials)
            })
            .filter_map(|w| {
                let recipe = w
                    .eligible_actions()
                    .filter(|a| {
                        a.festival.is_none() && a.lvl <= w.person.level() && self.holds(&a.input)
                    })
                    .fold(None::<&Action>, |best, a| {
                        if best.is_none_or(|b| a.lvl > b.lvl) {
                            Some(a)
                        } else {
                            best
                        }
                    })?;
                w.task
                    .as_ref()
                    .is_none_or(|t| recipe.id != t.action)
                    .then(|| (w.person.uid, recipe.id.clone()))
            })
            .collect();
        for (id, recipe) in assignments {
            let _ = self.assign(id, recipe);
        }
    }
    pub(crate) fn refresh_orders(&mut self) {
        let day = self.calendar.day_key();
        if self.tavern.orders_day == day && !self.tavern.orders.is_empty() {
            return;
        }
        let mut draw = Seeded::new(&format!(
            "{day}{}",
            if self.created_at == 0 {
                String::new()
            } else {
                self.created_at.to_string()
            }
        ));
        self.tavern.orders.clear();
        for _ in 0..DATA.tavern.order_count {
            let order = self.make_order(&mut draw);
            self.tavern.orders.push(order);
        }
        self.tavern.orders_day = day;
    }
    fn make_order(&self, draw: &mut impl Draw) -> Order {
        let rules = &DATA.tavern;
        let pool: Vec<_> = rules
            .order_outputs
            .iter()
            .filter(|o| {
                o.lvl <= self.level(&o.skill)
                    && DATA.item(&o.item).is_some_and(|i| {
                        matches!(i.r#type.as_str(), "resource" | "food" | "potion" | "rune")
                    })
                    && !self.tavern.orders.iter().any(|b| b.item == o.item)
            })
            .collect();
        let roll = draw.unit();
        let o = pool
            .get((roll * pool.len() as f64) as usize)
            .copied()
            .unwrap_or(&rules.order_outputs[0]);
        let qty = ((480. / o.time * o.per / 5.).round() * 5.).clamp(10., 300.);
        Order {
            item: o.item.clone(),
            qty: qty as u64,
            skill: o.skill.clone(),
            gold: (DATA.items[&o.item].value as f64 * qty * 2.2 + 60. + f64::from(o.lvl) * 10.)
                .round() as u64,
            xp: (o.xp * qty * 0.3 / o.per).round(),
            tokens: 2 + u64::from(o.lvl / 20),
            done: false,
        }
    }
    fn deliver_order(&mut self, index: usize) -> bool {
        let Some(order) = self
            .tavern
            .orders
            .get(index)
            .filter(|o| !o.done && self.qty(&o.item) >= o.qty)
            .cloned()
        else {
            return false;
        };
        self.remove_item(&order.item, order.qty);
        self.add_gold(order.gold as f64);
        self.tavern.tokens += order.tokens;
        self.add_xp(&order.skill, order.xp, false);
        self.tavern.orders[index].done = true;
        self.stats.orders += 1;
        self.announce(
            crate::alerts::AlertKind::Important,
            "beer-horn",
            format!("Delivered {} × {}.", order.qty, DATA.label(&order.item)),
        );
        true
    }
    pub fn patron_pay(&self, p: &Patron) -> u64 {
        let value = DATA.items[&p.item].value as f64
            * p.qty as f64
            * DATA.tavern.patron_pay
            * (1. + (self.tavern.reputation as f64 * 0.002).min(0.5))
            * if p.guest.is_some() { 1.5 } else { 1. };
        (value * (1. + p.tip)).round().max(5.) as u64
    }
    pub(crate) fn bar_menu(&self) -> impl Iterator<Item = &'static String> {
        let level = self.level("cooking") + 5;
        DATA.actions
            .iter()
            .filter(move |a| a.skill == "cooking" && a.lvl <= level)
            .filter_map(|a| a.out.first().map(|(id, _)| id))
            .filter(|id| DATA.items[*id].r#type != "junk" && !DATA.items[*id].festival)
    }
    pub(crate) fn refresh_patrons(&mut self, draw: &mut impl Draw) {
        let now = self.calendar.at as f64;
        let level = self.tavern.level;
        let every = DATA.tavern.patron_every / (1. + 0.15 * (level - 1) as f64);
        let capacity = 2 + level / 2;
        self.tavern.patrons.retain(|p| p.until > now);
        let mut at = self
            .tavern
            .patron_at
            .unwrap_or(now - every)
            .max(now - every * capacity as f64);
        while at + every <= now {
            at += every;
            if self.tavern.patrons.len() >= capacity {
                continue;
            }
            let menu: Vec<_> = self.bar_menu().collect();
            if menu.is_empty() {
                continue;
            }
            let festival = self.festival().map(|f| f.id.as_str());
            let guest = if draw.unit()
                < DATA.tavern.guest_chance * if festival.is_some() { 2. } else { 1. }
            {
                let guests: Vec<_> = DATA
                    .tavern
                    .guests
                    .iter()
                    .filter(|g| g.festival.as_deref().is_none_or(|id| Some(id) == festival))
                    .collect();
                Some(*pick(draw, &guests))
            } else {
                None
            };
            let item = (*pick(draw, &menu)).clone();
            let qty = draw.integer([2, 3 + level as u64]) * if guest.is_some() { 2 } else { 1 };
            // The original draws a patron ID before generating name and tip. Use a durable counter for identity.
            draw.unit();
            let name = guest.map_or_else(
                || {
                    let feminine = draw.unit() >= 0.5;
                    roll_name(draw, feminine)
                },
                |g| g.name.clone(),
            );
            let tip = draw.integer([10, 30]) as f64 / 100.;
            if at + DATA.tavern.patron_stay > now {
                let uid = self.tavern.uid();
                self.tavern.patrons.push(Patron {
                    uid,
                    until: at + DATA.tavern.patron_stay,
                    name,
                    item,
                    qty,
                    tip,
                    guest: guest.map(|g| g.id.clone()),
                });
            }
        }
        self.tavern.patron_at = Some(at);
    }
    fn serve(&mut self, uid: u64) -> bool {
        let Some(index) = self.tavern.patrons.iter().position(|p| {
            p.uid == uid && p.until > self.calendar.at as f64 && self.qty(&p.item) >= p.qty
        }) else {
            return false;
        };
        let p = self.tavern.patrons.remove(index);
        let pay = self.patron_pay(&p);
        self.remove_item(&p.item, p.qty);
        self.add_gold(pay as f64);
        self.tavern.reputation += if p.guest.is_some() { 4 } else { 1 };
        self.stats.patrons += 1;
        if let Some(g) = DATA
            .tavern
            .guests
            .iter()
            .find(|g| Some(&g.id) == p.guest.as_ref())
        {
            self.stats.guests += 1;
            for (id, n) in &g.reward {
                self.add_item(id, *n);
            }
        }
        self.notice = format!("Served {} for {pay} gold.", p.name);
        true
    }
    fn drink(&mut self, id: String, own: bool) -> Result<(), String> {
        let d = DATA
            .tavern
            .drinks
            .iter()
            .find(|d| d.id == id)
            .ok_or("Unknown drink.")?;
        if own {
            let brew = DATA
                .tavern
                .brews
                .get(&id)
                .filter(|id| self.qty(id) > 0)
                .ok_or("You don't have that brew.")?;
            self.remove_item(brew, 1);
        } else {
            guarded(self.can_pay(&d.price), "You cannot afford this drink.")?;
            self.pay(&d.price);
        }
        self.tavern.drink = Some(ActiveDrink {
            id,
            remaining: DATA.tavern.drink_duration,
        });
        Ok(())
    }
    pub(crate) fn dice(&mut self, stake: u64, draw: &mut impl Draw) -> Result<(), String> {
        guarded(
            stake >= 10 && stake <= self.tavern.definition().max_bet && self.gold >= stake as f64,
            "That bet is outside the limit.",
        )?;
        let hero = [draw.integer([1, 6]), draw.integer([1, 6])];
        let keeper = [draw.integer([1, 6]), draw.integer([1, 6])];
        let (factor, result) = if hero == [6, 6] {
            (3, "Jackpot")
        } else {
            match (hero[0] + hero[1]).cmp(&(keeper[0] + keeper[1])) {
                std::cmp::Ordering::Greater => (1, "Win"),
                std::cmp::Ordering::Less => (-1, "Loss"),
                _ => (0, "Tie"),
            }
        };
        let delta = stake as i64 * factor;
        if delta > 0 {
            self.add_gold(delta as f64);
        } else {
            self.gold += delta as f64;
        }
        let d = &mut self.tavern.dice;
        d.played += 1;
        d.won += u64::from(delta > 0);
        d.net += delta;
        d.recent.insert(0, delta);
        d.recent.truncate(10);
        d.last = Some(DiceRound {
            hero,
            keeper,
            delta,
            result: result.into(),
        });
        self.roll_pet(|s| s.dice, 1., draw);
        Ok(())
    }
    pub(crate) fn command_tavern(
        &mut self,
        op: TavernCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match op {
            TavernCommand::Upgrade => {
                let level = self
                    .tavern
                    .next()
                    .filter(|lv| self.can_pay(&lv.cost))
                    .ok_or("The tavern cannot be upgraded yet.")?;
                self.pay(&level.cost);
                self.tavern.level += 1;
            }
            TavernCommand::RerollBoard { token } => {
                if token {
                    guarded(self.tavern.tokens >= 1, "You need a tavern token.")?;
                    self.tavern.tokens -= 1;
                } else {
                    let cost = self.tavern.reroll_cost() as f64;
                    guarded(self.gold >= cost, "Not enough gold.")?;
                    self.gold -= cost;
                }
                self.tavern.refresh_board(self.calendar.at, true, draw);
            }
            TavernCommand::Hire { candidate } => {
                self.tavern.refresh_board(self.calendar.at, false, draw);
                let i = self
                    .tavern
                    .board
                    .iter()
                    .position(|c| c.uid == candidate)
                    .ok_or("That offer is no longer on the board.")?;
                let fee = self.tavern.board[i].hire_fee() as f64;
                guarded(
                    self.tavern.free_slots() > 0 && self.gold >= fee,
                    "Hiring requires room on the staff and enough gold.",
                )?;
                self.gold -= fee;
                let person = self.tavern.board.remove(i);
                let veteran = DATA
                    .tavern
                    .veterans
                    .iter()
                    .filter(|&&lvl| person.level() >= lvl)
                    .count();
                self.tavern.workers.push(Worker {
                    person,
                    task: None,
                    status: WorkerStatus::Idle,
                    trip: None,
                    injured: 0.,
                    made: 0,
                    veteran,
                });
            }
            TavernCommand::Fire { worker } => {
                let i = self
                    .tavern
                    .workers
                    .iter()
                    .position(|w| w.person.uid == worker)
                    .ok_or("That worker is no longer here.")?;
                self.drop_hand(&CrewRef::Worker(worker));
                self.tavern.workers.remove(i);
            }
            TavernCommand::Assign { worker, recipe } => self.assign(worker, recipe)?,
            TavernCommand::Unassign { worker } => {
                let w = self
                    .tavern
                    .worker_mut(worker)
                    .ok_or("That worker is no longer here.")?;
                w.task = None;
                w.status = WorkerStatus::Idle;
            }
            TavernCommand::AssignIdle => self.assign_idle(),
            TavernCommand::Promote { worker } => {
                let p = self
                    .tavern
                    .worker(worker)
                    .and_then(|w| self.promotion(w))
                    .ok_or("No promotion is available.")?;
                if let Some(reason) = p.blocker {
                    return Err(reason.into());
                }
                self.gold -= p.gold as f64;
                self.tavern.tokens -= p.tokens;
                let w = self
                    .tavern
                    .worker_mut(worker)
                    .expect("the worker was just checked");
                w.person.rarity.clone_from(&p.rarity.id);
                if w.person.traits.len() < p.rarity.traits {
                    w.learn_good_trait(draw);
                }
            }
            TavernCommand::DeliverOrder { index, day, item } => {
                self.refresh_orders();
                guarded(
                    day == self.tavern.orders_day
                        && self
                            .tavern
                            .orders
                            .get(index)
                            .is_some_and(|o| o.item == item),
                    "The order has changed.",
                )?;
                guarded(self.deliver_order(index), "That order cannot be delivered.")?;
            }
            TavernCommand::DeliverReady => {
                self.refresh_orders();
                for i in 0..self.tavern.orders.len() {
                    self.deliver_order(i);
                }
            }
            TavernCommand::RerollOrder { index, day, item } => {
                self.refresh_orders();
                guarded(
                    self.tavern.tokens >= 2
                        && day == self.tavern.orders_day
                        && self
                            .tavern
                            .orders
                            .get(index)
                            .is_some_and(|o| !o.done && o.item == item),
                    "That order cannot be rerolled.",
                )?;
                self.tavern.tokens -= 2;
                self.tavern.orders[index] = self.make_order(draw);
            }
            TavernCommand::BuyDrink { id, own } => self.drink(id, own)?,
            TavernCommand::MysteryChest => {
                let rule = &DATA.tavern.mystery;
                guarded(
                    self.tavern.tokens >= rule.tokens,
                    "Not enough tavern tokens.",
                )?;
                self.tavern.tokens -= rule.tokens;
                let mut found = false;
                for d in &rule.loot {
                    if draw.unit() < d.chance {
                        self.add_item(&d.item, draw.integer(d.qty));
                        found = true;
                    }
                }
                if !found {
                    self.add_item("coin_pouch", 2);
                }
            }
            TavernCommand::Serve { patron } => guarded(
                self.serve(patron),
                "That guest has left or you don't have the order.",
            )?,
            TavernCommand::ServeAll => {
                self.refresh_patrons(draw);
                let patrons: Vec<_> = self.tavern.patrons.iter().map(|p| p.uid).collect();
                for uid in patrons {
                    self.serve(uid);
                }
            }
            TavernCommand::Dice { stake } => self.dice(stake, draw)?,
            TavernCommand::SendTrip {
                crew,
                destination,
                duration,
                repeat,
            } => self.send_trip(crew, destination, duration, repeat)?,
            TavernCommand::RecallTrip { trip } => self.recall_trip(trip)?,
            TavernCommand::RepeatTrip { trip, repeat } => {
                self.tavern
                    .trips
                    .iter_mut()
                    .find(|t| t.uid == trip)
                    .ok_or("That crew is not away.")?
                    .repeat = repeat
            }
        }
        Ok(())
    }
}
