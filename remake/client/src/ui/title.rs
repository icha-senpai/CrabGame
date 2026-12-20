use super::*;
use crate::assets::CROWN_IMAGE;
use crabgame_engine::{
    SLOT_COUNT,
    catalog::{Choice, DATA},
};
use gpui::{img, relative};

impl GameShell {
    pub(super) fn title(&self, cx: &Context<Self>) -> Div {
        let ready = self.ready() && self.pending.is_none();
        let recent = self
            .recent
            .and_then(|id| self.slots.iter().find(|r| r.slot == id));
        let menu = column()
            .max_w(px(440.))
            .w_full()
            .children(recent.map(|info| {
                let slot = info.slot;
                let role = DATA
                    .roles
                    .iter()
                    .find(|r| r.id == info.role)
                    .map_or("", |r| &r.name);
                title_action(
                    cx,
                    "continue",
                    "Continue",
                    "play-button",
                    format!("{} · {} · Lv {}", info.name, role, info.level),
                    ready,
                    true,
                    move |ui, _, cx| {
                        ui.send(Request::Open(slot), Pending::Open, cx);
                    },
                )
            }))
            .child(title_action(
                cx,
                "new-game",
                "New Game",
                "quill-ink",
                "Create a hero in a free slot".into(),
                ready,
                recent.is_none(),
                |ui, _, cx| {
                    if ui.slots.is_empty() {
                        ui.begin_creator(0, None, cx);
                    } else {
                        ui.screen = Screen::Slots(true);
                        cx.notify();
                    }
                },
            ))
            .child(title_action(
                cx,
                "load-game",
                "Load Game",
                "locked-chest",
                format!("{} of {SLOT_COUNT} slots used", self.slots.len()),
                ready && !self.slots.is_empty(),
                false,
                |ui, _, cx| {
                    ui.screen = Screen::Slots(false);
                    cx.notify();
                },
            ))
            .children((!self.ready()).then(|| {
                if self.error.is_some() {
                    column()
                        .child(label("Start local SpacetimeDB, then reconnect."))
                        .child(button(
                            cx,
                            "reconnect",
                            "Reconnect",
                            true,
                            false,
                            |ui, _, cx| {
                                ui.reconnect();
                                cx.notify();
                            },
                        ))
                } else {
                    column().child(label("Connecting to local SpacetimeDB…"))
                }
            }))
            .child(label("Your progress is saved automatically.").text_center());
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .relative()
            .child(div().absolute().inset_0().bg(gpui::linear_gradient(
                150.,
                gpui::linear_color_stop(rgb(0x161125), 0.),
                gpui::linear_color_stop(rgb(BACKGROUND), 0.65),
            )))
            .children((0..18).map(|i| {
                div()
                    .absolute()
                    .left(relative(((i * 37 + 4) % 100) as f32 / 100.))
                    .top(relative(0.70 + ((i * 11 + 9) % 30) as f32 / 100.))
                    .size(px(1. + (i % 3) as f32))
                    .bg(rgb(if i % 3 == 0 { GOLD } else { 0x7d6137 }))
                    .rounded_full()
            }))
            .child(row().justify_end().px_4().pt_3().child(theme_choices(cx)))
            .child(
                div()
                    .id("title-screen")
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .child(
                        column()
                            .gap_5()
                            .min_h_full()
                            .items_center()
                            .justify_center()
                            .py_5()
                            .px_4()
                            .child(img(CROWN_IMAGE).size(px(76.)).mx_auto())
                            .child(
                                div()
                                    .text_center()
                                    .text_size(px(if self.narrow { 60. } else { 82. }))
                                    .font_family(DISPLAY_FONT)
                                    .text_color(rgb(GOLD))
                                    .child("Aetheria"),
                            )
                            .child(label("I D L E   R E A L M S").text_center())
                            .child(menu),
                    ),
            )
            .child(
                label("Icons by game-icons.net (CC BY 3.0)")
                    .py_2()
                    .text_xs()
                    .text_center(),
            )
    }

