use crate::{catalog::DATA, get};
use chrono::{DateTime, Datelike, Timelike, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Calendar {
    pub at: i64,
    pub weather: Option<usize>,
    pub season: usize,
    pub night: bool,
    #[serde(default)]
    pub offset_minutes: i32,
    #[serde(default)]
    pub festival: Option<crate::festivals::Window>,
    #[serde(default)]
    pub fair: Option<crate::festivals::Window>,
}

const SEASONS: [&str; 4] = ["spring", "summer", "autumn", "winter"];

impl Calendar {
    pub fn at(unix_ms: i64, utc_offset_minutes: i32) -> Self {
        let offset_minutes = utc_offset_minutes.clamp(-720, 840);
        let millis = unix_ms.saturating_add(i64::from(offset_minutes) * 60_000);
        let Some(local) = DateTime::<Utc>::from_timestamp_millis(millis) else {
            return Self::default();
        };
        let season = ((local.month0() + 10) % 12 / 3) as usize;
        let night = local.hour() >= 21 || local.hour() < 6;
        let block = unix_ms.div_euclid(10_800_000);
        let total: f64 = DATA
            .weathers
            .iter()
            .map(|w| get(&w.weights, SEASONS[season]))
            .sum();
        let mut roll = Seeded::new(&format!("weather-{block}")).unit() * total;
        let weather = DATA.weathers.iter().position(|w| {
            roll -= get(&w.weights, SEASONS[season]);
            roll < 0.
        });
        let (festival, fair) = crate::festivals::calendar_windows(unix_ms, local, offset_minutes);
        Self {
            at: unix_ms,
            weather,
            season,
            night,
            offset_minutes,
            festival,
            fair,
        }
    }

    pub(crate) fn day_key(&self) -> String {
        self.local_day(self.at)
    }
    pub fn local_day(&self, at: i64) -> String {
        DateTime::<Utc>::from_timestamp_millis(
            at.saturating_add(i64::from(self.offset_minutes) * 60_000),
        )
        .map_or_else(
            || "1970-01-01".into(),
            |date| date.format("%Y-%m-%d").to_string(),
        )
    }

    pub fn week(&self) -> i64 {
        // Jan 1, 2024 is a Monday. Compute in local dates, not elapsed UTC hours.
        let days = self
            .at
            .saturating_add(i64::from(self.offset_minutes) * 60_000)
            .div_euclid(86_400_000);
        (days - 19_723).div_euclid(7)
    }
    pub fn monday_key(&self) -> String {
        self.local_day(
            (19_723 + self.week() * 7) * 86_400_000 - i64::from(self.offset_minutes) * 60_000,
        )
    }

    pub fn season(&self) -> &'static str {
        SEASONS[self.season.min(3)]
    }
    pub fn weather_name(&self) -> Option<&'static str> {
        self.weather
            .and_then(|i| DATA.weathers.get(i))
            .map(|w| w.name.as_str())
    }
    pub fn monster_multiplier(&self) -> f64 {
        self.weather
            .and_then(|i| DATA.weathers.get(i))
            .map_or(1., |w| w.monster)
    }
    pub(crate) fn modifier(&self, key: &str) -> f64 {
        let Some(w) = self.weather.and_then(|i| DATA.weathers.get(i)) else {
            return 0.;
        };
        get(&w.mods, key)
            + get(&DATA.season_mods[self.season()], key)
            + if self.night {
                get(&DATA.night_mods, key)
            } else {
                0.
            }
    }
    pub(crate) fn resonates(&self, id: &str) -> bool {
        self.weather
            .and_then(|i| DATA.weathers.get(i))
            .zip(DATA.resonance.get(id))
            .is_some_and(|(w, r)| (r.night && self.night) || r.weather.contains(&w.id))
    }
}

// The original deterministic weather and market stream; not used for player random draws.
pub(crate) struct Seeded(u32);
use crate::Draw;

// The original guilds and Lodge use a separate numeric stream.
pub(crate) struct WorldDraw(u64);
impl WorldDraw {
    pub(crate) fn new(seed: i64) -> Self {
        Self(seed.unsigned_abs() % 2_147_483_646 + 1)
    }
}
impl Draw for WorldDraw {
    fn unit(&mut self) -> f64 {
        self.0 = self.0 * 16_807 % 2_147_483_647;
        self.0 as f64 / 2_147_483_647.
    }
}

// The original random comparator over short lists follows Chromium's sort:
// find the natural run, then make binary insertions. A uniform shuffle would
// change every later draw in the authored world seed.
pub(crate) fn browser_random_order<T>(rows: &mut [T], draw: &mut impl Draw) {
    if rows.len() < 2 {
        return;
    }
    let reverse = draw.unit() < 0.5;
    let mut run = 2;
    while run < rows.len() && (draw.unit() < 0.5) == reverse {
        run += 1;
    }
    if reverse {
        rows[..run].reverse();
    }
    for index in run..rows.len() {
        let (mut low, mut high) = (0, index);
        while low < high {
            let mid = (low + high) / 2;
            if draw.unit() < 0.5 {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        rows[low..=index].rotate_right(1);
    }
}

impl Seeded {
    pub(crate) fn new(seed: &str) -> Self {
        let mut h = 1779033703u32 ^ seed.encode_utf16().count() as u32;
        for ch in seed.encode_utf16() {
            h = ((h ^ u32::from(ch)).wrapping_mul(3432918353)).rotate_left(13);
        }
        Self(h)
    }
}
impl Draw for Seeded {
    fn unit(&mut self) -> f64 {
        let h = (self.0 ^ (self.0 >> 16)).wrapping_mul(2246822507);
        let h = (h ^ (h >> 13)).wrapping_mul(3266489909);
        self.0 = h ^ (h >> 16);
        f64::from(self.0) / 4294967296.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_browser_weather_rolls() {
        for (ms, weather, season, night) in [
            (1767441600000, "cloudy", "winter", false),
            (1782871200000, "clear", "summer", true),
            (1792103400000, "fog", "autumn", true),
        ] {
            let actual = Calendar::at(ms, 0);
            let id = actual.weather.map(|i| DATA.weathers[i].id.as_str());
            assert_eq!(
                (id, actual.season(), actual.night),
                (Some(weather), season, night)
            );
        }
        let shifted = Calendar::at(1782871200000, -240);
        assert!(shifted.night);
    }
}
