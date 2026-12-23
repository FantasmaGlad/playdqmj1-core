use playdqmj1_sim::{ActionKind, FighterSpec, Traits};

use crate::fixture::{Scene, attack, cast, fighter, order};

const FRAILTY: usize = 14;

pub fn all() -> Vec<Scene> {
    let mut scenes: Vec<Scene> = (0..6).map(weakened_to_death).collect();
    scenes.extend((0..8).map(prepared_healing));
    scenes.extend([
        raised_foe(),
        restless_foe(),
        highest_attributes(),
        faint_drain(),
        hunter_of_soft_prey(),
        deep_breath_sent_back(),
        weakened_fortress(),
    ]);
    scenes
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

pub fn weakened_to_death(seed: u32) -> Scene {
    let wary = FighterSpec {
        resistances: core::array::from_fn(|element| u8::from(element != FRAILTY)),
        ..sturdy(&[])
    };
    let herald = FighterSpec {
        agility: 900,
        ..sturdy(&[83])
    };
    let teams = [vec![sturdy(&[30]), herald], vec![wary; 3]];
    let name = format!("weakened_to_death_{seed}");
    let mut scene = Scene::new(name.leak(), (312 + seed, 0x0303_3030), teams);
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
    let rival = FighterSpec {
        attack: 900,
        ..sturdy(&[])
    };
    let teams = [vec![gifted; 3], vec![rival; 3]];
    let mut scene = Scene::new("highest_attributes", (320, 0x0404_4040), teams);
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
    let mut scene = Scene::new("faint_drain", (321, 0x0505_5050), teams);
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
    Scene::new("hunter_of_soft_prey", (322, 0x0606_6060), teams)
        .turn(&[attack(0, 4)])
        .turn(&[attack(0, 4)])
}

pub fn deep_breath_sent_back() -> Scene {
    let teams = [
        vec![sturdy(&[72, 173])],
        vec![sturdy(&[173]), sturdy(&[178])],
    ];
    Scene::new("deep_breath_sent_back", (323, 0x0707_7070), teams)
        .turn(&[cast(4, 173, 4), cast(5, 178, 5), cast(0, 72, 4)])
        .turn(&[cast(0, 173, 0), cast(5, 178, 5)])
        .turn(&[cast(0, 72, 4), cast(5, 178, 5)])
}

pub fn prepared_healing(seed: u32) -> Scene {
    let healer = FighterSpec {
        agility: 0,
        max_hp: 490,
        defense: 1,
        ..sturdy(&[183])
    };
    let brute = FighterSpec {
        attack: 900,
        ..sturdy(&[])
    };
    let name = format!("prepared_healing_{seed}");
    let teams = [vec![healer], vec![brute]];
    Scene::new(name.leak(), (330 + seed, 0x0808_8080), teams)
        .turn(&[attack(4, 0), cast(0, 183, 0)])
        .turn(&[])
}

pub fn weakened_fortress() -> Scene {
    let fortress = FighterSpec {
        resistances: core::array::from_fn(|element| if element == FRAILTY { 0 } else { 5 }),
        ..sturdy(&[])
    };
    let teams = [vec![sturdy(&[1, 84]), sturdy(&[83])], vec![fortress]];
    let mut scene = Scene::new("weakened_fortress", (325, 0x0909_9090), teams);
    for _ in 0..4 {
        scene = scene.turn(&[cast(1, 83, 4), cast(0, 1, 4)]);
        scene = scene.turn(&[cast(1, 83, 4), cast(0, 84, 4)]);
    }
    scene
}
