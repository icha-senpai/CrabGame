use crabgame_engine::{Command, Draw, Player, Profile, aether::AetherCommand, catalog::DATA};
use serde_json::{Value, json};

struct Quiet;
impl Draw for Quiet {
    fn unit(&mut self) -> f64 {
        0.99
    }
}

fn aether(hero: &mut Player, order: AetherCommand) -> Result<(), String> {
    hero.apply(Command::Aether { order }, &mut Quiet)
}

fn select(hero: &mut Player, slot: usize, item: Option<&str>) -> Result<(), String> {
    aether(
        hero,
        AetherCommand::Memento {
            slot,
            item: item.map(str::to_owned),
        },
    )
}

#[test]
fn mementos_and_equipped_mythic_tools_match_the_browser_rebirth() {
    let baseline: Value =
        serde_json::from_str(include_str!("../../../docs/parity/baselines/behavior.json")).unwrap();
    let expected = &baseline["results"]["progress.rebirth-keeps-mementos-and-mythics"];
    let mut hero = Player::new(Profile {
        name: "Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    hero.aether.count = 50;
    for id in [
        "attack",
        "strength",
        "defense",
        "hitpoints",
        "mining",
        "woodcutting",
    ] {
        hero.skill_xp.insert(id.into(), DATA.xp[99]);
    }
    hero.inventory.extend([
        ("iron_bar".into(), 1500),
        ("bronze_helm".into(), 1),
        ("worldheart_pickaxe".into(), 2),
        ("evergreen_axe".into(), 1),
    ]);

    for (slot, item) in ["iron_bar", "iron_bar", "worldheart_pickaxe", "bronze_helm"]
        .into_iter()
        .enumerate()
    {
        select(&mut hero, slot, Some(item)).unwrap();
    }
    assert!(select(&mut hero, 4, Some("iron_bar")).is_err());
    assert!(select(&mut hero, 0, Some("unknown")).is_err());
    assert_eq!(
        json!(hero.aether.mementos.values().collect::<Vec<_>>()),
        expected["planned"]["slots"]
    );
    for id in ["bronze_helm", "worldheart_pickaxe", "evergreen_axe"] {
        hero.apply(Command::Equip { item: id.into() }, &mut Quiet)
            .unwrap();
    }
    let carry: Vec<_> = hero
        .memento_carry()
        .map(|(item, quantity)| json!({ "item": item, "n": quantity }))
        .collect();
    assert_eq!(json!(carry), expected["planned"]["carry"]);

    let shards = hero.shards_for_ascension();
    aether(
        &mut hero,
        AetherCommand::AscendReviewed {
            count: 50,
            race: "human".into(),
            trial: None,
            shards,
        },
    )
    .unwrap();
    let loaded: Player = serde_json::from_value(serde_json::to_value(hero).unwrap()).unwrap();
    assert_eq!(
        json!({
            "count": loaded.aether.count,
            "iron": loaded.qty("iron_bar"),
            "helm": loaded.qty("bronze_helm"),
            "pickaxe": loaded.qty("worldheart_pickaxe"),
            "axe": loaded.qty("evergreen_axe"),
            "pickaxeLocked": loaded.locked.contains("worldheart_pickaxe"),
            "axeLocked": loaded.locked.contains("evergreen_axe"),
            "activePickaxe": loaded.tools["pickaxe"],
            "activeAxe": loaded.tools["axe"],
        }),
        expected["returned"],
    );
}

#[test]
fn an_empty_selection_yields_nothing_without_erasing_other_slots() {
    let mut hero = Player::new(Profile {
        name: "Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    hero.aether.count = 8;
    hero.inventory.insert("iron_bar".into(), 7);
    select(&mut hero, 0, Some("iron_bar")).unwrap();
    select(&mut hero, 1, Some("iron_bar")).unwrap();
    select(&mut hero, 1, None).unwrap();
    assert_eq!(hero.memento_carry().collect::<Vec<_>>(), [("iron_bar", 7)]);
    hero.inventory.shift_remove("iron_bar");
    assert!(hero.memento_carry().next().is_none());
    assert_eq!(hero.aether.mementos[&0], "iron_bar");
}
