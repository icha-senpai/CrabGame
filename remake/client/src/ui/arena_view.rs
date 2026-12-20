use super::{game::meter, *};
use crabgame_engine::{Activity, FightKind, Status, catalog::DATA};

impl GameShell {
    pub(super) fn encounter_arena(&self, p: &Player, kind: FightKind) -> Option<Div> {
        let Some(Activity::Combat(f)) = &p.activity else {
            return None;
        };
        if f.kind != kind {
            return None;
        }
        let m = p.fight_monster(f)?;
        let max_hp = p.monster_max_hp(f, &m);
        Some(
            panel()
                .child(heading("Encounter"))
                .child(
                    row()
                        .items_start()
                        .child(
                            column()
                                .flex_1()
                                .child(label(p.profile.name.clone()))
                                .child(meter(p.hp / p.max_hp(), 0x62c17e))
                                .child(label(format!(
                                    "{:.0} / {:.0} HP · {:.0} energy",
                                    p.hp,
                                    p.max_hp(),
                                    f.energy
                                )))
                                .child(statuses(&f.player_status)),
                        )
                        .child(
                            column()
                                .flex_1()
                                .child(
                                    row()
                                        .child(icon(&m.icon, GOLD, 24.))
                                        .child(label(m.name.clone())),
                                )
                                .child(meter(
                                    if f.respawn > 0. {
                                        0.
                                    } else {
                                        f.monster_hp / max_hp
                                    },
                                    0xe0554b,
                                ))
                                .child(label(if f.respawn > 0. {
                                    format!("Next encounter in {:.1}s", f.respawn)
                                } else {
                                    format!("{:.0} / {max_hp:.0} HP", f.monster_hp)
                                }))
                                .child(statuses(&f.enemy_status)),
                        ),
                )
                .children(f.charge.as_ref().and_then(|charge| {
                    DATA.moves.get(&charge.id).map(|rule| {
                        let tint = color(&rule.color);
                        let need = max_hp * DATA.charge_rules.break_share;
                        column()
                            .gap_1()
                            .child(
                                row()
                                    .child(icon(&rule.icon, tint, 23.))
                                    .child(label(format!(
                                        "Charging {} · {:.1}s",
                                        rule.name,
                                        charge.left.max(0.)
                                    ))),
                            )
                            .child(meter(charge.left / rule.charge, tint))
                            .children(rule.hit.map(|_| {
                                label(if p.guarded(f) {
                                    "Guarded"
                                } else {
                                    "Unguarded: use a guarding stance"
                                })
                            }))
                            .children(rule.heal.map(|_| {
                                row()
                                    .child(label(format!(
                                        "{:.1} / {need:.1} damage to break the heal",
                                        charge.damage.min(need)
                                    )))
                                    .child(meter(charge.damage / need, GOLD))
                            }))
                            .children(rule.cut.then(|| label("Stun or slow to interrupt.")))
                    })
                }))
                .children(
                    f.phase
                        .checked_sub(1)
                        .and_then(|i| DATA.phases.get(i as usize))
                        .map(|phase| label(format!("Boss phase: {}", phase.name))),
                )
                .children(
                    (f.stolen > 0).then(|| {
                        label(format!("Escapes in {:.1}s with {} gold", f.flee, f.stolen))
                    }),
                )
                .children(f.notes.iter().take(3).map(|note| label(note.clone()))),
        )
    }
}
fn statuses<'a>(statuses: impl IntoIterator<Item = (&'a String, &'a Status)>) -> Div {
    row().children(statuses.into_iter().filter_map(|(id, status)| {
        DATA.statuses.get(id).map(|rule| {
            row()
                .child(icon(&rule.icon, color(&rule.color), 16.))
                .child(label(format!(
                    "{} · {:.1}s{}",
                    rule.name,
                    status.left.max(0.),
                    if status.stacks > 1 {
                        format!(" ×{}", status.stacks)
                    } else {
                        String::new()
                    }
                )))
        })
    }))
}
