//! Browser-independent rules and durable game state. Callers supply elapsed time and random draws.
pub mod aether;
pub mod alerts;
pub mod appearance;
pub mod calendar;
pub mod catalog;
mod combat;
pub mod combat_prep;
pub mod company;
pub mod compendium;
pub mod echoes;
pub mod enigmas;
pub mod estate;
pub mod farm;
pub mod festivals;
pub mod fishing;
pub mod forge;
pub mod games;
pub mod guild_hall;
pub mod guild_leadership;
pub mod guild_league;
pub mod guild_news;
pub mod guilds;
pub mod hunt_board;
pub mod lodge;
pub mod omens;
pub mod pets;
pub mod realm;
pub mod recap;
pub mod records;
pub mod routines;
mod skills;
pub mod story;
pub mod tasks;
pub mod tavern;
pub mod thief;
pub mod trade;
pub mod weekly;

use calendar::Calendar;
use catalog::{Choice, DATA, Item, Mods, Objective, Quest, Stock};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const SLOT_COUNT: u8 = 4;
pub const FORMAT: u16 = 1;

pub trait Draw {
    fn unit(&mut self) -> f64;

    fn integer(&mut self, [min, max]: [u64; 2]) -> u64 {
        min + (self.unit() * (max - min + 1) as f64).floor() as u64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub role: String,
    pub race: String,
    pub avatar: String,
    pub tint: String,
    pub difficulty: String,
    pub origin: String,
    pub tutorial: bool,
    pub gradual: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            role: "warrior".into(),
            race: "human".into(),
            avatar: "barbarian".into(),
            tint: "#e0554b".into(),
            difficulty: "normal".into(),
            origin: "wanderer".into(),
            tutorial: true,
            gradual: true,
        }
    }
}

