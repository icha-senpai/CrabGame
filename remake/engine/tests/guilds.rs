use crabgame_engine::{
    Activity, Command, Draw, FightKind, Player, Profile,
    enigmas::{Answer, Enigma},
    guild_hall::HallCommand,
    guild_leadership::LeadershipCommand,
    guild_league::LeagueCommand,
    guilds::{Goal, GuildCommand, Holder},
};

struct Roll(f64);
impl Draw for Roll {
    fn unit(&mut self) -> f64 {
        self.0
    }
}
fn cmd(p: &mut Player, order: GuildCommand) -> Result<(), String> {
    p.apply(Command::Guild { order }, &mut Roll(0.99))
}
fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Parity Fixture".into(),
        ..Default::default()
    })
    .unwrap();
    p.calendar.at = 1_782_216_000_000; // 2026-06-23 12:00:00 UTC
    p.created_at = p.calendar.at;
    p.gold = 500.;
    p.ensure_guilds();
    p
}
fn solve(enigma: &Enigma) -> Answer {
    match enigma {
        Enigma::Deduction { culprit, .. } => Answer::Index(*culprit),
        Enigma::Cipher { word, .. } => Answer::Word(word.to_uppercase()),
        Enigma::Beam { .. } | Enigma::Astrolabe { .. } => Answer::Arrange,
        Enigma::Balance { fake, .. } => Answer::Index(*fake),
        Enigma::Echo { seq, .. } => Answer::Runestones(seq.clone()),
    }
}
fn fulfill(p: &mut Player, task: &crabgame_engine::guilds::Task) {
    let n = (task.base + task.target) as u64;
    match &task.goal {
        Goal::Kill(id) => {
            p.bestiary.insert(id.clone(), n);
        }
        Goal::Kills => p.stats.kills = n,
        Goal::Elite => p.stats.elites = n,
        Goal::Xp(id) => {
            p.skill_xp.insert(id.clone(), task.base + task.target);
        }
        Goal::Dungeon => p.stats.dungeons = n,
        Goal::Slayer => p.slayer.completed = n,
        Goal::Item(id) => {
            p.inventory.insert(id.clone(), n);
        }
        Goal::Gold => p.gold = n as f64,
        Goal::Fest => p.festivals.points = n,
        Goal::Talk(id) => {
            p.guilds.talked.insert(id.clone(), n);
        }
    }
}
fn join(p: &mut Player) {
    cmd(p, GuildCommand::Apply { id: "g0".into() }).unwrap();
    let trial = p.guilds.trial.clone().unwrap();
    assert!(
        cmd(
            p,
            GuildCommand::FinishTrial {
                id: trial.puzzle.id
            }
        )
        .is_err()
    );
    cmd(
        p,
        GuildCommand::Answer {
            holder: Holder::Trial,
            id: trial.puzzle.id,
            answer: solve(&trial.puzzle.enigma),
        },
    )
    .unwrap();
    assert!(
        cmd(
            p,
            GuildCommand::FinishTrial {
                id: trial.puzzle.id
            }
        )
        .is_err()
    );
    fulfill(p, &trial.task);
    cmd(
        p,
        GuildCommand::FinishTrial {
            id: trial.puzzle.id,
        },
    )
    .unwrap();
}

#[test]
fn founding_roster_and_trial_match_the_browser_seed() {
    let mut p = hero();
    // Browser capture: G.newGame(0, warrior/human/wanderer/normal),
    // fixed UTC creation at the timestamp above.
    assert_eq!(p.guilds.list.len(), 20);
    let g = p.guild("g0").unwrap();
    assert_eq!(
        (&*g.group, &*g.emblem, &*g.leader, g.seed, g.members),
        ("order", "silver_wolf", "Feniseth", 707372227, 13)
    );
    assert_eq!(p.guild_renown(p.guild("g16").unwrap()), 5215);
    let roster = p.guild_roster(g);
    assert_eq!(
        (&*roster[0].name, roster[0].level, roster[0].contrib),
        ("Feniseth", 36, 471)
    );
    assert_eq!(
        (&*roster[1].name, roster[1].level, roster[1].contrib),
        ("Doranora", 38, 803)
    );
    cmd(&mut p, GuildCommand::Apply { id: "g0".into() }).unwrap();
    let t = p.guilds.trial.as_ref().unwrap();
    assert_eq!(
        (&*t.puzzle.kind, t.task.target, p.gold),
        ("rite", 200., 400.)
    );
    assert!(matches!(&t.task.goal,Goal::Xp(id) if id=="strength"));
}

