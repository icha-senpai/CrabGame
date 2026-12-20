use super::*;
use crabgame_engine::alerts::{Alert, AlertKind, AlertLog, AlertPolicy};
use std::collections::VecDeque;

const VISIBLE: usize = 3;

struct Popup {
    alert: Alert,
    expires: Instant,
}

#[derive(Default)]
pub(super) struct Alerts {
    // A revision changes when the selected slot is replaced or restored.
    slot: Option<(u8, i64)>,
    seen: u64,
    visible: VecDeque<Popup>,
}

impl Alerts {
    pub fn sync(&mut self, slot: Option<(u8, i64)>, player: Option<&Player>, now: Instant) {
        let Some(p) = player.filter(|_| slot.is_some()) else {
            *self = Self::default();
            return;
        };
        self.observe(
            slot,
            &p.alerts,
            p.presentation.alert_policy,
            p.calendar.at,
            now,
        );
    }

    fn observe(
        &mut self,
        slot: Option<(u8, i64)>,
        log: &AlertLog,
        policy: AlertPolicy,
        at: i64,
        now: Instant,
    ) {
        if self.slot != slot || self.seen > log.latest() {
            self.slot = slot;
            self.seen = log.latest();
            self.visible.clear();
            return;
        }
        self.visible
            .retain(|p| p.expires > now && policy.allows(p.alert.kind));
        let seen = self.seen;
        for alert in log
            .entries()
            .filter(|e| e.seq > seen && policy.allows(e.kind))
        {
            let age = at.saturating_sub(alert.at).max(0) as u64;
            let millis = match alert.kind {
                AlertKind::Detail => 4_500u64,
                AlertKind::Important => 6_000,
                AlertKind::Warning => 8_000,
            };
            if age >= millis {
                continue;
            }
            if self.visible.len() >= VISIBLE {
                // Details never displace a warning. Within a severity, keep
                // the newest notices so rapidly repeated events still show.
                let priority = |k| match k {
                    AlertKind::Detail => 0,
                    AlertKind::Important => 1,
                    AlertKind::Warning => 2,
                };
                let (i, oldest) = self
                    .visible
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, p)| priority(p.alert.kind))
                    .unwrap();
                if priority(oldest.alert.kind) > priority(alert.kind) {
                    continue;
                }
                self.visible.remove(i);
            }
            self.visible.push_back(Popup {
                alert: alert.clone(),
                expires: now + Duration::from_millis(millis - age),
            });
        }
        // Filtered and expired notices are considered seen. Changing the
        // preference never replays them.
        self.seen = log.latest();
    }
}

impl GameShell {
    pub(super) fn alert_overlay(&self, cx: &Context<Self>) -> Option<Div> {
        if self.screen != Screen::Game || self.modal.is_some() || self.alerts.visible.is_empty() {
            return None;
        }
        Some(
            column()
                .absolute()
                .top(px(112.))
                .right_4()
                .gap_2()
                .w(px(320.))
                .max_w(gpui::relative(0.9))
                .children(self.alerts.visible.iter().rev().map(|popup| {
                    let alert = &popup.alert;
                    let id = alert.seq;
                    let warning = alert.kind == AlertKind::Warning;
                    panel()
                        .p_2()
                        .gap_1()
                        .border_color(rgb(if warning { 0xb45355 } else { GOLD }))
                        .id(("game-alert", id))
                        .child(
                            row()
                                .child(icon(
                                    &alert.icon,
                                    if warning { 0xd86e68 } else { GOLD },
                                    19.,
                                ))
                                // Announce the message itself, but leave the
                                // dismiss button outside the live region.
                                .child(
                                    div()
                                        .id("alert-message")
                                        .flex_1()
                                        .min_w_0()
                                        .role(if warning { Role::Alert } else { Role::Status })
                                        .aria_label(alert.text.clone())
                                        .child(alert.text.clone()),
                                )
                                .child(
                                    button(
                                        cx,
                                        format!("dismiss-alert-{id}"),
                                        "×",
                                        true,
                                        false,
                                        move |ui, _, cx| {
                                            ui.alerts.visible.retain(|p| p.alert.seq != id);
                                            cx.notify();
                                        },
                                    )
                                    .px_2()
                                    .py_1()
                                    .aria_label(format!("Dismiss: {}", alert.text)),
                                ),
                        )
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(events: &[(u64, AlertKind)]) -> AlertLog {
        let entries: Vec<_> = events.iter().map(|&(seq, kind)| serde_json::json!({
            "seq": seq, "at": 10_000, "kind": kind, "icon": "open-book", "text": format!("Event {seq}"),
        })).collect();
        serde_json::from_value(serde_json::json!({ "entries": entries })).unwrap()
    }

    fn seen(alerts: &Alerts) -> Vec<u64> {
        alerts.visible.iter().map(|p| p.alert.seq).collect()
    }

    #[test]
    fn filters_do_not_replay_and_replacing_a_slot_clears_the_old_timeline() {
        use AlertKind::*;
        let mut ui = Alerts::default();
        let now = Instant::now();
        let slot = Some((0, 1));
        ui.observe(slot, &log(&[(1, Important)]), AlertPolicy::All, 10_000, now);
        assert!(ui.visible.is_empty(), "initial snapshots do not replay");
        let next = log(&[(1, Important), (2, Detail), (3, Important), (4, Warning)]);
        ui.observe(slot, &next, AlertPolicy::WarningsOnly, 10_100, now);
        assert_eq!(seen(&ui), vec![4]);
        ui.observe(slot, &next, AlertPolicy::All, 10_200, now);
        assert_eq!(seen(&ui), vec![4], "the filtered results stay read");
        ui.observe(Some((0, 2)), &next, AlertPolicy::All, 10_300, now);
        assert!(
            ui.visible.is_empty(),
            "restored backups never replay old results"
        );
        ui.observe(
            Some((0, 2)),
            &log(&[(4, Warning), (5, Detail)]),
            AlertPolicy::All,
            10_400,
            now,
        );
        assert_eq!(seen(&ui), vec![5]);
    }

    #[test]
    fn detail_flood_keeps_warning_and_expiry_uses_remaining_lifetime() {
        use AlertKind::*;
        let mut ui = Alerts::default();
        let now = Instant::now();
        let slot = Some((0, 1));
        ui.observe(slot, &log(&[]), AlertPolicy::All, 10_000, now);
        let events = log(&[
            (1, Warning),
            (2, Important),
            (3, Detail),
            (4, Detail),
            (5, Detail),
        ]);
        ui.observe(slot, &events, AlertPolicy::All, 14_000, now);
        assert_eq!(seen(&ui), vec![1, 2, 5]);
        ui.observe(
            slot,
            &events,
            AlertPolicy::All,
            14_000,
            now + Duration::from_secs(2),
        );
        assert_eq!(seen(&ui), vec![1]);
        let events = log(&[(1, Warning), (6, Warning)]);
        ui.observe(
            slot,
            &events,
            AlertPolicy::All,
            18_000,
            now + Duration::from_secs(4),
        );
        assert_eq!(seen(&ui), Vec::<u64>::new());
        assert_eq!(ui.seen, 6);
    }
}
