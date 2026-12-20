use crate::{
    Activity, Draw, Momentum, Player, SkillActivity,
    alerts::AlertKind,
    catalog::{Action, DATA},
    skill_category,
};

pub const TOOL_SPEED_PER_TIER: f64 = 0.05;

impl Player {
    fn active_momentum(&self, skill: &str) -> Option<&Momentum> {
        self.momentum.as_ref().filter(|m| {
            m.skill == skill && self.calendar.at - m.at <= DATA.techniques.momentum_cool
        })
    }

    pub fn momentum_status(&self, skill: &str) -> Option<(u32, i64)> {
        self.active_momentum(skill).map(|m| {
            (
                m.stacks,
                DATA.techniques
                    .momentum_cool
                    .saturating_sub(self.calendar.at.saturating_sub(m.at)),
            )
        })
    }

    pub fn momentum_bonus(&self, skill: &str) -> f64 {
        self.active_momentum(skill)
            .and_then(|m| {
                DATA.momentum
                    .get(skill)
                    .map(|rule| f64::from(m.stacks) * rule.per)
            })
            .unwrap_or(0.)
    }

    pub fn tool_tier(&self, tool: &str) -> u32 {
        self.tools
            .get(tool)
            .and_then(|id| DATA.item(id))
            .map_or(0, |i| i.tier)
    }

    pub fn action_time(&self, a: &Action) -> f64 {
        let category = skill_category(&a.skill);
        let tool = match a.skill.as_str() {
            "mining" => "pickaxe",
            "woodcutting" => "axe",
            "fishing" => "rod",
            "farming" => "sickle",
            "thieving" => "lockpick",
            _ => "",
        };
        let speed =
            1. + match category {
                "gathering" => self.room("tools") as f64 * 0.06,
                "artisan" => self.room("workshop") as f64 * 0.06,
                _ => 0.,
            } + f64::from(self.prestige_rank(&a.skill)) * DATA.prestige.speed_per_level
                + f64::from(self.prestige_legacy(&a.skill)) * DATA.prestige.legacy_speed
                + if self.blessed("diligence") { 0.1 } else { 0. }
                + if self.blessed("grace") { 0.1 } else { 0. }
                + f64::from(self.level("agility")) * 0.002
                + f64::from(self.tool_tier(tool)) * TOOL_SPEED_PER_TIER
                + self.modifier("speed")
                + self.modifier(&format!("speed.{category}"))
                + self.modifier(&format!("speed.{}", a.skill))
                + f64::from(self.mastery_level(&a.skill, &a.id)) * 0.001;
        a.time / speed
    }

    pub fn skill_gate(&self, a: &Action) -> Result<(), String> {
        if self.level(&a.skill) < a.lvl {
            return Err(format!("{} requires level {}.", a.name, a.lvl));
        }
        if a.festival
            .as_deref()
            .is_some_and(|id| !self.festival_is(id))
        {
            return Err("That festival activity is closed.".into());
        }
        if a.skill == "thieving" && self.jail_seconds() > 0. {
            return Err("You're in jail. Wait or pay a bribe.".into());
        }
        if let Some(t) = &a.tool
            && self.tool_tier(&t.r#type) < t.tier
        {
            return Err(format!("Requires a tier {} {}.", t.tier, t.r#type));
        }
        Ok(())
    }

    fn missing<'a>(&self, a: &'a Action) -> Option<&'a str> {
        a.input
            .iter()
            .find(|(id, n)| self.qty(id) < **n)
            .map(|(id, _)| id.as_str())
    }

    fn producer(&self, item: &str, depth: u8) -> Option<&'static Action> {
        if depth >= 3 {
            return None;
        }
        // Prefer the highest required skill; keep the first authored candidate on ties.
        DATA.actions
            .iter()
            .filter(|a| {
                (a.out.contains_key(item)
                    || (a.catch.as_ref().is_some_and(|c| c.contains_key(item))
                        && DATA
                            .fish
                            .get(item)
                            .is_some_and(|f| self.level("fishing") >= f.lvl)))
                    && self.skill_gate(a).is_ok()
            })
            .filter(|a| {
                a.input
                    .iter()
                    .all(|(id, n)| self.qty(id) >= *n || self.producer(id, depth + 1).is_some())
            })
            .rev()
            .max_by_key(|a| a.lvl)
    }

