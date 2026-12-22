use playdqmj1_sim::{ActionKind, FighterSpec, Traits};

use super::ailments::duel;
use crate::fixture::{Scene, attack, cast, fighter, order};

pub fn all() -> Vec<Scene> {
    vec![
        scaled_blows(),
        hunting_blows(),
        flat_blows(),
        sweep(),
        group_weapon(),
        gambles(),
        assassination(),
        shared_wounds(),
        exposed(),
        dodges(),
        veil(),
        criticals(),
        last_stand(),
        metal_body(),
        tension(),
        spells(),
        wild_powers(),
        breaths(),
        levels(),
        spent_mana(),
        caps(),
        fallen_target(),
        deaths(),
        sacrifice(),
        riposte(),
        drain_before_a_riposte(),
        lethal_weapon(),
        draining_weapon(),
        trait_ailments(),
        spread_attack(),
    ]
}

fn traits(bits: u32) -> Traits {
    Traits::from_bits(bits).unwrap_or_default()
}

fn sturdy(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 900,
        ..fighter(skills)
    }
}

fn versus(name: &'static str, seed: u32, striker: FighterSpec, victims: Vec<FighterSpec>) -> Scene {
    Scene::new(name, (seed, 0x1357_9BDF), [vec![striker], victims])
}

pub fn scaled_blows() -> Scene {
    versus(
        "scaled_blows",
        1,
        fighter(&[84, 85, 107, 193]),
        vec![sturdy(&[])],
    )
    .turn(&[cast(0, 84, 4)])
    .turn(&[cast(0, 85, 4)])
    .turn(&[cast(0, 107, 4)])
    .turn(&[cast(0, 193, 4), attack(4, 0)])
}

pub fn hunting_blows() -> Scene {
    let of_family = |family| FighterSpec {
        family,
        ..sturdy(&[])
    };
    versus(
        "hunting_blows",
        2,
        fighter(&[99, 100]),
        vec![of_family(2), of_family(8)],
    )
    .turn(&[cast(0, 99, 4)])
    .turn(&[cast(0, 99, 5)])
    .turn(&[cast(0, 100, 4)])
    .turn(&[cast(0, 100, 5)])
}

pub fn flat_blows() -> Scene {
    duel("flat_blows", 21, &[102]).turn(&[cast(0, 102, 4), cast(4, 102, 0)])
}

pub fn sweep() -> Scene {
    versus("sweep", 22, fighter(&[101]), vec![fighter(&[]); 3])
        .turn(&[cast(0, 101, 4)])
        .turn(&[cast(0, 101, 6)])
}

pub fn group_weapon() -> Scene {
    let armed = FighterSpec {
        weapon: 125,
        ..fighter(&[])
    };
    versus("group_weapon", 23, armed, vec![fighter(&[]); 3]).turn(&[attack(0, 5)])
}

pub fn gambles() -> Scene {
    let mut scene = versus("gambles", 24, fighter(&[105]), vec![sturdy(&[]); 3]);
    for target in [4, 5, 6, 4, 5, 6] {
        scene = scene.turn(&[cast(0, 105, target)]);
    }
    scene
}

pub fn assassination() -> Scene {
    let victims = vec![sturdy(&[]); 3];
    let mut scene = versus("assassination", 25, fighter(&[106]), victims).seeded(0x8DDE_6C64);
    for target in [4, 5, 6, 4, 5, 6] {
        scene = scene.turn(&[cast(0, 106, target)]);
    }
    scene
}

pub fn shared_wounds() -> Scene {
    Scene::new(
        "shared_wounds",
        (26, 0x2468_ACE0),
        [vec![fighter(&[151, 152]); 2], vec![sturdy(&[]); 2]],
    )
    .turn(&[cast(0, 152, 4)])
    .turn(&[cast(1, 151, 5)])
}

pub fn exposed() -> Scene {
    duel("exposed", 27, &[150])
        .turn(&[cast(0, 150, 4), attack(4, 0)])
        .turn(&[attack(4, 0)])
}

