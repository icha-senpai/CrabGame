use super::{
    creator_tips as tips,
    theme::{is_high_contrast, is_light},
    *,
};
use crate::assets::{CREATOR_AURA_DARK, CREATOR_AURA_LIGHT, creator_tile};
use crabgame_engine::catalog::{Choice, DATA};
use gpui::{
    Bounds, BoxShadow, FontWeight, KeyDownEvent, ObjectFit, Pixels, Rgba, ScrollHandle,
    StyledImage, Toggled, canvas, img, rgba,
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Class,
    Race,
    Appearance,
    Difficulty,
    Origin,
    Begin,
}

impl Step {
    const ALL: [Self; 6] = [
        Self::Class,
        Self::Race,
        Self::Appearance,
        Self::Difficulty,
        Self::Origin,
        Self::Begin,
    ];

    fn title(self) -> &'static str {
        [
            "Class",
            "Race",
            "Appearance",
            "Difficulty",
            "Origin",
            "Begin",
        ][self as usize]
    }

    fn adjacent(self, forward: bool) -> Option<Self> {
        let i = self as usize;
        Self::ALL
            .get(if forward { i + 1 } else { i.checked_sub(1)? })
            .copied()
    }

    fn choices(self, p: &Profile) -> Option<(&'static [Choice], &str)> {
        Some(match self {
            Self::Class => (&DATA.roles, &p.role),
            Self::Race => (&DATA.races, &p.race),
            Self::Difficulty => (&DATA.difficulties, &p.difficulty),
            Self::Origin => (&DATA.origins, &p.origin),
            _ => return None,
        })
    }
}

pub(super) struct Draft {
    slot: u8,
    expected: Option<i64>,
    profile: Profile,
    step: Step,
    custom_appearance: bool,
    show_details: bool,
    scroll: ScrollHandle,
    choice_rows: Vec<FocusRow>,
}

