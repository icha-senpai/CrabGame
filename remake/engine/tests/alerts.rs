use crabgame_engine::{
    Activity, Command, Draw, Player, Profile,
    alerts::{AlertKind, AlertPolicy},
    calendar::Calendar,
    catalog::DATA,
};

struct DrawHigh;
impl Draw for DrawHigh {
    fn unit(&mut self) -> f64 {
        0.99
    }
}

fn hero() -> Player {
    Player::new(Profile {
        name: "Rowan".into(),
        ..Profile::default()
    })
    .unwrap()
}

fn buy() -> Command {
    Command::Buy {
        item: "potato_seed".into(),
        quantity: 1,
    }
}

#[test]
fn repeated_live_results_have_distinct_bounded_sequence_numbers() {
    let mut p = hero();
    p.gold = 500.;
    p.calendar = Calendar::at(1_782_216_000_000, 0);
    for _ in 0..30 {
        p.apply(buy(), &mut DrawHigh).unwrap();
    }
    let entries: Vec<_> = p.alerts.entries().collect();
    assert_eq!(entries.len(), 16);
    assert_eq!((entries[0].seq, p.alerts.latest()), (15, 30));
    assert!(entries.iter().all(|a| a.kind == AlertKind::Important
        && a.at == p.calendar.at
        && a.text == "Bought 1 × Potato seed."));
    let mut restored: Player = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
    restored.apply(buy(), &mut DrawHigh).unwrap();
    assert_eq!(restored.alerts.latest(), 31);
}

#[test]
fn older_saves_default_to_all_and_a_hero_can_keep_warnings_only() {
    let mut json = serde_json::to_value(hero()).unwrap();
    json["presentation"] = serde_json::json!({"offline_recap": false, "goal_bar": false});
    json.as_object_mut().unwrap().remove("alerts");
    let mut p: Player = serde_json::from_value(json).unwrap();
    assert_eq!(p.presentation.alert_policy, AlertPolicy::All);
    assert!(!p.presentation.offline_recap);
    assert!(!p.presentation.goal_bar);
    p.apply(
        Command::SetAlertPolicy {
            policy: AlertPolicy::WarningsOnly,
        },
        &mut DrawHigh,
    )
    .unwrap();
    let reopened: Player = serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap();
    assert_eq!(
        reopened.presentation.alert_policy,
        AlertPolicy::WarningsOnly
    );
    assert!(
        reopened
            .presentation
            .alert_policy
            .allows(AlertKind::Warning)
    );
    assert!(
        !reopened
            .presentation
            .alert_policy
            .allows(AlertKind::Important)
    );
    assert!(!AlertPolicy::Important.allows(AlertKind::Detail));
    assert!(AlertPolicy::Important.allows(AlertKind::Important));
    assert!(!reopened.presentation.offline_recap);
}

#[test]
fn catch_up_settles_levels_and_loot_without_live_alerts_and_resumes_reporting() {
    let mut p = hero();
    p.apply(buy(), &mut DrawHigh).unwrap();
    p.apply(
        Command::StartSkill {
            skill: "mining".into(),
            action: "copper_ore".into(),
        },
        &mut DrawHigh,
    )
    .unwrap();
    p.skill_xp.insert("mining".into(), DATA.xp[2] - 1.);
    let recap = p.progress(65., false, &mut DrawHigh).unwrap();
    assert!(p.level("mining") >= 2);
    assert!(recap.items["copper_ore"] > 0);
    assert_eq!(p.alerts.latest(), 1);
    let mut closed = p.clone();
    closed.progress(65., true, &mut DrawHigh);
    assert_eq!(closed.alerts.latest(), 1);
    p.apply(buy(), &mut DrawHigh).unwrap();
    assert_eq!(p.alerts.latest(), 2);
    p.skill_xp.insert("mining".into(), DATA.xp[3] - 1.);
    p.advance(4., &mut DrawHigh);
    assert!(p.alerts.entries().any(|event| event.kind == AlertKind::Detail && event.text == "Mining reached level 3."));
}

#[test]
fn an_unready_batch_warns_without_stopping_the_next_ready_batch() {
    let mut p = hero();
    p.auto_chain = false;
    for (skill, action) in [
        ("mining", "copper_ore"),
        ("smithing", "bronze_bar"),
        ("mining", "tin_ore"),
    ] {
        p.apply(
            Command::Enqueue {
                skill: skill.into(),
                action: action.into(),
                count: 1,
            },
            &mut DrawHigh,
        )
        .unwrap();
    }
    p.advance(4., &mut DrawHigh);
    assert!(matches!(&p.activity, Some(Activity::Skill(a)) if a.action == "tin_ore"));
    assert!(
        p.alerts
            .entries()
            .any(|event| event.kind == AlertKind::Warning
                && event.text == "Skipped Bronze bar: not ready.")
    );
    p.advance(4., &mut DrawHigh);
    assert!(
        p.alerts
            .entries()
            .any(|event| event.kind == AlertKind::Important
                && event.text == "Action queue complete.")
    );
}
