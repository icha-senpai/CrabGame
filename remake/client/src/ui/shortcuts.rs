use super::{
    map_view::area_of,
    wayfinding::{AnchorKind, Destination},
    *,
};
use crabgame_engine::{Activity, FightKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Page(&'static str),
    Activity,
    Search,
    Help,
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = crabgame, no_json)]
pub(super) struct Shortcut(Target);

const SHORTCUTS: &[(Target, &str, &str)] = &[
    (Target::Page("/"), "h", "Hero"),
    (Target::Page("/inventory"), "i", "Inventory"),
    (Target::Page("/combat"), "c", "Combat map"),
    (Target::Page("/quests"), "q", "Quests"),
    (Target::Page("/tavern"), "t", "Tavern"),
    (Target::Page("/pets"), "p", "Pets"),
    (Target::Page("/settings"), ",", "Settings"),
    (Target::Activity, "a", "Current activity"),
    (Target::Search, "/", "Search Aetheria"),
    (Target::Help, "?", "Keyboard shortcuts"),
];

pub(super) fn bind(cx: &mut App) {
    let context = Some("Adventure && !AetheriaTextInput");
    cx.bind_keys(
        SHORTCUTS
            .iter()
            .map(|&(target, key, _)| KeyBinding::new(key, Shortcut(target), context)),
    );
    cx.bind_keys([KeyBinding::new("shift-/", Shortcut(Target::Help), context)]);
}

impl GameShell {
    pub(super) fn shortcut(
        &mut self,
        action: &Shortcut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.screen != Screen::Game || self.modal.is_some() || self.pending.is_some() {
            return;
        }
        match action.0 {
            Target::Search => self.open_search(window, cx),
            Target::Help => {
                self.modal = Some(Modal::Shortcuts);
                window.focus(&self.focus, cx);
                cx.notify();
            }
            Target::Page(path) => {
                if self.player.as_ref().is_some_and(|p| p.screen_open(path)) {
                    self.go(path, cx);
                    window.focus(&self.focus, cx);
                }
            }
            Target::Activity => {
                if let Some(dest) = self.player.as_ref().and_then(activity_destination) {
                    self.go_to(&dest, cx);
                    window.focus(&self.focus, cx);
                }
            }
        }
    }

    pub(super) fn shortcuts_view(&self, cx: &Context<Self>) -> Div {
        panel()
            .child(heading("Keyboard shortcuts"))
            .child(label(if cfg!(target_os = "macos") {
                "Cmd+K / Ctrl+K · Search Aetheria"
            } else {
                "Ctrl+K · Search Aetheria"
            }))
            .children(
                SHORTCUTS
                    .iter()
                    .map(|(_, key, title)| label(format!("{} · {title}", key.to_uppercase()))),
            )
            .child(label("Tab / Shift+Tab · Next / previous control"))
            .child(label("Esc · Close a dialog"))
            .child(button(
                cx,
                "close-shortcuts",
                "Close shortcuts",
                true,
                false,
                |ui, window, cx| {
                    ui.cancel(cx);
                    window.focus(&ui.focus, cx);
                },
            ))
    }
}

fn activity_destination(p: &Player) -> Option<Destination> {
    Some(match p.activity.as_ref()? {
        Activity::Skill(a) => {
            Destination::at(format!("/skill/{}", a.skill), AnchorKind::Action, &a.action)
        }
        Activity::Combat(f) => match f.kind {
            FightKind::Tower => Destination::page("/tower"),
            FightKind::Weekly => Destination::page("/weekly"),
            FightKind::Omen => Destination::page("/omens"),
            FightKind::Festival => Destination::page("/festival"),
            FightKind::Bounty | FightKind::Beast => Destination::page("/slayer"),
            FightKind::GuildDuel | FightKind::GuildRival => Destination::page("/guilds"),
            FightKind::Area | FightKind::Boss | FightKind::Dungeon => area_of(&f.target)
                .map_or_else(
                    || Destination::page("/combat"),
                    |area| {
                        Destination::at(
                            format!("/combat/{}", area.id),
                            AnchorKind::Encounter,
                            &f.target,
                        )
                    },
                ),
        },
    })
}
