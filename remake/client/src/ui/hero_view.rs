use super::{
    game::{chip, game_button, meter},
    recap_view::duration,
    *,
};
use crabgame_engine::{
    Activity,
    catalog::{DATA, GearSlot},
};

pub(super) fn attributes(p: &Player, cx: &Context<GameShell>) -> Div {
    let (progress, remaining) = p.hero_level_progress();
    let points = p.attribute_points();
    let cost = p.hero_respec_cost();
    column()
        .child(panel()
            .child(row().justify_between()
                .child(column().gap_1().child(heading("Hero level"))
                    .child(div().text_3xl().child(format!("{} / 100", p.hero_level()))))
                .child(column().gap_1().items_end()
                    .child(balance("attribute-balance", format!("{points} attribute points available")))
                    .child(balance("talent-balance", format!("{} talent points available", p.talent_points())))))
            .child(meter(progress, GOLD))
            .child(row().justify_between()
                .child(label(format!("{:.0} hero XP", p.hero_xp)))
                .child(label(remaining.map_or_else(|| "Maximum level".into(),
                    |xp| format!("{:.0} XP to level {}", xp.ceil(), p.hero_level() + 1)))))
            .child(label("Each level grants 3 attribute points. Every second level grants a talent point.")))
        .child(row().items_start().gap_3().children(DATA.attributes.iter().map(|attribute| {
            let allocated = p.attrs.get(&attribute.id).copied().unwrap_or(0);
            let value = p.attribute(&attribute.id);
            let tint = color(&attribute.color);
            panel().w(px(312.)).max_w_full()
                .child(row().justify_between()
                    .child(row().child(icon(&attribute.icon, tint, 34.)).child(heading(attribute.name.clone())).child(label(attribute.short.clone())))
                    .child(div().text_2xl().text_color(rgb(tint)).child(format!("{value:.0}"))))
                .child(label(attribute.desc.clone()))
                .child(column().gap_1().children(attribute.mods.iter().map(|(key, per)| {
                    label(modifier_text(key, per * value))
                })))
                .child(row().justify_between()
                    .child(label(format!("Base {:.0} · {allocated} spent", value - f64::from(allocated))))
                    .child(row().children([1, 5].map(|n| game_button(
                        cx, format!("allocate-{}-{n}", attribute.id), format!("+{n}"),
                        points >= n, false, Command::Allocate { id: attribute.id.clone(), points: n },
                    ).aria_label(format!("Add {n} to {}", attribute.name))))))
        })))
        .child(row().justify_end().child(button(
            cx, "hero-respec", format!("Reset points · {cost} gold"), true, false,
            move |ui, _, cx| ui.confirm_town(
                "Reset attributes and talents?".into(),
                format!("Spend {cost} gold to refund all spent attribute and talent points. Hero level and XP are kept."),
                Command::RespecHero { expected_cost: cost }, cx,
            ),
        )))
}

pub(super) fn talents(p: &Player, cx: &Context<GameShell>) -> Div {
    let groups = [
        (
            format!("{} talents", p.role().name),
            color(&p.role().color),
            Some((&p.profile.role, true)),
        ),
        (
            format!("{} talents", p.race().name),
            color(&p.race().color),
            Some((&p.profile.race, false)),
        ),
        ("General talents".into(), GOLD, None),
    ];
    column()
        .child(
            row()
                .justify_between()
                .child(label(
                    "Earn a talent point every two hero levels. Learn talents to grow stronger.",
                ))
                .child(balance(
                    "talent-balance",
                    format!("{} talent points available", p.talent_points()),
                )),
        )
        .children(groups.into_iter().map(|(name, tint, filter)| {
            column().child(heading(name)).child(
                row().items_start().gap_3().children(
                    DATA.talents
                        .iter()
                        .filter(|t| match filter {
                            Some((id, true)) => t.role.as_ref() == Some(id),
                            Some((id, false)) => t.race.as_ref() == Some(id),
                            None => t.role.is_none() && t.race.is_none(),
                        })
                        .map(|t| {
                            let rank = p.talents.get(&t.id).copied().unwrap_or(0);
                            let locked = p.hero_level() < t.lvl;
                            let effect = if rank == 0 {
                                format!("{} per rank", t.desc)
                            } else {
                                t.rank_descriptions
                                    .get(rank as usize - 1)
                                    .unwrap_or(&t.desc)
                                    .clone()
                            };
                            panel()
                                .w(px(290.))
                                .max_w_full()
                                .border_color(rgb(if rank > 0 { tint } else { BORDER }))
                                .child(row().flex_nowrap().child(icon(&t.icon, tint, 32.)).child(
                                    column().gap_1().child(t.name.clone()).child(label(effect)),
                                ))
                                .child(row().gap_1().children((0..t.max).map(|i| {
                                    div().flex_1().h(px(5.)).rounded_full().bg(rgb(if i < rank {
                                        tint
                                    } else {
                                        BORDER
                                    }))
                                })))
                                .child(
                                    row()
                                        .justify_between()
                                        .child(label(if locked {
                                            format!("Requires hero level {}", t.lvl)
                                        } else {
                                            format!("Rank {rank} / {}", t.max)
                                        }))
                                        .child(
                                            game_button(
                                                cx,
                                                format!("talent-{}", t.id),
                                                if rank >= t.max { "Maxed" } else { "Learn" },
                                                p.can_learn_talent(t),
                                                false,
                                                Command::LearnTalent { id: t.id.clone() },
                                            )
                                            .aria_label(format!("Learn {}", t.name)),
                                        ),
                                )
                        }),
                ),
            )
        }))
}

