use crabgame_engine::{Activity, Command, Draw, FightKind, Player, Profile, catalog::DATA};

struct Quiet;
impl Draw for Quiet {
    fn unit(&mut self) -> f64 {
        0.99
    }
}

fn hero() -> Player {
    Player::new(Profile {
        name: "  Rowan  ".into(),
        ..Profile::default()
    })
    .unwrap()
}
fn visit(p: &mut Player, route: &str) {
    p.apply(
        Command::Visit {
            route: route.into(),
        },
        &mut Quiet,
    )
    .unwrap();
}
fn start(p: &mut Player, skill: &str, id: &str) {
    p.apply(
        Command::StartSkill {
            skill: skill.into(),
            action: id.into(),
        },
        &mut Quiet,
    )
    .unwrap();
}

#[test]
fn clean_browser_start_contract() {
    let p = hero();
    assert_eq!(p.profile.name, "Rowan");
    assert_eq!(p.gold, 50.);
    assert_eq!(p.hp, 14.);
    assert_eq!(p.inventory.len(), 2);
    assert_eq!(p.qty("shrimp"), 25);
    assert_eq!(p.qty("potato_seed"), 6);
    assert_eq!(p.equipment["weapon"], "bronze_sword");
    assert_eq!(p.equipment["shield"], "bronze_shield");
    assert_eq!(p.tools["pickaxe"], "bronze_pickaxe");
    assert_eq!(p.tools["axe"], "bronze_axe");
    assert_eq!(p.tools["rod"], "rod");
    assert_eq!(
        (
            p.level("attack"),
            p.level("strength"),
            p.level("defense"),
            p.level("hitpoints")
        ),
        (5, 5, 3, 10)
    );
    assert!(p.activity.is_none());
}

#[test]
fn every_creator_choice_can_save() {
    for role in &DATA.roles {
        for race in &DATA.races {
            for origin in &DATA.origins {
                let p = Player::new(Profile {
                    name: "Adventurer".into(),
                    role: role.id.clone(),
                    race: race.id.clone(),
                    origin: origin.id.clone(),
                    gradual: false,
                    ..Profile::default()
                })
                .unwrap();
                assert_eq!(p.gold, 50. + role.gold + origin.gold);
                assert_eq!(p.hp, p.max_hp());
                assert!(!p.tutorial.done);
            }
        }
    }
}

#[test]
fn first_ore_then_smelt_and_enter_dawn_meadows() {
    let mut p = hero();
    visit(&mut p, "/inventory");
    assert_eq!(p.tutorial.step, 0);
    visit(&mut p, "/skill/mining");
    start(&mut p, "mining", "copper_ore");
    assert_eq!(p.tutorial_progress(), Some((0, 10)));
    p.advance(2.8, &mut Quiet);
    assert_eq!(p.qty("copper_ore"), 0);
    p.advance(0.01, &mut Quiet);
    assert_eq!(p.qty("copper_ore"), 1);
    assert!((p.skill_xp["mining"] - 8.064).abs() < 1e-8);
    assert!((p.mastery["mining/copper_ore"] - 11.11).abs() < 1e-8);
    start(&mut p, "mining", "tin_ore");
    p.catch_up(26., &mut Quiet);
    assert_eq!(p.tutorial.step, 3);
    visit(&mut p, "/skill/smithing");
    start(&mut p, "smithing", "bronze_bar");
    p.catch_up(2.6, &mut Quiet);
    assert_eq!(p.qty("bronze_bar"), 1);
    assert_eq!(p.qty("copper_ore"), 0);
    visit(&mut p, "/inventory");
    visit(&mut p, "/combat");
    p.apply(
        Command::StartCombat {
            kind: FightKind::Area,
            target: "chicken".into(),
        },
        &mut Quiet,
    )
    .unwrap();
    assert_eq!(p.tutorial.step, 8);
    assert!(matches!(p.activity, Some(Activity::Combat(_))));
    assert_eq!(p.gold, 50.);
}

