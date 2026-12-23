use indexmap::IndexMap;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

pub type Stock = IndexMap<String, u64>;
pub type Mods = BTreeMap<String, f64>;

pub static DATA: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("content.json")).expect("native content matches its schema")
});

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub skills: Vec<Skill>,
    pub xp: Vec<f64>,
    pub actions: Vec<Action>,
    pub items: IndexMap<String, Item>,
    pub areas: Vec<Area>,
    pub bosses: Vec<Monster>,
    pub echoes: crate::echoes::Rules,
    pub dungeons: Vec<Dungeon>,
    pub styles: Vec<Style>,
    pub spells: Vec<Spell>,
    pub fish: BTreeMap<String, Fish>,
    pub crops: BTreeMap<String, Crop>,
    pub roles: Vec<Choice>,
    pub races: Vec<Choice>,
    pub origins: Vec<Choice>,
    pub difficulties: Vec<Choice>,
    pub creator: CreatorContent,
    pub avatars: Vec<String>,
    pub tints: Vec<String>,
    pub appearance: crate::appearance::Rules,
    pub world: WorldMap,
    pub talents: Vec<Talent>,
    pub attributes: Vec<Attribute>,
    pub hero_gear: HeroGear,
    pub quests: Vec<Quest>,
    pub monster_traits: BTreeMap<String, Vec<String>>,
    pub creature_moves: BTreeMap<String, String>,
    pub boss_moves: BTreeMap<String, Vec<String>>,
    pub moves: BTreeMap<String, Move>,
    pub mythic_drops: Vec<MythicDrop>,
    pub weapons: BTreeMap<String, Weapon>,
    pub spell_fx: BTreeMap<String, Option<Effect>>,
    pub statuses: BTreeMap<String, StatusRule>,
    pub traits: BTreeMap<String, TraitRule>,
    pub elites: IndexMap<String, Elite>,
    pub phases: Vec<Phase>,
    pub elite_moves: BTreeMap<String, String>,
    pub charge_rules: ChargeRules,
    pub abilities: BTreeMap<String, Vec<Ability>>,
    pub buffs: BTreeMap<String, Buff>,
    pub weathers: Vec<Weather>,
    pub season_mods: BTreeMap<String, Mods>,
    pub night_mods: Mods,
    pub realm: crate::realm::Rules,
    pub resonance: BTreeMap<String, Resonance>,
    pub momentum: BTreeMap<String, MomentumRule>,
    pub bonfire: BonfireRule,
    pub techniques: TechniqueRules,
    pub tavern: crate::tavern::TavernRules,
    pub company: crate::company::CompanyRules,
    pub games: crate::games::TableRules,
    pub pets: crate::pets::PetRules,
    pub item_categories: BTreeMap<String, String>,
    pub bag_groups: Vec<BagGroup>,
    pub item_sources: BTreeMap<String, Vec<ItemSource>>,
    pub home: crate::estate::HomeRules,
    pub church: crate::estate::ChurchRules,
    pub prestige: crate::estate::PrestigeRules,
    pub sets: Vec<crate::estate::EquipmentSet>,
    pub buffs_timing: crate::estate::BuffTiming,
    pub story: crate::story::StoryRules,
    pub crown: crate::story::CrownRules,
    pub achievements: Vec<crate::story::Achievement>,
    pub compendium: crate::compendium::Rules,
    pub slayer: crate::hunt_board::SlayerRules,
    pub tower: crate::hunt_board::TowerRules,
    pub weekly: crate::weekly::WeeklyRules,
    pub forge: crate::forge::ForgeRules,
    pub omens: crate::omens::OmenRules,
    pub farm: crate::farm::FarmRules,
    pub festivals: crate::festivals::FestivalRules,
    pub routines: crate::routines::Limits,
    pub fishing: crate::fishing::Rules,
    pub thief: crate::thief::Rules,
    pub aether: crate::aether::Rules,
    pub lodge: crate::lodge::Rules,
    pub guilds: crate::guilds::Rules,
    pub guild_leadership: crate::guild_leadership::Rules,
    pub hall: crate::guild_hall::Rules,
    pub league: crate::guild_league::Rules,
    pub shop: Vec<ShopCategory>,
    pub gem_ids: Vec<String>,
    pub crops_in_order: Vec<String>,
    pub name_syllables: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
pub struct ShopCategory {
    pub cat: String,
    pub name: String,
    pub items: Vec<(String, u64)>,
}

