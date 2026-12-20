use crabgame_engine::{Activity, Command, Draw, FightKind, Player, Profile, catalog::DATA};
use serde_json::Value;
use std::collections::VecDeque;

const NOW: i64 = 1_782_216_000_000;
const HOUR: i64 = 3_600_000;
#[derive(Default)]
struct Rolls(VecDeque<f64>);
impl Draw for Rolls {
    fn unit(&mut self) -> f64 {
        self.0.pop_front().unwrap_or(0.99)
    }
}

fn hero(difficulty: &str) -> Player {
    let mut p = Player::new(Profile {
        name: "Fixture".into(),
        difficulty: difficulty.into(),
        ..Profile::default()
    })
    .unwrap();
    p.calendar.at = NOW;
    p.progress(0., false, &mut Rolls::default());
    p
}

fn checkpoints(case: &str) -> Value {
    let baseline: Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    baseline["results"][case].clone()
}

fn same(value: f64, expected: &Value) {
    let expected = expected.as_f64().unwrap();
    assert!(
        (value - expected).abs() < 1e-9,
        "{value} versus browser {expected}"
    );
}

fn start(p: &mut Player, kind: FightKind, target: &str, draw: &mut Rolls) {
    p.apply(
        Command::StartCombat {
            kind,
            target: target.into(),
        },
        draw,
    )
    .unwrap();
}

fn force_kill(p: &mut Player, draw: &mut Rolls) {
    let Some(Activity::Combat(fight)) = &mut p.activity else {
        panic!("expected active fight");
    };
    fight.monster_hp = 0.;
    p.advance(0.1, draw);
}

#[test]
fn threat_growth_overrun_and_king_bounty_match_the_browser() {
    let expected = checkpoints("world.realm-cleansing");
    let mut p = hero("hard");
    let mut draw = Rolls::default();
    same(p.threat_of("meadow"), &expected["initial"]["meadow"]);
    same(p.threat_of("forest"), &expected["initial"]["forest"]);
    p.calendar.at += 10 * HOUR;
    same(p.threat_of("forest"), &expected["projected"]["threat"]);
    same(
        p.realm.regions["forest"].threat,
        &expected["projected"]["saved"],
    );
    p.progress(0., false, &mut draw);
    p.realm.regions.get_mut("meadow").unwrap().threat = 74.99;
    p.calendar.at += 60_000;
    p.progress(0., false, &mut draw);
    same(p.threat_of("meadow"), &expected["overrun"]["threat"]);
    assert_eq!(
        Some(p.realm.regions["meadow"].overrun),
        expected["overrun"]["overrun"].as_bool()
    );
    let mut later = p.clone();
    later.calendar.at += 2_000;
    later.progress(0., false, &mut draw);
    assert_eq!(
        later
            .alerts
            .entries()
            .filter(|e| e.text == "Dawn Meadows is overrun.")
            .count(),
        expected["overrun"]["events"].as_array().unwrap().len(),
    );

    start(&mut p, FightKind::Area, "chicken", &mut draw);
    let Some(Activity::Combat(fight)) = &p.activity else {
        panic!("expected fight")
    };
    same(fight.monster_hp, &expected["hot-spawn"]["hp"]);
    force_kill(&mut p, &mut draw);
    same(p.threat_of("meadow"), &expected["hot-kill"]["threat"]);
    assert_eq!(Some(p.stats.earned), expected["hot-kill"]["gold"].as_u64());
    assert_eq!(p.realm.cleansed, 0);

    p.apply(Command::Stop, &mut draw).unwrap();
    p.realm.regions.get_mut("meadow").unwrap().threat = 15.1;
    let bounty = expected["cleansed"]["events"][0]["data"]["gold"].as_u64();
    assert_eq!(p.realm_bounty("meadow"), bounty);
    start(&mut p, FightKind::Area, "chicken", &mut draw);
    force_kill(&mut p, &mut draw);
    same(p.threat_of("meadow"), &expected["cleansed"]["threat"]);
    assert_eq!(Some(p.stats.earned), expected["cleansed"]["gold"].as_u64());
    assert_eq!(p.realm_bounty("meadow"), None);

    let mut p: Player = serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap();
    p.apply(Command::Stop, &mut draw).unwrap();
    start(&mut p, FightKind::Area, "chicken", &mut draw);
    force_kill(&mut p, &mut draw);
    same(p.threat_of("meadow"), &expected["next-kill"]["threat"]);
    assert_eq!(Some(p.stats.earned), expected["next-kill"]["gold"].as_u64());
    assert_eq!(
        Some(p.realm.cleansed),
        expected["next-kill"]["cleansed"].as_u64()
    );
}

