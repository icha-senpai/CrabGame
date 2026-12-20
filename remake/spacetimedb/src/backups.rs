//! Bounded, owner-private snapshots. The client receives summaries, never backup payloads.
use super::{SaveSlot, decode};
use spacetimedb::{Identity, ReducerContext, SpacetimeType, Table, ViewContext, table, view};

const MINUTE: i64 = 60_000_000; // Database timestamps are microseconds.
const PERIODS: [i64; 3] = [0, 60 * MINUTE, 24 * 60 * MINUTE];
const ROTATION: [BackupKind; 3] = [BackupKind::Recent, BackupKind::Hour, BackupKind::Day];

#[derive(Clone, Copy, Debug, PartialEq, Eq, SpacetimeType)]
pub enum BackupKind {
    Recent,
    Hour,
    Day,
    Before,
    Manual,
}

impl BackupKind {
    pub const ALL: [Self; 5] = [
        Self::Recent,
        Self::Hour,
        Self::Day,
        Self::Before,
        Self::Manual,
    ];
}

#[table(accessor = backup_slots, index(accessor = by_backup_owner, btree(columns = [owner])))]
pub struct Snapshot {
    #[primary_key]
    key: String,
    owner: Identity,
    slot: u8,
    tier: BackupKind,
    pub stamp: i64,
    name: String,
    role: String,
    level: u32,
    pub state: String,
}

#[derive(SpacetimeType)]
struct BackupInfo {
    slot: u8,
    tier: BackupKind,
    stamp: i64,
    name: String,
    role: String,
    level: u32,
}

impl Snapshot {
    fn summary(self) -> BackupInfo {
        BackupInfo {
            slot: self.slot,
            tier: self.tier,
            stamp: self.stamp,
            name: self.name,
            role: self.role,
            level: self.level,
        }
    }
}

#[view(accessor = my_backups, public)]
fn my_backups(ctx: &ViewContext) -> Vec<BackupInfo> {
    use super::save_slots__view;
    let mut copies: Vec<_> = ctx
        .db
        .backup_slots()
        .by_backup_owner()
        .filter(ctx.sender())
        .map(Snapshot::summary)
        .collect();
    // A database updated in place can still contain pre-rotation manual and before copies.
    for slot in 0..crabgame_engine::SLOT_COUNT {
        if copies
            .iter()
            .any(|copy| copy.slot == slot && copy.tier == BackupKind::Recent)
        {
            continue; // Recent was created with the legacy migration on open or replacement.
        }
        let Some(row) = ctx
            .db
            .save_slots()
            .key()
            .find(super::key(ctx.sender(), slot))
        else {
            continue;
        };
        for tier in [BackupKind::Before, BackupKind::Manual] {
            if !copies
                .iter()
                .any(|copy| copy.slot == row.slot && copy.tier == tier)
                && let Some(backup) = legacy(&row, tier)
            {
                copies.push(backup.summary());
            }
        }
    }
    copies
}

fn key(owner: Identity, slot: u8, tier: BackupKind) -> String {
    format!("{owner}:{slot}:{}", tier as u8)
}

fn legacy(row: &SaveSlot, tier: BackupKind) -> Option<Snapshot> {
    let state = match tier {
        BackupKind::Before => row.before.as_ref(),
        BackupKind::Manual => row.manual.as_ref(),
        _ => None,
    }?;
    let p = decode(state).ok()?;
    Some(Snapshot {
        key: key(row.owner, row.slot, tier),
        owner: row.owner,
        slot: row.slot,
        tier,
        stamp: p.calendar.at.saturating_mul(1000),
        level: p.hero_level(),
        name: p.profile.name,
        role: p.profile.role,
        state: state.clone(),
    })
}

pub fn find(
    ctx: &ReducerContext,
    slot: u8,
    tier: BackupKind,
    row: Option<&SaveSlot>,
) -> Option<Snapshot> {
    ctx.db
        .backup_slots()
        .key()
        .find(key(ctx.sender(), slot, tier))
        .or_else(|| row.and_then(|row| legacy(row, tier)))
}

