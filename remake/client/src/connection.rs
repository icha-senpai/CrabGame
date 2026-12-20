use crate::module_bindings::*;
use crabgame_engine::{Command, Player, Profile, Recap};
use spacetimedb_sdk::{__codegen::InternalError, DbContext, Table, credentials};
use std::{env, net::Ipv4Addr, sync::mpsc, time::Instant};

pub enum Request {
    Create {
        slot: u8,
        expected: Option<i64>,
        profile: Profile,
    },
    Open(u8),
    Close,
    DismissRecap,
    Game(Command),
    Backup {
        slot: u8,
        generation: i64,
        in_game: bool,
    },
    Restore {
        slot: u8,
        generation: Option<i64>,
        tier: BackupKind,
        stamp: i64,
        in_game: bool,
    },
    Delete(u8, i64),
    Tick,
}

pub struct Connection {
    db: DbConnection,
    rx: mpsc::Receiver<Event>,
    tx: mpsc::Sender<Event>,
    start: Instant,
    pub ready: bool,
    pub error: Option<String>,
}

enum Event {
    Ready,
    Failed(String),
    Finished(Result<(), String>, bool),
}

pub struct Snapshot {
    pub slots: Vec<SlotInfo>,
    pub backups: Vec<BackupInfo>,
    pub recent: Option<u8>,
    pub player: Option<Player>,
    pub recap: Option<Recap>,
}

