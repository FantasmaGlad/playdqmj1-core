use playdqmj1_sim::{ActionKind, FighterSpec, Traits};

use super::ailments::duel;
use crate::fixture::{Scene, attack, cast, defend, fighter, order};

pub fn all() -> Vec<Scene> {
    vec![
        guard(),
        bulwark(),
        counter(),
        mirror(),
        mirrored_ailments(),
        mirrored_boons(),
        shroud(),
        ward(),
        barrier(),
        headwind(),
        interception(),
        interception_until_the_fall(),
        conditions_until_the_fall(),
        reflecting_tier(),
        absorbing_tier(),
        reflected_group(),
        critical_ward(),
        regeneration(),
        recoveries(),
        memory(),
        preparations(),
    ]
}

fn tier(tier: u8) -> FighterSpec {
    FighterSpec {
        resistances: [tier; 28],
        ..fighter(&[1, 9, 84])
    }
}

pub fn guard() -> Scene {
    duel("guard", 50, &[])
        .turn(&[defend(4), attack(0, 4)])
        .turn(&[attack(0, 4)])
}

pub fn bulwark() -> Scene {
    duel("bulwark", 51, &[1, 149])
        .turn(&[cast(4, 149, 4), attack(0, 4)])
        .turn(&[cast(4, 149, 4), cast(0, 1, 4)])
}

pub fn counter() -> Scene {
    duel("counter", 52, &[1, 147])
        .turn(&[cast(4, 147, 4), attack(0, 4)])
        .turn(&[cast(4, 147, 4), cast(0, 1, 4)])
}

pub fn mirror() -> Scene {
    duel("mirror", 53, &[1, 66])
        .turn(&[cast(4, 66, 4)])
        .turn(&[cast(0, 1, 4)])
        .turn(&[attack(0, 4)])
}

pub fn mirrored_ailments() -> Scene {
    duel("mirrored_ailments", 54, &[46, 61, 63, 66])
        .turn(&[cast(4, 66, 4)])
        .turn(&[cast(0, 46, 4)])
        .turn(&[cast(0, 63, 4)])
        .turn(&[cast(0, 61, 4)])
}

pub fn mirrored_boons() -> Scene {
    Scene::new(
        "mirrored_boons",
        (55, 0x5151_5151),
        [
            vec![fighter(&[44, 71, 155]); 2],
            vec![fighter(&[42, 44, 66, 71, 188]); 2],
        ],
    )
    .turn(&[cast(4, 66, 4), cast(0, 155, 4)])
    .turn(&[cast(5, 42, 4)])
    .turn(&[cast(5, 44, 4)])
    .turn(&[cast(5, 188, 4)])
}

pub fn shroud() -> Scene {
    Scene::new(
        "shroud",
        (56, 0x0A0B_0C0D),
        [
            vec![fighter(&[9, 32]); 2],
            vec![fighter(&[32, 52, 69]), fighter(&[32])],
        ],
    )
    .turn(&[cast(4, 52, 4)])
    .turn(&[cast(4, 69, 4), cast(0, 9, 4), cast(5, 32, 4)])
    .turn(&[attack(0, 4)])
}

pub fn ward() -> Scene {
    duel("ward", 57, &[1, 179])
        .turn(&[cast(4, 179, 4)])
        .turn(&[cast(0, 1, 4)])
        .turn(&[cast(0, 1, 4)])
}

pub fn barrier() -> Scene {
    duel("barrier", 58, &[71, 76])
        .turn(&[cast(4, 71, 4), cast(0, 76, 4)])
        .turn(&[cast(0, 76, 4)])
}

pub fn headwind() -> Scene {
    Scene::new(
        "headwind",
        (59, 0x0102_0304),
        [vec![fighter(&[72]); 2], vec![fighter(&[178]), fighter(&[])]],
    )
    .turn(&[cast(4, 178, 4)])
    .turn(&[cast(0, 72, 4), cast(1, 72, 4)])
}

pub fn interception() -> Scene {
    Scene::new(
        "interception",
        (60, 0x0908_0706),
        [
            vec![fighter(&[72])],
            vec![fighter(&[180]), fighter(&[]), fighter(&[])],
        ],
    )
    .turn(&[cast(4, 180, 4), cast(0, 72, 4)])
    .turn(&[cast(0, 72, 4)])
}

