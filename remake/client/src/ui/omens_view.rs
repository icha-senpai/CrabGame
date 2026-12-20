use super::{
    game::{game_button, meter, nav},
    *,
};
use crabgame_engine::{
    Activity, FightKind,
    catalog::{DATA, Mods},
    omens::OmenCommand,
};

impl GameShell {
    pub(super) fn omens_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let rules = &DATA.omens;
        let state = &p.omens;
        let sky = if let Some((event, omen)) = state.event.as_ref().zip(p.sky_omen()) {
            let tone = color(&omen.tint);
            if event.sign {
                panel()
                    .child(
                        row().child(icon("crystal-ball", tone, 54.)).child(
                            column()
                                .child(heading("A sign in the sky"))
                                .child(label(omen.hint.clone()))
                                .child(label(format!("Arrives in {}", clock(event.left)))),
                        ),
                    )
                    .child(meter(event.left / rules.sign_time, tone))
            } else {
                let mut sky = panel()
                    .child(
                        row().child(icon(&omen.icon, tone, 54.)).child(
                            column()
                                .child(label(omen.rarity.clone()))
                                .child(heading(omen.name.clone()))
                                .child(label(omen.desc.clone())),
                        ),
                    )
                    .child(label(omen.lore.clone()))
                    .child(
                        row()
                            .child(label(format!("{} remaining", clock(event.left))))
                            .child(label(if event.took_part {
                                "Taking part"
                            } else {
                                "Not yet taking part"
                            })),
                    )
                    .child(meter(event.left / omen.duration, tone));
                if let Some(id) = &omen.hunt
                    && let Some(monster) = p.omen_monster(id)
                {
                    let fight = match &p.activity {
                        Some(Activity::Combat(f)) if f.kind == FightKind::Omen => Some(f),
                        _ => None,
                    };
                    let creature = rules
                        .creatures
                        .iter()
                        .find(|c| &c.monster.id == id)
                        .expect("omen creature");
                    let action = if fight.is_some() {
                        Command::Stop
                    } else {
                        Command::StartCombat {
                            kind: FightKind::Omen,
                            target: id.clone(),
                        }
                    };
                    let title = if fight.is_some() {
                        "Stop hunting"
                    } else {
                        "Hunt"
                    };
                    sky = sky.child(
                        panel()
                            .child(
                                row()
                                    .child(icon(&monster.icon, tone, 31.))
                                    .child(heading(monster.name.clone())),
                            )
                            .child(label(creature.desc.clone()))
                            .child(label(format!(
                                "{} defeats",
                                state.kills.get(id).copied().unwrap_or(0)
                            )))
                            .children(fight.map(|f| {
                                meter(f.monster_hp / p.monster_max_hp(f, &monster), 0xe0554b)
                            }))
                            .child(game_button(cx, "omen-hunt", title, true, true, action)),
                    );
                }
                if omen.caravan {
                    sky =
                        sky.child(heading("Veiled Caravan"))
                            .child(row().items_start().children(event.offers.iter().map(
                                |offer| {
                                    let row = rules
                                        .caravan
                                        .iter()
                                        .find(|row| row.id == offer.id)
                                        .expect("published caravan offer");
                                    let name = row.item.as_deref().map_or_else(
                                        || "Mystery relic".to_owned(),
                                        |id| format!("{} × {}", row.qty, DATA.label(id)),
                                    );
                                    let price = row.gold.map_or_else(
                                        || format!("{} stardust", row.stardust.unwrap_or(0)),
                                        |g| format!("{g} gold"),
                                    );
                                    panel().w(px(205.)).child(name).child(label(price)).child(
                                        omen_button(
                                            cx,
                                            format!("caravan-{}", row.id),
                                            if offer.sold { "Sold" } else { "Buy" },
                                            p.can_buy_caravan(offer),
                                            OmenCommand::Buy {
                                                event: state.event_serial,
                                                item: row.id.clone(),
                                            },
                                        ),
                                    )
                                },
                            )));
                }
                sky
            }
        } else {
            panel()
                .child(
                    row().child(icon("crystal-ball", GOLD, 48.)).child(
                        column()
                            .child(heading("Calm skies"))
                            .child(label(if state.offering {
                                "Your offering is waiting for the stars."
                            } else {
                                "An offering calls the next omen sooner."
                            })),
                    ),
                )
                .child(
                    row()
                        .child(label(format!("{} stardust", p.qty("stardust"))))
                        .child(omen_button(
                            cx,
                            "omen-offering",
                            format!("Offer {} stardust", rules.offering_cost),
                            p.can_offer_omen(),
                            OmenCommand::Offering,
                        )),
                )
        };
        let boons = panel()
            .flex_1()
            .min_w(px(205.))
            .child(heading("Boon"))
            .child(
                if let Some((boon, active)) = p.active_boon().zip(state.boon.as_ref()) {
                    column()
                        .child(boon.name.clone())
                        .child(label(effects(&boon.mods)))
                        .child(label(format!("{} remaining", clock(active.left))))
                } else {
                    label("Take part in an omen to earn a boon when it ends.")
                },
            );
        let wishes = panel()
            .flex_1()
            .min_w(px(205.))
            .child(heading(format!(
                "Wishes · {} / {}",
                p.wishes(),
                rules.wish_limit
            )))
            .children(rules.wishes.iter().filter_map(|w| {
                state
                    .wishes
                    .get(&w.id)
                    .map(|n| label(format!("{n} × {}", effects(&w.mods))))
            }))
            .children((p.wishes() == 0).then(|| label("No wishes yet.")));
        column()
            .child(sky)
            .child(row().items_start().child(boons).child(wishes))
            .child(heading(format!(
                "Omen chronicle · {} / {}",
                state.seen.len(),
                rules.signs.len()
            )))
            .child(row().items_start().children(rules.signs.iter().map(|omen| {
                let count = state.seen.get(&omen.id).copied().unwrap_or(0);
                panel()
                    .w(px(215.))
                    .child(
                        row()
                            .child(icon(
                                if count > 0 {
                                    &omen.icon
                                } else {
                                    "crystal-ball"
                                },
                                color(&omen.tint),
                                24.,
                            ))
                            .child(if count > 0 {
                                omen.name.clone()
                            } else {
                                "???".into()
                            }),
                    )
                    .child(label(format!("{} · {} witnessed", omen.rarity, count)))
                    .child(label(if count > 0 {
                        omen.desc.clone()
                    } else {
                        omen.hint.clone()
                    }))
                    .children((count > 0).then(|| {
                        row().children(
                            DATA.pets
                                .species
                                .iter()
                                .filter(|a| a.source.omen.as_ref() == Some(&omen.id))
                                .map(|a| {
                                    row().child(icon(&a.icon, MUTED, 16.)).child(label(
                                        if p.pets.care.contains_key(&a.id) {
                                            a.name.clone()
                                        } else {
                                            "Secret pet".into()
                                        },
                                    ))
                                }),
                        )
                    }))
            })))
            .child(
                panel()
                    .child(row().justify_between().child(heading("Relics")).child(nav(
                        cx,
                        "omen-forge",
                        "Open Forge",
                        "/forge",
                        false,
                    )))
                    .child(row().children(DATA.forge.qualities.iter().map(|q| {
                        label(format!(
                            "{} · {}",
                            q.name,
                            p.forge.discoveries.get(&q.id).copied().unwrap_or(0)
                        ))
                    }))),
            )
    }
}

fn clock(secs: f64) -> String {
    let secs = secs.ceil().max(0.) as u64;
    format!("{}:{:02}", secs / 60, secs % 60)
}
fn effects(mods: &Mods) -> String {
    mods.iter()
        .map(|(key, value)| {
            if key == "maxHp" {
                format!("+{value} HP")
            } else {
                format!("+{:.1}% {key}", value * 100.)
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}
fn omen_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    ready: bool,
    order: OmenCommand,
) -> Stateful<Div> {
    game_button(cx, id, text, ready, false, Command::Omen { order })
}