    pub(super) fn slots_view(&self, create: bool, cx: &Context<Self>) -> Div {
        let ready = self.ready() && self.pending.is_none();
        column()
            .flex_1()
            .min_h_0()
            .p_5()
            .child(heading(if create {
                "Choose a slot for New Game"
            } else {
                "Load Game"
            }))
            .child(
                div()
                    .id("slots")
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .child(column().children((0..SLOT_COUNT).map(|slot| {
                        let info = self.slots.iter().find(|r| r.slot == slot);
                        let details = info.map_or("Empty".into(), |r| {
                            format!(
                                "{} · {} · Level {}",
                                r.name,
                                DATA.roles
                                    .iter()
                                    .find(|role| role.id == r.role)
                                    .map_or(r.role.as_str(), |role| &role.name),
                                r.level
                            )
                        });
                        let generation = info.map(|r| r.generation);
                        panel()
                            .child(
                                div()
                                    .text_lg()
                                    .child(format!("Slot {} — {details}", slot + 1)),
                            )
                            .child(
                                row()
                                    .child(button(
                                        cx,
                                        format!("slot-{slot}"),
                                        if create { "Choose slot" } else { "Open slot" },
                                        ready && (create || info.is_some()),
                                        true,
                                        move |ui, _, cx| {
                                            if create {
                                                if let Some(g) = generation {
                                                    ui.modal = Some(Modal::Replace(slot, g));
                                                    cx.notify();
                                                } else {
                                                    ui.begin_creator(slot, None, cx);
                                                }
                                            } else {
                                                ui.send(Request::Open(slot), Pending::Open, cx);
                                            }
                                        },
                                    ))
                                    .children(info.map(|r| {
                                        let g = r.generation;
                                        row()
                                            .child(button(
                                                cx,
                                                format!("backup-{slot}"),
                                                "Make backup",
                                                ready,
                                                false,
                                                move |ui, _, cx| {
                                                    ui.send(
                                                        Request::Backup(slot, g),
                                                        Pending::Stay,
                                                        cx,
                                                    )
                                                },
                                            ))
                                            .children(r.manual.then(|| {
                                                button(
                                                    cx,
                                                    format!("restore-{slot}"),
                                                    "Restore manual backup",
                                                    ready,
                                                    false,
                                                    move |ui, _, cx| {
                                                        ui.modal =
                                                            Some(Modal::Restore(slot, g, true));
                                                        cx.notify();
                                                    },
                                                )
                                            }))
                                            .children(r.before.then(|| {
                                                button(
                                                    cx,
                                                    format!("before-{slot}"),
                                                    "Restore previous hero",
                                                    ready,
                                                    false,
                                                    move |ui, _, cx| {
                                                        ui.modal =
                                                            Some(Modal::Restore(slot, g, false));
                                                        cx.notify();
                                                    },
                                                )
                                            }))
                                            .child(button(
                                                cx,
                                                format!("delete-{slot}"),
                                                "Delete",
                                                ready,
                                                false,
                                                move |ui, window, cx| {
                                                    let alphabet =
                                                        b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
                                                    let code = rand::random::<[u8; 5]>().map(|b| {
                                                        alphabet[(b as usize) % alphabet.len()]
                                                    });
                                                    ui.modal = Some(Modal::Delete(slot, g, code));
                                                    ui.dialog_input.update(cx, |input, cx| {
                                                        input.set(String::new(), cx)
                                                    });
                                                    let focus =
                                                        ui.dialog_input.read(cx).focus.clone();
                                                    window.focus(&focus, cx);
                                                    cx.notify();
                                                },
                                            ))
                                    })),
                            )
                    }))),
            )
            .child(row().child(button(
                cx,
                "title-back",
                "Back",
                true,
                false,
                |ui, _, cx| ui.cancel(cx),
            )))
    }

