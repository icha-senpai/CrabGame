//! Search authored content locally, then use the same destinations as the tracker.
use super::{
    GameShell, Modal, Screen, button,
    game::SECTIONS,
    heading, icon, label,
    name_input::NameInput,
    panel, row,
    theme::*,
    tracker_view::Target,
    wayfinding::{AnchorKind, Destination},
};
use crabgame_engine::{Player, catalog::DATA};
use gpui::{Context, Div, Entity, KeyDownEvent, ScrollHandle, Window, div, prelude::*, px};
use std::sync::LazyLock;

const LIMIT: usize = 40;

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    Page,
    Skill,
    Action,
    Item,
    Creature,
    Region,
    Quest,
}

impl Kind {
    fn title(self) -> &'static str {
        match self {
            Self::Page => "Page",
            Self::Skill => "Skill",
            Self::Action => "Action",
            Self::Item => "Item",
            Self::Creature => "Encounter",
            Self::Region => "Region",
            Self::Quest => "Quest",
        }
    }
}

struct Entry {
    name: &'static str,
    key: String,
    icon: &'static str,
    kind: Kind,
    destination: Destination,
}

static INDEX: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let mut index = Vec::new();
    let mut push = |name: &'static str, icon, kind, destination| {
        index.push(Entry {
            name,
            key: name.to_lowercase(),
            icon,
            kind,
            destination,
        });
    };
    for &(_, group) in SECTIONS {
        for &(title, route, icon) in group {
            push(title, icon, Kind::Page, Destination::page(route));
        }
    }
    push(
        "Settings",
        "cog",
        Kind::Page,
        Destination::page("/settings"),
    );
    for skill in &DATA.skills {
        push(
            &skill.name,
            &skill.icon,
            Kind::Skill,
            Destination::page(format!("/skill/{}", skill.id)),
        );
    }
    for action in DATA.actions.iter().filter(|a| a.festival.is_none()) {
        push(
            &action.name,
            &action.icon,
            Kind::Action,
            Destination::at(
                format!("/skill/{}", action.skill),
                AnchorKind::Action,
                &action.id,
            ),
        );
    }
    for (id, item) in DATA
        .items
        .iter()
        .filter(|(_, i)| !i.festival && i.grade == 0 && i.quality.is_none())
    {
        push(
            &item.name,
            &item.icon,
            Kind::Item,
            Destination::at("/inventory", AnchorKind::BagItem, id),
        );
    }
    for area in &DATA.areas {
        let path = format!("/combat/{}", area.id);
        push(
            &area.name,
            &area.icon,
            Kind::Region,
            Destination::page(&path),
        );
        for creature in area
            .monsters
            .iter()
            .chain(area.bosses.iter().filter_map(|id| DATA.monster(id)))
        {
            push(
                &creature.name,
                &creature.icon,
                Kind::Creature,
                Destination::at(&path, AnchorKind::Encounter, &creature.id),
            );
        }
        if let Some(dungeon) = area
            .dungeon
            .as_ref()
            .and_then(|id| DATA.dungeons.iter().find(|d| d.id == *id))
        {
            push(
                &dungeon.name,
                &dungeon.icon,
                Kind::Creature,
                Destination::at(&path, AnchorKind::Encounter, &dungeon.id),
            );
            push(
                &dungeon.boss.name,
                &dungeon.boss.icon,
                Kind::Creature,
                Destination::at(&path, AnchorKind::Encounter, &dungeon.id),
            );
        }
    }
    for quest in &DATA.quests {
        push(
            &quest.name,
            &quest.icon,
            Kind::Quest,
            Destination::at("/quests", AnchorKind::Quest, &quest.id),
        );
    }
    index
});

fn results(p: &Player, text: &str) -> Vec<&'static Entry> {
    let query = text.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<_> = INDEX
        .iter()
        .filter_map(|e| {
            if e.kind == Kind::Page
                && (!p.screen_open(&e.destination.route)
                    || (e.destination.route == "/crown" && p.crown.found.is_empty()))
            {
                return None;
            }
            let index = e.key.find(&query)?;
            let score = if e.key == query {
                0
            } else if index == 0 {
                1
            } else if !e.key[..index].ends_with(char::is_alphanumeric) {
                2
            } else {
                3
            };
            Some((score, e))
        })
        .collect();
    scored.sort_by_key(|(score, entry)| (*score, entry.name.chars().count(), entry.kind));
    scored
        .into_iter()
        .take(LIMIT)
        .map(|(_, entry)| entry)
        .collect()
}

pub(super) struct SearchUi {
    input: Entity<NameInput>,
    query: String,
    selected: usize,
    scroll: ScrollHandle,
}

