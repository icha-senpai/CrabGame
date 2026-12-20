use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{
    catalog::{DATA, Stock},
    company::CompanyCommand,
    tavern::{CrewRef, TavernCommand, WorkerStatus},
};

pub(super) struct Confirmation {
    title: String,
    text: String,
    command: Command,
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TavernTab {
    #[default]
    Staff,
    Expeditions,
    Orders,
    Bar,
    Games,
}

pub(super) struct TownUi {
    tab: TavernTab,
    crew: Vec<CrewRef>,
    destination: usize,
    duration: usize,
    repeat: bool,
    pub(super) tables: super::game_tables::TableUi,
    sell: bool,
    selected: Option<String>,
    qty: u64,
    category: Option<&'static str>,
    affordable: bool,
    usable: bool,
    confirm: Option<Confirmation>,
}
impl TownUi {
    pub(super) fn open_orders(&mut self) {
        self.tab = TavernTab::Orders;
    }
    pub(super) fn open_bar(&mut self) {
        self.tab = TavernTab::Bar;
    }
    pub(super) fn reveal_item(&mut self, id: &str) {
        self.sell = false;
        self.selected = Some(id.into());
        self.qty = 1;
        self.category = None;
        self.affordable = false;
        self.usable = false;
    }
}
impl Default for TownUi {
    fn default() -> Self {
        Self {
            tab: TavernTab::Staff,
            crew: vec![],
            destination: 0,
            duration: 0,
            repeat: false,
            tables: super::game_tables::TableUi::default(),
            sell: false,
            selected: None,
            qty: 1,
            category: None,
            affordable: false,
            usable: false,
            confirm: None,
        }
    }
}

impl GameShell {
    pub(super) fn confirm_town(
        &mut self,
        title: String,
        text: String,
        command: Command,
        cx: &mut Context<Self>,
    ) {
        self.town.confirm = Some(Confirmation {
            title,
            text,
            command,
        });
        self.modal = Some(Modal::TownConfirm);
        cx.notify();
    }

    pub(super) fn town_confirmation(&self, cx: &Context<Self>) -> Div {
        let Some(confirm) = &self.town.confirm else {
            return panel();
        };
        panel()
            .child(heading(confirm.title.clone()))
            .child(label(confirm.text.clone()))
            .child(
                row()
                    .child(button(
                        cx,
                        "town-confirm-cancel",
                        "Cancel",
                        true,
                        false,
                        |ui, _, cx| {
                            ui.town.confirm = None;
                            ui.cancel(cx);
                        },
                    ))
                    .child(button(
                        cx,
                        "town-confirm-ok",
                        "Confirm",
                        self.pending.is_none(),
                        true,
                        |ui, _, cx| {
                            if let Some(confirm) = ui.town.confirm.take() {
                                ui.modal = None;
                                ui.send(Request::Game(confirm.command), Pending::Stay, cx);
                            }
                        },
                    )),
            )
    }

    pub(super) fn tavern_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let tabs = [
            (TavernTab::Staff, "Staff"),
            (TavernTab::Expeditions, "Expeditions"),
            (TavernTab::Orders, "Orders"),
            (TavernTab::Bar, "Bar"),
            (TavernTab::Games, "Games"),
        ];
        let tavern = &p.tavern;
        let orders = tavern
            .orders
            .iter()
            .filter(|o| !o.done && p.qty(&o.item) >= o.qty)
            .count();
        let ready_patrons = tavern
            .patrons
            .iter()
            .filter(|guest| guest.until > p.calendar.at as f64 && p.qty(&guest.item) >= guest.qty)
            .count();
        column()
            .child(panel().child(row().justify_between()
                .child(row().child(icon("beer-horn", GOLD, 28.)).child(heading(tavern.definition().name.clone())))
                .child(row().child(label(format!("Staff {} / {}", tavern.workers.len(), tavern.definition().slots)))
                    .child(label(format!("{} gold/h", tavern.wages())))
                    .child(label(format!("{} tavern tokens", tavern.tokens)))))
                .child(label("Hire staff who work for you in parallel, even while you are away. You pay their wages while they work."))
                .children(tavern.next().map(|next| row()
                    .child(label(format!("Upgrade: {}", cost_label(&next.cost))))
                    .child(tavern_button(cx, "tavern-upgrade", format!("Upgrade to {}", next.name), p.can_pay(&next.cost), false, TavernCommand::Upgrade)))))
            .child(tab_strip().children(tabs.into_iter().enumerate().map(|(i, (tab, title))| {
                let badge = match tab { TavernTab::Expeditions => tavern.trips.len(), TavernTab::Orders => orders,
                    TavernTab::Bar => ready_patrons, _ => 0 };
                let name = if badge > 0 { format!("{title} · {badge}") } else { title.into() };
                tab_button(cx, format!("tavern-tab-{i}"), name, self.town.tab == tab, move |ui, _, cx| {
                    if ui.town.tab == TavernTab::Games && tab != TavernTab::Games { ui.close_table(cx); }
                    ui.town.tab = tab;
                    ui.scroll = gpui::ScrollHandle::new();
                    cx.notify();
                })
            })))
            .child(match self.town.tab {
                TavernTab::Staff => self.staff_view(p, cx),
                TavernTab::Expeditions => self.expeditions_view(p, cx),
                TavernTab::Orders => self.orders_view(p, cx),
                TavernTab::Bar => self.bar_view(p, cx),
                TavernTab::Games => self.tables_view(p, cx),
            })
    }