impl Connection {
    pub fn connect() -> Result<Self, String> {
        let port: u16 = env::var("CRABGAME_PORT")
            .unwrap_or_else(|_| "3000".into())
            .parse()
            .map_err(|_| "CRABGAME_PORT must be a local TCP port.")?;
        let database = env::var("CRABGAME_DATABASE").unwrap_or_else(|_| "crabgame".into());
        if database.is_empty()
            || !database
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err("CRABGAME_DATABASE must be a local database name.".into());
        }
        let key = format!("crabgame-127.0.0.1-{port}-{database}");
        let transient = env::var_os("CRABGAME_EPHEMERAL").is_some();
        let token = if transient {
            None
        } else {
            credentials::File::new(&key)
                .load()
                .map_err(|e| e.to_string())?
        };
        Self::connect_to(port, &database, token, move |token| {
            if transient {
                Ok(())
            } else {
                credentials::File::new(key)
                    .save(token)
                    .map_err(|e| e.to_string())
            }
        })
    }

    pub(crate) fn connect_to(
        port: u16,
        database: &str,
        token: Option<String>,
        save: impl FnOnce(&str) -> Result<(), String> + Send + 'static,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        let connected = tx.clone();
        let failed = tx.clone();
        let detached = tx.clone();
        let db = DbConnection::builder()
            .with_uri(format!("http://{}:{port}", Ipv4Addr::LOCALHOST))
            .with_database_name(database)
            .with_token(token)
            .on_connect(move |db, _, token| {
                if let Err(e) = save(token) {
                    let _ = connected.send(Event::Failed(format!(
                        "Could not preserve your local save identity: {e}"
                    )));
                    return;
                }
                let applied = connected.clone();
                db.subscription_builder()
                    .on_applied(move |_| {
                        let _ = applied.send(Event::Ready);
                    })
                    .on_error(move |_, err| {
                        let _ = connected.send(Event::Failed(format!(
                            "Could not read your save slots: {err}"
                        )));
                    })
                    .subscribe([
                        "SELECT * FROM my_slots",
                        "SELECT * FROM my_game",
                        "SELECT * FROM my_backups",
                    ]);
            })
            .on_connect_error(move |_, err, _| {
                let _ = failed.send(Event::Failed(format!(
                    "Could not connect to local SpacetimeDB: {err}"
                )));
            })
            .on_disconnect(move |_, err, _| {
                let _ = detached.send(Event::Failed(err.map_or_else(
                    || "Disconnected from local SpacetimeDB.".into(),
                    |e| format!("Disconnected: {e}"),
                )));
            })
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            db,
            rx,
            tx,
            start: Instant::now(),
            ready: false,
            error: None,
        })
    }

    pub fn poll(&mut self) -> Option<Result<(), String>> {
        let tick = self.db.frame_tick();
        let mut completion = None;
        for event in self.rx.try_iter() {
            match event {
                Event::Ready => self.ready = true,
                Event::Failed(message) => {
                    self.error = Some(message);
                    self.ready = false;
                }
                Event::Finished(result, foreground) => {
                    if foreground {
                        completion = Some(result);
                    } else if let Err(e) = result {
                        self.error = Some(e);
                        self.ready = false;
                    }
                }
            }
        }
        if self.error.is_none() {
            if let Err(e) = tick {
                self.error = Some(format!("Local connection closed: {e}"));
                self.ready = false;
            } else if !self.ready && self.start.elapsed().as_secs() >= 10 {
                self.error = Some("Timed out connecting to local SpacetimeDB.".into());
            }
        }
        completion
    }

    pub fn snapshot(&self) -> Result<Snapshot, String> {
        let slots = self.db.db.my_slots().iter().collect();
        let mut backups: Vec<_> = self.db.db.my_backups().iter().collect();
        backups.sort_by_key(|b| (b.slot, std::cmp::Reverse(b.stamp)));
        let game = self.db.db.my_game().iter().next();
        let recent = game.as_ref().map(|g| g.slot);
        let game = game.filter(|g| g.connection == Some(self.db.connection_id()));
        let parse = |err: serde_json::Error| format!("Could not read the native save: {err}");
        let player = game
            .as_ref()
            .and_then(|g| g.state.as_deref())
            .map(serde_json::from_str)
            .transpose()
            .map_err(parse)?;
        let recap = game
            .and_then(|g| g.recap)
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(parse)?;
        Ok(Snapshot {
            slots,
            backups,
            recent,
            player,
            recap,
        })
    }

    pub fn send(&self, request: Request) -> Result<(), String> {
        if !self.ready {
            return Err("The local database is not connected.".into());
        }
        let foreground = !matches!(request, Request::Tick);
        let tx = self.tx.clone();
        let callback =
            move |_: &ReducerEventContext, status: Result<Result<(), String>, InternalError>| {
                let _ = tx.send(Event::Finished(
                    status.map_err(|e| e.to_string()).and_then(|x| x),
                    foreground,
                ));
            };
        match request {
            Request::Open(slot) => self.db.reducers.open_game_then(slot, callback),
            Request::Close => self.db.reducers.close_game_then(callback),
            Request::Tick => self.db.reducers.tick_then(callback),
            Request::DismissRecap => self.db.reducers.dismiss_recap_then(callback),
            Request::Backup {
                slot,
                generation,
                in_game,
            } => self
                .db
                .reducers
                .make_backup_then(slot, generation, in_game, callback),
            Request::Restore {
                slot,
                generation,
                tier,
                stamp,
                in_game,
            } => self
                .db
                .reducers
                .restore_backup_then(slot, generation, tier, stamp, in_game, callback),
            Request::Delete(slot, generation) => self
                .db
                .reducers
                .delete_game_then(slot, generation, callback),
            Request::Create {
                slot,
                expected,
                profile,
            } => self.db.reducers.create_game_then(
                slot,
                expected,
                serde_json::to_string(&profile).map_err(|e| e.to_string())?,
                callback,
            ),
            Request::Game(command) => self.db.reducers.game_command_then(
                serde_json::to_string(&command).map_err(|e| e.to_string())?,
                callback,
            ),
        }
        .map_err(|e| e.to_string())
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.db.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crabgame_engine::alerts::AlertPolicy;
    use std::{
        sync::{Arc, Mutex},
        thread,
        time::Duration,
    };

    fn wait<T>(
        c: &mut Connection,
        mut predicate: impl FnMut(&mut Connection, Option<Result<(), String>>) -> Option<T>,
    ) -> T {
        let start = Instant::now();
        loop {
            let complete = c.poll();
            assert!(c.error.is_none(), "{:?}", c.error);
            if let Some(value) = predicate(c, complete) {
                return value;
            }
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "timed out waiting for local database"
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
    fn send(c: &mut Connection, r: Request) -> Result<(), String> {
        c.send(r)?;
        wait(c, |_, complete| complete)
    }

    #[test]
    #[ignore = "requires a disposable local database: CRABGAME_PORT and CRABGAME_DATABASE"]
    fn local_database_reopens_and_isolates_saves() {
        use crabgame_engine::records::{Measure, Rate};
        use crabgame_engine::routines::{RoutineCommand, Then, When};
        let port = env::var("CRABGAME_PORT")
            .expect("use an isolated server")
            .parse()
            .unwrap();
        let database = env::var("CRABGAME_DATABASE").expect("use a disposable database");
        let token = Arc::new(Mutex::new(None));
        let copy = token.clone();
        let mut old = Connection::connect_to(port, &database, None, move |token| {
            *copy.lock().unwrap() = Some(token.to_owned());
            Ok(())
        })
        .unwrap();
        wait(&mut old, |c, _| c.ready.then_some(()));
        assert!(old.snapshot().unwrap().slots.is_empty());
        assert!(send(&mut old, Request::Open(0)).is_err());
        send(
            &mut old,
            Request::Create {
                slot: 0,
                expected: None,
                profile: Profile {
                    name: "QA Rowan".into(),
                    ..Profile::default()
                },
            },
        )
        .unwrap();
        let p = old.snapshot().unwrap().player.unwrap();
        assert_eq!(p.qty("potato_seed"), 6);
        assert_eq!(p.qty("shrimp"), 25);
        assert_eq!(p.gold, 50.);
        assert!(
            send(
                &mut old,
                Request::Game(Command::Appearance {
                    kind: crabgame_engine::appearance::Kind::Title,
                    id: Some("dragonslayer".into())
                })
            )
            .is_err()
        );
        send(
            &mut old,
            Request::Game(Command::Appearance {
                kind: crabgame_engine::appearance::Kind::Title,
                id: Some("apprentice".into()),
            }),
        )
        .unwrap();
        send(
            &mut old,
            Request::Game(Command::Routine {
                order: RoutineCommand::Add {
                    when: When::Idle,
                    then: Then::Harvest,
                },
            }),
        )
        .unwrap();
        send(
            &mut old,
            Request::Game(Command::SetBait {
                item: Some("glow_lure".into()),
            }),
        )
        .unwrap();
        send(
            &mut old,
            Request::Game(Command::Visit {
                route: "/skill/mining".into(),
            }),
        )
        .unwrap();
        send(
            &mut old,
            Request::Game(Command::StartSkill {
                skill: "mining".into(),
                action: "copper_ore".into(),
            }),
        )
        .unwrap();
        thread::sleep(Duration::from_millis(600));
        send(&mut old, Request::Close).unwrap();
        assert!(old.snapshot().unwrap().player.is_none());

        let mut other = Connection::connect_to(port, &database, None, |_| Ok(())).unwrap();
        wait(&mut other, |c, _| c.ready.then_some(()));
        assert!(other.snapshot().unwrap().slots.is_empty());
        assert!(send(&mut other, Request::Open(0)).is_err());

        let saved = token.lock().unwrap().take();
        let mut new = Connection::connect_to(port, &database, saved, |_| Ok(())).unwrap();
        wait(&mut new, |c, _| c.ready.then_some(()));
        assert_eq!(new.snapshot().unwrap().slots[0].name, "QA Rowan");
        thread::sleep(Duration::from_secs(6));
        send(&mut old, Request::Open(0)).unwrap();
        let after_away = old.snapshot().unwrap().player.unwrap();
        assert!(after_away.qty("copper_ore") > 0);
        send(&mut new, Request::Open(0)).unwrap();
        assert!(send(&mut old, Request::Game(Command::Stop)).is_err());
        let p = new.snapshot().unwrap().player.unwrap();
        assert_eq!(p.profile.name, "QA Rowan");
        assert_eq!(p.qty("potato_seed"), 6);
        assert_eq!(p.qty("copper_ore"), after_away.qty("copper_ore"));
        assert!(p.recent_rate(Rate::Actions).is_some_and(|rate| rate > 0.));
        let actions = p
            .weekly_records()
            .find(|r| r.measure == Measure::Actions)
            .unwrap();
        assert_eq!(actions.current, p.stats.actions as f64);
        assert!(p.activity.is_some());
        assert_eq!(p.fishing.bait.as_deref(), Some("glow_lure"));
        assert_eq!(p.routines.rules.len(), 1);
        assert_eq!(p.routines.rules[0].then, Then::Harvest);
        assert!(p.routines.log.is_empty());
        assert_eq!(
            p.equipped_cosmetic(crabgame_engine::appearance::Kind::Title),
            Some("apprentice")
        );
        let snapshot = new.snapshot().unwrap();
        let generation = snapshot.slots[0].generation;
        let stamp = |snapshot: &Snapshot, tier| {
            snapshot
                .backups
                .iter()
                .find(|b| b.slot == 0 && b.tier == tier)
                .unwrap()
                .stamp
        };
        assert!(stamp(&snapshot, BackupKind::Recent) > stamp(&snapshot, BackupKind::Hour));
        assert!(stamp(&snapshot, BackupKind::Hour) > stamp(&snapshot, BackupKind::Day));
        assert!(other.snapshot().unwrap().backups.is_empty());
        assert!(
            send(
                &mut new,
                Request::Create {
                    slot: 0,
                    expected: None,
                    profile: Profile {
                        name: "QA replaced".into(),
                        ..Profile::default()
                    }
                }
            )
            .is_err()
        );
        send(
            &mut new,
            Request::Game(Command::SetOfflineRecap { enabled: false }),
        )
        .unwrap();
        let alert_mode = |policy| Request::Game(Command::SetAlertPolicy { policy });
        send(&mut new, alert_mode(AlertPolicy::WarningsOnly)).unwrap();
        send(
            &mut new,
            Request::Game(Command::Buy {
                item: "potato_seed".into(),
                quantity: 1,
            }),
        )
        .unwrap();
        send(
            &mut new,
            Request::Backup {
                slot: 0,
                generation,
                in_game: true,
            },
        )
        .unwrap();
        let manual = stamp(&new.snapshot().unwrap(), BackupKind::Manual);
        send(
            &mut new,
            Request::Game(Command::Visit {
                route: "/settings".into(),
            }),
        )
        .unwrap();
        send(
            &mut new,
            Request::Game(Command::SetOfflineRecap { enabled: true }),
        )
        .unwrap();
        send(&mut new, alert_mode(AlertPolicy::Important)).unwrap();
        let restore_manual = |stamp| Request::Restore {
            slot: 0,
            generation: Some(generation),
            tier: BackupKind::Manual,
            stamp,
            in_game: true,
        };
        assert!(send(&mut old, restore_manual(manual)).is_err()); // No longer the active writer.
        assert!(send(&mut new, restore_manual(manual - 1)).is_err()); // Stale selected copy.
        send(&mut new, restore_manual(manual)).unwrap();
        let restored = new.snapshot().unwrap();
        let p = restored.player.unwrap();
        assert!(!p.presentation.offline_recap);
        assert_eq!(p.presentation.alert_policy, AlertPolicy::WarningsOnly);
        assert!(
            p.alerts
                .entries()
                .any(|event| event.text == "Bought 1 × Potato seed.")
        );
        assert_eq!(p.last_route, "/settings");
        assert!(p.activity.is_some());
        assert!(restored.recap.is_none());
        let generation = restored.slots[0].generation;
        send(
            &mut new,
            Request::Create {
                slot: 0,
                expected: Some(generation),
                profile: Profile {
                    name: "QA replacement".into(),
                    ..Profile::default()
                },
            },
        )
        .unwrap();
        assert_eq!(
            new.snapshot().unwrap().player.unwrap().profile.name,
            "QA replacement"
        );
        let replacement = new.snapshot().unwrap();
        assert_eq!(stamp(&replacement, BackupKind::Manual), manual);
        let before = stamp(&replacement, BackupKind::Before);
        send(
            &mut new,
            Request::Restore {
                slot: 0,
                generation: Some(replacement.slots[0].generation),
                tier: BackupKind::Before,
                stamp: before,
                in_game: false,
            },
        )
        .unwrap();
        assert!(new.snapshot().unwrap().player.is_none());
        send(&mut new, Request::Open(0)).unwrap();
        assert_eq!(
            new.snapshot().unwrap().player.unwrap().profile.name,
            "QA Rowan"
        );
        let final_save = new.snapshot().unwrap();
        assert!(
            final_save
                .backups
                .iter()
                .any(|b| b.tier == BackupKind::Before && b.name == "QA replacement")
        );
        send(&mut new, Request::Delete(0, final_save.slots[0].generation)).unwrap();
        assert!(new.snapshot().unwrap().backups.is_empty());
    }
}
