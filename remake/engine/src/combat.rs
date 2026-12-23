use crate::{
    Activity, Charge, Draw, Fight, FightKind, Player, Status,
    alerts::AlertKind,
    catalog::{Ability, DATA, Effect, Elite, Monster, Spell, Stock, Style, TraitRule, Weapon},
    get,
};
use indexmap::IndexMap;
use std::{borrow::Cow, collections::BTreeMap};

pub struct CombatEstimate {
    pub power: f64,
    pub dps: f64,
    pub max_hit: f64,
    pub avg_hit: f64,
    pub speed: f64,
    pub accuracy: f64,
    pub accuracy_roll: f64,
    pub defense_roll: f64,
    pub crit: f64,
    pub crit_mult: f64,
    pub dodge: f64,
    pub block: f64,
    pub hit_taken: f64,
    pub reduction: f64,
    pub taken_per_sec: f64,
    pub max_hp: f64,
}

impl Player {
    fn stance(&self) -> &'static Style {
        DATA.styles
            .iter()
            .find(|s| s.id == self.style)
            .unwrap_or(&DATA.styles[0])
    }
    pub fn encounter_stance(&self, f: &Fight) -> &'static Style {
        let chosen = self.stance();
        if f.charge.as_ref().is_some_and(|c| c.braced) {
            let id = &DATA.charge_rules.guard_stance[&chosen.r#type];
            DATA.styles.iter().find(|s| &s.id == id).unwrap_or(chosen)
        } else {
            chosen
        }
    }
    pub fn guarded(&self, f: &Fight) -> bool {
        self.encounter_stance(f).def > 0. || self.hero_boon(f, |b| b.ward + b.dodge) > 0.
    }
    fn spell(&self) -> &'static Spell {
        DATA.spells
            .iter()
            .find(|s| s.id == self.spell)
            .unwrap_or(&DATA.spells[0])
    }
    fn weapon(&self) -> &'static Weapon {
        self.equipment
            .get("weapon")
            .and_then(|id| {
                DATA.weapons
                    .get(DATA.item(id).and_then(|it| it.base.as_ref()).unwrap_or(id))
            })
            .unwrap_or(&DATA.weapons["unarmed"])
    }
    fn spell_materials(&self) -> Stock {
        let mut runes = self.spell().runes.clone();
        if self
            .worn("weapon")
            .is_some_and(|w| w.style.as_deref() == Some("magic"))
        {
            runes.shift_remove("air_rune");
        }
        runes
    }
    pub(crate) fn attack_block(&self) -> Option<&'static str> {
        let style = self.stance().r#type.as_str();
        if self.trial("pacifist") {
            return Some("A pacifist life does not fight.");
        }
        if self.trial("arcane") && style != "magic" {
            return Some("A life of magic only fights with spells.");
        }
        if self.trial("steel") && style != "melee" {
            return Some("A life of steel only fights in melee.");
        }
        if self.trial("hunter") && style != "ranged" {
            return Some("A hunter's life only fights with a bow.");
        }
        match self.stance().r#type.as_str() {
            "ranged"
                if self
                    .worn("weapon")
                    .is_none_or(|w| w.style.as_deref() != Some("ranged")) =>
            {
                Some("Equip a bow.")
            }
            "ranged" if self.equipment.get("ammo").is_none_or(|a| self.qty(a) == 0) => {
                Some("You are out of arrows.")
            }
            "magic"
                if self
                    .spell_materials()
                    .iter()
                    .any(|(id, n)| self.qty(id) < *n) =>
            {
                Some("You are out of runes.")
            }
            _ => None,
        }
    }
    pub fn gear(&self, key: &str) -> f64 {
        self.equipment
            .iter()
            .filter_map(|(slot, id)| Some((slot, DATA.item(id)?)))
            .map(|(slot, i)| {
                let value = get(&i.stats, key) * self.enchant_multiplier(slot);
                if key == "mDmg" { value } else { value.round() }
            })
            .sum()
    }
    fn traits(&self, f: &Fight, m: &Monster) -> impl Iterator<Item = &'static TraitRule> {
        DATA.monster_traits
            .get(&m.id)
            .into_iter()
            .flatten()
            .map(String::as_str)
            .chain(self.elite(f).and_then(|e| e.r#trait.as_deref()))
            .chain((f.kind == FightKind::Festival).then_some("chills"))
            .chain(
                (f.kind == FightKind::Tower)
                    .then(|| self.affix(f.floor))
                    .flatten()
                    .and_then(|a| a.r#trait.as_deref()),
            )
            .filter_map(|id| DATA.traits.get(id))
    }
    pub fn fight_monster(&self, f: &Fight) -> Option<Cow<'static, Monster>> {
        if f.kind == FightKind::GuildRival {
            return self.guild_rival_monster(&f.target).map(Cow::Owned);
        }
        if f.kind == FightKind::GuildDuel {
            return self.guild_duel_monster(&f.target).map(Cow::Owned);
        }
        if f.kind == FightKind::Bounty {
            return self.bounty_monster(&f.target).map(Cow::Owned);
        }
        if f.kind == FightKind::Beast {
            return self.beast_monster(&f.target).map(Cow::Owned);
        }
        if f.kind == FightKind::Festival {
            return Some(Cow::Owned(self.frost_wraith()));
        }
        if f.kind == FightKind::Omen {
            return self.omen_monster(&f.target).map(Cow::Owned);
        }
        if f.kind == FightKind::Weekly {
            return Some(Cow::Owned(self.weekly_monster(f)));
        }
        if f.kind == FightKind::Tower {
            return Some(Cow::Owned(self.tower_floor(f.floor)));
        }
        if f.kind == FightKind::Dungeon {
            let dungeon = DATA.dungeons.iter().find(|d| d.id == f.target)?;
            return if let Some(id) = dungeon.rooms.get(f.room) {
                DATA.monster(id)
            } else {
                Some(&dungeon.boss)
            }
            .map(Cow::Borrowed);
        }
        DATA.monster(&f.target).map(Cow::Borrowed)
    }
    fn elite(&self, f: &Fight) -> Option<&'static Elite> {
        f.elite.as_ref().and_then(|id| DATA.elites.get(id))
    }
    pub fn monster_max_hp(&self, f: &Fight, m: &Monster) -> f64 {
        if f.kind.pre_scaled() {
            return m.hp;
        }
        ((m.hp * self.encounter_monster_factor(f, m)).round() * self.elite(f).map_or(1., |e| e.hp))
            .round()
    }
    pub(crate) fn start_combat(
        &mut self,
        kind: FightKind,
        target: String,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        if kind == FightKind::Weekly {
            self.ensure_weekly();
        }
        if kind == FightKind::Beast {
            self.ensure_beast();
        }
        if kind != FightKind::Tower
            && matches!(&self.activity, Some(Activity::Combat(f)) if f.kind == kind && f.target == target)
        {
            self.activity = None;
            return Ok(());
        }
        if let Some(reason) = self.attack_block() {
            return Err(reason.into());
        }
        let allowed = match kind {
            FightKind::Area => {
                DATA.areas
                    .iter()
                    .find(|a| a.monsters.iter().any(|m| m.id == target))
                    .is_some_and(|a| self.area_open(a))
                    && DATA
                        .monster(&target)
                        .is_some_and(|m| self.level("slayer") >= m.slayer.unwrap_or(1))
            }
            FightKind::Boss => DATA
                .bosses
                .iter()
                .chain(
                    DATA.echoes
                        .bosses
                        .iter()
                        .filter(|_| self.echoes_open())
                        .map(|e| &e.monster),
                )
                .any(|m| {
                    m.id == target && m.req_quest.as_deref().is_none_or(|id| self.quest_done(id))
                }),
            FightKind::Dungeon => DATA.dungeons.iter().any(|d| {
                d.id == target && d.req_quest.as_deref().is_none_or(|id| self.quest_done(id))
            }),
            FightKind::Tower => target == "tower",
            FightKind::Weekly => target == "weekly" && self.weekly_open() && !self.weekly.killed,
            FightKind::Omen => self
                .active_omen()
                .is_some_and(|o| o.hunt.as_ref() == Some(&target)),
            FightKind::Festival => target == DATA.festivals.wraith.id && self.festival_is("winter"),
            FightKind::Bounty => self
                .poster_by_target(&target)
                .is_some_and(|p| self.bounty_open(p)),
            FightKind::Beast => {
                self.beast_found() && self.lodge.beast.as_ref().is_some_and(|b| b.id == target)
            }
            FightKind::GuildDuel => {
                self.guild_duel_open() && self.guild_duel_monster(&target).is_some()
            }
            FightKind::GuildRival => {
                self.guild_rival()
                    .is_some_and(|r| r.forge.is_none() && self.calendar.at <= r.until)
                    && self.guild_rival_monster(&target).is_some()
            }
        };
        if !allowed {
            return Err("That encounter isn't unlocked.".into());
        }
        let mut fight = Fight {
            kind,
            target,
            room: 0,
            monster_hp: 0.,
            player_timer: 0.,
            enemy_timer: 0.,
            respawn: 0.,
            kills: 0,
            elite: None,
            energy: 0.,
            cooldown: 0.,
            phase: 0,
            player_status: IndexMap::new(),
            enemy_status: IndexMap::new(),
            move_timers: BTreeMap::new(),
            charge: None,
            stolen: 0,
            flee: 0.,
            boons: BTreeMap::new(),
            party: Vec::new(),
            merc_timer: 0.,
            cleanse_timer: 0.,
            floor: if kind == FightKind::Tower {
                self.tower_checkpoint()
            } else {
                0
            },
            cooldowns: Default::default(),
            weekly: None,
            notes: Vec::new(),
        };
        if kind != FightKind::Area {
            self.bring_party(&mut fight);
        }
        self.spawn_enemy(&mut fight, draw);
        if kind == FightKind::Weekly {
            self.begin_weekly(&mut fight);
        } else if kind == FightKind::Beast
            && let Some(b) = &self.lodge.beast
        {
            fight.monster_hp = b.hp;
        }
        self.activity = Some(Activity::Combat(fight));
        Ok(())
    }
    fn spawn_enemy(&self, f: &mut Fight, draw: &mut impl Draw) {
        let Some(m) = self.fight_monster(f) else {
            return;
        };
        f.elite = None;
        if f.kind == FightKind::Area
            && self.on_slayer_task(&f.target)
            && draw.unit()
                < DATA.slayer.superior
                    * if self.slayer.perks.contains("superior") {
                        2.
                    } else {
                        1.
                    }
        {
            f.elite = Some("superior".into());
        } else if f.kind == FightKind::Area
            && draw.unit()
                < 0.04
                    + self.modifier("eliteChance")
                    + Self::creature_region(&m).map_or(0., |a| self.region_effects(&a.id).elite)
        {
            let index = draw.integer([0, 3]) as usize;
            f.elite = DATA.elites.get_index(index).map(|(id, _)| id.clone());
        }
        f.monster_hp = self.monster_max_hp(f, &m);
        f.player_timer = 0.;
        f.enemy_timer = 0.;
        f.phase = 0;
        f.respawn = 0.;
        f.enemy_status.clear();
        f.boons.retain(|id, _| !id.starts_with("enemy:"));
        f.move_timers.clear();
        f.charge = None;
        f.stolen = 0;
        f.flee = 0.;
    }
    // The catalog's list order is the move priority, not alphabetical timer order.
    pub fn encounter_moves(&self, f: &Fight, m: &Monster) -> Vec<&'static str> {
        if f.kind == FightKind::Weekly {
            return vec![];
        }
        if matches!(f.kind, FightKind::GuildDuel | FightKind::GuildRival) {
            return self.guild_duel_moves().iter().map(String::as_str).collect();
        }
        if m.boss {
            let base = DATA
                .echoes
                .bosses
                .iter()
                .find(|e| e.monster.id == m.id)
                .map_or(m.id.as_str(), |e| &e.echo_of);
            return DATA
                .boss_moves
                .get(base)
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect();
        }
        if !matches!(f.kind, FightKind::Area | FightKind::Dungeon) {
            return vec![];
        }
        let first = DATA.creature_moves.get(&m.id);
        let elite = f
            .elite
            .as_ref()
            .and_then(|id| DATA.elite_moves.get(id))
            .filter(|id| Some(*id) != first);
        first.into_iter().chain(elite).map(String::as_str).collect()
    }
    fn hit_stats(&self, m: &Monster, f: &Fight) -> (f64, f64, f64, f64, f64) {
        let s = self.encounter_stance(f);
        let region = (f.kind != FightKind::Dungeon)
            .then(|| DATA.area_of(&m.id))
            .flatten()
            .map(|a| &a.id);
        let home = if region.is_some() && self.race().home.as_ref() == region {
            0.1
        } else if region.is_some() && self.race().rival.as_ref() == region {
            -0.05
        } else {
            0.
        };
        let task = self.task_helm(&m.id);
        let studied = if self.knowledge(m) >= 3 {
            DATA.compendium.hunt_bonus
        } else {
            0.
        };
        let (acc, max_hit, guard) = self.hero_rolls(s, home, task + studied);
        let factor = self.encounter_monster_factor(f, m);
        let m_acc =
            (((m.att * factor).round() * self.elite(f).map_or(1., |e| e.att)).round() + 9.) * 64.;
        let m_def = (((m.def * factor).round() * self.elite(f).map_or(1., |e| e.def)).round() + 9.)
            * 64.
            * if m.weak.as_ref() == Some(&s.r#type) {
                0.65
            } else {
                1.
            };
        (acc, max_hit, guard, m_acc, m_def)
    }
    fn hero_rolls(&self, s: &Style, home: f64, target_bonus: f64) -> (f64, f64, f64) {
        let typ = &s.r#type;
        let (mut acc, mut max_hit) = match typ.as_str() {
            "ranged" => {
                let lvl = self.boosted("ranged") + 8.;
                (
                    (lvl + s.acc) * (self.gear("rAtk") + 64.),
                    (0.5 + (lvl + s.str) * (self.gear("rStr") + 64.) / 640.).floor(),
                )
            }
            "magic" => (
                (self.boosted("magic") + 8. + s.acc) * (self.gear("mAtk") + 64.),
                (self.spell().max * (1. + self.gear("mDmg"))).floor(),
            ),
            _ => (
                (self.boosted("attack") + 8. + s.acc) * (self.gear("atk") + 64.),
                (0.5 + (self.boosted("strength") + 8. + s.str) * (self.gear("str") + 64.) / 640.)
                    .floor(),
            ),
        };
        let vigor = if self.blessed("vigor") { 0.1 } else { 0. };
        acc *= 1. + vigor + target_bonus + self.modifier(&format!("{typ}Acc"));
        max_hit = (max_hit
            * ((1.
                + vigor
                + self.room("trophy") as f64 * 0.04
                + self.modifier(&format!("{typ}Dmg"))
                + home)
                * s.dmg
                + target_bonus)
            * self.weapon().dmg)
            .floor()
            .max(1.);
        let guard = (self.boosted("defense") + 8. + s.def)
            * (self.gear("def") + 64.)
            * (1.
                + self.room("armory") as f64 * 0.05
                + if self.blessed("protection") { 0.1 } else { 0. }
                + self.modifier("defense"))
            * s.guard;
        (acc, max_hit, guard)
    }
    fn hit_chance(acc: f64, def: f64) -> f64 {
        if acc > def {
            1. - (def + 2.) / (2. * (acc + 1.))
        } else {
            acc / (2. * (def + 1.))
        }
    }
    fn mitigation(&self) -> f64 {
        let armour = self.gear("def").max(0.);
        (armour / (armour + 600.) + self.modifier("reduction")).min(0.4)
    }

    fn attack_period(&self, stance: &Style) -> f64 {
        let air = stance.r#type == "magic" && self.spell().el == "air";
        self.weapon().speed * stance.speed * if air { 0.9 } else { 1. }
            / (1. + self.modifier("atkSpeed"))
    }

    fn base_crit(&self, stance: &Style) -> f64 {
        (self.weapon().crit + stance.crit + self.modifier("crit")).min(0.75)
    }

    fn crit_damage(&self) -> f64 {
        self.weapon().crit_dmg + self.modifier("critDmg")
    }

    fn base_dodge(&self) -> f64 {
        (f64::from(self.level("agility")) * 0.0015 + self.modifier("dodge")).min(0.25)
    }

    fn block_chance(&self) -> f64 {
        if self.equipment.contains_key("shield") {
            (0.12 + self.modifier("block")).min(0.4)
        } else {
            0.
        }
    }

    fn attack_effects(&self, stance: &Style) -> impl Iterator<Item = &'static Effect> + use<> {
        let spell = (stance.r#type == "magic")
            .then(|| DATA.spell_fx.get(&self.spell().el).and_then(Option::as_ref))
            .flatten();
        self.weapon().fx.iter().chain(spell)
    }

    /// Browser reference opponent at the same combat level. No active
    /// encounter, consumable availability, difficulty scaling or elite effects.
    pub fn combat_estimate(&self) -> CombatEstimate {
        let stance = self.stance();
        let level = f64::from(self.combat_level());
        let (acc, max_hit, guard) = self.hero_rolls(stance, 0., 0.);
        let reference_roll = (level + 9.) * 64.;
        let accuracy = Self::hit_chance(acc, reference_roll);
        let crit = self.base_crit(stance);
        let crit_mult = self.crit_damage();
        let avg_hit = (1. + max_hit) / 2. * (1. + crit * (crit_mult - 1.));
        let dot: f64 = self
            .attack_effects(stance)
            .map(|fx| {
                let status = &DATA.statuses[&fx.id];
                fx.chance * status.dot * status.time
            })
            .sum();
        let speed = self.attack_period(stance);
        let dodge = self.base_dodge();
        let block = self.block_chance();
        let dps = accuracy * avg_hit * (1. + dot) / speed;
        let hit_taken = Self::hit_chance(reference_roll, guard) * (1. - dodge);
        let reduction = self.mitigation();
        let taken_per_sec =
            hit_taken * (level / 3.).round().max(1.) / 2. * (1. - block / 2.) * (1. - reduction)
                / 2.4;
        let max_hp = self.max_hp();
        let lasts = if taken_per_sec > 0. {
            max_hp / taken_per_sec
        } else {
            600.
        };
        let power = ((dps * lasts.min(600.)).sqrt() * 10.).round();
        CombatEstimate {
            power,
            dps,
            max_hit,
            avg_hit,
            speed,
            accuracy,
            accuracy_roll: acc,
            defense_roll: guard,
            crit,
            crit_mult,
            dodge,
            block,
            hit_taken,
            reduction,
            taken_per_sec,
            max_hp,
        }
    }

    /// Evaluate an item even if not owned or learned. Only the detached
    /// preview is modified, and swapping never consumes an inventory item.
    pub fn estimate_with_gear(&self, id: &str) -> Option<CombatEstimate> {
        let item = DATA.item(id)?;
        let slot = item.slot.as_ref()?;
        let mut preview = self.clone();
        if let Some(conflict) = preview.conflict_slot(item) {
            preview.equipment.remove(conflict);
        }
        preview.equipment.insert(slot.clone(), id.into());
        if slot == "weapon" {
            let style = item.style.as_deref().unwrap_or("melee");
            if style != preview.style_type() {
                preview.style = if style == "melee" { "attack" } else { style }.into();
            }
        }
        Some(preview.combat_estimate())
    }
    fn style_xp(&mut self, s: &Style, damage: f64, first: bool) {
        if first && s.r#type == "magic" {
            self.add_xp("magic", self.spell().xp, true);
        }
        if damage > 0. {
            for (skill, share) in &s.xp {
                self.add_xp(
                    skill,
                    damage * if s.r#type == "magic" { 2. } else { 4. } * share,
                    true,
                );
            }
            self.add_xp("hitpoints", damage * 1.33, true);
        }
    }
    fn hero_turn(
        &mut self,
        f: &mut Fight,
        m: &Monster,
        stats: (f64, f64, f64, f64, f64),
        ability: Option<&Ability>,
        draw: &mut impl Draw,
    ) {
        let (acc, max_hit, _, _, defence) = stats;
        let stance = self.encounter_stance(f);
        if let Some(a) = ability {
            f.energy -= a.cost;
            f.cooldowns.insert(a.id.clone(), a.cd);
            if a.heal > 0. {
                self.hp = (self.hp + (self.max_hp() * a.heal).round()).min(self.max_hp());
            }
            if let Some(b) = &a.buff {
                f.boons.insert(format!("hero:{b}"), DATA.buffs[b].time);
            }
            if a.mult == 0. {
                return;
            }
        }
        let hit = Self::hit_chance(acc, defence);
        let evade: f64 = self.traits(f, m).map(|t| t.evade).sum();
        let mut armour: f64 = self.traits(f, m).map(|t| t.armour).sum();
        armour += f
            .phase
            .checked_sub(1)
            .map_or(0., |phase| DATA.phases[phase as usize].armour);
        armour += enemy_boon(f, "harden", |b| b.armour, 0.);
        let crit = self.base_crit(stance) + self.hero_boon(f, |b| b.crit);
        for i in 0..ability.map_or(1, |a| a.hits) {
            if f.monster_hp <= 0. {
                break;
            }
            let landed =
                draw.unit() >= evade && draw.unit() < (hit + ability.map_or(0., |a| a.acc)).min(1.);
            let (mut damage, mut critical) = (0., false);
            if landed {
                damage = draw.integer([1, max_hit as u64]) as f64;
                critical = draw.unit() < crit + ability.map_or(0., |a| a.crit);
                if critical {
                    damage = (damage * self.crit_damage()).floor();
                }
                damage *= 1. - enemy_boon(f, "fade", |b| b.fade, 0.);
                damage = (damage
                    * ability.map_or(1., |a| a.mult)
                    * (1. + self.hero_boon(f, |b| b.dmg))
                    * (1. - armour)
                    * (1. - status_modifier(&f.player_status, "weaken")))
                .round()
                .max(1.);
            }
            let dealt = self.damage_to_enemy(f, damage, Some(&stance.r#type));
            self.style_xp(stance, dealt, i == 0);
            if ability.is_none() && f.monster_hp > 0. {
                f.energy = (f.energy + 14. + if critical { 10. } else { 0. }).min(100.);
            }
            if let Some(charge) = &mut f.charge {
                charge.damage += dealt;
            }
            if dealt > 0. && f.kind != FightKind::Weekly {
                for fx in self.attack_effects(stance) {
                    if draw.unit() < fx.chance {
                        enemy_status(f, &fx.id, dealt);
                    }
                }
                for id in ability.into_iter().flat_map(|a| &a.fx) {
                    enemy_status(f, id, dealt);
                }
            }
            self.book_attack(f, dealt);
            if self.hp <= 0. {
                break;
            }
        }
    }
    fn consume_combat_supply(&mut self, draw: &mut impl Draw) {
        match self.style_type() {
            "ranged" if draw.unit() >= self.modifier("ammoSave") => {
                if let Some(id) = self.equipment.get("ammo").cloned() {
                    self.remove_item(&id, 1);
                }
            }
            "magic" if draw.unit() >= self.modifier("runeSave") => {
                for (id, n) in self.spell_materials() {
                    self.remove_item(&id, n);
                }
            }
            _ => {}
        }
    }
    pub(crate) fn advance_combat(&mut self, mut f: Fight, seconds: f64, draw: &mut impl Draw) {
        let Some(creature) = self.fight_monster(&f) else {
            return;
        };
        let m = creature.as_ref();
        if f.respawn > 0. {
            f.respawn -= seconds;
            if f.respawn <= 0. {
                self.spawn_enemy(&mut f, draw);
            }
            self.activity = Some(Activity::Combat(f));
            return;
        }
        let max_hp = self.monster_max_hp(&f, m);
        if f.kind == FightKind::Weekly {
            if self.weekly_tick(&mut f, m, seconds, draw) {
                return;
            }
            if self.hp <= 0. {
                self.fall(&f, m);
                return;
            }
        }
        let stance = self.encounter_stance(&f);
        let enemy_fell = pulse(&mut f.enemy_status, seconds, |hit| {
            let dealt = hit.min(f.monster_hp);
            f.monster_hp -= dealt;
            if let Some(charge) = &mut f.charge {
                charge.damage += dealt;
            }
            self.style_xp(stance, dealt, false);
            f.monster_hp <= 0.
        });
        if enemy_fell || (f.kind != FightKind::Weekly && f.monster_hp <= 0.) {
            self.finish_kill(f, m, draw);
            return;
        }
        let fell = pulse(&mut f.player_status, seconds, |hit| {
            self.hp -= hit;
            self.auto_eat();
            self.hp <= 0.
        });
        if fell || self.hp <= 0. {
            self.fall(&f, m);
            return;
        }
        if self.combat_retreat(&f, m) {
            return;
        }
        f.boons.retain(|_, t| {
            *t -= seconds;
            *t > 0.
        });
        f.cooldowns.retain(|_, t| {
            *t -= seconds;
            *t > 0.
        });
        if f.stolen > 0 {
            f.flee -= seconds;
            if f.flee <= 0. {
                f.note(format!("{} escaped with {} gold.", m.name, f.stolen));
                f.stolen = 0;
                f.respawn = 1.5;
                self.activity = Some(Activity::Combat(f));
                return;
            }
        }
        let was_charging = f.charge.is_some();
        self.creature_move(&mut f, m, max_hp, seconds, draw);
        if self.hp <= 0. {
            self.fall(&f, m);
            return;
        }
        if self.combat_retreat(&f, m) {
            return;
        }
        if !was_charging && let Some(ability) = self.ready_ability(&f, m, true) {
            let stats = self.hit_stats(m, &f);
            self.hero_turn(&mut f, m, stats, Some(ability), draw);
            if f.monster_hp <= 0. {
                self.finish_kill(f, m, draw);
                return;
            }
        }
        let stats = self.hit_stats(m, &f);
        if f.kind != FightKind::Weekly {
            let regen: f64 = self.traits(&f, m).map(|t| t.regen).sum();
            f.monster_hp = (f.monster_hp + regen * max_hp.min(400.) * seconds).min(max_hp);
        }
        let stance = self.encounter_stance(&f);
        let player_speed = self.attack_period(stance);
        if !f.player_status.contains_key("stun") {
            f.player_timer +=
                seconds * self.weekly_pace(&f) / (1. + status_modifier(&f.player_status, "slow"));
        }
        if f.player_timer >= player_speed {
            f.player_timer -= player_speed;
            if let Some(reason) = self.attack_block() {
                self.report_interruption("crossed-swords", reason);
                return;
            }
            self.consume_combat_supply(draw);
            let ability = self.ready_ability(&f, m, false);
            self.hero_turn(&mut f, m, stats, ability, draw);
            // Reflection books damage, then can end the attempt before a lethal hit counts as a kill.
            if self.hp <= 0. {
                self.fall(&f, m);
                return;
            }
            if f.monster_hp <= 0. {
                self.finish_kill(f, m, draw);
                return;
            }
            if m.boss && f.kind != FightKind::Weekly {
                while let Some(phase) = DATA
                    .phases
                    .get(f.phase as usize)
                    .filter(|p| f.monster_hp <= max_hp * p.at)
                {
                    f.phase += 1;
                    let text = format!("{} entered phase: {}.", m.name, phase.name);
                    self.alert(AlertKind::Warning, &m.icon, text.clone());
                    f.note(text);
                    if phase.weaken {
                        apply_status(&mut f.player_status, "weaken", 0.);
                    }
                }
            }
        }
        let before_party = f.monster_hp;
        self.company_tick(&mut f, seconds, stats.1, draw);
        if self.hp <= 0. {
            self.fall(&f, m);
            return;
        }
        if f.monster_hp <= 0. && (f.kind != FightKind::Weekly || before_party > 0.) {
            self.finish_kill(f, m, draw);
            return;
        }
        if f.charge.is_none() && !f.enemy_status.contains_key("stun") {
            f.enemy_timer += seconds / (1. + status_modifier(&f.enemy_status, "slow"));
        }
        let phase = f
            .phase
            .checked_sub(1)
            .map(|phase| &DATA.phases[phase as usize]);
        let speed = m.speed
            * self.elite(&f).map_or(1., |e| e.speed)
            * phase.map_or(1., |p| p.speed)
            * enemy_boon(&f, "frenzy", |b| b.speed, 1.);
        if f.enemy_timer >= speed {
            f.enemy_timer -= speed;
            let dodge = self.base_dodge() + self.hero_boon(&f, |b| b.dodge);
            if draw.unit() < self.hero_draw_share(&f) && draw.unit() >= dodge {
                let mut dmg = 0.;
                if draw.unit() < Self::hit_chance(stats.3, stats.2) {
                    let limit = self.enemy_hit(&f, m) * phase.map_or(1., |p| p.max_hit);
                    dmg = draw.integer([0, limit.round() as u64]) as f64;
                }
                let enraged: f64 = if f.monster_hp < max_hp * 0.3 {
                    self.traits(&f, m).map(|t| t.enrage).sum()
                } else {
                    0.
                };
                dmg = (dmg
                    * (1. + enraged)
                    * (1. - status_modifier(&f.enemy_status, "weaken"))
                    * (1. - self.mitigation())
                    * (1. - self.hero_boon(&f, |b| b.ward)))
                .round();
                if dmg > 0. && draw.unit() < self.block_chance() {
                    dmg = (dmg / 2.).floor();
                }
                self.hp -= dmg;
                if dmg > 0. {
                    f.energy = (f.energy + 5.).min(100.);
                    let drain: f64 = self.traits(&f, m).map(|t| t.drain).sum();
                    f.monster_hp = (f.monster_hp + (dmg * drain).round()).min(max_hp);
                    let effects: Vec<_> =
                        self.traits(&f, m).filter_map(|t| t.on.as_ref()).collect();
                    for effect in effects {
                        if draw.unit() < effect.chance {
                            apply_status(&mut f.player_status, &effect.id, dmg);
                        }
                    }
                }
                self.auto_eat();
                if self.hp <= 0. {
                    self.fall(&f, m);
                    return;
                }
            }
        }
        if !self.combat_retreat(&f, m) {
            self.activity = Some(Activity::Combat(f));
        }
    }
    fn combat_retreat(&mut self, f: &Fight, m: &Monster) -> bool {
        if f.kind != FightKind::Weekly
            && self.prep.retreat
            && self.hp > 0.
            && self.hp <= self.max_hp() * f64::from(self.prep.retreat_at) / 100.
            && (self.food.is_none() || self.best_food().is_none())
        {
            if f.kind == FightKind::Bounty {
                self.bounty_fall(&f.target);
                self.notice = format!("{} drove you off. Try again in an hour.", m.name);
            } else if f.kind == FightKind::Beast {
                self.notice = format!("{} drove you off. Its wounds remain.", m.name);
            } else if f.kind == FightKind::GuildDuel {
                self.guild_duel_loss();
            } else if f.kind == FightKind::GuildRival {
                self.settle_rival(false);
            } else {
                self.notice = "Retreated at low health.".into();
            }
            true
        } else {
            false
        }
    }
    fn enemy_hit(&self, f: &Fight, m: &Monster) -> f64 {
        if f.kind.pre_scaled() {
            return m.max_hit;
        }
        ((m.max_hit * self.encounter_monster_factor(f, m))
            .round()
            .max(1.)
            * self.elite(f).map_or(1., |e| e.max_hit))
        .round()
    }
    pub(crate) fn monster_multiplier(&self) -> f64 {
        self.difficulty().monster.unwrap_or(1.)
            * self.calendar.monster_multiplier()
            * self.pact_monsters()
            * self
                .active_omen()
                .and_then(|o| o.monster_mult)
                .unwrap_or(1.)
    }
    fn encounter_monster_factor(&self, f: &Fight, m: &Monster) -> f64 {
        if f.kind.pre_scaled() {
            return 1.;
        }
        let pressure = if matches!(f.kind, FightKind::Area | FightKind::Dungeon) {
            Self::creature_region(m).map_or(0., |a| self.region_effects(&a.id).monster)
        } else {
            0.
        };
        // Match the browser's two-percentage-point buckets before rounding stats.
        self.monster_multiplier() * (1. + (pressure * 50.).round() / 50.)
    }
    fn creature_move(
        &mut self,
        f: &mut Fight,
        m: &Monster,
        max_hp: f64,
        dt: f64,
        draw: &mut impl Draw,
    ) {
        let guarded = self.guarded(f);
        let rolled_strike = f
            .charge
            .as_ref()
            .is_some_and(|c| DATA.moves[&c.id].roll && c.left <= dt);
        let strike_stats = rolled_strike.then(|| self.hit_stats(m, f));
        if let Some(mut charge) = f.charge.take() {
            let rule = &DATA.moves[&charge.id];
            charge.left -= dt;
            if charge.left > 0. {
                f.charge = Some(charge);
                return;
            }
            if let Some(heal) = rule.heal {
                if charge.damage < max_hp * DATA.charge_rules.break_share {
                    f.monster_hp = (f.monster_hp + (max_hp * heal).round()).min(max_hp);
                    f.note(format!("{} healed with {}.", m.name, rule.name));
                } else {
                    f.note(format!("You broke {}'s {}.", m.name, rule.name));
                }
            }
            if let Some(b) = &rule.buff {
                f.boons.insert(
                    format!("enemy:{b}"),
                    DATA.charge_rules.creature_buffs[b].time,
                );
                f.note(format!("{} gained {}.", m.name, b));
            }
            if let Some(steal) = rule.steal
                && f.stolen == 0
            {
                f.stolen = self.gold.min((draw.integer(m.gold) * steal) as f64) as u64;
                self.gold -= f.stolen as f64;
                if f.stolen > 0 {
                    f.flee = DATA.charge_rules.flee_time;
                    f.note(format!("{} stole {} gold.", m.name, f.stolen));
                }
            }
            if let Some(hit) = rule.hit
                && strike_stats.is_none_or(|stats| draw.unit() < Self::hit_chance(stats.3, stats.2))
            {
                let phase = f
                    .phase
                    .checked_sub(1)
                    .map_or(1., |phase| DATA.phases[phase as usize].max_hit);
                let raw = self.enemy_hit(f, m)
                    * hit
                    * phase
                    * if rule.roll {
                        0.5 + draw.unit() * 0.5
                    } else {
                        1.
                    };
                let dmg = (raw
                    * (1. - self.mitigation())
                    * (1. - self.party_guard(f))
                    * (1. - status_modifier(&f.enemy_status, "weaken"))
                    * if guarded {
                        DATA.charge_rules.guard_taken
                    } else {
                        1.
                    })
                .round()
                .max(1.);
                self.hp -= dmg;
                if let Some(drain) = rule.drain {
                    f.monster_hp = (f.monster_hp + (dmg * drain).round()).min(max_hp);
                }
                if !guarded && let Some(id) = &rule.status {
                    apply_status(&mut f.player_status, id, dmg);
                }
                f.note(format!(
                    "{}: {:.0} damage{}.",
                    rule.name,
                    dmg,
                    if guarded { " (guarded)" } else { "" }
                ));
                self.auto_eat();
            }
            return;
        }
        for id in self.encounter_moves(f, m) {
            if DATA.moves[id].steal.is_some() && f.stolen > 0 {
                continue;
            }
            let rule = &DATA.moves[id];
            let every = rule.every
                * if m.id.starts_with("echo_") {
                    DATA.echoes.interval
                } else {
                    1.
                };
            let timer = f
                .move_timers
                .entry(id.to_owned())
                .or_insert_with(|| every * (0.5 + draw.unit() * 0.3));
            *timer -= dt;
            if *timer > 0. {
                continue;
            }
            *timer = every;
            f.charge = Some(Charge {
                id: id.to_owned(),
                left: rule.charge,
                damage: 0.,
                archer_checked: false,
                braced: self.prep.brace && rule.hit.is_some() && !guarded,
            });
            if rule.cut {
                self.compendium
                    .moves
                    .entry(m.id.clone())
                    .or_default()
                    .insert(id.into());
            }
            f.note(format!("{} is charging {}.", m.name, rule.name));
            break;
        }
    }
    fn finish_kill(&mut self, mut f: Fight, m: &Monster, draw: &mut impl Draw) {
        match f.kind {
            FightKind::Weekly => {
                self.kill_weekly();
                return;
            }
            FightKind::Bounty => {
                self.bounty_win(&f.target);
                return;
            }
            FightKind::Beast => {
                self.beast_win(&f.target);
                return;
            }
            FightKind::GuildDuel => {
                self.guild_duel_win(draw);
                return;
            }
            FightKind::GuildRival => {
                self.settle_rival(true);
                return;
            }
            FightKind::Area => self.track_kill(&m.id),
            _ => {}
        }
        f.kills += 1;
        self.hunt_streak += 1;
        self.stats.kills += 1;
        *self.kills_by.entry(m.id.clone()).or_default() += 1;
        *self.bestiary.entry(m.id.clone()).or_default() += 1;
        self.festival_kill(m, draw);
        self.company_kill(&f, m, self.monster_max_hp(&f, m));
        self.gold += f.stolen as f64;
        let elite = f.elite.is_some();
        let region = if f.kind == FightKind::Area {
            Self::creature_region(m)
                .map(|area| {
                    // Payout uses the threat fought in, before that hunt eases it.
                    let effects = self.region_effects(&area.id);
                    self.ease_region(area, elite);
                    effects
                })
                .unwrap_or_default()
        } else {
            Default::default()
        };
        let gold = draw.integer(m.gold) as f64
            * if elite { 4. } else { 1. }
            * (1. + region.gold)
            * self.gold_multiplier();
        self.add_gold(gold);
        let home = f.kind != FightKind::Dungeon
            && DATA
                .area_of(&m.id)
                .is_some_and(|a| self.race().home.as_ref() == Some(&a.id));
        let streak = (self.hunt_streak / 25) as f64 * 0.025;
        let multiplier = (1.
            + self.modifier("loot")
            + streak.min(0.25)
            + region.loot
            + if home { 0.1 } else { 0. })
            * if elite { 2.5 } else { 1. };
        if elite {
            self.stats.elites += 1;
            self.add_item("stardust", draw.integer([1, 3]));
        }
        for drop in &m.drops {
            let rare = if drop.chance < 0.05 {
                self.active_omen().and_then(|o| o.rare_mult).unwrap_or(1.)
            } else {
                1.
            };
            if draw.unit() < (drop.chance * multiplier * rare).min(1.) {
                let n = draw.integer(drop.qty);
                self.add_item(&drop.item, n);
                self.record_drop(&m.id, &drop.item);
                if drop.chance < 0.05 {
                    self.rare_find(&drop.item, n);
                }
            }
        }
        self.notice = format!("Defeated {}", m.name);
        self.roll_mythic("kill", &m.id, 1., draw);
        let on_task = self.on_slayer_task(&m.id);
        self.pay_slayer_kill(
            &m.id,
            self.monster_max_hp(&f, m),
            f.elite.as_deref() == Some("superior"),
            draw,
        );
        let stop_task = self.prep.stop_task
            && f.kind == FightKind::Area
            && on_task
            && self.slayer.task.is_none();
        f.respawn = m.respawn.unwrap_or(1.5);
        self.pay_tower_floor(&mut f);
        if f.kind == FightKind::Dungeon
            && let Some(d) = DATA.dungeons.iter().find(|d| d.id == f.target)
        {
            f.room += 1;
            f.respawn = 1.;
            if f.room > d.rooms.len() {
                f.room = 0;
                f.respawn = 3.;
                for drop in &d.chest {
                    if draw.unit() < (drop.chance * multiplier).min(1.) {
                        self.add_item(&drop.item, draw.integer(drop.qty));
                    }
                }
                self.stats.dungeons += 1;
                *self.dungeons_by.entry(d.id.clone()).or_default() += 1;
                self.announce_moment(
                    crate::recap::MomentKind::Success,
                    &d.icon,
                    format!("Cleared {}.", d.name),
                );
            }
        }
        if m.boss {
            self.roll_pet(|s| s.monster.as_ref() == Some(&m.id), 1., draw);
            self.record_echo(&m.id);
        }
        let ended = self.participate_omen(
            None,
            (f.kind == FightKind::Omen).then_some(m.id.as_str()),
            draw,
        );
        if f.kind == FightKind::Festival {
            self.festival_wraith_win();
        }
        if !stop_task && !ended {
            self.activity = Some(Activity::Combat(f));
        }
    }
    fn fall(&mut self, f: &Fight, m: &Monster) {
        if self.trial("deathless") {
            self.aether.trial = None;
        }
        self.company_fall(f);
        self.stats.deaths += 1;
        self.hp = self.max_hp();
        if f.kind == FightKind::Weekly {
            self.notice = format!(
                "Driven back by {}. {:.0} damage dealt.",
                m.name,
                f.weekly.as_ref().map_or(0., |a| a.dealt)
            );
            return;
        }
        self.previous_hunt_best = self.best_hunt_streak();
        self.hunt_streak = 0;
        if f.kind == FightKind::GuildDuel {
            self.guild_duel_loss();
            return;
        }
        if f.kind == FightKind::GuildRival {
            self.settle_rival(false);
            return;
        }
        if f.kind == FightKind::Bounty {
            self.bounty_fall(&f.target);
            self.notice = format!("{} drove you off. Try again in an hour.", m.name);
            return;
        }
        if f.kind == FightKind::Beast {
            self.notice = format!("{} drove you off. Its wounds remain.", m.name);
            return;
        }
        let penalty = if f.kind == FightKind::Festival {
            0.
        } else {
            (self.gold * self.difficulty().death.unwrap_or(0.)).floor()
        };
        self.gold -= penalty;
        let text = if penalty > 0. {
            format!("Fell to {}. Lost {:.0} gold.", m.name, penalty)
        } else {
            format!("Fell to {}.", m.name)
        };
        self.announce(AlertKind::Warning, &m.icon, text);
    }
    /// Both direct swings and company attacks settle persistent health pools.
    /// Status ticks deliberately bypass this: a lethal bleed pays the kill
    /// but need not have paid the intervening beast milestones.
    pub(crate) fn book_attack(&mut self, fight: &mut Fight, dealt: f64) {
        match fight.kind {
            FightKind::Weekly => self.book_weekly_damage(fight, dealt),
            FightKind::Beast => self.book_beast_hit(&fight.target, fight.monster_hp),
            _ => {}
        }
    }
}

fn enemy_boon(
    f: &Fight,
    id: &str,
    value: impl FnOnce(&crate::catalog::CreatureBuff) -> Option<f64>,
    fallback: f64,
) -> f64 {
    if f.boons.contains_key(&format!("enemy:{id}")) {
        value(&DATA.charge_rules.creature_buffs[id]).unwrap_or(fallback)
    } else {
        fallback
    }
}

fn enemy_status(f: &mut Fight, id: &str, damage: f64) {
    apply_status(&mut f.enemy_status, id, damage);
    if matches!(id, "stun" | "slow")
        && f.charge.as_ref().is_some_and(|c| DATA.moves[&c.id].cut)
        && let Some(c) = f.charge.take()
    {
        f.note(format!("You interrupted {}.", DATA.moves[&c.id].name));
    }
}

fn apply_status(status: &mut IndexMap<String, Status>, id: &str, damage: f64) {
    if let Some(rule) = DATA.statuses.get(id) {
        // Stored power is damage per stack before rounding. Existing saves may
        // have rounded it already; their next application uses the new value.
        let power = damage * rule.dot;
        if rule.stacks > 0
            && let Some(previous) = status.get_mut(id)
        {
            previous.left = rule.time;
            previous.stacks = (previous.stacks + 1).min(rule.stacks);
            previous.power = previous.power.max(power);
            return;
        }
        status.insert(
            id.into(),
            Status {
                left: rule.time,
                elapsed: 0.,
                power,
                stacks: 1,
            },
        );
    }
}
fn status_modifier(status: &IndexMap<String, Status>, id: &str) -> f64 {
    if !status.contains_key(id) {
        return 0.;
    }
    match id {
        "slow" => DATA.statuses[id].slow,
        "weaken" => DATA.statuses[id].weaken,
        _ => 0.,
    }
}
/// Advance one side in insertion order. A terminal pulse stops the step
/// immediately; the caller checks auto-eat or books XP at each individual hit.
fn pulse(status: &mut IndexMap<String, Status>, dt: f64, mut hit: impl FnMut(f64) -> bool) -> bool {
    let mut terminal = false;
    status.retain(|id, fx| {
        if terminal {
            return true;
        }
        if DATA.statuses.get(id).is_some_and(|rule| rule.dot > 0.) {
            fx.elapsed += dt.min(fx.left).max(0.);
            while fx.elapsed >= 1. {
                fx.elapsed -= 1.;
                if hit((fx.power * f64::from(fx.stacks)).round().max(1.)) {
                    terminal = true;
                    return true;
                }
            }
        }
        fx.left -= dt;
        fx.left > 0.
    });
    terminal
}

#[cfg(test)]
mod status_tests {
    use super::*;

    #[test]
    fn stacked_poison_keeps_a_stronger_hit_and_rounds_after_multiplying() {
        let mut status = IndexMap::new();
        apply_status(&mut status, "poison", 20.);
        assert!(!pulse(&mut status, 0.95, |_| panic!("not due")));
        apply_status(&mut status, "poison", 10.);
        assert_eq!(status["poison"].stacks, 2);
        let mut hits = Vec::new();
        assert!(!pulse(&mut status, 0.1, |hit| {
            hits.push(hit);
            false
        }));
        assert_eq!(hits, [3.]);
        apply_status(&mut status, "poison", 10.);
        apply_status(&mut status, "poison", 10.);
        assert_eq!(status["poison"].stacks, 3);
    }

    #[test]
    fn refresh_replaces_unstackable_pulse_and_terminal_damage_stops_later_statuses() {
        let mut status = IndexMap::new();
        apply_status(&mut status, "burn", 100.);
        apply_status(&mut status, "poison", 100.);
        pulse(&mut status, 0.95, |_| panic!("not due"));
        apply_status(&mut status, "burn", 10.);
        assert_eq!(status["burn"].elapsed, 0.);
        let mut hits = vec![];
        assert!(pulse(&mut status, 1.1, |hit| {
            hits.push(hit);
            true
        }));
        assert_eq!(hits, [(10. * DATA.statuses["burn"].dot).round().max(1.)]);
        assert_eq!(status["poison"].elapsed, 0.95);
    }
}