#[test]
fn partial_action_survives_persistence_without_regranting_the_kit() {
    let mut p = hero();
    start(&mut p, "mining", "copper_ore");
    p.advance(2.5, &mut Quiet);
    let encoded = serde_json::to_string(&p).unwrap();
    let mut reopened: Player = serde_json::from_str(&encoded).unwrap();
    let recap = reopened.catch_up(0.5, &mut Quiet);
    assert_eq!(recap.items["copper_ore"], 1);
    assert_eq!(reopened.catch_up(0., &mut Quiet).items.len(), 0);
    assert_eq!(reopened.qty("shrimp"), 25);
    assert_eq!(reopened.qty("potato_seed"), 6);
}

#[test]
fn quest_claim_does_not_pay_twice() {
    let mut p = hero();
    p.apply(
        Command::AcceptQuest {
            id: "first_steps".into(),
        },
        &mut Quiet,
    )
    .unwrap();
    let claim = || Command::CompleteQuest {
        id: "first_steps".into(),
    };
    assert!(p.apply(claim(), &mut Quiet).is_err());
    for ore in ["copper_ore", "tin_ore"] {
        start(&mut p, "mining", ore);
        p.catch_up(29., &mut Quiet);
    }
    p.apply(claim(), &mut Quiet).unwrap();
    assert!(p.apply(claim(), &mut Quiet).is_err());
    assert_eq!(p.gold, 200.);
    assert_eq!(p.qty("copper_ore"), 0);
}

#[test]
fn quest_readiness_regresses_with_stock_and_the_browser_reward_cannot_repeat() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let expected = &baseline["results"]["progress.quest-readiness-and-retry"];
    let mut p = hero();
    let quest = DATA.quests.iter().find(|q| q.id == "first_steps").unwrap();
    p.apply(
        Command::AcceptQuest {
            id: quest.id.clone(),
        },
        &mut Quiet,
    )
    .unwrap();
    p.inventory.insert("copper_ore".into(), 10);
    p.inventory.insert("tin_ore".into(), 10);
    let claim = || Command::CompleteQuest {
        id: quest.id.clone(),
    };
    let observe = |p: &Player, stage: &str, paid: Option<bool>| {
        let row = &expected[stage];
        let observed = serde_json::json!({
            "ready": p.quest_ready(quest),
            "status": if p.quest_done(&quest.id) { "done" } else { "active" },
            "gold": p.gold as u64,
            "xp": p.skill_xp["mining"] as u64,
            "copper": p.inventory.get("copper_ore"),
            "tin": p.inventory.get("tin_ore"),
            "rewardItem": p.inventory.get("bronze_sword"),
            "paid": paid,
        });
        for key in observed.as_object().unwrap().keys() {
            assert_eq!(observed[key], row[key], "{stage}: {key}");
        }
    };
    observe(&p, "ready", None);
    p.inventory.insert("tin_ore".into(), 9);
    let paid = p.apply(claim(), &mut Quiet).is_ok();
    observe(&p, "blocked", Some(paid));
    p.inventory.insert("tin_ore".into(), 10);
    let paid = p.apply(claim(), &mut Quiet).is_ok();
    observe(&p, "paid", Some(paid));
    let mut p: Player = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
    let paid = p.apply(claim(), &mut Quiet).is_ok();
    observe(&p, "retry", Some(paid));
}

#[test]
fn native_profile_matches_the_browser_baseline() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let b = &baseline["results"]["entry.profile"]["created"];
    let p = Player::new(Profile {
        name: "Parity Fixture".into(),
        role: "artisan".into(),
        race: "dwarf".into(),
        difficulty: "hard".into(),
        tutorial: false,
        ..Profile::default()
    })
    .unwrap();
    assert_eq!(p.profile.name, b["name"].as_str().unwrap());
    assert_eq!(p.profile.origin, b["origin"].as_str().unwrap());
    assert_eq!(p.gold, b["gold"].as_f64().unwrap());
    assert_eq!(p.hp, b["hp"].as_f64().unwrap());
    assert_eq!(serde_json::to_value(p.inventory).unwrap(), b["bag"]);
    for (slot, id) in b["tools"].as_object().unwrap() {
        assert_eq!(p.tools.get(slot).map(String::as_str), id.as_str());
    }
    for (slot, id) in b["equipment"].as_object().unwrap() {
        assert_eq!(p.equipment.get(slot).map(String::as_str), id.as_str());
    }
    assert_eq!(p.tutorial.done, b["guideDone"].as_bool().unwrap());
    assert!(p.profile.gradual);
}

