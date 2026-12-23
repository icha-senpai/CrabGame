//! The local database owns all game transitions and the time of the last committed update.

mod backups;
#[cfg(feature = "guild-news-ui-fixture")]
mod guild_news_ui_fixture;
#[cfg(feature = "rebirth-ui-fixture")]
mod rebirth_ui_fixture;

use backups::BackupKind;
use crabgame_engine::calendar::Calendar;
use crabgame_engine::{Command, Draw, FORMAT, Player, Profile, Recap, SLOT_COUNT};
use spacetimedb::{
    ConnectionId, Identity, ReducerContext, SpacetimeType, Table, ViewContext, rand::Rng, reducer,
    table, view,
};

#[spacetimedb::env]
pub struct Env {
    pub CRABGAME_UTC_OFFSET_MINUTES: Option<String>,
}

#[table(accessor = save_slots, index(accessor = by_owner, btree(columns = [owner])))]
struct SaveSlot {
    #[primary_key]
    key: String,
    owner: Identity,
    slot: u8,
    generation: i64,
    updated: i64,
    name: String,
    role: String,
    level: u32,
    state: String,
    before: Option<String>,
    manual: Option<String>,
}

#[table(accessor = sessions)]
struct Session {
    #[primary_key]
    owner: Identity,
    slot: u8,
    connection: Option<ConnectionId>,
    recap: Option<String>,
}

#[derive(SpacetimeType)]
struct SlotInfo {
    slot: u8,
    generation: i64,
    name: String,
    role: String,
    level: u32,
}

#[derive(SpacetimeType)]
struct ActiveGame {
    slot: u8,
    connection: Option<ConnectionId>,
    state: Option<String>,
    recap: Option<String>,
}

#[view(accessor = my_slots, public)]
fn my_slots(ctx: &ViewContext) -> Vec<SlotInfo> {
    ctx.db
        .save_slots()
        .by_owner()
        .filter(ctx.sender())
        .map(|row| SlotInfo {
            slot: row.slot,
            generation: row.generation,
            name: row.name,
            role: row.role,
            level: row.level,
        })
        .collect()
}

#[view(accessor = my_game, public)]
fn my_game(ctx: &ViewContext) -> Option<ActiveGame> {
    let session = ctx.db.sessions().owner().find(ctx.sender())?;
    let row = ctx
        .db
        .save_slots()
        .key()
        .find(key(ctx.sender(), session.slot));
    Some(ActiveGame {
        slot: session.slot,
        connection: session.connection,
        state: row.and_then(|r| session.connection.map(|_| r.state)),
        recap: session.recap,
    })
}

fn key(owner: Identity, slot: u8) -> String {
    format!("{owner}:{slot}")
}
fn slot_key(ctx: &ReducerContext, slot: u8) -> Result<String, String> {
    (slot < SLOT_COUNT)
        .then(|| key(ctx.sender(), slot))
        .ok_or_else(|| "No such slot.".into())
}
fn micros(ctx: &ReducerContext) -> i64 {
    ctx.timestamp.to_micros_since_unix_epoch()
}
struct ServerDraw<'a>(&'a ReducerContext);
impl Draw for ServerDraw<'_> {
    fn unit(&mut self) -> f64 {
        self.0.rng().r#gen()
    }
}
fn decode(state: &str) -> Result<Player, String> {
    let p: Player = serde_json::from_str(state).map_err(|_| "This save could not be read.")?;
    if p.format != FORMAT {
        return Err("This game version cannot read that save.".into());
    }
    Ok(p)
}
fn record(row: &mut SaveSlot, p: &Player, now: i64) -> Result<(), String> {
    row.state = serde_json::to_string(p).map_err(|_| "Could not write the save.")?;
    row.updated = now;
    row.name.clone_from(&p.profile.name);
    row.role.clone_from(&p.profile.role);
    row.level = p.hero_level();
    Ok(())
}
fn set_session(ctx: &ReducerContext, slot: u8, recap: Option<Recap>) -> Result<(), String> {
    let connection = ctx
        .connection_id()
        .ok_or("Connect the desktop client first.")?;
    let recap = recap
        .map(|report| serde_json::to_string(&report))
        .transpose()
        .map_err(|_| "Could not write the recap.")?;
    let next = Session {
        owner: ctx.sender(),
        slot,
        connection: Some(connection),
        recap,
    };
    if ctx.db.sessions().owner().find(ctx.sender()).is_some() {
        ctx.db.sessions().owner().update(next);
    } else {
        ctx.db.sessions().insert(next);
    }
    Ok(())
}
fn active(ctx: &ReducerContext) -> Result<Session, String> {
    ctx.db
        .sessions()
        .owner()
        .find(ctx.sender())
        .filter(|s| s.connection.is_some() && s.connection == ctx.connection_id())
        .ok_or_else(|| {
            "This window no longer owns the active save. Reopen it from the title.".into()
        })
}
fn elapsed(ctx: &ReducerContext, row: &SaveSlot) -> f64 {
    micros(ctx).saturating_sub(row.updated).max(0) as f64 / 1_000_000.
}
fn progress(
    ctx: &ReducerContext,
    row: &SaveSlot,
    player: &mut Player,
    reopening: bool,
) -> Option<Recap> {
    let seconds = elapsed(ctx, row);
    player.calendar = calendar(ctx);
    if reopening {
        let mut draw = ServerDraw(ctx);
        if player.story.names.is_empty() {
            player.initialise_story(&mut draw);
        }
        player.leave_tables(&mut draw);
    }
    player.progress(seconds, reopening, &mut ServerDraw(ctx))
}
fn calendar(ctx: &ReducerContext) -> Calendar {
    let offset = ctx
        .env
        .CRABGAME_UTC_OFFSET_MINUTES()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    Calendar::at(micros(ctx) / 1000, offset)
}

