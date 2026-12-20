use crabgame_engine::{
    Activity, Command, Draw, FightKind, Player, Profile, Status,
    calendar::Calendar,
    catalog::DATA,
    combat_prep::{PrepCommand, Tactic},
    compendium::CompendiumCommand,
    hunt_board::HuntCommand,
    story::StoryCommand,
};

struct DrawValue(f64);
impl Draw for DrawValue {
    fn unit(&mut self) -> f64 {
        self.0
    }
}
fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    p.calendar = Calendar {
        at: 1_782_043_200_000,
        ..Calendar::default()
    };
    p.initialise_story(&mut DrawValue(0.87));
    p
}
fn cmd(p: &mut Player, command: Command) -> Result<(), String> {
    p.apply(command, &mut DrawValue(0.99))
}

#[test]
fn story_reads_are_persistent_and_shard_cooldowns_are_wall_clock() {
    let mut p = hero();
    assert!(p.chapter_unlocked("awakening"));
    assert!(
        cmd(
            &mut p,
            Command::Story {
                order: StoryCommand::Read {
                    id: "the_crown_whole".into()
                }
            }
        )
        .is_err()
    );
    cmd(
        &mut p,
        Command::Story {
            order: StoryCommand::Read {
                id: "awakening".into(),
            },
        },
    )
    .unwrap();
    assert_eq!(p.unread_chapters(), 0);
    p.skill_xp.insert("smithing".into(), DATA.xp[40]);
    cmd(
        &mut p,
        Command::Visit {
            route: "/crown".into(),
        },
    )
    .unwrap();
    assert!(p.shard_active("forge"));
    let key = "forge".to_owned();
    let power = || Command::Story {
        order: StoryCommand::UsePower { id: key.clone() },
    };
    let base = p.modifier("quality");
    cmd(&mut p, power()).unwrap();
    assert!((p.modifier("quality") - base - 0.25).abs() < 1e-8);
    assert!(cmd(&mut p, power()).is_err());
    p.calendar.at += 8 * 3_600_000;
    assert_eq!(p.power_left("forge"), 0);
    cmd(&mut p, power()).unwrap();
    assert_eq!(p.power_wait("forge"), 8 * 3_600_000);
    let saved: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert!(saved.story.read.contains("awakening"));
    assert_eq!(saved.power_wait("forge"), p.power_wait("forge"));
}

#[test]
fn journal_memories_unlock_from_completed_lives_and_read_all_skips_locked_pages() {
    let mut p = hero();
    let read = |id: &str| Command::Story {
        order: StoryCommand::Read { id: id.into() },
    };
    assert!(cmd(&mut p, read("life1")).is_err());
    assert!(cmd(&mut p, read("race_human")).is_err());
    for skill in &DATA.skills {
        p.skill_xp.insert(skill.id.clone(), DATA.xp[40]);
    }
    let asc = Command::Aether {
        order: crabgame_engine::aether::AetherCommand::Ascend {
            count: 0,
            race: "elf".into(),
            trial: None,
        },
    };
    cmd(&mut p, asc).unwrap();
    assert_eq!(p.journal_unread(), p.unread_chapters() + 2);
    let first = DATA
        .story
        .memories
        .iter()
        .find(|m| m.id == "life1")
        .unwrap();
    assert!(!first.title.is_empty() && !first.text.is_empty());
    cmd(&mut p, read("life1")).unwrap();
    assert!(cmd(&mut p, read("race_elf")).is_err());
    assert!(cmd(&mut p, read("life2")).is_err());
    cmd(
        &mut p,
        Command::Story {
            order: StoryCommand::ReadAll,
        },
    )
    .unwrap();
    let saved: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert!(saved.story.read.contains("life1"));
    assert!(saved.story.read.contains("race_human"));
    assert!(!saved.story.read.contains("life2"));
    assert_eq!(saved.journal_unread(), 0);
}

