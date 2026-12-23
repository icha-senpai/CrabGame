mod aether_view;
mod alert_view;
mod appearance_view;
mod arena_view;
mod bag_view;
mod company_view;
mod compendium_view;
mod creator;
mod creator_tips;
mod estate_view;
mod farm_view;
mod festival_view;
mod fishing_view;
mod forge_view;
mod game;
mod game_tables;
mod guild_view;
mod hall_view;
mod hero_card;
mod hero_view;
mod hunt_view;
mod leadership_view;
mod lodge_view;
mod map_view;
mod name_input;
mod omens_view;
mod pets_view;
mod prep_view;
mod recap_view;
mod routines_view;
mod search_view;
mod settings_view;
mod shop_view;
mod shortcuts;
mod skill_view;
mod stats_chart;
mod stats_view;
mod story_view;
mod tasks_view;
mod theme;
mod thief_view;
mod title;
mod town;
mod tracker_view;
mod wayfinding;
mod weekly_view;

use crate::{
    connection::{Connection, Request, Snapshot},
    module_bindings::{BackupInfo, SlotInfo},
};
use crabgame_engine::{Command, Player, Profile, Recap};
use gpui::{
    App, Context, Div, Entity, FocusHandle, IntoElement, KeyBinding, Role, SharedString, Stateful,
    Window, actions, div, prelude::*, px, svg,
};
use name_input::NameInput;
use std::time::{Duration, Instant};
use theme::*;

