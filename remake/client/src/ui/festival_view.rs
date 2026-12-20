use super::{
    game::{game_button, meter, nav},
    *,
};
use crabgame_engine::{
    Activity, FightKind,
    catalog::DATA,
    festivals::{FestivalCommand as Op, Reward},
};

impl GameShell {
    pub(super) fn festival_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let rules = &DATA.festivals;
        let s = &p.festivals;
        let mut body = column();
        if let Some((f, w)) = p.festival().zip(p.festival_window()) {
            let tone = color(&f.tint);
            body = body.child(
                panel()
                    .child(
                        row().child(icon(&f.icon, tone, 54.)).child(
                            column()
                                .child(heading(f.name.clone()))
                                .child(label(f.desc.clone()))
                                .child(label(format!("Ends {}", day(p, w.end)))),
                        ),
                    )
                    .child(label(format!(
                        "{} tokens available · {} earned · {} points",
                        s.tokens, s.earned, s.points
                    ))),
            );
            let mut act = panel();
            match f.id.as_str() {
                "spring" => {
                    act = act
                        .child(heading("Spring blooms"))
                        .child(label(format!(
                            "Blooms harvested: {} · Best bloom: {} points",
                            s.blooms, s.best_bloom
                        )))
                        .child(label(
                            "Rich soil, bountiful plots and the right season bring a better score.",
                        ))
                        .child(
                            row()
                                .child(fest(
                                    cx,
                                    "festival-seeds",
                                    format!("Claim {} daily seeds", rules.free_seeds),
                                    p.festival_seed_ready(),
                                    Op::Seeds,
                                ))
                                .child(nav(
                                    cx,
                                    "festival-farm",
                                    "Go to Farming",
                                    "/skill/farming",
                                    false,
                                )),
                        );
                }
                "summer" => {
                    let level = p.summer_bonfire();
                    act =
                        act.child(heading("Bonfire and regatta"))
                            .child(label(format!(
                                "Bonfire level {level} · {} wood value · {} sunfish caught",
                                s.fed, s.sunfish
                            )))
                            .children(
                                rules
                                    .bonfire_levels
                                    .get(level + 1)
                                    .map(|&next| meter(s.fed as f64 / next as f64, tone)),
                            )
                            .child(label(format!(
                                "Token chance bonus: +{:.0}%",
                                level as f64 * rules.bonfire_tokens * 100.
                            )))
                            .child(row().children(rules.log_value.iter().map(|(id, value)| {
                                let owned = p.qty(id);
                                panel()
                                    .child(label(format!(
                                        "{} ×{owned} · {value} points each",
                                        DATA.label(id)
                                    )))
                                    .child(row().children(
                                        [1, 10, owned.max(11)].into_iter().enumerate().map(
                                            |(i, n)| {
                                                fest(
                                                    cx,
                                                    format!("feed-{id}-{i}"),
                                                    if i == 2 {
                                                        "Feed all".into()
                                                    } else {
                                                        format!("Feed {n}")
                                                    },
                                                    owned > 0,
                                                    Op::Feed {
                                                        log: id.clone(),
                                                        qty: n,
                                                    },
                                                )
                                            },
                                        ),
                                    ))
                            })))
                            .child(button(
                                cx,
                                "festival-regatta",
                                "Fish in Sunlit Bay",
                                true,
                                false,
                                |ui, _, cx| {
                                    ui.fishing_water = Some("sunlit_bay".into());
                                    ui.go("/skill/fishing", cx);
                                },
                            ));
                }
                "harvest" => {
                    act = act
                        .child(heading("Harvest stand"))
                        .child(label("Today's crop and cooking requests"))
                        .children(s.stand.iter().enumerate().map(|(index, r)| {
                            row()
                                .justify_between()
                                .child(label(format!(
                                    "{} ×{} · {} in bag",
                                    DATA.label(&r.item),
                                    r.qty,
                                    p.qty(&r.item)
                                )))
                                .child(fest(
                                    cx,
                                    format!("stand-{index}"),
                                    if r.done { "Delivered" } else { "Deliver" },
                                    !r.done && p.qty(&r.item) >= r.qty,
                                    Op::Stand {
                                        day: s.stand_day.clone(),
                                        index,
                                        item: r.item.clone(),
                                    },
                                ))
                        }))
                        .child(
                            row()
                                .child(label(format!("Giant vegetables delivered: {}", s.giants)))
                                .child(fest(
                                    cx,
                                    "festival-giants",
                                    "Deliver giant vegetables",
                                    p.qty(&rules.giant.item) > 0,
                                    Op::Giants,
                                )),
                        );
                }
                "winter" => {
                    let live = matches!(&p.activity,Some(Activity::Combat(f)) if f.kind==FightKind::Festival);
                    act = act
                        .child(heading("Frost Wraith and gifts"))
                        .child(label(format!("Wraiths defeated: {}", s.wraiths)))
                        .child(game_button(
                            cx,
                            "festival-wraith",
                            if live {
                                "Stop hunting"
                            } else {
                                "Hunt the Frost Wraith"
                            },
                            true,
                            live,
                            if live {
                                Command::Stop
                            } else {
                                Command::StartCombat {
                                    kind: FightKind::Festival,
                                    target: rules.wraith.id.clone(),
                                }
                            },
                        ))
                        .child(heading("Give a gift"))
                        .children(
                            DATA.story
                                .people
                                .iter()
                                .filter(|who| p.chapter_unlocked(&who.met))
                                .filter_map(|who| {
                                    let g = rules.gifts.get(&who.id)?;
                                    Some(panel().child(label(p.story_text(&who.name))).child(
                                        row().children(g.likes.iter().map(|item| {
                                            fest(
                                                cx,
                                                format!("gift-{}-{item}", who.id),
                                                format!("Give {}", DATA.label(item)),
                                                p.can_gift(&who.id, item),
                                                Op::Gift {
                                                    person: who.id.clone(),
                                                    item: item.clone(),
                                                },
                                            )
                                        })),
                                    ))
                                }),
                        );
                }
                _ => {}
            }
            let standings = p.festival_ranking();
            body = body
                .child(act)
                .child(
                    panel().child(heading("Festival ranking")).children(
                        standings
                            .iter()
                            .enumerate()
                            .filter(|(i, r)| *i < 8 || r.hero)
                            .map(|(i, r)| {
                                row()
                                    .justify_between()
                                    .child(label(format!(
                                        "{}. {}{}",
                                        i + 1,
                                        r.name,
                                        if r.hero { " (you)" } else { "" }
                                    )))
                                    .children(r.guild.as_ref().map(|g| label(g.clone())))
                                    .child(label(format!("{} points", r.points)))
                            }),
                    ),
                )
                .child(panel().child(heading("Festival reward track")).children(
                    rules.track.iter().enumerate().map(|(index, stage)| {
                        let claimed = s.claimed.contains(&index);
                        row()
                            .justify_between()
                            .child(label(format!(
                                "{} pts · {}",
                                stage.pts,
                                reward(&stage.reward)
                            )))
                            .child(fest(
                                cx,
                                format!("festival-track-{index}"),
                                if claimed { "Claimed" } else { "Claim" },
                                !claimed && s.points >= stage.pts,
                                Op::Track {
                                    key: s.key.clone(),
                                    index,
                                },
                            ))
                    }),
                ))
                .child(heading("Festival shop"))
                .child(row().items_start().children(f.shop.iter().map(|row| {
                    let owned = p.festival_owned(row);
                    let kind = crabgame_engine::appearance::Kind::from_key(&row.kind);
                    let title = match row.kind.as_str() {
                        "item" => format!("{} ×{}", DATA.label(&row.r#ref), row.qty.unwrap_or(1)),
                        "pet" => DATA
                            .pets
                            .species
                            .iter()
                            .find(|p| p.id == row.r#ref)
                            .map_or(row.r#ref.clone(), |p| p.name.clone()),
                        _ => kind
                            .and_then(|kind| kind.find(&row.r#ref))
                            .map_or_else(|| row.r#ref.clone(), |c| c.label().into_owned()),
                    };
                    panel()
                        .w(px(190.))
                        .child(title)
                        .child(label(format!("{} tokens", row.cost)))
                        .child(fest(
                            cx,
                            format!("festival-shop-{}", row.id),
                            if owned { "Owned" } else { "Buy" },
                            !owned && s.tokens >= row.cost,
                            Op::Shop {
                                key: s.key.clone(),
                                id: row.id.clone(),
                            },
                        ))
                        .children(kind.filter(|_| owned).map(|kind| {
                            self.open_appearance(
                                cx,
                                format!("festival-equip-{}", row.id),
                                "Open appearance",
                                kind,
                            )
                        }))
                })));
        } else if let Some((f, w)) = p.fair().zip(p.calendar.fair.as_ref()) {
            body = body
                .child(
                    panel().child(
                        row().child(icon(&f.icon, color(&f.tint), 54.)).child(
                            column()
                                .child(heading(f.name.clone()))
                                .child(label(f.desc.clone()))
                                .child(label(format!(
                                    "{} points · Ends {}",
                                    s.fair_points,
                                    day(p, w.end)
                                ))),
                        ),
                    ),
                )
                .child(panel().child(heading("Fair rewards")).children(
                    rules.fair_track.iter().enumerate().map(|(index, stage)| {
                        let claimed = s.fair_claimed.contains(&index);
                        row()
                            .justify_between()
                            .child(label(format!(
                                "{} pts · {}",
                                stage.pts,
                                reward(&stage.reward)
                            )))
                            .child(fest(
                                cx,
                                format!("fair-claim-{index}"),
                                if claimed { "Claimed" } else { "Claim" },
                                !claimed && s.fair_points >= stage.pts,
                                Op::FairTrack {
                                    key: s.fair_key.clone(),
                                    index,
                                },
                            ))
                    }),
                ));
            if f.id == "market" {
                body = body.child(heading("Market stall")).child(row().children(
                    rules.market.iter().map(|r| {
                        let left = r
                            .stock
                            .saturating_sub(s.fair_bought.get(&r.id).copied().unwrap_or(0));
                        panel()
                            .w(px(187.))
                            .child(label(format!(
                                "{} ×{} · {} gold",
                                DATA.label(&r.item),
                                r.qty,
                                r.gold
                            )))
                            .child(label(format!("{left} left")))
                            .child(fest(
                                cx,
                                format!("fair-buy-{}", r.id),
                                "Buy",
                                left > 0 && p.gold >= r.gold as f64,
                                Op::Market {
                                    key: s.fair_key.clone(),
                                    id: r.id.clone(),
                                },
                            ))
                    }),
                ));
            }
        } else {
            body = body.child(
                panel()
                    .child(heading("Between festivals"))
                    .child(label("There is no active festival or fair today.")),
            );
        }
        body.child(panel().child(heading("Festival calendar")).children(
            p.season_windows().into_iter().map(|(f, w)| {
                row()
                    .child(icon(&f.icon, color(&f.tint), 23.))
                    .child(label(format!(
                        "{} · {} to {}",
                        f.name,
                        day(p, w.start),
                        day(p, w.end)
                    )))
            }),
        ))
    }
}
fn day(p: &Player, at: i64) -> String {
    p.calendar.local_day(at)
}
fn reward(r: &Reward) -> String {
    let mut bits = vec![];
    if r.tokens > 0 {
        bits.push(format!("{} tokens", r.tokens));
    }
    if r.gold > 0 {
        bits.push(format!("{} gold", r.gold));
    }
    bits.extend(
        r.items
            .iter()
            .map(|(id, n)| format!("{n} × {}", DATA.label(id))),
    );
    bits.join(" · ")
}
fn fest(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    ready: bool,
    order: Op,
) -> Stateful<Div> {
    game_button(cx, id, title, ready, false, Command::Festival { order })
}
