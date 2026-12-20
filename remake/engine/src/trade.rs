use crate::{
    Draw, Player,
    alerts::AlertKind,
    calendar::Seeded,
    catalog::{DATA, Mods, Stock},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_PURCHASE: u64 = 9999;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaleLine {
    pub item: String,
    pub quantity: u64,
    pub unit_price: u64,
}

impl SaleLine {
    pub fn value(&self) -> u64 {
        self.unit_price.saturating_mul(self.quantity)
    }
}

impl Player {
    pub fn market(&self) -> Mods {
        let mut draw = Seeded::new(&format!("market{}", self.calendar.day_key()));
        let mut pool: Vec<_> = DATA
            .items
            .iter()
            .filter(|(_, it)| {
                it.value >= 3
                    && matches!(
                        it.r#type.as_str(),
                        "resource" | "food" | "potion" | "rune" | "seed"
                    )
            })
            .map(|(id, _)| id)
            .collect();
        let mut market = Mods::new();
        for i in 0..10 {
            let id = pool.remove((draw.unit() * pool.len() as f64) as usize);
            let mult = if i < 6 {
                1.5 + draw.unit() * 0.8
            } else {
                0.55 + draw.unit() * 0.2
            };
            market.insert(id.clone(), (mult * 100.).round() / 100.);
        }
        market
    }
    pub fn sell_price(&self, item: &str, market: &Mods) -> u64 {
        DATA.item(item).map_or(0, |it| {
            (it.value as f64 * self.gold_multiplier() * market.get(item).copied().unwrap_or(1.))
                .floor()
                .max(0.) as u64
        })
    }
    pub fn sale_line(&self, item: &str, quantity: u64, market: &Mods) -> Option<SaleLine> {
        (quantity > 0 && self.qty(item) >= quantity && !self.locked.contains(item))
            .then(|| DATA.item(item))
            .flatten()
            .map(|_| SaleLine {
                item: item.into(),
                quantity,
                unit_price: self.sell_price(item, market),
            })
    }

    pub fn sale_warnings(&self, line: &SaleLine) -> impl Iterator<Item = &'static str> {
        let all = line.quantity >= self.qty(&line.item);
        let id = Some(line.item.as_str());
        [
            (
                all && self.equipment.get("ammo").map(String::as_str) == id,
                "This removes your equipped ammunition.",
            ),
            (
                all && self.food.as_deref() == id,
                "This removes your selected combat food.",
            ),
            (
                all && self.estate.selected_potion.as_deref() == id,
                "This removes your selected combat potion.",
            ),
            (
                DATA.item(&line.item)
                    .is_some_and(|i| i.rare || i.myth.is_some()),
                "This is a rare item.",
            ),
            (line.value() >= 50_000, "This is a high-value sale."),
        ]
        .into_iter()
        .filter_map(|(warn, text)| warn.then_some(text))
    }

    pub(crate) fn sell_quote(&mut self, lines: &[SaleLine], confirmed: bool) -> Result<(), String> {
        let market = self.market();
        let mut seen = BTreeSet::new();
        let mut total = 0u64;
        if lines.is_empty() || lines.len() > DATA.items.len() {
            return Err("Choose something to sell.".into());
        }
        // The queue, workers, and market continue while the confirmation is
        // open. Reject the entire quote if a stack or price no longer matches;
        // newly earned units are never included in the confirmed sale.
        for line in lines {
            if !seen.insert(&line.item)
                || self.sale_line(&line.item, line.quantity, &market).as_ref() != Some(line)
            {
                return Err("The sale changed. Review the current stock and prices.".into());
            }
            if !confirmed && (lines.len() != 1 || self.sale_warnings(line).next().is_some()) {
                return Err("Review and confirm the sale first.".into());
            }
            total = total
                .checked_add(
                    line.unit_price
                        .checked_mul(line.quantity)
                        .ok_or("The sale is too large.")?,
                )
                .ok_or("The sale is too large.")?;
        }
        for line in lines {
            self.remove_item(&line.item, line.quantity);
        }
        self.add_gold(total as f64);
        self.announce(
            AlertKind::Important,
            "two-coins",
            format!("Sold for {total} gold."),
        );
        Ok(())
    }

    pub fn shop_max(&self, price: u64) -> u64 {
        if self.shop_closed() {
            0
        } else {
            (self.gold / price as f64)
                .floor()
                .clamp(0., MAX_PURCHASE as f64) as u64
        }
    }

    pub(crate) fn buy_from_shop(&mut self, item: &str, qty: u64) -> Result<(), String> {
        if self.shop_closed() {
            return Err("The shop sells you nothing in this life.".into());
        }
        // Clients never supply a price. Re-read the authored shop shelf inside the transaction.
        let price = DATA
            .shop
            .iter()
            .flat_map(|s| &s.items)
            .find(|(id, _)| id == item)
            .map(|(_, price)| *price)
            .ok_or("The shop does not sell that.")?;
        if qty == 0 || qty > MAX_PURCHASE {
            return Err("Enter a valid purchase quantity.".into());
        }
        let cost = (price * qty) as f64;
        if qty > self.shop_max(price) {
            return Err("Not enough gold.".into());
        }
        self.gold -= cost;
        self.add_item(item, qty);
        self.announce(
            AlertKind::Important,
            "two-coins",
            format!("Bought {qty} × {}.", DATA.label(item)),
        );
        Ok(())
    }
    pub(crate) fn sell_to_shop(&mut self, item: &str, qty: u64) -> Result<u64, String> {
        let market = self.market();
        let n = self
            .sell_line(item, qty, &market)
            .ok_or("This item is not in your bag or is locked.")?;
        self.announce(
            AlertKind::Important,
            "two-coins",
            format!("Sold for {n} gold."),
        );
        Ok(n)
    }
    fn sell_line(&mut self, item: &str, qty: u64, market: &Mods) -> Option<u64> {
        let qty = qty.min(self.qty(item));
        if qty == 0 || self.locked.contains(item) {
            return None;
        }
        let pay = self.sell_price(item, market) * qty;
        self.remove_item(item, qty);
        self.add_gold(pay as f64);
        Some(pay)
    }
    pub(crate) fn sell_many(&mut self, items: &[String]) -> Result<(), String> {
        let market = self.market();
        let mut sold = false;
        let mut gold = 0;
        let mut seen = BTreeSet::new();
        for id in items {
            if !seen.insert(id) {
                continue;
            }
            if let Some(price) = self.sell_line(id, self.qty(id), &market) {
                sold = true;
                gold += price;
            }
        }
        if sold {
            self.announce(
                AlertKind::Important,
                "two-coins",
                format!("Sold for {gold} gold."),
            );
        } else {
            self.announce(AlertKind::Detail, "two-coins", "Nothing eligible to sell.");
        }
        Ok(())
    }

    pub(crate) fn open_chests(
        &mut self,
        id: &str,
        qty: u64,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        let qty = qty.min(self.qty(id)).min(5000);
        if qty == 0
            || !matches!(
                id,
                "bird_nest" | "geode" | "casket" | "seed_pouch" | "coin_pouch" | "gem_chest"
            )
        {
            return Err("You don't have a container to open.".into());
        }
        let mut report = Stock::new();
        let mut gold = 0.;
        let modifier = self.gold_multiplier();
        let (mining, fishing, farming) = (
            self.level("mining"),
            self.level("fishing"),
            self.level("farming"),
        );
        for _ in 0..qty {
            self.remove_item(id, 1);
            let mut give = |id: &str, n| {
                self.add_item(id, n);
                *report.entry(id.to_owned()).or_default() += n;
            };
            match id {
                "bird_nest" => {
                    give(&seed(draw, 60, 2.), draw.integer([1, 3]));
                    if draw.unit() < 0.06 {
                        give(&gem(draw, 2.), 1);
                    }
                }
                "geode" => {
                    let ores: Vec<_> = [
                        "copper_ore",
                        "iron_ore",
                        "coal",
                        "gold_ore",
                        "mithril_ore",
                        "adamantite_ore",
                        "runite_ore",
                    ]
                    .into_iter()
                    .filter(|id| DATA.action("mining", id).is_some_and(|a| mining >= a.lvl))
                    .collect();
                    let ore = ores
                        .get((draw.unit() * ores.len() as f64) as usize)
                        .copied()
                        .unwrap_or("copper_ore");
                    give(ore, draw.integer([3, 8]));
                    give(&gem(draw, 1.6), draw.integer([1, 2]));
                    if draw.unit() < 0.5 {
                        give("stardust", draw.integer([2, 6]));
                    }
                }
                "casket" => {
                    gold += ((draw.integer([80, 300]) + u64::from(fishing) * 4) as f64 * modifier)
                        .floor();
                    if draw.unit() < 0.5 {
                        give(&gem(draw, 1.8), 1);
                    }
                    if draw.unit() < 0.35 {
                        give(&seed(draw, u32::MAX, 1.), draw.integer([1, 3]));
                    }
                    if draw.unit() < 0.04 {
                        give("treasure_map", 1);
                    }
                }
                "seed_pouch" => {
                    let level = farming + 10;
                    for _ in 0..draw.integer([2, 3]) {
                        give(&seed(draw, level, 0.7), draw.integer([1, 2]));
                    }
                }
                "coin_pouch" => gold += (draw.integer([40, 160]) as f64 * modifier).floor(),
                "gem_chest" => {
                    for _ in 0..draw.integer([2, 4]) {
                        let r = draw.unit();
                        let i = if r < 0.5 {
                            0
                        } else if r < 0.8 {
                            1
                        } else if r < 0.95 {
                            2
                        } else {
                            3
                        };
                        give(&format!("uncut_{}", DATA.gem_ids[i]), 1);
                    }
                }
                _ => unreachable!("container validated"),
            }
        }
        self.add_gold(gold);
        let mut items: Vec<_> = report.iter().collect();
        items.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        let mut rows = Vec::new();
        if gold > 0. {
            rows.push(format!("{gold:.0} gold"));
        }
        let shown = 6 - rows.len();
        rows.extend(
            items
                .iter()
                .take(shown)
                .map(|(id, n)| format!("{n} × {}", DATA.label(id))),
        );
        if items.len() > shown {
            rows.push(format!("{} more", items.len() - shown));
        }
        self.announce(
            AlertKind::Important,
            "open-treasure-chest",
            format!("Opened {qty} × {}: {}.", DATA.label(id), rows.join(", ")),
        );
        Ok(())
    }
}
fn gem(draw: &mut impl Draw, bias: f64) -> String {
    let i = (draw.unit().powf(bias) * DATA.gem_ids.len() as f64) as usize;
    format!("uncut_{}", DATA.gem_ids[i])
}
fn seed(draw: &mut impl Draw, level: u32, bias: f64) -> String {
    let pool: Vec<_> = DATA
        .crops_in_order
        .iter()
        .filter(|id| {
            let crop = &DATA.crops[*id];
            !crop.hybrid && crop.lvl <= level
        })
        .collect();
    let i = (draw.unit().powf(bias) * pool.len() as f64) as usize;
    format!("{}_seed", pool[i])
}
