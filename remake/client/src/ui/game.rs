use super::{estate_view::estate_button, *};
use crate::assets::CROWN_IMAGE;
use crabgame_engine::{
    Activity, FightKind,
    catalog::{DATA, Objective},
    estate::EstateCommand,
};
use gpui::{img, relative, rems};

const SECTIONS: &[(&str, &[(&str, &str, &str)])] = &[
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
            ("Weekly Boss", "/weekly", "crowned-skull"),
            ("Compendium", "/bestiary", "open-book"),
            ("Omens", "/omens", "crystal-ball"),
            ("Festival", "/festival", "campfire"),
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
            ("Tavern", "/tavern", "beer-horn"),
            ("Guilds", "/guilds", "swords-emblem"),
            ("Housing", "/home", "family-house"),
            ("Church", "/church", "church"),
            ("Forge", "/forge", "anvil-impact"),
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
                "/stats" => panel().child(heading("Statistics")).child(label(format!(
                    "{:.0}s played · {} actions · {} kills · {} deaths · {} dungeon clears",
                    p.stats.seconds,
                    p.stats.actions,
                    p.stats.kills,
                    p.stats.deaths,
                    p.stats.dungeons
                ))),
                "/settings" => panel()
                    .child(heading("Settings"))
                    .child(row().child(label("Theme")).child(theme_choices(cx)))
                    .child(game_button(
                        cx,
                        "auto-chain",
                        if p.auto_chain {
                            "Auto-chain: on"
                        } else {
                            "Auto-chain: off"
                        },
                        true,
                        p.auto_chain,
                        Command::SetAutoChain {
                            enabled: !p.auto_chain,
                        },
                    ))
                    .child(button(
                        cx,
                        "return-title",
                        "Save and return to title",
                        self.pending.is_none(),
                        false,
                        |ui, _, cx| ui.send(Request::Close, Pending::Title, cx),
                    )),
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
                                    .font_family(DISPLAY_FONT)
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
                                        p.profile.name.clone(),
                                        "/",
                                        route == "/",
                                    ))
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
                                .font_family(DISPLAY_FONT)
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
                                    "/journal" => p.unread_chapters() as u32,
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
                                let glyph = if *path == "/" {
                                    p.profile.avatar.as_str()
                                } else {
                                    glyph
                                };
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
                    ("Hero", "/", p.profile.avatar.as_str()),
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
                        button(
                            cx,
                            format!("hero-tab-{i}"),
                            title,
                            true,
                            self.hero_tab == i,
                            move |ui, _, cx| {
                                ui.hero_tab = i;
                                cx.notify();
                            },
                        )
                        .role(Role::Tab)
                    }),
            );
        if self.hero_tab == 1 {
            return column()
                .child(tabs)
                .child(heading(format!(
                    "Attributes · {} points available",
                    p.attribute_points()
                )))
                .child(
                    row()
                        .items_start()
                        .children(DATA.attributes.iter().map(|a| {
                            panel()
                                .w(px(205.))
                                .child(
                                    row()
                                        .child(icon(&a.icon, color(&a.color), 25.))
                                        .child(a.name.clone()),
                                )
                                .child(label(format!("{:.0} points", p.attribute(&a.id))))
                                .child(game_button(
                                    cx,
                                    format!("attr-{}", a.id),
                                    "Add point",
                                    p.attribute_points() > 0,
                                    false,
                                    Command::Allocate { id: a.id.clone() },
                                ))
                        })),
                );
        }
        if self.hero_tab == 2 {
            return column()
                .child(tabs)
                .child(heading(format!(
                    "Talents · {} points available",
                    p.talent_points()
                )))
                .child(
                    row().items_start().children(
                        DATA.talents
                            .iter()
                            .filter(|t| {
                                t.role.as_ref().is_none_or(|r| r == &p.profile.role)
                                    && t.race.as_ref().is_none_or(|r| r == &p.profile.race)
                            })
                            .map(|t| {
                                let rank = p.talents.get(&t.id).copied().unwrap_or(0);
                                panel()
                                    .w(px(208.))
                                    .child(t.name.clone())
                                    .child(label(format!(
                                        "{} · Lv {} · {rank}/{}",
                                        t.desc, t.lvl, t.max
                                    )))
                                    .child(game_button(
                                        cx,
                                        format!("talent-{}", t.id),
                                        "Learn",
                                        p.hero_level() >= t.lvl
                                            && rank < t.max
                                            && p.talent_points() > 0,
                                        rank > 0,
                                        Command::LearnTalent { id: t.id.clone() },
                                    ))
                            }),
                    ),
                );
        }
        let level = f64::from(p.hero_level());
        let from = (60. * (level - 1.).powf(2.5)).floor();
        let next = (60. * level.powf(2.5)).floor();
        let progress = if level >= 100. {
            1.
        } else {
            ((p.hero_xp - from) / (next - from)).clamp(0., 1.)
        };
        let portrait =
            panel()
                .w(px(332.))
                .flex_shrink_0()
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
                                .bg(rgb(color(&p.profile.tint)))
                                .child(icon(&p.profile.avatar, 0xf4eadc, 58.)),
                        )
                        .child(
                            div()
                                .font_family(DISPLAY_FONT)
                                .text_2xl()
                                .child(p.profile.name.clone()),
                        )
                        .child(
                            row().children(
                                [
                                    p.role().name.clone(),
                                    p.race().name.clone(),
                                    p.difficulty().name.clone(),
                                ]
                                .map(|s| chip().child(label(s))),
                            ),
                        ),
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
                .child(
                    row().gap_2().children(
                        [
                            "head", "cape", "amulet", "weapon", "body", "shield", "legs", "ammo",
                        ]
                        .into_iter()
                        .map(|slot| {
                            let item = p.equipment.get(slot).and_then(|id| DATA.item(id));
                            panel().w(px(142.)).p_2().gap_1().child(
                                row()
                                    .flex_nowrap()
                                    .child(icon(
                                        item.map_or("padlock", |it| &it.icon),
                                        if item.is_some() { GOLD } else { MUTED },
                                        23.,
                                    ))
                                    .child(
                                        column()
                                            .gap_0()
                                            .min_w_0()
                                            .child(label(slot.to_uppercase()).text_xs())
                                            .child(div().text_sm().child(
                                                item.map_or("Empty", |it| &it.name).to_owned(),
                                            )),
                                    ),
                            )
                        }),
                    ),
                )
                .child(nav(
                    cx,
                    "hero-inventory",
                    "Open inventory",
                    "/inventory",
                    false,
                ));
        let skills = column()
            .flex_1()
            .min_w(px(320.))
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
                panel().w(px(210.)).p_2().gap_2().child(
                    row()
                        .flex_nowrap()
                        .child(
                            div()
                                .size(px(38.))
                                .rounded_md()
                                .bg(rgb(INSET))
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
                                        .child(nav(
                                            cx,
                                            format!("hero-{}", skill.id),
                                            skill.name.clone(),
                                            &route,
                                            false,
                                        ))
                                        .child(label(level.to_string()).text_color(rgb(GOLD))),
                                )
                                .child(meter(pct, tint)),
                        ),
                )
            })))
            .child(
                row()
                    .child(nav(cx, "hero-journal", "Journal", "/journal", false))
                    .child(nav(cx, "hero-stats", "Statistics", "/stats", false)),
            );
        column()
            .child(tabs)
            .child(row().items_start().child(portrait).child(skills))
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
        column().child(header)
            .children((id == "prayer").then(|| self.prayer_controls(p, cx)))
            .children((id == "agility").then(|| self.grace_controls(p, cx)))
            .children((id == "thieving").then(|| self.thief_view(p, cx)))
            .child(row().items_start().children(DATA.actions.iter().filter(|a| a.skill == id).map(|a| {
            let active = matches!(&p.activity, Some(Activity::Skill(s)) if s.action == a.id && s.skill == a.skill);
            let available = p.can_start(a);
            let input = a.input.iter().map(|(id, n)| format!("{n} {}", DATA.label(id))).collect::<Vec<_>>().join(" + ");
            panel().w(px(210.)).gap_2().child(row().child(icon(&a.icon, color(&a.tint), 23.)).child(a.name.clone()))
                .child(label(format!("Level {} · {:.2}s · Mastery {}", a.lvl, p.action_time(a), p.mastery_level(id, &a.id))))
                .children((!input.is_empty()).then(|| label(input)))
                .child(game_button(cx, format!("start-{}", a.id), format!("{} {}", if active { "Stop" } else { "Start" }, a.name), available || active, active,
                    Command::StartSkill { skill: a.skill.clone(), action: a.id.clone() }))
                .child(game_button(cx, format!("queue-{}", a.id), "Queue ×5", available && !active, false,
                    Command::Enqueue { skill: a.skill.clone(), action: a.id.clone(), count: 5 }))
        })))
    }

    fn inventory(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .child(heading("Inventory"))
            .child(panel().child(label("Equipped")).child(row().children(
                p.equipment.iter().chain(&p.tools).map(|(slot, id)| {
                    game_button(
                        cx,
                        format!("gear-{slot}"),
                        format!("{} · Unequip", DATA.label(id)),
                        true,
                        false,
                        Command::Unequip {
                            slot: slot.clone(),
                            tool: p.tools.contains_key(slot),
                        },
                    )
                }),
            )))
            .child(
                row()
                    .items_start()
                    .children(p.inventory.iter().filter_map(|(id, n)| {
                        let item = DATA.item(id)?;
                        let locked = p.locked.contains(id);
                        let card = panel().w(px(195.)).gap_2().child(
                            row()
                                .child(icon(
                                    &item.icon,
                                    item.tint.as_deref().map_or(GOLD, color),
                                    23.,
                                ))
                                .child(format!("{} ×{n}", item.name)),
                        );
                        Some(
                            card.children((item.slot.is_some() || item.tool_type.is_some()).then(
                                || {
                                    game_button(
                                        cx,
                                        format!("equip-{id}"),
                                        "Equip",
                                        item.req.iter().all(|(sk, level)| p.level(sk) >= *level),
                                        false,
                                        Command::Equip { item: id.clone() },
                                    )
                                },
                            ))
                            .children((item.heal > 0).then(|| {
                                row()
                                    .child(game_button(
                                        cx,
                                        format!("food-{id}"),
                                        "Auto-eat",
                                        true,
                                        p.food.as_ref() == Some(id),
                                        Command::SelectFood { item: id.clone() },
                                    ))
                                    .child(game_button(
                                        cx,
                                        format!("eat-{id}"),
                                        "Eat",
                                        p.hp < p.max_hp(),
                                        false,
                                        Command::Eat { item: id.clone() },
                                    ))
                            }))
                            .children((item.r#type == "chest").then(|| {
                                row()
                                    .child(game_button(
                                        cx,
                                        format!("open-{id}"),
                                        "Open",
                                        true,
                                        false,
                                        Command::OpenChests {
                                            item: id.clone(),
                                            quantity: 1,
                                        },
                                    ))
                                    .child(game_button(
                                        cx,
                                        format!("open-all-{id}"),
                                        "Open all",
                                        *n > 1,
                                        false,
                                        Command::OpenChests {
                                            item: id.clone(),
                                            quantity: *n,
                                        },
                                    ))
                            }))
                            .children((item.r#type == "potion").then(|| {
                                row()
                                    .child(estate_button(
                                        cx,
                                        format!("drink-bag-{id}"),
                                        "Drink",
                                        true,
                                        false,
                                        EstateCommand::DrinkPotion { id: id.clone() },
                                    ))
                                    .children((!item.elixir).then(|| {
                                        estate_button(
                                            cx,
                                            format!("auto-potion-{id}"),
                                            "Auto-drink",
                                            true,
                                            p.estate.selected_potion.as_ref() == Some(id),
                                            EstateCommand::SelectPotion {
                                                id: (p.estate.selected_potion.as_ref() != Some(id))
                                                    .then(|| id.clone()),
                                            },
                                        )
                                    }))
                            }))
                            .child(button(
                                cx,
                                format!("sell-link-{id}"),
                                "Sell at shop",
                                !locked,
                                false,
                                {
                                    let id = id.clone();
                                    move |ui, _, cx| ui.open_sell(&id, cx)
                                },
                            ))
                            .child(game_button(
                                cx,
                                format!("lock-{id}"),
                                if locked { "Unlock" } else { "Lock" },
                                true,
                                locked,
                                Command::ToggleLock { item: id.clone() },
                            )),
                        )
                    })),
            )
    }

    fn world(&self, p: &Player, cx: &Context<Self>) -> Div {
        let region = |area: &crabgame_engine::catalog::Area| format!("/combat/{}", area.id);
        column()
            .child(heading("World map"))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(360.))
                    .bg(rgb(INSET))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .rounded_lg()
                    .children(DATA.areas.iter().map(|a| {
                        let path = region(a);
                        div()
                            .absolute()
                            .left(relative(a.x / 2250.))
                            .top(relative(a.y / 1380.))
                            .child(nav(
                                cx,
                                format!("map-{}", a.id),
                                a.name.clone(),
                                &path,
                                false,
                            ))
                    })),
            )
            .child(row().items_start().children(DATA.areas.iter().map(|a| {
                let path = region(a);
                let locked = a.req_quest.as_deref().is_some_and(|q| !p.quest_done(q));
                panel()
                    .w(px(205.))
                    .child(row().child(icon(&a.icon, GOLD, 24.)).child(a.name.clone()))
                    .child(label(if locked {
                        "Quest locked".into()
                    } else {
                        format!("Suggested level {}", a.rec_lvl)
                    }))
                    .child(nav(
                        cx,
                        format!("region-{}", a.id),
                        "View region",
                        &path,
                        false,
                    ))
            })))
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
                    .children(locked.then(|| label("This region requires a quest."))),
            )
            .child(self.encounter_preparation(p, cx))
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
                        panel()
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
                            }))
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
        let bar = row()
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
            }));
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
            .children((!p.queue.is_empty()).then(|| {
                row()
                    .child(label("Queue:"))
                    .children(p.queue.iter().enumerate().map(|(i, q)| {
                        game_button(
                            cx,
                            format!("remove-queue-{i}"),
                            format!(
                                "{} ×{} · Remove",
                                DATA.action(&q.skill, &q.action)
                                    .map_or(q.action.as_str(), |a| &a.name),
                                q.count
                            ),
                            true,
                            false,
                            Command::RemoveQueued { index: i },
                        )
                    }))
            }))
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
fn chip() -> Div {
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
    panel()
        .w(px(225.))
        .child(row().child(icon(glyph, GOLD, 27.)).child(name.to_owned()))
        .child(label(details))
        .child(game_button(
            cx,
            format!("fight-{id}"),
            if active { "Stop fight" } else { "Fight" },
            enabled,
            active,
            Command::StartCombat {
                kind,
                target: id.into(),
            },
        ))
}
