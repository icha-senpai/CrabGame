//! Ordered live notifications. These are not activity-dock messages or
//! offline rewards, and clients can ignore them without changing gameplay.
use crate::{
    Player,
    catalog::DATA,
    recap::{MomentFold, MomentKind, MomentLog},
};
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
    #[serde(skip)]
    recap: Option<MomentLog>,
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

    pub(crate) fn recording_moments(&self) -> bool {
        self.recap.is_some()
    }

    pub(crate) fn begin_recap(&mut self) {
        self.recap = Some(MomentLog::default());
    }

    pub(crate) fn finish_recap(&mut self) -> MomentLog {
        self.recap.take().unwrap_or_default()
    }
}

impl Player {
    pub(crate) fn rare_find(&mut self, id: &str, n: u64) {
        if (self.alerts.recording() || self.alerts.recording_moments())
            && let Some(item) = DATA.item(id)
        {
            self.record_moment(
                MomentKind::Rare,
                &item.icon,
                &format!("Rare find: {}.", item.name),
                MomentFold::Repeat,
            );
            self.alert(
                AlertKind::Important,
                &item.icon,
                format!("Rare find: {n} × {}.", item.name),
            );
        }
    }

    pub(crate) fn moment(&mut self, kind: MomentKind, icon: &str, text: impl Into<String>) {
        let text = text.into();
        let live = if kind == MomentKind::Warning {
            AlertKind::Warning
        } else {
            AlertKind::Important
        };
        self.record_moment(kind, icon, &text, MomentFold::Repeat);
        self.alert(live, icon, text);
    }

    pub(crate) fn announce_moment(
        &mut self,
        kind: MomentKind,
        icon: &str,
        text: impl Into<String>,
    ) {
        let text = text.into();
        self.moment(kind, icon, text.clone());
        self.notice = text;
    }

    pub(crate) fn record_moment(
        &mut self,
        kind: MomentKind,
        icon: &str,
        text: &str,
        fold: MomentFold,
    ) {
        if let Some(log) = &mut self.alerts.recap {
            log.push(kind, icon, text, fold);
        }
    }

    pub(crate) fn report_interruption(&mut self, icon: &str, reason: impl Into<String>) {
        let reason = reason.into();
        if let Some(log) = &mut self.alerts.recap {
            log.stop_reason = Some(reason.clone());
        }
        self.announce(AlertKind::Warning, icon, reason);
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
