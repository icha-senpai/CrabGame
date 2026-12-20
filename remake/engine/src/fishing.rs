use crate::{
    Player,
    catalog::{Action, DATA},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub baits: Vec<Bait>,
    pub mastery_luck: f64,
    pub scenes: BTreeMap<String, [String; 2]>,
}
#[derive(Deserialize)]
pub struct Bait {
    pub id: String,
    pub power: f64,
    pub casket: Option<f64>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Fishing {
    pub bait: Option<String>,
    pub recent: VecDeque<Catch>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catch {
    pub id: String,
    pub water: String,
    pub n: u64,
}

impl Player {
    pub fn active_bait(&self) -> Option<&'static Bait> {
        let id = self.fishing.bait.as_ref().filter(|id| self.qty(id) > 0)?;
        DATA.fishing.baits.iter().find(|b| &b.id == id)
    }
    pub fn catch_table<'a>(&self, a: &'a Action) -> Vec<(&'a str, Option<f64>)> {
        let Some(catches) = &a.catch else {
            return vec![];
        };
        let weights = self.fish_weights_at(
            a,
            self.level("fishing"),
            self.active_bait().map_or(0., |b| b.power),
        );
        let total: f64 = weights.iter().map(|(_, w)| w).sum();
        let mut table: Vec<_> = catches
            .keys()
            .map(|id| {
                (
                    id.as_str(),
                    weights
                        .iter()
                        .find(|(key, _)| *key == id)
                        .map(|(_, w)| w / total),
                )
            })
            .collect();
        table.sort_by_key(|(id, _)| DATA.fish[*id].lvl);
        table
    }
    pub(crate) fn set_bait(&mut self, item: Option<String>) -> Result<(), String> {
        if item
            .as_ref()
            .is_some_and(|id| !DATA.fishing.baits.iter().any(|b| &b.id == id))
        {
            return Err("That item isn't fishing bait.".into());
        }
        self.fishing.bait = item;
        Ok(())
    }
    pub(crate) fn record_fish(&mut self, fish: &str, water: &str, n: u64) {
        self.fishing.recent.push_front(Catch {
            id: fish.into(),
            water: water.into(),
            n,
        });
        self.fishing.recent.truncate(10);
    }
}
