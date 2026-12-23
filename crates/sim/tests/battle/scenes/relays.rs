use playdqmj1_sim::{FighterSpec, FoeScript, Traits};

use crate::fixture::{Scene, attack, cast, fighter};

const ROUNDS: usize = 5;

pub fn all() -> Vec<Scene> {
    let mut scenes = Vec::new();
    scenes.extend([0, 1, 10].map(|seed| prepared(182, seed)));
    scenes.extend([0, 1, 11].map(|seed| prepared(183, seed)));
    scenes.extend([0, 2].map(breathless));
    scenes.extend([0, 1].map(silenced));
    scenes.push(dunce());
    scenes
}

fn eager(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 900,
        max_mp: 400,
        agility: 60,
        wisdom: 50,
        traits: Traits::from_bits(Traits::DOUBLE_ACTION).unwrap_or_default(),
        resistances: [0; 28],
        ..fighter(skills)
    }
}

fn recited(name: String, seed: u32, own: Vec<FighterSpec>, foes: Vec<FighterSpec>) -> Scene {
    Scene::new(name.leak(), (seed, 0x1D2C_3B4A), [own, foes]).in_solo()
}

fn prepared(skill: u8, seed: u32) -> Scene {
    let poisoner = FighterSpec {
        max_hp: 900,
        agility: 900,
        attack: 420,
        ..fighter(&[155])
    };
    let frail = FighterSpec {
        max_hp: 1,
        agility: 0,
        ..fighter(&[])
    };
    let name = format!("prepared_{skill}_{seed}");
    let foes = vec![eager(&[skill]), frail];
    let mut scene = recited(name, 500 + seed, vec![poisoner; 2], foes);
    scene.scripts = vec![FoeScript {
        actions: [0, skill, 0, skill, skill, 0],
        ..FoeScript::default()
    }];
    scene = scene.think(4, 0).turn(&[cast(0, 155, 4), attack(1, 5)]);
    while scene.turns.len() < ROUNDS && !scene.is_over() {
        scene = scene.turn(&[attack(0, 4)]);
    }
    scene
}

fn breathless(seed: u32) -> Scene {
    let spent = FighterSpec {
        max_mp: 3,
        ..eager(&[1, 9, 84])
    };
    let name = format!("breathless_{seed}");
    let own = vec![fighter(&[])];
    let mut scene = recited(name, 600 + seed, own, vec![spent]);
    scene.scripts = vec![FoeScript {
        actions: [1, 9, 84, 1, 9, 84],
        ..FoeScript::default()
    }];
    scene.think(4, 0).turn(&[]).turn(&[])
}

fn silenced(seed: u32) -> Scene {
    let hush = FighterSpec {
        agility: 900,
        ..fighter(&[64])
    };
    let name = format!("silenced_{seed}");
    let foes = vec![eager(&[1, 9, 84])];
    let mut scene = recited(name, 700 + seed, vec![hush], foes);
    scene.scripts = vec![FoeScript {
        actions: [84, 1, 84, 9, 84, 1],
        ..FoeScript::default()
    }];
    scene
        .think(4, 0)
        .turn(&[cast(0, 64, 4)])
        .turn(&[])
        .turn(&[])
}

fn dunce() -> Scene {
    let dunce = FighterSpec {
        wisdom: 0,
        max_mp: 0,
        ..fighter(&[1])
    };
    let victim = FighterSpec {
        max_hp: 1,
        ..fighter(&[1])
    };
    let teacher = FighterSpec {
        wisdom: 500,
        agility: 0,
        ..fighter(&[1, 56])
    };
    let quick = FighterSpec {
        agility: 900,
        ..fighter(&[])
    };
    let teams = [vec![dunce, victim, teacher], vec![quick]];
    Scene::new("dunce", (800, 0x2E3D_4C5B), teams).turn(&[attack(4, 1), cast(2, 56, 1)])
}
