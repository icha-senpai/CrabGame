use super::{
    bag_view::{StockGrid, StockMode},
    game::game_button,
    town::{tab_button, tab_strip},
    wayfinding::AnchorKind,
    *,
};
use crabgame_engine::{
    catalog::{DATA, Mods, ShopCategory},
    trade::{MAX_PURCHASE, SaleLine},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum ShelfSort {
    #[default]
    Shelf,
    Cheap,
    Expensive,
    Name,
}

#[derive(Default)]
struct ShelfFilters {
    category: Option<&'static str>,
    affordable: bool,
    usable: bool,
    sort: ShelfSort,
}

type Offer = (&'static ShopCategory, &'static str, u64);

fn offers(p: &Player, filters: &ShelfFilters, search: &str) -> Vec<Offer> {
    let q = search.trim().to_lowercase();
    let mut found: Vec<_> = DATA
        .shop
        .iter()
        .filter(|s| filters.category.is_none_or(|cat| s.cat == cat))
        .flat_map(|s| {
            s.items
                .iter()
                .map(move |(id, price)| (s, id.as_str(), *price))
        })
        .filter(|(_, id, price)| {
            (!filters.affordable || p.gold >= *price as f64)
                && (!filters.usable || requirements(p, id).is_empty())
                && (q.is_empty() || DATA.label(id).to_lowercase().contains(&q))
        })
        .collect();
    match filters.sort {
        ShelfSort::Shelf => {}
        ShelfSort::Cheap => found.sort_by_key(|row| row.2),
        ShelfSort::Expensive => found.sort_by_key(|row| std::cmp::Reverse(row.2)),
        ShelfSort::Name => found.sort_by_cached_key(|row| DATA.label(row.1).to_lowercase()),
    }
    found
}

fn requirements(p: &Player, id: &str) -> Vec<String> {
    let mut missing: Vec<_> = DATA.items[id]
        .req
        .iter()
        .filter(|(skill, level)| p.level(skill) < **level)
        .map(|(skill, level)| {
            format!(
                "{} {level}",
                DATA.skill(skill).map_or(skill.as_str(), |s| &s.name)
            )
        })
        .collect();
    if let Some(crop) = id.strip_suffix("_seed").and_then(|id| DATA.crops.get(id))
        && p.level("farming") < crop.lvl
    {
        missing.push(format!("Farming {}", crop.lvl));
    }
    missing
}

pub(super) struct ShopUi {
    sell: bool,
    pub(super) sell_grid: StockGrid,
    buy_filters: ShelfFilters,
    buy_search: Entity<NameInput>,
    buy_quantities: BTreeMap<&'static str, Entity<NameInput>>,
    sell_selected: Option<String>,
    sell_quantity: Entity<NameInput>,
    pub(super) receipt: Option<String>,
}

impl ShopUi {
    pub fn new(cx: &mut Context<GameShell>) -> Self {
        let buy_search = cx.new(|cx| {
            NameInput::field(
                "shop-search",
                "Search shop shelves",
                "Search shop shelves",
                80,
                cx,
            )
        });
        let sell_quantity =
            cx.new(|cx| NameInput::field("sale-quantity", "Sale quantity", "1", 20, cx));
        for input in [&buy_search, &sell_quantity] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
        }
        let buy_quantities = DATA
            .shop
            .iter()
            .flat_map(|s| &s.items)
            .map(|(id, _)| {
                let title = format!("Purchase quantity for {}", DATA.label(id));
                let field = cx.new(|cx| NameInput::field("buy-quantity", title, "1", 4, cx));
                cx.observe(&field, |_, _, cx| cx.notify()).detach();
                (id.as_str(), field)
            })
            .collect();
        Self {
            sell: false,
            sell_grid: StockGrid::new("sell-search", "Search sellable items", cx),
            buy_filters: ShelfFilters::default(),
            buy_search,
            buy_quantities,
            sell_selected: None,
            sell_quantity,
            receipt: None,
        }
    }

    pub fn reveal_buy(&mut self, cx: &mut Context<GameShell>) {
        self.sell = false;
        self.buy_filters.category = None;
        self.buy_filters.affordable = false;
        self.buy_filters.usable = false;
        self.buy_search
            .update(cx, |input, cx| input.set(String::new(), cx));
    }

    pub(super) fn finish_trade(&mut self, p: Option<&Player>, cx: &mut Context<GameShell>) {
        let Some(p) = p else { return };
        self.receipt = Some(p.notice.clone());
        if let Some(id) = &self.sell_selected {
            let have = p.qty(id);
            if have == 0 {
                self.sell_selected = None;
            } else if let Ok(n) = self.sell_quantity.read(cx).text.trim().parse::<u64>()
                && n > have
            {
                self.sell_quantity
                    .update(cx, |input, cx| input.set(have.to_string(), cx));
            }
        }
    }
}

