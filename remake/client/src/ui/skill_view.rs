use super::{
    game::{game_button, meter},
    wayfinding::{AnchorKind, Destination},
    *,
};
use crabgame_engine::{
    Activity,
    catalog::{Action, DATA},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
enum Status {
    #[default]
    All,
    Ready,
    Unlocked,
    Locked,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
enum Sort {
    #[default]
    Level,
    Rate,
    Name,
    Mastery,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Filters {
    section: Option<String>,
    material: Option<String>,
    status: Status,
    sort: Sort,
    list: bool,
}

impl Filters {
    fn matches(&self, p: &Player, a: &Action, q: &str) -> bool {
        self.section.as_ref().is_none_or(|s| s == &a.section)
            && self
                .material
                .as_ref()
                .is_none_or(|s| Some(s) == a.material.as_ref())
            && match self.status {
                Status::All => true,
                Status::Ready => p.can_start(a),
                // These are the reference filter definitions, not command validation.
                Status::Unlocked => p.level(&a.skill) >= a.lvl,
                Status::Locked => {
                    p.level(&a.skill) < a.lvl
                        || a.tool
                            .as_ref()
                            .is_some_and(|t| p.tool_tier(&t.r#type) < t.tier)
                }
            }
            && (q.is_empty()
                || a.name.to_lowercase().contains(q)
                || a.input
                    .keys()
                    .chain(a.out.keys())
                    .any(|id| DATA.label(id).to_lowercase().contains(q)))
    }

    fn clear(&mut self) {
        self.section = None;
        self.material = None;
        self.status = Status::All;
    }
}

pub(super) struct SkillUi {
    query: Entity<NameInput>,
    queue_batch: Entity<NameInput>,
    filters: BTreeMap<String, Filters>,
    technique: Option<&'static str>,
}

impl SkillUi {
    pub fn new(cx: &mut Context<GameShell>) -> Self {
        let query = cx.new(|cx| {
            NameInput::field(
                "skill-query",
                "Search actions",
                "Search actions or ingredients",
                80,
                cx,
            )
        });
        let queue_batch = cx.new(|cx| {
            let mut input =
                NameInput::field("skill-batch", "Queue batch size", "Batch size", 10, cx);
            input.set("5".into(), cx);
            input
        });
        for input in [&query, &queue_batch] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
        }
        let filters = device_preferences("skill-filters.json")
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            query,
            queue_batch,
            filters,
            technique: None,
        }
    }

    pub fn clear_search(&self, cx: &mut Context<GameShell>) {
        if !self.query.read(cx).text.is_empty() {
            self.query
                .update(cx, |field, cx| field.set(String::new(), cx));
        }
    }

    pub fn reveal(&mut self, p: &Player, skill: &str, id: &str, cx: &mut Context<GameShell>) {
        if let Some(a) = DATA.action(skill, id) {
            let q = self.query.read(cx).text.trim().to_lowercase();
            if !self
                .filters
                .get(skill)
                .cloned()
                .unwrap_or_default()
                .matches(p, a, &q)
            {
                self.clear_search(cx);
                if let Some(filter) = self.filters.get_mut(skill) {
                    filter.clear();
                }
                self.save();
            }
        }
    }

    fn save(&self) {
        if let Some(path) = device_preferences("skill-filters.json")
            && let Some(dir) = path.parent()
            && let Ok(bytes) = serde_json::to_vec(&self.filters)
            && std::fs::create_dir_all(dir).is_ok()
        {
            // Like browser local storage, filters still work when storage is unavailable.
            let _ = std::fs::write(path, bytes);
        }
    }
}

impl GameShell {
    pub(super) fn skill_browser(&self, p: &Player, skill: &str, cx: &Context<Self>) -> Div {
        let all: Vec<_> = DATA.actions.iter().filter(|a| a.skill == skill).collect();
        if all.is_empty() {
            return column();
        }
        let skill = all[0].skill.as_str();
        let filters = self.skills.filters.get(skill).cloned().unwrap_or_default();
        let q = self.skills.query.read(cx).text.trim().to_lowercase();
        let batch = self
            .skills
            .queue_batch
            .read(cx)
            .text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|n| *n > 0);
        let mut found: Vec<_> = all
            .iter()
            .copied()
            .filter(|a| filters.matches(p, a, &q))
            .collect();
        let rate = |a: &Action| a.xp * 3600. / p.action_time(a);
        match filters.sort {
            Sort::Level => {}
            Sort::Rate => found.sort_by(|a, b| rate(b).total_cmp(&rate(a))),
            Sort::Name => found.sort_by_cached_key(|a| a.name.to_lowercase()),
            Sort::Mastery => {
                found.sort_by_key(|a| std::cmp::Reverse(p.mastery_level(skill, &a.id)))
            }
        }
        let mut controls = panel()
            .child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(185.))
                            .child(self.skills.query.clone()),
                    )
                    .child(label("Queue batch size"))
                    .child(div().w(px(90.)).child(self.skills.queue_batch.clone())),
            )
            .child(
                row().child(label("Availability")).children(
                    [
                        (Status::All, "All actions"),
                        (Status::Ready, "Ready"),
                        (Status::Unlocked, "Unlocked"),
                        (Status::Locked, "Locked"),
                    ]
                    .into_iter()
                    .map(|(status, text)| {
                        filter_button(
                            cx,
                            skill,
                            "status",
                            text,
                            filters.status == status,
                            move |f| f.status = status,
                        )
                    }),
                ),
            )
            .child(
                row().child(label("Sort")).children(
                    [
                        (Sort::Level, "Level"),
                        (Sort::Rate, "XP/hour"),
                        (Sort::Name, "Name"),
                        (Sort::Mastery, "Mastery"),
                    ]
                    .into_iter()
                    .map(|(sort, text)| {
                        filter_button(cx, skill, "sort", text, filters.sort == sort, move |f| {
                            f.sort = sort
                        })
                    }),
                ),
            )
            .child(
                row()
                    .child(label("View"))
                    .child(filter_button(
                        cx,
                        skill,
                        "view",
                        "Cards",
                        !filters.list,
                        |f| f.list = false,
                    ))
                    .child(filter_button(
                        cx,
                        skill,
                        "view",
                        "List",
                        filters.list,
                        |f| f.list = true,
                    )),
            );
        for (title, material) in [("Section", false), ("Material", true)] {
            let mut keys: Vec<(&str, usize)> = Vec::new();
            for a in &all {
                let key = if material {
                    a.material.as_deref()
                } else {
                    Some(a.section.as_str())
                };
                if let Some(key) = key {
                    if let Some((_, n)) = keys.iter_mut().find(|(k, _)| *k == key) {
                        *n += 1;
                    } else {
                        keys.push((key, 1));
                    }
                }
            }
            if keys.len() < 2 {
                continue;
            }
            let selected = if material {
                &filters.material
            } else {
                &filters.section
            };
            controls = controls.child(
                row()
                    .child(label(title))
                    .child(filter_button(
                        cx,
                        skill,
                        title,
                        "Any",
                        selected.is_none(),
                        move |f| {
                            *(if material {
                                &mut f.material
                            } else {
                                &mut f.section
                            }) = None;
                        },
                    ))
                    .children(keys.into_iter().map(|(key, count)| {
                        filter_button(
                            cx,
                            skill,
                            title,
                            &format!("{key} ({count})"),
                            selected.as_deref() == Some(key),
                            move |f| {
                                let selected = if material {
                                    &mut f.material
                                } else {
                                    &mut f.section
                                };
                                *selected =
                                    (selected.as_deref() != Some(key)).then(|| key.to_owned());
                            },
                        )
                    })),
            );
        }
        let mut body = column().child(
            controls
                .child(
                    row()
                        .child(label(format!("{} of {} actions", found.len(), all.len())))
                        .children(DATA.techniques.skills.get(skill).map(|tech| {
                            button(
                                cx,
                                "skill-technique",
                                tech.name.clone(),
                                true,
                                self.skills.technique == Some(skill),
                                move |ui, _, cx| {
                                    ui.skills.technique =
                                        (ui.skills.technique != Some(skill)).then_some(skill);
                                    cx.notify();
                                },
                            )
                        }))
                        .children(
                            (!q.is_empty()
                                || filters.section.is_some()
                                || filters.material.is_some()
                                || filters.status != Status::All)
                                .then(|| {
                                    button(
                                        cx,
                                        "skill-clear",
                                        "Clear filters",
                                        true,
                                        false,
                                        move |ui, _, cx| {
                                            ui.skills.clear_search(cx);
                                            ui.skills
                                                .filters
                                                .entry(skill.into())
                                                .or_default()
                                                .clear();
                                            ui.skills.save();
                                            cx.notify();
                                        },
                                    )
                                }),
                        ),
                )
                .children(
                    (self.skills.technique == Some(skill))
                        .then(|| technique_view(p, skill))
                        .flatten(),
                ),
        );
        if found.is_empty() {
            return body.child(label("No actions match these filters."));
        }
        if filters.sort == Sort::Level {
            let mut sections: Vec<(&str, Vec<&'static Action>)> = Vec::new();
            for a in found {
                if let Some((_, actions)) = sections.iter_mut().find(|(s, _)| *s == a.section) {
                    actions.push(a);
                } else {
                    sections.push((&a.section, vec![a]));
                }
            }
            for (name, actions) in sections {
                body = body.child(heading(name.to_owned())).child(self.action_rows(
                    p,
                    actions,
                    filters.list,
                    batch,
                    cx,
                ));
            }
            body
        } else {
            body.child(self.action_rows(p, found, filters.list, batch, cx))
        }
    }

    fn action_rows(
        &self,
        p: &Player,
        actions: Vec<&'static Action>,
        list: bool,
        batch: Option<u32>,
        cx: &Context<Self>,
    ) -> Div {
        (if list { column() } else { row().items_start() }).children(
            actions
                .into_iter()
                .map(|a| self.action_card(p, a, list, batch, cx)),
        )
    }

    fn action_card(
        &self,
        p: &Player,
        a: &'static Action,
        list: bool,
        batch: Option<u32>,
        cx: &Context<Self>,
    ) -> Div {
        let active = match &p.activity {
            Some(Activity::Skill(s)) if s.action == a.id && s.skill == a.skill => Some(s),
            _ => None,
        };
        let ready = p.can_start(a);
        let duration = p.action_time(a);
        let xp = a.xp * p.xp_multiplier(&a.skill);
        let stats = label(format!(
            "Level {} · {:.1}s · {:.1} XP · {:.0} XP/hour · Mastery {}",
            a.lvl,
            duration,
            xp,
            xp * 3600. / duration,
            p.mastery_level(&a.skill, &a.id)
        ));
        let actions = row()
            .child(game_button(
                cx,
                format!("start-{}", a.id),
                format!(
                    "{} {}",
                    if active.is_some() { "Stop" } else { "Start" },
                    a.name
                ),
                ready || active.is_some(),
                active.is_some(),
                Command::StartSkill {
                    skill: a.skill.clone(),
                    action: a.id.clone(),
                },
            ))
            .child(
                game_button(
                    cx,
                    format!("queue-{}", a.id),
                    batch.map_or_else(|| "Enter batch size".into(), |n| format!("Queue ×{n}")),
                    batch.is_some() && p.level(&a.skill) >= a.lvl && p.queue.len() < 20,
                    false,
                    Command::Enqueue {
                        skill: a.skill.clone(),
                        action: a.id.clone(),
                        count: batch.unwrap_or(0),
                    },
                )
                .aria_label(batch.map_or_else(
                    || "Enter batch size".into(),
                    |n| format!("Queue {} ×{n}", a.name),
                )),
            );
        let mut card = panel()
            .gap_2()
            .child(
                row()
                    .child(icon(&a.icon, color(&a.tint), 21.))
                    .child(a.name.clone()),
            )
            .child(actions)
            .children(active.map(|s| meter(s.progress / duration, color(&a.tint))))
            .child(stats);
        if !list {
            card = card.w(px(247.));
        }
        let details = if list { row() } else { column().gap_1() };
        card = card.child(
            details
                .children(a.input.iter().map(|(id, n)| {
                    item_link(
                        cx,
                        a,
                        "in",
                        id,
                        format!("{}: {}/{n}", DATA.label(id), p.qty(id)),
                    )
                }))
                .children(a.out.iter().map(|(id, n)| {
                    item_link(
                        cx,
                        a,
                        "out",
                        id,
                        format!("Makes {} × {}", p.action_output(a, *n), DATA.label(id)),
                    )
                }))
                .children(a.gold.map(|[min, max]| label(format!("{min}–{max} gold"))))
                .children(
                    a.extra
                        .iter()
                        .map(|drop| label(format!("Possible: {}", DATA.label(&drop.item)))),
                ),
        );
        if let Err(reason) = p.skill_gate(a) {
            card = card.child(label(reason));
        } else {
            let [fine, superior, master] = p.quality_chances(a);
            let preserve = p.preserve_chance(a);
            let double = p.double_chance(a);
            card = card
                .children((!ready).then(|| label("Not enough materials")))
                .children((a.burn).then(|| label(format!("{:.1}% burn", p.burn_chance(a) * 100.))))
                .children(
                    a.fail
                        .as_ref()
                        .map(|_| label(format!("{:.1}% failure", p.failure_chance(a) * 100.))),
                )
                .children(
                    (double >= 0.005)
                        .then(|| label(format!("{:.1}% double output", double * 100.))),
                )
                .children(
                    (!a.input.is_empty() && preserve > 0.)
                        .then(|| label(format!("{:.1}% preserve materials", preserve * 100.))),
                )
                .children(a.quality.then(|| {
                    label(format!(
                        "Fine {:.1}% · Superior {:.1}% · Masterwork {:.1}%",
                        fine * 100.,
                        superior * 100.,
                        master * 100.
                    ))
                }));
        }
        self.point_at(AnchorKind::Action, &a.id, card)
    }
}

