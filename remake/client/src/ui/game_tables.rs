use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{
    catalog::DATA,
    games::{self, Body, Card, Round, Side, Table, TableCommand, TableMove},
};
use gpui::{relative, rems};

pub(super) struct TableUi {
    selection: Table,
    wager: u64,
    rival: usize,
    morris_from: Option<usize>,
    phase: Instant,
    shoe_power: Option<f64>,
    new_runes: bool,
}

impl Default for TableUi {
    fn default() -> Self {
        Self {
            selection: Table::Cards,
            wager: 100,
            rival: 0,
            morris_from: None,
            phase: Instant::now(),
            shoe_power: None,
            new_runes: false,
        }
    }
}

impl GameShell {
    pub(super) fn table_is_animating(&self) -> bool {
        self.gaming_tab()
            && matches!(
                self.town.tables.selection,
                Table::Darts | Table::Shoes | Table::Runes | Table::Beer
            )
            && self
                .player
                .as_ref()
                .and_then(|p| {
                    p.tavern
                        .games
                        .rows
                        .get(&self.town.tables.selection)?
                        .round
                        .as_ref()
                })
                .is_some_and(|r| r.result.is_none())
    }
    pub(super) fn close_table(&mut self, cx: &mut Context<Self>) {
        self.town.tables.new_runes = false;
        self.send(
            Request::Game(Command::Table {
                order: TableCommand::Select { table: None },
            }),
            Pending::Stay,
            cx,
        );
    }
    fn select_table(&mut self, table: Table, cx: &mut Context<Self>) {
        if self.pending.is_some() || self.town.tables.selection == table {
            return;
        }
        self.town.tables.selection = table;
        self.town.tables.phase = Instant::now();
        self.town.tables.new_runes = false;
        self.town.tables.shoe_power = None;
        self.town.tables.morris_from = None;
        self.send(
            Request::Game(Command::Table {
                order: TableCommand::Select { table: Some(table) },
            }),
            Pending::Stay,
            cx,
        );
    }
    pub(super) fn tables_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let ui = &self.town.tables;
        let table = ui.selection;
        let rival = ui.rival.min(p.arm_top());
        let cap = p.bet_limit(table, rival);
        let wager = ui.wager.min(cap.max(10));
        let record = p.tavern.games.rows.get(&table);
        let round = record.and_then(|r| r.round.as_ref());
        let playing = round.is_some_and(|r| r.result.is_none());
        let (played, won, net) = if table == Table::Dice {
            let dice = &p.tavern.dice;
            (dice.played, dice.won, dice.net)
        } else {
            record.map_or((0, 0, 0), |r| (r.played, r.won, r.net))
        };
        let selectors = row().items_start().children(
            [
                ("Chance", &Table::ALL[..4]),
                ("Skill", &Table::ALL[4..8]),
                ("Wits", &Table::ALL[8..]),
            ]
            .into_iter()
            .map(|(category, tables)| {
                column()
                    .child(label(category))
                    .child(row().children(tables.iter().copied().map(|t| {
                        button(
                            cx,
                            t.name(),
                            t.name(),
                            true,
                            t == table,
                            move |ui, _, cx| ui.select_table(t, cx),
                        )
                        .role(Role::Tab)
                    })))
            }),
        );
        let board = if table == Table::Dice {
            p.tavern.dice.last.as_ref().map_or_else(|| label("Roll two dice against the keeper. Highest total wins; double six is a jackpot."), |r| {
                row().child(dice_face("You", r.hero)).child(dice_face("Keeper", r.keeper)).child(label(format!("{} · {:+} gold", r.result, r.delta)))
            })
        } else if let Some(r) = round {
            self.table_round(p, table, r, cx)
        } else {
            label(table_help(table))
        };
        let bet_controls = (!playing).then(|| {
            column()
                .child(label(format!("Stake: {wager} gold")))
                .child(
                    row()
                        .child(button(
                            cx,
                            "bet-down",
                            "−10",
                            wager > 10,
                            false,
                            move |ui, _, cx| {
                                ui.town.tables.wager = (wager - 10).max(10);
                                cx.notify();
                            },
                        ))
                        .child(button(
                            cx,
                            "bet-up",
                            "+10",
                            cap > wager,
                            false,
                            move |ui, _, cx| {
                                ui.town.tables.wager = (wager + 10).min(cap);
                                cx.notify();
                            },
                        ))
                        .child(button(
                            cx,
                            "bet-max",
                            "Max",
                            cap > wager,
                            false,
                            move |ui, _, cx| {
                                ui.town.tables.wager = cap;
                                cx.notify();
                            },
                        )),
                )
                .child(button(
                    cx,
                    "table-start",
                    if table == Table::Dice {
                        "Roll dice"
                    } else {
                        "Play"
                    },
                    cap >= wager,
                    true,
                    move |ui, _, cx| {
                        ui.town.tables.phase = Instant::now();
                        ui.town.tables.new_runes = table == Table::Runes;
                        ui.town.tables.morris_from = None;
                        ui.town.tables.shoe_power = None;
                        ui.send(
                            Request::Game(Command::Table {
                                order: TableCommand::Start {
                                    table,
                                    stake: wager,
                                    rival,
                                },
                            }),
                            Pending::Stay,
                            cx,
                        );
                    },
                ))
        });
        column().child(selectors).child(
            panel()
                .child(
                    row()
                        .child(icon(table.icon(), GOLD, 28.))
                        .child(heading(table.name())),
                )
                .child(
                    row()
                        .items_start()
                        .child(column().flex_1().min_w(px(240.)).child(felt().child(board)))
                        .child(
                            panel()
                                .w(px(if self.narrow { 216. } else { 276. }))
                                .children(bet_controls)
                                .child(label("Games played"))
                                .child(div().child(played.to_string()))
                                .child(label("Won"))
                                .child(div().child(won.to_string()))
                                .child(label("Balance"))
                                .child(div().child(format!("{net:+} gold")))
                                .children(
                                    record
                                        .filter(|_| {
                                            matches!(
                                                table,
                                                Table::Darts | Table::Beer | Table::Shoes
                                            )
                                        })
                                        .map(|r| label(format!("Best · {}", r.best))),
                                ),
                        ),
                )
                .children(round.and_then(|r| r.result.as_ref()).map(|r| {
                    panel()
                        .border_color(rgb(if r.net > 0 {
                            0x62c17e
                        } else if r.net < 0 {
                            0xe0554b
                        } else {
                            GOLD
                        }))
                        .child(
                            row()
                                .child(div().text_lg().child(r.label.clone()))
                                .child(label(format!("{:+} gold", r.net))),
                        )
                }))
                .children((table == Table::Arm && !playing).then(|| {
                    row().children(DATA.games.rivals.iter().enumerate().map(|(i, r)| {
                        button(
                            cx,
                            format!("rival-{i}"),
                            format!("{} · ×{}", r.name, r.mult),
                            i <= p.arm_top(),
                            i == rival,
                            move |ui, _, cx| {
                                ui.town.tables.rival = i;
                                cx.notify();
                            },
                        )
                    }))
                })),
        )
    }
    fn table_round(&self, p: &Player, table: Table, r: &Round, cx: &Context<Self>) -> Div {
        let live = r.result.is_none();
        let uid = r.uid;
        let time = self.town.tables.phase.elapsed().as_secs_f64();
        let reduced = DisplayPrefs::get(cx).reduce_motion;
        match &r.body {
            Body::Cards { hero, keeper, .. } => column()
                .items_center()
                .child(label(if live {
                    "Keeper".into()
                } else {
                    format!("Keeper · {}", games::hand_value(keeper))
                }))
                .child(
                    row().children(
                        keeper
                            .iter()
                            .enumerate()
                            .map(|(i, card)| card_tile(*card, live && i > 0)),
                    ),
                )
                .child(label(format!(
                    "{} · {}",
                    p.profile.name,
                    games::hand_value(hero)
                )))
                .child(row().children(hero.iter().map(|card| card_tile(*card, false))))
                .children(live.then(|| {
                    row()
                        .child(step(cx, table, uid, "hit", "Hit", true, TableMove::Hit))
                        .child(step(
                            cx,
                            table,
                            uid,
                            "stand",
                            "Stand",
                            true,
                            TableMove::Stand,
                        ))
                        .child(step(
                            cx,
                            table,
                            uid,
                            "double",
                            "Double",
                            hero.len() == 2 && p.gold >= r.bet as f64,
                            TableMove::Double,
                        ))
                })),
            Body::Taba { face } => column()
                .items_center()
                .child(icon("crossed-bones", GOLD, 64.))
                .child(label(format!("The bone lands on {face}."))),
            Body::Runes {
                marked,
                swaps,
                picked,
                ..
            } => {
                let delay = p.rune_swap_seconds(reduced);
                let showing = live && self.town.tables.new_runes && time < 1.2;
                let picking =
                    !self.town.tables.new_runes || time >= 1.35 + delay * swaps.len() as f64;
                let passed = if !live || picking {
                    swaps.len()
                } else if showing {
                    0
                } else {
                    (((time - 1.2) / delay).floor() as usize + 1).min(swaps.len())
                };
                let marked_slot = games::rune_end(*marked, &swaps[..passed]);
                column()
                    .items_center()
                    .child(label(if showing {
                        "Watch the marked stone"
                    } else if live && !picking {
                        "The keeper is shuffling"
                    } else if live {
                        "Pick a stone"
                    } else {
                        "The stone is revealed"
                    }))
                    .child(row().children((0..3).map(|i| {
                        let marked = i == marked_slot && (showing || !live);
                        panel()
                            .items_center()
                            .border_color(rgb(if marked { GOLD } else { BORDER }))
                            .child(icon("rune-stone", if marked { GOLD } else { MUTED }, 46.))
                            .child(step(
                                cx,
                                table,
                                uid,
                                format!("stone-{i}"),
                                format!(
                                    "Stone {}{}",
                                    i + 1,
                                    if *picked == Some(i) { " · Picked" } else { "" }
                                ),
                                live && picking,
                                TableMove::PickRune { index: i },
                            ))
                    })))
            }
            Body::Darts { shots } => {
                let [x, y] = p.darts_aim(time, reduced);
                let board = board_rings(false)
                    .children(shots.iter().map(|s| mark(s.x, s.y, 0xa8dd94)))
                    .children(live.then(|| mark(x, y, GOLD)));
                column()
                    .items_center()
                    .child(board)
                    .child(label(format!(
                        "{}/{} darts · {} points",
                        shots.len(),
                        DATA.games.dart_throws,
                        shots.iter().map(|s| s.points).sum::<u32>()
                    )))
                    .children(live.then(|| {
                        button(
                            cx,
                            "throw-dart",
                            "Throw dart",
                            true,
                            true,
                            move |ui, _, cx| {
                                if let Some(p) = &ui.player {
                                    let [x, y] = p.darts_aim(
                                        ui.town.tables.phase.elapsed().as_secs_f64(),
                                        DisplayPrefs::get(cx).reduce_motion,
                                    );
                                    ui.send(
                                        Request::Game(Command::Table {
                                            order: TableCommand::Move {
                                                table,
                                                round: uid,
                                                turn: TableMove::Dart { x, y },
                                            },
                                        }),
                                        Pending::Stay,
                                        cx,
                                    );
                                }
                            },
                        )
                    }))
            }
            Body::Shoes { shots } => {
                let power = self.town.tables.shoe_power;
                let gauge = p.shoe_gauge(time, power.is_some());
                column()
                    .items_center()
                    .child(
                        board_rings(true)
                            .children(shots.iter().map(|s| mark(s.x * 1.7, s.y * 1.7, 0x2e2417))),
                    )
                    .child(label(format!(
                        "{}/{} throws · {} points",
                        shots.len(),
                        DATA.games.shoe_throws,
                        shots.iter().map(|s| s.points).sum::<u32>()
                    )))
                    .children(live.then(|| gauge_widget(gauge, 0.1)))
                    .children(live.then(|| {
                        button(
                            cx,
                            "shoe-control",
                            if power.is_some() {
                                "Set line and throw"
                            } else {
                                "Set power"
                            },
                            true,
                            true,
                            move |ui, _, cx| {
                                if let Some(p) = &ui.player {
                                    let current = ui.town.tables.shoe_power;
                                    let gauge = p.shoe_gauge(
                                        ui.town.tables.phase.elapsed().as_secs_f64(),
                                        current.is_some(),
                                    );
                                    if let Some(power) = current {
                                        ui.town.tables.shoe_power = None;
                                        ui.send(
                                            Request::Game(Command::Table {
                                                order: TableCommand::Move {
                                                    table,
                                                    round: uid,
                                                    turn: TableMove::Shoe { power, line: gauge },
                                                },
                                            }),
                                            Pending::Stay,
                                            cx,
                                        );
                                    } else {
                                        ui.town.tables.shoe_power = Some(gauge);
                                        ui.town.tables.phase = Instant::now();
                                        cx.notify();
                                    }
                                }
                            },
                        )
                    }))
            }
            Body::Arm {
                rival,
                left,
                at,
                form,
                ..
            } => {
                let foe = &DATA.games.rivals[*rival];
                column()
                    .items_center()
                    .child(
                        row()
                            .child(icon(&p.profile.avatar, GOLD, 38.))
                            .child(label(format!("{:.1}s", left.max(0.))))
                            .child(icon(&foe.icon, 0xe0554b, 38.)),
                    )
                    .child(label(format!(
                        "{} · {}",
                        foe.name,
                        if *form < 0.92 {
                            "Weak form"
                        } else if *form > 1.12 {
                            "Strong form"
                        } else {
                            "Usual form"
                        }
                    )))
                    .child(gauge_widget(*at * 2. - 1., 0.))
                    .children(live.then(|| {
                        step(cx, table, uid, "arm-push", "Push", true, TableMove::ArmPush)
                    }))
            }
            Body::Beer { n } => {
                let sway = Player::beer_sway(time * (1.5 + 0.22 * *n as f64));
                column()
                    .items_center()
                    .child(icon("beer-horn", GOLD, 74.))
                    .child(label(format!(
                        "{} / {} tankards",
                        n, DATA.games.beer_rounds
                    )))
                    .child(gauge_widget(sway, p.beer_zone(*n)))
                    .children(live.then(|| {
                        button(cx, "drink-tankard", "Drink", true, true, {
                            let n = *n;
                            move |ui, _, cx| {
                                let sway = Player::beer_sway(
                                    ui.town.tables.phase.elapsed().as_secs_f64()
                                        * (1.5 + 0.22 * n as f64),
                                );
                                ui.send(
                                    Request::Game(Command::Table {
                                        order: TableCommand::Move {
                                            table,
                                            round: uid,
                                            turn: TableMove::Drink { sway },
                                        },
                                    }),
                                    Pending::Stay,
                                    cx,
                                );
                            }
                        })
                    }))
            }
            Body::Morris { board, .. } => {
                let from = self.town.tables.morris_from;
                let legal = board.legal(Side::Hero);
                column()
                    .items_center()
                    .child(label(if board.placed[Side::Hero as usize] < 3 {
                        "Place a piece"
                    } else {
                        "Move a piece along a line"
                    }))
                    .child(column().gap_1().children((0..3).map(|y| {
                        row().gap_1().children((0..3).map(|x| {
                            let to = y * 3 + x;
                            let own = board.cells[to] == Some(Side::Hero);
                            let placing = board.placed[Side::Hero as usize] < 3;
                            let dest = legal
                                .iter()
                                .any(|m| m.from == if placing { None } else { from } && m.to == to);
                            let sigil = match board.cells[to] {
                                Some(Side::Hero) => "●",
                                Some(Side::Keeper) => "○",
                                None => "·",
                            };
                            button(
                                cx,
                                format!("morris-{to}"),
                                sigil,
                                live && (dest || (own && !placing)),
                                from == Some(to),
                                move |ui, _, cx| {
                                    if own {
                                        ui.town.tables.morris_from = Some(to);
                                        cx.notify();
                                    } else {
                                        ui.town.tables.morris_from = None;
                                        ui.send(
                                            Request::Game(Command::Table {
                                                order: TableCommand::Move {
                                                    table,
                                                    round: uid,
                                                    turn: TableMove::Place {
                                                        from: if placing { None } else { from },
                                                        to,
                                                    },
                                                },
                                            }),
                                            Pending::Stay,
                                            cx,
                                        );
                                    }
                                },
                            )
                            .size(px(62.))
                            .text_xl()
                            .aria_label(format!(
                                "Morris cell {}: {}",
                                to + 1,
                                match board.cells[to] {
                                    Some(Side::Hero) => "Yours",
                                    Some(Side::Keeper) => "Keeper's",
                                    None => "Empty",
                                }
                            ))
                        }))
                    })))
            }
            Body::Bards {
                verses,
                answers,
                scores,
                left,
            } => {
                let turn = scores.len();
                let index = turn.min(verses.len() - 1);
                let verse = &DATA.games.verses[verses[index]];
                let kind = ["good", "flat", "off"];
                column()
                    .child(
                        row()
                            .justify_between()
                            .child(row().child(icon("jester-hat", 0xc58cff, 38.)).child(label(
                                format!("Rival · {}", scores.iter().map(|v| v.rival).sum::<u32>()),
                            )))
                            .child(row().child(icon(&p.profile.avatar, GOLD, 38.)).child(label(
                                format!(
                                    "{} · {}",
                                    p.profile.name,
                                    scores.iter().map(|v| v.points).sum::<u32>()
                                ),
                            ))),
                    )
                    .child(
                        div()
                            .rounded_md()
                            .p_3()
                            .bg(rgb(0xe8dbc0))
                            .text_color(rgb(0x2a2418))
                            .font_family("Georgia")
                            .child(verse["rival"].clone()),
                    )
                    .children(live.then(|| meter(*left / DATA.games.bard_time, GOLD)))
                    .children(live.then(|| {
                        column().children(answers[index].iter().enumerate().map(|(i, &k)| {
                            step(
                                cx,
                                table,
                                uid,
                                format!("verse-{i}"),
                                verse[kind[k]].clone(),
                                true,
                                TableMove::Verse {
                                    pick: Some(i),
                                    verse: turn,
                                },
                            )
                        }))
                    }))
                    .children(scores.last().map(|s| {
                        label(format!(
                            "{} · {} to {}",
                            if s.roar {
                                "The crowd roars!"
                            } else if s.answer == 0 {
                                "Applause!"
                            } else if s.answer == 1 {
                                "A few chuckles"
                            } else {
                                "Boos!"
                            },
                            s.points,
                            s.rival
                        ))
                    }))
            }
        }
    }
}