actions!(
    crabgame,
    [NextControl, PreviousControl, Cancel, GlobalSearch]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextControl, None),
        KeyBinding::new("shift-tab", PreviousControl, None),
        KeyBinding::new("escape", Cancel, None),
        KeyBinding::new("ctrl-k", GlobalSearch, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-k", GlobalSearch, None),
    ]);
    shortcuts::bind(cx);
}
pub fn load_display_preferences(cx: &mut App) {
    cx.set_global(DisplayPrefs::load());
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Screen {
    #[default]
    Title,
    Slots(bool),
    Creator,
    Game,
}
#[derive(Clone)]
enum Modal {
    Replace(u8, i64),
    Delete(u8, i64, [u8; 5]),
    Backups(u8),
    Restore {
        copy: BackupInfo,
        generation: Option<i64>,
        in_game: bool,
    },
    Welcome,
    Recap,
    TownConfirm,
    More,
    PetRename(usize),
    Appearance(crabgame_engine::appearance::Kind),
    HeroCard(hero_card::HeroCard),
    Tracker,
    WorldMap,
    Search,
    Queue,
    Shortcuts,
}
#[derive(Clone, Copy)]
enum Pending {
    Stay,
    Trade,
    Rebirth,
    Create,
    Open,
    Title,
}

pub struct GameShell {
    connection: Option<Connection>,
    screen: Screen,
    modal: Option<Modal>,
    pending: Option<Pending>,
    error: Option<String>,
    slots: Vec<SlotInfo>,
    backups: Vec<BackupInfo>,
    recent: Option<u8>,
    player: Option<Player>,
    recap: Option<Recap>,
    recap_show_all: bool,
    route: String,
    settings_tab: settings_view::SettingsTab,
    tracking_filter: Option<tracker_view::Group>,
    search: search_view::SearchUi,
    bag: bag_view::BagUi,
    skills: skill_view::SkillUi,
    draft: Option<creator::Draft>,
    name: Entity<NameInput>,
    focus: FocusHandle,
    map_focus: FocusHandle,
    scroll: gpui::ScrollHandle,
    focus_cue: Option<wayfinding::FocusCue>,
    last_tick: Instant,
    town: town::TownUi,
    shop: shop_view::ShopUi,
    alerts: alert_view::Alerts,
    folded: std::collections::BTreeSet<String>,
    narrow: bool,
    compact_content: bool,
    dialog_input: Entity<NameInput>,
    pet_index: Option<usize>,
    room_index: usize,
    story_tab: usize,
    chapter: Option<&'static str>,
    stats_table: Option<crabgame_engine::records::Rate>,
    stats_cursor: stats_chart::CursorState,
    hero_tab: usize,
    collection_tab: usize,
    slayer_tab: usize,
    prep_tab: Option<usize>,
    forge_ui: forge_view::ForgeUi,
    plot_target: Option<usize>,
    routine_picker: Option<(u64, routines_view::Picker)>,
    routine_search: Entity<NameInput>,
    guild_words: [Entity<NameInput>; 3],
    guild_ui: guild_view::GuildUi,
    world_map: map_view::MapView,
    quest_filter: usize,
    fishing_water: Option<String>,
    aether_ui: aether_view::AetherUi,
}

impl GameShell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let name = cx.new(NameInput::new);
        cx.observe(&name, |_, _, cx| cx.notify()).detach();
        let dialog_input = cx.new(|cx| {
            NameInput::field(
                "dialog-input",
                "Confirmation or nickname",
                "Type here",
                20,
                cx,
            )
        });
        cx.observe(&dialog_input, |_, _, cx| cx.notify()).detach();
        let routine_search = cx.new(|cx| {
            NameInput::field("routine-search", "Filter options", "Filter options", 60, cx)
        });
        cx.observe(&routine_search, |_, _, cx| cx.notify()).detach();
        let guild_words = ["trial-word", "affair-word", "challenge-word"].map(|id| {
            let field = cx.new(|cx| NameInput::field(id, "The place", "Type the place", 40, cx));
            cx.observe(&field, |_, _, cx| cx.notify()).detach();
            field
        });
        let mut shell = Self {
            connection: None,
            screen: Screen::Title,
            modal: None,
            pending: None,
            error: None,
            slots: Vec::new(),
            backups: Vec::new(),
            recent: None,
            player: None,
            recap: None,
            recap_show_all: false,
            route: "/".into(),
            settings_tab: Default::default(),
            tracking_filter: None,
            search: search_view::SearchUi::new(cx),
            bag: bag_view::BagUi::new(cx),
            skills: skill_view::SkillUi::new(cx),
            draft: None,
            name,
            focus,
            map_focus: cx.focus_handle(),
            scroll: gpui::ScrollHandle::new(),
            focus_cue: None,
            last_tick: Instant::now(),
            town: town::TownUi::default(),
            shop: shop_view::ShopUi::new(cx),
            alerts: Default::default(),
            folded: Default::default(),
            narrow: false,
            compact_content: false,
            dialog_input,
            pet_index: None,
            room_index: 0,
            story_tab: 0,
            chapter: None,
            stats_table: None,
            stats_cursor: Default::default(),
            hero_tab: 0,
            collection_tab: 0,
            slayer_tab: 0,
            prep_tab: None,
            forge_ui: forge_view::ForgeUi::default(),
            plot_target: None,
            routine_picker: None,
            routine_search,
            guild_words,
            guild_ui: Default::default(),
            world_map: Default::default(),
            quest_filter: 0,
            fishing_water: None,
            aether_ui: Default::default(),
        };
        shell.reconnect();
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if weak.update(cx, |shell, cx| shell.pump(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        shell
    }

    fn reconnect(&mut self) {
        self.pending = None;
        self.error = None;
        self.connection = match Connection::connect() {
            Ok(c) => Some(c),
            Err(e) => {
                self.error = Some(e);
                None
            }
        };
    }
    fn ready(&self) -> bool {
        self.connection.as_ref().is_some_and(|c| c.ready)
    }
    fn pump(&mut self, cx: &mut Context<Self>) {
        let Some(connection) = &mut self.connection else {
            return;
        };
        let was_ready = connection.ready;
        let completion = connection.poll();
        if let Some(error) = connection.error.take() {
            self.connection = None;
            self.screen = Screen::Title;
            self.player = None;
            self.alerts = Default::default();
            self.modal = None;
            self.pending = None;
            self.error = Some(error);
            cx.notify();
            return;
        }
        if !connection.ready {
            return;
        }
        let snapshot = match connection.snapshot() {
            Ok(snapshot) => snapshot,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        let Snapshot {
            slots,
            backups,
            recent,
            player,
            recap,
        } = snapshot;
        let changed = self.slots != slots
            || self.backups != backups
            || self.recent != recent
            || !was_ready
            || self.screen == Screen::Game
            || completion.is_some();
        self.slots = slots;
        self.backups = backups;
        self.recent = recent;
        self.player = player;
        self.recap = recap;
        if let Some(result) = completion {
            let pending = self.pending.take();
            match result {
                Err(e) => self.error = Some(e),
                Ok(()) => match pending {
                    Some(Pending::Create | Pending::Open) if self.player.is_some() => {
                        self.screen = Screen::Game;
                        self.route = self
                            .player
                            .as_ref()
                            .map_or("/".into(), |p| p.last_route.clone());
                        self.scroll = gpui::ScrollHandle::new();
                        self.focus_cue = None;
                        self.stats_cursor = Default::default();
                        self.shop.receipt = None;
                        self.aether_ui = Default::default();
                        self.recap_show_all = false;
                        if self.route == "/combat"
                            && let Some(p) = &self.player
                        {
                            self.world_map.enter(p);
                        }
                        self.modal = if matches!(pending, Some(Pending::Create)) {
                            self.draft = None;
                            Some(Modal::Welcome)
                        } else if self.recap.is_some() {
                            Some(Modal::Recap)
                        } else {
                            None
                        };
                    }
                    Some(Pending::Title) => {
                        self.screen = Screen::Title;
                        self.modal = None;
                    }
                    Some(Pending::Trade) => self.shop.finish_trade(self.player.as_ref(), cx),
                    Some(Pending::Rebirth) => {
                        self.aether_ui = Default::default();
                        self.route = "/".into();
                        self.scroll = gpui::ScrollHandle::new();
                        self.focus_cue = None;
                    }
                    _ => {}
                },
            }
        }
        if self.screen == Screen::Game && self.player.is_none() && self.pending.is_none() {
            self.screen = Screen::Title;
            self.modal = None;
            self.error
                .get_or_insert_with(|| "The active save was opened in another window.".into());
        } else if self.screen == Screen::Game && self.player.is_some() && self.pending.is_none() {
            if self.recap.is_some() && self.modal.is_none() {
                self.recap_show_all = false;
                self.modal = Some(Modal::Recap);
            }
            if self.last_tick.elapsed() >= Duration::from_millis(200) {
                self.last_tick = Instant::now();
                if let Err(e) = connection.send(Request::Tick) {
                    self.error = Some(e);
                }
            }
        }
        let scope = self.recent.and_then(|slot| {
            self.slots
                .iter()
                .find(|r| r.slot == slot)
                .map(|r| (slot, r.generation))
        });
        let current = self.player.as_ref().filter(|_| self.screen == Screen::Game);
        self.alerts.sync(scope, current, Instant::now());
        if changed {
            cx.notify();
        }
    }

    fn send(&mut self, request: Request, pending: Pending, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        let pending = match &request {
            Request::Game(Command::Buy { .. } | Command::SellQuote { .. } | Command::SellJunk) => {
                self.shop.receipt = None;
                Pending::Trade
            }
            Request::Game(Command::Aether {
                order: crabgame_engine::aether::AetherCommand::AscendReviewed { .. },
            }) => Pending::Rebirth,
            _ => pending,
        };
        self.error = None;
        match self
            .connection
            .as_ref()
            .ok_or_else(|| "The local database is not connected.".into())
            .and_then(|c| c.send(request))
        {
            Ok(()) => self.pending = Some(pending),
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }

    fn go(&mut self, route: &str, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        if self.route != route {
            self.skills.clear_search(cx);
            if route == "/" {
                self.hero_tab = 0;
            }
        }
        self.route = route.into();
        self.scroll = gpui::ScrollHandle::new();
        self.focus_cue = None;
        self.stats_cursor = Default::default();
        if route == "/combat"
            && let Some(p) = &self.player
        {
            self.world_map.enter(p);
        }
        self.send(
            Request::Game(Command::Visit {
                route: route.into(),
            }),
            Pending::Stay,
            cx,
        );
    }
    fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        if let Some(modal) = self.modal.take() {
            if matches!(modal, Modal::Recap) {
                self.send(Request::DismissRecap, Pending::Stay, cx);
            }
        } else if self.screen != Screen::Game {
            self.screen = Screen::Title;
            self.draft = None;
            self.error = None;
        }
        cx.notify();
    }
}

impl Render for GameShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = DisplayPrefs::get(cx);
        let scale = if self.screen == Screen::Game {
            prefs.text.scale()
        } else {
            1.
        };
        window.set_rem_size(px(16. * scale));
        self.narrow = window.viewport_size().width <= px(900. * scale);
        self.compact_content = window.viewport_size().width <= px(1100. * scale);
        if self.modal.is_none() && !self.focus.contains_focused(window, cx) {
            // An invoked control can disappear (e.g. Stop activity). Recover
            // the shell's shortcuts and tab order without stealing valid focus.
            let focus = self.focus.clone();
            window.on_next_frame(move |window, cx| {
                if !focus.contains_focused(window, cx) {
                    window.focus(&focus, cx);
                }
            });
        }
        if self.screen == Screen::Game
            && self.modal.is_none()
            && self.route == "/tavern"
            && self.table_is_animating()
        {
            window.request_animation_frame();
        }
        with_palette(prefs, window.appearance(), || {
            let body = if let Some(modal) = self.modal.clone() {
                self.modal_view(modal, window, cx)
            } else {
                match self.screen {
                    Screen::Title => self.title(cx),
                    Screen::Slots(create) => self.slots_view(create, cx),
                    Screen::Creator => self.creator(cx),
                    Screen::Game => self.game(cx),
                }
            };
            div()
                .track_focus(&self.focus)
                .key_context(if self.screen == Screen::Game && self.modal.is_none() {
                    "Adventure"
                } else {
                    "GameShell"
                })
                .on_action(cx.listener(Self::shortcut))
                .on_action(cx.listener(|ui, _: &NextControl, window, cx| {
                    window.focus_next(cx);
                    ui.reveal_creator_focus(window, cx);
                }))
                .on_action(cx.listener(|ui, _: &PreviousControl, window, cx| {
                    window.focus_prev(cx);
                    ui.reveal_creator_focus(window, cx);
                }))
                .on_action(cx.listener(|shell, _: &Cancel, window, cx| {
                    let search_open = matches!(shell.modal, Some(Modal::Search));
                    shell.cancel(cx);
                    if search_open && shell.modal.is_none() {
                        window.focus(&shell.focus, cx);
                    }
                }))
                .on_action(
                    cx.listener(|shell, _: &GlobalSearch, window, cx| {
                        shell.open_search(window, cx)
                    }),
                )
                .size_full()
                .relative()
                .flex()
                .flex_col()
                .font_family(body_font())
                .bg(rgb(BACKGROUND))
                .text_color(rgb(INK))
                .children(self.error.as_ref().map(|e| {
                    div()
                        .id("game-error")
                        .role(Role::Alert)
                        .px_4()
                        .py_2()
                        .bg(rgb(0x512937))
                        .text_color(rgb(0xffd6db))
                        .child(e.clone())
                }))
                .child(body)
                .children(self.alert_overlay(cx))
        })
    }
}

