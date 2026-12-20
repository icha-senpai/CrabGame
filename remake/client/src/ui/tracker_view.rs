use super::{
    GameShell, Modal, button, column, game::meter, guild_view::task_title, heading, label,
    map_view::area_of, panel, row, tasks_view::description, theme::*,
};
use crabgame_engine::{
    Activity, Player,
    catalog::{DATA, Objective},
    guilds::Goal,
    hunt_board::monster_level,
};
use gpui::{Context, Div, Stateful, div, prelude::*, px};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    Story,
    Jobs,
    Tavern,
    Tasks,
}

impl Group {
    const ALL: [Self; 4] = [Self::Story, Self::Jobs, Self::Tavern, Self::Tasks];
    fn label(self) -> &'static str {
        match self {
            Self::Story => "Story",
            Self::Jobs => "Jobs",
            Self::Tavern => "Tavern",
            Self::Tasks => "Tasks",
        }
    }
}

#[derive(Clone, Copy)]
enum Target<'a> {
    Page(&'a str),
    Kill(&'a str),
    Skill(&'a str),
    Item(&'a str),
    Orders,
    Bar,
}

impl Target<'_> {
    fn route(self, p: &Player) -> String {
        match self {
            Self::Page(path) => path.into(),
            Self::Orders | Self::Bar => "/tavern".into(),
            Self::Kill(id) => {
                area_of(id).map_or_else(|| "/combat".into(), |a| format!("/combat/{}", a.id))
            }
            Self::Skill("slayer") => "/slayer".into(),
            Self::Skill("attack" | "strength" | "defense" | "ranged" | "magic" | "hitpoints") => {
                "/combat".into()
            }
            Self::Skill(id) => format!("/skill/{id}"),
            Self::Item(id) => {
                let id = DATA
                    .item(id)
                    .and_then(|item| item.base.as_deref())
                    .unwrap_or(id);
                let makers = || {
                    DATA.actions.iter().filter(|a| {
                        a.out.contains_key(id)
                            || a.catch.as_ref().is_some_and(|fish| fish.contains_key(id))
                    })
                };
                if let Some(a) = makers().find(|a| p.can_start(a)) {
                    return Self::Skill(&a.skill).route(p);
                }
                if DATA
                    .crops
                    .get(id)
                    .is_some_and(|crop| p.level("farming") >= crop.lvl)
                {
                    return "/skill/farming".into();
                }
                if let Some((area, _)) = DATA
                    .areas
                    .iter()
                    .filter(|a| p.area_open(a))
                    .flat_map(|a| a.monsters.iter().map(move |m| (a, m)))
                    .filter(|(_, m)| {
                        m.slayer.is_none_or(|level| p.level("slayer") >= level)
                            && monster_level(m) <= u64::from(p.combat_level()) + 3
                    })
                    .filter_map(|(a, m)| {
                        m.drops.iter().find(|d| d.item == id).map(|d| (a, d.chance))
                    })
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                {
                    return format!("/combat/{}", area.id);
                }
                if DATA
                    .shop
                    .iter()
                    .any(|group| group.items.iter().any(|(item, _)| item == id))
                {
                    return "/shop".into();
                }
                makers()
                    .next()
                    .map_or_else(|| "/inventory".into(), |a| Self::Skill(&a.skill).route(p))
            }
        }
    }
}

struct Entry<'a> {
    group: Group,
    source: String,
    label: String,
    progress: Option<(f64, f64)>,
    ready: bool,
    target: Target<'a>,
}

fn counter(key: &str) -> Target<'static> {
    match key {
        "fish" => Target::Skill("fishing"),
        "harvest" | "bountiful" | "hybrids" => Target::Skill("farming"),
        "heists" => Target::Skill("thieving"),
        "orders" => Target::Orders,
        "patrons" => Target::Bar,
        "contracts" | "guildRank" => Target::Page("/guilds"),
        "superiors" | "slayer" => Target::Page("/slayer"),
        "guardians" | "tower" => Target::Page("/tower"),
        "fest" => Target::Page("/festival"),
        "actions" | "gold" => Target::Skill("mining"),
        "kills" | "elites" | "elite" | "dungeon" => Target::Page("/combat"),
        _ => Target::Page("/quests"),
    }
}

fn monster_name(id: &str) -> &str {
    DATA.monster(id).map_or(id, |m| m.name.as_str())
}