struct FocusRow {
    focus: FocusHandle,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl FocusRow {
    fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            bounds: Rc::default(),
        }
    }

    fn track(&self, row: Div) -> Div {
        let measured = self.bounds.clone();
        row.track_focus(&self.focus).relative().child(
            canvas(
                move |bounds, _, _| measured.set(Some(bounds)),
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }
}

impl Draft {
    fn row(&self, index: usize) -> &FocusRow {
        // Index zero is reserved for the navigation footer.
        &self.choice_rows[index + 1]
    }

    fn select(&mut self, step: Step, choice: &Choice) {
        let p = &mut self.profile;
        match step {
            Step::Class => {
                p.role.clone_from(&choice.id);
                if !self.custom_appearance {
                    p.tint.clone_from(&choice.color);
                }
            }
            Step::Race => p.race.clone_from(&choice.id),
            Step::Difficulty => p.difficulty.clone_from(&choice.id),
            Step::Origin => p.origin.clone_from(&choice.id),
            _ => return,
        }
        if matches!(step, Step::Class | Step::Race) && !self.custom_appearance {
            let race = choice_of(&DATA.races, &p.race);
            let role = choice_of(&DATA.roles, &p.role);
            p.avatar = [&race.icon, &role.icon]
                .into_iter()
                .find(|icon| DATA.avatars.contains(icon))
                .unwrap_or(&DATA.avatars[0])
                .clone();
        }
    }
}

impl GameShell {
    pub(super) fn begin_creator(
        &mut self,
        slot: u8,
        expected: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        self.name.update(cx, |name, cx| name.set(String::new(), cx));
        self.draft = Some(Draft {
            slot,
            expected,
            profile: Profile::default(),
            step: Step::Class,
            custom_appearance: false,
            show_details: false,
            scroll: ScrollHandle::new(),
            // Reuse focus groups per interactive row across steps.
            choice_rows: (0..=DATA
                .origins
                .len()
                .max(DATA.roles.len())
                .max(DATA.races.len())
                .max(DATA.difficulties.len())
                .max(2 + DATA.avatars.len().div_ceil(4)))
                .map(|_| FocusRow::new(cx))
                .collect(),
        });
        self.screen = Screen::Creator;
        self.modal = None;
        self.error = None;
        cx.notify();
    }

    fn creator_advance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ready() || self.pending.is_some() {
            return;
        }
        let Some(draft) = &mut self.draft else { return };
        let name = self.name.read(cx).text.trim();
        if matches!(draft.step, Step::Appearance | Step::Begin) && !valid_name(name) {
            return;
        }
        self.error = None;
        if let Some(next) = draft.step.adjacent(true) {
            draft.step = next;
            draft.scroll = ScrollHandle::new();
            if next == Step::Appearance {
                let focus = self.name.read(cx).focus.clone();
                window.on_next_frame(move |window, cx| window.focus(&focus, cx));
            } else {
                window.focus(&self.focus, cx);
            }
            cx.notify();
        } else {
            let mut profile = draft.profile.clone();
            profile.name = name.into();
            let request = Request::Create {
                slot: draft.slot,
                expected: draft.expected,
                profile,
            };
            self.send(request, Pending::Create, cx);
        }
    }

    pub(super) fn reveal_creator_focus(&self, window: &mut Window, cx: &mut App) {
        let Some(draft) = self
            .draft
            .as_ref()
            .filter(|_| self.screen == Screen::Creator)
        else {
            return;
        };
        if let Some(bounds) = draft
            .choice_rows
            .iter()
            .find(|row| row.focus.contains_focused(window, cx))
            .and_then(|row| row.bounds.get())
        {
            let viewport = draft.scroll.bounds();
            let offset = draft.scroll.offset();
            let y = reveal_offset(offset.y, draft.scroll.max_offset().y, bounds, viewport);
            if y != offset.y {
                draft.scroll.set_offset(gpui::point(offset.x, y));
                window.refresh();
            }
        }
    }

    pub(super) fn creator(&self, cx: &Context<Self>) -> Div {
        let Some(draft) = &self.draft else {
            return column();
        };
        let name = self.name.read(cx).text.trim();
        let step = draft.step;
        let waiting = self.pending.is_some();
        let can_advance = self.ready()
            && !waiting
            && (!matches!(step, Step::Appearance | Step::Begin) || valid_name(name));
        let preview = character_sheet(draft, name, self.narrow, cx);
        let controls = match step {
            Step::Appearance => self.creator_appearance(draft, cx),
            Step::Begin => begin_review(draft, name, waiting, cx),
            _ => choices(draft, self.narrow, cx),
        };
        let wizard = creator_panel()
            .id("creator-wizard")
            .role(Role::Group)
            .aria_label("Creator wizard")
            .flex_1()
            .min_w_0()
            .gap(px(18.))
            .rounded(px(16.))
            .p(px(18.))
            .child(stepper(step))
            .child(controls.px(px(2.)))
            .child(
                draft.choice_rows[0]
                    .track(row())
                    .justify_between()
                    .mt_1()
                    .px(px(2.))
                    .flex_shrink_0()
                    .child(if step == Step::Class {
                        div().into_any_element()
                    } else {
                        button(cx, "creator-back", "", !waiting, false, |ui, window, cx| {
                            if let Some(d) = &mut ui.draft
                                && let Some(previous) = d.step.adjacent(false)
                            {
                                d.step = previous;
                                d.scroll = ScrollHandle::new();
                                ui.error = None;
                                window.focus(&ui.focus, cx);
                                cx.notify();
                            }
                        })
                        .aria_label("Back")
                        .bg(gpui::transparent_black())
                        .border_color(gpui::transparent_black())
                        .text_color(rgb(MUTED))
                        .gap_2()
                        .child(label("←"))
                        .child("Back")
                        .into_any_element()
                    })
                    .child(next_button(
                        cx,
                        if waiting {
                            "Creating hero…"
                        } else if step == Step::Begin {
                            "Begin the adventure"
                        } else {
                            "Next"
                        },
                        can_advance,
                    )),
            );
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(rgb(BACKGROUND), 0.),
                gpui::linear_color_stop(rgb(INSET), 1.),
            ))
            .child(
                img(if is_light() {
                    CREATOR_AURA_LIGHT
                } else {
                    CREATOR_AURA_DARK
                })
                .object_fit(ObjectFit::Fill)
                .absolute()
                .size_full()
                .inset_0(),
            )
            .child(
                div()
                    .id(("creator-page-scroll", step as usize))
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&draft.scroll)
                    .child(
                        column()
                            .min_h_full()
                            .items_center()
                            .justify_center()
                            .px(px(16.))
                            .pt(px(40.))
                            .pb(px(60.))
                            .child(
                                column()
                                    .w_full()
                                    .max_w(px(1120.))
                                    .gap(px(18.))
                                    .text_size(px(15.))
                                    .line_height(px(22.))
                                    .child(
                                        row()
                                            .justify_between()
                                            .flex_shrink_0()
                                            .child(
                                                column()
                                                    .gap_0()
                                                    .child(
                                                        heading("New hero")
                                                            .text_size(px(34.))
                                                            .line_height(px(49.)),
                                                    )
                                                    .child(small(format!(
                                                        "Slot {}",
                                                        draft.slot + 1
                                                    ))),
                                            )
                                            .child(
                                                button(
                                                    cx,
                                                    "creator-cancel",
                                                    "",
                                                    !waiting,
                                                    false,
                                                    |ui, _, cx| ui.cancel(cx),
                                                )
                                                .aria_label("Cancel")
                                                .bg(gpui::transparent_black())
                                                .border_color(gpui::transparent_black())
                                                .gap_2()
                                                .child(label("×"))
                                                .child("Cancel"),
                                            ),
                                    )
                                    .child(if self.narrow {
                                        column().gap(px(18.)).child(preview).child(wizard)
                                    } else {
                                        row()
                                            .flex_nowrap()
                                            .items_start()
                                            .gap(px(18.))
                                            .child(wizard)
                                            .child(div().w(px(320.)).flex_shrink_0().child(preview))
                                    }),
                            ),
                    ),
            )
    }

    fn creator_appearance(&self, draft: &Draft, cx: &Context<Self>) -> Stateful<Div> {
        let p = &draft.profile;
        let columns = if self.narrow { 4 } else { 8 };
        step_panel(Step::Appearance)
            .gap_3()
            .child(small("Name"))
            .child(
                draft
                    .row(0)
                    .track(row())
                    .items_end()
                    .flex_nowrap()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_key_down(cx.listener(|ui, event: &KeyDownEvent, window, cx| {
                                if event.keystroke.key == "enter" {
                                    cx.stop_propagation();
                                    ui.creator_advance(window, cx);
                                }
                            }))
                            .child(self.name.clone()),
                    )
                    .child(tips::text(
                        button(cx, "random-name", "", true, false, |ui, _, cx| {
                            let next = crabgame_engine::tavern::roll_name(
                                &mut UiDraw,
                                rand::random::<bool>(),
                            );
                            ui.name.update(cx, |name, cx| name.set(next, cx));
                        })
                        .aria_label(DATA.creator.random_name.clone())
                        .child(div().text_lg().text_color(rgb(GOLD)).child("↻")),
                        &DATA.creator.random_name,
                    )),
            )
            .child(
                small("Your class suggests a portrait and a colour; pick your own if you like.")
                    .mt(px(6.)),
            )
            .child(small("Portrait").mt_2())
            .children(DATA.avatars.chunks(columns).enumerate().map(|(i, group)| {
                draft
                    .row(1 + i)
                    .track(row())
                    .flex_nowrap()
                    .mt(px(if i == 0 { 0. } else { -4. }))
                    .children(group.iter().enumerate().map(|(index, avatar)| {
                        let selected = avatar == &p.avatar;
                        button(
                            cx,
                            format!("portrait-{avatar}"),
                            "",
                            true,
                            selected,
                            move |ui, _, cx| {
                                if let Some(d) = &mut ui.draft {
                                    d.profile.avatar.clone_from(avatar);
                                    d.custom_appearance = true;
                                    cx.notify();
                                }
                            },
                        )
                        .flex_1()
                        .min_w_0()
                        .h(px(58.))
                        .p_1()
                        .rounded(px(14.))
                        .bg(gpui::transparent_black())
                        .border_2()
                        .border_color(if selected { rgb(GOLD) } else { rgba(0) })
                        .when(selected, |portrait| {
                            portrait.shadow(vec![
                                BoxShadow::new(px(0.), px(0.), rgba(0xe2b65a99).into())
                                    .blur_radius(px(18.))
                                    .spread_radius(px(-4.)),
                            ])
                        })
                        .aria_label(format!("Portrait {}", i * columns + index + 1))
                        .aria_toggled(toggled(selected))
                        .child(tile(avatar, color(&p.tint), 46.))
                    }))
            }))
            .child(small("Colour").mt_2())
            .child(
                draft
                    .row(1 + DATA.avatars.len().div_ceil(columns))
                    .track(row())
                    .children(DATA.tints.iter().enumerate().map(|(i, hex)| {
                        let selected = hex == &p.tint;
                        selection_button(cx, format!("swatch-{i}"), selected, move |ui, _, cx| {
                            if let Some(d) = &mut ui.draft {
                                d.profile.tint.clone_from(hex);
                                d.custom_appearance = true;
                                cx.notify();
                            }
                        })
                        .size(px(32.))
                        .p_0()
                        .rounded_full()
                        .border_2()
                        .border_color(if selected {
                            rgb(INK)
                        } else {
                            theme_color(0xffffff29, 0x4a381a38)
                        })
                        .bg(gpui::rgb(color(hex)))
                        .hover(|s| s.bg(gpui::rgb(color(hex))))
                        .focus_visible(|s| s.border_color(rgb(GOLD)).bg(gpui::rgb(color(hex))))
                        .when(selected, |s| {
                            s.shadow(vec![
                                BoxShadow::new(px(0.), px(0.), rgba(0xe2b65a80).into())
                                    .spread_radius(px(3.)),
                            ])
                        })
                        .aria_label(format!("Colour {}", i + 1))
                    })),
            )
    }
}

