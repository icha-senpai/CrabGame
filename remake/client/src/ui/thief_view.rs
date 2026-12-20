use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{catalog::DATA, thief::ThiefCommand as Op};

impl GameShell {
    pub(super) fn thief_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let rules = &DATA.thief;
        let level = p.thief_level();
        let heat = p.heat();
        let heat_panel = panel()
            .flex_1()
            .min_w(px(228.))
            .child(heading("The guard's eye"))
            .child(label(if heat >= 80. {
                "Alarm!"
            } else if heat >= rules.jail_at {
                "On alert"
            } else if heat >= 30. {
                "The guard is wary"
            } else {
                "Calm streets"
            }))
            .child(meter(heat / rules.max_heat, 0xe0554b))
            .child(label(format!(
                "Heat: {heat:.0} · +{:.1}% failure chance · Fence price {:.0}%",
                heat * rules.heat_fail * 100.,
                p.fence_multiplier() * 100.
            )))
            .children((p.jail_seconds() > 0.).then(|| {
                column()
                    .child(label(format!("In jail · free in {:.0}s", p.jail_seconds())))
                    .child(btn(
                        cx,
                        "thief-bribe",
                        format!("Bribe · {} gold", level.bribe),
                        p.gold >= level.bribe as f64,
                        Op::Bribe,
                    ))
            }))
            .child(btn(
                cx,
                "thief-informant",
                format!("Pay informant · {} gold", level.informant),
                heat >= 5. && p.gold >= level.informant as f64,
                Op::Informant,
            ));
        let fence = panel()
            .flex_1()
            .min_w(px(228.))
            .child(heading("The fence"))
            .child(label(
                "Stolen valuables fetch a better price when there is less heat.",
            ))
            .children(rules.stolen.iter().map(|s| {
                let n = p.qty(&s.id);
                row()
                    .justify_between()
                    .child(
                        row()
                            .child(icon(&DATA.items[&s.id].icon, GOLD, 19.))
                            .child(label(format!("{} ×{n} · Lv {}", DATA.label(&s.id), s.lvl))),
                    )
                    .child(btn(
                        cx,
                        format!("fence-{}", s.id),
                        format!("Sell all · {} gold", p.fence_price(&s.id) * n),
                        n > 0,
                        Op::Fence {
                            item: s.id.clone(),
                            qty: n,
                        },
                    ))
            }));
        column()
            .child(row().items_start().child(heat_panel).child(fence))
            .child(heading("Heists"))
            .children(p.thief.report.as_ref().map(|r| {
                panel()
                    .child(heading(if r.clean {
                        "Clean job"
                    } else if r.caught {
                        "Caught on the way out"
                    } else {
                        "The job went wrong"
                    }))
                    .child(row().children(r.stages.iter().map(|(stage, ok, _)| {
                        label(format!(
                            "{}: {}",
                            title(stage),
                            if *ok { "passed" } else { "failed" }
                        ))
                    })))
                    .child(label(format!(
                        "{:.0} gold{}",
                        r.gold,
                        r.items
                            .iter()
                            .map(|(id, n)| format!(" · {n} × {}", DATA.label(id)))
                            .collect::<String>()
                    )))
            }))
            .child(row().items_start().children(rules.heists.iter().map(|h| {
                let left = p.heist_left(h);
                let ready = p.can_heist(h);
                panel()
                    .w(px(226.))
                    .child(row().child(icon(&h.icon, GOLD, 28.)).child(h.name.clone()))
                    .child(label(h.desc.clone()))
                    .child(label(format!(
                        "Thieving {} · Agility {} · Lockpick tier {}",
                        h.req["thieving"], h.req["agility"], h.lockpick
                    )))
                    .child(label(format!(
                        "{} clean jobs",
                        p.thief.done.get(&h.id).copied().unwrap_or(0)
                    )))
                    .children(
                        rules
                            .stages
                            .iter()
                            .zip(p.heist_odds(h))
                            .map(|(stage, prob)| {
                                row()
                                    .justify_between()
                                    .child(label(title(stage)))
                                    .child(meter(prob, 0x75b04f))
                                    .child(label(format!("{:.0}%", prob * 100.)))
                            }),
                    )
                    .children(
                        h.gear
                            .as_ref()
                            .map(|g| label(format!("May reward {}", DATA.label(g)))),
                    )
                    .child(btn(
                        cx,
                        format!("heist-{}", h.id),
                        if left > 0 {
                            format!("Lie low · {}m", left.div_euclid(60000) + 1)
                        } else {
                            "Pull the heist".into()
                        },
                        ready,
                        Op::Heist { id: h.id.clone() },
                    ))
            })))
    }
}
fn title(stage: &str) -> &'static str {
    match stage {
        "plan" => "Plan",
        "slip" => "Slip in",
        "crack" => "Crack",
        "escape" => "Get away",
        _ => "",
    }
}
fn btn(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    ready: bool,
    order: Op,
) -> Stateful<Div> {
    game_button(cx, id, text, ready, false, Command::Thief { order })
}