fn item_link(
    cx: &Context<GameShell>,
    a: &Action,
    kind: &str,
    id: &str,
    text: String,
) -> Stateful<Div> {
    let destination = Destination::at("/inventory", AnchorKind::BagItem, id);
    button(
        cx,
        format!("action-{}-{kind}-{id}", a.id),
        text,
        true,
        false,
        move |ui, _, cx| ui.go_to(&destination, cx),
    )
    .justify_start()
}

fn filter_button(
    cx: &Context<GameShell>,
    skill: &'static str,
    group: &str,
    text: &str,
    selected: bool,
    update: impl Fn(&mut Filters) + 'static,
) -> Stateful<Div> {
    button(
        cx,
        format!("skill-{group}-{text}"),
        text.to_owned(),
        true,
        selected,
        move |ui, _, cx| {
            update(ui.skills.filters.entry(skill.into()).or_default());
            ui.skills.save();
            ui.focus_cue = None;
            cx.notify();
        },
    )
}

fn technique_view(p: &Player, skill: &str) -> Option<Div> {
    let rules = &DATA.techniques;
    let mut content = column()
        .gap_1()
        .child(label(rules.skills.get(skill)?.desc.clone()));
    if let Some(rule) = DATA.momentum.get(skill) {
        let (stacks, remaining) = p.momentum_status(skill).unwrap_or((0, 0));
        let bonus = p.momentum_bonus(skill) * 100.;
        let effect = match skill {
            "cooking" => format!("{bonus:.1}% fewer burns"),
            "herblore" => format!("{bonus:.1}% chance of an extra batch"),
            _ => format!("+{bonus:.1}% action speed"),
        };
        return Some(
            content
                .child(label(if stacks > 0 {
                    format!(
                        "{stacks}/{} stacks · {effect} · cools in {}s",
                        rule.max,
                        (remaining + 999) / 1000
                    )
                } else {
                    format!(
                        "0/{} stacks · build momentum by repeating this skill",
                        rule.max
                    )
                }))
                .child(meter(f64::from(stacks) / f64::from(rule.max), GOLD)),
        );
    }
    content = match skill {
        "mining" => content.child(label(if p.vein == 0 {
            format!(
                "No active vein. Base chance per swing: {:.0}%.",
                rules.vein.chance * 100.
            )
        } else {
            format!(
                "{} bonus swings left · +{} ore before doubling",
                p.vein, rules.vein.extra
            )
        })),
        "woodcutting" => {
            let mut cuts: Vec<_> = p.fell.iter().filter(|(_, n)| **n > 0).collect();
            cuts.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
            content
                .children(cuts.is_empty().then(|| {
                    label(format!(
                        "No trees started. Fell a tree after {} cuts.",
                        rules.fell.cuts
                    ))
                }))
                .children(cuts.into_iter().filter_map(|(id, n)| {
                    Some(
                        column()
                            .gap_1()
                            .child(label(format!(
                                "{}: {n}/{} cuts",
                                DATA.action(skill, id)?.name,
                                rules.fell.cuts
                            )))
                            .child(meter(f64::from(*n) / f64::from(rules.fell.cuts), GOLD)),
                    )
                }))
        }
        "firemaking" => {
            let left = p.bonfire_until.saturating_sub(p.calendar.at).max(0) / 1000;
            content.child(label(if p.bonfire_until > p.calendar.at {
                format!(
                    "Burning · {}m {:02}s left · +{:.0}% XP and +{:.0}% Cooking speed",
                    left / 60,
                    left % 60,
                    DATA.bonfire.mods["xp"] * 100.,
                    DATA.bonfire.mods["speed.cooking"] * 100.
                )
            } else {
                "The hearth is cold.".into()
            }))
        }
        "runecrafting" => content
            .child(label(format!(
                "Resonating runes make {:.0}% extra.",
                rules.resonance_bonus * 100.
            )))
            .child(row().children(DATA.resonance.keys().map(|id| {
                label(format!(
                    "{}{}",
                    DATA.label(id),
                    if p.calendar.resonates(id) {
                        " · resonating"
                    } else {
                        ""
                    }
                ))
            }))),
        _ => content,
    };
    Some(content)
}