    fn begin_creator(&mut self, slot: u8, expected: Option<i64>, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| name.set(String::new(), cx));
        self.draft = Some(Draft {
            slot,
            expected,
            profile: Profile::default(),
            step: 0,
            custom_appearance: false,
        });
        self.screen = Screen::Creator;
        self.modal = None;
        self.error = None;
        cx.notify();
    }

    pub(super) fn creator(&self, cx: &Context<Self>) -> Div {
        let Some(draft) = &self.draft else {
            return column();
        };
        let profile = &draft.profile;
        let step = draft.step;
        let steps = ["Role", "Race", "Appearance", "Difficulty", "Origin"];
        let ready = self.ready() && self.pending.is_none();
        let choices = match step {
            0 => Some((&DATA.roles, &profile.role)),
            1 => Some((&DATA.races, &profile.race)),
            3 => Some((&DATA.difficulties, &profile.difficulty)),
            4 => Some((&DATA.origins, &profile.origin)),
            _ => None,
        };
        let content = if let Some((choices, selection)) = choices {
            row().children(
                choices
                    .iter()
                    .map(|choice| choice_card(choice, selection, step, cx)),
            )
        } else {
            panel()
                .child(
                    row()
                        .child(icon(&profile.avatar, color(&profile.tint), 68.))
                        .child(
                            column()
                                .flex_1()
                                .child(label("Hero name (2–20 characters)"))
                                .child(self.name.clone()),
                        ),
                )
                .child(row().child(button(
                    cx,
                    "random-name",
                    "Roll a name",
                    true,
                    false,
                    |ui, _, cx| {
                        let next =
                            crabgame_engine::tavern::roll_name(&mut UiDraw, rand::random::<bool>());
                        ui.name.update(cx, |name, cx| name.set(next, cx));
                    },
                )))
                .child(label("Portrait"))
                .child(row().children(DATA.avatars.iter().map(|id| {
                    let id = id.clone();
                    button(
                        cx,
                        format!("portrait-{id}"),
                        id.replace('-', " "),
                        true,
                        &id == &profile.avatar,
                        move |ui, _, cx| {
                            if let Some(d) = &mut ui.draft {
                                d.profile.avatar.clone_from(&id);
                                d.custom_appearance = true;
                                cx.notify();
                            }
                        },
                    )
                })))
                .child(label("Colour"))
                .child(row().children(DATA.tints.iter().map(|hex| {
                    let hex = hex.clone();
                    button(cx, hex.clone(), hex.clone(), true, hex == profile.tint, {
                        let hex = hex.clone();
                        move |ui, _, cx| {
                            if let Some(d) = &mut ui.draft {
                                d.profile.tint.clone_from(&hex);
                                d.custom_appearance = true;
                                cx.notify();
                            }
                        }
                    })
                    .border_color(rgb(color(&hex)))
                })))
        };
        let mut body = column()
            .flex_1()
            .min_h_0()
            .p_5()
            .child(heading(format!(
                "Create your hero · Slot {}",
                draft.slot + 1
            )))
            .child(row().children(steps.iter().enumerate().map(|(i, title)| {
                div()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(if i == step as usize { HIGHLIGHT } else { INSET }))
                    .text_color(rgb(if i == step as usize { GOLD } else { MUTED }))
                    .child(*title)
            })))
            .child(
                div()
                    .id(("creator-choices", step as usize))
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .child(column().child(content).children((step == 4).then(|| {
                        row()
                            .child(button(
                                cx,
                                "tutorial-choice",
                                if profile.tutorial {
                                    "Tutorial: on"
                                } else {
                                    "Tutorial: off"
                                },
                                true,
                                profile.tutorial,
                                |ui, _, cx| {
                                    if let Some(d) = &mut ui.draft {
                                        d.profile.tutorial = !d.profile.tutorial;
                                        cx.notify();
                                    }
                                },
                            ))
                            .child(button(
                                cx,
                                "gradual-choice",
                                if profile.gradual {
                                    "Gradual menus: on"
                                } else {
                                    "Gradual menus: off"
                                },
                                true,
                                profile.gradual,
                                |ui, _, cx| {
                                    if let Some(d) = &mut ui.draft {
                                        d.profile.gradual = !d.profile.gradual;
                                        cx.notify();
                                    }
                                },
                            ))
                    }))),
            );
        body = body.child(
            row()
                .child(button(
                    cx,
                    "creator-cancel",
                    "Cancel",
                    self.pending.is_none(),
                    false,
                    |ui, _, cx| ui.cancel(cx),
                ))
                .child(button(
                    cx,
                    "creator-back",
                    "Back",
                    step > 0 && self.pending.is_none(),
                    false,
                    |ui, _, cx| {
                        if let Some(d) = &mut ui.draft {
                            d.step = d.step.saturating_sub(1);
                            ui.error = None;
                            cx.notify();
                        }
                    },
                ))
                .child(button(
                    cx,
                    "creator-next",
                    if step == 4 { "Begin adventure" } else { "Next" },
                    ready,
                    true,
                    |ui, window, cx| {
                        let Some(d) = &mut ui.draft else {
                            return;
                        };
                        if d.step == 2 {
                            d.profile.name = ui.name.read(cx).text.trim().into();
                            if d.profile.name.encode_utf16().count() < 2 {
                                ui.error = Some("Enter a name of at least two characters.".into());
                                let focus = ui.name.read(cx).focus.clone();
                                window.focus(&focus, cx);
                                cx.notify();
                                return;
                            }
                        }
                        ui.error = None;
                        if d.step < 4 {
                            d.step += 1;
                            cx.notify();
                        } else {
                            let request = Request::Create {
                                slot: d.slot,
                                expected: d.expected,
                                profile: d.profile.clone(),
                            };
                            ui.send(request, Pending::Create, cx);
                        }
                    },
                )),
        );
        body
    }

    pub(super) fn modal_view(&self, modal: Modal, cx: &Context<Self>) -> Div {
        let ready = self.pending.is_none();
        let card = match modal {
            Modal::TownConfirm => self.town_confirmation(cx),
            Modal::More => return self.more_view(cx),
            Modal::PetRename(index) => self.pet_rename_modal(index, cx),
            Modal::Appearance(kind) => self.appearance_modal(kind, cx),
            Modal::Welcome => {
                let name = self
                    .player
                    .as_ref()
                    .map_or("adventurer", |p| p.profile.name.as_str());
                panel().child(img(CROWN_IMAGE).size(px(70.)).mx_auto())
                    .child(heading(format!("Welcome to Aetheria, {name}")))
                    .child(label("You wake in Dawn Meadows. The realm still bears the marks of the Fracture. Your story begins here."))
                    .child(button(cx, "welcome-continue", "Continue", ready, true, |ui, _, cx| {
                        ui.modal = None;
                        let route = ui.player.as_ref().map_or("/", |p| {
                            if !p.tutorial.done { return "/"; }
                            match p.profile.role.as_str() {
                                "warrior" => "/combat", "ranger" => "/skill/woodcutting", "mage" => "/skill/runecrafting",
                                "artisan" => "/skill/mining", "rogue" => "/skill/thieving", "paladin" => "/skill/prayer",
                                _ => "/",
                            }
                        });
                        ui.go(route, cx);
                    }))
            }
            Modal::Recap => {
                let mut p = panel().child(heading("While you were away"));
                if let Some(recap) = &self.recap {
                    p = p
                        .child(label(format!(
                            "{:.0}s away · {:.0}s simulated{}",
                            recap.away,
                            recap.credited,
                            if recap.capped {
                                " · offline limit reached"
                            } else {
                                ""
                            }
                        )))
                        .child(label(format!(
                            "{:+.0} gold · {} defeats",
                            recap.gold, recap.kills
                        )))
                        .child(
                            div()
                                .id("recap-results")
                                .max_h(px(300.))
                                .overflow_y_scroll()
                                .child(
                                    column()
                                        .children(recap.items.iter().map(|(id, n)| {
                                            label(format!("{n:+} {}", DATA.label(id)))
                                        }))
                                        .children(recap.xp.iter().map(|(id, n)| {
                                            label(format!(
                                                "{n:+.2} {} XP",
                                                DATA.skill(id).map_or(id.as_str(), |s| &s.name)
                                            ))
                                        })),
                                ),
                        );
                }
                p.child(button(
                    cx,
                    "recap-continue",
                    "Continue",
                    ready,
                    true,
                    |ui, _, cx| ui.cancel(cx),
                ))
            }
            Modal::Delete(slot, generation, code) => {
                let expected = String::from_utf8_lossy(&code);
                let typed: String = self
                    .dialog_input
                    .read(cx)
                    .text
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .map(|c| c.to_ascii_uppercase())
                    .collect();
                panel()
                    .child(heading(format!("Delete Slot {}?", slot + 1)))
                    .child(label(
                        "This permanently removes the hero and the native backups in this slot.",
                    ))
                    .child(label("Type the confirmation code to delete this save."))
                    .child(row().justify_center().children(code.map(|c| {
                        div()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(INSET))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .text_color(rgb(GOLD))
                            .text_xl()
                            .child(char::from(c).to_string())
                    })))
                    .child(self.dialog_input.clone())
                    .child(
                        row()
                            .justify_end()
                            .child(button(
                                cx,
                                "modal-cancel",
                                "Cancel",
                                ready,
                                false,
                                |ui, _, cx| ui.cancel(cx),
                            ))
                            .child(button(
                                cx,
                                "modal-confirm",
                                "Delete",
                                ready && typed == expected,
                                true,
                                move |ui, _, cx| {
                                    ui.modal = None;
                                    ui.send(Request::Delete(slot, generation), Pending::Stay, cx);
                                },
                            )),
                    )
            }
            Modal::Replace(slot, _) | Modal::Restore(slot, _, _) => {
                let (verb, description) = match modal {
                    Modal::Replace(..) => (
                        "Replace",
                        "Your old hero will be backed up only after you finish creating the new hero.",
                    ),
                    _ => (
                        "Restore",
                        "This restores your backup and keeps the current hero as the previous snapshot.",
                    ),
                };
                panel()
                    .child(heading(format!("{verb} Slot {}?", slot + 1)))
                    .child(label(description))
                    .child(
                        row()
                            .child(button(
                                cx,
                                "modal-cancel",
                                "Cancel",
                                ready,
                                false,
                                |ui, _, cx| ui.cancel(cx),
                            ))
                            .child(button(
                                cx,
                                "modal-confirm",
                                verb,
                                ready,
                                true,
                                move |ui, _, cx| {
                                    ui.modal = None;
                                    match modal {
                                        Modal::Replace(slot, g) => {
                                            ui.begin_creator(slot, Some(g), cx)
                                        }
                                        Modal::Restore(slot, g, manual) => ui.send(
                                            Request::Restore(slot, g, manual),
                                            Pending::Stay,
                                            cx,
                                        ),
                                        _ => {}
                                    }
                                },
                            )),
                    )
            }
        };
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(card.w_full().max_w(px(600.)).p_6())
    }
}

