use super::{
    GameShell, Modal, button, column,
    game::meter,
    guild_view::task_title,
    heading, icon, label,
    map_view::area_of,
    panel, row,
    tasks_view::description,
    theme::*,
    wayfinding::{AnchorKind as A, Destination},
};
use crabgame_engine::{
    Activity, Player,
    catalog::{Action, DATA, Objective},
    guilds::Goal,
    hunt_board::monster_level,
};
use gpui::{Context, Div, Stateful, div, prelude::*, px};
use std::collections::BTreeMap;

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
pub(super) enum Target<'a> {
    Page(&'a str),
    Kill(&'a str),
    Skill(&'a str),
    Action(&'a str, &'a str),
    Item(&'a str),
    Hunt(u32),
    Quest(&'a str),
    Contract(u64),
    Order(usize),
    Task(bool, usize),
    Plots,
    Orders,
    Bar,
}

impl Target<'_> {
    pub(super) fn destination(self, p: &Player) -> Destination {
        match self {
            Self::Page(path) => Destination::page(path),
            Self::Quest(id) => Destination::at("/quests", A::Quest, id),
            Self::Contract(id) => Destination::at("/guilds", A::Contract, id.to_string()),
            Self::Order(index) => Destination::at("/tavern", A::Order, index.to_string()),
            Self::Task(weekly, index) => {
                Destination::at("/quests", A::Task, format!("{weekly}-{index}"))
            }
            Self::Plots => Destination::at("/skill/farming", A::Plots, ""),
            Self::Orders => Destination::at("/tavern", A::Orders, ""),
            Self::Bar => Destination::at("/tavern", A::Bar, ""),
            Self::Kill(id) => area_of(id).map_or_else(
                || Destination::page("/combat"),
                |area| {
                    let card = DATA
                        .dungeons
                        .iter()
                        .find(|d| d.boss.id == id)
                        .map_or(id, |d| &d.id);
                    Destination::at(format!("/combat/{}", area.id), A::Encounter, card)
                },
            ),
            Self::Hunt(slayer) => DATA
                .areas
                .iter()
                .filter(|a| p.area_open(a))
                .flat_map(|a| &a.monsters)
                .filter(|m| {
                    m.slayer.unwrap_or(0).max(slayer) <= p.level("slayer")
                        && monster_level(m) <= u64::from(p.combat_level()) + 2
                })
                .max_by_key(|m| monster_level(m))
                .map_or_else(
                    || Destination::page("/combat"),
                    |m| Self::Kill(&m.id).destination(p),
                ),
            Self::Skill("slayer") => Destination::page("/slayer"),
            Self::Skill("farming") => Self::Plots.destination(p),
            Self::Skill("attack" | "strength" | "defense" | "ranged" | "magic" | "hitpoints") => {
                Self::Hunt(0).destination(p)
            }
            Self::Skill(id) => {
                let actions = || {
                    DATA.actions
                        .iter()
                        .filter(|a| a.skill == id && a.festival.is_none() && p.action_unlocked(a))
                };
                let rate = |a: &Action| a.xp / p.action_time(a);
                actions()
                    .filter(|a| p.can_start(a))
                    .max_by(|a, b| rate(a).total_cmp(&rate(b)))
                    .or_else(|| actions().min_by_key(|a| a.lvl))
                    .map_or_else(
                        || Destination::page(format!("/skill/{id}")),
                        |a| action_destination(p, a),
                    )
            }
            Self::Action(skill, id) => DATA.action(skill, id).map_or_else(
                || Destination::page(format!("/skill/{skill}")),
                |a| action_destination(p, a),
            ),
            Self::Item(id) => item_destination(p, id),
        }
    }
}

fn action_destination(p: &Player, a: &Action) -> Destination {
    let mut destination = Destination::at(format!("/skill/{}", a.skill), A::Action, &a.id);
    destination.missing = a
        .input
        .iter()
        .filter(|(id, n)| p.qty(id) < **n)
        .map(|(id, _)| id.clone())
        .collect();
    if p.level(&a.skill) < a.lvl {
        destination.needed_level = Some((a.skill.clone(), a.lvl));
    }
    destination
}

fn crop_destination(p: &Player, id: &str, level: u32) -> Destination {
    let mut destination = Destination::at("/skill/farming", A::Crop, id);
    let seed = format!("{id}_seed");
    if p.qty(&seed) == 0 {
        destination.missing.push(seed);
    }
    if p.level("farming") < level {
        destination.needed_level = Some(("farming".into(), level));
    }
    destination
}

fn item_destination(p: &Player, item: &str) -> Destination {
    let id = DATA
        .item(item)
        .and_then(|item| item.base.as_deref())
        .unwrap_or(item);
    let makers = || {
        DATA.actions.iter().filter(|a| {
            a.festival.is_none()
                && (a.out.contains_key(id)
                    || a.catch.as_ref().is_some_and(|fish| fish.contains_key(id)))
        })
    };
    if let Some(a) = makers().find(|a| p.action_unlocked(a)) {
        return action_destination(p, a);
    }
    let crop = DATA.crops.get(id).filter(|crop| {
        !crop.festival
            && (!crop.hybrid || p.farm.hybrids.contains(id) || p.qty(&format!("{id}_seed")) > 0)
    });
    if let Some(crop) = crop.filter(|crop| p.level("farming") >= crop.lvl) {
        return crop_destination(p, id, crop.lvl);
    }
    let drops = || {
        DATA.areas
            .iter()
            .filter(|a| p.area_open(a))
            .flat_map(|a| &a.monsters)
            .filter(|m| m.slayer.is_none_or(|level| p.level("slayer") >= level))
            .filter_map(|m| m.drops.iter().find(|d| d.item == id).map(|d| (m, d.chance)))
    };
    if let Some((monster, _)) = drops()
        .filter(|(m, _)| monster_level(m) <= u64::from(p.combat_level()) + 3)
        .max_by(|a, b| a.1.total_cmp(&b.1))
    {
        return Target::Kill(&monster.id).destination(p);
    }
    if DATA
        .shop
        .iter()
        .any(|group| group.items.iter().any(|(item, _)| item == id))
    {
        return Destination::at("/shop", A::Shop, id);
    }
    if let Some(a) = makers()
        .filter(|a| p.level(&a.skill) < a.lvl)
        .min_by_key(|a| a.lvl - p.level(&a.skill))
    {
        let mut guide = Target::Skill(&a.skill).destination(p);
        guide.needed_level = Some((a.skill.clone(), a.lvl));
        return guide;
    }
    if let Some(a) = makers().next() {
        return action_destination(p, a);
    }
    if let Some((monster, _)) = drops().max_by(|a, b| a.1.total_cmp(&b.1)) {
        return Target::Kill(&monster.id).destination(p);
    }
    if let Some(crop) = crop {
        return crop_destination(p, id, crop.lvl);
    }
    Destination::at("/inventory", A::BagItem, item)
}

struct Entry<'a> {
    group: Group,
    mark: Option<MapMark>,
    source: String,
    label: String,
    progress: Option<(f64, f64)>,
    ready: bool,
    target: Target<'a>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum MapMark {
    Story,
    Quest,
    Slayer,
    Guild,
    Task,
}

impl MapMark {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Story => "quill-ink",
            Self::Quest => "scroll-unfurled",
            Self::Slayer => "death-skull",
            Self::Guild => "swords-emblem",
            Self::Task => "calendar",
        }
    }

    pub fn label(self, n: usize) -> String {
        let kind = match self {
            Self::Story => "story",
            Self::Quest => "quest",
            Self::Slayer => "Slayer",
            Self::Guild => "guild",
            Self::Task => "task",
        };
        format!("{n} {kind} objective{}", if n == 1 { "" } else { "s" })
    }
}