#[test]
fn threat_only_elite_and_the_resulting_rewards_match_browser() {
    let expected = checkpoints("combat.realm-elite");
    let mut p = hero("normal");
    p.realm.regions.get_mut("forest").unwrap().threat = 75.;
    let mut draw = Rolls([0.055, 0., 0.99].into());
    start(&mut p, FightKind::Area, "wolf", &mut draw);
    let Some(Activity::Combat(fight)) = &p.activity else {
        panic!("expected fight")
    };
    assert_eq!(fight.elite.as_deref(), expected["spawn"]["elite"].as_str());
    same(fight.monster_hp, &expected["spawn"]["hp"]);
    force_kill(&mut p, &mut draw);
    same(p.threat_of("forest"), &expected["killed"]["threat"]);
    assert_eq!(Some(p.stats.earned), expected["killed"]["gold"].as_u64());
    assert_eq!(Some(p.stats.elites), expected["killed"]["elites"].as_u64());
    assert_eq!(Some(p.qty("stardust")), expected["killed"]["dust"].as_u64());
}

#[test]
fn only_outdoor_hunts_reduce_threat_and_earn_the_regional_bonus() {
    let expected = checkpoints("combat.realm-dungeon-and-boss");
    let mut p = hero("normal");
    let mut draw = Rolls::default();
    p.realm.regions.get_mut("meadow").unwrap().threat = 100.;
    p.realm.regions.get_mut("forest").unwrap().threat = 100.;

    start(&mut p, FightKind::Dungeon, "goblin_warren", &mut draw);
    let Some(Activity::Combat(fight)) = &p.activity else {
        panic!("expected dungeon")
    };
    same(fight.monster_hp, &expected["dungeon-spawn"]["hp"]);
    force_kill(&mut p, &mut draw);
    let Some(Activity::Combat(fight)) = &p.activity else {
        panic!("expected another room")
    };
    assert_eq!(
        Some(fight.room as u64),
        expected["dungeon-kill"]["room"].as_u64()
    );
    same(p.threat_of("meadow"), &expected["dungeon-kill"]["threat"]);
    assert_eq!(
        Some(p.stats.earned),
        expected["dungeon-kill"]["gold"].as_u64()
    );

    start(&mut p, FightKind::Boss, "goblin_king", &mut draw);
    let Some(Activity::Combat(fight)) = &p.activity else {
        panic!("expected boss")
    };
    same(fight.monster_hp, &expected["boss-spawn"]["hp"]);
}

#[test]
fn rebirth_and_saves_without_a_realm_start_with_a_fresh_world() {
    let mut p = hero("normal");
    let mut draw = Rolls::default();
    p.realm.regions.get_mut("meadow").unwrap().threat = 90.;
    p.realm.cleansed = 1;
    let mut old = serde_json::to_value(&p).unwrap();
    old.as_object_mut().unwrap().remove("realm");
    let mut old: Player = serde_json::from_value(old).unwrap();
    old.calendar.at += 24 * HOUR;
    old.progress(60., true, &mut draw);
    assert_eq!((old.threat_of("meadow"), old.realm.cleansed), (10., 0));

    for skill in &DATA.skills {
        p.skill_xp.insert(skill.id.clone(), DATA.xp[40]);
    }
    p.apply(
        Command::Aether {
            order: crabgame_engine::aether::AetherCommand::Ascend {
                count: 0,
                race: "human".into(),
                trial: None,
            },
        },
        &mut draw,
    )
    .unwrap();
    assert!(p.realm.regions.is_empty());
    p.progress(0., false, &mut draw);
    assert_eq!((p.threat_of("meadow"), p.realm.cleansed), (10., 0));
}

#[test]
fn away_time_caps_threat_and_defers_overrun_events_to_the_recap() {
    let mut p = hero("normal");
    p.apply(
        Command::StartSkill {
            skill: "mining".into(),
            action: "copper_ore".into(),
        },
        &mut Rolls::default(),
    )
    .unwrap();
    p.aether.trial = Some("sleepless".into());
    p.calendar.at += 40 * HOUR;
    same(p.threat_of("meadow"), &Value::from(DATA.realm.max));
    let seq = p.alerts.latest();
    let recap = p
        .progress(40. * 3600., true, &mut Rolls::default())
        .unwrap();
    assert!(recap.capped && recap.credited == 0.);
    assert_eq!(p.alerts.latest(), seq);
    assert_eq!(
        recap
            .moments
            .iter()
            .filter(|row| row.text == "Dawn Meadows is overrun.")
            .count(),
        1
    );
    p.calendar.at += 60_000;
    let again = p.progress(60., true, &mut Rolls::default()).unwrap();
    assert!(
        !again
            .moments
            .iter()
            .any(|row| row.text.ends_with("is overrun."))
    );
}
