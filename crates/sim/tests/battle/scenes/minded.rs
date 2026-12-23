use playdqmj1_sim::{BattleOrder, FighterSpec, FoeScript, SCRIPT_PATTERNS, Traits};

use crate::fixture::{Scene, attack, cast, fighter};

const ROUNDS: usize = 6;
const WISDOMS: [u16; 5] = [10, 200, 500, 800, 900];
const ARSENALS: [&[u8]; 4] = [
    &[1, 9, 32, 50, 66, 84],
    &[34, 40, 61, 72, 101, 147],
    &[35, 44, 54, 83, 112, 182],
    &[48, 63, 76, 104, 179, 183],
];
const LESSONS: [[u8; 6]; 3] = [
    [1, 66, 9, 0, 50, 32],
    [72, 101, 0, 147, 61, 34],
    [112, 83, 0, 54, 44, 35],
];

pub fn all() -> Vec<Scene> {
    let mut scenes = Vec::new();
    for (index, wisdom) in (0..).zip(WISDOMS) {
        scenes.push(council(index, wisdom, 0));
        scenes.push(council(
            index,
            wisdom,
            Traits::DOUBLE_ACTION | Traits::TENSES_ALONE,
        ));
    }
    scenes.extend((0..SCRIPT_PATTERNS).map(recital));
    scenes.push(sleepers());
    scenes
}

fn thinker(place: usize, wisdom: u16, traits: u32) -> FighterSpec {
    FighterSpec {
        max_hp: 420,
        max_mp: 90,
        attack: 190,
        defense: [150, 60, 260][place % 3],
        agility: [120, 300, 40][place % 3],
        wisdom,
        traits: Traits::from_bits(traits).unwrap_or_default(),
        resistances: core::array::from_fn(|element| [1, 0, 4, 2, 5, 3][(element + place) % 6]),
        ..fighter(ARSENALS[place % ARSENALS.len()])
    }
}

fn rounds(mut scene: Scene, orders: impl Fn(usize) -> Vec<BattleOrder>) -> Scene {
    for round in 0..ROUNDS {
        if scene.is_over() {
            return scene;
        }
        let Ok(state) = scene.play().map(|report| report.state) else {
            return scene;
        };
        let up = |slot: u8| state.foe_view(slot).is_some_and(|view| view.alive);
        let mut orders = orders(round);
        orders.retain(|order| up(order.actor));
        scene = scene.turn(&orders);
    }
    scene
}

fn council(index: u8, wisdom: u16, traits: u32) -> Scene {
    let team = |first: usize| -> Vec<FighterSpec> {
        let places = first..first + 3;
        places.map(|place| thinker(place, wisdom, traits)).collect()
    };
    let name = format!("council_{}_{traits}", WISDOMS[usize::from(index)]);
    let seed = (100 + u32::from(index), 0x3141_5926 ^ traits << 16);
    let mut scene = Scene::new(name.leak(), seed, [team(0), team(1)]);
    for (slot, tactic) in [(0, 0), (1, 1), (2, 2), (4, index % 4), (5, 0)] {
        scene = scene.think(slot, tactic);
    }
    rounds(scene, |_| vec![attack(6, 0)])
}

fn recital(pattern: u8) -> Scene {
    let wisdoms = [50, 300, 800];
    let foes: Vec<FighterSpec> = (0..3)
        .map(|place| thinker(place, wisdoms[place], 0))
        .collect();
    let party = vec![thinker(1, 400, 0), thinker(2, 700, 0)];
    let name = format!("recital_{pattern}");
    let seed = (200 + u32::from(pattern), 0x2718_2818);
    let mut scene = Scene::new(name.leak(), seed, [party, foes]).in_solo();
    scene.scripts = LESSONS
        .iter()
        .zip(0..)
        .map(|(&actions, instinct)| FoeScript {
            actions,
            pattern,
            instinct,
        })
        .collect();
    let scene = scene.think(4, 0).think(5, 0).think(6, 0);
    rounds(scene, |_| vec![attack(0, 4), attack(1, 5)])
}

fn sleepers() -> Scene {
    let quick = FighterSpec {
        agility: 900,
        max_hp: 900,
        ..fighter(&[61])
    };
    let drowsy = thinker(0, 500, Traits::DOUBLE_ACTION);
    let scene = Scene::new(
        "sleepers",
        (300, 0x1618_0339),
        [vec![drowsy; 3], vec![quick; 3]],
    );
    let scene = scene.think(0, 0).think(1, 0).think(2, 0);
    rounds(scene, |round| {
        let cast_on = |slot: u8| cast(slot, 61, (slot - 4 + round.to_le_bytes()[0]) % 3);
        vec![cast_on(4), cast_on(5), attack(6, 0)]
    })
}
