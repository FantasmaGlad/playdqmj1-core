use playdqmj1_sim::{FighterSpec, Traits};

use crate::fixture::{Scene, attack, cast, defend, fighter};

pub fn all() -> Vec<Scene> {
    vec![
        bulwarked_riposte(),
        riposte_of_an_interceptor(),
        headwind_behind_the_fallen(),
        dispelled_preparations(),
        dance_under_a_side_seal(),
        prey_among_guarded_foes(),
        gift_to_a_fallen_ally(),
        last_stand_at_a_quarter(),
    ]
}

fn swift(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        agility: 900,
        ..fighter(skills)
    }
}

fn frail(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 20,
        agility: 0,
        ..fighter(skills)
    }
}

fn wary(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 900,
        traits: Traits::from_bits(Traits::RIPOSTE).unwrap_or_default(),
        ..fighter(skills)
    }
}

pub fn bulwarked_riposte() -> Scene {
    Scene::new(
        "bulwarked_riposte",
        (102, 0x3131_3131),
        [vec![fighter(&[])], vec![wary(&[149])]],
    )
    .turn(&[cast(4, 149, 4), attack(0, 4)])
    .turn(&[attack(0, 4)])
}

pub fn riposte_of_an_interceptor() -> Scene {
    Scene::new(
        "riposte_of_an_interceptor",
        (103, 0x3232_3232),
        [vec![fighter(&[])], vec![wary(&[180])]],
    )
    .turn(&[cast(4, 180, 4), attack(0, 4)])
    .turn(&[attack(0, 4)])
}

pub fn headwind_behind_the_fallen() -> Scene {
    Scene::new(
        "headwind_behind_the_fallen",
        (104, 0x3333_3333),
        [
            vec![fighter(&[72])],
            vec![frail(&[]), fighter(&[178]), fighter(&[])],
        ],
    )
    .turn(&[attack(0, 4), cast(5, 178, 5)])
    .turn(&[cast(0, 72, 5)])
    .turn(&[cast(0, 72, 5)])
}

pub fn dispelled_preparations() -> Scene {
    Scene::new(
        "dispelled_preparations",
        (105, 0x3434_3434),
        [
            vec![swift(&[67, 171]), fighter(&[])],
            vec![fighter(&[182]), fighter(&[183]), fighter(&[])],
        ],
    )
    .turn(&[
        cast(0, 67, 6),
        attack(1, 5),
        cast(4, 182, 4),
        cast(5, 183, 5),
    ])
    .turn(&[
        cast(0, 171, 4),
        defend(1),
        attack(4, 1),
        attack(5, 1),
        attack(6, 1),
    ])
}

pub fn dance_under_a_side_seal() -> Scene {
    Scene::new(
        "dance_under_a_side_seal",
        (106, 0x3535_3535),
        [vec![swift(&[172]), fighter(&[1, 159])], vec![fighter(&[])]],
    )
    .turn(&[cast(0, 172, 4), cast(1, 159, 4)])
    .turn(&[cast(0, 172, 4), cast(1, 1, 4)])
}

pub fn prey_among_guarded_foes() -> Scene {
    let slow = FighterSpec {
        agility: 0,
        ..fighter(&[105])
    };
    Scene::new(
        "prey_among_guarded_foes",
        (107, 0x3636_3636),
        [
            vec![swift(&[]), slow],
            vec![frail(&[]), fighter(&[69]), fighter(&[147])],
        ],
    )
    .turn(&[
        cast(5, 69, 5),
        cast(6, 147, 6),
        attack(0, 4),
        cast(1, 105, 4),
    ])
}

pub fn gift_to_a_fallen_ally() -> Scene {
    Scene::new(
        "gift_to_a_fallen_ally",
        (108, 0x3737_3737),
        [
            vec![fighter(&[37]), frail(&[]), fighter(&[])],
            vec![swift(&[158])],
        ],
    )
    .turn(&[cast(4, 158, 2)])
    .turn(&[attack(4, 1), cast(0, 37, 1)])
}

pub fn last_stand_at_a_quarter() -> Scene {
    let desperate = FighterSpec {
        traits: Traits::from_bits(Traits::LAST_STAND | Traits::CRITICAL_MASTER).unwrap_or_default(),
        weapon: 114,
        ..fighter(&[])
    };
    let mut scene = Scene::new(
        "last_stand_at_a_quarter",
        (109, 0x3C6E_F362),
        [vec![desperate], vec![swift(&[156])]],
    )
    .turn(&[cast(4, 156, 0)]);
    for _ in 0..5 {
        scene = scene.turn(&[]);
    }
    scene.turn(&[attack(0, 4)])
}
