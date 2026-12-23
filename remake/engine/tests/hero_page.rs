use crabgame_engine::{Command, Draw, Player, Profile};

struct FixedDraw;
impl Draw for FixedDraw {
    fn unit(&mut self) -> f64 {
        0.99
    }
}

#[test]
fn hero_spends_and_refunds_real_points_at_the_browser_price() {
    let mut p = Player::new(Profile {
        name: "Progress Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    p.hero_xp = 1_500.;
    p.gold = 2_001.;
    let apply = |p: &mut Player, command| p.apply(command, &mut FixedDraw);
    let before = p.attribute("vit");
    let total_talents = p.talent_points();
    assert_eq!(p.hero_level(), 4);
    assert_eq!(p.attribute_points(), 9);
    apply(
        &mut p,
        Command::Allocate {
            id: "vit".into(),
            points: 5,
        },
    )
    .unwrap();
    assert_eq!(p.attribute("vit"), before + 5.);
    assert_eq!(p.attribute_points(), 4);
    assert!(
        apply(
            &mut p,
            Command::Allocate {
                id: "vit".into(),
                points: 5
            }
        )
        .is_err()
    );
    apply(
        &mut p,
        Command::LearnTalent {
            id: "diligent".into(),
        },
    )
    .unwrap();
    assert_eq!(p.talent_points(), total_talents - 1);

    p.hp = p.max_hp();
    assert!(
        apply(
            &mut p,
            Command::RespecHero {
                expected_cost: 1_500
            }
        )
        .is_err()
    );
    assert_eq!(p.gold, 2_001.);
    p.gold = 1_999.;
    assert!(
        apply(
            &mut p,
            Command::RespecHero {
                expected_cost: 2_000
            }
        )
        .is_err()
    );
    assert_eq!(p.attribute_points(), 4);
    p.gold = 2_001.;
    apply(
        &mut p,
        Command::RespecHero {
            expected_cost: 2_000,
        },
    )
    .unwrap();
    assert_eq!(p.gold, 1.);
    assert_eq!(p.hero_xp, 1_500.);
    assert_eq!(p.attribute("vit"), before);
    assert_eq!(p.attribute_points(), 9);
    assert_eq!(p.talent_points(), total_talents);
    assert_eq!(p.hp, p.max_hp());
}

#[test]
fn only_a_matching_unequip_review_may_stop_tool_work_and_return_the_tool() {
    let mut p = Player::new(Profile {
        name: "Equipment Fixture".into(),
        ..Profile::default()
    })
    .unwrap();
    let pick = p.tools["pickaxe"].clone();
    let expect_qty = p.qty(&pick) + 1;
    let apply = |p: &mut Player, command| p.apply(command, &mut FixedDraw);
    apply(
        &mut p,
        Command::StartSkill {
            skill: "mining".into(),
            action: "copper_ore".into(),
        },
    )
    .unwrap();
    let review = |expected| Command::UnequipReviewed {
        slot: "pickaxe".into(),
        tool: true,
        expected,
    };
    assert_eq!(p.action_using_tool("pickaxe").unwrap().id, "copper_ore");
    assert!(apply(&mut p, review("not-the-worn-pickaxe".into())).is_err());
    assert!(p.activity.is_some());
    apply(&mut p, review(pick.clone())).unwrap();
    assert!(p.activity.is_none());
    assert!(!p.tools.contains_key("pickaxe"));
    assert_eq!(p.qty(&pick), expect_qty);
    assert!(apply(&mut p, review(pick.clone())).is_err());
    assert_eq!(p.qty(&pick), expect_qty);
}
