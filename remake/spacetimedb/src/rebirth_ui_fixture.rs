//! Only compiled into the disposable module for the unlocked rebirth window test.

use crabgame_engine::{Player, catalog::DATA};

// Match the payout inputs of the browser's progress.rebirth-review scenario before pacts break.
pub(super) fn seed(p: &mut Player) {
    for skill in &DATA.skills {
        p.skill_xp.insert(skill.id.clone(), DATA.xp[40]);
    }
    p.skill_xp.insert("fishing".into(), DATA.xp[90]);
    p.stats.seconds = 600.;
    p.aether.count = 5;
    p.aether.start_at = Some(p.created_at - 700_000);
    p.aether.trial = Some("fasting".into());
    p.aether.pacts.insert("poverty".into(), 2);
    p.aether.next_pacts.insert("closed_shop".into(), 1);
    p.aether.records.insert("fastest".into(), 900.);
    p.aether.records.insert("shards".into(), 1.);
    p.kills_by.insert("goblin_king".into(), 4);
    p.inventory.insert("iron_bar".into(), 1_500);
}
