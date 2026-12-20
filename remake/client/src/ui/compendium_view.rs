use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{catalog::DATA, compendium::CompendiumCommand};

impl GameShell {
    pub(super) fn compendium_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        const TABS: [&str; 5] = ["Creatures", "Items", "Masterworks", "Mythics", "Legends"];
        let rules = &DATA.compendium;
        let tabs = row().children(TABS.into_iter().enumerate().map(|(i, title)| {
            button(
                cx,
                format!("collection-{i}"),
                title,
                true,
                self.collection_tab == i,
                move |ui, _, cx| {
                    ui.collection_tab = i;
                    ui.scroll = gpui::ScrollHandle::new();
                    cx.notify();
                },
            )
            .role(Role::Tab)
        }));
        let body = match self.collection_tab {
            1 => column().children(rules.pages.iter().map(|page| {
                let found = p.page_count(page);
                let paid = p.compendium.pages_claimed.contains(&page.id);
                let total = page.items.len();
                panel()
                    .child(
                        row()
                            .justify_between()
                            .child(heading(page.id.replace('_', " ")))
                            .child(label(format!("{found} / {total} discovered")))
                            .child(claim(
                                cx,
                                format!("page-{}", page.id),
                                if paid {
                                    "Claimed".into()
                                } else {
                                    format!("Claim · {} gold", page.gold)
                                },
                                total > 0 && found == total && !paid,
                                CompendiumCommand::Page {
                                    id: page.id.clone(),
                                },
                            )),
                    )
                    .child(meter(found as f64 / total.max(1) as f64, GOLD))
                    .child(row().children(page.items.iter().map(|id| {
                        let it = &DATA.items[id];
                        let known = p.discoveries.contains(id);
                        chip()
                            .child(icon(
                                &it.icon,
                                if known {
                                    it.tint.as_deref().map_or(GOLD, color)
                                } else {
                                    MUTED
                                },
                                20.,
                            ))
                            .child(label(it.name.clone()).opacity(if known { 1. } else { 0.62 }))
                    })))
            })),
            2 => {
                let made = p.masterworks();
                column()
                    .child(heading(format!("{made} distinct masterworks")))
                    .child(row().children(rules.masterworks.iter().enumerate().map(
                        |(index, step)| {
                            let paid = p.compendium.milestones_claimed.contains(&index);
                            panel()
                                .w(px(166.))
                                .child(label(format!("{made} / {}", step.n)))
                                .child(meter(made as f64 / step.n as f64, GOLD))
                                .child(claim(
                                    cx,
                                    format!("master-{index}"),
                                    if paid {
                                        "Claimed".into()
                                    } else {
                                        format!("Claim · {} gold", step.gold)
                                    },
                                    !paid && made >= step.n,
                                    CompendiumCommand::Masterwork { index },
                                ))
                        },
                    )))
                    .children(rules.crafted.iter().map(|(skill, items)| {
                        panel()
                            .child(heading(
                                DATA.skill(skill)
                                    .map_or(skill.as_str(), |s| &s.name)
                                    .to_owned(),
                            ))
                            .child(row().children(items.iter().map(|id| {
                                let it = &DATA.items[id];
                                let grade = p.compendium.grades.get(id).copied().unwrap_or(0);
                                chip()
                                    .child(icon(
                                        &it.icon,
                                        if grade >= 3 { GOLD } else { MUTED },
                                        20.,
                                    ))
                                    .child(label(format!(
                                        "{} · {}",
                                        it.name,
                                        match grade {
                                            1 => "Fine",
                                            2 => "Superior",
                                            3.. => "Masterwork",
                                            _ => "—",
                                        }
                                    )))
                            })))
                    }))
            }
            3 => column()
                .child(heading(format!("{} mythics found", p.mythics.len())))
                .child(
                    row().items_start().children(
                        DATA.items
                            .iter()
                            .filter(|(_, it)| it.myth.is_some())
                            .map(|(id, it)| {
                                let qty = p.mythics.get(id).copied().unwrap_or(0);
                                panel()
                                    .w(px(202.))
                                    .child(
                                        row()
                                            .child(icon(
                                                if qty > 0 { &it.icon } else { "padlock" },
                                                if qty > 0 { GOLD } else { MUTED },
                                                24.,
                                            ))
                                            .child(if qty > 0 {
                                                it.name.clone()
                                            } else {
                                                "Undiscovered".into()
                                            }),
                                    )
                                    .child(label(format!(
                                        "{} · {qty} found",
                                        it.myth.as_deref().unwrap_or("")
                                    )))
                            }),
                    ),
                ),
            4 => self.legends_view(p),
            _ => column()
                .child(heading(format!(
                    "{} creatures seen · {} mastered",
                    p.beasts_seen(),
                    p.beasts_hunted()
                )))
                .children(rules.groups.iter().map(|g| {
                    let studied = p.group_studied(g);
                    let paid = p.compendium.groups_claimed.contains(&g.id);
                    panel()
                        .child(
                            row()
                                .justify_between()
                                .child(
                                    row()
                                        .child(icon(&g.icon, GOLD, 24.))
                                        .child(heading(g.name.clone())),
                                )
                                .child(label(format!("{studied} / {} studied", g.monsters.len())))
                                .child(claim(
                                    cx,
                                    format!("group-{}", g.id),
                                    if paid {
                                        "Claimed".into()
                                    } else {
                                        format!("Claim · {} gold", g.gold)
                                    },
                                    studied == g.monsters.len() && !paid,
                                    CompendiumCommand::Group { id: g.id.clone() },
                                )),
                        )
                        .child(
                            row()
                                .items_start()
                                .children(g.monsters.iter().filter_map(|id| {
                                    let m = DATA.monster(id)?;
                                    let knowledge = p.knowledge(m);
                                    let kills = p.bestiary.get(id).copied().unwrap_or(0);
                                    let next = p.knowledge_goals(m).get(knowledge).copied();
                                    Some(
                                        panel()
                                            .w(px(211.))
                                            .child(
                                                row()
                                                    .child(icon(
                                                        if knowledge > 0 {
                                                            &m.icon
                                                        } else {
                                                            "padlock"
                                                        },
                                                        if knowledge > 0 { GOLD } else { MUTED },
                                                        23.,
                                                    ))
                                                    .child(if knowledge > 0 {
                                                        m.name.clone()
                                                    } else {
                                                        "Unknown creature".into()
                                                    }),
                                            )
                                            .child(label(match next {
                                                Some(next) => format!("{kills}/{next} defeats"),
                                                None => format!("{kills} defeats · Mastered"),
                                            }))
                                            .children((knowledge > 0).then(|| {
                                                label(format!(
                                                    "{:.0} HP · {} weakness",
                                                    m.hp,
                                                    m.weak.as_deref().unwrap_or("no")
                                                ))
                                            }))
                                            .children((knowledge > 0).then(|| {
                                                let moves = if m.boss {
                                                    DATA.boss_moves
                                                        .get(id)
                                                        .into_iter()
                                                        .flatten()
                                                        .collect::<Vec<_>>()
                                                } else {
                                                    p.compendium
                                                        .moves
                                                        .get(id)
                                                        .into_iter()
                                                        .flatten()
                                                        .collect()
                                                };
                                                row().children(moves.into_iter().filter_map(|id| {
                                                    DATA.moves.get(id).map(|rule| {
                                                        row()
                                                            .child(icon(
                                                                &rule.icon,
                                                                color(&rule.color),
                                                                17.,
                                                            ))
                                                            .child(label(rule.name.clone()))
                                                    })
                                                }))
                                            }))
                                            .children(
                                                m.drops
                                                    .iter()
                                                    .filter(|d| {
                                                        knowledge >= 2
                                                            || p.compendium
                                                                .drops
                                                                .get(id)
                                                                .is_some_and(|drops| {
                                                                    drops.contains(&d.item)
                                                                })
                                                    })
                                                    .map(|d| {
                                                        label(if knowledge >= 2 {
                                                            format!(
                                                                "{} · {:.2}%",
                                                                DATA.label(&d.item),
                                                                d.chance * 100.
                                                            )
                                                        } else {
                                                            DATA.label(&d.item).into()
                                                        })
                                                    }),
                                            ),
                                    )
                                })),
                        )
                })),
        };
        column()
            .child(heading("Compendium"))
            .child(tabs)
            .child(body)
    }
}

fn claim(
    cx: &Context<GameShell>,
    id: String,
    title: String,
    ready: bool,
    order: CompendiumCommand,
) -> Stateful<Div> {
    game_button(cx, id, title, ready, false, Command::Compendium { order })
}

fn chip() -> Div {
    row()
        .flex_nowrap()
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(INSET))
}