#[test]
fn a_wrong_trial_answer_waits_then_accepts_the_saved_retry() {
    let mut p = hero();
    cmd(&mut p, GuildCommand::Apply { id: "g0".into() }).unwrap();
    let t = p.guilds.trial.clone().unwrap();
    let Enigma::Echo { runes, mut seq } = t.puzzle.enigma else {
        panic!("rune trial")
    };
    seq[0] = (seq[0] + 1) % runes;
    cmd(
        &mut p,
        GuildCommand::Answer {
            holder: Holder::Trial,
            id: t.puzzle.id,
            answer: Answer::Runestones(seq),
        },
    )
    .unwrap();
    let pz = &p.guilds.trial.as_ref().unwrap().puzzle;
    assert_eq!(pz.wait_until, p.calendar.at + 300_000);
    let correct = GuildCommand::Answer {
        holder: Holder::Trial,
        id: pz.id,
        answer: solve(&pz.enigma),
    };
    assert!(cmd(&mut p, correct.clone()).is_err());
    let mut p: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    p.calendar.at += 300_000;
    cmd(&mut p, correct).unwrap();
    assert!(p.guilds.trial.unwrap().solved);
}

#[test]
fn contracts_refresh_preserving_only_completed_counted_work_and_claim_once() {
    let mut p = hero();
    join(&mut p);
    assert_eq!(p.my_guild().unwrap().id, "g0");
    assert_eq!(p.guilds.contracts.len(), 3);
    let done = p
        .guilds
        .contracts
        .iter()
        .find(|c| !matches!(c.task.goal, Goal::Gold | Goal::Item(_)))
        .cloned()
        .unwrap();
    fulfill(&mut p, &done.task);
    p.calendar.at += 14_400_000;
    p.progress(0.1, false, &mut Roll(0.99));
    assert_eq!(p.guilds.contracts[0].id, done.id);
    assert_eq!(p.guilds.contracts.len(), 3);
    cmd(&mut p, GuildCommand::Claim { id: done.id }).unwrap();
    assert!(cmd(&mut p, GuildCommand::Claim { id: done.id }).is_err());
    assert_eq!(p.guilds.rep["g0"], done.reward.rep);
    assert_eq!(p.guilds.marks, done.reward.marks);
    assert_eq!(p.guilds.contracts_done, 1);
    cmd(&mut p, GuildCommand::Leave { id: "g0".into() }).unwrap();
    assert_eq!(p.guilds.rep["g0"], 0);
    assert_eq!(p.best_guild_rank(), Some(0));
    assert!(cmd(&mut p, GuildCommand::Apply { id: "g0".into() }).is_err());
}

#[test]
fn affair_rewards_require_followed_leads_and_survive_reopening() {
    let mut p = hero();
    join(&mut p);
    p.calendar.at += 20 * 60_000;
    p.progress(0.1, false, &mut Roll(0.99));
    let a = p.guilds.affair.clone().unwrap();
    cmd(&mut p, GuildCommand::AcceptAffair { id: a.puzzle.id }).unwrap();
    let a = p.guilds.affair.clone().unwrap();
    let request = GuildCommand::Answer {
        holder: Holder::Affair,
        id: a.puzzle.id,
        answer: solve(&a.puzzle.enigma),
    };
    assert!(cmd(&mut p, request.clone()).is_err());
    for t in &a.leads {
        fulfill(&mut p, t);
    }
    assert!(p.affair_ready());
    let mut saved: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    let pay = saved.affair_reward(&a);
    if matches!(
        a.puzzle.enigma,
        Enigma::Beam { .. } | Enigma::Astrolabe { .. }
    ) {
        // Set the authored target in the deserialized fixture; separate move
        // tests exercise the mutable puzzle commands.
        let puzzle = &mut saved.guilds.affair.as_mut().unwrap().puzzle;
        match &mut puzzle.enigma {
            Enigma::Beam { grid, solution, .. } => grid.clone_from(solution),
            Enigma::Astrolabe {
                rings, at, target, ..
            } => {
                for i in 0..at.len() {
                    at[i] = rings[i].iter().position(|s| s == &target[i]).unwrap();
                }
            }
            _ => {}
        }
    }
    cmd(&mut saved, request.clone()).unwrap();
    assert!(cmd(&mut saved, request).is_err());
    assert_eq!(saved.guilds.marks, pay.marks);
    assert_eq!(saved.guilds.affairs_done, 1);
    assert_eq!(saved.guilds.affairs_alone, 1);
}

