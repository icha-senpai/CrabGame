use crabgame_engine::{
    Activity, Command, Draw, FightKind, Player, Profile, Status,
    aether::AetherCommand,
    catalog::DATA,
    hunt_board::{Offer, Task},
    lodge::{LodgeCommand, Poster},
};

struct Roll(f64);
impl Draw for Roll {
    fn unit(&mut self) -> f64 {
        self.0
    }
}
fn hunter() -> Player {
    let mut p = Player::new(Profile {
        name: "Parity Fixture".into(),
        ..Default::default()
    })
    .unwrap();
    p.calendar.at = 1_782_216_000_000; // 2026-06-23T12:00:00Z
    for id in ["attack", "strength", "defense", "hitpoints"] {
        p.skill_xp.insert(id.into(), DATA.xp[40]);
    }
    p.hp = p.max_hp();
    p
}
fn apply(p: &mut Player, command: Command) -> Result<(), String> {
    p.apply(command, &mut Roll(0.99))
}
fn visit(p: &mut Player) {
    apply(
        p,
        Command::Visit {
            route: "/slayer".into(),
        },
    )
    .unwrap();
}
fn fight(p: &mut Player, kind: FightKind, id: &str) -> Result<(), String> {
    apply(
        p,
        Command::StartCombat {
            kind,
            target: id.into(),
        },
    )
}
fn live(p: &mut Player) -> &mut crabgame_engine::Fight {
    match p.activity.as_mut().expect("fight active") {
        Activity::Combat(f) => f,
        _ => panic!("not combat"),
    }
}
fn lethal_swing(p: &mut Player) {
    let encounter = live(p).clone();
    let m = p.fight_monster(&encounter).unwrap();
    let moves = p.encounter_moves(&encounter, &m);
    let f = live(p);
    for id in moves {
        // The fixture tests a scheduled attack, not first-use move jitter.
        f.move_timers.insert(id.into(), DATA.moves[id].every);
    }
    f.monster_hp = 1.;
    f.player_timer = 10.;
    struct Swing(bool);
    impl Draw for Swing {
        fn unit(&mut self) -> f64 {
            if std::mem::replace(&mut self.0, true) {
                0.001
            } else {
                0.99
            }
        }
    }
    p.advance(0.1, &mut Swing(false));
}

#[test]
fn bounty_tracking_and_rewards_stay_separate_from_slayer_tasks() {
    for matching_task in [false, true] {
        let mut p = hunter();
        visit(&mut p);
        assert_eq!(p.lodge.posters.len(), 3);
        p.lodge.posters[0] = Poster {
            id: 1,
            monster: "goblin".into(),
            stars: 2,
            traits: vec!["colossal".into()],
            epithet: "one_eye".into(),
            until: p.calendar.at + 86_400_000,
            tracks: 19,
            found: false,
            retry_at: 0,
        };
        assert!(fight(&mut p, FightKind::Bounty, "1").is_err());
        if matching_task {
            p.slayer.task = Some(Task {
                offer: Offer {
                    kind: "easy".into(),
                    monster: "goblin".into(),
                    total: 10,
                },
                left: 10,
            });
        }
        assert!(fight(&mut p, FightKind::Area, "goblin").is_ok());
        lethal_swing(&mut p);
        let xp = p.skill_xp.get("slayer").copied().unwrap_or(0.);
        assert_eq!(p.lodge.posters[0].tracks, 20);
        assert!(p.lodge.posters[0].found);
        assert_eq!(xp > 0., matching_task);
        let kills = p.stats.kills;
        let points = p.slayer.points;
        let gold = p.gold;
        let expected = p.bounty_reward(&p.lodge.posters[0]);
        assert_eq!(
            (expected.xp, expected.gold, expected.points),
            (90., 1200., 90)
        );
        fight(&mut p, FightKind::Bounty, "1").unwrap();
        assert_eq!(live(&mut p).monster_hp, 60.);
        let pay = (1200. * p.gold_multiplier()).floor();
        lethal_swing(&mut p);
        assert_eq!(p.stats.kills, kills);
        assert_eq!(p.slayer.points - points, 90);
        assert_eq!(p.gold - gold, pay);
        assert!(p.skill_xp["slayer"] > xp);
        assert!(p.lodge.trophies.contains("one_eye"));
        assert_eq!(p.lodge.named["one_eye"].count, 1);
        assert!(p.poster_by_target("1").is_none() && p.activity.is_none());
        assert_eq!(
            p.slayer.task.as_ref().map(|t| t.left),
            matching_task.then_some(9)
        );
    }
}

#[test]
fn bounty_cooldown_and_shared_beast_hp_survive_a_save() {
    let mut p = hunter();
    visit(&mut p);
    let id = p.lodge.posters[0].id.to_string();
    p.lodge.posters[0].found = true;
    p.prep.retreat = true;
    p.food = None;
    p.hp = 1.;
    fight(&mut p, FightKind::Bounty, &id).unwrap();
    p.advance(0.1, &mut Roll(0.99));
    assert!(p.activity.is_none());
    let expires = p.poster_by_target(&id).unwrap().retry_at;
    assert_eq!(expires - p.calendar.at, 3_600_000);
    let mut p: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert!(fight(&mut p, FightKind::Bounty, &id).is_err());
    p.calendar.at = expires;
    assert!(fight(&mut p, FightKind::Bounty, &id).is_ok());

    let leg = p.beast_leg();
    let beast = p.lodge.beast.as_mut().unwrap();
    beast.hp = (beast.max * 0.4).floor();
    beast.tracks.insert(leg, 5);
    let id = beast.id.clone();
    let hp = beast.hp;
    fight(&mut p, FightKind::Beast, &id).unwrap();
    assert_eq!(live(&mut p).monster_hp, hp);
    apply(&mut p, Command::Stop).unwrap();
    fight(&mut p, FightKind::Beast, &id).unwrap();
    assert_eq!(live(&mut p).monster_hp, hp);
}

