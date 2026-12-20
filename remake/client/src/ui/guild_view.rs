use super::{
    game::{game_button, meter, nav},
    *,
};
use crabgame_engine::{
    catalog::DATA,
    enigmas::{Answer, Clue, Enigma, dial_text, trace},
    guild_leadership::LeadershipCommand,
    guild_news::GuildNewsKind,
    guilds::{Goal, Guild, GuildCommand as Op, Holder, Puzzle, Task},
};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct GuildUi {
    selected: Option<String>,
    tab: GuildTab,
    puzzle: Option<u64>,
    coins: BTreeMap<usize, u8>,
    dials: Vec<i8>,
    runes: Vec<usize>,
    playback: Option<Instant>,
}

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum GuildTab {
    #[default]
    Board,
    Member,
    News,
}

impl GuildUi {
    pub(super) fn reveal_contracts(&mut self) {
        self.tab = GuildTab::Member;
    }

    fn select_puzzle(&mut self, id: u64) {
        if self.puzzle != Some(id) {
            self.puzzle = Some(id);
            self.coins.clear();
            self.dials.clear();
            self.runes.clear();
            self.playback = None;
        }
    }
}
impl GameShell {
    pub(super) fn guild_view(&self, p: &Player, cx: &Context<Self>) -> Div {
        let mut sorted: Vec<_> = p.guilds.list.iter().collect();
        sorted.sort_by_key(|g| std::cmp::Reverse(p.guild_renown(g)));
        let selected = self
            .guild_ui
            .selected
            .as_ref()
            .and_then(|id| p.guild(id))
            .or_else(|| p.my_guild())
            .or_else(|| p.guilds.list.first());
        let tabs = [
            (GuildTab::Board, "guilds-board", "Guild board", true),
            (
                GuildTab::Member,
                "guilds-member",
                "My guild",
                p.my_guild().is_some() || p.guilds.trial.is_some(),
            ),
            (GuildTab::News, "guilds-news", "Guild news", true),
        ];
        let top=panel().child(row().child(icon("swords-emblem",GOLD,46.)).child(column()
            .child(heading("Guilds")).child(label("Join a guild through its entry trial, then earn reputation and marks from its contracts."))))
            .child(row().children(tabs.map(|(tab, id, text, enabled)| {
                    button(cx, id, text, enabled, self.guild_ui.tab == tab, move |ui, _, cx| {
                        ui.guild_ui.tab = tab;
                        cx.notify();
                    }).role(Role::Tab)
                }))
                .child(label(format!("{} guild marks",p.guilds.marks))));
        let body = if self.guild_ui.tab == GuildTab::News {
            guild_news(p)
        } else if self.guild_ui.tab == GuildTab::Member {
            if let Some(t) = &p.guilds.trial {
                let g = p.guild(&t.guild).expect("trial guild");
                let ready = t.solved && p.guild_progress(&t.task) >= t.task.target;
                column()
                    .child(heading(format!("Entry trial · {}", g.name())))
                    .child(task_progress(p, &t.task, cx))
                    .child(if t.solved {
                        panel().child(label("Enigma solved"))
                    } else {
                        self.puzzle_view(p, &t.puzzle, Holder::Trial, true, cx)
                    })
                    .child(
                        row()
                            .child(guild_button(
                                cx,
                                "guild-join",
                                "Finish trial and join",
                                ready,
                                Op::FinishTrial { id: t.puzzle.id },
                            ))
                            .child(confirm(
                                cx,
                                "guild-trial-abandon",
                                "Abandon trial",
                                true,
                                "Abandon this trial?",
                                "Your application fee is not refunded.".into(),
                                Op::AbandonTrial { id: t.puzzle.id },
                            )),
                    )
            } else if let Some(g) = p.my_guild() {
                self.guild_member(p, g, cx)
            } else {
                panel().child(label("You don't belong to a guild."))
            }
        } else {
            column().child(
                row()
                    .items_start()
                    .child(panel().w(px(310.)).child(heading("Renown table")).children(
                        sorted.iter().enumerate().map(|(i, g)| {
                            let id = g.id.clone();
                            button(
                                cx,
                                format!("guild-pick-{id}"),
                                format!("{}. {} · Tier {}", i + 1, g.name(), g.tier),
                                true,
                                selected.is_some_and(|s| s.id == id),
                                move |ui, _, cx| {
                                    ui.guild_ui.selected = Some(id.clone());
                                    cx.notify();
                                },
                            )
                        }),
                    ))
                    .children(selected.map(|g| self.guild_card(p, g, cx))),
            )
        };
        column().child(top).child(body)
    }
    fn guild_card(&self, p: &Player, g: &Guild, cx: &Context<Self>) -> Div {
        let status = p.guild_status(g);
        let tone = color(&g.color);
        let id = g.id.clone();
        let roster = p.guild_roster(g);
        panel()
            .flex_1()
            .min_w(px(252.))
            .child(
                row()
                    .child(icon(&g.emblem().icon, tone, 46.))
                    .child(heading(g.name())),
            )
            .child(label(g.motto.clone()))
            .child(label(format!(
                "Tier {} · {} renown · {} members",
                g.tier,
                p.guild_renown(g),
                roster.len()
            )))
            .child(label(if g.focus == "open" {
                "Open to every role".into()
            } else {
                g.roles.join(" · ")
            }))
            .child(heading("Requirements"))
            .children(p.guild_requirements(g).into_iter().map(|(what, n, ok)| {
                label(format!(
                    "{}: {what} {n}",
                    if ok { "Met" } else { "Required" }
                ))
            }))
            .child(label(format!(
                "{status} · Application fee: {} gold",
                g.fee()
            )))
            .child(if matches!(status, "Member" | "Entry trial in progress") {
                button(
                    cx,
                    "guild-open-member",
                    "Open my guild",
                    true,
                    false,
                    |ui, _, cx| {
                        ui.guild_ui.reveal_contracts();
                        cx.notify();
                    },
                )
            } else if p.can_rejoin(&g.id) {
                game_button(
                    cx,
                    "guild-rejoin",
                    "Rejoin as a veteran",
                    true,
                    false,
                    Command::Leadership {
                        order: LeadershipCommand::Rejoin { id },
                    },
                )
            } else {
                button(
                    cx,
                    "guild-apply",
                    "Apply",
                    status == "Open",
                    false,
                    move |ui, _, cx| {
                        ui.guild_ui.reveal_contracts();
                        ui.send(
                            Request::Game(Command::Guild {
                                order: Op::Apply { id: id.clone() },
                            }),
                            Pending::Stay,
                            cx,
                        );
                    },
                )
            })
            .child(heading("Members"))
            .child(
                div()
                    .id("guild-roster")
                    .max_h(px(280.))
                    .overflow_y_scroll()
                    .child(column().children(roster.into_iter().map(|m| {
                        label(format!(
                            "{} · {} · Level {} · {}{} · {} contribution",
                            m.name,
                            m.role,
                            m.level,
                            if m.leader {
                                "Leader"
                            } else {
                                &DATA.guilds.ranks[m.rank].name
                            },
                            if m.hero { " (you)" } else { "" },
                            m.contrib
                        ))
                    }))),
            )
    }
    fn guild_member(&self, p: &Player, g: &Guild, cx: &Context<Self>) -> Div {
        let rank = p.guild_rank(&g.id);
        let rep = p.guilds.rep.get(&g.id).copied().unwrap_or(0);
        let mark = guild_rewards(p);
        let period = DATA.guilds.contract_period;
        let card = panel()
            .child(
                row()
                    .child(icon(&g.emblem().icon, color(&g.color), 44.))
                    .child(heading(g.name())),
            )
            .child(label(format!(
                "{} · {rep} reputation · {} marks · {} ready",
                DATA.guilds.ranks[rank].name, p.guilds.marks, mark
            )))
            .children(DATA.guilds.ranks.get(rank + 1).map(|r| {
                column()
                    .gap_1()
                    .child(label(format!("{} / {} to {}", rep, r.rep, r.name)))
                    .child(meter(rep as f64 / r.rep as f64, GOLD))
            }))
            .child(label(format!(
                "Perk: {}",
                super::lodge_view::effects(&p.guild_perk(g))
            )))
            .children((!p.can_retire()).then(|| {
                confirm(
                cx,
                "guild-leave",
                "Leave guild",
                true,
                "Leave this guild?",
                "You lose this guild's reputation and must wait an hour before joining another."
                    .into(),
                Op::Leave { id: g.id.clone() },
            )
            }));
        let contracts = column()
            .child(
                row()
                    .justify_between()
                    .child(heading("Contracts"))
                    .child(label(format!(
                        "New offers in {}",
                        duration(period - p.calendar.at.rem_euclid(period))
                    ))),
            )
            .child(
                row()
                    .items_start()
                    .children(p.guilds.contracts.iter().map(|c| {
                        let progress = p.guild_progress(&c.task);
                        let card = panel()
                            .w(px(224.))
                            .child(
                                heading(task_title(&c.task))
                                    .id(("guild-contract-heading", c.id as usize)),
                            )
                            .child(label(format!("{progress:.0} / {:.0}", c.task.target)))
                            .child(meter(progress / c.task.target, GOLD))
                            .child(label(format!(
                                "{} marks · {} reputation · {} gold",
                                c.reward.marks, c.reward.rep, c.reward.gold
                            )))
                            .child(
                                row()
                                    .child(guild_button(
                                        cx,
                                        format!("guild-claim-{}", c.id),
                                        if c.claimed { "Claimed" } else { "Claim" },
                                        !c.claimed && progress >= c.task.target,
                                        Op::Claim { id: c.id },
                                    ))
                                    .child(guild_button(
                                        cx,
                                        format!("guild-swap-{}", c.id),
                                        "Swap · 3 marks",
                                        !c.claimed && p.guilds.marks >= DATA.guilds.swap_cost,
                                        Op::Swap { id: c.id },
                                    )),
                            );
                        self.point_at(
                            super::wayfinding::AnchorKind::Contract,
                            &c.id.to_string(),
                            card,
                        )
                    })),
            );
        let affair = if let Some(a) = &p.guilds.affair {
            let puzzle = &a.puzzle;
            let rule = puzzle.rule();
            let reward = p.affair_reward(a);
            panel()
                .child(
                    row()
                        .child(icon(&rule.icon, GOLD, 26.))
                        .child(heading(rule.name.clone())),
                )
                .child(label(format!("{} · {}", a.giver, a.role)))
                .child(label(rule.story.clone()))
                .child(label(format!(
                    "Reward: {} marks · {} reputation · {} gold",
                    reward.marks, reward.rep, reward.gold
                )))
                .child(if a.active {
                    let ready = p.affair_ready();
                    column()
                        .child(heading("Leads"))
                        .children(a.leads.iter().map(|lead| task_progress(p, lead, cx)))
                        .child(row().children(p.guild_hint_cost().map(|cost| {
                            guild_button(
                                cx,
                                "guild-hint",
                                format!("Ask for help · {cost} marks"),
                                p.guilds.marks >= cost,
                                Op::Hint { id: puzzle.id },
                            )
                        })))
                        .child(label(if ready {
                            "Every lead is followed. Settle the enigma."
                        } else {
                            "Follow the leads to reveal the rest of the enigma."
                        }))
                        .children(
                            ready.then(|| self.puzzle_view(p, puzzle, Holder::Affair, true, cx)),
                        )
                } else {
                    row()
                        .child(guild_button(
                            cx,
                            "guild-affair-accept",
                            "Take it on",
                            true,
                            Op::AcceptAffair { id: puzzle.id },
                        ))
                        .child(guild_button(
                            cx,
                            "guild-affair-decline",
                            "Not now",
                            true,
                            Op::DeclineAffair { id: puzzle.id },
                        ))
                })
        } else {
            panel().child(heading("Guild affairs")).child(label(format!(
                "Next affair in {}",
                duration(p.guilds.affair_at.unwrap_or(p.calendar.at) - p.calendar.at)
            )))
        };
        column()
            .child(card)
            .children(self.guild_leadership_view(p, g, cx))
            .children(p.hall().map(|hall| self.hall_view(p, hall, cx)))
            .child(contracts)
            .child(affair)
            .child(heading("Guild shop"))
            .child(
                row().items_start().children(
                    DATA.guilds
                        .shop
                        .iter()
                        .filter(|s| s.tier <= g.tier)
                        .map(|s| {
                            panel()
                                .w(px(204.))
                                .child(label(
                                    s.items
                                        .iter()
                                        .map(|(id, n)| format!("{n} × {}", DATA.label(id)))
                                        .collect::<Vec<_>>()
                                        .join(" · "),
                                ))
                                .child(label(format!(
                                    "{} · {} marks",
                                    DATA.guilds.ranks[s.rank].name, s.cost
                                )))
                                .child(guild_button(
                                    cx,
                                    format!("guild-buy-{}", s.id),
                                    "Buy",
                                    rank >= s.rank && p.guilds.marks >= s.cost,
                                    Op::Shop { id: s.id.clone() },
                                ))
                        }),
                ),
            )
    }
    pub(super) fn puzzle_view(
        &self,
        p: &Player,
        pz: &Puzzle,
        holder: Holder,
        ready: bool,
        cx: &Context<Self>,
    ) -> Div {
        let rule = pz.rule();
        let id = pz.id;
        let ui = &self.guild_ui;
        let same = ui.puzzle == Some(id);
        let wait = (pz.wait_until - p.calendar.at).max(0);
        let can_answer = ready && wait == 0;
        let answer = |value| Op::Answer {
            holder,
            id,
            answer: value,
        };
        let title = if holder == Holder::Trial {
            format!("Entry enigma · {}", rule.name)
        } else {
            rule.name.clone()
        };
        let content = match &pz.enigma {
            Enigma::Deduction {
                places,
                items,
                culprit,
                clues,
            } => {
                let ctx = &pz.context;
                let n = places.len();
                column()
                    .child(label(format!(
                        "The thief came from {} carrying {}.",
                        ctx.places[places[*culprit]], ctx.items[items[*culprit]]
                    )))
                    .children(clues.iter().chain(&pz.extra).map(|c| {
                        label(match *c {
                            Clue::Place {
                                suspect,
                                place,
                                yes,
                            } => format!(
                                "{} {} {}.",
                                ctx.suspects[suspect],
                                if yes { "was in" } else { "never went near" },
                                ctx.places[place]
                            ),
                            Clue::Item { suspect, item, yes } => format!(
                                "{} {} {}.",
                                ctx.suspects[suspect],
                                if yes { "had" } else { "did not have" },
                                ctx.items[item]
                            ),
                            Clue::Pair { place, item, yes } => format!(
                                "{} in {} carried {}.",
                                if yes { "Someone" } else { "Nobody" },
                                ctx.places[place],
                                ctx.items[item]
                            ),
                        })
                    }))
                    .children([&ctx.places, &ctx.items].into_iter().enumerate().map(
                        |(table, headers)| {
                            column()
                                .child(heading(if table == 0 {
                                    "Where"
                                } else {
                                    "What they carried"
                                }))
                                .children(ctx.suspects.iter().enumerate().map(|(s, who)| {
                                    row().child(label(who.clone())).children(
                                        headers.iter().enumerate().map(|(i, value)| {
                                            let key = table * n * n + s * n + i;
                                            let prior = pz.notes.get(&key).copied().unwrap_or(0);
                                            guild_button(
                                                cx,
                                                format!("deduction-{key}"),
                                                format!(
                                                    "{} {value}",
                                                    ["?", "×", "✓"][prior as usize]
                                                ),
                                                true,
                                                Op::Note {
                                                    holder,
                                                    id,
                                                    key,
                                                    value: (prior + 1) % 3,
                                                },
                                            )
                                        }),
                                    )
                                }))
                        },
                    ))
                    .child(
                        row().children(ctx.suspects.iter().enumerate().map(|(i, who)| {
                            guild_button(
                                cx,
                                format!("accuse-{i}"),
                                format!("Accuse {who}"),
                                can_answer,
                                answer(Answer::Index(i)),
                            )
                        })),
                    )
            }
            Enigma::Cipher {
                letter,
                word,
                dials,
            } => {
                let tuned = if same && ui.dials.len() == dials.len() {
                    ui.dials.clone()
                } else {
                    vec![0; dials.len()]
                };
                let decoded = tuned.iter().map(|x| -x).collect::<Vec<_>>();
                let field = &self.guild_words[match holder {
                    Holder::Trial => 0,
                    Holder::Affair => 1,
                    Holder::Challenge => 2,
                }];
                let typed = field.read(cx).text.trim().to_owned();
                column()
                    .child(label(
                        "Turn the letter dials and type the place mentioned in the letter.",
                    ))
                    .child(label(letter.clone()))
                    .child(label(dial_text(letter, &decoded)))
                    .children((pz.level == 0).then(|| {
                        label(format!(
                            "Each letter moved {} places along the alphabet.",
                            dials[0]
                        ))
                    }))
                    .children((pz.letters > 0).then(|| {
                        label(format!(
                            "The place begins with {}…",
                            word.chars().take(pz.letters).collect::<String>()
                        ))
                    }))
                    .child(row().children(tuned.iter().enumerate().map(|(i, &n)| {
                        let len = tuned.len();
                        row().children([-1, 1].into_iter().map(|dir| {
                            button(
                                cx,
                                format!("dial-{i}-{dir}"),
                                format!("Dial {} {dir:+} · {n}", i + 1),
                                true,
                                false,
                                move |ui, _, cx| {
                                    ui.guild_ui.select_puzzle(id);
                                    ui.guild_ui.dials.resize(len, 0);
                                    ui.guild_ui.dials[i] =
                                        (ui.guild_ui.dials[i] + dir).rem_euclid(26);
                                    cx.notify();
                                },
                            )
                        }))
                    })))
                    .child(field.clone())
                    .child(guild_button(
                        cx,
                        "guild-cipher-submit",
                        "That is the place",
                        can_answer && !typed.is_empty(),
                        answer(Answer::Word(typed)),
                    ))
            }
            Enigma::Beam {
                source,
                target,
                grid,
                ..
            } => {
                let (path, end) = trace(grid, *source);
                column()
                    .child(label(format!(
                        "Lens feeds row {} from the left. Crystal exit: {}.",
                        source + 1,
                        exit_label(*target, grid.len())
                    )))
                    .children(grid.iter().enumerate().map(|(r, line)| {
                        row().child(label(format!("{:02}", r + 1))).children(
                            line.iter().enumerate().map(|(c, &ch)| {
                                let key = r * grid.len() + c;
                                let lit = path.contains(&[r, c]);
                                if matches!(ch, '/' | '\\') {
                                    game_button(
                                        cx,
                                        format!("mirror-{r}-{c}"),
                                        format!("{}{ch}", if lit { "• " } else { "" }),
                                        ready && !pz.held.contains(&key),
                                        lit,
                                        Command::Guild {
                                            order: Op::Turn {
                                                holder,
                                                id,
                                                row: r,
                                                col: c,
                                                dir: 1,
                                            },
                                        },
                                    )
                                    .into_any_element()
                                } else {
                                    div()
                                        .w(px(36.))
                                        .child(label(if ch == '#' {
                                            "■"
                                        } else if lit {
                                            "•"
                                        } else {
                                            "·"
                                        }))
                                        .into_any_element()
                                }
                            }),
                        )
                    }))
                    .child(label(
                        end.map_or("The beam is blocked or looping.".into(), |loc| {
                            format!("Beam exits {}.", exit_label(loc, grid.len()))
                        }),
                    ))
                    .child(guild_button(
                        cx,
                        "guild-lens-submit",
                        "Light the lens",
                        can_answer,
                        answer(Answer::Arrange),
                    ))
            }
            Enigma::Astrolabe {
                rings,
                at,
                target,
                drag,
                turns,
            } => column()
                .child(label(format!(
                    "Turns: {turns}. Each ring also turns the next {drag}."
                )))
                .children(rings.iter().enumerate().map(|(i, r)| {
                    row()
                        .child(label(format!(
                            "Ring {} · {} → {}",
                            i + 1,
                            r[at[i]],
                            target[i]
                        )))
                        .child(guild_button(
                            cx,
                            format!("ring-back-{i}"),
                            "Turn left",
                            ready,
                            Op::Turn {
                                holder,
                                id,
                                row: i,
                                col: 0,
                                dir: -1,
                            },
                        ))
                        .child(guild_button(
                            cx,
                            format!("ring-next-{i}"),
                            "Turn right",
                            ready,
                            Op::Turn {
                                holder,
                                id,
                                row: i,
                                col: 0,
                                dir: 1,
                            },
                        ))
                }))
                .child(guild_button(
                    cx,
                    "guild-rings-submit",
                    "Set the astrolabe",
                    can_answer,
                    answer(Answer::Arrange),
                )),
            Enigma::Balance {
                coins,
                weighs,
                either,
                log,
                ..
            } => {
                let left = if same {
                    ui.coins
                        .iter()
                        .filter_map(|(&coin, &side)| (side == 1).then_some(coin))
                        .collect::<Vec<_>>()
                } else {
                    vec![]
                };
                let right = if same {
                    ui.coins
                        .iter()
                        .filter_map(|(&coin, &side)| (side == 2).then_some(coin))
                        .collect::<Vec<_>>()
                } else {
                    vec![]
                };
                column()
                    .child(label(format!(
                        "{coins} coins. The false coin is {}. Weighings remaining: {}.",
                        if *either {
                            "heavier or lighter"
                        } else {
                            "heavier"
                        },
                        weighs - log.len()
                    )))
                    .child(row().children((0..*coins).map(|i| {
                        button(
                            cx,
                            format!("weigh-coin-{i}"),
                            format!(
                                "Coin {} · {}",
                                i + 1,
                                if left.contains(&i) {
                                    "Left"
                                } else if right.contains(&i) {
                                    "Right"
                                } else {
                                    "Off"
                                }
                            ),
                            can_answer,
                            false,
                            move |ui, _, cx| {
                                ui.guild_ui.select_puzzle(id);
                                let side = ui.guild_ui.coins.entry(i).or_default();
                                *side = (*side + 1) % 3;
                                cx.notify();
                            },
                        )
                    })))
                    .child(guild_button(
                        cx,
                        "guild-weigh",
                        "Weigh",
                        can_answer
                            && !left.is_empty()
                            && left.len() == right.len()
                            && log.len() < *weighs,
                        Op::Weigh {
                            holder,
                            id,
                            left,
                            right,
                        },
                    ))
                    .children(log.iter().map(|w| {
                        label(format!(
                            "{} vs {} · {}",
                            coins_label(&w.left),
                            coins_label(&w.right),
                            match w.result {
                                -1 => "Left heavier",
                                1 => "Right heavier",
                                _ => "Balanced",
                            }
                        ))
                    }))
                    .child(row().children((0..*coins).map(|i| {
                        guild_button(
                            cx,
                            format!("guess-coin-{i}"),
                            format!("Accuse coin {}", i + 1),
                            can_answer,
                            answer(Answer::Index(i)),
                        )
                    })))
            }
            Enigma::Echo { runes, seq } => {
                let entered = if same { ui.runes.as_slice() } else { &[] };
                let shown = ui
                    .playback
                    .filter(|_| same)
                    .map(|start| start.elapsed().as_millis() / 850)
                    .filter(|&step| step < seq.len() as u128)
                    .map(|step| seq[step as usize]);
                column()
                    .child(label("Watch the runes, then repeat their order."))
                    .child(button(
                        cx,
                        "guild-runes-watch",
                        "Watch the sequence",
                        ready,
                        false,
                        move |ui, _, cx| {
                            ui.guild_ui.select_puzzle(id);
                            ui.guild_ui.runes.clear();
                            ui.guild_ui.playback = Some(Instant::now());
                            cx.notify();
                        },
                    ))
                    .child(row().children((0..*runes).map(|i| {
                        let max = seq.len();
                        button(
                            cx,
                            format!("guild-rune-{i}"),
                            format!("Rune {}", i + 1),
                            can_answer && shown.is_none() && entered.len() < max,
                            shown == Some(i),
                            move |ui, _, cx| {
                                ui.guild_ui.select_puzzle(id);
                                if ui.guild_ui.runes.len() < max {
                                    ui.guild_ui.runes.push(i);
                                }
                                cx.notify();
                            },
                        )
                    })))
                    .child(label(format!(
                        "Entered {}/{}: {}",
                        entered.len(),
                        seq.len(),
                        coins_label(entered)
                    )))
                    .child(
                        row()
                            .child(button(
                                cx,
                                "guild-runes-clear",
                                "Clear",
                                !entered.is_empty(),
                                false,
                                |ui, _, cx| {
                                    ui.guild_ui.runes.clear();
                                    cx.notify();
                                },
                            ))
                            .child(guild_button(
                                cx,
                                "guild-runes-submit",
                                "Repeat the rite",
                                can_answer && entered.len() == seq.len(),
                                answer(Answer::Runestones(entered.to_vec())),
                            )),
                    )
            }
        };
        panel().child(
            column()
                .id(("guild-enigma", id as usize))
                .child(
                    row()
                        .child(icon(&rule.icon, GOLD, 24.))
                        .child(heading(title)),
                )
                .child(label(rule.story.clone()))
                .children((wait > 0).then(|| label(format!("Try again in {}", duration(wait)))))
                .child(content),
        )
    }
}
fn guild_news(p: &Player) -> Div {
    let entries = &p.guilds.leadership.news;
    let guild_name = |id: &str| p.guild(id).map_or_else(|| id.to_owned(), Guild::name);
    column()
        .child(heading("Guild news").aria_label("Guild news"))
        .child(label(
            "Recent league deals and word of former guild leaders.",
        ))
        .children((entries.entries().next().is_none()).then(|| {
            label("No guild news yet.")
                .id("guild-news-empty")
                .role(Role::Status)
                .aria_label("No guild news yet.")
        }))
        .children(entries.entries().enumerate().map(|(i, entry)| {
            let (glyph, text) = match &entry.kind {
                GuildNewsKind::Deal { guild, renown } => (
                    "trophy",
                    format!(
                        "{} landed a league deal: +{renown} renown.",
                        guild_name(guild)
                    ),
                ),
                GuildNewsKind::FormerLeader {
                    guild,
                    name,
                    fate,
                    joined,
                } => {
                    let rumour = match fate.as_str() {
                        "rival" => "is preparing to challenge for the seat again".into(),
                        "mercenary" => "is looking for work as a mercenary".into(),
                        "defect" => joined.as_deref().map_or_else(
                            || "has joined another guild".into(),
                            |id| format!("has joined {}", guild_name(id)),
                        ),
                        _ => "has retired from guild life".into(),
                    };
                    (
                        "scroll-unfurled",
                        format!("{name}, formerly of {}, {rumour}.", guild_name(guild)),
                    )
                }
            };
            panel().child(
                row().child(icon(glyph, GOLD, 20.)).child(
                    column()
                        .gap_1()
                        .child(label(p.calendar.local_day(entry.at)))
                        .child(
                            label(text.clone())
                                .id(("guild-news-item", i))
                                .role(Role::Status)
                                .aria_label(text),
                        ),
                ),
            )
        }))
}