fn title_action(
    cx: &Context<GameShell>,
    id: &'static str,
    text: &'static str,
    glyph: &str,
    meta: String,
    ready: bool,
    primary: bool,
    press: impl Fn(&mut GameShell, &mut Window, &mut Context<GameShell>) + 'static,
) -> Stateful<Div> {
    let entry = div()
        .id(id)
        .role(Role::Button)
        .aria_label(text)
        .w_full()
        .flex()
        .items_start()
        .gap_3()
        .rounded_xl()
        .border_1()
        .border_color(rgb(if primary { 0x8f7446 } else { BORDER }))
        .px_4()
        .py_3()
        .bg(rgb(if primary { HIGHLIGHT } else { PANEL }))
        .child(icon(glyph, GOLD, 20.))
        .child(
            column()
                .gap_0()
                .child(div().font_family(DISPLAY_FONT).text_lg().child(text))
                .child(label(meta)),
        );
    if ready {
        entry
            .tab_index(0)
            .cursor_pointer()
            .hover(|s| s.bg(rgb(PANEL_HOVER)))
            .focus_visible(|s| s.border_color(rgb(GOLD)))
            .on_click(cx.listener(move |ui, _, window, cx| press(ui, window, cx)))
    } else {
        entry.opacity(0.48)
    }
}