    pub fn action_unlocked(&self, a: &Action) -> bool {
        self.skill_gate(a).is_ok()
    }

    pub fn can_start(&self, a: &Action) -> bool {
        self.action_unlocked(a)
            && a.input.iter().all(|(id, n)| {
                self.qty(id) >= *n || (self.auto_chain && self.producer(id, 0).is_some())
            })
    }

    pub fn failure_chance(&self, a: &Action) -> f64 {
        (0.55
            - f64::from(self.level(&a.skill).saturating_sub(a.lvl)) * 0.012
            - self.modifier("thieving")
            - (f64::from(self.level("agility")) * 0.0012).min(0.12)
            - f64::from(self.tool_tier("lockpick")) * 0.015
            + if a.skill == "thieving" {
                self.heat() * DATA.thief.heat_fail
            } else {
                0.
            })
        .clamp(0.03, 0.55)
    }

    pub fn burn_chance(&self, a: &Action) -> f64 {
        if self.race().race_trait.as_deref() == Some("flame") {
            0.
        } else {
            (0.45 - f64::from(self.level(&a.skill).saturating_sub(a.lvl)) * 0.025).max(0.)
                * (1. - self.room("kitchen") as f64 * 0.3)
                * (1. - self.momentum_bonus(&a.skill))
        }
    }

    pub fn preserve_chance(&self, a: &Action) -> f64 {
        if skill_category(&a.skill) == "artisan" {
            (self.modifier("preserve") + f64::from(self.mastery_level(&a.skill, &a.id) / 25) * 0.03)
                .min(0.5)
        } else {
            0.
        }
    }

    pub fn double_chance(&self, a: &Action) -> f64 {
        self.modifier("double")
            + self.modifier(&format!("double.{}", skill_category(&a.skill)))
            + self.modifier(&format!("double.{}", a.skill))
            + f64::from(self.mastery_level(&a.skill, &a.id)) * 0.002
    }

    pub fn action_output(&self, a: &Action, amount: u64) -> u64 {
        if a.rune_mult {
            amount * (1 + u64::from(self.level(&a.skill).saturating_sub(a.lvl) / 12))
        } else {
            amount
        }
    }

    pub fn quality_chances(&self, a: &Action) -> [f64; 3] {
        let mastery = f64::from(self.mastery_level(&a.skill, &a.id));
        let quality = 1. + self.modifier("quality");
        [
            ((0.12 + mastery * 0.0035) * quality).min(0.6),
            ((0.02 + mastery * 0.0022) * quality).min(0.3),
            if mastery >= 50. {
                ((0.002 + (mastery - 50.) * 0.0025) * quality).min(0.2)
            } else {
                0.
            },
        ]
    }

    pub(crate) fn start_skill(&mut self, skill: String, action: String) -> Result<(), String> {
        if matches!(&self.activity, Some(Activity::Skill(active)) if active.skill == skill && active.action == action)
        {
            self.activity = None;
            return Ok(());
        }
        let a = DATA
            .action(&skill, &action)
            .ok_or("That action doesn't exist.")?;
        self.skill_gate(a)?;
        if !self.can_start(a) {
            return Err("Not enough materials.".into());
        }
        self.activity = Some(Activity::Skill(SkillActivity {
            skill,
            action,
            progress: 0.,
            done: 0,
            limit: None,
            parent: None,
            no_chain: false,
        }));
        Ok(())
    }

