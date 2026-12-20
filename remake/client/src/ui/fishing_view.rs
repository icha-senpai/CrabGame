use super::{
    game::{game_button, meter},
    wayfinding::AnchorKind,
    *,
};
use crabgame_engine::{Activity, catalog::DATA};
use gpui::{linear_color_stop, linear_gradient, rgb};

impl GameShell {
    pub(super) fn fishing_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let waters = || DATA.actions.iter().filter(|a| a.skill == "fishing");
        let live = match &p.activity {
            Some(Activity::Skill(s)) if s.skill == "fishing" => Some(s),
            _ => None,
        };
        let water = self
            .fishing_water
            .as_deref()
            .and_then(|id| DATA.action("fishing", id))
            .or_else(|| live.and_then(|s| DATA.action("fishing", &s.action)))
            .or_else(|| waters().filter(|a| p.can_start(a)).last())
            .or_else(|| waters().next())
            .expect("fishing waters");
        let active = live.filter(|s| s.action == water.id);
        let seconds = p.action_time(water);
        let progress = active.map_or(0., |s| (s.progress / seconds).clamp(0., 1.));
        let tint = color(&water.tint);
        let [top, bottom] = &DATA.fishing.scenes[&water.id];
        let backdrop = linear_gradient(
            180.,
            linear_color_stop(rgb(color(top)), 0.),
            linear_color_stop(rgb(color(bottom)), 1.),
        );
        let scene = div()
            .relative()
            .overflow_hidden()
            .w_full()
            .h(px(120.))
            .rounded_md()
            .bg(backdrop)
            .child(
                div()
                    .absolute()
                    .top(px(13.))
                    .right(px(33.))
                    .rounded_full()
                    .size(px(21.))
                    .bg(rgb(0xf4dda3)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(0.))
                    .left_0()
                    .right_0()
                    .h(px(56.))
                    .bg(rgb(color(bottom))),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(29.))
                    .left(px(18.))
                    .child(icon("fishing", 0xf4dda3, 58.)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(
                        if progress >= 0.82 && !DisplayPrefs::get(cx).reduce_motion {
                            39.
                        } else {
                            47.
                        },
                    ))
                    .right(px(74.))
                    .rounded_full()
                    .size(px(11.))
                    .bg(rgb(0xea534c)),
            );
        let info = panel()
            .flex_1()
            .min_w(px(230.))
            .child(heading(water.name.clone()))
            .child(scene)
            .child(label(if progress >= 0.82 {
                "Biting…"
            } else if active.is_some() {
                "Casting…"
            } else {
                "Line out of the water"
            }))
            .child(meter(progress, tint))
            .child(label(format!("{seconds:.2}s per cast")))
            .child(game_button(
                cx,
                "cast-line",
                if active.is_some() {
                    "Reel in"
                } else {
                    "Cast line"
                },
                active.is_some() || p.can_start(water),
                active.is_some(),
                Command::StartSkill {
                    skill: "fishing".into(),
                    action: water.id.clone(),
                },
            ))
            .children((!p.fishing.recent.is_empty()).then(|| {
                column()
                    .child(heading("Recent catches"))
                    .child(row().children(p.fishing.recent.iter().map(|c| {
                        row()
                            .child(icon(&DATA.items[&c.id].icon, tint, 19.))
                            .child(label(format!("{} ×{}", DATA.label(&c.id), c.n)))
                    })))
            }));
        let catch = panel()
            .flex_1()
            .min_w(px(230.))
            .child(heading("Catch table"))
            .children(p.catch_table(water).into_iter().map(|(id, chance)| {
                column()
                    .gap_1()
                    .child(
                        row()
                            .justify_between()
                            .child(
                                row()
                                    .child(icon(&DATA.items[id].icon, tint, 23.))
                                    .child(DATA.label(id).to_owned()),
                            )
                            .child(label(chance.map_or_else(
                                || format!("Requires Lv {}", DATA.fish[id].lvl),
                                |c| format!("{:.1}%", c * 100.),
                            ))),
                    )
                    .children(chance.map(|c| meter(c, tint)))
            }))
            .child(heading("Bait"))
            .children(DATA.fishing.baits.iter().map(|b| {
                let chosen = p.fishing.bait.as_ref() == Some(&b.id);
                game_button(
                    cx,
                    format!("bait-{}", b.id),
                    format!(
                        "{} ×{} · +{:.0}% power",
                        DATA.label(&b.id),
                        p.qty(&b.id),
                        b.power * 100.
                    ),
                    true,
                    chosen,
                    Command::SetBait {
                        item: (!chosen).then(|| b.id.clone()),
                    },
                )
            }))
            .child(label(match (&p.fishing.bait, p.active_bait()) {
                (_, Some(_)) => "Uses one bait per cast.",
                (Some(_), None) => "Out of the selected bait. Fishing continues without it.",
                _ => "No bait selected.",
            }));
        column()
            .child(heading("Fishing waters"))
            .child(row().children(waters().map(|a| {
                let id = a.id.clone();
                let state = if !p.can_start(a) {
                    if let Some(festival) = &a.festival {
                        if !p.festival_is(festival) {
                            "Festival only".into()
                        } else {
                            format!("Lv {}", a.lvl)
                        }
                    } else {
                        format!(
                            "Lv {} · Rod {}",
                            a.lvl,
                            a.tool.as_ref().map_or(1, |t| t.tier)
                        )
                    }
                } else if live.is_some_and(|s| s.action == a.id) {
                    "Fishing".into()
                } else {
                    format!(
                        "Lv {} · Mastery {}",
                        a.lvl,
                        p.mastery_level("fishing", &a.id)
                    )
                };
                button(
                    cx,
                    format!("water-{}", a.id),
                    format!("{} · {state}", a.name),
                    true,
                    a.id == water.id,
                    move |ui, _, cx| {
                        ui.fishing_water = Some(id.clone());
                        cx.notify();
                    },
                )
            })))
            .child(
                row()
                    .items_start()
                    .child(self.point_at(AnchorKind::Action, &water.id, info))
                    .child(catch),
            )
    }
}
