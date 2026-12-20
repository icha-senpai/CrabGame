use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{
    aether::AetherCommand as Op,
    catalog::{DATA, Mods},
};

#[derive(Default)]
pub(super) struct AetherUi {
    tab: usize,
    race: Option<String>,
    trial: Option<String>,
    branch: usize,
    memento: Option<usize>,
}
impl GameShell {
    pub(super) fn aether_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let a = &p.aether;
        let toolbar = row().children(
            [
                "Rebirth",
                "Aether tree",
                "Gems",
                "Pacts",
                "Legacy",
                "Life record",
            ]
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                button(
                    cx,
                    format!("aether-tab-{i}"),
                    name,
                    true,
                    i == self.aether_ui.tab,
                    move |ui, _, cx| {
                        ui.aether_ui.tab = i;
                        cx.notify();
                    },
                )
                .role(Role::Tab)
            }),
        );
        column()
            .child(
                panel()
                    .child(row().child(icon("ankh", GOLD, 55.)).child(
                        column().child(heading("Ascension")).child(label(format!(
                            "{} Aether shards · {} earned · {} lives completed",
                            a.shards, a.total, a.count
                        ))),
                    ))
                    .child(toolbar),
            )
            .child(match self.aether_ui.tab {
                1 => self.aether_tree(p, cx),
                2 => self.aether_gems(p, cx),
                3 => self.aether_pacts(p, cx),
                4 => self.aether_legacy(p, cx),
                5 => self.aether_lives(p),
                _ => self.aether_rebirth(p, cx),
            })
    }
    fn aether_rebirth(&self, p: &Player, cx: &Context<Self>) -> Div {
        let rules = &DATA.aether;
        let race = self.aether_ui.race.as_deref().unwrap_or(&p.profile.race);
        let next = self.aether_ui.trial.as_deref();
        let gained = p.shards_for_ascension();
        let order = Op::Ascend {
            count: p.aether.count,
            race: race.into(),
            trial: next.map(str::to_owned),
        };
        panel().child(heading("Begin a new life"))
            .child(label("You keep lifetime collections, pets, companions and Aether upgrades. Skills, ordinary gear, quests and this life's progress start over."))
            .child(meter(f64::from(p.total_level())/f64::from(rules.minimum),GOLD))
            .child(label(format!("Total level {} / {} · {} base shards · {} on rebirth",p.total_level(),rules.minimum,p.base_shards(),gained)))
            .children(p.aether.trial.as_ref().and_then(|id|rules.trials.iter().find(|t|&t.id==id)).map(|t| {
                panel().child(label(format!("Current trial: {} · {}",t.name,t.desc)))
                    .child(confirm(cx,"aether-abandon","Give up trial",true,"Give up the trial?",
                        "The life continues without this rule or its completion reward.".into(),Op::GiveUp))
            }))
            .child(heading("Race in the next life"))
            .child(row().children(DATA.races.iter().map(|r|{
                let id=r.id.clone();
                button(cx,format!("rebirth-race-{id}"),r.name.clone(),true,r.id==race,move |ui,_,cx|{
                    ui.aether_ui.race=Some(id.clone());cx.notify();
                })
            })))
            .child(heading("Trial for the next life"))
            .child(button(cx,"aether-no-trial","No trial",true,next.is_none(),|ui,_,cx|{ui.aether_ui.trial=None;cx.notify();}))
            .child(row().items_start().children(rules.trials.iter().map(|t|{
                let id=t.id.clone();
                panel().w(px(220.)).child(row().child(icon(&t.icon,color(&t.color),21.)).child(t.name.clone()))
                    .child(label(t.desc.clone())).child(label(format!("Reward: {}",mods(&t.reward))))
                    .child(button(cx,format!("trial-{id}"),if p.aether.trials.contains_key(&t.id) {"Choose again"} else {"Choose trial"},
                        true,next==Some(&t.id),move |ui,_,cx|{ui.aether_ui.trial=Some(id.clone());cx.notify();}))
            })))
            .child(confirm(cx,"ascend-now","Ascend",p.can_ascend(),"Start a new life?",
                format!("This life ends and earns {gained} Aether shards. Your current skill levels, ordinary gear and unfinished quests will reset."),order))
    }
    fn aether_tree(&self, p: &Player, cx: &Context<Self>) -> Div {
        let r = &DATA.aether;
        let active = self.aether_ui.branch;
        let b = &r.branches[active];
        let spent = p.branch_spent(&b.id);
        let tone = color(&b.color);
        column()
            .child(row().children(r.branches.iter().enumerate().map(|(i, b)| {
                button(
                    cx,
                    format!("branch-{}", b.id),
                    words(&b.id),
                    true,
                    i == active,
                    move |ui, _, cx| {
                        ui.aether_ui.branch = i;
                        cx.notify();
                    },
                )
            })))
            .child(
                panel()
                    .child(row().child(icon(&b.icon, tone, 32.)).child(heading(format!(
                        "{} · {spent} shards invested",
                        words(&b.id)
                    ))))
                    .child(meter(spent as f64 / r.oath_gate as f64, tone))
                    .children(r.upgrades.iter().filter(|u| u.branch == b.id).map(|u| {
                        let rank = p.upgrade_rank(&u.id);
                        row()
                            .justify_between()
                            .child(row().child(icon(&u.icon, tone, 23.)).child(
                                column().gap_1().child(words(&u.id)).child(label(format!(
                                    "Rank {rank}/{} · {} · Gate: {} spent",
                                    u.max,
                                    mods(&u.mods),
                                    r.tier_gate[u.tier]
                                ))),
                            ))
                            .child(btn(
                                cx,
                                format!("upgrade-{}", u.id),
                                format!("Buy · {} shards", u.cost * (rank + 1)),
                                p.can_upgrade(u),
                                Op::Buy { id: u.id.clone() },
                            ))
                    })),
            )
            .child(
                panel()
                    .child(heading("Crown and oaths"))
                    .child(label(format!(
                        "Opens at {} shards invested in this branch.",
                        r.oath_gate
                    )))
                    .child(
                        row()
                            .child(label(format!(
                                "{} · Rank {}",
                                words(&r.crowns[&b.id].id),
                                p.aether.crowns.get(&b.id).copied().unwrap_or(0)
                            )))
                            .child(btn(
                                cx,
                                "aether-crown",
                                format!("Buy crown rank · {} shards", p.crown_cost(&b.id)),
                                spent >= r.oath_gate && p.aether.shards >= p.crown_cost(&b.id),
                                Op::Crown {
                                    branch: b.id.clone(),
                                },
                            )),
                    )
                    .children(r.oaths[&b.id].iter().map(|id| {
                        let chosen = p.aether.oaths.get(&b.id) == Some(id);
                        row()
                            .child(icon(&r.keystones[id].icon, tone, 21.))
                            .child(label(format!(
                                "{} · {}",
                                words(id),
                                mods(&r.keystones[id].mods)
                            )))
                            .child(btn(
                                cx,
                                format!("oath-{id}"),
                                if chosen { "Sworn" } else { "Swear oath" },
                                spent >= r.oath_gate
                                    && !chosen
                                    && (p.aether.oaths.get(&b.id).is_none()
                                        || p.free_aether_change()),
                                Op::Oath {
                                    branch: b.id.clone(),
                                    id: id.clone(),
                                },
                            ))
                    }))
                    .children(p.boon_flag("oneCraft").then(|| {
                        column()
                            .child(heading("Master of one craft"))
                            .child(row().children(DATA.skills.iter().map(|s| {
                                btn(
                                    cx,
                                    format!("craft-oath-{}", s.id),
                                    s.name.clone(),
                                    p.aether.craft_skill.as_ref() != Some(&s.id)
                                        && (p.aether.craft_skill.is_none()
                                            || p.free_aether_change()),
                                    Op::CraftSkill {
                                        skill: s.id.clone(),
                                    },
                                )
                            })))
                    })),
            )
            .child(confirm(
                cx,
                "aether-reset",
                format!("Rebuild · refund {} shards", p.aether_refund()),
                p.aether_refund() > 0,
                "Rebuild the Aether tree?",
                "Upgrades, crowns, oaths and sockets are reset. Your gems stay in the pouch."
                    .into(),
                Op::Reset,
            ))
    }
    fn aether_gems(&self, p: &Player, cx: &Context<Self>) -> Div {
        let r = &DATA.aether;
        if !p.asc_milestones().any(|m| m.gems) {
            return panel()
                .child(heading("Aether gems"))
                .child(label("Complete two lives to open gems."));
        }
        column()
            .child(heading(format!(
                "Aether gems · {}/{}",
                p.aether.gems.len(),
                r.gems_max
            )))
            .children(p.aether.gems.iter().map(|g| {
                let q = &r.gem_rarities[g.rarity];
                panel()
                    .child(heading(format!("{} gem · #{}", words(&q.id), g.id)))
                    .child(label(mods(&g.mods)))
                    .children(
                        g.unique.as_ref().map(|id| {
                            label(format!("{} · {}", words(id), mods(&r.gem_uniques[id])))
                        }),
                    )
                    .child(row().children(r.branches.iter().map(|b| {
                        let selected = p.aether.sockets.get(&b.id) == Some(&g.id);
                        btn(
                            cx,
                            format!("socket-{}-{}", g.id, b.id),
                            format!(
                                "{} {}",
                                if selected { "Remove from" } else { "Socket in" },
                                words(&b.id)
                            ),
                            p.branch_spent(&b.id) >= r.socket_gate,
                            Op::Socket {
                                branch: b.id.clone(),
                                gem: (!selected).then_some(g.id),
                            },
                        )
                    })))
                    .child(
                        row()
                            .child(btn(
                                cx,
                                format!("reroll-gem-{}", g.id),
                                format!("Reroll · {}", q.reroll),
                                p.aether.shards >= q.reroll,
                                Op::Reroll { gem: g.id },
                            ))
                            .children(q.upgrade.map(|cost| {
                                btn(
                                    cx,
                                    format!("improve-gem-{}", g.id),
                                    format!("Improve · {cost}"),
                                    p.aether.shards >= cost,
                                    Op::Improve { gem: g.id },
                                )
                            }))
                            .child(confirm(
                                cx,
                                format!("salvage-gem-{}", g.id),
                                format!("Salvage · +{}", q.salvage),
                                true,
                                "Salvage this gem?",
                                "This removes the gem permanently.".into(),
                                Op::Salvage { gem: g.id },
                            )),
                    )
            }))
    }
    fn aether_pacts(&self, p: &Player, cx: &Context<Self>) -> Div {
        let a = &p.aether;
        let r = &DATA.aether;
        if !p.asc_milestones().any(|m| m.pacts) {
            return panel()
                .child(heading("Pacts"))
                .child(label("Complete five lives to open pacts."));
        }
        column()
            .child(heading("Pacts"))
            .child(label(format!(
                "Weight this life: {} · Next life: {}",
                p.pact_weight(false),
                p.pact_weight(true)
            )))
            .child(label(format!(
                "Each point of pact weight adds {:.0}% to rebirth shards.",
                r.pact_shards * 100.
            )))
            .children(r.pacts.iter().map(|def| {
                panel()
                    .child(
                        row()
                            .child(icon(&def.icon, GOLD, 22.))
                            .child(words(&def.id)),
                    )
                    .child(label(format!(
                        "Active rank {} · {} weight per rank · {}",
                        a.pacts.get(&def.id).copied().unwrap_or(0),
                        def.weight,
                        mods(&def.per)
                    )))
                    .child(row().children((0..=def.max).map(|rank| {
                        game_button(
                            cx,
                            format!("pact-{}-{rank}", def.id),
                            format!("Next rank {rank}"),
                            true,
                            a.next_pacts.get(&def.id).copied().unwrap_or(0) == rank,
                            Command::Aether {
                                order: Op::Pact {
                                    id: def.id.clone(),
                                    rank,
                                },
                            },
                        )
                    })))
            }))
            .child(confirm(
                cx,
                "break-pacts",
                "Break this life's pacts",
                !a.pacts.is_empty(),
                "Break this life's pacts?",
                "The hardships end, but no longer pay extra shards at your next rebirth.".into(),
                Op::BreakPacts,
            ))
    }
    fn aether_legacy(&self, p: &Player, cx: &Context<Self>) -> Div {
        let r = &DATA.aether;
        let mut legacy = column().child(panel().child(heading("Life milestones")).children(
            r.milestones.iter().map(|m| {
                let mut rewards = vec![];
                if m.mementos > 0 {
                    rewards.push("Memento slot".into());
                }
                if m.gems {
                    rewards.push("Aether gems".into());
                }
                if m.pacts {
                    rewards.push("Pacts".into());
                }
                if m.ascendancy {
                    rewards.push("Ascendancies".into());
                }
                if m.shards > 0. {
                    rewards.push(format!("+{:.0}% shards", m.shards * 100.));
                }
                if m.keep_gold > 0. {
                    rewards.push(format!("Keep {:.0}% gold", m.keep_gold * 100.));
                }
                if m.gather_start > 0 {
                    rewards.push(format!("Gathering starts at Lv {}", m.gather_start));
                }
                if let Some(t) = &m.title {
                    rewards.push(format!("Title: {}", words(t)));
                }
                if m.tint {
                    rewards.push("Legacy tint".into());
                }
                label(format!(
                    "{} lives · {} · {}",
                    m.lives,
                    rewards.join(" · "),
                    if p.aether.count >= m.lives {
                        "Unlocked"
                    } else {
                        "Locked"
                    }
                ))
            }),
        ));
        if p.memento_slots() > 0 {
            legacy = legacy.child(
                panel()
                    .child(heading("Mementos"))
                    .child(label(format!(
                        "Each slot carries up to {} of an item into your next life.",
                        r.memento_max
                    )))
                    .child(row().children((0..p.memento_slots()).map(|slot| {
                        let current = self.aether_ui.memento == Some(slot);
                        button(
                            cx,
                            format!("memento-slot-{slot}"),
                            p.aether.mementos.get(&slot).map_or_else(
                                || format!("Slot {} · Empty", slot + 1),
                                |id| DATA.label(id).to_owned(),
                            ),
                            true,
                            current,
                            move |ui, _, cx| {
                                ui.aether_ui.memento = (!current).then_some(slot);
                                cx.notify();
                            },
                        )
                    })))
                    .children(
                        self.aether_ui
                            .memento
                            .filter(|&slot| slot < p.memento_slots())
                            .map(|slot| {
                                column()
                                    .child(btn(
                                        cx,
                                        "remove-memento",
                                        "Clear slot",
                                        p.aether.mementos.contains_key(&slot),
                                        Op::Memento { slot, item: None },
                                    ))
                                    .child(
                                        row().children(
                                            p.inventory
                                                .keys()
                                                .chain(p.equipment.values())
                                                .collect::<std::collections::BTreeSet<_>>()
                                                .into_iter()
                                                .filter(|id| {
                                                    DATA.item(id).is_some_and(|i| i.myth.is_none())
                                                })
                                                .map(|id| {
                                                    btn(
                                                        cx,
                                                        format!("memento-{id}"),
                                                        DATA.label(id).to_owned(),
                                                        !p.aether
                                                            .mementos
                                                            .values()
                                                            .any(|it| it == id),
                                                        Op::Memento {
                                                            slot,
                                                            item: Some(id.clone()),
                                                        },
                                                    )
                                                }),
                                        ),
                                    )
                            }),
                    ),
            );
        }
        if p.asc_milestones().any(|m| m.ascendancy) {
            legacy = legacy.child(
                panel()
                    .child(heading(format!(
                        "Ascendancy · {}/{} nodes",
                        p.aether.nodes,
                        p.asc_node_cap()
                    )))
                    .child(row().children(p.asc_choices().iter().map(|c| {
                        btn(
                            cx,
                            format!("asc-class-{}", c.id),
                            words(&c.id),
                            p.aether.ascendancy.as_ref() != Some(&c.id)
                                && (p.aether.ascendancy.is_none() || p.free_aether_change()),
                            Op::Choose { id: c.id.clone() },
                        )
                    })))
                    .children(p.asc_picked().map(|a| {
                        column()
                            .children(a.nodes.iter().enumerate().map(|(i, (id, values))| {
                                label(format!(
                                    "{} · {} · {}",
                                    words(id),
                                    mods(values),
                                    if i < p.aether.nodes { "Open" } else { "Locked" }
                                ))
                            }))
                            .child(btn(
                                cx,
                                "aether-next-node",
                                "Unlock next node",
                                p.aether.nodes < p.asc_node_cap(),
                                Op::Node,
                            ))
                    })),
            );
        }
        legacy
    }
    fn aether_lives(&self, p: &Player) -> Div {
        column()
            .child(heading("Life record"))
            .children(
                p.aether
                    .lives
                    .is_empty()
                    .then(|| label("No finished lives yet.")),
            )
            .children(p.aether.lives.iter().map(|l| {
                panel()
                    .child(heading(format!("Life {} · {}", l.n, words(&l.race))))
                    .child(label(format!(
                        "{} → {} · {:.1}h played",
                        p.calendar.local_day(l.start),
                        p.calendar.local_day(l.end),
                        l.played / 3600.
                    )))
                    .child(label(format!(
                        "Total {} · Combat {} · {} bosses · {} kills · {} shards",
                        l.total, l.combat, l.bosses, l.kills, l.shards
                    )))
                    .child(label(format!(
                        "Best skill: {} Lv {} · Trial: {}",
                        words(&l.best),
                        l.best_level,
                        l.trial.as_deref().map_or("None".into(), words)
                    )))
            }))
    }
}
fn words(id: &str) -> String {
    let mut text = id.replace('_', " ");
    if let Some(head) = text.get_mut(..1) {
        head.make_ascii_uppercase();
    }
    text
}
fn mods(values: &Mods) -> String {
    values
        .iter()
        .map(|(key, n)| format!("{key} {n:+}"))
        .collect::<Vec<_>>()
        .join(" · ")
}
fn btn(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    ready: bool,
    order: Op,
) -> Stateful<Div> {
    game_button(cx, id, title, ready, false, Command::Aether { order })
}
fn confirm(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    ready: bool,
    heading: &'static str,
    detail: String,
    order: Op,
) -> Stateful<Div> {
    button(cx, id, title, ready, false, move |ui, _, cx| {
        ui.confirm_town(
            heading.into(),
            detail.clone(),
            Command::Aether {
                order: order.clone(),
            },
            cx,
        )
    })
}
