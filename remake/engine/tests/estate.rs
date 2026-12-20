use crabgame_engine::{
    Activity, Command, Draw, FightKind, Player, Profile,
    calendar::Calendar,
    catalog::DATA,
    estate::EstateCommand,
    pets::{Care, Egg, PetCommand},
    tavern::TavernCommand,
};

struct Constant(f64);
impl Draw for Constant {
    fn unit(&mut self) -> f64 {
        self.0
    }
}
fn hero() -> Player {
    let mut p = Player::new(Profile {
        name: "Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    p.calendar = Calendar {
        at: 1782043200000,
        ..Calendar::default()
    };
    p.created_at = p.calendar.at;
    p
}
fn pet(p: &mut Player, cmd: PetCommand) -> Result<(), String> {
    p.apply(Command::Pet { order: cmd }, &mut Constant(0.99))
}
fn estate(p: &mut Player, cmd: EstateCommand) -> Result<(), String> {
    p.apply(Command::Estate { order: cmd }, &mut Constant(0.99))
}

#[test]
fn egg_matches_browser_threshold_and_cannot_hatch_twice() {
    let mut p = hero();
    let laid = p.calendar.at - DATA.pets.hatch + 1;
    p.pets.eggs.push(Egg {
        pet: "beaver".into(),
        at: laid,
    });
    let hatch = || PetCommand::Hatch {
        pet: "beaver".into(),
        at: laid,
    };
    assert!(pet(&mut p, hatch()).is_err());
    assert_eq!(p.pets.eggs.len(), 1);
    p.calendar.at += 1;
    pet(&mut p, hatch()).unwrap();
    assert_eq!(p.pets.active.as_deref(), Some("beaver"));
    assert_eq!(p.pets.fullness("beaver", p.calendar.at), 60.);
    assert!(p.pets.eggs.is_empty());
    assert!(pet(&mut p, hatch()).is_err());
}

#[test]
fn fed_pet_gifts_stop_at_starvation_and_resting_fullness_does_not_decay() {
    let mut p = hero();
    p.pets.care.insert(
        "rock_golem".into(),
        Care {
            found_at: p.calendar.at,
            level: 1,
            xp: 0.,
            bond: 35.,
            full: 10.,
            at: p.calendar.at,
            pat_at: 0,
            nickname: String::new(),
            time: 0.,
        },
    );
    pet(
        &mut p,
        PetCommand::Switch {
            id: Some("rock_golem".into()),
        },
    )
    .unwrap();
    p.calendar.at += 3_600_000;
    p.advance(5., &mut Constant(0.));
    assert_eq!(p.pets.basket.len(), 1);
    assert!(p.pets.fullness("rock_golem", p.calendar.at) > 0.);
    p.calendar.at += 3_600_000;
    p.advance(5., &mut Constant(0.));
    assert_eq!(p.pets.basket.len(), 2); // a second gift was due before food ran out
    assert_eq!(p.pets.fullness("rock_golem", p.calendar.at), 0.);
    let qty = p.qty("shrimp");
    pet(
        &mut p,
        PetCommand::Feed {
            pet: "rock_golem".into(),
            item: "shrimp".into(),
        },
    )
    .unwrap();
    pet(&mut p, PetCommand::Switch { id: None }).unwrap();
    assert_eq!(p.qty("shrimp"), qty - 1);
    p.calendar.at += 3_600_000;
    p.advance(5., &mut Constant(0.));
    assert_eq!(p.pets.fullness("rock_golem", p.calendar.at), 20.);
    pet(&mut p, PetCommand::Collect).unwrap();
    assert!(p.pets.basket.is_empty());
    assert!(pet(&mut p, PetCommand::Collect).is_err());
}

#[test]
fn dice_can_lay_an_egg_and_idle_catch_up_keeps_the_original_bond_shortcut() {
    let mut p = hero();
    tavern_dice(&mut p);
    assert_eq!(p.pets.eggs[0].pet, "lucky_cat");
    let egg = p.pets.eggs[0].clone();
    p.calendar.at = egg.at + DATA.pets.hatch;
    pet(
        &mut p,
        PetCommand::Hatch {
            pet: egg.pet,
            at: egg.at,
        },
    )
    .unwrap();
    p.catch_up(7200., &mut Constant(0.99));
    assert_eq!(p.pets.care["lucky_cat"].time, 0.5);
    assert_eq!(p.pets.care["lucky_cat"].bond, 0.);
}

fn tavern_dice(p: &mut Player) {
    p.apply(
        Command::Tavern {
            order: TavernCommand::Dice { stake: 10 },
        },
        &mut Constant(0.),
    )
    .unwrap();
}

#[test]
fn home_expands_the_cap_and_collects_only_the_capped_stock_once() {
    let mut p = hero();
    p.gold = 10_000.;
    p.inventory.insert("maple_logs".into(), 10);
    p.inventory.insert("cowhide".into(), 10);
    assert_eq!(p.offline_seconds(), 28_800.);
    estate(
        &mut p,
        EstateCommand::Build {
            room: "bedroom".into(),
        },
    )
    .unwrap();
    assert_eq!(p.offline_seconds(), 36_000.);
    p.inventory.insert("steel_bar".into(), 5);
    estate(
        &mut p,
        EstateCommand::Build {
            room: "vault".into(),
        },
    )
    .unwrap();
    p.calendar.at += 48 * 3_600_000;
    assert_eq!(p.home_storage("vault").unwrap().qty, 528);
    let gold = p.gold;
    estate(
        &mut p,
        EstateCommand::Collect {
            room: Some("vault".into()),
        },
    )
    .unwrap();
    assert_eq!(p.gold, gold + 528.);
    assert!(
        estate(
            &mut p,
            EstateCommand::Collect {
                room: Some("vault".into())
            }
        )
        .is_err()
    );
}

#[test]
fn offering_and_consecration_separate_wall_time_from_elapsed_time() {
    let mut p = hero();
    p.gold = 10_000.;
    p.apply(
        Command::Visit {
            route: "/church".into(),
        },
        &mut Constant(0.99),
    )
    .unwrap();
    let church = p.estate.church.clone();
    let offering = church.offering.unwrap();
    p.inventory.insert(offering.item.clone(), offering.qty);
    estate(
        &mut p,
        EstateCommand::Give {
            day: church.day.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.estate.church.favour, offering.favour);
    assert!(estate(&mut p, EstateCommand::Give { day: church.day }).is_err());
    estate(
        &mut p,
        EstateCommand::Bless {
            id: "wisdom".into(),
        },
    )
    .unwrap();
    let full = p.blessing_duration();
    p.calendar.at += 60_000;
    assert_eq!(p.estate.blessings["wisdom"], full);
    p.advance(60., &mut Constant(0.99));
    assert_eq!(p.estate.blessings["wisdom"], full - 60.);
    p.inventory.insert("holy_water".into(), 1);
    estate(&mut p, EstateCommand::Consecrate).unwrap();
    assert_eq!(p.estate.blessings["wisdom"], full);
    assert_eq!(p.qty("holy_water"), 0);
}

#[test]
fn potion_and_prayer_are_separate_and_bones_drain_only_in_combat() {
    let mut p = hero();
    p.inventory.insert("bones".into(), 2);
    p.inventory.insert("attack_potion".into(), 1);
    estate(
        &mut p,
        EstateCommand::SelectPotion {
            id: Some("attack_potion".into()),
        },
    )
    .unwrap();
    estate(
        &mut p,
        EstateCommand::Prayer {
            id: Some("stone_skin".into()),
        },
    )
    .unwrap();
    p.advance(30., &mut Constant(0.99));
    assert_eq!((p.qty("bones"), p.qty("attack_potion")), (2, 1));
    p.apply(
        Command::StartCombat {
            kind: FightKind::Area,
            target: "chicken".into(),
        },
        &mut Constant(0.99),
    )
    .unwrap();
    p.advance(30., &mut Constant(0.99));
    assert_eq!((p.qty("bones"), p.qty("attack_potion")), (1, 0));
    assert_eq!(p.boosted("attack"), 8.);
    assert!(matches!(p.activity, Some(Activity::Combat(_))));
}
