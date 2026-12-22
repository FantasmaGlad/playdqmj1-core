use playdqmj1_sim::FighterSpec;

use crate::fixture::{Scene, attack, cast, defend, fighter, give};

pub fn battle() -> Scene {
    let reflecting = FighterSpec {
        max_hp: 260,
        resistances: core::array::from_fn(|element| if element == 1 { 6 } else { 1 }),
        ..fighter(&[1, 9, 40, 112])
    };
    let foe = FighterSpec {
        max_hp: 260,
        ..fighter(&[9, 44, 61, 72])
    };
    let hero = FighterSpec {
        attack: 260,
        ..fighter(&[9, 40, 72, 84])
    };
    let frail = FighterSpec {
        max_hp: 90,
        ..fighter(&[1, 48, 66])
    };
    Scene::new(
        "golden",
        (12_345, 0x6789_ABCD),
        [vec![hero, frail, hero], vec![reflecting, foe, foe]],
    )
    .seeded(0x9E37_79B1)
    .stock(0, 1, 2)
    .stock(1, 4, 1)
    .turn(&[
        cast(0, 9, 4),
        cast(1, 48, 1),
        attack(2, 5),
        attack(4, 1),
        cast(5, 72, 0),
        attack(6, 1),
    ])
    .turn(&[
        cast(0, 72, 4),
        cast(2, 40, 1),
        cast(4, 112, 2),
        cast(5, 61, 0),
        cast(6, 44, 6),
        give(3, 1, 2),
        give(7, 4, 4),
    ])
    .turn(&[
        attack(0, 5),
        cast(1, 66, 1),
        cast(2, 9, 5),
        defend(4),
        cast(5, 9, 0),
        attack(6, 2),
    ])
    .turn(&[
        cast(0, 40, 2),
        cast(1, 1, 5),
        cast(4, 1, 1),
        attack(5, 0),
        attack(6, 1),
    ])
}
