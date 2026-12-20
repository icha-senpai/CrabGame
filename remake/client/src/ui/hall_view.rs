use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{
    Activity, FightKind,
    catalog::DATA,
    guild_hall::{Hall, HallCommand as Op},
    guild_league::LeagueCommand,
};

impl GameShell {
    pub(super) fn hall_view(&self, p: &Player, h: &Hall, cx: &Context<Self>) -> Div {
        let (gold, marks) = p.hall_treasury();
        let slots = p.hall_effect("barracks").members;
        let next = p
            .my_guild()
            .and_then(|g| DATA.hall.tier_up.get(g.tier))
            .copied();
        panel()
            .child(
                row()
                    .child(icon("castle", GOLD, 43.))
                    .child(heading("Guild hall")),
            )
            .child(label(format!(
                "{} renown · {} hall jobs completed",
                h.renown, h.jobs_done
            )))
            .children(next.map(|n| {
                column()
                    .gap_1()
                    .child(label(format!("{} / {n} renown to next tier", h.renown)))
                    .child(meter(h.renown as f64 / n as f64, GOLD))
            }))
            .child(
                row()
                    .items_start()
                    .children(DATA.hall.rooms.iter().map(|r| {
                        let rank = p.hall_level(&r.id);
                        panel()
                            .w(px(207.))
                            .child(row().child(icon(&r.icon, GOLD, 23.)).child(r.name.clone()))
                            .child(label(format!("Level {rank} · {}", r.desc)))
                            .children(p.hall_cost(&r.id).map(|cost| {
                                column()
                                    .gap_1()
                                    .child(label(format!(
                                        "{} gold · {} marks",
                                        cost.gold, cost.marks
                                    )))
                                    .children(
                                        cost.items.iter().map(|(id, n)| {
                                            label(format!("{n} × {}", DATA.label(id)))
                                        }),
                                    )
                                    .child(btn(
                                        cx,
                                        format!("hall-build-{}", r.id),
                                        if rank == 0 { "Build" } else { "Upgrade" },
                                        p.hall_can_pay(cost),
                                        Op::Build {
                                            id: r.id.clone(),
                                            level: rank,
                                        },
                                    ))
                            }))
                    })),
            )
            .child(
                row()
                    .child(btn(
                        cx,
                        "hall-treasury",
                        format!("Collect treasury · {gold} gold · {marks} marks"),
                        gold + marks > 0,
                        Op::Treasury,
                    ))
                    .children(p.hall_workshop().map(|(id, n)| {
                        btn(
                            cx,
                            "hall-workshop",
                            format!("Collect workshop · {n} × {}", DATA.label(id)),
                            n > 0,
                            Op::Workshop,
                        )
                    })),
            )
            .child(heading(format!(
                "Members at your service · {} / {slots}",
                h.members.len()
            )))
            .child(row().children(p.hall_candidates().into_iter().map(|m| {
                btn(
                    cx,
                    format!("hall-recruit-{}", m.name),
                    format!("Take on {} · {}", m.name, m.role),
                    h.members.len() < slots,
                    Op::Recruit { name: m.name },
                )
            })))
            .child(row().items_start().children(h.members.iter().map(|m| {
                let card = panel()
                    .w(px(223.))
                    .child(heading(m.name.clone()))
                    .child(label(format!(
                        "{} · Lv {} · {}",
                        m.role,
                        m.level,
                        m.knack.replace('_', " ")
                    )));
                if let Some(job) = &m.job {
                    let left = (job.end - p.calendar.at).max(0);
                    card.child(label(format!(
                        "{}h job · {}m remaining",
                        job.hours,
                        (left + 59_999) / 60_000
                    )))
                    .child(btn(
                        cx,
                        format!("hall-claim-{}", m.name),
                        "Collect",
                        left == 0,
                        Op::Claim {
                            name: m.name.clone(),
                            start: job.start,
                        },
                    ))
                } else {
                    card.children(DATA.hall.hours.iter().map(|&hours| {
                        let loot = p.hall_preview(m, hours);
                        column()
                            .gap_1()
                            .child(label(format!(
                                "{} gold · {}",
                                loot.gold,
                                loot.items
                                    .iter()
                                    .map(|(id, n)| format!("{n} × {}", DATA.label(id)))
                                    .collect::<Vec<_>>()
                                    .join(" · ")
                            )))
                            .child(btn(
                                cx,
                                format!("hall-send-{}-{hours}", m.name),
                                format!("Send for {hours}h"),
                                true,
                                Op::Send {
                                    name: m.name.clone(),
                                    hours,
                                },
                            ))
                    }))
                    .child(btn(
                        cx,
                        format!("hall-dismiss-{}", m.name),
                        "Let go",
                        true,
                        Op::Dismiss {
                            name: m.name.clone(),
                        },
                    ))
                }
            })))
            .child(btn(
                cx,
                "hall-claim-all",
                "Collect all jobs",
                h.members
                    .iter()
                    .any(|m| m.job.as_ref().is_some_and(|j| j.end <= p.calendar.at)),
                Op::ClaimAll,
            ))
            .child(self.guild_league_view(p, h, cx))
    }
    fn guild_league_view(&self, p: &Player, h: &Hall, cx: &Context<Self>) -> Div {
        let standings = p.league_table();
        let chase = standings.iter().position(|r| r.mine).map(|place| {
            if place == 0 {
                "Your guild leads the league.".to_owned()
            } else {
                let above = &standings[place - 1];
                let need = above
                    .gain
                    .saturating_sub(standings[place].gain)
                    .saturating_add(1);
                format!(
                    "{} renown to overtake {} for place {}.",
                    need,
                    above.guild.name(),
                    place
                )
            }
        });
        let mut content = panel()
            .child(heading("Weekly league"))
            .child(label(format!(
                "Resets in {:.1} hours · {} seat defences won",
                p.league_reset().max(0) as f64 / 3600000.,
                h.defended
            )))
            .children(chase.map(label))
            .children(
                p.guilds
                    .leadership
                    .league
                    .as_ref()
                    .and_then(|l| l.result.as_ref())
                    .map(|r| {
                        row()
                            .child(label(format!("Last result: place {}", r.place)))
                            .child(game_button(
                                cx,
                                "league-claim",
                                if r.claimed {
                                    "Claimed"
                                } else {
                                    "Claim league reward"
                                },
                                !r.claimed,
                                false,
                                Command::League {
                                    order: LeagueCommand::Claim { week: r.week },
                                },
                            ))
                    }),
            )
            .children(
                standings
                    .into_iter()
                    .enumerate()
                    .filter(|(i, r)| *i < 8 || r.mine)
                    .map(|(i, r)| {
                        row()
                            .justify_between()
                            .child(label(format!(
                                "{}. {}{}",
                                i + 1,
                                r.guild.name(),
                                if r.mine { " (your guild)" } else { "" }
                            )))
                            .child(label(format!(
                                "{} renown{}{}",
                                r.gain,
                                if r.shadow { " · Shadowing you" } else { "" },
                                if r.moved == 0 {
                                    String::new()
                                } else {
                                    format!(" · {:+} today", r.moved)
                                }
                            )))
                    }),
            );
        if let Some(rival) = p.guild_rival() {
            let active =
                matches!(&p.activity,Some(Activity::Combat(f))if f.kind==FightKind::GuildRival);
            content = content.child(
                panel()
                    .child(heading(format!("{} challenges you", rival.name)))
                    .child(label(format!(
                        "{:.1}h left · {}",
                        (rival.until - p.calendar.at).max(0) as f64 / 3600000.,
                        if rival.fallen {
                            "The former leader has returned."
                        } else {
                            "Win or lose, you keep the seat."
                        }
                    )))
                    .child(if let Some(forge) = &rival.forge {
                        column()
                            .child(label(format!(
                                "Forge duel · {:.0}s left",
                                (forge.until - p.calendar.at).max(0) as f64 / 1000.
                            )))
                            .child(super::guild_view::task_progress(p, &forge.task, cx))
                            .into_any_element()
                    } else {
                        game_button(
                            cx,
                            "league-defend",
                            if active { "Retreat" } else { "Defend the seat" },
                            active || rival.until >= p.calendar.at,
                            active,
                            if active {
                                Command::Stop
                            } else {
                                Command::League {
                                    order: LeagueCommand::Defend { at: rival.at },
                                }
                            },
                        )
                        .into_any_element()
                    })
                    .children(self.encounter_arena(p, FightKind::GuildRival)),
            );
        }
        content
    }
}
fn btn(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    ready: bool,
    order: Op,
) -> Stateful<Div> {
    game_button(cx, id, title, ready, false, Command::Hall { order })
}
