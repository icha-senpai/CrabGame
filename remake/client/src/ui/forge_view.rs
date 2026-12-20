use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{
    catalog::DATA,
    forge::{Cost, ForgeCommand},
};

#[derive(Default, PartialEq, Clone, Copy)]
enum RelicMode {
    #[default]
    Reforge,
    Fuse,
    Reshape,
}

pub(super) struct ForgeUi {
    relics: bool,
    protect: bool,
    seal: bool,
    mode: RelicMode,
    target: Option<(String, Option<String>)>,
    quality: usize,
    base: usize,
}
impl Default for ForgeUi {
    fn default() -> Self {
        Self {
            relics: false,
            protect: true,
            seal: false,
            mode: RelicMode::Reforge,
            target: None,
            quality: 0,
            base: 0,
        }
    }
}

impl GameShell {
    pub(super) fn forge_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .child(
                row()
                    .child(
                        button(
                            cx,
                            "forge-enchant-tab",
                            "Enchanting",
                            true,
                            !self.forge_ui.relics,
                            |ui, _, cx| {
                                ui.forge_ui.relics = false;
                                cx.notify();
                            },
                        )
                        .role(Role::Tab),
                    )
                    .child(
                        button(
                            cx,
                            "forge-relic-tab",
                            "Relic Forge",
                            true,
                            self.forge_ui.relics,
                            |ui, _, cx| {
                                ui.forge_ui.relics = true;
                                cx.notify();
                            },
                        )
                        .role(Role::Tab),
                    ),
            )
            .children(p.forge.last.as_ref().map(|s| {
                div()
                    .id("forge-result")
                    .role(Role::Status)
                    .aria_label(s.clone())
                    .child(label(s.clone()))
            }))
            .child(if self.forge_ui.relics {
                self.relics_view(p, cx)
            } else {
                self.enchant_view(p, cx)
            })
    }
    fn enchant_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let rules = &DATA.forge;
        let max = rules.enchants.len();
        column().child(panel().child(row().child(icon("anvil-impact", 0xc58cff, 54.)).child(heading("Enchant equipment slots")))
            .child(label(format!("Each enchantment rank adds {:.0}% to the stats of equipment in that slot. Maximum rank +{max}.",
                rules.enchant_per_level * 100.)))
            .child(row().child(button(cx, "enchant-protect", "Protect risky enchantments", true, self.forge_ui.protect,
                |ui, _, cx| { ui.forge_ui.protect = !ui.forge_ui.protect; cx.notify(); }))
                .child(label(format!("{} ×{}", DATA.label(&rules.protect_item), p.qty(&rules.protect_item))))))
            .child(row().items_start().children(rules.slots.iter().map(|slot| {
                let title = slot.get(..1).map_or_else(|| slot.clone(), |letter| format!("{}{}", letter.to_uppercase(), &slot[1..]));
                let it = p.equipment.get(slot).and_then(|id| DATA.item(id));
                let level = p.enchant_level(slot);
                panel().w(px(218.)).child(row().child(icon(it.map_or("checked-shield", |i| &i.icon), 0xc58cff, 29.))
                    .child(column().gap_0().child(label(title)).child(it.map_or("Empty", |i| &i.name).to_owned()))
                    .child(label(format!("+{level}"))))
                    .child(meter(level as f64 / max as f64, 0xc58cff))
                    .children(it.map(|i| label(i.stats.iter().map(|(k, v)| {
                        let stat = v * p.enchant_multiplier(slot);
                        if k == "mDmg" { format!("{:.0}% {k}", stat * 100.) } else { format!("{stat:.0} {k}") }
                    }).collect::<Vec<_>>().join(" · "))))
                    .children((level == max).then(|| label("Fully enchanted")))
                    .children(rules.enchants.get(level).map(|r| {
                        let protected = self.forge_ui.protect && p.qty(&rules.protect_item) > 0;
                        column().gap_1().child(label(format!("{} gold", r.gold)))
                            .children(r.items.iter().map(|(id, qty)| label(format!("{}: {} / {qty}", DATA.label(id), p.qty(id)))))
                            .child(label(format!("{:.0}% chance{}", p.enchant_chance(r)*100., if r.risky {
                                if protected { " · Protected" } else { " · May lose a rank" }
                            } else { "" })))
                            .child(forge_button(cx, format!("enchant-{slot}"), format!("Enchant to +{}", level + 1), p.can_enchant(r),
                                ForgeCommand::Enchant { slot: slot.clone(), level, protect: self.forge_ui.protect }))
                    }))
            })))
    }
    fn relics_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let rules = &DATA.forge;
        let mode = self.forge_ui.mode;
        let all: Vec<_> = p
            .relics_owned()
            .into_iter()
            .filter(|&(_, slot, _)| mode != RelicMode::Reshape || slot.is_none())
            .collect();
        let target = all
            .iter()
            .find(|&&(id, slot, _)| {
                self.forge_ui
                    .target
                    .as_ref()
                    .is_some_and(|(wanted, place)| wanted == id && place.as_deref() == slot)
            })
            .or_else(|| all.first())
            .copied();
        let tabs = row().children(
            [
                (RelicMode::Reforge, "Reforge"),
                (RelicMode::Fuse, "Fuse"),
                (RelicMode::Reshape, "Reshape"),
            ]
            .into_iter()
            .map(|(m, name)| {
                button(
                    cx,
                    format!("forge-mode-{name}"),
                    name,
                    true,
                    m == mode,
                    move |ui, _, cx| {
                        ui.forge_ui.mode = m;
                        cx.notify();
                    },
                )
                .role(Role::Tab)
            }),
        );
        let base_choices = |selected: usize, hide: Option<&str>| {
            row().children(
                rules
                    .bases
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| Some(b.id.as_str()) != hide)
                    .map(|(i, b)| {
                        button(
                            cx,
                            format!("forge-base-{}", b.id),
                            b.name.clone(),
                            true,
                            selected == i,
                            move |ui, _, cx| {
                                ui.forge_ui.base = i;
                                cx.notify();
                            },
                        )
                    }),
            )
        };
        let content = if mode == RelicMode::Fuse {
            let q = &rules.qualities[self.forge_ui.quality];
            let next = &rules.qualities[self.forge_ui.quality + 1];
            let base = &rules.bases[self.forge_ui.base];
            let inputs = p.fuse_inputs(&q.id);
            let cost = &rules.fuse[&q.id];
            column().child(heading("Fuse matching qualities"))
                .child(label("Only unlocked relics in your bag can be fused. The forge starts with the relic type you have most of."))
                .child(row().children(rules.qualities.iter().enumerate().filter(|(_, q)| rules.fuse.contains_key(&q.id)).map(|(i, q)| {
                    button(cx, format!("fuse-{}", q.id), q.name.clone(), true, i == self.forge_ui.quality,
                        move |ui, _, cx| { ui.forge_ui.quality = i; cx.notify(); })
                })))
                .child(base_choices(self.forge_ui.base, None))
                .child(label(format!("Consumes {} / {}: {}", inputs.len(), rules.fuse_count, inputs.iter().map(|id| DATA.label(id)).collect::<Vec<_>>().join(", "))))
                .child(label(format!("Creates {} · {}", base.name, next.name)))
                .child(cost_label(p, cost))
                .child(forge_button(cx, "fuse-relic", "Fuse relics", inputs.len() == rules.fuse_count && p.can_pay_forge(cost),
                    ForgeCommand::Fuse { quality: q.id.clone(), base: base.id.clone() }))
        } else {
            let choices =
                panel()
                    .child(heading("Your relics"))
                    .children(all.iter().enumerate().map(|(i, &(id, slot, qty))| {
                        let key = (id.to_owned(), slot.map(str::to_owned));
                        let place = slot.map_or_else(
                            || format!("×{qty} in bag"),
                            |slot| format!("Worn · {slot}"),
                        );
                        button(
                            cx,
                            format!("forge-stock-{i}"),
                            format!("{} · {place}", DATA.label(id)),
                            true,
                            target.is_some_and(|(a, b, _)| a == id && b == slot),
                            move |ui, _, cx| {
                                ui.forge_ui.target = Some(key.clone());
                                cx.notify();
                            },
                        )
                    }));
            let work = if let Some((id, slot, _)) = target {
                let item = &DATA.items[id];
                let q = item.quality.as_deref().expect("relic quality");
                let original = item.relic.as_deref();
                let card = panel().flex_1().min_w(px(215.)).child(
                    row()
                        .child(icon(&item.icon, GOLD, 33.))
                        .child(heading(item.name.clone())),
                );
                if mode == RelicMode::Reforge {
                    let has_seal = p.qty(&rules.seal) > 0;
                    let sealed = self.forge_ui.seal && has_seal;
                    card.child(button(
                        cx,
                        "relic-seal",
                        format!(
                            "Seal with {} (×{})",
                            DATA.label(&rules.seal),
                            p.qty(&rules.seal)
                        ),
                        has_seal,
                        sealed,
                        |ui, _, cx| {
                            ui.forge_ui.seal = !ui.forge_ui.seal;
                            cx.notify();
                        },
                    ))
                    .child(label(
                        "A seal prevents a downgrade and is spent on the attempt.",
                    ))
                    .children(rules.reforge.get(q).map(|cost| {
                        column()
                            .children(p.reforge_odds(q, sealed).into_iter().map(
                                |(quality, chance)| {
                                    row()
                                        .justify_between()
                                        .child(label(quality.name.clone()))
                                        .child(label(format!("{:.1}%", chance * 100.)))
                                },
                            ))
                            .child(cost_label(p, cost))
                            .child(forge_button(
                                cx,
                                "reforge-relic",
                                "Reforge relic",
                                p.can_pay_forge(cost),
                                ForgeCommand::Reforge {
                                    item: id.to_owned(),
                                    slot: slot.map(str::to_owned),
                                    sealed,
                                },
                            ))
                    }))
                    .children(
                        (!rules.reforge.contains_key(q))
                            .then(|| label("Already at the highest quality.")),
                    )
                } else {
                    let chosen = if Some(rules.bases[self.forge_ui.base].id.as_str()) == original {
                        rules
                            .bases
                            .iter()
                            .position(|b| Some(b.id.as_str()) != original)
                            .expect("alternative base")
                    } else {
                        self.forge_ui.base
                    };
                    let base = &rules.bases[chosen];
                    let cost = &rules.reshape[q];
                    card.child(label(
                        "Reshaping changes the kind of relic and keeps its quality.",
                    ))
                    .child(base_choices(chosen, original))
                    .child(label(DATA.label(&format!("{}_{q}", base.id)).to_owned()))
                    .child(cost_label(p, cost))
                    .child(forge_button(
                        cx,
                        "reshape-relic",
                        "Reshape relic",
                        p.can_pay_forge(cost),
                        ForgeCommand::Reshape {
                            item: id.to_owned(),
                            base: base.id.clone(),
                        },
                    ))
                }
            } else {
                panel().flex_1().child(label(
                    "No eligible relics. Find relics from omens or weekly boss milestones.",
                ))
            };
            row().items_start().child(choices).child(work)
        };
        column()
            .child(
                panel()
                    .child(
                        row()
                            .child(icon("anvil-impact", GOLD, 50.))
                            .child(heading("Relic Forge")),
                    )
                    .child(label(format!(
                        "{} stardust · Heat {} / {}",
                        p.qty("stardust"),
                        p.forge.heat,
                        rules.heat_max
                    )))
                    .child(meter(
                        f64::from(p.forge.heat) / f64::from(rules.heat_max),
                        0xff9a3c,
                    )),
            )
            .child(tabs)
            .child(content)
    }
}

fn cost_label(p: &Player, c: &Cost) -> Div {
    label(format!(
        "{} gold · {} / {} stardust",
        c.gold,
        p.qty("stardust"),
        c.dust
    ))
}
fn forge_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    ready: bool,
    order: ForgeCommand,
) -> Stateful<Div> {
    game_button(cx, id, text, ready, false, Command::Forge { order })
}
