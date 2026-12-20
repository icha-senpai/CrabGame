use crabgame_engine::{
    Activity, Command, Draw, FightKind, Player, Profile,
    calendar::Calendar,
    catalog::DATA,
    company::CompanyCommand,
    games::{Body, Card, Table, TableCommand, TableMove, hand_value},
    tavern::{Candidate, CrewRef, Task, TavernCommand, Worker, WorkerStatus},
};

struct DrawValue(f64);
impl Draw for DrawValue {
    fn unit(&mut self) -> f64 {
        self.0
    }
}
fn hero() -> Player {
    Player::new(Profile {
        name: "Fixture".into(),
        ..Profile::default()
    })
    .unwrap()
}
fn worker(spec: &str, action: Option<&str>, prestige: u32) -> Worker {
    Worker {
        person: Candidate {
            uid: 1,
            name: "Hand".into(),
            avatar: "barbarian".into(),
            spec: spec.into(),
            rarity: "common".into(),
            traits: vec![],
            xp: DATA.xp[prestige as usize],
        },
        task: action.map(|a| Task {
            action: a.into(),
            progress: 0.,
        }),
        status: if action.is_some() {
            WorkerStatus::Working
        } else {
            WorkerStatus::Idle
        },
        injured: 0.,
        trip: None,
        made: 0,
        veteran: 0,
    }
}
fn tavern(p: &mut Player, order: TavernCommand, draw: &mut impl Draw) -> Result<(), String> {
    p.apply(Command::Tavern { order }, draw)
}
fn table(p: &mut Player, order: TableCommand, draw: &mut impl Draw) -> Result<(), String> {
    p.apply(Command::Table { order }, draw)
}

#[test]
fn worker_order_matches_all_four_browser_shared_bag_checkpoints() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    for (id, copper, tin, spec, recipe) in [
        ("economy.contention-0", 0, 2, "smith", "bronze_bar"),
        ("economy.contention-1", 1, 2, "smith", "bronze_bar"),
        ("economy.contention-2", 2, 2, "smith", "bronze_bar"),
        (
            "economy.producer-before-consumer",
            0,
            1,
            "miner",
            "copper_ore",
        ),
    ] {
        let mut p = hero();
        p.inventory.insert("copper_ore".into(), 2);
        p.inventory.insert("tin_ore".into(), 2);
        p.auto_chain = false;
        let mut draw = DrawValue(0.99);
        p.apply(
            Command::StartSkill {
                skill: "smithing".into(),
                action: "bronze_bar".into(),
            },
            &mut draw,
        )
        .unwrap();
        if let Some(Activity::Skill(act)) = &mut p.activity {
            act.progress = 2.5;
        }
        p.inventory.insert("copper_ore".into(), copper);
        p.inventory.insert("tin_ore".into(), tin);
        let mut hand = worker(spec, Some(recipe), 1);
        hand.task.as_mut().unwrap().progress = DATA
            .action(hand.person.specialty().skill.as_deref().unwrap(), recipe)
            .unwrap()
            .time
            / hand.person.efficiency();
        p.tavern.workers.push(hand);
        p.advance(0.1, &mut draw);
        let b = &baseline["results"][id]["completed"];
        let status = match p.tavern.workers[0].status {
            WorkerStatus::Working => "working",
            WorkerStatus::NoMaterials => "nomat",
            _ => panic!("{id}"),
        };
        let activity = match &p.activity {
            Some(Activity::Skill(a)) => Some(a.action.as_str()),
            _ => None,
        };
        assert_eq!(activity, b["hero"].as_str(), "{id}");
        assert_eq!(Some(status), b["workerStatus"].as_str(), "{id}");
        assert_eq!(
            p.stats.worker_actions,
            b["workerActions"].as_u64().unwrap_or(0),
            "{id}"
        );
        assert_eq!(Some(p.stats.actions), b["heroActions"].as_u64(), "{id}");
        assert!((p.gold - b["gold"].as_f64().unwrap()).abs() < 1e-10, "{id}");
        assert!(
            (p.skill_xp["smithing"] - b["xp"].as_f64().unwrap()).abs() < 1e-10,
            "{id}"
        );
        for (field, item) in [
            ("bars", "bronze_bar"),
            ("copper", "copper_ore"),
            ("tin", "tin_ore"),
        ] {
            assert_eq!(p.qty(item), b[field].as_u64().unwrap_or(0), "{id}:{field}");
        }
    }
}