pub fn interception_until_the_fall() -> Scene {
    let dragon = |agility| FighterSpec {
        agility,
        ..fighter(&[72])
    };
    let shield = FighterSpec {
        max_hp: 30,
        ..fighter(&[180])
    };
    Scene::new(
        "interception_until_the_fall",
        (70, 0x4444_4444),
        [
            vec![dragon(400), dragon(50)],
            vec![shield, fighter(&[]), fighter(&[])],
        ],
    )
    .turn(&[cast(4, 180, 4), cast(0, 72, 4), cast(1, 72, 4)])
}

pub fn conditions_until_the_fall() -> Scene {
    let marked = FighterSpec {
        max_hp: 130,
        agility: 900,
        ..fighter(&[44, 48, 66])
    };
    Scene::new(
        "conditions_until_the_fall",
        (71, 0x4545_4545),
        [
            vec![marked, fighter(&[40]), fighter(&[])],
            vec![fighter(&[9, 42, 155]); 3],
        ],
    )
    .turn(&[cast(0, 44, 0)])
    .turn(&[cast(0, 48, 0), cast(4, 155, 0)])
    .turn(&[cast(0, 66, 0)])
    .turn(&[order(0, 0, ActionKind::PsycheUp)])
    .turn(&[attack(4, 0), attack(5, 0), attack(6, 0)])
    .turn(&[cast(4, 9, 1)])
    .turn(&[cast(1, 40, 0)])
}

pub fn reflecting_tier() -> Scene {
    Scene::new(
        "reflecting_tier",
        (61, 0x6060_6060),
        [vec![tier(1), tier(6)], vec![tier(6)]],
    )
    .turn(&[cast(0, 1, 4), cast(1, 1, 4)])
    .turn(&[cast(0, 84, 4)])
}

pub fn absorbing_tier() -> Scene {
    Scene::new(
        "absorbing_tier",
        (62, 0x7070_7070),
        [vec![tier(1)], vec![tier(7)]],
    )
    .turn(&[attack(0, 4)])
    .turn(&[cast(0, 1, 4)])
}

pub fn reflected_group() -> Scene {
    Scene::new(
        "reflected_group",
        (63, 0x8080_8080),
        [vec![tier(1)], vec![tier(6), tier(1), tier(6)]],
    )
    .turn(&[cast(0, 9, 4)])
}

pub fn critical_ward() -> Scene {
    let lucky = FighterSpec {
        weapon: 114,
        ..fighter(&[])
    };
    Scene::new(
        "critical_ward",
        (64, 0x4141_4141),
        [vec![lucky], vec![fighter(&[187])]],
    )
    .turn(&[attack(0, 4)])
    .turn(&[cast(4, 187, 0)])
    .turn(&[attack(0, 4)])
}

pub fn regeneration() -> Scene {
    duel("regeneration", 65, &[188])
        .turn(&[attack(4, 0)])
        .turn(&[cast(0, 188, 0)])
        .turn(&[defend(0)])
        .turn(&[defend(0)])
}

pub fn recoveries() -> Scene {
    let hearty = FighterSpec {
        traits: Traits::from_bits(Traits::HP_RECOVERY | Traits::MP_RECOVERY).unwrap_or_default(),
        ..fighter(&[1])
    };
    Scene::new(
        "recoveries",
        (66, 0x4242_4242),
        [vec![hearty], vec![fighter(&[])]],
    )
    .turn(&[attack(4, 0)])
    .turn(&[cast(0, 1, 4)])
}

pub fn memory() -> Scene {
    duel("memory", 67, &[1, 9, 197])
        .turn(&[cast(4, 197, 4)])
        .turn(&[cast(4, 197, 4), cast(0, 9, 4)])
}

pub fn preparations() -> Scene {
    let healer = fighter(&[182, 183]);
    let frail = FighterSpec {
        max_hp: 60,
        ..fighter(&[])
    };
    Scene::new(
        "preparations",
        (69, 0x4343_4343),
        [vec![healer, healer, frail], vec![fighter(&[])]],
    )
    .turn(&[attack(4, 2)])
    .turn(&[cast(0, 182, 0), cast(1, 183, 1), attack(4, 0)])
    .turn(&[defend(0), defend(1)])
    .turn(&[cast(0, 182, 0)])
    .turn(&[defend(0)])
}
