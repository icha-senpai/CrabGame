use crabgame_engine::{Command, Draw, Player, Profile, calendar::Calendar, catalog::DATA};

const NOW: i64 = 1_782_216_000_000;

struct SmeltDraw;
impl Draw for SmeltDraw {
    fn unit(&mut self) -> f64 {
        0.105
    }
}

fn assert_close(actual: f64, expected: &serde_json::Value, name: &str) {
    let expected = expected.as_f64().expect(name);
    assert!(
        (actual - expected).abs() < 1e-9,
        "{name}: {actual} ≠ {expected}"
    );
}

#[test]
fn stacked_smithing_matches_browser_timing_inputs_outputs_and_xp() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let checkpoints = &baseline["results"]["economy.stacked-smithing"];
    let mut hero = Player::new(Profile {
        name: "Fixture".into(),
        race: "dwarf".into(),
        role: "artisan".into(),
        difficulty: "hard".into(),
        ..Profile::default()
    })
    .unwrap();
    hero.calendar.at = NOW;
    hero.skill_xp.insert("agility".into(), DATA.xp[10]);
    hero.estate
        .rooms
        .extend([("library".into(), 3), ("workshop".into(), 2)]);
    hero.estate
        .blessings
        .extend([("diligence".into(), 60.), ("wisdom".into(), 60.)]);
    hero.estate.elixir = 30.;
    hero.talents.extend([
        ("diligent".into(), 2),
        ("scholar".into(), 2),
        ("thrifty".into(), 2),
    ]);
    hero.estate
        .prestige
        .extend([("smithing".into(), 1), ("mining".into(), 2)]);
    hero.estate.prestige_best.insert("smithing".into(), 3);
    hero.aether.count = 25;
    hero.aether.races.extend([
        ("human".into(), 4),
        ("dwarf".into(), 2),
        ("elf".into(), 0),
        ("retired_race".into(), 1),
    ]);
    hero.aether.trials.extend([
        ("sleepless".into(), 1),
        ("pacifist".into(), 0),
        ("retired_trial".into(), 2),
    ]);
    hero.aether.upgrades.extend([
        ("quickened".into(), 2),
        ("echoes".into(), 2),
        ("artisan_lore".into(), 1),
    ]);
    hero.aether
        .pacts
        .extend([("sloth".into(), 1), ("dullness".into(), 1)]);
    hero.aether.ascendancy = Some("artificer".into());
    hero.aether.nodes = 6;
    hero.mastery.insert("smithing/bronze_bar".into(), 15684.);
    hero.momentum = serde_json::from_value(serde_json::json!({
        "skill": "smithing", "stacks": 6, "at": hero.calendar.at,
    }))
    .unwrap();
    hero.inventory
        .extend([("copper_ore".into(), 1), ("tin_ore".into(), 1)]);

    let mut no_races = hero.clone();
    no_races.aether.races.clear();
    assert_close(
        hero.modifier("xp") - no_races.modifier("xp"),
        &checkpoints["race-legacy"]["xp"],
        "race legacy",
    );
    assert_eq!(
        Some(hero.asc_node_cap() as u64),
        checkpoints["trial-points"]["points"].as_u64()
    );

    let action = DATA.action("smithing", "bronze_bar").unwrap();
    let speed = |p: &Player| {
        action.time / p.action_time(action)
            - f64::from(p.mastery_level("smithing", "bronze_bar")) * 0.001
    };
    assert_close(
        speed(&hero),
        &checkpoints["speed"]["factor"],
        "speed before the smelt",
    );
    assert_close(
        hero.xp_multiplier("smithing"),
        &checkpoints["xp"]["factor"],
        "XP multiplier",
    );
    hero.apply(
        Command::StartSkill {
            skill: "smithing".into(),
            action: "bronze_bar".into(),
        },
        &mut SmeltDraw,
    )
    .unwrap();
    hero.advance(1.45, &mut SmeltDraw);
    assert_eq!(
        Some(hero.stats.actions),
        checkpoints["not-yet"]["actions"].as_u64()
    );
    assert_eq!(
        Some(hero.qty("bronze_bar")),
        checkpoints["not-yet"]["bars"].as_u64()
    );
    hero.advance(0.05, &mut SmeltDraw);
    let paid = &checkpoints["completed"];
    for (name, actual) in [
        ("actions", hero.stats.actions),
        ("bars", hero.qty("bronze_bar")),
        ("copper", hero.qty("copper_ore")),
        ("tin", hero.qty("tin_ore")),
        (
            "momentum",
            u64::from(hero.momentum_status("smithing").unwrap().0),
        ),
    ] {
        assert_eq!(Some(actual), paid[name].as_u64(), "{name}");
    }
    assert_close(hero.skill_xp["smithing"], &paid["xp"], "smithing XP paid");
    assert_close(
        hero.mastery["smithing/bronze_bar"],
        &paid["mastery"],
        "mastery paid",
    );

    hero.calendar.at += 30_000;
    assert_close(
        speed(&hero),
        &checkpoints["still-warm"]["factor"],
        "at 30 seconds",
    );
    hero.calendar.at += 1;
    assert_close(
        speed(&hero),
        &checkpoints["cooled"]["factor"],
        "after 30 seconds",
    );
}

#[test]
fn trial_achievement_needs_four_distinct_authored_completions() {
    let mut hero = Player::new(Profile {
        name: "Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    hero.calendar = Calendar::at(NOW, 0);
    hero.aether.count = 25;
    hero.aether.trials.extend([
        ("sleepless".into(), 5),
        ("fasting".into(), 1),
        ("frail".into(), 1),
        ("pacifist".into(), 0),
        ("retired_trial".into(), 2),
    ]);
    hero.progress(0., false, &mut SmeltDraw);
    assert!(!hero.story.achievements.contains_key("all_trials"));
    assert_eq!(hero.asc_node_cap(), 6);

    hero.aether.trials.insert("pacifist".into(), 1);
    hero.calendar = Calendar::at(NOW + 2_000, 0);
    hero.progress(0., false, &mut SmeltDraw);
    assert!(hero.story.achievements.contains_key("all_trials"));
    assert_eq!(hero.asc_node_cap(), 8);
}