#[test]
fn crew_is_excluded_from_party_and_repeat_settles_only_the_old_trip() {
    let mut p = hero();
    p.gold = 25_000.;
    p.tavern.next_id = 1;
    p.tavern.workers.push(worker("adventurer", None, 40));
    let mut draw = DrawValue(0.);
    p.apply(
        Command::Company {
            order: CompanyCommand::Hire {
                role: "squire".into(),
            },
        },
        &mut draw,
    )
    .unwrap();
    let crew = vec![CrewRef::Worker(1), CrewRef::Company("squire".into())];
    let order = || TavernCommand::SendTrip {
        crew: crew.clone(),
        destination: "forest".into(),
        duration: 0,
        repeat: true,
    };
    tavern(&mut p, order(), &mut draw).unwrap();
    assert_eq!(p.party_ready().count(), 0);
    assert!(tavern(&mut p, order(), &mut draw).is_err());
    let old = p.tavern.trips[0].uid;
    p.advance(3601., &mut draw);
    assert!(p.tavern.reports[0].ok);
    assert_eq!(p.tavern.reports[0].gold, 100);
    assert_eq!(p.company.member("squire").unwrap().trust, 3);
    assert_eq!(p.stats.expeditions, 1);
    let next = p.tavern.trips[0].uid;
    assert_ne!(old, next);
    assert_eq!(p.tavern.trips[0].remaining, 3600.);
    let gold = p.gold;
    tavern(&mut p, TavernCommand::RecallTrip { trip: next }, &mut draw).unwrap();
    assert_eq!(p.gold, gold);
    assert_eq!(p.tavern.workers[0].status, WorkerStatus::Idle);
    assert_eq!(p.party_ready().count(), 1);
    p.apply(
        Command::StartCombat {
            kind: FightKind::Dungeon,
            target: "goblin_warren".into(),
        },
        &mut draw,
    )
    .unwrap();
    assert_eq!(p.gold, gold - 28.);
    assert!(matches!(&p.activity, Some(Activity::Combat(f)) if f.party == ["squire"]));
}

#[test]
fn daily_market_and_orders_match_authored_browser_capture() {
    let mut p = hero();
    let mut draw = DrawValue(0.99);
    p.calendar = Calendar::at(1782043200000, 0);
    p.created_at = p.calendar.at;
    p.apply(
        Command::Visit {
            route: "/tavern".into(),
        },
        &mut draw,
    )
    .unwrap();
    let market = p.market();
    assert_eq!(market.len(), 10);
    for (id, price) in [
        ("demon_ashes", 2.15),
        ("mark_of_grace", 1.74),
        ("raw_trout", 2.01),
        ("starweave_cloth", 1.51),
        ("strawberry_seed", 1.8),
        ("blood_rune", 2.24),
        ("snake_leather", 0.75),
        ("flax_seed", 0.61),
        ("rune_bar", 0.71),
        ("raw_salmon", 0.65),
    ] {
        assert_eq!(market[id], price);
    }
    for (order, (id, qty, gold, xp)) in p.tavern.orders.iter().zip([
        ("logs", 160, 774, 1200.),
        ("rune_essence", 200, 1390, 300.),
        ("attack_potion", 200, 12390, 1500.),
    ]) {
        assert_eq!(
            (
                order.item.as_str(),
                order.qty,
                order.gold,
                order.xp,
                order.tokens
            ),
            (id, qty, gold, xp, 2)
        );
    }
    let order = p.tavern.orders[0].clone();
    p.inventory.insert(order.item.clone(), order.qty);
    let claim = || TavernCommand::DeliverOrder {
        index: 0,
        item: order.item.clone(),
        day: "2026-06-21".into(),
    };
    tavern(&mut p, claim(), &mut draw).unwrap();
    assert!(tavern(&mut p, claim(), &mut draw).is_err());
    assert_eq!(p.gold, 50. + order.gold as f64);
    assert_eq!(p.tavern.tokens, 2);
}

