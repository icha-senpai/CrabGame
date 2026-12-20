use crate::{
    Draw, Player, Plot,
    catalog::{DATA, Stock},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FarmRules {
    pub soil: Vec<Soil>,
    pub bountiful: f64,
    pub pests: f64,
    pub scarecrow: f64,
    pub shoo_xp: f64,
    pub hybrids: Vec<Hybrid>,
    pub hybrid_chance: f64,
    pub buildings: Vec<Building>,
    pub flowers: Vec<String>,
    pub season_bonus: f64,
    pub seasons: BTreeMap<String, String>,
}
#[derive(Deserialize)]
pub struct Soil {
    pub id: String,
    pub level: u8,
    pub r#yield: u64,
    pub bountiful: f64,
    #[serde(default)]
    pub speed: f64,
}
#[derive(Deserialize)]
pub struct Hybrid {
    pub id: String,
    pub parents: [String; 2],
}
#[derive(Deserialize)]
pub struct Building {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub costs: Vec<Stock>,
    pub every: Option<f64>,
    pub store: Option<usize>,
    #[serde(default)]
    pub makes: indexmap::IndexMap<String, [u64; 2]>,
    #[serde(default)]
    pub speed: f64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Farm {
    pub buildings: BTreeMap<String, usize>,
    pub made_at: BTreeMap<String, f64>,
    pub hybrids: BTreeSet<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum FarmCommand {
    PlantAll { crop: String },
    HarvestAll,
    Fertilize { plot: usize, soil: String },
    Shoo { plot: usize },
    Build { id: String },
    Collect { id: String },
}
impl Player {
    pub fn building_level(&self, id: &str) -> usize {
        self.farm.buildings.get(id).copied().unwrap_or(0)
    }
    pub fn crop_in_season(&self, crop: &str) -> bool {
        DATA.farm
            .seasons
            .get(crop)
            .is_some_and(|s| s == self.calendar.season())
    }
    pub fn can_fertilize(&self, index: usize, soil: &Soil) -> bool {
        self.qty(&soil.id) > 0
            && self
                .plots
                .get(index)
                .and_then(Option::as_ref)
                .is_some_and(|p| p.soil < soil.level && p.remaining > 0.)
    }
    pub(crate) fn well_speed(&self) -> f64 {
        self.building_level("well") as f64
            * DATA
                .farm
                .buildings
                .iter()
                .find(|b| b.id == "well")
                .expect("farm well")
                .speed
    }
    pub(crate) fn crop_yield(&self, p: &Plot, base: u64) -> u64 {
        let mut n = base
            + DATA
                .farm
                .soil
                .iter()
                .find(|s| s.level == p.soil)
                .map_or(0, |s| s.r#yield);
        if self.crop_in_season(&p.crop) {
            n = (n as f64 * (1. + DATA.farm.season_bonus)).round() as u64;
        }
        match p.event.as_deref() {
            Some("bountiful") => n * 2,
            Some("pests") => (n / 2).max(1),
            _ => n,
        }
    }
    pub(crate) fn plot_event(&mut self, index: usize, draw: &mut impl Draw) {
        let p = self.plots[index].as_ref().expect("growing plot");
        let rules = &DATA.farm;
        let bountiful = rules.bountiful
            + rules
                .soil
                .iter()
                .find(|s| s.level == p.soil)
                .map_or(0., |s| s.bountiful)
            + self.modifier("loot") * 0.5;
        let pests =
            rules.pests * (1. - self.building_level("scarecrow") as f64 * rules.scarecrow).max(0.);
        let roll = draw.unit();
        let p = self.plots[index].as_mut().expect("growing plot");
        p.rolled = true;
        p.event = if roll < bountiful {
            Some("bountiful".into())
        } else if roll < bountiful + pests {
            Some("pests".into())
        } else {
            None
        };
    }
    pub fn hybrid_between(&self, first: &str, second: &str) -> Option<&'static Hybrid> {
        DATA.farm.hybrids.iter().find(|h| {
            h.parents[0] == first && h.parents[1] == second
                || h.parents[1] == first && h.parents[0] == second
        })
    }
    pub(crate) fn try_cross(
        &mut self,
        index: usize,
        crop: &str,
        draw: &mut impl Draw,
    ) -> Option<&'static Hybrid> {
        let chance =
            DATA.farm.hybrid_chance * (1. + f64::from(self.mastery_level("farming", crop)) / 100.);
        let mut adjacent = [index.wrapping_sub(1), index + 1]
            .into_iter()
            .filter_map(|i| self.plots.get(i)?.as_ref())
            .filter_map(|p| self.hybrid_between(crop, &p.crop));
        let h = adjacent.find(|_| draw.unit() < chance)?;
        self.add_item(&format!("{}_seed", h.id), draw.integer([1, 2]));
        self.farm.hybrids.insert(h.id.clone());
        Some(h)
    }
    fn building_step(&self, b: &Building) -> Option<(usize, f64, usize)> {
        let rank = self.building_level(&b.id);
        let every = b.every.filter(|_| rank > 0)?;
        Some((rank, every / rank as f64, b.store? * rank))
    }
    pub fn farm_ready(&self, b: &Building) -> usize {
        let Some((_, step, cap)) = self.building_step(b) else {
            return 0;
        };
        let now = self.calendar.at as f64;
        let since = (now - self.farm.made_at.get(&b.id).copied().unwrap_or(now)).max(0.);
        ((since / step).floor() as usize).min(cap)
    }
    pub fn farm_next_seconds(&self, b: &Building) -> Option<f64> {
        let (_, step, _) = self.building_step(b)?;
        let now = self.calendar.at as f64;
        Some(
            (step - (now - self.farm.made_at.get(&b.id).copied().unwrap_or(now)).rem_euclid(step))
                / 1000.,
        )
    }
    pub(crate) fn collect_farm(&mut self, id: &str, draw: &mut impl Draw) -> Result<(), String> {
        let b = DATA
            .farm
            .buildings
            .iter()
            .find(|b| b.id == id)
            .ok_or("Unknown yard building.")?;
        let n = self.farm_ready(b);
        let Some((rank, step, cap)) = self.building_step(b).filter(|_| n > 0) else {
            return Err("Nothing is ready to collect.".into());
        };
        let busy_bees = id == "hive"
            && self
                .plots
                .iter()
                .flatten()
                .any(|p| DATA.farm.flowers.contains(&p.crop));
        let mut got = Stock::new();
        for _ in 0..n {
            for (id, range) in &b.makes {
                *got.entry(id.clone()).or_default() += draw.integer(*range);
            }
            if busy_bees {
                *got.entry("honey".into()).or_default() += 1;
            }
        }
        for (id, qty) in &got {
            self.add_item(id, *qty);
        }
        let now = self.calendar.at as f64;
        let made = self.farm.made_at.entry(id.into()).or_insert(now);
        *made = if n == cap {
            now
        } else {
            *made + n as f64 * step
        };
        self.add_xp("farming", (n * 20 * rank) as f64, true);
        self.notice = format!(
            "Collected {}.",
            got.iter()
                .map(|(id, qty)| format!("{qty} × {}", DATA.label(id)))
                .collect::<Vec<_>>()
                .join(" · ")
        );
        Ok(())
    }
    pub(crate) fn farm_command(
        &mut self,
        order: FarmCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match order {
            FarmCommand::PlantAll { crop } => {
                let n = (0..self.plots.len())
                    .filter(|&index| self.plant(index, &crop).is_ok())
                    .count();
                if n == 0 {
                    return Err("Can't plant that crop in any plot.".into());
                }
            }
            FarmCommand::HarvestAll => {
                for i in 0..self.plots.len() {
                    let _ = self.harvest(i, draw);
                }
            }
            FarmCommand::Fertilize { plot, soil } => {
                let rule = DATA
                    .farm
                    .soil
                    .iter()
                    .find(|s| s.id == soil && self.can_fertilize(plot, s))
                    .ok_or("That plot can't use this fertilizer.")?;
                self.remove_item(&rule.id, 1);
                let p = self.plots[plot].as_mut().expect("plot checked");
                p.soil = rule.level;
                p.remaining *= 1. - rule.speed;
            }
            FarmCommand::Shoo { plot } => {
                let p = self
                    .plots
                    .get_mut(plot)
                    .and_then(Option::as_mut)
                    .filter(|p| p.event.as_deref() == Some("pests"))
                    .ok_or("There are no pests to shoo.")?;
                let crop_level = DATA.crops[&p.crop].lvl;
                p.event = None;
                self.add_xp(
                    "farming",
                    DATA.farm.shoo_xp * (f64::from(crop_level) / 5.).max(1.),
                    true,
                );
            }
            FarmCommand::Build { id } => {
                let level = self.building_level(&id);
                let b = DATA
                    .farm
                    .buildings
                    .iter()
                    .find(|b| b.id == id)
                    .ok_or("Unknown yard building.")?;
                let cost = b
                    .costs
                    .get(level)
                    .filter(|cost| self.can_pay(cost))
                    .ok_or("That building is maxed out or requires more materials.")?;
                self.pay(cost);
                if level == 0 && b.every.is_some() {
                    self.farm
                        .made_at
                        .insert(id.clone(), self.calendar.at as f64);
                }
                self.farm.buildings.insert(id, level + 1);
            }
            FarmCommand::Collect { id } => self.collect_farm(&id, draw)?,
        }
        Ok(())
    }
}
