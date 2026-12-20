use crabgame_engine::{
    Activity, Command, Draw, FightKind, Player, Profile, catalog::DATA, forge::ForgeCommand,
    weekly::boss_for_week,
};

struct DrawValue(f64);
impl Draw for DrawValue {
    fn unit(&mut self) -> f64 {
        self.0
    }
}
fn at(iso: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(iso)
        .unwrap()
        .timestamp_millis()
}
fn fighter(iso: &str) -> Player {
    let mut player = Player::new(Profile {
        name: "Parity Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    for id in ["attack", "strength", "defense", "hitpoints"] {
        player.skill_xp.insert(id.into(), DATA.xp[40]);
    }
    player.hp = player.max_hp();
    player.calendar.at = at(iso);
    player
}
fn challenge(p: &mut Player) {
    p.apply(
        Command::StartCombat {
            kind: FightKind::Weekly,
            target: "weekly".into(),
        },
        &mut DrawValue(0.99),
    )
    .unwrap();
}

#[test]
fn browser_cycle_boundary_and_rotation_boss_ids() {
    let ids: Vec<_> = (120..132)
        .map(|week| boss_for_week(week).id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "lich_queen",
            "hydra",
            "rimeheart",
            "colossus",
            "leviathan",
            "ashen_wyrm",
            "lich_queen",
            "colossus",
            "leviathan",
            "ashen_wyrm",
            "hydra",
            "rimeheart"
        ]
    );
}

#[test]
fn weekly_claim_retry_and_rollover_match_browser_checkpoints() {
    let baseline: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let mut p = fighter("2026-06-23T12:00:00.000Z");
    challenge(&mut p);
    let week = p.calendar.week();
    let claim = Command::ClaimWeekly { week, index: 0 };
    let case = &baseline["results"]["combat.weekly-claim-and-retry"];
    assert!(p.apply(claim.clone(), &mut DrawValue(0.99)).is_err());
    assert_eq!(
        serde_json::to_value(&p.weekly.claimed).unwrap(),
        case["not-reached"]["claimed"]
    );
    p.weekly.dealt = 1200.;
    p.weekly.hp = 1000.;
    if let Some(Activity::Combat(f)) = &mut p.activity {
        f.monster_hp = 1000.;
    }
    let gold = p.gold;
    p.apply(claim.clone(), &mut DrawValue(0.99)).unwrap();
    assert_eq!(
        (p.gold - gold) as u64,
        case["claimed"]["reward"]["gold"].as_u64().unwrap()
    );
    assert_eq!(p.qty("stardust"), case["claimed"]["dust"].as_u64().unwrap());
    assert_eq!(
        serde_json::to_value(&p.weekly.claimed).unwrap(),
        case["claimed"]["claimed"]
    );
    p.apply(Command::Stop, &mut DrawValue(0.99)).unwrap();
    challenge(&mut p);
    assert!(p.apply(claim, &mut DrawValue(0.99)).is_err());
    assert_eq!(
        p.weekly.attempts,
        case["retry"]["attempts"].as_u64().unwrap()
    );
    assert!(
        matches!(&p.activity, Some(Activity::Combat(f)) if f.monster_hp == case["retry"]["hp"].as_f64().unwrap())
    );
    for (name, elapsed, reopening) in [("live", 0.1, false), ("closed", 61., true)] {
        let mut p = fighter("2026-06-28T23:59:30Z");
        challenge(&mut p);
        p.weekly.claimed.insert(0);
        p.calendar.at += 61_000;
        let report = p.progress(elapsed, reopening, &mut DrawValue(0.99));
        let expected = &baseline["results"][format!("clock.monday-{name}")]["after"];
        assert_eq!(p.weekly.week, expected["week"].as_i64());
        assert_eq!(
            serde_json::to_value(&p.weekly.claimed).unwrap(),
            expected["claimed"]
        );
        assert!(p.activity.is_none());
        assert!(report.is_none());
    }
}

