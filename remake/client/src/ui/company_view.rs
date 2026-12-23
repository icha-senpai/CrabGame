use super::{
    game::{game_button, meter},
    prep_view::COMPANY_TAB,
    *,
};
use crabgame_engine::{
    Fight, FightKind,
    catalog::DATA,
    company::{CompanyCommand as Op, Merc, MercAvailability},
    guild_leadership::LeadershipCommand,
};

impl GameShell {
    pub(super) fn region_company(&self, p: &Player, cx: &Context<Self>) -> Div {
        panel()
            .child(
                row()
                    .justify_between()
                    .child(heading("Company"))
                    .child(button(
                        cx,
                        "region-manage-company",
                        "Manage company",
                        true,
                        false,
                        |ui, _, cx| {
                            ui.prep_tab = Some(COMPANY_TAB);
                            cx.notify();
                        },
                    )),
            )
            .child(party_plan(p))
    }

    pub(super) fn company_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let cost = p.merc_hire_cost();
        let recruits: Vec<_> = DATA
            .company
            .roles
            .iter()
            .filter(|role| p.company.member(&role.id).is_none())
            .collect();
        column()
            .child(panel().child(heading("Company")).child(party_plan(p)))
            .child(heading("Your companions"))
            .children(
                p.company.members.is_empty().then(|| {
                    label("No companions yet. Hire a mercenary or invite someone you meet.")
                }),
            )
            .children(p.company.members.iter().map(|m| companion_card(p, m, cx)))
            .children((!recruits.is_empty()).then(|| {
                column()
                    .child(heading("Hire mercenaries"))
                    .child(
                        row()
                            .items_start()
                            .children(recruits.into_iter().map(|role| {
                                panel()
                                    .w(px(214.))
                                    .child(
                                        row()
                                            .child(icon(&role.icon, color(&role.tint), 27.))
                                            .child(heading(role.name.clone())),
                                    )
                                    .child(label(role.desc.clone()))
                                    .child(
                                        game_button(
                                            cx,
                                            format!("merc-hire-{}", role.id),
                                            format!("Hire · {cost} gold"),
                                            p.gold >= cost as f64,
                                            false,
                                            company(Op::Hire {
                                                role: role.id.clone(),
                                            }),
                                        )
                                        .aria_label(format!("Hire {} for {cost} gold", role.name)),
                                    )
                            })),
                    )
            }))
            .children(
                p.guilds
                    .leadership
                    .fallen
                    .iter()
                    .filter(|(_, f)| f.fate == "mercenary" && !f.hired)
                    .map(|(id, f)| {
                        let cost = cost * 2;
                        panel()
                            .child(
                                row()
                                    .child(icon("hooded-figure", GOLD, 25.))
                                    .child(heading(f.name.clone())),
                            )
                            .child(label("Former guild leader · Available to hire"))
                            .child(
                                game_button(
                                    cx,
                                    format!("hire-fallen-{id}"),
                                    format!("Hire · {cost} gold"),
                                    p.gold >= cost as f64,
                                    false,
                                    Command::Leadership {
                                        order: LeadershipCommand::Hire { id: id.clone() },
                                    },
                                )
                                .aria_label(format!("Hire {} for {cost} gold", f.name)),
                            )
                    }),
            )
            .child(heading("Companions met along the way"))
            .child(
                row().items_start().children(
                    DATA.company
                        .uniques
                        .iter()
                        .filter(|(id, _)| p.company.member(id).is_none())
                        .map(|(id, u)| {
                            // Unmet companions share a heading but need distinct accessibility IDs.
                            let card = panel()
                                .id(SharedString::from(format!("invite-card-{id}")))
                                .w(px(250.));
                            if p.can_recruit(id) {
                                card.child(
                                    row()
                                        .child(icon(&u.icon, color(&u.tint), 27.))
                                        .child(heading(u.name.clone())),
                                )
                                .child(label(u.title.clone()))
                                .child(label(u.bio.clone()))
                                .child(label(super::lodge_view::effects(&u.perk)))
                                .child(
                                    game_button(
                                        cx,
                                        format!("recruit-{id}"),
                                        "Invite · Free",
                                        true,
                                        false,
                                        company(Op::Recruit { id: id.clone() }),
                                    )
                                    .aria_label(format!("Invite {} for free", u.name)),
                                )
                            } else {
                                card.child(
                                    row()
                                        .child(icon("hood", MUTED, 27.))
                                        .child(heading("Unknown companion")),
                                )
                                .child(label(u.hint.clone()))
                            }
                        }),
                ),
            )
    }
}

fn party_plan(p: &Player) -> Div {
    let ready = p.party_ready().count();
    let wages = p.party_wages();
    column().gap_2()
        .child(row().gap_4()
            .child(status("party-capacity", format!("Party: {} / {} selected", p.company.party.len(), p.party_slots())))
            .child(status("party-wages", format!("{ready} ready · {wages} gold per encounter"))))
        .child(label("Only ready companions are paid when an encounter starts. Ordinary outdoor hunts are solo."))
        .children((p.gold < wages as f64).then(|| label(format!("Not enough gold: the ready party would stay behind. Wages cost {wages} gold."))))
        .children(p.company.party.is_empty().then(|| label("No one selected for the next fight.")))
        .child(row().id("planned-companions").children(p.selected_party().map(|m| member_badge(m, Some(availability(p, m))))))
}

