use crate::{
    Draw, Player,
    catalog::{DATA, Mods},
    get, level_from,
    tavern::roll_name,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryRules {
    pub names: indexmap::IndexMap<String, String>,
    pub acts: Vec<Act>,
    pub chapters: Vec<Chapter>,
    pub people: Vec<Person>,
    pub memories: Vec<Memory>,
    pub origin_memory: BTreeMap<String, String>,
    pub race_memory: BTreeMap<String, String>,
}
#[derive(Deserialize)]
pub struct Act {
    pub id: String,
    pub title: String,
    pub icon: String,
}
#[derive(Deserialize)]
pub struct Chapter {
    pub id: String,
    pub act: String,
    pub icon: String,
    pub title: String,
    pub text: Vec<String>,
    pub hint: Option<String>,
    #[serde(rename = "goalRoute")]
    pub goal_route: Option<String>,
    #[serde(default)]
    pub ending: bool,
}
#[derive(Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub role: String,
    pub desc: String,
    pub icon: String,
    pub tint: String,
    pub met: String,
    pub lines: Vec<Line>,
}
#[derive(Deserialize)]
pub struct Line {
    pub id: String,
    pub text: Option<String>,
}
#[derive(Deserialize)]
pub struct Memory {
    pub id: String,
    pub n: Option<u32>,
    pub race: Option<String>,
    pub title: String,
    pub text: String,
}
#[derive(Deserialize)]
pub struct Achievement {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub gold: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrownRules {
    pub sockets: usize,
    pub choice_boss: String,
    pub deep_kills: u64,
    pub shards: Vec<Shard>,
    pub endings: Vec<Ending>,
}
#[derive(Deserialize)]
pub struct Shard {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub hint: String,
    pub icon: String,
    pub tint: String,
    pub mods: Mods,
    pub power: Power,
    #[serde(default)]
    pub heart: bool,
}
#[derive(Deserialize)]
pub struct Power {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub time: Option<i64>,
    pub cd: i64,
    pub instant: Option<String>,
    #[serde(default)]
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Ending {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub action: String,
    pub icon: String,
    pub tint: String,
    pub title: String,
    pub mods: Mods,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Story {
    pub names: BTreeMap<String, String>,
    pub chapters: BTreeMap<String, i64>,
    pub read: BTreeSet<String>,
    pub spoken: BTreeMap<String, u64>,
    pub last_line: Option<(String, String)>,
    pub achievements: BTreeMap<String, i64>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Crown {
    pub found: BTreeMap<String, i64>,
    pub sockets: Vec<Option<String>>,
    pub active: BTreeMap<String, i64>,
    pub ready: BTreeMap<String, i64>,
    pub chosen: Option<String>,
    pub endings: BTreeMap<String, i64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum StoryCommand {
    Read { id: String },
    ReadAll,
    Talk { person: String },
    Socket { index: usize, shard: Option<String> },
    UsePower { id: String },
    Ending { id: String },
}

pub struct Goal<'a> {
    pub route: &'a str,
    pub icon: &'a str,
    pub text: String,
}

impl Player {
    pub fn next_goal(&self) -> Option<Goal<'static>> {
        if let Some(quest) = DATA.quests.iter().find(|q| self.quest_ready(q)) {
            return Some(Goal {
                route: "/quests",
                icon: "scroll-unfurled",
                text: format!("Ready to turn in: {}", quest.name),
            });
        }
        if self.can_end() {
            return Some(Goal {
                route: "/crown",
                icon: "crown",
                text: "Choose the fate of the Crown".into(),
            });
        }
        DATA.story.chapters.iter().find_map(|chapter| {
            let route = chapter.goal_route.as_deref()?;
            if self.chapter_unlocked(&chapter.id) {
                return None;
            }
            let hint = chapter
                .hint
                .as_deref()
                .filter(|hint| !hint.is_empty())
                .unwrap_or(&chapter.title);
            Some(Goal {
                route,
                icon: &chapter.icon,
                text: self.story_text(hint),
            })
        })
    }

    pub fn chapter_unlocked(&self, id: &str) -> bool {
        self.story.chapters.contains_key(id)
    }
    pub fn initialise_story(&mut self, draw: &mut impl Draw) {
        for (id, kind) in &DATA.story.names {
            if self.story.names.contains_key(id) {
                continue;
            }
            let mut name = roll_name(draw, kind == "she");
            for _ in 0..32 {
                if !self.story.names.values().any(|n| n == &name) {
                    break;
                }
                name = roll_name(draw, kind == "she");
            }
            if self.story.names.values().any(|n| n == &name) {
                // A test draw may repeat; the browser never exhausts its name pool with ordinary draws.
                name = format!("{name} {id}");
            }
            self.story.names.insert(id.clone(), name);
        }
        self.check_story();
    }
    pub fn story_text(&self, src: &str) -> String {
        // Replace the two previously-fixed names in authored prose in one pass. Word boundaries
        // keep the same names inside templates and avoid replacing substrings of other words.
        let mut text = String::with_capacity(src.len());
        let mut word = String::new();
        let flush = |word: &mut String, text: &mut String| {
            text.push_str(match word.as_str() {
                "Edmund" => self
                    .story
                    .names
                    .get("edmund")
                    .map_or("Edmund", String::as_str),
                "Selene" => self
                    .story
                    .names
                    .get("selene")
                    .map_or("Selene", String::as_str),
                _ => word.as_str(),
            });
            word.clear();
        };
        for ch in src.chars() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                word.push(ch);
            } else {
                flush(&mut word, &mut text);
                text.push(ch);
            }
        }
        flush(&mut word, &mut text);
        for (id, name) in &self.story.names {
            text = text.replace(&format!("{{{id}}}"), name);
        }
        text.replace("{morwen}", "Morwen")
            .replace("{hero}", &self.profile.name)
    }
    pub fn unread_chapters(&self) -> usize {
        self.story
            .chapters
            .keys()
            .filter(|id| !self.story.read.contains(*id))
            .count()
    }
    pub fn memory_unlocked(&self, memory: &Memory) -> bool {
        if let Some(race) = &memory.race {
            self.aether.races.get(race).copied().unwrap_or(0) > 0
        } else {
            memory.n.is_some_and(|n| self.aether.count >= u64::from(n))
        }
    }
    pub fn journal_unread(&self) -> usize {
        self.unread_chapters()
            + DATA
                .story
                .memories
                .iter()
                .filter(|m| self.memory_unlocked(m) && !self.story.read.contains(&m.id))
                .count()
    }
    pub fn shard_active(&self, id: &str) -> bool {
        self.crown.found.contains_key(id)
            && DATA
                .crown
                .shards
                .iter()
                .find(|s| s.id == id)
                .is_some_and(|def| {
                    def.heart || self.crown.sockets.iter().flatten().any(|slot| slot == id)
                })
    }
    pub fn crown_whole(&self) -> bool {
        DATA.crown
            .shards
            .iter()
            .all(|s| self.crown.found.contains_key(&s.id))
    }
    pub fn can_end(&self) -> bool {
        self.crown_whole()
            && self
                .kills_by
                .get(&DATA.crown.choice_boss)
                .copied()
                .unwrap_or(0)
                > 0
            && self.crown.chosen.is_none()
    }
    pub fn power_left(&self, id: &str) -> i64 {
        (self.crown.active.get(id).copied().unwrap_or(0) - self.calendar.at).max(0)
    }
    pub fn power_wait(&self, id: &str) -> i64 {
        (self.crown.ready.get(id).copied().unwrap_or(0) - self.calendar.at).max(0)
    }
    pub(crate) fn crown_modifier(&self, key: &str) -> f64 {
        DATA.crown
            .shards
            .iter()
            .filter(|s| self.shard_active(&s.id))
            .map(|s| {
                get(&s.mods, key)
                    + if self.power_left(&s.id) > 0 {
                        get(&s.power.mods, key)
                    } else {
                        0.
                    }
            })
            .sum::<f64>()
            + DATA
                .crown
                .endings
                .iter()
                .filter(|e| self.crown.endings.contains_key(&e.id))
                .map(|e| get(&e.mods, key))
                .sum::<f64>()
    }
    fn area_kills(&self, area: &str, across_lives: bool) -> u64 {
        let map = if across_lives {
            &self.bestiary
        } else {
            &self.kills_by
        };
        DATA.areas.iter().find(|r| r.id == area).map_or(0, |a| {
            a.monsters
                .iter()
                .map(|m| map.get(&m.id).copied().unwrap_or(0))
                .sum()
        })
    }
    fn check_crown(&mut self) {
        self.crown.sockets.resize(DATA.crown.sockets, None);
        for shard in &DATA.crown.shards {
            if self.crown.found.contains_key(&shard.id) {
                continue;
            }
            let kill = |id| self.kills_by.get(id).copied().unwrap_or(0) > 0;
            let earned = match shard.id.as_str() {
                "forge" => self.level("smithing") >= 40,
                "sap" => kill("naga"),
                "sea" => kill("kraken"),
                "winter" => kill("winter_queen"),
                "flame" => kill("bronze_wyrm"),
                "deep" => {
                    kill("ancient_dragon")
                        && self.area_kills("abyss", false) >= DATA.crown.deep_kills
                }
                "heart" => kill("void_emperor"),
                _ => false,
            };
            if earned {
                self.crown.found.insert(shard.id.clone(), self.calendar.at);
                if !shard.heart
                    && let Some(slot) = self.crown.sockets.iter_mut().find(|s| s.is_none())
                {
                    *slot = Some(shard.id.clone());
                }
                self.announce_moment(
                    crate::recap::MomentKind::Rare,
                    &shard.icon,
                    format!("Found {}.", shard.name),
                );
            }
        }
    }
    pub(crate) fn check_story(&mut self) {
        self.check_crown();
        for c in &DATA.story.chapters {
            if self.chapter_unlocked(&c.id) {
                continue;
            }
            let count = |id| self.bestiary.get(id).copied().unwrap_or(0);
            let area = |id| self.area_kills(id, true);
            let unlocked = match c.id.as_str() {
                "awakening" => true,
                "sky_watcher" => !self.omens.seen.is_empty(),
                "crown_tale" => self.quests.values().any(|q| q.done),
                "kings_road" => area("forest") > 0,
                "night_path" => count("warren_chief") > 0,
                "iron_heart" => area("caves") > 0,
                "brins_secret" => self.level("smithing") >= 40,
                "living_mire" => area("swamp") > 0,
                "serpent_priestess" => count("naga") > 0,
                "tolling_bell" => area("ruins") > 0,
                "empty_tomb" => self.dungeons_by.get("crypt").copied().unwrap_or(0) > 0,
                "eternal_servant" => count("necromancer") > 0,
                "queen_of_bones" => count("necromancer") > 0 && area("ruins") >= 150,
                "northern_watch" => area("peaks") > 0,
                "still_village" => area("peaks") >= 100,
                "winter_queen" => count("winter_queen") > 0,
                "cold_iron" => count("winter_queen") > 0 && self.level("smithing") >= 60,
                "dragon_lair" => area("lair") > 0,
                "first_kings_dragon" => count("bronze_wyrm") > 0,
                "ice_and_fire" => {
                    count("winter_queen") > 0 && count("bronze_wyrm") > 0 && area("lair") >= 150
                }
                "uncrowned_king" => self.quest_done("abyss_gates"),
                "into_the_wound" => area("abyss") > 0,
                "the_maze" => count("minotaur") >= 50,
                "what_they_were" => count("demon") > 0,
                "the_ancient" => count("ancient_dragon") > 0,
                "the_bottom" => count("ancient_dragon") > 0 && area("abyss") >= 200,
                "two_crowns" => {
                    count("ancient_dragon") > 0
                        && area("abyss") >= 200
                        && self.quest_done("void_herald")
                }
                "beyond_the_gate" => area("void") > 0,
                "the_warden" => count("rift_warden") > 0,
                "the_emperor" => count("void_emperor") > 0,
                "the_spire" => area("celestial") > 0,
                "the_sovereign" => count("aether_sovereign") > 0,
                "the_crown_whole" => self.crown_whole(),
                x if c.ending => x
                    .strip_prefix("ending_")
                    .is_some_and(|e| self.crown.endings.contains_key(e)),
                // These predicates depend on guilds, omens or festivals, not on opening Journal.
                _ => false,
            };
            if unlocked {
                self.story.chapters.insert(c.id.clone(), self.calendar.at);
                if c.id != "awakening" {
                    self.moment(
                        crate::recap::MomentKind::Rare,
                        &c.icon,
                        format!("Journal chapter: {}.", c.title),
                    );
                }
            }
        }
    }
    pub fn talk_lines<'a>(&'a self, person: &'a Person) -> impl Iterator<Item = &'a Line> {
        person.lines.iter().filter(|line| {
            let has = |id| self.chapter_unlocked(id);
            let race = line.id.strip_prefix("race_");
            self.chapter_unlocked(&person.met)
                && line.text.is_some()
                && if let Some(race) = race {
                    self.profile.race == race
                } else {
                    match (person.id.as_str(), line.id.as_str()) {
                        ("edmund", "tomb") | ("astrologer" | "morwen", "prophecy") => {
                            has("empty_tomb")
                        }
                        ("edmund", "crown")
                        | ("astrologer", "language")
                        | ("morwen" | "wyrm", "seven")
                        | ("firstKing", "curse") => self.crown_whole(),
                        ("king", _) | ("winter", "tall") => has("the_emperor"),
                        ("smith", "shard") => has("brins_secret"),
                        ("smith", "prophecy") => has("brins_secret") && has("empty_tomb"),
                        ("captain", "thaw") => has("winter_queen"),
                        ("captain", "children") | ("selene", "circle") => has("into_the_wound"),
                        ("selene", "children") => has("beyond_the_gate"),
                        ("ancient", "closer") => false,
                        _ => true,
                    }
                }
        })
    }
    pub(crate) fn story_command(
        &mut self,
        cmd: StoryCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match cmd {
            StoryCommand::Read { id } => {
                if !self.chapter_unlocked(&id)
                    && !DATA
                        .story
                        .memories
                        .iter()
                        .any(|m| m.id == id && self.memory_unlocked(m))
                {
                    return Err("That page is still locked.".into());
                }
                self.story.read.insert(id);
            }
            StoryCommand::ReadAll => {
                let memories = DATA
                    .story
                    .memories
                    .iter()
                    .filter(|m| self.memory_unlocked(m))
                    .map(|m| m.id.clone())
                    .collect::<Vec<_>>();
                self.story
                    .read
                    .extend(self.story.chapters.keys().cloned().chain(memories));
            }
            StoryCommand::Talk { person } => {
                let p = DATA
                    .story
                    .people
                    .iter()
                    .find(|p| p.id == person)
                    .ok_or("Unknown person.")?;
                let lines: Vec<_> = self.talk_lines(p).collect();
                let prev = self
                    .story
                    .last_line
                    .as_ref()
                    .filter(|(id, _)| id == &person)
                    .map(|(_, line)| line);
                let choice = if let Some(last) = prev {
                    let other: Vec<_> = lines.iter().filter(|line| &line.id != last).collect();
                    other
                        .get((draw.unit() * other.len() as f64) as usize)
                        .map(|r| &r.id)
                        .unwrap_or(last)
                } else {
                    &lines.last().ok_or("There's nothing more to say.")?.id
                };
                self.story.last_line = Some((person.clone(), choice.clone()));
                self.guild_note_talk(&person);
                *self.story.spoken.entry(person).or_default() += 1;
            }
            StoryCommand::Socket { index, shard } => {
                if index >= DATA.crown.sockets
                    || shard.as_ref().is_some_and(|id| {
                        !self.crown.found.contains_key(id)
                            || DATA.crown.shards.iter().any(|s| &s.id == id && s.heart)
                    })
                {
                    return Err("That shard cannot go in a socket.".into());
                }
                self.crown.sockets.resize(DATA.crown.sockets, None);
                if let Some(id) = &shard
                    && let Some(old) = self
                        .crown
                        .sockets
                        .iter()
                        .position(|s| s.as_ref() == Some(id))
                {
                    self.crown.sockets.swap(old, index);
                } else {
                    self.crown.sockets[index] = shard;
                }
            }
            StoryCommand::UsePower { id } => {
                let power = DATA
                    .crown
                    .shards
                    .iter()
                    .find(|s| s.id == id && self.shard_active(&id) && self.power_wait(&id) == 0)
                    .map(|s| &s.power)
                    .ok_or("That power is not ready.")?;
                self.crown
                    .ready
                    .insert(id.clone(), self.calendar.at + power.cd);
                if let Some(time) = power.time {
                    self.crown.active.insert(id, self.calendar.at + time);
                }
                if power.instant.as_deref() == Some("bloom") {
                    for plot in self.plots.iter_mut().flatten() {
                        plot.remaining = 0.;
                    }
                }
            }
            StoryCommand::Ending { id } => {
                if !self.can_end() || !DATA.crown.endings.iter().any(|e| e.id == id) {
                    return Err("The Crown is not ready for a choice.".into());
                }
                self.crown.chosen = Some(id.clone());
                self.crown.endings.entry(id).or_insert(self.calendar.at);
                self.check_story();
            }
        }
        Ok(())
    }
    pub(crate) fn check_achievements(&mut self) {
        for a in &DATA.achievements {
            if self.story.achievements.contains_key(&a.id) || !self.achieved_now(&a.id) {
                continue;
            }
            self.story
                .achievements
                .insert(a.id.clone(), self.calendar.at);
            self.add_gold(a.gold as f64);
            let text = format!("Achievement: {}.", a.name);
            if self.alerts.recording_moments() {
                self.record_moment(
                    crate::recap::MomentKind::Success,
                    &a.icon,
                    &text,
                    crate::recap::MomentFold::Achievement {
                        name: a.name.clone(),
                        gold: a.gold,
                    },
                );
            }
            self.announce(crate::alerts::AlertKind::Important, &a.icon, text);
        }
    }
    fn achieved_now(&self, id: &str) -> bool {
        let quests = self.quests.values().filter(|q| q.done).count() as u64;
        let armour = |set: &str| {
            DATA.sets
                .iter()
                .any(|s| s.id == set && self.worn_set_pieces(s) == s.pieces.len())
        };
        if let Some(boss) = id.strip_prefix("boss_") {
            return self.kills_by.get(boss).copied().unwrap_or(0) > 0;
        }
        if let Some(act) = id.strip_prefix("story_") {
            return DATA
                .story
                .chapters
                .iter()
                .filter(|c| c.act == act && !c.ending)
                .all(|c| self.chapter_unlocked(&c.id));
        }
        if let Some(end) = id.strip_prefix("ending_") {
            return self.crown.endings.contains_key(end);
        }
        match id {
            "quests_21" => return quests >= DATA.quests.len() as u64,
            "pets_all" => {
                return DATA
                    .pets
                    .species
                    .iter()
                    .filter(|p| p.source.festival.is_none())
                    .all(|p| self.pets.care.contains_key(&p.id));
            }
            "beasts_all" => {
                return self.beasts_seen()
                    == DATA
                        .compendium
                        .groups
                        .iter()
                        .map(|g| g.monsters.len())
                        .sum::<usize>();
            }
            "pet_soulbound" => return self.pets.care.values().any(|p| p.bond >= 100.),
            "full_gear" => {
                return [
                    "head", "cape", "amulet", "weapon", "body", "shield", "legs", "ammo",
                ]
                .iter()
                .all(|id| self.equipment.contains_key(*id));
            }
            "first_death" => return self.stats.deaths > 0,
            "burnt" => return self.stats.burnt > 0,
            "set_full" => {
                return DATA
                    .sets
                    .iter()
                    .any(|s| self.worn_set_pieces(s) == s.pieces.len());
            }
            "graceful_full" => return armour("graceful"),
            "grace_max" => return self.estate.grace >= 7,
            "favour_max" => return self.favour_level() >= 5,
            "deep_catch" => return self.discoveries.contains("raw_anglerfish"),
            "all_endings" => {
                return DATA
                    .crown
                    .endings
                    .iter()
                    .all(|e| self.crown.endings.contains_key(&e.id));
            }
            "weekly_all" => return self.weekly.slain.len() == DATA.weekly.bosses.len(),
            "forge_mythic" => return self.forge.forged_mythic > 0,
            "relic_mythic" => return self.forge.discoveries.contains_key("mythic"),
            "omens_all" => return self.omens.seen.len() == DATA.omens.signs.len(),
            "jailed" => return self.thief.jailed > 0,
            "yard_full" => {
                return DATA
                    .farm
                    .buildings
                    .iter()
                    .all(|b| self.building_level(&b.id) == b.costs.len());
            }
            "myth_first" => return !self.mythics.is_empty(),
            "all_echoes" => return self.echoes.len() >= DATA.echoes.bosses.len(),
            "all_trials" => return self.completed_trials().count() >= 4,
            "affairs_alone" => return self.guilds.affairs_alone >= 5,
            "guild_join" => return self.best_guild_rank().is_some(),
            "guild_rank_3" => return self.best_guild_rank().is_some_and(|r| r >= 3),
            "guild_rank_5" => return self.best_guild_rank().is_some_and(|r| r >= 5),
            "guild_leader" => return !self.guilds.leadership.led.is_empty(),
            "grand_master" => {
                return self.guilds.leadership.seals.len() >= 6
                    && self.my_guild().is_some_and(|g| {
                        self.leads_guild(&g.id)
                            && self
                                .guilds
                                .list
                                .iter()
                                .all(|other| self.guild_renown(g) >= self.guild_renown(other))
                    });
            }
            "fest_champion" => return self.festivals.best_place == Some(1),
            "myth_legendary" => {
                return self
                    .mythics
                    .keys()
                    .any(|id| DATA.items[id].myth.as_deref() == Some("legendary"));
            }
            "myth_mythic" => {
                return self
                    .mythics
                    .keys()
                    .any(|id| DATA.items[id].myth.as_deref() == Some("mythic"));
            }
            "myth_all" => {
                return self.mythics.len()
                    >= DATA.items.values().filter(|it| it.myth.is_some()).count();
            }
            _ => {}
        }
        let Some((group, n)) = id
            .split_once('_')
            .and_then(|(group, n)| n.parse::<u64>().ok().map(|n| (group, n)))
        else {
            return false;
        };
        let value = match group {
            "total" => u64::from(self.total_level()),
            "skill" => u64::from(
                DATA.skills
                    .iter()
                    .filter(|s| s.id != "hitpoints")
                    .map(|s| self.level(&s.id))
                    .max()
                    .unwrap_or(1),
            ),
            "kills" => self.stats.kills,
            "gold" => self.stats.earned,
            "actions" => self.stats.actions,
            "quests" => quests,
            "hero" => u64::from(self.hero_level()),
            "mastery" => u64::from(
                self.mastery
                    .values()
                    .map(|&xp| level_from(xp * 0.5))
                    .max()
                    .unwrap_or(1),
            ),
            "harvest" => self.stats.harvests,
            "hire" => self.tavern.workers.len() as u64,
            "tavern" => self.tavern.level as u64,
            "exp" => self.stats.expeditions,
            "orders" => self.stats.orders,
            "dungeon" => self.stats.dungeons,
            "dice" => self.tavern.dice.played,
            "prestige" => self.estate.prestige.values().map(|&v| u64::from(v)).sum(),
            "house" => self.estate.rooms.values().map(|&v| v as u64).sum(),
            "pets" => self.pets.care.len() as u64,
            "petLevel" => self
                .pets
                .care
                .values()
                .map(|p| p.level as u64)
                .max()
                .unwrap_or(0),
            "beasts" => self.beasts_seen() as u64,
            "hunted" => self.beasts_hunted() as u64,
            "pages" => self.compendium.pages_claimed.len() as u64,
            "masterworks" => self.masterworks() as u64,
            "patrons" => self.stats.patrons,
            "bountiful" => self.stats.bountiful,
            "fish" => self.stats.fish,
            "guest" => self.stats.guests,
            "tower" => self.tower.best,
            "guardians" => self.tower.cleared.len() as u64,
            "slayer" => self.slayer.completed,
            "superiors" => self.stats.superiors,
            "weekly" => self.weekly.slain.len() as u64,
            "reforge" => self.forge.reforged,
            "enchant" => self.forge.enchantments.values().copied().max().unwrap_or(0) as u64,
            "omens" => self.omens.seen.values().sum(),
            "wishes" => self.wishes(),
            "hybrids" => self.farm.hybrids.len() as u64,
            "heists" => self.thief.done.values().sum(),
            "fenced" => self.thief.fenced,
            "ascend" => self.aether.count,
            "trials" => self.completed_trials().count() as u64,
            "blooms" => self.festivals.blooms_total,
            "wraiths" => self.festivals.wraith_total,
            "fairs" => self.festivals.fairs_done,
            "festTrack" => self.festivals.tracks_done,
            "contracts" => self.guilds.contracts_done,
            "affairs" => self.guilds.affairs_done,
            "guildSeals" => self.guilds.leadership.seals.len() as u64,
            _ => return false,
        };
        value >= n
    }
}
