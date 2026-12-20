use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{catalog::DATA, tasks::Task};

impl GameShell {
    pub(super) fn daily_tasks_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let tasks = &p.tasks;
        column()
            .child(
                row()
                    .justify_between()
                    .child(heading("Tasks"))
                    .child(label(format!(
                        "Daily streak: {} · Best: {}",
                        p.daily_streak(),
                        tasks.best_streak
                    ))),
            )
            .child(
                row()
                    .items_start()
                    .children([false, true].into_iter().map(|weekly| {
                        let (title, key, rows) = if weekly {
                            ("Weekly tasks", &tasks.week, &tasks.weekly)
                        } else {
                            ("Daily tasks", &tasks.day, &tasks.daily)
                        };
                        let r = p.task_reward(weekly);
                        panel()
                            .flex_1()
                            .min_w(px(236.))
                            .child(heading(title))
                            .child(label(if weekly {
                                "Resets on Monday."
                            } else {
                                "Resets at local midnight."
                            }))
                            .children(rows.iter().enumerate().map(|(index, task)| {
                                let have = p.task_progress(task);
                                let card = panel()
                                    .gap_1()
                                    .child(label(description(task)))
                                    .child(meter(have / task.target, GOLD))
                                    .child(label(format!(
                                        "{have:.0} / {:.0} · {:.0} gold · {} token{}{}",
                                        task.target,
                                        r.gold,
                                        r.tokens,
                                        if r.tokens == 1 { "" } else { "s" },
                                        if weekly { " · Gem chest" } else { "" }
                                    )))
                                    .child(game_button(
                                        cx,
                                        format!("task-claim-{weekly}-{index}"),
                                        if task.claimed {
                                            "Claimed"
                                        } else {
                                            "Claim task"
                                        },
                                        !task.claimed && have >= task.target,
                                        false,
                                        Command::ClaimTask {
                                            weekly,
                                            index,
                                            key: key.clone(),
                                        },
                                    ));
                                self.point_at(
                                    super::wayfinding::AnchorKind::Task,
                                    &format!("{weekly}-{index}"),
                                    card,
                                )
                            }))
                    })),
            )
    }
}
pub(super) fn description(t: &Task) -> String {
    let body = match t.kind.as_str() {
        "xp" => {
            return format!(
                "Earn {} XP",
                t.skill
                    .as_deref()
                    .and_then(|id| DATA.skill(id))
                    .map_or("", |s| &s.name)
            );
        }
        "actions" => "Complete skill actions",
        "kills" => "Defeat creatures",
        "gold" => "Earn gold",
        "harvest" => "Harvest crops",
        "dungeon" => "Clear dungeons",
        "orders" => "Fill tavern orders",
        "slayer" => "Complete Slayer tasks",
        "fish" => "Catch fish",
        "elites" => "Defeat elites",
        "patrons" => "Serve patrons",
        "bountiful" => "Bring in bountiful harvests",
        "heists" => "Pull off clean heists",
        "contracts" => "Complete guild contracts",
        id => id,
    };
    body.into()
}
