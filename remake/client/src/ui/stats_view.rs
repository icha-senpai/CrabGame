use super::{GameShell, button, column, game::meter, heading, label, panel, row, theme::*};
use crabgame_engine::{Player, catalog::DATA, records::Rate};
use gpui::{Context, Div, PathBuilder, canvas, div, point, prelude::*, px};

impl GameShell {
    pub(super) fn statistics_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let mut skills: Vec<_> = DATA
            .skills
            .iter()
            .map(|skill| {
                let xp = p.skill_xp.get(&skill.id).copied().unwrap_or(0.);
                (skill, xp)
            })
            .collect();
        skills.sort_by(|a, b| b.1.total_cmp(&a.1));
        let top_xp = skills.first().map_or(1., |(_, xp)| xp.max(1.));
        let rates = row().children(Rate::ALL.map(|metric| {
            panel()
                .min_w(px(130.))
                .flex_1()
                .child(label(metric.label()))
                .child(
                    div().text_xl().text_color(rgb(GOLD)).child(
                        p.recent_rate(metric)
                            .map_or_else(|| "—".into(), |rate| format!("{rate:.0}")),
                    ),
                )
        }));
        let weekly = panel()
            .child(heading("This week"))
            .child(label(
                "Progress since Monday, compared with your previous recorded week and your best.",
            ))
            .children(p.weekly_records().map(|r| {
                let best = r.current > 0. && r.current >= r.best && r.last.is_some();
                column()
                    .gap_1()
                    .child(stat_line(
                        r.measure.label(),
                        format!(
                            "{:.0}{}",
                            r.current,
                            if best { " · Best week!" } else { "" }
                        ),
                    ))
                    .child(meter(
                        if r.best > 0. { r.current / r.best } else { 0. },
                        GOLD,
                    ))
                    .child(
                        label(format!(
                            "Previous week: {} · Best: {:.0}",
                            r.last
                                .map_or_else(|| "—".into(), |value| format!("{value:.0}")),
                            r.best,
                        ))
                        .text_sm()
                        .text_color(rgb(MUTED)),
                    )
            }));
        let charts = if self.narrow {
            column()
        } else {
            row().items_start()
        }
        .gap_3()
        .children(
            [Rate::Xp, Rate::Gold, Rate::Kills]
                .map(|metric| self.rate_chart(p, metric, cx).flex_1().min_w(px(165.))),
        );

        column()
            .gap_4()
            .child(heading("Statistics"))
            .child(label(
                "Recent hourly averages · from the latest sample, taken every five minutes",
            ))
            .child(rates)
            .child(charts)
            .child(weekly)
            .child(
                panel()
                    .child(heading("XP by skill"))
                    .children(skills.into_iter().map(|(skill, xp)| {
                        column()
                            .gap_1()
                            .child(stat_line(
                                &format!("{} · Level {}", skill.name, p.level(&skill.id)),
                                format!("{xp:.0} XP"),
                            ))
                            .child(meter(xp / top_xp, GOLD))
                    })),
            )
            .child(heading("Records"))
            .children(lifetime_blocks(p))
    }

    fn rate_chart(&self, p: &Player, metric: Rate, cx: &Context<Self>) -> Div {
        let data = p.rate_history(metric);
        let card = panel().child(heading(format!("{} · Last 24 hours", metric.label())));
        if data.len() < 2 {
            return card.child(label("Not enough samples to draw a chart yet."));
        }
        let opened = self.stats_table == Some(metric);
        let peak = data.iter().map(|(_, value)| *value).fold(0., f64::max);
        let first_at = data[0].0;
        let (last_at, latest) = data[data.len() - 1];
        let span = last_at - first_at;
        let points: Vec<_> = data
            .iter()
            .map(|&(at, value)| {
                (
                    ((at - first_at) as f64 / span as f64) as f32,
                    (value / peak.max(1.)) as f32,
                )
            })
            .collect();
        let plot = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let mut path = PathBuilder::stroke(px(2.));
                for (i, &(x, y)) in points.iter().enumerate() {
                    let pos = point(
                        bounds.left() + px(2.) + (bounds.size.width - px(4.)) * x,
                        bounds.top() + px(2.) + (bounds.size.height - px(4.)) * (1. - y),
                    );
                    if i == 0 {
                        path.move_to(pos);
                    } else {
                        path.line_to(pos);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(GOLD));
                }
            },
        )
        .w_full()
        .h(px(80.));
        card.child(plot)
            .child(label(format!("Latest: {latest:.0} · Peak: {peak:.0}")))
            .child(button(
                cx,
                format!("stats-table:{}", metric.label()),
                format!(
                    "{} {} data",
                    if opened { "Hide" } else { "Show" },
                    metric.label()
                ),
                true,
                opened,
                move |shell, _, cx| {
                    shell.stats_table = (!opened).then_some(metric);
                    cx.notify();
                },
            ))
            .children(opened.then(|| {
                column().children(data.into_iter().rev().map(|(at, value)| {
                    let minute = (at.div_euclid(60_000) + i64::from(p.calendar.offset_minutes))
                        .rem_euclid(1440);
                    stat_line(
                        &format!(
                            "{} {:02}:{:02}",
                            p.calendar.local_day(at),
                            minute / 60,
                            minute % 60
                        ),
                        format!("{value:.1}"),
                    )
                }))
            }))
    }
}

