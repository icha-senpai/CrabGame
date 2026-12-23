use super::{estate_view::estate_button, game::game_button, *};
use crabgame_engine::{
    catalog::DATA,
    combat_prep::{PrepCommand, Tactic, Threshold},
    estate::EstateCommand,
};

pub(super) const COMPANY_TAB: usize = 4;

impl GameShell {
    pub(super) fn encounter_preparation(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .child(row().child(button(
                cx,
                "combat-prep",
                "Combat preparation",
                true,
                self.prep_tab.is_some(),
                |ui, _, cx| {
                    ui.prep_tab = if ui.prep_tab.is_some() { None } else { Some(0) };
                    cx.notify();
                },
            )))
            .children(self.prep_tab.map(|i| self.prep_controls(p, i, cx)))
    }

    pub(super) fn prep_controls(&self, p: &Player, tab: usize, cx: &Context<Self>) -> Div {
        let tabs = row().children(
            ["Abilities", "Supplies", "Tactics", "Loadouts", "Company"]
                .into_iter()
                .enumerate()
                .map(|(i, title)| {
                    button(
                        cx,
                        format!("prep-tab-{i}"),
                        title,
                        true,
                        tab == i,
                        move |ui, _, cx| {
                            ui.prep_tab = Some(i);
                            cx.notify();
                        },
                    )
                    .role(Role::Tab)
                }),
        );
        let content = match tab {
            1 => column().child(heading("Supplies"))
                .child(label("Selected food"))
                .child(row().children(p.inventory.iter().filter(|(id, _)| DATA.items[*id].r#type == "food").map(|(id, qty)|
                    game_button(cx, format!("prep-food-{id}"), format!("{} ×{qty}", DATA.label(id)), true, p.food.as_ref() == Some(id),
                        Command::SelectFood { item: id.clone() }))))
                .child(threshold(cx, "Auto-eat", Threshold::Eat, p.prep.eat_at, 20, 80))
                .child(label("Auto-drink"))
                .child(row()
                    .child(estate_button(cx, "prep-potion-off", "None", true, p.estate.selected_potion.is_none(), EstateCommand::SelectPotion { id: None }))
                    .children(p.inventory.iter().filter(|(id, _)| DATA.items[*id].r#type == "potion" && !DATA.items[*id].elixir).map(|(id, qty)|
                        estate_button(cx, format!("prep-potion-{id}"), format!("{} ×{qty}", DATA.label(id)), true, p.estate.selected_potion.as_ref() == Some(id),
                            EstateCommand::SelectPotion { id: Some(id.clone()) }))))
                .child(self.prayer_controls(p, cx)),
            2 => column().child(heading("Tactics")).child(row().children([
                (Tactic::Retreat, "Retreat at low health", p.prep.retreat), (Tactic::Interrupt, "Interrupt charged moves", p.prep.interrupt),
                (Tactic::LowHealth, "Defend at low health", p.prep.defend), (Tactic::BreakHeal, "Break healing", p.prep.break_heal),
                (Tactic::Brace, "Brace for charged strikes", p.prep.brace),
                (Tactic::StopOnTask, "Stop when Slayer task finishes", p.prep.stop_task),
            ].into_iter().enumerate().map(|(i, (rule, text, selected))| prep(cx, format!("tactic-{i}"), format!("{text} · {}", if selected { "On" } else { "Off" }),
                true, selected, PrepCommand::Toggle { rule }))))
                .child(threshold(cx, "Retreat", Threshold::Retreat, p.prep.retreat_at, 10, 50))
                .child(threshold(cx, "Defend", Threshold::Defend, p.prep.low_at, 15, 70)),
            3 => column().child(heading("Loadouts")).children((0..3).map(|slot| {
                let lo = p.prep.loadouts.get(&slot);
                panel().id(("loadout", slot)).child(lo.map_or_else(|| format!("Loadout {} · Empty", slot + 1), |lo| lo.name.clone()))
                    .children(lo.map(|lo| label(lo.equipment.values().map(|id| DATA.label(id)).collect::<Vec<_>>().join(" · "))))
                    .child(row()
                        .child(prep(cx, "save-loadout", "Save current", true, false, PrepCommand::Save { slot, name: lo.map_or_else(String::new, |lo| lo.name.clone()) }))
                        .child(prep(cx, "apply-loadout", "Equip loadout", lo.is_some(), false, PrepCommand::Apply { slot }))
                        .child(prep(cx, "remove-loadout", "Clear loadout", lo.is_some(), false, PrepCommand::Delete { slot })))
            })),
            COMPANY_TAB => self.company_view(p, cx),
            _ => column().child(row().child(heading("Abilities")).child(prep(cx, "auto-ability",
                if p.prep.auto { "Use automatically · On" } else { "Use automatically · Off" }, true, p.prep.auto, PrepCommand::Toggle { rule: Tactic::Auto })))
                .child(label("The bar is a priority list. Abilities spend energy, recharge separately, and may be held for a tactic."))
                .child(row().children(p.ability_bar().iter().enumerate().map(|(i, id)| {
                    let name = DATA.abilities[p.style_type()].iter().find(|a| &a.id == id).map_or(id.as_str(), |a| &a.name);
                    panel().id(("ability-slot", i)).child(label(format!("{} · {name}", i + 1))).child(row()
                        .child(prep(cx, "ability-up", "Earlier", i > 0, false, PrepCommand::MoveAbility { id: id.clone(), earlier: true }))
                        .child(prep(cx, "ability-down", "Later", i + 1 < p.ability_bar().len(), false, PrepCommand::MoveAbility { id: id.clone(), earlier: false })))
                })))
                .child(row().items_start().children(DATA.abilities[p.style_type()].iter().map(|a| {
                    let selected = p.ability_bar().contains(&a.id);
                    panel().w(px(211.)).child(row().child(icon(&a.icon, GOLD, 25.)).child(a.name.clone()))
                        .child(label(format!("Level {} · {} energy · {}s cooldown", a.lvl, a.cost, a.cd)))
                        .child(prep(cx, format!("ability-{}", a.id), if selected { "Remove" } else { "Add to bar" },
                            p.ability_level() >= a.lvl && (selected || p.ability_bar().len() < 3), selected, PrepCommand::ToggleAbility { id: a.id.clone() }))
                }))),
        };
        panel().child(tabs).child(content)
    }
}
fn prep(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    enabled: bool,
    active: bool,
    order: PrepCommand,
) -> Stateful<Div> {
    game_button(cx, id, label, enabled, active, Command::Prep { order })
}
fn threshold(
    cx: &Context<GameShell>,
    title: &'static str,
    kind: Threshold,
    n: u32,
    min: u32,
    max: u32,
) -> Stateful<Div> {
    row()
        .id(title)
        .child(label(format!("{title} below {n}%")))
        .child(prep(
            cx,
            "threshold-minus",
            "−5%",
            n > min,
            false,
            PrepCommand::Threshold {
                kind,
                percent: n.saturating_sub(5),
            },
        ))
        .child(prep(
            cx,
            "threshold-plus",
            "+5%",
            n < max,
            false,
            PrepCommand::Threshold {
                kind,
                percent: n + 5,
            },
        ))
}
