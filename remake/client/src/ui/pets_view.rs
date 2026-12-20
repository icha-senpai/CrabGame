use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{
    catalog::DATA,
    pets::{PetCommand, Pets},
};

impl GameShell {
    pub(super) fn pets_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let pets = &p.pets;
        let rules = &DATA.pets;
        let idx = self
            .pet_index
            .filter(|&i| {
                rules
                    .species
                    .get(i)
                    .is_some_and(|def| pets.care.contains_key(&def.id))
            })
            .or_else(|| {
                pets.active
                    .as_ref()
                    .and_then(|id| rules.species.iter().position(|r| &r.id == id))
            })
            .or_else(|| {
                rules
                    .species
                    .iter()
                    .position(|r| pets.care.contains_key(&r.id))
            });
        let mut page = column().child(panel().child(heading("Pets"))
            .child(label("A lucky find arrives as an egg. Every pet you own keeps its bonus. A fed companion helps more, grows, and brings gifts.")));
        page = page.children((!pets.eggs.is_empty()).then(|| {
            column()
                .child(heading("Eggs"))
                .child(row().children(pets.eggs.iter().map(|egg| {
                    let elapsed = p.calendar.at - egg.at;
                    panel()
                        .w(px(200.))
                        .child(icon("cosmic-egg", GOLD, 38.))
                        .child(label("Mysterious egg"))
                        .child(meter(elapsed as f64 / rules.hatch as f64, GOLD))
                        .child(pet_button(
                            cx,
                            format!("hatch-{}-{}", egg.pet, egg.at),
                            if elapsed >= rules.hatch {
                                "Hatch egg".into()
                            } else {
                                format!("Hatches in {}", remaining(rules.hatch - elapsed))
                            },
                            elapsed >= rules.hatch,
                            false,
                            PetCommand::Hatch {
                                pet: egg.pet.clone(),
                                at: egg.at,
                            },
                        ))
                })))
        }));
        if let Some(i) = idx {
            let def = &rules.species[i];
            let c = &pets.care[&def.id];
            let active = pets.active.as_ref() == Some(&def.id);
            let full = pets.fullness(&def.id, p.calendar.at);
            let tier = rules.tier(c.bond);
            let foods: Vec<_> = p
                .inventory
                .iter()
                .filter_map(|(id, qty)| Pets::food(def, id).map(|value| (id, qty, value)))
                .collect();
            let mut foods = foods;
            foods.sort_by_key(|(id, _, value)| (!value.favorite, DATA.items[*id].value));
            page = page.child(
                panel()
                    .child(
                        row()
                            .child(icon(&def.icon, color(&def.tint), 64.))
                            .child(
                                column()
                                    .gap_1()
                                    .child(heading(pets.name(&def.id).to_owned()))
                                    .child(label(def.desc.clone()))
                                    .child(label(format!(
                                        "Level {} · {}",
                                        c.level,
                                        if active { "Companion" } else { "Resting" }
                                    ))),
                            )
                            .child(button(
                                cx,
                                "pet-rename",
                                "Rename",
                                true,
                                false,
                                move |ui, window, cx| {
                                    let nickname =
                                        ui.player.as_ref().map_or_else(String::new, |p| {
                                            p.pets.care[&DATA.pets.species[i].id].nickname.clone()
                                        });
                                    ui.dialog_input
                                        .update(cx, |input, cx| input.set(nickname, cx));
                                    ui.modal = Some(Modal::PetRename(i));
                                    let focus = ui.dialog_input.read(cx).focus.clone();
                                    window.focus(&focus, cx);
                                    cx.notify();
                                },
                            )),
                    )
                    .child(label(format!(
                        "Fullness · {:.0}/{} · {}",
                        full,
                        rules.full_max,
                        if !active {
                            "Resting"
                        } else if full <= 0. {
                            "Starving"
                        } else if full < 25. {
                            "Hungry"
                        } else if full < 70. {
                            "Content"
                        } else {
                            "Well fed"
                        }
                    )))
                    .child(meter(full / rules.full_max, 0x62c17e))
                    .child(label(format!(
                        "Bond · {} · {:.0}/{}",
                        tier.name, c.bond, rules.bond_max
                    )))
                    .child(meter(c.bond / rules.bond_max, GOLD))
                    .children(rules.tiers.iter().find(|t| t.at > c.bond).map(|next| {
                        label(format!("{:.0} bond to {}.", next.at - c.bond, next.name))
                    }))
                    .child(label(if c.level < rules.max_level() {
                        format!("{:.2} / {:.0} XP", c.xp, rules.xp[c.level - 1])
                    } else {
                        "Fully grown".into()
                    }))
                    .child(meter(
                        if c.level < rules.max_level() {
                            c.xp / rules.xp[c.level - 1]
                        } else {
                            1.
                        },
                        0xc58cff,
                    ))
                    .child(
                        row()
                            .child(pet_button(
                                cx,
                                "pet-active",
                                if active {
                                    "Let it rest"
                                } else {
                                    "Make companion"
                                },
                                true,
                                active,
                                PetCommand::Switch {
                                    id: (!active).then(|| def.id.clone()),
                                },
                            ))
                            .child(pet_button(
                                cx,
                                "pet-pat",
                                if p.calendar.at - c.pat_at >= rules.pat_cooldown {
                                    "Pet".into()
                                } else {
                                    format!(
                                        "Pet again in {}",
                                        remaining(rules.pat_cooldown - (p.calendar.at - c.pat_at))
                                    )
                                },
                                p.calendar.at - c.pat_at >= rules.pat_cooldown,
                                false,
                                PetCommand::Pat {
                                    pet: def.id.clone(),
                                },
                            )),
                    )
                    .child(label(format!(
                        "Loves {}, and eats any cooked food.",
                        def.diet
                    )))
                    .child(row().children(foods.into_iter().map(|(id, qty, value)| {
                        pet_button(
                            cx,
                            format!("feed-{id}"),
                            format!(
                                "Feed {} ×{qty} · +{:.0} fullness{}",
                                DATA.label(id),
                                value.full,
                                if value.favorite { " · Favourite" } else { "" }
                            ),
                            full < rules.full_max - 1. && *qty > 0,
                            false,
                            PetCommand::Feed {
                                pet: def.id.clone(),
                                item: id.clone(),
                            },
                        )
                    }))),
            );
        }
        page.child(
            panel()
                .child(heading("Gift basket"))
                .child(label(format!(
                    "{} / {} gifts",
                    pets.basket.len(),
                    rules.basket_max
                )))
                .child(row().children(pets.basket.iter().map(|g| {
                    row()
                        .child(icon(&DATA.items[&g.item].icon, GOLD, 22.))
                        .child(label(format!("{} ×{}", DATA.label(&g.item), g.qty)))
                })))
                .child(pet_button(
                    cx,
                    "collect-gifts",
                    "Collect gifts",
                    !pets.basket.is_empty(),
                    false,
                    PetCommand::Collect,
                )),
        )
        .child(heading(format!(
            "Collection · {} / {}",
            pets.care.len(),
            rules.species.len()
        )))
        .child(
            row()
                .items_start()
                .children(rules.species.iter().enumerate().map(|(i, def)| {
                    let owned = pets.care.contains_key(&def.id);
                    panel()
                        .w(px(178.))
                        .child(
                            row()
                                .child(icon(
                                    &def.icon,
                                    if owned { color(&def.tint) } else { MUTED },
                                    25.,
                                ))
                                .child(button(
                                    cx,
                                    format!("pet-{i}"),
                                    if owned {
                                        pets.name(&def.id).into()
                                    } else {
                                        def.name.clone()
                                    },
                                    owned,
                                    idx == Some(i),
                                    move |ui, _, cx| {
                                        ui.pet_index = Some(i);
                                        cx.notify();
                                    },
                                )),
                        )
                        .child(label(
                            if let Some(skill) =
                                def.source.skill.as_ref().and_then(|s| DATA.skill(s))
                            {
                                skill.name.clone()
                            } else if let Some(boss) =
                                def.source.monster.as_ref().and_then(|id| DATA.monster(id))
                            {
                                boss.name.clone()
                            } else if def.source.dice {
                                "Tavern games".into()
                            } else if def.source.slayer {
                                "Slayer".into()
                            } else if def.source.omen.is_some() {
                                "Omen".into()
                            } else {
                                "Festival".into()
                            },
                        ))
                })),
        )
    }
    pub(super) fn pet_rename_modal(&self, index: usize, cx: &Context<Self>) -> Div {
        let id = &DATA.pets.species[index].id;
        panel()
            .child(heading(format!("Rename {}", DATA.pets.species[index].name)))
            .child(self.dialog_input.clone())
            .child(
                row()
                    .child(button(
                        cx,
                        "pet-name-cancel",
                        "Cancel",
                        true,
                        false,
                        |ui, _, cx| ui.cancel(cx),
                    ))
                    .child(button(
                        cx,
                        "pet-name-save",
                        "Save name",
                        true,
                        true,
                        move |ui, _, cx| {
                            let name = ui.dialog_input.read(cx).text.clone();
                            ui.modal = None;
                            ui.send(
                                Request::Game(Command::Pet {
                                    order: PetCommand::Rename {
                                        pet: id.clone(),
                                        name,
                                    },
                                }),
                                Pending::Stay,
                                cx,
                            );
                        },
                    )),
            )
    }
}
fn pet_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    ready: bool,
    active: bool,
    order: PetCommand,
) -> Stateful<Div> {
    game_button(cx, id, label, ready, active, Command::Pet { order })
}
fn remaining(ms: i64) -> String {
    let seconds = (ms.max(0) + 999) / 1000;
    if seconds >= 60 {
        format!("{}m {}s", seconds / 60, seconds % 60)
    } else {
        format!("{seconds}s")
    }
}
