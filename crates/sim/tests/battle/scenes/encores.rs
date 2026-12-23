use playdqmj1_sim::{FighterSpec, FoeScript, Traits};

use crate::fixture::catalog::{RELUCTANT, TARDY};
use crate::fixture::{Scene, attack, cast, defend, fighter};

const SEEDS: std::ops::Range<u32> = 0..6;

pub fn all() -> Vec<Scene> {
    let mut scenes = Vec::new();
    for seed in SEEDS {
        scenes.push(last_word(seed));
        scenes.push(stunned_by_a_counter(seed));
        scenes.push(memorizer(seed));
        scenes.push(late_priority(seed));
        scenes.push(reluctant(seed));
        scenes.push(tardy(seed));
        scenes.push(bewildered_sage(seed));
        scenes.push(thinking_sweeper(seed));
        scenes.push(nobody_soft(seed));
        scenes.push(blind_dancer(seed));
    }
    scenes.extend([4, 11, 35].map(two_doomsayers));
    scenes
}

fn sturdy(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 900,
        max_mp: 400,
        ..fighter(skills)
    }
}

fn eager(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        agility: 60,
        wisdom: 50,
        traits: Traits::from_bits(Traits::DOUBLE_ACTION).unwrap_or_default(),
        resistances: [0; 28],
        ..sturdy(skills)
    }
}

fn quick(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        agility: 900,
        ..sturdy(skills)
    }
}

fn recited(name: &str, seed: u32, own: FighterSpec, foe: FighterSpec, actions: [u8; 6]) -> Scene {
    let name = format!("{name}_{seed}");
    let teams = [vec![own], vec![foe]];
    let mut scene = Scene::new(name.leak(), (1_000 + seed, 0x5A3C_96E1), teams).in_solo();
    scene.scripts = vec![FoeScript {
        actions,
        ..FoeScript::default()
    }];
    scene.think(4, 0)
}

fn last_word(seed: u32) -> Scene {
    let frail = FighterSpec {
        max_hp: 1,
        ..fighter(&[])
    };
    recited("last_word", seed, frail, eager(&[]), [0; 6]).turn(&[defend(0)])
}

fn stunned_by_a_counter(seed: u32) -> Scene {
    let own = FighterSpec {
        resistances: [0; 28],
        ..quick(&[147])
    };
    recited("stunned_by_a_counter", seed, own, eager(&[109]), [109; 6])
        .turn(&[cast(0, 147, 0)])
        .turn(&[cast(0, 147, 0)])
}

fn memorizer(seed: u32) -> Scene {
    recited("memorizer", seed, quick(&[]), eager(&[197]), [197; 6]).turn(&[])
}

fn late_priority(seed: u32) -> Scene {
    let actions = [1, 1, 147, 1, 1, 147];
    recited("late_priority", seed, quick(&[]), eager(&[1, 147]), actions)
        .turn(&[])
        .turn(&[])
        .turn(&[])
        .turn(&[])
}

fn reluctant(seed: u32) -> Scene {
    let actions = [RELUCTANT; 6];
    recited("reluctant", seed, quick(&[]), eager(&[RELUCTANT]), actions).turn(&[])
}

fn tardy(seed: u32) -> Scene {
    recited("tardy", seed, quick(&[]), eager(&[TARDY]), [TARDY; 6])
        .turn(&[])
        .turn(&[])
}

fn bewildered_sage(seed: u32) -> Scene {
    let sage = FighterSpec {
        wisdom: 500,
        resistances: [0; 28],
        ..sturdy(&[1])
    };
    let name = format!("bewildered_sage_{seed}");
    let teams = [vec![sage], vec![quick(&[67])]];
    Scene::new(name.leak(), (1_100 + seed, 0x69C3_A51E), teams)
        .think(0, 0)
        .turn(&[cast(4, 67, 0)])
}

fn thinking_sweeper(seed: u32) -> Scene {
    let sweeper = FighterSpec {
        wisdom: 500,
        weapon: 125,
        ..sturdy(&[])
    };
    let name = format!("thinking_sweeper_{seed}");
    let teams = [vec![sweeper], vec![sturdy(&[]); 3]];
    Scene::new(name.leak(), (1_200 + seed, 0x0FF0_55AA), teams)
        .think(0, 3)
        .turn(&[])
}

pub fn two_doomsayers(seed: u32) -> Scene {
    let armed = FighterSpec {
        wisdom: 500,
        weapon: 123,
        agility: 300,
        ..sturdy(&[])
    };
    let numbing = FighterSpec {
        wisdom: 500,
        agility: 0,
        traits: Traits::from_bits(Traits::PARALYSIS_ATTACK).unwrap_or_default(),
        ..sturdy(&[])
    };
    let nimble = FighterSpec {
        resistances: [0; 28],
        traits: Traits::from_bits(Traits::EVASIVE).unwrap_or_default(),
        ..quick(&[])
    };
    let name = format!("two_doomsayers_{seed}");
    let teams = [vec![armed, numbing], vec![nimble]];
    Scene::new(name.leak(), (seed, 0x33CC_7E81), teams)
        .think(0, 3)
        .think(1, 3)
        .turn(&[defend(4)])
}

fn nobody_soft(seed: u32) -> Scene {
    let bare = FighterSpec {
        defense: 1,
        resistances: [0; 28],
        ..quick(&[66])
    };
    let frail = FighterSpec { max_hp: 1, ..bare };
    let lowering = FighterSpec {
        agility: 0,
        wisdom: 200,
        ..sturdy(&[50])
    };
    let swift = FighterSpec {
        agility: 999,
        ..sturdy(&[])
    };
    let name = format!("nobody_soft_{seed}");
    let teams = [vec![lowering, swift], vec![frail, bare, bare]];
    Scene::new(name.leak(), (1_300 + seed, 0x7E81_33CC), teams).turn(&[
        attack(1, 4),
        cast(0, 50, 4),
        cast(6, 66, 6),
    ])
}

fn blind_dancer(seed: u32) -> Scene {
    let hushed = FighterSpec {
        resistances: [0; 28],
        ..sturdy(&[158])
    };
    let free = FighterSpec {
        resistances: [1; 28],
        ..sturdy(&[158])
    };
    let frail = FighterSpec {
        max_hp: 1,
        ..fighter(&[])
    };
    let caster = FighterSpec {
        agility: 0,
        wisdom: 500,
        ..sturdy(&[121])
    };
    let teams = [
        vec![caster, quick(&[121]), quick(&[])],
        vec![frail, hushed, free],
    ];
    let name = format!("blind_dancer_{seed}");
    Scene::new(name.leak(), (1_400 + seed, 0x81E7_CC33), teams)
        .turn(&[cast(1, 121, 5)])
        .turn(&[attack(2, 4), cast(0, 121, 4)])
}
