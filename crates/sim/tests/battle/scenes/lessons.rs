use playdqmj1_sim::{FighterSpec, FoeScript, Traits};

use crate::fixture::{Scene, attack, cast, fighter};

const CYCLE: u8 = 4;
const SPELLS: [u8; 2] = [1, 9];
const POOL: [u8; 16] = [
    1, 9, 32, 50, 58, 61, 66, 84, 85, 98, 99, 100, 102, 107, 150, 193,
];

pub fn all() -> Vec<Scene> {
    let mut scenes = Vec::new();
    for seed in 0..2 {
        scenes.push(pupil("sheet_750", seed, &[], [0, 0, 0, 197, 197, 197], 1));
        scenes.push(pupil("two_lessons", seed, &[], [0, 0, 0, 197, 197, 197], 2));
        scenes.push(pupil(
            "busy_pupil",
            seed,
            &[84],
            [197, 84, 197, 84, 197, 84],
            2,
        ));
        scenes.push(pupil(
            "first_rank",
            seed,
            &[84],
            [0, 197, 84, 197, 84, 197],
            2,
        ));
    }
    scenes.extend([59, 119, 174, 224].map(wavering));
    scenes
}

fn pupil(name: &str, seed: u32, known: &[u8], actions: [u8; 6], spells: usize) -> Scene {
    let master = FighterSpec {
        max_hp: 999,
        max_mp: 400,
        agility: 0,
        ..fighter(&SPELLS)
    };
    let pupil = FighterSpec {
        max_hp: 999,
        max_mp: 400,
        agility: 900,
        wisdom: 60,
        ..fighter(&[known, &[197]].concat())
    };
    let name = format!("{name}_{seed}");
    let teams = [vec![master], vec![pupil]];
    let mut scene = Scene::new(name.leak(), (1_600 + seed, 0x5CA1_AB1E), teams).in_solo();
    scene.scripts = vec![FoeScript {
        actions,
        pattern: CYCLE,
        ..FoeScript::default()
    }];
    scene = scene.think(4, 0);
    for spell in SPELLS.into_iter().take(spells).cycle().take(12) {
        scene = scene.turn(&[cast(0, spell, 4)]);
    }
    scene
}

fn wavering(seed: u32) -> Scene {
    let drawn = |rank: u32, sides: u32| {
        let mixed = (seed * 31 + rank).wrapping_mul(0x9E37_79B1);
        usize::try_from((mixed ^ mixed >> 15) % sides).unwrap_or(0)
    };
    let doubter = |rank: u32| {
        let mut skills: Vec<u8> = (0..5)
            .map(|index| POOL[drawn(rank * 8 + index, 16)])
            .collect();
        skills.sort_unstable();
        skills.dedup();
        FighterSpec {
            max_hp: 900,
            max_mp: 90,
            attack: [190, 260, 330][drawn(rank * 8 + 5, 3)],
            wisdom: [200, 500, 800, 900][drawn(rank * 8 + 6, 4)],
            traits: Traits::from_bits(Traits::TENSES_ALONE).unwrap_or_default(),
            ..fighter(&skills)
        }
    };
    let prey = |rank: u32| FighterSpec {
        max_hp: [260, 420, 640][drawn(40, 3)],
        defense: 60 + 70 * u16::try_from(rank).unwrap_or(0),
        attack: 420,
        agility: 110,
        ..fighter(&[])
    };
    let name = format!("wavering_{seed}");
    let teams = [(0..3).map(doubter).collect(), (0..3).map(prey).collect()];
    let mut scene = Scene::new(name.leak(), (1_700 + seed, 0x0DD5_0A7E), teams);
    for (slot, tactic) in [(0, 1), (1, 1), (2, 1)] {
        scene = scene.think(slot, tactic);
    }
    while scene.turns.len() < 3 && !scene.is_over() {
        let Ok(report) = scene.play() else {
            return scene;
        };
        let up = |slot: u8| report.state.foe_view(slot).is_some_and(|view| view.alive);
        let target = (0..3).find(|&slot| up(slot)).unwrap_or(0);
        let mut orders = [4, 5, 6].map(|slot| attack(slot, target)).to_vec();
        orders.retain(|order| up(order.actor));
        scene = scene.turn(&orders);
    }
    scene
}
