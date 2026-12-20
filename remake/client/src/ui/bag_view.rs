use super::{
    estate_view::estate_button,
    game::game_button,
    wayfinding::{AnchorKind as A, Destination},
    *,
};
use crabgame_engine::{
    catalog::{DATA, Item, ItemSource, Mods},
    estate::EstateCommand,
};

pub(super) struct BagUi {
    grid: StockGrid,
    selected: Option<String>,
    quantity: Entity<NameInput>,
    all_sources: bool,
}

impl BagUi {
    pub fn new(cx: &mut Context<GameShell>) -> Self {
        let quantity =
            cx.new(|cx| NameInput::field("open-count", "Containers to open", "1", 4, cx));
        cx.observe(&quantity, |_, _, cx| cx.notify()).detach();
        Self {
            grid: StockGrid::new("bag-search", "Search inventory", cx),
            quantity,
            selected: None,
            all_sources: false,
        }
    }

    fn select(&mut self, id: &str, cx: &mut Context<GameShell>) {
        self.selected = Some(id.into());
        self.all_sources = false;
        self.quantity
            .update(cx, |input, cx| input.set("1".into(), cx));
    }

    pub fn reveal(&mut self, id: &str, cx: &mut Context<GameShell>) {
        self.grid.clear(cx);
        self.select(id, cx);
    }
}

pub(super) struct StockGrid {
    query: Entity<NameInput>,
    group: Option<&'static str>,
    category: Option<&'static str>,
}

impl StockGrid {
    pub fn new(id: &'static str, label: &'static str, cx: &mut Context<GameShell>) -> Self {
        let query = cx.new(|cx| NameInput::field(id, label, "Search items", 80, cx));
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        Self {
            query,
            group: None,
            category: None,
        }
    }

