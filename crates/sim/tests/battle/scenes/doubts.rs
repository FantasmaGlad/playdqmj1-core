use playdqmj1_sim::{FighterSpec, FoeScript, PrngState, Traits};

use crate::fixture::{Scene, attack, cast, fighter};

const COUNTER: u32 = 400;
const BOUNDS: [[u32; 5]; 4] = [
    [43, 86, 129, 172, 214],
    [68, 126, 174, 212, 239],
    [210, 239, 249, 253, 255],
    [70, 140, 210, 226, 241],
];
const LESSON: [u8; 6] = [0, 44, 48, 52, 56, 66];
const FRUGAL_WISDOMS: [u16; 4] = [70, 71, 690, 691];
const WOKEN: [(bool, u32); 4] = [(true, 1), (true, 3), (false, 3), (false, 13)];
const DODGES: [u32; 3] = [2, 16, 20];

pub fn all() -> Vec<Scene> {
    let mut scenes = Vec::new();
    for (pattern, bounds) in (0..).zip(BOUNDS) {
        for bound in bounds {
            scenes.push(recited(pattern, bound - 1));
            scenes.push(recited(pattern, bound));
        }
    }
    scenes.extend(FRUGAL_WISDOMS.map(frugal));
    scenes.extend(WOKEN.map(|(pinned, seed)| out_of_its_mind(pinned, seed)));
    scenes.extend(DODGES.map(after_a_dodge));
    scenes
}

fn drawing(byte: u32) -> u32 {
    (0..u32::MAX)
        .map(|value| value.wrapping_mul(0x9E37_79B1))
        .find(|&value| PrngState::new(COUNTER, value).next_u32() & 0xFF == byte)
        .unwrap_or_default()
}

fn scripted(name: String, value: u32, foe: FighterSpec, script: FoeScript) -> Scene {
    let own = FighterSpec {
        agility: 0,
        ..fighter(&[])
    };
    let mut scene = Scene::new(name.leak(), (COUNTER, value), [vec![own], vec![foe]]).in_solo();
    scene.scripts = vec![script];
    scene.think(4, 0).turn(&[])
}

fn recited(pattern: u8, byte: u32) -> Scene {
    let foe = FighterSpec {
        wisdom: 50,
        ..fighter(&LESSON[1..])
    };
    let script = FoeScript {
        actions: LESSON,
        pattern,
        instinct: 1,
    };
    let name = format!("recited_{pattern}_{byte}");
    scripted(name, drawing(byte), foe, script)
}

fn frugal(wisdom: u16) -> Scene {
    let foe = FighterSpec {
        wisdom,
        max_mp: 1,
        ..fighter(&LESSON[1..])
    };
    let script = FoeScript {
        actions: [44, 48, 52, 56, 66, 44],
        ..FoeScript::default()
    };
    scripted(format!("frugal_{wisdom}"), 0x0A0B_0C0D, foe, script)
}

fn out_of_its_mind(pinned: bool, seed: u32) -> Scene {
    let eager = FighterSpec {
        wisdom: 10,
        agility: 0,
        traits: Traits::from_bits(Traits::DOUBLE_ACTION).unwrap_or_default(),
        resistances: [0; 28],
        ..fighter(&[])
    };
    let quick = FighterSpec {
        agility: 900,
        ..fighter(&[155, 174])
    };
    let slow = FighterSpec {
        agility: 400,
        ..fighter(&[67])
    };
    let hold = if pinned {
        cast(4, 174, 0)
    } else {
        cast(4, 155, 0)
    };
    let name = format!("out_of_its_mind_{}_{seed}", u8::from(pinned));
    let teams = [vec![eager], vec![quick, slow]];
    Scene::new(name.leak(), (seed, 0x0E0F_0A0B), teams)
        .think(0, 0)
        .turn(&[hold, cast(5, 67, 0)])
}

fn after_a_dodge(seed: u32) -> Scene {
    let armed = FighterSpec {
        wisdom: 500,
        weapon: 123,
        agility: 0,
        traits: Traits::from_bits(Traits::PARALYSIS_ATTACK).unwrap_or_default(),
        ..fighter(&[])
    };
    let nimble = FighterSpec {
        agility: 900,
        resistances: [0; 28],
        traits: Traits::from_bits(Traits::EVASIVE).unwrap_or_default(),
        ..fighter(&[])
    };
    let name = format!("after_a_dodge_{seed}");
    let teams = [vec![armed], vec![nimble]];
    Scene::new(name.leak(), (seed, 0x0C0D_0E0F), teams)
        .think(0, 3)
        .turn(&[attack(4, 0)])
}
