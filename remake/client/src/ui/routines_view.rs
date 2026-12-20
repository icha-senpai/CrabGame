use super::{game::game_button, *};
use crabgame_engine::{
    catalog::DATA,
    routines::{RoutineCommand as Op, Rule, Template, Then, When},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Picker {
    When,
    Then,
    WhenItem,
    ThenItem,
    Weather,
    Skill,
    Action,
    Monster,
    Slayer,
}

impl GameShell {
    pub(super) fn routines_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let state = &p.routines;
        let room = state.rules.len() < DATA.routines.max;
        column().child(panel().child(row().justify_between().child(heading("Routines"))
                .child(rule_button(cx, "routines-enabled", if state.enabled { "Routines on" } else { "Routines off" }, true, state.enabled,
                    Op::Master { enabled: !state.enabled })))
            .child(label("The first available activity rule wins. Quick actions can run alongside it. Routines only run with the game open."))
            .child(label("Interrupting routines wait three minutes when you start something yourself."))
            .child(heading("Templates")).child(row().children(Template::ALL.into_iter().enumerate().map(|(i, template)| {
                let title = ["Cook when low", "Fish in rain", "Mine when idle", "Serve patrons", "Hunt omens", "Take a Slayer task", "Collect the yard", "Sell junk"][i];
                rule_button(cx, format!("routine-template-{i}"), title, room && p.routine_template(template).is_some(), false, Op::Template { template })
            }))))
            .child(row().justify_between().child(heading(format!("Rules · {} / {}", state.rules.len(), DATA.routines.max)))
                .child(rule_button(cx, "routine-add", "Add rule", room, false, Op::Add { when: When::Idle,
                    then: Then::Skill { skill: "mining".into(), action: "copper_ore".into() } })))
            .children(state.rules.iter().enumerate().map(|(i, r)| self.routine_rule(p, r, i, cx)))
            .child(panel().child(heading("Recent runs"))
                .children(state.log.is_empty().then(|| label("No routines have run.")))
                .children(state.log.iter().map(|entry| label(format!("{} → {} · {}s ago",
                    describe_when(&entry.when), describe_then(&entry.then), (p.calendar.at - entry.at).max(0) / 1000)))))
    }
    fn routine_rule(
        &self,
        p: &Player,
        rule: &Rule,
        index: usize,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = rule.id;
        let mut condition = row().child(label("If")).child(self.picker_button(
            cx,
            id,
            Picker::When,
            "Change condition",
        ));
        let mut action = row().child(label("Then")).child(self.picker_button(
            cx,
            id,
            Picker::Then,
            "Change action",
        ));
        match &rule.when {
            When::ItemBelow { item, n } | When::ItemAtLeast { item, n } => {
                let below = matches!(&rule.when, When::ItemBelow { .. });
                condition = condition
                    .child(self.picker_button(cx, id, Picker::WhenItem, DATA.label(item)))
                    .child(step_count(cx, *n, |n| Op::ChangeWhen {
                        id,
                        when: if below {
                            When::ItemBelow {
                                item: item.clone(),
                                n,
                            }
                        } else {
                            When::ItemAtLeast {
                                item: item.clone(),
                                n,
                            }
                        },
                    }));
            }
            When::Patrons { n } => {
                condition = condition.child(step_count(cx, *n, |n| Op::ChangeWhen {
                    id,
                    when: When::Patrons { n },
                }))
            }
            When::Weather { id: weather } => {
                condition = condition.child(
                    self.picker_button(
                        cx,
                        id,
                        Picker::Weather,
                        DATA.weathers
                            .iter()
                            .find(|w| &w.id == weather)
                            .map_or("", |w| &w.name),
                    ),
                )
            }
            _ => {}
        }
        match &rule.then {
            Then::Skill { skill, action: a } => {
                action = action
                    .child(self.picker_button(
                        cx,
                        id,
                        Picker::Skill,
                        DATA.skill(skill).map_or("", |s| &s.name),
                    ))
                    .child(self.picker_button(
                        cx,
                        id,
                        Picker::Action,
                        DATA.action(skill, a).map_or("", |a| &a.name),
                    ));
            }
            Then::Fight { monster } => {
                action = action.child(self.picker_button(
                    cx,
                    id,
                    Picker::Monster,
                    DATA.monster(monster).map_or("", |m| &m.name),
                ))
            }
            Then::Sell { item, n } => {
                action = action
                    .child(self.picker_button(cx, id, Picker::ThenItem, DATA.label(item)))
                    .child(label("Keep"))
                    .child(step_count(cx, *n, |n| Op::ChangeThen {
                        id,
                        then: Then::Sell {
                            item: item.clone(),
                            n,
                        },
                    }));
            }
            Then::SlayerTask { task } => {
                action = action.child(self.picker_button(cx, id, Picker::Slayer, task))
            }
            _ => {}
        }
        let status = if !rule.enabled || !p.routines.enabled {
            "Off"
        } else if !p.routine_holds(&rule.when) {
            "Waiting"
        } else if p.routine_blocked(&rule.then) {
            "Blocked"
        } else {
            "Condition holds now"
        };
        panel()
            .id(("routine", id as usize))
            .child(
                row()
                    .justify_between()
                    .child(label(format!("{} · {status}", index + 1)))
                    .child(label(rule.last.map_or_else(
                        || "Never run".into(),
                        |at| format!("Last ran {}s ago", (p.calendar.at - at).max(0) / 1000),
                    )))
                    .child(rule_button(
                        cx,
                        "rule-on",
                        if rule.enabled { "On" } else { "Off" },
                        true,
                        rule.enabled,
                        Op::Switch {
                            id,
                            enabled: !rule.enabled,
                        },
                    ))
                    .child(rule_button(
                        cx,
                        "rule-up",
                        "Move up",
                        index > 0,
                        false,
                        Op::Move { id, earlier: true },
                    ))
                    .child(rule_button(
                        cx,
                        "rule-down",
                        "Move down",
                        index + 1 < p.routines.rules.len(),
                        false,
                        Op::Move { id, earlier: false },
                    ))
                    .child(rule_button(
                        cx,
                        "rule-remove",
                        "Remove",
                        true,
                        false,
                        Op::Remove { id },
                    )),
            )
            .child(div().child(format!(
                "{} → {}",
                describe_when(&rule.when),
                describe_then(&rule.then)
            )))
            .child(condition.id("when-controls"))
            .child(action.id("then-controls"))
            .children(rule.then.changes_activity().then(|| {
                rule_button(
                    cx,
                    "allow-interrupt",
                    "May interrupt",
                    true,
                    rule.interrupt,
                    Op::Interrupt {
                        id,
                        enabled: !rule.interrupt,
                    },
                )
            }))
            .children(
                self.routine_picker
                    .filter(|(target, _)| *target == id)
                    .map(|(_, picker)| self.rule_options(p, rule, picker, cx)),
            )
    }
    fn picker_button(
        &self,
        cx: &Context<Self>,
        id: u64,
        kind: Picker,
        text: &str,
    ) -> Stateful<Div> {
        let current = self.routine_picker == Some((id, kind));
        button(
            cx,
            format!("select-{kind:?}"),
            text.to_owned(),
            true,
            current,
            move |ui, _, cx| {
                ui.routine_picker = (!current).then_some((id, kind));
                ui.routine_search
                    .update(cx, |input, cx| input.set(String::new(), cx));
                cx.notify();
            },
        )
    }
    fn rule_options(&self, p: &Player, rule: &Rule, picker: Picker, cx: &Context<Self>) -> Div {
        let id = rule.id;
        let when = |when| Op::ChangeWhen { id, when };
        let then = |then| Op::ChangeThen { id, then };
        let mine = || Then::Skill {
            skill: "mining".into(),
            action: "copper_ore".into(),
        };
        let lines: Vec<(String, bool, Op)> = match picker {
            Picker::When => [
                When::Always,
                When::Idle,
                When::ItemBelow {
                    item: "shrimp".into(),
                    n: 20,
                },
                When::ItemAtLeast {
                    item: "oak_logs".into(),
                    n: 100,
                },
                When::Weather { id: "rain".into() },
                When::Night,
                When::Day,
                When::Omen,
                When::Patrons { n: 1 },
                When::FarmReady,
                When::NoSlayerTask,
                When::Festival,
            ]
            .into_iter()
            .map(|w| (describe_when(&w), true, when(w)))
            .collect(),
            Picker::Then => [
                mine(),
                Then::Fight {
                    monster: "chicken".into(),
                },
                Then::HuntOmen,
                Then::Stop,
                Then::Serve,
                Then::Harvest,
                Then::CollectYard,
                Then::Sell {
                    item: "bones".into(),
                    n: 0,
                },
                Then::SellJunk,
                Then::SlayerTask {
                    task: "standard".into(),
                },
            ]
            .into_iter()
            .map(|t| (describe_then(&t), true, then(t)))
            .collect(),
            Picker::Weather => DATA
                .weathers
                .iter()
                .map(|w| {
                    (
                        w.name.clone(),
                        true,
                        when(When::Weather { id: w.id.clone() }),
                    )
                })
                .collect(),
            Picker::Skill => DATA
                .skills
                .iter()
                .filter_map(|s| {
                    let a = DATA
                        .actions
                        .iter()
                        .find(|a| a.skill == s.id && a.lvl <= p.level(&s.id))
                        .or_else(|| DATA.actions.iter().find(|a| a.skill == s.id))?;
                    Some((
                        s.name.clone(),
                        true,
                        then(Then::Skill {
                            skill: s.id.clone(),
                            action: a.id.clone(),
                        }),
                    ))
                })
                .collect(),
            Picker::Action => {
                let Then::Skill { skill, .. } = &rule.then else {
                    return column();
                };
                DATA.actions
                    .iter()
                    .filter(|a| &a.skill == skill)
                    .map(|a| {
                        (
                            format!("{} · Lv {}", a.name, a.lvl),
                            p.level(skill) >= a.lvl,
                            then(Then::Skill {
                                skill: skill.clone(),
                                action: a.id.clone(),
                            }),
                        )
                    })
                    .collect()
            }
            Picker::Monster => DATA
                .areas
                .iter()
                .flat_map(|a| {
                    a.monsters.iter().map(|m| {
                        (
                            format!("{} · {}", a.name, m.name),
                            true,
                            then(Then::Fight {
                                monster: m.id.clone(),
                            }),
                        )
                    })
                })
                .collect(),
            Picker::Slayer => DATA
                .slayer
                .kinds
                .iter()
                .map(|k| {
                    (
                        k.id.clone(),
                        true,
                        then(Then::SlayerTask { task: k.id.clone() }),
                    )
                })
                .collect(),
            Picker::WhenItem | Picker::ThenItem => {
                let mut items: Vec<_> = DATA
                    .items
                    .iter()
                    .filter(|(id, it)| !it.festival || p.qty(id) > 0)
                    .collect();
                items.sort_by(|(_, a), (_, b)| a.name.cmp(&b.name));
                items
                    .into_iter()
                    .map(|(item, it)| {
                        let op = match (&rule.when, &rule.then, picker) {
                            (When::ItemBelow { n, .. }, _, Picker::WhenItem) => {
                                when(When::ItemBelow {
                                    item: item.clone(),
                                    n: *n,
                                })
                            }
                            (When::ItemAtLeast { n, .. }, _, Picker::WhenItem) => {
                                when(When::ItemAtLeast {
                                    item: item.clone(),
                                    n: *n,
                                })
                            }
                            (_, Then::Sell { n, .. }, Picker::ThenItem) => then(Then::Sell {
                                item: item.clone(),
                                n: *n,
                            }),
                            _ => unreachable!("item picker requires item parameter"),
                        };
                        (it.name.clone(), true, op)
                    })
                    .collect()
            }
        };
        let filter = self.routine_search.read(cx).text.trim().to_lowercase();
        panel().child(self.routine_search.clone()).child(
            div()
                .id("routine-options")
                .max_h(px(205.))
                .overflow_y_scroll()
                .child(
                    row().children(
                        lines
                            .into_iter()
                            .enumerate()
                            .filter(|(_, (text, _, _))| text.to_lowercase().contains(&filter))
                            .map(|(i, (text, ready, op))| {
                                button(
                                    cx,
                                    format!("option-{i}"),
                                    text,
                                    ready,
                                    false,
                                    move |ui, _, cx| {
                                        ui.routine_picker = None;
                                        ui.send(
                                            Request::Game(Command::Routine { order: op.clone() }),
                                            Pending::Stay,
                                            cx,
                                        );
                                    },
                                )
                            }),
                    ),
                ),
        )
    }
}
fn describe_when(w: &When) -> String {
    match w {
        When::Always => "Always".into(),
        When::Idle => "Hero is idle".into(),
        When::ItemBelow { item, n } => format!("{} below {n}", DATA.label(item)),
        When::ItemAtLeast { item, n } => format!("{} at least {n}", DATA.label(item)),
        When::Weather { id } => format!("Weather: {id}"),
        When::Day => "During the day".into(),
        When::Night => "At night".into(),
        When::Omen => "An omen hunt is open".into(),
        When::Patrons { n } => format!("{n} patrons ready"),
        When::FarmReady => "Crops are ready".into(),
        When::NoSlayerTask => "No Slayer task".into(),
        When::Festival => "During a festival".into(),
    }
}
fn describe_then(t: &Then) -> String {
    match t {
        Then::Skill { skill, action } => DATA
            .action(skill, action)
            .map_or(action.as_str(), |a| &a.name)
            .to_owned(),
        Then::Fight { monster } => format!(
            "Fight {}",
            DATA.monster(monster).map_or(monster.as_str(), |m| &m.name)
        ),
        Then::Sell { item, n } => format!("Sell {} (keep {n})", DATA.label(item)),
        Then::SlayerTask { task } => format!("Take a {task} Slayer task"),
        Then::HuntOmen => "Hunt the omen creature".into(),
        Then::Stop => "Stop the activity".into(),
        Then::Serve => "Serve patrons".into(),
        Then::Harvest => "Harvest crops".into(),
        Then::CollectYard => "Collect the yard".into(),
        Then::SellJunk => "Sell junk".into(),
    }
}
fn step_count(cx: &Context<GameShell>, n: u64, op: impl Fn(u64) -> Op) -> Div {
    row()
        .child(label(n.to_string()))
        .children([-100i64, -10, -1, 1, 10, 100].into_iter().map(|delta| {
            let next = (n as i64 + delta).clamp(0, 999999) as u64;
            rule_button(
                cx,
                format!("routine-n{delta}"),
                format!("{delta:+}"),
                next != n,
                false,
                op(next),
            )
        }))
}
fn rule_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    enabled: bool,
    selected: bool,
    order: Op,
) -> Stateful<Div> {
    game_button(cx, id, text, enabled, selected, Command::Routine { order })
}