impl SearchUi {
    pub fn new(cx: &mut Context<GameShell>) -> Self {
        let input = cx.new(|cx| {
            NameInput::field(
                "search-query",
                "Search query",
                "Search pages, actions, items, encounters and quests",
                80,
                cx,
            )
        });
        cx.observe(&input, |ui, input, cx| {
            let text = &input.read(cx).text;
            if ui.search.query != *text {
                ui.search.query.clone_from(text);
                ui.search.selected = 0;
                ui.search.scroll = ScrollHandle::new();
                cx.notify();
            }
        })
        .detach();
        Self {
            input,
            query: String::new(),
            selected: 0,
            scroll: ScrollHandle::new(),
        }
    }
}

impl GameShell {
    pub(super) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != Screen::Game
            || self.pending.is_some()
            || self.player.is_none()
            || self.modal.is_some()
        {
            return;
        }
        self.search
            .input
            .update(cx, |input, cx| input.set(String::new(), cx));
        self.search.selected = 0;
        self.search.scroll = ScrollHandle::new();
        self.modal = Some(Modal::Search);
        let focus = self.search.input.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    fn search_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.player else {
            return;
        };
        let found = results(p, &self.search.query);
        if found.is_empty() {
            return;
        }
        let selected = self.search.selected.min(found.len() - 1);
        match event.keystroke.key.as_str() {
            "up" => self.search.selected = (selected + found.len() - 1) % found.len(),
            "down" => self.search.selected = (selected + 1) % found.len(),
            "enter" => {
                self.open_search_result(found[selected], window, cx);
                cx.stop_propagation();
                return;
            }
            _ => return,
        }
        self.search.scroll.scroll_to_item(self.search.selected);
        cx.notify();
        cx.stop_propagation();
    }

    fn open_search_result(&mut self, choice: &Entry, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(&choice.destination, cx);
        window.focus(&self.focus, cx);
    }

    pub(super) fn search_view(&self, cx: &Context<Self>) -> Div {
        let Some(p) = &self.player else {
            return panel().child(label("No active hero."));
        };
        let found = results(p, &self.search.query);
        let selected = self.search.selected.min(found.len().saturating_sub(1));
        panel()
            .on_key_down(cx.listener(Self::search_key))
            .child(heading("Search Aetheria"))
            .child(self.search.input.clone())
            .children(found.is_empty().then(|| {
                label(if self.search.query.trim().is_empty() {
                    "Type a name to search."
                } else {
                    "No matches."
                })
            }))
            .child(
                div()
                    .id("search-results")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .max_h(px(395.))
                    .overflow_y_scroll()
                    .track_scroll(&self.search.scroll)
                    .children(found.into_iter().enumerate().map(|(i, entry)| {
                        button(
                            cx,
                            format!("search-result:{i}"),
                            entry.name,
                            true,
                            i == selected,
                            move |ui, window, cx| ui.open_search_result(entry, window, cx),
                        )
                        .justify_start()
                        .aria_label(format!("{} · {}", entry.name, entry.kind.title()))
                        .child(
                            row()
                                .child(icon(entry.icon, GOLD, 16.))
                                .child(label(entry.kind.title())),
                        )
                    })),
            )
            .child(
                row()
                    .child(label("Up / Down · Enter to open"))
                    .child(button(
                        cx,
                        "search-close",
                        "Close search",
                        true,
                        false,
                        |ui, window, cx| {
                            ui.cancel(cx);
                            window.focus(&ui.focus, cx);
                        },
                    )),
            )
    }
}

impl GameShell {
    pub(super) fn searched_item(&self, p: &Player, cx: &Context<Self>) -> Option<Div> {
        let id = self.cue_id(AnchorKind::BagItem)?;
        if p.qty(id) != 0 {
            return None;
        }
        let item = DATA.item(id)?;
        let guide = Target::Item(id).destination(p);
        let can_find = guide.route != "/inventory";
        Some(
            self.point_at(
                AnchorKind::BagItem,
                id,
                panel()
                    .child(
                        row()
                            .child(icon(&item.icon, GOLD, 25.))
                            .child(heading(item.name.clone())),
                    )
                    .child(label("Not in your inventory."))
                    .children(can_find.then(|| {
                        button(
                            cx,
                            "search-item-source",
                            "Go to source",
                            true,
                            false,
                            move |ui, _, cx| ui.go_to(&guide, cx),
                        )
                    })),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crabgame_engine::Profile;
    #[test]
    fn search_ranks_exact_matches_and_respects_menu_unlocks() {
        let mut p = Player::new(Profile {
            name: "Rowan".into(),
            ..Default::default()
        })
        .unwrap();
        assert!(results(&p, " ").is_empty());
        let matches = results(&p, " TIN ROCK ");
        assert_eq!(matches[0].name, "Tin rock");
        assert_eq!(
            matches[0].destination.anchor,
            Some((AnchorKind::Action, "tin_ore".into()))
        );
        assert!(
            !results(&p, "Endless Tower")
                .iter()
                .any(|e| e.kind == Kind::Page)
        );
        p.profile.gradual = false;
        assert!(
            results(&p, "Endless Tower")
                .iter()
                .any(|e| e.destination.route == "/tower")
        );
        assert!(p.activity.is_none());
    }
}
