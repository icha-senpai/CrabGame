use super::wayfinding::AnchorKind;
use super::*;
use crate::assets::CROWN_IMAGE;
use crabgame_engine::{
    Activity, FightKind,
    catalog::{DATA, Objective},
    estate::EstateCommand,
};
use gpui::{img, relative, rems};

pub(super) const SECTIONS: &[(&str, &[(&str, &str, &str)])] = &[
    (
        "Hero",
        &[
            ("Hero", "/", "wizard-face"),
            ("Inventory", "/inventory", "knapsack"),
            ("Pets", "/pets", "paw-print"),
            ("Routines", "/routines", "gears"),
        ],
    ),
    (
        "Adventure",
        &[
            ("World map", "/combat", "crossed-swords"),
            ("Slayer", "/slayer", "death-skull"),
            ("Endless Tower", "/tower", "stone-tower"),
            ("Weekly boss", "/weekly", "crowned-skull"),
            ("Compendium", "/bestiary", "open-book"),
            ("Omens", "/omens", "crystal-ball"),
        ],
    ),
    (
        "Progress",
        &[
            ("Journal", "/journal", "quill-ink"),
            ("Crown", "/crown", "crown"),
            ("Quests", "/quests", "scroll-unfurled"),
            ("Achievements", "/achievements", "trophy-cup"),
            ("Ascension", "/ascension", "ankh"),
            ("Statistics", "/stats", "histogram"),
        ],
    ),
    (
        "Town",
        &[
            ("Festival", "/festival", "laurel-crown"),
            ("Tavern", "/tavern", "beer-horn"),
            ("Guilds", "/guilds", "swords-emblem"),
            ("Housing", "/home", "family-house"),
            ("Forge", "/forge", "anvil-impact"),
            ("Church", "/church", "church"),
            ("Shop", "/shop", "shop"),
        ],
    ),
];