#[test]
fn native_reopen_matches_the_browser_threshold_checkpoints() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    for ms in [4999, 5000, 5001, 59999, 60000, 60001] {
        let name = format!("clock.reopen-{ms}ms");
        let mut p = hero();
        start(&mut p, "mining", "copper_ore");
        p.advance(1.1, &mut Quiet);
        let summary = p.progress(f64::from(ms) / 1000., true, &mut Quiet);
        let expect = |p: &Player, report: Option<crabgame_engine::Recap>, stage: &str| {
            let b = &baseline["results"][&name][stage];
            let Some(Activity::Skill(a)) = &p.activity else {
                panic!("{name}: no mining activity");
            };
            assert_eq!(Some(a.action.as_str()), b["selected"].as_str());
            assert_eq!(
                p.qty("copper_ore"),
                b["ore"].as_u64().unwrap_or(0),
                "{name}"
            );
            assert_eq!(p.stats.actions, b["actions"].as_u64().unwrap(), "{name}");
            assert!(
                (a.progress - b["work"].as_f64().unwrap()).abs() < 1e-8,
                "{name}: {}",
                a.progress
            );
            assert!(
                (p.skill_xp["mining"] - b["xp"].as_f64().unwrap()).abs() < 1e-8,
                "{name}"
            );
            assert_eq!(report.as_ref().map(|r| r.credited), b["summary"].as_f64());
            assert_eq!(report.map(|r| r.away), b["away"].as_f64());
        };
        expect(&p, summary, "reopened");
        let summary = p.progress(0., true, &mut Quiet);
        expect(&p, summary, "immediate-second-reopen");
    }
}

#[test]
fn blocked_commands_and_queue_handoffs_match_reference_state() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let results = &baseline["results"];
    let mut p = hero();
    let current = |p: &Player| match &p.activity {
        Some(Activity::Skill(a)) => serde_json::Value::String(a.action.clone()),
        _ => serde_json::Value::Null,
    };
    start(&mut p, "mining", "copper_ore");
    assert!(
        p.apply(
            Command::StartSkill {
                skill: "mining".into(),
                action: "iron_ore".into()
            },
            &mut Quiet,
        )
        .is_err()
    );
    assert_eq!(
        current(&p),
        results["economy.command-denied-vs-toggle"]["denied"]["selected"]
    );
    start(&mut p, "mining", "copper_ore");
    assert_eq!(
        current(&p),
        results["economy.command-denied-vs-toggle"]["toggle"]["selected"]
    );

    p.auto_chain = false;
    p.inventory.insert("copper_ore".into(), 1);
    p.inventory.insert("tin_ore".into(), 1);
    let enqueue = |p: &mut Player, skill: &str, action: &str| {
        p.apply(
            Command::Enqueue {
                skill: skill.into(),
                action: action.into(),
                count: 1,
            },
            &mut Quiet,
        )
        .unwrap();
    };
    enqueue(&mut p, "smithing", "bronze_bar");
    enqueue(&mut p, "smithing", "bronze_bar");
    enqueue(&mut p, "mining", "copper_ore");
    p.advance(2.5, &mut Quiet);
    let expected = &results["economy.queue-skips-newly-unavailable"]["handoff"];
    assert_eq!(Some(p.qty("bronze_bar")), expected["bars"].as_u64());
    assert_eq!(current(&p), expected["activity"]);
    assert!(p.queue.is_empty());
    p.advance(3., &mut Quiet);
    let expected = &results["economy.queue-skips-newly-unavailable"]["empty"];
    assert_eq!(Some(p.qty("copper_ore")), expected["ore"].as_u64());
    assert_eq!(current(&p), expected["activity"]);
}