pub(super) fn gear(p: &Player, cx: &Context<GameShell>, tool: bool) -> Div {
    let slots = if tool {
        &DATA.hero_gear.tools
    } else {
        &DATA.hero_gear.equipment
    };
    let rows = slots.chunks(if tool { 1 } else { 2 });
    column().gap_2().children(rows.map(|slots| {
        row()
            .flex_nowrap()
            .items_stretch()
            .children(slots.iter().map(|slot| gear_slot(p, cx, slot, tool)))
    }))
}

fn gear_slot(p: &Player, cx: &Context<GameShell>, slot: &GearSlot, tool: bool) -> Div {
    let worn = if tool { &p.tools } else { &p.equipment };
    let item = worn
        .get(&slot.id)
        .and_then(|id| DATA.item(id).map(|item| (id, item)));
    let title = if tool && item.is_some() {
        format!("{} · Tier {}", slot.name, p.tool_tier(&slot.id))
    } else {
        slot.name.clone()
    };
    let gesture = |text: String, glyph: &str, tint| {
        row()
            .flex_nowrap()
            .w_full()
            .child(icon(glyph, tint, 28.))
            .child(
                column()
                    .min_w_0()
                    .gap_0()
                    .child(label(title.clone()).text_xs())
                    .child(div().text_sm().child(text)),
            )
    };
    let state = if let Some((id, it)) = item {
        let enchant = p.enchant_level(&slot.id);
        let summary = if it.stack_equip {
            format!("{} ×{}", it.name, p.qty(id))
        } else if !tool && enchant > 0 {
            format!("{} +{enchant}", it.name)
        } else {
            it.name.clone()
        };
        let mut detail = format!("Return {} to your inventory.", it.name);
        if it.stack_equip {
            detail = format!(
                "Stop using {}. Your supply stays in your inventory.",
                it.name
            );
        }
        if tool {
            if let Some(action) = p.action_using_tool(&slot.id) {
                detail.push_str(&format!(" This will stop {}.", action.name));
            }
        } else {
            if matches!(&p.activity, Some(Activity::Combat(_))) {
                detail.push_str(" This changes your bonuses in the current fight.");
            }
            for set in &DATA.sets {
                let base = it.base.as_deref().unwrap_or(id);
                if set.pieces.iter().any(|piece| piece == base)
                    && set
                        .bonuses
                        .iter()
                        .any(|bonus| bonus.n == p.worn_set_pieces(set))
                {
                    detail.push_str(&format!(" You will lose a {} set bonus.", set.name));
                }
            }
        }
        let command = Command::UnequipReviewed {
            slot: slot.id.clone(),
            tool,
            expected: id.to_string(),
        };
        let review = format!("Unequip {}?", slot.name);
        button(
            cx,
            format!("hero-slot-{}", slot.id),
            "",
            true,
            false,
            move |ui, _, cx| ui.confirm_town(review.clone(), detail.clone(), command.clone(), cx),
        )
        .w_full()
        .p_2()
        .aria_label(format!("Unequip {}: {}", slot.name, it.name))
        .child(gesture(
            summary,
            &it.icon,
            it.tint.as_deref().map_or(GOLD, color),
        ))
    } else {
        div()
            .id(SharedString::from(format!("hero-slot-{}", slot.id)))
            .w_full()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(INSET))
            .child(gesture(
                if tool { "No tool" } else { "Empty" }.into(),
                &slot.icon,
                MUTED,
            ))
    };
    div().flex_1().min_w_0().child(state)
}

