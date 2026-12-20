use super::{game::game_button, guild_view::task_progress, *};
use crabgame_engine::{
    Activity, FightKind,
    guild_leadership::LeadershipCommand as Op,
    guilds::{Guild, Holder},
};

impl GameShell {
    pub(super) fn guild_leadership_view(
        &self,
        p: &Player,
        g: &Guild,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let h = &p.guilds.leadership;
        let mut content = panel().child(heading("Leadership"));
        if let Some(c) = &h.challenge {
            let id = c.puzzle.id;
            content=content.child(label(format!("Challenge {}",g.leader))).child(task_progress(p,&c.task,cx))
                .children((!c.solved).then(||self.puzzle_view(p,&c.puzzle,Holder::Challenge,true,cx)))
                .children(c.solved.then(||label("The leader's enigma is solved.")))
                .child(if let Some(f)=&c.forge {
                    column().child(heading("Forge duel"))
                        .child(label(format!("{:.0}s remaining", (f.until-p.calendar.at).max(0) as f64/1000.)))
                        .child(task_progress(p,&f.task,cx))
                } else if g.focus=="artisan" {
                    column().child(lead_button(cx,"guild-forge-duel","Start forge duel",p.guild_duel_open(),Op::Forge{id}))
                } else {
                    let active=matches!(&p.activity,Some(Activity::Combat(f)) if f.kind==FightKind::GuildDuel);
                    column().child(game_button(cx,"guild-leader-duel",if active{"Retreat"}else{"Duel the leader"},
                        active||p.guild_duel_open(),active,if active{Command::Stop}else{Command::StartCombat{kind:FightKind::GuildDuel,target:g.id.clone()}}))
                        .children(self.encounter_arena(p,FightKind::GuildDuel))
                })
                .children((c.retry_at>p.calendar.at).then(||label(format!("Retry in {:.1}h",(c.retry_at-p.calendar.at) as f64/3600000.))))
                .child(lead_confirm(cx,"abandon-leadership","Give up the challenge","Give up the challenge?",
                    "The challenge ends here. You can start another later.".into(),Op::Abandon{id}));
        } else if p.leads_guild(&g.id) {
            content = content.child(label(format!(
                "You lead {}. Your guild perk and new contract payouts are stronger.",
                g.name()
            )));
        } else if p.can_challenge() {
            content = content
                .child(label(
                    "Complete a great task, solve the leader's enigma and win the duel.",
                ))
                .child(lead_button(
                    cx,
                    "guild-challenge",
                    "Challenge the leader",
                    true,
                    Op::Challenge,
                ));
        } else if !p.can_retire() && h.seals.is_empty() {
            return None;
        }
        if p.can_retire() {
            let text = if p.leads_guild(&g.id) {
                "Step down"
            } else {
                "Retire with honours"
            };
            content = content.child(lead_confirm(
                cx,
                "guild-retire",
                text,
                "Retire from this guild?",
                "Keep a share of the guild's perk and rejoin as a veteran later.".into(),
                Op::Retire { id: g.id.clone() },
            ));
        }
        Some(content.children(h.seals.iter().filter_map(|(id, s)| {
            p.guild(id).map(|g| {
                label(format!(
                    "Seal of {} · {}",
                    g.name(),
                    super::lodge_view::effects(&s.perk)
                ))
            })
        })))
    }
}
fn lead_button(
    cx: &Context<GameShell>,
    id: &'static str,
    text: &'static str,
    ready: bool,
    order: Op,
) -> Stateful<Div> {
    game_button(cx, id, text, ready, false, Command::Leadership { order })
}
fn lead_confirm(
    cx: &Context<GameShell>,
    id: &'static str,
    title: &'static str,
    head: &'static str,
    detail: String,
    order: Op,
) -> Stateful<Div> {
    button(cx, id, title, true, false, move |ui, _, cx| {
        ui.confirm_town(
            head.into(),
            detail.clone(),
            Command::Leadership {
                order: order.clone(),
            },
            cx,
        )
    })
}
