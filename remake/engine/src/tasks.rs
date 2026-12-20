use crate::{
    Draw, Player,
    calendar::Seeded,
    catalog::{DATA, Stock},
    get,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tasks {
    pub day: String,
    pub week: String,
    pub daily: Vec<Task>,
    pub weekly: Vec<Task>,
    pub streak: u64,
    pub best_streak: u64,
    pub last_done: String,
    pub claimed: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub kind: String,
    pub skill: Option<String>,
    pub target: f64,
    pub base: f64,
    pub claimed: bool,
}
pub struct Reward {
    pub gold: f64,
    pub tokens: u64,
    pub items: Stock,
}
const DAY_MS: i64 = 86_400_000;
const WEEK_MULT: f64 = 6.;
const XP_SKILLS: [&str; 12] = [
    "mining",
    "woodcutting",
    "fishing",
    "smithing",
    "cooking",
    "firemaking",
    "fletching",
    "crafting",
    "herblore",
    "runecrafting",
    "agility",
    "thieving",
];

impl Player {
    pub(crate) fn rebase_tasks(&mut self, previous: &Player) {
        for weekly in [false, true] {
            let old = if weekly {
                &previous.tasks.weekly
            } else {
                &previous.tasks.daily
            };
            for (index, task) in old.iter().enumerate() {
                let base = self.task_counter(task) - previous.task_progress(task);
                if weekly {
                    self.tasks.weekly[index].base = base;
                } else {
                    self.tasks.daily[index].base = base;
                }
            }
        }
    }
    fn task_counter(&self, task: &Task) -> f64 {
        (match task.kind.as_str() {
            "xp" => return task.skill.as_deref().map_or(0., |s| get(&self.skill_xp, s)),
            "actions" => self.stats.actions,
            "kills" => self.stats.kills,
            "gold" => self.stats.earned,
            "harvest" => self.stats.harvests,
            "dungeon" => self.stats.dungeons,
            "orders" => self.stats.orders,
            "slayer" => self.slayer.completed,
            "fish" => self.stats.fish,
            "elites" => self.stats.elites,
            "patrons" => self.stats.patrons,
            "bountiful" => self.stats.bountiful,
            "heists" => self.thief.done.values().sum(),
            "contracts" => self.guilds.contracts_done,
            _ => 0,
        }) as f64
    }
    fn task_target(&self, t: &Task) -> f64 {
        match t.kind.as_str() {
            "xp" => {
                let lvl = self.level(t.skill.as_deref().expect("XP task skill")) as usize;
                (0.5 * (DATA.xp[(lvl + 1).min(99)] - DATA.xp[lvl.min(98)]))
                    .round()
                    .max(400.)
            }
            "actions" => 300.,
            "kills" => f64::from(60 + self.combat_level().min(140)),
            "gold" => f64::from(1000 + self.hero_level() * 400),
            "harvest" => 12.,
            "dungeon" => 3.,
            "orders" | "slayer" | "elites" => 2.,
            "fish" => f64::from(60 + self.level("fishing")),
            "patrons" => 3.,
            "bountiful" => 1.,
            "heists" => 1.,
            "contracts" => 2.,
            _ => 0.,
        }
    }
    fn make_tasks(&self, key: &str, weekly: bool) -> Vec<Task> {
        let mut rng = Seeded::new(&format!(
            "{}{key}{}",
            if weekly { "weekly" } else { "daily" },
            self.created_at
        ));
        let mut kinds = vec![
            "xp", "xp", "actions", "kills", "gold", "harvest", "dungeon", "orders",
        ];
        if self.level("slayer") >= 5 {
            kinds.push("slayer");
        }
        if self.level("fishing") >= 5 {
            kinds.push("fish");
        }
        if self.combat_level() >= 20 {
            kinds.push("elites");
        }
        if self.bar_menu().next().is_some() {
            kinds.push("patrons");
        }
        if self.my_guild().is_some() {
            kinds.push("contracts");
        }
        if self.level("farming") >= 10 {
            kinds.push("bountiful");
        }
        if self.level("thieving") >= 20 && self.tool_tier("lockpick") >= 2 {
            kinds.push("heists");
        }
        let mut skills = XP_SKILLS.to_vec();
        (0..3)
            .map(|_| {
                let kind = kinds.remove(rng.integer([0, kinds.len() as u64 - 1]) as usize);
                let mut task = Task {
                    kind: kind.into(),
                    skill: (kind == "xp").then(|| {
                        skills
                            .remove(rng.integer([0, skills.len() as u64 - 1]) as usize)
                            .to_owned()
                    }),
                    target: 0.,
                    base: 0.,
                    claimed: false,
                };
                task.target =
                    (self.task_target(&task) * if weekly { WEEK_MULT } else { 1. }).round();
                task.base = self.task_counter(&task);
                task
            })
            .collect()
    }
    pub(crate) fn ensure_tasks(&mut self) {
        if self.calendar.at == 0 {
            return;
        }
        let today = self.calendar.day_key();
        if self.tasks.day != today {
            self.tasks.daily = self.make_tasks(&today, false);
            self.tasks.day = today;
        }
        let week = self.calendar.monday_key();
        if self.tasks.week != week {
            self.tasks.weekly = self.make_tasks(&week, true);
            self.tasks.week = week;
        }
    }
    pub fn daily_streak(&self) -> u64 {
        let last = &self.tasks.last_done;
        if *last == self.calendar.day_key()
            || *last == self.calendar.local_day(self.calendar.at - DAY_MS)
        {
            self.tasks.streak
        } else {
            0
        }
    }
    pub fn task_progress(&self, task: &Task) -> f64 {
        (self.task_counter(task) - task.base).clamp(0., task.target)
    }
    pub fn task_reward(&self, weekly: bool) -> Reward {
        Reward {
            gold: ((300. + f64::from(self.hero_level()) * 150.)
                * if weekly { WEEK_MULT } else { 1. }
                * (1. + self.daily_streak().min(10) as f64 * 0.1))
                .round(),
            tokens: if weekly { 4 } else { 1 },
            items: if weekly {
                Stock::from([("gem_chest".into(), 1)])
            } else {
                Stock::new()
            },
        }
    }
    pub(crate) fn claim_task(
        &mut self,
        weekly: bool,
        index: usize,
        key: &str,
    ) -> Result<(), String> {
        self.ensure_tasks();
        let (expected, tasks) = if weekly {
            (&self.tasks.week, &self.tasks.weekly)
        } else {
            (&self.tasks.day, &self.tasks.daily)
        };
        if expected != key
            || tasks
                .get(index)
                .is_none_or(|t| t.claimed || self.task_progress(t) < t.target)
        {
            return Err("That task isn't ready to claim.".into());
        }
        let r = self.task_reward(weekly);
        if weekly {
            self.tasks.weekly[index].claimed = true;
        } else {
            self.tasks.daily[index].claimed = true;
        }
        self.tasks.claimed += 1;
        self.add_gold(r.gold);
        self.tavern.tokens += r.tokens;
        self.festival_tokens(DATA.festivals.tokens.task);
        for (id, n) in r.items {
            self.add_item(&id, n);
        }
        if !weekly
            && self.tasks.daily.iter().all(|t| t.claimed)
            && self.tasks.last_done != self.tasks.day
        {
            self.tasks.streak = self.daily_streak() + 1;
            self.tasks.best_streak = self.tasks.best_streak.max(self.tasks.streak);
            self.tasks.last_done.clone_from(&self.tasks.day);
            self.add_item("coin_pouch", 1 + self.tasks.streak / 3);
            if self.tasks.streak % 7 == 0 {
                self.add_item("gem_chest", 1);
            }
        }
        self.notice = format!(
            "Task claimed: {:.0} gold and {} tavern token{}.",
            r.gold,
            r.tokens,
            if r.tokens == 1 { "" } else { "s" }
        );
        Ok(())
    }
}