fn valid_name(name: &str) -> bool {
    (2..=20).contains(&name.trim().encode_utf16().count())
}

fn reveal_offset(
    offset: Pixels,
    max: Pixels,
    row: Bounds<Pixels>,
    viewport: Bounds<Pixels>,
) -> Pixels {
    let top = viewport.top() + px(8.);
    let bottom = viewport.bottom() - px(8.);
    let adjust = if row.top() < top || row.size.height > bottom - top {
        top - row.top()
    } else if row.bottom() > bottom {
        bottom - row.bottom()
    } else {
        px(0.)
    };
    (offset + adjust).clamp(-max, px(0.))
}

fn next_button(cx: &Context<GameShell>, title: &'static str, enabled: bool) -> Stateful<Div> {
    let large = title == "Begin the adventure";
    let control = div()
        .id("creator-next")
        .role(Role::Button)
        .aria_label(title)
        .flex()
        .items_center()
        .gap_2()
        .px(px(if large { 18. } else { 12. }))
        .py(px(if large { 10. } else { 6. }))
        .rounded_md()
        .border_1()
        .border_color(primary())
        .bg(primary())
        .text_color(theme_color(0x1a1206ff, 0xfffaf0ff))
        .text_size(px(if large { 18. } else { 16. }))
        .font_weight(FontWeight::BOLD)
        .children(large.then_some("▷"))
        .child(title)
        .children((title == "Next").then_some("→"));
    if enabled {
        let hover = theme_color(0xecc463ff, 0x6f4b1eff);
        let focus = rgb(INK);
        control
            .tab_index(0)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .focus_visible(move |s| s.border_color(focus))
            .on_click(cx.listener(|ui, _, window, cx| ui.creator_advance(window, cx)))
    } else {
        control.opacity(0.6).aria_description("Unavailable")
    }
}

