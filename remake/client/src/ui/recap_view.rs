use super::{GameShell, button, column, game::meter, heading, icon, label, panel, row, theme::*};
use crabgame_engine::{
    Recap,
    catalog::DATA,
    recap::{MomentKind, OfflineActivity},
};
use gpui::{Context, Div, Role, div, prelude::*, px};

impl GameShell {
    pub(super) fn recap_view(&self, cx: &Context<Self>) -> Div {
        let ready = self.pending.is_none();
        let mut card =
            panel().child(heading("While you were away").aria_label("While you were away"));
        if let Some(report) = &self.recap {
            card = card
                .child(label(format!(
                    "Away for {} · {} of {} credited{}",
                    duration(report.away),
                    duration(report.credited),
                    duration(report.cap.max(report.credited)),
                    if report.capped {
                        " · Offline limit reached"
                    } else {
                        ""
                    },
                )))
                .child(meter(
                    if report.cap > 0. {
                        report.credited / report.cap
                    } else {
                        0.
                    },
                    GOLD,
                ))
                .child(label(activity(report)))
                .children(
                    report
                        .stop_reason
                        .as_deref()
                        .or(report
                            .stopped
                            .then_some("The activity ended while you were away."))
                        .map(|text| {
                            label(text.to_owned())
                                .id("recap-stop")
                                .role(Role::Status)
                                .aria_label(text.to_owned())
                        }),
                )
                .child(
                    div()
                        .id("recap-results")
                        .max_h(px(345.))
                        .overflow_y_scroll()
                        .child(details(report, self.recap_show_all, cx)),
                );
        }
        card.child(label("These gains are already saved.")).child(
            button(
                cx,
                "recap-continue",
                "Continue",
                ready,
                true,
                |ui, _, cx| ui.cancel(cx),
            )
            .aria_label("Continue after recap"),
        )
    }
}

fn activity(r: &Recap) -> String {
    match &r.activity {
        Some(OfflineActivity::Skill { skill, action }) => {
            let name = DATA.skill(skill).map_or(skill.as_str(), |s| &s.name);
            let recipe = DATA
                .action(skill, action)
                .map_or(action.as_str(), |a| &a.name);
            format!("Training {name}: {recipe}")
        }
        Some(OfflineActivity::Combat { name }) => format!("Fighting {name}"),
        Some(OfflineActivity::Tower { floor }) => {
            format!("Climbing the Endless Tower from floor {floor}")
        }
        None => "No foreground activity at departure.".into(),
    }
}

