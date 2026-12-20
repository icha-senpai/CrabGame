use crabgame_engine::{
    Command, Draw, FightKind, Player, Profile,
    aether::AetherCommand,
    calendar::Calendar,
    catalog::DATA,
    recap::{MomentKind, OfflineActivity},
};

struct Fixed;
impl Draw for Fixed {
    fn unit(&mut self) -> f64 {
        0.99
    }
}

fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Rowan".into(),
        ..Default::default()
    })
    .unwrap();
    p.calendar = Calendar::at(1_782_216_000_000, 0);
    p.initialise_story(&mut Fixed);
    p
}

fn cmd(p: &mut Player, command: Command) {
    p.apply(command, &mut Fixed).unwrap();
}

fn mine(p: &mut Player) {
    cmd(
        p,
        Command::StartSkill {
            skill: "mining".into(),
            action: "copper_ore".into(),
        },
    );
}

#[test]
fn recap_threshold_and_preference_do_not_change_settlement() {
    let mut p = hero();
    mine(&mut p);
    let mut short = p.clone();
    assert!(short.progress(59.9, true, &mut Fixed).is_none());
    assert!(short.qty("copper_ore") > 0);

    let mut muted = p.clone();
    cmd(&mut muted, Command::SetOfflineRecap { enabled: false });
    assert!(muted.progress(60., true, &mut Fixed).is_none());
    let recap = p.progress(60., true, &mut Fixed).unwrap();
    assert_eq!(
        (recap.away, recap.credited, recap.cap),
        (60., 60., p.offline_seconds())
    );
    assert!(
        matches!(recap.activity, Some(OfflineActivity::Skill { skill, action }) if skill == "mining" && action == "copper_ore")
    );
    assert_eq!(recap.items["copper_ore"], p.qty("copper_ore") as i64);
    assert_eq!(recap.xp["mining"], p.skill_xp["mining"]);
    assert!(recap.levels["mining"].to > recap.levels["mining"].from);
    assert_eq!(muted.inventory, p.inventory);
    assert_eq!(muted.skill_xp, p.skill_xp);
    assert!(!muted.presentation.offline_recap);
    assert!(p.progress(0., true, &mut Fixed).is_none());
    assert!(hero().progress(60., true, &mut Fixed).is_none());
}

#[test]
fn recap_reports_consumed_ingredients_stopped_activity_and_zero_cap() {
    let mut p = hero();
    cmd(&mut p, Command::SetAutoChain { enabled: false });
    p.inventory.insert("copper_ore".into(), 1);
    p.inventory.insert("tin_ore".into(), 1);
    cmd(
        &mut p,
        Command::StartSkill {
            skill: "smithing".into(),
            action: "bronze_bar".into(),
        },
    );
    let recap = p.progress(60., true, &mut Fixed).unwrap();
    assert!(recap.stopped);
    assert_eq!(recap.stop_reason.as_deref(), Some("Out of materials."));
    assert_eq!(recap.items["copper_ore"], -1);
    assert_eq!(recap.items["tin_ore"], -1);
    assert_eq!(recap.items["bronze_bar"], 1);

    mine(&mut p);
    p.aether.trial = Some("sleepless".into());
    let recap = p.progress(60., true, &mut Fixed).unwrap();
    assert_eq!((recap.cap, recap.credited), (0., 0.));
    assert!(recap.capped && !recap.stopped && recap.items.is_empty());
}

#[test]
fn deferred_achievement_matches_browser_without_a_live_alert_or_replay() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let checkpoint = &baseline["results"]["clock.return-achievement-is-deferred"]["returned"];
    let id = checkpoint["moments"][0]["data"]["id"].as_str().unwrap();
    let achievement = DATA.achievements.iter().find(|a| a.id == id).unwrap();
    let mut p = hero();
    p.calendar.weather = None;
    p.stats.actions = 99;
    mine(&mut p);
    let last_live = p.alerts.latest();
    let report = p.progress(60., true, &mut Fixed).unwrap();
    assert_eq!(Some(report.gold), checkpoint["reward"].as_f64());
    assert!(p.story.achievements.contains_key(id));
    assert!(
        report
            .moments
            .iter()
            .any(|row| row.kind == MomentKind::Success
                && row.text
                    == format!(
                        "Achievement: {}. +{} gold.",
                        achievement.name, achievement.gold
                    ))
    );
    assert_eq!(p.alerts.latest(), last_live);

    let saved_report: crabgame_engine::Recap =
        serde_json::from_str(&serde_json::to_string(&report).unwrap()).unwrap();
    assert_eq!(saved_report.moments, report.moments);
    assert!(p.progress(0., true, &mut Fixed).is_none());
    assert_eq!(p.alerts.latest(), last_live);
    assert!(
        p.progress(60., true, &mut Fixed)
            .unwrap()
            .moments
            .iter()
            .all(|row| !row.text.contains(&achievement.name))
    );
}