#[test]
fn trade_and_container_operations_guard_stock_and_charge_authored_price() {
    let mut p = hero();
    let mut draw = DrawValue(0.);
    p.apply(
        Command::Buy {
            item: "bronze_sword".into(),
            quantity: 1,
        },
        &mut draw,
    )
    .unwrap();
    assert_eq!(p.gold, 10.);
    assert!(
        p.apply(
            Command::Buy {
                item: "bronze_sword".into(),
                quantity: 1
            },
            &mut draw
        )
        .is_err()
    );
    p.locked.insert("shrimp".into());
    assert!(
        p.apply(
            Command::Sell {
                item: "shrimp".into(),
                quantity: 1
            },
            &mut draw
        )
        .is_err()
    );
    p.apply(
        Command::SellMany {
            items: vec![
                "shrimp".into(),
                "bronze_sword".into(),
                "bronze_sword".into(),
            ],
        },
        &mut draw,
    )
    .unwrap();
    assert_eq!((p.qty("shrimp"), p.qty("bronze_sword")), (25, 0));
    p.inventory.insert("coin_pouch".into(), 2);
    let gold = p.gold;
    p.apply(
        Command::OpenChests {
            item: "coin_pouch".into(),
            quantity: 10,
        },
        &mut draw,
    )
    .unwrap();
    assert_eq!(p.qty("coin_pouch"), 0);
    assert_eq!(p.gold, gold + 80.);
}

fn start(p: &mut Player, t: Table, draw: &mut impl Draw) {
    table(
        p,
        TableCommand::Start {
            table: t,
            stake: 20,
            rival: 0,
        },
        draw,
    )
    .unwrap();
}
fn play(p: &mut Player, t: Table, turn: TableMove, draw: &mut impl Draw) -> Result<(), String> {
    let round = p.tavern.games.rows[&t].round.as_ref().unwrap().uid;
    table(
        p,
        TableCommand::Move {
            table: t,
            round,
            turn,
        },
        draw,
    )
}
fn net(p: &Player, t: Table) -> i64 {
    p.tavern.games.rows[&t]
        .round
        .as_ref()
        .unwrap()
        .result
        .as_ref()
        .unwrap()
        .net
}

