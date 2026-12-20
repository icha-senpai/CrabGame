//! Builds the news shown by the browser's `town.guild-news` fixture through a real live check.
use crabgame_engine::{Draw, Player, calendar::Calendar, guild_leadership::Fallen};

pub(super) fn seed(p: &mut Player, draw: &mut impl Draw) {
    const AT: i64 = 1_782_216_000_000;
    let live = std::mem::replace(&mut p.calendar, Calendar::at(AT, 0));
    p.created_at = AT;
    p.profile.name = "Parity Fixture".into();
    p.ensure_guilds();
    p.guilds.member = Some("g0".into());
    p.guilds.leadership.leader = Some("g0".into());
    for (id, name, fate, age, joined) in [
        ("g5", "Retired One", "retire", 86_400_000, None),
        ("g3", "Defector Two", "defect", 3_600_000, Some("g2")),
    ] {
        p.guilds.leadership.fallen.insert(
            id.into(),
            Fallen {
                name: name.into(),
                fate: fate.into(),
                role: "warrior".into(),
                nature: "just".into(),
                at: AT - age,
                return_at: None,
                joined: joined.map(str::to_owned),
                hired: false,
                returned: false,
            },
        );
    }
    p.progress(0., false, draw);
    p.calendar = live;
}