#[test]
fn reflection_ends_a_mutual_kill_before_paying_trophy() {
    let mut p = fighter("2026-06-21T12:00:00Z");
    assert_eq!(p.weekly_boss().id, "leviathan");
    challenge(&mut p);
    p.food = None;
    p.hp = 1.;
    p.weekly.hp = 4.;
    p.prep.auto = true;
    if let Some(Activity::Combat(fight)) = &mut p.activity {
        fight.monster_hp = 4.;
        fight.player_timer = 9.;
        fight.energy = 100.;
    }
    // A deterministic critical ability hits for at least four (two after resistance
    // with a low weapon roll). Increase Strength so a high roll clears the pool.
    p.skill_xp.insert("strength".into(), DATA.xp[99]);
    struct Blow(usize);
    impl Draw for Blow {
        fn unit(&mut self) -> f64 {
            self.0 += 1;
            if self.0 == 3 { 0.99 } else { 0. }
        }
    }
    p.advance(0.1, &mut Blow(0));
    assert_eq!(p.weekly.hp, 0.);
    assert_eq!(p.stats.deaths, 1);
    assert!(!p.weekly.killed);
    assert_eq!(p.qty("abyssal_mantle"), 0);
    challenge(&mut p);
    assert!(matches!(&p.activity, Some(Activity::Combat(f)) if f.monster_hp == 0.));
}

#[test]
fn forge_preview_and_transactions_preserve_slot_and_fusion_rules() {
    let mut p = fighter("2026-06-21T12:00:00Z");
    p.gold = 100_000.;
    p.inventory.insert("stardust".into(), 400);
    p.inventory.insert("starlight_shard".into(), 3);
    p.inventory.insert("death_rune".into(), 120);
    p.forge.enchantments.insert("cape".into(), 5);
    let enchant = |protect| Command::Forge {
        order: ForgeCommand::Enchant {
            slot: "cape".into(),
            level: 5,
            protect,
        },
    };
    p.apply(enchant(true), &mut DrawValue(0.99)).unwrap();
    assert_eq!(p.enchant_level("cape"), 5);
    assert_eq!(p.qty("starlight_shard"), 2);
    p.apply(enchant(false), &mut DrawValue(0.99)).unwrap();
    assert_eq!(p.enchant_level("cape"), 4);
    assert!(p.apply(enchant(false), &mut DrawValue(0.99)).is_err());
    p.inventory.insert("veil_mantle_rare".into(), 1);
    p.apply(
        Command::Equip {
            item: "veil_mantle_rare".into(),
        },
        &mut DrawValue(0.),
    )
    .unwrap();
    let reforge = Command::Forge {
        order: ForgeCommand::Reforge {
            item: "veil_mantle_rare".into(),
            slot: Some("cape".into()),
            sealed: true,
        },
    };
    p.apply(reforge.clone(), &mut DrawValue(0.)).unwrap();
    assert_eq!(p.forge.heat, 1);
    p.apply(reforge, &mut DrawValue(0.999)).unwrap();
    assert_eq!(p.forge.heat, 0);
    assert_eq!(p.equipment["cape"], "veil_mantle_mythic");
    assert_eq!(p.qty("starlight_shard"), 0);
    p.inventory.insert("astral_charm_common".into(), 4);
    p.inventory.insert("moonlit_aegis_common".into(), 3);
    p.locked.insert("astral_charm_common".into());
    assert_eq!(p.fuse_inputs("common"), vec!["moonlit_aegis_common"; 3]);
    p.apply(
        Command::Forge {
            order: ForgeCommand::Fuse {
                quality: "common".into(),
                base: "veil_mantle".into(),
            },
        },
        &mut DrawValue(0.99),
    )
    .unwrap();
    p.apply(
        Command::Forge {
            order: ForgeCommand::Reshape {
                item: "veil_mantle_rare".into(),
                base: "astral_charm".into(),
            },
        },
        &mut DrawValue(0.99),
    )
    .unwrap();
    assert_eq!(p.qty("astral_charm_common"), 4);
    assert_eq!(p.qty("moonlit_aegis_common"), 0);
    assert_eq!(p.qty("astral_charm_rare"), 1);
}
