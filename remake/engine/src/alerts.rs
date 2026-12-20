//! Ordered live notifications. These are not activity-dock messages or
//! offline rewards, and clients can ignore them without changing gameplay.
use crate::{Player, catalog::DATA};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const RETAINED: usize = 16;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertPolicy {
    #[default]
    All,
    Important,
    WarningsOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Detail,
    Important,
    Warning,
}

impl AlertPolicy {
    pub fn allows(self, kind: AlertKind) -> bool {
        match self {
            Self::All => true,
            Self::Important => kind != AlertKind::Detail,
            Self::WarningsOnly => kind == AlertKind::Warning,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    pub seq: u64,
    pub at: i64,
    pub kind: AlertKind,
    pub icon: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AlertLog {
    entries: VecDeque<Alert>,
    #[serde(skip)]
    quiet: bool,
}

impl AlertLog {
    pub fn entries(&self) -> impl Iterator<Item = &Alert> {
        self.entries.iter()
    }

    pub fn latest(&self) -> u64 {
        self.entries.back().map_or(0, |event| event.seq)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn set_quiet(&mut self, quiet: bool) -> bool {
        std::mem::replace(&mut self.quiet, quiet)
    }

    pub(crate) fn recording(&self) -> bool {
        !self.quiet
    }
}

impl Player {
    pub(crate) fn rare_find(&mut self, id: &str, n: u64) {
        if self.alerts.recording()
            && let Some(item) = DATA.item(id)
        {
            self.alert(
                AlertKind::Important,
                &item.icon,
                format!("Rare find: {n} × {}.", item.name),
            );
        }
    }

    pub(crate) fn alert(&mut self, kind: AlertKind, icon: &str, text: impl Into<String>) {
        if !self.alerts.recording() {
            return;
        }
        let at = self.calendar.at;
        let seq = self.alerts.latest().saturating_add(1);
        let log = &mut self.alerts.entries;
        if log.len() >= RETAINED {
            log.pop_front();
        }
        log.push_back(Alert {
            seq,
            at,
            kind,
            icon: icon.into(),
            text: text.into(),
        });
    }

    pub(crate) fn announce(&mut self, kind: AlertKind, icon: &str, text: impl Into<String>) {
        let text = text.into();
        if self.alerts.recording() {
            self.alert(kind, icon, text.clone());
        }
        self.notice = text;
    }
}