#[test]
fn all_tables_settle_once_with_original_outcome_rules() {
    let mut p = hero();
    p.gold = 10_000.;
    let mut quiet = DrawValue(0.999);
    let mut low = DrawValue(0.);
    start(&mut p, Table::Dice, &mut quiet);
    assert_eq!(p.tavern.dice.net, 60);
    start(&mut p, Table::Taba, &mut low);
    assert_eq!(net(&p, Table::Taba), 40);
    assert_eq!(
        hand_value(&[
            Card { rank: 0, suit: 0 },
            Card { rank: 0, suit: 1 },
            Card { rank: 8, suit: 0 }
        ]),
        21
    );
    start(&mut p, Table::Cards, &mut quiet);
    let r = p
        .tavern
        .games
        .rows
        .get_mut(&Table::Cards)
        .unwrap()
        .round
        .as_mut()
        .unwrap();
    let Body::Cards {
        hero, keeper, deck, ..
    } = &mut r.body
    else {
        panic!()
    };
    *hero = vec![Card { rank: 4, suit: 0 }, Card { rank: 5, suit: 0 }];
    *keeper = vec![Card { rank: 9, suit: 1 }, Card { rank: 7, suit: 1 }];
    deck.push(Card { rank: 9, suit: 0 });
    play(&mut p, Table::Cards, TableMove::Double, &mut quiet).unwrap();
    assert_eq!(net(&p, Table::Cards), 40);
    assert!(play(&mut p, Table::Cards, TableMove::Hit, &mut quiet).is_err());
    start(&mut p, Table::Darts, &mut quiet);
    for _ in 0..3 {
        play(
            &mut p,
            Table::Darts,
            TableMove::Dart { x: 0., y: 0. },
            &mut quiet,
        )
        .unwrap();
    }
    assert_eq!(net(&p, Table::Darts), 40);
    start(&mut p, Table::Shoes, &mut quiet);
    for _ in 0..3 {
        play(
            &mut p,
            Table::Shoes,
            TableMove::Shoe {
                power: 0.,
                line: 0.,
            },
            &mut quiet,
        )
        .unwrap();
    }
    assert_eq!(net(&p, Table::Shoes), 60);
    start(&mut p, Table::Runes, &mut low);
    play(
        &mut p,
        Table::Runes,
        TableMove::PickRune { index: 1 },
        &mut low,
    )
    .unwrap();
    assert_eq!(net(&p, Table::Runes), 32);
    start(&mut p, Table::Beer, &mut quiet);
    for _ in 0..12 {
        play(
            &mut p,
            Table::Beer,
            TableMove::Drink { sway: 0. },
            &mut quiet,
        )
        .unwrap();
    }
    assert_eq!(net(&p, Table::Beer), 0);
    start(&mut p, Table::Morris, &mut quiet);
    assert!(
        play(
            &mut p,
            Table::Morris,
            TableMove::Place { from: None, to: 4 },
            &mut quiet
        )
        .is_err()
    );
    play(
        &mut p,
        Table::Morris,
        TableMove::Place { from: None, to: 0 },
        &mut quiet,
    )
    .unwrap();
    let Body::Morris { board, .. } = &p.tavern.games.rows[&Table::Morris]
        .round
        .as_ref()
        .unwrap()
        .body
    else {
        panic!()
    };
    assert_eq!(board.placed, [1, 1]);
    start(&mut p, Table::Arm, &mut low);
    let mut now = 1000;
    for _ in 0..14 {
        p.calendar.at = now;
        play(&mut p, Table::Arm, TableMove::ArmPush, &mut low).unwrap();
        now += 150;
    }
    assert_eq!(p.arm_top(), 1);
    assert_eq!(net(&p, Table::Arm), 16);
    start(&mut p, Table::Bards, &mut low);
    for verse in 0..3 {
        let Body::Bards { answers, .. } = &p.tavern.games.rows[&Table::Bards]
            .round
            .as_ref()
            .unwrap()
            .body
        else {
            panic!()
        };
        let pick = answers[verse].iter().position(|i| *i == 0).unwrap();
        play(
            &mut p,
            Table::Bards,
            TableMove::Verse {
                pick: Some(pick),
                verse,
            },
            &mut low,
        )
        .unwrap();
    }
    assert_eq!(net(&p, Table::Bards), 20);
}

#[test]
fn open_round_reloads_without_a_second_stake() {
    let mut p = hero();
    let mut quiet = DrawValue(0.99);
    start(&mut p, Table::Morris, &mut quiet);
    play(
        &mut p,
        Table::Morris,
        TableMove::Place { from: None, to: 0 },
        &mut quiet,
    )
    .unwrap();
    let encoded = serde_json::to_string(&p).unwrap();
    let mut restored: Player = serde_json::from_str(&encoded).unwrap();
    restored.leave_tables(&mut quiet);
    assert_eq!(restored.gold, 30.);
    assert!(
        table(
            &mut restored,
            TableCommand::Start {
                table: Table::Morris,
                stake: 20,
                rival: 0
            },
            &mut quiet
        )
        .is_err()
    );
    assert_eq!(restored.gold, 30.);
    assert!(
        restored.tavern.games.rows[&Table::Morris]
            .round
            .as_ref()
            .unwrap()
            .result
            .is_none()
    );
}