fn details(r: &Recap, expanded: bool, cx: &Context<GameShell>) -> Div {
    let counters = [
        ("Gold earned", r.gold),
        ("Experience", r.xp.values().filter(|xp| **xp > 0.).sum()),
        ("Defeats", r.kills as f64),
        ("Tower tokens", r.tower_tokens as f64),
        ("Food eaten", r.eaten as f64),
        ("Deaths", r.deaths as f64),
        ("Expeditions completed", r.expeditions as f64),
    ];
    // A report from before ordered moments were added still has the old totals.
    let legacy = r.moments.is_empty();
    let highlights: Vec<_> = r
        .achievements
        .iter()
        .filter(|_| legacy)
        .filter_map(|id| {
            DATA.achievements
                .iter()
                .find(|a| a.id == *id)
                .map(|a| format!("Achievement: {}", a.name))
        })
        .chain(r.chapters.iter().filter(|_| legacy).filter_map(|id| {
            DATA.story
                .chapters
                .iter()
                .find(|c| c.id == *id)
                .map(|c| format!("Journal: {}", c.title))
        }))
        .chain(
            r.mythics
                .iter()
                .filter(|_| legacy)
                .map(|(id, n)| format!("Rare find: {n} × {}", DATA.label(id))),
        )
        .chain(r.eggs.iter().filter(|_| legacy).map(|(id, n)| {
            let pet = DATA.pets.pet(id).map_or(id.as_str(), |p| &p.name);
            format!("Pet egg: {n} × {pet}")
        }))
        .collect();
    let mut xp: Vec<_> = r.xp.iter().filter(|(_, n)| **n > 0.).collect();
    xp.sort_by(|a, b| b.1.total_cmp(a.1));
    let highest = xp.first().map_or(1., |(_, n)| **n);
    let tiles = counters.iter().any(|(_, n)| *n > 0.).then(|| {
        row().children(
            counters
                .into_iter()
                .filter(|(_, n)| *n > 0.)
                .map(|(title, n)| {
                    panel()
                        .gap_1()
                        .child(label(title))
                        .child(label(format!("{n:.0}")).text_color(rgb(GOLD)))
                }),
        )
    });
    let empty = tiles.is_none()
        && r.hero_level.is_none()
        && r.moments.is_empty()
        && highlights.is_empty()
        && xp.is_empty()
        && r.items.is_empty();
    column()
        .children(empty.then(|| label("No gains or supplies used during this settlement.")))
        .children(tiles)
        .children(
            r.hero_level
                .as_ref()
                .map(|gain| label(format!("Hero level: {} → {}", gain.from, gain.to))),
        )
        .children((!r.moments.is_empty()).then(|| moments(r, expanded, cx)))
        .children((!highlights.is_empty()).then(|| {
            column()
                .gap_1()
                .child(heading("Highlights"))
                .children(highlights.into_iter().map(label))
        }))
        .children((!xp.is_empty()).then(|| {
            column()
                .gap_1()
                .child(heading("Experience by skill"))
                .children(xp.into_iter().map(|(id, n)| {
                    let name = DATA.skill(id).map_or(id.as_str(), |s| &s.name);
                    let levels = r.levels.get(id).map_or_else(String::new, |gain| {
                        format!(" · Lv. {} → {}", gain.from, gain.to)
                    });
                    column()
                        .gap_1()
                        .child(label(format!("{name} · +{n:.1} XP{levels}")))
                        .child(meter(n / highest, GOLD))
                }))
        }))
        .children(
            [("Items gained", true), ("Items used", false)]
                .into_iter()
                .filter_map(|(title, positive)| {
                    let items: Vec<_> = r
                        .items
                        .iter()
                        .filter(|(_, n)| (**n > 0) == positive)
                        .collect();
                    (!items.is_empty()).then(|| {
                        column()
                            .gap_1()
                            .child(heading(title))
                            .children(items.into_iter().map(|(id, n)| {
                                label(format!("{} × {}", n.unsigned_abs(), DATA.label(id)))
                            }))
                    })
                }),
        )
}

fn moments(r: &Recap, expanded: bool, cx: &Context<GameShell>) -> Div {
    const FIRST_PAGE: usize = 8;
    let count = r.moments.len();
    let shown = if expanded { count } else { FIRST_PAGE };
    column()
        .gap_1()
        .child(heading("Notable moments").aria_label("Notable moments"))
        .children(r.moments.iter().take(shown).enumerate().map(|(i, moment)| {
            let text = if moment.count > 1 {
                format!("{} ×{}", moment.text, moment.count)
            } else {
                moment.text.clone()
            };
            let shade = match moment.kind {
                MomentKind::Mythic | MomentKind::Rare => GOLD,
                MomentKind::Success => 0x75b692,
                MomentKind::Warning => 0xd86e68,
            };
            row().child(icon(&moment.icon, shade, 16.)).child(
                label(text.clone())
                    .id(("recap-moment", i))
                    .role(Role::Status)
                    .aria_label(text),
            )
        }))
        .children((count > FIRST_PAGE).then(|| {
            button(
                cx,
                "recap-expand-moments",
                if expanded {
                    "Show fewer moments".into()
                } else {
                    format!("Show all {count} moments")
                },
                true,
                expanded,
                |ui, _, cx| {
                    ui.recap_show_all = !ui.recap_show_all;
                    cx.notify();
                },
            )
        }))
}

pub(super) fn duration(seconds: f64) -> String {
    let s = seconds.max(0.).round() as u64;
    if s >= 3600 {
        format!("{}h {}m", s / 3600, s / 60 % 60)
    } else if s >= 60 {
        format!("{}m {}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}