fn choice_card(choice: &'static Choice, selected: &str, step: u8, cx: &Context<GameShell>) -> Div {
    panel()
        .w(px(238.))
        .min_h(px(148.))
        .border_color(rgb(if choice.id == selected { GOLD } else { BORDER }))
        .child(
            row()
                .child(icon(&choice.icon, color(&choice.color), 27.))
                .child(button(
                    cx,
                    format!("choice-{}", choice.id),
                    choice.name.clone(),
                    true,
                    choice.id == selected,
                    move |ui, _, cx| {
                        let Some(d) = &mut ui.draft else { return };
                        match step {
                            0 => {
                                d.profile.role.clone_from(&choice.id);
                                if !d.custom_appearance {
                                    d.profile.tint.clone_from(&choice.color);
                                    suggest(d);
                                }
                            }
                            1 => {
                                d.profile.race.clone_from(&choice.id);
                                if !d.custom_appearance {
                                    suggest(d);
                                }
                            }
                            3 => d.profile.difficulty.clone_from(&choice.id),
                            4 => d.profile.origin.clone_from(&choice.id),
                            _ => {}
                        }
                        cx.notify();
                    },
                )),
        )
        .child(label(choice.desc.clone()))
}

fn suggest(draft: &mut Draft) {
    draft.profile.avatar = DATA
        .races
        .iter()
        .find(|r| r.id == draft.profile.race)
        .map(|r| &r.icon)
        .filter(|id| DATA.avatars.contains(id))
        .or_else(|| {
            DATA.roles
                .iter()
                .find(|r| r.id == draft.profile.role)
                .map(|r| &r.icon)
                .filter(|id| DATA.avatars.contains(id))
        })
        .unwrap_or(&DATA.avatars[0])
        .clone();
}
