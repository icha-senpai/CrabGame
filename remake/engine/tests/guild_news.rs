use crabgame_engine::{
    Command, Draw, Player, Profile, aether::AetherCommand, calendar::Calendar, catalog::DATA,
    guild_leadership::Fallen, guild_news::GuildNewsKind,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const NOW: i64 = 1_782_216_000_000;
const DAY: i64 = 86_400_000;

struct Quiet;
impl Draw for Quiet {
    fn unit(&mut self) -> f64 {
        0.99
    }
}

fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Parity Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    p.created_at = NOW;
    p.calendar = Calendar::at(NOW, 0);
    p.ensure_guilds();
    p.guilds.member = Some("g0".into());
    for (id, name, fate, ago, joined, hired) in [
        ("g5", "Retired One", "retire", DAY, None, false),
        ("g3", "Defector Two", "defect", 3_600_000, Some("g2"), false),
        ("g4", "Hired Three", "mercenary", 3_000_000, None, true),
        ("g6", "Master Four", "stay", 1000, None, false),
    ] {
        p.guilds.leadership.fallen.insert(
            id.into(),
            Fallen {
                name: name.into(),
                role: "warrior".into(),
                nature: "just".into(),
                fate: fate.into(),
                at: NOW - ago,
                return_at: None,
                joined: joined.map(str::to_owned),
                hired,
                returned: false,
            },
        );
    }
    p
}

fn news(p: &Player) -> Vec<Value> {
    p.guilds.leadership.news.entries().map(|entry| match &entry.kind {
        GuildNewsKind::Deal { guild, renown } => json!({
            "at": entry.at, "key": "log.leagueBurst", "params": { "guild": format!("@guild:{guild}"), "n": renown },
        }),
        GuildNewsKind::FormerLeader { guild, name, fate, joined } => json!({
            "at": entry.at, "key": format!("log.rumour.{fate}"), "params": {
                "name": name, "guild": format!("@guild:{guild}"),
                "other": joined.as_ref().map(|id| format!("@guild:{id}")).unwrap_or_default(),
            },
        }),
    }).collect()
}

#[test]
fn guild_news_matches_browser_and_does_not_replay_across_ticks_or_reopen() {
    let baseline: Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let expected = &baseline["results"]["town.guild-news"];
    let mut p = hero();
    p.guilds.leadership.leader = Some("g0".into());

    p.progress(60., true, &mut Quiet);
    assert!(
        news(&p).is_empty(),
        "news is read on a live check, not during catch-up"
    );
    p.progress(0., false, &mut Quiet);
    let first = news(&p);
    assert_eq!(json!(first), expected["first-live"]["news"]);
    let league = serde_json::to_value(&p.guilds.leadership.league).unwrap();
    let seen = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|id| id.as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(
        seen(&league["seen_deals"]),
        seen(&expected["first-live"]["seen"])
    );

    p.calendar = Calendar::at(NOW + 2_000, 0);
    p.progress(0., false, &mut Quiet);
    assert_eq!(
        Some(news(&p).len() as u64),
        expected["repeated"]["count"].as_u64()
    );
    assert_eq!(news(&p), first);

    let mut reopened: Player = serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap();
    reopened.calendar = Calendar::at(NOW + 4_000, 0);
    reopened.progress(0., true, &mut Quiet);
    reopened.progress(0., false, &mut Quiet);
    assert_eq!(
        Some(news(&reopened).len() as u64),
        expected["reopened"]["count"].as_u64()
    );
    assert_eq!(news(&reopened), first);

    reopened.calendar = Calendar::at(NOW + 7 * DAY, 0);
    reopened.progress(0., false, &mut Quiet);
    assert_eq!(json!(news(&reopened)), expected["next-week"]["news"]);
}

#[test]
fn rumours_are_available_without_leadership_but_league_deals_are_not() {
    let mut p = hero();
    p.progress(0., false, &mut Quiet);
    let report = p.guilds.leadership.news.entries().collect::<Vec<_>>();
    assert_eq!(report.len(), 1);
    assert!(matches!(&report[0].kind, GuildNewsKind::FormerLeader { guild, .. } if guild == "g3"));
}

#[test]
fn news_and_seen_markers_survive_rebirth() {
    let mut p = hero();
    p.guilds.leadership.leader = Some("g0".into());
    p.progress(0., false, &mut Quiet);
    let before = news(&p);
    assert!(!before.is_empty());
    for skill in &DATA.skills {
        p.skill_xp.insert(skill.id.clone(), DATA.xp[40]);
    }
    p.apply(
        Command::Aether {
            order: AetherCommand::Ascend {
                count: 0,
                race: "dwarf".into(),
                trial: None,
            },
        },
        &mut Quiet,
    )
    .unwrap();
    p.calendar = Calendar::at(NOW + 2_000, 0);
    p.progress(0., false, &mut Quiet);
    assert_eq!(news(&p), before);
}