fn stepper(step: Step) -> Stateful<Div> {
    row()
        .id("creator-steps")
        .role(Role::TabList)
        .gap(px(14.))
        .justify_between()
        .flex_shrink_0()
        .children(Step::ALL.into_iter().enumerate().map(|(i, label_step)| {
            let current = label_step == step;
            let tint = if current { primary() } else { rgb(MUTED) };
            row()
                .id(("creation-step", i))
                .role(Role::Tab)
                .aria_selected(current)
                .when(current, |tab| {
                    tab.tab_index(0)
                        .rounded_md()
                        .focus_visible(|s| s.bg(rgb(HIGHLIGHT)))
                })
                .aria_label(if current {
                    format!("Step {} of 6: {}", i + 1, label_step.title())
                } else {
                    label_step.title().into()
                })
                .flex_nowrap()
                .py(px(6.))
                .gap_2()
                .when(i == 0, |s| s.pl(px(6.)))
                .when(i + 1 == Step::ALL.len(), |s| s.pr(px(6.)))
                .child(
                    div()
                        .size(px(32.))
                        .flex_shrink_0()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(theme_color(0x15141fff, 0xffffffff))
                        .border_2()
                        .border_color(creator_line())
                        .text_color(tint)
                        .text_size(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .child((i + 1).to_string()),
                )
                .child(small(label_step.title()).text_color(tint))
                .when(i + 1 < Step::ALL.len(), |step| {
                    step.flex_1().child(
                        div()
                            .min_w(px(8.))
                            .h(px(2.))
                            .ml(px(6.))
                            .flex_1()
                            .bg(creator_line()),
                    )
                })
        }))
}

fn step_panel(step: Step) -> Stateful<Div> {
    column()
        .id(("creator-step", step as usize))
        .role(Role::TabPanel)
        .aria_label(format!("{} choices", step.title()))
        .flex_shrink_0()
}

fn choices(draft: &Draft, compact: bool, cx: &Context<GameShell>) -> Stateful<Div> {
    let step = draft.step;
    let (choices, selected) = step.choices(&draft.profile).expect("choice step");
    let intro = match step {
        Step::Race => Some(
            "Every people was marked by a shard of the Crown when it broke. Where were you born?",
        ),
        Step::Origin => {
            Some("You will wake remembering almost nothing. Choose the one thing that comes back.")
        }
        _ => None,
    };
    step_panel(step)
        .gap(px(10.))
        .children(intro.map(|text| small(text).mb(px(3.))))
        .children(
            choices
                .chunks(if compact { 1 } else { 2 })
                .enumerate()
                .map(|(index, pair)| {
                    draft
                        .row(index)
                        .track(row())
                        .flex_nowrap()
                        .items_stretch()
                        .gap(px(10.))
                        .children(
                            pair.iter()
                                .map(|choice| choice_card(step, choice, choice.id == selected, cx)),
                        )
                        .children((!compact && pair.len() == 1).then(|| div().flex_1()))
                }),
        )
        .children((step == Step::Difficulty).then(|| {
            small(format!(
                "Difficulty cannot be changed later. Your game is saved automatically to slot {}.",
                draft.slot + 1
            ))
            .mt(px(3.))
        }))
        .children((step == Step::Origin).then(|| {
            div()
                .child(format!("“{}”", DATA.creator.memories[selected]))
                .italic()
                .text_color(secondary_ink())
                .bg(tint_surface())
                .rounded_r(px(10.))
                .border_l(px(3.))
                .border_color(rgba(0xe2b65a99))
                .px(px(14.))
                .py(px(10.))
                .mt(px(6.))
        }))
}

fn choice_card(
    step: Step,
    choice: &'static Choice,
    selected: bool,
    cx: &Context<GameShell>,
) -> Stateful<Div> {
    let tint = color(&choice.color);
    let recommended = if step == Step::Class && choice.id == DATA.creator.starter_role {
        Some("Best to start with")
    } else if step == Step::Difficulty && choice.id == "normal" {
        Some("Recommended")
    } else {
        None
    };
    let desc = if step == Step::Difficulty {
        &DATA.creator.difficulties[&choice.id].desc
    } else {
        &choice.desc
    };
    let backdrop = if selected {
        rgba(tint << 8 | 26)
    } else {
        tint_surface()
    };
    let focus = rgb(GOLD);
    selection_button(
        cx,
        format!("choice-{}", choice.id),
        selected,
        move |ui, _, cx| {
            if let Some(d) = &mut ui.draft {
                d.select(step, choice);
                cx.notify();
            }
        },
    )
    .aria_label(choice.name.clone())
    .focus_visible(move |s| s.border_color(focus))
    .text_color(rgb(INK))
    .border_1()
    .flex_1()
    .min_w_0()
    .flex_col()
    .justify_start()
    .items_start()
    .gap(px(10.))
    .p(px(14.))
    .rounded(px(14.))
    .bg(backdrop)
    .border_color(if selected {
        gpui::rgb(tint)
    } else {
        creator_line()
    })
    .when(selected, |s| {
        s.shadow(vec![
            BoxShadow::new(px(0.), px(0.), rgba(tint << 8 | 102).into())
                .spread_radius(px(1.))
                .inset(),
        ])
    })
    .when(!selected, |s| {
        s.hover(move |s| s.border_color(rgba(tint << 8 | 115)))
    })
    .child(
        row()
            .w_full()
            .flex_nowrap()
            .items_start()
            .gap(px(12.))
            .child(tile(&choice.icon, tint, 46.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap_0()
                    .child(
                        row()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .line_height(px(23.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(choice.name.clone()),
                            )
                            .children(recommended.map(|text| gold_tag().child(text))),
                    )
                    .child(label(desc.clone()).text_size(px(13.)).line_height(px(19.)))
                    .children((step == Step::Class).then(|| {
                        label(DATA.creator.roles[&choice.id].style.clone())
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .mt_1()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(tint))
                    })),
            ),
    )
    .child(match step {
        Step::Class => {
            let ratings = DATA.creator.roles[&choice.id].ratings;
            column().w_full().gap_1().children((0..2).map(|start| {
                row().gap_3().children((0..2).map(|i| {
                    let index = start * 2 + i;
                    let rating = ratings[index];
                    row()
                        .flex_1()
                        .justify_between()
                        .child(
                            label(DATA.creator.axes[index].clone())
                                .text_size(px(13.))
                                .line_height(px(19.)),
                        )
                        .child(row().gap(px(3.)).children((0..3).map(|n| {
                            div()
                                .w(px(14.))
                                .h(px(6.))
                                .rounded_full()
                                .bg(if n < rating {
                                    gpui::rgb(tint)
                                } else {
                                    tint_surface_2()
                                })
                                .when(n >= rating, |pip| {
                                    pip.border_1().border_color(creator_line())
                                })
                        })))
                }))
            }))
        }
        Step::Race => {
            let race = &DATA.creator.races[&choice.id];
            column()
                .gap(px(2.))
                .children(race.benefits.iter().map(|text| fact(text, INK)))
                .children(race.tradeoffs.iter().map(|text| fact(text, 0xe3843a)))
                .child(fact(
                    &format!("{}. {}", race.trait_name, race.trait_text),
                    INK,
                ))
                .child(label(format!(
                    "Homeland: {}{}",
                    area_name(choice.home.as_deref()),
                    choice
                        .rival
                        .as_deref()
                        .map_or_else(String::new, |id| format!(
                            " · Rival: {}",
                            area_name(Some(id))
                        ))
                )))
        }
        Step::Difficulty => column().gap(px(2.)).children(
            DATA.creator.difficulties[&choice.id]
                .facts
                .iter()
                .enumerate()
                .map(|(i, text)| {
                    fact(
                        text,
                        if i == 4 && choice.death.unwrap_or(0.) > 0. {
                            0xe3843a
                        } else {
                            INK
                        },
                    )
                }),
        ),
        Step::Origin => {
            if choice.skills.is_empty() && choice.gold == 0. && choice.items.is_empty() {
                row().child(label("No head start: only the mystery."))
            } else {
                row()
                    .gap(px(6.))
                    .child(small("Brings"))
                    .children(reward_badges(
                        DATA.creator.reward_order[&choice.id]
                            .skills
                            .iter()
                            .map(|id| (id.as_str(), choice.skills[id])),
                        choice.gold,
                    ))
                    .children(reward_tiles(
                        DATA.creator.reward_order[&choice.id]
                            .items
                            .iter()
                            .map(|id| (id.as_str(), choice.items[id])),
                        Some(&choice.id),
                    ))
            }
        }
        _ => div(),
    })
}

fn begin_review(
    draft: &Draft,
    name: &str,
    waiting: bool,
    cx: &Context<GameShell>,
) -> Stateful<Div> {
    let p = &draft.profile;
    let role = choice_of(&DATA.roles, &p.role);
    let origin = choice_of(&DATA.origins, &p.origin);
    let diff = choice_of(&DATA.difficulties, &p.difficulty);
    step_panel(Step::Begin)
        .gap_3()
        .child(
            creator_panel()
                .p(px(14.))
                .rounded(px(14.))
                .bg(tint_surface())
                .child(
                    row()
                        .gap_4()
                        .child(tile(&p.avatar, color(&p.tint), 64.))
                        .child(
                            column()
                                .gap_1()
                                .child(
                                    heading(name.to_owned())
                                        .text_size(px(24.))
                                        .text_color(rgb(INK)),
                                )
                                .children(
                                    [("Class", role), ("Origin", origin), ("Difficulty", diff)]
                                        .map(|(title, entry)| {
                                            row().child(label(title).w(px(76.))).child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(if title == "Class" {
                                                        color(&entry.color)
                                                    } else {
                                                        INK
                                                    }))
                                                    .child(entry.name.clone()),
                                            )
                                        }),
                                ),
                        ),
                ),
        )
        .child(small("All set. Your story begins in the Dawn Meadows."))
        .child(
            draft
                .row(0)
                .track(div())
                .child(start_option(cx, true, p.tutorial, waiting)),
        )
        .child(
            draft
                .row(1)
                .track(div())
                .child(start_option(cx, false, p.gradual, waiting)),
        )
        .child(small("You can change both later in Settings."))
}

