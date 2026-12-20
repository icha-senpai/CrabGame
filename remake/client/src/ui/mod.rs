mod theme;

use gpui::{
    App, Context, Div, FocusHandle, KeyBinding, Role, Window, actions, div, img, prelude::*, px,
    rgb, svg,
};

use crate::assets::CROWN_IMAGE;
use theme::{BACKGROUND, BORDER, GOLD, HIGHLIGHT, INK, INSET, MUTED, PANEL, PANEL_HOVER};

actions!(crabgame, [NextControl, PreviousControl]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextControl, None),
        KeyBinding::new("shift-tab", PreviousControl, None),
    ]);
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Hero,
    Inventory,
    WorldMap,
    Quests,
}

impl Page {
    const LINKS: [Self; 4] = [Self::Hero, Self::Inventory, Self::WorldMap, Self::Quests];

    fn label(self) -> &'static str {
        match self {
            Self::Hero => "Hero",
            Self::Inventory => "Inventory",
            Self::WorldMap => "World map",
            Self::Quests => "Quests",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Hero => "wizard-face",
            Self::Inventory => "knapsack",
            Self::WorldMap => "crossed-swords",
            Self::Quests => "scroll-unfurled",
        }
    }

    fn empty_message(self) -> &'static str {
        match self {
            Self::Hero => "Character data will appear here when the server is connected.",
            Self::Inventory => "This preview does not have a character inventory yet.",
            Self::WorldMap => "Regions and encounters are not connected yet.",
            Self::Quests => "Quest definitions and progress are not connected yet.",
        }
    }
}

pub struct GameShell {
    page: Page,
    focus: FocusHandle,
}

impl GameShell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            page: Page::default(),
            focus,
        }
    }
}

impl Render for GameShell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .on_action(|_: &NextControl, window, cx| window.focus_next(cx))
            .on_action(|_: &PreviousControl, window, cx| window.focus_prev(cx))
            .size_full()
            .flex()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(INK))
            .child(sidebar(self.page, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(topbar(self.page))
                    .child(
                        div()
                            .id("screen")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_6()
                            .child(if self.page == Page::Hero {
                                hero_overview()
                            } else {
                                placeholder(self.page)
                            }),
                    )
                    .child(activity_dock()),
            )
    }
}

fn sidebar(page: Page, cx: &mut Context<GameShell>) -> Div {
    div()
        .w(px(224.0))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_2()
        .bg(rgb(INSET))
        .border_r_1()
        .border_color(rgb(BORDER))
        .p_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_3()
                .child(img(CROWN_IMAGE).size(px(42.0)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().text_lg().text_color(rgb(GOLD)).child("CrabGame"))
                        .child(label("I D L E   R E A L M S")),
                ),
        )
        .child(label("EXPLORE").px_2().pt_3())
        .children(Page::LINKS.map(|link| {
            div()
                .id(link.label())
                .role(Role::Button)
                .aria_label(link.label())
                .tab_index(0)
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_lg()
                .border_1()
                .border_color(rgb(if link == page { GOLD } else { INSET }))
                .bg(rgb(if link == page { HIGHLIGHT } else { INSET }))
                .hover(|style| style.bg(rgb(PANEL_HOVER)))
                .focus_visible(|style| style.border_color(rgb(GOLD)).bg(rgb(PANEL_HOVER)))
                .cursor_pointer()
                .child(icon(link.icon(), GOLD, 17.0))
                .child(link.label())
                .on_click(cx.listener(move |shell, _, _, cx| {
                    shell.page = link;
                    cx.notify();
                }))
        }))
        .child(div().flex_1())
        .child(label("Icons: game-icons.net · CC BY 3.0").px_2())
}

fn topbar(page: Page) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px_6()
        .py_4()
        .bg(rgb(INSET))
        .border_b_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .id("page-heading")
                .role(Role::Heading)
                .aria_label(page.label())
                .text_xl()
                .child(page.label()),
        )
        .child(
            label("Local preview · not connected")
                .px_3()
                .py_1()
                .bg(rgb(PANEL))
                .rounded_full(),
        )
}

fn hero_overview() -> Div {
    let profile = panel()
        .w(px(220.0))
        .flex_shrink_0()
        .items_center()
        .text_center()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(76.0))
                .border_1()
                .border_color(rgb(GOLD))
                .bg(rgb(PANEL_HOVER))
                .rounded_full()
                .child(icon(Page::Hero.icon(), GOLD, 42.0)),
        )
        .child(div().text_xl().child("Adventurer"))
        .child(label("Character preview"))
        .child(label(Page::Hero.empty_message()));

    let skills = div()
        .flex()
        .flex_col()
        .gap_3()
        .flex_1()
        .min_w_0()
        .child(label("SKILLS"))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(PREVIEW_SKILLS.map(|(name, glyph, color)| {
                    panel()
                        .w(px(164.0))
                        .flex_row()
                        .items_center()
                        .child(icon(glyph, color, 24.0))
                        .child(name)
                })),
        );

    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(label("OVERVIEW").text_color(rgb(GOLD)))
        .child(
            div()
                .flex()
                .gap_4()
                .items_start()
                .child(profile)
                .child(skills),
        )
}

fn placeholder(page: Page) -> Div {
    panel()
        .child(icon(page.icon(), GOLD, 26.0))
        .child(div().text_lg().child(page.label()))
        .child(label(page.empty_message()))
}

fn activity_dock() -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_6()
        .py_3()
        .bg(rgb(INSET))
        .border_t_1()
        .border_color(rgb(BORDER))
        .child(icon("hourglass", GOLD, 17.0))
        .child(label("No active task"))
}

fn panel() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .bg(rgb(PANEL))
        .rounded_lg()
        .border_1()
        .border_color(rgb(BORDER))
}

fn label(text: &'static str) -> Div {
    div().text_sm().text_color(rgb(MUTED)).child(text)
}

fn icon(id: &str, color: u32, size: f32) -> impl IntoElement {
    svg()
        .path(format!("icons/{id}.svg"))
        .size(px(size))
        .flex_shrink_0()
        .text_color(rgb(color))
}

const PREVIEW_SKILLS: [(&str, &str, u32); 6] = [
    ("Mining", "mining", 0xc9a36b),
    ("Woodcutting", "wood-axe", 0x8fb069),
    ("Fishing", "fishing-pole", 0x5fa8d3),
    ("Farming", "sprout", 0x9bc53f),
    ("Smithing", "anvil-impact", 0xe05a49),
    ("Cooking", "cooking-pot", 0xf6b26b),
];

#[cfg(test)]
mod tests {
    use gpui::AssetSource;

    use crate::assets::GameAssets;

    use super::*;

    #[test]
    fn every_shell_icon_resolves_in_the_original_catalog() -> gpui::Result<()> {
        let assets = GameAssets::new()?;
        let ids = Page::LINKS
            .into_iter()
            .map(Page::icon)
            .chain(PREVIEW_SKILLS.map(|(_, id, _)| id))
            .chain(["hourglass"]);
        for id in ids {
            assert!(assets.load(&format!("icons/{id}.svg"))?.is_some(), "{id}");
        }
        Ok(())
    }
}