#[reducer]
fn create_game(
    ctx: &ReducerContext,
    slot: u8,
    expected: Option<i64>,
    profile: String,
) -> Result<(), String> {
    let key = slot_key(ctx, slot)?;
    if profile.len() > 2048 {
        return Err("Character form is too large.".into());
    }
    let profile: Profile = serde_json::from_str(&profile).map_err(|_| "Invalid character form.")?;
    let mut p = Player::new(profile)?;
    p.calendar = calendar(ctx);
    p.created_at = p.calendar.at;
    #[cfg(feature = "rebirth-ui-fixture")]
    rebirth_ui_fixture::seed(&mut p);
    #[cfg(feature = "recap-ui-fixture")]
    {
        // Cross the first action-count achievement during the 61-second away window.
        p.stats.actions = 95;
    }
    #[cfg(feature = "guild-news-ui-fixture")]
    guild_news_ui_fixture::seed(&mut p, &mut ServerDraw(ctx));
    #[cfg(feature = "realm-ui-fixture")]
    {
        // A near-cleansed region and enough combat levels to finish one real hunt.
        p.realm.regions.insert(
            "meadow".into(),
            crabgame_engine::realm::RegionThreat {
                threat: 15.1,
                at: p.calendar.at,
                overrun: true,
            },
        );
        for skill in ["attack", "strength", "defense"] {
            p.skill_xp
                .insert(skill.into(), crabgame_engine::catalog::DATA.xp[40]);
        }
    }
    #[cfg(feature = "company-ui-fixture")]
    {
        // Give the UI scenario room to hire three companions and survive a dungeon room.
        p.aether.count = 1;
        p.aether.upgrades.insert("war_banner".into(), 1);
        p.gold = 100_000.;
        for skill in ["defense", "hitpoints"] {
            p.skill_xp
                .insert(skill.into(), crabgame_engine::catalog::DATA.xp[30]);
        }
        p.hp = p.max_hp();
    }
    #[cfg(feature = "hero-ui-fixture")]
    {
        p.hero_xp = 1_500.;
        p.gold = 3_000.;
    }
    p.ensure_guilds();
    p.initialise_story(&mut ServerDraw(ctx));
    let old = ctx.db.save_slots().key().find(&key);
    if old.as_ref().map(|r| r.generation) != expected {
        return Err("The slot changed. Review it before replacing it.".into());
    }
    let now = micros(ctx);
    let mut row = empty_row(ctx.sender(), slot, now);
    record(&mut row, &p, now)?;
    backups::rotate(ctx, &row, true);
    if let Some(old) = old {
        // Move legacy copies to the new table before replacing the old row.
        backups::migrate(ctx, &old);
        backups::preserve_before(ctx, &old);
        ctx.db.save_slots().key().update(row);
    } else {
        ctx.db.save_slots().insert(row);
    }
    set_session(ctx, slot, None)
}

