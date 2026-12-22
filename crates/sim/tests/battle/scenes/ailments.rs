use playdqmj1_sim::FighterSpec;

use crate::fixture::{Scene, attack, cast, defend, fighter};

const RIDDEN: [u8; 10] = [112, 113, 114, 115, 116, 109, 117, 104, 118, 119];

pub fn all() -> Vec<Scene> {
    let mut scenes = vec![
        sleep_and_blows(),
        sleep_and_spells(),
        paralysis(),
        confusion(),
        stun(),
        poison(),
        blindness(),
        seals(),
        pinned(),
        weakness(),
        rising_stages(),
        falling_stages(),
        side_stages(),
        crushed_stages(),
        cleanse(),
        dispel_side(),
        dispel_everyone(),
        resisted_ailments(),
        narrow_failure(),
    ];
    scenes.extend(RIDDEN.map(rider));
    scenes
}

pub fn duel(name: &'static str, seed: u32, skills: &[u8]) -> Scene {
    Scene::new(
        name,
        (seed, seed.wrapping_mul(0x9E37_79B1)),
        [vec![fighter(skills)], vec![fighter(skills)]],
    )
}

fn trio(name: &'static str, seed: u32, skills: &[u8]) -> Scene {
    Scene::new(
        name,
        (seed, seed.wrapping_mul(0x9E37_79B1)),
        [vec![fighter(skills); 3], vec![fighter(skills); 3]],
    )
}

pub fn sleep_and_blows() -> Scene {
    let mut scene = duel("sleep_and_blows", 2, &[61])
        .seeded(0xDAA6_6D13)
        .turn(&[cast(0, 61, 4)]);
    for _ in 0..5 {
        scene = scene.turn(&[attack(0, 4), defend(4)]);
    }
    scene
}

pub fn sleep_and_spells() -> Scene {
    let mut scene = duel("sleep_and_spells", 4, &[1, 61]).turn(&[cast(0, 61, 4)]);
    for _ in 0..5 {
        scene = scene.turn(&[cast(0, 1, 4), attack(4, 0)]);
    }
    scene
}

pub fn paralysis() -> Scene {
    let mut scene = trio("paralysis", 5, &[154]).turn(&[cast(0, 154, 4)]);
    for _ in 0..5 {
        scene = scene.turn(&[attack(4, 0), attack(5, 0), attack(6, 0)]);
    }
    scene
}

pub fn confusion() -> Scene {
    let mut scene = trio("confusion", 6, &[67])
        .seeded(0x2E2A_C0EA)
        .turn(&[cast(0, 67, 4), cast(1, 67, 5)]);
    for _ in 0..5 {
        scene = scene.turn(&[cast(4, 67, 0), cast(5, 67, 0)]);
    }
    scene
}

pub fn stun() -> Scene {
    duel("stun", 7, &[162])
        .turn(&[cast(0, 162, 4)])
        .turn(&[attack(4, 0)])
        .turn(&[attack(4, 0)])
}

pub fn poison() -> Scene {
    trio("poison", 8, &[42, 155, 156])
        .turn(&[cast(0, 155, 4)])
        .turn(&[cast(1, 156, 4), defend(5)])
        .turn(&[defend(4), defend(5), cast(6, 42, 5)])
        .turn(&[defend(4), defend(5), defend(6)])
}

pub fn blindness() -> Scene {
    let mut scene = duel("blindness", 10, &[60]).turn(&[cast(4, 60, 0)]);
    for _ in 0..4 {
        scene = scene.turn(&[attack(0, 4)]);
    }
    scene
}

pub fn seals() -> Scene {
    duel("seals", 10, &[1, 64, 72, 158, 176, 177])
        .turn(&[cast(0, 64, 4)])
        .turn(&[cast(0, 176, 4), cast(4, 1, 0)])
        .turn(&[cast(0, 177, 4), cast(4, 158, 0)])
        .turn(&[cast(4, 72, 0)])
}

pub fn pinned() -> Scene {
    duel("pinned", 11, &[174])
        .seeded(0x9E37_79B1)
        .turn(&[cast(0, 174, 4)])
        .turn(&[attack(0, 4), attack(4, 0)])
        .turn(&[attack(0, 4), attack(4, 0)])
}

