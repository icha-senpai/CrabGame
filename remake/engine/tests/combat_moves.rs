use crabgame_engine::{
    Activity, Charge, Command, Draw, Fight, FightKind, Player, Profile, QuestState, Status,
    catalog::DATA,
};

struct Roll(f64);
impl Draw for Roll {
    fn unit(&mut self) -> f64 {
        self.0
    }
}
fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Parity Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    p.calendar.at = 1_782_216_000_000;
    p.created_at = p.calendar.at;
    p
}
fn fight(p: &mut Player, kind: FightKind, target: &str) {
    p.apply(
        Command::StartCombat {
            kind,
            target: target.into(),
        },
        &mut Roll(0.99),
    )
    .unwrap();
}
fn live(p: &mut Player) -> &mut Fight {
    match p.activity.as_mut().expect("active fight") {
        Activity::Combat(f) => f,
        _ => panic!("not combat"),
    }
}
fn charge(id: &str, left: f64) -> Charge {
    Charge {
        id: id.into(),
        left,
        damage: 0.,
        archer_checked: true,
        braced: false,
    }
}

#[test]
fn tower_rivals_use_founding_roster_order_elapsed_days_and_hero_tie_priority() {
    let mut p = hero();
    p.apply(
        Command::Visit {
            route: "/tower".into(),
        },
        &mut Roll(0.99),
    )
    .unwrap();
    let rows = p.tower_rivals();
    assert_eq!(rows.len(), 61);
    // Captured from the original's towerRivals at creation, then day 14/100.
    assert_eq!(
        (&*rows[0].name, &*rows[0].guild.unwrap().id, rows[0].best),
        ("Halor", "g16", 99)
    );
    assert_eq!((&*rows[1].name, rows[1].best), ("Asharald", 99));
    assert_eq!((&*rows[2].name, rows[2].best), ("Dorolyn", 99));
    assert!(rows[60].guild.is_none());
    p.tower.best = 99;
    assert!(p.tower_rivals()[0].guild.is_none());
    p.tower.best = 90;
    p.calendar.at += 14 * 86_400_000;
    let rows = p.tower_rivals();
    assert_eq!(
        (rows[0].best, rows.iter().position(|r| r.guild.is_none())),
        (108, Some(6))
    );
    p.calendar.at += 86 * 86_400_000;
    let rows = p.tower_rivals();
    assert_eq!(
        (rows[0].best, rows.iter().position(|r| r.guild.is_none())),
        (139, Some(28))
    );
}

#[test]
fn guardian_reward_preview_is_the_first_clear_payout() {
    let mut p = hero();
    assert!(Player::guardian_reward(49).is_none());
    let reward = Player::guardian_reward(50).unwrap();
    assert_eq!((reward.tokens, reward.chests, reward.shard), (50, 2, true));
    p.tower.best = 49;
    fight(&mut p, FightKind::Tower, "tower");
    live(&mut p).floor = 50;
    live(&mut p).monster_hp = 0.;
    p.advance(0.1, &mut Roll(0.99));
    assert_eq!(p.qty("gem_chest"), reward.chests);
    assert_eq!(p.qty("starlight_shard"), 1);
    assert_eq!(live(&mut p).floor, 51);
    assert!(p.tower.cleared.contains(&50));
    let floor = p
        .weekly_records()
        .find(|row| row.measure == crabgame_engine::records::Measure::Floor)
        .unwrap();
    assert_eq!((floor.current, floor.best), (50., 50.));
}