fn start_option(
    cx: &Context<GameShell>,
    tutorial: bool,
    enabled: bool,
    waiting: bool,
) -> Stateful<Div> {
    let (id, title, hint) = if tutorial {
        (
            "tutorial",
            "Guided tutorial",
            "About ten minutes of first steps, shown at the top of the screen.",
        )
    } else {
        (
            "gradual",
            "Discover the menu little by little",
            "Screens show up as they become useful. Turn it off to see them all from the start.",
        )
    };
    button(cx, id, "", !waiting, false, move |ui, _, cx| {
        if let Some(d) = &mut ui.draft {
            let flag = if tutorial {
                &mut d.profile.tutorial
            } else {
                &mut d.profile.gradual
            };
            *flag = !*flag;
            cx.notify();
        }
    })
    .aria_label(format!("{title}: {}", if enabled { "on" } else { "off" }))
    .role(Role::Switch)
    .aria_toggled(toggled(enabled))
    .w_full()
    .justify_between()
    .gap_3()
    .px_3()
    .py(px(10.))
    .rounded(px(12.))
    .border_color(creator_line())
    .bg(tint_surface_2())
    .child(
        column()
            .min_w_0()
            .flex_1()
            .items_start()
            .gap_0()
            .child(div().font_weight(FontWeight::BOLD).child(title))
            .child(small(hint)),
    )
    .child(
        row()
            .w(px(36.))
            .h(px(22.))
            .px_1()
            .rounded_full()
            .flex_shrink_0()
            .bg(if enabled {
                primary()
            } else {
                theme_color(0x353347ff, 0xcfc5b0ff)
            })
            .justify_start()
            .when(enabled, |s| s.justify_end())
            .child(div().size(px(14.)).rounded_full().bg(if enabled {
                theme_color(0x0d0c15ff, 0xffffffff)
            } else {
                theme_color(0x8a869eff, 0xffffffff)
            })),
    )
}