impl Catalog {
    pub fn action(&self, skill: &str, id: &str) -> Option<&Action> {
        self.actions.iter().find(|a| a.skill == skill && a.id == id)
    }
    pub fn skill(&self, id: &str) -> Option<&Skill> {
        self.skills.iter().find(|s| s.id == id)
    }
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.get(id)
    }
    pub fn label(&self, id: &str) -> &str {
        self.item(id).map_or("", |i| &i.name)
    }
    pub fn monster(&self, id: &str) -> Option<&Monster> {
        self.areas
            .iter()
            .flat_map(|a| &a.monsters)
            .chain(&self.bosses)
            .chain(self.dungeons.iter().map(|d| &d.boss))
            .chain(self.echoes.bosses.iter().map(|e| &e.monster))
            .find(|m| m.id == id)
    }
    pub fn area_of(&self, id: &str) -> Option<&Area> {
        self.areas.iter().find(|area| {
            area.monsters.iter().any(|m| m.id == id)
                || area.bosses.iter().any(|b| b == id)
                || area.dungeon.as_deref() == Some(id)
        })
    }
}

#[derive(Deserialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub cat: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub id: String,
    pub skill: String,
    pub name: String,
    pub icon: String,
    pub tint: String,
    pub lvl: u32,
    pub xp: f64,
    pub time: f64,
    #[serde(rename = "in")]
    pub input: Stock,
    pub out: Stock,
    pub tool: Option<ToolReq>,
    #[serde(default)]
    pub extra: Vec<Drop>,
    pub gold: Option<[u64; 2]>,
    pub fail: Option<Fail>,
    pub catch: Option<IndexMap<String, f64>>,
    #[serde(default)]
    pub burn: bool,
    #[serde(default)]
    pub quality: bool,
    #[serde(default)]
    pub rune_mult: bool,
    pub festival: Option<String>,
    pub section: String,
    pub material: Option<String>,
}

