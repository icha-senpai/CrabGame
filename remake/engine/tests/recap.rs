use crabgame_engine::{
    Command, Draw, FightKind, Player, Profile, aether::AetherCommand, calendar::Calendar,
    catalog::DATA, recap::OfflineActivity,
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