fn empty_row(owner: Identity, slot: u8, now: i64) -> SaveSlot {
    SaveSlot {
        key: key(owner, slot),
        owner,
        slot,
        generation: now,
        updated: now,
        name: String::new(),
        role: String::new(),
        level: 1,
        state: String::new(),
        manual: None,
        before: None,
    }
}

#[reducer]
fn open_game(ctx: &ReducerContext, slot: u8) -> Result<(), String> {
    let mut row = ctx
        .db
        .save_slots()
        .key()
        .find(slot_key(ctx, slot)?)
        .ok_or("That slot is empty.")?;
    let mut p = decode(&row.state)?;
    let recap = progress(ctx, &row, &mut p, true);
    record(&mut row, &p, micros(ctx))?;
    backups::migrate(ctx, &row);
    row.before = None;
    row.manual = None;
    backups::rotate(ctx, &row, true);
    ctx.db.save_slots().key().update(row);
    set_session(ctx, slot, recap)
}

fn update_game(ctx: &ReducerContext, op: Option<Command>, closing: bool) -> Result<(), String> {
    let mut session = active(ctx)?;
    let mut row = ctx
        .db
        .save_slots()
        .key()
        .find(key(ctx.sender(), session.slot))
        .ok_or("This slot is empty.")?;
    let mut p = decode(&row.state)?;
    if let Some(recap) = progress(ctx, &row, &mut p, false) {
        session.recap =
            Some(serde_json::to_string(&recap).map_err(|_| "Could not save the recap.")?);
    }
    if let Some(op) = op {
        p.apply(op, &mut ServerDraw(ctx))?;
    }
    if closing {
        session.connection = None;
        session.recap = None;
    }
    let now = micros(ctx);
    let backup_check_due =
        closing || row.updated.div_euclid(1_000_000) != now.div_euclid(1_000_000);
    record(&mut row, &p, now)?;
    if backup_check_due {
        // A previously connected client may already be playing after an in-place module update.
        if row.manual.is_some() || row.before.is_some() {
            backups::migrate(ctx, &row);
            row.manual = None;
            row.before = None;
        }
        backups::rotate(ctx, &row, closing);
    }
    if !p.presentation.offline_recap {
        session.recap = None;
    }
    ctx.db.save_slots().key().update(row);
    ctx.db.sessions().owner().update(session);
    Ok(())
}

#[reducer]
fn tick(ctx: &ReducerContext) -> Result<(), String> {
    update_game(ctx, None, false)
}
#[reducer]
fn game_command(ctx: &ReducerContext, payload: String) -> Result<(), String> {
    update_game(ctx, Some(decode_command(&payload)?), false)
}

fn decode_command(payload: &str) -> Result<Command, String> {
    // A reviewed sale can include an entire endgame bag. Keep the ordinary
    // reducer budget for every other command, even if its JSON parses.
    if payload.len() > 128 * 1024 {
        return Err("Command is too large.".into());
    }
    let op = serde_json::from_str(payload).map_err(|_| "Invalid game command.")?;
    if payload.len() > 4096 && !matches!(op, Command::SellQuote { .. }) {
        return Err("Command is too large.".into());
    }
    Ok(op)
}
#[reducer]
fn close_game(ctx: &ReducerContext) -> Result<(), String> {
    update_game(ctx, None, true)
}
#[reducer]
fn dismiss_recap(ctx: &ReducerContext) -> Result<(), String> {
    let mut session = active(ctx)?;
    session.recap = None;
    ctx.db.sessions().owner().update(session);
    Ok(())
}

#[reducer]
fn make_backup(ctx: &ReducerContext, slot: u8, expected: i64, in_game: bool) -> Result<(), String> {
    let mut row = checked_slot(ctx, slot, expected)?;
    if in_game {
        check_active_slot(ctx, slot)?;
        let mut p = decode(&row.state)?;
        let report = progress(ctx, &row, &mut p, false);
        record(&mut row, &p, micros(ctx))?;
        if let Some(report) = report {
            set_session(ctx, slot, Some(report))?;
        }
    } else {
        decode(&row.state)?;
    }
    backups::save(ctx, &row, BackupKind::Manual);
    if in_game {
        ctx.db.save_slots().key().update(row);
    }
    Ok(())
}

