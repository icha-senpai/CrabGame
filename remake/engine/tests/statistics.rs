use crabgame_engine::{
    Command, Draw, Player, Profile,
    aether::AetherCommand,
    calendar::Calendar,
    catalog::DATA,
    records::{Measure, Rate, RecordRow},
};

const TUESDAY: i64 = 1_782_216_000_000;
const WEEK: i64 = 7 * 86_400_000;
const FIVE_MIN: i64 = 300_000;

struct Fixed;
impl Draw for Fixed {
    fn unit(&mut self) -> f64 {
        0.99
    }
}

fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Rowan".into(),
        ..Profile::default()
    })
    .unwrap();
    p.calendar = Calendar::at(TUESDAY, 0);
    p
}

fn record(p: &Player, key: Measure) -> RecordRow {
    p.weekly_records().find(|r| r.measure == key).unwrap()
}

fn reopen(p: &mut Player) {
    p.progress(0., true, &mut Fixed);
}

#[test]
fn rollover_captures_damage_before_the_weekly_boss_resets_and_announces_once() {
    let mut p = hero();
    p.stats.kills = 500; // An existing hero starts measuring from their current total.
    reopen(&mut p);
    assert_eq!(record(&p, Measure::Kills).current, 0.);

    p.stats.kills += 10;
    p.weekly.dealt = 900.;
    p.progress(0., false, &mut Fixed);
    assert_eq!(record(&p, Measure::Kills).last, None);
    assert_eq!(record(&p, Measure::Kills).best, 10.);
    assert!(!p.notice.contains("Best week!"));

    p.calendar = Calendar::at(TUESDAY + WEEK, 0);
    reopen(&mut p);
    let damage = record(&p, Measure::Damage);
    assert_eq!(
        (damage.current, damage.last, damage.best),
        (0., Some(900.), 900.)
    );
    assert_eq!(record(&p, Measure::Kills).last, Some(10.));
    p.stats.kills += 11;
    p.progress(0., false, &mut Fixed);
    assert_eq!(p.notice, "Best week! Kills");
    p.notice.clear();
    p.stats.kills += 2;
    p.progress(0., false, &mut Fixed);
    assert!(!p.notice.contains("Best week!"));
    assert_eq!(record(&p, Measure::Kills).best, 13.);
}

#[test]
fn rates_use_wall_clock_intervals_and_history_is_bounded() {
    let mut p = hero();
    reopen(&mut p);
    assert_eq!(p.recent_rate(Rate::Gold), None);
    p.stats.earned += 100;
    p.calendar.at += FIVE_MIN - 1;
    p.progress(0., false, &mut Fixed);
    assert_eq!(p.recent_rate(Rate::Gold), None);
    p.calendar.at += 1;
    p.progress(0., false, &mut Fixed);
    assert_eq!(p.recent_rate(Rate::Gold), Some(1200.));
    assert_eq!(p.rate_history(Rate::Gold), [(TUESDAY + FIVE_MIN, 1200.)]);

    p.calendar.at += 12 * FIVE_MIN;
    p.stats.earned += 300;
    reopen(&mut p);
    assert_eq!(p.recent_rate(Rate::Gold), Some(300.));
    for _ in 0..300 {
        p.calendar.at += FIVE_MIN;
        p.progress(0., false, &mut Fixed);
    }
    assert_eq!(p.rate_history(Rate::Gold).len(), 287);
    assert_eq!(p.recent_rate(Rate::Gold), Some(0.));
}

#[test]
fn quality_counts_rolls_by_grade_and_ignores_normal_crafts() {
    struct Fine;
    impl Draw for Fine {
        fn unit(&mut self) -> f64 {
            0.1
        }
    }

    let mut p = hero();
    p.skill_xp.insert("smithing".into(), DATA.xp[4]);
    p.inventory.insert("bronze_bar".into(), 2);
    p.apply(
        Command::StartSkill {
            skill: "smithing".into(),
            action: "bronze_sword".into(),
        },
        &mut Fine,
    )
    .unwrap();
    p.advance(4., &mut Fine);
    assert_eq!(p.qty("bronze_sword_q1"), 1);
    assert_eq!(p.stats.crafted_quality, [1, 0, 0]);
    p.advance(4., &mut Fixed);
    assert_eq!(p.qty("bronze_sword"), 1);
    assert_eq!(p.stats.crafted_quality, [1, 0, 0]);
}

#[test]
fn old_save_and_rebirth_preserve_totals_but_rebase_slayer_and_keep_samples() {
    let mut p = hero();
    p.stats.earned = 600;
    p.hunt_streak = 7;
    p.slayer.completed = 2;
    let mut old = serde_json::to_value(p).unwrap();
    let fields = old.as_object_mut().unwrap();
    fields.remove("records");
    fields.remove("history");
    fields.remove("previous_hunt_best");
    let stats = fields.get_mut("stats").unwrap().as_object_mut().unwrap();
    stats.remove("crafted_quality");
    let mut p: Player = serde_json::from_value(old).unwrap();
    reopen(&mut p);
    assert_eq!(p.best_hunt_streak(), 7);
    assert_eq!(p.stats.crafted_quality, [0; 3]);
    assert_eq!(record(&p, Measure::Gold).current, 0.);
    assert_eq!(record(&p, Measure::Slayer).current, 0.);

    for skill in &DATA.skills {
        p.skill_xp.insert(skill.id.clone(), DATA.xp[40]);
    }
    p.slayer.completed = 5;
    p.stats.earned += 100;
    p.calendar.at += FIVE_MIN;
    reopen(&mut p);
    p.apply(
        Command::Aether {
            order: AetherCommand::Ascend {
                count: 0,
                race: "human".into(),
                trial: None,
            },
        },
        &mut Fixed,
    )
    .unwrap();
    assert_eq!(p.stats.earned, 700);
    assert_eq!(p.best_hunt_streak(), 0);
    assert_eq!(record(&p, Measure::Slayer).best, 3.);
    p.slayer.completed = 1;
    assert_eq!(record(&p, Measure::Slayer).current, 1.);
    p.calendar.at += FIVE_MIN;
    reopen(&mut p);
    let p: Player = serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap();
    assert!(p.recent_rate(Rate::Xp).unwrap() >= 0.); // The average spans the gains before rebirth, too.
    assert_eq!(p.rate_history(Rate::Xp).last().unwrap().1, 0.); // The reset is not a negative spike.
    assert_eq!(record(&p, Measure::Gold).current, 100.);
}