fn companion_card(p: &Player, m: &Merc, cx: &Context<GameShell>) -> Stateful<Div> {
    let selected = p.company.party.contains(&m.id);
    let full = p.company.party.len() >= p.party_slots();
    let role = m.role();
    let party_action = if selected {
        "Remove from party"
    } else {
        "Add to party"
    };
    let (id, name) = (m.id.clone(), m.name.clone());
    panel()
        .id(SharedString::from(format!("company-{}", m.id)))
        .border_color(rgb(if selected { GOLD } else { BORDER }))
        .child(
            row()
                .justify_between()
                .child(member_badge(m, Some(availability(p, m))))
                .child(label(if selected {
                    "Selected for the party"
                } else {
                    "In reserve"
                })),
        )
        .child(label(role.desc.clone()))
        .children(
            m.unique()
                .map(|u| label(super::lodge_view::effects(&u.perk))),
        )
        .child(label(format!(
            "{:.0}% combat power · {} gold when deployed · {} / 100 trust{}",
            m.power(p.combat_level()) * 100.,
            m.wage(),
            m.trust,
            if m.trust >= 50 { " · Loyal" } else { "" },
        )))
        .children((m.level < 99).then(|| {
            column()
                .gap_1()
                .child(label(format!(
                    "{} / {} XP to next level",
                    m.xp,
                    m.xp_needed()
                )))
                .child(meter(m.xp as f64 / m.xp_needed() as f64, GOLD))
        }))
        .children(
            (!selected && full).then(|| label("Party full. Remove a companion to open a slot.")),
        )
        .child(
            row()
                .child(
                    game_button(
                        cx,
                        format!("party-toggle-{}", m.id),
                        party_action,
                        selected || !full,
                        selected,
                        company(Op::ToggleParty { id: m.id.clone() }),
                    )
                    .aria_label(format!("{party_action}: {}", m.name)),
                )
                .child(
                    button(
                        cx,
                        format!("merc-dismiss-{}", m.id),
                        "Dismiss",
                        true,
                        false,
                        move |ui, _, cx| {
                            ui.confirm_town(
                                format!("Dismiss {name}?"),
                                "They will leave your company and any expedition they are on."
                                    .into(),
                                company(Op::Dismiss { id: id.clone() }),
                                cx,
                            );
                        },
                    )
                    .aria_label(format!("Dismiss {}", m.name)),
                ),
        )
}

pub(super) fn encounter_company(p: &Player, fight: &Fight) -> Option<Div> {
    let fighting: Vec<_> = p.fight_party(fight).collect();
    let (title, members) = if fighting.is_empty() {
        let waiting: Vec<_> = p.party_ready().collect();
        if waiting.is_empty() {
            return None;
        }
        (
            if fight.kind == FightKind::Area {
                "Party waiting · Outdoor hunt"
            } else {
                "Party waiting · Not in this encounter"
            },
            waiting,
        )
    } else {
        ("Party at your side", fighting)
    };
    Some(
        column()
            .gap_1()
            .child(status("encounter-party", title.into()))
            .child(
                row()
                    .id("encounter-companions")
                    .children(members.into_iter().map(|m| member_badge(m, None))),
            ),
    )
}

fn status(id: &'static str, text: String) -> Stateful<Div> {
    label(text.clone())
        .id(id)
        .role(Role::Status)
        .aria_label(text)
        .text_color(rgb(GOLD))
}

fn availability(p: &Player, m: &Merc) -> String {
    match p.merc_availability(m) {
        MercAvailability::Ready => "Ready".into(),
        MercAvailability::OnExpedition => "On expedition".into(),
        MercAvailability::Recovering { milliseconds } => format!(
            "Recovering · {}",
            super::recap_view::duration(milliseconds as f64 / 1000.)
        ),
    }
}

fn member_badge(m: &Merc, state: Option<String>) -> Div {
    let role = m.role();
    let (glyph, tint) = if let Some(unique) = m.unique() {
        (unique.icon.as_str(), color(&unique.tint))
    } else {
        (role.icon.as_str(), color(&role.tint))
    };
    let metadata = format!(
        "{} · Lv {}{}",
        role.name,
        m.level,
        state.map_or_else(String::new, |state| format!(" · {state}"))
    );
    row().child(icon(glyph, tint, 25.)).child(
        column()
            .gap_0()
            .child(div().text_sm().child(m.name.clone()))
            .child(
                label(metadata.clone())
                    .id(SharedString::from(format!("merc-meta-{}", m.id)))
                    .role(Role::Status)
                    .aria_label(format!("{}: {metadata}", m.name)),
            )
            .children(m.unique().map(|u| label(u.title.clone()))),
    )
}

fn company(order: Op) -> Command {
    Command::Company { order }
}
