use playdqmj1_sim::FighterSpec;

use crate::fixture::{Scene, attack, cast, fighter};

pub fn all() -> Vec<Scene> {
    let mut scenes: Vec<Scene> = (0..4).map(pledge).collect();
    scenes.extend([sick_room(), martyrdom()]);
    scenes
}

fn sturdy(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 900,
        max_mp: 400,
        resistances: [0; 28],
        ..fighter(skills)
    }
}

fn judged(mut scene: Scene) -> Scene {
    scene.judged = true;
    scene
}

fn sick_room() -> Scene {
    let dying = FighterSpec {
        max_hp: 500,
        defense: 1,
        ..sturdy(&[1])
    };
    let dancer = FighterSpec {
        max_mp: 10,
        ..sturdy(&[158])
    };
    let nurse = FighterSpec {
        max_mp: 40,
        ..sturdy(&[32])
    };
    let brute = FighterSpec {
        attack: 970,
        defense: 550,
        resistances: [3; 28],
        ..sturdy(&[])
    };
    let hush = FighterSpec {
        agility: 900,
        ..sturdy(&[177])
    };
    let teams = [vec![dying, dancer, nurse], vec![brute, hush]];
    let scene = judged(Scene::new("sick_room", (1_500, 0x1248_8421), teams));
    scene
        .turn(&[attack(4, 0), cast(5, 177, 1)])
        .turn(&[])
        .turn(&[])
        .turn(&[])
        .turn(&[])
}

fn pledge(seed: u32) -> Scene {
    let frail = FighterSpec {
        max_hp: 1,
        ..fighter(&[])
    };
    let quick = FighterSpec {
        agility: 900,
        ..sturdy(&[])
    };
    let name = format!("pledge_{seed}");
    let teams = [vec![sturdy(&[182]), frail], vec![quick]];
    let scene = judged(Scene::new(name.leak(), (1_510 + seed, 0x2481_1842), teams));
    scene
        .turn(&[cast(0, 182, 0), attack(4, 1)])
        .turn(&[])
        .turn(&[])
        .turn(&[])
}

fn martyrdom() -> Scene {
    let teams = [
        vec![sturdy(&[])],
        vec![sturdy(&[41]), sturdy(&[]), sturdy(&[])],
    ];
    let scene = judged(Scene::new("martyrdom", (1_520, 0x4812_2184), teams).in_solo());
    scene.turn(&[cast(4, 41, 5)]).turn(&[]).turn(&[]).turn(&[])
}
