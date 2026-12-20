use crate::{
    Activity, Draw, FightKind, Player,
    catalog::{DATA, Mods, Monster},
    get,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OmenRules {
    pub signs: Vec<Omen>,
    pub chance: f64,
    pub sign_time: f64,
    pub offering_cost: u64,
    pub offering_chance: f64,
    pub aether_chance: f64,
    pub wish_limit: u64,
    pub boons: Vec<Boon>,
    pub wishes: Vec<Wish>,
    pub caravan: Vec<CaravanItem>,
    pub creatures: Vec<Creature>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Omen {
    pub id: String,
    pub icon: String,
    pub rarity: String,
    pub tint: String,
    pub name: String,
    pub desc: String,
    pub lore: String,
    pub hint: String,
    pub duration: f64,
    pub weight: f64,
    pub mods: Mods,
    pub hunt: Option<String>,
    pub pet: Option<String>,
    pub stardust: Option<Dust>,
    pub wishes: Option<Participation>,
    pub jackpot: Option<f64>,
    pub monster_mult: Option<f64>,
    pub rare_mult: Option<f64>,
    #[serde(default)]
    pub instant: bool,
    #[serde(default)]
    pub caravan: bool,
    #[serde(default)]
    pub gift: bool,
}
#[derive(Deserialize)]
pub struct Dust {
    pub action: f64,
    pub kill: f64,
    pub qty: [u64; 2],
}
#[derive(Deserialize)]
pub struct Participation {
    pub action: f64,
    pub kill: f64,
}
#[derive(Deserialize)]
pub struct Boon {
    pub id: String,
    pub name: String,
    pub weight: f64,
    pub duration: f64,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Wish {
    pub id: String,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct CaravanItem {
    pub id: String,
    pub item: Option<String>,
    pub qty: u64,
    #[serde(default)]
    pub relic: bool,
    pub gold: Option<u64>,
    pub stardust: Option<u64>,
}
#[derive(Deserialize)]
pub struct Creature {
    #[serde(flatten)]
    pub monster: Monster,
    pub desc: String,
    pub relic: Option<f64>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Omens {
    pub event: Option<Event>,
    pub seen: BTreeMap<String, u64>,
    pub kills: BTreeMap<String, u64>,
    pub wishes: BTreeMap<String, u64>,
    pub boon: Option<ActiveBoon>,
    pub offering: bool,
    pub event_serial: u64,
    pub next_live_roll: Option<i64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub sign: bool,
    pub left: f64,
    pub took_part: bool,
    pub offers: Vec<Offer>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offer {
    pub id: String,
    pub sold: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveBoon {
    pub id: String,
    pub left: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum OmenCommand {
    Offering,
    Buy { event: u64, item: String },
}

impl Player {
    pub fn sky_omen(&self) -> Option<&'static Omen> {
        DATA.omens
            .signs
            .iter()
            .find(|o| self.omens.event.as_ref().is_some_and(|e| e.id == o.id))
    }
    pub fn active_omen(&self) -> Option<&'static Omen> {
        self.omens
            .event
            .as_ref()
            .filter(|e| !e.sign)
            .and_then(|_| self.sky_omen())
    }
    pub fn active_boon(&self) -> Option<&'static Boon> {
        DATA.omens
            .boons
            .iter()
            .find(|b| self.omens.boon.as_ref().is_some_and(|a| a.id == b.id))
    }
    pub fn wishes(&self) -> u64 {
        self.omens.wishes.values().sum()
    }
    pub(crate) fn omen_modifier(&self, key: &str) -> f64 {
        self.active_omen().map_or(0., |o| get(&o.mods, key))
            + self.active_boon().map_or(0., |b| get(&b.mods, key))
            + DATA
                .omens
                .wishes
                .iter()
                .filter_map(|w| Some(get(&w.mods, key) * *self.omens.wishes.get(&w.id)? as f64))
                .sum::<f64>()
    }
    pub(crate) fn roll_live_omen(&mut self, draw: &mut impl Draw) {
        let now = self.calendar.at;
        if now == 0 {
            return;
        }
        if self.omens.next_live_roll.is_none() {
            self.omens.next_live_roll = Some(now.saturating_add(60_000));
        }
        if self.omens.next_live_roll.is_some_and(|due| due > now) {
            return;
        }
        self.omens.next_live_roll = Some(now.saturating_add(60_000));
        if self.omens.event.is_some() {
            return;
        }
        let rules = &DATA.omens;
        let offered = self.omens.offering;
        let multiplier = if self.fair_is("omen_night") {
            DATA.festivals.omen_mult
        } else {
            1.
        };
        let chance = if offered {
            rules.offering_chance
        } else {
            rules.chance
                * multiplier
                * if self.race().race_trait.as_deref() == Some("aether") {
                    rules.aether_chance
                } else {
                    1.
                }
        };
        if draw.unit() >= chance {
            return;
        }
        self.omens.offering = false;
        let weight = |o: &Omen| {
            o.weight
                * if offered && DATA.forge.rank(&o.rarity).unwrap_or(0) >= 2 {
                    2.
                } else {
                    1.
                }
        };
        let total: f64 = rules.signs.iter().map(weight).sum();
        let mut roll = draw.unit() * total;
        let chosen = rules
            .signs
            .iter()
            .find(|o| {
                roll -= weight(o);
                roll < 0.
            })
            .unwrap_or(&rules.signs[0]);
        self.omens.event_serial += 1;
        self.omens.event = Some(Event {
            id: chosen.id.clone(),
            sign: true,
            left: rules.sign_time,
            took_part: false,
            offers: vec![],
        });
        self.notice.clone_from(&chosen.hint);
    }
    pub(crate) fn update_omens(&mut self, secs: f64, draw: &mut impl Draw) {
        if let Some(e) = &mut self.omens.event {
            e.left -= secs;
            if e.left <= 0. {
                if e.sign {
                    self.start_omen(draw);
                } else {
                    self.end_omen(draw);
                }
            }
        }
        if let Some(b) = &mut self.omens.boon {
            b.left -= secs;
            if b.left <= 0. {
                self.omens.boon = None;
            }
        }
    }
    fn start_omen(&mut self, draw: &mut impl Draw) {
        let Some(o) = self.sky_omen() else {
            self.omens.event = None;
            return;
        };
        *self.omens.seen.entry(o.id.clone()).or_default() += 1;
        if self.fair_is("omen_night") {
            self.festivals.fair_points += 40;
        }
        if o.instant {
            self.omens.event = None;
            let gold = (draw.integer([120, 450]) as f64
                * (1. + f64::from(self.combat_level()) / 25.)
                * self.gold_multiplier())
            .floor();
            self.add_gold(gold);
            let dust = draw.integer([15, 40]);
            self.add_item("stardust", dust);
            let relic = (draw.unit() < 0.05).then(|| self.gain_relic("common", draw));
            self.announce(
                crate::alerts::AlertKind::Important,
                "locked-chest",
                format!(
                    "Found a lost chest: {gold:.0} gold, {dust} stardust{}.",
                    relic.map_or_else(String::new, |id| format!(" and {}", DATA.label(&id)))
                ),
            );
        } else {
            let offers = if o.caravan {
                let mut pool: Vec<_> = DATA.omens.caravan.iter().collect();
                (0..3)
                    .map(|_| Offer {
                        id: pool
                            .remove(draw.integer([0, pool.len() as u64 - 1]) as usize)
                            .id
                            .clone(),
                        sold: false,
                    })
                    .collect()
            } else {
                vec![]
            };
            self.omens.event = Some(Event {
                id: o.id.clone(),
                sign: false,
                left: o.duration,
                took_part: false,
                offers,
            });
            self.announce(
                crate::alerts::AlertKind::Important,
                "crystal-ball",
                format!("{} has arrived.", o.name),
            );
        }
    }
    fn end_omen(&mut self, draw: &mut impl Draw) {
        let o = self.active_omen();
        let took_part = self.omens.event.take().is_some_and(|e| e.took_part);
        let Some(o) = o else {
            return;
        };
        if matches!(&self.activity, Some(Activity::Combat(f)) if f.kind == FightKind::Omen) {
            self.activity = None;
        }
        self.notice = format!("{} has ended.", o.name);
        if !took_part {
            return;
        }
        if o.gift {
            if !self.pets.care.contains_key("wandering_eye") {
                self.pets.admit("wandering_eye".into(), self.calendar.at);
            } else {
                self.gain_relic("mythic", draw);
            }
        }
        let mut roll = draw.unit() * DATA.omens.boons.iter().map(|b| b.weight).sum::<f64>();
        let boon = DATA
            .omens
            .boons
            .iter()
            .find(|b| {
                roll -= b.weight;
                roll < 0.
            })
            .unwrap_or(&DATA.omens.boons[0]);
        self.omens.boon = Some(ActiveBoon {
            id: boon.id.clone(),
            left: boon.duration,
        });
        self.announce_moment(
            crate::recap::MomentKind::Success,
            "crystal-ball",
            format!("{} has ended. You received {}.", o.name, boon.name),
        );
    }
    pub(crate) fn participate_omen(
        &mut self,
        action_time: Option<f64>,
        hunted: Option<&str>,
        draw: &mut impl Draw,
    ) -> bool {
        let Some(o) = self.active_omen() else {
            return false;
        };
        self.omens.event.as_mut().expect("active omen").took_part = true;
        if let Some(id) = hunted {
            *self.omens.kills.entry(id.into()).or_default() += 1;
            if let Some(chance) = DATA
                .omens
                .creatures
                .iter()
                .find(|c| c.monster.id == id)
                .and_then(|c| c.relic)
                && draw.unit() < chance
            {
                self.gain_relic("common", draw);
            }
            self.roll_pet(|p| p.omen.as_ref() == Some(&o.id), 1., draw);
            if id == "gilded_goblin" {
                self.end_omen(draw);
                return true;
            }
            return false;
        }
        let scale = action_time.map_or(1., |time| time / 3.);
        if let Some(dust) = &o.stardust
            && draw.unit() < action_time.map_or(dust.kill, |_| dust.action) * scale
        {
            self.add_item("stardust", draw.integer(dust.qty));
        }
        if o.jackpot
            .is_some_and(|chance| draw.unit() < chance * action_time.map_or(2., |_| scale))
        {
            let gold = (30 + u64::from(self.combat_level()) * 40) * draw.integer([8, 12]);
            self.add_gold(gold as f64 * self.gold_multiplier());
        }
        if let Some(wishes) = &o.wishes
            && draw.unit() < action_time.map_or(wishes.kill, |_| wishes.action) * scale
            && self.wishes() < DATA.omens.wish_limit
        {
            let pool = &DATA.omens.wishes;
            let wish = &pool[draw.integer([0, pool.len() as u64 - 1]) as usize];
            *self.omens.wishes.entry(wish.id.clone()).or_default() += 1;
        }
        if o.pet.is_some() && (action_time.is_none() || o.id != "blood_moon") {
            self.roll_pet(|p| p.omen.as_ref() == Some(&o.id), scale, draw);
        }
        false
    }
    pub fn omen_monster(&self, id: &str) -> Option<Monster> {
        let mut m = DATA
            .omens
            .creatures
            .iter()
            .find(|c| c.monster.id == id)?
            .monster
            .clone();
        let cl = u64::from(self.combat_level());
        let level = cl as f64;
        if id == "gilded_goblin" {
            m.hp = 15. + (level * 1.5).round();
            m.def = (level * 0.7).round();
            m.gold = [cl * 150, cl * 300];
        } else {
            m.hp = 20. + level * 2.;
            m.att = (level * 1.3).round();
            m.def = level;
            m.max_hit = (2. + level * 0.25).round().max(2.);
            m.gold = [cl * 20, cl * 50];
            m.weak = Some(["melee", "ranged", "magic"][cl as usize % 3].into());
        }
        Some(m)
    }
    pub fn can_offer_omen(&self) -> bool {
        self.omens.event.is_none()
            && !self.omens.offering
            && self.qty("stardust") >= DATA.omens.offering_cost
    }
    pub fn can_buy_caravan(&self, offer: &Offer) -> bool {
        !offer.sold
            && self.active_omen().is_some_and(|o| o.caravan)
            && DATA
                .omens
                .caravan
                .iter()
                .find(|c| c.id == offer.id)
                .is_some_and(|c| {
                    c.gold.map_or_else(
                        || self.qty("stardust") >= c.stardust.unwrap_or(0),
                        |g| self.gold >= g as f64,
                    )
                })
    }
    pub(crate) fn omen_command(
        &mut self,
        order: OmenCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match order {
            OmenCommand::Offering => {
                if !self.can_offer_omen() {
                    return Err("An offering is unavailable.".into());
                }
                self.remove_item("stardust", DATA.omens.offering_cost);
                self.omens.offering = true;
                self.notice = "Offered stardust to call the next omen.".into();
            }
            OmenCommand::Buy { event, item } => {
                let offer = self
                    .omens
                    .event
                    .as_ref()
                    .filter(|_| event == self.omens.event_serial)
                    .and_then(|e| {
                        e.offers
                            .iter()
                            .position(|o| o.id == item && self.can_buy_caravan(o))
                    })
                    .ok_or("That caravan offer is no longer available.")?;
                let row = DATA
                    .omens
                    .caravan
                    .iter()
                    .find(|row| row.id == item)
                    .expect("validated offer");
                if let Some(gold) = row.gold {
                    self.gold -= gold as f64;
                } else {
                    self.remove_item("stardust", row.stardust.unwrap_or(0));
                }
                self.omens.event.as_mut().expect("validated caravan").offers[offer].sold = true;
                let id = if row.relic {
                    self.gain_relic("common", draw)
                } else {
                    let id = row.item.as_ref().expect("caravan item");
                    self.add_item(id, row.qty);
                    id.clone()
                };
                self.notice = format!("Bought {} from the caravan.", DATA.label(&id));
            }
        }
        Ok(())
    }
}
