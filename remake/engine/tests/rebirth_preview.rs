use crabgame_engine::{
    Command, Draw, Player, Profile,
    aether::{AetherCommand, RebirthAdvice},
    calendar::Calendar,
    catalog::DATA,
};

struct Quiet;
impl Draw for Quiet {
    fn unit(&mut self) -> f64 {
        0.99
    }
}
struct Lucky;
impl Draw for Lucky {
    fn unit(&mut self) -> f64 {
        0.
    }
}

const NOW: i64 = 1_782_216_000_000;

fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Rowan".into(),
        ..Profile::default()
    })
    .unwrap();
    p.created_at = NOW - 1_000;
    p.calendar = Calendar::at(NOW, 0);
    p
}

fn eligible(p: &mut Player) {
    for skill in &DATA.skills {
        p.skill_xp.insert(skill.id.clone(), DATA.xp[40]);
    }
}

fn reviewed(p: &Player, shards: u64) -> Command {
    Command::Aether {
        order: AetherCommand::AscendReviewed {
            count: p.aether.count,
            race: "dwarf".into(),
            trial: Some("sleepless".into()),
            shards,
        },
    }
}

#[test]
fn rates_begin_at_ten_minutes_and_peak_samples_only_from_live_work() {
    let mut p = hero();
    assert_eq!(p.rebirth_preview().shards, 0);
    assert!(p.rebirth_preview().rate.is_none());
    eligible(&mut p);
    p.stats.seconds = 599.;
    p.progress(0., false, &mut Quiet);
    assert!(p.rebirth_preview().rate.is_none());

    p.stats.seconds = 600.;
    p.calendar = Calendar::at(NOW + 2_000, 0);
    p.progress(0., false, &mut Quiet);
    let preview = p.rebirth_preview();
    assert_eq!(preview.rate, Some(preview.shards as f64 * 6.));
    assert!(
        preview.advice.is_none(),
        "a live sample cannot happen every tick"
    );

    p.calendar = Calendar::at(NOW + 60_000, 0);
    p.progress(65., true, &mut Quiet);
    assert_eq!(
        p.aether.peak, 0.,
        "opening or settling doesn't sample a live peak"
    );
    p.progress(0., false, &mut Quiet);
    let peak = p.aether.peak;
    assert!(peak > 0.);
    assert_eq!(p.rebirth_preview().advice, Some(RebirthAdvice::StillRising));
    p.stats.seconds = 1_200.;
    p.calendar = Calendar::at(NOW + 120_000, 0);
    p.progress(0., false, &mut Quiet);
    assert_eq!(p.aether.peak, peak);
    assert_eq!(p.rebirth_preview().advice, Some(RebirthAdvice::GoodMoment));

    let earned = p.rebirth_preview().shards;
    p.apply(reviewed(&p, earned), &mut Quiet).unwrap();
    assert_eq!(p.aether.peak, 0.);
    assert_eq!(p.life_summary().played, Some(0.));
    assert!(p.rebirth_preview().advice.is_none());
}

