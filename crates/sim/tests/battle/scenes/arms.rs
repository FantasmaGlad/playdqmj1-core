use playdqmj1_sim::{FighterSpec, Traits};

use crate::fixture::{Scene, attack, cast, defend, fighter};

const FAMILY_WEAPONS: [(u8, &str, [u8; 3]); 23] = [
    (81, "arm_81", [7, 6, 0]),
    (82, "arm_82", [2, 1, 0]),
    (84, "arm_84", [7, 6, 0]),
    (85, "arm_85", [2, 1, 0]),
    (88, "arm_88", [7, 6, 0]),
    (89, "arm_89", [2, 1, 0]),
    (91, "arm_91", [7, 6, 0]),
    (92, "arm_92", [2, 1, 0]),
    (95, "arm_95", [1, 2, 0]),
    (96, "arm_96", [3, 4, 0]),
    (97, "arm_97", [6, 7, 0]),
    (98, "arm_98", [5, 1, 0]),
    (99, "arm_99", [7, 6, 0]),
    (100, "arm_100", [4, 3, 0]),
    (101, "arm_101", [2, 1, 0]),
    (106, "arm_106", [3, 4, 0]),
    (108, "arm_108", [3, 4, 0]),
    (111, "arm_111", [3, 4, 0]),
    (113, "arm_113", [3, 4, 0]),
    (116, "arm_116", [1, 5, 0]),
    (121, "arm_121", [1, 5, 0]),
    (138, "arm_138", [6, 7, 0]),
    (143, "arm_143", [6, 7, 0]),
];
const METAL_WEAPONS: [(u8, &str); 4] = [
    (86, "metal_arm_86"),
    (94, "metal_arm_94"),
    (136, "metal_arm_136"),
    (141, "metal_arm_141"),
];

pub fn all() -> Vec<Scene> {
    let mut scenes: Vec<Scene> = FAMILY_WEAPONS.map(hunting_arm).into();
    scenes.extend(METAL_WEAPONS.map(metal_arm));
    scenes.extend([
        deadly_arm(),
        keen_arm(),
        thirsty_arm(),
        guarded_riposte(),
        faint_poison(),
        spared_metal(),
        favoured_reviver(),
        tense_enemy(),
    ]);
    scenes
}

fn vast(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 9_000,
        ..fighter(skills)
    }
}

fn with_trait(spec: FighterSpec, bits: u32) -> FighterSpec {
    FighterSpec {
        traits: Traits::from_bits(bits).unwrap_or_default(),
        ..spec
    }
}

fn hunting_arm((weapon, name, families): (u8, &'static str, [u8; 3])) -> Scene {
    let striker = FighterSpec {
        weapon,
        attack: 900,
        ..fighter(&[])
    };
    let prey = families.map(|family| FighterSpec {
        family,
        ..vast(&[])
    });
    let seed = (u32::from(weapon), 0x5353_5353);
    Scene::new(name, seed, [vec![striker], prey.into()])
        .turn(&[attack(0, 4)])
        .turn(&[attack(0, 5)])
        .turn(&[attack(0, 6)])
}

fn metal_arm((weapon, name): (u8, &'static str)) -> Scene {
    let striker = FighterSpec {
        weapon,
        ..fighter(&[])
    };
    let metal = with_trait(vast(&[]), Traits::METAL_BODY);
    let seed = (u32::from(weapon), 0x5454_5454);
    Scene::new(name, seed, [vec![striker], vec![metal]])
        .turn(&[attack(0, 4)])
        .turn(&[attack(0, 4)])
}

fn nine_blows(mut scene: Scene) -> Scene {
    for target in [4, 5, 6, 4, 5, 6, 4, 5, 6] {
        scene = scene.turn(&[attack(0, target)]);
    }
    scene
}

pub fn deadly_arm() -> Scene {
    let armed = FighterSpec {
        weapon: 118,
        ..fighter(&[])
    };
    let teams = [vec![armed], vec![vast(&[]); 3]];
    nine_blows(Scene::new("deadly_arm", (118, 0x3C6E_F362), teams))
}

pub fn keen_arm() -> Scene {
    let armed = FighterSpec {
        weapon: 109,
        ..fighter(&[])
    };
    let teams = [vec![armed], vec![vast(&[]); 3]];
    nine_blows(Scene::new("keen_arm", (109, 0), teams))
}

pub fn thirsty_arm() -> Scene {
    let armed = FighterSpec {
        weapon: 119,
        ..fighter(&[])
    };
    Scene::new(
        "thirsty_arm",
        (119, 0x5757_5757),
        [vec![armed], vec![vast(&[])]],
    )
    .turn(&[attack(4, 0)])
    .turn(&[attack(0, 4)])
}

pub fn guarded_riposte() -> Scene {
    let wary = with_trait(vast(&[]), Traits::RIPOSTE);
    Scene::new(
        "guarded_riposte",
        (120, 0x5858_5858),
        [vec![fighter(&[])], vec![wary]],
    )
    .turn(&[attack(0, 4), defend(4)])
    .turn(&[attack(0, 4)])
}

pub fn faint_poison() -> Scene {
    let frail = |max_hp| FighterSpec {
        max_hp,
        ..fighter(&[])
    };
    Scene::new(
        "faint_poison",
        (122, 0x5959_5959),
        [
            vec![fighter(&[155, 156])],
            vec![frail(7), frail(15), frail(16)],
        ],
    )
    .turn(&[cast(0, 155, 4)])
    .turn(&[])
    .turn(&[cast(0, 156, 4)])
    .turn(&[])
}

pub fn spared_metal() -> Scene {
    let frail = FighterSpec {
        max_hp: 1,
        ..fighter(&[])
    };
    let metal = FighterSpec {
        defense: 999,
        ..with_trait(vast(&[]), Traits::METAL_BODY)
    };
    let swift = FighterSpec {
        agility: 900,
        ..fighter(&[])
    };
    Scene::new(
        "spared_metal",
        (123, 0x5A5A_5A5A),
        [vec![swift; 3], vec![frail, metal, vast(&[])]],
    )
    .turn(&[attack(0, 4), attack(1, 4), attack(2, 4)])
}

pub fn favoured_reviver() -> Scene {
    let paced = |agility, spec| FighterSpec { agility, ..spec };
    let frail = FighterSpec {
        max_hp: 17,
        ..fighter(&[])
    };
    Scene::new(
        "favoured_reviver",
        (124, 0x5B5B_5B5B),
        [
            vec![
                paced(400, fighter(&[32])),
                paced(0, frail),
                paced(0, fighter(&[40])),
            ],
            vec![paced(999, fighter(&[155]))],
        ],
    )
    .turn(&[cast(4, 155, 0)])
    .turn(&[attack(4, 1), cast(0, 32, 1)])
}

pub fn tense_enemy() -> Scene {
    let furious = FighterSpec {
        attack: 900,
        ..fighter(&[222])
    };
    Scene::new(
        "tense_enemy",
        (125, 0x5C5C_5C5C),
        [vec![vast(&[])], vec![furious]],
    )
    .in_solo()
    .turn(&[cast(4, 222, 4)])
    .turn(&[attack(4, 0)])
}