fn character_sheet(d: &Draft, name: &str, compact: bool, cx: &Context<GameShell>) -> Stateful<Div> {
    let p = &d.profile;
    let role = choice_of(&DATA.roles, &p.role);
    let race = choice_of(&DATA.races, &p.race);
    let origin = choice_of(&DATA.origins, &p.origin);
    let diff = choice_of(&DATA.difficulties, &p.difficulty);
    let name = if name.is_empty() { "Nameless" } else { name };
    let who = column()
        .min_w_0()
        .gap(px(if compact { 4. } else { 8. }))
        .when(!compact, |s| s.items_center())
        .child(
            div()
                .id("creator-preview-name")
                .role(Role::Status)
                .aria_label(format!("Preview: {name}"))
                .font_family(display_font())
                .text_size(px(if compact { 20. } else { 24. }))
                .line_height(px(if compact { 29. } else { 34.8 }))
                .child(name.to_owned()),
        )
        .child(
            row()
                .gap(px(6.))
                .when(!compact, |s| s.justify_center())
                .children([
                    tag()
                        .text_color(gpui::rgb(color(&role.color)))
                        .child(tag_icon(&role.icon, gpui::rgb(color(&role.color)), 13.))
                        .child(role.name.clone()),
                    tag()
                        .text_color(gpui::rgb(color(&race.color)))
                        .child(tag_icon(&race.icon, gpui::rgb(color(&race.color)), 13.))
                        .child(race.name.clone()),
                    tag()
                        .child(tag_icon(&origin.icon, secondary_ink(), 13.))
                        .child(origin.name.clone()),
                    tag()
                        .text_color(hue(color(&diff.color)))
                        .child(diff.name.clone()),
                ]),
        );
    let portrait = tile(&p.avatar, color(&p.tint), if compact { 64. } else { 92. });
    creator_panel()
        .id("creator-sheet")
        .role(Role::Group)
        .aria_label("Creator character sheet")
        .rounded(px(16.))
        .px(px(if compact { 14. } else { 20. }))
        .py(px(if compact { 10. } else { 20. }))
        .gap(px(if compact { 8. } else { 14. }))
        .shadow(vec![if is_light() {
            BoxShadow::new(px(0.), px(14.), rgba(0x4a381a73).into())
                .blur_radius(px(34.))
                .spread_radius(px(-20.))
        } else {
            BoxShadow::new(px(0.), px(14.), rgba(0x000000bf).into())
                .blur_radius(px(40.))
                .spread_radius(px(-16.))
        }])
        .child(if compact {
            row()
                .gap_3()
                .flex_nowrap()
                .child(portrait)
                .child(who.flex_1())
        } else {
            column()
                .gap(px(10.))
                .items_center()
                .child(portrait)
                .child(who)
        })
        .children(compact.then(|| {
            button(
                cx,
                "creator-details",
                "",
                true,
                d.show_details,
                |ui, _, cx| {
                    if let Some(d) = &mut ui.draft {
                        d.show_details = !d.show_details;
                        cx.notify();
                    }
                },
            )
            .aria_label("Class details")
            .justify_start()
            .gap(px(5.))
            .p_0()
            .border_0()
            .bg(gpui::transparent_black())
            .text_size(px(13.))
            .line_height(px(18.85))
            .text_color(rgb(GOLD))
            .child(if d.show_details { "▾" } else { "▸" })
            .child("Class details")
            .aria_description(if d.show_details {
                "Expanded"
            } else {
                "Collapsed"
            })
        }))
        .children((!compact || d.show_details).then(|| {
            column()
                .gap_0()
                .child(
                    column()
                        .gap(px(7.))
                        .children(DATA.attributes.iter().map(|a| {
                            let value = role.attrs.get(&a.id).copied().unwrap_or(0.);
                            let tint = color(&a.color);
                            row()
                                .flex_nowrap()
                                .child(icon(&a.icon, tint, 15.))
                                .child(
                                    small(a.short.clone())
                                        .w(px(32.))
                                        .font_weight(FontWeight::BOLD),
                                )
                                .child(attr_bar(value, tint))
                                .child(
                                    small(format!("{value:.0}"))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(INK)),
                                )
                        })),
                )
                .child(sheet_section("Perks"))
                .child(
                    column().gap_0().children(
                        DATA.creator.roles[&role.id]
                            .perks
                            .iter()
                            .map(|text| bullet(text, rgb(MUTED), 14., 22.4)),
                    ),
                )
                .child(sheet_section("Talents of its own"))
                .child(
                    row().gap(px(6.)).children(
                        DATA.talents
                            .iter()
                            .filter(|talent| {
                                talent.role.as_ref() == Some(&role.id)
                                    || talent.race.as_ref() == Some(&race.id)
                            })
                            .map(|talent| {
                                let detail = DATA.creator.talent_tips[&talent.id].as_str();
                                tips::text(
                                    tag()
                                        .id(SharedString::from(format!(
                                            "creator-talent-{}",
                                            talent.id
                                        )))
                                        .role(Role::Status)
                                        .aria_label(talent.name.clone())
                                        .aria_description(detail)
                                        .child(tag_icon(&talent.icon, secondary_ink(), 12.))
                                        .child(talent.name.clone()),
                                    detail,
                                )
                            }),
                    ),
                )
                .child(sheet_section("Starts with"))
                .child(starting_tags(role, origin))
        }))
}

fn merge_rewards<'a, T: Copy>(
    entries: impl IntoIterator<Item = (&'a str, T)>,
    combine: impl Fn(T, T) -> T,
) -> Vec<(&'a str, T)> {
    let mut merged: Vec<(&str, T)> = Vec::new();
    for (id, value) in entries {
        if let Some((_, previous)) = merged.iter_mut().find(|(key, _)| *key == id) {
            *previous = combine(*previous, value);
        } else {
            merged.push((id, value));
        }
    }
    merged
}

