use crabgame_engine::{
    Activity, Command, Draw, FightKind, Player, Profile,
    company::{CompanyCommand, MercAvailability},
};

struct Rolls;
impl Draw for Rolls {
    fn unit(&mut self) -> f64 {
        0.72
    }
}

fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Company fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    p.calendar.at = 1_782_216_000_000;
    p.gold = 100_000.;
    p
}

fn company(p: &mut Player, order: CompanyCommand) -> Result<(), String> {
    p.apply(Command::Company { order }, &mut Rolls)
}

fn hire(p: &mut Player, role: &str) {
    company(p, CompanyCommand::Hire { role: role.into() }).unwrap();
}

fn toggle(p: &mut Player, id: &str) -> Result<(), String> {
    company(p, CompanyCommand::ToggleParty { id: id.into() })
}

fn start(p: &mut Player, kind: FightKind, target: &str) {
    p.apply(
        Command::StartCombat {
            kind,
            target: target.into(),
        },
        &mut Rolls,
    )
    .unwrap();
}

fn deployed(p: &Player) -> Vec<&str> {
    let Some(Activity::Combat(fight)) = &p.activity else {
        panic!("expected fight")
    };
    p.fight_party(fight).map(|m| m.id.as_str()).collect()
}

#[test]
fn war_banner_capacity_governs_hire_recruit_and_selection() {
    let mut p = hero();
    hire(&mut p, "squire");
    hire(&mut p, "archer");
    hire(&mut p, "mage");
    assert_eq!(p.party_slots(), 2);
    assert_eq!(p.company.party, ["squire", "archer"]);
    assert!(toggle(&mut p, "mage").is_err());
    p.aether.count = 1;
    p.aether.upgrades.insert("war_banner".into(), 1);
    assert_eq!(p.party_slots(), 3);
    toggle(&mut p, "mage").unwrap();
    assert_eq!(p.company.party, ["squire", "archer", "mage"]);

    p.guilds.affairs_done = 9;
    assert!(!p.can_recruit("vela"));
    p.guilds.affairs_done = 10;
    assert!(p.can_recruit("vela"));
    toggle(&mut p, "mage").unwrap();
    let gold = p.gold;
    company(&mut p, CompanyCommand::Recruit { id: "vela".into() }).unwrap();
    assert_eq!(p.company.party, ["squire", "archer", "vela"]);
    assert_eq!(p.gold, gold);
    assert!(!p.can_recruit("vela"));
    toggle(&mut p, "vela").unwrap();
    hire(&mut p, "cleric");
    assert_eq!(p.company.party, ["squire", "archer", "cleric"]);
}

#[test]
fn wages_and_arena_roster_follow_deployment_not_current_selection() {
    let mut p = hero();
    hire(&mut p, "squire");
    hire(&mut p, "archer");
    p.company.members[1].hurt_until = p.calendar.at + 60_000;
    assert_eq!(p.party_wages(), 28);
    assert_eq!(p.selected_party().count(), 2);
    assert_eq!(p.party_ready().count(), 1);
    assert_eq!(
        p.merc_availability(&p.company.members[1]),
        MercAvailability::Recovering {
            milliseconds: 60_000
        }
    );

    let gold = p.gold;
    start(&mut p, FightKind::Area, "chicken");
    assert!(deployed(&p).is_empty());
    assert_eq!(p.gold, gold);
    start(&mut p, FightKind::Dungeon, "goblin_warren");
    assert_eq!(deployed(&p), ["squire"]);
    assert_eq!(p.gold, gold - 28.);
    toggle(&mut p, "squire").unwrap();
    assert_eq!(p.party_wages(), 0);
    assert_eq!(deployed(&p), ["squire"]);
}

#[test]
fn insufficient_wages_leave_the_party_behind_without_charging() {
    let mut p = hero();
    hire(&mut p, "squire");
    p.gold = 27.;
    start(&mut p, FightKind::Dungeon, "goblin_warren");
    assert!(deployed(&p).is_empty());
    assert_eq!(p.gold, 27.);
    assert!(p.notice.contains("The party stayed behind"));
}