    fn staff_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let tavern = &p.tavern;
        column().child(row().justify_between().child(heading("Your staff"))
            .child(tavern_button(cx, "assign-idle", "Put idle staff to work", tavern.workers.iter().any(|w| matches!(w.status, WorkerStatus::Idle | WorkerStatus::NoMaterials)), false, TavernCommand::AssignIdle)))
            .children(tavern.workers.is_empty().then(|| label("You have not hired any staff yet.")))
            .children(tavern.workers.iter().map(|w| {
                let id = w.person.uid;
                let current = w.task.as_ref().and_then(|task| w.eligible_actions().find(|a| a.id == task.action).map(|a| (task, a)));
                let status = match w.status {
                    WorkerStatus::Idle => "Idle", WorkerStatus::Working => "Working", WorkerStatus::NoMaterials => "Needs materials",
                    WorkerStatus::Unpaid => "Unpaid", WorkerStatus::Expedition => "On expedition", WorkerStatus::Injured => "Injured",
                };
                panel().id(("worker", id as usize))
                    .child(row().child(icon(&w.person.avatar, color(&w.person.rarity().color), 32.))
                        .child(div().text_lg().child(w.person.name.clone()))
                        .child(label(format!("{} · {} · Lv {} · {status}", w.person.rarity().name, w.person.specialty().name, w.person.level()))))
                    .child(label(format!("{}% efficiency · {} gold/h · {} made", (w.person.efficiency() * 100.).round(), w.person.wage(), w.made)))
                    .children(current.map(|(task, action)| column().child(label(action.name.clone()))
                        .child(meter(task.progress / (action.time / w.person.efficiency()), GOLD))))
                    .children((w.injured > 0.).then(|| label(format!("Recovers in {}", duration(w.injured)))))
                    .children(trait_labels(&w.person.traits))
                    .child(row().children(w.eligible_actions().map(|a| tavern_button(
                        cx, format!("assignment-{}", a.id), a.name.clone(), w.trip.is_none() && w.injured <= 0. && w.person.level() >= a.lvl,
                        current.is_some_and(|(_, chosen)| chosen.id == a.id), TavernCommand::Assign { worker: id, recipe: a.id.clone() },
                    ))))
                    .child(row()
                        .children(w.task.as_ref().map(|_| tavern_button(cx, "unassign", "Unassign", true, false, TavernCommand::Unassign { worker: id })))
                        .children(p.promotion(w).map(|promo| {
                            tavern_button(cx, "promote", format!("Promote to {} ({}, {} tokens)", promo.rarity.name, promo.gold, promo.tokens),
                                promo.blocker.is_none(), false, TavernCommand::Promote { worker: id })
                        }))
                        .child(button(cx, "fire-worker", "Dismiss", true, false, {
                            let name = w.person.name.clone();
                            move |ui, _, cx| ui.confirm_town(format!("Dismiss {name}?"), "They will leave your staff and any expedition they are on.".into(),
                                Command::Tavern { order: TavernCommand::Fire { worker: id } }, cx)
                        })))
            }))
            .child(row().justify_between().child(heading("Hiring board"))
                .child(label(format!("Refreshes in {}", duration((tavern.board_at - p.calendar.at) as f64 / 1000.))))
                .child(tavern_button(cx, "reroll-board-gold", format!("Refresh · {} gold", tavern.reroll_cost()),
                    p.gold >= tavern.reroll_cost() as f64, false, TavernCommand::RerollBoard { token: false }))
                .child(tavern_button(cx, "reroll-board-token", "Refresh · 1 token", tavern.tokens >= 1, false, TavernCommand::RerollBoard { token: true })))
            .child(row().items_start().children(tavern.board.iter().map(|candidate| {
                panel().w(px(215.)).border_color(rgb(color(&candidate.rarity().color)))
                    .child(row().child(icon(&candidate.avatar, color(&candidate.rarity().color), 32.)).child(candidate.name.clone()))
                    .child(label(format!("{} · {} · Lv {}", candidate.rarity().name, candidate.specialty().name, candidate.level())))
                    .children(trait_labels(&candidate.traits))
                    .child(label(format!("{} gold/h while working", candidate.wage())))
                    .child(tavern_button(cx, format!("hire-{}", candidate.uid), format!("Hire · {} gold", candidate.hire_fee()),
                        tavern.free_slots() > 0 && p.gold >= candidate.hire_fee() as f64, false, TavernCommand::Hire { candidate: candidate.uid }))
            })))
    }

    fn expeditions_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let data = &DATA.tavern;
        let destination = &data.destinations[self.town.destination];
        let selected: Vec<_> = self
            .town
            .crew
            .iter()
            .filter(|h| p.crew_free(h))
            .cloned()
            .collect();
        let can_send = !selected.is_empty()
            && selected.len() <= p.crew_capacity()
            && (!destination.map || p.qty("treasure_map") > 0);
        column().child(panel().child(heading("Send an expedition"))
            .child(label("Adventurers and company members travel together. Calling them home early brings no reward."))
            .child(row().children(data.destinations.iter().enumerate().map(|(i, e)|
                button(cx, format!("destination-{i}"), e.name.clone(), true, i == self.town.destination,
                    move |ui, _, cx| { ui.town.destination = i; cx.notify(); }))))
            .child(row().children(data.durations.iter().enumerate().map(|(i, d)|
                button(cx, format!("duration-{i}"), format!("{}h", d.hours), true, i == self.town.duration,
                    move |ui, _, cx| { ui.town.duration = i; cx.notify(); }))))
            .child(label(format!("Crew {} / {}", selected.len(), p.crew_capacity())))
            .child(row().children(p.crew_choices().into_iter().enumerate().map(|(i, hand)| {
                let in_crew = selected.contains(&hand);
                button(cx, format!("crew-{i}"), p.crew_name(&hand).unwrap_or("Unknown").to_owned(),
                    p.crew_free(&hand) && (in_crew || selected.len() < p.crew_capacity()), in_crew, move |ui, _, cx| {
                        if let Some(index) = ui.town.crew.iter().position(|h| h == &hand) { ui.town.crew.remove(index); }
                        else {
                            if let Some(p) = &ui.player { ui.town.crew.retain(|h| p.crew_free(h)); }
                            ui.town.crew.push(hand.clone());
                        }
                        cx.notify();
                    })
            })))
            .child(row().child(button(cx, "best-crew", "Best crew", p.crew_choices().iter().any(|h| p.crew_free(h)), false,
                |ui, _, cx| { if let Some(p) = &ui.player { ui.town.crew = p.best_crew(&DATA.tavern.destinations[ui.town.destination]); cx.notify(); } }))
                .child(button(cx, "repeat-planned", if self.town.repeat { "Repeat: on" } else { "Repeat: off" }, true, self.town.repeat,
                    |ui, _, cx| { ui.town.repeat = !ui.town.repeat; cx.notify(); }))
                .child(tavern_button(cx, "send-expedition", "Send crew", can_send, true, TavernCommand::SendTrip {
                    crew: selected.clone(), destination: destination.id.clone(), duration: self.town.duration, repeat: self.town.repeat,
                })))
            .child(label(format!("{} · {:.0}% success · {} base gold{}",
                destination.name, p.trip_chance(&selected, destination) * 100.,
                p.trip_preview_gold(&selected, destination, self.town.duration), if destination.map { " · 1 treasure map" } else { "" }))))
            .child(heading("Crews away"))
            .children(p.tavern.trips.iter().map(|trip| {
                let name = data.destinations.iter().find(|e| e.id == trip.destination).map_or("", |e| &e.name);
                let total = f64::from(data.durations[trip.duration].hours) * 3600.;
                panel().id(("trip", trip.uid as usize)).child(row().child(div().text_lg().child(name.to_owned()))
                    .child(label(trip.crew.iter().filter_map(|h| p.crew_name(h)).collect::<Vec<_>>().join(", "))))
                    .child(label(format!("Returns in {}", duration(trip.remaining))))
                    .child(meter(1. - trip.remaining / total, GOLD))
                    .child(row()
                        .child(tavern_button(cx, "recall", "Recall", true, false, TavernCommand::RecallTrip { trip: trip.uid }))
                        .child(tavern_button(cx, "repeat-trip", if trip.repeat { "Repeat: on" } else { "Repeat: off" }, true, trip.repeat,
                            TavernCommand::RepeatTrip { trip: trip.uid, repeat: !trip.repeat })))
            }))
            .children(p.tavern.trips.is_empty().then(|| label("No crews are away.")))
            .child(heading("Expedition reports"))
            .children(p.tavern.reports.iter().map(|r| {
                let name = data.destinations.iter().find(|e| e.id == r.destination).map_or("", |e| &e.name);
                panel().child(div().text_lg().child(format!("{name} · {}", if r.ok { "Success" } else { "Failed" })))
                    .child(label(format!("{} · {}h · {} gold", r.crew.join(", "), r.hours, r.gold)))
                    .child(label(cost_label(&r.items)))
                    .child(row().children(r.events.iter().filter_map(|event| {
                        let rule = data.events.iter().find(|e| e.id == event.id)?;
                        let text = if event.saved.is_some() { format!("{} averted", event.id) } else { event.id.clone() };
                        Some(row().child(icon(&rule.icon, GOLD, 16.)).child(label(text)))
                    })))
            }))
    }

    fn orders_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let day = &p.tavern.orders_day;
        let orders = column()
            .child(
                row()
                    .justify_between()
                    .child(heading("Daily orders"))
                    .child(tavern_button(
                        cx,
                        "deliver-all",
                        "Deliver ready orders",
                        p.tavern
                            .orders
                            .iter()
                            .any(|o| !o.done && p.qty(&o.item) >= o.qty),
                        false,
                        TavernCommand::DeliverReady,
                    )),
            )
            .children(p.tavern.orders.iter().enumerate().map(|(index, order)| {
                let have = p.qty(&order.item);
                let card = panel()
                    .id(("order", index))
                    .child(
                        row()
                            .child(icon(&DATA.items[&order.item].icon, GOLD, 25.))
                            .child(format!("{} × {}", order.qty, DATA.label(&order.item)))
                            .child(label(format!("{have}/{}", order.qty))),
                    )
                    .child(meter(have as f64 / order.qty as f64, GOLD))
                    .child(label(format!(
                        "{} gold · {} tokens · {:.0} {} XP",
                        order.gold,
                        order.tokens,
                        order.xp,
                        DATA.skill(&order.skill).map_or("", |s| &s.name)
                    )))
                    .child(
                        row()
                            .child(tavern_button(
                                cx,
                                "deliver",
                                if order.done { "Delivered" } else { "Deliver" },
                                !order.done && have >= order.qty,
                                false,
                                TavernCommand::DeliverOrder {
                                    index,
                                    day: day.clone(),
                                    item: order.item.clone(),
                                },
                            ))
                            .child(tavern_button(
                                cx,
                                "order-reroll",
                                "Reroll · 2 tokens",
                                !order.done && p.tavern.tokens >= 2,
                                false,
                                TavernCommand::RerollOrder {
                                    index,
                                    day: day.clone(),
                                    item: order.item.clone(),
                                },
                            )),
                    );
                self.point_at(
                    super::wayfinding::AnchorKind::Order,
                    &index.to_string(),
                    card,
                )
            }));
        self.point_at(super::wayfinding::AnchorKind::Orders, "", orders)
    }

    fn bar_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let patrons: Vec<_> = p
            .tavern
            .patrons
            .iter()
            .filter(|g| g.until > p.calendar.at as f64)
            .collect();
        column()
            .child(
                self.point_at(
                    super::wayfinding::AnchorKind::Bar,
                    "",
                    row()
                        .justify_between()
                        .child(heading("Patrons"))
                        .child(label(format!("Reputation {}", p.tavern.reputation)))
                        .child(tavern_button(
                            cx,
                            "serve-all",
                            "Serve everyone ready",
                            patrons.iter().any(|g| p.qty(&g.item) >= g.qty),
                            false,
                            TavernCommand::ServeAll,
                        )),
                ),
            )
            .children(patrons.is_empty().then(|| label("No patrons are waiting.")))
            .child(row().items_start().children(patrons.into_iter().map(|g| {
                let left = (g.until - p.calendar.at as f64) / 1000.;
                panel()
                    .w(px(240.))
                    .child(g.name.clone())
                    .child(label(format!(
                        "{} × {} · {} gold",
                        g.qty,
                        DATA.label(&g.item),
                        p.patron_pay(g)
                    )))
                    .child(label(format!("{} left", duration(left))))
                    .child(meter(left / (DATA.tavern.patron_stay / 1000.), GOLD))
                    .child(tavern_button(
                        cx,
                        format!("serve-{}", g.uid),
                        "Serve",
                        p.qty(&g.item) >= g.qty,
                        false,
                        TavernCommand::Serve { patron: g.uid },
                    ))
            })))
            .child(heading("Drinks"))
            .child(
                row()
                    .items_start()
                    .children(DATA.tavern.drinks.iter().map(|d| {
                        let active = p.tavern.drink.as_ref().filter(|on| on.id == d.id);
                        panel()
                            .w(px(226.))
                            .child(row().child(icon(&d.icon, GOLD, 22.)).child(d.name.clone()))
                            .child(label(d.desc.clone()))
                            .children(
                                active
                                    .map(|d| label(format!("Active · {}", duration(d.remaining)))),
                            )
                            .child(tavern_button(
                                cx,
                                format!("drink-{}", d.id),
                                format!("Buy · {}", cost_label(&d.price)),
                                p.can_pay(&d.price),
                                false,
                                TavernCommand::BuyDrink {
                                    id: d.id.clone(),
                                    own: false,
                                },
                            ))
                            .children(DATA.tavern.brews.get(&d.id).map(|id| {
                                tavern_button(
                                    cx,
                                    format!("own-{}", d.id),
                                    format!("Drink your {} ({})", DATA.label(id), p.qty(id)),
                                    p.qty(id) > 0,
                                    false,
                                    TavernCommand::BuyDrink {
                                        id: d.id.clone(),
                                        own: true,
                                    },
                                )
                            }))
                    })),
            )
            .child(tavern_button(
                cx,
                "tavern-chest",
                format!("Mystery chest · {} tokens", DATA.tavern.mystery.tokens),
                p.tavern.tokens >= DATA.tavern.mystery.tokens,
                false,
                TavernCommand::MysteryChest,
            ))
    }

    pub(super) fn gaming_tab(&self) -> bool {
        self.town.tab == TavernTab::Games
    }

    pub(super) fn company_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        panel().child(heading("Company"))
            .child(label(format!("Party {} / {} · {} gold in wages per boss or dungeon", p.company.party.len(), DATA.company.party_slots, p.party_wages())))
            .children(p.guilds.leadership.fallen.iter().filter(|(_, f)| f.fate == "mercenary" && !f.hired).map(|(id, f)| {
                let cost = p.merc_hire_cost() * 2;
                row().child(icon("hooded-figure", GOLD, 24.)).child(label(format!("{} · Former guild leader", f.name)))
                    .child(game_button(cx, format!("hire-fallen-{id}"), format!("Hire · {cost} gold"), p.gold >= cost as f64, false,
                        Command::Leadership { order: crabgame_engine::guild_leadership::LeadershipCommand::Hire { id: id.clone() } }))
            }))
            .children(p.company.members.iter().map(|m| {
                let role = m.role();
                let in_party = p.company.party.contains(&m.id);
                let away = p.tavern.trips.iter().any(|t| t.crew.contains(&CrewRef::Company(m.id.clone())));
                let hurt = m.hurt_until > p.calendar.at;
                panel().id(SharedString::from(format!("company-{}", m.id)))
                    .child(row().child(icon(&role.icon, color(&role.tint), 25.)).child(m.name.clone())
                        .child(label(format!("{} · Lv {} · {} trust", role.name, m.level, m.trust))))
                    .child(label(role.desc.clone()))
                    .children((m.level < 99).then(|| meter(m.xp as f64 / m.xp_needed() as f64, GOLD)))
                    .children(away.then(|| label("On expedition")))
                    .children(hurt.then(|| label("Injured")))
                    .child(row().child(company_button(cx, "party-toggle", if in_party { "Leave party" } else { "Join party" },
                        in_party || p.company.party.len() < DATA.company.party_slots, in_party, CompanyCommand::ToggleParty { id: m.id.clone() }))
                        .child(button(cx, "merc-dismiss", "Dismiss", true, false, {
                            let (id, name) = (m.id.clone(), m.name.clone());
                            move |ui, _, cx| ui.confirm_town(format!("Dismiss {name}?"), "They will leave your company and any expedition they are on.".into(),
                                Command::Company { order: CompanyCommand::Dismiss { id: id.clone() } }, cx)
                        })))
            }))
            .child(row().items_start().children(DATA.company.roles.iter().filter(|role| p.company.member(&role.id).is_none()).map(|role| {
                panel().w(px(210.)).child(row().child(icon(&role.icon, color(&role.tint), 24.)).child(role.name.clone()))
                    .child(label(role.desc.clone()))
                    .child(company_button(cx, format!("merc-hire-{}", role.id), format!("Hire · {} gold", p.merc_hire_cost()),
                        p.gold >= p.merc_hire_cost() as f64, false, CompanyCommand::Hire { role: role.id.clone() }))
            })))
            .child(row().items_start().children(DATA.company.uniques.iter().filter(|(id, _)| p.can_recruit(id)).map(|(id, u)| {
                panel().w(px(250.)).child(row().child(icon(&u.icon, color(&u.tint), 26.)).child(u.name.clone()))
                    .child(label(u.title.clone())).child(label(u.bio.clone()))
                    .child(company_button(cx, format!("recruit-{id}"), "Invite", true, false, CompanyCommand::Recruit { id: id.clone() }))
            })))
    }

    pub(super) fn shop_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .child(heading("Shop"))
            .child(
                tab_strip()
                    .child(tab_button(
                        cx,
                        "buy-tab",
                        "Buy",
                        !self.town.sell,
                        |ui, _, cx| {
                            ui.town.sell = false;
                            ui.town.qty = 1;
                            cx.notify();
                        },
                    ))
                    .child(tab_button(
                        cx,
                        "sell-tab",
                        "Sell",
                        self.town.sell,
                        |ui, _, cx| {
                            ui.town.sell = true;
                            ui.town.qty = 1;
                            cx.notify();
                        },
                    )),
            )
            .child(if self.town.sell {
                self.sell_view(p, cx)
            } else {
                self.buy_view(p, cx)
            })
    }
    fn buy_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let selected = self.town.selected.as_deref().and_then(|item| {
            DATA.shop
                .iter()
                .flat_map(|s| &s.items)
                .find(|(id, _)| id == item)
        });
        column()
            .children(
                p.shop_closed()
                    .then(|| label("The shop sells you nothing in this life.")),
            )
            .child(
                row()
                    .child(button(
                        cx,
                        "shop-cat-all",
                        "All",
                        true,
                        self.town.category.is_none(),
                        |ui, _, cx| {
                            ui.town.category = None;
                            cx.notify();
                        },
                    ))
                    .children(DATA.shop.iter().map(|s| {
                        button(
                            cx,
                            format!("shop-cat-{}", s.cat),
                            s.name.clone(),
                            true,
                            self.town.category == Some(&s.cat),
                            move |ui, _, cx| {
                                ui.town.category = Some(&s.cat);
                                cx.notify();
                            },
                        )
                    }))
                    .child(button(
                        cx,
                        "shop-affordable",
                        "Affordable",
                        true,
                        self.town.affordable,
                        |ui, _, cx| {
                            ui.town.affordable = !ui.town.affordable;
                            cx.notify();
                        },
                    ))
                    .child(button(
                        cx,
                        "shop-usable",
                        "Usable now",
                        true,
                        self.town.usable,
                        |ui, _, cx| {
                            ui.town.usable = !ui.town.usable;
                            cx.notify();
                        },
                    )),
            )
            .children(selected.map(|(item, price)| {
                let it = &DATA.items[item];
                let max = (p.gold / *price as f64).floor().max(0.).min(9999.) as u64;
                let q = self.town.qty.min(max.max(1));
                let card = panel()
                    .child(
                        row()
                            .child(icon(&it.icon, GOLD, 28.))
                            .child(it.name.clone())
                            .child(label(format!("{} gold each · own {}", price, p.qty(item)))),
                    )
                    .child(shop_qty(cx, q, max))
                    .child(game_button(
                        cx,
                        "buy-selected",
                        format!("Buy {q} · {} gold", q * price),
                        q <= max && !p.shop_closed(),
                        true,
                        Command::Buy {
                            item: item.clone(),
                            quantity: q,
                        },
                    ));
                self.point_at(super::wayfinding::AnchorKind::Shop, item, card)
            }))
            .children(
                DATA.shop
                    .iter()
                    .filter(|s| self.town.category.is_none_or(|chosen| chosen == s.cat))
                    .filter_map(|s| {
                        let items: Vec<_> = s
                            .items
                            .iter()
                            .filter(|(id, price)| {
                                (!self.town.affordable || p.gold >= *price as f64)
                                    && (!self.town.usable
                                        || (DATA.items[id]
                                            .req
                                            .iter()
                                            .all(|(skill, lvl)| p.level(skill) >= *lvl)
                                            && id
                                                .strip_suffix("_seed")
                                                .and_then(|crop| DATA.crops.get(crop))
                                                .is_none_or(|c| p.level("farming") >= c.lvl)))
                            })
                            .collect();
                        (!items.is_empty()).then(|| {
                            column()
                                .child(heading(s.name.clone()))
                                .child(row().children(items.into_iter().map(|(id, price)| {
                                    button(
                                        cx,
                                        format!("shelf-{id}"),
                                        format!("{} · {price} gold", DATA.label(id)),
                                        true,
                                        self.town.selected.as_ref() == Some(id),
                                        move |ui, _, cx| {
                                            ui.town.selected = Some(id.clone());
                                            ui.town.qty = 1;
                                            cx.notify();
                                        },
                                    )
                                })))
                        })
                    }),
            )
    }
    fn sell_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let market = p.market();
        let focused = self.town.selected.as_ref().filter(|id| p.qty(id) > 0);
        let selling: Vec<_> = p
            .inventory
            .keys()
            .filter(|id| !p.locked.contains(*id))
            .cloned()
            .collect();
        let total: u64 = selling
            .iter()
            .map(|id| p.sell_price(id, &market) * p.qty(id))
            .sum();
        let junk = selling.iter().any(|id| DATA.items[id].r#type == "junk");
        let mut movers: Vec<_> = market.iter().collect();
        movers.sort_by(|a, b| b.1.total_cmp(a.1));
        column()
            .child(
                panel().child(heading("Today's market")).child(
                    row().children(
                        movers
                            .into_iter()
                            .map(|(id, q)| label(format!("{} ×{q:.2}", DATA.label(id)))),
                    ),
                ),
            )
            .child(
                row()
                    .child(button(
                        cx,
                        "sell-bag",
                        "Sell available stock",
                        !selling.is_empty(),
                        false,
                        move |ui, _, cx| {
                            ui.confirm_town(
                                "Sell the available stock?".into(),
                                format!("{} unlocked stacks · {total} gold", selling.len()),
                                Command::SellMany {
                                    items: selling.clone(),
                                },
                                cx,
                            )
                        },
                    ))
                    .child(game_button(
                        cx,
                        "sell-junk",
                        "Sell junk",
                        junk,
                        false,
                        Command::SellJunk,
                    )),
            )
            .children(focused.map(|id| {
                let price = p.sell_price(id, &market);
                let max = p.qty(id);
                let q = self.town.qty.min(max);
                let item = id.clone();
                let requires_confirm = (q == max
                    && (p.food.as_ref() == Some(id) || p.equipment.get("ammo") == Some(id)))
                    || DATA.items[id].myth.is_some()
                    || price * q >= 50_000;
                panel()
                    .child(
                        row()
                            .child(icon(&DATA.items[id].icon, GOLD, 25.))
                            .child(DATA.label(id).to_owned())
                            .child(label(format!("{price} gold each"))),
                    )
                    .child(shop_qty(cx, q, max))
                    .child(button(
                        cx,
                        "sell-selected",
                        format!("Sell {q} · {} gold", q * price),
                        !p.locked.contains(id),
                        true,
                        move |ui, _, cx| {
                            let op = Command::Sell {
                                item: item.clone(),
                                quantity: q,
                            };
                            if requires_confirm {
                                ui.confirm_town(
                                    "Confirm sale".into(),
                                    format!(
                                        "Sell {q} × {} for {} gold?",
                                        DATA.label(&item),
                                        q * price
                                    ),
                                    op,
                                    cx,
                                );
                            } else {
                                ui.send(Request::Game(op), Pending::Stay, cx);
                            }
                        },
                    ))
            }))
            .child(row().children(p.inventory.iter().map(|(id, n)| {
                let item = id.clone();
                button(
                    cx,
                    format!("sell-item-{id}"),
                    format!(
                        "{} ×{n}{}",
                        DATA.label(id),
                        if p.locked.contains(id) {
                            " · Locked"
                        } else {
                            ""
                        }
                    ),
                    true,
                    focused == Some(id),
                    move |ui, _, cx| {
                        ui.town.selected = Some(item.clone());
                        ui.town.qty = 1;
                        cx.notify();
                    },
                )
            })))
    }
    pub(super) fn open_sell(&mut self, item: &str, cx: &mut Context<Self>) {
        self.town.sell = true;
        self.town.qty = 1;
        self.town.selected = Some(item.into());
        self.go("/shop", cx);
    }
}