#[test]
fn sleeping_weekly_attempt_gets_a_recap_but_reopening_normalizes_it_first() {
    use chrono::DateTime;
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let checkpoint = &baseline["results"]["clock.monday-sleep"]["returned"];
    let mut p = hero();
    let at = DateTime::parse_from_rfc3339("2026-06-28T23:59:30Z")
        .unwrap()
        .timestamp_millis();
    p.calendar = Calendar::at(at, 0);
    for skill in ["attack", "strength", "defense", "hitpoints"] {
        p.skill_xp.insert(skill.into(), DATA.xp[40]);
    }
    let old_boss = p.weekly_boss().name.clone();
    cmd(
        &mut p,
        Command::StartCombat {
            kind: FightKind::Weekly,
            target: "weekly".into(),
        },
    );
    p.calendar = Calendar::at(at + 61_000, 0);
    let mut closed = p.clone();
    assert!(closed.progress(61., true, &mut Fixed).is_none());
    assert!(closed.activity.is_none());

    let last_live = p.alerts.latest();
    let report = p.progress(61., false, &mut Fixed).unwrap();
    assert!(matches!(report.activity, Some(OfflineActivity::Combat { name }) if name == old_boss));
    assert!(report.stopped && p.activity.is_none());
    assert_eq!(
        report.stop_reason.as_deref(),
        Some("A new week has begun. The previous attempt ended.")
    );
    assert_eq!(Some(report.away), checkpoint["away"].as_f64());
    assert_eq!(Some(report.kills), checkpoint["kills"].as_u64());
    assert_eq!(p.alerts.latest(), last_live);
}

#[test]
fn guidance_controls_keep_gameplay_gates_and_goal_priority() {
    let mut p = hero();
    assert_eq!(p.next_goal().unwrap().route, "/quests");
    cmd(&mut p, Command::SkipTutorial);
    assert!(p.tutorial_hint().is_none());
    cmd(&mut p, Command::RestartTutorial);
    assert_eq!(p.tutorial_hint(), Some("Open Mining"));
    let mut old = serde_json::to_value(&p).unwrap();
    old.as_object_mut().unwrap().remove("presentation");
    let prior: Player = serde_json::from_value(old).unwrap();
    assert!(prior.presentation.goal_bar && prior.presentation.offline_recap);

    assert!(!p.screen_open("/weekly"));
    cmd(&mut p, Command::OpenAllScreens);
    assert!(p.screen_open("/weekly"));
    assert!(
        p.apply(
            Command::StartCombat {
                kind: FightKind::Weekly,
                target: p.weekly_boss().id.clone()
            },
            &mut Fixed
        )
        .is_err()
    );
    for shard in &DATA.crown.shards {
        p.crown.found.insert(shard.id.clone(), p.calendar.at);
    }
    p.kills_by.insert(DATA.crown.choice_boss.clone(), 1);
    assert_eq!(p.next_goal().unwrap().route, "/crown");
    cmd(
        &mut p,
        Command::AcceptQuest {
            id: "first_steps".into(),
        },
    );
    p.inventory.insert("copper_ore".into(), 10);
    p.inventory.insert("tin_ore".into(), 10);
    assert_eq!(p.next_goal().unwrap().route, "/quests");
    assert!(p.next_goal().unwrap().text.starts_with("Ready to turn in:"));
    cmd(&mut p, Command::SetGoalBar { enabled: false });
    cmd(&mut p, Command::SetAutoChain { enabled: false });
    for skill in &DATA.skills {
        p.skill_xp.insert(skill.id.clone(), DATA.xp[40]);
    }
    cmd(
        &mut p,
        Command::Aether {
            order: AetherCommand::Ascend {
                count: 0,
                race: "human".into(),
                trial: None,
            },
        },
    );
    assert!(!p.presentation.goal_bar);
    assert!(!p.auto_chain);
    assert!(p.screen_open("/weekly"));
}