struct StartingKit<'a> {
    skills: Vec<(&'a str, u32)>,
    items: Vec<(&'a str, u64)>,
}

fn starting_kit<'a>(role: &'a Choice, origin: &'a Choice) -> StartingKit<'a> {
    let choices = [role, origin];
    let skills = merge_rewards(
        choices.into_iter().flat_map(|choice| {
            DATA.creator.reward_order[&choice.id]
                .skills
                .iter()
                .map(|id| (id.as_str(), choice.skills[id]))
        }),
        u32::max,
    );
    let mut items = merge_rewards(
        role.equip
            .iter()
            .map(|id| (id.as_str(), 1))
            .chain(choices.into_iter().flat_map(|choice| {
                DATA.creator.reward_order[&choice.id]
                    .items
                    .iter()
                    .map(|id| (id.as_str(), choice.items[id]))
            })),
        |a, b| a + b,
    );
    for id in Player::STARTER_TOOLS {
        if let Some((_, count)) = items.iter_mut().find(|(key, _)| *key == id) {
            *count = 1;
        } else {
            items.push((id, 1));
        }
    }
    StartingKit { skills, items }
}

fn starting_tags(role: &Choice, origin: &Choice) -> Div {
    let StartingKit { skills, items } = starting_kit(role, origin);
    column()
        .gap_2()
        .child(
            row()
                .gap(px(6.))
                .children(reward_badges(skills, role.gold + origin.gold)),
        )
        .child(row().gap(px(6.)).children(reward_tiles(items, None)))
}

fn reward_badges<'a>(
    skills: impl IntoIterator<Item = (&'a str, u32)>,
    gold: f64,
) -> impl Iterator<Item = Div> {
    skills
        .into_iter()
        .filter_map(|(id, level)| {
            DATA.skill(id)
                .map(|skill| tag().child(format!("{} level {level}", skill.name)))
        })
        .chain((gold > 0.).then(|| {
            gold_tag()
                .child(tag_icon("two-coins", gold_ink(), 12.))
                .child(format!("{gold:.0}"))
        }))
}

fn reward_tiles<'a>(
    items: impl IntoIterator<Item = (&'a str, u64)>,
    origin: Option<&'a str>,
) -> impl Iterator<Item = Stateful<Div>> {
    items.into_iter().filter_map(move |(id, qty)| {
        let it = DATA.item(id)?;
        let tint = it.tint.as_deref().map_or(0x8a8a8a, color);
        let key = origin.map_or_else(
            || format!("creator-kit-{id}"),
            |origin| format!("creator-origin-{origin}-{id}"),
        );
        let name = if origin.is_some() {
            format!("Origin reward: {} ×{qty}", it.name)
        } else {
            format!("{} ×{qty}", it.name)
        };
        Some(tips::item(
            row()
                .id(SharedString::from(key))
                .role(Role::Image)
                .aria_label(name)
                .gap_0()
                .relative()
                .child(tile(
                    &it.icon,
                    tint,
                    if origin.is_some() { 22. } else { 30. },
                ))
                .children((origin.is_some() || qty > 1).then(|| {
                    div()
                        .absolute()
                        .right(px(4.))
                        .bottom(px(1.))
                        .text_size(px(12.))
                        .line_height(px(17.4))
                        .font_weight(FontWeight::BOLD)
                        .text_color(gpui::rgb(0xffffff))
                        .child(qty.to_string())
                })),
            &DATA.creator.item_tips[id],
        ))
    })
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

fn choice_of<'a>(choices: &'a [Choice], id: &str) -> &'a Choice {
    choices
        .iter()
        .find(|choice| choice.id == id)
        .expect("creator catalog choice")
}

fn area_name(id: Option<&str>) -> &str {
    id.and_then(|id| DATA.areas.iter().find(|area| area.id == id))
        .map_or("—", |area| &area.name)
}

fn theme_color(dark: u32, light: u32) -> Rgba {
    rgba(if is_light() { light } else { dark })
}

fn creator_panel() -> Div {
    panel()
        .border_color(creator_line())
        .bg(if is_high_contrast() {
            rgb(PANEL)
        } else {
            theme_color(0x181625c7, 0xfffcf4db)
        })
}

fn creator_line() -> Rgba {
    if is_high_contrast() {
        rgb(BORDER)
    } else {
        theme_color(0xece4d314, 0x4a381a21)
    }
}

fn tint_surface() -> Rgba {
    theme_color(0xffffff06, 0x4a381a08)
}

fn tint_surface_2() -> Rgba {
    theme_color(0xffffff0b, 0x4a381a0d)
}

fn secondary_ink() -> Rgba {
    if is_high_contrast() {
        rgb(INK)
    } else {
        theme_color(0xd3ccbdff, 0x4a4234ff)
    }
}

fn primary() -> Rgba {
    if is_high_contrast() {
        rgb(GOLD)
    } else {
        theme_color(0xe5b448ff, 0x946524ff)
    }
}

fn hue(tint: u32) -> Rgba {
    if is_light() {
        gpui::rgb(0x1d1a14).blend(rgba(tint << 8 | 102))
    } else {
        gpui::rgb(tint)
    }
}

fn small(text: impl Into<SharedString>) -> Div {
    label(text).text_size(px(13.)).line_height(px(18.85))
}

fn tag() -> Div {
    row()
        .flex_nowrap()
        .gap(px(5.))
        // Allow for GPUI's slightly wider measured Alegreya glyphs at this size.
        .px(px(8.))
        .py(px(2.))
        .border_1()
        .border_color(creator_line())
        .rounded_full()
        .bg(tint_surface_2())
        .text_size(px(12.5))
        .line_height(px(18.125))
        .font_weight(FontWeight::MEDIUM)
        .text_color(secondary_ink())
}

fn gold_tag() -> Div {
    tag()
        .bg(rgba(0xe2b65a14))
        .border_color(rgba(0xe2b65a47))
        .text_color(gold_ink())
}

fn gold_ink() -> Rgba {
    theme_color(0xf6dc9aff, 0x855a0eff)
}

fn tag_icon(id: &str, ink: Rgba, size: f32) -> impl IntoElement {
    svg()
        .path(format!("icons/{id}.svg"))
        .size(px(size))
        .flex_shrink_0()
        .text_color(ink)
}

fn selection_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    selected: bool,
    run: impl Fn(&mut GameShell, &mut Window, &mut Context<GameShell>) + 'static,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_toggled(toggled(selected))
        .flex()
        .tab_index(0)
        .cursor_pointer()
        .on_click(cx.listener(move |ui, _, window, cx| run(ui, window, cx)))
}