pub fn weakness() -> Scene {
    trio("weakness", 12, &[1, 82, 83, 168])
        .turn(&[cast(0, 1, 4), cast(1, 83, 4)])
        .turn(&[cast(0, 1, 4), cast(1, 168, 4)])
        .turn(&[cast(0, 1, 4), cast(4, 82, 4)])
        .turn(&[cast(4, 82, 4), cast(0, 1, 4)])
}

pub fn rising_stages() -> Scene {
    duel("rising_stages", 13, &[44, 48, 52])
        .turn(&[cast(0, 44, 0), attack(4, 0)])
        .turn(&[cast(4, 48, 4), attack(0, 4)])
        .turn(&[cast(0, 52, 0), attack(4, 0)])
        .turn(&[attack(0, 4)])
        .turn(&[attack(0, 4)])
}

pub fn falling_stages() -> Scene {
    duel("falling_stages", 14, &[46, 50, 58])
        .turn(&[cast(0, 46, 4)])
        .turn(&[cast(0, 50, 4), attack(4, 0)])
        .turn(&[cast(0, 58, 4), attack(4, 0)])
        .turn(&[attack(0, 4)])
}

pub fn side_stages() -> Scene {
    trio("side_stages", 15, &[45])
        .turn(&[cast(1, 45, 0)])
        .turn(&[cast(2, 45, 0), attack(0, 4)])
}

pub fn crushed_stages() -> Scene {
    duel("crushed_stages", 16, &[170])
        .turn(&[cast(0, 170, 4)])
        .turn(&[attack(0, 4), attack(4, 0)])
}

pub fn cleanse() -> Scene {
    trio("cleanse", 17, &[46, 60, 64, 155, 169, 176])
        .turn(&[cast(0, 155, 4), cast(1, 60, 4), cast(2, 64, 5)])
        .turn(&[cast(0, 46, 4), cast(1, 176, 4)])
        .turn(&[cast(6, 169, 4)])
}

pub fn dispel_side() -> Scene {
    trio("dispel_side", 18, &[44, 66, 71, 82, 171, 188])
        .turn(&[cast(4, 44, 4), cast(5, 66, 5), cast(6, 71, 4)])
        .turn(&[cast(4, 82, 5), cast(5, 188, 6)])
        .turn(&[cast(0, 171, 4)])
}

pub fn dispel_everyone() -> Scene {
    trio("dispel_everyone", 19, &[1, 44, 71, 72, 172])
        .turn(&[cast(4, 44, 4), cast(0, 71, 1)])
        .turn(&[cast(2, 172, 4), cast(0, 1, 4), cast(4, 72, 0)])
        .turn(&[cast(0, 1, 4)])
}

pub fn resisted_ailments() -> Scene {
    let hardy = |tier| FighterSpec {
        resistances: [tier; 28],
        ..fighter(&[60, 61])
    };
    Scene::new(
        "resisted_ailments",
        (20, 0x0BAD_CAFE),
        [
            vec![fighter(&[60, 61]); 2],
            vec![hardy(4), hardy(5), hardy(6)],
        ],
    )
    .turn(&[cast(0, 60, 4), cast(1, 61, 4)])
    .turn(&[cast(0, 61, 5), cast(1, 61, 6)])
}

pub fn narrow_failure() -> Scene {
    let hardy = FighterSpec {
        resistances: [4; 28],
        ..fighter(&[])
    };
    Scene::new(
        "narrow_failure",
        (190, 0x5050_5050),
        [vec![fighter(&[61])], vec![hardy]],
    )
    .turn(&[cast(0, 61, 4)])
}

pub fn rider(tokugi_id: u8) -> Scene {
    let names = [
        (112, "poisonous_blow"),
        (113, "venomous_blow"),
        (114, "numbing_blow"),
        (115, "drowsy_blow"),
        (116, "bewildering_blow"),
        (109, "stunning_blow"),
        (117, "weakening_blow"),
        (104, "cracking_blow"),
        (118, "slowing_blow"),
        (119, "dulling_blow"),
    ];
    let name = names
        .iter()
        .find(|(id, _)| *id == tokugi_id)
        .map_or("blow", |(_, name)| name);
    duel(name, u32::from(tokugi_id), &[tokugi_id])
        .turn(&[cast(0, tokugi_id, 4)])
        .turn(&[cast(4, tokugi_id, 0)])
}