#[test]
fn move_priority_jitter_and_pause_use_the_authored_order() {
    // The browser's troll has slam before mend. Alphabetical iteration reverses that.
    let mut p = hero();
    fight(&mut p, FightKind::Boss, "troll_lord");
    p.advance(0.1, &mut Roll(0.25));
    let f = live(&mut p);
    assert!((f.move_timers["slam"] - 9.1).abs() < 1e-10);
    assert!((f.move_timers["mend"] - 17.15).abs() < 1e-10);
    f.move_timers.insert("slam".into(), 0.05);
    f.move_timers.insert("mend".into(), 0.05);
    p.advance(0.1, &mut Roll(0.99));
    let f = live(&mut p);
    assert_eq!(f.charge.as_ref().unwrap().id, "slam");
    assert_eq!(f.move_timers["mend"], 0.05);
    let mut restored: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert!(live(&mut restored).charge.as_ref().unwrap().braced);
    restored.advance(0.1, &mut Roll(0.99));
    let f = live(&mut restored);
    assert_eq!(f.move_timers["mend"], 0.05);
    assert!((f.charge.as_ref().unwrap().left - 2.9).abs() < 1e-10);
    restored.apply(Command::Stop, &mut Roll(0.99)).unwrap();
    assert_eq!(restored.style, "attack");
}

#[test]
fn ward_or_brace_guards_a_charged_breath_and_prevents_burn() {
    let mut p = hero();
    p.food = None;
    p.quests.insert(
        "dragon_slayer".into(),
        QuestState {
            done: true,
            ..Default::default()
        },
    );
    p.skill_xp.insert("hitpoints".into(), DATA.xp[90]);
    p.hp = p.max_hp();
    fight(&mut p, FightKind::Boss, "ancient_dragon");
    let f = live(&mut p);
    f.move_timers.insert("breath".into(), 0.);
    let mut unguarded = p.clone();
    unguarded.prep.brace = false;
    let mut warded = unguarded.clone();
    live(&mut warded).boons.insert("hero:ward".into(), 8.);
    for hero in [&mut p, &mut unguarded, &mut warded] {
        hero.advance(0.1, &mut Roll(0.99));
        live(hero).charge.as_mut().unwrap().left = 0.05;
        hero.advance(0.1, &mut Roll(0.99));
    }
    assert_eq!(
        p.hp, warded.hp,
        "a ward qualifies as guard, rather than applying twice"
    );
    assert!(p.hp > unguarded.hp);
    assert!(!live(&mut p).player_status.contains_key("burn"));
    assert!(live(&mut unguarded).player_status.contains_key("burn"));
    assert_eq!(p.style, "attack");
}

#[test]
fn due_bleed_breaks_mend_before_a_scheduled_turn() {
    let reference: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    for mode in ["no-bleed", "due-bleed"] {
        let mut p = hero();
        fight(&mut p, FightKind::Boss, "troll_lord");
        let f = live(&mut p);
        f.monster_hp = 125.;
        f.charge = Some(charge("mend", 0.05));
        if mode == "due-bleed" {
            f.enemy_status.insert(
                "bleed".into(),
                Status {
                    left: 3.,
                    elapsed: 0.99,
                    power: 18.,
                    stacks: 1,
                },
            );
        }
        p.advance(0.1, &mut Roll(0.99));
        let f = live(&mut p);
        let expected = &reference["results"][format!("combat.mend-{mode}")]["resolved"];
        assert!(
            (f.monster_hp - expected["hp"].as_f64().unwrap()).abs() < 1e-9,
            "{mode}: {}",
            f.monster_hp
        );
        assert!(f.charge.is_none());
        assert!(f.notes[0].contains(if mode == "due-bleed" {
            "broke"
        } else {
            "healed"
        }));
    }
}

#[test]
fn both_boss_phases_trigger_only_after_the_next_surviving_scheduled_swing() {
    let mut p = hero();
    p.skill_xp.insert("strength".into(), DATA.xp[30]);
    fight(&mut p, FightKind::Boss, "troll_lord");
    let f = live(&mut p);
    f.monster_hp = 100.;
    p.advance(0.1, &mut Roll(0.99));
    assert_eq!(live(&mut p).phase, 0);
    live(&mut p).player_timer = 10.;
    p.advance(0.1, &mut Roll(0.99)); // a miss still consumes the scheduled swing
    let f = live(&mut p);
    assert_eq!(f.phase, 2);
    assert!(f.notes[0].contains("Desperate") && f.notes[1].contains("Enraged"));
    assert!(f.player_status.contains_key("weaken"));
}

