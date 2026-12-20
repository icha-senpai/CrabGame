use crabgame_engine::{
    Command, Draw, Player, Profile, QuestState, aether::AetherCommand, calendar::Calendar,
    catalog::DATA, thief::ThiefCommand,
};

struct Script(std::collections::VecDeque<f64>);
impl Draw for Script {
    fn unit(&mut self) -> f64 {
        self.0.pop_front().unwrap_or(0.99)
    }
}
fn now(p: &mut Player, iso: &str) {
    p.calendar = Calendar::at(
        chrono::DateTime::parse_from_rfc3339(iso)
            .unwrap()
            .timestamp_millis(),
        0,
    );
}
fn hero() -> Player {
    Player::new(Profile {
        name: "Parity Fixture".into(),
        ..Profile::default()
    })
    .unwrap()
}
fn apply(p: &mut Player, c: Command) -> Result<(), String> {
    p.apply(c, &mut Script(Default::default()))
}

#[test]
fn rebirth_matches_browser_reset_checkpoint_and_rewards_a_completed_trial() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let expected = &baseline["results"]["progress.rebirth-resets-and-retains"]["new-life"];
    let mut p = hero();
    let peak = |p: &mut Player| {
        for s in [
            "attack",
            "strength",
            "defense",
            "hitpoints",
            "mining",
            "woodcutting",
        ] {
            p.skill_xp.insert(s.into(), DATA.xp[99]);
        }
    };
    now(&mut p, "2026-06-23T12:00:00Z");
    peak(&mut p);
    p.inventory.insert("copper_ore".into(), 7);
    p.bestiary.insert("goblin".into(), 10);
    p.kills_by.insert("goblin".into(), 10);
    p.story.achievements.insert("kills_10".into(), 1);
    p.quests.insert(
        "first_steps".into(),
        QuestState {
            done: true,
            ..Default::default()
        },
    );
    let mine = Command::StartSkill {
        skill: "mining".into(),
        action: "copper_ore".into(),
    };
    apply(&mut p, mine.clone()).unwrap();
    let order = Command::Aether {
        order: AetherCommand::Ascend {
            count: 0,
            race: "human".into(),
            trial: Some("sleepless".into()),
        },
    };
    apply(&mut p, order.clone()).unwrap();
    assert_eq!(p.aether.count, expected["count"].as_u64().unwrap());
    assert_eq!(p.aether.total, expected["paid"].as_u64().unwrap());
    assert_eq!(
        p.bestiary["goblin"],
        expected["lifetimeKills"].as_u64().unwrap()
    );
    assert!(!p.kills_by.contains_key("goblin") && p.activity.is_none() && p.qty("copper_ore") == 0);
    assert!(!p.quest_done("first_steps") && p.story.achievements.contains_key("kills_10"));
    assert!(apply(&mut p, order).is_err());
    apply(&mut p, mine).unwrap();
    let report = p
        .progress(61., true, &mut Script(Default::default()))
        .unwrap();
    assert!(report.capped);
    assert_eq!(report.credited, 0.);
    assert_eq!(p.qty("copper_ore"), 0);
    assert!(p.activity.is_some());
    peak(&mut p);
    apply(
        &mut p,
        Command::Aether {
            order: AetherCommand::Buy {
                id: "echoes".into(),
            },
        },
    )
    .unwrap();
    apply(
        &mut p,
        Command::Aether {
            order: AetherCommand::Ascend {
                count: 1,
                race: "human".into(),
                trial: None,
            },
        },
    )
    .unwrap();
    assert_eq!(p.aether.trials["sleepless"], 1);
    assert_eq!(p.aether.upgrades["echoes"], 1);
    assert_eq!(p.aether.gems.len(), 1);
    assert_eq!(p.offline_seconds(), 11. * 3600.);
}

#[test]
fn bait_shifts_fish_weights_and_runs_out_without_stopping_the_cast() {
    let mut p = hero();
    p.skill_xp.insert("fishing".into(), DATA.xp[20]);
    p.inventory.insert("glow_lure".into(), 1);
    let water = DATA.action("fishing", "dawn_river").unwrap();
    let trout = |p: &Player| {
        p.catch_table(water)
            .into_iter()
            .find(|&(id, _)| id == "raw_trout")
            .unwrap()
            .1
            .unwrap()
    };
    let base = trout(&p);
    apply(
        &mut p,
        Command::SetBait {
            item: Some("glow_lure".into()),
        },
    )
    .unwrap();
    assert!(trout(&p) > base);
    apply(
        &mut p,
        Command::StartSkill {
            skill: "fishing".into(),
            action: water.id.clone(),
        },
    )
    .unwrap();
    p.advance(p.action_time(water), &mut Script(Default::default()));
    assert_eq!(p.qty("glow_lure"), 0);
    assert_eq!(p.qty("raw_trout"), 1);
    assert!(p.active_bait().is_none());
    assert_eq!(p.fishing.bait.as_deref(), Some("glow_lure"));
    assert!(p.activity.is_some());
}

#[test]
fn heist_failure_branch_distinguishes_partial_loot_from_jail() {
    let mut p = hero();
    p.gold = 1000.;
    p.skill_xp.insert("thieving".into(), DATA.xp[20]);
    p.skill_xp.insert("agility".into(), DATA.xp[10]);
    p.tools.insert("lockpick".into(), "iron_lockpick".into());
    now(&mut p, "2026-02-17T12:00:00Z");
    let action = Command::Thief {
        order: ThiefCommand::Heist {
            id: "merchant_vault".into(),
        },
    };
    p.apply(
        action.clone(),
        &mut Script([0., 0., 0.99, 0., 0., 0.].into()),
    )
    .unwrap();
    assert_eq!(p.thief.report.as_ref().unwrap().gold, 200.);
    assert_eq!(p.gold, 1200.);
    assert_eq!(p.heat(), 15.);
    assert!(apply(&mut p, action.clone()).is_err());
    now(&mut p, "2026-02-17T14:00:00Z");
    p.apply(action, &mut Script([0., 0., 0., 0.99].into()))
        .unwrap();
    assert_eq!(p.gold, 1200.);
    assert_eq!(p.jail_seconds(), 300.);
    assert!(p.thief.report.as_ref().unwrap().caught);
    apply(
        &mut p,
        Command::Thief {
            order: ThiefCommand::Bribe,
        },
    )
    .unwrap();
    assert_eq!(p.gold, 640.);
    assert_eq!(p.jail_seconds(), 0.);
}
