use playdqmj1_sim::FighterSpec;

use crate::fixture::{Scene, attack, cast, defend, fighter};

pub fn all() -> Vec<Scene> {
    vec![
        heals(),
        full_heal(),
        gifts(),
        drains(),
        revivals(),
        whole_side(),
        whole_side_through_a_mirror(),
        revived_in_the_turn(),
        cures(),
        departure(),
    ]
}

fn frail(skills: &[u8]) -> FighterSpec {
    FighterSpec {
        max_hp: 60,
        ..fighter(skills)
    }
}

fn hitters() -> Vec<FighterSpec> {
    vec![fighter(&[9, 32, 46, 61, 63, 154, 158, 159]); 3]
}

pub fn heals() -> Scene {
    Scene::new(
        "heals",
        (70, 0x1212_1212),
        [vec![fighter(&[32, 35]); 3], hitters()],
    )
    .turn(&[attack(4, 0), attack(5, 1), attack(6, 2)])
    .turn(&[cast(0, 32, 1)])
    .turn(&[cast(1, 35, 0)])
}

pub fn full_heal() -> Scene {
    Scene::new(
        "full_heal",
        (71, 0x1313_1313),
        [vec![fighter(&[34]); 2], hitters()],
    )
    .turn(&[attack(4, 0), attack(5, 0)])
    .turn(&[cast(1, 34, 0)])
}

pub fn gifts() -> Scene {
    Scene::new(
        "gifts",
        (72, 0x1414_1414),
        [vec![fighter(&[32, 37, 38]); 2], hitters()],
    )
    .turn(&[cast(4, 158, 1), cast(5, 158, 1), cast(6, 159, 1)])
    .turn(&[cast(0, 37, 1)])
    .turn(&[cast(0, 38, 1)])
}

pub fn drains() -> Scene {
    Scene::new(
        "drains",
        (73, 0x1515_1515),
        [vec![fighter(&[63, 158])], hitters()],
    )
    .turn(&[cast(0, 158, 4)])
    .turn(&[cast(0, 63, 4)])
}

pub fn revivals() -> Scene {
    Scene::new(
        "revivals",
        (74, 0x1616_1616),
        [
            vec![fighter(&[39, 40, 44]), frail(&[44]), frail(&[])],
            hitters(),
        ],
    )
    .turn(&[cast(1, 44, 1), attack(4, 1), attack(5, 2)])
    .turn(&[cast(0, 40, 1)])
    .turn(&[cast(0, 39, 2)])
    .turn(&[cast(0, 39, 2)])
}

pub fn whole_side() -> Scene {
    Scene::new(
        "whole_side",
        (75, 0x1717_1717),
        [vec![fighter(&[41]), frail(&[]), fighter(&[])], hitters()],
    )
    .turn(&[attack(4, 1), attack(5, 2)])
    .turn(&[cast(0, 41, 1)])
}

pub fn whole_side_through_a_mirror() -> Scene {
    Scene::new(
        "whole_side_through_a_mirror",
        (79, 0x1B1B_1B1B),
        [vec![fighter(&[41]), frail(&[66]), frail(&[])], hitters()],
    )
    .turn(&[cast(1, 66, 1)])
    .turn(&[attack(4, 1), attack(5, 2)])
    .turn(&[cast(0, 41, 1)])
}

pub fn revived_in_the_turn() -> Scene {
    let paced = |agility, spec: FighterSpec| FighterSpec { agility, ..spec };
    Scene::new(
        "revived_in_the_turn",
        (78, 0x1A1A_1A1A),
        [
            vec![paced(500, fighter(&[40])), paced(0, frail(&[]))],
            vec![paced(999, fighter(&[]))],
        ],
    )
    .turn(&[attack(4, 1), cast(0, 40, 1), attack(1, 4)])
}

pub fn cures() -> Scene {
    Scene::new(
        "cures",
        (76, 0x1818_1818),
        [vec![fighter(&[43]); 3], hitters()],
    )
    .turn(&[cast(4, 61, 1), cast(5, 61, 2)])
    .turn(&[cast(0, 43, 0), attack(1, 4), attack(2, 4)])
}

pub fn departure() -> Scene {
    Scene::new(
        "departure",
        (77, 0x1919_1919),
        [vec![fighter(&[219]), fighter(&[])], hitters()],
    )
    .turn(&[cast(0, 219, 0)])
    .turn(&[defend(1), attack(4, 1)])
}
