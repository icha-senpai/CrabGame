use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{catalog::DATA, story::StoryCommand};

impl GameShell {
    pub(super) fn journal_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let data = &DATA.story;
        let reg = column()
            .child(
                panel()
                    .child(
                        row()
                            .justify_between()
                            .child(heading("Journal"))
                            .child(label(format!(
                                "{} of {} chapters",
                                p.story.chapters.len(),
                                data.chapters.len()
                            )))
                            .child(story_button(
                                cx,
                                "read-all",
                                "Mark all as read",
                                p.journal_unread() > 0,
                                false,
                                StoryCommand::ReadAll,
                            )),
                    )
                    .child(meter(
                        p.story.chapters.len() as f64 / data.chapters.len() as f64,
                        GOLD,
                    )),
            )
            .child(
                row().children(["Story", "People", "Memories"].into_iter().enumerate().map(
                    |(i, label)| {
                        button(
                            cx,
                            format!("journal-tab-{i}"),
                            label,
                            true,
                            self.story_tab == i,
                            move |ui, _, cx| {
                                ui.story_tab = i;
                                ui.scroll = gpui::ScrollHandle::new();
                                cx.notify();
                            },
                        )
                        .role(Role::Tab)
                    },
                )),
            );
        match self.story_tab {
            1 => reg.child(
                row()
                    .items_start()
                    .children(data.people.iter().map(|person| {
                        let met = p.chapter_unlocked(&person.met);
                        let can_talk = p.talk_lines(person).next().is_some();
                        let last = p
                            .story
                            .last_line
                            .as_ref()
                            .filter(|(id, _)| id == &person.id)
                            .and_then(|(_, line)| person.lines.iter().find(|l| &l.id == line))
                            .and_then(|l| l.text.as_deref());
                        panel()
                            .w(px(246.))
                            .child(
                                row()
                                    .child(icon(
                                        if met { &person.icon } else { "hood" },
                                        if met { color(&person.tint) } else { MUTED },
                                        26.,
                                    ))
                                    .child(if met {
                                        p.story_text(&person.name)
                                    } else {
                                        "???".into()
                                    }),
                            )
                            .child(label(if met {
                                person.role.clone()
                            } else {
                                "Someone you have not met".into()
                            }))
                            .children(met.then(|| label(p.story_text(&person.desc))))
                            .children(last.map(|text| label(format!("“{}”", p.story_text(text)))))
                            .children(can_talk.then(|| {
                                story_button(
                                    cx,
                                    format!("talk-{}", person.id),
                                    "Talk",
                                    true,
                                    false,
                                    StoryCommand::Talk {
                                        person: person.id.clone(),
                                    },
                                )
                            }))
                    })),
            ),
            2 => reg.child(
                panel()
                    .child(heading("Memories"))
                    .child(label(
                        "Remember past lives and the peoples you have lived among.",
                    ))
                    .children(data.memories.iter().map(|m| {
                        let race = m
                            .race
                            .as_ref()
                            .and_then(|id| DATA.races.iter().find(|r| r.id == *id));
                        if !p.memory_unlocked(m) {
                            return row().child(icon("padlock", MUTED, 21.)).child(label(
                                race.map_or_else(
                                    || format!("Recall after rebirth {}", m.n.unwrap_or(0)),
                                    |r| format!("Complete a life as {}", r.name),
                                ),
                            ));
                        }
                        let open = self.chapter == Some(m.id.as_str());
                        column()
                            .gap_1()
                            .child(
                                row()
                                    .child(icon(
                                        race.map_or("ankh", |r| &r.icon),
                                        race.map_or(GOLD, |r| color(&r.color)),
                                        22.,
                                    ))
                                    .child(self.journal_page(cx, &m.id, &m.title, open))
                                    .children(
                                        (!p.story.read.contains(&m.id))
                                            .then(|| label("New").text_color(rgb(GOLD))),
                                    ),
                            )
                            .children(open.then(|| div().px_3().child(p.story_text(&m.text))))
                    })),
            ),
            _ => reg.children(data.acts.iter().map(|act| {
                let pages = data
                    .chapters
                    .iter()
                    .filter(|c| c.act == act.id)
                    .map(|chapter| {
                        let unlocked = p.chapter_unlocked(&chapter.id);
                        if !unlocked {
                            return panel()
                                .gap_1()
                                .child(
                                    row()
                                        .child(icon("padlock", MUTED, 20.))
                                        .child(label("Locked page")),
                                )
                                .children(chapter.hint.as_ref().map(|s| label(s.clone())));
                        }
                        let open = self.chapter.is_some_and(|id| chapter.id == id);
                        let new = !p.story.read.contains(&chapter.id);
                        panel()
                            .child(
                                row()
                                    .child(icon(&chapter.icon, GOLD, 24.))
                                    .child(self.journal_page(cx, &chapter.id, &chapter.title, open))
                                    .children(new.then(|| label("New").text_color(rgb(GOLD)))),
                            )
                            .children(open.then(|| {
                                let mut text = column().px_3().children(
                                    chapter
                                        .text
                                        .iter()
                                        .map(|text| div().child(p.story_text(text))),
                                );
                                if chapter.id == "awakening" {
                                    let memories = data
                                        .origin_memory
                                        .get(&p.profile.origin)
                                        .into_iter()
                                        .chain(data.race_memory.get(&p.profile.race));
                                    text = text.children(
                                        memories.map(|memory| div().child(p.story_text(memory))),
                                    );
                                }
                                text
                            }))
                    });
                column()
                    .child(
                        row()
                            .child(icon(&act.icon, GOLD, 19.))
                            .child(heading(act.title.clone())),
                    )
                    .children(pages)
            })),
        }
    }
    fn journal_page(
        &self,
        cx: &Context<Self>,
        id: &'static str,
        title: &str,
        open: bool,
    ) -> Stateful<Div> {
        button(
            cx,
            format!("journal-page-{id}"),
            title.to_owned(),
            self.pending.is_none(),
            open,
            move |ui, _, cx| {
                ui.chapter = (!open).then_some(id);
                if open {
                    cx.notify();
                } else {
                    ui.send(
                        Request::Game(Command::Story {
                            order: StoryCommand::Read { id: id.into() },
                        }),
                        Pending::Stay,
                        cx,
                    );
                }
            },
        )
    }
    pub(super) fn achievement_view(&self, p: &Player) -> Div {
        let mut ordered = DATA.achievements.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|a| !p.story.achievements.contains_key(&a.id));
        let n = p.story.achievements.len();
        column()
            .child(
                panel()
                    .child(heading("Achievements"))
                    .child(label(format!("{n} of {} earned", ordered.len())))
                    .child(meter(n as f64 / ordered.len() as f64, GOLD)),
            )
            .child(row().items_start().children(ordered.into_iter().map(|a| {
                let won = p.story.achievements.contains_key(&a.id);
                panel()
                    .w(px(210.))
                    .child(
                        row()
                            .child(icon(
                                if won { &a.icon } else { "padlock" },
                                if won { GOLD } else { MUTED },
                                25.,
                            ))
                            .child(a.name.clone()),
                    )
                    .child(label(a.desc.clone()))
                    .child(label(format!(
                        "{} gold · {}",
                        a.gold,
                        if won { "Earned" } else { "Locked" }
                    )))
            })))
    }
    pub(super) fn crown_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let rules = &DATA.crown;
        column()
            .child(
                panel()
                    .child(
                        row()
                            .child(icon("crown", GOLD, 49.))
                            .child(heading("The Aether Crown")),
                    )
                    .child(label(format!(
                        "{} / {} shards found · {} sockets",
                        p.crown.found.len(),
                        rules.shards.len(),
                        rules.sockets
                    )))
                    .child(meter(
                        p.crown.found.len() as f64 / rules.shards.len() as f64,
                        GOLD,
                    )),
            )
            .child(row().children((0..rules.sockets).map(|slot| {
                let inside = p.crown.sockets.get(slot).and_then(Option::as_ref);
                panel()
                    .w(px(220.))
                    .child(label(format!("Socket {}", slot + 1)))
                    .child(
                        inside
                            .and_then(|id| rules.shards.iter().find(|s| &s.id == id))
                            .map_or_else(|| "Empty".into(), |s| s.name.clone()),
                    )
                    .child(story_button(
                        cx,
                        format!("socket-remove-{slot}"),
                        "Remove shard",
                        inside.is_some(),
                        false,
                        StoryCommand::Socket {
                            index: slot,
                            shard: None,
                        },
                    ))
            })))
            .child(row().items_start().children(rules.shards.iter().map(|s| {
                let found = p.crown.found.contains_key(&s.id);
                let active = p.shard_active(&s.id);
                let left = p.power_left(&s.id);
                let wait = p.power_wait(&s.id);
                panel()
                    .w(px(225.))
                    .border_color(rgb(if active { GOLD } else { BORDER }))
                    .child(
                        row()
                            .child(icon(
                                &s.icon,
                                if found { color(&s.tint) } else { MUTED },
                                27.,
                            ))
                            .child(s.name.clone()),
                    )
                    .child(label(if found {
                        s.desc.clone()
                    } else {
                        s.hint.clone()
                    }))
                    .children((found && !s.heart).then(|| {
                        row().children((0..rules.sockets).map(|i| {
                            story_button(
                                cx,
                                format!("socket-{}-{i}", s.id),
                                format!("Set in {}", i + 1),
                                true,
                                p.crown.sockets.get(i).and_then(Option::as_ref) == Some(&s.id),
                                StoryCommand::Socket {
                                    index: i,
                                    shard: Some(s.id.clone()),
                                },
                            )
                        }))
                    }))
                    .children(found.then(|| {
                        column()
                            .child(label(s.power.desc.clone()))
                            .child(story_button(
                                cx,
                                format!("power-{}", s.id),
                                if left > 0 {
                                    format!("Active · {}s", left / 1000)
                                } else if wait > 0 {
                                    format!("Ready in {}m", (wait + 59999) / 60000)
                                } else {
                                    s.power.name.clone()
                                },
                                active && wait == 0,
                                left > 0,
                                StoryCommand::UsePower { id: s.id.clone() },
                            ))
                    }))
            })))
            .child(heading("The choice"))
            .children(p.crown.chosen.is_none().then(|| {
                label(if p.can_end() {
                    "The Crown is whole. Whom will you give it to?"
                } else {
                    "Find all seven shards and defeat the Aether Sovereign to choose an ending."
                })
            }))
            .child(row().children(rules.endings.iter().map(|e| {
                let active = p.crown.endings.contains_key(&e.id);
                panel()
                    .w(px(250.))
                    .child(
                        row()
                            .child(icon(&e.icon, color(&e.tint), 28.))
                            .child(e.name.clone()),
                    )
                    .child(label(e.desc.clone()))
                    .child(button(
                        cx,
                        format!("ending-{}", e.id),
                        p.story_text(&e.action),
                        p.can_end(),
                        active,
                        move |ui, _, cx| {
                            ui.confirm_town(
                                e.name.clone(),
                                "This is the choice for this life.".into(),
                                Command::Story {
                                    order: StoryCommand::Ending { id: e.id.clone() },
                                },
                                cx,
                            )
                        },
                    ))
            })))
    }
}

fn story_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    enabled: bool,
    active: bool,
    order: StoryCommand,
) -> Stateful<Div> {
    game_button(cx, id, label, enabled, active, Command::Story { order })
}