pub(super) fn combat_stats(p: &Player) -> Div {
    let f = p.combat_estimate();
    let stance = DATA
        .styles
        .iter()
        .find(|s| s.id == p.style)
        .unwrap_or(&DATA.styles[0]);
    let pct = |value: f64| format!("{:.1}%", value * 100.);
    panel()
        .child(
            row()
                .child(icon("crossed-swords", GOLD, 23.))
                .child(heading("Combat power")),
        )
        .child(
            row()
                .child(
                    div()
                        .text_3xl()
                        .text_color(rgb(GOLD))
                        .child(format!("{:.0}", f.power)),
                )
                .child(label(stance.name.clone())),
        )
        .child(heading("Offence"))
        .children(
            [
                ("Damage per second", format!("{:.2}", f.dps)),
                ("Max hit", format!("{:.0}", f.max_hit)),
                ("Average hit", format!("{:.2}", f.avg_hit)),
                ("Attack interval", format!("{:.2} s", f.speed)),
                ("Accuracy", pct(f.accuracy)),
                (
                    "Critical hit",
                    format!("{} · ×{:.2}", pct(f.crit), f.crit_mult),
                ),
                ("Accuracy roll", format!("{:.0}", f.accuracy_roll)),
            ]
            .map(|(name, value)| kv(name, value)),
        )
        .child(heading("Defence"))
        .children(
            [
                ("Max hitpoints", format!("{:.0}", f.max_hp)),
                ("Defence roll", format!("{:.0}", f.defense_roll)),
                ("Chance to be hit", pct(f.hit_taken)),
                ("Damage reduction", pct(f.reduction)),
                ("Dodge", pct(f.dodge)),
                (
                    "Block",
                    if f.block > 0. {
                        pct(f.block)
                    } else {
                        "—".into()
                    },
                ),
                ("Damage taken per second", format!("{:.2}", f.taken_per_sec)),
            ]
            .map(|(name, value)| kv(name, value)),
        )
        .child(label(format!(
            "Estimates against a same-level opponent (combat level {}).",
            p.combat_level()
        )))
}

pub(super) fn gear_bonuses(p: &Player) -> Div {
    panel()
        .child(
            row()
                .child(icon("checked-shield", GOLD, 23.))
                .child(heading("Gear bonuses")),
        )
        .children(DATA.hero_gear.stat_labels.iter().map(|(key, name)| {
            kv(
                name,
                if key == "mDmg" {
                    format!("{:+.0}%", p.gear(key) * 100.)
                } else {
                    format!("{:+.0}", p.gear(key))
                },
            )
        }))
        .children(DATA.sets.iter().filter_map(|set| {
            let count = p.worn_set_pieces(set);
            set.bonuses.first().filter(|bonus| count >= bonus.n)?;
            Some(
                column()
                    .gap_1()
                    .child(heading(format!("{} · {count} pieces", set.name)))
                    .children(set.bonuses.iter().map(|bonus| {
                        label(format!(
                            "{} pieces: {}",
                            bonus.n,
                            bonus
                                .mods
                                .iter()
                                .map(|(k, v)| modifier_text(k, *v))
                                .collect::<Vec<_>>()
                                .join(" · ")
                        ))
                        .text_color(rgb(if count >= bonus.n {
                            GOLD
                        } else {
                            MUTED
                        }))
                    })),
            )
        }))
}