#[derive(Deserialize)]
pub struct ToolReq {
    pub r#type: String,
    pub tier: u32,
}
#[derive(Deserialize)]
pub struct Fail {
    pub dmg: [u64; 2],
}
#[derive(Clone, Deserialize)]
pub struct Drop {
    pub item: String,
    pub chance: f64,
    pub qty: [u64; 2],
}
#[derive(Deserialize)]
pub struct Fish {
    pub lvl: u32,
    pub xp: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Crop {
    pub lvl: u32,
    pub grow: f64,
    pub harvest_xp: f64,
    pub r#yield: [u64; 2],
    #[serde(default)]
    pub hybrid: bool,
    #[serde(default)]
    pub festival: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    pub icon: String,
    pub tint: Option<String>,
    pub r#type: String,
    pub desc: Option<String>,
    #[serde(default)]
    pub rare: bool,
    pub value: u64,
    pub slot: Option<String>,
    pub tool_type: Option<String>,
    #[serde(default)]
    pub tier: u32,
    #[serde(default)]
    pub req: BTreeMap<String, u32>,
    #[serde(default)]
    pub stats: Mods,
    #[serde(default)]
    pub mods: Mods,
    pub style: Option<String>,
    #[serde(default)]
    pub stack_equip: bool,
    #[serde(default)]
    pub two_handed: bool,
    #[serde(default)]
    pub heal: u64,
    pub base: Option<String>,
    pub myth: Option<String>,
    #[serde(default)]
    pub grade: u8,
    pub relic: Option<String>,
    pub quality: Option<String>,
    #[serde(default)]
    pub festival: bool,
    #[serde(default)]
    pub buff: BTreeMap<String, [f64; 2]>,
    #[serde(default)]
    pub elixir: bool,
}

#[derive(Deserialize)]
pub struct BagGroup {
    pub id: String,
    pub icon: String,
    pub name: String,
    pub categories: Vec<BagCategory>,
}

#[derive(Deserialize)]
pub struct BagCategory {
    pub id: String,
    pub icon: String,
    pub name: String,
}

#[derive(Deserialize)]
pub struct ItemSource {
    pub name: String,
    pub route: Option<String>,
    pub chance: Option<f64>,
    pub price: Option<String>,
    pub skill: Option<SourceLevel>,
    pub action: Option<String>,
    pub crop: Option<String>,
    pub encounter: Option<String>,
    pub item: Option<String>,
}

#[derive(Deserialize)]
pub struct SourceLevel {
    pub id: String,
    pub level: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub color: String,
    #[serde(default)]
    pub bonus: Mods,
    #[serde(default)]
    pub attrs: Mods,
    #[serde(default)]
    pub skills: BTreeMap<String, u32>,
    #[serde(default)]
    pub items: Stock,
    #[serde(default)]
    pub equip: Vec<String>,
    pub style: Option<String>,
    #[serde(default)]
    pub hp_pct: f64,
    #[serde(default)]
    pub gold: f64,
    pub xp: Option<f64>,
    pub monster: Option<f64>,
    pub offline: Option<f64>,
    pub death: Option<f64>,
    #[serde(rename = "trait")]
    pub race_trait: Option<String>,
    pub home: Option<String>,
    pub rival: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatorContent {
    pub starter_role: String,
    pub random_name: String,
    pub talent_tips: BTreeMap<String, String>,
    pub item_tips: BTreeMap<String, ItemTip>,
    pub axes: [String; 4],
    pub reward_order: BTreeMap<String, CreatorRewardOrder>,
    pub roles: BTreeMap<String, CreatorRole>,
    pub races: BTreeMap<String, CreatorRace>,
    pub difficulties: BTreeMap<String, CreatorDifficulty>,
    pub memories: BTreeMap<String, String>,
}

#[derive(Deserialize)]
pub struct CreatorRewardOrder {
    pub skills: Vec<String>,
    pub items: Vec<String>,
}

#[derive(Deserialize)]
pub struct ItemTip {
    pub title: String,
    pub body: String,
    pub sub: ItemTipSubtitle,
    pub lines: Vec<ItemTipLine>,
}

#[derive(Deserialize)]
pub struct ItemTipSubtitle {
    pub text: String,
    pub color: Option<String>,
}

#[derive(Deserialize)]
pub struct ItemTipLine {
    pub text: String,
    pub kind: TipTone,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipTone {
    Ok,
    Bad,
    Gold,
    Muted,
}

#[derive(Deserialize)]
pub struct CreatorRole {
    pub style: String,
    pub ratings: [u8; 4],
    pub perks: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatorRace {
    pub benefits: Vec<String>,
    pub tradeoffs: Vec<String>,
    pub trait_name: String,
    pub trait_text: String,
}

#[derive(Deserialize)]
pub struct CreatorDifficulty {
    pub desc: String,
    pub facts: Vec<String>,
}

#[derive(Deserialize)]
pub struct Attribute {
    pub id: String,
    pub color: String,
    pub name: String,
    pub desc: String,
    pub short: String,
    pub icon: String,
    pub mods: Mods,
}
#[derive(Deserialize)]
pub struct Talent {
    pub id: String,
    pub desc: String,
    #[serde(rename = "rankDescriptions")]
    pub rank_descriptions: Vec<String>,
    pub name: String,
    pub icon: String,
    #[serde(rename = "mod")]
    pub modifier: String,
    pub per: f64,
    pub max: u32,
    pub lvl: u32,
    pub role: Option<String>,
    pub race: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroGear {
    pub equipment: Vec<GearSlot>,
    pub tools: Vec<GearSlot>,
    pub stat_labels: IndexMap<String, String>,
}

#[derive(Deserialize)]
pub struct GearSlot {
    pub id: String,
    pub name: String,
    pub icon: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Area {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub desc: String,
    pub req_quest: Option<String>,
    pub rec_lvl: u32,
    pub monsters: Vec<Monster>,
    pub dungeon: Option<String>,
    pub bosses: Vec<String>,
    pub x: f32,
    pub y: f32,
}
#[derive(Deserialize)]
pub struct WorldMap {
    pub width: f32,
    pub height: f32,
    pub land: Vec<String>,
    pub roads: Vec<String>,
    pub landmarks: Vec<Landmark>,
}
#[derive(Deserialize)]
pub struct Landmark {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub x: f32,
    pub y: f32,
    pub to: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Monster {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub hp: f64,
    pub att: f64,
    pub def: f64,
    pub max_hit: f64,
    pub speed: f64,
    pub gold: [u64; 2],
    pub drops: Vec<Drop>,
    pub weak: Option<String>,
    pub respawn: Option<f64>,
    pub req_quest: Option<String>,
    pub slayer: Option<u32>,
    #[serde(default)]
    pub boss: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dungeon {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub req_quest: Option<String>,
    pub rooms: Vec<String>,
    pub boss: Monster,
    pub chest: Vec<Drop>,
}
#[derive(Deserialize)]
pub struct Style {
    pub id: String,
    pub name: String,
    pub r#type: String,
    pub acc: f64,
    pub str: f64,
    pub def: f64,
    pub dmg: f64,
    pub guard: f64,
    pub speed: f64,
    pub crit: f64,
    pub xp: Mods,
}
#[derive(Deserialize)]
pub struct Spell {
    pub id: String,
    pub name: String,
    pub lvl: u32,
    pub max: f64,
    pub xp: f64,
    pub runes: Stock,
    pub el: String,
}
#[derive(Deserialize)]
pub struct Quest {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub giver: String,
    pub req: Requirements,
    pub obj: Vec<Objective>,
    pub reward: Reward,
}
#[derive(Deserialize, Default)]
pub struct Requirements {
    #[serde(default)]
    pub quests: Vec<String>,
    #[serde(default)]
    pub levels: BTreeMap<String, u32>,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Objective {
    Item { item: String, qty: u64 },
    Kill { monster: String, qty: u64 },
    Level { skill: String, lvl: u32 },
    Tower { floor: u64 },
    Slayer { tasks: u64 },
    Stat { key: String, qty: u64 },
    Reach { key: String, qty: u64 },
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Reward {
    pub gold: u64,
    pub xp: Mods,
    pub items: Stock,
    pub qp: u64,
    pub slayer_points: u64,
}

#[derive(Deserialize)]
pub struct Move {
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub color: String,
    pub every: f64,
    pub charge: f64,
    pub hit: Option<f64>,
    pub heal: Option<f64>,
    pub status: Option<String>,
    pub steal: Option<u64>,
    pub drain: Option<f64>,
    pub buff: Option<String>,
    #[serde(default)]
    pub roll: bool,
    #[serde(default)]
    pub cut: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChargeRules {
    pub guard_stance: BTreeMap<String, String>,
    pub guard_taken: f64,
    pub break_share: f64,
    pub flee_time: f64,
    pub creature_buffs: BTreeMap<String, CreatureBuff>,
}
#[derive(Deserialize)]
pub struct CreatureBuff {
    pub time: f64,
    pub speed: Option<f64>,
    pub armour: Option<f64>,
    pub fade: Option<f64>,
}
#[derive(Deserialize)]
pub struct MythicDrop {
    pub item: String,
    pub on: String,
    pub skill: Option<String>,
    pub chance: f64,
    pub areas: Option<Vec<String>>,
    pub monsters: Option<Vec<String>>,
    #[serde(default)]
    pub boss: bool,
    #[serde(default)]
    pub tower: bool,
}
#[derive(Deserialize)]
pub struct Effect {
    pub id: String,
    pub chance: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Weapon {
    pub speed: f64,
    pub dmg: f64,
    pub crit: f64,
    pub crit_dmg: f64,
    pub fx: Option<Effect>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StatusRule {
    pub name: String,
    pub icon: String,
    pub color: String,
    pub time: f64,
    pub dot: f64,
    pub stacks: u8,
    pub slow: f64,
    pub weaken: f64,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct TraitRule {
    pub on: Option<Effect>,
    pub armour: f64,
    pub regen: f64,
    pub drain: f64,
    pub enrage: f64,
    pub evade: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Elite {
    pub hp: f64,
    pub att: f64,
    pub def: f64,
    pub max_hit: f64,
    pub speed: f64,
    pub r#trait: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Phase {
    pub name: String,
    pub at: f64,
    pub speed: f64,
    pub max_hit: f64,
    pub armour: f64,
    pub weaken: bool,
}
#[derive(Deserialize)]
pub struct Ability {
    pub id: String,
    pub icon: String,
    pub name: String,
    pub lvl: u32,
    pub cost: f64,
    pub cd: f64,
    pub mult: f64,
    pub hits: u32,
    pub acc: f64,
    pub crit: f64,
    pub fx: Vec<String>,
    pub heal: f64,
    pub buff: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Buff {
    pub time: f64,
    pub dmg: f64,
    pub crit: f64,
    pub dodge: f64,
    pub ward: f64,
}
#[derive(Deserialize)]
pub struct Weather {
    pub id: String,
    pub name: String,
    pub weights: Mods,
    pub mods: Mods,
    pub monster: f64,
}
#[derive(Deserialize)]
pub struct Resonance {
    #[serde(default)]
    pub weather: Vec<String>,
    #[serde(default)]
    pub night: bool,
}
#[derive(Deserialize)]
pub struct MomentumRule {
    pub per: f64,
    pub max: u32,
    #[serde(rename = "mod")]
    pub modifier: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BonfireRule {
    pub per_log: i64,
    pub cap: i64,
    pub mods: Mods,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechniqueRules {
    pub vein: VeinRule,
    pub fell: FellingRule,
    pub resonance_bonus: f64,
    pub momentum_cool: i64,
    pub skills: BTreeMap<String, TechniqueText>,
}

#[derive(Deserialize)]
pub struct VeinRule {
    pub chance: f64,
    pub swings: u8,
    pub extra: u64,
}

#[derive(Deserialize)]
pub struct FellingRule {
    pub cuts: u8,
    pub logs: u64,
    pub xp: f64,
}

#[derive(Deserialize)]
pub struct TechniqueText {
    pub name: String,
    pub desc: String,
}