pub(super) fn region_marks(p: &Player) -> BTreeMap<String, BTreeMap<MapMark, usize>> {
    let mut regions = BTreeMap::<String, BTreeMap<MapMark, usize>>::new();
    let mut add = |target: Target<'_>, mark| {
        if let Some(region) = target.destination(p).route.strip_prefix("/combat/") {
            *regions
                .entry(region.to_owned())
                .or_default()
                .entry(mark)
                .or_default() += 1;
        }
    };
    for entry in entries(p).into_iter().filter(|entry| !entry.ready) {
        if let Some(mark) = entry.mark {
            add(entry.target, mark);
        }
    }
    if let Some(affair) = p.guilds.affair.as_ref().filter(|a| a.active) {
        for lead in &affair.leads {
            if let Goal::Kill(id) = &lead.goal
                && p.guild_progress(lead) < lead.target
            {
                add(Target::Kill(id), MapMark::Guild);
            }
        }
    }
    regions
}

fn counter(key: &str) -> Target<'static> {
    match key {
        "fish" => Target::Skill("fishing"),
        "harvest" | "bountiful" | "hybrids" => Target::Plots,
        "heists" => Target::Skill("thieving"),
        "orders" => Target::Orders,
        "patrons" => Target::Bar,
        "contracts" | "guildRank" => Target::Page("/guilds"),
        "superiors" | "slayer" => Target::Page("/slayer"),
        "guardians" | "tower" => Target::Page("/tower"),
        "fest" => Target::Page("/festival"),
        "actions" | "gold" => Target::Skill("mining"),
        "kills" | "elites" | "elite" => Target::Hunt(0),
        "dungeon" => Target::Page("/combat"),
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
                mark: Some(MapMark::Quest),
                source: q.name.clone(),
                label: "Turn in quest".into(),
                progress: None,
                ready: true,
                target: Target::Quest(&q.id),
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
                mark: Some(MapMark::Quest),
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
            mark: Some(MapMark::Story),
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
            mark: Some(MapMark::Quest),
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
            mark: Some(MapMark::Slayer),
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
                Target::Contract(c.id)
            } else {
                match &c.task.goal {
                    Goal::Kill(id) => Target::Kill(id),
                    Goal::Xp(id) => Target::Skill(id),
                    Goal::Item(id) => Target::Item(id),
                    Goal::Talk(_) => Target::Page("/guilds"),
                    Goal::Kills | Goal::Elite => Target::Hunt(0),
                    Goal::Dungeon => Target::Page("/combat"),
                    Goal::Gold => counter("gold"),
                    Goal::Slayer => counter("slayer"),
                    Goal::Fest => counter("fest"),
                }
            };
            entries.push(Entry {
                group: Group::Jobs,
                mark: Some(MapMark::Guild),
                source: "Guild contract".into(),
                label: task_title(&c.task),
                progress: Some((n, c.task.target)),
                ready,
                target,
            });
        }
    }
    for (index, o) in p.tavern.orders.iter().enumerate().filter(|(_, o)| !o.done) {
        let n = p.qty(&o.item);
        let ready = n >= o.qty;
        entries.push(Entry {
            group: Group::Tavern,
            mark: None,
            source: "Tavern order".into(),
            label: format!("Deliver {}", DATA.label(&o.item)),
            progress: Some((n.min(o.qty) as f64, o.qty as f64)),
            ready,
            target: if ready {
                Target::Order(index)
            } else {
                Target::Item(&o.item)
            },
        });
    }
    for (weekly, name, tasks) in [
        (false, "Daily task", &p.tasks.daily),
        (true, "Weekly task", &p.tasks.weekly),
    ] {
        for (index, t) in tasks.iter().enumerate().filter(|(_, t)| !t.claimed) {
            let n = p.task_progress(t);
            let ready = n >= t.target;
            let target = if ready {
                Target::Task(weekly, index)
            } else if let Some(skill) = t.skill.as_deref() {
                Target::Skill(skill)
            } else if matches!(t.kind.as_str(), "actions" | "gold")
                && let Some(Activity::Skill(a)) = &p.activity
            {
                Target::Action(&a.skill, &a.action)
            } else {
                counter(&t.kind)
            };
            entries.push(Entry {
                group: Group::Tasks,
                mark: Some(MapMark::Task),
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
        button(cx, "tracking-open", "", true, false, |ui, _, cx| {
            ui.modal = Some(Modal::Tracker);
            cx.notify();
        })
        .aria_label("Tracking board")
        .child(icon("scroll-unfurled", GOLD, 16.))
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
                                (!goals
                                    .iter()
                                    .any(|entry| filter.is_none_or(|group| entry.group == group)))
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
                                        Some(
                                            column().child(heading(g.label())).children(
                                                list.map(|(i, e)| tracking_row(p, e, i, cx)),
                                            ),
                                        )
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

fn tracking_row(p: &Player, entry: &Entry<'_>, index: usize, cx: &Context<GameShell>) -> Div {
    let destination = entry.target.destination(p);
    let needs = destination.missing.clone();
    let level = destination.needed_level.clone();
    column()
        .gap_1()
        .child(label(entry.source.clone()).text_sm())
        .child(button(
            cx,
            format!("tracking-entry:{index}"),
            entry.label.clone(),
            true,
            entry.ready,
            move |ui, _, cx| ui.go_to(&destination, cx),
        ))
        .children(entry.ready.then(|| label("Ready")))
        .children(entry.progress.map(|(n, max)| {
            column()
                .gap_1()
                .child(label(format!("{n:.0} / {max:.0}")))
                .child(meter(if max > 0. { n / max } else { 0. }, GOLD))
        }))
        .children(level.map(|(skill, lvl)| {
            label(format!(
                "Requires {} level {lvl}",
                DATA.skill(&skill).map_or(skill.as_str(), |s| &s.name),
            ))
        }))
        .children((!needs.is_empty()).then(|| {
            row()
                .child(label("Missing:"))
                .children(needs.into_iter().map(|item| {
                    let guide = Target::Item(&item).destination(p);
                    button(
                        cx,
                        format!("tracking-ingredient:{index}:{item}"),
                        DATA.label(&item).to_owned(),
                        true,
                        false,
                        move |ui, _, cx| ui.go_to(&guide, cx),
                    )
                }))
        }))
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
        assert_eq!(quest.target.destination(&p).route, "/skill/mining");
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
        assert_eq!(slayer.target.destination(&p).route, "/combat/forest");
        assert_eq!(region_marks(&p)["forest"][&MapMark::Slayer], 1);
        p.inventory.insert("tin_ore".into(), 10);
        let goals = entries(&p);
        assert!(goals[0].ready);
        assert_eq!(goals[0].target.destination(&p).route, "/quests");
        assert!(!goals.iter().any(|g| g.source == "Journal"));
    }

    #[test]
    fn ingredient_links_resolve_to_an_action_without_running_it() {
        let mut p = Player::new(Profile {
            name: "Rowan".into(),
            ..Default::default()
        })
        .unwrap();
        p.skill_xp.insert("smithing".into(), DATA.xp[7]);
        let sword = item_destination(&p, "bronze_sword");
        assert_eq!(sword.anchor, Some((A::Action, "bronze_sword".into())));
        assert_eq!(sword.missing, ["bronze_bar"]);
        let bars = item_destination(&p, &sword.missing[0]);
        assert_eq!(bars.anchor, Some((A::Action, "bronze_bar".into())));
        assert!(bars.missing.iter().any(|item| item == "tin_ore"));
        assert!(p.activity.is_none());
    }
}
