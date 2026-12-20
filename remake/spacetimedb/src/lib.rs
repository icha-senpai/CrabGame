//! The local database owns all game transitions and the time of the last committed update.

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
    before: bool,
    manual: bool,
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
            before: row.before.is_some(),
            manual: row.manual.is_some(),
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
    p.ensure_guilds();
    p.initialise_story(&mut ServerDraw(ctx));
    let old = ctx.db.save_slots().key().find(&key);
    if old.as_ref().map(|r| r.generation) != expected {
        return Err("The slot changed. Review it before replacing it.".into());
    }
    let now = micros(ctx);
    let mut row = SaveSlot {
        key,
        owner: ctx.sender(),
        slot,
        generation: now,
        updated: now,
        name: String::new(),
        role: String::new(),
        level: 1,
        state: String::new(),
        manual: old.as_ref().and_then(|r| r.manual.clone()),
        before: old.as_ref().map(|r| r.state.clone()),
    };
    record(&mut row, &p, now)?;
    if old.is_some() {
        ctx.db.save_slots().key().update(row);
    } else {
        ctx.db.save_slots().insert(row);
    }
    set_session(ctx, slot, None)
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
    record(&mut row, &p, micros(ctx))?;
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
    if payload.len() > 4096 {
        return Err("Command is too large.".into());
    }
    let op = serde_json::from_str(&payload).map_err(|_| "Invalid game command.")?;
    update_game(ctx, Some(op), false)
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
fn make_backup(ctx: &ReducerContext, slot: u8, expected: i64) -> Result<(), String> {
    let mut row = checked_slot(ctx, slot, expected)?;
    row.manual = Some(row.state.clone());
    ctx.db.save_slots().key().update(row);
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
    expected: i64,
    manual: bool,
) -> Result<(), String> {
    let mut row = checked_slot(ctx, slot, expected)?;
    let source = if manual {
        row.manual.as_ref()
    } else {
        row.before.as_ref()
    }
    .ok_or("No backup in this slot.")?;
    let p = decode(source)?;
    row.before = Some(row.state.clone());
    row.generation = micros(ctx);
    record(&mut row, &p, micros(ctx))?;
    release_slot(ctx, slot);
    ctx.db.save_slots().key().update(row);
    Ok(())
}
#[reducer]
fn delete_game(ctx: &ReducerContext, slot: u8, expected: i64) -> Result<(), String> {
    let row = checked_slot(ctx, slot, expected)?;
    release_slot(ctx, slot);
    ctx.db.save_slots().key().delete(row.key);
    Ok(())
}
