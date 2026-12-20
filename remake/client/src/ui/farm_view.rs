use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{catalog::DATA, farm::FarmCommand};

impl GameShell {
    pub(super) fn farm_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let rules = &DATA.farm;
        let target = self
            .plot_target
            .filter(|&i| p.plots.get(i).is_some_and(Option::is_none));
        let empty = p.plots.iter().any(Option::is_none);
        let ready = p.plots.iter().flatten().any(|pl| pl.remaining <= 0.);
        let plots =
            row()
                .items_start()
                .children(p.plots.iter().enumerate().map(|(index, plot)| {
                    let card = panel()
                        .w(px(200.))
                        .child(label(format!("Plot {}", index + 1)));
                    if let Some(plot) = plot {
                        let crop = &DATA.items[&plot.crop];
                        let pests = plot.event.as_deref() == Some("pests");
                        card.child(
                            row()
                                .child(icon(&crop.icon, 0x75b04f, 26.))
                                .child(crop.name.clone()),
                        )
                        .child(label(if plot.remaining <= 0. {
                            "Ready".into()
                        } else {
                            format!("{} remaining", time(plot.remaining))
                        }))
                        .child(meter(1. - plot.remaining / plot.total, 0x75b04f))
                        .children(plot.event.as_ref().map(|_| {
                            label(if pests {
                                "Pests · half yield"
                            } else {
                                "Bountiful · double yield"
                            })
                        }))
                        .children(
                            (plot.soil > 0)
                                .then(|| label(format!("Fertilized · soil {}", plot.soil))),
                        )
                        .child(row().children(rules.soil.iter().map(|s| {
                            farm_button(
                                cx,
                                format!("soil-{index}-{}", s.id),
                                DATA.label(&s.id).to_owned(),
                                p.can_fertilize(index, s),
                                FarmCommand::Fertilize {
                                    plot: index,
                                    soil: s.id.clone(),
                                },
                            )
                        })))
                        .children(pests.then(|| {
                            farm_button(
                                cx,
                                format!("shoo-{index}"),
                                "Shoo pests",
                                true,
                                FarmCommand::Shoo { plot: index },
                            )
                        }))
                        .child(game_button(
                            cx,
                            format!("harvest-{index}"),
                            "Harvest",
                            plot.remaining <= 0.,
                            false,
                            Command::Harvest { plot: index },
                        ))
                    } else {
                        card.child(icon("plant-seed", MUTED, 26.)).child(button(
                            cx,
                            format!("plot-{index}"),
                            "Select empty plot",
                            true,
                            target == Some(index),
                            move |ui, _, cx| {
                                ui.plot_target = Some(index);
                                cx.notify();
                            },
                        ))
                    }
                }));
        let seeds = panel()
            .child(
                row()
                    .justify_between()
                    .child(heading("Seed bag"))
                    .child(button(
                        cx,
                        "farm-all-plots",
                        "All empty plots",
                        empty,
                        target.is_none(),
                        |ui, _, cx| {
                            ui.plot_target = None;
                            cx.notify();
                        },
                    )),
            )
            .child(label(target.map_or_else(
                || "Select a seed to plant it in every empty plot.".into(),
                |i| format!("Select a seed for plot {}.", i + 1),
            )))
            .child(
                row().children(DATA.crops_in_order.iter().filter_map(|crop| {
                    let seed = format!("{crop}_seed");
                    let qty = p.qty(&seed);
                    let def = &DATA.crops[crop];
                    if qty == 0 && def.hybrid && !p.farm.hybrids.contains(crop) {
                        return None;
                    }
                    let name = format!(
                        "{} ×{qty} · Lv {}{}",
                        DATA.label(crop),
                        def.lvl,
                        if p.crop_in_season(crop) {
                            " · In season"
                        } else {
                            ""
                        }
                    );
                    let order = target.map_or_else(
                        || Command::Farm {
                            order: FarmCommand::PlantAll { crop: crop.clone() },
                        },
                        |plot| Command::Plant {
                            plot,
                            crop: crop.clone(),
                        },
                    );
                    Some(self.point_at(
                        super::wayfinding::AnchorKind::Crop,
                        crop,
                        div().rounded_md().child(game_button(
                            cx,
                            format!("seed-{crop}"),
                            name,
                            empty && qty > 0 && p.level("farming") >= def.lvl,
                            false,
                            order,
                        )),
                    ))
                })),
            );
        let yard = row()
            .items_start()
            .children(rules.buildings.iter().map(|b| {
                let rank = p.building_level(&b.id);
                let ready = p.farm_ready(b);
                let effect = match b.id.as_str() {
                    "coop" => "Produces eggs and feathers".into(),
                    "hive" => "Produces honey; flowers add extra honey".into(),
                    "scarecrow" => format!(
                        "Keeps {:.0}% of pests away",
                        (rank.max(1) as f64 * rules.scarecrow).min(1.) * 100.
                    ),
                    _ => format!(
                        "Crops grow {:.0}% faster",
                        rank.max(1) as f64 * b.speed * 100.
                    ),
                };
                panel()
                    .w(px(215.))
                    .child(
                        row()
                            .child(icon(&b.icon, 0x75b04f, 27.))
                            .child(b.name.clone()),
                    )
                    .child(label(format!("Level {rank} · {effect}")))
                    .children(p.farm_next_seconds(b).map(|seconds| {
                        column()
                            .gap_1()
                            .child(label(format!(
                                "Batches: {ready}/{} · next in {}",
                                b.store.unwrap_or(0) * rank,
                                time(seconds)
                            )))
                            .child(farm_button(
                                cx,
                                format!("collect-{}", b.id),
                                "Collect",
                                ready > 0,
                                FarmCommand::Collect { id: b.id.clone() },
                            ))
                    }))
                    .children(b.costs.get(rank).map(|cost| {
                        column()
                            .gap_1()
                            .child(label(
                                cost.iter()
                                    .map(|(id, qty)| {
                                        format!(
                                            "{qty} {}",
                                            if id == "gold" {
                                                id.as_str()
                                            } else {
                                                DATA.label(id)
                                            }
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" · "),
                            ))
                            .child(farm_button(
                                cx,
                                format!("build-{}", b.id),
                                if rank == 0 { "Build" } else { "Upgrade" },
                                p.can_pay(cost),
                                FarmCommand::Build { id: b.id.clone() },
                            ))
                    }))
            }));
        column()
            .child(
                row()
                    .justify_between()
                    .child(heading("Farm plots"))
                    .child(label(format!("Season: {}", p.calendar.season())))
                    .child(game_button(
                        cx,
                        "auto-farm",
                        if p.auto_farm {
                            "Auto-farm: on"
                        } else {
                            "Auto-farm: off"
                        },
                        true,
                        p.auto_farm,
                        Command::SetAutoFarm {
                            enabled: !p.auto_farm,
                        },
                    ))
                    .child(farm_button(
                        cx,
                        "farm-harvest-all",
                        "Harvest all",
                        ready,
                        FarmCommand::HarvestAll,
                    )),
            )
            .child(self.point_at(super::wayfinding::AnchorKind::Plots, "", plots))
            .child(seeds)
            .child(heading("Farm buildings"))
            .child(yard)
            .child(
                panel()
                    .child(heading(format!(
                        "Almanac · {} / {} hybrids",
                        p.farm.hybrids.len(),
                        rules.hybrids.len()
                    )))
                    .children(rules.hybrids.iter().map(|h| {
                        let [a, b] = &h.parents;
                        label(format!(
                            "{} + {} → {}",
                            DATA.label(a),
                            DATA.label(b),
                            if p.farm.hybrids.contains(&h.id) {
                                DATA.label(&h.id)
                            } else {
                                "Unknown hybrid"
                            }
                        ))
                    })),
            )
    }
}
fn time(secs: f64) -> String {
    let secs = secs.ceil().max(0.) as u64;
    format!("{}:{:02}", secs / 60, secs % 60)
}
fn farm_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    ready: bool,
    order: FarmCommand,
) -> Stateful<Div> {
    game_button(cx, id, text, ready, false, Command::Farm { order })
}
