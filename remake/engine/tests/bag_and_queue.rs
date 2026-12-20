use crabgame_engine::{
    Activity, Command, Draw, Player, Profile, catalog::DATA, estate::EstateCommand,
};

struct Fixed;
impl Draw for Fixed {
    fn unit(&mut self) -> f64 {
        0.5
    }
}

fn hero() -> Player {
    Player::new(Profile {
        name: "Rowan".into(),
        ..Profile::default()
    })
    .unwrap()
}

#[test]
fn gear_preview_is_read_only_and_conflicting_slots_require_current_confirmation() {
    let mut p = hero();
    assert!(!p.can_equip("bow"));
    let current = p.combat_estimate();
    let unowned = p.estimate_with_gear("bow").unwrap();
    // Browser setupCharacter(), combatProfile(), and withGear("bow"), with
    // the sky's modifiers cleared to match the native default test calendar.
    assert_eq!((current.power, unowned.power), (41., 35.));
    assert!((current.dps - 0.2778646515807035).abs() < 1e-10);
    assert!((unowned.taken_per_sec - 0.2591303875130073).abs() < 1e-10);
    assert!(unowned.max_hit > 0. && unowned.taken_per_sec > current.taken_per_sec);
    assert_eq!(p.equipment["shield"], "bronze_shield");
    assert_eq!(p.equipment["weapon"], "bronze_sword");
    assert_eq!(p.qty("bow"), 0);

    p.inventory.insert("bow".into(), 1);
    assert_eq!(p.gear_conflict("bow"), Some("bronze_shield"));
    assert!(
        p.apply(
            Command::EquipFromBag {
                item: "bow".into(),
                displaced: None
            },
            &mut Fixed
        )
        .is_err()
    );
    assert_eq!((p.qty("bow"), p.qty("bronze_shield")), (1, 0));
    p.apply(
        Command::EquipFromBag {
            item: "bow".into(),
            displaced: Some("bronze_shield".into()),
        },
        &mut Fixed,
    )
    .unwrap();
    assert_eq!(
        (p.qty("bow"), p.qty("bronze_shield"), p.qty("bronze_sword")),
        (0, 1, 1)
    );
    assert_eq!(p.gear_conflict("bronze_shield"), Some("bow"));
    p.apply(
        Command::SetStance {
            id: "ranged".into(),
        },
        &mut Fixed,
    )
    .unwrap();
    assert_eq!(unowned.power, p.combat_estimate().power);
    p.apply(
        Command::EquipFromBag {
            item: "bronze_shield".into(),
            displaced: Some("bow".into()),
        },
        &mut Fixed,
    )
    .unwrap();
    assert_eq!(p.qty("bow"), 1);
    assert!(!p.equipment.contains_key("weapon"));
}

#[test]
fn using_or_selling_the_last_selected_potion_clears_the_bag_selector() {
    let mut p = hero();
    let potion = "attack_potion";
    p.inventory.insert(potion.into(), 2);
    p.apply(
        Command::Estate {
            order: EstateCommand::SelectPotion {
                id: Some(potion.into()),
            },
        },
        &mut Fixed,
    )
    .unwrap();
    p.apply(
        Command::Estate {
            order: EstateCommand::DrinkPotion { id: potion.into() },
        },
        &mut Fixed,
    )
    .unwrap();
    assert_eq!(p.estate.selected_potion.as_deref(), Some(potion));
    p.apply(
        Command::Sell {
            item: potion.into(),
            quantity: 2,
        },
        &mut Fixed,
    )
    .unwrap();
    assert_eq!(p.qty(potion), 0);
    assert!(p.estate.selected_potion.is_none());
    assert_eq!(p.estate.potion.as_ref().unwrap().id, potion);
}

#[test]
fn stale_queue_edit_cannot_touch_a_promoted_batch_and_clear_keeps_active_work() {
    let mut p = hero();
    for (action, count) in [("copper_ore", 3), ("tin_ore", 12), ("copper_ore", 20)] {
        p.apply(
            Command::Enqueue {
                skill: "mining".into(),
                action: action.into(),
                count,
            },
            &mut Fixed,
        )
        .unwrap();
    }
    let first = p.queue[0].clone();
    let second = p.queue[1].clone();
    p.apply(
        Command::EditQueued {
            index: 0,
            expected: first.clone(),
            swap_with: Some((1, second.clone())),
        },
        &mut Fixed,
    )
    .unwrap();
    assert_eq!(p.queue[0], second);
    assert!(
        p.apply(
            Command::EditQueued {
                index: 0,
                expected: first,
                swap_with: None
            },
            &mut Fixed
        )
        .is_err()
    );
    let duration = p.action_time(DATA.action("mining", "copper_ore").unwrap());
    p.advance(duration * 3. + 0.01, &mut Fixed);
    assert!(
        matches!(&p.activity, Some(Activity::Skill(a)) if a.action == "copper_ore" && a.limit == Some(20))
    );
    assert!(
        p.apply(
            Command::EditQueued {
                index: 0,
                expected: second,
                swap_with: None
            },
            &mut Fixed,
        )
        .is_err()
    );
    assert_eq!(p.queue[0].action, "tin_ore");
    p.apply(Command::ClearQueue, &mut Fixed).unwrap();
    assert!(p.queue.is_empty());
    assert!(
        matches!(&p.activity, Some(Activity::Skill(a)) if a.action == "copper_ore" && a.limit == Some(20))
    );
}

#[test]
fn inventory_catalog_keeps_display_categories_and_recipe_sources_consistent() {
    for (id, cat) in &DATA.item_categories {
        assert!(
            DATA.bag_groups
                .iter()
                .flat_map(|g| &g.categories)
                .any(|c| &c.id == cat),
            "{id}: {cat}"
        );
    }
    for (item, sources) in &DATA.item_sources {
        for s in sources {
            if let Some(id) = &s.action {
                let a = DATA
                    .action(&s.skill.as_ref().unwrap().id, id)
                    .expect("source action exists");
                assert!(
                    a.out.contains_key(item)
                        || a.catch.as_ref().is_some_and(|c| c.contains_key(item))
                        || a.extra.iter().any(|d| &d.item == item)
                );
                assert!(!a.section.starts_with("groups."));
                assert!(
                    !a.material
                        .as_ref()
                        .is_some_and(|name| name.starts_with("mats."))
                );
            }
        }
    }
}

#[test]
fn stopped_work_does_not_consume_the_waiting_queue_until_explicitly_resumed() {
    let mut p = hero();
    for (action, count) in [("copper_ore", 5), ("tin_ore", 8)] {
        p.apply(
            Command::Enqueue {
                skill: "mining".into(),
                action: action.into(),
                count,
            },
            &mut Fixed,
        )
        .unwrap();
    }
    assert!(p.apply(Command::ResumeQueue, &mut Fixed).is_err());
    assert_eq!(p.queue.len(), 1);
    p.apply(Command::Stop, &mut Fixed).unwrap();
    assert!(p.activity.is_none());
    assert_eq!(p.queue[0].action, "tin_ore");
    p.apply(Command::ResumeQueue, &mut Fixed).unwrap();
    assert!(
        matches!(&p.activity, Some(Activity::Skill(a)) if a.action == "tin_ore" && a.limit == Some(8))
    );
    assert!(p.queue.is_empty());
}