fn button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    enabled: bool,
    selected: bool,
    run: impl Fn(&mut GameShell, &mut Window, &mut Context<GameShell>) + 'static,
) -> Stateful<Div> {
    let title = title.into();
    let control = div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(title.clone())
        .flex()
        .items_center()
        .justify_center()
        .px_3()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(if selected { GOLD } else { BORDER }))
        .bg(rgb(if selected { HIGHLIGHT } else { PANEL }))
        .text_color(rgb(if enabled {
            if selected { GOLD } else { INK }
        } else {
            MUTED
        }))
        .children((!title.is_empty()).then_some(title));
    if !enabled {
        return control;
    }
    control
        .tab_index(0)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(PANEL_HOVER)))
        .focus_visible(|s| s.border_color(rgb(GOLD)).bg(rgb(PANEL_HOVER)))
        .on_click(cx.listener(move |ui, _, window, cx| run(ui, window, cx)))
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
fn theme_choices(cx: &Context<GameShell>) -> Div {
    let active = DisplayPrefs::get(cx).theme;
    row().children(
        [
            (ThemeMode::System, "System"),
            (ThemeMode::Dark, "Dark"),
            (ThemeMode::Light, "Light"),
        ]
        .into_iter()
        .map(|(mode, name)| {
            button(
                cx,
                format!("theme-{name}"),
                name,
                true,
                mode == active,
                move |ui, _, cx| {
                    ui.change_display(cx, |prefs| prefs.theme = mode);
                },
            )
        }),
    )
}
impl GameShell {
    fn change_display(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut DisplayPrefs)) {
        let mut prefs = DisplayPrefs::get(cx);
        change(&mut prefs);
        if let Err(err) = prefs.save() {
            self.error = Some(format!("Could not save the display preference: {err}"));
        }
        cx.set_global(prefs);
        cx.notify();
    }
}
fn heading(title: impl Into<SharedString>) -> Stateful<Div> {
    let title = title.into();
    div()
        .id(SharedString::from(format!("heading:{title}")))
        .role(Role::Heading)
        .text_xl()
        .font_family(display_font())
        .text_color(rgb(GOLD))
        .child(title)
}
fn label(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(rgb(MUTED)).child(text.into())
}
fn icon(id: &str, color: u32, size: f32) -> impl IntoElement {
    svg()
        .path(format!("icons/{id}.svg"))
        .size(px(size))
        .flex_shrink_0()
        .text_color(rgb(color))
}
fn row() -> Div {
    div().flex().items_center().gap_2().flex_wrap()
}
fn column() -> Div {
    div().flex().flex_col().gap_3()
}
fn color(hex: &str) -> u32 {
    u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(GOLD)
}

struct UiDraw;
impl crabgame_engine::Draw for UiDraw {
    fn unit(&mut self) -> f64 {
        rand::random::<f64>()
    }
}

#[cfg(test)]
mod tests {
    use crate::assets::GameAssets;
    use crabgame_engine::catalog::DATA;
    use gpui::AssetSource;

    #[test]
    fn catalog_icons_needed_for_new_game_are_embedded() -> gpui::Result<()> {
        let assets = GameAssets::new()?;
        for id in DATA
            .avatars
            .iter()
            .chain(DATA.skills.iter().map(|s| &s.icon))
            .chain(
                DATA.roles
                    .iter()
                    .chain(&DATA.races)
                    .chain(&DATA.origins)
                    .chain(&DATA.difficulties)
                    .map(|s| &s.icon),
            )
        {
            assert!(
                assets.load(&format!("icons/{id}.svg"))?.is_some(),
                "Missing icon: {id}"
            );
        }
        Ok(())
    }
}