fn entries(p: &Player) -> Vec<Entry<'_>> {
    let mut entries = vec![];
    let mut quest_ready = false;
    for q in DATA
        .quests
        .iter()
        .filter(|q| p.quests.get(&q.id).is_some_and(|s| !s.done))
    {
        if p.quest_ready(q) {
            quest_ready = true;
            entries.push(Entry {
                group: Group::Story,
                source: q.name.clone(),
                label: "Turn in quest".into(),
                progress: None,
                ready: true,
                target: Target::Page("/quests"),
            });
            continue;
        }
        for o in &q.obj {
            let (n, max) = p.objective(q, o);
            if n >= max {
                continue;
            }
            let (label, target) = match o {
                Objective::Item { item, .. } => {
                    (format!("Collect {}", DATA.label(item)), Target::Item(item))
                }
                Objective::Kill { monster, .. } => (
                    format!("Defeat {}", monster_name(monster)),
                    Target::Kill(monster),
                ),
                Objective::Level { skill, .. } => (
                    format!(
                        "Train {}",
                        DATA.skill(skill).map_or(skill.as_str(), |s| &s.name)
                    ),
                    Target::Skill(skill),
                ),
                Objective::Tower { .. } => ("Climb the Endless Tower".into(), counter("tower")),
                Objective::Slayer { .. } => ("Complete Slayer tasks".into(), counter("slayer")),
                Objective::Stat { key, .. } | Objective::Reach { key, .. } => {
                    (format!("Progress: {key}"), counter(key))
                }
            };
            entries.push(Entry {
                group: Group::Story,
                source: q.name.clone(),
                label,
                progress: Some((n as f64, max as f64)),
                ready: false,
                target,
            });
        }
    }
    if !quest_ready && let Some(goal) = p.next_goal() {
        entries.push(Entry {
            group: Group::Story,
            source: "Journal".into(),
            label: goal.text,
            progress: None,
            ready: p.can_end(),
            target: Target::Page(goal.route),
        });
    }
    for m in p
        .company
        .members
        .iter()
        .filter(|m| m.trust == 100 && !m.quest_done)
    {
        let Some(q) = m.unique().map(|u| &u.quest) else {
            continue;
        };
        let (label, target) = q.kill.as_deref().map_or_else(
            || ("Complete guild affairs".into(), Target::Page("/guilds")),
            |id| (format!("Defeat {}", monster_name(id)), Target::Kill(id)),
        );
        entries.push(Entry {
            group: Group::Jobs,
            source: m.name.clone(),
            label,
            progress: Some((m.quest_count as f64, q.n as f64)),
            ready: false,
            target,
        });
    }
    if let Some(t) = &p.slayer.task {
        let id = &t.offer.monster;
        entries.push(Entry {
            group: Group::Jobs,
            source: "Slayer assignment".into(),
            label: format!("Defeat {}", monster_name(id)),
            progress: Some((
                t.offer.total.saturating_sub(t.left) as f64,
                t.offer.total as f64,
            )),
            ready: false,
            target: Target::Kill(id),
        });
    }
    if p.guilds.member.is_some() {
        for c in p.guilds.contracts.iter().filter(|c| !c.claimed) {
            let n = p.guild_progress(&c.task);
            let ready = n >= c.task.target;
            let target = if ready {
                Target::Page("/guilds")
            } else {
                match &c.task.goal {
                    Goal::Kill(id) => Target::Kill(id),
                    Goal::Xp(id) => Target::Skill(id),
                    Goal::Item(id) => Target::Item(id),
                    Goal::Talk(_) => Target::Page("/guilds"),
                    Goal::Kills | Goal::Elite | Goal::Dungeon => Target::Page("/combat"),
                    Goal::Gold => counter("gold"),
                    Goal::Slayer => counter("slayer"),
                    Goal::Fest => counter("fest"),
                }
            };
            entries.push(Entry {
                group: Group::Jobs,
                source: "Guild contract".into(),
                label: task_title(&c.task),
                progress: Some((n, c.task.target)),
                ready,
                target,
            });
        }
    }
    for o in p.tavern.orders.iter().filter(|o| !o.done) {
        let n = p.qty(&o.item);
        let ready = n >= o.qty;
        entries.push(Entry {
            group: Group::Tavern,
            source: "Tavern order".into(),
            label: format!("Deliver {}", DATA.label(&o.item)),
            progress: Some((n.min(o.qty) as f64, o.qty as f64)),
            ready,
            target: if ready {
                Target::Orders
            } else {
                Target::Item(&o.item)
            },
        });
    }
    for (name, tasks) in [
        ("Daily task", &p.tasks.daily),
        ("Weekly task", &p.tasks.weekly),
    ] {
        for t in tasks.iter().filter(|t| !t.claimed) {
            let n = p.task_progress(t);
            let ready = n >= t.target;
            let target = if ready {
                Target::Page("/quests")
            } else if let Some(skill) = t.skill.as_deref() {
                Target::Skill(skill)
            } else if matches!(t.kind.as_str(), "actions" | "gold")
                && let Some(Activity::Skill(a)) = &p.activity
            {
                Target::Skill(&a.skill)
            } else {
                counter(&t.kind)
            };
            entries.push(Entry {
                group: Group::Tasks,
                source: name.into(),
                label: description(t),
                progress: Some((n, t.target)),
                ready,
                target,
            });
        }
    }
    entries.sort_by_key(|e| !e.ready);
    entries
}

impl GameShell {
    pub(super) fn tracking_control(&self, p: &Player, cx: &Context<Self>) -> Stateful<Div> {
        let goals = entries(p);
        let ready = goals.iter().filter(|e| e.ready).count();
        button(
            cx,
            "tracking-open",
            "Tracking board",
            true,
            false,
            |ui, _, cx| {
                ui.modal = Some(Modal::Tracker);
                cx.notify();
            },
        )
        .children((p.presentation.goal_bar && !goals.is_empty()).then(|| {
            label(if ready > 0 {
                format!("{ready} ready")
            } else {
                goals.len().to_string()
            })
            .text_color(rgb(if ready > 0 { GOLD } else { MUTED }))
        }))
    }