fn prepared_challenge(p: &mut Player) -> u64 {
    p.guilds.rep.insert("g0".into(), 3000);
    p.apply(
        Command::Leadership {
            order: LeadershipCommand::Challenge,
        },
        &mut Roll(0.99),
    )
    .unwrap();
    let c = p.guilds.leadership.challenge.clone().unwrap();
    // The puzzle move tests already cover board state. Here, stage its completed
    // condition if it is one of the two puzzles that doesn't take a typed answer.
    let puzzle = &mut p.guilds.leadership.challenge.as_mut().unwrap().puzzle;
    match &mut puzzle.enigma {
        Enigma::Beam { grid, solution, .. } => grid.clone_from(solution),
        Enigma::Astrolabe {
            rings, at, target, ..
        } => {
            for i in 0..at.len() {
                at[i] = rings[i].iter().position(|s| s == &target[i]).unwrap();
            }
        }
        _ => {}
    }
    cmd(
        p,
        GuildCommand::Answer {
            holder: Holder::Challenge,
            id: c.puzzle.id,
            answer: solve(&c.puzzle.enigma),
        },
    )
    .unwrap();
    assert!(!p.guild_duel_open());
    fulfill(p, &c.task);
    assert!(p.guild_duel_open());
    c.puzzle.id
}

#[test]
fn fighting_for_the_seat_pays_no_normal_kill_reward_and_can_retire_and_rejoin() {
    let mut p = hero();
    join(&mut p);
    prepared_challenge(&mut p);
    p.apply(
        Command::StartCombat {
            kind: FightKind::GuildDuel,
            target: "g0".into(),
        },
        &mut Roll(0.99),
    )
    .unwrap();
    let Some(Activity::Combat(f)) = &mut p.activity else {
        panic!("duel")
    };
    assert!(f.move_timers.contains_key("slam"));
    f.monster_hp = 1.;
    f.player_timer = 10.;
    let kills = p.stats.kills;
    let gold = p.gold;
    p.advance(0.1, &mut Roll(0.001));
    assert!(p.leads_guild("g0"));
    assert!(p.hall().is_some());
    assert_eq!(p.stats.kills, kills);
    assert_eq!(p.gold, gold);
    assert_eq!(p.qty("guild_mantle"), 1);
    assert_eq!(p.guilds.leadership.fallen["g0"].name, "Feniseth");
    p.apply(
        Command::Leadership {
            order: LeadershipCommand::Retire { id: "g0".into() },
        },
        &mut Roll(0.99),
    )
    .unwrap();
    let seal = p.guilds.leadership.seals["g0"].perk["meleeDmg"];
    assert_eq!(seal, 0.015);
    assert!(p.my_guild().is_none() && p.hall().is_none());
    p.apply(
        Command::Leadership {
            order: LeadershipCommand::Rejoin { id: "g0".into() },
        },
        &mut Roll(0.99),
    )
    .unwrap();
    assert_eq!(p.guilds.rep["g0"], 800);
    assert_eq!(p.guild_rank("g0"), 3);
    assert!(p.hall().is_none());
}

