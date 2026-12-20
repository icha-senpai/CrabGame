use super::{game::game_button, *};
use crabgame_engine::{
    appearance::{Cosmetic, Kind},
    catalog::DATA,
};

impl GameShell {
    pub(super) fn open_appearance(
        &self,
        cx: &Context<Self>,
        id: impl Into<SharedString>,
        title: &str,
        kind: Kind,
    ) -> Stateful<Div> {
        button(
            cx,
            id,
            title.to_owned(),
            self.pending.is_none(),
            false,
            move |ui, _, cx| {
                ui.modal = Some(Modal::Appearance(kind));
                cx.notify();
            },
        )
    }

    pub(super) fn appearance_modal(&self, kind: Kind, cx: &Context<Self>) -> Div {
        let Some(p) = self.player.as_ref() else {
            return panel();
        };
        let (avatar, tint) = p.portrait();
        let chosen = p.equipped_cosmetic(kind);
        let ready = self.pending.is_none();
        let tabs = row().children(Kind::ALL.into_iter().map(|tab| {
            let unlocked = tab
                .options()
                .iter()
                .filter(|c| p.cosmetic_unlocked(tab, c))
                .count();
            let name = match tab {
                Kind::Title => "Titles",
                Kind::Avatar => "Portraits",
                Kind::Tint => "Colours",
            };
            button(
                cx,
                format!("appearance-tab-{}", tab.key()),
                format!("{name} · {unlocked}/{}", tab.options().len()),
                ready,
                tab == kind,
                move |ui, _, cx| {
                    ui.modal = Some(Modal::Appearance(tab));
                    cx.notify();
                },
            )
            .role(Role::Tab)
        }));
        let options =
            kind.options().iter().map(|c| {
                let unlocked = p.cosmetic_unlocked(kind, c);
                let active = chosen == Some(&c.id);
                let hint = hint(p, c);
                let caption = c.label().into_owned();
                let id = c.id.clone();
                let option = button(
                    cx,
                    format!("cosmetic-{}-{id}", kind.key()),
                    caption,
                    ready && unlocked,
                    active,
                    move |ui, _, cx| {
                        ui.send(
                            Request::Game(Command::Appearance {
                                kind,
                                id: Some(id.clone()),
                            }),
                            Pending::Stay,
                            cx,
                        );
                    },
                );
                column()
                    .gap_1()
                    .child(
                        row()
                            .children((kind == Kind::Avatar).then(|| {
                                icon(&c.id, if unlocked { color(tint) } else { MUTED }, 24.)
                            }))
                            .children((kind == Kind::Tint).then(|| {
                                div()
                                    .size(px(18.))
                                    .rounded_full()
                                    .bg(rgb(color(&c.id)))
                                    .border_1()
                                    .border_color(rgb(BORDER))
                            }))
                            .child(option)
                            .children(active.then(|| label("Equipped"))),
                    )
                    .children(
                        (!unlocked)
                            .then(|| row().child(icon("padlock", MUTED, 13.)).child(label(hint))),
                    )
            });
        panel()
            .child(heading("Appearance"))
            .child(
                row()
                    .child(
                        div()
                            .size(px(55.))
                            .rounded_full()
                            .bg(rgb(color(tint)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(avatar, 0xf4eadc, 35.)),
                    )
                    .child(
                        column()
                            .gap_1()
                            .child(heading(p.titled_name().into_owned()))
                            .child(label(
                                "Choose a title, portrait or colour. Changes save immediately.",
                            )),
                    ),
            )
            .child(tabs)
            .child(
                div()
                    .id(SharedString::from(format!(
                        "appearance-options-{}",
                        kind.key()
                    )))
                    .max_h(px(275.))
                    .overflow_y_scroll()
                    .child(
                        column()
                            .gap_2()
                            .child(game_button(
                                cx,
                                "appearance-default",
                                match kind {
                                    Kind::Title => "No title",
                                    Kind::Avatar => "Original portrait",
                                    Kind::Tint => "Original colour",
                                },
                                ready,
                                false,
                                Command::Appearance { kind, id: None },
                            ))
                            .children(options),
                    ),
            )
            .child(button(
                cx,
                "close-appearance",
                "Close appearance",
                ready,
                false,
                |ui, _, cx| ui.cancel(cx),
            ))
    }
}

fn hint(p: &Player, c: &Cosmetic) -> String {
    if let Some(id) = &c.ach {
        let name = DATA
            .achievements
            .iter()
            .find(|a| a.id == *id)
            .map_or(id.as_str(), |a| &a.name);
        format!("Achievement: {name}")
    } else if let Some(id) = &c.festival {
        let name = DATA
            .festivals
            .seasons
            .iter()
            .find(|f| f.id == *id)
            .map_or(id.as_str(), |f| &f.name);
        format!("Buy during {name}")
    } else if let Some(n) = c.lives {
        format!("Rebirths: {} / {n}", p.aether.count)
    } else if let Some(n) = c.beasts {
        format!("Roaming beasts slain: {} / {n}", p.lodge.beast_kills)
    } else if let Some(o) = &c.omen {
        let count = o.n.unwrap_or(1);
        if let Some((id, seen)) = o
            .seen
            .as_ref()
            .zip(o.seen.as_ref().and_then(|id| p.omens.seen.get(id)))
        {
            let name = DATA
                .omens
                .signs
                .iter()
                .find(|r| r.id == *id)
                .map_or(id.as_str(), |r| &r.name);
            format!("Witness {name}: {seen} / {count}")
        } else if let Some((id, killed)) = o
            .kill
            .as_ref()
            .zip(o.kill.as_ref().and_then(|id| p.omens.kills.get(id)))
        {
            let monster = p.omen_monster(id);
            let name = monster.as_ref().map_or(id.as_str(), |m| m.name.as_str());
            format!("Defeat {name}: {killed} / {count}")
        } else if let Some(n) = o.wishes.filter(|_| p.omens.seen.contains_key("comet")) {
            format!("Wishes made: {} / {n}", p.wishes())
        } else {
            "Discover an omen to reveal this unlock.".into()
        }
    } else {
        String::new()
    }
}