#[test]
fn slayer_payout_and_stop_on_task_run_after_the_kill() {
    let mut p = hero();
    cmd(
        &mut p,
        Command::Visit {
            route: "/slayer".into(),
        },
    )
    .unwrap();
    let offer = p.slayer.offers[0].clone();
    let take = || Command::Hunt {
        order: HuntCommand::TakeTask {
            kind: offer.kind.clone(),
            monster: offer.monster.clone(),
            total: offer.total,
        },
    };
    cmd(&mut p, take()).unwrap();
    assert!(cmd(&mut p, take()).is_err());
    p.slayer.task.as_mut().unwrap().left = 1;
    cmd(
        &mut p,
        Command::Prep {
            order: PrepCommand::Toggle {
                rule: Tactic::StopOnTask,
            },
        },
    )
    .unwrap();
    cmd(
        &mut p,
        Command::StartCombat {
            kind: FightKind::Area,
            target: offer.monster.clone(),
        },
    )
    .unwrap();
    lethal_next_tick(&mut p);
    let expected = p.slayer_reward(&offer).unwrap().points;
    p.advance(0.1, &mut DrawValue(0.));
    assert_eq!(p.slayer.points, expected);
    assert_eq!(p.slayer.completed, 1);
    assert!(p.slayer.task.is_none());
    assert!(p.activity.is_none());
}

#[test]
fn tower_guardian_pays_once_and_opens_the_next_checkpoint() {
    let mut p = hero();
    assert_eq!(p.calendar.week(), 128);
    let start = || Command::StartCombat {
        kind: FightKind::Tower,
        target: "tower".into(),
    };
    cmd(&mut p, start()).unwrap();
    for _ in 0..2 {
        if let Some(Activity::Combat(f)) = &mut p.activity {
            f.floor = 10;
        }
        lethal_next_tick(&mut p);
        p.advance(0.1, &mut DrawValue(0.));
    }
    assert_eq!(p.tower.tokens, 26); // at floor 10: 8 ordinary per kill + 10 first-time
    assert_eq!(p.tower.cleared.len(), 1);
    assert_eq!(p.qty("gem_chest"), 1);
    cmd(&mut p, start()).unwrap();
    assert!(matches!(&p.activity, Some(Activity::Combat(f)) if f.floor == 11));
}

#[test]
fn priority_bar_skips_locked_choices_and_saved_loadout_round_trips_it() {
    let mut p = hero();
    let toggle = || Command::Prep {
        order: PrepCommand::ToggleAbility {
            id: "rending_slash".into(),
        },
    };
    assert!(cmd(&mut p, toggle()).is_err());
    p.skill_xp.insert("attack".into(), DATA.xp[10]);
    cmd(&mut p, toggle()).unwrap();
    cmd(
        &mut p,
        Command::Prep {
            order: PrepCommand::MoveAbility {
                id: "rending_slash".into(),
                earlier: true,
            },
        },
    )
    .unwrap();
    cmd(
        &mut p,
        Command::Prep {
            order: PrepCommand::Save {
                slot: 1,
                name: "Bleeder".into(),
            },
        },
    )
    .unwrap();
    cmd(&mut p, toggle()).unwrap();
    assert_eq!(p.ability_bar(), ["power_strike"]);
    cmd(
        &mut p,
        Command::Prep {
            order: PrepCommand::Apply { slot: 1 },
        },
    )
    .unwrap();
    assert_eq!(p.ability_bar(), ["rending_slash", "power_strike"]);
}

fn lethal_next_tick(p: &mut Player) {
    let Some(Activity::Combat(f)) = &mut p.activity else {
        panic!("a fight should be active");
    };
    f.monster_hp = 1.;
    f.respawn = 0.;
    f.enemy_status.insert(
        "bleed".into(),
        Status {
            left: 2.,
            elapsed: 0.99,
            power: 2.,
            stacks: 1,
        },
    );
}

#[test]
fn compendium_claims_once_and_keeps_discoveries_after_a_sale() {
    let mut p = hero();
    let group = &DATA.compendium.groups[0];
    let group_claim = || Command::Compendium {
        order: CompendiumCommand::Group {
            id: group.id.clone(),
        },
    };
    assert!(cmd(&mut p, group_claim()).is_err());
    for id in &group.monsters {
        p.bestiary.insert(id.clone(), 25);
    }
    let gold = p.gold;
    let bonus = p.modifier("gold");
    cmd(&mut p, group_claim()).unwrap();
    assert!(cmd(&mut p, group_claim()).is_err());
    assert_eq!(p.gold, gold + group.gold as f64);
    assert!((p.modifier("gold") - bonus - group.mods["gold"]).abs() < 1e-9);
    cmd(
        &mut p,
        Command::Buy {
            item: "bronze_sword".into(),
            quantity: 1,
        },
    )
    .unwrap();
    cmd(
        &mut p,
        Command::Sell {
            item: "bronze_sword".into(),
            quantity: 1,
        },
    )
    .unwrap();
    assert!(p.discoveries.contains("bronze_sword"));
    assert_eq!(p.qty("bronze_sword"), 0);
}