pub fn dodges() -> Scene {
    let nimble = FighterSpec {
        agility: 700,
        traits: traits(Traits::EVASIVE),
        ..sturdy(&[])
    };
    let mut scene = versus("dodges", 28, fighter(&[]), vec![nimble]).seeded(0x9E37_79B1);
    for _ in 0..6 {
        scene = scene.turn(&[attack(0, 4)]);
    }
    scene
}

pub fn veil() -> Scene {
    let mut scene = duel("veil", 29, &[165])
        .seeded(0x5336_8A6A)
        .turn(&[cast(4, 165, 4)]);
    for _ in 0..5 {
        scene = scene.turn(&[attack(0, 4)]);
    }
    scene
}

pub fn criticals() -> Scene {
    let lucky = FighterSpec {
        weapon: 114,
        traits: traits(Traits::CRITICAL_MASTER),
        ..fighter(&[44])
    };
    let mut scene = versus("criticals", 30, lucky, vec![sturdy(&[]); 3]).seeded(0xE377_9B10);
    for target in [4, 5, 6, 4, 5, 6, 4, 5] {
        scene = scene.turn(&[attack(0, target)]);
    }
    scene
}

pub fn last_stand() -> Scene {
    let desperate = FighterSpec {
        traits: traits(Traits::LAST_STAND | Traits::CRITICAL_MASTER),
        weapon: 104,
        ..fighter(&[152])
    };
    let mut scene = versus("last_stand", 31, desperate, vec![sturdy(&[]); 3]);
    scene = scene.turn(&[cast(0, 152, 4)]);
    for target in [5, 6, 5, 6] {
        scene = scene.turn(&[attack(0, target)]);
    }
    scene
}

pub fn metal_body() -> Scene {
    let metal = FighterSpec {
        traits: traits(Traits::METAL_BODY),
        ..sturdy(&[])
    };
    let hunter = FighterSpec {
        traits: traits(Traits::METAL_HUNTER),
        weapon: 141,
        ..fighter(&[1])
    };
    versus("metal_body", 32, hunter, vec![metal])
        .turn(&[attack(0, 4)])
        .turn(&[order(0, 0, ActionKind::PsycheUp)])
        .turn(&[attack(0, 4)])
}

pub fn tension() -> Scene {
    duel("tension", 33, &[1, 222])
        .turn(&[order(0, 0, ActionKind::PsycheUp)])
        .turn(&[attack(0, 4), cast(4, 222, 4)])
        .turn(&[cast(0, 1, 4)])
        .turn(&[cast(4, 1, 0)])
}

pub fn spells() -> Scene {
    let tiers = |tier| FighterSpec {
        resistances: [tier; 28],
        ..fighter(&[])
    };
    let sage = FighterSpec {
        wisdom: 350,
        ..fighter(&[1, 9])
    };
    Scene::new(
        "spells",
        (34, 0x0F0F_1234),
        [
            vec![sage, fighter(&[1, 9])],
            vec![tiers(0), tiers(3), tiers(5)],
        ],
    )
    .turn(&[cast(0, 1, 4), cast(1, 1, 4)])
    .turn(&[cast(0, 9, 5)])
}

pub fn wild_powers() -> Scene {
    duel("wild_powers", 35, &[1])
        .in_solo()
        .turn(&[cast(0, 1, 4), cast(4, 1, 0)])
}

pub fn breaths() -> Scene {
    versus(
        "breaths",
        36,
        fighter(&[72, 76, 173]),
        vec![sturdy(&[71]); 3],
    )
    .turn(&[cast(0, 72, 4), cast(4, 71, 5)])
    .turn(&[cast(0, 173, 0)])
    .turn(&[cast(0, 72, 4)])
    .turn(&[cast(0, 76, 5)])
}

pub fn levels() -> Scene {
    versus(
        "levels",
        37,
        fighter(&[135, 136, 137]),
        vec![sturdy(&[]); 3],
    )
    .turn(&[cast(0, 135, 4)])
    .turn(&[cast(0, 136, 4)])
    .turn(&[cast(0, 137, 4)])
}

