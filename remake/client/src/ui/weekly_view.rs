use super::{
    game::{game_button, meter},
    *,
};
use crabgame_engine::{Activity, FightKind, catalog::DATA};

impl GameShell {
    pub(super) fn weekly_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let boss = p.weekly_boss();
        let weekly = &p.weekly;
        let rules = &DATA.weekly;
        let live = match &p.activity {
            Some(Activity::Combat(f)) if f.kind == FightKind::Weekly => {
                f.weekly.as_ref().map(|a| (f, a))
            }
            _ => None,
        };
        let max = p.weekly_max_hp();
        let resets = p.weekly_reset_seconds().max(0);
        let trophy = &DATA.items[&boss.trophy];
        let bonus = trophy
            .stats
            .iter()
            .map(|(key, n)| {
                if key == "mDmg" {
                    format!("+{:.0}% magic damage", n * 100.)
                } else {
                    format!("+{n:.0} {key}")
                }
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let challenge = if live.is_some() {
            game_button(cx, "weekly-retreat", "Retreat", true, false, Command::Stop)
        } else {
            game_button(
                cx,
                "weekly-challenge",
                "Challenge",
                p.weekly_open() && !weekly.killed,
                true,
                Command::StartCombat {
                    kind: FightKind::Weekly,
                    target: "weekly".into(),
                },
            )
        };
        let title = column()
            .flex_1()
            .child(label(format!(
                "Resets in {}d {}h {}m",
                resets / 86400,
                resets / 3600 % 24,
                resets / 60 % 60
            )))
            .child(heading(boss.name.clone()))
            .child(label(boss.desc.clone()))
            .child(label(format!(
                "Resists {} · Weak to {} · {}",
                boss.resist,
                boss.weak,
                mechanic(&boss.mechanic)
            )));
        let banner = panel().child(
            row()
                .child(icon(&boss.icon, color(&boss.tint), 68.))
                .child(title),
        );
        column().child(banner)
            .child(panel().child(row().justify_between().child(heading(if weekly.killed { "Slain" } else { "Weekly health pool" }))
                .child(label(format!("{:.0} / {max:.0}", p.weekly_hp()))))
                .child(meter(p.weekly_hp() / max, 0xe0554b))
                .child(row().child(label(format!("Damage dealt: {:.0}", weekly.dealt)))
                    .child(label(format!("Attempts: {}", weekly.attempts))).child(label(format!("Best: {:.0}", weekly.best)))
                    .children(weekly.locked_level.map(|level| label(format!("Scaled to combat level {level}")))))
                .child(row().child(challenge)
                    .children((p.weekly_open() && !weekly.killed).then(|| button(cx, "weekly-prep", "Combat preparation", true,
                        self.prep_tab.is_some(), |ui, _, cx| {
                            ui.prep_tab = if ui.prep_tab.is_some() { None } else { Some(0) }; cx.notify();
                        }))))
                .children((!p.weekly_open()).then(|| label(format!("Requires Combat level {}. You are level {}.", rules.minimum_level, p.combat_level()))))
                .children(weekly.killed.then(|| label("This week's boss has been slain.")))
                .child(label("Each attempt lasts up to five minutes. Damage carries over to the next attempt.")))
            .children(self.prep_tab.filter(|_| p.weekly_open() && !weekly.killed).map(|tab| self.prep_controls(p, tab, cx)))
            .children(live.map(|(fight, attempt)| {
                let seconds = (rules.attempt_time - attempt.secs).ceil().max(0.) as u64;
                panel().child(row().justify_between().child(heading("Current attempt")).child(label(format!("{}:{:02}", seconds / 60, seconds % 60)))
                    .child(label(format!("Fury ×{:.2} · {:.0} damage", p.weekly_fury(attempt), attempt.dealt))))
                    .child(meter(attempt.secs / rules.attempt_time, GOLD))
                    .child(row()
                        .child(column().flex_1().child(row().child(icon(&p.profile.avatar, color(&p.profile.tint), 38.)).child(p.profile.name.clone()))
                            .child(meter(p.hp / p.max_hp(), 0x62c17e)).child(label(format!("{:.0}/{:.0} HP · {:.0} energy", p.hp, p.max_hp(), fight.energy))))
                        .child(column().flex_1().child(row().child(icon(&boss.icon, color(&boss.tint), 38.)).child(boss.name.clone()))
                            .child(meter(fight.monster_hp / max, 0xe0554b)).child(label(format!("{:.0} HP", fight.monster_hp)))))
                    .children((attempt.hard > 0.).then(|| label("Hardened")))
                    .children((attempt.frost > 0.).then(|| label("Frost: slowed attacks")))
                    .children((attempt.thrall > 0.).then(|| label(format!("Thrall: {:.0} HP", attempt.thrall))))
            }))
            .child(row().items_start()
                .child(panel().flex_1().min_w(px(315.)).child(heading("Damage milestones"))
                    .children(rules.milestones.iter().enumerate().map(|(index, m)| {
                        let mut rewards = vec![format!("{:.0} gold", p.weekly_milestone_gold(m))];
                        rewards.extend(m.items.iter().map(|(id, qty)| format!("{qty} × {}", DATA.label(id))));
                        if let Some(q) = &m.relic { rewards.push(format!("{q} or better relic")); }
                        let taken = weekly.claimed.contains(&index);
                        panel().gap_1().child(label(format!("{:.0}% · {}", m.fraction * 100., rewards.join(" · "))))
                            .child(game_button(cx, format!("weekly-claim-{index}"), if taken { "Claimed" } else { "Claim" },
                                !taken && p.weekly_milestone_reached(index), false, Command::ClaimWeekly { week: p.calendar.week(), index }))
                    })))
                .child(panel().flex_1().min_w(px(235.)).child(heading("Trophy"))
                    .child(row().child(icon(&trophy.icon, color(&boss.tint), 35.)).child(trophy.name.clone()))
                    .child(label(bonus)).child(label(if weekly.slain.contains_key(&boss.id) { "First victory trophy earned." } else { "Earned on your first victory over this boss." }))
                    .child(heading("Hall of bosses"))
                    .children(rules.bosses.iter().map(|r| row().child(icon(&r.icon, color(&r.tint), 21.))
                        .child(label(format!("{} · {} victories", r.name, weekly.slain.get(&r.id).copied().unwrap_or(0))))))))
    }
}

fn mechanic(id: &str) -> &'static str {
    match id {
        "harden" => "Harden reduces incoming damage",
        "regen" => "Regrowth heals recent damage",
        "summon" => "Thralls intercept your attacks",
        "breath" => "Fire breath cannot be dodged",
        "reflect" => "Reflects part of your damage",
        "frost" => "Frost slows your attacks",
        _ => "",
    }
}
