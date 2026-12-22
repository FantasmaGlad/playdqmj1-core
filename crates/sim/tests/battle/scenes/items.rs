use playdqmj1_sim::FighterSpec;

use crate::fixture::{Scene, attack, cast, defend, fighter, give};

pub fn all() -> Vec<Scene> {
    let mut scenes = vec![
        restoratives(),
        group_restorative(),
        revival(),
        seal(),
        strengtheners(),
        group_strengtheners(),
        overtaken_revival(),
        kept_or_spent(),
        unshaken_sleeper(),
        wild_supplies(),
    ];
    scenes.extend((10u8..13).map(cure));
    scenes.extend([1, 6, 8, 11, 12, 14, 15, 16, 17, 18].map(on_the_fallen));
    scenes
}

fn frail() -> FighterSpec {
    FighterSpec {
        max_hp: 60,
        max_mp: 60,
        ..fighter(&[1])
    }
}

fn wounded(name: &'static str, seed: u32) -> Scene {
    Scene::new(
        name,
        (seed, 0x3141_5926),
        [
            vec![fighter(&[1]), frail(), fighter(&[1])],
            vec![fighter(&[61, 68, 154, 156, 158]); 3],
        ],
    )
}

pub fn restoratives() -> Scene {
    wounded("restoratives", 80)
        .stock(0, 1, 2)
        .stock(0, 6, 1)
        .stock(0, 8, 1)
        .turn(&[attack(4, 0), cast(5, 158, 0), cast(6, 158, 0)])
        .turn(&[give(3, 1, 0)])
        .turn(&[give(3, 1, 1)])
        .turn(&[give(3, 6, 0)])
        .turn(&[give(3, 8, 0)])
}

pub fn group_restorative() -> Scene {
    wounded("group_restorative", 81)
        .stock(0, 4, 1)
        .turn(&[attack(4, 0), attack(5, 1), attack(6, 2)])
        .turn(&[give(3, 4, 0)])
}

pub fn revival() -> Scene {
    wounded("revival", 82)
        .stock(0, 9, 2)
        .turn(&[attack(4, 1)])
        .turn(&[give(3, 9, 1)])
        .turn(&[give(3, 9, 1)])
}

pub fn seal() -> Scene {
    wounded("seal", 83)
        .stock(0, 13, 1)
        .turn(&[give(3, 13, 0), cast(0, 1, 4)])
        .turn(&[cast(0, 1, 4)])
}

pub fn strengtheners() -> Scene {
    wounded("strengtheners", 84)
        .stock(0, 14, 1)
        .stock(0, 15, 1)
        .stock(0, 17, 1)
        .turn(&[give(3, 14, 0), attack(0, 4)])
        .turn(&[give(3, 15, 0)])
        .turn(&[give(3, 17, 0)])
}

pub fn group_strengtheners() -> Scene {
    wounded("group_strengtheners", 85)
        .stock(0, 16, 1)
        .stock(0, 18, 1)
        .turn(&[give(3, 16, 2)])
        .turn(&[give(3, 18, 0)])
}

pub fn overtaken_revival() -> Scene {
    wounded("overtaken_revival", 86)
        .stock(0, 9, 1)
        .turn(&[give(3, 9, 0), attack(4, 0)])
}

pub fn kept_or_spent() -> Scene {
    let mut scene = wounded("kept_or_spent", 87)
        .seeded(0xDAA6_6D13)
        .stock(0, 0, 1)
        .stock(0, 8, 3)
        .turn(&[give(3, 0, 0)]);
    for _ in 0..4 {
        scene = scene.turn(&[give(3, 8, 0)]);
    }
    scene
}

pub fn unshaken_sleeper() -> Scene {
    wounded("unshaken_sleeper", 89)
        .stock(0, 11, 1)
        .stock(0, 12, 1)
        .turn(&[cast(4, 61, 2)])
        .turn(&[give(3, 11, 2)])
        .turn(&[give(3, 12, 2)])
}

pub fn wild_supplies() -> Scene {
    wounded("wild_supplies", 100)
        .in_solo()
        .stock(1, 1, 1)
        .turn(&[attack(0, 4), give(7, 1, 4)])
        .turn(&[attack(0, 4), give(7, 1, 4)])
}

pub fn cure(item_id: u8) -> Scene {
    let name = match item_id {
        10 => "venom_cure",
        11 => "numbness_cure",
        _ => "thorough_cure",
    };
    wounded(name, 88)
        .stock(0, item_id, 3)
        .turn(&[cast(4, 156, 0)])
        .turn(&[cast(5, 154, 0)])
        .turn(&[give(3, item_id, 0), attack(0, 4)])
        .turn(&[cast(6, 61, 2)])
        .turn(&[give(3, item_id, 2), defend(0)])
}

pub fn on_the_fallen(item_id: u8) -> Scene {
    let name = match item_id {
        1 => "fallen_and_healed",
        6 => "fallen_and_refreshed",
        8 => "fallen_and_filled",
        11 => "fallen_and_loosened",
        12 => "fallen_and_cured",
        14 => "fallen_and_sharpened",
        15 => "fallen_and_fortified",
        16 => "fallen_and_fortified_side",
        18 => "fallen_and_screened_side",
        _ => "fallen_and_screened",
    };
    wounded(name, 82)
        .stock(0, item_id, 1)
        .turn(&[cast(5, 158, 1)])
        .turn(&[attack(4, 1)])
        .turn(&[give(3, item_id, 1)])
}