#[test]
fn roamer_direct_hit_and_bleed_rewards_match_browser() {
    let reference: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    for mode in ["direct", "bleed"] {
        let mut p = hunter();
        visit(&mut p);
        let leg = p.beast_leg();
        let b = p.lodge.beast.as_mut().unwrap();
        b.hp = 1.;
        b.tiers = 2;
        b.tracks.insert(leg, 5);
        let id = b.id.clone();
        fight(&mut p, FightKind::Beast, &id).unwrap();
        if mode == "direct" {
            lethal_swing(&mut p);
        } else {
            live(&mut p).enemy_status.insert(
                "bleed".into(),
                Status {
                    left: 3.,
                    elapsed: 0.99,
                    power: 12.,
                    stacks: 1,
                },
            );
            p.advance(0.1, &mut Roll(0.99));
        }
        let b = p.lodge.beast.as_ref().unwrap();
        let expected = &reference["results"][format!("combat.roamer-lethal-{mode}")]["settled"];
        assert_eq!(p.slayer.points, expected["points"].as_u64().unwrap());
        assert_eq!(
            p.skill_xp.get("slayer").copied().unwrap_or(0.),
            expected["xp"].as_f64().unwrap()
        );
        assert_eq!(b.tiers as u64, expected["tier"].as_u64().unwrap());
        assert_eq!(p.qty("gem_chest"), expected["chests"].as_u64().unwrap());
        assert_eq!(
            p.qty("starlight_shard"),
            expected["shards"].as_u64().unwrap()
        );
        assert!(b.slain && p.activity.is_none());
    }
}

#[test]
fn superior_craft_task_waits_for_the_first_live_secondary_check() {
    let mut p = hunter();
    p.apply(
        Command::Visit {
            route: "/slayer".into(),
        },
        &mut Roll(0.),
    )
    .unwrap();
    let offer = p.lodge.craft.offers[0].clone();
    assert_eq!(offer.target, 100.);
    assert_eq!(offer.skill, "mining");
    assert!(offer.superior);
    let order = Command::Lodge {
        order: LodgeCommand::TakeCraft { id: offer.id },
    };
    apply(&mut p, order.clone()).unwrap();
    assert!(apply(&mut p, order).is_err());
    p.skill_xp.insert("mining".into(), offer.target);
    let reward = p.craft_reward(&offer);
    assert_eq!((reward.points, reward.gold, reward.xp), (30, 380., 10.));
    assert_eq!(reward.item, Some("gem_chest"));
    assert!(reward.slayer > 0.);
    p.progress(61., true, &mut Roll(0.99));
    assert!(p.lodge.craft.task.is_some());
    assert_eq!(p.slayer.points, 0);
    p.calendar.at += 2000;
    p.progress(0.1, false, &mut Roll(0.99));
    assert_eq!(p.slayer.points, 30);
    assert_eq!(p.skill_xp["slayer"], reward.slayer);
    assert_eq!(p.skill_xp["mining"], offer.target + 10.);
    assert_eq!(p.qty("gem_chest"), 1);
    p.calendar.at += 2000;
    p.progress(0.1, false, &mut Roll(0.99));
    assert_eq!(p.qty("gem_chest"), 1);
}

#[test]
fn echo_unlock_and_first_win_perks_are_lifetime_not_life_rewards() {
    let mut p = hunter();
    let id = "echo_goblin_king";
    assert!(fight(&mut p, FightKind::Boss, id).is_err());
    p.crown
        .endings
        .insert(DATA.crown.endings[0].id.clone(), p.calendar.at);
    assert!(fight(&mut p, FightKind::Boss, "echo_kraken").is_err());
    fight(&mut p, FightKind::Boss, id).unwrap();
    assert_eq!(live(&mut p).monster_hp, 288.);
    let f = live(&mut p).clone();
    let m = p.fight_monster(&f).unwrap();
    assert_eq!(p.encounter_moves(&f, &m), ["slam"]);
    let base = p.modifier("xp");
    lethal_swing(&mut p);
    assert!(p.echoes.contains("goblin_king"));
    assert!((p.modifier("xp") - base - 0.01).abs() < 1e-9);
    assert_eq!(p.qty("starlight_shard"), 1);
    apply(&mut p, Command::Stop).unwrap();
    fight(&mut p, FightKind::Boss, id).unwrap();
    lethal_swing(&mut p);
    assert_eq!(p.qty("starlight_shard"), 2);
    assert_eq!(p.echoes.len(), 1);
    for skill in &DATA.skills {
        p.skill_xp.insert(skill.id.clone(), DATA.xp[40]);
    }
    apply(
        &mut p,
        Command::Aether {
            order: AetherCommand::Ascend {
                count: 0,
                race: "human".into(),
                trial: None,
            },
        },
    )
    .unwrap();
    assert!(p.echoes_open() && p.echoes.contains("goblin_king"));
    assert!(p.crown.found.is_empty() && p.crown.chosen.is_none());
}
