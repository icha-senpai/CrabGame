use super::{
    game::{game_button, meter, nav},
    *,
};
use crabgame_engine::{
    catalog::{DATA, Stock},
    estate::{EstateCommand, PRODUCING_ROOMS, Production},
};

impl GameShell {
    pub(super) fn home_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let d = &DATA.home;
        let room = &d.rooms[self.room_index];
        let level = p.room(&room.id);
        let total = d.rooms.iter().map(|r| p.room(&r.id)).sum::<usize>();
        let max = d.rooms.iter().map(|r| r.costs.len()).sum::<usize>();
        let guests = p.home_guests();
        column()
            .child(
                panel()
                    .child(row().child(icon("family-house", GOLD, 46.)).child(
                        column().child(heading("Housing")).child(label(format!(
                            "House level {total}/{max} · {} trophies hung",
                            p.estate.trophies.len()
                        ))),
                    ))
                    .child(meter(total as f64 / max as f64, GOLD)),
            )
            .child(
                row()
                    .items_start()
                    .child(
                        panel()
                            .flex_1()
                            .min_w(px(255.))
                            .child(heading("Floor plan"))
                            .child(row().children(d.rooms.iter().enumerate().map(|(i, r)| {
                                let lvl = p.room(&r.id);
                                panel()
                                    .w(px(130.))
                                    .gap_1()
                                    .items_center()
                                    .child(icon(&r.icon, if lvl > 0 { GOLD } else { MUTED }, 33.))
                                    .child(button(
                                        cx,
                                        format!("room-{}", r.id),
                                        r.name.clone(),
                                        true,
                                        i == self.room_index,
                                        move |ui, _, cx| {
                                            ui.room_index = i;
                                            cx.notify();
                                        },
                                    ))
                                    .child(label(format!("{lvl}/{}", r.costs.len())))
                                    .child(meter(lvl as f64 / r.costs.len() as f64, GOLD))
                            }))),
                    )
                    .child(
                        panel()
                            .flex_1()
                            .min_w(px(255.))
                            .child(
                                row()
                                    .child(icon(&room.icon, GOLD, 38.))
                                    .child(heading(room.name.clone())),
                            )
                            .child(label(room.desc[level.min(room.costs.len())].clone()))
                            .children(room.costs.get(level).map(|cost| {
                                column().child(label(materials(cost))).child(estate_button(
                                    cx,
                                    "room-build",
                                    format!(
                                        "{} to level {}",
                                        if level == 0 { "Build" } else { "Upgrade" },
                                        level + 1
                                    ),
                                    p.can_pay(cost),
                                    false,
                                    EstateCommand::Build {
                                        room: room.id.clone(),
                                    },
                                ))
                            }))
                            .children(
                                (level == room.costs.len()).then(|| label("Fully upgraded.")),
                            ),
                    ),
            )
            .child(
                row()
                    .justify_between()
                    .child(heading("Room production"))
                    .child(estate_button(
                        cx,
                        "collect-all-home",
                        "Collect all",
                        PRODUCING_ROOMS
                            .iter()
                            .any(|id| p.home_storage(id).is_some_and(|s| s.qty > 0)),
                        false,
                        EstateCommand::Collect { room: None },
                    )),
            )
            .child(
                row()
                    .items_start()
                    .children(PRODUCING_ROOMS.into_iter().map(|id| {
                        let room = d.rooms.iter().find(|r| r.id == id).expect("producing room");
                        let storage = p.home_storage(id);
                        panel()
                            .w(px(193.))
                            .child(
                                row()
                                    .child(icon(&room.icon, GOLD, 23.))
                                    .child(room.name.clone()),
                            )
                            .child(label(storage.as_ref().map_or_else(
                                || "Not built".into(),
                                |st| {
                                    let resource = match &st.production {
                                        Production::Item(id) => DATA.label(id).into(),
                                        Production::Xp(id) => format!(
                                            "{} XP",
                                            DATA.skill(id).map_or(id.as_str(), |s| &s.name)
                                        ),
                                        Production::Gold => "gold".to_owned(),
                                    };
                                    format!("{} {resource} stored · {:.0}/h", st.qty, st.per_hour)
                                },
                            )))
                            .children(
                                storage
                                    .as_ref()
                                    .map(|s| meter(s.hours / d.store_hours, GOLD)),
                            )
                            .child(estate_button(
                                cx,
                                format!("home-collect-{id}"),
                                "Collect",
                                storage.as_ref().is_some_and(|s| s.qty > 0),
                                false,
                                EstateCommand::Collect {
                                    room: Some(id.into()),
                                },
                            ))
                    })),
            )
            .child(
                panel()
                    .child(heading(format!(
                        "Companions at home · {} / {} beds",
                        guests.len(),
                        p.home_beds()
                    )))
                    .children(p.company.members.iter().map(|m| {
                        let place = if p.company.party.contains(&m.id) {
                            "In party"
                        } else if p.tavern.trips.iter().any(|t| {
                            t.crew
                                .contains(&crabgame_engine::tavern::CrewRef::Company(m.id.clone()))
                        }) {
                            "On expedition"
                        } else if guests.contains(&m.id.as_str()) {
                            "At home"
                        } else {
                            "No bed yet"
                        };
                        row()
                            .child(icon(&m.role().icon, color(&m.role().tint), 20.))
                            .child(label(format!("{} · {} · {} trust", m.name, place, m.trust)))
                    })),
            )
            .child(heading("Trophy wall"))
            .child(row().items_start().children(d.trophies.iter().map(|t| {
                let record = p.kills_by.get(&t.boss).copied().unwrap_or(0);
                let blocker = p.trophy_blocker(t);
                panel()
                    .w(px(218.))
                    .child(
                        row()
                            .child(icon(&t.icon, color(&t.tint), 26.))
                            .child(t.name.clone()),
                    )
                    .child(label(t.desc.clone()))
                    .child(label(format!(
                        "{}/{} kills · {}",
                        record,
                        t.kills,
                        materials(&t.cost)
                    )))
                    .child(estate_button(
                        cx,
                        format!("trophy-{}", t.id),
                        blocker.unwrap_or("Hang trophy"),
                        blocker.is_none(),
                        p.estate.trophies.contains(&t.id),
                        EstateCommand::Hang { id: t.id.clone() },
                    ))
            })))
    }
    pub(super) fn church_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let c = &p.estate.church;
        let d = &DATA.church;
        let favour = p.favour_level();
        let next = d.favour.get(favour + 1);
        let progress = next.map_or(1., |n| {
            (c.favour - d.favour[favour].favour) as f64
                / (n.favour - d.favour[favour].favour) as f64
        });
        column()
            .child(panel().child(row().child(icon("church", GOLD, 50.)).child(
                column().child(heading("Church")).child(label(format!(
                    "Prayer {} · Blessings {} / {} · {:.0} minutes",
                    p.level("prayer"),
                    p.active_blessings(),
                    p.blessing_slots(),
                    (p.blessing_duration() / 60.).round()
                ))),
            )))
            .child(
                row()
                    .items_start()
                    .child(
                        panel()
                            .flex_1()
                            .min_w(px(250.))
                            .child(heading("The Order of the Dawn"))
                            .child(label(format!(
                                "Favour level {favour} · {} favour",
                                c.favour
                            )))
                            .child(meter(progress, GOLD))
                            .children(
                                next.map(|n| label(format!("Next level at {} favour", n.favour))),
                            )
                            .children(c.offering.as_ref().map(|offer| {
                                row()
                                    .child(icon(&DATA.items[&offer.item].icon, GOLD, 28.))
                                    .child(
                                        column()
                                            .child(format!(
                                                "Today's offering: {} × {}",
                                                offer.qty,
                                                DATA.label(&offer.item)
                                            ))
                                            .child(label(format!(
                                                "{} favour · {} / {} held",
                                                offer.favour,
                                                p.qty(&offer.item),
                                                offer.qty
                                            ))),
                                    )
                                    .child(estate_button(
                                        cx,
                                        "church-offer",
                                        if c.given { "Given" } else { "Give offering" },
                                        !c.given && p.qty(&offer.item) >= offer.qty,
                                        false,
                                        EstateCommand::Give { day: c.day.clone() },
                                    ))
                            })),
                    )
                    .child(
                        panel()
                            .min_w(px(230.))
                            .child(heading("Holy water"))
                            .child(label(format!(
                                "{} held · renews every active blessing",
                                p.qty("holy_water")
                            )))
                            .child(estate_button(
                                cx,
                                "consecrate",
                                "Consecrate",
                                p.qty("holy_water") > 0 && p.active_blessings() > 0,
                                false,
                                EstateCommand::Consecrate,
                            ))
                            .child(nav(
                                cx,
                                "church-altar",
                                "Go to the altar",
                                "/skill/prayer",
                                false,
                            )),
                    ),
            )
            .child(heading("Blessings"))
            .child(row().items_start().children(d.blessings.iter().map(|b| {
                let active = p.blessed(&b.id);
                let price = p.blessing_cost(b);
                panel()
                    .w(px(220.))
                    .child(row().child(icon(&b.icon, GOLD, 24.)).child(b.name.clone()))
                    .child(label(format!("{} · Prayer {}", b.desc, b.lvl)))
                    .children(
                        active.then(|| {
                            label(format!("{}s remaining", p.estate.blessings[&b.id].ceil()))
                        }),
                    )
                    .child(estate_button(
                        cx,
                        format!("bless-{}", b.id),
                        format!("{} · {price} gold", if active { "Renew" } else { "Bless" }),
                        p.level("prayer") >= b.lvl
                            && p.gold >= price as f64
                            && (active || p.active_blessings() < p.blessing_slots()),
                        active,
                        EstateCommand::Bless { id: b.id.clone() },
                    ))
            })))
    }
    pub(super) fn prayer_controls(&self, p: &Player, cx: &Context<Self>) -> Div {
        panel()
            .child(heading("Combat prayers"))
            .child(label(
                "An active prayer uses a bone every 30 seconds of combat.",
            ))
            .child(row().children(DATA.church.prayers.iter().map(|prayer| {
                let selected = p.estate.prayer.as_ref() == Some(&prayer.id);
                estate_button(
                    cx,
                    format!("prayer-{}", prayer.id),
                    format!("{} · Lv {}", prayer.name, prayer.lvl),
                    selected || p.level("prayer") >= prayer.lvl,
                    selected,
                    EstateCommand::Prayer {
                        id: (!selected).then(|| prayer.id.clone()),
                    },
                )
            })))
    }
    pub(super) fn grace_controls(&self, p: &Player, cx: &Context<Self>) -> Div {
        panel()
            .child(heading("Grace"))
            .child(label(format!(
                "{} marks of grace · {} speed upgrades",
                p.qty("mark_of_grace"),
                p.estate.grace
            )))
            .children(DATA.church.grace.get(p.estate.grace).map(|cost| {
                estate_button(
                    cx,
                    "buy-grace",
                    format!("Buy speed upgrade · {cost} marks"),
                    p.qty("mark_of_grace") >= *cost,
                    false,
                    EstateCommand::BuyGrace,
                )
            }))
            .child(row().children(DATA.church.graceful.iter().map(|g| {
                estate_button(
                    cx,
                    format!("buy-{}", g.id),
                    format!("{} · {} marks · Lv {}", DATA.label(&g.id), g.cost, g.lvl),
                    p.qty("mark_of_grace") >= g.cost && p.level("agility") >= g.lvl,
                    false,
                    EstateCommand::BuyGraceful { id: g.id.clone() },
                )
            })))
    }
}
pub(super) fn estate_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    ready: bool,
    active: bool,
    order: EstateCommand,
) -> Stateful<Div> {
    game_button(cx, id, label, ready, active, Command::Estate { order })
}
fn materials(cost: &Stock) -> String {
    cost.iter()
        .filter(|(_, q)| **q > 0)
        .map(|(id, qty)| {
            format!(
                "{qty} {}",
                if id == "gold" { "gold" } else { DATA.label(id) }
            )
        })
        .collect::<Vec<_>>()
        .join(" · ")
}