    pub(crate) fn next_queued(&mut self) {
        while let Some(entry) = self.queue.pop_front() {
            if DATA
                .action(&entry.skill, &entry.action)
                .is_some_and(|a| self.can_start(a))
            {
                self.activity = Some(Activity::Skill(SkillActivity {
                    skill: entry.skill,
                    action: entry.action,
                    limit: Some(entry.count),
                    done: 0,
                    progress: 0.,
                    parent: None,
                    no_chain: false,
                }));
                return;
            }
            if let Some(action) = DATA.action(&entry.skill, &entry.action) {
                self.alert(
                    AlertKind::Warning,
                    "hourglass",
                    format!("Skipped {}: not ready.", action.name),
                );
            }
        }
        self.activity = None;
    }

    pub(crate) fn advance_skill(
        &mut self,
        mut act: SkillActivity,
        seconds: f64,
        draw: &mut impl Draw,
    ) {
        let Some(a) = DATA.action(&act.skill, &act.action) else {
            return;
        };
        let duration = self.action_time(a);
        act.progress += seconds;
        while act.progress >= duration {
            if self.skill_gate(a).is_err() || self.missing(a).is_some() {
                if self.skill_gate(a).is_ok()
                    && self.auto_chain
                    && !act.no_chain
                    && let Some(item) = self.missing(a)
                {
                    let mut depth = 0;
                    let mut p = act.parent.as_deref();
                    while let Some(parent) = p {
                        depth += 1;
                        p = parent.parent.as_deref();
                    }
                    if let Some(producer) = self.producer(item, depth) {
                        let need = a.input[item]
                            .saturating_mul(u64::from(
                                act.limit.map_or(10, |max| max.saturating_sub(act.done)),
                            ))
                            .saturating_sub(self.qty(item));
                        let per = producer.out.get(item).map_or_else(
                            || self.fish_chance(producer, item).max(0.05),
                            |n| *n as f64,
                        );
                        act.progress = 0.;
                        self.activity = Some(Activity::Skill(SkillActivity {
                            skill: producer.skill.clone(),
                            action: producer.id.clone(),
                            progress: 0.,
                            done: 0,
                            limit: Some(((need as f64 / per).ceil() as u32).max(1)),
                            parent: Some(Box::new(act)),
                            no_chain: false,
                        }));
                        return;
                    }
                }
                if let Some(mut parent) = act.parent {
                    parent.no_chain = act.done == 0;
                    self.activity = Some(Activity::Skill(*parent));
                } else {
                    let reason = self
                        .skill_gate(a)
                        .err()
                        .unwrap_or_else(|| "Out of materials.".into());
                    self.report_interruption(&a.icon, reason);
                    self.next_queued();
                }
                return;
            }
            act.progress -= duration;
            self.complete_skill(a, &mut act, draw);
            if a.skill == "thieving" && self.jail_seconds() > 0. {
                self.hp = self.hp.max(1.);
                return;
            }
            if let Some(max) = act.limit {
                act.done += 1;
                if act.done >= max {
                    if let Some(parent) = act.parent {
                        self.activity = Some(Activity::Skill(*parent));
                    } else {
                        self.next_queued();
                        if self.activity.is_none() {
                            self.alert(AlertKind::Important, "hourglass", "Action queue complete.");
                        }
                    }
                    return;
                }
            }
            if self.hp <= 0. {
                self.hp = 1.;
                self.report_interruption(&a.icon, "You fainted while thieving.");
                return;
            }
        }
        self.activity = Some(Activity::Skill(act));
    }