impl GameShell {
    pub(super) fn game(&self, cx: &Context<Self>) -> Div {
        let Some(p) = &self.player else {
            return column().child(label("Reading save…"));
        };
        let route = self.route.as_str();
        let body = if let Some(id) = route.strip_prefix("/skill/") {
            self.skill(p, id, cx)
        } else if let Some(id) = route
            .strip_prefix("/combat/")
            .or_else(|| route.strip_prefix("/region/"))
        {
            self.region(p, id, cx)
        } else {
            match route {
                "/inventory" => self.inventory(p, cx),
                "/combat" => self.world(p, cx),
                "/slayer" => self.slayer_view(p, cx),
                "/tower" => self.tower_view(p, cx),
                "/weekly" => self.weekly_view(p, cx),
                "/forge" => self.forge_view(p, cx),
                "/omens" => self.omens_view(p, cx),
                "/routines" => self.routines_view(p, cx),
                "/festival" => self.festival_view(p, cx),
                "/guilds" => self.guild_view(p, cx),
                "/ascension" => self.aether_view(p, cx),
                "/quests" => self.quests(p, cx),
                "/journal" => self.journal_view(p, cx),
                "/achievements" => self.achievement_view(p),
                "/crown" => self.crown_view(p, cx),
                "/bestiary" => self.compendium_view(p, cx),
                "/stats" => self.statistics_view(p, cx),
                "/settings" => self.settings_view(p, cx),
                "/tavern" => self.tavern_view(p, cx),
                "/shop" => self.shop_view(p, cx),
                "/pets" => self.pets_view(p, cx),
                "/home" => self.home_view(p, cx),
                "/church" => self.church_view(p, cx),
                _ => self.hero(p, cx),
            }
        };
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .children((!self.narrow).then(|| self.sidebar(p, cx)))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap_0()
                    .child(
                        row()
                            .flex_shrink_0()
                            .justify_between()
                            .px_5()
                            .py_3()
                            .bg(rgb(INSET))
                            .border_b_1()
                            .border_color(rgb(BORDER))
                            .child(
                                div()
                                    .text_size(rems(1.25))
                                    .font_family(display_font())
                                    .child(screen_name(route)),
                            )
                            .child(
                                row()
                                    .child(
                                        chip()
                                            .child(icon("glass-heart", 0xe0554b, 18.))
                                            .child(
                                                div()
                                                    .w(px(54.))
                                                    .child(meter(p.hp / p.max_hp(), 0xe0554b)),
                                            )
                                            .child(label(format!("{:.0}/{:.0}", p.hp, p.max_hp()))),
                                    )
                                    .children((!self.narrow).then(|| {
                                        chip()
                                            .child(icon("crossed-swords", GOLD, 16.))
                                            .child(label(p.combat_level().to_string()))
                                    }))
                                    .children((!self.narrow).then(|| {
                                        chip()
                                            .child(icon("laurels-trophy", GOLD, 16.))
                                            .child(label(p.total_level().to_string()))
                                    }))
                                    .child(label(format!("Lv. {}", p.hero_level()))),
                            )
                            .child(
                                row()
                                    .children(p.calendar.weather_name().map(|weather| {
                                        label(format!("{weather} · {}", p.calendar.season()))
                                    }))
                                    .child(
                                        chip()
                                            .child(icon("two-coins", GOLD, 19.))
                                            .child(format!("{:.0} gold", p.gold)),
                                    )
                                    .child(nav(
                                        cx,
                                        "hero-menu-link",
                                        p.titled_name().into_owned(),
                                        "/",
                                        route == "/",
                                    ))
                                    .children(p.tutorial.done.then(|| self.tracking_control(p, cx)))
                                    .child(
                                        button(
                                            cx,
                                            "search-open",
                                            "Search",
                                            self.pending.is_none(),
                                            false,
                                            |ui, window, cx| {
                                                ui.open_search(window, cx);
                                            },
                                        )
                                        .aria_description("Ctrl+K"),
                                    )
                                    .child(nav(
                                        cx,
                                        "top-settings",
                                        "Settings",
                                        "/settings",
                                        route == "/settings",
                                    )),
                            ),
                    )
                    .children(p.tutorial_hint().map(|hint| {
                        let route = match p.tutorial.step {
                            0 => Some("/skill/mining"),
                            3 => Some("/skill/smithing"),
                            5 => Some("/inventory"),
                            6 => Some("/combat"),
                            9 => Some("/"),
                            10 => Some("/quests"),
                            11 => Some("/tavern"),
                            12 => Some("/journal"),
                            13 => Some("/guilds"),
                            14 => Some("/skill/farming"),
                            15 => Some("/bestiary"),
                            _ => None,
                        };
                        row()
                            .flex_shrink_0()
                            .px_4()
                            .py_2()
                            .bg(rgb(HIGHLIGHT))
                            .child(icon("open-book", GOLD, 20.))
                            .child(div().child(format!("Tutorial · {hint}")))
                            .children(
                                p.tutorial_progress()
                                    .map(|(n, goal)| label(format!("{n}/{goal}"))),
                            )
                            .children(
                                route.map(|path| nav(cx, "tutorial-target", hint, path, false)),
                            )
                            .child(game_button(
                                cx,
                                "tutorial-skip",
                                "Skip tutorial",
                                true,
                                false,
                                Command::SkipTutorial,
                            ))
                    }))
                    .child(
                        div()
                            .id("game-screen")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .p(if self.narrow { px(16.) } else { px(28.) })
                            .child(body),
                    )
                    .children(
                        (p.activity.is_some() || !p.queue.is_empty()).then(|| self.dock(p, cx)),
                    ),
            );
        column()
            .gap_0()
            .flex_1()
            .min_h_0()
            .child(body)
            .children(self.narrow.then(|| self.bottom_nav(p, cx)))
    }

    fn sidebar(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .w(px(272.))
            .flex_shrink_0()
            .gap_0()
            .bg(rgb(INSET))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                row().p_4().child(img(CROWN_IMAGE).size(px(44.))).child(
                    column()
                        .gap_0()
                        .child(
                            div()
                                .text_xl()
                                .font_family(display_font())
                                .text_color(rgb(GOLD))
                                .child("Aetheria"),
                        )
                        .child(label("I D L E   R E A L M S").text_xs()),
                ),
            )
            .child(
                div()
                    .id("game-navigation")
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .child(self.navigation_sections(p, cx)),
            )
    }

    fn navigation_sections(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .gap_4()
            .children(SECTIONS.iter().map(|(group, entries)| {
                let folded = self.folded.contains(*group)
                    && !entries.iter().any(|(_, path, _)| self.on_route(path));
                column()
                    .gap_1()
                    .child(nav_group(cx, group, folded))
                    .children(
                        entries
                            .iter()
                            .filter(|(_, path, _)| {
                                !folded
                                    && p.screen_open(path)
                                    && (*path != "/crown" || !p.crown.found.is_empty())
                            })
                            .map(|(name, path, glyph)| {
                                let badge = match *path {
                                    "/" => p.attribute_points() + p.talent_points(),
                                    "/quests" => {
                                        DATA.quests.iter().filter(|q| p.quest_ready(q)).count()
                                            as u32
                                            + p.tasks
                                                .daily
                                                .iter()
                                                .chain(&p.tasks.weekly)
                                                .filter(|t| {
                                                    !t.claimed && p.task_progress(t) >= t.target
                                                })
                                                .count()
                                                as u32
                                    }
                                    "/weekly" => {
                                        DATA.weekly
                                            .milestones
                                            .iter()
                                            .enumerate()
                                            .filter(|(i, _)| {
                                                !p.weekly.claimed.contains(i)
                                                    && p.weekly_milestone_reached(*i)
                                            })
                                            .count() as u32
                                    }
                                    "/festival" => p.festival_claimable() as u32,
                                    "/journal" => p.journal_unread() as u32,
                                    "/bestiary" => p.compendium_claimable() as u32,
                                    "/slayer" => {
                                        p.slayer.task.as_ref().map_or(0, |t| t.left as u32)
                                    }
                                    "/tavern" => {
                                        p.tavern
                                            .orders
                                            .iter()
                                            .filter(|o| !o.done && p.qty(&o.item) >= o.qty)
                                            .count() as u32
                                            + p.tavern
                                                .patrons
                                                .iter()
                                                .filter(|g| {
                                                    g.until > p.calendar.at as f64
                                                        && p.qty(&g.item) >= g.qty
                                                })
                                                .count()
                                                as u32
                                    }
                                    _ => 0,
                                };
                                let glyph = if *path == "/" { p.portrait().0 } else { glyph };
                                nav_row(
                                    cx,
                                    name,
                                    path,
                                    glyph,
                                    GOLD,
                                    self.on_route(path),
                                    badge,
                                    false,
                                )
                            }),
                    )
            }))
            .children(
                [
                    ("Gathering", "gathering"),
                    ("Artisan", "artisan"),
                    ("Support", "support"),
                    ("Combat skills", "combat"),
                ]
                .into_iter()
                .map(|(group, cat)| {
                    let folded = self.folded.contains(group)
                        && !self
                            .route
                            .strip_prefix("/skill/")
                            .and_then(|id| DATA.skill(id))
                            .is_some_and(|s| s.cat == cat);
                    column()
                        .gap_1()
                        .child(nav_group(cx, group, folded))
                        .children(
                            DATA.skills
                                .iter()
                                .filter(|s| s.cat == cat && !folded)
                                .map(|s| {
                                    let path = format!("/skill/{}", s.id);
                                    nav_row(
                                        cx,
                                        &s.name,
                                        &path,
                                        &s.icon,
                                        color(&s.color),
                                        self.route == path,
                                        p.level(&s.id),
                                        false,
                                    )
                                }),
                        )
                }),
            )
            .child(nav_row(
                cx,
                "Settings",
                "/settings",
                "gears",
                GOLD,
                self.route == "/settings",
                0,
                false,
            ))
    }
    fn on_route(&self, path: &str) -> bool {
        self.route == path
            || (path == "/combat"
                && (self.route.starts_with("/combat/") || self.route.starts_with("/region/")))
    }
    pub(super) fn more_view(&self, cx: &Context<Self>) -> Div {
        let Some(p) = &self.player else {
            return column();
        };
        column()
            .flex_1()
            .min_h_0()
            .p_4()
            .child(row().justify_between().child(heading("More")).child(button(
                cx,
                "more-close",
                "Close",
                true,
                false,
                |ui, _, cx| ui.cancel(cx),
            )))
            .child(
                div()
                    .id("more-scroll")
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .child(self.navigation_sections(p, cx)),
            )
    }
    fn bottom_nav(&self, p: &Player, cx: &Context<Self>) -> Div {
        let skill = self
            .route
            .strip_prefix("/skill/")
            .or_else(|| match &p.activity {
                Some(Activity::Skill(a)) => Some(a.skill.as_str()),
                _ => None,
            })
            .unwrap_or("mining");
        let skill_path = format!("/skill/{skill}");
        row()
            .flex_shrink_0()
            .flex_nowrap()
            .justify_between()
            .p_1()
            .bg(rgb(INSET))
            .border_t_1()
            .border_color(rgb(BORDER))
            .children(
                [
                    ("Hero", "/", p.portrait().0),
                    (
                        "Skills",
                        skill_path.as_str(),
                        DATA.skill(skill).map_or("mining", |s| &s.icon),
                    ),
                    ("World map", "/combat", "crossed-swords"),
                    ("Inventory", "/inventory", "knapsack"),
                    ("Quests", "/quests", "scroll-unfurled"),
                ]
                .into_iter()
                .map(|(name, path, glyph)| {
                    nav_row(cx, name, path, glyph, GOLD, self.on_route(path), 0, true)
                }),
            )
            .child(
                button(cx, "more", "More", true, false, |ui, _, cx| {
                    ui.modal = Some(Modal::More);
                    cx.notify();
                })
                .flex_1(),
            )
    }

    fn hero(&self, p: &Player, cx: &Context<Self>) -> Div {
        let tabs = row()
            .gap_0()
            .bg(rgb(INSET))
            .border_b_1()
            .border_color(rgb(BORDER))
            .children(
                ["Overview", "Attributes", "Talents"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, title)| {
                        let points = match i {
                            1 => p.attribute_points(),
                            2 => p.talent_points(),
                            _ => 0,
                        };
                        button(
                            cx,
                            format!("hero-tab-{i}"),
                            if points == 0 {
                                title.into()
                            } else {
                                format!("{title} · {points}")
                            },
                            true,
                            self.hero_tab == i,
                            move |ui, _, cx| {
                                ui.hero_tab = i;
                                ui.scroll = gpui::ScrollHandle::new();
                                cx.notify();
                            },
                        )
                        .role(Role::Tab)
                        .aria_label(title)
                    }),
            );
        if self.hero_tab == 1 {
            return column()
                .child(tabs)
                .child(super::hero_view::attributes(p, cx));
        }
        if self.hero_tab == 2 {
            return column().child(tabs).child(super::hero_view::talents(p, cx));
        }
        let (progress, _) = p.hero_level_progress();
        let (avatar, tint) = p.portrait();
        let portrait = panel()
            .child(
                column()
                    .items_center()
                    .child(
                        div()
                            .size(px(96.))
                            .flex()
                            .justify_center()
                            .items_center()
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(GOLD))
                            .bg(rgb(color(tint)))
                            .child(icon(avatar, 0xf4eadc, 58.)),
                    )
                    .child(
                        div()
                            .font_family(display_font())
                            .text_2xl()
                            .child(p.profile.name.clone()),
                    )
                    .children(
                        p.equipped_cosmetic(crabgame_engine::appearance::Kind::Title)
                            .and_then(|id| crabgame_engine::appearance::Kind::Title.find(id))
                            .map(|title| {
                                label(title.label().into_owned())
                                    .text_color(rgb(GOLD))
                                    .font_family(display_font())
                            }),
                    )
                    .child(
                        row()
                            .justify_center()
                            .child(self.open_appearance(
                                cx,
                                "hero-appearance",
                                "Edit appearance",
                                crabgame_engine::appearance::Kind::Title,
                            ))
                            .child(super::hero_card::open_button(cx)),
                    )
                    .child(row().justify_center().children(
                        [p.role(), p.race(), p.difficulty()].map(|choice| {
                            let tint = color(&choice.color);
                            chip()
                                .child(icon(&choice.icon, tint, 13.))
                                .child(label(choice.name.clone()).text_color(rgb(tint)))
                        }),
                    )),
            )
            .child(
                row()
                    .justify_between()
                    .child(label(format!("Hero level {}", p.hero_level())))
                    .child(label(format!("{:.0}%", progress * 100.))),
            )
            .child(meter(progress, GOLD))
            .child(
                row()
                    .justify_between()
                    .child(label("Hitpoints"))
                    .child(label(format!("{:.0} / {:.0}", p.hp, p.max_hp()))),
            )
            .child(meter(p.hp / p.max_hp(), 0x62c17e))
            .child(
                label(format!(
                    "Combat {} · Total level {}",
                    p.combat_level(),
                    p.total_level()
                ))
                .text_center(),
            )
            .child(heading("Equipment"))
            .child(super::hero_view::gear(p, cx, false))
            .child(heading("Tools"))
            .child(super::hero_view::gear(p, cx, true));
        let skills = column()
            .flex_1()
            .min_w(px(285.))
            .children(super::hero_view::active_effects(p))
            .child(heading("Skills"))
            .child(row().gap_2().children(DATA.skills.iter().map(|skill| {
                let route = format!("/skill/{}", skill.id);
                let level = p.level(&skill.id) as usize;
                let xp = p.skill_xp[&skill.id];
                let pct = if level >= 99 {
                    1.
                } else {
                    (xp - DATA.xp[level]) / (DATA.xp[level + 1] - DATA.xp[level])
                };
                let tint = color(&skill.color);
                nav(cx, format!("hero-{}", skill.id), "", &route, false)
                    .role(Role::Link)
                    .aria_label(skill.name.clone())
                    .w(px(200.))
                    .flex_grow(1.)
                    .p_3()
                    .child(
                        row()
                            .flex_nowrap()
                            .w_full()
                            .child(
                                div()
                                    .size(px(44.))
                                    .rounded_lg()
                                    .bg(rgb(INSET))
                                    .border_1()
                                    .border_color(rgb(BORDER))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon(&skill.icon, tint, 26.)),
                            )
                            .child(
                                column()
                                    .flex_1()
                                    .gap_1()
                                    .child(
                                        row()
                                            .justify_between()
                                            .flex_nowrap()
                                            .child(div().text_sm().child(skill.name.clone()))
                                            .child(label(level.to_string()).text_color(rgb(GOLD))),
                                    )
                                    .child(meter(pct, tint))
                                    .children((p.prestige_rank(&skill.id) > 0).then(|| {
                                        label(format!("Prestige {}", p.prestige_rank(&skill.id)))
                                    })),
                            ),
                    )
            })))
            .child(super::hero_view::chronicle(p));
        let summary = column()
            .w(px(360.))
            .max_w_full()
            .flex_shrink_0()
            .child(portrait)
            .child(super::hero_view::combat_stats(p))
            .child(super::hero_view::gear_bonuses(p));
        column().child(tabs).child(if self.compact_content {
            column().child(summary.w_full()).child(skills.min_w_0())
        } else {
            row().gap_4().items_start().child(summary).child(skills)
        })
    }

    fn skill(&self, p: &Player, id: &str, cx: &Context<Self>) -> Div {
        let Some(skill) = DATA.skill(id) else {
            return column().child(label("No such skill."));
        };
        let xp = p.skill_xp[&skill.id];
        let l = p.level(id) as usize;
        let pct = if l == 99 {
            1.
        } else {
            (xp - DATA.xp[l]) / (DATA.xp[l + 1] - DATA.xp[l])
        };
        let header = panel()
            .child(
                row()
                    .child(icon(&skill.icon, color(&skill.color), 36.))
                    .child(heading(skill.name.clone())),
            )
            .child(label(format!("Level {l} · {xp:.2} XP · Prestige {}", p.prestige_rank(id))))
            .child(meter(pct, color(&skill.color)))
            .children((l == 99 && p.prestige_rank(id) < DATA.prestige.max).then(|| {
                button(cx, "prestige-skill", "Prestige", true, false, move |ui, _, cx| {
                    ui.confirm_town(format!("Prestige {}?", skill.name),
                        "This resets the skill's XP and grants its next prestige rank. Mastery and inventory are kept.".into(),
                        Command::Estate { order: EstateCommand::Prestige { skill: skill.id.clone() } }, cx);
                })
            }));
        if id == "farming" {
            return column().child(header).child(self.farm_view(p, cx));
        }
        if id == "fishing" {
            return column().child(header).child(self.fishing_view(p, cx));
        }
        if skill.cat == "combat" {
            let slayer = id == "slayer";
            return column().child(header).child(
                panel()
                    .child(heading(format!("How to train {}", skill.name)))
                    .child(label(if slayer {
                        "Complete Slayer contracts and hunt their assigned creatures."
                    } else {
                        "Fight creatures and choose a stance that trains this skill."
                    }))
                    .child(nav(
                        cx,
                        "skill-combat-link",
                        if slayer {
                            "Go to Slayer"
                        } else {
                            "Go to combat"
                        },
                        if slayer { "/slayer" } else { "/combat" },
                        false,
                    )),
            );
        }
        column()
            .child(header)
            .children((id == "prayer").then(|| self.prayer_controls(p, cx)))
            .children((id == "agility").then(|| self.grace_controls(p, cx)))
            .children((id == "thieving").then(|| self.thief_view(p, cx)))
            .child(self.skill_browser(p, id, cx))
    }

    fn region(&self, p: &Player, id: &str, cx: &Context<Self>) -> Div {
        let Some(a) = DATA.areas.iter().find(|a| a.id == id) else {
            return self.world(p, cx);
        };
        let locked = a.req_quest.as_deref().is_some_and(|q| !p.quest_done(q));
        column()
            .child(nav(cx, "map-back", "Back to world map", "/combat", false))
            .child(
                panel()
                    .child(heading(a.name.clone()))
                    .child(label(a.desc.clone()))
                    .children(locked.then(|| label("This region requires a quest.")))
                    .children((!locked).then(|| super::arena_view::region_threat(p, &a.id, true))),
            )
            .children(match &p.activity {
                Some(Activity::Combat(f))
                    if matches!(
                        f.kind,
                        FightKind::Area | FightKind::Boss | FightKind::Dungeon
                    ) && (DATA.area_of(&f.target).is_some_and(|area| area.id == a.id)
                        || DATA.echoes.bosses.iter().any(|e| {
                            e.monster.id == f.target && a.bosses.contains(&e.echo_of)
                        })) =>
                {
                    self.encounter_arena(p, f.kind)
                }
                _ => None,
            })
            .children(
                (!locked && self.prep_tab != Some(super::prep_view::COMPANY_TAB))
                    .then(|| self.region_company(p, cx)),
            )
            .child(self.encounter_preparation(p, cx))
            .child(
                panel()
                    .child(label("Combat stance"))
                    .child(row().children(DATA.styles.iter().map(|s| {
                        game_button(
                            cx,
                            format!("stance-{}", s.id),
                            s.name.clone(),
                            true,
                            p.style == s.id,
                            Command::SetStance { id: s.id.clone() },
                        )
                    })))
                    .children(
                        DATA.styles
                            .iter()
                            .any(|s| s.id == p.style && s.r#type == "magic")
                            .then(|| {
                                row().children(DATA.spells.iter().map(|s| {
                                    game_button(
                                        cx,
                                        format!("spell-{}", s.id),
                                        s.name.clone(),
                                        p.level("magic") >= s.lvl,
                                        p.spell == s.id,
                                        Command::SetSpell { id: s.id.clone() },
                                    )
                                }))
                            }),
                    ),
            )
            .child(
                row()
                    .items_start()
                    .children(a.monsters.iter().map(|m| {
                        encounter(
                            self,
                            p,
                            &m.id,
                            &m.name,
                            &m.icon,
                            FightKind::Area,
                            !locked && p.level("slayer") >= m.slayer.unwrap_or(1),
                            format!("{:.0} HP · {:.1}s attack", m.hp, m.speed),
                            cx,
                        )
                    }))
                    .children(a.bosses.iter().filter_map(|id| DATA.monster(id)).map(|m| {
                        encounter(
                            self,
                            p,
                            &m.id,
                            &m.name,
                            &m.icon,
                            FightKind::Boss,
                            m.req_quest.as_deref().is_none_or(|q| p.quest_done(q)),
                            format!("World boss · {:.0} HP", m.hp),
                            cx,
                        )
                    }))
                    .children(
                        DATA.echoes
                            .bosses
                            .iter()
                            .filter(|e| p.echoes_open() && a.bosses.contains(&e.echo_of))
                            .map(|e| {
                                let m = &e.monster;
                                encounter(
                                    self,
                                    p,
                                    &m.id,
                                    &m.name,
                                    &m.icon,
                                    FightKind::Boss,
                                    m.req_quest.as_deref().is_none_or(|q| p.quest_done(q)),
                                    format!(
                                        "Echo · Combat level {} · {:.0} HP · {}",
                                        e.rec_lvl,
                                        m.hp,
                                        if p.echoes.contains(&e.echo_of) {
                                            "First victory earned"
                                        } else {
                                            "First victory: lasting XP and gold bonus"
                                        }
                                    ),
                                    cx,
                                )
                            }),
                    )
                    .children(
                        a.dungeon
                            .as_ref()
                            .and_then(|id| DATA.dungeons.iter().find(|d| &d.id == id))
                            .map(|d| {
                                encounter(
                                    self,
                                    p,
                                    &d.id,
                                    &d.name,
                                    &d.icon,
                                    FightKind::Dungeon,
                                    d.req_quest.as_deref().is_none_or(|q| p.quest_done(q)),
                                    format!("Dungeon · {} rooms", d.rooms.len() + 1),
                                    cx,
                                )
                            }),
                    ),
            )
    }

    fn quests(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .child(self.daily_tasks_view(p, cx))
            .child(heading("Story quests"))
            .child(
                row().children(["Open", "Complete", "All"].into_iter().enumerate().map(
                    |(index, label)| {
                        button(
                            cx,
                            format!("quest-filter-{index}"),
                            label,
                            true,
                            index == self.quest_filter,
                            move |ui, _, cx| {
                                ui.quest_filter = index;
                                cx.notify();
                            },
                        )
                    },
                )),
            )
            .child(label(format!(
                "{} / {} complete",
                DATA.quests.iter().filter(|q| p.quest_done(&q.id)).count(),
                DATA.quests.len()
            )))
            .children(
                DATA.quests
                    .iter()
                    .filter(|q| match self.quest_filter {
                        0 => {
                            !p.quest_done(&q.id)
                                && (p.quests.contains_key(&q.id) || p.quest_available(q))
                        }
                        1 => p.quest_done(&q.id),
                        _ => true,
                    })
                    .map(|q| {
                        let done = p.quest_done(&q.id);
                        let active = p.quests.contains_key(&q.id);
                        let card = panel()
                            .child(
                                row()
                                    .child(icon(&q.icon, GOLD, 24.))
                                    .child(div().text_lg().child(q.name.clone()))
                                    .child(label(if done {
                                        "Complete"
                                    } else if active {
                                        "In progress"
                                    } else if p.quest_available(q) {
                                        "Available"
                                    } else {
                                        "Locked"
                                    })),
                            )
                            .child(label(format!("{} · {}", q.giver, q.desc)))
                            .children(q.obj.iter().map(|o| {
                                let (n, total) = p.objective(q, o);
                                let what = match o {
                                    Objective::Item { item, .. } => DATA.label(item).to_owned(),
                                    Objective::Kill { monster, .. } => DATA
                                        .monster(monster)
                                        .map_or(monster.as_str(), |m| &m.name)
                                        .to_owned(),
                                    Objective::Level { skill, .. } => DATA
                                        .skill(skill)
                                        .map_or(skill.as_str(), |s| &s.name)
                                        .to_owned(),
                                    Objective::Tower { .. } => "Tower floor".into(),
                                    Objective::Slayer { .. } => "Slayer tasks".into(),
                                    Objective::Stat { key, .. } | Objective::Reach { key, .. } => {
                                        key.clone()
                                    }
                                };
                                label(format!("{what} · {n}/{total}"))
                            }))
                            .children((!done).then(|| {
                                if active {
                                    game_button(
                                        cx,
                                        format!("finish-{}", q.id),
                                        "Claim reward",
                                        p.quest_ready(q),
                                        true,
                                        Command::CompleteQuest { id: q.id.clone() },
                                    )
                                } else {
                                    game_button(
                                        cx,
                                        format!("accept-{}", q.id),
                                        "Accept quest",
                                        p.quest_available(q),
                                        false,
                                        Command::AcceptQuest { id: q.id.clone() },
                                    )
                                }
                            }));
                        self.point_at(AnchorKind::Quest, &q.id, card)
                    }),
            )
    }

    fn dock(&self, p: &Player, cx: &Context<Self>) -> Div {
        let info = match &p.activity {
            Some(Activity::Skill(s)) => DATA
                .action(&s.skill, &s.action)
                .map(|a| (a.name.clone(), s.progress / p.action_time(a))),
            Some(Activity::Combat(f)) => p.fight_monster(f).map(|m| {
                let max = p.monster_max_hp(f, &m);
                (
                    if f.respawn > 0. {
                        format!("Waiting for next encounter · {} defeated", f.kills)
                    } else {
                        format!(
                            "{} · {:.0}/{max:.0} HP{}",
                            m.name,
                            f.monster_hp,
                            f.charge
                                .as_ref()
                                .map_or(String::new(), |a| format!(" · {}", a.id))
                        )
                    },
                    f.monster_hp / max,
                )
            }),
            None => None,
        };
        let bar =
            row()
                .child(icon("hourglass", GOLD, 20.))
                .child(
                    column()
                        .gap_1()
                        .flex_1()
                        .min_w_0()
                        .child(label(
                            info.as_ref()
                                .map_or("No active task", |(name, _)| name.as_str())
                                .to_owned(),
                        ))
                        .children(info.as_ref().map(|(_, fraction)| meter(*fraction, GOLD))),
                )
                .children(info.as_ref().map(|_| {
                    game_button(cx, "stop-task", "Stop activity", true, false, Command::Stop)
                }))
                .children((p.activity.is_none() && !p.queue.is_empty()).then(|| {
                    game_button(
                        cx,
                        "start-queue",
                        "Start queue",
                        true,
                        false,
                        Command::ResumeQueue,
                    )
                }))
                .child(button(
                    cx,
                    "queue-show",
                    format!("Queue ({})", p.queue.len()),
                    true,
                    false,
                    |ui, _, cx| {
                        ui.modal = Some(Modal::Queue);
                        cx.notify();
                    },
                ));
        column()
            .flex_shrink_0()
            .gap_2()
            .px_4()
            .py_2()
            .bg(rgb(INSET))
            .border_t_1()
            .border_color(rgb(BORDER))
            .child(bar)
            .children((!p.notice.is_empty()).then(|| label(p.notice.clone())))
    }

    pub(super) fn queue_view(&self, cx: &Context<Self>) -> Div {
        let Some(p) = &self.player else {
            return panel();
        };
        panel()
            .child(heading("Activity queue"))
            .child(
                row()
                    .child(button(
                        cx,
                        "queue-close",
                        "Close queue",
                        true,
                        false,
                        |ui, _, cx| ui.cancel(cx),
                    ))
                    .child(game_button(
                        cx,
                        "queue-clear",
                        "Clear waiting batches",
                        !p.queue.is_empty(),
                        false,
                        Command::ClearQueue,
                    )),
            )
            .children(p.queue.is_empty().then(|| label("No waiting batches.")))
            .child(
                div()
                    .id("queue-batches")
                    .max_h(px(330.))
                    .overflow_y_scroll()
                    .child(column().children(p.queue.iter().enumerate().map(|(i, q)| {
                        let title = DATA
                            .action(&q.skill, &q.action)
                            .map_or(q.action.as_str(), |a| &a.name);
                        let edit = |swap_with| Command::EditQueued {
                            index: i,
                            expected: q.clone(),
                            swap_with,
                        };
                        let up = i
                            .checked_sub(1)
                            .and_then(|j| p.queue.get(j).cloned().map(|other| (j, other)));
                        let down = p.queue.get(i + 1).cloned().map(|other| (i + 1, other));
                        row()
                            .child(label(format!("{title} ×{}", q.count)))
                            .children(up.map(|entry| {
                                game_button(
                                    cx,
                                    format!("queue-up-{i}"),
                                    format!("Move {title} up"),
                                    true,
                                    false,
                                    edit(Some(entry)),
                                )
                            }))
                            .children(down.map(|entry| {
                                game_button(
                                    cx,
                                    format!("queue-down-{i}"),
                                    format!("Move {title} down"),
                                    true,
                                    false,
                                    edit(Some(entry)),
                                )
                            }))
                            .child(game_button(
                                cx,
                                format!("queue-remove-{i}"),
                                format!("Remove {title}"),
                                true,
                                false,
                                edit(None),
                            ))
                    }))),
            )
    }
}