    pub fn clear(&mut self, cx: &mut Context<GameShell>) {
        self.group = None;
        self.category = None;
        self.query
            .update(cx, |input, cx| input.set(String::new(), cx));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StockMode {
    Bag,
    Sell,
}

impl StockMode {
    fn edit(self, shell: &mut GameShell) -> &mut StockGrid {
        match self {
            Self::Bag => &mut shell.bag.grid,
            Self::Sell => &mut shell.shop.sell_grid,
        }
    }

    fn select(self, shell: &mut GameShell, id: &str, cx: &mut Context<GameShell>) {
        match self {
            Self::Bag => {
                shell.bag.select(id, cx);
                shell.reveal_card(A::BagItem, id, cx);
            }
            Self::Sell => shell.select_sale(id, cx),
        }
    }

    fn includes(self, p: &Player, id: &str) -> bool {
        p.qty(id) > 0 && DATA.item(id).is_some() && (self == Self::Bag || !p.locked.contains(id))
    }
}

impl GameShell {
    pub(super) fn stock_grid(
        &self,
        p: &Player,
        mode: StockMode,
        market: &Mods,
        selected: Option<&str>,
        tools: impl FnOnce(&[String]) -> Div,
        cx: &Context<Self>,
    ) -> Div {
        let grid = match mode {
            StockMode::Bag => &self.bag.grid,
            StockMode::Sell => &self.shop.sell_grid,
        };
        let mut all: BTreeMap<&str, Vec<(&str, &Item, u64)>> = BTreeMap::new();
        for (id, &n) in &p.inventory {
            if mode.includes(p, id) {
                let key = DATA
                    .item_categories
                    .get(id)
                    .map_or("special", String::as_str);
                all.entry(key).or_default().push((id, &DATA.items[id], n));
            }
        }
        let total: usize = all.values().map(Vec::len).sum();
        let selected_category = grid.category;
        let q = grid.query.read(cx).text.trim().to_lowercase();
        let groups = row()
            .child(button(
                cx,
                "bag-all",
                format!("All ({total})"),
                true,
                grid.group.is_none(),
                move |ui, _, cx| {
                    mode.edit(ui).group = None;
                    mode.edit(ui).category = None;
                    cx.notify();
                },
            ))
            .children(DATA.bag_groups.iter().map(|g| {
                let n: usize = g
                    .categories
                    .iter()
                    .map(|cat| all.get(cat.id.as_str()).map_or(0, Vec::len))
                    .sum();
                button(
                    cx,
                    format!("bag-group-{}", g.id),
                    format!("{} ({n})", g.name),
                    n > 0,
                    grid.group == Some(g.id.as_str()),
                    move |ui, _, cx| {
                        mode.edit(ui).group = Some(&g.id);
                        mode.edit(ui).category = None;
                        cx.notify();
                    },
                )
                .child(icon(&g.icon, GOLD, 14.))
            }));
        let mut subcats = row();
        let mut sections = column();
        let mut visible = Vec::new();
        for g in DATA
            .bag_groups
            .iter()
            .filter(|g| grid.group.is_none_or(|id| id == g.id))
        {
            let populated = g
                .categories
                .iter()
                .filter(|cat| all.contains_key(cat.id.as_str()))
                .count();
            if grid.group.is_some() && (populated > 1 || selected_category.is_some()) {
                subcats = subcats.child(button(
                    cx,
                    "bag-all-cats",
                    "All categories",
                    true,
                    selected_category.is_none(),
                    move |ui, _, cx| {
                        mode.edit(ui).category = None;
                        cx.notify();
                    },
                ));
            }
            for cat in &g.categories {
                let Some(items) = all.get_mut(cat.id.as_str()) else {
                    continue;
                };
                if grid.group.is_some() && populated > 1 {
                    subcats = subcats.child(button(
                        cx,
                        format!("bag-cat-{}", cat.id),
                        format!("{} ({})", cat.name, items.len()),
                        true,
                        selected_category == Some(cat.id.as_str()),
                        move |ui, _, cx| {
                            let edit = mode.edit(ui);
                            edit.category = (edit.category != Some(&cat.id)).then_some(&cat.id);
                            cx.notify();
                        },
                    ));
                }
                if selected_category.is_some_and(|id| id != cat.id) {
                    continue;
                }
                items.sort_by_key(|(_, item, _)| std::cmp::Reverse(item.value));
                let tiles: Vec<_> = items
                    .iter()
                    .filter(|(_, item, _)| q.is_empty() || item.name.to_lowercase().contains(&q))
                    .map(|&(id, item, n)| {
                        visible.push(id.to_owned());
                        let selected = selected == Some(id);
                        let marked = p.food.as_deref() == Some(id)
                            || p.estate.selected_potion.as_deref() == Some(id)
                            || p.equipment.get("ammo").is_some_and(|ammo| ammo == id);
                        let name = if mode == StockMode::Bag {
                            format!("{} ×{n}", item.name)
                        } else {
                            format!(
                                "{} ×{n} · {} gold",
                                item.name,
                                p.sell_price(id, market).saturating_mul(n)
                            )
                        };
                        let locked = p.locked.contains(id);
                        let in_demand = market.get(id).is_some_and(|m| *m > 1.);
                        let id = id.to_owned();
                        button(
                            cx,
                            format!("bag-item-{id}"),
                            name,
                            true,
                            selected,
                            move |ui, _, cx| mode.select(ui, &id, cx),
                        )
                        .child(icon(
                            &item.icon,
                            item.tint.as_deref().map_or(GOLD, color),
                            21.,
                        ))
                        .children(marked.then(|| label("Selected for combat")))
                        .children(locked.then(|| label("Locked")))
                        .children(in_demand.then(|| label("In demand")))
                    })
                    .collect();
                if !tiles.is_empty() {
                    sections = sections.child(
                        column()
                            .child(row().child(icon(&cat.icon, GOLD, 17.)).child(label(format!(
                                "{} ({})",
                                cat.name,
                                tiles.len()
                            ))))
                            .child(row().children(tiles)),
                    );
                }
            }
        }
        panel()
            .min_w_0()
            .child(groups)
            .child(subcats)
            .child(grid.query.clone())
            .child(tools(&visible))
            .child(sections)
            .children(visible.is_empty().then(|| {
                label(if all.is_empty() {
                    if mode == StockMode::Bag {
                        "Your bag is empty."
                    } else {
                        "No unlocked items to sell."
                    }
                } else {
                    "No matching items."
                })
            }))
    }

    pub(super) fn inventory(&self, p: &Player, cx: &Context<Self>) -> Div {
        let market = p.market();
        let total = p
            .inventory
            .iter()
            .map(|(id, n)| p.sell_price(id, &market).saturating_mul(*n))
            .fold(0u64, u64::saturating_add);
        let grid = self.stock_grid(
            p,
            StockMode::Bag,
            &market,
            self.bag.selected.as_deref(),
            |_| label(format!("Bag value: {total} gold")),
            cx,
        );
        let detail = self
            .bag
            .selected
            .as_deref()
            .and_then(|id| {
                DATA.item(id)
                    .map(|item| self.bag_detail(p, id, item, &market, cx))
            })
            .unwrap_or_else(|| panel().child(label("Select an item to inspect it.")));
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
            .child(self.stock_layout(grid, detail))
    }

    pub(super) fn stock_layout(&self, grid: Div, detail: Div) -> Div {
        if self.narrow {
            column().child(detail).child(grid)
        } else {
            div()
                .flex()
                .gap_3()
                .items_start()
                .child(grid.flex_1().min_w_0())
                .child(detail.w(px(365.)).flex_shrink_0())
        }
    }
    fn bag_detail(
        &self,
        p: &Player,
        id: &str,
        item: &Item,
        market: &crabgame_engine::catalog::Mods,
        cx: &Context<Self>,
    ) -> Div {
        let n = p.qty(id);
        let base = item.base.as_deref().unwrap_or(id);
        let category = DATA.item_categories.get(id).and_then(|id| {
            DATA.bag_groups
                .iter()
                .flat_map(|g| &g.categories)
                .find(|c| c.id == *id)
        });
        let mut detail = panel()
            .min_w_0()
            .child(
                row()
                    .child(icon(
                        &item.icon,
                        item.tint.as_deref().map_or(GOLD, color),
                        30.,
                    ))
                    .child(heading(item.name.clone())),
            )
            .child(
                row()
                    .children(category.map(|cat| label(cat.name.clone())))
                    .children(item.slot.as_ref().map(|s| label(s.clone())))
                    .children(item.two_handed.then(|| label("Two-handed")))
                    .children(
                        item.myth
                            .as_ref()
                            .map(|r| label(format!("{r} mythic")))
                            .or_else(|| item.rare.then(|| label("Rare"))),
                    ),
            )
            .child(label(if n == 0 {
                "Not in your inventory".into()
            } else {
                format!("Quantity: {n}")
            }))
            .child(label(format!(
                "Unit value: {} gold",
                p.sell_price(id, market)
            )))
            .children(item.desc.as_ref().map(|text| label(text.clone())))
            .children(
                (item.heal > 0).then(|| label(format!("Heals {:.0} HP", p.food_healing(item)))),
            )
            .children(item.buff.iter().map(|(sk, [flat, pct])| {
                label(format!(
                    "{} boost: +{flat} and +{:.0}%",
                    skill_name(sk),
                    pct * 100.
                ))
            }))
            .children((!item.buff.is_empty()).then(|| {
                label(format!(
                    "Duration: {:.0} min",
                    DATA.buffs_timing.potion / 60.
                ))
            }))
            .children(item.elixir.then(|| {
                label(format!(
                    "+25% XP for {:.0} min (extends active elixir)",
                    DATA.buffs_timing.elixir / 60.
                ))
            }))
            .children(item.req.iter().map(|(sk, level)| {
                label(format!(
                    "Requires {} {level}{}",
                    skill_name(sk),
                    if p.level(sk) >= *level {
                        ""
                    } else {
                        " · not met"
                    }
                ))
            }))
            .children(
                item.mods
                    .iter()
                    .map(|(key, value)| label(format!("{key}: {value:+}"))),
            );
        if n > 0 {
            detail = detail.child(self.bag_actions(p, id, item, n, cx));
        }
        detail = detail.children(self.gear_comparison(p, id, item));
        if let Some(set) = DATA
            .sets
            .iter()
            .find(|set| set.pieces.iter().any(|piece| piece == base))
        {
            let worn = p.worn_set_pieces(set);
            detail = detail
                .child(label(format!(
                    "{} · {worn}/{} worn",
                    set.name,
                    set.pieces.len()
                )))
                .children(set.bonuses.iter().map(|bonus| {
                    label(format!(
                        "{} pieces{}: {}",
                        bonus.n,
                        if worn >= bonus.n { " (active)" } else { "" },
                        bonus
                            .mods
                            .iter()
                            .map(|(k, v)| format!("{k} {:+.0}%", v * 100.))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                }));
        }
        if let Some(sources) = DATA.item_sources.get(base) {
            let show_all = self.bag.all_sources;
            detail = detail
                .child(heading("Where to find it"))
                .children(
                    sources
                        .iter()
                        .take(if show_all { sources.len() } else { 6 })
                        .enumerate()
                        .map(|(i, s)| {
                            let text = source_label(p, s);
                            let dest = source_destination(base, s);
                            row()
                                .children(dest.is_none().then(|| label(text.clone())))
                                .children(dest.map(|dest| {
                                    button(
                                        cx,
                                        format!("bag-source-{i}"),
                                        text,
                                        true,
                                        false,
                                        move |ui, _, cx| ui.go_to(&dest, cx),
                                    )
                                    .justify_start()
                                }))
                        }),
                )
                .children((sources.len() > 6).then(|| {
                    button(
                        cx,
                        "bag-more-sources",
                        if show_all {
                            "Show fewer sources".into()
                        } else {
                            format!("Show {} more sources", sources.len() - 6)
                        },
                        true,
                        false,
                        |ui, _, cx| {
                            ui.bag.all_sources = !ui.bag.all_sources;
                            cx.notify();
                        },
                    )
                }));
        }
        let mut uses = DATA
            .actions
            .iter()
            .filter(|a| a.input.contains_key(id))
            .peekable();
        if uses.peek().is_some() {
            detail = detail.child(heading("Used in")).children(uses.map(|a| {
                let dest = Destination::at(format!("/skill/{}", a.skill), A::Action, &a.id);
                button(
                    cx,
                    format!("bag-use-{}:{}", a.skill, a.id),
                    format!("{} · {} {}", a.name, skill_name(&a.skill), a.lvl),
                    true,
                    false,
                    move |ui, _, cx| ui.go_to(&dest, cx),
                )
                .justify_start()
            }));
        }
        // Highlight a search result even if the item is not in the bag.
        self.point_at(A::BagItem, id, detail)
    }

    fn gear_comparison(&self, p: &Player, id: &str, item: &Item) -> Option<Div> {
        let view = column().child(heading("Compare equipped"));
        if let Some(tool) = &item.tool_type {
            let current = p.tools.get(tool);
            let tier = current.and_then(|id| DATA.item(id)).map_or(0, |it| it.tier);
            return Some(if current.is_some_and(|worn| worn == id) {
                view.child(label("Already equipped"))
            } else {
                view.child(label(
                    current
                        .map_or("No tool equipped", |id| DATA.label(id))
                        .to_owned(),
                ))
                .child(label(format!(
                    "Tier {tier} → {} · Speed +{}% → +{}%",
                    item.tier,
                    tier * 5,
                    item.tier * 5
                )))
            });
        }
        let slot = item.slot.as_ref().filter(|_| !item.stack_equip)?;
        let current = p.equipment.get(slot);
        if current.is_some_and(|worn| worn == id) {
            return Some(view.child(label("Already equipped")));
        }
        let other = p.gear_conflict(id);
        let replaced: Vec<_> = current
            .map(String::as_str)
            .into_iter()
            .chain(other)
            .collect();
        let mut view = view.child(label(if replaced.is_empty() {
            format!("No {slot} equipped")
        } else {
            format!(
                "Replaces {}",
                replaced
                    .iter()
                    .map(|id| DATA.label(id))
                    .collect::<Vec<_>>()
                    .join(" + ")
            )
        }));
        let names = [
            ("atk", "Attack"),
            ("str", "Strength"),
            ("def", "Defense"),
            ("rAtk", "Ranged attack"),
            ("rStr", "Ranged strength"),
            ("mAtk", "Magic attack"),
            ("mDmg", "Magic damage"),
        ];
        for (key, name) in names {
            let from: f64 = replaced
                .iter()
                .filter_map(|id| DATA.item(id)?.stats.get(key))
                .sum();
            let to = item.stats.get(key).copied().unwrap_or_default();
            if from != 0. || to != 0. {
                view = view.child(label(if key == "mDmg" {
                    format!("{name}: {:+.0}% → {:+.0}%", from * 100., to * 100.)
                } else {
                    format!("{name}: {from:+} → {to:+}")
                }));
            }
        }
        if let Some(next) = p.estimate_with_gear(id) {
            let now = p.combat_estimate();
            view = view
                .child(label("Against a reference opponent"))
                .child(label(format!(
                    "Power: {:.0} → {:.0}",
                    now.power, next.power
                )))
                .child(label(format!(
                    "Damage/sec: {:.2} → {:.2}",
                    now.dps, next.dps
                )))
                .child(label(format!(
                    "Max hit: {:.0} → {:.0} · Accuracy: {:.1}% → {:.1}%",
                    now.max_hit,
                    next.max_hit,
                    now.accuracy * 100.,
                    next.accuracy * 100.
                )))
                .child(label(format!(
                    "Damage taken/sec: {:.2} → {:.2} · HP: {:.0} → {:.0}",
                    now.taken_per_sec, next.taken_per_sec, now.max_hp, next.max_hp
                )))
                .child(label(format!(
                    "Hit taken: {:.1}% → {:.1}% · Reduction: {:.1}% → {:.1}%",
                    now.hit_taken * 100.,
                    next.hit_taken * 100.,
                    now.reduction * 100.,
                    next.reduction * 100.,
                )));
        }
        Some(view)
    }

    fn bag_actions(&self, p: &Player, id: &str, item: &Item, n: u64, cx: &Context<Self>) -> Div {
        let owned = id.to_owned();
        let locked = p.locked.contains(id);
        let mut actions = row()
            .child(game_button(
                cx,
                "bag-lock",
                if locked { "Unlock" } else { "Lock" },
                true,
                locked,
                Command::ToggleLock {
                    item: owned.clone(),
                },
            ))
            .child(button(
                cx,
                "bag-sell",
                "Sell at shop",
                !locked,
                false,
                move |ui, _, cx| ui.open_sell(&owned, cx),
            ));
        if item.slot.is_some() || item.tool_type.is_some() {
            let id = id.to_owned();
            let displaced = p.gear_conflict(&id).map(str::to_owned);
            let equipped_ammo = item.stack_equip && p.equipment.get("ammo") == Some(&id);
            actions = actions.child(button(
                cx,
                "bag-equip",
                if equipped_ammo {
                    "Ammo equipped"
                } else if item.tool_type.is_some() {
                    "Equip tool"
                } else if item.stack_equip {
                    "Equip ammo"
                } else {
                    "Equip"
                },
                p.can_equip(&id) && !equipped_ammo,
                false,
                move |ui, _, cx| {
                    let op = Command::EquipFromBag {
                        item: id.clone(),
                        displaced: displaced.clone(),
                    };
                    if let Some(other) = &displaced {
                        ui.confirm_town(
                            format!("Equip {}?", DATA.label(&id)),
                            format!("{} will be moved to the bag.", DATA.label(other)),
                            op,
                            cx,
                        );
                    } else {
                        ui.send(Request::Game(op), Pending::Stay, cx);
                    }
                },
            ));
        }
        if item.heal > 0 {
            let selected = p.food.as_deref() == Some(id);
            actions = actions
                .child(game_button(
                    cx,
                    "bag-eat",
                    "Eat",
                    p.hp < p.max_hp() && !p.trial("fasting"),
                    false,
                    Command::Eat { item: id.into() },
                ))
                .child(game_button(
                    cx,
                    "bag-select-food",
                    if selected {
                        "Combat food selected"
                    } else {
                        "Use as combat food"
                    },
                    true,
                    selected,
                    Command::SelectFood { item: id.into() },
                ));
        }
        if item.r#type == "potion" {
            let selected = p.estate.selected_potion.as_deref() == Some(id);
            actions = actions
                .child(estate_button(
                    cx,
                    "bag-drink",
                    "Drink",
                    true,
                    false,
                    EstateCommand::DrinkPotion { id: id.into() },
                ))
                .children((!item.elixir).then(|| {
                    estate_button(
                        cx,
                        "bag-select-potion",
                        if selected {
                            "Combat potion selected"
                        } else {
                            "Use as combat potion"
                        },
                        true,
                        selected,
                        EstateCommand::SelectPotion {
                            id: (!selected).then(|| id.into()),
                        },
                    )
                }));
        }
        if item.r#type == "chest" {
            let max = n.min(5000);
            let count = if max == 1 {
                Some(1)
            } else {
                self.bag
                    .quantity
                    .read(cx)
                    .text
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|q| (1..=max).contains(q))
            };
            actions = actions
                .children((max > 1).then(|| self.bag.quantity.clone()))
                .child(game_button(
                    cx,
                    "bag-open",
                    count.map_or_else(|| format!("Enter 1–{max}"), |q| format!("Open {q}")),
                    count.is_some(),
                    false,
                    Command::OpenChests {
                        item: id.into(),
                        quantity: count.unwrap_or(0),
                    },
                ))
                .children((max > 1).then(|| {
                    game_button(
                        cx,
                        "bag-open-all",
                        if max < n {
                            format!("Open next {max}")
                        } else {
                            format!("Open all ({n})")
                        },
                        true,
                        false,
                        Command::OpenChests {
                            item: id.into(),
                            quantity: max,
                        },
                    )
                }));
        }
        actions
    }
}

use std::collections::BTreeMap;

fn skill_name(id: &str) -> &str {
    DATA.skill(id).map_or(id, |s| &s.name)
}

fn source_destination(id: &str, s: &ItemSource) -> Option<Destination> {
    let route = s.route.as_ref()?;
    Some(if let Some(action) = &s.action {
        Destination::at(route, A::Action, action)
    } else if let Some(crop) = &s.crop {
        Destination::at(route, A::Crop, crop)
    } else if let Some(encounter) = &s.encounter {
        Destination::at(route, A::Encounter, encounter)
    } else if let Some(chest) = &s.item {
        Destination::at(route, A::BagItem, chest)
    } else if route == "/shop" {
        Destination::at(route, A::Shop, id)
    } else {
        Destination::page(route)
    })
}

fn source_label(p: &Player, s: &ItemSource) -> String {
    let mut text = s.name.clone();
    if let Some(sk) = &s.skill {
        text += &format!(
            " · {} {}{}",
            skill_name(&sk.id),
            sk.level,
            if p.level(&sk.id) >= sk.level {
                ""
            } else {
                " (locked)"
            }
        );
    }
    if let Some(chance) = s.chance.filter(|c| *c > 0. && *c < 1.) {
        text += &if chance >= 0.1 {
            format!(" · {:.0}% base", chance * 100.)
        } else if chance >= 0.01 {
            format!(" · {:.1}% base", chance * 100.)
        } else {
            format!(" · 1 in {:.0} base", 1. / chance)
        };
    }
    if let Some(price) = &s.price {
        text += &format!(" · {price}");
    }
    text
}
