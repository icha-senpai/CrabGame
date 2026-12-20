use crate::{
    Player,
    catalog::{DATA, Mods, Monster},
    get,
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Rules {
    pub bosses: Vec<Echo>,
    pub interval: f64,
    pub bonus: Mods,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Echo {
    #[serde(flatten)]
    pub monster: Monster,
    pub echo_of: String,
    pub rec_lvl: u32,
}
impl Player {
    pub fn echoes_open(&self) -> bool {
        !self.crown.endings.is_empty()
    }
    pub(crate) fn echo_modifier(&self, key: &str) -> f64 {
        get(&DATA.echoes.bonus, key) * self.echoes.len() as f64
    }
    pub(crate) fn record_echo(&mut self, monster: &str) {
        if let Some(e) = DATA.echoes.bosses.iter().find(|e| e.monster.id == monster)
            && self.echoes.insert(e.echo_of.clone())
        {
            self.notice = format!(
                "First victory over {}. A lasting bonus is yours.",
                e.monster.name
            );
        }
    }
}
