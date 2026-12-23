use playdqmj1_sim::{FighterSpec, Traits};

use crate::fixture::{Scene, attack, cast, defend, fighter};

pub fn all() -> Vec<Scene> {
    vec![
        lost_action(),
        priorities(),
        paces(),
        ties(),
        repeated_skill(),
        savings(),
        double_action(),
        side_seal(),
        victory_stops_the_turn(),
        zero_health_after_a_swept_riposte(),
        mutual_fall(),
        mutual_fall_in_solo(),
    ]
}

fn with(skills: &[u8], bits: u32) -> FighterSpec {
    FighterSpec {
        traits: Traits::from_bits(bits).unwrap_or_default(),
        ..fighter(skills)
    }
}

pub fn lost_action() -> Scene {
    let poor = FighterSpec {
        max_mp: 4,
        ..fighter(&[1])
    };
    let thief = FighterSpec {
        agility: 900,
        ..fighter(&[63])
    };
    Scene::new(
        "lost_action",
        (90, 0x2020_2020),
        [vec![poor, fighter(&[])], vec![thief]],
    )
    .turn(&[cast(4, 63, 0), cast(0, 1, 4), attack(1, 4)])
}

pub fn priorities() -> Scene {
    let quick = FighterSpec {
        agility: 999,
        ..fighter(&[69, 147, 149, 193])
    };
    let slow = FighterSpec {
        agility: 0,
        ..fighter(&[69, 147, 149, 193])
    };
    Scene::new(
        "priorities",
        (91, 0x2121_2121),
        [vec![quick; 3], vec![slow; 3]],
    )
    .turn(&[
        attack(0, 4),
        cast(1, 149, 1),
        defend(2),
        cast(4, 193, 0),
        cast(5, 69, 5),
        cast(6, 147, 6),
    ])
}

pub fn paces() -> Scene {
    Scene::new(
        "paces",
        (92, 0x2222_2222),
        [
            vec![with(&[], Traits::ACTS_LAST), with(&[], 0)],
            vec![with(&[], Traits::ACTS_FIRST)],
        ],
    )
    .turn(&[attack(0, 4), attack(1, 4), attack(4, 0)])
}

pub fn ties() -> Scene {
    let still = FighterSpec {
        agility: 0,
        ..fighter(&[])
    };
    Scene::new("ties", (93, 0x2323_2323), [vec![still; 3], vec![still; 3]]).turn(&[
        attack(0, 4),
        attack(1, 5),
        attack(2, 6),
        attack(4, 0),
        attack(5, 1),
        attack(6, 2),
    ])
}

pub fn repeated_skill() -> Scene {
    Scene::new(
        "repeated_skill",
        (94, 0x2424_2424),
        [vec![fighter(&[9]); 3], vec![fighter(&[9]); 3]],
    )
    .in_solo()
    .turn(&[cast(4, 9, 0), cast(5, 9, 0), cast(0, 9, 4), cast(1, 9, 4)])
}

pub fn savings() -> Scene {
    Scene::new(
        "savings",
        (95, 0x2525_2525),
        [
            vec![
                with(&[1], Traits::MP_SAVER),
                with(&[1], Traits::MP_MISER),
                with(&[1], Traits::MP_SAVER | Traits::MP_MISER),
            ],
            vec![with(&[1], 1 << Traits::ELEMENT_ADEPT_SHIFT)],
        ],
    )
    .turn(&[cast(0, 1, 4), cast(1, 1, 4), cast(2, 1, 4), cast(4, 1, 0)])
}

pub fn double_action() -> Scene {
    Scene::new(
        "double_action",
        (96, 0x2626_2626),
        [vec![with(&[], Traits::DOUBLE_ACTION)], vec![fighter(&[])]],
    )
    .turn(&[attack(0, 4)])
}

pub fn side_seal() -> Scene {
    let swift = FighterSpec {
        agility: 900,
        ..fighter(&[172])
    };
    Scene::new(
        "side_seal",
        (97, 0x2727_2727),
        [vec![swift, fighter(&[1])], vec![fighter(&[1, 72])]],
    )
    .turn(&[cast(0, 172, 4), cast(1, 1, 4), cast(4, 72, 0)])
    .turn(&[cast(1, 1, 4)])
}

pub fn victory_stops_the_turn() -> Scene {
    let frail = FighterSpec {
        max_hp: 10,
        agility: 0,
        ..fighter(&[])
    };
    Scene::new(
        "victory_stops_the_turn",
        (98, 0x2828_2828),
        [vec![fighter(&[]); 3], vec![frail]],
    )
    .turn(&[attack(0, 4), attack(1, 4), attack(2, 4), attack(4, 0)])
}

pub fn zero_health_after_a_swept_riposte() -> Scene {
    let frail = FighterSpec {
        max_hp: 30,
        ..fighter(&[])
    };
    let sweeper = FighterSpec {
        weapon: 125,
        ..with(&[], Traits::RIPOSTE)
    };
    Scene::new(
        "zero_health_after_a_swept_riposte",
        (99, 0x2929_2929),
        [vec![fighter(&[]), frail], vec![sweeper]],
    )
    .turn(&[attack(0, 4)])
    .turn(&[attack(1, 4)])
}

pub fn mutual_fall_in_solo() -> Scene {
    let mut scene = mutual_fall().in_solo();
    scene.name = "mutual_fall_in_solo";
    scene
}

pub fn mutual_fall() -> Scene {
    let martyr = FighterSpec {
        agility: 900,
        ..fighter(&[31])
    };
    let frail = FighterSpec {
        max_hp: 1,
        ..fighter(&[])
    };
    Scene::new(
        "mutual_fall",
        (101, 0x2A2A_2A2A),
        [vec![martyr], vec![frail]],
    )
    .turn(&[cast(0, 31, 4)])
}
