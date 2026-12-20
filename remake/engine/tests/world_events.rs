use crabgame_engine::{
    Activity, Command, Draw, Player, Profile,
    calendar::Calendar,
    catalog::DATA,
    farm::FarmCommand,
    festivals::FestivalCommand,
    omens::OmenCommand,
    routines::{RoutineCommand, Then, When},
};

struct Roll(f64);
impl Draw for Roll {
    fn unit(&mut self) -> f64 {
        self.0
    }
}
struct Script(std::collections::VecDeque<f64>);
impl Draw for Script {
    fn unit(&mut self) -> f64 {
        self.0.pop_front().unwrap_or(0.99)
    }
}
fn now(p: &mut Player, iso: &str, offset: i32) {
    p.calendar = Calendar::at(
        chrono::DateTime::parse_from_rfc3339(iso)
            .unwrap()
            .timestamp_millis(),
        offset,
    );
}
fn hero() -> Player {
    Player::new(Profile {
        name: "Event Fixture".into(),
        ..Profile::default()
    })
    .unwrap()
}
fn apply(p: &mut Player, c: Command) -> Result<(), String> {
    p.apply(c, &mut Roll(0.99))
}

#[test]
fn offering_waits_for_a_live_roll_and_can_open_a_caravan_once() {
    let mut p = hero();
    now(&mut p, "2026-02-17T12:00:00Z", 0);
    p.inventory.insert("stardust".into(), 900);
    let command = Command::Omen {
        order: OmenCommand::Offering,
    };
    apply(&mut p, command.clone()).unwrap();
    assert!(apply(&mut p, command).is_err());
    p.progress(500., true, &mut Roll(0.));
    assert!(p.omens.offering);
    assert!(p.omens.event.is_none());
    now(&mut p, "2026-02-17T12:01:00Z", 0);
    p.progress(0.1, false, &mut Script([0., 0.55].into()));
    assert!(p.omens.event.as_ref().unwrap().sign);
    assert_eq!(p.sky_omen().unwrap().id, "merchant");
    p.advance(60., &mut Roll(0.));
    assert_eq!(p.active_omen().unwrap().id, "merchant");
    assert_eq!(p.omens.seen["merchant"], 1);
    let buy = Command::Omen {
        order: OmenCommand::Buy {
            event: p.omens.event_serial,
            item: "relic".into(),
        },
    };
    apply(&mut p, buy.clone()).unwrap();
    assert!(apply(&mut p, buy).is_err());
    assert_eq!(p.qty("stardust"), 250);
    assert_eq!(p.qty("moonlit_aegis_mythic"), 1);
    p.advance(900., &mut Roll(0.));
    assert!(p.omens.event.is_none());
    assert!(p.omens.boon.is_none()); // Buying alone doesn't qualify the hero for a boon.
}

#[test]
fn soil_hybrid_and_yard_collection_use_their_distinct_clocks() {
    let mut p = hero();
    now(&mut p, "2026-09-01T12:00:00Z", 0);
    p.gold = 2000.;
    p.inventory.insert("logs".into(), 40);
    p.inventory.insert("marrentill_seed".into(), 1);
    p.inventory.insert("supercompost".into(), 1);
    p.skill_xp.insert("farming".into(), DATA.xp[30]);
    apply(&mut p, Command::SetAutoFarm { enabled: false }).unwrap();
    apply(
        &mut p,
        Command::Farm {
            order: FarmCommand::Build { id: "coop".into() },
        },
    )
    .unwrap();
    apply(
        &mut p,
        Command::Plant {
            plot: 0,
            crop: "potato".into(),
        },
    )
    .unwrap();
    apply(
        &mut p,
        Command::Plant {
            plot: 1,
            crop: "marrentill".into(),
        },
    )
    .unwrap();
    let before = p.plots[0].as_ref().unwrap().remaining;
    let soil = Command::Farm {
        order: FarmCommand::Fertilize {
            plot: 0,
            soil: "supercompost".into(),
        },
    };
    apply(&mut p, soil.clone()).unwrap();
    assert!(apply(&mut p, soil).is_err());
    let p0 = p.plots[0].as_mut().unwrap();
    assert_eq!(p0.remaining, before * 0.75);
    p0.remaining = 0.;
    p0.event = Some("bountiful".into());
    p.apply(
        Command::Harvest { plot: 0 },
        &mut Script([0., 0.99, 0., 0.99].into()),
    )
    .unwrap();
    assert_eq!(p.qty("moonroot_seed"), 2);
    assert!(p.farm.hybrids.contains("moonroot"));
    assert_eq!(p.stats.bountiful, 1);
    let coop = DATA.farm.buildings.iter().find(|b| b.id == "coop").unwrap();
    let collect = Command::Farm {
        order: FarmCommand::Collect { id: "coop".into() },
    };
    p.advance(1230., &mut Roll(0.99));
    assert_eq!(p.farm_ready(coop), 0);
    now(&mut p, "2026-09-01T12:21:00Z", 0);
    apply(&mut p, collect.clone()).unwrap();
    assert_eq!(p.qty("egg"), 2);
    assert!(apply(&mut p, collect).is_err());
    assert_eq!(p.farm_next_seconds(coop), Some(19. * 60.));
}

