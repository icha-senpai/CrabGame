use super::{
    GameShell, Modal, Pending, Request, button, column,
    game::game_button,
    heading, label, panel, row,
    theme::{DisplayPrefs, TextSize},
    theme_choices,
};
use crate::module_bindings::{BackupInfo, BackupKind};
use crabgame_engine::{Command, Player, alerts::AlertPolicy, calendar::Calendar, catalog::DATA};
use gpui::{Context, Div, prelude::*};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum SettingsTab {
    #[default]
    Game,
    Display,
    Saves,
}

impl GameShell {
    pub(super) fn settings_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let ready = self.pending.is_none();
        let tabs = row().children(
            [
                (SettingsTab::Game, "Game preferences"),
                (SettingsTab::Display, "Display preferences"),
                (SettingsTab::Saves, "Save and recovery"),
            ]
            .map(|(tab, text)| {
                button(
                    cx,
                    text,
                    text,
                    true,
                    tab == self.settings_tab,
                    move |ui, _, cx| {
                        ui.settings_tab = tab;
                        cx.notify();
                    },
                )
            }),
        );
        let body = match self.settings_tab {
            SettingsTab::Game => panel().child(heading("Game preferences"))
                .child(preference(cx, "auto-chain", "Auto-chain", "Make missing ingredients automatically, then return to the recipe.", p.auto_chain, Command::SetAutoChain { enabled: !p.auto_chain }))
                .child(preference(cx, "offline-recap", "Offline recap", "Summarize work done while you were away. Turning this off does not change gains.", p.presentation.offline_recap, Command::SetOfflineRecap { enabled: !p.presentation.offline_recap }))
                .child(preference(cx, "goal-bar", "Tracking count", "Show the number of objectives or ready turn-ins beside the tracking button.", p.presentation.goal_bar, Command::SetGoalBar { enabled: !p.presentation.goal_bar }))
                .child(heading("Guidance"))
                .child(row().child(game_button(
                    cx, "settings-tutorial",
                    if p.tutorial.done { "Restart tutorial" } else { "Skip tutorial" },
                    ready, false,
                    if p.tutorial.done { Command::RestartTutorial } else { Command::SkipTutorial },
                )))
                .child(row().child(game_button(
                    cx, "settings-open-screens",
                    if p.profile.gradual { "Open all screens" } else { "All screens enabled" },
                    ready && p.profile.gradual, false, Command::OpenAllScreens,
                )))
                .child(label("Opening menus does not unlock encounters or waive level and quest requirements.")),
            SettingsTab::Display => self.display_preferences(p, cx),
            SettingsTab::Saves => self.recent.map_or_else(
                || panel().child(label("No active slot.")),
                |slot| self.backup_list(slot, true, cx),
            ),
        };
        column()
            .child(heading("Settings"))
            .child(tabs)
            .child(button(
                cx,
                "return-title",
                "Save and return to title",
                ready,
                false,
                |ui, _, cx| {
                    ui.send(Request::Close, Pending::Title, cx);
                },
            ))
            .child(body)
    }

    fn display_preferences(&self, p: &Player, cx: &Context<Self>) -> Div {
        let prefs = DisplayPrefs::get(cx);
        let selected = p.presentation.alert_policy;
        panel()
            .child(heading("Display preferences"))
            .child(
                row().child(label("Message pop-ups")).children(
                    [
                        (AlertPolicy::All, "All messages"),
                        (AlertPolicy::Important, "Important messages"),
                        (AlertPolicy::WarningsOnly, "Warnings only"),
                    ]
                    .map(|(policy, name)| {
                        game_button(
                            cx,
                            format!("alert-policy-{name}"),
                            name,
                            self.pending.is_none(),
                            selected == policy,
                            Command::SetAlertPolicy { policy },
                        )
                    }),
                ),
            )
            .child(label(match selected {
                AlertPolicy::All => "Show levels, important results, and warnings.",
                AlertPolicy::Important => {
                    "Show important results and warnings, without routine notices."
                }
                AlertPolicy::WarningsOnly => {
                    "Keep warnings visible and leave other messages in the game screens."
                }
            }))
            .child(label(
                "This setting belongs to this hero and does not affect offline gains or the recap.",
            ))
            .child(row().child(label("Theme")).child(theme_choices(cx)))
            .child(label("Text size in game"))
            .child(row().children(TextSize::ALL.map(|(size, title)| {
                button(
                    cx,
                    format!("display-text:{title}"),
                    title,
                    true,
                    size == prefs.text,
                    move |ui, _, cx| {
                        ui.change_display(cx, |prefs| prefs.text = size);
                    },
                )
            })))
            .child(display_toggle(
                cx,
                "High contrast",
                "Use stronger borders and text colors in the shared interface.",
                prefs.high_contrast,
                |prefs| &mut prefs.high_contrast,
            ))
            .child(display_toggle(
                cx,
                "Plain font",
                "Use the system font instead of the game fonts.",
                prefs.plain_font,
                |prefs| &mut prefs.plain_font,
            ))
            .child(display_toggle(
                cx,
                "Reduced motion",
                "Keep the fishing bobber still and slow the dart aim and rune shuffle.",
                prefs.reduce_motion,
                |prefs| &mut prefs.reduce_motion,
            ))
            .child(label(
                "Display preferences stay on this device, across save slots.",
            ))
    }

    pub(super) fn backup_list(&self, slot: u8, in_game: bool, cx: &Context<Self>) -> Div {
        let ready = self.pending.is_none();
        let generation = self
            .slots
            .iter()
            .find(|r| r.slot == slot)
            .map(|r| r.generation);
        let copies: Vec<_> = self.backups.iter().filter(|b| b.slot == slot).collect();
        panel()
            .child(heading(format!("Slot {} backups", slot + 1)))
            .child(label("The local database keeps rotating copies, a manual backup, and the hero from before a replacement. These are not external copies."))
            .children(generation.map(|generation| button(
                cx, "backup-create", "Make manual backup", ready, false,
                move |ui, _, cx| ui.send(Request::Backup { slot, generation, in_game }, Pending::Stay, cx),
            )))
            .children(copies.is_empty().then(|| label("No backups are available yet.")))
            .children(copies.into_iter().map(|copy| {
                let copy = copy.clone();
                let tier = backup_label(&copy.tier);
                row().justify_between()
                    .child(column().gap_0().child(label(tier)).child(label(backup_details(&copy))))
                    .child(button(
                        cx, format!("backup:{tier}"), format!("Review {tier}"), ready, false,
                        move |ui, _, cx| {
                            ui.modal = Some(Modal::Restore { copy: copy.clone(), generation, in_game });
                            cx.notify();
                        },
                    ))
            }))
    }

    pub(super) fn backup_confirmation(
        &self,
        copy: BackupInfo,
        generation: Option<i64>,
        in_game: bool,
        cx: &Context<Self>,
    ) -> Div {
        let ready = self.pending.is_none();
        let slot = copy.slot;
        panel()
            .child(heading(format!("Restore Slot {}?", slot + 1)))
            .child(label(backup_label(&copy.tier)))
            .child(label(backup_details(&copy)))
            .child(label("The snapshot replaces this slot without paying progress for the time since it was taken. The hero it replaces is kept as the previous snapshot."))
            .child(row()
                .child(button(cx, "restore-cancel", "Cancel", ready, false, move |ui, _, cx| {
                    ui.modal = (!in_game).then_some(Modal::Backups(slot));
                    cx.notify();
                }))
                .child(button(cx, "restore-confirm", "Restore backup", ready, true, move |ui, _, cx| {
                    ui.modal = if in_game { None } else { Some(Modal::Backups(slot)) };
                    ui.send(Request::Restore {
                        slot, generation, tier: copy.tier, stamp: copy.stamp, in_game,
                    }, Pending::Stay, cx);
                })))
    }
}