fn stat_line(name: &str, value: String) -> Div {
    row()
        .justify_between()
        .child(label(name.to_owned()))
        .child(label(value).text_color(rgb(INK)))
}

fn lifetime_blocks(p: &Player) -> [Div; 6] {
    let s = &p.stats;
    let [fine, superior, master] = s.crafted_quality;
    let seconds = s.seconds as u64;
    let pages = &DATA.compendium.pages;
    let ratio = |n: usize, total: usize| format!("{n} / {total}");
    let gold = |n: u64| format!("{n} gold");
    let block = |title: &str, rows: &[(&str, String)]| {
        panel().child(heading(title.to_owned())).children(
            rows.iter()
                .map(|(name, value)| stat_line(name, value.clone())),
        )
    };
    [
        block(
            "General",
            &[
                (
                    "Time played",
                    format!(
                        "{}h {}m {}s",
                        seconds / 3600,
                        seconds % 3600 / 60,
                        seconds % 60
                    ),
                ),
                ("Hero actions", s.actions.to_string()),
                ("Gold earned", gold(s.earned)),
                (
                    "Achievements",
                    ratio(p.story.achievements.len(), DATA.achievements.len()),
                ),
                ("Deaths", s.deaths.to_string()),
                ("Rebirths", p.aether.count.to_string()),
            ],
        ),
        block(
            "Combat",
            &[
                ("Kills", s.kills.to_string()),
                ("Elites", s.elites.to_string()),
                ("Superiors", s.superiors.to_string()),
                ("Best kill streak", p.best_hunt_streak().to_string()),
                ("Dungeon clears", s.dungeons.to_string()),
                ("Highest Tower floor", p.tower.best.to_string()),
                ("Tower guardians", p.tower.cleared.len().to_string()),
                ("Slayer tasks", p.slayer.completed.to_string()),
                (
                    "Weekly bosses slain",
                    ratio(p.weekly.slain.len(), DATA.weekly.bosses.len()),
                ),
            ],
        ),
        block(
            "Gathering and thieving",
            &[
                ("Harvests", s.harvests.to_string()),
                ("Bountiful harvests", s.bountiful.to_string()),
                (
                    "Hybrids discovered",
                    ratio(p.farm.hybrids.len(), DATA.farm.hybrids.len()),
                ),
                ("Fish caught", s.fish.to_string()),
                ("Heists", p.thief.done.values().sum::<u64>().to_string()),
                ("Times jailed", p.thief.jailed.to_string()),
                ("Fenced", gold(p.thief.fenced)),
            ],
        ),
        block(
            "Crafting and compendium",
            &[
                ("Fine rolls", fine.to_string()),
                ("Superior rolls", superior.to_string()),
                ("Masterwork rolls", master.to_string()),
                (
                    "Distinct masterworks",
                    ratio(
                        p.masterworks(),
                        DATA.compendium.crafted.values().flatten().count(),
                    ),
                ),
                (
                    "Codex items",
                    ratio(
                        pages.iter().map(|page| p.page_count(page)).sum(),
                        pages.iter().map(|page| page.items.len()).sum(),
                    ),
                ),
                (
                    "Codex pages claimed",
                    p.compendium.pages_claimed.len().to_string(),
                ),
            ],
        ),
        block(
            "Town, tavern and guilds",
            &[
                ("Staff actions", s.worker_actions.to_string()),
                ("Wages", gold(s.wages.round() as u64)),
                ("Expeditions", s.expeditions.to_string()),
                ("Orders", s.orders.to_string()),
                ("Patrons", s.patrons.to_string()),
                ("Guests", s.guests.to_string()),
                ("Tavern reputation", p.tavern.reputation.to_string()),
                ("Dice net", format!("{:+} gold", p.tavern.dice.net)),
                (
                    "Best guild rank",
                    p.best_guild_rank()
                        .map_or("—", |rank| DATA.guilds.ranks[rank].name.as_str())
                        .into(),
                ),
                ("Guild contracts", p.guilds.contracts_done.to_string()),
                ("Church favour", p.favour_level().to_string()),
            ],
        ),
        block(
            "Story and omens",
            &[
                (
                    "Chapters",
                    ratio(
                        DATA.story
                            .chapters
                            .iter()
                            .filter(|chapter| p.chapter_unlocked(&chapter.id))
                            .count(),
                        DATA.story.chapters.len(),
                    ),
                ),
                ("Omens seen", p.omens.seen.values().sum::<u64>().to_string()),
                (
                    "Wishes made",
                    p.omens.wishes.values().sum::<u64>().to_string(),
                ),
            ],
        ),
    ]
}