fn step(
    cx: &Context<GameShell>,
    table: Table,
    round: u64,
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    enabled: bool,
    turn: TableMove,
) -> Stateful<Div> {
    game_button(
        cx,
        id,
        text,
        enabled,
        false,
        Command::Table {
            order: TableCommand::Move { table, round, turn },
        },
    )
}
fn table_help(t: Table) -> &'static str {
    match t {
        Table::Cards => "The keeper stands on 17. A natural pays three to two.",
        Table::Taba => "One throw. The face decides the payout.",
        Table::Runes => "Follow the marked stone through the keeper's swaps.",
        Table::Darts => "Three darts. Time each throw as your aim crosses the board.",
        Table::Shoes => "Set power, then line. Three throws at the stake.",
        Table::Arm => "Push before the rival forces your arm down.",
        Table::Beer => "Drink only while the tankard is steady.",
        Table::Morris => "Place three pieces, then slide along the lines. Three in a row wins.",
        Table::Bards => "Answer the minstrel's jibe with a rhyme before time runs out.",
        Table::Dice => "Two dice each. Double six wins the jackpot.",
    }
}
fn felt() -> Div {
    column()
        .w_full()
        .min_h(px(155.))
        .p_4()
        .rounded_lg()
        .bg(rgb(0x1c392c))
        .border_1()
        .border_color(rgb(0x5d492f))
}
fn card_tile(card: Card, hidden: bool) -> Div {
    let suit = &DATA.games.suit_look[&DATA.games.suits[card.suit]];
    div()
        .size(px(77.))
        .rounded_lg()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .bg(rgb(if hidden { 0x403552 } else { 0xf1e6cd }))
        .border_1()
        .border_color(rgb(0xb09258))
        .text_color(rgb(if hidden { GOLD } else { color(&suit.color) }))
        .text_size(rems(1.35))
        .child(icon(
            if hidden { "crown" } else { &suit.icon },
            if hidden { GOLD } else { color(&suit.color) },
            26.,
        ))
        .child(
            if hidden {
                "?"
            } else {
                &DATA.games.ranks[card.rank]
            }
            .to_owned(),
        )
}
fn dice_face(who: &str, dice: [u64; 2]) -> Div {
    const FACES: [&str; 6] = ["⚀", "⚁", "⚂", "⚃", "⚄", "⚅"];
    panel()
        .child(label(who.to_owned()))
        .child(div().text_3xl().child(format!(
            "{} {}",
            FACES[dice[0] as usize - 1],
            FACES[dice[1] as usize - 1]
        )))
}
fn gauge_widget(value: f64, green: f64) -> Div {
    div()
        .relative()
        .w_full()
        .max_w(px(450.))
        .h(px(18.))
        .bg(rgb(0x70453a))
        .rounded_full()
        .child(
            div()
                .absolute()
                .left(relative((0.5 - green * 0.5) as f32))
                .w(relative(green as f32))
                .h_full()
                .bg(rgb(0x527a52))
                .rounded_full(),
        )
        .child(
            div()
                .absolute()
                .left(relative((0.5 + value * 0.5).clamp(0., 1.) as f32))
                .w(px(4.))
                .h_full()
                .bg(rgb(GOLD)),
        )
}
fn board_rings(shoes: bool) -> Div {
    let colors = [0xa8322a, 0x356b3d, 0x372d26, 0xa8322a, 0x80705b];
    let rings = if shoes {
        &DATA.games.shoe_rings
    } else {
        &DATA.games.dart_rings
    };
    div()
        .relative()
        .size(px(238.))
        .border_1()
        .rounded_full()
        .bg(rgb(if shoes { 0xc4a367 } else { 0x241d19 }))
        .border_color(rgb(0x8a6941))
        .children(rings.iter().enumerate().rev().map(|(i, r)| {
            let size = (r.r * if shoes { 1.7 } else { 1. }).min(0.98) as f32;
            div()
                .absolute()
                .size(relative(size))
                .left(relative((1. - size) / 2.))
                .top(relative((1. - size) / 2.))
                .rounded_full()
                .border_1()
                .border_color(rgb(0x70513d))
                .when(!shoes, |ring| ring.bg(rgb(colors[i])))
        }))
}
fn mark(x: f64, y: f64, ink: u32) -> Div {
    div()
        .absolute()
        .size(px(9.))
        .rounded_full()
        .left(relative((0.5 + x * 0.48).clamp(0.02, 0.96) as f32))
        .top(relative((0.5 + y * 0.48).clamp(0.02, 0.96) as f32))
        .bg(rgb(ink))
}