#[test]
fn forge_completion_beats_expiry_and_hall_claims_preserve_old_rates() {
    let mut p = hero();
    join(&mut p);
    p.guilds.list[0].focus = "artisan".into();
    p.guilds.list[0].roles = vec!["artisan".into()];
    let id = prepared_challenge(&mut p);
    p.apply(
        Command::Leadership {
            order: LeadershipCommand::Forge { id },
        },
        &mut Roll(0.99),
    )
    .unwrap();
    let f = p
        .guilds
        .leadership
        .challenge
        .as_ref()
        .unwrap()
        .forge
        .clone()
        .unwrap();
    fulfill(&mut p, &f.task);
    p.calendar.at = f.until;
    p.progress(0.1, false, &mut Roll(0.99));
    assert!(p.leads_guild("g0"));
    p.gold = 100_000.;
    p.guilds.marks = 1000;
    p.inventory.insert("steel_bar".into(), 25);
    p.inventory.insert("mithril_bar".into(), 50);
    let build = |p: &mut Player, level| {
        p.apply(
            Command::Hall {
                order: HallCommand::Build {
                    id: "treasury".into(),
                    level,
                },
            },
            &mut Roll(0.99),
        )
    };
    build(&mut p, 0).unwrap();
    p.calendar.at += 3_600_000 * 2;
    let before = p.gold;
    let (stored, marks) = p.hall_treasury();
    let expected = (stored as f64 * p.gold_multiplier()).floor();
    assert_eq!(marks, 1);
    build(&mut p, 1).unwrap();
    assert_eq!(p.gold, before + expected - 62_500.);
    assert_eq!(p.hall_treasury(), (0, 0));
    assert!(build(&mut p, 1).is_err());
    let name = p.hall_candidates()[0].name.clone();
    p.apply(
        Command::Hall {
            order: HallCommand::Recruit { name: name.clone() },
        },
        &mut Roll(0.99),
    )
    .unwrap();
    let start = p.calendar.at;
    p.apply(
        Command::Hall {
            order: HallCommand::Send {
                name: name.clone(),
                hours: 1,
            },
        },
        &mut Roll(0.99),
    )
    .unwrap();
    let claim = Command::Hall {
        order: HallCommand::Claim { name, start },
    };
    assert!(p.apply(claim.clone(), &mut Roll(0.99)).is_err());
    p.calendar.at += 3_600_000;
    let mut saved: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    saved.apply(claim.clone(), &mut Roll(0.99)).unwrap();
    assert!(saved.apply(claim, &mut Roll(0.99)).is_err());
    assert_eq!(saved.hall().unwrap().renown, 305);
    assert_eq!(saved.hall().unwrap().jobs_done, 1);
}

#[test]
fn league_closes_once_per_utc_week_and_rival_loss_does_not_remove_leadership() {
    let mut p = hero();
    join(&mut p);
    prepared_challenge(&mut p);
    p.apply(
        Command::StartCombat {
            kind: FightKind::GuildDuel,
            target: "g0".into(),
        },
        &mut Roll(0.99),
    )
    .unwrap();
    let Some(Activity::Combat(f)) = &mut p.activity else {
        panic!("duel");
    };
    f.monster_hp = 1.;
    f.player_timer = 10.;
    p.advance(0.1, &mut Roll(0.001));
    p.progress(0.1, false, &mut Roll(0.99));
    let week = p.guilds.leadership.league.as_ref().unwrap().week;
    let next = p.hall().unwrap().next_rival.unwrap();
    p.calendar.at = next;
    p.progress(0.1, false, &mut Roll(0.99));
    let rival = p.guild_rival().cloned().unwrap();
    p.guilds.leadership.halls.get_mut("g0").unwrap().renown = 500;
    p.hp = 1.;
    p.food = None;
    p.prep.retreat = true;
    p.apply(
        Command::League {
            order: LeagueCommand::Defend { at: rival.at },
        },
        &mut Roll(0.99),
    )
    .unwrap();
    p.advance(0.1, &mut Roll(0.99));
    assert!(p.activity.is_none() && p.guild_rival().is_none() && p.leads_guild("g0"));
    assert_eq!(p.hall().unwrap().renown, 250);
    p.calendar.at = (week + 1) * 7 * 86_400_000 - 3 * 86_400_000 + 100;
    p.progress(0.1, false, &mut Roll(0.99));
    let league = p.guilds.leadership.league.as_ref().unwrap();
    assert_eq!(league.week, week + 1);
    assert_eq!(league.result.as_ref().unwrap().week, week);
    assert_eq!(p.guilds.leadership.league_renown.len(), 19);
    let before = p.guilds.marks;
    let claim = Command::League {
        order: LeagueCommand::Claim { week },
    };
    p.apply(claim.clone(), &mut Roll(0.99)).unwrap();
    assert!(p.guilds.marks > before);
    assert!(p.apply(claim, &mut Roll(0.99)).is_err());
}