fn check_active_slot(ctx: &ReducerContext, slot: u8) -> Result<(), String> {
    if active(ctx)?.slot != slot {
        return Err("This is not the active save slot.".into());
    }
    Ok(())
}
fn checked_slot(ctx: &ReducerContext, slot: u8, expected: i64) -> Result<SaveSlot, String> {
    ctx.db
        .save_slots()
        .key()
        .find(slot_key(ctx, slot)?)
        .filter(|r| r.generation == expected)
        .ok_or_else(|| "The slot changed. Review it again.".into())
}
fn release_slot(ctx: &ReducerContext, slot: u8) {
    if let Some(mut s) = ctx
        .db
        .sessions()
        .owner()
        .find(ctx.sender())
        .filter(|s| s.slot == slot)
    {
        s.connection = None;
        s.recap = None;
        ctx.db.sessions().owner().update(s);
    }
}
#[reducer]
fn restore_backup(
    ctx: &ReducerContext,
    slot: u8,
    expected: Option<i64>,
    tier: BackupKind,
    stamp: i64,
    in_game: bool,
) -> Result<(), String> {
    let existing = ctx.db.save_slots().key().find(slot_key(ctx, slot)?);
    if existing.as_ref().map(|r| r.generation) != expected {
        return Err("The slot changed. Review it again.".into());
    }
    if in_game {
        check_active_slot(ctx, slot)?;
    }
    let source = backups::find(ctx, slot, tier, existing.as_ref())
        .filter(|backup| backup.stamp == stamp)
        .ok_or("The backup changed or is unavailable. Review it again.")?;
    let mut p = decode(&source.state)?;
    let now = micros(ctx);
    let occupied = existing.is_some();
    let mut row = existing.unwrap_or_else(|| empty_row(ctx.sender(), slot, now));
    backups::migrate(ctx, &row);
    if occupied {
        if in_game {
            // Settle the hero being replaced, never the selected replacement.
            let mut old = decode(&row.state)?;
            progress(ctx, &row, &mut old, false);
            // The restore happens inside Settings. Keep the current screen,
            // rather than running page-specific updates for the snapshot's route.
            p.last_route.clone_from(&old.last_route);
            record(&mut row, &old, now)?;
        }
        backups::preserve_before(ctx, &row);
    }
    row.generation = now;
    row.before = None;
    row.manual = None;
    record(&mut row, &p, now)?;
    if occupied {
        ctx.db.save_slots().key().update(row);
    } else {
        ctx.db.save_slots().insert(row);
    }
    if in_game {
        set_session(ctx, slot, None)?;
    } else {
        release_slot(ctx, slot);
    }
    Ok(())
}
#[reducer]
fn delete_game(ctx: &ReducerContext, slot: u8, expected: i64) -> Result<(), String> {
    let row = checked_slot(ctx, slot, expected)?;
    release_slot(ctx, slot);
    ctx.db.save_slots().key().delete(row.key);
    backups::delete_for_slot(ctx, slot);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crabgame_engine::{catalog::DATA, trade::SaleLine};

    #[test]
    fn a_large_shop_quote_fits_without_raising_the_ordinary_command_budget() {
        let cmd = Command::SellQuote {
            lines: DATA
                .items
                .keys()
                .map(|id| SaleLine {
                    item: id.clone(),
                    quantity: 1,
                    unit_price: 1,
                })
                .collect(),
            confirmed: true,
        };
        let full_bag = serde_json::to_string(&cmd).unwrap();
        assert!(full_bag.len() > 4096);
        assert!(
            matches!(decode_command(&full_bag), Ok(Command::SellQuote { lines, .. }) if lines.len() == DATA.items.len())
        );
        let visit = serde_json::to_string(&Command::Visit {
            route: "a".repeat(4096),
        })
        .unwrap();
        assert!(decode_command(&visit).is_err());
        assert!(decode_command(&format!("{full_bag}{}", " ".repeat(128 * 1024))).is_err());
    }
}
