use super::{
    game::{game_button, meter, nav},
    *,
};
use crabgame_engine::{
    Activity, FightKind,
    catalog::{DATA, Mods},
    hunt_board::monster_level,
    lodge::{CraftOffer, LodgeCommand, Loot},
};

impl GameShell {
    pub(super) fn bounty_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let h = &p.lodge;
        column()
            .child(row().justify_between().child(heading("Wanted")).child(label(format!("Next board refresh: {}", time(h.next_poster - p.calendar.at)))))
            .child(label("Hunt creatures of the same kind to find their lair. The first of each name earns a lasting trophy."))
            .children(h.posters.is_empty().then(|| panel().child(label("No posters right now."))))
            .child(row().items_start().children(h.posters.iter().filter_map(|poster| {
                let monster = DATA.monster(&poster.monster)?;
                let area = DATA.area_of(&monster.id)?;
                let reward = p.bounty_reward(poster);
                let id = poster.id;
                let target = id.to_string();
                let active = matches!(&p.activity, Some(Activity::Combat(f)) if f.kind == FightKind::Bounty && f.target == target);
                let tone = [GOLD, 0xe07a5f, 0xe0554b][poster.stars - 1];
                let needed = p.poster_tracks(poster);
                Some(panel().id(("wanted-poster", id as usize)).w(px(248.)).child(row().child(icon(&monster.icon, tone, 49.))
                    .child(column().flex_1().child(label("★".repeat(poster.stars))).child(heading(p.bounty_name(poster)))))
                    .child(label(format!("{} · Combat level {}", area.name, monster_level(monster))))
                    .child(row().children(DATA.lodge.traits.iter().filter(|t| poster.traits.contains(&t.id)).map(|t| {
                        row().child(icon(&t.icon, tone, 16.)).child(label(format!("{} · {}", t.name, t.desc)))
                    })))
                    .child(label(format!("+{} points · {:.0} gold · {:.0} base Slayer XP", reward.points, reward.gold, reward.xp)))
                    .children((!h.trophies.contains(&poster.epithet)).then(|| label("New trophy")))
                    .child(label(if poster.found { "Lair found".into() } else { format!("Tracks: {} / {needed}", poster.tracks) }))
                    .children((!poster.found).then(|| meter(poster.tracks as f64 / needed as f64, tone)))
                    .child(if poster.found {
                        game_button(cx, format!("bounty-{id}"), if active { "Retreat".into() } else if !p.bounty_open(poster) {
                            format!("Try again in {}", time(poster.retry_at - p.calendar.at))
                        } else { "Face it".into() }, active || p.bounty_open(poster), active,
                            if active { Command::Stop } else { Command::StartCombat { kind: FightKind::Bounty, target } })
                    } else {
                        game_button(cx, format!("bounty-track-{id}"), "Follow the tracks", true, false,
                            Command::StartCombat { kind: FightKind::Area, target: monster.id.clone() })
                    })
                    .child(label(format!("Leaves the board in {}", time(poster.until - p.calendar.at)))))
            })))
            .children(self.lodge_arena(p, FightKind::Bounty))
            .child(heading(format!("Trophy room · {}/{}", h.trophies.len(), DATA.lodge.epithets.len())))
            .child(row().children(DATA.lodge.epithets.iter().map(|e| {
                let owned = h.trophies.contains(&e.id);
                panel().w(px(173.)).child(row().child(icon(if owned { "trophy" } else { "padlock" }, if owned { GOLD } else { MUTED }, 20.))
                    .child(if owned { e.name.clone() } else { "???".into() })).child(label(effects(&e.mods)))
            })))
    }
    pub(super) fn roamer_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let (Some(b), Some(info)) = (p.lodge.beast.as_ref(), p.beast_info()) else {
            return panel()
                .child(heading("Roaming beast"))
                .child(label("Waiting for the latest tracks."));
        };
        let tone = color(&info.color);
        let active = matches!(&p.activity, Some(Activity::Combat(f)) if f.kind == FightKind::Beast);
        let found = p.beast_found();
        let tracks = b.tracks.get(&p.beast_leg()).copied().unwrap_or(0);
        let needed = p.beast_tracks_needed();
        panel()
            .child(
                row().child(icon(&info.icon, tone, 67.)).child(
                    column()
                        .flex_1()
                        .child(label("Roaming beast of the week"))
                        .child(heading(info.name.clone()))
                        .child(label(info.desc.clone())),
                ),
            )
            .child(meter(b.hp / b.max, 0xe0554b))
            .child(label(format!(
                "{:.0} / {:.0} HP · Wounds stay all week",
                b.hp, b.max
            )))
            .child(
                row()
                    .children(DATA.lodge.roam_tiers.iter().enumerate().map(|(i, t)| {
                        tier_card(&format!("{:.0}%", t.at * 100.), &t.loot, i < b.tiers)
                    }))
                    .child(tier_card("Kill", &DATA.lodge.roam_kill, b.slain)),
            )
            .children(
                b.slain
                    .then(|| label("You brought it down. A new beast comes next week.")),
            )
            .children(p.beast_area().filter(|_| !b.slain).map(|a| {
                let target = b.id.clone();
                panel()
                    .child(heading(format!("Seen in {}", a.name)))
                    .child(label(format!("Moves on in {}", time(p.beast_moves_in()))))
                    .child(label(if found {
                        "You found it!".into()
                    } else {
                        format!("Tracks: {tracks} / {needed}")
                    }))
                    .children((!found).then(|| meter(tracks as f64 / needed as f64, tone)))
                    .child(if active || found {
                        game_button(
                            cx,
                            "roaming-challenge",
                            if active { "Retreat" } else { "Face it" },
                            true,
                            active,
                            if active {
                                Command::Stop
                            } else {
                                Command::StartCombat {
                                    kind: FightKind::Beast,
                                    target,
                                }
                            },
                        )
                        .into_any_element()
                    } else if let Some(monster) = p
                        .bounty_pool()
                        .find(|m| a.monsters.iter().any(|candidate| candidate.id == m.id))
                    {
                        game_button(
                            cx,
                            "roaming-track",
                            "Follow the tracks",
                            true,
                            false,
                            Command::StartCombat {
                                kind: FightKind::Area,
                                target: monster.id.clone(),
                            },
                        )
                        .into_any_element()
                    } else {
                        nav(
                            cx,
                            "roaming-region",
                            "View region",
                            &format!("/combat/{}", a.id),
                            false,
                        )
                        .into_any_element()
                    })
            }))
            .children(self.lodge_arena(p, FightKind::Beast))
            .child(label(format!(
                "Roaming beasts slain: {}",
                p.lodge.beast_kills
            )))
    }
    pub(super) fn craft_task_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let craft = &p.lodge.craft;
        let task = if let Some(t) = &craft.task {
            let progress = p.craft_progress(t);
            let id = t.offer.id;
            let skill = DATA.skill(&t.offer.skill).expect("craft skill");
            panel()
                .flex_1()
                .min_w(px(245.))
                .child(heading("Master artisan's task"))
                .child(
                    row()
                        .child(icon(&skill.icon, GOLD, 36.))
                        .child(heading(format!(
                            "Earn {:.0} {} XP",
                            t.offer.target, skill.name
                        ))),
                )
                .child(label(format!(
                    "{}{}",
                    t.offer.kind,
                    if t.offer.superior { " · Superior" } else { "" }
                )))
                .child(meter(progress / t.offer.target, GOLD))
                .child(label(format!("{progress:.0} / {:.0} XP", t.offer.target)))
                .child(label(craft_reward(p, &t.offer)))
                .child(label("Pays automatically on the next live task check."))
                .child(nav(
                    cx,
                    "craft-action",
                    "Open skill",
                    &format!("/skill/{}", skill.id),
                    false,
                ))
                .child(button(
                    cx,
                    "drop-craft",
                    "Give it up",
                    true,
                    false,
                    move |ui, _, cx| {
                        ui.confirm_town(
                            "Give up this craft task?".into(),
                            "This clears the active task and its streak.".into(),
                            Command::Lodge {
                                order: LodgeCommand::DropCraft { id },
                            },
                            cx,
                        );
                    },
                ))
        } else {
            panel()
                .flex_1()
                .min_w(px(245.))
                .child(heading("Master artisan's tasks"))
                .child(label(
                    "Choose a gathering or crafting task. Harder tasks pay more.",
                ))
                .child(row().items_start().children(craft.offers.iter().map(|o| {
                    let skill = DATA.skill(&o.skill).expect("craft skill");
                    let kind = DATA
                        .lodge
                        .craft_kinds
                        .iter()
                        .find(|k| k.id == o.kind)
                        .expect("craft kind");
                    panel()
                        .w(px(174.))
                        .child(
                            row()
                                .child(icon(&kind.icon, GOLD, 17.))
                                .child(label(format!(
                                    "{}{}",
                                    o.kind,
                                    if o.superior { " · Superior" } else { "" }
                                ))),
                        )
                        .child(
                            heading(skill.name.clone()).id(("craft-offer-heading", o.id as usize)),
                        )
                        .child(label(format!(
                            "Earn {:.0} XP · About {:.0} min",
                            o.target, kind.minutes
                        )))
                        .child(label(craft_reward(p, o)))
                        .child(lodge_button(
                            cx,
                            format!("craft-{}", o.kind),
                            "Take craft task",
                            true,
                            LodgeCommand::TakeCraft { id: o.id },
                        ))
                })))
                .child(lodge_button(
                    cx,
                    "craft-reroll",
                    "New craft offers · 5 points",
                    p.slayer.points >= 5,
                    LodgeCommand::RerollCraft,
                ))
        };
        row().items_start().child(task).child(
            panel()
                .w(px(220.))
                .child(heading("Lodge record"))
                .child(label(format!("{} Slayer points", p.slayer.points)))
                .child(label(format!(
                    "Craft tasks: {} · Streak: {}",
                    craft.done, craft.streak
                )))
                .child(label(format!(
                    "Superior odds: {:.0}%",
                    DATA.lodge.craft_superior.chance * 100.
                )))
                .child(label(format!("Bounties brought in: {}", p.lodge.bounties))),
        )
    }
    pub(super) fn lodge_perks(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .child(heading("Hunting Lodge perks"))
            .child(
                row()
                    .items_start()
                    .children(DATA.lodge.perks.iter().map(|perk| {
                        let owned = p.slayer.perks.contains(&perk.id);
                        panel()
                            .w(px(198.))
                            .child(
                                row()
                                    .child(icon(&perk.icon, GOLD, 24.))
                                    .child(perk.name.as_deref().unwrap_or(&perk.id).to_owned()),
                            )
                            .child(label(perk.desc.clone().unwrap_or_default()))
                            .child(lodge_button(
                                cx,
                                format!("lodge-perk-{}", perk.id),
                                if owned {
                                    "Learned".into()
                                } else {
                                    format!("Buy · {} points", perk.cost)
                                },
                                !owned && p.slayer.points >= perk.cost,
                                LodgeCommand::BuyPerk {
                                    id: perk.id.clone(),
                                },
                            ))
                    })),
            )
    }
    pub(super) fn legends_view(&self, p: &Player) -> Div {
        let h = &p.lodge;
        column().child(heading(format!("Roaming beasts · {}/{}", h.roamers.len(), DATA.lodge.roamers.len())))
            .child(label("Every beast the Lodge has tracked is recorded here. Defeat it to uncover its story."))
            .child(row().items_start().children(DATA.lodge.roamers.iter().map(|r| {
                let entry = h.roamers.get(&r.id);
                let slain = entry.is_some_and(|e| e.slain > 0);
                panel().id(SharedString::from(format!("legend-roamer-{}",r.id))).w(px(225.)).child(row().child(icon(&r.icon, if entry.is_some() { color(&r.color) } else { MUTED }, 32.))
                    .child(heading(if entry.is_some() { r.name.clone() } else { "???".into() })))
                    .child(label(entry.map_or_else(|| "Not yet met".into(), |e| format!("Met {} · Slain {}", e.seen, e.slain))))
                    .children(entry.map(|_| label(if slain { r.desc.clone() } else { "Slay this beast to learn its story.".into() })))
            })))
            .child(heading(format!("Named beasts · {}/{}", h.trophies.len(), DATA.lodge.epithets.len())))
            .child(row().items_start().children(DATA.lodge.epithets.iter().map(|e| {
                let found = h.trophies.contains(&e.id);
                panel().w(px(205.)).child(row().child(icon(if found { "trophy" } else { "padlock" }, if found { GOLD } else { MUTED }, 22.))
                    .child(if found { e.name.clone() } else { "???".into() }))
                    .child(label(h.named.get(&e.id).map_or_else(|| if found { "Trophy recorded".into() } else { "Not yet brought in".into() }, |record| {
                        format!("{} · Brought in {} · {}", DATA.monster(&record.monster).map_or("?", |m| &m.name), record.count, "★".repeat(record.best))
                    }))).child(label(format!("Trophy: {}", effects(&e.mods))))
            })))
            .child(heading(format!("Former guild leaders · {}", p.guilds.leadership.fallen.len())))
            .child(row().items_start().children(p.guilds.leadership.fallen.iter().filter_map(|(id, leader)| {
                let guild = p.guild(id)?;
                let fate = match leader.fate.as_str() {
                    "stay" => "Stayed on as a master".into(),
                    "retire" => "Retired from guild life".into(),
                    "rival" => "Vowed to return for the seat".into(),
                    "mercenary" => "Became a mercenary".into(),
                    "defect" => leader.joined.as_deref().and_then(|id|p.guild(id)).map_or_else(
                        || "Defected".into(), |g|format!("Defected to {}", g.name())),
                    _ => String::new(),
                };
                Some(panel().id(SharedString::from(format!("legend-leader-{id}"))).w(px(235.)).child(row().child(icon(&guild.emblem().icon,color(&guild.color),26.))
                    .child(heading(leader.name.clone()))).child(label(guild.name())).child(label(format!("{} · {fate}",leader.nature))))
            })))
    }
    pub(super) fn lodge_arena(&self, p: &Player, kind: FightKind) -> Option<Div> {
        let Some(Activity::Combat(f)) = &p.activity else {
            return None;
        };
        if f.kind != kind {
            return None;
        }
        let m = p.fight_monster(f)?;
        Some(
            panel().child(heading("Encounter")).child(
                row()
                    .child(
                        column()
                            .flex_1()
                            .child(label(p.profile.name.clone()))
                            .child(meter(p.hp / p.max_hp(), 0x62c17e))
                            .child(label(format!(
                                "{:.0} / {:.0} HP · {:.0} energy",
                                p.hp,
                                p.max_hp(),
                                f.energy
                            ))),
                    )
                    .child(
                        column()
                            .flex_1()
                            .child(label(m.name.clone()))
                            .child(meter(f.monster_hp / p.monster_max_hp(f, &m), 0xe0554b))
                            .child(label(format!("{:.0} HP", f.monster_hp))),
                    ),
            ),
        )
    }
}
pub(super) fn effects(mods: &Mods) -> String {
    mods.iter()
        .map(|(key, value)| {
            if key == "maxHp" {
                format!("{value:+} HP")
            } else {
                format!("{:+.1}% {key}", value * 100.)
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}
fn tier_card(label_text: &str, loot: &Loot, paid: bool) -> Div {
    let items = loot
        .items
        .iter()
        .map(|(id, n)| format!("{n} × {}", DATA.label(id)))
        .collect::<Vec<_>>()
        .join(" · ");
    panel()
        .child(heading(label_text.to_owned()))
        .child(label(format!("{} points · {items}", loot.pts)))
        .child(label(if paid { "Paid" } else { "Not yet paid" }))
}
fn craft_reward(p: &Player, offer: &CraftOffer) -> String {
    let r = p.craft_reward(offer);
    format!(
        "{} points · {:.0} gold · {:.0} Slayer XP · {:.0} skill XP{}",
        r.points,
        r.gold,
        r.slayer,
        r.xp,
        r.item
            .map_or_else(String::new, |item| format!(" · {}", DATA.label(item)))
    )
}
fn lodge_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    ready: bool,
    order: LodgeCommand,
) -> Stateful<Div> {
    game_button(cx, id, text, ready, false, Command::Lodge { order })
}
fn time(ms: i64) -> String {
    let secs = ms.max(0).saturating_add(999) / 1000;
    if secs >= 86_400 {
        format!("{}d {}h", secs / 86_400, secs / 3600 % 24)
    } else {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    }
}
