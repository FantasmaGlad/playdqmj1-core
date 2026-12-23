use playdqmj1_sim::{ActionKind, FighterSpec, Traits};

use crate::fixture::{Scene, attack, cast, fighter, order};

pub fn all() -> Vec<Scene> {
    vec![
        raised_foe(),
        restless_foe(),
        weakened_to_death(),
        highest_attributes(),
        faint_drain(),
        hunter_of_soft_prey(),
        deep_breath_sent_back(),
        prepared_healings(),
        weakened_fortress(),
    ]
}

fn traits(bits: u32) -> Traits {
    Traits::from_bits(bits).unwrap_or_default()
}

fn sturdy(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 999,
        max_mp: 400,
        ..fighter(skills)
    }
}

pub fn raised_foe() -> Scene {
    let teams = [vec![sturdy(&[])], vec![sturdy(&[])]];
    let mut scene = Scene::new("raised_foe", (310, 0x0101_1010), teams).in_solo();
    for stages in 1..=4 {
        for _ in 0..stages {
            let raise = |slot| order(slot, slot, ActionKind::PsycheUp);
            scene = scene.turn(&[raise(0), raise(4)]);
        }
        scene = scene.turn(&[attack(0, 4), attack(4, 0)]);
    }
    scene
}

pub fn restless_foe() -> Scene {
    let feeble = FighterSpec {
        attack: 60,
        ..sturdy(&[61])
    };
    let teams = [vec![feeble; 3], vec![sturdy(&[]); 2]];
    let mut scene = Scene::new("restless_foe", (311, 0x0202_2020), teams).in_solo();
    for _ in 0..4 {
        scene = scene.turn(&[cast(0, 61, 4), attack(1, 4), attack(2, 4)]);
        scene = scene.turn(&[attack(0, 4), attack(1, 4), attack(2, 4)]);
    }
    scene
}

pub fn weakened_to_death() -> Scene {
    let wary = FighterSpec {
        resistances: [3; 28],
        ..sturdy(&[])
    };
    let teams = [vec![sturdy(&[30]), sturdy(&[83])], vec![wary; 3]];
    let mut scene = Scene::new("weakened_to_death", (312, 0x0303_3030), teams);
    while scene.turns.len() < 6 && !scene.is_over() {
        scene = scene.turn(&[cast(1, 83, 4), cast(0, 30, 4)]);
    }
    scene
}

pub fn highest_attributes() -> Scene {
    let gifted = FighterSpec {
        attack: 700,
        defense: 700,
        agility: 700,
        wisdom: 700,
        ..sturdy(&[1, 44, 48, 52, 56])
    };
    let teams = [vec![gifted; 3], vec![sturdy(&[]); 3]];
    let mut scene = Scene::new("highest_attributes", (313, 0x0404_4040), teams);
    for skills in [[44, 48, 52], [44, 48, 52], [56, 56, 48]] {
        let [first, second, third] = skills;
        scene = scene.turn(&[cast(0, first, 0), cast(1, second, 0), cast(2, third, 0)]);
    }
    scene
        .turn(&[attack(0, 4), attack(4, 0)])
        .turn(&[cast(0, 1, 5), attack(5, 0)])
        .turn(&[attack(0, 6), attack(6, 0)])
}

pub fn faint_drain() -> Scene {
    let thirsty = FighterSpec {
        attack: 34,
        weapon: 119,
        ..sturdy(&[])
    };
    let metal = FighterSpec {
        defense: 20,
        traits: traits(Traits::METAL_BODY),
        ..sturdy(&[])
    };
    let teams = [vec![thirsty], vec![metal]];
    let mut scene = Scene::new("faint_drain", (314, 0x0505_5050), teams);
    for _ in 0..3 {
        scene = scene.turn(&[attack(4, 0), attack(0, 4)]);
    }
    scene
}

pub fn hunter_of_soft_prey() -> Scene {
    let hunter = FighterSpec {
        traits: traits(Traits::METAL_HUNTER),
        ..sturdy(&[])
    };
    let teams = [vec![hunter], vec![sturdy(&[])]];
    Scene::new("hunter_of_soft_prey", (315, 0x0606_6060), teams)
        .turn(&[attack(0, 4)])
        .turn(&[attack(0, 4)])
}

pub fn deep_breath_sent_back() -> Scene {
    let teams = [
        vec![sturdy(&[72, 173])],
        vec![sturdy(&[173]), sturdy(&[178])],
    ];
    Scene::new("deep_breath_sent_back", (316, 0x0707_7070), teams)
        .turn(&[cast(4, 173, 4), cast(5, 178, 5), cast(0, 72, 4)])
        .turn(&[cast(0, 173, 0), cast(5, 178, 5)])
        .turn(&[cast(0, 72, 4), cast(5, 178, 5)])
}

pub fn prepared_healings() -> Scene {
    let healer = FighterSpec {
        agility: 0,
        ..sturdy(&[183])
    };
    let brute = FighterSpec {
        attack: 620,
        ..sturdy(&[])
    };
    let teams = [vec![healer; 2], vec![brute; 2]];
    let mut scene = Scene::new("prepared_healings", (317, 0x0808_8080), teams);
    for _ in 0..4 {
        scene = scene.turn(&[attack(4, 0), attack(5, 1), cast(0, 183, 0), cast(1, 183, 1)]);
        scene = scene.turn(&[attack(4, 0), attack(5, 1)]);
    }
    scene
}

pub fn weakened_fortress() -> Scene {
    let fortress = FighterSpec {
        resistances: [5; 28],
        ..sturdy(&[])
    };
    let teams = [vec![sturdy(&[1, 84]), sturdy(&[83])], vec![fortress]];
    let mut scene = Scene::new("weakened_fortress", (318, 0x0909_9090), teams);
    for _ in 0..4 {
        scene = scene.turn(&[cast(1, 83, 4), cast(0, 1, 4)]);
        scene = scene.turn(&[cast(1, 83, 4), cast(0, 84, 4)]);
    }
    scene
}