fn put(ctx: &ReducerContext, copy: Snapshot) {
    let table = ctx.db.backup_slots();
    if table.key().find(&copy.key).is_some() {
        table.key().update(copy);
    } else {
        table.insert(copy);
    }
}

pub fn migrate(ctx: &ReducerContext, row: &SaveSlot) {
    for tier in [BackupKind::Before, BackupKind::Manual] {
        if ctx
            .db
            .backup_slots()
            .key()
            .find(key(row.owner, row.slot, tier))
            .is_none()
            && let Some(copy) = legacy(row, tier)
        {
            put(ctx, copy);
        }
    }
}

pub fn save(ctx: &ReducerContext, row: &SaveSlot, tier: BackupKind) {
    put(
        ctx,
        Snapshot {
            key: key(row.owner, row.slot, tier),
            owner: row.owner,
            slot: row.slot,
            tier,
            stamp: row.updated,
            name: row.name.clone(),
            role: row.role.clone(),
            level: row.level,
            state: row.state.clone(),
        },
    );
}

pub fn preserve_before(ctx: &ReducerContext, row: &SaveSlot) {
    if decode(&row.state).is_ok() {
        save(ctx, row, BackupKind::Before);
    }
}

pub fn delete_for_slot(ctx: &ReducerContext, slot: u8) {
    for tier in BackupKind::ALL {
        ctx.db
            .backup_slots()
            .key()
            .delete(key(ctx.sender(), slot, tier));
    }
}

fn due_at(now: i64, have: [Option<i64>; 3], force: bool) -> Option<usize> {
    if !force && have[0].is_some_and(|stamp| now.saturating_sub(stamp) < 5 * MINUTE) {
        return None;
    }
    Some(
        (1..ROTATION.len())
            .rev()
            .find(|&i| {
                have[i - 1].is_some()
                    && have[i].is_none_or(|stamp| now.saturating_sub(stamp) >= PERIODS[i])
            })
            .unwrap_or(0),
    )
}

pub fn rotate(ctx: &ReducerContext, row: &SaveSlot, force: bool) {
    let table = ctx.db.backup_slots();
    // The routine live tick only needs the recent timestamp. Access older copies
    // when there's a write to make; promotion uses their original timestamps.
    let recent = table
        .key()
        .find(key(row.owner, row.slot, BackupKind::Recent));
    if due_at(
        row.updated,
        [recent.as_ref().map(|b| b.stamp), None, None],
        force,
    )
    .is_none()
    {
        return;
    }
    let mut have = [
        recent,
        table.key().find(key(row.owner, row.slot, BackupKind::Hour)),
        table.key().find(key(row.owner, row.slot, BackupKind::Day)),
    ];
    if have[0]
        .as_ref()
        .is_some_and(|copy| copy.stamp >= row.updated)
    {
        return;
    }
    let top = due_at(
        row.updated,
        have.each_ref().map(|copy| copy.as_ref().map(|b| b.stamp)),
        force,
    )
    .expect("rotation is due");
    for i in (1..=top).rev() {
        if let Some(mut copy) = have[i - 1].take() {
            copy.tier = ROTATION[i];
            copy.key = key(row.owner, row.slot, copy.tier);
            put(ctx, copy);
        }
    }
    save(ctx, row, BackupKind::Recent);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_only_promotes_prior_copies_when_due() {
        assert_eq!(due_at(0, [None; 3], false), Some(0));
        assert_eq!(due_at(4 * MINUTE, [Some(0), None, None], false), None);
        assert_eq!(due_at(5 * MINUTE, [Some(0), None, None], false), Some(1));
        assert_eq!(
            due_at(10 * MINUTE, [Some(5 * MINUTE), Some(0), None], false),
            Some(2)
        );
        let full = [Some(10 * MINUTE), Some(5 * MINUTE), Some(0)];
        assert_eq!(due_at(30 * MINUTE, full, false), Some(0));
        assert_eq!(due_at(65 * MINUTE, full, false), Some(1));
        assert_eq!(due_at(1440 * MINUTE, full, false), Some(2));
    }
}