pub(super) fn task_progress(p: &Player, t: &Task, cx: &Context<GameShell>) -> Div {
    let progress = p.guild_progress(t);
    column()
        .gap_1()
        .child(
            row()
                .justify_between()
                .child(label(task_title(t)))
                .child(label(format!("{progress:.0} / {:.0}", t.target))),
        )
        .child(meter(progress / t.target, GOLD))
        .children(
            matches!(t.goal, Goal::Talk(_))
                .then(|| nav(cx, "guild-journal", "Open Journal", "/journal", false)),
        )
}
pub(super) fn task_title(t: &Task) -> String {
    match &t.goal {
        Goal::Kill(id) => format!(
            "Defeat {}",
            DATA.monster(id).map_or(id.as_str(), |m| &m.name)
        ),
        Goal::Kills => "Defeat creatures".into(),
        Goal::Elite => "Defeat elites".into(),
        Goal::Xp(id) => format!(
            "Earn {} XP",
            DATA.skill(id).map_or(id.as_str(), |s| &s.name)
        ),
        Goal::Dungeon => "Clear dungeons".into(),
        Goal::Slayer => "Complete Slayer tasks".into(),
        Goal::Item(id) => format!("Deliver {}", DATA.label(id)),
        Goal::Gold => "Pay gold".into(),
        Goal::Fest => "Earn festival points".into(),
        Goal::Talk(id) => format!("Talk to the {}", id.replace('_', " ")),
    }
}
fn guild_rewards(p: &Player) -> usize {
    p.guilds
        .contracts
        .iter()
        .filter(|c| !c.claimed && p.guild_progress(&c.task) >= c.task.target)
        .count()
}
fn coins_label(coins: &[usize]) -> String {
    coins
        .iter()
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}
fn exit_label([r, c]: [i32; 2], n: usize) -> String {
    if r < 0 {
        format!("above column {}", c + 1)
    } else if r >= n as i32 {
        format!("below column {}", c + 1)
    } else if c < 0 {
        format!("left of row {}", r + 1)
    } else {
        format!("right of row {}", r + 1)
    }
}
fn duration(ms: i64) -> String {
    let secs = ms.max(0).saturating_add(999) / 1000;
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}
fn guild_button(
    cx: &Context<GameShell>,
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    ready: bool,
    order: Op,
) -> Stateful<Div> {
    game_button(cx, id, title, ready, false, Command::Guild { order })
}
fn confirm(
    cx: &Context<GameShell>,
    id: &'static str,
    title: &'static str,
    ready: bool,
    head: &'static str,
    detail: String,
    order: Op,
) -> Stateful<Div> {
    button(cx, id, title, ready, false, move |ui, _, cx| {
        ui.confirm_town(
            head.into(),
            detail.clone(),
            Command::Guild {
                order: order.clone(),
            },
            cx,
        )
    })
}