fn tavern_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    ready: bool,
    active: bool,
    order: TavernCommand,
) -> Stateful<Div> {
    game_button(cx, id, name, ready, active, Command::Tavern { order })
}
fn company_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    ready: bool,
    active: bool,
    order: CompanyCommand,
) -> Stateful<Div> {
    game_button(cx, id, name, ready, active, Command::Company { order })
}
fn tab_strip() -> Div {
    row()
        .gap_0()
        .bg(rgb(INSET))
        .border_b_1()
        .border_color(rgb(BORDER))
}
fn tab_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    selected: bool,
    run: impl Fn(&mut GameShell, &mut Window, &mut Context<GameShell>) + 'static,
) -> Stateful<Div> {
    button(cx, id, text, true, selected, run)
        .role(Role::Tab)
        .rounded_none()
        .border_color(rgb(INSET))
        .border_b_1()
        .border_color(rgb(if selected { GOLD } else { BORDER }))
        .bg(rgb(INSET))
        .px_4()
}
fn trait_labels(traits: &[String]) -> impl Iterator<Item = Div> + '_ {
    traits
        .iter()
        .filter_map(|id| DATA.tavern.traits.iter().find(|tr| &tr.id == id))
        .map(|t| label(format!("{} · {}", t.name, t.desc)))
}
fn cost_label(cost: &Stock) -> String {
    cost.iter()
        .filter(|(_, qty)| **qty > 0)
        .map(|(id, qty)| {
            format!(
                "{qty} {}",
                match id.as_str() {
                    "gold" => "gold",
                    "tokens" => "tavern tokens",
                    _ => DATA.label(id),
                }
            )
        })
        .collect::<Vec<_>>()
        .join(" · ")
}
fn duration(seconds: f64) -> String {
    let s = seconds.ceil().max(0.) as u64;
    if s >= 3600 {
        format!("{}h {}m", s / 3600, s % 3600 / 60)
    } else if s >= 60 {
        format!("{}m {}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}
fn shop_qty(cx: &Context<GameShell>, q: u64, max: u64) -> Div {
    row()
        .child(label(format!("Quantity {q}")))
        .child(button(
            cx,
            "q-minus",
            "−",
            q > 1,
            false,
            move |ui, _, cx| {
                ui.town.qty = q - 1;
                cx.notify();
            },
        ))
        .child(button(
            cx,
            "q-plus",
            "+",
            q < max,
            false,
            move |ui, _, cx| {
                ui.town.qty = q + 1;
                cx.notify();
            },
        ))
        .child(button(
            cx,
            "q-ten",
            "+10",
            q < max,
            false,
            move |ui, _, cx| {
                ui.town.qty = (q + 10).min(max);
                cx.notify();
            },
        ))
        .child(button(
            cx,
            "q-max",
            "Max",
            q < max,
            false,
            move |ui, _, cx| {
                ui.town.qty = max;
                cx.notify();
            },
        ))
}