    pub(crate) fn fish_weights_at<'a>(
        &self,
        a: &'a Action,
        level: u32,
        bait_power: f64,
    ) -> Vec<(&'a str, f64)> {
        let Some(fish) = &a.catch else {
            return Vec::new();
        };
        let mut rows: Vec<_> = fish.iter().collect();
        rows.sort_by_key(|(id, _)| DATA.fish[*id].lvl);
        let shift = bait_power
            + f64::from(self.mastery_level("fishing", &a.id)) * DATA.fishing.mastery_luck
            + self.modifier("fishLuck");
        let fallback = rows[0];
        rows.retain(|(id, _)| level >= DATA.fish[*id].lvl);
        if rows.is_empty() {
            rows.push(fallback);
        }
        rows.into_iter()
            .enumerate()
            .map(|(i, (id, w))| (id.as_str(), w * (1. + shift * i as f64)))
            .collect()
    }

    pub(crate) fn roll_fish<'a>(
        &self,
        a: &'a Action,
        level: u32,
        bait_power: f64,
        draw: &mut impl Draw,
    ) -> Option<&'a str> {
        let table = self.fish_weights_at(a, level, bait_power);
        let total = table.iter().map(|(_, w)| *w).sum::<f64>();
        let mut roll = draw.unit();
        table
            .iter()
            .find(|(_, w)| {
                roll -= w / total;
                roll < 0.
            })
            .or_else(|| table.last())
            .map(|row| row.0)
    }

    fn fish_chance(&self, a: &Action, item: &str) -> f64 {
        let weights = self.fish_weights_at(
            a,
            self.level("fishing"),
            self.active_bait().map_or(0., |b| b.power),
        );
        let sum: f64 = weights.iter().map(|(_, w)| *w).sum();
        weights
            .iter()
            .find(|(id, _)| *id == item)
            .map_or(0., |(_, w)| w / sum)
    }

    fn complete_skill(&mut self, a: &Action, act: &mut SkillActivity, draw: &mut impl Draw) {
        let preserve = self.preserve_chance(a);
        if !a.input.is_empty() && draw.unit() >= preserve {
            for (id, n) in &a.input {
                self.remove_item(id, *n);
            }
        }
        self.stats.actions += 1;
        if let Some(rule) = DATA.momentum.get(&a.skill) {
            let stack = self
                .active_momentum(&a.skill)
                .map_or(1, |m| (m.stacks + 1).min(rule.max));
            self.momentum = Some(Momentum {
                skill: a.skill.clone(),
                stacks: stack,
                at: self.calendar.at,
            });
        }
        let gained = (5. + a.time * 2.) * (1. + self.modifier("mastery"));
        let before_mastery = (self.alerts.recording() || self.alerts.recording_moments())
            .then(|| self.mastery_level(&a.skill, &a.id));
        *self
            .mastery
            .entry(format!("{}/{}", a.skill, a.id))
            .or_default() += gained;
        if let Some(before) = before_mastery {
            let after = self.mastery_level(&a.skill, &a.id);
            if after > before && after.is_multiple_of(10) {
                let text = format!("{} reached mastery {after}.", a.name);
                self.record_moment(
                    crate::recap::MomentKind::Success,
                    "laurels-trophy",
                    &text,
                    crate::recap::MomentFold::Latest(format!("{}/{}", a.skill, a.id)),
                );
                self.alert(AlertKind::Detail, &a.icon, text);
            }
        }
        self.roll_pet(|s| s.skill.as_ref() == Some(&a.skill), a.time / 3., draw);
        self.festival_action(a.time, draw);
        self.participate_omen(Some(a.time), None, draw);
        let level = self.level(&a.skill);
        if let Some(fail) = &a.fail {
            if draw.unit() < self.failure_chance(a) {
                self.hp -= draw.integer(fail.dmg) as f64;
                act.progress -= 2.;
                self.auto_eat();
                self.notice = "Caught and stunned.".into();
                if a.skill == "thieving" {
                    self.thief_fail(draw);
                }
                return;
            }
        }
        if a.burn
            && self.race().race_trait.as_deref() != Some("flame")
            && draw.unit() < self.burn_chance(a)
        {
            self.add_item("burnt_food", 1);
            self.stats.burnt += 1;
            self.momentum = None;
            self.notice = "The food burned.".into();
            return;
        }
        let double = if draw.unit() < self.double_chance(a) {
            2
        } else {
            1
        };
        let mut xp = a.xp;
        if a.catch.is_some() {
            let bait = self.active_bait();
            let fish = self
                .roll_fish(a, level, bait.map_or(0., |b| b.power), draw)
                .expect("fishing action has catches");
            if let Some(bait) = bait {
                self.remove_item(&bait.id, 1);
            }
            self.add_item(fish, double);
            xp = DATA.fish[fish].xp;
            self.stats.fish += double;
            self.festival_fish(fish);
            self.record_fish(fish, &a.id, double);
            self.notice = format!("Caught {} × {}", double, DATA.label(fish));
        }
        for (id, amount) in &a.out {
            let n = self.action_output(a, *amount) * double;
            if a.quality {
                for _ in 0..n {
                    let [fine, superior, master] = self.quality_chances(a);
                    let roll = draw.unit();
                    let q = if roll < master {
                        3
                    } else if roll < master + superior {
                        2
                    } else if roll < master + superior + fine {
                        1
                    } else {
                        0
                    };
                    let variant = if q > 0 {
                        self.stats.crafted_quality[q - 1] += 1;
                        format!("{id}_q{q}")
                    } else {
                        id.clone()
                    };
                    self.add_item(&variant, 1);
                    if q == 3 {
                        let text = format!("Masterwork: {}.", DATA.label(&variant));
                        self.record_moment(
                            crate::recap::MomentKind::Rare,
                            "anvil-impact",
                            &text,
                            crate::recap::MomentFold::Repeat,
                        );
                    }
                    self.notice = format!("Made {}", DATA.label(&variant));
                }
            } else {
                self.add_item(id, n);
                self.notice = format!("+{} × {}", n, DATA.label(id));
            }
        }
        if let Some(gold) = a.gold {
            self.add_gold((draw.integer(gold) * double) as f64 * self.gold_multiplier());
        }
        for extra in &a.extra {
            // The original checks the casket bonus after spending bait: the last lure
            // improves the fish roll, but doesn't improve the casket on that same cast.
            let casket = if a.catch.is_some() && extra.item == "casket" {
                self.active_bait().and_then(|b| b.casket).unwrap_or(1.)
            } else {
                1.
            };
            if draw.unit() < extra.chance * (1. + self.modifier("loot")) * casket {
                let n = draw.integer(extra.qty);
                self.add_item(&extra.item, n);
                if extra.chance < 0.02 {
                    self.rare_find(&extra.item, n);
                }
            }
        }
        self.roll_mythic("skill", &a.skill, a.time / 3., draw);
        if a.skill == "mining" && !a.out.is_empty() {
            let rule = &DATA.techniques.vein;
            if self.vein > 0 {
                for id in a.out.keys() {
                    self.add_item(id, rule.extra * double);
                }
                self.vein -= 1;
            } else if draw.unit() < rule.chance * (1. + self.modifier("loot")) {
                self.vein = rule.swings;
            }
        } else if a.skill == "woodcutting" && !a.out.is_empty() {
            let rule = &DATA.techniques.fell;
            let cuts = self.fell.entry(a.id.clone()).or_default();
            *cuts += 1;
            if *cuts == rule.cuts {
                *cuts = 0;
                for id in a.out.keys() {
                    self.add_item(id, rule.logs);
                }
                xp += a.xp * rule.xp;
            }
        } else if a.skill == "herblore"
            && !a.out.is_empty()
            && draw.unit() < self.momentum_bonus("herblore")
        {
            for (id, n) in &a.out {
                self.add_item(id, *n);
            }
        } else if a.skill == "firemaking" {
            let t = self.calendar.at;
            self.bonfire_until =
                (t + DATA.bonfire.cap).min(t.max(self.bonfire_until) + DATA.bonfire.per_log);
        } else if a.skill == "runecrafting" {
            for (id, n) in &a.out {
                if self.calendar.resonates(id) {
                    let made = self.action_output(a, *n) * double;
                    self.add_item(
                        id,
                        (made as f64 * DATA.techniques.resonance_bonus)
                            .round()
                            .max(1.) as u64,
                    );
                }
            }
        }
        self.add_xp(&a.skill, xp, true);
        if a.skill == "thieving" {
            self.thief_success(&a.id, draw);
        }
    }

    pub(crate) fn plant(&mut self, i: usize, id: &str) -> Result<(), String> {
        let c = DATA
            .crops
            .get(id)
            .filter(|c| self.level("farming") >= c.lvl)
            .ok_or("That crop isn't available.")?;
        if self.plots.get(i).is_none_or(Option::is_some) {
            return Err("Choose an empty plot.".into());
        }
        let seed = format!("{id}_seed");
        if self.qty(&seed) == 0 {
            return Err("No seeds for that crop.".into());
        }
        self.remove_item(&seed, 1);
        let remaining = c.grow
            / (1.
                + self.modifier("farmSpeed")
                + f64::from(self.mastery_level("farming", id)) * 0.001
                + f64::from(self.tool_tier("sickle")) * 0.05
                + self.well_speed());
        self.plots[i] = Some(crate::Plot {
            crop: id.into(),
            remaining,
            total: remaining,
            rolled: false,
            event: None,
            soil: 0,
        });
        Ok(())
    }

    pub(crate) fn harvest(&mut self, i: usize, draw: &mut impl Draw) -> Result<(), String> {
        if self
            .plots
            .get(i)
            .and_then(Option::as_ref)
            .is_none_or(|p| p.remaining > 0.)
        {
            return Err("That plot isn't ready.".into());
        }
        let p = self.plots[i].take().expect("ready plot");
        let c = &DATA.crops[&p.crop];
        let base = draw.integer(c.r#yield)
            + (self.modifier("farmYield").floor().max(0.) as u64)
            + u64::from(self.mastery_level("farming", &p.crop) / 20 + self.tool_tier("sickle") / 2);
        let mut n = self.crop_yield(&p, base);
        if p.event.as_deref() == Some("bountiful") {
            self.stats.bountiful += 1;
        }
        if draw.unit()
            < self.modifier("double")
                + self.modifier("double.farming")
                + self.modifier("double.gathering")
                + f64::from(self.mastery_level("farming", &p.crop)) * 0.002
        {
            n *= 2;
        }
        self.add_item(&p.crop, n);
        if let Some(hybrid) = self.try_cross(i, &p.crop, draw) {
            self.announce_moment(
                crate::recap::MomentKind::Rare,
                "plant-seed",
                format!("Discovered {} seeds.", DATA.label(&hybrid.id)),
            );
        }
        self.festival_harvest(&p, n, draw);
        self.add_xp("farming", c.harvest_xp, true);
        *self
            .mastery
            .entry(format!("farming/{}", p.crop))
            .or_default() += (10. + c.grow / 30.) * (1. + self.modifier("mastery"));
        self.stats.harvests += 1;
        if draw.unit() < 0.04 * (1. + self.modifier("loot")) {
            self.add_item("seed_pouch", 1);
        }
        self.roll_pet(|s| s.skill.as_deref() == Some("farming"), 1., draw);
        self.roll_mythic("skill", "farming", 4., draw);
        self.participate_omen(Some(3.), None, draw);
        if self.auto_farm {
            let _ = self.plant(i, &p.crop);
        }
        Ok(())
    }

    pub(crate) fn update_farm(&mut self, seconds: f64, draw: &mut impl Draw) {
        for i in 0..self.plots.len() {
            let Some(p) = self.plots[i].as_mut() else {
                continue;
            };
            p.remaining = (p.remaining - seconds).max(0.);
            let roll = !p.rolled && p.remaining <= p.total / 2.;
            let harvest = p.remaining == 0. && self.auto_farm;
            if roll {
                self.plot_event(i, draw);
            }
            if harvest {
                let _ = self.harvest(i, draw);
            }
        }
    }
}