impl Profile {
    pub fn validate(mut self) -> Result<Self, String> {
        self.name = self
            .name
            .trim()
            .chars()
            .scan(0, |length, ch| {
                *length += ch.len_utf16();
                (*length <= 20).then_some(ch)
            })
            .collect();
        if self.name.encode_utf16().count() < 2 || self.name.chars().any(char::is_control) {
            return Err("Enter a name of at least two characters.".into());
        }
        for (choices, id) in [
            (&DATA.roles, &self.role),
            (&DATA.races, &self.race),
            (&DATA.difficulties, &self.difficulty),
            (&DATA.origins, &self.origin),
        ] {
            if !choices.iter().any(|choice| &choice.id == id) {
                return Err("Choose a valid character option.".into());
            }
        }
        if !DATA.avatars.contains(&self.avatar)
            || self.tint.len() != 7
            || !self.tint.starts_with('#')
            || !self.tint.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return Err("Choose a valid portrait and colour.".into());
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "op")]
pub enum Command {
    Visit {
        route: String,
    },
    StartSkill {
        skill: String,
        action: String,
    },
    Enqueue {
        skill: String,
        action: String,
        count: u32,
    },
    RemoveQueued {
        index: usize,
    },
    EditQueued {
        index: usize,
        expected: Queued,
        swap_with: Option<(usize, Queued)>,
    },
    ClearQueue,
    ResumeQueue,
    StartCombat {
        kind: FightKind,
        target: String,
    },
    Stop,
    Equip {
        item: String,
    },
    EquipFromBag {
        item: String,
        displaced: Option<String>,
    },
    Unequip {
        slot: String,
        tool: bool,
    },
    UnequipReviewed {
        slot: String,
        tool: bool,
        expected: String,
    },
    Eat {
        item: String,
    },
    SelectFood {
        item: String,
    },
    ToggleLock {
        item: String,
    },
    SetStance {
        id: String,
    },
    SetSpell {
        id: String,
    },
    AcceptQuest {
        id: String,
    },
    CompleteQuest {
        id: String,
    },
    Allocate {
        id: String,
        #[serde(default = "one_point")]
        points: u32,
    },
    RespecHero {
        expected_cost: u64,
    },
    LearnTalent {
        id: String,
    },
    SetAutoChain {
        enabled: bool,
    },
    SetOfflineRecap {
        enabled: bool,
    },
    SetGoalBar {
        enabled: bool,
    },
    SetAlertPolicy {
        policy: alerts::AlertPolicy,
    },
    OpenAllScreens,
    RestartTutorial,
    SkipTutorial,
    Plant {
        plot: usize,
        crop: String,
    },
    Harvest {
        plot: usize,
    },
    SetAutoFarm {
        enabled: bool,
    },
    Tavern {
        order: tavern::TavernCommand,
    },
    Company {
        order: company::CompanyCommand,
    },
    Table {
        order: games::TableCommand,
    },
    Pet {
        order: pets::PetCommand,
    },
    Estate {
        order: estate::EstateCommand,
    },
    Story {
        order: story::StoryCommand,
    },
    Hunt {
        order: hunt_board::HuntCommand,
    },
    Prep {
        order: combat_prep::PrepCommand,
    },
    Compendium {
        order: compendium::CompendiumCommand,
    },
    Forge {
        order: forge::ForgeCommand,
    },
    ClaimWeekly {
        week: i64,
        index: usize,
    },
    Omen {
        order: omens::OmenCommand,
    },
    Farm {
        order: farm::FarmCommand,
    },
    Festival {
        order: festivals::FestivalCommand,
    },
    Appearance {
        kind: appearance::Kind,
        id: Option<String>,
    },
    Routine {
        order: routines::RoutineCommand,
    },
    ClaimTask {
        weekly: bool,
        index: usize,
        key: String,
    },
    SetBait {
        item: Option<String>,
    },
    Thief {
        order: thief::ThiefCommand,
    },
    Aether {
        order: aether::AetherCommand,
    },
    Lodge {
        order: lodge::LodgeCommand,
    },
    Guild {
        order: guilds::GuildCommand,
    },
    Leadership {
        order: guild_leadership::LeadershipCommand,
    },
    Hall {
        order: guild_hall::HallCommand,
    },
    League {
        order: guild_league::LeagueCommand,
    },
    Buy {
        item: String,
        quantity: u64,
    },
    Sell {
        item: String,
        quantity: u64,
    },
    SellMany {
        items: Vec<String>,
    },
    SellQuote {
        lines: Vec<trade::SaleLine>,
        confirmed: bool,
    },
    SellJunk,
    OpenChests {
        item: String,
        quantity: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FightKind {
    Area,
    Boss,
    Dungeon,
    Tower,
    Weekly,
    Omen,
    Festival,
    Bounty,
    Beast,
    GuildDuel,
    GuildRival,
}
impl FightKind {
    fn pre_scaled(self) -> bool {
        matches!(
            self,
            Self::Weekly | Self::Bounty | Self::Beast | Self::GuildDuel | Self::GuildRival
        )
    }
}

fn one_point() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum Activity {
    Skill(SkillActivity),
    Combat(Fight),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillActivity {
    pub skill: String,
    pub action: String,
    pub progress: f64,
    pub done: u32,
    pub limit: Option<u32>,
    pub parent: Option<Box<SkillActivity>>,
    pub no_chain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queued {
    pub skill: String,
    pub action: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fight {
    pub kind: FightKind,
    pub target: String,
    pub room: usize,
    pub monster_hp: f64,
    pub player_timer: f64,
    pub enemy_timer: f64,
    pub respawn: f64,
    pub kills: u64,
    pub elite: Option<String>,
    pub energy: f64,
    pub cooldown: f64,
    pub phase: u8,
    pub player_status: indexmap::IndexMap<String, Status>,
    pub enemy_status: indexmap::IndexMap<String, Status>,
    pub move_timers: BTreeMap<String, f64>,
    pub charge: Option<Charge>,
    pub stolen: u64,
    pub flee: f64,
    pub boons: BTreeMap<String, f64>,
    #[serde(default)]
    pub party: Vec<String>,
    #[serde(default)]
    pub merc_timer: f64,
    #[serde(default)]
    pub cleanse_timer: f64,
    #[serde(default)]
    pub floor: u64,
    #[serde(default)]
    pub cooldowns: Mods,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekly: Option<weekly::Attempt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}
impl Fight {
    pub(crate) fn note(&mut self, text: impl Into<String>) {
        self.notes.insert(0, text.into());
        self.notes.truncate(6);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Status {
    pub left: f64,
    pub elapsed: f64,
    pub power: f64,
    pub stacks: u8,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Charge {
    pub id: String,
    pub left: f64,
    pub damage: f64,
    #[serde(default)]
    pub archer_checked: bool,
    #[serde(default)]
    pub braced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plot {
    pub crop: String,
    pub remaining: f64,
    pub total: f64,
    pub event: Option<String>,
    pub rolled: bool,
    #[serde(default)]
    pub soil: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuestState {
    pub done: bool,
    pub base: BTreeMap<String, u64>,
    #[serde(default)]
    pub slayer_base: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub seconds: f64,
    pub actions: u64,
    pub kills: u64,
    pub earned: u64,
    pub deaths: u64,
    pub burnt: u64,
    pub fish: u64,
    pub harvests: u64,
    pub bountiful: u64,
    pub dungeons: u64,
    #[serde(default)]
    pub wages: f64,
    #[serde(default)]
    pub worker_actions: u64,
    #[serde(default)]
    pub orders: u64,
    #[serde(default)]
    pub patrons: u64,
    #[serde(default)]
    pub expeditions: u64,
    #[serde(default)]
    pub guests: u64,
    #[serde(default)]
    pub superiors: u64,
    #[serde(default)]
    pub elites: u64,
    #[serde(default)]
    pub crafted_quality: [u64; 3],
    #[serde(default)]
    pub eaten: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tutorial {
    pub step: usize,
    pub done: bool,
    pub base: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub format: u16,
    pub profile: Profile,
    pub gold: f64,
    pub skill_xp: Mods,
    pub over_xp: Mods,
    pub hero_xp: f64,
    pub mastery: Mods,
    pub attrs: BTreeMap<String, u32>,
    pub talents: BTreeMap<String, u32>,
    pub inventory: Stock,
    pub equipment: BTreeMap<String, String>,
    pub tools: BTreeMap<String, String>,
    pub locked: BTreeSet<String>,
    pub discoveries: BTreeSet<String>,
    pub mythics: BTreeMap<String, u64>,
    pub mythic_streak: Mods,
    pub food: Option<String>,
    pub hp: f64,
    pub regen: f64,
    pub style: String,
    pub spell: String,
    pub activity: Option<Activity>,
    pub queue: VecDeque<Queued>,
    pub auto_chain: bool,
    pub auto_farm: bool,
    pub tutorial: Tutorial,
    #[serde(default)]
    pub presentation: Presentation,
    pub plots: Vec<Option<Plot>>,
    pub stats: Stats,
    #[serde(default)]
    records: records::WeeklyRecords,
    #[serde(default)]
    history: VecDeque<records::Sample>,
    pub kills_by: BTreeMap<String, u64>,
    pub bestiary: BTreeMap<String, u64>,
    pub hunt_streak: u64,
    #[serde(default)]
    previous_hunt_best: u64,
    pub quests: BTreeMap<String, QuestState>,
    pub dungeons_by: BTreeMap<String, u64>,
    pub roles_seen: BTreeSet<String>,
    #[serde(default)]
    pub screens_open: BTreeSet<String>,
    pub notice: String,
    #[serde(default, skip_serializing_if = "alerts::AlertLog::is_empty")]
    pub alerts: alerts::AlertLog,
    pub last_route: String,
    pub vein: u8,
    pub fell: BTreeMap<String, u8>,
    #[serde(default)]
    pub calendar: Calendar,
    #[serde(default)]
    pub realm: realm::Realm,
    #[serde(default)]
    pub momentum: Option<Momentum>,
    #[serde(default)]
    pub bonfire_until: i64,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub tavern: tavern::Tavern,
    #[serde(default)]
    pub company: company::Company,
    #[serde(default)]
    pub pets: pets::Pets,
    #[serde(default)]
    pub estate: estate::Estate,
    #[serde(default)]
    pub story: story::Story,
    #[serde(default)]
    pub crown: story::Crown,
    #[serde(default)]
    pub slayer: hunt_board::Slayer,
    #[serde(default)]
    pub tower: hunt_board::Tower,
    #[serde(default)]
    pub prep: combat_prep::Prep,
    #[serde(default)]
    pub compendium: compendium::Compendium,
    #[serde(default)]
    pub forge: forge::Forge,
    #[serde(default)]
    pub weekly: weekly::Week,
    #[serde(default)]
    pub omens: omens::Omens,
    #[serde(default)]
    pub farm: farm::Farm,
    #[serde(default)]
    pub festivals: festivals::Festivals,
    #[serde(default)]
    pub appearance: appearance::Appearance,
    #[serde(default)]
    pub routines: routines::Routines,
    #[serde(default)]
    pub tasks: tasks::Tasks,
    #[serde(default)]
    pub fishing: fishing::Fishing,
    #[serde(default)]
    pub thief: thief::Thief,
    #[serde(default)]
    pub aether: aether::Aether,
    #[serde(default)]
    pub lodge: lodge::Lodge,
    #[serde(default)]
    pub echoes: BTreeSet<String>,
    #[serde(default)]
    pub guilds: guilds::Guilds,
    #[serde(skip)]
    combat_update: bool,
    #[serde(default)]
    town_refresh_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Momentum {
    skill: String,
    stacks: u32,
    at: i64,
}

pub use recap::Recap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Presentation {
    pub offline_recap: bool,
    pub goal_bar: bool,
    pub alert_policy: alerts::AlertPolicy,
}

impl Default for Presentation {
    fn default() -> Self {
        Self {
            offline_recap: true,
            goal_bar: true,
            alert_policy: alerts::AlertPolicy::All,
        }
    }
}

impl Player {
    pub const STARTER_TOOLS: [&'static str; 3] = ["bronze_pickaxe", "bronze_axe", "rod"];

    pub fn new(profile: Profile) -> Result<Self, String> {
        let profile = profile.validate()?;
        let role = choice(&DATA.roles, &profile.role);
        let origin = choice(&DATA.origins, &profile.origin);
        let mut skill_xp: Mods = DATA.skills.iter().map(|s| (s.id.clone(), 0.)).collect();
        skill_xp.insert("hitpoints".into(), DATA.xp[10]);
        for (id, level) in &role.skills {
            skill_xp.insert(id.clone(), DATA.xp[*level as usize]);
        }
        for (id, level) in &origin.skills {
            skill_xp
                .entry(id.clone())
                .and_modify(|xp| *xp = xp.max(DATA.xp[*level as usize]));
        }
        let mut p = Self {
            format: FORMAT,
            gold: 50. + role.gold + origin.gold,
            skill_xp,
            over_xp: Mods::new(),
            hero_xp: 0.,
            mastery: Mods::new(),
            attrs: BTreeMap::new(),
            talents: BTreeMap::new(),
            inventory: Stock::new(),
            equipment: BTreeMap::new(),
            tools: BTreeMap::new(),
            locked: BTreeSet::new(),
            discoveries: BTreeSet::new(),
            mythics: BTreeMap::new(),
            mythic_streak: Mods::new(),
            food: None,
            hp: 1.,
            regen: 0.,
            style: role.style.as_deref().unwrap_or("attack").into(),
            spell: "wind_strike".into(),
            activity: None,
            queue: VecDeque::new(),
            auto_chain: true,
            auto_farm: true,
            tutorial: Tutorial {
                step: 0,
                done: !profile.tutorial,
                base: 0,
            },
            presentation: Presentation::default(),
            plots: vec![None; 3],
            stats: Stats::default(),
            records: records::WeeklyRecords::default(),
            history: VecDeque::new(),
            kills_by: BTreeMap::new(),
            bestiary: BTreeMap::new(),
            hunt_streak: 0,
            previous_hunt_best: 0,
            quests: BTreeMap::new(),
            dungeons_by: BTreeMap::new(),
            roles_seen: BTreeSet::new(),
            screens_open: BTreeSet::new(),
            notice: String::new(),
            alerts: Default::default(),
            last_route: "/".into(),
            vein: 0,
            fell: BTreeMap::new(),
            profile,
            calendar: Calendar::default(),
            realm: realm::Realm::default(),
            momentum: None,
            bonfire_until: 0,
            created_at: 0,
            tavern: tavern::Tavern::default(),
            company: company::Company::default(),
            pets: pets::Pets::default(),
            estate: estate::Estate::default(),
            story: story::Story::default(),
            crown: story::Crown::default(),
            slayer: hunt_board::Slayer::default(),
            tower: hunt_board::Tower::default(),
            prep: combat_prep::Prep::default(),
            compendium: compendium::Compendium::default(),
            forge: forge::Forge::default(),
            weekly: weekly::Week::default(),
            omens: omens::Omens::default(),
            farm: farm::Farm::default(),
            festivals: festivals::Festivals::default(),
            appearance: appearance::Appearance::default(),
            routines: routines::Routines::default(),
            tasks: tasks::Tasks::default(),
            fishing: fishing::Fishing::default(),
            thief: thief::Thief::default(),
            aether: aether::Aether::default(),
            lodge: lodge::Lodge::default(),
            echoes: BTreeSet::new(),
            guilds: guilds::Guilds::default(),
            combat_update: false,
            town_refresh_at: 0,
        };
        for (id, n) in role.items.iter().chain(&origin.items) {
            p.add_item(id, *n);
        }
        for id in Self::STARTER_TOOLS {
            p.add_item(id, 1);
            p.equip(id)?;
        }
        for id in &role.equip {
            if !DATA.item(id).is_some_and(|i| i.stack_equip) {
                p.add_item(id, 1);
            }
            p.equip(id)?;
        }
        p.add_item("potato_seed", 6);
        p.food = p.best_food();
        p.hp = p.max_hp();
        Ok(p)
    }

    pub fn qty(&self, id: &str) -> u64 {
        self.inventory.get(id).copied().unwrap_or(0)
    }
    pub fn level(&self, id: &str) -> u32 {
        level_from(self.skill_xp.get(id).copied().unwrap_or(0.))
    }
    pub fn total_level(&self) -> u32 {
        DATA.skills.iter().map(|s| self.level(&s.id)).sum()
    }
    pub fn screen_open(&self, route: &str) -> bool {
        if !self.profile.gradual || self.screens_open.contains(route) {
            return true;
        }
        let tutorial = |step| self.tutorial.done || self.tutorial.step >= step;
        match route {
            "/tavern" => self.total_level() >= 45 || tutorial(11),
            "/guilds" => self.total_level() >= 60 || tutorial(13),
            "/bestiary" => self.stats.kills >= 25 || tutorial(15),
            "/pets" => {
                self.total_level() >= 55 || !self.pets.care.is_empty() || !self.pets.eggs.is_empty()
            }
            "/slayer" => self.combat_level() >= 10,
            "/home" => {
                self.total_level() >= 50 || self.estate.rooms.values().any(|&level| level > 0)
            }
            "/routines" => self.total_level() >= 65,
            "/church" => self.total_level() >= 75 || self.level("prayer") >= 10,
            "/tower" => self.combat_level() >= 20,
            "/omens" => {
                self.total_level() >= 90
                    || !self.omens.seen.is_empty()
                    || self.omens.event.is_some()
            }
            "/forge" => self.combat_level() >= 30 || !self.forge.discoveries.is_empty(),
            "/weekly" => self.weekly_open(),
            "/ascension" => self.total_level() >= 300,
            _ => true,
        }
    }
    fn check_screen_unlocks(&mut self) {
        for route in [
            "/tavern",
            "/guilds",
            "/bestiary",
            "/pets",
            "/slayer",
            "/home",
            "/routines",
            "/church",
            "/tower",
            "/weekly",
            "/omens",
            "/forge",
            "/ascension",
        ] {
            if self.screen_open(route) && !self.screens_open.contains(route) {
                self.screens_open.insert(route.into());
            }
        }
    }
    pub fn hero_level(&self) -> u32 {
        // XP awards consult the hero's level for plot capacity and live
        // notices. Avoid scanning and recomputing the curve on every hit.
        static XP: std::sync::LazyLock<[f64; 100]> = std::sync::LazyLock::new(|| {
            std::array::from_fn(|i| (60. * (i as f64).powf(2.5)).floor())
        });
        XP.partition_point(|threshold| *threshold <= self.hero_xp)
            .max(1) as u32
    }
    pub fn hero_level_progress(&self) -> (f64, Option<f64>) {
        let level = f64::from(self.hero_level());
        if level >= 100. {
            return (1., None);
        }
        let from = (60. * (level - 1.).powf(2.5)).floor();
        let next = (60. * level.powf(2.5)).floor();
        (
            ((self.hero_xp - from) / (next - from)).clamp(0., 1.),
            Some((next - self.hero_xp).max(0.)),
        )
    }
    pub fn max_hp(&self) -> f64 {
        ((f64::from(self.level("hitpoints")) + self.modifier("maxHp").floor())
            * (1. + self.race().hp_pct)
            * if self.trial("frail") {
                DATA.aether.frail_hp
            } else {
                1.
            }
            * if self.boon_flag("halfHp") { 0.5 } else { 1. })
        .round()
        .max(1.)
    }
    pub fn role(&self) -> &'static Choice {
        choice(&DATA.roles, &self.profile.role)
    }
    pub fn race(&self) -> &'static Choice {
        choice(&DATA.races, &self.profile.race)
    }
    pub fn difficulty(&self) -> &'static Choice {
        choice(&DATA.difficulties, &self.profile.difficulty)
    }
    pub fn attribute(&self, id: &str) -> f64 {
        get(&self.role().attrs, id) + f64::from(*self.attrs.get(id).unwrap_or(&0))
    }
    pub fn attribute_points(&self) -> u32 {
        ((self.hero_level() - 1) * 3).saturating_sub(self.attrs.values().sum())
    }
    pub fn talent_points(&self) -> u32 {
        (self.hero_level() / 2
            + if self.race().race_trait.as_deref() == Some("unmarked") {
                2
            } else {
                0
            })
        .saturating_sub(self.talents.values().sum())
    }
    pub fn hero_respec_cost(&self) -> u64 {
        u64::from(self.hero_level()) * 500
    }
    pub fn can_learn_talent(&self, t: &catalog::Talent) -> bool {
        self.talent_points() > 0
            && self.hero_level() >= t.lvl
            && self.talents.get(&t.id).copied().unwrap_or(0) < t.max
            && t.role.as_ref().is_none_or(|r| r == &self.profile.role)
            && t.race.as_ref().is_none_or(|r| r == &self.profile.race)
    }
    pub fn modifier(&self, key: &str) -> f64 {
        get(&self.role().bonus, key)
            + get(&self.race().bonus, key)
            + if key == "xp" { self.race_legacy() } else { 0. }
            + DATA
                .attributes
                .iter()
                .map(|a| self.attribute(&a.id) * get(&a.mods, key))
                .sum::<f64>()
            + DATA
                .talents
                .iter()
                .filter(|t| t.modifier == key)
                .map(|t| t.per * f64::from(*self.talents.get(&t.id).unwrap_or(&0)))
                .sum::<f64>()
            + self
                .equipment
                .values()
                .chain(self.tools.values())
                .filter_map(|id| DATA.item(id))
                .map(|it| get(&it.mods, key))
                .sum::<f64>()
            + self
                .inventory
                .keys()
                .filter_map(|id| DATA.item(id))
                .filter(|it| it.r#type == "charm")
                .map(|it| get(&it.mods, key))
                .sum::<f64>()
            + self.calendar.modifier(key)
            + self.tavern.drink_mod(key)
            + self.company.modifier(key)
            + if !self.trial("lonely") && !self.boon_flag("noPets") {
                self.pets.modifier(key, self.calendar.at)
            } else {
                0.
            }
            + self.estate_modifier(key)
            + self.crown_modifier(key)
            + self.compendium_modifier(key)
            + self.omen_modifier(key)
            + self.aether_modifier(key)
            + self.lodge_modifier(key)
            + self.echo_modifier(key)
            + self.guild_modifier(key)
            + self.festival().map_or(0., |f| get(&f.mods, key))
            + self
                .momentum
                .as_ref()
                .filter(|m| DATA.momentum[&m.skill].modifier.as_deref() == Some(key))
                .map_or(0., |m| self.momentum_bonus(&m.skill))
            + if self.bonfire_until > self.calendar.at {
                get(&DATA.bonfire.mods, key)
            } else {
                0.
            }
    }
    pub fn offline_seconds(&self) -> f64 {
        if self.trial("sleepless") {
            return 0.;
        }
        (8. + 2. * self.room("bedroom") as f64 + self.modifier("offline")).max(0.)
            * self.difficulty().offline.unwrap_or(1.)
            * 3600.
    }
    pub fn mastery_level(&self, skill: &str, action: &str) -> u32 {
        level_from(get(&self.mastery, &format!("{skill}/{action}")) * 0.5)
    }
    pub fn gold_multiplier(&self) -> f64 {
        (1. + self.room("vault") as f64 * 0.06
            + if self.blessed("fortune") { 0.15 } else { 0. }
            + self.modifier("gold"))
            * self.difficulty().gold
    }

    pub fn advance(&mut self, seconds: f64, draw: &mut impl Draw) {
        if !seconds.is_finite() || seconds <= 0. {
            return;
        }
        self.stats.seconds += seconds;
        self.ensure_weekly();
        self.ensure_festivals();
        self.update_estate(seconds);
        self.update_farm(seconds, draw);
        self.update_tavern(seconds, draw);
        self.update_omens(seconds, draw);
        self.tick_prayer(seconds);
        self.pets.advance(seconds, self.calendar.at, draw);
        self.update_home_training(seconds);
        if self.lodge.beast.is_some()
            && self.lodge.beast.as_ref().map(|b| b.week) != Some(self.roam_week())
        {
            self.ensure_beast();
        }
        self.ensure_tasks();
        match self.activity.take() {
            Some(Activity::Skill(activity)) => self.advance_skill(activity, seconds, draw),
            Some(Activity::Combat(fight)) => {
                self.combat_update = true;
                self.auto_drink();
                let mut remaining = seconds;
                let mut combat = Some(fight);
                while remaining > 1e-9 {
                    let Some(fight) = combat.take() else { break };
                    let dt = remaining.min(0.1);
                    self.advance_combat(fight, dt, draw);
                    remaining -= dt;
                    if let Some(Activity::Combat(f)) = self.activity.take() {
                        combat = Some(f);
                    }
                }
                self.activity = combat.map(Activity::Combat);
                self.combat_update = false;
            }
            None => {}
        }
        if self.hp > 0. && self.hp < self.max_hp() {
            let interval = if matches!(self.activity, Some(Activity::Combat(_))) {
                6.
            } else if self.race().race_trait.as_deref() == Some("sap") {
                1.5
            } else {
                3.
            };
            self.regen += seconds;
            let recovered = (self.regen / interval).floor().min(self.max_hp() - self.hp);
            self.regen -= recovered * interval;
            self.hp += recovered;
        } else {
            self.regen = 0.;
        }
        self.hp = self.hp.min(self.max_hp());
        self.check_tutorial();
    }

    pub fn catch_up(&mut self, away: f64, draw: &mut impl Draw) -> Recap {
        let cap = self.offline_seconds();
        let credited = away.min(cap).max(0.);
        let before = recap::BeforeAway::new(self, away, cap);
        self.simulate_away(credited, draw);
        before.finish(self, credited)
    }

    fn simulate_away(&mut self, credited: f64, draw: &mut impl Draw) {
        let was_quiet = self.alerts.set_quiet(true);
        let mut remaining = credited;
        while remaining > 0. {
            let step = remaining.min(0.5);
            self.advance(step, draw);
            remaining -= step;
            if self.activity.is_none()
                && self.hp >= self.max_hp()
                && !self.plots.iter().flatten().any(|p| p.remaining > 0.)
                && !self.tavern.workers_busy()
                && self.tavern.drink.is_none()
                && self.estate.potion.is_none()
                && self.estate.elixir <= 0.
                && self.active_blessings() == 0
                && self.omens.event.is_none()
            {
                break;
            }
        }
        self.alerts.set_quiet(was_quiet);
    }

    /// Uses the same wall-clock rules for opening a save and resuming a sleeping client.
    /// A recap describes already-applied gains; it is not a reward claim.
    pub fn progress(
        &mut self,
        elapsed: f64,
        reopening: bool,
        draw: &mut impl Draw,
    ) -> Option<Recap> {
        // Reopening or catching up uses the recap, not a burst of live pop-ups.
        let was_quiet = self.alerts.set_quiet(reopening || elapsed > 5.);
        if reopening {
            // Loading normalizes an expired weekly fight before catch-up, as in the browser.
            self.ensure_weekly();
        }
        let away = (elapsed > 5.).then(|| {
            let cap = self.offline_seconds();
            let had_work = self.activity.is_some()
                || self.plots.iter().flatten().any(|p| p.remaining > 0.)
                || self.tavern.workers_busy();
            // For a sleeping live window, the weekly reset happens during settlement.
            let before = (had_work && elapsed >= 60. && self.presentation.offline_recap)
                .then(|| recap::BeforeAway::new(self, elapsed, cap));
            (elapsed.min(cap), before)
        });
        if !reopening {
            self.ensure_weekly();
        }
        if reopening {
            self.ensure_guilds();
            self.ensure_festivals();
            self.ensure_tasks();
            self.omens.next_live_roll = Some(self.calendar.at.saturating_add(60_000));
        }
        if let Some((credited, _)) = &away {
            self.simulate_away(*credited, draw);
            self.check_achievements();
            self.check_story();
            self.tick_realm();
            self.check_screen_unlocks();
        } else if !reopening {
            self.advance(elapsed, draw);
            self.tick_open_tables(elapsed, draw);
            self.roll_live_omen(draw);
            if self.calendar.at >= self.town_refresh_at && self.calendar.at != 0 {
                self.town_refresh_at = self.calendar.at.saturating_add(2000);
                self.refresh_orders();
                self.refresh_patrons(draw);
                self.check_achievements();
                self.check_story();
                self.ensure_contracts();
                self.tick_guild_forge(draw);
                self.ensure_league();
                self.tick_league_news();
                self.tick_guild_rival();
                self.tick_fallen_rumour();
                self.track_shard_peak();
                self.ensure_posters(draw);
                self.ensure_beast();
                self.tick_craft_task();
                self.tick_realm();
                self.run_routines(draw);
                self.check_screen_unlocks();
                if self.last_route == "/tavern" {
                    self.enter_tavern(draw);
                }
                if self.last_route == "/church" {
                    self.refresh_church();
                }
                if self.last_route == "/slayer" {
                    self.ensure_slayer_offers(draw);
                    self.ensure_craft_offers(draw);
                }
                if self.last_route == "/festival" {
                    self.ensure_stand();
                    self.record_festival_place();
                }
            }
        }
        self.tick_records();
        self.sample_statistics(reopening);
        let recap =
            away.and_then(|(credited, before)| before.map(|before| before.finish(self, credited)));
        self.alerts.set_quiet(was_quiet);
        recap
    }

    pub fn apply(&mut self, command: Command, draw: &mut impl Draw) -> Result<(), String> {
        match command {
            Command::Visit { route } => {
                if route.len() > 100
                    || !route.starts_with('/')
                    || route.chars().any(char::is_control)
                {
                    return Err("Invalid screen.".into());
                }
                if self.last_route == "/tavern" && route != self.last_route {
                    self.leave_tables(draw);
                }
                self.last_route = route;
                if self.last_route == "/festival" {
                    self.ensure_guilds();
                    self.ensure_festivals();
                    self.ensure_stand();
                    self.record_festival_place();
                }
                if self.last_route == "/quests" {
                    self.ensure_tasks();
                }
                if self.last_route == "/guilds" {
                    self.ensure_guilds();
                    self.ensure_contracts();
                    self.ensure_league();
                }
                if self.last_route == "/tower" {
                    self.ensure_guilds();
                }
                if self.last_route == "/tavern" {
                    self.enter_tavern(draw);
                }
                if self.last_route == "/church" {
                    self.refresh_church();
                }
                if self.last_route == "/slayer" {
                    self.ensure_slayer_offers(draw);
                    self.ensure_posters(draw);
                    self.ensure_beast();
                    self.ensure_craft_offers(draw);
                }
                if matches!(self.last_route.as_str(), "/journal" | "/crown") {
                    self.check_story();
                }
                self.check_tutorial();
            }
            Command::StartSkill { skill, action } => self.start_skill(skill, action)?,
            Command::Enqueue {
                skill,
                action,
                count,
            } => {
                if self.queue.len() >= 20 || count == 0 || DATA.action(&skill, &action).is_none() {
                    return Err("Cannot add this action to the queue.".into());
                }
                self.queue.push_back(Queued {
                    skill,
                    action,
                    count,
                });
                if self.activity.is_none() {
                    self.next_queued();
                }
            }
            Command::RemoveQueued { index } => {
                self.queue.remove(index);
            }
            Command::EditQueued {
                index,
                expected,
                swap_with,
            } => {
                // The scheduler may have promoted a batch since the client
                // rendered the list. Never edit the batch that slid into its place.
                if self.queue.get(index) != Some(&expected) {
                    return Err("The activity queue changed. Try again.".into());
                }
                if let Some((other, next)) = swap_with {
                    if index.abs_diff(other) != 1 || self.queue.get(other) != Some(&next) {
                        return Err("The activity queue changed. Try again.".into());
                    }
                    self.queue.swap(index, other);
                } else {
                    self.queue.remove(index);
                }
            }
            Command::ClearQueue => self.queue.clear(),
            Command::ResumeQueue => {
                if self.activity.is_some() {
                    return Err("Stop your current activity before resuming the queue.".into());
                }
                self.next_queued();
            }
            Command::StartCombat { kind, target } => self.start_combat(kind, target, draw)?,
            Command::Stop => self.activity = None,
            Command::Equip { item } => self.equip(&item)?,
            Command::EquipFromBag { item, displaced } => {
                if self.gear_conflict(&item) != displaced.as_deref() {
                    return Err("Your equipment changed. Review the swap again.".into());
                }
                self.equip(&item)?;
                self.announce(
                    alerts::AlertKind::Important,
                    "broadsword",
                    format!("Equipped {}.", DATA.label(&item)),
                );
            }
            Command::Unequip { slot, tool } => self.unequip(&slot, tool),
            Command::UnequipReviewed {
                slot,
                tool,
                expected,
            } => {
                let worn = if tool { &self.tools } else { &self.equipment };
                if worn.get(&slot) != Some(&expected) {
                    return Err(
                        "That slot changed. Review it again before removing its item.".into(),
                    );
                }
                self.unequip(&slot, tool);
            }
            Command::Eat { item } => {
                if !self.eat(&item) {
                    return Err("Cannot eat that now.".into());
                }
            }
            Command::SelectFood { item } => {
                if self.qty(&item) == 0 || !DATA.item(&item).is_some_and(|i| i.heal > 0) {
                    return Err("That food is unavailable.".into());
                }
                self.food = (self.food.as_deref() != Some(&item)).then_some(item);
            }
            Command::ToggleLock { item } => {
                if DATA.item(&item).is_none() {
                    return Err("Unknown item.".into());
                }
                if !self.locked.remove(&item) {
                    self.locked.insert(item);
                }
            }
            Command::SetStance { id } => {
                if !DATA.styles.iter().any(|s| s.id == id) {
                    return Err("Unknown stance.".into());
                }
                self.style = id;
            }
            Command::SetSpell { id } => {
                if DATA
                    .spells
                    .iter()
                    .find(|s| s.id == id)
                    .is_none_or(|s| self.level("magic") < s.lvl)
                {
                    return Err("That spell isn't unlocked.".into());
                }
                self.spell = id;
            }
            Command::AcceptQuest { id } => self.accept_quest(&id)?,
            Command::CompleteQuest { id } => self.complete_quest(&id)?,
            Command::Allocate { id, points } => {
                if points == 0
                    || self.attribute_points() < points
                    || !DATA.attributes.iter().any(|a| a.id == id)
                {
                    return Err("No attribute points available.".into());
                }
                *self.attrs.entry(id).or_default() += points;
            }
            Command::RespecHero { expected_cost } => {
                let cost = self.hero_respec_cost();
                if cost != expected_cost {
                    return Err("The reset price changed. Review the new price first.".into());
                }
                if self.gold < cost as f64 {
                    return Err("Not enough gold to reset your points.".into());
                }
                self.gold -= cost as f64;
                self.attrs.clear();
                self.talents.clear();
                self.hp = self.hp.min(self.max_hp());
                self.announce(
                    alerts::AlertKind::Important,
                    "brain",
                    "Attribute and talent points refunded.",
                );
            }
            Command::LearnTalent { id } => {
                let rank = self.talents.get(&id).copied().unwrap_or(0);
                if !DATA
                    .talents
                    .iter()
                    .any(|t| t.id == id && self.can_learn_talent(t))
                {
                    return Err("That talent isn't available.".into());
                }
                self.talents.insert(id, rank + 1);
            }
            Command::SetAutoChain { enabled } => self.auto_chain = enabled,
            Command::SetOfflineRecap { enabled } => self.presentation.offline_recap = enabled,
            Command::SetGoalBar { enabled } => self.presentation.goal_bar = enabled,
            Command::SetAlertPolicy { policy } => self.presentation.alert_policy = policy,
            Command::OpenAllScreens => self.profile.gradual = false,
            Command::RestartTutorial => {
                self.tutorial = Tutorial {
                    step: 0,
                    done: false,
                    base: 0,
                }
            }
            Command::SkipTutorial => self.tutorial.done = true,
            Command::Plant { plot, crop } => self.plant(plot, &crop)?,
            Command::Harvest { plot } => self.harvest(plot, draw)?,
            Command::SetAutoFarm { enabled } => self.auto_farm = enabled,
            Command::Tavern { order } => self.command_tavern(order, draw)?,
            Command::Company { order } => self.company_command(order, draw)?,
            Command::Table { order } => self.command_table(order, draw)?,
            Command::Pet { order } => self.pet_command(order)?,
            Command::Estate { order } => self.estate_command(order)?,
            Command::Story { order } => self.story_command(order, draw)?,
            Command::Hunt { order } => self.hunt_command(order, draw)?,
            Command::Prep { order } => self.prep_command(order)?,
            Command::Compendium { order } => self.compendium_command(order)?,
            Command::Forge { order } => self.forge_command(order, draw)?,
            Command::ClaimWeekly { week, index } => self.claim_weekly(week, index, draw)?,
            Command::Omen { order } => self.omen_command(order, draw)?,
            Command::Farm { order } => self.farm_command(order, draw)?,
            Command::Festival { order } => self.festival_command(order)?,
            Command::Appearance { kind, id } => self.equip_cosmetic(kind, id)?,
            Command::Routine { order } => self.routine_command(order)?,
            Command::ClaimTask { weekly, index, key } => self.claim_task(weekly, index, &key)?,
            Command::SetBait { item } => self.set_bait(item)?,
            Command::Thief { order } => self.thief_command(order, draw)?,
            Command::Aether { order } => self.aether_command(order, draw)?,
            Command::Lodge { order } => self.lodge_command(order, draw)?,
            Command::Guild { order } => self.guild_command(order, draw)?,
            Command::Leadership { order } => self.leadership_command(order, draw)?,
            Command::Hall { order } => self.hall_command(order, draw)?,
            Command::League { order } => self.league_command(order, draw)?,
            Command::Buy { item, quantity } => self.buy_from_shop(&item, quantity)?,
            Command::Sell { item, quantity } => {
                self.sell_to_shop(&item, quantity)?;
            }
            Command::SellMany { items } => self.sell_many(&items)?,
            Command::SellQuote { lines, confirmed } => self.sell_quote(&lines, confirmed)?,
            Command::SellJunk => {
                let junk: Vec<_> = self
                    .inventory
                    .keys()
                    .filter(|id| DATA.items[*id].r#type == "junk")
                    .cloned()
                    .collect();
                self.sell_many(&junk)?;
            }
            Command::OpenChests { item, quantity } => self.open_chests(&item, quantity, draw)?,
        }
        self.check_tutorial();
        Ok(())
    }

    pub fn tutorial_hint(&self) -> Option<&'static str> {
        if self.tutorial.done {
            return None;
        }
        [
            "Open Mining",
            "Start mining copper or tin",
            "Gather 10 copper or tin ore",
            "Open Smithing",
            "Smelt a bronze bar",
            "Open Inventory",
            "Open the World map",
            "Start a fight",
            "Defeat three enemies",
            "Open Hero",
            "Open Quests",
            "Open the Tavern",
            "Open the Journal",
            "Open Guilds",
            "Open Farming",
            "Open the Compendium",
        ]
        .get(self.tutorial.step)
        .copied()
    }

    fn tutorial_counter(&self, step: usize) -> u64 {
        match step {
            2 => self.qty("copper_ore") + self.qty("tin_ore"),
            4 => self.qty("bronze_bar"),
            8 => self.stats.kills,
            _ => 0,
        }
    }

    pub fn tutorial_progress(&self) -> Option<(u64, u64)> {
        let goal = match self.tutorial.step {
            2 => 10,
            4 => 1,
            8 => 3,
            _ => return None,
        };
        Some((
            self.tutorial_counter(self.tutorial.step)
                .saturating_sub(self.tutorial.base)
                .min(goal),
            goal,
        ))
    }

    fn check_tutorial(&mut self) {
        if self.tutorial.done {
            return;
        }
        let route = match self.tutorial.step {
            0 => "/skill/mining",
            3 => "/skill/smithing",
            5 => "/inventory",
            6 => "/combat",
            9 => "/",
            10 => "/quests",
            11 => "/tavern",
            12 => "/journal",
            13 => "/guilds",
            14 => "/skill/farming",
            15 => "/bestiary",
            _ => "",
        };
        let met = if !route.is_empty() {
            self.last_route == route
        } else if let Some((actual, goal)) = self.tutorial_progress() {
            actual >= goal
        } else {
            match self.tutorial.step {
                1 => {
                    matches!(&self.activity, Some(Activity::Skill(activity)) if activity.skill == "mining")
                }
                7 => matches!(&self.activity, Some(Activity::Combat(_))),
                _ => false,
            }
        };
        if met && self.tutorial.step == 15 {
            self.tutorial.done = true;
            self.add_gold(250.);
            self.announce(
                alerts::AlertKind::Important,
                "open-book",
                "Tutorial complete! +250 gold",
            );
        } else if met {
            self.tutorial.step += 1;
            self.tutorial.base = self.tutorial_counter(self.tutorial.step);
        }
    }

    pub fn quest_done(&self, id: &str) -> bool {
        self.quests.get(id).is_some_and(|q| q.done)
    }
    pub fn quest_available(&self, q: &Quest) -> bool {
        !self.quests.contains_key(&q.id)
            && q.req.quests.iter().all(|id| self.quest_done(id))
            && q.req
                .levels
                .iter()
                .all(|(skill, level)| self.level(skill) >= *level)
    }
    fn stat_value(&self, key: &str) -> u64 {
        match key {
            "fish" => self.stats.fish,
            "patrons" => self.stats.patrons,
            "superiors" => self.stats.superiors,
            "guardians" => self.tower.cleared.len() as u64,
            "hybrids" => self.farm.hybrids.len() as u64,
            "heists" => self.thief.done.values().sum(),
            "contracts" => self.guilds.contracts_done,
            "guildRank" => self.best_guild_rank().map_or(0, |rank| rank as u64 + 1),
            "bountiful" => self.stats.bountiful,
            _ => 0,
        }
    }
    fn accept_quest(&mut self, id: &str) -> Result<(), String> {
        let q = DATA
            .quests
            .iter()
            .find(|q| q.id == id && self.quest_available(q))
            .ok_or("That quest isn't available.")?;
        let mut base = BTreeMap::new();
        for objective in &q.obj {
            match objective {
                Objective::Kill { monster, .. } => {
                    base.insert(monster.clone(), *self.kills_by.get(monster).unwrap_or(&0));
                }
                Objective::Stat { key, .. } => {
                    base.insert(key.clone(), self.stat_value(key));
                }
                _ => {}
            }
        }
        self.quests.insert(
            id.into(),
            QuestState {
                done: false,
                base,
                slayer_base: self.slayer.completed,
            },
        );
        self.announce(
            alerts::AlertKind::Detail,
            "scroll-unfurled",
            format!("Accepted: {}", q.name),
        );
        Ok(())
    }
    pub fn objective(&self, quest: &Quest, objective: &Objective) -> (u64, u64) {
        let base = |id: &str| {
            self.quests
                .get(&quest.id)
                .and_then(|q| q.base.get(id))
                .copied()
                .unwrap_or(0)
        };
        let (current, goal) = match objective {
            Objective::Item { item, qty } => (self.qty(item), *qty),
            Objective::Kill { monster, qty } => (
                self.kills_by
                    .get(monster)
                    .copied()
                    .unwrap_or(0)
                    .saturating_sub(base(monster)),
                *qty,
            ),
            Objective::Level { skill, lvl } => (u64::from(self.level(skill)), u64::from(*lvl)),
            Objective::Stat { key, qty } => (self.stat_value(key).saturating_sub(base(key)), *qty),
            Objective::Reach { key, qty } => (self.stat_value(key), *qty),
            Objective::Tower { floor } => (self.tower.best, *floor),
            Objective::Slayer { tasks } => (
                self.slayer
                    .completed
                    .saturating_sub(self.quests.get(&quest.id).map_or(0, |q| q.slayer_base)),
                *tasks,
            ),
        };
        (current.min(goal), goal)
    }
    pub fn quest_ready(&self, q: &Quest) -> bool {
        self.quests.get(&q.id).is_some_and(|s| !s.done)
            && q.obj.iter().all(|o| {
                let (n, goal) = self.objective(q, o);
                n >= goal
            })
    }
    fn complete_quest(&mut self, id: &str) -> Result<(), String> {
        let q = DATA
            .quests
            .iter()
            .find(|q| q.id == id && self.quest_ready(q))
            .ok_or("That quest isn't ready.")?;
        for objective in &q.obj {
            if let Objective::Item { item, qty } = objective {
                self.remove_item(item, *qty);
            }
        }
        self.add_gold(q.reward.gold as f64);
        self.slayer.points += q.reward.slayer_points;
        for (skill, xp) in &q.reward.xp {
            self.add_xp(skill, *xp, false);
        }
        for (id, n) in &q.reward.items {
            self.add_item(id, *n);
        }
        self.quests.get_mut(id).expect("ready quest is active").done = true;
        self.announce(
            alerts::AlertKind::Important,
            "scroll-unfurled",
            format!("Quest complete: {}", q.name),
        );
        Ok(())
    }

    fn unequip(&mut self, slot: &str, tool: bool) {
        if tool && self.tools.contains_key(slot) && self.action_using_tool(slot).is_some() {
            self.activity = None;
        }
        let id = if tool {
            self.tools.remove(slot)
        } else {
            self.equipment.remove(slot)
        };
        if let Some(id) = id
            && !DATA.item(&id).is_some_and(|i| i.stack_equip)
        {
            self.add_item(&id, 1);
        }
    }

    pub fn action_using_tool(&self, slot: &str) -> Option<&'static catalog::Action> {
        let Some(Activity::Skill(activity)) = &self.activity else {
            return None;
        };
        DATA.action(&activity.skill, &activity.action)
            .filter(|a| a.tool.as_ref().is_some_and(|t| t.r#type == slot))
    }

    pub fn can_equip(&self, id: &str) -> bool {
        DATA.item(id).is_some_and(|it| {
            (it.slot.is_some() || it.tool_type.is_some())
                && self.qty(id) > 0
                && it.req.iter().all(|(s, l)| self.level(s) >= *l)
        })
    }

    fn conflict_slot(&self, item: &Item) -> Option<&'static str> {
        if item.slot.as_deref() == Some("weapon")
            && item.two_handed
            && self.equipment.contains_key("shield")
        {
            Some("shield")
        } else if item.slot.as_deref() == Some("shield")
            && self.worn("weapon").is_some_and(|w| w.two_handed)
        {
            Some("weapon")
        } else {
            None
        }
    }

    /// An extra slot that must be cleared, apart from the item being replaced
    /// in the selected slot itself. Used by both the preview and the equip rule.
    pub fn gear_conflict(&self, id: &str) -> Option<&str> {
        self.conflict_slot(DATA.item(id)?)
            .and_then(|slot| self.equipment.get(slot))
            .map(String::as_str)
    }

    fn equip(&mut self, id: &str) -> Result<(), String> {
        if !self.can_equip(id) {
            return Err("You can't equip that.".into());
        }
        let it = DATA.item(id).expect("validated equipment");
        let conflict = self.conflict_slot(it);
        if !it.stack_equip {
            self.remove_item(id, 1);
        }
        if let Some(t) = &it.tool_type {
            if let Some(previous) = self.tools.insert(t.clone(), id.into()) {
                self.add_item(&previous, 1);
            }
        } else if let Some(slot) = &it.slot {
            if let Some(conflict) = conflict {
                self.unequip(conflict, false);
            }
            if let Some(previous) = self.equipment.insert(slot.clone(), id.into())
                && !it.stack_equip
            {
                self.add_item(&previous, 1);
            }
        }
        Ok(())
    }

    fn worn(&self, slot: &str) -> Option<&'static Item> {
        self.equipment.get(slot).and_then(|id| DATA.item(id))
    }
    fn add_item(&mut self, id: &str, n: u64) {
        if n > 0
            && let Some(it) = DATA.item(id)
        {
            *self.inventory.entry(id.into()).or_default() += n;
            if it.relic.is_none() {
                let base = it.base.as_deref().unwrap_or(id);
                self.discoveries.insert(base.into());
                if it.grade > 0 {
                    let grade = self.compendium.grades.entry(base.into()).or_default();
                    *grade = (*grade).max(it.grade);
                }
            }
        }
    }
    fn remove_item(&mut self, id: &str, n: u64) {
        let left = self.qty(id).saturating_sub(n);
        if left > 0 {
            self.inventory.insert(id.into(), left);
        } else {
            self.inventory.shift_remove(id);
            if self.food.as_deref() == Some(id) {
                self.food = None;
            }
            if self.estate.selected_potion.as_deref() == Some(id) {
                self.estate.selected_potion = None;
            }
            if self.equipment.get("ammo").is_some_and(|ammo| ammo == id) {
                self.equipment.remove("ammo");
            }
        }
    }
    fn best_food(&self) -> Option<String> {
        // First in bag order breaks ties in the original.
        self.inventory
            .keys()
            .filter_map(|id| {
                DATA.item(id)
                    .filter(|item| item.heal > 0)
                    .map(|item| (id, item.heal))
            })
            .rev()
            .max_by_key(|(_, heal)| *heal)
            .map(|(id, _)| id.clone())
    }
    fn eat(&mut self, id: &str) -> bool {
        if self.trial("fasting") {
            return false;
        }
        let Some(it) = DATA.item(id).filter(|it| it.heal > 0 && self.qty(id) > 0) else {
            return false;
        };
        if self.hp >= self.max_hp() {
            return false;
        }
        self.remove_item(id, 1);
        self.stats.eaten += 1;
        self.hp = self.max_hp().min(self.hp + self.food_healing(it));
        true
    }
    pub fn food_healing(&self, item: &Item) -> f64 {
        (item.heal as f64 * (1. + 0.1 * self.room("kitchen") as f64 + self.modifier("heal")))
            .floor()
    }
    fn auto_eat(&mut self) {
        if self.food.is_none() {
            return;
        }
        while self.hp <= self.max_hp() * f64::from(self.prep.eat_at) / 100. {
            let Some(food) = self
                .food
                .clone()
                .filter(|id| self.qty(id) > 0)
                .or_else(|| self.best_food())
            else {
                return;
            };
            self.food = Some(food.clone());
            if !self.eat(&food) {
                break;
            }
        }
    }
    fn add_gold(&mut self, gold: f64) {
        let n = gold.floor().max(0.);
        self.gold += n;
        self.stats.earned += n as u64;
    }
    pub fn xp_multiplier(&self, id: &str) -> f64 {
        let cat = skill_category(id);
        (1. + self.room("library") as f64 * 0.04
            + f64::from(self.prestige_rank(id)) * DATA.prestige.xp_per_level
            + f64::from(self.estate.prestige.values().sum::<u32>()) * DATA.prestige.global_xp
            + f64::from(self.prestige_legacy(id)) * DATA.prestige.legacy_xp
            + if self.blessed("wisdom") { 0.1 } else { 0. }
            + if self.blessed("grace") { 0.2 } else { 0. }
            + if self.estate.elixir > 0. { 0.25 } else { 0. }
            + self.modifier("xp")
            + self.modifier(&format!("xp.{cat}"))
            + self.modifier(&format!("xp.{id}")))
            * self.difficulty().xp.unwrap_or(1.)
    }
    fn add_xp(&mut self, id: &str, base: f64, modified: bool) {
        let gained = base * if modified { self.xp_multiplier(id) } else { 1. };
        let before = self
            .alerts
            .recording()
            .then(|| (self.level(id), self.hero_level()));
        let xp = self.skill_xp.entry(id.into()).or_default();
        if *xp + gained > 200_000_000. {
            *self.over_xp.entry(id.into()).or_default() += *xp + gained - 200_000_000.;
        }
        *xp = (*xp + gained).min(200_000_000.);
        self.hero_xp += gained * 0.25;
        self.pets.hero_xp(gained, self.calendar.at);
        self.ensure_plots();
        if let Some((old_skill, old_hero)) = before {
            let skill = self.level(id);
            let hero = self.hero_level();
            if skill > old_skill
                && let Some(data) = DATA.skill(id)
            {
                self.alert(
                    alerts::AlertKind::Detail,
                    &data.icon,
                    format!("{} reached level {skill}.", data.name),
                );
            }
            if hero > old_hero {
                self.alert(
                    alerts::AlertKind::Important,
                    "laurel-crown",
                    format!("Hero level {hero}. You have points to spend."),
                );
            }
        }
    }
    pub(crate) fn ensure_plots(&mut self) {
        let plots = 3
            + self.room("garden")
            + usize::from(self.hero_level() >= 20)
            + usize::from(self.hero_level() >= 50);
        if plots > self.plots.len() {
            self.plots.resize(plots, None);
        }
    }

    fn roll_mythic(&mut self, on: &str, id: &str, scale: f64, draw: &mut impl Draw) {
        let area = DATA.area_of(id).map(|a| &a.id);
        let boss = DATA.monster(id).is_some_and(|m| m.boss);
        for found in DATA.mythic_drops.iter().filter(|d| d.on == on) {
            if found.skill.as_ref().is_some_and(|sk| sk != id)
                || (found.tower && !id.starts_with("tower_"))
                || (found.boss && !boss)
                || found
                    .areas
                    .as_ref()
                    .is_some_and(|areas| area.is_none_or(|id| !areas.contains(id)))
                || found
                    .monsters
                    .as_ref()
                    .is_some_and(|ids| !ids.iter().any(|m| m == id))
            {
                continue;
            }
            let can_streak = DATA
                .item(&found.item)
                .is_some_and(|i| i.myth.as_deref() != Some("mythic"));
            let streak = if can_streak {
                1. + get(&self.mythic_streak, &found.item).min(2.)
            } else {
                1.
            };
            if draw.unit() < found.chance * scale * (1. + self.modifier("loot") * 0.25) * streak {
                self.add_item(&found.item, 1);
                self.locked.insert(found.item.clone());
                self.mythic_streak.remove(&found.item);
                let count = self.mythics.entry(found.item.clone()).or_default();
                if *count == 0 {
                    self.aether.life_finds.push(found.item.clone());
                }
                *count += 1;
                self.moment(
                    recap::MomentKind::Mythic,
                    "sparkles",
                    format!("Mythic find: {}.", DATA.label(&found.item)),
                );
            } else if can_streak {
                *self.mythic_streak.entry(found.item.clone()).or_default() += found.chance * scale;
            }
        }
    }
}

fn choice(choices: &'static [Choice], id: &str) -> &'static Choice {
    choices.iter().find(|c| c.id == id).unwrap_or(&choices[0])
}
fn get(values: &Mods, key: &str) -> f64 {
    values.get(key).copied().unwrap_or(0.)
}
pub fn level_from(xp: f64) -> u32 {
    (DATA.xp[..100]
        .partition_point(|needed| *needed <= xp)
        .saturating_sub(1))
    .clamp(1, 99) as u32
}
fn skill_category(id: &str) -> &str {
    match id {
        "mining" | "woodcutting" | "fishing" | "farming" | "thieving" => "gathering",
        "smithing" | "cooking" | "firemaking" | "fletching" | "crafting" | "herblore"
        | "runecrafting" | "prayer" => "artisan",
        _ => "other",
    }
}