#[test]
fn festival_reset_uses_local_midnight_and_track_tokens_dont_give_points() {
    let mut p = hero();
    now(&mut p, "2026-03-19T15:00:00Z", 540);
    assert_eq!(p.festival().unwrap().id, "spring");
    let seeds = Command::Festival {
        order: FestivalCommand::Seeds,
    };
    apply(&mut p, seeds.clone()).unwrap();
    assert_eq!(p.qty("bloomflower_seed"), 3);
    assert!(apply(&mut p, seeds.clone()).is_err());
    now(&mut p, "2026-03-20T15:00:00Z", 540);
    apply(&mut p, seeds).unwrap();
    p.festivals.points = 50;
    let claim = Command::Festival {
        order: FestivalCommand::Track {
            key: "spring-2026".into(),
            index: 0,
        },
    };
    apply(&mut p, claim.clone()).unwrap();
    assert!(apply(&mut p, claim.clone()).is_err());
    assert_eq!(
        (p.festivals.points, p.festivals.tokens, p.festivals.earned),
        (50, 50, 50)
    );
    now(&mut p, "2026-04-09T15:00:00Z", 540);
    assert!(p.festival().is_none());
    now(&mut p, "2026-06-20T15:00:00Z", 540);
    p.progress(0., true, &mut Roll(0.99));
    assert_eq!(p.festivals.key, "summer-2026");
    assert_eq!(p.festivals.tokens, 0);
    assert!(apply(&mut p, claim).is_err());
    now(&mut p, "2027-01-01T12:00:00Z", 0);
    assert_eq!(p.festival_window().unwrap().year, 2026);
}

#[test]
fn fair_market_stock_and_points_are_only_for_the_current_weekend() {
    let mut p = hero();
    now(&mut p, "2026-11-13T12:00:00Z", 0);
    assert_eq!(p.fair().unwrap().id, "market");
    now(&mut p, "2026-07-10T12:00:00Z", 0);
    assert_eq!(p.festival().unwrap().id, "summer");
    assert!(p.fair().is_none());
    now(&mut p, "2026-11-16T00:00:00Z", 0);
    assert!(p.fair().is_none());
    now(&mut p, "2027-07-09T12:00:00Z", 0);
    assert!(p.fair().is_none());
    now(&mut p, "2026-03-13T12:00:00Z", 0);
    assert_eq!(p.fair().unwrap().id, "market");
    p.gold = 20_000.;
    let market = Command::Festival {
        order: FestivalCommand::Market {
            key: "market-2026-2".into(),
            id: "shard".into(),
        },
    };
    apply(&mut p, market.clone()).unwrap();
    assert!(apply(&mut p, market).is_err());
    assert_eq!(
        (p.gold, p.qty("starlight_shard"), p.festivals.fair_points),
        (11_000., 1, 90)
    );
}

#[test]
fn routines_match_browser_return_and_live_checkpoint_and_preserve_manual_pause() {
    let mut p = hero();
    now(&mut p, "2026-06-23T12:00:00Z", 0);
    apply(
        &mut p,
        Command::Routine {
            order: RoutineCommand::Add {
                when: When::Idle,
                then: Then::Skill {
                    skill: "mining".into(),
                    action: "copper_ore".into(),
                },
            },
        },
    )
    .unwrap();
    let report = p.progress(60., true, &mut Roll(0.99));
    assert!(report.is_none() && p.activity.is_none() && p.routines.log.is_empty());
    p.progress(2., false, &mut Roll(0.99));
    assert!(matches!(&p.activity,Some(Activity::Skill(a)) if a.action=="copper_ore"));
    assert_eq!(p.routines.log.len(), 1);
    apply(
        &mut p,
        Command::Routine {
            order: RoutineCommand::Add {
                when: When::Always,
                then: Then::Stop,
            },
        },
    )
    .unwrap();
    apply(
        &mut p,
        Command::Routine {
            order: RoutineCommand::Interrupt {
                id: 2,
                enabled: true,
            },
        },
    )
    .unwrap();
    apply(
        &mut p,
        Command::StartSkill {
            skill: "woodcutting".into(),
            action: "logs".into(),
        },
    )
    .unwrap();
    p.calendar.at += 2000;
    p.progress(0.1, false, &mut Roll(0.99));
    assert!(matches!(&p.activity,Some(Activity::Skill(a)) if a.action=="logs"));
    p.calendar.at += 180_000;
    p.progress(0.1, false, &mut Roll(0.99));
    assert!(p.activity.is_none());
    assert_eq!(p.routines.log.len(), 2);
}

#[test]
fn daily_and_weekly_task_draws_and_rewards_match_browser() {
    let mut p = hero();
    now(&mut p, "2026-06-23T12:00:00Z", 0);
    p.created_at = p.calendar.at;
    apply(
        &mut p,
        Command::Visit {
            route: "/quests".into(),
        },
    )
    .unwrap();
    let summary = |tasks: &[crabgame_engine::tasks::Task]| {
        tasks
            .iter()
            .map(|t| (t.kind.clone(), t.skill.clone(), t.target as u64))
            .collect::<Vec<_>>()
    };
    // Captured from G.newGame(0, warrior/human/wanderer/normal) with UTC Date.now
    // fixed at creation, followed by G.ensureTasks() and G.taskReward().
    assert_eq!(
        summary(&p.tasks.daily),
        [
            ("kills".into(), None, 66),
            ("xp".into(), Some("fletching".into()), 400),
            ("patrons".into(), None, 3),
        ]
    );
    assert_eq!(
        summary(&p.tasks.weekly),
        [
            ("dungeon".into(), None, 18),
            ("patrons".into(), None, 18),
            ("actions".into(), None, 1800),
        ]
    );
    p.stats.kills = 66;
    let gold = p.gold;
    let claim = Command::ClaimTask {
        weekly: false,
        index: 0,
        key: "2026-06-23".into(),
    };
    apply(&mut p, claim.clone()).unwrap();
    assert!(apply(&mut p, claim).is_err());
    assert_eq!(
        (
            p.gold - gold,
            p.tavern.tokens,
            p.festivals.tokens,
            p.festivals.points
        ),
        (450., 1, 15, 15)
    );
}
