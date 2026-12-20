//! News is an observation of guild state, not an extra renown payout.
use crate::{Draw, Player, calendar::WorldDraw, catalog::DATA, enigmas::index};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const DAY: i64 = 86_400_000;
const RETAINED: usize = 40;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GuildNews {
    rumour_day: Option<i64>,
    entries: VecDeque<GuildNewsEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuildNewsEntry {
    pub at: i64,
    pub kind: GuildNewsKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuildNewsKind {
    Deal {
        guild: String,
        renown: u64,
    },
    FormerLeader {
        guild: String,
        name: String,
        fate: String,
        joined: Option<String>,
    },
}

impl GuildNews {
    pub fn entries(&self) -> impl Iterator<Item = &GuildNewsEntry> {
        self.entries.iter()
    }

    pub(crate) fn push(&mut self, at: i64, kind: GuildNewsKind) {
        self.entries.push_front(GuildNewsEntry { at, kind });
        self.entries.truncate(RETAINED);
    }
}

impl Player {
    pub(crate) fn tick_fallen_rumour(&mut self) {
        let now = self.calendar.at;
        let day = now.div_euclid(DAY);
        let h = &mut self.guilds.leadership;
        if h.fallen.is_empty() || h.news.rumour_day == Some(day) {
            return;
        }
        h.news.rumour_day = Some(day);
        let mut eligible: Vec<_> = h
            .fallen
            .iter()
            .filter(|(_, f)| f.fate != "stay" && !(f.fate == "mercenary" && f.hired))
            .collect();
        if eligible.is_empty() {
            return;
        }
        // The browser draws from the order in which leaders fell, not guild ID order.
        eligible.sort_by_key(|(_, f)| f.at);
        let mut rng = WorldDraw::new(day * 31 + eligible.len() as i64);
        if rng.unit() >= DATA.guild_leadership.fallen_rumour {
            return;
        }
        let (id, f) = eligible[index(&mut rng, eligible.len())];
        h.news.push(
            now,
            GuildNewsKind::FormerLeader {
                guild: id.clone(),
                name: f.name.clone(),
                fate: f.fate.clone(),
                joined: f.joined.clone(),
            },
        );
    }
}
