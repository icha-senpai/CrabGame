use super::{
    game::{game_button, meter, nav},
    *,
};
use crabgame_engine::{
    Activity, FightKind,
    catalog::DATA,
    hunt_board::{HuntCommand, monster_level},
};

impl GameShell {
    pub(super) fn slayer_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let state = &p.slayer;
        let top = panel()
            .child(
                row()
                    .child(icon("death-skull", GOLD, 39.))
                    .child(heading("Slayer")),
            )
            .child(label(format!(
                "Level {} · {} points · {} tasks completed · {} streak",
                p.level("slayer"),
                state.points,
                state.completed,
                state.streak
            )));
        let tabs = row().children(
            ["Tasks", "Bounties", "Roaming beast", "Crafts", "Shop"]
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    button(
                        cx,
                        format!("slayer-tab-{i}"),
                        name,
                        true,
                        self.slayer_tab == i,
                        move |ui, _, cx| {
                            ui.slayer_tab = i;
                            ui.scroll = gpui::ScrollHandle::new();
                            cx.notify();
                        },
                    )
                    .role(Role::Tab)
                }),
        );
        column()
            .child(top)
            .child(tabs)
            .child(match self.slayer_tab {
                1 => self.bounty_view(p, cx),
                2 => self.roamer_view(p, cx),
                3 => self.craft_task_view(p, cx),
                4 => self.slayer_shop(p, cx),
                _ => self.slayer_tasks(p, cx),
            })
    }
    fn slayer_tasks(&self, p: &Player, cx: &Context<Self>) -> Div {
        let state = &p.slayer;
        let rules = &DATA.slayer;
        let assignment = if let Some(task) = &state.task {
            let m = DATA.monster(&task.offer.monster).expect("task monster");
            let r = p.slayer_reward(&task.offer).expect("task reward");
            let active = matches!(&p.activity, Some(Activity::Combat(f)) if f.kind == FightKind::Area && f.target == m.id);
            panel()
                .child(
                    row()
                        .child(icon(&m.icon, GOLD, 30.))
                        .child(heading(m.name.clone())),
                )
                .child(label(format!(
                    "{} left of {} · {}",
                    task.left, task.offer.total, task.offer.kind
                )))
                .child(meter(1. - task.left as f64 / task.offer.total as f64, GOLD))
                .child(label(format!(
                    "Reward: {} points · {:.0} gold · {:.0} XP",
                    r.points, r.gold, r.xp
                )))
                .child(
                    row()
                        .child(game_button(
                            cx,
                            "slayer-fight",
                            if active { "Stop hunting" } else { "Hunt task" },
                            true,
                            active,
                            Command::StartCombat {
                                kind: FightKind::Area,
                                target: m.id.clone(),
                            },
                        ))
                        .children(DATA.area_of(&m.id).map(|area| {
                            nav(
                                cx,
                                "slayer-region",
                                "View region",
                                &format!("/combat/{}", area.id),
                                false,
                            )
                        }))
                        .child(hunt_button(
                            cx,
                            "slayer-block-task",
                            format!("Block · {} points", rules.block),
                            state.points >= rules.block && state.blocked.len() < rules.block_max,
                            HuntCommand::Block { id: m.id.clone() },
                        )),
                )
        } else {
            column()
                .child(
                    row()
                        .justify_between()
                        .child(heading("Choose a task"))
                        .child(hunt_button(
                            cx,
                            "slayer-reroll",
                            format!("New offers · {} points", rules.reroll),
                            state.points >= rules.reroll,
                            HuntCommand::Reroll,
                        )),
                )
                .child(
                    row()
                        .items_start()
                        .children(state.offers.iter().filter_map(|o| {
                            let m = DATA.monster(&o.monster)?;
                            let r = p.slayer_reward(o)?;
                            Some(
                                panel()
                                    .w(px(215.))
                                    .child(
                                        row().child(icon(&m.icon, GOLD, 27.)).child(m.name.clone()),
                                    )
                                    .child(label(format!(
                                        "{} · Combat {} · {} kills",
                                        o.kind,
                                        monster_level(m),
                                        o.total
                                    )))
                                    .child(label(format!(
                                        "{} points · {:.0} gold · {:.0} XP",
                                        r.points, r.gold, r.xp
                                    )))
                                    .child(hunt_button(
                                        cx,
                                        format!("slayer-take-{}", o.kind),
                                        "Take task",
                                        true,
                                        HuntCommand::TakeTask {
                                            kind: o.kind.clone(),
                                            monster: o.monster.clone(),
                                            total: o.total,
                                        },
                                    )),
                            )
                        })),
                )
        };
        column().child(assignment)
    }
    fn slayer_shop(&self, p: &Player, cx: &Context<Self>) -> Div {
        let state = &p.slayer;
        let rules = &DATA.slayer;
        column()
            .child(heading("Perks"))
            .child(row().items_start().children(rules.perks.iter().map(|perk| {
                let owned = state.perks.contains(&perk.id);
                panel()
                    .w(px(200.))
                    .child(
                        row()
                            .child(icon(&perk.icon, GOLD, 24.))
                            .child(perk.name.as_ref().unwrap_or(&perk.id).clone()),
                    )
                    .children(perk.desc.as_ref().map(|s| label(s.clone())))
                    .child(hunt_button(
                        cx,
                        format!("perk-{}", perk.id),
                        if owned {
                            "Learned".into()
                        } else {
                            format!("Buy · {} points", perk.cost)
                        },
                        !owned && state.points >= perk.cost,
                        HuntCommand::Perk {
                            id: perk.id.clone(),
                        },
                    ))
            })))
            .child(
                panel()
                    .child(heading(format!(
                        "Blocked creatures · {} / {}",
                        state.blocked.len(),
                        rules.block_max
                    )))
                    .children(state.blocked.iter().map(|id| {
                        row()
                            .child(label(
                                DATA.monster(id).map_or(id.as_str(), |m| &m.name).to_owned(),
                            ))
                            .child(hunt_button(
                                cx,
                                format!("slayer-unblock-{id}"),
                                "Unblock",
                                true,
                                HuntCommand::Unblock { id: id.clone() },
                            ))
                    })),
            )
            .child(self.lodge_perks(p, cx))
            .child(heading("Slayer shop"))
            .child(row().items_start().children(rules.shop.iter().map(|item| {
                panel()
                    .w(px(215.))
                    .child(
                        row()
                            .child(icon(&item.icon, GOLD, 24.))
                            .child(item.name.clone()),
                    )
                    .child(label(item.desc.clone()))
                    .child(hunt_button(
                        cx,
                        format!("slayer-buy-{}", item.id),
                        format!("Buy · {} points", item.cost),
                        state.points >= item.cost && (item.id != "skip" || state.task.is_some()),
                        HuntCommand::SlayerBuy {
                            id: item.id.clone(),
                        },
                    ))
            })))
    }
    pub(super) fn tower_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let start = p.tower_checkpoint();
        let current = match &p.activity {
            Some(Activity::Combat(f)) if f.kind == FightKind::Tower => Some(f.floor),
            _ => None,
        };
        let preview = current.unwrap_or(start);
        let first_block = (preview - 1) / 5 * 5 + 1;
        let first_guardian = p.tower.best.max(1).div_ceil(10) * 10;
        column()
            .child(
                panel()
                    .child(
                        row()
                            .child(icon("stone-tower", GOLD, 44.))
                            .child(heading("Endless Tower")),
                    )
                    .child(label(format!(
                        "Best floor {} · Checkpoint {start} · {} tokens",
                        p.tower.best, p.tower.tokens
                    )))
                    .child(
                        row()
                            .child(game_button(
                                cx,
                                "start-tower",
                                format!("Climb from floor {start}"),
                                current.is_none(),
                                false,
                                Command::StartCombat {
                                    kind: FightKind::Tower,
                                    target: "tower".into(),
                                },
                            ))
                            .children(current.map(|n| {
                                game_button(
                                    cx,
                                    "leave-tower",
                                    format!("Leave floor {n}"),
                                    true,
                                    true,
                                    Command::Stop,
                                )
                            })),
                    ),
            )
            .child(self.encounter_preparation(p, cx))
            .children(self.encounter_arena(p, FightKind::Tower))
            .child(heading("Upcoming floors"))
            .child(
                row()
                    .items_start()
                    .children((preview..preview + 5).map(|floor| {
                        let monster = p.tower_floor(floor);
                        panel()
                            .w(px(195.))
                            .child(
                                row()
                                    .child(icon(&monster.icon, GOLD, 29.))
                                    .child(monster.name),
                            )
                            .child(label(format!(
                                "Floor {floor} · {:.0} HP · {:.1}s attack",
                                monster.hp, monster.speed
                            )))
                            .children(p.affix(floor).map(|a| {
                                row()
                                    .child(icon(&a.icon, GOLD, 18.))
                                    .child(label(format!("{}: {}", a.name, a.desc)))
                            }))
                    })),
            )
            .child(
                row()
                    .items_start()
                    .child(
                        panel()
                            .flex_1()
                            .min_w(px(270.))
                            .child(heading("Weekly affixes"))
                            .child(label(format!(
                                "Affixed floors give {:.0}% more tokens.",
                                (DATA.tower.affix_tokens - 1.) * 100.
                            )))
                            .children((0..4).map(|i| {
                                let from = first_block + i * 5;
                                row()
                                    .child(label(format!("Floors {from}–{}", from + 4)))
                                    .child(p.affix(from).map_or_else(
                                        || label("No affix"),
                                        |a| label(format!("{} · {}", a.name, a.desc)),
                                    ))
                            }))
                            .child(heading("Guardians"))
                            .children((0..3).map(|i| {
                                let floor = first_guardian + i * 10;
                                let reward =
                                    Player::guardian_reward(floor).expect("guardian floor");
                                let m = p.tower_floor(floor);
                                row()
                                    .child(label(format!("Floor {floor} · {}", m.name)))
                                    .child(label(format!(
                                        "{} tokens · {} gem chest{}{}{}",
                                        reward.tokens,
                                        reward.chests,
                                        if reward.chests == 1 { "" } else { "s" },
                                        if reward.shard {
                                            " · 1 starlight shard"
                                        } else {
                                            ""
                                        },
                                        if p.tower.cleared.contains(&floor) {
                                            " · Cleared"
                                        } else {
                                            ""
                                        }
                                    )))
                            })),
                    )
                    .child(
                        panel()
                            .flex_1()
                            .min_w(px(270.))
                            .child(heading("Tower rivals"))
                            .child(label("The best climbers from the realm's guilds."))
                            .children(
                                p.tower_rivals()
                                    .into_iter()
                                    .enumerate()
                                    .filter(|(i, r)| *i < 8 || r.guild.is_none())
                                    .map(|(i, r)| {
                                        let hero = r.guild.is_none();
                                        let tone = if hero { GOLD } else { MUTED };
                                        row()
                                            .justify_between()
                                            .child(
                                                row()
                                                    .child(label((i + 1).to_string()))
                                                    .children(
                                                        DATA.guilds
                                                            .role_icons
                                                            .get(&r.role)
                                                            .map(|id| icon(id, tone, 16.)),
                                                    )
                                                    .child(
                                                        column()
                                                            .gap_1()
                                                            .child(format!(
                                                                "{}{}",
                                                                r.name,
                                                                if hero { " (you)" } else { "" }
                                                            ))
                                                            .children(
                                                                r.guild.map(|g| label(g.name())),
                                                            ),
                                                    ),
                                            )
                                            .child(label(format!("Floor {}", r.best)))
                                    }),
                            ),
                    ),
            )
            .child(heading("Tower shop"))
            .child(
                row()
                    .items_start()
                    .children(DATA.tower.shop.iter().map(|item| {
                        panel()
                            .w(px(205.))
                            .child(
                                row()
                                    .child(icon(&item.icon, GOLD, 24.))
                                    .child(item.name.clone()),
                            )
                            .child(label(item.desc.clone()))
                            .child(hunt_button(
                                cx,
                                format!("tower-buy-{}", item.id),
                                format!("Buy · {} tokens", item.cost),
                                p.tower.tokens >= item.cost,
                                HuntCommand::TowerBuy {
                                    id: item.id.clone(),
                                },
                            ))
                    })),
            )
    }
}
fn hunt_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    enabled: bool,
    order: HuntCommand,
) -> Stateful<Div> {
    game_button(cx, id, label, enabled, false, Command::Hunt { order })
}
