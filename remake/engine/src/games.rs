//! Authoritative table rounds. The GPUI client supplies aim, timing and chosen moves,
//! never a prize amount or a claim that a round was won.
use crate::{
    Draw, Player,
    catalog::{DATA, Mods},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRules {
    pub ranks: Vec<String>,
    pub suits: Vec<String>,
    pub suit_look: BTreeMap<String, Suit>,
    pub blackjack: u32,
    pub keeper_stands: u32,
    pub natural_pays: f64,
    pub dart_rings: Vec<Ring>,
    pub dart_throws: usize,
    pub dart_pays: Vec<PayBand>,
    pub bone_faces: Vec<Face>,
    pub rivals: Vec<Rival>,
    pub arm_form: [f64; 2],
    pub arm_time: f64,
    pub arm_press: f64,
    pub recent: usize,
    pub beer_rounds: usize,
    pub beer_fails: Vec<f64>,
    pub morris_lines: Vec<[usize; 3]>,
    pub morris_links: Vec<Vec<usize>>,
    pub morris_max_moves: u32,
    pub morris_pays: f64,
    pub rune_swaps: usize,
    pub rune_pays: f64,
    pub shoe_throws: usize,
    pub shoe_rings: Vec<Ring>,
    pub shoe_pays: Vec<PayBand>,
    pub verses: Vec<BTreeMap<String, String>>,
    pub bard_rounds: usize,
    pub bard_time: f64,
    pub bard_scores: Mods,
    pub bard_roar: f64,
    pub bard_rival: Vec<f64>,
    pub bard_pays: f64,
}
#[derive(Deserialize)]
pub struct Suit {
    pub icon: String,
    pub color: String,
}
#[derive(Deserialize)]
pub struct Ring {
    pub id: Option<String>,
    pub r: f64,
    pub pts: u32,
}
#[derive(Deserialize)]
pub struct PayBand {
    pub min: u32,
    pub mult: f64,
}
#[derive(Deserialize)]
pub struct Face {
    pub id: String,
    pub p: f64,
    pub mult: f64,
}
#[derive(Deserialize)]
pub struct Rival {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub force: f64,
    pub mult: f64,
    pub str: u32,
    pub share: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Table {
    Cards,
    Dice,
    Taba,
    Runes,
    Darts,
    Shoes,
    Arm,
    Beer,
    Morris,
    Bards,
}
impl Table {
    pub const ALL: [Self; 10] = [
        Self::Cards,
        Self::Dice,
        Self::Taba,
        Self::Runes,
        Self::Darts,
        Self::Shoes,
        Self::Arm,
        Self::Beer,
        Self::Morris,
        Self::Bards,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Cards => "Twenty-One",
            Self::Dice => "Dice",
            Self::Taba => "Knucklebone",
            Self::Runes => "Rune stones",
            Self::Darts => "Darts",
            Self::Shoes => "Horseshoes",
            Self::Arm => "Arm wrestling",
            Self::Beer => "Drinking contest",
            Self::Morris => "Morris",
            Self::Bards => "Bards' duel",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Cards => "crown",
            Self::Dice => "perspective-dice-six-faces-random",
            Self::Taba => "crossed-bones",
            Self::Runes => "rune-stone",
            Self::Darts => "archery-target",
            Self::Shoes => "horseshoe",
            Self::Arm => "biceps",
            Self::Beer => "beer-horn",
            Self::Morris => "stone-block",
            Self::Bards => "lyre",
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tables {
    pub active: Option<Table>,
    pub rows: BTreeMap<Table, Record>,
    pub beaten: BTreeMap<String, u64>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Record {
    pub played: u64,
    pub won: u64,
    pub net: i64,
    pub recent: Vec<i64>,
    pub best: u32,
    pub round: Option<Round>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Round {
    pub uid: u64,
    pub bet: u64,
    pub body: Body,
    pub result: Option<Outcome>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcome {
    pub label: String,
    pub net: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Body {
    Cards {
        deck: Vec<Card>,
        hero: Vec<Card>,
        keeper: Vec<Card>,
        doubled: bool,
    },
    Taba {
        face: String,
    },
    Runes {
        marked: usize,
        swaps: Vec<[usize; 2]>,
        picked: Option<usize>,
        at: i64,
    },
    Darts {
        shots: Vec<Shot>,
    },
    Shoes {
        shots: Vec<Shot>,
    },
    Arm {
        rival: usize,
        form: f64,
        at: f64,
        left: f64,
        last_press: Option<i64>,
    },
    Beer {
        n: usize,
    },
    Morris {
        board: MorrisBoard,
        last: Option<MorrisMove>,
    },
    Bards {
        verses: Vec<usize>,
        answers: Vec<[usize; 3]>,
        scores: Vec<BardScore>,
        left: f64,
    },
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Card {
    pub rank: usize,
    pub suit: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shot {
    pub x: f64,
    pub y: f64,
    pub points: u32,
    pub ring: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BardScore {
    pub answer: usize,
    pub roar: bool,
    pub points: u32,
    pub rival: u32,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct MorrisBoard {
    pub cells: [Option<Side>; 9],
    pub placed: [usize; 2],
    pub moves: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Hero,
    Keeper,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MorrisMove {
    pub from: Option<usize>,
    pub to: usize,
}
const ANSWERS: [&str; 3] = ["good", "flat", "off"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum TableCommand {
    Select {
        table: Option<Table>,
    },
    Start {
        table: Table,
        stake: u64,
        rival: usize,
    },
    Move {
        table: Table,
        round: u64,
        turn: TableMove,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "move", rename_all = "snake_case")]
pub enum TableMove {
    Hit,
    Stand,
    Double,
    PickRune { index: usize },
    Dart { x: f64, y: f64 },
    Shoe { power: f64, line: f64 },
    ArmPush,
    Drink { sway: f64 },
    Place { from: Option<usize>, to: usize },
    Verse { pick: Option<usize>, verse: usize },
}

fn shuffle<T>(rows: &mut [T], draw: &mut impl Draw) {
    for i in (1..rows.len()).rev() {
        rows.swap(i, draw.integer([0, i as u64]) as usize);
    }
}
pub fn hand_value(cards: &[Card]) -> u32 {
    let mut sum = 0;
    let mut aces = 0;
    for c in cards {
        if c.rank == 0 {
            sum += 11;
            aces += 1;
        } else {
            sum += (c.rank as u32 + 1).min(10);
        }
    }
    while sum > DATA.games.blackjack && aces > 0 {
        aces -= 1;
        sum -= 10;
    }
    sum
}
fn natural(cards: &[Card]) -> bool {
    cards.len() == 2 && hand_value(cards) == DATA.games.blackjack
}
pub fn rune_end(mut index: usize, swaps: &[[usize; 2]]) -> usize {
    for &[a, b] in swaps {
        if index == a {
            index = b;
        } else if index == b {
            index = a;
        }
    }
    index
}
impl MorrisBoard {
    pub fn winner(&self) -> Option<Side> {
        DATA.games.morris_lines.iter().find_map(|&[a, b, c]| {
            self.cells[a]
                .filter(|_| self.cells[a] == self.cells[b] && self.cells[b] == self.cells[c])
        })
    }
    pub fn legal(&self, side: Side) -> Vec<MorrisMove> {
        let mut moves = Vec::new();
        if self.placed[side as usize] < 3 {
            let empty = self.cells.iter().all(Option::is_none);
            moves.extend(
                (0..9)
                    .filter(|&i| self.cells[i].is_none() && !(empty && i == 4))
                    .map(|to| MorrisMove { from: None, to }),
            );
        } else {
            for i in 0..9 {
                if self.cells[i] == Some(side) {
                    moves.extend(
                        DATA.games.morris_links[i]
                            .iter()
                            .copied()
                            .filter(|&j| self.cells[j].is_none())
                            .map(|to| MorrisMove { from: Some(i), to }),
                    );
                }
            }
        }
        moves
    }
    fn apply(&mut self, side: Side, step: MorrisMove) {
        if let Some(from) = step.from {
            self.cells[from] = None;
        } else {
            self.placed[side as usize] += 1;
        }
        self.cells[step.to] = Some(side);
    }
    fn score(self, side: Side, depth: i32) -> i32 {
        if let Some(w) = self.winner() {
            return if w == Side::Keeper {
                10 + depth
            } else {
                -10 - depth
            };
        }
        if depth == 0 {
            return 0;
        }
        let next = if side == Side::Keeper {
            Side::Hero
        } else {
            Side::Keeper
        };
        let scores = self.legal(side).into_iter().map(|step| {
            let mut board = self;
            board.apply(side, step);
            board.score(next, depth - 1)
        });
        if side == Side::Keeper {
            scores.max().unwrap_or(0)
        } else {
            scores.min().unwrap_or(0)
        }
    }
    fn keeper(&mut self, draw: &mut impl Draw) -> Option<MorrisMove> {
        let scored: Vec<_> = self
            .legal(Side::Keeper)
            .into_iter()
            .map(|step| {
                let mut board = *self;
                board.apply(Side::Keeper, step);
                (step, board.score(Side::Hero, 4))
            })
            .collect();
        let top = scored.iter().map(|row| row.1).max()?;
        let chance = draw.unit();
        let pool: Vec<_> = scored
            .iter()
            .filter(|(_, score)| chance < 0.15 || *score == top)
            .map(|(step, _)| *step)
            .collect();
        let step = pool[draw.integer([0, (pool.len() - 1) as u64]) as usize];
        self.apply(Side::Keeper, step);
        Some(step)
    }
}

impl Player {
    pub fn arm_top(&self) -> usize {
        DATA.games
            .rivals
            .iter()
            .rposition(|r| self.tavern.games.beaten.contains_key(&r.id))
            .map_or(0, |i| i + 1)
            .min(DATA.games.rivals.len() - 1)
    }
    pub fn bet_limit(&self, table: Table, rival: usize) -> u64 {
        let limit = self.tavern.definition().max_bet;
        let table_limit = if table == Table::Arm {
            DATA.games
                .rivals
                .get(rival)
                .map_or(0, |r| (limit as f64 * r.share).floor().max(10.) as u64)
        } else {
            limit
        };
        (self.gold as u64).min(table_limit)
    }
    pub fn beer_zone(&self, n: usize) -> f64 {
        ((0.2 + 0.14 * f64::from(self.level("hitpoints")) / 99.) * (1. - 0.06 * n as f64)).max(0.06)
    }
    pub fn darts_aim(&self, seconds: f64, reduced: bool) -> [f64; 2] {
        let steady = f64::from(self.level("ranged")) / 99.;
        let reach = 0.95 - 0.45 * steady;
        let pace = (1.9 - 0.8 * steady) * if reduced { 0.6 } else { 1. };
        [
            reach * (pace * seconds).sin(),
            0.9 * reach * (pace * 1.37 * seconds + 1.1).sin(),
        ]
    }
    pub fn shoe_gauge(&self, seconds: f64, line: bool) -> f64 {
        let pace =
            (1. - 0.35 * f64::from(self.level("agility")) / 99.) * if line { 1.15 } else { 1. };
        (std::f64::consts::TAU * pace * seconds).sin()
    }
    pub fn beer_sway(phase: f64) -> f64 {
        (phase * 2.1).sin() * 0.75 + (phase * 3.3 + 1.).sin() * 0.25
    }
    pub fn rune_swap_seconds(&self, reduced: bool) -> f64 {
        (0.42 + 0.28 * f64::from(self.level("runecrafting")) / 99.) * if reduced { 1.4 } else { 1. }
    }
    pub fn leave_tables(&mut self, draw: &mut impl Draw) {
        self.tavern.games.active = None;
        let mut arm = self
            .tavern
            .games
            .rows
            .remove(&Table::Arm)
            .unwrap_or_default();
        if arm.round.as_ref().is_some_and(|r| r.result.is_none()) {
            self.settle_table(&mut arm, "Forfeited", 0., draw);
        }
        if arm.round.is_some() {
            self.tavern.games.rows.insert(Table::Arm, arm);
        }
        let mut bards = self
            .tavern
            .games
            .rows
            .remove(&Table::Bards)
            .unwrap_or_default();
        while bards.round.as_ref().is_some_and(|r| r.result.is_none()) {
            self.answer_bard(&mut bards, None, draw);
        }
        if bards.round.is_some() {
            self.tavern.games.rows.insert(Table::Bards, bards);
        }
    }
    pub(crate) fn tick_open_tables(&mut self, dt: f64, draw: &mut impl Draw) {
        let Some(active @ (Table::Arm | Table::Bards)) = self.tavern.games.active else {
            return;
        };
        let Some(mut game) = self.tavern.games.rows.remove(&active) else {
            return;
        };
        if let Some(r) = game.round.as_mut().filter(|r| r.result.is_none()) {
            match &mut r.body {
                Body::Arm {
                    rival,
                    form,
                    at,
                    left,
                    ..
                } => {
                    let now = (DATA.games.arm_time - *left) * 1000.;
                    let surge = 1. + 0.6 * ((now / 420.).sin() * (now / 1030.).sin()).max(0.);
                    *at = (*at - DATA.games.rivals[*rival].force * *form * surge * dt).max(0.);
                    *left -= dt;
                    if *at <= 0. || *left <= 0. {
                        let won = *at > 0.5;
                        self.finish_arm(&mut game, won, draw);
                    }
                }
                Body::Bards { left, .. } => {
                    *left -= dt;
                    if *left <= 0. {
                        self.answer_bard(&mut game, None, draw);
                    }
                }
                _ => {}
            }
        }
        self.tavern.games.rows.insert(active, game);
    }

    pub(crate) fn command_table(
        &mut self,
        cmd: TableCommand,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        match cmd {
            TableCommand::Select { table } => {
                if self.tavern.games.active != table {
                    self.leave_tables(draw);
                    self.tavern.games.active = table;
                }
                Ok(())
            }
            TableCommand::Start {
                table,
                stake,
                rival,
            } => self.start_table(table, stake, rival, draw),
            TableCommand::Move { table, round, turn } => {
                let Some(mut game) = self.tavern.games.rows.remove(&table) else {
                    return Err("No round in progress.".into());
                };
                let result = if game
                    .round
                    .as_ref()
                    .is_some_and(|r| r.uid == round && r.result.is_none())
                {
                    self.table_turn(&mut game, turn, draw)
                } else {
                    Err("This round has already ended or changed.".into())
                };
                self.tavern.games.rows.insert(table, game);
                result
            }
        }
    }
    fn start_table(
        &mut self,
        table: Table,
        bet: u64,
        rival: usize,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        if bet < 10
            || bet > self.bet_limit(table, rival)
            || (table == Table::Arm && rival > self.arm_top())
        {
            return Err("That bet or rival is outside the table's limits.".into());
        }
        if self
            .tavern
            .games
            .rows
            .get(&table)
            .and_then(|g| g.round.as_ref())
            .is_some_and(|r| r.result.is_none())
        {
            return Err("Finish the open round first.".into());
        }
        if self.tavern.games.active != Some(table) {
            self.leave_tables(draw);
            self.tavern.games.active = Some(table);
        }
        if table == Table::Dice {
            return self.dice(bet, draw);
        }
        let mut game = self.tavern.games.rows.remove(&table).unwrap_or_default();
        self.gold -= bet as f64;
        self.tavern.next_id += 1;
        let rules = &DATA.games;
        let mut immediate = None;
        let body = match table {
            Table::Cards => {
                let mut deck: Vec<_> = (0..rules.suits.len())
                    .flat_map(|suit| (0..rules.ranks.len()).map(move |rank| Card { rank, suit }))
                    .collect();
                shuffle(&mut deck, draw);
                let hero = vec![deck.pop().unwrap(), deck.pop().unwrap()];
                let keeper = vec![deck.pop().unwrap(), deck.pop().unwrap()];
                if natural(&hero) || natural(&keeper) {
                    immediate = Some(card_outcome(bet, &hero, &keeper));
                }
                Body::Cards {
                    deck,
                    hero,
                    keeper,
                    doubled: false,
                }
            }
            Table::Taba => {
                let mut x = draw.unit();
                let face = rules
                    .bone_faces
                    .iter()
                    .find(|face| {
                        if x < face.p {
                            true
                        } else {
                            x -= face.p;
                            false
                        }
                    })
                    .unwrap_or_else(|| rules.bone_faces.last().expect("knucklebone faces"));
                immediate = Some((face.id.as_str(), bet as f64 * face.mult));
                Body::Taba {
                    face: face.id.clone(),
                }
            }
            Table::Darts => Body::Darts { shots: vec![] },
            Table::Shoes => Body::Shoes { shots: vec![] },
            Table::Runes => {
                let swaps = (0..rules.rune_swaps)
                    .map(|_| {
                        let a = draw.integer([0, 2]) as usize;
                        [a, (a + draw.integer([1, 2]) as usize) % 3]
                    })
                    .collect();
                Body::Runes {
                    marked: draw.integer([0, 2]) as usize,
                    swaps,
                    picked: None,
                    at: self.calendar.at,
                }
            }
            Table::Morris => Body::Morris {
                board: MorrisBoard::default(),
                last: None,
            },
            Table::Beer => Body::Beer { n: 0 },
            Table::Arm => {
                let [lo, hi] = rules.arm_form;
                let form = ((lo + draw.unit() * (hi - lo)) * 1000.).round() / 1000.;
                Body::Arm {
                    rival,
                    form,
                    at: 0.5,
                    left: rules.arm_time,
                    last_press: None,
                }
            }
            Table::Bards => {
                let mut verses: Vec<_> = (0..rules.verses.len()).collect();
                shuffle(&mut verses, draw);
                verses.truncate(rules.bard_rounds);
                let answers = verses
                    .iter()
                    .map(|_| {
                        let mut order = [0, 1, 2];
                        shuffle(&mut order, draw);
                        order
                    })
                    .collect();
                Body::Bards {
                    verses,
                    answers,
                    scores: vec![],
                    left: rules.bard_time,
                }
            }
            Table::Dice => unreachable!("handled before stake"),
        };
        game.round = Some(Round {
            uid: self.tavern.next_id,
            bet,
            body,
            result: None,
        });
        if let Some((label, back)) = immediate {
            self.settle_table(&mut game, label, back, draw);
        }
        self.tavern.games.rows.insert(table, game);
        Ok(())
    }

    fn table_turn(
        &mut self,
        game: &mut Record,
        op: TableMove,
        draw: &mut impl Draw,
    ) -> Result<(), String> {
        let r = game.round.as_mut().expect("open round");
        let rules = &DATA.games;
        let pay = match (&mut r.body, op) {
            (
                Body::Cards {
                    deck,
                    hero,
                    keeper,
                    doubled,
                },
                op @ (TableMove::Hit | TableMove::Stand | TableMove::Double),
            ) => {
                if matches!(op, TableMove::Double) {
                    if hero.len() != 2 || self.gold < r.bet as f64 {
                        return Err("You cannot double this hand.".into());
                    }
                    self.gold -= r.bet as f64;
                    r.bet *= 2;
                    *doubled = true;
                }
                if !matches!(op, TableMove::Stand) {
                    hero.push(deck.pop().expect("cards remaining"));
                }
                if matches!(op, TableMove::Hit) && hand_value(hero) < rules.blackjack {
                    return Ok(());
                }
                if hand_value(hero) <= rules.blackjack {
                    while hand_value(keeper) < rules.keeper_stands {
                        keeper.push(deck.pop().expect("cards remaining"));
                    }
                }
                Some(card_outcome(r.bet, hero, keeper))
            }
            (
                Body::Runes {
                    marked,
                    swaps,
                    picked,
                    ..
                },
                TableMove::PickRune { index },
            ) if index < 3 => {
                *picked = Some(index);
                Some(if index == rune_end(*marked, swaps) {
                    ("Win", r.bet as f64 * rules.rune_pays)
                } else {
                    ("Loss", 0.)
                })
            }
            (Body::Darts { shots }, TableMove::Dart { x, y }) if unit(x) && unit(y) => {
                shots.push(score_shot(x, y, &rules.dart_rings));
                score_band(
                    shots,
                    rules.dart_throws,
                    &rules.dart_pays,
                    &mut game.best,
                    r.bet,
                )
            }
            (Body::Shoes { shots }, TableMove::Shoe { power, line })
                if unit(power) && unit(line) =>
            {
                let x = line * 0.45 + (draw.unit() - 0.5) * 0.05;
                let y = power * 0.45 + (draw.unit() - 0.5) * 0.05;
                shots.push(score_shot(x, y, &rules.shoe_rings));
                score_band(
                    shots,
                    rules.shoe_throws,
                    &rules.shoe_pays,
                    &mut game.best,
                    r.bet,
                )
            }
            (Body::Beer { n }, TableMove::Drink { sway }) if unit(sway) => {
                if sway.abs() > self.beer_zone(*n) {
                    Some(("Spill", 0.))
                } else {
                    *n += 1;
                    game.best = game.best.max(*n as u32);
                    if draw.unit() < rules.beer_fails[*n] {
                        Some(("Win", r.bet as f64 * 2.))
                    } else if *n >= rules.beer_rounds {
                        Some(("Tie", r.bet as f64))
                    } else {
                        None
                    }
                }
            }
            (Body::Arm { at, last_press, .. }, TableMove::ArmPush) => {
                if last_press
                    .is_some_and(|last| (self.calendar.at - last) as f64 / 1000. < rules.arm_press)
                {
                    return Ok(());
                }
                *last_press = Some(self.calendar.at);
                *at = (*at + 0.035 + 0.045 * f64::from(self.level("strength")) / 99.).min(1.);
                if *at >= 1. {
                    self.finish_arm(game, true, draw);
                }
                return Ok(());
            }
            (Body::Morris { board, last }, TableMove::Place { from, to }) => {
                let step = MorrisMove { from, to };
                if !board.legal(Side::Hero).contains(&step) {
                    return Err("You cannot move there.".into());
                }
                board.apply(Side::Hero, step);
                board.moves += 1;
                if board.winner().is_some() {
                    Some(("Win", r.bet as f64 * rules.morris_pays))
                } else {
                    *last = board.keeper(draw);
                    if board.winner().is_some() {
                        Some(("Loss", 0.))
                    } else if board.moves >= rules.morris_max_moves {
                        Some(("Draw", r.bet as f64))
                    } else {
                        None
                    }
                }
            }
            (Body::Bards { scores, .. }, TableMove::Verse { pick, verse })
                if scores.len() == verse && pick.is_none_or(|i| i < 3) =>
            {
                self.answer_bard(game, pick, draw);
                return Ok(());
            }
            _ => return Err("That move is not available.".into()),
        };
        if let Some((label, back)) = pay {
            self.settle_table(game, label, back, draw);
        }
        Ok(())
    }
    fn answer_bard(&mut self, game: &mut Record, pick: Option<usize>, draw: &mut impl Draw) {
        let r = game.round.as_mut().expect("bards round");
        let Body::Bards {
            answers,
            scores,
            left,
            ..
        } = &mut r.body
        else {
            return;
        };
        let rules = &DATA.games;
        let answer = pick.map_or(2, |i| answers[scores.len()][i]);
        let roar = answer == 0 && draw.unit() < rules.bard_roar;
        let points = rules.bard_scores[ANSWERS[answer]] as u32 + u32::from(roar);
        let mut x = draw.unit();
        let rival = rules
            .bard_rival
            .iter()
            .position(|&p| {
                if x < p {
                    true
                } else {
                    x -= p;
                    false
                }
            })
            .map_or(3, |i| i as u32 + 1);
        scores.push(BardScore {
            answer,
            points,
            rival,
            roar,
        });
        *left = rules.bard_time;
        if scores.len() < rules.bard_rounds {
            return;
        }
        let hero: u32 = scores.iter().map(|s| s.points).sum();
        let keeper: u32 = scores.iter().map(|s| s.rival).sum();
        let back = if hero > keeper {
            r.bet as f64 * rules.bard_pays
        } else if hero == keeper {
            r.bet as f64
        } else {
            0.
        };
        self.settle_table(
            game,
            if hero > keeper {
                "Win"
            } else if hero == keeper {
                "Tie"
            } else {
                "Loss"
            },
            back,
            draw,
        );
    }
    fn finish_arm(&mut self, game: &mut Record, won: bool, draw: &mut impl Draw) {
        let r = game.round.as_ref().expect("arm round");
        let Body::Arm { rival, .. } = r.body else {
            return;
        };
        let r_v = &DATA.games.rivals[rival];
        let back = if won {
            *self.tavern.games.beaten.entry(r_v.id.clone()).or_default() += 1;
            r.bet as f64 * r_v.mult
        } else {
            0.
        };
        self.settle_table(game, if won { "Win" } else { "Loss" }, back, draw);
    }
    fn settle_table(&mut self, game: &mut Record, label: &str, back: f64, draw: &mut impl Draw) {
        let r = game.round.as_mut().expect("settled round");
        let back = back.floor() as u64;
        let net = back as i64 - r.bet as i64;
        self.gold += back as f64;
        if net > 0 {
            game.won += 1;
            self.stats.earned += net as u64;
        }
        game.net += net;
        game.played += 1;
        game.recent.insert(0, net);
        game.recent.truncate(DATA.games.recent);
        r.result = Some(Outcome {
            label: label.into(),
            net,
        });
        self.roll_pet(|s| s.dice, 1., draw);
    }
}

fn unit(n: f64) -> bool {
    (-1. ..=1.).contains(&n)
}
fn score_shot(x: f64, y: f64, rings: &[Ring]) -> Shot {
    let ring = rings.iter().find(|r| x.hypot(y) <= r.r);
    Shot {
        x,
        y,
        points: ring.map_or(0, |r| r.pts),
        ring: ring.and_then(|r| r.id.clone()),
    }
}
fn score_band(
    shots: &[Shot],
    needed: usize,
    bands: &[PayBand],
    best: &mut u32,
    bet: u64,
) -> Option<(&'static str, f64)> {
    if shots.len() < needed {
        return None;
    }
    let total = shots.iter().map(|s| s.points).sum();
    *best = (*best).max(total);
    let mult = bands.iter().find(|p| total >= p.min).map_or(0., |p| p.mult);
    Some((
        if mult > 1. {
            "Win"
        } else if mult == 1. {
            "Even"
        } else {
            "Loss"
        },
        bet as f64 * mult,
    ))
}
fn card_outcome(bet: u64, hero: &[Card], keeper: &[Card]) -> (&'static str, f64) {
    let (a, b) = (hand_value(hero), hand_value(keeper));
    let n = DATA.games.blackjack;
    let (label, mult) = if natural(hero) && natural(keeper) {
        ("Push", 1.)
    } else if natural(hero) {
        ("Natural", 1. + DATA.games.natural_pays)
    } else if natural(keeper) {
        ("Keeper natural", 0.)
    } else if a > n {
        ("Bust", 0.)
    } else if b > n {
        ("Keeper bust", 2.)
    } else if a > b {
        ("Win", 2.)
    } else if a == b {
        ("Push", 1.)
    } else {
        ("Loss", 0.)
    };
    (label, bet as f64 * mult)
}