#[test]
fn an_immediate_ranged_interrupt_learns_the_move_without_spending_an_arrow() {
    let mut p = hero();
    p.style = "ranged".into();
    p.skill_xp.insert("ranged".into(), DATA.xp[30]);
    p.equipment.insert("weapon".into(), "oak_bow".into());
    p.equipment.insert("ammo".into(), "bronze_arrow".into());
    p.inventory.insert("bronze_arrow".into(), 10);
    // A reaction happens outside the scheduled attack's ammo charge.
    p.prep
        .bars
        .insert("ranged".into(), vec!["crippling_shot".into()]);
    fight(&mut p, FightKind::Area, "rat");
    let f = live(&mut p);
    f.energy = 45.;
    f.move_timers.insert("frenzy".into(), 0.05);
    struct Hit(bool);
    impl Draw for Hit {
        fn unit(&mut self) -> f64 {
            if std::mem::replace(&mut self.0, true) {
                0.001
            } else {
                0.99
            }
        }
    }
    p.advance(0.1, &mut Hit(false));
    assert_eq!(p.qty("bronze_arrow"), 10);
    assert!(p.compendium.moves["rat"].contains("frenzy"));
    let f = live(&mut p);
    assert!(f.charge.is_none() && f.enemy_status.contains_key("slow"));
    assert_eq!(f.energy, 0.);
    f.player_timer = 10.;
    p.advance(0.1, &mut Roll(0.99));
    assert_eq!(p.qty("bronze_arrow"), 9);
}

#[test]
fn a_thief_can_escape_before_the_same_steps_scheduled_attack() {
    let mut p = hero();
    fight(&mut p, FightKind::Area, "goblin");
    let gold = p.gold;
    let f = live(&mut p);
    f.stolen = 3;
    f.flee = 0.05;
    f.monster_hp = 1.;
    f.player_timer = 10.;
    p.advance(0.1, &mut Roll(0.99));
    assert_eq!(p.stats.kills, 0);
    assert_eq!(p.gold, gold);
    let f = live(&mut p);
    assert_eq!(f.stolen, 0);
    assert_eq!(f.respawn, 1.5);
    assert!(f.notes[0].contains("3 gold"));
}

#[test]
fn lethal_enemy_status_pays_xp_before_a_due_player_status() {
    let mut p = hero();
    fight(&mut p, FightKind::Area, "rat");
    let hp = p.hp;
    let xp = p.skill_xp.get("attack").copied().unwrap_or(0.);
    let f = live(&mut p);
    f.monster_hp = 1.;
    let due = Status {
        left: 3.,
        elapsed: 0.99,
        power: 40.,
        stacks: 1,
    };
    f.player_status.insert("burn".into(), due.clone());
    f.enemy_status.insert("bleed".into(), due);
    p.advance(0.1, &mut Roll(0.99));
    assert_eq!(p.hp, hp);
    assert_eq!(p.stats.kills, 1);
    assert_eq!(p.stats.deaths, 0);
    assert!(p.skill_xp["attack"] > xp);
    p.advance(1.5, &mut Roll(0.99));
    assert!(live(&mut p).player_status.contains_key("burn"));
}

#[test]
fn defeat_ends_the_active_hunt_streak_but_keeps_this_lifes_best() {
    let mut p = hero();
    p.hunt_streak = 6;
    fight(&mut p, FightKind::Area, "rat");
    live(&mut p).player_status.insert(
        "burn".into(),
        Status {
            left: 3.,
            elapsed: 0.99,
            power: 1000.,
            stacks: 1,
        },
    );
    p.advance(0.1, &mut Roll(0.99));
    assert_eq!(p.stats.deaths, 1);
    assert_eq!(p.hunt_streak, 0);
    assert_eq!(p.best_hunt_streak(), 6);
}