pub(super) fn active_effects(p: &Player) -> Option<Div> {
    let mut effects = Vec::new();
    let timed = |name: &str, left| format!("{name} · {}", duration(left));
    for blessing in &DATA.church.blessings {
        if let Some(left) = p
            .estate
            .blessings
            .get(&blessing.id)
            .filter(|left| **left > 0.)
        {
            effects.push(timed(&blessing.name, *left));
        }
    }
    if let Some(potion) = &p.estate.potion {
        effects.push(timed(DATA.label(&potion.id), potion.remaining));
    }
    if let Some((boon, active)) = p.active_boon().zip(p.omens.boon.as_ref()) {
        effects.push(timed(&boon.name, active.left));
    }
    if let Some((omen, active)) = p.active_omen().zip(p.omens.event.as_ref()) {
        effects.push(timed(&omen.name, active.left));
    }
    if let Some(drink) = &p.tavern.drink
        && let Some(rule) = DATA.tavern.drinks.iter().find(|rule| rule.id == drink.id)
    {
        effects.push(timed(&rule.name, drink.remaining));
    }
    if let Some(prayer) = DATA
        .church
        .prayers
        .iter()
        .find(|prayer| Some(&prayer.id) == p.estate.prayer.as_ref())
    {
        effects.push(format!("{} · In combat", prayer.name));
    }
    if p.estate.elixir > 0. {
        effects.push(timed("Elixir", p.estate.elixir));
    }
    if p.estate.grace > 0 {
        effects.push(format!(
            "Grace · +{:.0}% action speed",
            p.estate.grace as f64 * DATA.church.grace_speed * 100.
        ));
    }
    (!effects.is_empty()).then(|| {
        panel().child(heading("Active effects")).child(
            row().children(
                effects
                    .into_iter()
                    .map(|effect| chip().child(label(effect))),
            ),
        )
    })
}

pub(super) fn chronicle(p: &Player) -> Div {
    let diary: Vec<_> = p.alerts.entries().collect();
    let diary = panel()
        .child(heading("Diary"))
        .children(diary.is_empty().then(|| label("Nothing to record yet.")))
        .children(diary.into_iter().rev().take(20).map(|e| {
            row()
                .items_start()
                .child(icon(&e.icon, GOLD, 16.))
                .child(label(e.text.clone()).flex_1())
        }));
    let s = &p.stats;
    let chronicle = panel().child(heading("Chronicle")).children(
        [
            ("Play time", duration(s.seconds)),
            ("Actions", s.actions.to_string()),
            ("Harvests", s.harvests.to_string()),
            ("Kills", s.kills.to_string()),
            ("Deaths", s.deaths.to_string()),
            ("Gold earned", s.earned.to_string()),
            (
                "Quests completed",
                p.quests
                    .values()
                    .filter(|quest| quest.done)
                    .count()
                    .to_string(),
            ),
            ("Best tower floor", p.tower.best.to_string()),
            (
                "Highest mastery",
                DATA.actions
                    .iter()
                    .map(|a| p.mastery_level(&a.skill, &a.id))
                    .max()
                    .unwrap_or(1)
                    .to_string(),
            ),
            (
                "Offline progress cap",
                format!("{:.1} h", p.offline_seconds() / 3600.),
            ),
        ]
        .map(|(name, value)| kv(name, value)),
    );
    row()
        .items_start()
        .child(div().min_w(px(230.)).flex_1().child(diary))
        .child(div().min_w(px(230.)).flex_1().child(chronicle))
}

fn kv(name: impl Into<SharedString>, value: String) -> Div {
    row()
        .justify_between()
        .child(label(name))
        .child(div().text_sm().child(value))
}

fn balance(id: &'static str, text: String) -> Stateful<Div> {
    chip()
        .id(id)
        .role(Role::Status)
        .aria_label(text.clone())
        .child(text)
}

fn modifier_text(key: &str, v: f64) -> String {
    if key == "maxHp" {
        return format!("{v:+} max HP");
    }
    let name = match key {
        "meleeDmg" => "Melee damage",
        "meleeAcc" => "Melee accuracy",
        "rangedDmg" => "Ranged damage",
        "rangedAcc" => "Ranged accuracy",
        "magicDmg" => "Magic damage",
        "magicAcc" => "Magic accuracy",
        "atkSpeed" => "Attack speed",
        "crit" => "Critical chance",
        "thieving" => "Thieving success",
        "runeSave" => "Rune saving",
        "heal" => "Food healing",
        "defense" => "Defence",
        "reduction" => "Damage reduction",
        "xp" => "Skill XP",
        "mastery" => "Mastery XP",
        "double" => "Double products",
        "loot" => "Loot chance",
        "gold" => "Gold",
        "eliteChance" => "Elite chance",
        "fishLuck" => "Finer fish chance",
        name => name,
    };
    if let Some((kind, skill)) = key.split_once('.')
        && let Some(skill) = DATA.skill(skill)
    {
        return format!(
            "{:+.2}% {} {}",
            v * 100.,
            skill.name,
            if kind == "speed" { "speed" } else { "XP" }
        );
    }
    format!("{:+.2}% {name}", v * 100.)
}
