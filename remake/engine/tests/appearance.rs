use crabgame_engine::{
    Command, Draw, Player, Profile, aether::AetherCommand, appearance::Kind, calendar::Calendar,
    catalog::DATA, festivals::FestivalCommand,
};

struct Fixed;
impl Draw for Fixed {
    fn unit(&mut self) -> f64 {
        0.99
    }
}
fn equip(p: &mut Player, kind: Kind, id: Option<&str>) -> Result<(), String> {
    p.apply(
        Command::Appearance {
            kind,
            id: id.map(str::to_owned),
        },
        &mut Fixed,
    )
}
fn hero() -> Player {
    Player::new(Profile {
        name: "Rowan".into(),
        ..Default::default()
    })
    .unwrap()
}

#[test]
fn cosmetic_catalog_has_unique_entries_and_every_festival_offer_is_wearable() {
    for kind in Kind::ALL {
        let entries = kind.options();
        let ids = entries
            .iter()
            .map(|c| c.id.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), entries.len(), "{kind:?}");
        for c in entries {
            assert!(!c.label().is_empty());
            if let Some(ach) = &c.ach {
                assert!(
                    DATA.achievements.iter().any(|a| &a.id == ach),
                    "missing achievement {ach}"
                );
            }
        }
    }
    for season in &DATA.festivals.seasons {
        for shelf in &season.shop {
            if let Some(kind) = Kind::from_key(&shelf.kind) {
                assert_eq!(
                    kind.find(&shelf.r#ref).unwrap().festival.as_deref(),
                    Some(season.id.as_str())
                );
            }
        }
    }
}

#[test]
fn server_rejects_unknown_locked_and_wrong_kind_cosmetics() {
    let mut p = hero();
    assert_eq!(p.titled_name(), "Rowan");
    assert!(equip(&mut p, Kind::Avatar, Some("made-up-art")).is_err());
    assert!(equip(&mut p, Kind::Avatar, Some("apprentice")).is_err());
    assert!(equip(&mut p, Kind::Title, Some("dragonslayer")).is_err());
    assert!(equip(&mut p, Kind::Tint, Some("#123457")).is_err());
    equip(&mut p, Kind::Title, Some("apprentice")).unwrap();
    assert_eq!(p.titled_name(), "Rowan, the Apprentice");
    p.story.achievements.insert("boss_ancient_dragon".into(), 1);
    equip(&mut p, Kind::Title, Some("dragonslayer")).unwrap();
    assert_eq!(p.titled_name(), "Rowan, Dragonslayer");
    assert!(equip(&mut p, Kind::Title, Some("blood_moon")).is_err());
    p.omens.seen.insert("blood_moon".into(), 1);
    equip(&mut p, Kind::Title, Some("blood_moon")).unwrap();
    assert_eq!(p.titled_name(), "Rowan of the Blood Moon");
    equip(&mut p, Kind::Title, None).unwrap();
    assert_eq!(p.titled_name(), "Rowan");
}

#[test]
fn festival_unlock_purchase_equip_and_rebirth_are_independent_steps() {
    let mut p = hero();
    p.calendar = Calendar::at(1_782_216_000_000, 0); // 2026-06-23
    p.advance(0.1, &mut Fixed);
    p.festivals.tokens = 1250;
    let key = p.festivals.key.clone();
    assert_eq!(key, "summer-2026");
    for (kind, id) in [
        (Kind::Title, "midsummer_fire"),
        (Kind::Avatar, "flame"),
        (Kind::Tint, "#f2b233"),
    ] {
        assert!(equip(&mut p, kind, Some(id)).is_err());
        let cmd = Command::Festival {
            order: FestivalCommand::Shop {
                key: key.clone(),
                id: kind.key().into(),
            },
        };
        let before = p.equipped_cosmetic(kind).map(str::to_owned);
        p.apply(cmd.clone(), &mut Fixed).unwrap();
        assert_eq!(p.equipped_cosmetic(kind), before.as_deref());
        assert!(p.apply(cmd, &mut Fixed).is_err());
        equip(&mut p, kind, Some(id)).unwrap();
    }
    assert_eq!(p.festivals.tokens, 0);
    assert_eq!(p.portrait(), ("flame", "#f2b233"));
    // Creation still rejects an earned portrait on a new slot.
    assert!(
        Player::new(Profile {
            name: "Rowan".into(),
            avatar: "flame".into(),
            ..Default::default()
        })
        .is_err()
    );
    p.calendar = Calendar::at(1_785_585_600_000, 0); // Outside the summer window.
    p.advance(0.1, &mut Fixed);
    assert!(p.festival().is_none());
    let mut p: Player = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    for s in &DATA.skills {
        p.skill_xp.insert(s.id.clone(), DATA.xp[40]);
    }
    p.apply(
        Command::Aether {
            order: AetherCommand::Ascend {
                count: 0,
                race: "human".into(),
                trial: None,
            },
        },
        &mut Fixed,
    )
    .unwrap();
    assert_eq!(p.portrait(), ("flame", "#f2b233"));
    assert_eq!(p.equipped_cosmetic(Kind::Title), Some("midsummer_fire"));
    equip(&mut p, Kind::Avatar, None).unwrap();
    assert_eq!(p.portrait().0, "barbarian");
}