impl GameShell {
    pub(super) fn shop_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        column()
            .child(heading("Shop"))
            .children(self.shop.receipt.as_ref().map(|text| {
                label(text.clone())
                    .id("shop-receipt")
                    .role(Role::Status)
                    .aria_label(text.clone())
            }))
            .child(
                tab_strip()
                    .child(tab_button(
                        cx,
                        "buy-tab",
                        "Buy",
                        !self.shop.sell,
                        |ui, _, cx| {
                            ui.shop.sell = false;
                            cx.notify();
                        },
                    ))
                    .child(tab_button(
                        cx,
                        "sell-tab",
                        "Sell",
                        self.shop.sell,
                        |ui, _, cx| {
                            ui.shop.sell = true;
                            cx.notify();
                        },
                    )),
            )
            .children(p.shop_closed().then(|| {
                label("The shop sells you nothing in this life. You can still sell your goods.")
            }))
            .child(if self.shop.sell {
                self.sell_page(p, cx)
            } else {
                self.shelf_page(p, cx)
            })
    }

    fn shelf_page(&self, p: &Player, cx: &Context<Self>) -> Div {
        let filters = &self.shop.buy_filters;
        let found = offers(p, filters, &self.shop.buy_search.read(cx).text);
        let total: usize = DATA.shop.iter().map(|s| s.items.len()).sum();
        let controls = panel()
            .child(
                row()
                    .child(button(
                        cx,
                        "shop-cat-all",
                        format!("All shelves ({total})"),
                        true,
                        filters.category.is_none(),
                        |ui, _, cx| {
                            ui.shop.buy_filters.category = None;
                            cx.notify();
                        },
                    ))
                    .children(DATA.shop.iter().map(|s| {
                        button(
                            cx,
                            format!("shop-cat-{}", s.cat),
                            format!("{} ({})", s.name, s.items.len()),
                            true,
                            filters.category == Some(&s.cat),
                            |ui, _, cx| {
                                ui.shop.buy_filters.category = Some(&s.cat);
                                cx.notify();
                            },
                        )
                    })),
            )
            .child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(185.))
                            .child(self.shop.buy_search.clone()),
                    )
                    .child(button(
                        cx,
                        "shop-affordable",
                        "Affordable",
                        true,
                        filters.affordable,
                        |ui, _, cx| {
                            ui.shop.buy_filters.affordable = !ui.shop.buy_filters.affordable;
                            cx.notify();
                        },
                    ))
                    .child(button(
                        cx,
                        "shop-usable",
                        "Usable now",
                        true,
                        filters.usable,
                        |ui, _, cx| {
                            ui.shop.buy_filters.usable = !ui.shop.buy_filters.usable;
                            cx.notify();
                        },
                    )),
            )
            .child(
                row().child(label("Sort shelves")).children(
                    [
                        (ShelfSort::Shelf, "Shelf order"),
                        (ShelfSort::Cheap, "Lowest price"),
                        (ShelfSort::Expensive, "Highest price"),
                        (ShelfSort::Name, "Name"),
                    ]
                    .into_iter()
                    .map(|(sort, name)| {
                        button(
                            cx,
                            format!("shop-sort-{name}"),
                            name,
                            true,
                            filters.sort == sort,
                            move |ui, _, cx| {
                                ui.shop.buy_filters.sort = sort;
                                cx.notify();
                            },
                        )
                    }),
                ),
            )
            .child(label(format!("{} of {total} offers", found.len())));
        let tile = |&(_, id, price): &Offer| self.buy_card(p, id, price, cx);
        let shelf = if filters.sort == ShelfSort::Shelf {
            column().children(DATA.shop.iter().filter_map(|s| {
                let tiles: Vec<_> = found
                    .iter()
                    .filter(|row| row.0.cat == s.cat)
                    .map(tile)
                    .collect();
                (!tiles.is_empty()).then(|| {
                    column()
                        .child(heading(s.name.clone()))
                        .child(row().items_start().children(tiles))
                })
            }))
        } else {
            row().items_start().children(found.iter().map(tile))
        };
        column()
            .child(controls)
            .children(
                found
                    .is_empty()
                    .then(|| panel().child(label("No offers match these filters."))),
            )
            .child(shelf)
    }

    fn buy_card(
        &self,
        p: &Player,
        id: &'static str,
        price: u64,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let field = &self.shop.buy_quantities[id];
        let q = if field.read(cx).text.trim().is_empty() {
            Some(1)
        } else {
            quantity(field, MAX_PURCHASE, cx)
        };
        let max = p.shop_max(price);
        let missing = requirements(p, id);
        let card = panel()
            .w(px(250.))
            .child(item_heading(id))
            .child(label(format!("{price} gold each · {} in bag", p.qty(id))))
            .children(
                (!missing.is_empty())
                    .then(|| label(format!("Needs {} to use", missing.join(", ")))),
            )
            .child(
                row()
                    .child(div().w(px(75.)).child(field.clone()))
                    .child(
                        button(cx, "buy-max", "Max", max > 0 && q != Some(max), false, {
                            let field = field.clone();
                            move |_, _, cx| {
                                field.update(cx, |input, cx| input.set(max.to_string(), cx))
                            }
                        })
                        .aria_label(format!("Maximum quantity for {}", DATA.label(id))),
                    )
                    .child(
                        game_button(
                            cx,
                            "buy-offer",
                            q.map_or_else(
                                || "Enter quantity".into(),
                                |n| format!("{} gold", n * price),
                            ),
                            q.is_some_and(|n| n <= max),
                            true,
                            Command::Buy {
                                item: id.into(),
                                quantity: q.unwrap_or(0),
                            },
                        )
                        .aria_label(q.map_or_else(
                            || format!("Enter a quantity for {}", DATA.label(id)),
                            |n| format!("Buy {n} × {} · {} gold", DATA.label(id), n * price),
                        )),
                    ),
            )
            .children(
                (!p.shop_closed() && q.is_some_and(|q| q > max))
                    .then(|| label("Not enough gold for this quantity.")),
            );
        div()
            .id(format!("shelf-{id}"))
            .child(self.point_at(AnchorKind::Shop, id, card))
    }

    fn sell_page(&self, p: &Player, cx: &Context<Self>) -> Div {
        let market = p.market();
        let selected = self
            .shop
            .sell_selected
            .as_deref()
            .filter(|id| p.qty(id) > 0 && DATA.item(id).is_some());
        let mut movers: Vec<_> = market.iter().collect();
        movers.sort_by(|a, b| b.1.total_cmp(a.1));
        let market_panel = panel()
            .child(heading("Today's market"))
            .child(label(
                "Prices change at the start of each day. Select an owned item to review its sale.",
            ))
            .child(row().children(movers.into_iter().map(|(id, mult)| {
                let owned = p.qty(id) > 0;
                let text = format!(
                    "{} · ×{mult:.2} · {} gold each",
                    DATA.label(id),
                    p.sell_price(id, &market)
                );
                let id = id.clone();
                button(
                    cx,
                    format!("market-{id}"),
                    text,
                    owned,
                    selected == Some(&id),
                    move |ui, _, cx| ui.select_sale(&id, cx),
                )
            })));
        let grid = self.stock_grid(p, StockMode::Sell, &market, selected, |shown| {
            let lines: Vec<_> = shown.iter().filter_map(|id| p.sale_line(id, p.qty(id), &market)).collect();
            let total = sale_total(&lines);
            let count = lines.len();
            let warnings: BTreeSet<_> = lines.iter().flat_map(|line| p.sale_warnings(line)).collect();
            let junk = p.inventory.keys().any(|id| !p.locked.contains(id) && DATA.item(id).is_some_and(|i| i.r#type == "junk"));
            row()
                .child(game_button(cx, "sell-junk", "Sell junk", junk, false, Command::SellJunk))
                .child(button(cx, "sell-shown", format!("Sell shown ({count}) · {total} gold"), count > 0, false, move |ui, _, cx| {
                    let notes = warnings.iter().copied().collect::<Vec<_>>().join(" ");
                    ui.confirm_town("Sell shown items?".into(),
                        format!("Sell only these {count} unlocked stacks for {total} gold? {notes}"),
                        Command::SellQuote { lines: lines.clone(), confirmed: true }, cx);
                }))
        }, cx);
        let detail = selected
            .map(|id| self.sell_detail(p, id, &market, cx))
            .unwrap_or_else(|| panel().child(label("Select an item to review its sale.")));
        column()
            .child(market_panel)
            .child(self.stock_layout(grid, detail))
    }

    fn sell_detail(&self, p: &Player, id: &str, market: &Mods, cx: &Context<Self>) -> Div {
        let have = p.qty(id);
        let unit = p.sell_price(id, market);
        let field = &self.shop.sell_quantity;
        let q = quantity(field, have, cx);
        let card = panel()
            .child(item_heading(id))
            .child(label(format!("{have} in bag · {unit} gold each")))
            .children(market.get(id).map(|m| {
                label(format!(
                    "×{m:.2} · {} demand",
                    if *m > 1. { "High" } else { "Low" }
                ))
            }));
        let card = if let Some(all) = p.sale_line(id, have, market) {
            card.children(p.sale_warnings(&all).map(label))
                .child(quantity_control(cx, field, q, have, have))
                .child(sale_button(
                    cx,
                    p,
                    "sell-selected",
                    q.and_then(|n| p.sale_line(id, n, market)),
                    false,
                ))
                .child(sale_button(cx, p, "sell-all", Some(all), true))
        } else {
            card.child(label(
                "This item is locked. Unlock it in your inventory before selling.",
            ))
        };
        self.point_at(AnchorKind::Sale, id, card)
    }

    pub(super) fn select_sale(&mut self, item: &str, cx: &mut Context<Self>) {
        if self.shop.sell_selected.as_deref() != Some(item) {
            self.shop.sell_selected = Some(item.into());
            self.shop
                .sell_quantity
                .update(cx, |input, cx| input.set("1".into(), cx));
        }
        self.reveal_card(AnchorKind::Sale, item, cx);
    }

    pub(super) fn open_sell(&mut self, item: &str, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        self.go("/shop", cx);
        self.shop.sell = true;
        self.shop.sell_grid.clear(cx);
        self.select_sale(item, cx);
    }
}

fn sale_total(lines: &[SaleLine]) -> u64 {
    lines
        .iter()
        .map(SaleLine::value)
        .fold(0, u64::saturating_add)
}

fn item_heading(id: &str) -> Div {
    let item = &DATA.items[id];
    row()
        .child(icon(
            &item.icon,
            item.tint.as_deref().map_or(GOLD, color),
            26.,
        ))
        .child(heading(item.name.clone()))
}

fn quantity(field: &Entity<NameInput>, max: u64, cx: &Context<GameShell>) -> Option<u64> {
    field
        .read(cx)
        .text
        .trim()
        .parse()
        .ok()
        .filter(|n| (1..=max).contains(n))
}

fn quantity_control(
    cx: &Context<GameShell>,
    field: &Entity<NameInput>,
    q: Option<u64>,
    limit: u64,
    max: u64,
) -> Div {
    let current = q.unwrap_or(1);
    row()
        .child(div().w(px(102.)).child(field.clone()))
        .children(
            [
                ("minus", "−", current.saturating_sub(1), current > 1),
                ("plus", "+", current.saturating_add(1), current < limit),
                ("max", "Max", max, max > 0 && q != Some(max)),
            ]
            .into_iter()
            .map(|(id, name, value, enabled)| {
                let field = field.clone();
                button(
                    cx,
                    format!("shop-quantity-{id}"),
                    name,
                    enabled,
                    false,
                    move |_, _, cx| {
                        field.update(cx, |input, cx| input.set(value.to_string(), cx));
                    },
                )
            }),
        )
}

fn sale_button(
    cx: &Context<GameShell>,
    p: &Player,
    id: &'static str,
    line: Option<SaleLine>,
    all: bool,
) -> Stateful<Div> {
    let title = line.as_ref().map_or_else(
        || "Enter a sale quantity".into(),
        |line| {
            if all {
                format!("Sell all · {} gold", line.value())
            } else {
                format!("Sell {} · {} gold", line.quantity, line.value())
            }
        },
    );
    let warnings = line
        .as_ref()
        .map(|line| p.sale_warnings(line).collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    button(cx, id, title, line.is_some(), !all, move |ui, _, cx| {
        let Some(line) = line.clone() else {
            return;
        };
        let message = format!(
            "Sell {} × {} for {} gold? {warnings}",
            line.quantity,
            DATA.label(&line.item),
            line.value()
        );
        let confirmed = !warnings.is_empty();
        let cmd = Command::SellQuote {
            lines: vec![line],
            confirmed,
        };
        if confirmed {
            ui.confirm_town("Confirm sale".into(), message, cmd, cx);
        } else {
            ui.send(Request::Game(cmd), Pending::Stay, cx);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crabgame_engine::Profile;

    fn hero() -> Player {
        Player::new(Profile {
            name: "Rowan".into(),
            ..Profile::default()
        })
        .unwrap()
    }

    #[test]
    fn search_filters_gate_seed_use_without_hiding_unusable_purchases_by_default() {
        let mut hero = hero();
        let mut filters = ShelfFilters {
            category: Some("seeds"),
            ..Default::default()
        };
        assert_eq!(offers(&hero, &filters, "  POTATO ")[0].1, "potato_seed");
        let gated = offers(&hero, &filters, "")
            .into_iter()
            .find(|r| !requirements(&hero, r.1).is_empty())
            .unwrap();
        filters.usable = true;
        assert!(!offers(&hero, &filters, "").iter().any(|r| r.1 == gated.1));
        filters.affordable = true;
        hero.gold = 0.;
        assert!(offers(&hero, &filters, "").is_empty());
    }

    #[test]
    fn shop_sort_is_stable_for_identically_priced_offers() {
        let hero = hero();
        let baseline = offers(&hero, &ShelfFilters::default(), "");
        for sort in [ShelfSort::Cheap, ShelfSort::Expensive] {
            let displayed = offers(
                &hero,
                &ShelfFilters {
                    sort,
                    ..Default::default()
                },
                "",
            );
            assert!(displayed.windows(2).all(|w| if sort == ShelfSort::Cheap {
                w[0].2 <= w[1].2
            } else {
                w[0].2 >= w[1].2
            }));
            let price = displayed[0].2;
            let ids = |rows: &[Offer]| {
                rows.iter()
                    .filter(|r| r.2 == price)
                    .map(|r| r.1)
                    .collect::<Vec<_>>()
            };
            assert_eq!(ids(&baseline), ids(&displayed));
        }
    }
}