pub fn spent_mana() -> Scene {
    versus("spent_mana", 38, fighter(&[1, 81]), vec![sturdy(&[])]).turn(&[cast(0, 81, 4)])
}

pub fn caps() -> Scene {
    let frail = FighterSpec {
        resistances: [0; 28],
        ..sturdy(&[])
    };
    versus("caps", 39, fighter(&[1, 222]), vec![frail])
        .turn(&[cast(0, 222, 0)])
        .turn(&[cast(0, 1, 4)])
}

pub fn fallen_target() -> Scene {
    let frail = FighterSpec {
        max_hp: 20,
        ..fighter(&[])
    };
    Scene::new(
        "fallen_target",
        (40, 0x7777_0001),
        [vec![fighter(&[]); 3], vec![frail, sturdy(&[]), sturdy(&[])]],
    )
    .turn(&[attack(0, 4), attack(1, 4), attack(2, 4)])
}

pub fn deaths() -> Scene {
    let tier = |tier| FighterSpec {
        resistances: [tier; 28],
        ..fighter(&[])
    };
    versus(
        "deaths",
        41,
        fighter(&[29]),
        vec![tier(1), tier(4), tier(5)],
    )
    .seeded(0x9E37_79B1)
    .turn(&[cast(0, 29, 5)])
    .turn(&[cast(0, 29, 6)])
    .turn(&[cast(0, 29, 4)])
}

pub fn sacrifice() -> Scene {
    Scene::new(
        "sacrifice",
        (42, 0x1111_2222),
        [vec![fighter(&[31]); 2], vec![sturdy(&[]); 3]],
    )
    .turn(&[cast(0, 31, 4)])
}

pub fn riposte() -> Scene {
    let wary = FighterSpec {
        traits: traits(Traits::RIPOSTE),
        ..sturdy(&[])
    };
    versus("riposte", 43, fighter(&[84]), vec![wary])
        .turn(&[attack(0, 4)])
        .turn(&[cast(0, 84, 4)])
}

pub fn lethal_weapon() -> Scene {
    let armed = FighterSpec {
        weapon: 123,
        ..fighter(&[])
    };
    let victims = vec![sturdy(&[]); 3];
    let mut scene = versus("lethal_weapon", 60, armed, victims).seeded(0xDAA6_6D13);
    for target in [4, 5, 6, 4, 5, 6, 4, 5, 6] {
        scene = scene.turn(&[attack(0, target)]);
    }
    scene
}

pub fn draining_weapon() -> Scene {
    let armed = FighterSpec {
        weapon: 124,
        ..fighter(&[152])
    };
    versus("draining_weapon", 45, armed, vec![sturdy(&[])])
        .turn(&[cast(0, 152, 4)])
        .turn(&[attack(0, 4)])
}

pub fn drain_before_a_riposte() -> Scene {
    let armed = FighterSpec {
        weapon: 124,
        ..fighter(&[])
    };
    let wary = FighterSpec {
        defense: 40,
        traits: traits(Traits::RIPOSTE),
        ..sturdy(&[])
    };
    versus("drain_before_a_riposte", 48, armed, vec![wary])
        .turn(&[attack(4, 0)])
        .turn(&[attack(0, 4)])
        .turn(&[attack(0, 4)])
}

pub fn trait_ailments() -> Scene {
    let toxic = FighterSpec {
        traits: traits(Traits::POISON_ATTACK | Traits::PARALYSIS_ATTACK),
        ..fighter(&[])
    };
    let mut scene = versus("trait_ailments", 46, toxic, vec![sturdy(&[])]);
    for _ in 0..3 {
        scene = scene.turn(&[attack(0, 4)]);
    }
    scene
}

pub fn spread_attack() -> Scene {
    versus(
        "spread_attack",
        47,
        fighter(&[124, 126]),
        vec![fighter(&[]); 3],
    )
    .turn(&[cast(0, 124, 4)])
    .turn(&[cast(0, 126, 5)])
}
