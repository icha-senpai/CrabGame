use crate::{
    Fight, Player,
    catalog::{Ability, Buff, DATA, Monster},
    get,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SLOTS: [&str; 8] = [
    "head", "cape", "amulet", "weapon", "body", "shield", "legs", "ammo",
];
const MAX_LOADOUTS: usize = 3;
const BAR_SIZE: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prep {
    pub bars: BTreeMap<String, Vec<String>>,
    pub auto: bool,
    pub retreat: bool,
    pub retreat_at: u32,
    pub eat_at: u32,
    pub low_at: u32,
    pub interrupt: bool,
    pub defend: bool,
    pub break_heal: bool,
    #[serde(default = "brace_default")]
    pub brace: bool,
    pub stop_task: bool,
    pub loadouts: BTreeMap<usize, Loadout>,
}
impl Default for Prep {
    fn default() -> Self {
        Self {
            bars: [
                ("melee", "power_strike"),
                ("ranged", "aimed_shot"),
                ("magic", "arcane_bolt"),
            ]
            .into_iter()
            .map(|(kind, first)| (kind.into(), vec![first.into()]))
            .collect(),
            auto: true,
            retreat: false,
            retreat_at: 25,
            eat_at: 50,
            low_at: 40,
            interrupt: true,
            defend: true,
            break_heal: true,
            brace: true,
            stop_task: false,
            loadouts: BTreeMap::new(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Loadout {
    pub name: String,
    pub equipment: BTreeMap<String, String>,
    pub style: String,
    pub spell: String,
    pub food: Option<String>,
    pub potion: Option<String>,
    pub prayer: Option<String>,
    pub bar: Vec<String>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tactic {
    Auto,
    Retreat,
    Interrupt,
    LowHealth,
    BreakHeal,
    Brace,
    StopOnTask,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Threshold {
    Eat,
    Retreat,
    Defend,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PrepCommand {
    ToggleAbility { id: String },
    MoveAbility { id: String, earlier: bool },
    Toggle { rule: Tactic },
    Threshold { kind: Threshold, percent: u32 },
    Save { slot: usize, name: String },
    Apply { slot: usize },
    Delete { slot: usize },
}

const fn brace_default() -> bool {
    true
}

fn interrupts(a: &Ability) -> bool {
    a.fx.iter().any(|id| matches!(id.as_str(), "stun" | "slow"))
}
impl Player {
    pub fn style_type(&self) -> &'static str {
        DATA.styles
            .iter()
            .find(|s| s.id == self.style)
            .map_or("melee", |s| s.r#type.as_str())
    }
    pub fn ability_level(&self) -> u32 {
        let ty = self.style_type();
        self.level(if ty == "melee" { "attack" } else { ty })
    }
    pub fn ability_bar(&self) -> &[String] {
        self.prep
            .bars
            .get(self.style_type())
            .map_or(&[], Vec::as_slice)
    }
    pub(crate) fn hero_boon(&self, f: &Fight, value: impl Fn(&Buff) -> f64) -> f64 {
        f.boons
            .keys()
            .filter_map(|name| name.strip_prefix("hero:").and_then(|id| DATA.buffs.get(id)))
            .map(value)
            .sum()
    }
    pub(crate) fn ready_ability(
        &self,
        f: &Fight,
        m: &Monster,
        reaction: bool,
    ) -> Option<&'static Ability> {
        if !self.prep.auto {
            return None;
        }
        let rows = &DATA.abilities[self.style_type()];
        let candidates = self.ability_bar().iter().filter_map(|id| {
            rows.iter()
                .find(|a| &a.id == id && self.ability_level() >= a.lvl)
        });
        let ready = |a: &Ability| f.energy >= a.cost && get(&f.cooldowns, &a.id) <= 0.;
        let active_buff = |a: &Ability| {
            a.buff
                .as_ref()
                .is_some_and(|b| f.boons.contains_key(&format!("hero:{b}")))
        };
        let charge = f.charge.as_ref().and_then(|c| DATA.moves.get(&c.id));
        if charge.is_some_and(|c| c.cut) && self.prep.interrupt {
            if let Some(a) = candidates.clone().find(|a| ready(a) && interrupts(a)) {
                return Some(a);
            }
        }
        if reaction {
            return None;
        }
        if self.prep.defend
            && self.hp <= self.max_hp() * f64::from(self.prep.low_at) / 100.
            && let Some(a) = candidates.clone().find(|a| {
                ready(a)
                    && !active_buff(a)
                    && (a.heal > 0. || matches!(a.buff.as_deref(), Some("ward" | "evasion")))
            })
        {
            return Some(a);
        }
        if charge.is_some_and(|c| c.heal.is_some())
            && self.prep.break_heal
            && let Some(a) = candidates
                .clone()
                .filter(|a| ready(a) && a.mult > 0.)
                .rev()
                .max_by(|a, b| {
                    (a.mult * f64::from(a.hits)).total_cmp(&(b.mult * f64::from(b.hits)))
                })
        {
            return Some(a);
        }
        let reserve = self.prep.interrupt
            && self
                .encounter_moves(f, m)
                .iter()
                .any(|id| DATA.moves[*id].cut);
        let keep = |a: &Ability| reserve && interrupts(a);
        let mut energy = candidates
            .clone()
            .filter(|a| keep(a) && get(&f.cooldowns, &a.id) <= 0.)
            .map(|a| a.cost)
            .fold(0., f64::max);
        for a in candidates {
            if get(&f.cooldowns, &a.id) > 0.
                || keep(a)
                || active_buff(a)
                || (a.heal > 0. && self.hp > self.max_hp() * 0.7)
            {
                continue;
            }
            if f.energy - a.cost >= energy {
                return Some(a);
            }
            energy = energy.max(a.cost);
        }
        None
    }
    pub(crate) fn prep_command(&mut self, command: PrepCommand) -> Result<(), String> {
        match command {
            PrepCommand::ToggleAbility { id } => {
                let ty = self.style_type();
                if !DATA.abilities[ty]
                    .iter()
                    .any(|a| a.id == id && a.lvl <= self.ability_level())
                {
                    return Err("That ability is not unlocked for the selected style.".into());
                }
                let bar = self.prep.bars.entry(ty.into()).or_default();
                if let Some(i) = bar.iter().position(|k| k == &id) {
                    bar.remove(i);
                } else if bar.len() < BAR_SIZE {
                    bar.push(id);
                } else {
                    return Err("The ability bar is full.".into());
                }
            }
            PrepCommand::MoveAbility { id, earlier } => {
                let bar = self.prep.bars.entry(self.style_type().into()).or_default();
                if let Some(i) = bar.iter().position(|k| k == &id)
                    && let Some(j) = if earlier {
                        i.checked_sub(1)
                    } else {
                        (i + 1 < bar.len()).then_some(i + 1)
                    }
                {
                    bar.swap(i, j);
                }
            }
            PrepCommand::Toggle { rule } => {
                let state = match rule {
                    Tactic::Auto => &mut self.prep.auto,
                    Tactic::Retreat => &mut self.prep.retreat,
                    Tactic::Interrupt => &mut self.prep.interrupt,
                    Tactic::LowHealth => &mut self.prep.defend,
                    Tactic::BreakHeal => &mut self.prep.break_heal,
                    Tactic::Brace => &mut self.prep.brace,
                    Tactic::StopOnTask => &mut self.prep.stop_task,
                };
                *state = !*state;
            }
            PrepCommand::Threshold { kind, percent } => {
                let (target, min, max) = match kind {
                    Threshold::Eat => (&mut self.prep.eat_at, 20, 80),
                    Threshold::Retreat => (&mut self.prep.retreat_at, 10, 50),
                    Threshold::Defend => (&mut self.prep.low_at, 15, 70),
                };
                if !(min..=max).contains(&percent) || percent % 5 != 0 {
                    return Err("That health threshold is outside the range.".into());
                }
                *target = percent;
            }
            PrepCommand::Save { slot, name } => {
                if slot >= MAX_LOADOUTS {
                    return Err("Unknown loadout slot.".into());
                }
                let name = name
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(40)
                    .collect::<String>();
                self.prep.loadouts.insert(
                    slot,
                    Loadout {
                        name: if name.is_empty() {
                            format!("Loadout {}", slot + 1)
                        } else {
                            name
                        },
                        equipment: self.equipment.clone(),
                        style: self.style.clone(),
                        spell: self.spell.clone(),
                        food: self.food.clone(),
                        potion: self.estate.selected_potion.clone(),
                        prayer: self.estate.prayer.clone(),
                        bar: self.ability_bar().to_vec(),
                    },
                );
            }
            PrepCommand::Apply { slot } => {
                let lo = self
                    .prep
                    .loadouts
                    .get(&slot)
                    .cloned()
                    .ok_or("That loadout is empty.")?;
                let mut missing = Vec::new();
                for key in SLOTS {
                    let desired = lo.equipment.get(key);
                    if self.equipment.get(key) == desired {
                        continue;
                    }
                    if let Some(id) = desired {
                        if self.equip(id).is_err() {
                            missing.push(DATA.label(id).to_owned());
                        }
                    } else {
                        self.unequip(key, false);
                    }
                }
                self.style = lo.style;
                self.spell = lo.spell;
                self.prep.bars.insert(self.style_type().into(), lo.bar);
                if let Some(id) = lo.food.filter(|id| self.qty(id) > 0) {
                    self.food = Some(id);
                }
                if let Some(id) = lo.potion.filter(|id| self.qty(id) > 0) {
                    self.estate.selected_potion = Some(id);
                }
                if lo.prayer.as_ref().is_none_or(|id| {
                    DATA.church
                        .prayers
                        .iter()
                        .any(|p| &p.id == id && p.lvl <= self.level("prayer"))
                }) {
                    self.estate.prayer = lo.prayer;
                }
                self.notice = if missing.is_empty() {
                    format!("{} ready.", lo.name)
                } else {
                    format!("Missing: {}.", missing.join(", "))
                };
            }
            PrepCommand::Delete { slot } => {
                self.prep.loadouts.remove(&slot);
            }
        }
        Ok(())
    }
}