    pub(super) fn tracking_view(&self, cx: &Context<Self>) -> Div {
        let Some(p) = &self.player else {
            return panel().child(label("No active hero."));
        };
        let goals = entries(p);
        let filter = self.tracking_filter;
        panel()
            .child(heading("Tracking board"))
            .child(
                row().children(
                    std::iter::once(None)
                        .chain(Group::ALL.map(Some))
                        .map(|group| {
                            let title = group.map_or("All objectives", Group::label);
                            let count = goals
                                .iter()
                                .filter(|e| group.is_none_or(|g| e.group == g))
                                .count();
                            button(
                                cx,
                                format!("tracking-filter:{title}"),
                                format!("{title} ({count})"),
                                group.is_none() || count > 0,
                                group == filter,
                                move |ui, _, cx| {
                                    ui.tracking_filter = group;
                                    cx.notify();
                                },
                            )
                            .aria_label(title)
                        }),
                ),
            )
            .child(
                div()
                    .id("tracking-list")
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .child(
                        column()
                            .children(
                                goals
                                    .is_empty()
                                    .then(|| label("No objectives are currently tracked.")),
                            )
                            .children(
                                Group::ALL
                                    .into_iter()
                                    .filter(|g| filter.is_none_or(|f| f == *g))
                                    .filter_map(|g| {
                                        let mut list = goals
                                            .iter()
                                            .enumerate()
                                            .filter(|(_, e)| e.group == g)
                                            .peekable();
                                        list.peek()?;
                                        Some(column().child(heading(g.label())).children(list.map(
                                            |(i, e)| {
                                                let route = e.target.route(p);
                                                let is_orders = matches!(e.target, Target::Orders);
                                                let is_bar = matches!(e.target, Target::Bar);
                                                column()
                                                    .gap_1()
                                                    .child(label(e.source.clone()).text_sm())
                                                    .child(button(
                                                        cx,
                                                        format!("tracking-entry:{i}"),
                                                        e.label.clone(),
                                                        true,
                                                        e.ready,
                                                        move |ui, _, cx| {
                                                            ui.modal = None;
                                                            if is_orders {
                                                                ui.town.open_orders();
                                                            }
                                                            if is_bar {
                                                                ui.town.open_bar();
                                                            }
                                                            ui.go(&route, cx);
                                                        },
                                                    ))
                                                    .children(e.ready.then(|| label("Ready")))
                                                    .children(e.progress.map(|(n, max)| {
                                                        column()
                                                            .gap_1()
                                                            .child(label(format!(
                                                                "{n:.0} / {max:.0}"
                                                            )))
                                                            .child(meter(
                                                                if max > 0. { n / max } else { 0. },
                                                                GOLD,
                                                            ))
                                                    }))
                                            },
                                        )))
                                    }),
                            ),
                    ),
            )
            .child(button(
                cx,
                "tracking-close",
                "Close tracking board",
                true,
                false,
                |ui, _, cx| ui.cancel(cx),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crabgame_engine::{
        Command, Draw, Profile,
        calendar::Calendar,
        hunt_board::{Offer, Task},
    };

    struct Fixed;
    impl Draw for Fixed {
        fn unit(&mut self) -> f64 {
            0.99
        }
    }

    #[test]
    fn tracks_unfinished_work_and_replaces_finished_quest_objectives_with_a_turn_in() {
        let mut p = Player::new(Profile {
            name: "Rowan".into(),
            ..Default::default()
        })
        .unwrap();
        p.calendar = Calendar::at(1_782_216_000_000, 0);
        p.initialise_story(&mut Fixed);
        p.apply(
            Command::AcceptQuest {
                id: "first_steps".into(),
            },
            &mut Fixed,
        )
        .unwrap();
        p.inventory.insert("copper_ore".into(), 10);
        p.slayer.task = Some(Task {
            offer: Offer {
                kind: "hunt".into(),
                monster: "rat".into(),
                total: 5,
            },
            left: 2,
        });
        let goals = entries(&p);
        let quest = goals
            .iter()
            .find(|g| matches!(g.target, Target::Item("tin_ore")))
            .unwrap();
        assert_eq!(quest.target.route(&p), "/skill/mining");
        assert!(
            !goals
                .iter()
                .any(|g| matches!(g.target, Target::Item("copper_ore")))
        );
        let slayer = goals
            .iter()
            .find(|g| g.source == "Slayer assignment")
            .unwrap();
        assert_eq!(slayer.progress, Some((3., 5.)));
        assert_eq!(slayer.target.route(&p), "/combat/forest");
        p.inventory.insert("tin_ore".into(), 10);
        let goals = entries(&p);
        assert!(goals[0].ready);
        assert_eq!(goals[0].target.route(&p), "/quests");
        assert!(!goals.iter().any(|g| g.source == "Journal"));
    }
}