pub(super) fn nav(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    path: &str,
    current: bool,
) -> Stateful<Div> {
    let path = path.to_owned();
    button(cx, id, name, true, current, move |ui, _, cx| {
        ui.go(&path, cx)
    })
}
pub(super) fn game_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    enabled: bool,
    selected: bool,
    command: Command,
) -> Stateful<Div> {
    button(cx, id, name, enabled, selected, move |ui, _, cx| {
        ui.send(Request::Game(command.clone()), Pending::Stay, cx)
    })
}
fn nav_group(cx: &Context<GameShell>, group: &'static str, folded: bool) -> Stateful<Div> {
    button(
        cx,
        format!("nav-section-{group}"),
        format!(
            "{}     {}",
            group.to_uppercase(),
            if folded { "+" } else { "−" }
        ),
        true,
        false,
        move |ui, _, cx| {
            if !ui.folded.remove(group) {
                ui.folded.insert(group.into());
            }
            cx.notify();
        },
    )
    .justify_start()
    .border_color(rgb(INSET))
    .bg(rgb(INSET))
    .text_xs()
    .text_color(rgb(MUTED))
}

fn nav_row(
    cx: &Context<GameShell>,
    name: &str,
    path: &str,
    glyph: &str,
    tint: u32,
    current: bool,
    badge: u32,
    bottom: bool,
) -> Stateful<Div> {
    let destination = path.to_owned();
    let mut link = div()
        .id(SharedString::from(format!("nav:{path}")))
        .role(Role::Link)
        .aria_label(SharedString::from(name.to_owned()))
        .tab_index(0)
        .cursor_pointer()
        .flex()
        .items_center()
        .px_2()
        .py_1()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(rgb(if current { GOLD } else { INSET }))
        .bg(rgb(if current { HIGHLIGHT } else { INSET }))
        .hover(|s| s.bg(rgb(PANEL_HOVER)))
        .focus_visible(|s| s.border_color(rgb(GOLD)))
        .on_click(cx.listener(move |ui, _, _, cx| {
            if matches!(ui.modal, Some(Modal::More)) {
                ui.modal = None;
            }
            ui.go(&destination, cx);
        }));
    if bottom {
        link = link.flex_1().flex_col().justify_center().gap_0();
    }
    link.child(
        div()
            .size(px(28.))
            .flex()
            .justify_center()
            .items_center()
            .rounded_md()
            .bg(rgb(PANEL))
            .child(icon(glyph, tint, if bottom { 21. } else { 16. })),
    )
    .child(div().text_sm().child(name.to_owned()))
    .children((badge > 0).then(|| {
        div()
            .ml_auto()
            .text_xs()
            .text_color(rgb(GOLD))
            .child(badge.to_string())
    }))
}
pub(super) fn chip() -> Div {
    row()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_full()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
}
fn screen_name(route: &str) -> String {
    if let Some(skill) = route.strip_prefix("/skill/").and_then(|id| DATA.skill(id)) {
        return skill.name.clone();
    }
    if let Some(region) = route
        .strip_prefix("/combat/")
        .or_else(|| route.strip_prefix("/region/"))
        .and_then(|id| DATA.areas.iter().find(|a| a.id == id))
    {
        return region.name.clone();
    }
    SECTIONS
        .iter()
        .flat_map(|(_, links)| *links)
        .find(|(_, path, _)| *path == route)
        .map_or_else(
            || {
                if route == "/settings" {
                    "Settings".into()
                } else {
                    "Aetheria".into()
                }
            },
            |(name, ..)| (*name).into(),
        )
}

pub(super) fn meter(fraction: f64, tint: u32) -> Div {
    div()
        .w_full()
        .h(px(6.))
        .bg(rgb(BORDER))
        .rounded_full()
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(fraction.clamp(0., 1.) as f32))
                .bg(rgb(tint)),
        )
}

fn encounter(
    ui: &GameShell,
    p: &Player,
    id: &str,
    name: &str,
    glyph: &str,
    kind: FightKind,
    enabled: bool,
    details: String,
    cx: &Context<GameShell>,
) -> Div {
    let active =
        matches!(&p.activity, Some(Activity::Combat(f)) if f.kind == kind && f.target == id);
    let card = panel()
        .w(px(225.))
        .child(row().child(icon(glyph, GOLD, 27.)).child(name.to_owned()))
        .child(label(details))
        .child(
            game_button(
                cx,
                format!("fight-{id}"),
                if active { "Stop fight" } else { "Fight" },
                enabled,
                active,
                Command::StartCombat {
                    kind,
                    target: id.into(),
                },
            )
            .aria_label(if active {
                format!("Stop fight: {name}")
            } else {
                format!("Fight: {name}")
            }),
        );
    ui.point_at(AnchorKind::Encounter, id, card)
}
