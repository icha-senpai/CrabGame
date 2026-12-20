use crate::{
    Activity, Charge, Draw, Fight, FightKind, Player, Status,
    catalog::{Ability, DATA, Elite, Monster, Spell, Stock, Style, TraitRule, Weapon},
    get,
};
use std::{borrow::Cow, collections::BTreeMap};

impl Player {
    fn stance(&self) -> &'static Style {
        DATA.styles
            .iter()
            .find(|s| s.id == self.style)
            .unwrap_or(&DATA.styles[0])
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
    fn gear(&self, key: &str) -> f64 {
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
        ((m.hp * self.monster_multiplier()).round() * self.elite(f).map_or(1., |e| e.hp)).round()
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
            player_status: BTreeMap::new(),
            enemy_status: BTreeMap::new(),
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
        } else if f.kind == FightKind::Area && draw.unit() < 0.04 + self.modifier("eliteChance") {
            let index = draw.integer([0, 3]) as usize;
            f.elite = DATA.elites.get_index(index).map(|(id, _)| id.clone());
        }
        f.monster_hp = self.monster_max_hp(f, &m);
        f.player_timer = 0.;
        f.enemy_timer = 0.;
        f.phase = 0;
        f.respawn = 0.;
        f.player_status.clear();
        f.enemy_status.clear();
        f.boons.clear();
        f.move_timers.clear();
        f.charge = None;
        f.stolen = 0;
        f.flee = 0.;
        let echo = DATA.echoes.bosses.iter().find(|e| e.monster.id == m.id);
        let base = echo.map_or(m.id.as_str(), |e| &e.echo_of);
        let creature = matches!(f.kind, FightKind::Area | FightKind::Dungeon)
            .then(|| DATA.creature_moves.get(&m.id))
            .flatten();
        let boss_moves: &[String] =
            if matches!(f.kind, FightKind::GuildDuel | FightKind::GuildRival) {
                self.guild_duel_moves()
            } else {
                DATA.boss_moves.get(base).map_or(&[], Vec::as_slice)
            };
        for id in boss_moves.iter().chain(creature) {
            let first = if echo.is_some() {
                DATA.echoes.interval * (0.5 + draw.unit() * 0.3)
            } else {
                0.5
            };
            f.move_timers
                .insert(id.clone(), DATA.moves[id].every * first);
        }
    }
    fn hit_stats(&self, m: &Monster, f: &Fight) -> (f64, f64, f64, f64, f64) {
        let s = self.stance();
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
        let vigor = if self.blessed("vigor") { 0.1 } else { 0. };
        let task = self.task_helm(&m.id);
        let studied = if self.knowledge(m) >= 3 {
            DATA.compendium.hunt_bonus
        } else {
            0.
        };
        acc *= 1. + vigor + task + studied + self.modifier(&format!("{typ}Acc"));
        max_hit = (max_hit
            * ((1.
                + vigor
                + self.room("trophy") as f64 * 0.04
                + self.modifier(&format!("{typ}Dmg"))
                + home)
                * s.dmg
                + task
                + studied)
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
        let factor = if f.kind.pre_scaled() {
            1.
        } else {
            self.monster_multiplier()
        };
        let m_acc =
            (((m.att * factor).round() * self.elite(f).map_or(1., |e| e.att)).round() + 9.) * 64.;
        let m_def = (((m.def * factor).round() * self.elite(f).map_or(1., |e| e.def)).round() + 9.)
            * 64.
            * if m.weak.as_ref() == Some(typ) {
                0.65
            } else {
                1.
            };
        (acc, max_hit, guard, m_acc, m_def)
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
    fn style_xp(&mut self, damage: f64, first: bool) {
        let s = self.stance();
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
        let stance = self.stance();
        match stance.r#type.as_str() {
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
        if f.boons.contains_key("enemy:harden") {
            armour += 0.35;
        }
        let crit = (self.weapon().crit + stance.crit + self.modifier("crit")).min(0.75)
            + self.hero_boon(f, |b| b.crit);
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
                    damage = (damage * (self.weapon().crit_dmg + self.modifier("critDmg"))).floor();
                }
                if f.boons.contains_key("enemy:fade") {
                    damage *= 0.2;
                }
                damage = (damage
                    * ability.map_or(1., |a| a.mult)
                    * (1. + self.hero_boon(f, |b| b.dmg))
                    * (1. - armour)
                    * (1. - status_modifier(&f.player_status, "weaken")))
                .round()
                .max(1.);
            }
            let dealt = self.damage_to_enemy(f, damage, Some(&stance.r#type));
            self.style_xp(dealt, i == 0);
            if ability.is_none() && f.monster_hp > 0. {
                f.energy = (f.energy + 14. + if critical { 10. } else { 0. }).min(100.);
            }
            if let Some(charge) = &mut f.charge {
                charge.damage += dealt;
            }
            if dealt > 0. && f.kind != FightKind::Weekly {
                let spell = if stance.r#type == "magic" {
                    DATA.spell_fx.get(&self.spell().el).and_then(Option::as_ref)
                } else {
                    None
                };
                for fx in self.weapon().fx.iter().chain(spell) {
                    if draw.unit() < fx.chance {
                        apply_status(&mut f.enemy_status, &fx.id, dealt);
                    }
                }
                for id in ability.into_iter().flat_map(|a| &a.fx) {
                    apply_status(&mut f.enemy_status, id, dealt);
                }
            }
            self.book_attack(f, dealt);
            if self.hp <= 0. {
                break;
            }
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
        let status_damage = pulse(&mut f.player_status, seconds);
        self.hp -= status_damage;
        if status_damage > 0. {
            self.auto_eat();
        }
        let dot = pulse(&mut f.enemy_status, seconds).min(f.monster_hp);
        f.monster_hp -= dot;
        if let Some(charge) = &mut f.charge {
            charge.damage += dot;
        }
        if self.hp <= 0. {
            self.fall(&f, m);
            return;
        }
        if f.monster_hp <= 0. && (f.kind != FightKind::Weekly || dot > 0.) {
            self.finish_kill(f, m, draw);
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
        let stats = self.hit_stats(m, &f);
        let was_charging = f.charge.is_some();
        self.creature_move(&mut f, m, stats, max_hp, seconds, draw);
        if self.hp <= 0. {
            self.fall(&f, m);
            return;
        }
        if !was_charging && let Some(ability) = self.ready_ability(&f, true) {
            self.hero_turn(&mut f, m, stats, Some(ability), draw);
            if f.monster_hp <= 0. {
                self.finish_kill(f, m, draw);
                return;
            }
        }
        if f.flee > 0. {
            f.flee -= seconds;
            if f.flee <= 0. {
                self.notice = format!("{} got away.", m.name);
                f.respawn = 1.5;
                self.activity = Some(Activity::Combat(f));
                return;
            }
        }
        let regen: f64 = self.traits(&f, m).map(|t| t.regen).sum();
        f.monster_hp = (f.monster_hp + regen * max_hp.min(400.) * seconds).min(max_hp);
        let stance = self.stance();
        let player_speed = self.weapon().speed
            * stance.speed
            * if stance.r#type == "magic" && self.spell().el == "air" {
                0.9
            } else {
                1.
            }
            / (1. + self.modifier("atkSpeed"));
        if !f.player_status.contains_key("stun") {
            f.player_timer +=
                seconds * self.weekly_pace(&f) / (1. + status_modifier(&f.player_status, "slow"));
        }
        if f.player_timer >= player_speed {
            f.player_timer -= player_speed;
            if let Some(reason) = self.attack_block() {
                self.notice = reason.into();
                return;
            }
            let ability = self.ready_ability(&f, false);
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
            if m.boss {
                let phase = DATA
                    .phases
                    .iter()
                    .filter(|p| f.monster_hp <= max_hp * p.at)
                    .count() as u8;
                if phase > f.phase {
                    f.phase = phase;
                    if DATA.phases[usize::from(phase - 1)].weaken {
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
            * if f.boons.contains_key("enemy:frenzy") {
                0.6
            } else {
                1.
            };
        if f.enemy_timer >= speed {
            f.enemy_timer -= speed;
            let dodge = (f64::from(self.level("agility")) * 0.0015 + self.modifier("dodge"))
                .min(0.25)
                + self.hero_boon(&f, |b| b.dodge);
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
                if dmg > 0.
                    && draw.unit()
                        < if self.equipment.contains_key("shield") {
                            (0.12 + self.modifier("block")).min(0.4)
                        } else {
                            0.
                        }
                {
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
        } else {
            self.activity = Some(Activity::Combat(f));
        }
    }
    fn enemy_hit(&self, f: &Fight, m: &Monster) -> f64 {
        if f.kind.pre_scaled() {
            return m.max_hit;
        }
        ((m.max_hit * self.monster_multiplier()).round().max(1.)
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
    fn creature_move(
        &mut self,
        f: &mut Fight,
        m: &Monster,
        stats: (f64, f64, f64, f64, f64),
        max_hp: f64,
        dt: f64,
        draw: &mut impl Draw,
    ) {
        if let Some(mut charge) = f.charge.take() {
            let rule = &DATA.moves[&charge.id];
            let cut = rule.cut
                && (f.enemy_status.contains_key("stun") || f.enemy_status.contains_key("slow"));
            if cut {
                return;
            }
            charge.left -= dt;
            if charge.left > 0. {
                f.charge = Some(charge);
                return;
            }
            if let Some(heal) = rule.heal
                && charge.damage < max_hp * 0.025
            {
                f.monster_hp = (f.monster_hp + (max_hp * heal).round()).min(max_hp);
            }
            if let Some(b) = &rule.buff {
                f.boons
                    .insert(format!("enemy:{b}"), if b == "fade" { 4. } else { 6. });
            }
            if let Some(steal) = rule.steal
                && f.stolen == 0
            {
                f.stolen = self.gold.min((draw.integer(m.gold) * steal) as f64) as u64;
                self.gold -= f.stolen as f64;
                f.flee = 15.;
            }
            if let Some(hit) = rule.hit
                && (!rule.roll || draw.unit() < Self::hit_chance(stats.3, stats.2))
            {
                let guard = self.stance().def > 0.;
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
                    * (1. - self.hero_boon(f, |b| b.ward))
                    * (1. - status_modifier(&f.enemy_status, "weaken"))
                    * if guard { 0.4 } else { 1. })
                .round()
                .max(1.);
                self.hp -= dmg;
                if let Some(drain) = rule.drain {
                    f.monster_hp = (f.monster_hp + dmg * drain).min(max_hp);
                }
                if !guard && let Some(id) = &rule.status {
                    apply_status(&mut f.player_status, id, dmg);
                }
                self.auto_eat();
            }
            return;
        }
        if f.enemy_status.contains_key("stun") {
            return;
        }
        for timer in f.move_timers.values_mut() {
            *timer -= dt;
        }
        if let Some((id, timer)) = f
            .move_timers
            .iter_mut()
            .find(|(id, t)| **t <= 0. && (id.as_str() != "steal" || f.stolen == 0))
        {
            let rule = &DATA.moves[id];
            *timer = rule.every
                * if m.id.starts_with("echo_") {
                    DATA.echoes.interval
                } else {
                    1.
                };
            f.charge = Some(Charge {
                id: id.clone(),
                left: rule.charge,
                damage: 0.,
                archer_checked: false,
            });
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
        let gold = draw.integer(m.gold) as f64
            * self.gold_multiplier()
            * if f.elite.is_some() { 4. } else { 1. };
        self.gold += f.stolen as f64;
        self.add_gold(gold);
        let home = f.kind != FightKind::Dungeon
            && DATA
                .area_of(&m.id)
                .is_some_and(|a| self.race().home.as_ref() == Some(&a.id));
        let streak = (self.hunt_streak / 25) as f64 * 0.025;
        let multiplier =
            (1. + self.modifier("loot") + streak.min(0.25) + if home { 0.1 } else { 0. })
                * if f.elite.is_some() { 2.5 } else { 1. };
        if f.elite.is_some() {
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
                self.add_item(&drop.item, draw.integer(drop.qty));
                self.record_drop(&m.id, &drop.item);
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
                self.notice = format!("Cleared {}", d.name);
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
        self.notice = if penalty > 0. {
            format!("Fell to {}. Lost {:.0} gold.", m.name, penalty)
        } else {
            format!("Fell to {}.", m.name)
        };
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

fn apply_status(status: &mut BTreeMap<String, Status>, id: &str, damage: f64) {
    if let Some(rule) = DATA.statuses.get(id) {
        let previous = status.get(id);
        let stacks = (previous.map_or(0, |s| s.stacks) + 1).min(rule.stacks.max(1));
        let power = if rule.dot > 0. {
            (damage * rule.dot).round().max(1.)
        } else {
            0.
        };
        let elapsed = previous.map_or(0., |s| s.elapsed);
        status.insert(
            id.into(),
            Status {
                left: rule.time,
                elapsed,
                power,
                stacks,
            },
        );
    }
}
fn status_modifier(status: &BTreeMap<String, Status>, id: &str) -> f64 {
    if !status.contains_key(id) {
        return 0.;
    }
    match id {
        "slow" => DATA.statuses[id].slow,
        "weaken" => DATA.statuses[id].weaken,
        _ => 0.,
    }
}
fn pulse(status: &mut BTreeMap<String, Status>, dt: f64) -> f64 {
    let mut dmg = 0.;
    status.retain(|_, fx| {
        fx.elapsed += dt.min(fx.left);
        fx.left -= dt;
        let ticks = fx.elapsed.floor();
        fx.elapsed -= ticks;
        dmg += ticks * fx.power * f64::from(fx.stacks);
        fx.left > 0.
    });
    dmg
}