fn display_toggle(
    cx: &Context<GameShell>,
    name: &'static str,
    hint: &'static str,
    enabled: bool,
    field: fn(&mut DisplayPrefs) -> &mut bool,
) -> Div {
    row().justify_between().child(label(hint)).child(button(
        cx,
        format!("display:{name}"),
        format!("{name}: {}", if enabled { "on" } else { "off" }),
        true,
        enabled,
        move |ui, _, cx| ui.change_display(cx, |prefs| *field(prefs) = !enabled),
    ))
}

fn preference(
    cx: &Context<GameShell>,
    id: &'static str,
    title: &'static str,
    description: &'static str,
    enabled: bool,
    cmd: Command,
) -> Div {
    row()
        .justify_between()
        .child(label(description))
        .child(game_button(
            cx,
            id,
            format!("{title}: {}", if enabled { "on" } else { "off" }),
            true,
            enabled,
            cmd,
        ))
}

fn backup_label(tier: &BackupKind) -> &'static str {
    match tier {
        BackupKind::Recent => "Recent snapshot",
        BackupKind::Hour => "Hourly snapshot",
        BackupKind::Day => "Daily snapshot",
        BackupKind::Before => "Before replacement",
        BackupKind::Manual => "Manual backup",
    }
}

fn backup_details(b: &BackupInfo) -> String {
    let ms = b.stamp.div_euclid(1000);
    let date = Calendar::default().local_day(ms);
    let minutes = ms.div_euclid(60_000).rem_euclid(1440);
    let role = DATA
        .roles
        .iter()
        .find(|r| r.id == b.role)
        .map_or(b.role.as_str(), |r| &r.name);
    format!(
        "{} · {} Lv. {} · {} {:02}:{:02} UTC",
        b.name,
        role,
        b.level,
        date,
        minutes / 60,
        minutes % 60
    )
}