#[test]
fn reviewed_rebirth_checks_the_payout_then_records_and_awards_it_once() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let browser = &baseline["results"]["progress.rebirth-review"];
    let finish = &browser["finished"];
    let expected_life = &finish["lives"][0];
    let mut p = hero();
    eligible(&mut p);
    p.skill_xp.insert("fishing".into(), DATA.xp[90]);
    p.stats.seconds = 600.;
    p.aether.count = 5;
    p.aether.start_at = Some(NOW - 700_000);
    p.aether.trial = Some("fasting".into());
    p.aether.pacts.insert("poverty".into(), 2);
    p.aether.next_pacts.insert("closed_shop".into(), 1);
    p.aether.records.insert("fastest".into(), 900.);
    p.aether.records.insert("shards".into(), 1.);
    p.kills_by.insert("goblin_king".into(), 4);
    p.aether.mementos.insert(0, "iron_bar".into());
    p.inventory.insert("iron_bar".into(), 1_500);
    p.last_route = "/ascension".into();

    let preview = p.rebirth_preview();
    assert_eq!(Some(preview.base), finish["records"]["shards"].as_u64());
    assert_eq!(
        Some(preview.shards),
        browser["with-pacts-payout"]["projected"].as_u64()
    );
    assert_eq!(preview.rate, browser["with-pacts"]["rate"].as_f64());
    assert_eq!(preview.records.iter().filter(|mark| mark.beaten).count(), 2);
    assert_eq!(preview.multipliers[0], ("Trial", 1.5));
    assert_eq!(preview.multipliers[1], ("Pacts", 1.2));
    assert_eq!(preview.multipliers[2], ("Records", 1.2));
    let old = reviewed(&p, preview.shards);
    p.aether.pacts.clear();
    let before = serde_json::to_value(&p).unwrap();
    assert!(
        p.apply(old, &mut Quiet)
            .unwrap_err()
            .contains("payout changed")
    );
    assert_eq!(serde_json::to_value(&p).unwrap(), before);

    let payout = p.rebirth_preview();
    assert_eq!(
        Some(payout.shards),
        browser["after-breaking"]["projected"].as_u64()
    );
    let order = reviewed(&p, payout.shards);
    p.apply(order.clone(), &mut Quiet).unwrap();
    assert_eq!(p.aether.count, 6);
    assert_eq!(Some(p.aether.total), finish["paid"].as_u64());
    assert_eq!(p.aether.trials["fasting"], 1);
    assert!(p.trial("sleepless") && p.shop_closed());
    assert_eq!(Some(p.profile.race.as_str()), finish["race"].as_str());
    assert_eq!(p.aether.trial.as_deref(), finish["trial"].as_str());
    assert_eq!(p.last_route, "/");
    assert_eq!(Some(p.qty("iron_bar")), finish["retained"].as_u64());
    let past = &p.aether.lives[0];
    for (key, value) in [
        ("n", past.n),
        ("total", u64::from(past.total)),
        ("hero", u64::from(past.hero)),
        ("combat", u64::from(past.combat)),
        ("bosses", past.bosses),
        ("kills", past.kills),
        ("shards", past.shards),
    ] {
        assert_eq!(Some(value), expected_life[key].as_u64(), "{key}");
    }
    assert_eq!(past.start, expected_life["start"].as_i64());
    assert_eq!(Some(past.end), expected_life["end"].as_i64());
    assert_eq!(past.played, expected_life["played"].as_f64());
    assert_eq!(past.trial.as_deref(), expected_life["trial"].as_str());
    assert_eq!(
        Some(past.best.as_str()),
        expected_life["best"]["skill"].as_str()
    );
    assert_eq!(
        Some(u64::from(past.best_level)),
        expected_life["best"]["lvl"].as_u64()
    );
    for key in ["bosses", "fastest", "shards"] {
        assert_eq!(
            p.aether.records.get(key).copied(),
            finish["records"][key].as_f64(),
            "{key}"
        );
    }
    assert!(p.apply(order, &mut Quiet).is_err());
}

#[test]
fn life_records_capture_first_mythic_finds_without_recounting_inherited_items() {
    let mut p = hero();
    p.apply(
        Command::StartSkill {
            skill: "mining".into(),
            action: "copper_ore".into(),
        },
        &mut Lucky,
    )
    .unwrap();
    p.advance(4., &mut Lucky);
    let found = p.life_summary().finds;
    assert!(!found.is_empty());

    // Settling game progress and rebirth can happen in the same database update.
    eligible(&mut p);
    let earned = p.rebirth_preview().shards;
    p.apply(reviewed(&p, earned), &mut Quiet).unwrap();
    assert_eq!(p.aether.lives[0].finds, found);
    assert!(p.life_summary().finds.is_empty());
    assert!(found.iter().all(|id| p.qty(id) > 0));
    let reopened: Player = serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap();
    assert_eq!(reopened.aether.lives[0].finds, found);
}

#[test]
fn legacy_life_records_keep_known_times_and_omit_unknown_starts() {
    let mut p = hero();
    p.aether.count = 3;
    p.stats.seconds = 5_000.;
    eligible(&mut p);
    assert_eq!(
        (p.life_summary().start, p.life_summary().played),
        (None, None)
    );
    assert_eq!(p.rebirth_preview().records[0].current, None);
    let earned = p.rebirth_preview().shards;
    p.apply(reviewed(&p, earned), &mut Quiet).unwrap();
    assert!(!p.aether.records.contains_key("fastest"));
    let mut old = serde_json::to_value(p).unwrap();
    old["aether"]["lives"][0]["start"] = serde_json::json!(NOW - 600_000);
    old["aether"]["lives"][0]["played"] = serde_json::json!(600.);
    old["aether"]["lives"][0]
        .as_object_mut()
        .unwrap()
        .remove("finds");
    let reopened: Player = serde_json::from_value(old).unwrap();
    assert_eq!(reopened.aether.lives[0].played, Some(600.));
    assert!(reopened.aether.lives[0].finds.is_empty());
}

#[test]
fn life_record_retains_only_the_latest_hundred_in_newest_first_order() {
    let mut p = hero();
    for n in 0..=DATA.aether.lives_kept {
        eligible(&mut p);
        p.calendar = Calendar::at(NOW + 1_800_000 * n as i64, 0);
        p.stats.seconds = 1_800. * (n + 1) as f64;
        let earned = p.rebirth_preview().shards;
        p.apply(reviewed(&p, earned), &mut Quiet).unwrap();
    }
    assert_eq!(p.aether.lives.len(), DATA.aether.lives_kept);
    assert_eq!(p.aether.lives.front().unwrap().n, p.aether.count);
    assert_eq!(p.aether.lives.back().unwrap().n, 2);
    assert_eq!(p.life_summary().n, p.aether.count + 1);
}