fn attr_bar(value: f64, tint: u32) -> Div {
    div()
        .flex_1()
        .h(px(4.))
        .rounded_full()
        .bg(theme_color(0x00000066, 0x4a381a21))
        .child(
            div()
                .h_full()
                .w(gpui::relative((value / 8.).clamp(0., 1.) as f32))
                .rounded_full()
                .bg(gpui::linear_gradient(
                    90.,
                    gpui::linear_color_stop(gpui::rgb(0).blend(rgba(tint << 8 | 166)), 0.),
                    gpui::linear_color_stop(gpui::rgb(tint), 1.),
                )),
        )
}

fn sheet_section(title: &'static str) -> Div {
    row()
        .gap_3()
        .mt_4()
        .mb_2()
        .child(
            label(title.to_uppercase())
                .font_family(display_font())
                .text_size(px(14.))
                .line_height(px(20.3)),
        )
        .child(div().flex_1().h(px(1.)).bg(gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(creator_line(), 0.),
            gpui::linear_color_stop(rgba(0), 1.),
        )))
}

fn fact(text: &str, tint: u32) -> Div {
    bullet(
        text,
        if tint == INK {
            secondary_ink()
        } else {
            rgb(tint)
        },
        13.,
        18.85,
    )
}

fn bullet(text: &str, tint: Rgba, size: f32, height: f32) -> Div {
    row()
        .flex_nowrap()
        .items_start()
        .gap_0()
        .text_size(px(size))
        .line_height(px(height))
        .text_color(tint)
        .child(div().w(px(18.)).pl(px(4.)).flex_shrink_0().child("•"))
        .child(div().flex_1().min_w_0().child(text.to_owned()))
}

fn tile(glyph: &str, tint: u32, size: f32) -> Div {
    let light = is_light();
    let ink = if light { 0x1d1a14 } else { 0xffffff };
    let fg = gpui::rgb(ink).blend(rgba(tint << 8 | 89));
    let channel = |n: f32| (n * 255.).round() as u32;
    let glyph_color = channel(fg.r) << 16 | channel(fg.g) << 8 | channel(fg.b);
    let radius = px((size * 0.27).round().max(6.));
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius)
        .relative()
        .bg(rgb(PANEL))
        .shadow(vec![
            BoxShadow::new(px(0.), px(8.), rgba(tint << 8 | 229).into())
                .blur_radius(px(18.))
                .spread_radius(px(-10.)),
        ])
        .child(
            img(creator_tile(tint, light))
                .object_fit(ObjectFit::Fill)
                .rounded(radius)
                .absolute()
                .inset_0()
                .size_full(),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(radius)
                .border_1()
                .border_color(rgba(tint << 8 | 111)),
        )
        .child(icon(glyph, glyph_color, (size * 0.62).round()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_preview_keeps_browser_order_and_merges_duplicate_rewards() {
        let warrior = choice_of(&DATA.roles, "warrior");
        let wanderer = choice_of(&DATA.origins, "wanderer");
        let kit = starting_kit(warrior, wanderer);
        assert_eq!(
            kit.skills.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            ["attack", "strength", "defense"]
        );
        assert_eq!(
            kit.items.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            [
                "bronze_sword",
                "bronze_shield",
                "shrimp",
                "bronze_pickaxe",
                "bronze_axe",
                "rod"
            ]
        );
        let artisan = choice_of(&DATA.roles, "artisan");
        let forge = choice_of(&DATA.origins, "forge");
        let kit = starting_kit(artisan, forge);
        assert_eq!(
            kit.skills[0],
            (
                "smithing",
                artisan.skills["smithing"].max(forge.skills["smithing"])
            )
        );
        assert_eq!(kit.items[0], ("bronze_bar", 16));
    }

    #[test]
    fn wizard_ends_on_review_and_validates_trimmed_utf16_names() {
        assert_eq!(Step::Origin.adjacent(true), Some(Step::Begin));
        assert_eq!(Step::Begin.adjacent(true), None);
        assert_eq!(Step::Class.adjacent(false), None);
        assert!(!valid_name(" a "));
        assert!(valid_name(" Al "));
        assert!(!valid_name(&"🛡".repeat(11)));
    }

    #[test]
    fn page_reveal_scrolls_the_minimum_and_keeps_tall_rows_readable() {
        use gpui::{point, size};
        let bounds = |y, height| Bounds::new(point(px(0.), px(y)), size(px(400.), px(height)));
        let viewport = bounds(20., 300.);
        let reveal =
            |row, height| reveal_offset(px(-100.), px(350.), bounds(row, height), viewport);
        assert_eq!(reveal(60., 100.), px(-100.));
        assert_eq!(reveal(280., 80.), px(-148.));
        assert_eq!(reveal(0., 80.), px(-72.));
        assert_eq!(reveal(60., 400.), px(-132.));
        assert_eq!(reveal(600., 80.), px(-350.));
    }

    #[test]
    fn suggestions_stop_after_customization() {
        let mut draft = Draft {
            slot: 0,
            expected: None,
            profile: Profile::default(),
            step: Step::Class,
            custom_appearance: false,
            show_details: false,
            scroll: ScrollHandle::new(),
            choice_rows: Vec::new(),
        };
        draft.select(Step::Race, choice_of(&DATA.races, "dwarf"));
        assert_eq!(draft.profile.avatar, "dwarf-face");
        draft.select(Step::Class, choice_of(&DATA.roles, "ranger"));
        assert_eq!(draft.profile.avatar, "dwarf-face");
        assert_eq!(draft.profile.tint, choice_of(&DATA.roles, "ranger").color);
        draft.custom_appearance = true;
        draft.select(Step::Race, choice_of(&DATA.races, "elf"));
        draft.select(Step::Class, choice_of(&DATA.roles, "artisan"));
        assert_eq!(draft.profile.avatar, "dwarf-face");
        assert_eq!(draft.profile.tint, choice_of(&DATA.roles, "ranger").color);
    }
}
